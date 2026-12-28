//! Colours and controls. Flat: solid colours and hairlines.

use gpui::{
    Div, ElementId, Hsla, InteractiveElement as _, ParentElement as _, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window, WindowAppearance, div, px, rgb,
};
use seatbelt_core::Outcome;

#[derive(Clone, Copy)]
pub struct Look {
    pub back: Hsla,
    pub raised: Hsla,
    pub line: Hsla,
    pub text: Hsla,
    pub dim: Hsla,
    /// Stopping, and what was stopped.
    pub red: Hsla,
    pub on_red: Hsla,
    /// Something is waiting for the person.
    pub amber: Hsla,
    pub on_amber: Hsla,
}

impl Look {
    pub fn of(window: &Window) -> Look {
        let c = |hex: u32| -> Hsla { rgb(hex).into() };
        match window.appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Look {
                back: c(0x17191C),
                raised: c(0x22252A),
                line: c(0x33373D),
                text: c(0xF0F1F3),
                dim: c(0x9AA0A8),
                red: c(0xE5484D),
                on_red: c(0xFFFFFF),
                amber: c(0xF5B83D),
                on_amber: c(0x231A05),
            },
            _ => Look {
                back: c(0xFFFFFF),
                raised: c(0xF3F4F6),
                line: c(0xE1E4E8),
                text: c(0x15181C),
                dim: c(0x646B75),
                red: c(0xCE2C31),
                on_red: c(0xFFFFFF),
                amber: c(0xF5B83D),
                on_amber: c(0x231A05),
            },
        }
    }

    pub fn outcome(&self, outcome: Outcome) -> Hsla {
        match outcome {
            Outcome::Passed | Outcome::Note => self.dim,
            Outcome::Allowed => self.text,
            _ => self.red,
        }
    }

    pub fn button(
        &self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        kind: Kind,
    ) -> Stateful<Div> {
        let (back, front) = match kind {
            Kind::Strong => (self.text, self.back),
            Kind::Plain => (self.raised, self.text),
            Kind::Stop => (self.red, self.on_red),
        };
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(30.0))
            .px(px(14.0))
            .rounded(px(7.0))
            .bg(back)
            .text_color(front)
            .hover(|s| s.opacity(0.86))
            .active(|s| s.opacity(0.7))
            .child(name.into())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Strong,
    Plain,
    Stop,
}
