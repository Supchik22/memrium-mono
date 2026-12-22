# Memrium architecture

This is the map of the whole tree: which processes there are, what each part owns, how the parts talk, and where new
code goes. `README.md` says what Memrium does and how to run it; `chebrium/docs/DEVELOPING.md` is the toolkit's API;
`LINK.md`, `MUSIC.md` and `web/WEB.md` describe their subsystems in depth. This file is the glue between them.

Keep it true: when a change adds a process, a file other programs read, a D-Bus name or a crate, update the matching
section here in the same commit.

## The principle: independent, yet integrated

Every Memrium program stands on its own: it builds from its own repository, runs on any Wayland desktop, and no program
links another one or the compositor. Yet together they behave like one system: a theme switch reaches every window,
Files is everyone's open/save dialog, a picture opens in View and a song in Endorphin, a program's menus sit in the
shell's menu bar. Both halves hold because programs meet only through **contracts** (section 5), never through code:

| how they meet | examples |
|---|---|
| **starting each other** by binary name with plain arguments (`fsops::own_program`: next to the running executable, else `PATH`) | Files → View, Endorphin, Archive, Convert, Properties; the portal → Files as a dialog, Share |
| **freedesktop standards** first | `.desktop` + `mimeapps.list` (Open With), `FileManager1`, portals, StatusNotifierItem, MPRIS, notifications, the thumbnail cache, MIME types in drag-and-drop and the clipboard |
| **Memrium's own contracts** where no standard exists, each documented and with one writer | `appearance.toml` (the look), the AppMenu bus name (menus), app ids `memrium_<name>` (the Dock knows its own), Link exchange folders (phone sync) |

Rules that follow from it:

1. **A partner may be missing.** Every integration has a fallback or hides itself: a file opens with `xdg-open` when
   View is not installed; a program off Memrium keeps its own menus and default look.
2. **Integrate through a contract, not a shortcut.** If two programs need to share something new, define it as a file
   format, a bus interface or a command line in section 5, not as a shared module that one imports from the other.
3. **Shared code is a library, not a program.** What several programs need (Chebrium, the `core` crates, the format
   `memrium-core`) has no UI of its own and no knowledge of who calls it.

## 1. Names

| name | what it is |
|---|---|
| **Memrium** | the desktop as a whole (crate `memrium-de`, binaries `memrium_*`, config `~/.config/memrium/`) |
| **Chebrium** | the UI toolkit every Memrium program is built on (`chebrium/`); knows nothing about the desktop |
| **the shell** | everything the compositor draws itself: bars, Dock, menus, Launchpad, overview, Settings, Fettle, OSDs, desk widgets |
| **Fettle** | the Control Center dropdown (`src/controlcenter*`, `shell/src/bin/memrium_compositor/fettle_feed.rs`) |
| **Figlet** | the launcher/search (`shell/src/launcher.rs`, `shell/src/figlet.rs`) |
| **Jelly Glass** | the look: the glass shader of the shell (`shell/src/glass.wgsl`) and the `Jelly` control texture of Chebrium |
| **Link** | the phone ↔ desktop ecosystem (`link/`, `android/`, `LINK.md`) |
| **Endorphin**, **Legramium**, **Blink** … | programs: media player, Telegram client, camera (full list in section 4) |

## 2. Processes at run time

```
                         ┌────────────────────── memrium_compositor (one process) ───────────────────────┐
  DRM/KMS + libinput ───►│ backend: session (TTY) │ nested (winit window) │ headless (offscreen, tests)    │
                         │ smithay: Wayland + XWayland ── state.rs (windows, focus, input routing)          │
                         │ shell: theme · scene · widgets · Dock · Fettle · Settings · overview · OSD     │
                         │ renderer (wgpu): wallpaper → client surfaces → glass panels → cursor           │
                         │ D-Bus services: Notifications, StatusNotifierWatcher, AppMenu, FileManager1    │
                         └───────▲─────────────────────▲─────────────────────▲────────────────────────────┘
                                 │ Wayland             │ D-Bus (session)     │ files in ~/.config/memrium
          ┌──────────────────────┴──────┐  ┌───────────┴───────────┐  ┌──────┴───────────────────────────┐
          │ own programs (chebrium::app)│  │ helper daemons        │  │ foreign programs                  │
          │ memrium_files, _term, _view │  │ memrium_portal        │  │ GTK / Qt / Electron / SDL / X11   │
          │ _endorphin, _notes, _web …  │  │ memrium_secrets       │  │ follow the look through           │
          │ desk widgets (ext:<name>)   │  │ memrium_link          │  │ gtk-memrium.css, qtstyle/,        │
          └─────────────────────────────┘  │ memrium_agent, _music │  │ the Settings portal               │
                                           └───────────────────────┘  └──────────────────────────────────┘
```

