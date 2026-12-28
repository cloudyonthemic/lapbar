//! The way in for agents that use this app's tools instead of simulating input. The agent asks for a
//! press, and this app does the pressing, so there is nothing to slip past: an agent without
//! Accessibility permission of its own has no other way to touch an app.
//!
//! Listens on a socket in the data folder. `seatbelt mcp` connects agents to it.

use std::collections::HashMap;
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::os::fd::AsRawFd as _;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use std::{fs, thread};

use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use seatbelt_core::{AppRule, Deed, Outcome, Reason, Scene, Verdict, judge};
use serde_json::{Value, json};

use crate::guard::name;
use crate::hub::{Answer, Hub, Status};
use crate::mac::ax::Node;
use crate::mac::process::{self, Agent, Target};

/// No agent sends a line this long for a good reason.
const LONGEST: u64 = 1024 * 1024;
const MOST_ELEMENTS: usize = 400;

/// Whether another copy of this app is running already.
pub fn is_running(socket: &Path) -> bool {
    UnixStream::connect(socket).is_ok()
}

pub fn start(hub: Arc<Hub>) -> io::Result<()> {
    let path = hub.files.socket();
    // What the last run left behind.
    _ = fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    thread::Builder::new().name("gateway".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            let hub = hub.clone();
            _ = thread::Builder::new().name("agent".into()).spawn(move || {
                // An error means that the agent hung up.
                _ = serve(&hub, stream);
            });
        }
    })?;
    Ok(())
}

/// The process at the other end of a socket.
fn peer(stream: &UnixStream) -> Option<i32> {
    let mut pid: libc::pid_t = 0;
    let mut size = size_of::<libc::pid_t>() as libc::socklen_t;
    // SAFETY: the option writes a process ID.
    let status = unsafe {
        let into = (&raw mut pid).cast();
        libc::getsockopt(stream.as_raw_fd(), libc::SOL_LOCAL, libc::LOCAL_PEERPID, into, &mut size)
    };
    (status == 0 && pid > 0).then_some(pid)
}

fn serve(hub: &Arc<Hub>, stream: UnixStream) -> io::Result<()> {
    let peer = peer(&stream).ok_or(io::ErrorKind::NotConnected)?;
    // The peer is `seatbelt mcp`. What started that is the agent.
    let host = process::agent(process::parent(peer).filter(|pid| *pid > 1).unwrap_or(peer));
    let mut session = Session {
        hub: hub.clone(),
        agent: Agent { id: format!("gateway:{}", host.id), ..host },
        nodes: HashMap::new(),
        next: 1,
    };
    let mut lines = BufReader::new(io::Read::take(stream.try_clone()?, LONGEST));
    let mut stream = stream;
    loop {
        let mut line = String::new();
        lines.get_mut().set_limit(LONGEST);
        if lines.read_line(&mut line)? == 0 || !line.ends_with('\n') {
            return Ok(());
        }
        let request: Value = serde_json::from_str(&line)?;
        let answer = session.answer(&request);
        let (text, is_error) = match answer {
            Ok(text) => (text, false),
            Err(text) => (text, true),
        };
        let mut reply = json!({ "text": text, "is_error": is_error }).to_string();
        reply.push('\n');
        stream.write_all(reply.as_bytes())?;
    }
}

struct Session {
    hub: Arc<Hub>,
    agent: Agent,
    /// What the agent was told about, by the numbers it was given.
    nodes: HashMap<u64, Node>,
    next: u64,
}

