//! The library: every audio file under the chosen folders, with its tags and a hash of its audio, kept in
//! `dir/library.json` so a second scan only reads what changed.

use std::{
    collections::HashMap,
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use lofty::{file::AudioFile, prelude::*, probe::Probe};
use serde::{Deserialize, Serialize};

pub const EXTENSIONS: &[&str] = &["opus", "mp3", "ogg", "oga", "flac", "m4a", "aac", "wav", "wma"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Track {
    /// hash of the file's size and its bytes (head and tail): survives renaming and retagging of the folder, not of the audio
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub track_no: u32,
    #[serde(default)]
    pub length_ms: u64,
    pub size: u64,
    pub mtime: i64,
}

impl Track {
    /// Artist and album the way a list shows them when the tags are empty.
    pub fn artist_or_unknown(&self) -> &str {
        if self.artist.is_empty() { "Unknown artist" } else { &self.artist }
    }
    pub fn album_or_unknown(&self) -> &str {
        if self.album.is_empty() { "Unknown album" } else { &self.album }
    }
}

fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// Size + first 256 KiB + last 64 KiB: cheap on a phone's storage and enough to tell two recordings apart.
pub fn content_id(path: &Path) -> io::Result<String> {
    let mut f = fs::File::open(path)?;
    let size = f.metadata()?.len();
    let mut h = fnv(0xcbf2_9ce4_8422_2325, &size.to_le_bytes());
    let mut buf = vec![0u8; 256 * 1024];
    let n = f.read(&mut buf)?;
    h = fnv(h, &buf[..n]);
    if size > (n as u64) + 64 * 1024 {
        f.seek(SeekFrom::End(-64 * 1024))?;
        let n = f.read(&mut buf[..64 * 1024])?;
        h = fnv(h, &buf[..n]);
    }
    Ok(format!("{h:016x}"))
}

fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Reads one file. A file whose tags cannot be read still becomes a track named after the file.
pub fn read_track(path: &Path) -> io::Result<Track> {
    let meta = fs::metadata(path)?;
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
    let mut t = Track { id: content_id(path)?, path: path.to_path_buf(), size: meta.len(), mtime, ..Track::default() };
    if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
        t.length_ms = tagged.properties().duration().as_millis() as u64;
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            t.title = tag.title().map(|s| s.trim().to_string()).unwrap_or_default();
            t.artist = tag.artist().map(|s| s.trim().to_string()).unwrap_or_default();
            t.album = tag.album().map(|s| s.trim().to_string()).unwrap_or_default();
            t.track_no = tag.track().unwrap_or(0);
        }
    }
    if t.title.is_empty() {
        t.title = stem(path);
    }
    Ok(t)
}

/// Picture files next to the music that players take for the album's cover, best first.
const COVER_NAMES: &[&str] = &["cover", "folder", "front", "album", "albumart", "albumartsmall"];

/// The album cover of a file, as the encoded picture (JPEG, PNG ...): the front cover in its tags (or any picture
/// there), else a `cover.jpg`, `folder.png` and the like in its folder. `None` when there is none.
pub fn cover(path: &Path) -> Option<Vec<u8>> {
    if let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) {
        let mut best: Option<&lofty::picture::Picture> = None;
        for tag in tagged.tags() {
            for pic in tag.pictures() {
                if pic.pic_type() == lofty::picture::PictureType::CoverFront {
                    return Some(pic.data().to_vec());
                }
                best = best.or(Some(pic));
            }
        }
        if let Some(pic) = best {
            return Some(pic.data().to_vec());
        }
    }
    let dir = path.parent()?;
    let mut found: Vec<(usize, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let ext = p.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp") {
                return None;
            }
            let stem = p.file_stem()?.to_str()?.to_ascii_lowercase();
            let rank = COVER_NAMES.iter().position(|n| stem == *n || stem.starts_with(&format!("{n} ")) || stem.starts_with(&format!("{n}_")))?;
            Some((rank, p))
        })
        .collect();
    found.sort();
    fs::read(&found.first()?.1).ok()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 12 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        // links are not followed: a loop or a mount elsewhere is not our library
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if !e.file_name().to_string_lossy().starts_with('.') {
                walk(&p, out, depth + 1);
            }
        } else if ft.is_file()
            && p.extension().and_then(|x| x.to_str()).is_some_and(|x| EXTENSIONS.contains(&x.to_ascii_lowercase().as_str()))
        {
            out.push(p);
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    v: u32,
    tracks: Vec<Track>,
}

