# Memrium Web (prototype, started 2026-12-04)

A browser with a chebrium interface on WPE WebKit. nixpkgs has no WPE, so it is built here.

## Parts
- `nix/wpewebkit.nix` — WPE WebKit from the release tarball (long build, never from a flake of this repository).
- `engine/engine.c`, `nix/engine.nix` — `memrium_web_engine`: the pages (tabs) on WPEPlatform's headless display, one shown at a time.
  Commands and events are lines on stdin/stdout. Pictures go one of two ways (below).
- `../apps/web/src/` — the window, laid out like Chromium: tab strip in the top row (`tabs.rs`), toolbar with the
  address pill, ⋮ menu and bookmarks bar (`toolbar.rs`, Ctrl+Shift+B hides it, not remembered), colours (`look.rs`).

Tabs: Ctrl+T, Ctrl+W, Ctrl+Tab / Ctrl+Shift+Tab, Ctrl+1…9, middle click on a tab closes it; a link with the middle
button or Ctrl opens behind; what asks for a new window gets a new tab. All share one engine process, network and
cookies. Verified headless 2026-12-04: Ctrl+T, typing an address, Ctrl+1, background tab, switching and closing by
mouse, Ctrl+W.

## Pictures (2026-12-05)
- **Shared buffers** (`engine/buffers.h`, `shared.rs`, `chebrium::dmabuf`): the browser names the formats its compositor
  takes (`share 1 FORMAT:MODIFIER …`), the pages are drawn in one of them, and each buffer's descriptors go over a socket.
  The window puts it on a subsurface under itself: no read-back, no copy, the window's canvas is not repainted. A buffer
  is released once a newer picture of its page came and the compositor let go of it.
- **Copied pixels**, when the compositor takes none (or `MEMRIUM_WEB_COPY=1`): a two-slot file in `$XDG_RUNTIME_DIR`; a
  frame equal to the last one is not sent (WebKit draws on while an animation stands still).

Headless in the Memrium compositor, a moving square for 11 s, CPU ticks: window 627 → 40, engine 295 → 70.

Not yet: damage is not passed on, so in shared mode the compositor redraws the whole page at every frame, also for
frames that look the same; not tried live, under KWin (page corners at the bottom are expected to be square there),
on resize or full screen.

## YouTube and the mouse (2026-12-05)
YouTube stopped after about a minute with "Something went wrong": its stream protection went from "pending" to
"required" and sent no more video. The headless display told pages there was no mouse (`pointer: fine` and `hover` false);
with `wpe_display_set_available_input_devices` the protection answered "ok" and a 150 s run played without the error.
That this was the only reason is not proven. A control in Brave: driven over DevTools it failed the same way, left alone
it played on, so test YouTube without automation of that kind.

