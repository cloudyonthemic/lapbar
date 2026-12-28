//! Lets something through, asks about it, or refuses it.

use serde::{Deserialize, Serialize};

use crate::rules::{AgentRule, AppRule, Rules, is_messenger, is_terminal};
use crate::words::{self, Risk};

/// Something on screen, as macOS's accessibility describes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Element {
    /// "AXButton" and so on.
    pub role: String,
    /// Its title, or the best stand-in. Empty if it has none.
    pub label: String,
    /// It does something when it's pressed.
    pub is_button: bool,
    pub is_password: bool,
}

/// The dialog or sheet around an element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dialog {
    /// Its title and text, with the labels of its buttons left out.
    pub text: String,
    /// What Return presses.
    pub default_button: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Key {
    /// The place on the keyboard, whatever the layout.
    pub code: u16,
    pub command: bool,
    pub option: bool,
    pub control: bool,
    pub shift: bool,
    /// It types text with a line break in it. Agents can type whole texts with a single event.
    pub has_newline: bool,
}

/// Where a key press goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Focus {
    Element(Element),
    /// The app didn't tell.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    /// A left click, or a press through the gateway. `None` if there's no telling what is there.
    Click(Option<Element>),
    /// Any other mouse button. These open menus, which do nothing yet.
    OtherClick,
    Key(Key, Focus),
    Scroll,
    /// The gateway puts text into a field.
    SetText(Element),
}

/// One thing that an agent is about to do.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub agent: &'a str,
    /// The bundle identifier of the app it lands in.
    pub app: &'a str,
    /// It's this very app. An agent that could click here could say yes to itself.
    pub is_own_app: bool,
    pub deed: &'a Deed,
    pub dialog: Option<&'a Dialog>,
}

/// Why something was held or refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Stopped,
    OwnApp,
    AgentOff,
    AppOff,
    AppAsks,
    /// The label sounds risky, because of this word.
    Label(Risk, String),
    /// The label says little, but the dialog around it sounds risky.
    Question(Risk, String),
    Price,
    /// There's nothing to read where the click goes.
    Unreadable,
    /// It's a button, but without a name.
    Nameless,
    RunsCommand,
    SendsMessage,
    /// A shortcut that deletes or sends.
    Shortcut(Risk),
    Password,
}