impl Session {
    fn answer(&mut self, request: &Value) -> Result<String, String> {
        if let Some(client) = request["client"].as_str().filter(|client| !client.is_empty()) {
            // It says so itself, so rules go by the program instead.
            let client: String = client.chars().filter(|c| !c.is_control()).take(40).collect();
            self.agent.name = client;
        }
        self.hub.saw(&self.agent, true);
        if self.hub.state().status == Status::NotAllowed {
            return Err(format!(
                "{} doesn't have Accessibility permission yet. Ask the person to give it.",
                crate::NAME
            ));
        }
        let arguments = &request["arguments"];
        match request["tool"].as_str() {
            Some("list_apps") => Ok(self.list_apps()),
            Some("read_app") => self.read_app(arguments["app"].as_str().unwrap_or_default()),
            Some("press") => {
                let node = self.node(arguments)?;
                self.act(node, None)
            }
            Some("set_text") => {
                let text = arguments["text"].as_str().ok_or("The text is missing.")?.to_owned();
                let node = self.node(arguments)?;
                self.act(node, Some(text))
            }
            _ => Err("There's no such tool.".into()),
        }
    }

    fn node(&self, arguments: &Value) -> Result<Node, String> {
        let id = &arguments["element"];
        let id = id.as_u64().or_else(|| id.as_str()?.trim_start_matches('e').parse().ok());
        let node = id.and_then(|id| self.nodes.get(&id)).cloned();
        node.ok_or_else(|| "There's no such element. Read the app again.".into())
    }

    fn rule(&self, app: &Target) -> AppRule {
        self.hub.with_rules(|rules| rules.app(&app.id))
    }

