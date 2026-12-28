//! What is on screen, as apps describe it to accessibility tools.

use std::cell::Cell;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use objc2_application_services::{
    AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions, AXUIElement, AXValue, AXValueType,
    kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType, CGPoint, CGSize,
};
use seatbelt_core::{Dialog, Element};

/// Whether macOS lets this app hold input and read the screen.
pub fn is_allowed() -> bool {
    // SAFETY: plain call.
    unsafe { AXIsProcessTrusted() }
}

/// Has macOS ask the person, which also puts this app in the list in System Settings.
pub fn ask_permission() {
    // SAFETY: the option takes a boolean.
    unsafe {
        let yes = CFBoolean::new(true);
        let options = CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[yes]);
        AXIsProcessTrustedWithOptions(Some(options.as_opaque()));
    }
}

/// How long an app may take to answer before it counts as not answering.
const PATIENCE: f32 = 0.35;

thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static IS_LATE: Cell<bool> = const { Cell::new(false) };
}

/// Runs something that reads the screen, for no longer than about `time`. After that, everything it
/// still wants to know comes back empty. Also tells whether it was complete.
pub fn within<T>(time: Duration, look: impl FnOnce() -> T) -> (T, bool) {
    DEADLINE.set(Some(Instant::now() + time));
    IS_LATE.set(false);
    let result = look();
    DEADLINE.set(None);
    (result, !IS_LATE.get())
}

fn is_late() -> bool {
    let is_late = DEADLINE.get().is_some_and(|deadline| Instant::now() > deadline);
    if is_late {
        IS_LATE.set(true);
    }
    is_late
}

/// One app that hangs would otherwise cost this much for every question.
fn note_timeout(error: AXError) {
    if error == AXError::CannotComplete && DEADLINE.get().is_some() {
        DEADLINE.set(Some(Instant::now()));
        IS_LATE.set(true);
    }
}

pub fn set_up() {
    // SAFETY: on the system-wide element, this sets the default for all others.
    unsafe { AXUIElement::new_system_wide().set_messaging_timeout(PATIENCE) };
}

#[derive(Clone)]
pub struct Node(CFRetained<AXUIElement>);

// SAFETY: a node is a reference to something in another process. Using one is a message to that
// process, which works from any thread.
unsafe impl Send for Node {}

const BUTTONS: &[&str] = &[
    "AXButton",
    "AXLink",
    "AXMenuItem",
    "AXMenuBarItem",
    "AXMenuButton",
    "AXPopUpButton",
    "AXRadioButton",
    "AXCheckBox",
    "AXDisclosureTriangle",
    "AXDockItem",
];
const TEXTS: &[&str] = &["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField"];
/// Nothing above these is what a click is about.
const FRAMES: &[&str] =
    &["AXWindow", "AXSheet", "AXWebArea", "AXApplication", "AXMenu", "AXMenuBar", "AXToolbar"];

impl Node {
    pub fn app(pid: i32) -> Node {
        // SAFETY: any number is fine. If there's no such process, asking it things fails.
        Node(unsafe { AXUIElement::new_application(pid) })
    }

    /// What is at a point of the screen, in that app or in whichever is on top there.
    pub fn at(point: CGPoint, app: Option<i32>) -> Option<Node> {
        let mut found = std::ptr::null();
        // SAFETY: on success, `found` is an element that is ours to release.
        unsafe {
            let from = match app {
                Some(pid) => AXUIElement::new_application(pid),
                None => AXUIElement::new_system_wide(),
            };
            let (x, y) = (point.x as f32, point.y as f32);
            let error = from.copy_element_at_position(x, y, NonNull::from(&mut found));
            if error != AXError::Success {
                return None;
            }
            NonNull::new(found.cast_mut()).map(|found| Node(CFRetained::from_raw(found)))
        }
    }

    pub fn pid(&self) -> Option<i32> {
        let mut pid = 0;
        // SAFETY: `pid` is only written to.
        let error = unsafe { self.0.pid(NonNull::from(&mut pid)) };
        (error == AXError::Success).then_some(pid)
    }

