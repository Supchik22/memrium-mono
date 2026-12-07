//! Memrium Web's shared part (see `../../WEB.md`, "Sync with the phone"): the records both browsers keep, how two
//! copies of them are merged, the messages that go over Memrium Link, the desktop's exchange folder and the phone
//! browser's store. No UI, no network: the Link daemon and the Android app carry the bytes.

pub mod address;
pub mod desk;
pub mod files;
pub mod merge;
pub mod model;
pub mod phone;
#[cfg(feature = "shield")]
pub mod shield;
pub mod wire;

pub use model::{acceptable, clean_title, now, Bookmark, Saved, Sent, Session, Visited, KEPT};
