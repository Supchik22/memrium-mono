//! One append-only file per device, a play a line.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Play {
    pub v: u32,
    pub device: String,
    pub seq: u64,
    pub player: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    /// 0 when the player does not say
    #[serde(default)]
    pub length_ms: u64,
    /// seconds since the Unix epoch
    pub start: i64,
    /// minutes east of UTC where it was played, so "a December evening" stays one
    #[serde(default)]
    pub offset_min: i32,
    pub played_ms: u64,
}

fn folder(dir: &Path) -> PathBuf {
    dir.join("journal")
}

fn lines(path: &Path) -> Vec<Play> {
    // a line cut short by a crash is skipped, not fatal
    fs::read_to_string(path).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// This device's own file.
pub struct Journal {
    dir: PathBuf,
    path: PathBuf,
    device: String,
    next: u64,
    /// the file ends inside a line (a crash): the next one starts on its own
    torn: bool,
}

impl Journal {
    /// `random` names the device the first time; it is kept in `dir/device`.
    pub fn open(dir: &Path, random: [u8; 8]) -> io::Result<Journal> {
        Journal::open_as(dir, "device", random)
    }

    /// Another writer on the same computer (the player next to the recorder) keeps its own name in `dir/<id_file>`, so
    /// that two processes never number plays in one file; the journals merge like those of two devices.
    pub fn open_as(dir: &Path, id_file: &str, random: [u8; 8]) -> io::Result<Journal> {
        fs::create_dir_all(folder(dir))?;
        let named = dir.join(id_file);
        let known = fs::read_to_string(&named).ok().map(|s| s.trim().to_string());
        let device = match known.filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())) {
            Some(d) => d,
            None => {
                let d: String = random.iter().map(|b| format!("{b:02x}")).collect();
                fs::write(&named, &d)?;
                d
            }
        };
        let path = folder(dir).join(format!("{device}.jsonl"));
        let next = lines(&path).iter().map(|p| p.seq).max().unwrap_or(0) + 1;
        let torn = fs::read(&path).unwrap_or_default().last().is_some_and(|b| *b != b'\n');
        Ok(Journal { dir: dir.to_path_buf(), path, device, next, torn })
    }

    pub fn device(&self) -> &str {
        &self.device
    }

    /// Writes a play down, giving it this device's name and the next number.
    pub fn add(&mut self, mut play: Play) -> io::Result<Play> {
        play.device = self.device.clone();
        play.seq = self.next;
        let mut line = String::new();
        if self.torn {
            line.push('\n');
        }
        line.push_str(&serde_json::to_string(&play)?);
        line.push('\n');
        // after a failed write the file may end anywhere
        self.torn = true;
        fs::OpenOptions::new().create(true).append(true).open(&self.path)?.write_all(line.as_bytes())?;
        self.torn = false;
        self.next += 1;
        Ok(play)
    }
}

impl Journal {
    fn pending_path(&self, pid: u32) -> PathBuf {
        self.dir.join(format!("pending-{}-{pid}.json", self.device))
    }

    /// Keeps the play still going on (`Tracker::peek`) on disk for the process `pid`, or forgets it (`None`): when the
    /// process dies without ending it, the next one to open this journal writes it down (`adopt`).
    pub fn keep_pending(&self, pid: u32, play: Option<&Play>) -> io::Result<()> {
        let path = self.pending_path(pid);
        match play {
            Some(p) => {
                let part = path.with_extension("part");
                fs::write(&part, serde_json::to_vec(p)?)?;
                fs::rename(part, path)
            }
            None => match fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        }
    }

    /// Writes down the plays that processes of this writer left going on when they died (`alive(pid)` says which still
    /// run: theirs are left alone). Returns how many.
    pub fn adopt(&mut self, alive: impl Fn(u32) -> bool) -> io::Result<usize> {
        let prefix = format!("pending-{}-", self.device);
        let mut n = 0;
        for e in fs::read_dir(&self.dir)?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(pid) = name.strip_prefix(&prefix).and_then(|r| r.strip_suffix(".json")).and_then(|r| r.parse::<u32>().ok()) else { continue };
            if alive(pid) {
                continue;
            }
            if let Some(play) = fs::read(e.path()).ok().and_then(|b| serde_json::from_slice::<Play>(&b).ok()) {
                self.add(play)?;
                n += 1;
            }
            fs::remove_file(e.path())?;
        }
        Ok(n)
    }
}

/// Every play of every device known here, oldest first.
pub fn read_all(dir: &Path) -> Vec<Play> {
    let mut all = BTreeMap::new();
    for file in fs::read_dir(folder(dir)).into_iter().flatten().flatten() {
        if file.path().extension().is_some_and(|e| e == "jsonl") {
            for p in lines(&file.path()) {
                all.insert((p.device.clone(), p.seq), p);
            }
        }
    }
    let mut all: Vec<Play> = all.into_values().collect();
    all.sort_by(|a, b| (a.start, &a.device, a.seq).cmp(&(b.start, &b.device, b.seq)));
    all
}

/// Takes over the journals of another device from `from` (a folder of `.jsonl` files). A file only ever grows, so a
/// longer one replaces ours; our own file is never touched. Returns how many files changed.
pub fn pull(dir: &Path, from: &Path, own: &str) -> io::Result<usize> {
    fs::create_dir_all(folder(dir))?;
    let mut changed = 0;
    for file in fs::read_dir(from)?.flatten() {
        let name = file.file_name();
        let Some(device) = name.to_str().and_then(|n| n.strip_suffix(".jsonl")) else { continue };
        if device == own || device.is_empty() || !device.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let to = folder(dir).join(&name);
        let have = fs::metadata(&to).map_or(0, |m| m.len());
        if file.metadata()?.len() > have {
            let new = fs::read(file.path())?;
            if new.len() as u64 > have {
                let part = to.with_extension("part");
                fs::write(&part, new)?;
                fs::rename(part, to)?;
                changed += 1;
            }
        }
    }
    Ok(changed)
}