    fn list_apps(&self) -> String {
        let lines = apps().into_iter().map(|app| {
            let rule = match self.rule(&app) {
                AppRule::Off => " (off limits)",
                AppRule::Ask => " (asks about every action)",
                AppRule::Risky | AppRule::Free => "",
            };
            format!("{} [{}]{rule}", app.name, app.id)
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    fn read_app(&mut self, wanted: &str) -> Result<String, String> {
        let is_it = |app: &Target| app.id == wanted || app.name.eq_ignore_ascii_case(wanted);
        // Also those without an icon in the Dock, such as menu bar apps.
        let app = apps().into_iter().find(is_it);
        let app = app.or_else(|| apps_with(|_| true).into_iter().find(is_it));
        let app = app.ok_or("There's no such app open. Use list_apps.")?;
        let is_off = self.rule(&app) == AppRule::Off
            || self.hub.with_rules(|rules| rules.agent(&self.agent.id))
                == seatbelt_core::AgentRule::Off;
        let did = "read what's on screen".to_owned();
        if is_off || self.hub.is_stopped() {
            let reason = if is_off { Reason::AppOff } else { Reason::Stopped };
            let sentence = reason.sentence();
            self.hub.record(&self.agent, &app, did, Outcome::Blocked, Some(reason), None);
            return Err(sentence);
        }
        Node::ask_to_describe(app.pid);
        self.nodes.clear();
        let mut lines = Vec::new();
        let mut rest = vec![(Node::app(app.pid), 0)];
        let mut seen = 0;
        let started = Instant::now();
        while let Some((node, depth)) = rest.pop() {
            seen += 1;
            let is_too_much = lines.len() >= MOST_ELEMENTS
                || seen > 5000
                || started.elapsed() > Duration::from_secs(8);
            if is_too_much {
                lines.push("… there is more that isn't shown.".to_owned());
                break;
            }
            let element = node.describe();
            let children = node.children().into_iter().rev().map(|child| (child, depth + 1));
            // The menu bar has hundreds of items that are closed.
            if element.role != "AXMenuBar" && depth < 60 {
                rest.extend(children);
            }
            let is_text = element.role.contains("Text") || element.role == "AXHeading";
            if element.role == "AXApplication" || !(element.is_button || is_text) {
                continue;
            }
            let value = match element.role.as_str() {
                _ if element.is_password => " (a password)".to_owned(),
                "AXTextField" | "AXTextArea" | "AXComboBox" => match node.value() {
                    Some(value) => format!(" = {:?}", value.chars().take(500).collect::<String>()),
                    None => " (empty)".to_owned(),
                },
                _ => String::new(),
            };
            let id = self.next;
            self.next += 1;
            self.nodes.insert(id, node);
            lines.push(format!("e{id} {} {:?}{value}", element.role, element.label));
        }
        self.hub.record(&self.agent, &app, did, Outcome::Passed, None, None);
        Ok(match lines.is_empty() {
            true => format!("{} doesn't describe anything on screen.", app.name),
            false => lines.join("\n"),
        })
    }

    /// Presses something, or puts text into it, if that is allowed.
    fn act(&mut self, node: Node, text: Option<String>) -> Result<String, String> {
        let app = process::target(node.pid().ok_or("It's gone. Read the app again.")?);
        let look = |node: &Node| {
            let element = node.describe();
            (element, node.dialog())
        };
        let before = look(&node);
        if before.0.role.is_empty() {
            return Err("It's gone. Read the app again.".into());
        }
        let on = name(Some(&before.0));
        let (wants, did, deed) = match &text {
            None => (
                format!("press {on}"),
                format!("pressed {on}"),
                Deed::Click(Some(before.0.clone())),
            ),
            Some(text) => {
                let count = text.chars().count();
                (
                    format!("put {count} characters into {on}"),
                    format!("put {count} characters into {on}"),
                    Deed::SetText(before.0.clone()),
                )
            }
        };
        let record = |outcome, reason: Option<Reason>, held| {
            self.hub.record(&self.agent, &app, did.clone(), outcome, reason, held);
        };
        let scene = Scene {
            agent: &self.agent.id,
            app: &app.id,
            is_own_app: app.pid == std::process::id() as i32,
            deed: &deed,
            dialog: before.1.as_ref(),
        };
        let mut verdict = self.hub.with_rules(|rules| judge(rules, scene));
        if self.hub.is_stopped() {
            verdict = Verdict::Refuse(Reason::Stopped);
        }
        let mut held = None;
        let mut why = None;
        match verdict {
            Verdict::Pass => {}
            Verdict::Refuse(reason) => {
                record(Outcome::Blocked, Some(reason.clone()), None);
                return Err(format!("Not done. {}", reason.sentence()));
            }
            Verdict::Ask(reason) => {
                let since = Instant::now();
                let (send, answers) = channel();
                let at = node
                    .frame()
                    .map(|(at, size)| (at.x + size.width / 2.0, at.y + size.height / 2.0));
                let reply = move |answer| _ = send.send(answer);
                self.hub.ask(&self.agent, &app, wants, reason.clone(), at, reply);
                let answer = answers.recv().unwrap_or(Answer::Nobody);
                held = Some(since.elapsed());
                if answer != Answer::Yes {
                    record(answer.outcome(), Some(reason), held);
                    return Err(match answer {
                        Answer::Nobody => "Not done. Nobody answered in time.".into(),
                        Answer::Stopped => "Not done. The person stopped all agents.".into(),
                        _ => "Not done. The person refused. Don't try it another way.".into(),
                    });
                }
                if look(&node) != before {
                    record(Outcome::Changed, Some(reason), held);
                    return Err("Not done. The screen changed. Read the app again.".into());
                }
                why = Some(reason);
            }
        }
        if self.hub.is_stopped() {
            record(Outcome::Blocked, Some(Reason::Stopped), held);
            return Err("Not done. The person stopped all agents.".into());
        }
        let result = match &text {
            None => node.press(),
            Some(text) => node.set_text(text),
        };
        let done = if why.is_some() { Outcome::Allowed } else { Outcome::Passed };
        record(if result.is_ok() { done } else { Outcome::Failed }, why, held);
        result.map(|()| "Done. Read the app again to see what changed.".into())
    }
}

/// The apps with windows, apart from this one.
pub fn apps() -> Vec<Target> {
    apps_with(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
}

fn apps_with(is_wanted: impl Fn(&NSRunningApplication) -> bool) -> Vec<Target> {
    let own = std::process::id() as i32;
    let running = NSWorkspace::sharedWorkspace().runningApplications();
    let mut apps: Vec<Target> = running
        .iter()
        .filter(|app| is_wanted(app))
        .map(|app| app.processIdentifier())
        .filter(|pid| *pid > 0 && *pid != own)
        .map(process::target)
        .collect();
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}
