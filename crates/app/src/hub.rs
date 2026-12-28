//! What the guard, the gateway and the windows share: the rules, the timeline, the open questions,
//! and whether everything is stopped.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use seatbelt_core::{AgentRule, AppRule, Entry, Outcome, Reason, Rules, Timeline};

use crate::NAME;
use crate::files::Files;
use crate::mac::process::{self, Agent, Target};

/// A question that waits longer than this counts as refused.
pub const PATIENCE: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// Nobody was there.
    Nobody,
    Stopped,
}

impl Answer {
    /// What the timeline says about it, if the answer wasn't yes.
    pub fn outcome(self) -> Outcome {
        match self {
            Answer::Yes => Outcome::Allowed,
            Answer::No => Outcome::Refused,
            Answer::Nobody => Outcome::Unanswered,
            Answer::Stopped => Outcome::Blocked,
        }
    }
}

/// Something an agent does, in words.
#[derive(Clone, Debug)]
pub struct Act {
    /// "click “Pay $49.00”"
    pub wants: String,
    /// "clicked “Pay $49.00”"
    pub did: String,
}

impl Act {
    pub fn new(wants: impl Into<String>, did: impl Into<String>) -> Act {
        Act { wants: wants.into(), did: did.into() }
    }

    fn told(&self, outcome: Outcome) -> String {
        if outcome.got_through() { self.did.clone() } else { format!("tried to {}", self.wants) }
    }
}

type Reply = Box<dyn FnOnce(Answer) + Send>;

/// Something that is held until the person answers.
#[derive(Clone, Debug)]
pub struct Question {
    pub id: u64,
    pub agent: Agent,
    pub app: Target,
    /// "click “Pay $49.00”"
    pub wants: String,
    pub reason: Reason,
    pub since: Instant,
    /// Where on the screen it is about, so that the question doesn't cover it.
    pub at: Option<(f64, f64)>,
}

/// An agent that was seen since the app opened, or that has a rule.
#[derive(Clone, Debug)]
pub struct Seen {
    pub agent: Agent,
    pub last: Instant,
    pub is_gateway: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// macOS hasn't given permission.
    NotAllowed,
    /// There is permission, but no tap.
    Failed,
    Watching,
}

pub struct State {
    pub status: Status,
    pub timeline: Timeline,
    pub questions: Vec<Question>,
    replies: BTreeMap<u64, Reply>,
    pub agents: BTreeMap<String, Seen>,
    /// Paused by the stop key.
    pub frozen: Vec<Agent>,
    /// Something to tell the person, such as a file that can't be written.
    pub trouble: Option<String>,
}

pub struct Hub {
    pub files: Files,
    rules: RwLock<Rules>,
    state: Mutex<State>,
    is_stopped: AtomicBool,
    next_id: AtomicU64,
    changed: async_channel::Sender<()>,
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64)
}

impl Hub {
    /// Also gives what tells the windows to draw again.
    pub fn new(files: Files) -> (Arc<Hub>, async_channel::Receiver<()>) {
        let (changed, on_change) = async_channel::bounded(1);
        let (rules, error) = files.load_rules();
        let trouble = error.map(|error| {
            format!(
                "The rules can't be read ({error}), so you'll be asked about everything. The old \
                 file is kept as rules.broken.json."
            )
        });
        // Whatever was paused when this app last quit in a hurry.
        for (pid, started) in files.load_frozen() {
            process::freeze(pid, started, false);
        }
        files.save_frozen(&[]);
        let state = State {
            status: Status::NotAllowed,
            timeline: files.load_timeline(),
            questions: Vec::new(),
            replies: BTreeMap::new(),
            agents: BTreeMap::new(),
            frozen: Vec::new(),
            trouble,
        };
        let hub = Hub {
            files,
            rules: RwLock::new(rules),
            state: Mutex::new(state),
            is_stopped: AtomicBool::new(false),
            next_id: AtomicU64::new(1),
            changed,
        };
        (Arc::new(hub), on_change)
    }

    pub fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn changed(&self) {
        // One waiting signal is enough.
        _ = self.changed.try_send(());
    }

