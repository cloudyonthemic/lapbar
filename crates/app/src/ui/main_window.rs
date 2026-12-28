//! The main window: what happened, what agents may do, and what this app can't do.

use std::collections::BTreeMap;

use gpui::{
    AnyElement, App, AppContext as _, Bounds, ClipboardItem, Context, Div, FontWeight, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, TitlebarOptions, Window, WindowBounds,
    WindowHandle, WindowOptions, div, point, px, size,
};
use seatbelt_core::{AgentRule, AppRule, Entry, Outcome};

use super::look::{Kind, Look};
use super::{CloseWindow, go_on, hub, panel, stop};
use crate::NAME;
use crate::gateway;
use crate::hub::Status;
use crate::mac::event::is_real_click;
use crate::mac::{ax, process};

#[derive(Default)]
struct Main {
    window: Option<WindowHandle<MainWindow>>,
}

impl Global for Main {}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Timeline,
    Apps,
    Agents,
    Limits,
}

pub struct MainWindow {
    page: Page,
}

/// Opens the window, or brings it to the front.
pub fn show(cx: &mut App) {
    // A test must not take the keyboard away from whoever is using this Mac.
    let is_test = cfg!(feature = "self-answering");
    if !is_test {
        cx.activate(true);
    }
    let window = cx.default_global::<Main>().window;
    if let Some(window) = window
        && window.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        return;
    }
    let mut options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(820.0), px(600.0)),
            cx,
        ))),
        focus: !is_test,
        window_min_size: Some(size(px(720.0), px(420.0))),
        titlebar: Some(TitlebarOptions {
            title: Some(NAME.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(16.0), px(19.0))),
        }),
        ..Default::default()
    };
    let mut page = Page::Timeline;
    // macOS doesn't draw windows that are covered, so pictures of a page need it on top.
    if is_test && let Ok(shown) = std::env::var("SEATBELT_TEST_PAGE") {
        options.kind = gpui::WindowKind::PopUp;
        page = match shown.as_str() {
            "apps" => Page::Apps,
            "agents" => Page::Agents,
            "limits" => Page::Limits,
            _ => Page::Timeline,
        };
    }
    let window = cx.open_window(options, move |_, cx| cx.new(|_| MainWindow { page }));
    cx.spawn(async move |cx| {
        let window = window.await.ok();
        cx.update(|cx| cx.default_global::<Main>().window = window);
    })
    .detach();
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(window);
        let status = hub(cx).state().status;
        let trouble = hub(cx).state().trouble.clone();
        let page = match self.page {
            Page::Timeline if status != Status::Watching => self.set_up(status, look),
            Page::Timeline => self.timeline(look, cx),
            Page::Apps => self.apps(look, cx),
            Page::Agents => self.agents(look, cx),
            Page::Limits => limits(look),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(look.back)
            .text_color(look.text)
            .text_size(px(13.0))
            .line_height(px(19.0))
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .child(self.header(look, cx))
            .children(trouble.map(|trouble| {
                div()
                    .px(px(20.0))
                    .py(px(8.0))
                    .bg(look.amber)
                    .text_color(look.on_amber)
                    .child(trouble)
            }))
            .child(
                div()
                    .id("page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(20.0))
                    .py(px(14.0))
                    .child(page),
            )
    }
}