    fn get(&self, name: &'static str) -> Option<CFRetained<CFType>> {
        if is_late() {
            return None;
        }
        let mut value = std::ptr::null();
        // SAFETY: on success, `value` is ours to release.
        unsafe {
            let name = CFString::from_static_str(name);
            let error = self.0.copy_attribute_value(&name, NonNull::from(&mut value));
            if error != AXError::Success {
                note_timeout(error);
                return None;
            }
            NonNull::new(value.cast_mut()).map(|value| CFRetained::from_raw(value))
        }
    }

    fn string(&self, name: &'static str) -> Option<String> {
        let value = self.get(name)?.downcast::<CFString>().ok()?.to_string();
        Some(value.trim().to_owned()).filter(|value| !value.is_empty())
    }

    pub fn node(&self, name: &'static str) -> Option<Node> {
        self.get(name)?.downcast::<AXUIElement>().ok().map(Node)
    }

    fn is_true(&self, name: &'static str) -> bool {
        self.get(name)
            .and_then(|value| value.downcast::<CFBoolean>().ok())
            .is_some_and(|value| value.as_bool())
    }

    pub fn children(&self) -> Vec<Node> {
        let Some(value) = self.get("AXChildren") else { return Vec::new() };
        let Ok(array) = value.downcast::<CFArray>() else { return Vec::new() };
        // SAFETY: the array holds Core Foundation objects, and each is checked to be an element.
        let array = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(array) };
        array.iter().filter_map(|child| child.downcast::<AXUIElement>().ok()).map(Node).collect()
    }

    pub fn role(&self) -> String {
        self.string("AXRole").unwrap_or_default()
    }

    fn can_press(&self) -> bool {
        if is_late() {
            return false;
        }
        let mut names = std::ptr::null();
        // SAFETY: on success, `names` is an array of strings that is ours to release.
        unsafe {
            if self.0.copy_action_names(NonNull::from(&mut names)) != AXError::Success {
                return false;
            }
            let Some(names) = NonNull::new(names.cast_mut()) else { return false };
            let names = CFRetained::from_raw(names);
            let names = CFRetained::cast_unchecked::<CFArray<CFString>>(names);
            names.iter().any(|name| name.to_string() == "AXPress")
        }
    }

    /// Presses it, without the mouse.
    pub fn press(&self) -> Result<(), String> {
        // SAFETY: plain call with a valid string.
        match unsafe { self.0.perform_action(&CFString::from_static_str("AXPress")) } {
            // An app that opens a dialog often answers only once that is closed.
            AXError::Success | AXError::CannotComplete => Ok(()),
            AXError::ActionUnsupported => Err("It can't be pressed.".into()),
            AXError::InvalidUIElement => Err("It's gone.".into()),
            error => Err(format!("macOS says no (error {}).", error.0)),
        }
    }

    pub fn set_text(&self, text: &str) -> Result<(), String> {
        let name = CFString::from_static_str("AXValue");
        // SAFETY: a string is what the value of a text field is.
        match unsafe { self.0.set_attribute_value(&name, &CFString::from_str(text)) } {
            AXError::Success => Ok(()),
            AXError::InvalidUIElement => Err("It's gone.".into()),
            error => Err(format!("It doesn't take text this way (error {}).", error.0)),
        }
    }

    /// Asks apps that are made with Electron to describe what they show. They don't unless told.
    /// Tells whether the app took it.
    pub fn ask_to_describe(pid: i32) -> bool {
        let name = CFString::from_static_str("AXManualAccessibility");
        // SAFETY: apps that don't know this attribute answer with an error.
        unsafe {
            let app = AXUIElement::new_application(pid);
            app.set_attribute_value(&name, CFBoolean::new(true)) == AXError::Success
        }
    }

    /// The button or field that a click here is about: the text on a button belongs to the button.
    pub fn meant(self) -> Node {
        let mut node = self.clone();
        for _ in 0..6 {
            let role = node.role();
            if FRAMES.contains(&role.as_str()) {
                return self;
            }
            let is_it = BUTTONS.contains(&role.as_str()) || TEXTS.contains(&role.as_str());
            if is_it || node.can_press() {
                return node;
            }
            let Some(parent) = node.node("AXParent") else { return self };
            node = parent;
        }
        self
    }

    fn label(&self, role: &str) -> String {
        let named = match self.string("AXSubrole").as_deref() {
            Some("AXCloseButton") => Some("Close window"),
            Some("AXMinimizeButton") => Some("Minimise window"),
            Some("AXZoomButton" | "AXFullScreenButton") => Some("Zoom window"),
            Some("AXIncrementArrow" | "AXDecrementArrow") => Some("Scroll arrow"),
            Some("AXIncrementPage" | "AXDecrementPage") => Some("Scroll bar"),
            Some("AXToolbarButton") => None,
            _ => None,
        };
        if let Some(name) = named {
            return name.into();
        }
        if role == "AXDisclosureTriangle" {
            return "Show or hide".into();
        }
        let from_other = || {
            let title = self.node("AXTitleUIElement")?;
            title.string("AXValue").or_else(|| title.string("AXTitle"))
        };
        let text = || (role == "AXStaticText").then(|| self.string("AXValue")).flatten();
        // On web pages, a plain box with a word in it is often a button.
        let word = || {
            let text = (role == "AXGroup").then(|| self.text(4))?;
            Some(text).filter(|text| (1..=4).contains(&text.split_whitespace().count()))
        };
        self.string("AXTitle")
            .or_else(|| self.string("AXDescription"))
            .or_else(text)
            .or_else(word)
            .or_else(from_other)
            .or_else(|| self.string("AXPlaceholderValue"))
            .or_else(|| BUTTONS.contains(&role).then(|| self.text(12)).filter(|s| !s.is_empty()))
            .or_else(|| self.string("AXHelp"))
            .unwrap_or_default()
    }

    pub fn describe(&self) -> Element {
        let role = self.role();
        let is_text = TEXTS.contains(&role.as_str());
        let is_frame = FRAMES.contains(&role.as_str());
        let is_button =
            BUTTONS.contains(&role.as_str()) || !is_text && !is_frame && self.can_press();
        Element {
            label: self.label(&role),
            is_button,
            is_password: self.string("AXSubrole").as_deref() == Some("AXSecureTextField"),
            role,
        }
    }

    /// The texts in it, looking at no more than so many nodes. Leaves out the names of buttons.
    fn text(&self, most: usize) -> String {
        let mut texts: Vec<String> = Vec::new();
        let mut rest = self.children();
        rest.reverse();
        let mut seen = 0;
        while let Some(node) = rest.pop() {
            seen += 1;
            if seen > most {
                break;
            }
            let role = node.role();
            if role == "AXStaticText" || role == "AXHeading" {
                texts.extend(node.string("AXValue").or_else(|| node.string("AXTitle")));
            } else if !BUTTONS.contains(&role.as_str()) && !TEXTS.contains(&role.as_str()) {
                rest.extend(node.children().into_iter().rev());
            }
        }
        texts.join(" ")
    }

    /// The dialog that this is in. Also given for a window that isn't one, if Return presses a
    /// button there.
    pub fn dialog(&self) -> Option<Dialog> {
        let mut node = self.clone();
        for _ in 0..40 {
            let role = node.role();
            let subrole = node.string("AXSubrole").unwrap_or_default();
            let is_dialog = role == "AXSheet"
                || subrole.ends_with("Dialog")
                || role == "AXWindow" && node.is_true("AXModal");
            if is_dialog || role == "AXWindow" {
                let button = node.node("AXDefaultButton");
                let default_button = button.map(|button| button.label("AXButton"));
                let title = node.string("AXTitle").unwrap_or_default();
                let text = is_dialog.then(|| format!("{title} {}", node.text(150)));
                let is_worth_it = is_dialog || default_button.is_some();
                return is_worth_it
                    .then(|| Dialog { text: text.unwrap_or_default(), default_button });
            }
            node = node.node("AXParent")?;
        }
        None
    }

    /// Where it is on the screen.
    pub fn frame(&self) -> Option<(CGPoint, CGSize)> {
        let at = self.get("AXPosition")?.downcast::<AXValue>().ok()?;
        let size = self.get("AXSize")?.downcast::<AXValue>().ok()?;
        let mut frame = (CGPoint::ZERO, CGSize::ZERO);
        // SAFETY: the types and the places to write to belong together. A value of another type
        // gives false.
        let is_filled = unsafe {
            at.value(AXValueType::CGPoint, NonNull::from(&mut frame.0).cast())
                && size.value(AXValueType::CGSize, NonNull::from(&mut frame.1).cast())
        };
        is_filled.then_some(frame)
    }

    pub fn value(&self) -> Option<String> {
        self.string("AXValue")
    }
}
