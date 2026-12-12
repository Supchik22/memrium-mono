//! The listening history on the phone: `Recorder.java` tells what the players' media sessions say, and `music-core`
//! decides what was played. Everything is kept in the app's private folder `music` (see `../MUSIC.md`).

use jni::objects::{JClass, JString};
use jni::sys::jbyteArray;
use jni::sys::{jboolean, jint, jlong, jstring};
use jni::JNIEnv;
use music_core::stats::{self, Span};
use music_core::{players, Journal, Play, Snapshot, Tracker};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default)]
struct History {
    journal: Option<Journal>,
    trackers: HashMap<String, Tracker>,
}

impl History {
    fn write(&mut self, dir: &Path, play: Play) {
        if self.journal.is_none() {
            let mut random = [0; 8];
            let read = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut random));
            match read.and_then(|()| Journal::open(dir, random)) {
                Ok(j) => self.journal = Some(j),
                Err(e) => return log::warn!("history: {e}"),
            }
        }
        if let Some(Err(e)) = self.journal.as_mut().map(|j| j.add(play)) {
            log::warn!("history: {e}");
        }
    }
}

fn history() -> &'static Mutex<History> {
    static H: OnceLock<Mutex<History>> = OnceLock::new();
    H.get_or_init(Default::default)
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s).map(Into::into).unwrap_or_default()
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_ua_memrium_mobile_Recorder_nativeMedia(
    mut env: JNIEnv,
    _: JClass,
    dir: JString,
    player: JString,
    label: JString,
    playing: jboolean,
    title: JString,
    artist: JString,
    album: JString,
    length: jlong,
    position: jlong,
    now: jlong,
    offset: jint,
) {
    let dir = PathBuf::from(text(&mut env, &dir));
    let (player, label) = (text(&mut env, &player), text(&mut env, &label));
    let snapshot = Snapshot {
        playing: playing != 0,
        title: text(&mut env, &title),
        artist: text(&mut env, &artist),
        album: text(&mut env, &album),
        length_ms: length.max(0) as u64,
        position_ms: u64::try_from(position).ok(),
    };
    // a player that is gone arrives without a title, and is not worth listing
    let wanted = !snapshot.title.is_empty() && players::allowed(&dir, &player, &label);
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut h = history().lock().unwrap();
    let play = h.trackers.entry(player.clone()).or_default().update(&player, wanted.then_some(snapshot), now.max(0) as u64, unix, offset);
    if let Some(play) = play {
        h.write(&dir, play);
    }
}

fn field(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

/// What `MusicActivity` shows on its Statistics page, for a month (`kind` 0), a year (1) or all time (2), as lines of
/// tab-separated fields:
///
///     all     <played ms> <listens> <days with music> <artists> <first year>
///     bars    <ms> <ms> ...           (per day of the month, month of the year, or year from the first one)
///     track   <listens> <played ms> <title> <artist>     (most listened first, at most 20)
///     artist  <played ms> <name>                         (by time, at most 20)
#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_MusicActivity_nativeReport<'a>(
    mut env: JNIEnv<'a>,
    _: JClass<'a>,
    dir: JString<'a>,
    kind: jint,
    year: jint,
    month: jint,
) -> jstring {
    let dir = PathBuf::from(text(&mut env, &dir));
    let span = match kind {
        0 => Span::Month(year, month.clamp(1, 12) as u32),
        1 => Span::Year(year),
        _ => Span::All,
    };
    let plays = music_core::read_all(&dir);
    let r = stats::report(&plays, span);
    let mut out = format!("all\t{}\t{}\t{}\t{}\t{}\n", r.all.played_ms, r.all.listens, r.days, r.artists.len(), r.first_year);
    out.push_str("bars");
    for b in &r.bars {
        out.push_str(&format!("\t{b}"));
    }
    out.push('\n');
    for ((title, artist), t) in r.tracks.iter().take(20) {
        out.push_str(&format!("track\t{}\t{}\t{}\t{}\n", t.listens, t.played_ms, field(title), field(artist)));
    }
    let mut artists: Vec<_> = r.artists.iter().collect();
    artists.sort_by(|a, b| b.1.played_ms.cmp(&a.1.played_ms).then_with(|| a.0.cmp(&b.0)));
    for (name, t) in artists.into_iter().take(20) {
        out.push_str(&format!("artist\t{}\t{}\n", t.played_ms, field(name)));
    }
    env.new_string(out).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// The cover of a song for `MusicActivity`: the picture in its tags or one beside it (`music_core::library::cover`).
/// The colour of a cover given as RGBA bytes, as 0xFFRRGGBB; 0 for a grey one.
#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_MusicActivity_nativeTone<'a>(env: JNIEnv<'a>, _: JClass<'a>, rgba: jni::objects::JByteArray<'a>) -> jni::sys::jint {
    let pixels = env.convert_byte_array(&rgba).unwrap_or_default();
    music_core::tone::tone(&pixels).map_or(0, |[r, g, b]| i32::from_be_bytes([0xFF, r, g, b]))
}

/// How well each of `texts` answers what was typed (`chebrium::find`: across the alphabets, by sound, forgiving a
/// wrong keyboard layout); 0 is no match. The same search as every Memrium program on the computer.
#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_MusicActivity_nativeScores<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, query: JString<'a>, texts: jni::objects::JObjectArray<'a>) -> jni::sys::jintArray {
    let finder = chebrium::find::Finder::new(&text(&mut env, &query));
    let n = env.get_array_length(&texts).unwrap_or(0);
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n {
        let s = env.get_object_array_element(&texts, i).ok().map(|o| JString::from(o)).map(|j| text(&mut env, &j)).unwrap_or_default();
        out.push(finder.score(&s) as i32);
    }
    match env.new_int_array(n) {
        Ok(a) => {
            let _ = env.set_int_array_region(&a, 0, &out);
            a.into_raw()
        }
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_ua_memrium_mobile_MusicActivity_nativeCover<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, path: JString<'a>) -> jbyteArray {
    let path = PathBuf::from(text(&mut env, &path));
    match music_core::library::cover(&path) {
        Some(bytes) => env.byte_array_from_slice(&bytes).map_or(std::ptr::null_mut(), |a| a.into_raw()),
        None => std::ptr::null_mut(),
    }
}
