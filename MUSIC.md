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
- Android: inside Memrium Link (`Recorder.java` + `android/src/music.rs`). The paired computer reads the phone's
  journal as the read-only folder `Listening` of the Link mount.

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

## Next
- Library sync over Link; likes and playlists (newest change wins); continue on the other device.
- Cover art in the list and the bar; the player on the phone (libopus).
- Year in review screen; import of a Spotify data export.
- A play is written when it ends: a killed player (SIGTERM at logout) loses the track that was going on.