fn title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(20.0))
        .line_height(px(26.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

impl MainWindow {
    fn header(&self, look: Look, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_stopped = hub(cx).is_stopped();
        let pages = [
            (Page::Timeline, "Timeline"),
            (Page::Apps, "Apps"),
            (Page::Agents, "Agents"),
            (Page::Limits, "What it can’t stop"),
        ];
        let tabs = pages.map(|(page, name)| {
            let is_here = self.page == page;
            let tab =
                div().id(name).px(px(10.0)).py(px(5.0)).rounded(px(7.0)).child(name).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.page = page;
                        cx.notify();
                    }),
                );
            match is_here {
                true => tab.bg(look.raised).font_weight(FontWeight::MEDIUM),
                false => tab.text_color(look.dim).hover(|s| s.text_color(look.text)),
            }
        });
        let button = match is_stopped {
            true => look
                .button("go-on", "Let agents go on", Kind::Strong)
                .on_click(|_, _, cx| go_on(cx)),
            false => look
                .button("stop", "Stop all agents  ⌃⌥⌘.", Kind::Stop)
                .on_click(|_, _, cx| stop(cx)),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(52.0))
            .pl(px(84.0))
            .pr(px(12.0))
            .gap(px(2.0))
            .border_b_1()
            .border_color(look.line)
            .children(tabs)
            .child(div().flex_1())
            .child(button)
    }

    /// What to do before anything works.
    fn set_up(&self, status: Status, look: Look) -> AnyElement {
        let page = div().flex().flex_col().gap(px(12.0)).max_w(px(520.0)).pt(px(24.0));
        if status == Status::Failed {
            return page
                .child(title("macOS isn’t letting it watch"))
                .child(format!(
                    "The permission is there, but input still can’t be held. Switch {NAME} off and \
                     on again under Privacy & Security, Accessibility, then reopen it."
                ))
                .into_any_element();
        }
        page.child(title("One switch to turn on"))
            .child(format!(
                "{NAME} needs Accessibility permission, to hold what agents click and to read what \
                 it says on the button. Nothing it sees leaves this Mac."
            ))
            .child("1.  Click the button below.")
            .child(format!("2.  In the list that opens, switch on {NAME}."))
            .child("3.  Come back here. It starts by itself.")
            .child(div().flex().pt(px(6.0)).child(
                look.button("allow", "Open Accessibility settings", Kind::Strong).on_click(
                    |_, _, cx| {
                        ax::ask_permission();
                        cx.open_url(
                            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
                        );
                    },
                ),
            ))
            .into_any_element()
    }

    fn timeline(&self, look: Look, cx: &mut Context<Self>) -> AnyElement {
        const MOST: usize = 300;
        let (entries, questions, is_long) = {
            let state = hub(cx).state();
            let entries = state.timeline.entries();
            let newest: Vec<Entry> = entries.iter().rev().take(MOST).cloned().collect();
            (newest, state.questions.clone(), entries.len() > MOST)
        };
        let page = div().flex().flex_col();
        if entries.is_empty() && questions.is_empty() {
            return page
                .gap(px(8.0))
                .max_w(px(520.0))
                .pt(px(24.0))
                .child(title("Watching. Nothing has happened yet."))
                .child(
                    "When a program moves the mouse or types for you, it shows up here. If it’s \
                     about to pay, send or delete something, you’re asked first.",
                )
                .into_any_element();
        }
        let waiting = questions.iter().map(|question| {
            div()
                .p(px(14.0))
                .mb(px(12.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(look.amber)
                .child(panel::card(question, look, "timeline"))
        });
        let rows = entries.iter().map(|entry| row(entry, look));
        let footer = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .pt(px(12.0))
            .child(look.button("folder", "Show the file", Kind::Plain).on_click(|_, _, cx| {
                cx.reveal_path(&hub(cx).files.folder().join("timeline.jsonl"))
            }))
            .child(look.button("clear", "Clear", Kind::Plain).on_click(|_, _, cx| {
                // An agent could want to cover its tracks.
                if is_real_click() {
                    hub(cx).clear_timeline();
                }
            }))
            .children(
                is_long.then(|| div().text_color(look.dim).child("Older entries are in the file.")),
            );
        page.children(waiting).children(rows).child(footer).into_any_element()
    }

    fn apps(&self, look: Look, cx: &mut Context<Self>) -> AnyElement {
        // Those that are open, and those with a rule.
        let mut apps: BTreeMap<String, (String, String)> = gateway::apps()
            .into_iter()
            .map(|app| (app.name.to_lowercase(), (app.name, app.id)))
            .collect();
        hub(cx).with_rules(|rules| {
            for id in rules.apps.keys() {
                if !apps.values().any(|(_, known)| known == id) {
                    let name = process::app_name(id).unwrap_or_else(|| id.clone());
                    apps.insert(name.to_lowercase(), (name, id.clone()));
                }
            }
        });
        let rows = apps.into_values().map(|(name, id)| {
            let rule = hub(cx).with_rules(|rules| rules.app(&id));
            let choices = [
                (AppRule::Off, "Off limits"),
                (AppRule::Ask, "Always ask"),
                (AppRule::Risky, "Ask if risky"),
                (AppRule::Free, "Never ask"),
            ];
            let shown = SharedString::from(name);
            choice_row(look, shown, None, choices, rule, id, |id, rule, cx| {
                hub(cx).set_app_rule(id, rule);
            })
        });
        div()
            .flex()
            .flex_col()
            .child(title("What agents may do in each app"))
            .child(div().text_color(look.dim).pb(px(10.0)).child(
                "“Ask if risky” holds what sounds like paying, sending, deleting or giving access, \
                 and anything it can’t read. Closed apps show up here once they’re open.",
            ))
            .children(rows)
            .into_any_element()
    }

    fn agents(&self, look: Look, cx: &mut Context<Self>) -> AnyElement {
        let home = process::home().unwrap_or_default();
        let mut agents: BTreeMap<String, (String, String)> = {
            let state = hub(cx).state();
            let seen = state.agents.iter().map(|(id, seen)| {
                let by = if seen.is_gateway { "Through the gateway. " } else { "" };
                let from = seen.agent.from.as_ref();
                let from = from.map(|from| format!("Started by {from}. ")).unwrap_or_default();
                (id.clone(), (seen.agent.name.clone(), format!("{by}{from}")))
            });
            seen.collect()
        };
        hub(cx).with_rules(|rules| {
            for id in rules.agents.keys() {
                let name = id.rsplit('/').next().unwrap_or(id).to_owned();
                agents.entry(id.clone()).or_insert((name, String::new()));
            }
        });
        let is_empty = agents.is_empty();
        let rows = agents.into_iter().map(|(id, (name, about))| {
            let rule = hub(cx).with_rules(|rules| rules.agent(&id));
            let choices = [
                (AgentRule::Off, "Block"),
                (AgentRule::Guarded, "Guard"),
                (AgentRule::Trusted, "Trust"),
            ];
            let path = id.trim_start_matches("gateway:").replacen(&home, "~", 1);
            let about = Some(format!("{about}{path}"));
            choice_row(look, name.into(), about, choices, rule, id, |id, rule, cx| {
                hub(cx).set_agent_rule(id, rule);
            })
        });
        let program = std::env::current_exe().unwrap_or_default().display().to_string();
        let command = format!("claude mcp add {} -- '{program}' mcp", NAME.to_lowercase());
        let copied = command.clone();
        div()
            .flex()
            .flex_col()
            .child(title("Programs that click or type for you"))
            .child(div().text_color(look.dim).pb(px(10.0)).child(
                "Each shows up here the first time it does. Guarded ones follow your rules. Trust is \
                 for your own tools, such as a window manager: they aren’t held, recorded or stopped.",
            ))
            .children(is_empty.then(|| div().py(px(8.0)).child("None so far.")))
            .children(rows)
            .child(div().pt(px(26.0)).child(title("Give an agent these hands instead of its own")))
            .child(div().text_color(look.dim).pb(px(10.0)).child(
                "Agents that press buttons through Accessibility can’t be held from outside. So \
                 don’t give them that permission: connect them here, and they press buttons through \
                 this app or not at all. For Claude Code, run this in a terminal:",
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .p(px(10.0))
                    .rounded(px(7.0))
                    .bg(look.raised)
                    .child(div().flex_1().min_w_0().font_family("Menlo").text_size(px(11.5)).child(command))
                    .child(look.button("copy", "Copy", Kind::Strong).on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                    })),
            )
            .into_any_element()
    }
}

