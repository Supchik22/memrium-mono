//! The engine's graphics buffers, and who may use each: the engine draws into it again only after `release`, which is
//! told once a newer picture of the same page came *and* the window is done showing it.

use chebrium::dmabuf::DmaBuf;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What the engine is asked to draw in: of the pairs the compositor takes, those of the two layouts WebKit draws
/// (`XR24`, `AR24`), as `FORMAT:MODIFIER` words. Empty: none.
pub fn formats(taken: &[(u32, u64)]) -> String {
    let drawn = [u32::from_le_bytes(*b"XR24"), u32::from_le_bytes(*b"AR24")];
    taken.iter().filter(|f| drawn.contains(&f.0)).map(|(format, modifier)| format!(" {format}:{modifier}")).collect()
}

#[derive(Default)]
pub struct Buffers {
    all: HashMap<u32, Arc<DmaBuf>>,
    /// given to the window, not yet back from it
    shown: HashSet<u32>,
    /// no page's picture any more, to be released when the window is done with it
    passed: HashSet<u32>,
    pictures: u64,
    /// the engine was asked for buffers
    pub asked: bool,
    /// the window cannot show them
    pub refused: bool,
}

impl Buffers {
    pub fn add(&mut self, number: u32, buffer: Arc<DmaBuf>) {
        self.all.insert(number, buffer);
    }

    pub fn gone(&mut self, number: u32) {
        self.all.remove(&number);
        self.shown.remove(&number);
        self.passed.remove(&number);
    }

    /// A number for the next picture: one above the last.
    pub fn picture(&mut self) -> u64 {
        self.pictures += 1;
        self.pictures
    }

    /// The buffer to put in the window.
    pub fn show(&mut self, number: u32) -> Option<Arc<DmaBuf>> {
        let buffer = self.all.get(&number)?.clone();
        self.shown.insert(number);
        Some(buffer)
    }

    /// The buffer is no page's picture any more. True: release it now.
    #[must_use]
    pub fn retire(&mut self, number: u32) -> bool {
        if self.shown.contains(&number) {
            self.passed.insert(number);
            false
        } else {
            true
        }
    }

    /// The window is done with the buffer it calls `id`. The number to release, when it is due.
    #[must_use]
    pub fn back(&mut self, id: u64) -> Option<u32> {
        let number = *self.all.iter().find(|(_, b)| b.id() == id)?.0;
        self.shown.remove(&number);
        self.passed.remove(&number).then_some(number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_are_those_drawn() {
        assert_eq!(formats(&[(875713112, 5), (1, 0)]), " 875713112:5");
        assert_eq!(formats(&[]), "");
    }

    #[test]
    fn released_only_when_passed_and_back() {
        let mut b = Buffers::default();
        let buffer = Arc::new(DmaBuf::new(1, 1, 0, 0, Vec::new()));
        let id = buffer.id();
        b.add(1, buffer);
        assert!(b.retire(1), "never shown");
        assert!(b.show(1).is_some());
        assert_eq!(b.back(id), None, "still the page's picture");
        assert!(b.show(1).is_some());
        assert!(!b.retire(1), "the window has it");
        assert_eq!(b.back(id), Some(1));
        assert_eq!(b.back(id), None);
    }
}
