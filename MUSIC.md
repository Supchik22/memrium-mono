# Memrium Music — concept (draft, 2026-12-04)

One music player for the phone and the computer: local files, played locally, synced over Memrium Link, with an
optional listening history that belongs to the user and can later become a "year in review".

## Principles
- **Local only.** No account, no cloud. The history never leaves the user's own paired devices.
- **Opt-in.** Nothing is recorded until switched on, and only from the players the user allows.
- **Raw events are kept.** Summaries are computed from them at any time, also in ways not thought of yet.

## Two parts
1. **Recorder** (first, because what is not recorded cannot be recovered): listens to what any player reports —
   MPRIS on the computer, media sessions on Android (needs notification access). This covers Auxio, streaming
   apps, browsers.
2. **Player** (our own, later): writes to the same journal, adds a hash of the audio to each play.

## Journal
One append-only file per device, `journal/<device>.jsonl`, one play a line:

    {"v":1,"device":"9f3a…","seq":12,"player":"org.oxycblt.auxio","title":"…","artist":"…","album":"…",
     "length_ms":215000,"start":1796376000,"offset_min":120,"played_ms":201000}

- `played_ms` is time actually spent playing: pauses do not count, seeking adds nothing.
- Anything played for 5 s or more is written (skips are data too). It counts as a *listen* after half of the track
  or 4 minutes (30 s when the length is unknown).
- `(device, seq)` names a play, so merging devices is a union with no conflicts. Syncing is copying the other
  device's file when it has grown.
- A track is, for now, its title + artist + album. Our player will add a content hash, so renaming and retagging
  keep the history.

## Players
`players` in the same folder lists every player seen, on or off. Known music players start on; browsers, video
players and messengers start off.

## Where it lives
- `music/core` (`music-core`): journal, play detection, statistics. No UI, no OS calls.
- `music/recorder` (`memrium_music`): the computer's recorder and command line.
- Android: inside Memrium Link (`Recorder.java` + `android/src/music.rs`). The phone's journal folder is the folder
  `Listening` of the Link mount.

## Sync (2026-12-07)
The Link daemon (`link/daemon/src/music.rs`) exchanges the journals with a connected phone at once and every minute
after. Every file has one writer, and a file only grows, so only its new end moves, in whole lines:
- a file the phone has more of comes to the computer's `journal/` (never one the computer writes);
- a file the computer writes (named in its `device*` files) goes to the phone when the phone has less of it.

The phone takes only that: a new `<hex>.jsonl` that is not its own, or bytes at the very end of one
(`history_append` in `android/src/link.rs`), whatever its switch for changes says. Nothing moves unless both sides keep
a history (the phone's folder exists, the computer has a `journal/`). The recorder no longer pulls on its own.

## The player (2026-12-06)
There is one program, `memrium_endorphin` (formerly Memrium Player): the media player (libmpv, video and the record view) with the music library as
a second view of the same window. With no file given it opens on the library; `B`, the View menu or the library button
in the control bar switch between the two, and the cover tile in the library's bar goes back to what is playing.
- `src/bin/memrium_player/library.rs`: the folders (`~/Music`, or the lines of `<data>/folders`; a dropped folder is added),
  songs / albums / artists, search, a compact bar. A double click makes the shown list mpv's playlist, so Next, Previous,
  repeat and shuffle are mpv's. The scan itself is `music_core::library` (lofty tags, a content hash, `library.json`;
  `memrium_music scan` runs it from the command line).
- `src/bin/memrium_player/journal.rs`: what plays as music is written to the journal as its own writer
  (`device-player`, merged like another device); films are never written. The end of the last track closes its play.
- Sound goes through mpv, so Opus plays on the computer with no `libopus` of our own. The phone still needs one.

## The phone's player (2026-12-07)
`MusicActivity.java` (launcher entry "Endorphin", the phone's Endorphin) and `MusicService.java` in `android/`:
- The songs are MediaStore's (all-files access or READ_MEDIA_AUDIO): Songs, Albums, Artists; an album or artist opens
  into its songs with a Shuffle button. Covers are `loadThumbnail` of a song of the album, kept in an LRU.
  Not listed (`MusicActivity.song`): sounds under 15 s, ringtones, notifications, alarms, recordings, and from a
  messenger's folder (Music/Telegram…) whatever has no artist tag or is under 20 s: voice messages and clips.
- Sound is the system's MediaPlayer in a foreground service (mediaPlayback): Opus, MP3, FLAC, AAC play with no codec
  of ours. A media session serves the lock screen, headphone buttons and the notification; audio focus pauses for
  calls and ducks for short sounds; headphones pulled out pause.
- What it plays goes to the same history as the other players (`Recorder.own`, player `ua.memrium.mobile.music`) when
  the history switch is on; Recorder never watches the app's own session, so nothing is counted twice.
- Statistics: the same page as on the computer (month / year / all time, the year in review, figures, bars, top songs
  and artists), from `music_core::stats::report` through `nativeReport` in `android/src/music.rs`.

## Next
- Library sync over Link; likes and playlists (newest change wins); continue on the other device.
- Import of a Spotify data export.

Done 2026-12-07: covers (`covers.rs`), the Statistics page with the year in review (`stats.rs`, `S`), the play going on
kept on disk every 5 s and written at the next start if the player was killed, the journal sync above.
