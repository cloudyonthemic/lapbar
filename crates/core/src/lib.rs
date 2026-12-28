//! Decides what an agent may do. Nothing in here talks to macOS or draws anything, so all of it can
//! be tested with plain values.
//!
//! - [`rules`]: what the person chose, per app and per agent.
//! - [`words`]: which labels sound like paying, sending or deleting.
//! - [`judge`]: puts the two together into let through, ask, or refuse.
//! - [`gate`]: keeps the pieces of a held click together, and swallows what must not get through.
//! - [`timeline`]: the record of what happened.

pub mod gate;
pub mod judge;
pub mod rules;
pub mod timeline;
pub mod words;

pub use gate::{Fate, Gate, Part};
pub use judge::{Deed, Dialog, Element, Focus, Key, Reason, Scene, Verdict, judge};
pub use rules::{AgentRule, AppRule, Rules};
pub use timeline::{Entry, Outcome, Timeline};
pub use words::Risk;
