//! The size pages are shown at, remembered for each site as Chromium does it.

use crate::icons::site;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const USUAL: u32 = 100;
const STEPS: [u32; 17] = [25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500];

#[derive(Default)]
pub struct Zooms {
    file: Option<PathBuf>,
    /// percent, by host; what is not here is at the usual size
    kept: BTreeMap<String, u32>,
    /// the usual size, when it was chosen (0: `USUAL`)
    usual: u32,
}

/// One step of size larger or smaller.
pub fn step(now: u32, larger: bool) -> u32 {
    let next = if larger { STEPS.iter().copied().find(|&s| s > now) } else { STEPS.iter().rev().copied().find(|&s| s < now) };
    next.unwrap_or(now)
}

impl Zooms {
    pub fn open(data_dir: &std::path::Path) -> Zooms {
        let file = data_dir.join("zoom.json");
        let kept = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Zooms { file: Some(file), kept, usual: 0 }
    }

    pub fn usual(&self) -> u32 {
        if self.usual == 0 {
            USUAL
        } else {
            self.usual.clamp(STEPS[0], STEPS[16])
        }
    }

    pub fn set_usual(&mut self, percent: u32) {
        self.usual = percent;
    }

    pub fn of(&self, url: &str) -> u32 {
        self.kept.get(site(url).unwrap_or("")).copied().unwrap_or(self.usual()).clamp(STEPS[0], STEPS[16])
    }

    /// One step larger (`Some(true)`), smaller, or back to the usual size.
    pub fn change(&mut self, url: &str, larger: Option<bool>) {
        let now = self.of(url);
        let next = larger.map_or(self.usual(), |l| step(now, l));
        let key = site(url).unwrap_or("").to_string();
        if next == self.usual() {
            self.kept.remove(&key);
        } else {
            self.kept.insert(key, next);
        }
        self.write();
    }

    /// The sites with a size of their own.
    pub fn sites(&self) -> Vec<(String, u32)> {
        self.kept.iter().map(|(s, p)| (s.clone(), *p)).collect()
    }

    pub fn forget(&mut self, site: &str) {
        self.kept.remove(site);
        self.write();
    }

    pub fn clear(&mut self) {
        self.kept.clear();
        self.write();
    }

    fn write(&self) {
        let Some(file) = &self.file else { return };
        let done = serde_json::to_vec(&self.kept).map_err(std::io::Error::from).and_then(|b| std::fs::write(file, b));
        if let Err(e) = done {
            eprintln!("memrium-web: the zoom was not kept: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps_and_stays_with_the_site() {
        let mut z = Zooms::default();
        z.change("https://a.org/x", Some(true));
        z.change("https://a.org/y", Some(true));
        assert_eq!((z.of("https://a.org/"), z.of("https://b.org/")), (125, 100));
        z.change("https://a.org/", Some(false));
        assert_eq!(z.of("https://a.org/"), 110);
        z.change("https://a.org/", None);
        assert!(z.kept.is_empty());
    }
}
