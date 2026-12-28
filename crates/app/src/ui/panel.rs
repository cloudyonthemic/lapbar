//! The small panel that asks. It floats over everything and never takes the focus, so the app that
//! the click is for stays in front.

use std::time::Duration;

use gpui::{
    App, AppContext as _, Bounds, Context, Div, FontWeight, Global, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, point,
    px, size,
};
use seatbelt_core::Reason;

use super::look::{Kind, Look};
use super::{go_on, hub};
use crate::hub::{Answer, PATIENCE, Question};
use crate::mac::event::is_real_click;

const WIDTH: f32 = 400.0;
const EDGE: f32 = 14.0;

/// About how many lines a text takes in the panel, up to what is shown of it.
fn lines(text: &str, in_a_line: usize) -> f32 {
    text.chars().count().div_ceil(in_a_line).clamp(1, 2) as f32
}

/// Room for what is asked, and no more. A little too much is better than a button cut off.
fn height(cx: &App) -> f32 {
    let hub = hub(cx);
    let state = hub.state();
    let Some(question) = state.questions.first() else { return 164.0 };
    let more = if state.questions.len() > 1 { 26.0 } else { 0.0 };
    let title = lines(&title(question), 38) * 24.0;
    let reason = lines(&question.reason.sentence(), 54) * 18.0;
    // The margins, the agent's name, the buttons, and the gaps.
    title + reason + more + 34.0 + 18.0 + 12.0 + 30.0 + 30.0
}

fn title(question: &Question) -> String {
    format!("Wants to {} in {}", question.wants, question.app.name)
}

#[derive(Default)]
pub struct Panels {
    open: Option<WindowHandle<Panel>>,
    is_opening: bool,
    is_left: bool,
    height: f32,
    /// The person has seen that everything is stopped.
    is_read: bool,
}

impl Global for Panels {}

pub struct Panel;

fn is_needed(cx: &App) -> bool {
    let hub = hub(cx);
    let has_question = !hub.state().questions.is_empty();
    has_question || hub.is_stopped() && !cx.global::<Panels>().is_read
}

/// Shows again that everything is stopped.
pub fn remind(cx: &mut App) {
    cx.global_mut::<Panels>().is_read = false;
    refresh(cx);
}

/// Opens, moves or closes the panel.
pub fn refresh(cx: &mut App) {
    if !hub(cx).is_stopped() {
        cx.global_mut::<Panels>().is_read = false;
    }
    let is_needed = is_needed(cx);
    // It's in the top right corner, unless that would cover what it asks about.
    let screen = cx.primary_display().map(|screen| screen.bounds()).unwrap_or_default();
    let at = hub(cx).state().questions.first().and_then(|question| question.at);
    let covers = at.is_some_and(|(x, y)| {
        x as f32 > f32::from(screen.right()) - WIDTH - EDGE * 2.0 && (y as f32) < height(cx) + 80.0
    });
    let tall = height(cx);
    let panels = cx.global_mut::<Panels>();
    if panels.is_opening {
        return;
    }
    if let Some(open) = panels.open {
        if is_needed && panels.is_left == covers {
            if panels.height != tall {
                panels.height = tall;
                _ = open.update(cx, |_, window, _| window.resize(size(px(WIDTH), px(tall))));
            }
            return;
        }
        panels.open = None;
        _ = open.update(cx, |_, window, _| window.remove_window());
    }
    if !is_needed {
        return;
    }
    let panels = cx.global_mut::<Panels>();
    panels.is_left = covers;
    panels.is_opening = true;
    panels.height = tall;
    let x = if covers { px(EDGE) } else { screen.right() - px(WIDTH + EDGE) };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(x, px(38.0)),
            size(px(WIDTH), px(tall)),
        ))),
        titlebar: None,
        focus: false,
        is_movable: true,
        is_resizable: false,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |_, cx| cx.new(|_| Panel));
    cx.spawn(async move |cx| {
        let window = window.await;
        cx.update(|cx| {
            let panels = cx.global_mut::<Panels>();
            panels.is_opening = false;
            panels.open = window.ok();
            refresh(cx);
        });
    })
    .detach();
}

