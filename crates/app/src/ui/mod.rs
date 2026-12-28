//! The windows: the main one, and the panel that asks.

mod look;
mod main_window;
mod panel;

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use gpui::{App, Global, KeyBinding, Menu, MenuItem, actions};

use crate::NAME;
use crate::guard::Message;
use crate::hub::{Hub, Status};
use crate::mac::event::is_real_click;
use crate::mac::menu_bar::{Choice, MenuBar};

actions!(seatbelt, [Quit, Hide, CloseWindow]);

/// What the windows work with.
pub struct Ui {
    pub hub: Arc<Hub>,
    guard: Sender<Message>,
    menu_bar: Option<MenuBar>,
}

impl Global for Ui {}

pub fn run(hub: Arc<Hub>, changes: async_channel::Receiver<()>, guard: Sender<Message>) {
    let app = gpui_platform::application();
    app.on_reopen(main_window::show);
    app.run(move |cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-h", Hide, None),
            KeyBinding::new("cmd-w", CloseWindow, None),
        ]);
        cx.set_menus(vec![Menu::new(NAME).items([
            MenuItem::action(format!("Hide {NAME}"), Hide),
            MenuItem::separator(),
            MenuItem::action(format!("Quit {NAME}"), Quit),
        ])]);
        cx.on_action(|_: &Hide, cx| cx.hide());
        cx.on_action(|_: &Quit, cx| cx.quit());
        let to_clean = hub.clone();
        cx.on_app_quit(move |_| {
            to_clean.quit();
            // Time for what was held to be let go of.
            std::thread::sleep(Duration::from_millis(50));
            async {}
        })
        .detach();

        let (choose, choices) = async_channel::unbounded();
        let menu_bar = MenuBar::new(choose);
        cx.set_global(Ui { hub, guard, menu_bar });
        cx.set_global(panel::Panels::default());
        cx.spawn(async move |cx| {
            while let Ok(choice) = choices.recv().await {
                cx.update(|cx| match choice {
                    Choice::Open => main_window::show(cx),
                    Choice::StopOrGoOn if !cx.global::<Ui>().hub.is_stopped() => stop(cx),
                    // An agent could open this menu too. Letting go takes a click in a window,
                    // where it's possible to tell whose click it is.
                    Choice::StopOrGoOn => panel::remind(cx),
                    Choice::Quit => cx.quit(),
                });
            }
        })
        .detach();
        cx.spawn(async move |cx| {
            while changes.recv().await.is_ok() {
                cx.update(refresh);
                // A burst of input is one redraw.
                cx.background_executor().timer(Duration::from_millis(60)).await;
            }
        })
        .detach();
        main_window::show(cx);
        refresh(cx);
    });
}

pub fn hub(cx: &App) -> &Arc<Hub> {
    &cx.global::<Ui>().hub
}

pub fn stop(cx: &mut App) {
    let ui = cx.global::<Ui>();
    if ui.hub.stop() {
        _ = ui.guard.send(Message::Stop);
    }
}

/// Lets agents go on, if a person clicked.
pub fn go_on(cx: &mut App) {
    if is_real_click() {
        hub(cx).resume();
    }
}

fn refresh(cx: &mut App) {
    panel::refresh(cx);
    let ui = cx.global::<Ui>();
    if let Some(menu_bar) = &ui.menu_bar {
        let is_watching = ui.hub.state().status == Status::Watching;
        menu_bar.show(is_watching, ui.hub.is_stopped());
    }
    cx.refresh_windows();
}
