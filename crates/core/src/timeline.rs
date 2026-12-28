//! The record of what agents did, one JSON object per line. It never has typed text in it, only how
//! many keys there were.

use serde::{Deserialize, Serialize};

use crate::judge::Reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Let through without asking.
    Passed,
    /// You said yes.
    Allowed,
    /// You said no.
    Refused,
    /// A rule said no.
    Blocked,
    /// Nobody answered in time.
    Unanswered,
    /// You said yes, but by then something else was there.
    Changed,
    /// You said yes, but the app didn't take it.
    Failed,
    /// Something about this app itself, such as stopping the agents.
    Note,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Passed => "Let through",
            Outcome::Allowed => "You allowed it",
            Outcome::Refused => "You refused it",
            Outcome::Blocked => "Blocked",
            Outcome::Unanswered => "No answer, so refused",
            Outcome::Changed => "The screen changed, so not done",
            Outcome::Failed => "Allowed, but it didn’t work",
            Outcome::Note => "",
        }
    }

    pub fn got_through(self) -> bool {
        matches!(self, Outcome::Passed | Outcome::Allowed)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Milliseconds since 1970.
    pub at: u64,
    pub agent: String,
    /// The process, to tell two runs of an agent apart.
    pub pid: i32,
    pub app: String,
    /// Reads as a sentence after the agent's name: "clicked “Pay $49.00”", or "tried to click …" if
    /// it didn't get through.
    pub what: String,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    /// How long it was held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_ms: Option<u64>,
    /// How many of these in a row.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub count: u32,
}

fn one() -> u32 {
    1
}

fn is_one(count: &u32) -> bool {
    *count == 1
}

/// Entries closer together than this become one, if they're the same thing again.
const TOGETHER_MS: u64 = 3000;

/// The newest entries, oldest first.
#[derive(Debug, Default)]
pub struct Timeline {
    entries: Vec<Entry>,
    /// The last entry may still grow, and isn't in the file yet.
    is_open: bool,
}

/// How many entries are kept in memory. The file has all of them.
const MOST: usize = 2000;

impl Timeline {
    /// Reads the end of a file. Lines that make no sense are skipped, and counted.
    pub fn parse(text: &str) -> (Timeline, usize) {
        let lines = text.lines().filter(|line| !line.trim().is_empty());
        let mut broken = 0;
        let mut entries: Vec<Entry> = lines
            .filter_map(|line| serde_json::from_str(line).inspect_err(|_| broken += 1).ok())
            .collect();
        entries.drain(..entries.len().saturating_sub(MOST));
        (Timeline { entries, is_open: false }, broken)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Adds an entry. Gives the line that is ready for the file, if there is one.
    ///
    /// Only what was let through is merged, and it's written once it stops growing. All that was
    /// held or refused gives its line at once.
    pub fn add(&mut self, entry: Entry) -> Option<String> {
        if self.is_open
            && let Some(last) = self.entries.last_mut()
            && last.outcome == entry.outcome
            && (&last.agent, last.pid, &last.app, &last.what)
                == (&entry.agent, entry.pid, &entry.app, &entry.what)
            && entry.at.saturating_sub(last.at) < TOGETHER_MS
        {
            last.count += entry.count;
            last.at = entry.at;
            return None;
        }
        let before = self.close();
        let is_open = entry.outcome == Outcome::Passed;
        let line = (!is_open).then(|| line(&entry));
        self.entries.push(entry);
        self.is_open = is_open;
        if self.entries.len() > MOST {
            self.entries.remove(0);
        }
        match (before, line) {
            (Some(before), Some(line)) => Some(before + &line),
            (before, line) => before.or(line),
        }
    }

    /// Ends the entry that is still growing, if it has been quiet for long enough by `now`.
    pub fn settle(&mut self, now: u64) -> Option<String> {
        let last = self.entries.last()?;
        (now.saturating_sub(last.at) >= TOGETHER_MS).then(|| self.close()).flatten()
    }

    /// Ends the entry that is still growing.
    pub fn close(&mut self) -> Option<String> {
        std::mem::take(&mut self.is_open).then(|| self.entries.last().map(line)).flatten()
    }

    pub fn clear(&mut self) {
        *self = Timeline::default();
    }
}

fn line(entry: &Entry) -> String {
    serde_json::to_string(entry).expect("entries are plain data") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(at: u64, what: &str, outcome: Outcome) -> Entry {
        Entry {
            at,
            agent: "agent".into(),
            pid: 7,
            app: "Shop".into(),
            what: what.into(),
            outcome,
            reason: None,
            held_ms: None,
            count: 1,
        }
    }

    #[test]
    fn typing_becomes_one_entry() {
        let mut timeline = Timeline::default();
        for at in [0, 100, 200] {
            assert_eq!(timeline.add(entry(at, "typed", Outcome::Passed)), None);
        }
        assert_eq!(timeline.entries().len(), 1);
        assert_eq!(timeline.settle(300), None);
        let line = timeline.settle(5000).unwrap();
        assert!(line.contains("\"count\":3") && line.ends_with('\n'));
        assert_eq!(timeline.settle(9000), None);
        // It's in the file now, so it can't grow any more.
        timeline.add(entry(5100, "typed", Outcome::Passed));
        assert_eq!(timeline.entries().len(), 2);
    }

    #[test]
    fn decisions_are_written_at_once_and_never_merged() {
        let mut timeline = Timeline::default();
        timeline.add(entry(0, "typed", Outcome::Passed));
        let lines = timeline.add(entry(1, "clicked “Pay”", Outcome::Refused)).unwrap();
        assert_eq!(lines.lines().count(), 2);
        assert!(timeline.add(entry(2, "clicked “Pay”", Outcome::Refused)).is_some());
        assert_eq!(timeline.entries().len(), 3);
    }

    #[test]
    fn reads_what_it_wrote() {
        let mut timeline = Timeline::default();
        let paid = Entry {
            reason: Some(Reason::Label(crate::Risk::Pay, "pay".into())),
            held_ms: Some(1200),
            ..entry(5, "clicked “Pay”", Outcome::Allowed)
        };
        let line = timeline.add(paid.clone()).unwrap();
        let (read, broken) = Timeline::parse(&format!("{line}not json\n\n"));
        assert_eq!((read.entries(), broken), (&[paid][..], 1));
    }
}
