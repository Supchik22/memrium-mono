<p align="center">
  <img src="icon.png" width="128" height="128" alt="Memrium Web, light icon">
  &nbsp;&nbsp;
  <img src="icon-dark.png" width="128" height="128" alt="Memrium Web, dark icon">
</p>

# Memrium Web

A browser on WPE WebKit: the engine (`engine/`, C) draws pages without a window and hands them over as dmabufs; the browser (`src/`) is a chebrium program. `core/` is what the desktop browser, the Link daemon and the phone share: bookmarks, history, tabs, their merging and the ad blocker. See [WEB.md](WEB.md).

Part of the [Memrium desktop](https://github.com/Supchik22/memrium-desktop), built with the [chebrium](https://github.com/Supchik22/chebrium) toolkit. It builds on its own (`cargo build --release`) or with the whole desktop from memrium-desktop.

This repository is synced from the desktop's working tree; changes made here directly may be overwritten.

License: [GPL 3.0 or later](LICENSE).
