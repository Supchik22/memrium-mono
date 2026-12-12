//! Pictures in notes, decoded on threads of their own and kept while the program runs (each at most `MAX` px on its
//! long side; the list's thumbnails are the same pictures drawn small).

use chebrium::app::{channel, Inbox, Outbox, Waker};
use chebrium::picture::Pic;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX: u32 = 1600;

enum Slot {
    Loading,
    Ready(Arc<Pic>),
    Failed,
}

/// An attached song as its card shows it.
pub struct Song {
    pub title: String,
    pub artist: String,
    pub length_ms: u64,
    pub cover: Option<Arc<Pic>>,
    /// a voice note's loudness along its length, 0..1 (empty for songs)
    pub wave: Vec<f32>,
}

fn read_song(p: &Path) -> Option<Song> {
    if crate::voice::is_voice(p) {
        let (length_ms, wave) = crate::voice::shape(&std::fs::read(p).ok()?);
        return Some(Song { title: String::new(), artist: String::new(), length_ms, cover: None, wave });
    }
    let t = music_core::library::read_track(p).ok()?;
    // the cover, cut square and made small
    let cover = music_core::library::cover(p).and_then(|b| image::load_from_memory(&b).ok()).map(|img| {
        let side = img.width().min(img.height()).max(1);
        let small = img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side).resize_exact(128, 128, image::imageops::FilterType::Triangle).to_rgba8();
        Arc::new(Pic::from_rgba(128, 128, small.as_raw()))
    });
    Some(Song { title: t.title, artist: t.artist, length_ms: t.length_ms, cover, wave: Vec::new() })
}

pub struct Pics {
    slots: HashMap<PathBuf, Slot>,
    /// `None`: being read, or not a song after all
    songs: HashMap<PathBuf, Option<Arc<Song>>>,
    song_out: Outbox<(PathBuf, Option<Song>)>,
    song_in: Inbox<(PathBuf, Option<Song>)>,
    out: Outbox<(PathBuf, Option<Pic>)>,
    inbox: Inbox<(PathBuf, Option<Pic>)>,
    /// decode at once instead of on a thread (tests, so a picture is there in the first frame)
    pub at_once: bool,
}

fn decode(p: &Path) -> Option<Pic> {
    let img = image::open(p).ok()?;
    let img = if img.width() > MAX || img.height() > MAX { img.resize(MAX, MAX, image::imageops::FilterType::Triangle) } else { img };
    let rgba = img.to_rgba8();
    Some(Pic::from_rgba(rgba.width(), rgba.height(), rgba.as_raw()))
}

impl Pics {
    pub fn new() -> Pics {
        let (out, inbox) = channel();
        let (song_out, song_in) = channel();
        Pics { slots: HashMap::new(), songs: HashMap::new(), song_out, song_in, out, inbox, at_once: false }
    }

    pub fn connect(&self, waker: Waker) {
        self.inbox.connect(waker.clone());
        self.song_in.connect(waker);
    }

    /// The picture at `p`, once it is decoded (asking for it the first time starts the decoding).
    pub fn get(&mut self, p: &Path) -> Option<Arc<Pic>> {
        match self.slots.get(p) {
            Some(Slot::Ready(pic)) => return Some(pic.clone()),
            Some(_) => return None,
            None => {}
        }
        if self.at_once {
            let slot = decode(p).map_or(Slot::Failed, |pic| Slot::Ready(Arc::new(pic)));
            self.slots.insert(p.to_path_buf(), slot);
            return self.get(p);
        }
        self.slots.insert(p.to_path_buf(), Slot::Loading);
        let out = self.out.clone();
        let path = p.to_path_buf();
        std::thread::spawn(move || {
            let pic = decode(&path);
            out.send((path, pic));
        });
        None
    }

    /// What is known of the song at `p` (asking the first time reads its tags and cover on a thread).
    pub fn song(&mut self, p: &Path) -> Option<Arc<Song>> {
        if let Some(s) = self.songs.get(p) {
            return s.clone();
        }
        if self.at_once {
            let s = read_song(p).map(Arc::new);
            self.songs.insert(p.to_path_buf(), s.clone());
            return s;
        }
        self.songs.insert(p.to_path_buf(), None);
        let (out, path) = (self.song_out.clone(), p.to_path_buf());
        std::thread::spawn(move || {
            let s = read_song(&path);
            out.send((path, s));
        });
        None
    }

    /// Could not be read (not a picture, gone).
    pub fn failed(&self, p: &Path) -> bool {
        matches!(self.slots.get(p), Some(Slot::Failed))
    }

    /// Take the pictures decoded since the last frame; true when there were any.
    pub fn poll(&mut self) -> bool {
        let got = self.inbox.drain();
        let songs = self.song_in.drain();
        let any = !got.is_empty() || !songs.is_empty();
        for (p, s) in songs {
            self.songs.insert(p, s.map(Arc::new));
        }
        for (p, pic) in got {
            self.slots.insert(p, pic.map_or(Slot::Failed, |pic| Slot::Ready(Arc::new(pic))));
        }
        any
    }

    /// Something is still being decoded.
    pub fn waiting(&self) -> bool {
        self.slots.values().any(|s| matches!(s, Slot::Loading))
    }

    /// Forget a picture (its file was replaced).
    pub fn forget(&mut self, p: &Path) {
        self.slots.remove(p);
    }
}
