<p align="center">
  <img src="icon.png" width="128" height="128" alt="Memrium Music, light icon">
  &nbsp;&nbsp;
  <img src="icon-dark.png" width="128" height="128" alt="Memrium Music, dark icon">
</p>

# Memrium Music

The listening history: `core/` keeps the library and the journal of what was played (used by [Memrium Endorphin](https://github.com/Supchik22/memrium-endorphin) and the phone), `recorder/` notes what any MPRIS player plays. See [MUSIC.md](MUSIC.md).

There is no workspace at the top: build a part with `cargo build --release --manifest-path recorder/Cargo.toml`.

Part of the [Memrium desktop](https://github.com/Supchik22/memrium-desktop), built with the [chebrium](https://github.com/Supchik22/chebrium) toolkit. It builds on its own (`cargo build --release`) or with the whole desktop from memrium-desktop.

This repository is synced from the desktop's working tree; changes made here directly may be overwritten.

License: [GPL 3.0 or later](LICENSE).
