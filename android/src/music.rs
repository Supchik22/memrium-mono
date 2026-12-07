//! The listening history on the phone: `Recorder.java` tells what the players' media sessions say, and `music-core`
//! decides what was played. Everything is kept in the app's private folder `music` (see `../MUSIC.md`).

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jlong};
use jni::JNIEnv;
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