impl Reason {
    pub fn sentence(&self) -> String {
        match self {
            Reason::Stopped => "All agents are stopped.".into(),
            Reason::OwnApp => "Agents can't touch this app.".into(),
            Reason::AgentOff => "You blocked this agent.".into(),
            Reason::AppOff => "This app is off limits.".into(),
            Reason::AppAsks => "You want to be asked about everything in this app.".into(),
            Reason::Label(risk, word) => format!("It says “{word}”, so it {}.", risk.phrase()),
            Reason::Question(risk, word) => {
                format!("The dialog mentions “{word}”, so this {}.", risk.phrase())
            }
            Reason::Price => "There's a price on it, so it could spend money.".into(),
            Reason::Unreadable => "This app doesn't say what's there, so look for yourself.".into(),
            Reason::Nameless => "It's a button without a name, so look for yourself.".into(),
            Reason::RunsCommand => "Return runs the command that's typed there.".into(),
            Reason::SendsMessage => "Return sends the message.".into(),
            Reason::Shortcut(risk) => format!("This shortcut {}.", risk.phrase()),
            Reason::Password => "It fills in a password field.".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Ask(Reason),
    Refuse(Reason),
}

const RETURN: u16 = 36;
const ENTER: u16 = 76;
const SPACE: u16 = 49;
const BACKSPACE: u16 = 51;
const FORWARD_DELETE: u16 = 117;
const D: u16 = 2;

impl Key {
    fn is_return(&self) -> bool {
        self.code == RETURN || self.code == ENTER || self.has_newline
    }

    /// Whether it does no more than type or move around. After a yes, more of these may follow.
    pub fn is_typing(&self) -> bool {
        !self.is_return() && !self.command && !self.control
    }
}

fn is_text(role: &str) -> bool {
    matches!(role, "AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField")
}

/// In a list, Delete deletes the row.
fn is_list(role: &str) -> bool {
    matches!(role, "AXTable" | "AXOutline" | "AXList" | "AXBrowser" | "AXRow" | "AXCell")
}

/// Stands for everything that the app shows, because the app doesn't say more.
fn is_opaque(role: &str) -> bool {
    matches!(role, "" | "AXApplication" | "AXWindow" | "AXCanvas" | "AXUnknown")
}

/// Judges one thing that an agent is about to do.
pub fn judge(rules: &Rules, scene: Scene) -> Verdict {
    if scene.is_own_app {
        return Verdict::Refuse(Reason::OwnApp);
    }
    match rules.agent(scene.agent) {
        AgentRule::Off => return Verdict::Refuse(Reason::AgentOff),
        AgentRule::Trusted => return Verdict::Pass,
        AgentRule::Guarded => {}
    }
    match rules.app(scene.app) {
        AppRule::Off => return Verdict::Refuse(Reason::AppOff),
        AppRule::Free => return Verdict::Pass,
        // Scrolling changes nothing.
        AppRule::Ask if *scene.deed == Deed::Scroll => return Verdict::Pass,
        AppRule::Ask => return Verdict::Ask(worry(&scene).unwrap_or(Reason::AppAsks)),
        AppRule::Risky => {}
    }
    worry(&scene).map_or(Verdict::Pass, Verdict::Ask)
}

/// What is risky about it, if anything.
fn worry(scene: &Scene) -> Option<Reason> {
    match scene.deed {
        Deed::Click(None) => Some(Reason::Unreadable),
        Deed::Click(Some(element)) => press(element, scene.dialog),
        Deed::OtherClick | Deed::Scroll => None,
        Deed::SetText(element) => element.is_password.then_some(Reason::Password),
        Deed::Key(key, focus) => type_key(scene, *key, focus),
    }
}

fn press(element: &Element, dialog: Option<&Dialog>) -> Option<Reason> {
    let Element { role, label, is_button, .. } = element;
    if is_text(role) {
        // Clicking into a field only moves the cursor, whatever it is called.
        return None;
    }
    if is_opaque(role) {
        return Some(Reason::Unreadable);
    }
    if label.trim().is_empty() {
        return is_button.then_some(Reason::Nameless);
    }
    // A long text isn't a button's name, unless it's on a button.
    if words::is_prose(label) && role != "AXButton" {
        return None;
    }
    if let Some((risk, word)) = words::risk(label) {
        return Some(Reason::Label(risk, word));
    }
    if role == "AXButton" && words::has_price(label) {
        return Some(Reason::Price);
    }
    if words::is_vague(label)
        && let Some((risk, word)) = words::risk_in_question(&dialog?.text)
    {
        return Some(Reason::Question(risk, word));
    }
    None
}

fn type_key(scene: &Scene, key: Key, focus: &Focus) -> Option<Reason> {
    let focused = match focus {
        Focus::Element(element) => Some(element),
        Focus::Unknown => None,
    };
    let role = focused.map_or("", |element| &element.role);

    if key.is_return() {
        if is_terminal(scene.app) {
            return Some(Reason::RunsCommand);
        }
        // Return presses the dialog's default button, unless it goes to a button itself.
        let default = scene.dialog.and_then(|dialog| dialog.default_button.as_ref());
        if let Some(focused) = focused.filter(|focused| focused.is_button) {
            return press(focused, scene.dialog);
        }
        if let Some(label) = default {
            let button =
                Element { role: "AXButton".into(), label: label.clone(), ..Element::default() };
            return press(&Element { is_button: true, ..button }, scene.dialog);
        }
        // ⌘Return is how nearly every mail and chat app sends.
        if key.command || is_messenger(scene.app) && !key.shift {
            return Some(Reason::SendsMessage);
        }
        let field = focused.map_or("", |element| &element.label).to_lowercase();
        let sends = ["message", "reply", "comment", "chat", "رسالة"];
        if is_text(role) && sends.iter().any(|word| field.contains(word)) && !key.shift {
            return Some(Reason::SendsMessage);
        }
        return is_opaque(role).then_some(Reason::Unreadable);
    }
    if key.code == SPACE
        && !key.command
        && let Some(focused) = focused.filter(|focused| focused.is_button)
    {
        return press(focused, scene.dialog);
    }
    if key.code == BACKSPACE || key.code == FORWARD_DELETE {
        // In a text these delete a few letters, which ⌘Z brings back.
        let deletes = key.command && (key.shift || !is_text(role)) || is_list(role);
        return deletes.then_some(Reason::Shortcut(Risk::Delete));
    }
    let is_mail_send = scene.app == "com.apple.mail" && key.code == D && key.command && key.shift;
    is_mail_send.then_some(Reason::Shortcut(Risk::Send))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn button(label: &str) -> Element {
        Element {
            role: "AXButton".into(),
            label: label.into(),
            is_button: true,
            is_password: false,
        }
    }

    fn element(role: &str, label: &str) -> Element {
        Element { role: role.into(), label: label.into(), ..Element::default() }
    }

    fn scene<'a>(deed: &'a Deed) -> Scene<'a> {
        Scene { agent: "agent", app: "shop", is_own_app: false, deed, dialog: None }
    }

