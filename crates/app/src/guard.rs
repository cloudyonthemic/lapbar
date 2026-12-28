//! Catches simulated input before it reaches an app, and holds what is risky.
//!
//! Two event taps see everything that is simulated with events. Their callbacks run for every key
//! and mouse move on this Mac, the person's own too, so they never wait for anything: an agent's
//! event is taken out of the stream and handed to a worker, which looks at what it would hit and
//! then sends it on, holds it, or lets it go.
//!
//! What no tap sees: accessibility actions such as `AXPress`, which go straight from one process to
//! another, and drivers that pretend to be a keyboard or mouse. See `docs/limits.md`.

use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::{
    CGEvent, CGEventMask, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType,
};
use seatbelt_core::{
    AgentRule, Deed, Dialog, Element, Fate, Focus, Gate, Outcome, Part, Reason, Scene, Verdict,
    judge,
};

use crate::hub::{Act, Answer, Hub, Status};
use crate::mac::ax::{self, Node};
use crate::mac::event::{self, Event, Place};
use crate::mac::process::{self, Agent, Target};

pub enum Message {
    Input(Event, Place, Arc<Agent>),
    Answer(String, Answer),
    /// The stop key was pressed.
    Stop,
    /// macOS switched a tap off for a moment.
    Interrupted,
}

/// Starts the guard. It waits for the permission by itself, and goes back to waiting if that is
/// taken away.
pub fn start(hub: Arc<Hub>) -> Sender<Message> {
    let (send, messages) = channel();
    ax::set_up();
    thread::Builder::new()
        .name("worker".into())
        .spawn({
            let (hub, send) = (hub.clone(), send.clone());
            move || Worker::new(hub, send).run(messages)
        })
        .expect("a thread");
    thread::Builder::new()
        .name("taps".into())
        .spawn({
            let send = send.clone();
            move || watch(&hub, &send)
        })
        .expect("a thread");
    send
}

const SEEN: &[CGEventType] = &[
    CGEventType::LeftMouseDown,
    CGEventType::LeftMouseUp,
    CGEventType::RightMouseDown,
    CGEventType::RightMouseUp,
    CGEventType::OtherMouseDown,
    CGEventType::OtherMouseUp,
    CGEventType::MouseMoved,
    CGEventType::LeftMouseDragged,
    CGEventType::RightMouseDragged,
    CGEventType::OtherMouseDragged,
    CGEventType::KeyDown,
    CGEventType::KeyUp,
    CGEventType::ScrollWheel,
];

/// What a tap's callback works with. Both taps run on one thread.
struct Tap {
    place: Place,
    port: OnceCell<CFRetained<CFMachPort>>,
    hub: Arc<Hub>,
    send: Sender<Message>,
    /// By process ID, together with when the process started.
    agents: Rc<RefCell<HashMap<i32, Arc<Agent>>>>,
}

impl Tap {
    fn agent(&self, pid: i32) -> Arc<Agent> {
        let mut agents = self.agents.borrow_mut();
        let started = process::started(pid).unwrap_or(0);
        if let Some(agent) = agents.get(&pid)
            // One that has quit since is still the one that sent this.
            && (agent.started == started || started == 0)
        {
            return agent.clone();
        }
        if agents.len() > 500 {
            agents.clear();
        }
        let agent = Arc::new(process::agent(pid));
        agents.insert(pid, agent.clone());
        agent
    }

    /// Tells whether the event may go on right now.
    fn see(&self, kind: CGEventType, event: &CGEvent) -> bool {
        if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput
        {
            if let Some(port) = self.port.get() {
                CGEvent::tap_enable(port, true);
            }
            _ = self.send.send(Message::Interrupted);
            return true;
        }
        let pid = event::sender(event);
        if pid == 0 {
            if kind == CGEventType::KeyDown && event::is_stop_shortcut(event) {
                if self.hub.stop() {
                    _ = self.send.send(Message::Stop);
                }
                return false;
            }
            return true;
        }
        if pid == std::process::id() as i32 {
            // The worker sent it on.
            return true;
        }
        let agent = self.agent(pid);
        if agent.is_part_of_macos {
            return true;
        }
        match self.hub.with_rules(|rules| rules.agent(&agent.id)) {
            AgentRule::Trusted => return true,
            _ if self.hub.is_stopped() => return false,
            AgentRule::Off if kind == CGEventType::MouseMoved => return false,
            AgentRule::Off | AgentRule::Guarded => {}
        }
        if kind == CGEventType::MouseMoved {
            return true;
        }
        // Without a copy there's nothing to send on later, so it's lost. That's the safe side.
        if let Some(copy) = Event::copy(event) {
            _ = self.send.send(Message::Input(copy, self.place, agent));
        }
        false
    }
}