fn row(entry: &Entry, look: Look) -> Div {
    let times = if entry.count > 1 { format!(" ×{}", entry.count) } else { String::new() };
    let place = if entry.app.is_empty() { String::new() } else { format!(" in {}", entry.app) };
    let held = entry.held_ms.map(|ms| format!(" after {} s", (ms as f64 / 1000.0).round()));
    let reason = entry.reason.as_ref().map(|reason| reason.sentence());
    div()
        .flex()
        .items_start()
        .gap(px(14.0))
        .py(px(7.0))
        .border_b_1()
        .border_color(look.line)
        .child(div().w(px(112.0)).flex_none().text_color(look.dim).child(when(entry.at)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex_none()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(entry.agent.clone()),
                        )
                        .child(div().min_w_0().child(format!("{}{place}{times}", entry.what))),
                )
                .children(reason.map(|reason| div().text_color(look.dim).child(reason))),
        )
        .children((entry.outcome != Outcome::Note).then(|| {
            div()
                .flex_none()
                .max_w(px(210.0))
                .text_color(look.outcome(entry.outcome))
                .child(format!("{}{}", entry.outcome.name(), held.unwrap_or_default()))
        }))
}

/// "Today 14:03:22", in this Mac's time zone.
fn when(ms: u64) -> String {
    let local = |ms: u64| {
        let seconds = (ms / 1000) as libc::time_t;
        // SAFETY: both point to valid values, and an all-zero `tm` is one.
        unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&seconds, &mut tm);
            tm
        }
    };
    let (then, now) = (local(ms), local(crate::hub::now_ms()));
    let day = match (then.tm_year, then.tm_yday) == (now.tm_year, now.tm_yday) {
        true => "Today".to_owned(),
        false => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            format!("{} {}", then.tm_mday, MONTHS[then.tm_mon.clamp(0, 11) as usize])
        }
    };
    format!("{day} {:02}:{:02}:{:02}", then.tm_hour, then.tm_min, then.tm_sec)
}