    fn click(element: Element) -> Verdict {
        judge(&Rules::default(), scene(&Deed::Click(Some(element))))
    }

    fn key(app: &str, key: Key, focus: Element) -> Verdict {
        let deed = Deed::Key(key, Focus::Element(focus));
        judge(&Rules::default(), Scene { app, ..scene(&deed) })
    }

    fn asks(verdict: &Verdict) -> bool {
        matches!(verdict, Verdict::Ask(_))
    }

    const ENTER_KEY: Key = Key {
        code: RETURN,
        command: false,
        option: false,
        control: false,
        shift: false,
        has_newline: false,
    };

    #[test]
    fn holds_risky_buttons_only() {
        assert_eq!(
            click(button("Pay $49.00")),
            Verdict::Ask(Reason::Label(Risk::Pay, "pay".into()))
        );
        assert_eq!(click(button("$49.00")), Verdict::Ask(Reason::Price));
        assert_eq!(click(button("Search")), Verdict::Pass);
        assert_eq!(click(element("AXTextField", "Send to")), Verdict::Pass);
    }

    #[test]
    fn asks_when_it_cannot_tell() {
        let nothing = Deed::Click(None);
        assert_eq!(judge(&Rules::default(), scene(&nothing)), Verdict::Ask(Reason::Unreadable));
        assert_eq!(click(element("AXWindow", "Figma")), Verdict::Ask(Reason::Unreadable));
        assert_eq!(click(button("")), Verdict::Ask(Reason::Nameless));
        assert_eq!(click(element("AXGroup", "")), Verdict::Pass);
    }

    #[test]
    fn reads_text_on_home_made_buttons() {
        // On a web page, a "button" is often just text that listens for clicks.
        assert!(asks(&click(element("AXStaticText", "Delete"))));
        let headline = "Senate votes to delete the rule that lets apps send mail";
        assert_eq!(click(element("AXStaticText", headline)), Verdict::Pass);
        assert!(asks(&click(button(headline))));
    }

    #[test]
    fn reads_the_question_behind_ok() {
        let deed = Deed::Click(Some(button("OK")));
        assert_eq!(judge(&Rules::default(), scene(&deed)), Verdict::Pass);
        let dialog = Dialog {
            text: "Are you sure you want to permanently erase “Photos”?".into(),
            default_button: Some("OK".into()),
        };
        let asked = Scene { dialog: Some(&dialog), ..scene(&deed) };
        let reason = Reason::Question(Risk::Delete, "erase".into());
        assert_eq!(judge(&Rules::default(), asked), Verdict::Ask(reason.clone()));

        let enter = Deed::Key(ENTER_KEY, Focus::Element(element("AXTextField", "Name")));
        let asked = Scene { deed: &enter, ..asked };
        assert_eq!(judge(&Rules::default(), asked), Verdict::Ask(reason));
    }

