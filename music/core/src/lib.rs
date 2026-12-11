//! What both the computer and the phone share: when something counts as played, how it is written down, and what can
//! be said about it later. The format is described in `MUSIC.md`.

mod journal;
pub mod library;
pub mod players;
pub mod stats;
pub mod tone;
mod tracker;

pub use journal::{pull, read_all, Journal, Play};
pub use tracker::{Snapshot, Tracker};