## Per-site switches and picture-in-picture (2026-12-14)
- ⋮ → This Site: allow copy and right click, allow paste, "always in front of the screen", don't hold me, dark colours or the theme's,
  hide screen size (the page is always told the screen is as big as its window and the window sits in the corner, and the
  pointer's place on the screen is its place in the page, as Firefox's "resist fingerprinting" does; the same for everyone, so
  a site cannot tell one person's screen from another's; not a way to hide being in a window: it can still be noticed),
  full screen stays in tab (the page also finds the screen and the window as big as itself while it has the screen: `screen.width` and `outerWidth` answer with the page's own size, so a player does not lay itself out for a bigger screen), say the browser is Chrome / a phone, say we are in another city (with its time zone). Kept
  in `web.toml` (`[sites]`), told to the engine in one line (`sites …`), done by `engine/sites.js`. Frames of other
  sites inside a page are not reached by the switches. Dark Colours are an inversion. Theme Colours (instead of it) write the page's
  own colours over with the theme's ground, ink and accent, light theme or dark; pictures are left alone, so is what is inside
  shadow trees, and hover effects of the page are replaced by a plain brightening.
- ⋮ → Video (speed, 10 s, controls), Clear What Covers the Page (Ctrl+Shift+X).
- **Ask Claude About an Area** is not part of the browser: it is the extension `plugins/ask-claude` (see PLUGINS.md).
  The browser only offers extensions their commands (⋮ menu and shortcuts), an area of the page, a card and marks on
  the page (`apps/web/src/extensions.rs`). Install it with `memrium_plugins install plugins/ask-claude/target/package`.
- Picture in Picture (Ctrl+Shift+P): the page's video fills a small second view of the engine's (`pip …`), its frames
  go through `FRAMES_FILE.pip` to chebrium's picture-in-picture window.

## Sound of a tab
⋮ → Sound of This Tab sends the front tab to another device; Memrium Mixer (`apps/mixer`) shows it with its title.
The sandbox hides which PipeWire stream is whose, so the browser writes its sounding tabs to
`$XDG_RUNTIME_DIR/memrium-web-audio.json` and they are matched by order (`memrium_core::sound::match_web`): with
several sounding tabs a mismatch is possible.

## Build and run

    nix-build web/nix/wpewebkit.nix --cores 6 -o ~/.local/share/memrium/wpewebkit
    nix-build web/nix/engine.nix -o ~/.local/share/memrium/web-engine
    memrium_web https://example.com

## First run (2026-12-04, headless and in KDE)
WPE built in about 1 h 50 min on 10 threads (164 MB installed). Verified: local page, typing, link hover and click,
history, Wikipedia with scrolling. One Wikipedia article took 332 MB (PSS, all processes: web 188, network 63,
engine 58, window 23); not yet compared with another browser. With two graphics cards the engine must be given the
built-in one (`WPE_DRM_DEVICE`, chosen in `engine.rs`): reading buffers of the NVIDIA card fails (`gbm_bo_map`).

## Icons and the clipboard
- Site icons come from WebKit's `page-icons` and are kept by host in `<data>/icons/` (`icons.rs`); clearing the history
  drops those of sites that are neither bookmarked nor open.
- The engine's display is headless, so its clipboard is its own. A page's copy is told to the browser, which puts it on
  the system's clipboard; before Ctrl+V / Shift+Insert on a page the browser gives the engine the system's text. Text
  only. The page's own "paste" buttons see only what was last handed over.

## Selected text
One shape per column of text, rounded at every corner (inward ones too), in the desktop's accent: `engine/selection.js` (a user script in its own world) draws the marks in a layer
and hides the page's own; text fields, and more than 3000 text pieces on screen at once, keep the plain accent colour. The layer stands before
`<body>` and takes no selection: after the body it made a drag between paragraphs leap to the end of the page.
Since 2026-12-05 the lines a selection goes past reach the edge of their column, and the shape flows into a new one
(rows grow out of and shrink into their neighbours); on scrolling and resizing it jumps with the text, as with reduced
motion.
To keep up with the pointer the layer lies in the page (scrolling moves it with the text), is drawn within
`selectionchange` rather than at the next frame, and the first step of the flow is part of that frame. Headless, a jump
of 230 px settled about 190 ms after the mouse command (370 before); the harness itself adds about 77 ms.

## Settings (2026-12-05)
A tab of their own, `memrium://settings` (Ctrl+, or ⋮ → Settings), drawn by chebrium (`settings.rs`), no engine page
behind it. Sections down the side, each with its address (`memrium://settings/privacy`; `memrium://history`,
`bookmarks`, `about` for short): search engine, home page and bringing back tabs; bookmarks bar, smooth tabs, rounded
and moving selection (engine command `marks ROUND MOVE`); usual zoom and sites with their own; bookmarks; history;
clearing it. Kept in `~/.config/memrium/web.toml`. Tabs grow in, shrink out and glide when dragged (`tabs.rs`, seats).
Seen headless: tabs coming and going, the settings tab, changing section, choosing a search engine (saved).

## New tab and local files (2026-12-05)
`memrium://new-tab` (Ctrl+T, "+", and a start with no tabs to bring back) is drawn by the browser (`newtab.rs`): a
pill that puts the keyboard in the address field, then bookmarks and the most visited sites. Like the settings it has
no engine page behind it (`Tab::own`).

Files: a path or `file://` in the address field, `memrium_web <path>`, or a file dropped on the window (dropping not
tried). Text without a named encoding is read as UTF-8. No Ctrl+O yet.

## Layouts (2026-12-05)
Settings → Look → Layout, changed live. "Two rows" (as before) or "One panel": back, forward, reload, the tabs and the
menu in one 46 px row, the front tab being the address field (`Tabs::draw_compact`, `Web::panel`). The bookmarks bar
is remembered per layout and hidden in the panel unless asked for. The front tab cannot be dragged (a press types);
the others can. Seen headless: opening and switching tabs, the settings, switching layouts both ways; dragging and the
list of offered pages in the panel not tried. More layouts (tabs at the side) would go the same way.

## Header (2026-12-05)
Settings → Look. Colour: the theme's, the accent, the page's own (`<meta name="theme-color">`, told by the engine as
`theme TAB R G B`) or one's own (ready ones or `#rrggbb`); what is written on it turns dark or light with it, and it
flows from one colour to the next. Buttons: back/forward and reload can be hidden. One panel: height, the front tab's
width, other tabs as icons only. Seen headless: page colour changing live, own colours in both layouts, the settings;
the sliders and switches not driven.

## Liquid glass (2026-12-05, optional, off by default)
Settings → Look → "Header of liquid glass", with "See-through" (10–90 %). The window's own veil gets faint, the header
paints a translucent tint of its colour (so the header colour options still apply) and the compositor puts the
blurred wallpaper behind it, bent along the window's rim (windows below do not show through). The compositor used to
leave this out for any window with a surface under it, as the page is; now it only leaves out that surface's rect
(`hole` of `Item::Surface`, `fs_surface` in `glass.wgsl`); tabs, button groups and the address pill are `ui.glass` capsules (`Colors::glass` in `look.rs`).
The glass bends only the window's own painting: the page does not pass under it (it is a surface of its own the window
cannot read; showing it there needs the engine to hand over that strip, or glass done by the compositor). Menus and
panels over the page stay solid. Seen headless: both layouts, accent colour, the settings card; the switch and slider
not driven, KWin not tried.