* **One compositor process** owns the screen, input, every window and all of the shell. The shell is not a separate
  client: Settings, Fettle, the Dock and the menus are drawn by the compositor's own renderer with Chebrium widgets
  painted on the GPU (`renderer::PanelDraw`).
* **Own programs** are ordinary Wayland clients on `chebrium::app` (software-drawn `wl_shm` buffers). The shell treats
  them like any other app; it only knows their app ids (`src/apps.rs`).
* **Helper daemons** are started by the session (`session.rs`: `memrium_secrets`, `memrium_agent`, `memrium_link`) or by the bus on first use
  (`memrium_portal` via `session/portal/`). Each one can die and restart without taking the desktop down.
* **Foreign programs** get the look through files and standard interfaces only, never through private protocol.

Backends (`shell/src/bin/memrium_compositor/`): `session.rs` (DRM/KMS, libinput, libseat; `--session`), `nested.rs` (a winit
window in the host desktop; the default) and `headless.rs` (`--headless --shot out.png`; what tests and screenshots use).
Everything above the backend is shared.

## 3. Source tree

The root is a Cargo workspace; some subsystems are separate workspaces because they also build for Android or carry
their own heavy dependencies.

| path | workspace | what lives there |
|---|---|---|
| `chebrium/` | root member | the toolkit (≈30 modules: `app`, `ui`, `widgets`, `form`, `popmenu`, `appmenu`, `theme`, `soft`, `canvas`, `spring`, `anim`, `record`, `picture`, `text`, `lucide`, `mobile` …) |
| `core/` | root member (`memrium-core`) | what programs share with the shell: apps and launching, file operations, MIME handlers, thumbnails, archives, menu entries, icon documents and their renderer, cut-out and OCR, wallpapers |
| `crates/sommerso-engine/` | member (`sommerso-engine`) | the engine of Sommerso: documents of layers, their format, glass, 3D objects, SVG; no toolkit and nothing of the desktop. `memrium-core` re-exports it and adds the icon library and themes |
| `shell/src/lib.rs` + `src/*.rs` | root (`memrium-de` lib) | the shell's library: theme, renderer, scene, widgets, settings, cursor, Fettle …; re-exports `memrium-core` (`memrium_de::apps` is `memrium_core::apps`) |
| `shell/src/bin/memrium_compositor/` | root | the compositor binary: backends, protocol handlers, shell panels, D-Bus services |
| `src/bin/memrium_<app>/` | root | one folder per program; each becomes its own public repository (section 8) |
| `src/*.wgsl` | root | shaders: `glass.wgsl` (all shell surfaces), `icons.wgsl`, `reveal.wgsl`, `downscale.wgsl` |
| `secrets/` | root member | `memrium_secrets` (Secret Service + NetworkManager agent), `memrium_agent` (polkit agent, drive mounting) |
| `widgets/` | root member | desk widgets that are programs of their own (`memrium_widget_<name>` + `manifests/`) |
| `link/` (`core`, `daemon`) | own | Link protocol core (also built for Android) and `memrium_link` |
| `music/` (`core`, `recorder`) | own | listening history shared with the phone, `memrium_music` |
| `web/` (`core`, `engine`) | `core` is a root dependency | browser records and sync; the WPE WebKit engine in C |
| `android/` | own | the phone launcher and Link app (Rust + Java) |
| `blink/android/` | own APK | Blink on the phone (`ua.memrium.blink`): Java Views over a Camera2 SurfaceView, built by its own `build.sh` |
| `qtstyle/` | CMake | the Qt style plugin `libchebrium.so` that paints Qt programs in the shell's look |
| `session/` | — | session script, `.desktop`, portal config, NixOS session module |
| `nix/`, `default.nix`, `flake.nix`, `shell.nix` | — | packaging; build with `nix-shell --run 'cargo …'` |
| `themes/` | — | the built-in templates (TOML) |
| `tools/` | — | dev scripts: `dev-install.sh`, `sync-github`, `idle-cpu.sh`, profiling and theme helpers |
| `vendor/` | — | patched third-party crates (vello for `hayro`, grammers for Legramium) |
| `split/<repo>/` | — | the public repositories' own `Cargo.toml`/`README.md` (section 8) |

