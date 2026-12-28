//! A click isn't one event: the button goes down, may move, and comes up again. The gate keeps those
//! together, one gate per agent. While a click is held, everything else from that agent is dropped,
//! because it was meant for a screen where the click had already happened.

/// What an event is a part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// A mouse button or a key goes down.
    Down(Held),
    Up(Held),
    /// The mouse moves with a button down.
    Drag,
    /// Anything that stands on its own, such as scrolling.
    Single,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Button(u8),
    Key(u16),
}

/// What to do with an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Look at it, then say `pass`, `hold` or `refuse`.
    Judge,
    Pass,
    /// The gate wants it, for when the click is let through: call `keep`.
    Keep,
    Drop,
}

#[derive(Debug)]
struct Hold<T> {
    down: Held,
    parts: Vec<T>,
    is_whole: bool,
    dropped: u32,
}

/// `T` is the event itself.
#[derive(Debug)]
pub struct Gate<T> {
    hold: Option<Hold<T>>,
    /// Refused while down. The matching up goes nowhere either.
    refused: Vec<Held>,
}

/// More parts than any click has. A drag that is held for longer loses its end.
const MOST_PARTS: usize = 600;

impl<T> Default for Gate<T> {
    fn default() -> Gate<T> {
        Gate { hold: None, refused: Vec::new() }
    }
}

impl<T> Gate<T> {
    pub fn is_holding(&self) -> bool {
        self.hold.is_some()
    }

    /// What is held, by its beginning.
    pub fn first(&self) -> Option<&T> {
        self.hold.as_ref()?.parts.first()
    }

    pub fn fate(&mut self, part: Part) -> Fate {
        if let Some(hold) = &mut self.hold {
            let is_its_own = !hold.is_whole && hold.parts.len() < MOST_PARTS;
            return match part {
                Part::Up(up) if is_its_own && up == hold.down => {
                    hold.is_whole = true;
                    Fate::Keep
                }
                Part::Drag if is_its_own && matches!(hold.down, Held::Button(_)) => Fate::Keep,
                Part::Down(down) => {
                    hold.dropped += 1;
                    self.refuse(Part::Down(down));
                    Fate::Drop
                }
                Part::Up(up) => {
                    self.refused.retain(|down| *down != up);
                    Fate::Drop
                }
                Part::Drag => Fate::Drop,
                Part::Single => {
                    hold.dropped += 1;
                    Fate::Drop
                }
            };
        }
        match part {
            Part::Down(_) | Part::Single => Fate::Judge,
            Part::Up(up) => match self.refused.iter().position(|down| *down == up) {
                Some(i) => {
                    self.refused.swap_remove(i);
                    Fate::Drop
                }
                None => Fate::Pass,
            },
            Part::Drag => match self.refused.iter().any(|down| matches!(down, Held::Button(_))) {
                true => Fate::Drop,
                false => Fate::Pass,
            },
        }
    }

    /// Holds the event that was just judged.
    pub fn hold(&mut self, part: Part, event: T) {
        debug_assert!(self.hold.is_none());
        let (down, is_whole) = match part {
            Part::Down(down) => (down, false),
            // Nothing follows it.
            _ => (Held::Button(0), true),
        };
        self.hold = Some(Hold { down, parts: vec![event], is_whole, dropped: 0 });
    }

    /// Adds to what is held, after `Fate::Keep`.
    pub fn keep(&mut self, event: T) {
        if let Some(hold) = &mut self.hold {
            hold.parts.push(event);
        }
    }

    /// Refuses the event that was just judged.
    pub fn refuse(&mut self, part: Part) {
        if let Part::Down(down) = part
            && !self.refused.contains(&down)
        {
            self.refused.push(down);
        }
    }

    /// Ends the hold. Gives the events to replay, if it was allowed, and how many others were
    /// dropped in the meantime.
    pub fn settle(&mut self, is_allowed: bool) -> (Vec<T>, u32) {
        let Some(hold) = self.hold.take() else { return (Vec::new(), 0) };
        if is_allowed {
            return (hold.parts, hold.dropped);
        }
        if !hold.is_whole {
            self.refuse(Part::Down(hold.down));
        }
        (Vec::new(), hold.dropped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: Part = Part::Down(Held::Button(0));
    const UP: Part = Part::Up(Held::Button(0));
    const KEY: Part = Part::Down(Held::Key(4));
    const KEY_UP: Part = Part::Up(Held::Key(4));

    fn held() -> Gate<u8> {
        let mut gate = Gate::default();
        assert_eq!(gate.fate(DOWN), Fate::Judge);
        gate.hold(DOWN, 1);
        gate
    }

    #[test]
    fn a_click_that_passes() {
        let mut gate = Gate::<u8>::default();
        assert_eq!(gate.fate(DOWN), Fate::Judge);
        assert_eq!(gate.fate(Part::Drag), Fate::Pass);
        assert_eq!(gate.fate(UP), Fate::Pass);
    }

    #[test]
    fn an_allowed_click_comes_back_whole() {
        let mut gate = held();
        assert_eq!(gate.fate(Part::Drag), Fate::Keep);
        gate.keep(2);
        assert_eq!(gate.fate(UP), Fate::Keep);
        gate.keep(3);
        assert_eq!(gate.settle(true), (vec![1, 2, 3], 0));
        assert_eq!(gate.fate(DOWN), Fate::Judge);
    }

    #[test]
    fn a_yes_before_the_button_is_up() {
        let mut gate = held();
        assert_eq!(gate.settle(true), (vec![1], 0));
        assert_eq!(gate.fate(UP), Fate::Pass);
    }

    #[test]
    fn a_refused_click_leaves_nothing_behind() {
        let mut gate = held();
        assert_eq!(gate.settle(false), (vec![], 0));
        assert_eq!(gate.fate(Part::Drag), Fate::Drop);
        assert_eq!(gate.fate(UP), Fate::Drop);
        assert_eq!(gate.fate(DOWN), Fate::Judge);
    }

    #[test]
    fn everything_else_waits_for_nothing() {
        let mut gate = held();
        assert_eq!(gate.fate(UP), Fate::Keep);
        gate.keep(2);
        assert_eq!(gate.fate(KEY), Fate::Drop);
        assert_eq!(gate.fate(DOWN), Fate::Drop);
        assert_eq!(gate.fate(Part::Single), Fate::Drop);
        assert_eq!(gate.settle(true), (vec![1, 2], 3));
        // Their other halves come after the answer.
        assert_eq!(gate.fate(KEY_UP), Fate::Drop);
        assert_eq!(gate.fate(UP), Fate::Drop);
        assert_eq!(gate.fate(KEY), Fate::Judge);
        assert_eq!(gate.fate(KEY_UP), Fate::Pass);
    }

    #[test]
    fn a_refused_key_does_not_swallow_a_click() {
        let mut gate = Gate::<u8>::default();
        assert_eq!(gate.fate(KEY), Fate::Judge);
        gate.refuse(KEY);
        assert_eq!(gate.fate(DOWN), Fate::Judge);
        assert_eq!(gate.fate(UP), Fate::Pass);
        assert_eq!(gate.fate(KEY_UP), Fate::Drop);
    }

    #[test]
    fn holds_scrolling_too() {
        let mut gate = Gate::default();
        assert_eq!(gate.fate(Part::Single), Fate::Judge);
        gate.hold(Part::Single, 1);
        assert_eq!(gate.fate(DOWN), Fate::Drop);
        assert_eq!(gate.settle(true), (vec![1], 1));
        assert_eq!(gate.fate(UP), Fate::Drop);
    }
}