unsafe extern "C-unwind" fn callback(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    tap: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: `tap` is the `Tap` given when this was set up, which lives as long as the tap. The
    // event is valid during the call.
    let is_fine = unsafe { (*tap.cast::<Tap>()).see(kind, event.as_ref()) };
    if is_fine { event.as_ptr() } else { std::ptr::null_mut() }
}

/// Keeps both taps up for as long as there's permission.
fn watch(hub: &Arc<Hub>, send: &Sender<Message>) {
    loop {
        while !ax::is_allowed() {
            hub.set_status(Status::NotAllowed);
            thread::sleep(Duration::from_secs(1));
        }
        let agents = Rc::new(RefCell::new(HashMap::new()));
        let make = |place| {
            let tap = Box::new(Tap {
                place,
                port: OnceCell::new(),
                hub: hub.clone(),
                send: send.clone(),
                agents: agents.clone(),
            });
            set_up(tap)
        };
        // The first sees input that isn't meant for anyone yet, before macOS acts on shortcuts such
        // as ⌘Space. Only the second sees what is sent straight to a process.
        let taps = [make(Place::Session), make(Place::Process)];
        if taps.iter().any(Option::is_none) {
            hub.set_status(Status::Failed);
        } else {
            hub.set_status(Status::Watching);
        }
        let is_up = || {
            let mut ports = taps.iter().map(|tap| tap.as_ref().and_then(|tap| tap.port.get()));
            ports.all(|port| port.is_some_and(|port| CGEvent::tap_is_enabled(port)))
        };
        loop {
            // SAFETY: a constant.
            let mode = unsafe { objc2_core_foundation::kCFRunLoopDefaultMode };
            CFRunLoop::run_in_mode(mode, 1.0, false);
            // Holding on to a tap without permission can freeze the keyboard and mouse for good.
            if !ax::is_allowed() || !is_up() {
                break;
            }
        }
        for tap in taps.iter().flatten() {
            if let Some(port) = tap.port.get() {
                CGEvent::tap_enable(port, false);
                port.invalidate();
            }
        }
        hub.set_status(if ax::is_allowed() { Status::Failed } else { Status::NotAllowed });
        thread::sleep(Duration::from_millis(500));
    }
}

fn set_up(tap: Box<Tap>) -> Option<Box<Tap>> {
    let at = match tap.place {
        Place::Session => CGEventTapLocation::SessionEventTap,
        Place::Process => CGEventTapLocation::AnnotatedSessionEventTap,
    };
    let kinds = SEEN.iter().fold(0, |mask: CGEventMask, kind| mask | 1 << kind.0);
    // SAFETY: the callback gets the `Tap` it expects. The box keeps it in place, and `watch` drops it
    // only after invalidating the port, on the thread that the callback runs on.
    unsafe {
        let data = (&raw const *tap).cast_mut().cast::<c_void>();
        let port = CGEvent::tap_create(
            at,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            kinds,
            Some(callback),
            data,
        )?;
        let source = CFMachPort::new_run_loop_source(None, Some(&port), 0)?;
        CFRunLoop::current()?.add_source(Some(&source), kCFRunLoopCommonModes);
        CGEvent::tap_enable(&port, true);
        _ = tap.port.set(port);
    }
    Some(tap)
}

/// What a held click is about, to see later whether it's still there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Sight {
    app: i32,
    element: Option<Element>,
    dialog: Option<Dialog>,
}

struct Held {
    app: Target,
    act: Act,
    reason: Reason,
    since: Instant,
    sight: Sight,
}

/// After a yes to typing in an app, the rest of the typing goes along with it.
struct Typing {
    app: String,
    last: Instant,
}

const TYPING_PAUSE: Duration = Duration::from_secs(8);

#[derive(Default)]
struct Desk {
    gate: Gate<(Event, Place)>,
    held: Option<Held>,
    typing: Option<Typing>,
}

struct Worker {
    hub: Arc<Hub>,
    send: Sender<Message>,
    /// By agent. Two runs of the same tool share one, since many tools start anew for each click.
    desks: HashMap<String, (Arc<Agent>, Desk)>,
    /// Apps that were asked to describe themselves.
    described: HashSet<i32>,
}

struct Look {
    app: Target,
    deed: Deed,
    dialog: Option<Dialog>,
    act: Act,
}

impl Worker {
    fn new(hub: Arc<Hub>, send: Sender<Message>) -> Worker {
        Worker { hub, send, desks: HashMap::new(), described: HashSet::new() }
    }

