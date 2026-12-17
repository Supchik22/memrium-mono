//! Quiets the rest while someone speaks in a call: a program that both listens and plays is a call, and while what it
//! plays is loud enough the other programs are turned down, then given back.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How loud (on the meter's scale) counts as speaking, how much is left of the others, how long after the last word.
pub const SPEAKS: f32 = 0.45;
const LEFT: f32 = 0.3;
pub const HOLD: Duration = Duration::from_millis(1800);

#[derive(Default)]
pub struct Duck {
    /// what each quieted program had: its channels
    had: HashMap<u32, Vec<f32>>,
    heard: Option<Instant>,
}

/// A program's number and the loudness of its channels to set.
pub type Set = (u32, Vec<f32>);

impl Duck {
    /// One step: `speaking` now, and the programs that are not the call with their channels. Answers what to change.
    pub fn step(&mut self, speaking: bool, now: Instant, others: &[(u32, Vec<f32>)]) -> Vec<Set> {
        if speaking {
            self.heard = Some(now);
        }
        let quiet = self.heard.is_some_and(|t| now.duration_since(t) < HOLD);
        let mut out = Vec::new();
        if quiet {
            for (id, levels) in others {
                if !self.had.contains_key(id) && !levels.is_empty() {
                    self.had.insert(*id, levels.clone());
                    out.push((*id, levels.iter().map(|v| v * LEFT).collect()));
                }
            }
        } else {
            out.extend(self.release());
        }
        out
    }

    pub fn quiet(&self) -> bool {
        !self.had.is_empty()
    }

    /// Everything back.
    pub fn release(&mut self) -> Vec<Set> {
        self.had.drain().collect()
    }

    fn file() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("memrium-mixer-ducked"))
    }

    /// Writes down what is quieted, so that a Mixer that dies does not leave it so.
    pub fn keep(&self) {
        let Some(f) = Duck::file() else { return };
        if self.had.is_empty() {
            let _ = std::fs::remove_file(f);
        } else {
            let text: String = self.had.iter().map(|(id, l)| format!("{id} {}\n", l.iter().map(f32::to_string).collect::<Vec<_>>().join(" "))).collect();
            let _ = std::fs::write(f, text);
        }
    }

    /// What a Mixer before this one left quieted.
    pub fn left_behind() -> Vec<Set> {
        let Some(f) = Duck::file() else { return Vec::new() };
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let _ = std::fs::remove_file(f);
        text.lines().filter_map(|l| {
            let mut words = l.split(' ');
            Some((words.next()?.parse().ok()?, words.filter_map(|w| w.parse().ok()).collect()))
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rest_is_quiet_while_one_speaks_and_comes_back() {
        let mut d = Duck::default();
        let t = Instant::now();
        let others = vec![(7, vec![1.0, 0.5])];
        assert!(d.step(false, t, &others).is_empty());
        assert_eq!(d.step(true, t, &others), vec![(7, vec![0.3, 0.15])]);
        // once is enough, and a short silence changes nothing
        assert!(d.step(false, t + Duration::from_millis(500), &others).is_empty() && d.quiet());
        assert_eq!(d.step(false, t + HOLD, &others), vec![(7, vec![1.0, 0.5])]);
        assert!(!d.quiet());
    }
}
