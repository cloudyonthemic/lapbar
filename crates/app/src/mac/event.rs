//! Simulated and real input events.

use objc2_app_kit::{NSApplication, NSEventType};
use objc2_core_foundation::{CFRetained, CGPoint};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventType,
};
use objc2_foundation::MainThreadMarker;
use seatbelt_core::gate::Held;
use seatbelt_core::{Key, Part};

/// Where a tap caught an event, which is where it has to go on from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On its way to whichever app is in front or under the pointer.
    Session,
    /// Sent straight to one process.
    Process,
}

const CLOCK_UPTIME_RAW: u32 = 8;

unsafe extern "C" {
    /// From time.h. The clock that event timestamps use.
    fn clock_gettime_nsec_np(clock: u32) -> u64;
}

pub struct Event(CFRetained<CGEvent>);

// SAFETY: events are plain values once they're copied, and each copy is used by one thread at a time.
unsafe impl Send for Event {}

/// Who sent it. 0 is the hardware. macOS fills this in, and an ordinary event keeps it whatever its
/// sender writes there. It can be forged all the same, by changing a copy of an event that a tap
/// caught: see `docs/experiments/input-routes`. No agent is known to do that.
pub fn sender(event: &CGEvent) -> i32 {
    CGEvent::integer_value_field(Some(event), CGEventField::EventSourceUnixProcessID) as i32
}

/// ⌃⌥⌘ and the full stop key, wherever that is in the layout.
pub fn is_stop_shortcut(event: &CGEvent) -> bool {
    const FULL_STOP: i64 = 47;
    let all = CGEventFlags::MaskControl | CGEventFlags::MaskAlternate | CGEventFlags::MaskCommand;
    CGEvent::integer_value_field(Some(event), CGEventField::KeyboardEventKeycode) == FULL_STOP
        && CGEvent::flags(Some(event)).contains(all)
}

/// Whether what the app is handling right now is a real click, rather than one that a program
/// simulated, or an accessibility action, which comes with no event at all.
pub fn is_real_click() -> bool {
    // Shows the test that a click would have counted if it weren't for the check.
    #[cfg(feature = "self-answering")]
    if std::env::var_os("SEATBELT_TEST_ANY_CLICK").is_some() {
        return true;
    }
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let Some(event) = NSApplication::sharedApplication(mtm).currentEvent() else { return false };
    if event.r#type() != NSEventType::LeftMouseUp {
        return false;
    }
    // `currentEvent` stays around until the next one, so an old click must not count.
    let age = objc2_foundation::NSProcessInfo::processInfo().systemUptime() - event.timestamp();
    event.CGEvent().is_some_and(|event| sender(&event) == 0) && (-0.5..0.5).contains(&age)
}

impl Event {
    /// A copy of an event that a tap was given.
    pub fn copy(event: &CGEvent) -> Option<Event> {
        CGEvent::new_copy(Some(event)).map(Event)
    }

    fn field(&self, field: CGEventField) -> i64 {
        CGEvent::integer_value_field(Some(&self.0), field)
    }

    pub fn kind(&self) -> CGEventType {
        CGEvent::r#type(Some(&self.0))
    }

    pub fn point(&self) -> CGPoint {
        CGEvent::location(Some(&self.0))
    }

    /// The process it goes to. For keys that's the app in front.
    pub fn goes_to(&self) -> i32 {
        self.field(CGEventField::EventTargetUnixProcessID) as i32
    }

    pub fn part(&self) -> Part {
        let button = || Held::Button(self.field(CGEventField::MouseEventButtonNumber) as u8);
        let key = || Held::Key(self.field(CGEventField::KeyboardEventKeycode) as u16);
        match self.kind() {
            CGEventType::LeftMouseDown
            | CGEventType::RightMouseDown
            | CGEventType::OtherMouseDown => Part::Down(button()),
            CGEventType::LeftMouseUp | CGEventType::RightMouseUp | CGEventType::OtherMouseUp => {
                Part::Up(button())
            }
            CGEventType::LeftMouseDragged
            | CGEventType::RightMouseDragged
            | CGEventType::OtherMouseDragged => Part::Drag,
            CGEventType::KeyDown => Part::Down(key()),
            CGEventType::KeyUp => Part::Up(key()),
            _ => Part::Single,
        }
    }