### Inside the compositor

| file | owns |
|---|---|
| `main.rs` | argument parsing, picking the backend, the event loop |
| `state.rs`, `state/` | `State`: windows, popups, surface textures, focus, move/resize, input routing, the frame |
| `handlers.rs`, `protocols.rs`, `role.rs`, `xwm.rs` | smithay handlers and the protocols we add (gtk-shell, screencopy, ext-capture, Plasma bits); XWayland |
| `dock.rs`, `panels.rs`, `*_panel.rs`, `flyout.rs`, `overview*.rs` | shell surfaces that need compositor state (the rest is in `src/`) |
| `notify.rs`, `tray_service.rs`, `appmenu_service.rs`, `dbusmenu_bridge.rs` | D-Bus services the shell answers |
| `desk_widgets.rs`, `desk_apps.rs` | desk widgets drawn in-process and those that are programs (`memrium.widget.<name>`) |
| `launch.rs`, `hibernate.rs`, `appscope`-related code | starting programs in their own systemd scopes, freezing them |
| `screencopy.rs`, `ext_capture.rs`, `screenrec.rs`, `record.rs` | screenshots, screen sharing (PipeWire), recording |

Rule of thumb: code that needs `State` (windows, seat, outputs) lives in the compositor folder; shell code that only
needs the theme and a painter lives in `src/`; what a program needs too lives in `core/`.

## 4. Programs

All are Chebrium apps unless noted. "Uses" lists what they take from `memrium-core` beyond Chebrium; only the shell's
own tools (`memrium_portal`, `memrium_kdetheme`, `memrium_themecheck`) use `memrium_de`.

| binary | what | uses from `memrium_core` |
|---|---|---|
| `memrium_files` | file manager; also the FileChooser dialog (Quick Look: `memrium-quicklook`) | `apps`, `files`, `fsops`, `mimeapps`, `thumbs`, `thumbcache`, `archive`, `recent`, `icondoc`, `menu` |
| `memrium_term` | terminal (alacritty_terminal) | — |
| `memrium_view` | image viewer, object cut-out, Live Text | `cutout`, `ocr`, `fsops` |
| `memrium_endorphin` | media player (libmpv) and music library | — |
| `memrium_myelin` | Markdown notes, phone sync | — |
| `memrium_web` | browser (WPE WebKit, `memrium_web_engine`) | — |
| `sommerso` | icon composer, builds the icon theme | `iconrender`, `icondoc`, `solid`, `svgedit`, `colour`, `appleicon`, `apps`, `wallpapers` |
| `memrium_packages` | nixpkgs / Flathub / flakes browser | `apps`, `mimeapps` |
| `memrium_monitor` | processes and load | `sysmon`, `gpu`, `fsops`, `apps` |
| `memrium_blink` | camera (V4L2 / portal + PipeWire) | — |
| `memrium_maps` | OpenStreetMap, 2D and 3D | — |
| `memrium_legramium` | Telegram client (grammers) | — |
| `memrium_archive`, `memrium_convert`, `memrium_props` | archive manager, picture converter, file properties | `archive`, `fsops` |
| `memrium_calc`, `memrium_paint` | calculator, bitmap editor | — |
| `memrium_snake`, `memrium_chess`, `memrium_tictactoe`, `memrium_lightsout` | games (the last three share `chebrium/src/games.rs`) | — |
| `memrium_phone` | a phone app in a desktop window (Link) | — |
| `memrium_share` | the "what to share" chooser the ScreenCast portal starts | — |
| `memrium_portal` | xdg-desktop-portal backend (not a window) | `memrium_de::theme::Config`, `memrium_de::gtkcss` |
| `memrium_askpass` | passphrase prompt for `memrium_secrets` and `memrium_agent` | — |
| `memrium_vision` | the neural networks as a process of their own, started on demand by the shell (reading the screen, lifting objects, search by meaning) | `memrium-vision` |
| `memrium_semindex` | background CLIP indexer for search by meaning | `semsearch` |
| `memrium_preview`, `memrium_testclient`, `memrium_appscan`, `memrium_themecheck`, `memrium_tray_demo`, `memrium_grab`, `memrium_kdetheme` | developer tools | various |

## 5. Contracts between parts

Programs never link into each other (see the principle above). They meet through four kinds of contract, and each
contract has one owner who writes it and documents its format.