## Questions of a page, uploads, downloads (2026-12-05)
- `alert`, `confirm`, `prompt` and "leave this page?" are drawn over the page (`dialogs.rs`); the script waits. Enter and
  Esc answer; going elsewhere or closing the tab answers "no".
- `<input type=file>` opens the file manager's dialog (`memrium_files --choose`, started directly), with the types the
  page accepts as the first filter. Its "Paste" (Ctrl+V) answers with the files on the clipboard, or with a file made of the
  copied picture or text (`~/.cache/memrium/pasted`, kept a day).
- Downloads (`downloads.rs`): attachments, what WebKit cannot show and `<a download>` go to the downloads folder
  (`MEMRIUM_WEB_DOWNLOADS` overrides), never over a file that is there; a tab opened only for the file closes. A button
  with the list appears in the toolbar (Ctrl+J): progress, cancel, open, show in folder. The list lasts for the run.

Seen headless with a local test page, by mouse: alert, confirm (Cancel), prompt (OK with the default), choosing a file,
the three kinds of download, cancelling. Not tried: keys in the dialogs (the test hook sends none to windows), "leave
this page?", opening a downloaded file or its folder, several files at once, real sites.

## Shield: ads and trackers (2026-12-05)
EasyList, EasyPrivacy and RU AdList are fetched with `curl` into `<data>/filters` (again after 4 days), turned into
WebKit content rules by Brave's `adblock` crate (`shield.rs`) and compiled by the engine once per list text
(`<data>/filters-compiled`, ~55 MB; about 20 s of CPU the first time, then loaded at once). Every page has its own content
manager, so a site can be left alone. The shield in the address pill opens its panel (this site, everywhere, update);
Settings → Privacy lists the sites. Not there: a count of what was blocked (WebKit tells none), scriptlets, so video
ads inside YouTube are not dealt with.

Measured in the headless engine (compiled rules, fresh cache, medians of 3): pravda.com.ua load 8.8 → 2.0 s, requests
109 → 22, memory 328 → 245 MB, CPU 10.9 → 6.1 s; bbc.com/news load 6.7 → 2.9 s, 519 → 339 MB, CPU 19.5 → 9.0 s;
youtube.com no gain (CPU 13.7 → 17.1 s, 3 runs); theguardian.com first paint later with blocking (5 alternating runs,
median 1.8 → 2.6 s, load times too scattered to compare); github.com no clear difference.

## On the phone (2026-12-05)
Memrium Web for Android is a second launcher icon of the `memrium-mobile` APK (so it shares Link's pairing and
service): `android/java/ua/memrium/mobile/{BrowserActivity,BrowserTab,Sheet,Look,Prefs,Shield,Web}.java`, framework
views only, pages in the system's `android.webkit.WebView`. Store, merging and blocker are Rust (`web/core`, reached
through `android/src/web.rs`); the files in the app's `files/web` have the desktop's formats.

- A bottom panel (address pill with shield and reload; back, forward, new tab, tabs, menu), suggestions, tabs (only
  the five seen last keep their WebView), bookmarks, history with search, new-tab page, find in page, desktop site,
  full-screen video, long press on links and pictures, other programs' links after a yes, default-browser filter.
- Settings: search engine, home page, bringing tabs back, sync, shield, clearing browsing data.
- Downloads go through Android's DownloadManager (asked first); `data:` files are saved too, `blob:` ones not yet.
  Uploads use the system's chooser. Camera, microphone and location are refused.
- Shield: the same three lists, fetched by the app, matched by the `adblock` engine in `shouldInterceptRequest` and in
  service workers. WebView does not say what a request is for, so it is guessed from `Accept` and the name; redirects
  and WebSockets are not seen; only per-site hiding rules are applied, no scriptlets.
- WebView's Safe Browsing is left as the system has it (it asks Google about suspicious addresses).

Build and install (nothing is downloaded; see `android/env-local.sh`):

    source android/env-local.sh && android/build.sh              # android/build/memrium.apk
    adb install -r android/build/memrium.apk                     # or: android/build.sh --install

