<p align="center">
  <img src="icon.png" width="128" height="128" alt="Memrium Mixer, light icon">
  &nbsp;&nbsp;
  <img src="icon-dark.png" width="128" height="128" alt="Memrium Mixer, dark icon">
</p>

# Memrium Mixer

The sound of the desktop as cards and wires, on PipeWire.

- What plays and listens is on the left, the devices are on the right. Drag a program to a device and its sound goes there; with Ctrl it goes there too.
- Volume, balance and level meters for every program, with the left and the right channel wired apart when needed.
- Effects per program, a cleaner microphone (RNNoise), and music that gets quieter during a call.
- A Patch view of nodes: any output to any input, with blocks of your own.

It runs `pw-dump`, `pw-link`, `pw-metadata`, `pw-record` and `wpctl`, so PipeWire and WirePlumber have to be installed.

Part of the [Memrium desktop](https://github.com/Supchik22/memrium-desktop), built with the [chebrium](https://github.com/Supchik22/chebrium) toolkit. It builds on its own (`cargo build --release`) or with the whole desktop from memrium-desktop.

This repository is synced from the desktop's working tree; changes made here directly may be overwritten.

License: [GPL 3.0 or later](LICENSE).
