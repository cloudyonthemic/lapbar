//! The item in the menu bar.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString, ns_string};

use crate::NAME;

#[derive(Clone, Copy, Debug)]
pub enum Choice {
    Open,
    StopOrGoOn,
    Quit,
}

define_class!(
    // SAFETY: NSObject has no requirements for its subclasses, and this type doesn't implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = async_channel::Sender<Choice>]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    impl Listener {
        #[unsafe(method(open:))]
        fn open(&self, _: Option<&AnyObject>) {
            _ = self.ivars().try_send(Choice::Open);
        }

        #[unsafe(method(stopOrGoOn:))]
        fn stop_or_go_on(&self, _: Option<&AnyObject>) {
            _ = self.ivars().try_send(Choice::StopOrGoOn);
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _: Option<&AnyObject>) {
            _ = self.ivars().try_send(Choice::Quit);
        }
    }
);

/// Gone from the menu bar when it's dropped.
pub struct MenuBar {
    item: Retained<NSStatusItem>,
    toggle: Retained<NSMenuItem>,
    _listener: Retained<Listener>,
}

impl MenuBar {
    pub fn new(choices: async_channel::Sender<Choice>) -> Option<MenuBar> {
        let mtm = MainThreadMarker::new()?;
        let listener = Listener::alloc(mtm).set_ivars(choices);
        // SAFETY: NSObject's `init` takes nothing.
        let listener: Retained<Listener> = unsafe { msg_send![super(listener), init] };
        let menu = NSMenu::new(mtm);
        let add = |title: &str, action| {
            // SAFETY: the actions are the listener's own methods.
            unsafe {
                let title = NSString::from_str(title);
                let item = menu.addItemWithTitle_action_keyEquivalent(
                    &title,
                    Some(action),
                    ns_string!(""),
                );
                item.setTarget(Some(&listener));
                item
            }
        };
        add(&format!("Open {NAME}"), sel!(open:));
        let toggle = add("", sel!(stopOrGoOn:));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(&format!("Quit {NAME}"), sel!(quit:));
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        item.setMenu(Some(&menu));
        let menu_bar = MenuBar { item, toggle, _listener: listener };
        menu_bar.show(false, false);
        Some(menu_bar)
    }

    pub fn show(&self, is_watching: bool, is_stopped: bool) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let (symbol, says) = match (is_stopped, is_watching) {
            (true, _) => ("hand.raised.fill", "All agents are stopped"),
            (false, true) => ("hand.raised", "Watching agents"),
            (false, false) => ("hand.raised.slash", "Not watching"),
        };
        let says = NSString::from_str(&format!("{NAME}: {says}"));
        let symbol = NSString::from_str(symbol);
        let image =
            NSImage::imageWithSystemSymbolName_accessibilityDescription(&symbol, Some(&says));
        if let Some(button) = self.item.button(mtm) {
            button.setImage(image.as_deref());
            button.setToolTip(Some(&says));
        }
        let toggle = if is_stopped { "Let Agents Go On" } else { "Stop All Agents" };
        self.toggle.setTitle(&NSString::from_str(toggle));
    }
}

impl Drop for MenuBar {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}