Verified: the APK builds and its native methods match the Java declarations; the store, merging and blocker are tested
on the computer. **Not yet run on a phone or emulator at all.**

## Sync with the phone (2026-12-05)
Bookmarks (both ways, removals too), history, open tabs and "send this page to the other device", over a Memrium Link
session (service `web`, see `../LINK.md`). No new pairing and no new port.

**Two switches, both off at first.** Computer: Settings → General → Phone. Phone: the browser's Settings → Sync with
the computer (asks first; turned off by "Forget the computer" and by pairing anew). Until the phone has answered with
its switch on, the computer sends it nothing of its own. Only `http`/`https` addresses travel: no files, scripts or
own pages, nothing with blanks or control characters (the desktop engine is told addresses by line). No cookies,
passwords or site data.

**Who does what.** The computer asks, the phone answers: the phone holds a `Watch` stream open and says when something
changed there; `memrium_link` (`link/daemon/src/web.rs`) looks at the browser's files every 3 s while the computer's
switch is on and a phone is connected. The browser never talks to the network for this; it and the daemon meet in
`<data>/memrium/web/sync/` (table in `core/src/desk.rs`). A page sent from the phone raises a notification; the
running browser opens it as a sleeping tab, else it waits for the next start (a click on the notification starts the
browser, `MEMRIUM_WEB_CMD` overrides). On the phone the same: a notification when the browser is not on screen.

**Merging** (`core/src/merge.rs`):
- bookmark, by address: the later change wins, removal included; at the same millisecond removal wins. A change made
  here is always stamped later than the record it changes, so a fast clock on the other side cannot pin a record.
- visit, by address: later time, higher count (not the sum), the later visit's title.
- clearing the history is local: the other device keeps its own, and nothing as old comes back from it.
- sent pages carry a random id, are repeated until acknowledged and opened once.
- the first exchange of a connection carries everything (in parts of about 2 MB), later ones only changes.

Not there: deleting single history entries, favicons between devices,
sync while the phone's Link service is not running.

Tests: `cargo test -p memrium-web-core --features shield` (merge rules, both ends exchanging, lost answers, switches)
and in `link/`: `cargo test -p memrium-link web::` (the daemon against a phone store over a real paired session).
The desktop side's menu, settings switch and taking in of the inbox were seen in a headless compositor with a made-up
inbox; the daemon has not been run as a whole, and no real phone has taken part.

## Behaviour as in Chromium
Context menu (drawn by the browser for what WebKit reports under it, `page.rs`), find in page (Ctrl+F, F3 / Ctrl+G),
zoom per site (Ctrl +/−/0, Ctrl+wheel, `zoom.rs`), full screen for videos and F11, tabs reordered by dragging,
Ctrl+Shift+R, Ctrl+K / Ctrl+E, F6 / Alt+D, Alt+Home, Alt+Enter in the address field, Esc stops loading.

## Not there yet
Tearing a tab off, pictures on the clipboard, permissions (all denied), input methods, HTTP passwords and certificate
errors, a crashed page process, WebRTC, DRM video, extensions.

## Ideas discussed 2026-12-04 (not built, in rough order)

1. **Measure first**: memory and start-up of the prototype against Brave, once WPE is built.
2. **Cheap wins in the browser**: content blocker, sleeping background tabs, JavaScript off per site.
3. **Reader mode** drawn by chebrium. Later, as an experiment, a small renderer for simple pages (Blitz; check its
   state first) and measure what it really saves. No engine of our own from scratch.
4. **Web widgets as snapshots**: load, render a frame, keep the picture, close the page; refresh on a schedule; live
   only under the pointer. Local files only unless the user allows more.
5. **Live web wallpapers**, after dmabuf frames: paused when covered, when the screen is off and on battery.
6. **memrium-web service**: all pages (browser, wallpapers, widgets) in one cgroup, told by the compositor about a
   fullscreen game: stop wallpapers and freeze widgets; limit CPU; under memory pressure `memory.reclaim` into
   zram/swap; after long play freeze background tabs (cgroup freezer) or drop wallpapers. Never touch what plays
   sound, calls, screen sharing, camera, downloads, or a tab the user pinned awake. Later possibly a game mode for
   any background program.

## Buttons of your own (2026-12-17)

A right click on an entry of the ⋮ menu puts it beside the button (again: takes it off); submenus too, their button
opens them. A right click on a button takes it off, a drag moves it. Kept as `tools` in `web.toml`
(`apps/web/src/pinned.rs`). Checked by the window test with a made-up pointer; not used with a real mouse yet.

"This Site" left the ⋮ menu for the card under the shield (switches, browser disguise, place); a right click on a
switch there pins it.
