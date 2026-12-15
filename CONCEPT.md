# Memrium: concept

A desktop for Wayland that **looks the way you want**, made of programs that **stand on their own, work together, and
follow you to your phone**. One look for everything, described as data and not hard-coded; one family of programs that
runs on Memrium's own compositor and on any other Wayland desktop (KDE included).

*Rewritten 2026-12-15. The earlier version described TOML themes and three built-in templates; themes are CSS now,
there is a toolkit, a set of programs, extensions and a phone half. The old text is in git history.*

## 1. What makes Memrium Memrium

Five things. A change that goes against one of them needs a reason.

1. **One look, from one accent.** Every program, the shell, and the Qt and GTK themes draw in the same language,
   **Memrium Design** (`chebrium/docs/DESIGN.md`): a tonal palette made from one accent, depth told by tone, soft
   continuous corners, calm motion that does not bounce. It is the reference; new controls and programs are judged
   against it.
2. **A look is data.** Colours, shapes, controls and the whole feel of a theme are a `.css` file
   (`chebrium/assets/themes/*.css`): never a branch of code. Settings turns the knobs on top of a theme (accent, glass,
   roundness, depth); a theme may also decide how much of the accent is in the text (`ink-tint`).
3. **Independent, yet integrated.** Every program builds alone and runs on any Wayland desktop; none links another
   program or the compositor. Together they behave like one system, because they meet only through documented
   **contracts**: freedesktop standards first, then Memrium's own (`docs/ARCHITECTURE.md`).
4. **Glass as one renderer.** The shell's panels, windows, icons, text and wallpapers go through one GPU shader, so
   everything is consistent and alive (springs, refraction). Programs get the same through Chebrium.
5. **Your devices are one.** The desktop and the phone are two halves of one system (section 6): no cloud, no account,
   local only.

Also, for everything we make: **our own marks** (no foreign logos, no foreign fonts in the repository), **safe
failure** (a bad theme, shader or extension falls back and says so; it never leaves a black screen or damages a note),
and **private by default** (nothing is reachable until the person allowed it).

## 2. Layers

```
programs (Chebrium apps, Qt/GTK/Electron apps, anything speaking Wayland)
        │  wl_shm, dmabuf
compositor ── smithay ── windows, popups, focus, input, tiling, hot corners
        │
shell ── menu bar, Dock, launcher, Settings, notifications, widgets (they read the theme)
        │
renderer (wgpu) ── glass: refraction, blur, rim light, shadows, text, icons
        │
backend: nested (winit)  |  session (DRM/KMS + libinput + libseat)
```

Beside them, processes of their own so that a crash stays small: `memrium_portal` (xdg-desktop-portal backend),
`memrium_secrets` (Secret Service, network agent), `memrium_plugins` (the extension host), `memrium_vision` (neural
networks), the Link daemon. The map is `docs/ARCHITECTURE.md`.

## 3. Chebrium and the programs

**Chebrium** is the toolkit every program is written in: immediate-mode, GPU, with Memrium Design built in, its own
layout containers and shared pieces (search that understands transliteration and layouts, file dialogs, glass).
`chebrium/docs/DEVELOPING.md` is its API. Chebrium and the Qt style are MPL-2.0; the programs are GPL-3.0-or-later.

The family (the full table is in `docs/ARCHITECTURE.md`): Files, Terminal, View, Endorphin (music and video), Myelin
(notes), Web (browser), Packages, Monitor, Blink (camera), Maps, Legramium (Telegram), Mixer, Icons (the icon
composer), Archive, Convert, Calc, Paint, games, and Settings.

**Running elsewhere.** A program is a plain Wayland client, so it starts in KDE or GNOME (Myelin and Settings were
opened in a KDE Plasma session on 2026-12-15). It then loses only what needs our compositor: the menu bar protocol,
glass behind it, hot corners and gestures. Settings, when the shell is not there, shows the files and changes nothing.
This is deliberate (rule 1 of the architecture: a partner may be missing).

## 4. The theme

A theme is CSS: `@define-color`, selectors such as `button`, `button.primary`, `field`, `check`, `container`, `bed`,
`segmented`, `knob`, `slider`, `switch`, and `* { roundness; motion; ink-tint; font }`. Light and dark live in one file
(`@dark { }`). A user's own file in `~/.config/memrium/style.css` overrides it. The keys are listed in
`chebrium/docs/DESIGN.md`.

The shell has its own layer on top, saved as `config.toml` and rewritten live from Settings: the layout (macOS-like
menu bar with a floating Dock, or a taskbar), glass parameters, window decoration, the launcher style (Figlet, Kickoff,
Windows-like), icons, wallpapers. Everything applies at once and is saved.

## 5. Icons and wallpapers

**Icons.** Three kinds, set separately: application icons (a theme, a shape mask, a plate, tinting, per-application
overrides), the interface glyphs (Lucide by default, replaceable by a folder of SVG), and file and folder kinds. The
**Icons composer** draws icons as layers and glass, with real 3D objects, and builds a whole theme from them (the
Papirus names are covered).

**Wallpapers.** Pictures, live WGSL shaders, a generator (a GPU ray tracer making glass wallpapers), time-of-day sets.
A bad shader never breaks the desktop: the previous wallpaper stays and a message is shown.