### 5.1 Files

`~/.config/memrium/` (`chebrium::paths::config_dir`; the shell's `theme::config_dir` is the same function), with the
owner of each file:

| file | owner | read by |
|---|---|---|
| `config.toml` | shell (Settings) | shell; `memrium_portal` |
| `themes/*.toml` | user / Settings | shell |
| `appearance.toml` | shell, written on every look change (`theme::appearance_text`) | every Chebrium program (`chebrium::theme::Appearance`, watched live; `CHEBRIUM_APPEARANCE` overrides the path), the Qt style; the test `theme::appearance_contract` checks every template reads back as written and every key has a reader |
| `gtk-memrium.css` | shell (`shell/src/gtkcss.rs`) | GTK programs |
| `files.toml` | `memrium_files` | `memrium_files` (watched live), the shell's desktop icons |
| `app-rules.toml`, `soft-apps.txt` | shell | shell (per-app rules, fractional-scale fixes) |
| `dock`, `launchpad.toml`, `clipboard*`, `notifications.toml`, `gpu.toml` | shell | shell |
| `phone.toml` | shell (Settings → Phone) | shell, `memrium_link` |
| `<app>.toml` (`blink`, `maps`, `legramium`, `web` …) | that program | that program only |

`~/.local/share/memrium/` holds data (thumbnails, models, semantic index, Link state, music, web exchange folder);
`~/.cache/thumbnails` follows the freedesktop thumbnail spec so other file managers share it.

A file read by more than one program is a public format: change it compatibly (new fields with defaults), never rename
a field in place.

### 5.2 Wayland

The compositor speaks the standard protocols (xdg-shell, xdg-decoration, xdg-activation, fractional-scale, viewporter,
dmabuf, drm-syncobj, cursor-shape, data-device, data-control, pointer-constraints, relative-pointer, text-input,
input-method, virtual-keyboard, idle-inhibit, foreign-toplevel-list, xwayland-shell) plus gtk-shell (`shell/protocols/`),
screencopy and ext-image-capture. Own programs need nothing beyond these: anything Memrium-specific goes over D-Bus or
files, so the programs also run on other desktops.

The shell recognises its own programs by app id: `memrium_<name>` for programs, `memrium.widget.<name>` for desk widgets.

### 5.3 D-Bus

| name | served by | for |
|---|---|---|
| `org.freedesktop.Notifications` | compositor | notifications |
| `org.kde.StatusNotifierWatcher` | compositor | tray icons (+ `com.canonical.dbusmenu` client) |
| `com.canonical.AppMenu.Registrar` | compositor | global menu of Qt/KDE programs |
| `io.github.supchik22.Memrium.AppMenu` | compositor | global menu of Chebrium programs (`chebrium::appmenu::Client`) |
| `org.freedesktop.FileManager1` | compositor | "show in folder" → `memrium_files` |
| `org.freedesktop.impl.portal.desktop.memrium` (FileChooser, Settings, ScreenCast) | `memrium_portal` (the picture for ScreenCast comes from the compositor over PipeWire) | portals for all toolkits |
| `org.freedesktop.secrets`, NM `SecretAgent` | `memrium_secrets` | passwords, Wi-Fi keys |
| `org.freedesktop.PolicyKit1.AuthenticationAgent` | `memrium_agent` (`secrets/src/session_agent/`) | polkit prompts; it also mounts removable drives |

The shell is a client of NetworkManager, BlueZ (via tools), UDisks2, logind, systemd and MPRIS. Own interfaces live
under `io.github.supchik22.Memrium.*`.

### 5.4 Link

Desktop ↔ phone traffic goes only through `memrium_link` (encrypted session from `link/core`). Programs that sync with
the phone (Notes, Endorphin, Web) exchange data with the daemon through folders under `~/.local/share/memrium/`, never
by opening their own network connections. Formats: `LINK.md`, `MUSIC.md`, `web/WEB.md`.

## 6. Drawing

```
           Chebrium widgets (ui, form, widgets, popmenu …)
                         │ written against chebrium::draw::Draw
           ┌─────────────┴─────────────┐
   soft canvas (CPU, wl_shm)     renderer::PanelDraw (GPU, inside the compositor)
   every program                 Settings, Fettle, menus, Dock cards
```

* The compositor's frame (`shell/src/renderer.rs`, `state/render.rs`): the wallpaper is baked once; client surfaces are
  textures; shell surfaces are instances of the one glass shader (`glass.wgsl`) whose parameters come from the theme;
  damage tracking skips unchanged frames.
* Programs: `chebrium::app` redraws only after input or while a spring is moving; `chebrium::record` repaints only the
  changed boxes. An idle program uses no CPU, an idle desktop does not redraw (`tools/idle-cpu.sh` checks this).
* Control textures (Keys, Flat, Mono, Jelly; Glass, Soft, Pearl and Frost were removed and read as Jelly) are a Chebrium style choice the shell passes to programs in
  `appearance.toml`.

## 7. Layering rules

Dependencies point one way:

```
chebrium  ◄──  memrium-core (core/, over sommerso-engine)  ◄──  memrium-de lib (src/)  ◄──  memrium_compositor
    ▲                 ▲
    └──── programs ───┘
link/core, music/core, web/core: no UI; used by the daemon, the programs and Android
```

1. **Chebrium never depends on Memrium.** If a widget needs desktop data, the desktop passes it in (as `appearance.toml`
   or an argument). What every program needs (the config folder `chebrium::paths`, SVG pictures `Pic::from_svg`)
   belongs in Chebrium, so a program that needs nothing else does not link the shell's library.
2. **Programs never depend on the shell.** They use Chebrium and `memrium-core`, never `memrium-de`. Here the programs
   are binaries of the `memrium-de` package and could still reach it, but their own repositories have no such
   dependency, so the `memrium-desktop` workspace build catches a slip. `memrium-core` never uses the shell either: it
   has no Wayland server, no compositor state, no shell renderer.
3. **The shell owns the look.** Programs read it; they do not write `config.toml` or `appearance.toml`.
4. **Data is configuration.** A new look is a theme field with a default, not a code path; Settings edits the field.
5. **Each shared file or bus name has one writer** (section 5).
6. **Failures stay local.** A bad theme or shader falls back to the built-in one; a crashing helper or program does not
   take the session down.
7. **Shared cores have no UI and no platform calls**, so the same code runs on the desktop and the phone.

### Where new code goes

| it is … | put it in |
|---|---|
| a widget, a control texture, an animation, text/icon drawing | `chebrium/` |
| part of the shell that needs windows, input or outputs | `shell/src/bin/memrium_compositor/` |
| shell logic only the shell needs | a module in `src/` |
| logic or a data format that a program also needs | a module in `core/` (re-exported by `shell/src/lib.rs`) |
| a new window people open from the Dock | a new program `src/bin/memrium_<name>/` on `chebrium::app` (+ `tools/github-repos.map`) |
| logic shared with the phone | a `core` crate with no UI |
| a background service | its own binary, started by the session or the bus, with a D-Bus name under `io.github.supchik22.Memrium` |

## 8. Build, run, test, publish

* Build: `nix-shell --run 'cargo build --release'` (never `nix develop` in this folder: it copies the whole tree).
* Run: nested by default (`target/release/memrium_compositor`), a real session through `session/memrium-session`,
  a dev build in the real session through `tools/dev-install.sh`.
* Test without a screen: `--headless --shot out.png --after-ms N`, plus `MEMRIUM_TEST_*` variables that script a
  click or open a panel at a given time. `MEMRIUM_*` variables are debug switches; anything a user should set belongs
  in `config.toml` instead.
* Publish: this tree is the single source. `tools/sync-github` mirrors folders into the public repositories at
  `github.com/Supchik22/<repo>` as listed in `tools/github-repos.map`; each repository's own `Cargo.toml` and
  `README.md` live in `split/<repo>/`.

## 9. Known seams

Places where the code does not yet follow the rules above, in rough order of value:

* **`state.rs` is 6 800 lines.** Natural pieces: input routing, focus/stacking, interactive move/resize.
* **Files offers what may not be there.** "Convert to…", "Compress" and "Properties" start `memrium_convert`,
  `memrium_archive` and `memrium_props` without checking they are installed; with the program missing the entry does
  nothing (rule 1 of the principle). Opening a file already falls back to `xdg-open`.
* **Two colour conventions.** `colour` keeps hue in degrees and lower-case hex (the icon tools), `colour::unit` hue
  0 .. 1 and upper-case hex (theme files, folder colours). Both are in `memrium-core`; merging them changes what files
  already hold, so it waits for a reason.
* **Docs drift.** `README.md` lists only part of the programs, and `CONCEPT.md` (the original concept) has a roadmap
  from the first weeks; this file is the current map.