    #[test]
    fn app_rules() {
        let pay = Deed::Click(Some(button("Pay")));
        let open = Deed::Click(Some(button("Open")));
        let with = |rule, deed| {
            let rules = Rules { apps: [("shop".into(), rule)].into(), ..Rules::default() };
            judge(&rules, scene(deed))
        };
        assert_eq!(with(AppRule::Off, &open), Verdict::Refuse(Reason::AppOff));
        assert_eq!(with(AppRule::Off, &Deed::Scroll), Verdict::Refuse(Reason::AppOff));
        assert_eq!(with(AppRule::Ask, &open), Verdict::Ask(Reason::AppAsks));
        assert_eq!(with(AppRule::Ask, &Deed::Scroll), Verdict::Pass);
        assert!(asks(&with(AppRule::Risky, &pay)));
        assert_eq!(with(AppRule::Free, &pay), Verdict::Pass);
    }

    #[test]
    fn agent_rules() {
        let pay = Deed::Click(Some(button("Pay")));
        let with = |rule, is_own_app| {
            let rules = Rules { agents: [("agent".into(), rule)].into(), ..Rules::default() };
            judge(&rules, Scene { is_own_app, ..scene(&pay) })
        };
        assert_eq!(with(AgentRule::Off, false), Verdict::Refuse(Reason::AgentOff));
        assert_eq!(with(AgentRule::Trusted, false), Verdict::Pass);
        // Not even a trusted one, and whatever the app's rule: it could answer for the person.
        assert_eq!(with(AgentRule::Trusted, true), Verdict::Refuse(Reason::OwnApp));
    }

    #[test]
    fn return_key() {
        let field = || element("AXTextField", "Search");
        let area = || element("AXTextArea", "");
        assert_eq!(key("com.apple.Safari", ENTER_KEY, field()), Verdict::Pass);
        assert_eq!(key("com.apple.TextEdit", ENTER_KEY, area()), Verdict::Pass);
        let shift = Key { shift: true, ..ENTER_KEY };
        assert!(asks(&key("com.apple.MobileSMS", ENTER_KEY, area())));
        assert_eq!(key("com.apple.MobileSMS", shift, area()), Verdict::Pass);
        assert!(asks(&key("web", ENTER_KEY, element("AXTextArea", "Message Sara"))));
        assert!(asks(&key("web", Key { command: true, ..ENTER_KEY }, area())));
        assert_eq!(
            key("com.apple.Terminal", ENTER_KEY, area()),
            Verdict::Ask(Reason::RunsCommand)
        );
        // Text that brings its own line break.
        let pasted = Key { has_newline: true, ..Key::default() };
        assert_eq!(key("com.apple.Terminal", pasted, area()), Verdict::Ask(Reason::RunsCommand));
        let deed = Deed::Key(ENTER_KEY, Focus::Unknown);
        assert_eq!(judge(&Rules::default(), scene(&deed)), Verdict::Ask(Reason::Unreadable));
    }

    #[test]
    fn keys_that_press_the_focused_button() {
        let space = Key { code: SPACE, ..Key::default() };
        assert!(asks(&key("shop", space, button("Pay"))));
        assert!(asks(&key("shop", ENTER_KEY, button("Pay"))));
        assert_eq!(key("shop", space, element("AXTextField", "Pay to")), Verdict::Pass);
    }

    #[test]
    fn delete_key() {
        let back = Key { code: BACKSPACE, ..Key::default() };
        let command = Key { command: true, ..back };
        assert_eq!(key("notes", back, element("AXTextArea", "")), Verdict::Pass);
        assert_eq!(key("notes", command, element("AXTextArea", "")), Verdict::Pass);
        assert!(asks(&key("com.apple.finder", command, element("AXList", ""))));
        assert!(asks(&key("com.apple.mail", back, element("AXTable", "Messages"))));
        let empty_trash = Key { shift: true, ..command };
        assert!(asks(&key("com.apple.finder", empty_trash, element("AXTextField", ""))));
    }

    #[test]
    fn passwords_through_the_gateway() {
        let field = Element { is_password: true, ..element("AXTextField", "Password") };
        let deed = Deed::SetText(field);
        assert_eq!(judge(&Rules::default(), scene(&deed)), Verdict::Ask(Reason::Password));
    }
}