/// Loads the saved library (empty when there is none).
pub fn load(dir: &Path) -> Vec<Track> {
    fs::read_to_string(dir.join("library.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Saved>(&s).ok())
        .map(|s| s.tracks)
        .unwrap_or_default()
}

pub fn save(dir: &Path, tracks: &[Track]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let part = dir.join("library.json.part");
    fs::write(&part, serde_json::to_vec(&Saved { v: 1, tracks: tracks.to_vec() })?)?;
    fs::rename(part, dir.join("library.json"))
}

/// Walks `roots`; files unchanged since `known` keep their entry. Sorted by artist, album, track number, title.
/// `progress(done, total)` is called now and then.
pub fn scan(roots: &[PathBuf], known: &[Track], mut progress: impl FnMut(usize, usize)) -> Vec<Track> {
    let mut files = Vec::new();
    for r in roots {
        walk(r, &mut files, 0);
    }
    files.sort();
    files.dedup();
    let old: HashMap<&Path, &Track> = known.iter().map(|t| (t.path.as_path(), t)).collect();
    let total = files.len();
    let mut out = Vec::with_capacity(total);
    for (i, f) in files.iter().enumerate() {
        let fresh = fs::metadata(f).ok().and_then(|m| {
            let mt = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
            old.get(f.as_path()).filter(|t| t.size == m.len() && t.mtime == mt).map(|t| (*t).clone())
        });
        match fresh.map(Ok).unwrap_or_else(|| read_track(f)) {
            Ok(t) => out.push(t),
            Err(_) => {}
        }
        if i % 25 == 0 {
            progress(i, total);
        }
    }
    progress(total, total);
    sort(&mut out);
    out
}

pub fn sort(tracks: &mut [Track]) {
    let key = |t: &Track| (t.artist.to_lowercase(), t.album.to_lowercase(), t.track_no, t.title.to_lowercase());
    tracks.sort_by_key(key);
}

/// Albums in the library as (artist, album, indices of its tracks), in the library's order.
pub fn albums(tracks: &[Track]) -> Vec<(String, String, Vec<usize>)> {
    let mut out: Vec<(String, String, Vec<usize>)> = Vec::new();
    for (i, t) in tracks.iter().enumerate() {
        match out.last_mut() {
            Some((ar, al, v)) if ar == t.artist_or_unknown() && al == t.album_or_unknown() => v.push(i),
            _ => out.push((t.artist_or_unknown().to_string(), t.album_or_unknown().to_string(), vec![i])),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_ignores_the_name_but_not_the_bytes() {
        let d = std::env::temp_dir().join(format!("mlib{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("a.mp3"), vec![7u8; 400_000]).unwrap();
        fs::write(d.join("b.mp3"), vec![7u8; 400_000]).unwrap();
        fs::write(d.join("c.mp3"), vec![8u8; 400_000]).unwrap();
        assert_eq!(content_id(&d.join("a.mp3")).unwrap(), content_id(&d.join("b.mp3")).unwrap());
        assert_ne!(content_id(&d.join("a.mp3")).unwrap(), content_id(&d.join("c.mp3")).unwrap());
        // not decodable: still a track, named after the file
        let t = read_track(&d.join("a.mp3")).unwrap();
        assert_eq!(t.title, "a");
        let all = scan(&[d.clone()], &[], |_, _| {});
        assert_eq!(all.len(), 3);
        save(&d, &all).unwrap();
        assert_eq!(load(&d), all);
        fs::remove_dir_all(&d).unwrap();
    }
}