/// A name with a few choices, of which one is on.
fn choice_row<T: Copy + PartialEq + 'static, const N: usize>(
    look: Look,
    name: SharedString,
    about: Option<String>,
    choices: [(T, &'static str); N],
    chosen: T,
    id: String,
    choose: impl Fn(&str, T, &App) + Clone + 'static,
) -> Div {
    let buttons = choices.map(|(value, title)| {
        let is_on = value == chosen;
        let choose = choose.clone();
        let id = id.clone();
        let button = div()
            .id(SharedString::from(format!("{id} {title}")))
            .px(px(10.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .child(title)
            .on_click(move |_, _, cx| {
                // Only a person changes the rules.
                if is_real_click() {
                    choose(&id, value, cx);
                }
            });
        match is_on {
            true => button.bg(look.text).text_color(look.back),
            false => button.text_color(look.dim).hover(|s| s.text_color(look.text)),
        }
    });
    div()
        .flex()
        .items_center()
        .gap(px(12.0))
        .py(px(7.0))
        .border_b_1()
        .border_color(look.line)
        .child(div().flex_1().min_w_0().child(div().truncate().child(name)).children(
            about.map(|about| {
                div().truncate().text_color(look.dim).text_size(px(12.0)).child(about)
            }),
        ))
        .child(
            div().flex().flex_none().p(px(2.0)).rounded(px(8.0)).bg(look.raised).children(buttons),
        )
}

fn limits(look: Look) -> AnyElement {
    let point = |name: &'static str, text: &'static str| {
        div()
            .py(px(9.0))
            .border_b_1()
            .border_color(look.line)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
            .child(text)
    };
    div()
        .flex()
        .flex_col()
        .max_w(px(640.0))
        .child(title("A seatbelt, not a wall"))
        .child(div().text_color(look.dim).pb(px(6.0)).child(
            "It holds what agents click and type with simulated mouse and keyboard events. This is \
             what gets past it.",
        ))
        .child(point(
            "Buttons pressed through Accessibility",
            "An agent with Accessibility permission can press a button or fill in a field without \
             any click. Many do that first and only click when it fails. macOS gives no way to see \
             it. Take that permission away from the agent and connect it to the gateway instead \
             (under Agents).",
        ))
        .child(point(
            "Commands, scripts and the network",
            "Deleting files in a terminal, sending with an API, or running AppleScript inside an app \
             involves no click. This app doesn’t watch any of it, and can’t undo it.",
        ))
        .child(point(
            "Pretend hardware",
            "A driver that acts as a keyboard or mouse looks just like yours.",
        ))
        .child(point(
            "Labels that don’t say what they do",
            "What is risky is worked out from the words on a button and in the dialog around it. A \
             delete button called “Go”, or one in a language it doesn’t know, isn’t held. Neither is \
             dragging a file to the Trash. Set an app to “Always ask” if it matters.",
        ))
        .child(point(
            "A program that is out to get you",
            "Anything that runs as you can quit this app or change its files. It protects you from \
             agents that make mistakes, not from malware.",
        ))
        .child(point(
            "When this app isn’t running",
            "If it quits or crashes, input goes through as if it had never been there.",
        ))
        .into_any_element()
}
