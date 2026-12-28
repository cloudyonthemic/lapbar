//! What the person chose. Kept as a small JSON file that can be read and edited by hand.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// What agents may do in an app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppRule {
    /// Nothing at all.
    Off,
    /// Every click and every stretch of typing needs a yes.
    Ask,
    /// Only what looks risky, or can't be read, needs a yes.
    #[default]
    Risky,
    /// Anything goes, unasked.
    Free,
}

/// How a program that simulates input is treated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRule {
    /// Nothing it does gets through.
    Off,
    /// Follows the rules of the app it is acting in.
    #[default]
    Guarded,
    /// One of your own tools, such as a window manager or a text expander. Left alone.
    Trusted,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// By bundle identifier.
    pub apps: BTreeMap<String, AppRule>,
    /// By the identifier the app gives an agent, which is mostly the path of its program.
    pub agents: BTreeMap<String, AgentRule>,
    /// The file couldn't be read. Until it's sorted out, there are questions about everything,
    /// because one of the lost rules may have said that an app is off limits.
    #[serde(skip)]
    pub are_lost: bool,
}

/// Apps that hold the keys to everything else are asked about from the start.
const ASK_FIRST: &[&str] = &[
    "com.apple.systempreferences",
    "com.apple.Passwords",
    "com.apple.keychainaccess",
    "com.1password.1password",
    "com.bitwarden.desktop",
];

/// In these, Return runs a command.
const TERMINALS: &[&str] = &[
    "com.apple.Terminal",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "dev.warp.Warp-Stable",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "com.github.wez.wezterm",
    "co.zeit.hyper",
];

/// In these, Return in a text field sends it.
const MESSENGERS: &[&str] = &[
    "com.apple.MobileSMS",
    "com.tinyspeck.slackmacgap",
    "net.whatsapp.WhatsApp",
    "ru.keepcoder.Telegram",
    "org.telegram.desktop",
    "com.hnc.Discord",
    "com.microsoft.teams2",
    "org.whispersystems.signal-desktop",
    "com.facebook.archon",
];

pub(crate) fn is_terminal(app: &str) -> bool {
    TERMINALS.contains(&app)
}

pub(crate) fn is_messenger(app: &str) -> bool {
    MESSENGERS.contains(&app)
}

impl Rules {
    pub fn app(&self, id: &str) -> AppRule {
        let asks = self.are_lost || ASK_FIRST.contains(&id);
        let first = if asks { AppRule::Ask } else { AppRule::default() };
        self.apps.get(id).copied().unwrap_or(first)
    }

    pub fn agent(&self, id: &str) -> AgentRule {
        self.agents.get(id).copied().unwrap_or_default()
    }

    /// Reads rules from a file's text. An unreadable file is an error and never a set of empty
    /// rules, which would quietly forget that an app is off limits.
    pub fn parse(json: &str) -> Result<Rules, String> {
        serde_json::from_str(json).map_err(|error| error.to_string())
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("rules are plain data")
    }
}

/// Whether a program is part of macOS rather than something that could be an agent. System Events
/// is not: it clicks and types on behalf of whichever script asks.
pub fn is_part_of_macos(path: &str) -> bool {
    let is_system = path.starts_with("/System/") || path.starts_with("/usr/libexec/");
    is_system && !path.contains("/System Events.app/") && !path.contains("/Automator")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_rules_in_json() {
        let mut rules = Rules::default();
        rules.apps.insert("com.apple.mail".into(), AppRule::Off);
        rules.agents.insert("/usr/local/bin/cliclick".into(), AgentRule::Trusted);
        assert_eq!(Rules::parse(&rules.to_json()), Ok(rules));
    }

    #[test]
    fn a_broken_file_is_an_error() {
        assert!(Rules::parse("{\"apps\": {\"com.apple.mail\": \"of\"}}").is_err());
        assert!(Rules::parse("").is_err());
        assert_eq!(Rules::parse("{}"), Ok(Rules::default()));
    }

    #[test]
    fn asks_about_everything_when_rules_are_lost() {
        let rules = Rules { are_lost: true, ..Rules::default() };
        assert_eq!(rules.app("com.apple.TextEdit"), AppRule::Ask);
    }

    #[test]
    fn asks_first_in_apps_with_keys() {
        assert_eq!(Rules::default().app("com.apple.systempreferences"), AppRule::Ask);
        assert_eq!(Rules::default().app("com.apple.TextEdit"), AppRule::Risky);
    }

    #[test]
    fn system_events_is_not_macos() {
        assert!(is_part_of_macos("/System/Library/CoreServices/Dock.app/Contents/MacOS/Dock"));
        assert!(!is_part_of_macos(
            "/System/Library/CoreServices/System Events.app/Contents/MacOS/System Events"
        ));
        assert!(!is_part_of_macos("/usr/bin/osascript"));
        assert!(!is_part_of_macos("/Users/me/System/agent"));
    }
}