/// Answers a question, if a person clicked. Agents must not say yes to themselves.
pub fn answer(question: &Question, answer: Answer, cx: &App) {
    // Someone who was clicking already when this came up didn't mean to answer.
    let is_too_soon = question.since.elapsed() < Duration::from_millis(500);
    if is_real_click() && !is_too_soon {
        hub(cx).answer(question.id, answer);
    }
}

/// What is asked, with the buttons. Used in the panel and in the main window.
pub fn card(question: &Question, look: Look, place: &'static str) -> Div {
    let from = question.agent.from.as_ref().map(|from| format!(", started by {from}"));
    let left = PATIENCE.saturating_sub(question.since.elapsed()).as_secs();
    let (yes, no) = (question.clone(), question.clone());
    let is_unknown = matches!(question.reason, Reason::Unreadable | Reason::Nameless);
    let allow = if is_unknown { "I checked, allow" } else { "Allow once" };
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(div().text_color(look.dim).truncate().child(format!(
            "{}{}",
            question.agent.name,
            from.unwrap_or_default()
        )))
        .child(
            div()
                .text_size(px(18.0))
                .line_height(px(24.0))
                .font_weight(FontWeight::SEMIBOLD)
                .line_clamp(2)
                .child(title(question)),
        )
        .child(
            div()
                .rounded(px(7.0))
                .px(px(10.0))
                .py(px(6.0))
                .bg(look.amber)
                .text_color(look.on_amber)
                .child(question.reason.sentence()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_1().text_color(look.dim).text_size(px(12.0)).child(format!(
                    "Refused in {}:{:02}",
                    left / 60,
                    left % 60
                )))
                .child(
                    look.button((place, question.id * 2), "Refuse", Kind::Strong)
                        .on_click(move |_, _, cx| answer(&no, Answer::No, cx)),
                )
                .child(
                    look.button((place, question.id * 2 + 1), allow, Kind::Plain)
                        .on_click(move |_, _, cx| answer(&yes, Answer::Yes, cx)),
                ),
        )
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(window);
        let (question, others) = {
            let state = hub(cx).state();
            (state.questions.first().cloned(), state.questions.len().saturating_sub(1))
        };
        if question.is_some() {
            // For the time that is left.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(500)).await;
                _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        let inside = match question {
            Some(question) => {
                let more = (others > 0).then(|| {
                    let more = format!("{others} more waiting");
                    div().text_color(look.dim).text_size(px(12.0)).child(more)
                });
                div().child(card(&question, look, "panel")).children(more)
            }
            None => self.stopped(look, cx),
        };
        div()
            .size_full()
            .p(px(16.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(look.line)
            .bg(look.back)
            .text_color(look.text)
            .text_size(px(13.0))
            .line_height(px(18.0))
            .overflow_hidden()
            .child(inside.flex().flex_col().gap(px(8.0)))
    }
}

impl Panel {
    fn stopped(&self, look: Look, cx: &Context<Self>) -> Div {
        let frozen: Vec<_> =
            hub(cx).state().frozen.iter().map(|agent| agent.name.clone()).collect();
        let what = match frozen.is_empty() {
            true => "Nothing that agents click or type gets through.".to_owned(),
            false => format!(
                "Nothing that agents click or type gets through, and these are paused: {}.",
                frozen.join(", ")
            ),
        };
        div()
            .child(
                div()
                    .text_size(px(18.0))
                    .line_height(px(24.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("All agents are stopped"),
            )
            .child(div().line_clamp(4).child(what))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .pt(px(6.0))
                    .child(
                        look.button("go-on", "Let them go on", Kind::Plain)
                            .on_click(|_, _, cx| go_on(cx)),
                    )
                    .child(look.button("stay", "Keep them stopped", Kind::Strong).on_click(
                        |_, _, cx| {
                            cx.global_mut::<Panels>().is_read = true;
                            // Closing a window from its own click has to wait for the click to end.
                            cx.defer(refresh);
                        },
                    )),
            )
    }
}