## 6. The phone

**The rule: a Memrium program must say what it does with the phone**, even when the answer is "nothing, and here is
why". The phone is not an afterthought and not a clone: it is the other half of the same system, linked by **Memrium
Link** (`LINK.md`): local only, no account, over any IP path or a USB cable, with paired devices and a switch for every
service on the device that owns the data.

### What integration means

- **The phone is a device in the desktop.** It is in the Files sidebar with its folders and photos; its notifications
  and calls come to the desktop (a program that runs on both is not shown twice); its apps open as windows on the
  desktop, and it can be a second screen. One-time codes arrive where they are typed (the browser).
- **The desktop reaches into the phone's world.** Clipboard and "send to phone", the mouse crossing the screen edge,
  a drop into a phone window, the phone as a camera for Blink.
- **Data follows the person.** Notes, bookmarks and tabs, music and the library, files: they sync as files and small
  records, so each side keeps working alone and merges when they meet.

### When a phone version makes sense

Ask of each program. A phone version is worth making when **at least two** are true, and none of the "no" signs hold.

1. It holds **the person's own data** that they also want in a pocket (notes, music, files, codes, photos, places).
2. It is used **away from the desk**, or the phone is the better **sensor** for it (camera, microphone, GPS, touch).
3. It is a **remote** for the other device (play here, hear there; type here, paste there).
4. It makes the **phone behave as the rest of Memrium looks and works** (the launcher), so one habit serves both.

**No** signs: it needs a keyboard, a pointer and a large screen to be of any use (terminal, system monitor, package
browser, archive manager, image editing); or it only wraps something the phone already does well and we cannot add
anything to it. For those the answer is the **window** (the phone app on the desktop, or the other way) and not a port.

A phone version is **not a smaller copy**. It is its own Android program (Java views and a Rust core, `android/`) that
shares the format, the protocol and the logic (`link-core`, the notes format, the music library format) with the
desktop one, and is drawn in the phone's way.

### Where each program stands

| Program | Relation to the phone | State |
|---|---|---|
| Files | the phone as a device: folders, photos, thumbnails, writes; drop and paste into phone windows | works over Link; some parts untried live |
| Myelin (notes) | notes are Markdown files kept in step with the phone's notes folder | sync written, checked without a screen |
| Endorphin (music) | library, covers, statistics synced; a player on the phone | installed on the phone, playback there untried |
| Web (browser) | bookmarks, history, tabs, "send this page", phone codes offered at a login | written; real-phone checks pending |
| Blink (camera) | the phone as a camera, and a Blink app on the phone | the phone app's first step runs |
| Launcher | a Memrium launcher for Android (apps, Dock, sheet) | first version; the notification shade is not started |
| Phone (`memrium_phone`) | any phone app in a desktop window, a second screen, mouse crossing | works over adb; second screen untried on the phone |
| Maps | candidate: places and routes one tap away, the phone's GPS | an idea |
| Legramium | candidate only if it adds to Telegram's own app; otherwise the window | an idea |
| Terminal, Monitor, Packages, Archive, Convert, Paint, Calc, games | desktop only (the "no" signs); their results reach the phone through Files and Share | decided |

## 7. Extensions

One extension system for every program (`PLUGINS.md`): sandboxed WebAssembly run by a host process, drawing only ready
elements that Chebrium (and later the phone's renderer) show, with permissions the person can see and switch off. Notes
and the launcher have an extension point so far; Files and the browser come next. Extensions run on the phone too, so
nothing is invented that the phone cannot draw. Ours and third parties' alike.

## 8. Principles

1. **Data, not code.** Any look, layout or behaviour that can be a file is a file.
2. **A look comes from the accent**; nothing else is coloured by hand. One accent, the rest are tones.
3. **A partner may be missing.** Every integration has a fallback or hides itself; no program needs another one.
4. **Integrate through a contract, not a shortcut**: a standard first, then a documented file, bus name or command
   line, each with one writer.
5. **Say what the phone does.** Every program that holds data or is used on the go has a phone answer.
6. **Local and private.** No cloud, no account, nothing readable until allowed; the person owns each switch.
7. **Safe failure.** A bad theme, shader, extension or note falls back and tells; one Ctrl+Z takes back a change.
8. **Works nested and native.** Development in a window, real work as a session from a TTY.
9. **Ours.** Own marks, own fonts; no foreign logos in the repository.

## 9. State (2026-12-15)

Done and in use: the compositor and shell (tiling, hot corners, Exposé, Dock, launchers), Memrium Design and CSS
themes, Chebrium and the program family, icon and wallpaper tools, the secrets service, portals, Link with files,
notifications, clipboard, windows and music, the extension host with Rozbir (notes) and Emoji (launcher), tray and
Settings as separate programs.

Checked only without a screen or not yet on real hardware: the TTY session on varied hardware, the extension UI in
Myelin, the phone's second screen, the phone player's playback, most of the browser's new features.

Next, in the order we expect: permissions asked at first use and a Settings page for extensions; wasmtime and the
element renderer on the phone; a catalogue for third-party extensions; the phone side of Maps and Myelin as their own
programs where section 6 says it is worth it.
