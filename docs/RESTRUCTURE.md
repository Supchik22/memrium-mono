# Restructuring Memrium (started 2026-12-12, branch `restructure`)

## What we want

1. **Light programs.** A small program (Snake, a password prompt) should be a few MB, not 12. A program pays only for what it uses.
2. **Self-contained programs.** Each lives in its own folder with its own `Cargo.toml` and builds without the compositor.
3. **Shared pieces, one copy.** Looks (`chebrium`: highlight, tooltip, card, tabs, search) and abilities (speech, reminders, icons, vision)
   exist once, as small crates with narrow dependencies; programs plug them in. See `chebrium/docs/DEVELOPING.md`, "the shared ones".
4. **They work together like Apple's** (Continuity, one clipboard, one search, one look): that comes from the shared crates and the shell's
   services (D-Bus), not from programs knowing each other.

## Where we start (2026-12-12)

- 34 programs are `src/bin/memrium_*` of one package `memrium-de`, next to the compositor; any change in the shell library rebuilds them.
- Almost none uses the shell library: only `notes` (remind, notes store, speech), `web` (notes), `portal` and `settings` (theme).
- `memrium-core` is one 18 000-line crate: icons on the GPU, ONNX vision, PDF, archives, D-Bus disks ... Every program that links it
  carries all of that.
- Sizes (release, no strip, no LTO): compositor 60 MB, blink 50, view 37, files 33, settings 22 ... Snake 12.5, askpass 12.5.
  There is no `[profile.release]` at all.

## Target tree

```
chebrium/      toolkit (looks and widgets, find, glide ...)
crates/        abilities, one crate each: speech, notes-core (remind + store), vision, icons, files-core, system ...
shell/         compositor and its library (today src/)
apps/<name>/   one crate per program (files, monitor, archive, notes, endorphin, legramium, ...)
services/      secrets, portal, askpass, widgets
phone/         android
link/ music/ web/   ecosystems with their own core crates
tools/ docs/ nix/ assets/ themes/ vendor/
```
One repository and one workspace stay: a change to a shared piece and to the programs that use it is one commit.

## Steps (each ends with a green build of what moved)

0. Release profile: `strip`, thin LTO, `panic = "abort"` where it is safe; measure.
1. Programs that do not use the shell library move to `apps/<name>/` (Monitor first, to find the recipe). Manifest from `split/<repo>/`.
2. Cut `memrium-core` into crates by ability; `speech` and `notes-core` (remind + notes store, moved out of the shell) first.
3. `notes`, `web` then depend on those; `portal`, `settings` depend on the `shell` library.
4. `src/` becomes `shell/`; `tools/github-repos.map` becomes "folder -> repository"; remove litter from the root.
5. Last: rename the folder `liquid-de` -> `memrium` (move the Claude memory directory with it; the `target` cache rebuilds).

## Rules while moving

- Do it on `restructure`; `main` keeps working. Build after every program moved.
- Move files with `git mv` so history follows.
- When a path appears in docs, `install.sh`, `flake.nix`, `nix/` or `tools/`, change it in the same commit.
- Never leave two copies of a shared piece: move the programs that had their own in the same change.

## Done

- 2026-12-12, step 1: 18 programs moved to `apps/<name>/` (monitor archive calc convert files icons paint snake term view endorphin
  legramium maps blink chess lightsout tictactoe packages); `games_ui` and the terminal's `fonts` became `chebrium::games` and
  `chebrium::fonts`. All built with `cargo build --release`; none was run yet after the move.
- A new program goes into both `members` and `default-members` of the root `Cargo.toml`, or the installation leaves it out.
- Keep builds light on the laptop: `nice -n 19 cargo check --release -j 4` to verify, full builds only when the files are needed.

- 2026-12-12: notes, web and phone moved too (21 programs in `apps/`). `notes`, `remind` and `speech` were already in
  `memrium-core` (the shell only re-exports them), so Notes and Web now use it directly; only Portal and Settings still need the shell.
- 2026-12-12: 24 dependencies the shell package no longer used were removed from it (`cargo check` passes).

- 2026-12-12, step 2 begun: `cutout`, `ocr`, `semsearch` became `crates/vision` (`memrium-vision`). Only the viewer and the shell
  carry tract/onnxruntime now; `memrium-core` does not. `cargo check` passes.

- 2026-12-12: the shell no longer runs the networks itself: it asks `memrium_vision` (in `crates/vision`; `client` / `serve`).
  The compositor went from 60.2 to 40.0 MB. Tried outside a session: lift, search, and reading text (with a newer glibc: the
  dev shell's is older than onnxruntime needs, as before). The Copilot screen and Figlet's search are not tried live.

- 2026-12-12, step 4: the shell is in `shell/` (with `examples/` and `protocols/`); the root is a virtual workspace. Starts
  headless from there.
- 2026-12-12: `tools/sync-github` follows the layout and takes each split manifest's dependencies and features from the real
  one (`tools/split-manifest.py`). Dry run done; all 32 crates of the synced copies pass `cargo check` together. Not pushed.
- 2026-12-12, step 5: the folder is `memrium`; `liquid-de` stays beside it as a link, because the SDDM session in /etc/nixos,
  the phone programs' .desktop files and others name the old path. Remove the link only after those are written again.
- Leftovers from the root were moved to `~/Data/liquid-de-litter`, not deleted.
- Tests (`--lib --bins`): 5 fail, all in files the move did not touch (3 fettle, 1 icon renderer on the card, 1 theme in
  chebrium).

## Still to do

- Try the Copilot screen and Figlet's search live (they go through `memrium_vision` now).
- Push to GitHub: `tools/sync-github --push`.
- Settings as a program of its own (monitors, wallpapers, previews), then the built-in window goes.
- Maybe: icons out of `memrium-core`, a shared web view, the `dist` profile for installs.