    fn run(mut self, messages: Receiver<Message>) {
        let mut last_tick = Instant::now();
        loop {
            match messages.recv_timeout(Duration::from_millis(500)) {
                Ok(Message::Input(event, place, agent)) => self.input(event, place, agent),
                Ok(Message::Answer(agent, answer)) => self.answer(&agent, answer),
                Ok(Message::Stop) => self.hub.finish_stopping(),
                Ok(Message::Interrupted) => self
                    .hub
                    .note("was switched off by macOS for a moment. Something may have got through"),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if last_tick.elapsed() > Duration::from_millis(500) {
                last_tick = Instant::now();
                self.hub.tick();
            }
        }
    }

    fn input(&mut self, event: Event, place: Place, agent: Arc<Agent>) {
        if self.hub.is_stopped() {
            // It was on its way here when the key was pressed.
            return;
        }
        self.hub.saw(&agent, false);
        let part = event.part();
        let (_, desk) =
            self.desks.entry(agent.id.clone()).or_insert_with(|| (agent.clone(), Desk::default()));
        match desk.gate.fate(part) {
            Fate::Pass => event.send(place),
            Fate::Drop => {}
            Fate::Keep => desk.gate.keep((event, place)),
            Fate::Judge => self.judge(event, place, part, agent),
        }
    }

    fn judge(&mut self, event: Event, place: Place, part: Part, agent: Arc<Agent>) {
        let look = self.look(&event, place);
        let scene = Scene {
            agent: &agent.id,
            app: &look.app.id,
            is_own_app: look.app.pid == std::process::id() as i32,
            deed: &look.deed,
            dialog: look.dialog.as_ref(),
        };
        let verdict = self.hub.with_rules(|rules| judge(rules, scene));
        let (_, desk) = self.desks.get_mut(&agent.id).expect("made by `input`");
        let is_typing = matches!(&look.deed, Deed::Key(key, _) if key.is_typing());
        if !is_typing && part != Part::Single {
            desk.typing = None;
        }
        let reason = match verdict {
            Verdict::Pass => None,
            Verdict::Refuse(reason) => {
                desk.gate.refuse(part);
                self.hub.record(&agent, &look.app, &look.act, Outcome::Blocked, Some(reason), None);
                return;
            }
            Verdict::Ask(Reason::AppAsks) if is_typing && desk.may_type_on(&look.app.id) => None,
            Verdict::Ask(reason) => Some(reason),
        };
        let Some(reason) = reason else {
            // Stopping has the last word.
            if !self.hub.is_stopped() {
                event.send(place);
                self.hub.record(&agent, &look.app, &look.act, Outcome::Passed, None, None);
            }
            return;
        };
        let at = matches!(look.deed, Deed::Click(_) | Deed::OtherClick)
            .then(|| (event.point().x, event.point().y));
        let sight = look.sight();
        desk.gate.hold(part, (event, place));
        let (send, id) = (self.send.clone(), agent.id.clone());
        let reply = move |answer| _ = send.send(Message::Answer(id, answer));
        let held = Held {
            app: look.app.clone(),
            act: look.act.clone(),
            reason: reason.clone(),
            since: Instant::now(),
            sight,
        };
        desk.held = Some(held);
        self.hub.ask(&agent, &look.app, look.act.wants, reason, at, reply);
    }

    fn answer(&mut self, id: &str, answer: Answer) {
        let Some((agent, desk)) = self.desks.get_mut(id) else { return };
        let Some(held) = desk.held.take() else { return };
        let agent = agent.clone();
        let mut outcome = answer.outcome();
        if answer == Answer::Yes {
            // Minutes may have passed. What was agreed to has to be what is there now.
            let still = desk.gate.first().map(|(event, place)| {
                look_at(event, *place, &mut self.described).sight() == held.sight
            });
            if still != Some(true) {
                outcome = Outcome::Changed;
            } else if self.hub.is_stopped() {
                outcome = Outcome::Blocked;
            }
        }
        let is_typing = desk.gate.first().is_some_and(|(event, _)| {
            event.kind() == CGEventType::KeyDown && event.key().is_typing()
        });
        let (events, dropped) = desk.gate.settle(outcome == Outcome::Allowed);
        if outcome == Outcome::Allowed && is_typing {
            desk.typing = Some(Typing { app: held.app.id.clone(), last: Instant::now() });
        }
        for (i, (event, place)) in events.iter().enumerate() {
            if i > 0 {
                // Buttons want to see the mouse stay down for a moment.
                thread::sleep(Duration::from_millis(12));
            }
            event.send(*place);
        }
        let waited = Some(held.since.elapsed());
        self.hub.record(&agent, &held.app, &held.act, outcome, Some(held.reason), waited);
        if dropped > 0 {
            let act = Act::new(format!("go on without waiting ({dropped} inputs dropped)"), "");
            self.hub.record(&agent, &held.app, &act, Outcome::Blocked, None, None);
        }
    }

    fn look(&mut self, event: &Event, place: Place) -> Look {
        look_at(event, place, &mut self.described)
    }
}

impl Desk {
    fn may_type_on(&mut self, app: &str) -> bool {
        let Some(typing) = &mut self.typing else { return false };
        let may = typing.app == app && typing.last.elapsed() < TYPING_PAUSE;
        typing.last = Instant::now();
        may
    }
}

impl Look {
    fn sight(&self) -> Sight {
        let element = match &self.deed {
            Deed::Click(element) => element.clone(),
            Deed::Key(_, Focus::Element(element)) => Some(element.clone()),
            _ => None,
        };
        Sight { app: self.app.pid, element, dialog: self.dialog.clone() }
    }
}

/// How long looking at one event may take, over all the questions that are put to the app.
const LONGEST_LOOK: Duration = Duration::from_millis(1500);

/// Finds out what an event would do. If the app is too slow to tell, that counts as not knowing.
fn look_at(event: &Event, place: Place, described: &mut HashSet<i32>) -> Look {
    let (mut look, is_complete) =
        ax::within(LONGEST_LOOK, || look_closely(event, place, described));
    if !is_complete {
        look.deed = match look.deed {
            Deed::Click(_) => Deed::Click(None),
            Deed::Key(key, _) => Deed::Key(key, Focus::Unknown),
            other => other,
        };
    }
    look
}

fn look_closely(event: &Event, place: Place, described: &mut HashSet<i32>) -> Look {
    let kind = event.kind();
    if kind == CGEventType::KeyDown {
        let app = process::target(event.goes_to());
        let focus = Node::app(app.pid).node("AXFocusedUIElement");
        let key = event.key();
        // Looking for a dialog takes a while, and most keys don't press anything.
        let presses = key.has_newline || matches!(key.code, 36 | 49 | 76);
        let dialog = presses.then(|| {
            let window = || Node::app(app.pid).node("AXFocusedWindow");
            focus.clone().or_else(window).and_then(|node| node.dialog())
        });
        let did = event.key_name();
        let act = Act::new(did.replacen("typed", "type", 1).replacen("pressed", "press", 1), did);
        let focus = focus.map_or(Focus::Unknown, |node| Focus::Element(node.describe()));
        return Look { app, deed: Deed::Key(key, focus), dialog: dialog.flatten(), act };
    }
    let only_in = (place == Place::Process).then(|| event.goes_to());
    // Web views don't answer the first question they are ever asked, only wake up from it.
    let mut node = Node::at(event.point(), only_in).or_else(|| {
        thread::sleep(Duration::from_millis(80));
        Node::at(event.point(), only_in)
    });
    let pid = node.as_ref().and_then(Node::pid).or(only_in);
    // Apps that don't describe themselves may do so if asked.
    let is_vague = |node: &Option<Node>| {
        node.as_ref().is_none_or(|node| matches!(node.role().as_str(), "" | "AXWindow" | "AXGroup"))
    };
    if let Some(pid) = pid
        && is_vague(&node)
        && described.insert(pid)
        && Node::ask_to_describe(pid)
    {
        thread::sleep(Duration::from_millis(400));
        node = Node::at(event.point(), only_in);
    }
    let app = pid.map(process::target).unwrap_or_else(|| Target {
        id: String::new(),
        name: "an unknown app".into(),
        pid: 0,
    });
    if kind == CGEventType::ScrollWheel {
        return Look { app, deed: Deed::Scroll, dialog: None, act: Act::new("scroll", "scrolled") };
    }
    let node = node.map(Node::meant);
    let element = node.as_ref().map(Node::describe);
    let on = name(element.as_ref());
    if kind != CGEventType::LeftMouseDown {
        let act = Act::new(format!("right-click {on}"), format!("right-clicked {on}"));
        return Look { app, deed: Deed::OtherClick, dialog: None, act };
    }
    let dialog = node.and_then(|node| node.dialog());
    let act = Act::new(format!("click {on}"), format!("clicked {on}"));
    Look { app, deed: Deed::Click(element), dialog, act }
}

/// What something is called in a sentence.
pub fn name(element: Option<&Element>) -> String {
    let Some(element) = element else { return "something it can't name".into() };
    let role = match element.role.as_str() {
        "AXButton" => "a button",
        "AXLink" => "a link",
        "AXMenuItem" | "AXMenuBarItem" => "a menu item",
        "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField" => "a text field",
        "AXCheckBox" => "a checkbox",
        "AXImage" => "a picture",
        // The label is the window's title then, which says nothing about the spot.
        "AXWindow" | "AXCanvas" | "AXApplication" | "AXUnknown" | "" => {
            return "somewhere in the window".into();
        }
        _ => "something",
    };
    // What is in a field may be private. Its name is enough.
    match element.label.as_str() {
        "" => role.into(),
        label if label.chars().count() > 60 => {
            format!("“{}…”", label.chars().take(60).collect::<String>().trim_end())
        }
        label => format!("“{label}”"),
    }
}