    pub fn with_rules<T>(&self, read: impl FnOnce(&Rules) -> T) -> T {
        read(&self.rules.read().unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    fn change_rules(&self, change: impl FnOnce(&mut Rules)) {
        let rules = {
            let mut rules = self.rules.write().unwrap_or_else(|poisoned| poisoned.into_inner());
            change(&mut rules);
            rules.clone()
        };
        if let Err(error) = self.files.save_rules(&rules) {
            self.state().trouble = Some(format!("The rules can't be saved: {error}"));
        }
        self.changed();
    }

    pub fn set_app_rule(&self, id: &str, rule: AppRule) {
        self.change_rules(|rules| _ = rules.apps.insert(id.to_owned(), rule));
    }

    pub fn set_agent_rule(&self, id: &str, rule: AgentRule) {
        self.change_rules(|rules| _ = rules.agents.insert(id.to_owned(), rule));
    }

    pub fn set_status(&self, status: Status) {
        let before = std::mem::replace(&mut self.state().status, status);
        if before != status {
            self.changed();
        }
    }

    pub fn saw(&self, agent: &Agent, is_gateway: bool) {
        let seen = Seen { agent: agent.clone(), last: Instant::now(), is_gateway };
        if self.state().agents.insert(agent.id.clone(), seen).is_none() {
            self.changed();
        }
    }

    pub fn record(
        &self,
        agent: &Agent,
        app: &Target,
        act: &Act,
        outcome: Outcome,
        reason: Option<Reason>,
        held: Option<Duration>,
    ) {
        self.write(Entry {
            at: now_ms(),
            agent: agent.name.clone(),
            pid: agent.pid,
            app: app.name.clone(),
            what: act.told(outcome),
            outcome,
            reason,
            held_ms: held.map(|held| held.as_millis() as u64),
            count: 1,
        });
    }

    /// Records something about this app itself.
    pub fn note(&self, what: impl Into<String>) {
        self.write(Entry {
            at: now_ms(),
            agent: NAME.into(),
            pid: 0,
            app: String::new(),
            what: what.into(),
            outcome: Outcome::Note,
            reason: None,
            held_ms: None,
            count: 1,
        });
    }

    fn write(&self, entry: Entry) {
        let mut state = self.state();
        let lines = state.timeline.add(entry);
        self.append(&mut state, lines);
        drop(state);
        self.changed();
    }

    fn append(&self, state: &mut State, lines: Option<String>) {
        if let Some(lines) = lines
            && let Err(error) = self.files.append(&lines)
        {
            state.trouble = Some(format!("The timeline can't be written: {error}"));
        }
    }

    /// Writes down what has settled, and gives up on questions that nobody answers. Called now and
    /// then.
    pub fn tick(&self) {
        let mut state = self.state();
        let lines = state.timeline.settle(now_ms());
        self.append(&mut state, lines);
        let is_late = |question: &&Question| question.since.elapsed() > PATIENCE;
        let late: Vec<u64> = state.questions.iter().filter(is_late).map(|q| q.id).collect();
        drop(state);
        for id in late {
            self.answer(id, Answer::Nobody);
        }
    }

    pub fn clear_timeline(&self) {
        let mut state = self.state();
        state.timeline.clear();
        if let Err(error) = self.files.clear_timeline() {
            state.trouble = Some(format!("The timeline can't be cleared: {error}"));
        }
        drop(state);
        self.changed();
    }

    /// Asks the person. `reply` is called once, from whichever thread has the answer.
    pub fn ask(
        self: &Arc<Self>,
        agent: &Agent,
        app: &Target,
        wants: String,
        reason: Reason,
        at: Option<(f64, f64)>,
        reply: impl FnOnce(Answer) + Send + 'static,
    ) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (agent, app, since) = (agent.clone(), app.clone(), Instant::now());
        let mut state = self.state();
        // Looked at with the state locked, so that `stop` either sees this question or is seen here.
        if self.is_stopped() {
            drop(state);
            reply(Answer::Stopped);
            return;
        }
        state.questions.push(Question { id, agent, app, wants, reason, since, at });
        state.replies.insert(id, Box::new(reply));
        drop(state);
        self.changed();
        #[cfg(feature = "self-answering")]
        self.answer_by_itself(id);
    }

    /// Follows a list of answers in `SEATBELT_TEST_ANSWERS`, such as "yes,no,stop,wait".
    #[cfg(feature = "self-answering")]
    fn answer_by_itself(self: &Arc<Self>, id: u64) {
        static TAKEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let Ok(answers) = std::env::var("SEATBELT_TEST_ANSWERS") else { return };
        let taken = TAKEN.fetch_add(1, Ordering::Relaxed);
        let answer = match answers.split(',').nth(taken) {
            Some("yes") => Answer::Yes,
            Some("no") => Answer::No,
            Some("stop") => Answer::Stopped,
            _ => return,
        };
        let hub = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(700));
            if answer == Answer::Stopped {
                hub.stop();
                hub.finish_stopping();
            }
            hub.answer(id, answer);
        });
    }

    pub fn answer(&self, id: u64, answer: Answer) {
        let mut state = self.state();
        state.questions.retain(|question| question.id != id);
        let reply = state.replies.remove(&id);
        drop(state);
        if let Some(reply) = reply {
            reply(answer);
        }
        self.changed();
    }

    pub fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::SeqCst)
    }

    /// Stops all agents. The first part is done at once, so a tap can call this: from here on
    /// nothing gets through. `finish_stopping` does the rest.
    pub fn stop(&self) -> bool {
        !self.is_stopped.swap(true, Ordering::SeqCst)
    }

    /// Refuses what is held, and pauses the agents that have been simulating input, since they may
    /// also be pressing buttons in ways that can't be held.
    pub fn finish_stopping(&self) {
        const LATELY: Duration = Duration::from_secs(10 * 60);
        let open: Vec<u64> = self.state().questions.iter().map(|question| question.id).collect();
        for id in open {
            self.answer(id, Answer::Stopped);
        }
        let agents: Vec<Agent> = {
            let state = self.state();
            let lately = state.agents.values().filter(|seen| seen.last.elapsed() < LATELY);
            lately.filter(|seen| !seen.is_gateway).map(|seen| seen.agent.clone()).collect()
        };
        let mut frozen = Vec::new();
        for agent in agents {
            let is_trusted = self.with_rules(|rules| rules.agent(&agent.id)) == AgentRule::Trusted;
            // Pausing the terminal that this app was started from would pause this app too, sooner
            // or later.
            let is_ours = process::is_ancestor_of_this(agent.pid);
            if !is_trusted && !is_ours && process::freeze(agent.pid, agent.started, true) {
                frozen.push(agent);
            }
        }
        let processes: Vec<_> = frozen.iter().map(|agent| (agent.pid, agent.started)).collect();
        self.files.save_frozen(&processes);
        let names: Vec<_> = frozen.iter().map(|agent| agent.name.as_str()).collect();
        let paused = if names.is_empty() {
            String::new()
        } else {
            format!(", and paused {}", names.join(", "))
        };
        self.state().frozen = frozen;
        self.note(format!("stopped all agents{paused}"));
    }

    pub fn resume(&self) {
        let frozen = std::mem::take(&mut self.state().frozen);
        for agent in &frozen {
            process::freeze(agent.pid, agent.started, false);
        }
        self.files.save_frozen(&[]);
        if self.is_stopped.swap(false, Ordering::SeqCst) {
            self.note("let agents go on");
        }
    }

    /// Leaves nothing paused and nothing unwritten behind.
    pub fn quit(&self) {
        let open: Vec<u64> = self.state().questions.iter().map(|question| question.id).collect();
        if !open.is_empty() {
            for id in open {
                self.answer(id, Answer::Stopped);
            }
            // Time for the others to write down what was held.
            std::thread::sleep(Duration::from_millis(200));
        }
        self.resume();
        let mut state = self.state();
        let lines = state.timeline.close();
        self.append(&mut state, lines);
    }
}