    fn text(&self) -> String {
        let mut units = [0u16; 512];
        let mut length = 0;
        // SAFETY: the buffer is as long as it says.
        unsafe {
            let most = units.len() as _;
            CGEvent::keyboard_get_unicode_string(
                Some(&self.0),
                most,
                &mut length,
                units.as_mut_ptr(),
            );
        }
        String::from_utf16_lossy(&units[..(length as usize).min(units.len())])
    }

    pub fn key(&self) -> Key {
        let flags = CGEvent::flags(Some(&self.0));
        Key {
            code: self.field(CGEventField::KeyboardEventKeycode) as u16,
            command: flags.contains(CGEventFlags::MaskCommand),
            option: flags.contains(CGEventFlags::MaskAlternate),
            control: flags.contains(CGEventFlags::MaskControl),
            shift: flags.contains(CGEventFlags::MaskShift),
            has_newline: self.text().contains(['\n', '\r']),
        }
    }

    /// What was pressed, for the timeline. Plain typing is only "typed": it could be a password.
    pub fn key_name(&self) -> String {
        let key = self.key();
        let name = match key.code {
            36 | 76 => "Return".to_owned(),
            48 => "Tab".to_owned(),
            49 if key.command || key.control => "Space".to_owned(),
            51 => "Delete".to_owned(),
            53 => "Escape".to_owned(),
            117 => "Forward Delete".to_owned(),
            123..=126 => "an arrow key".to_owned(),
            _ if key.has_newline => return "typed text with a line break".to_owned(),
            _ if key.command || key.control => {
                self.text().trim().to_uppercase().chars().take(1).collect()
            }
            _ => return "typed".to_owned(),
        };
        let marks = [(key.control, "⌃"), (key.option, "⌥"), (key.shift, "⇧"), (key.command, "⌘")];
        let marks: String =
            marks.iter().filter(|(is_down, _)| *is_down).map(|(_, mark)| *mark).collect();
        format!("pressed {marks}{name}")
    }

    /// Makes this app the sender. A copy of a caught event keeps its sender, even when someone else
    /// posts it. Some agents know their own events by the source's number, so that stays.
    fn take_over(&self) {
        let mark = self.field(CGEventField::EventSourceUserData);
        let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
        CGEvent::set_source(Some(&self.0), source.as_deref());
        CGEvent::set_integer_value_field(Some(&self.0), CGEventField::EventSourceUserData, mark);
    }

    /// Sends it on. It carries this app's process ID from here, which is how the taps know to leave
    /// it alone.
    pub fn send(&self, place: Place) {
        self.take_over();
        if sender(&self.0) != std::process::id() as i32 {
            // The taps would take it for the agent's again, and again.
            return;
        }
        // Apps tell double clicks by the time, and this may have been held for a minute.
        // SAFETY: plain system call.
        let now = unsafe { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) };
        CGEvent::set_timestamp(Some(&self.0), now);
        match place {
            Place::Session => CGEvent::post(CGEventTapLocation::SessionEventTap, Some(&self.0)),
            Place::Process => CGEvent::post_to_pid(self.goes_to(), Some(&self.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made in memory only. Nothing is posted.
    fn key(code: u16, flags: CGEventFlags) -> Event {
        let event = CGEvent::new_keyboard_event(None, code, true).unwrap();
        CGEvent::set_flags(Some(&event), flags);
        Event(event)
    }

    #[test]
    fn stop_shortcut() {
        let all =
            CGEventFlags::MaskControl | CGEventFlags::MaskAlternate | CGEventFlags::MaskCommand;
        assert!(is_stop_shortcut(&key(47, all).0));
        assert!(!is_stop_shortcut(&key(47, CGEventFlags::MaskCommand).0));
        assert!(!is_stop_shortcut(&key(46, all).0));
    }

    #[test]
    fn never_names_what_was_typed() {
        assert_eq!(key(0, CGEventFlags::empty()).key_name(), "typed");
        assert_eq!(key(0, CGEventFlags::MaskShift).key_name(), "typed");
        assert_eq!(key(51, CGEventFlags::MaskCommand).key_name(), "pressed ⌘Delete");
        assert_eq!(key(36, CGEventFlags::empty()).key_name(), "pressed Return");
    }

    #[test]
    fn a_replayed_event_is_this_app_s_own() {
        let event = key(0, CGEventFlags::empty());
        let own = std::process::id() as i64;
        CGEvent::set_integer_value_field(Some(&event.0), CGEventField::EventSourceUserData, 1234);
        event.take_over();
        assert_eq!(event.field(CGEventField::EventSourceUnixProcessID), own);
        assert_eq!(event.field(CGEventField::EventSourceUserData), 1234);
    }
}
