# Developing a Chebrium app: working reference

A cheat sheet for writing and testing programs on `chebrium` (the README says *why*, this says *how*). Everything here
was read from the sources (`chebrium/src/*.rs`) and from the biggest app, `apps/sommerso/src/main.rs`. For the
look of a window see the skill `.claude/skills/chebrium-app-design`.

## 1. Mental model

- **Immediate mode.** `App::draw(&mut self, ui, size, host)` runs once per frame and calls widgets; there is no widget
  tree. State lives in the app struct. Rectangles are `[x, y, w, h]` in **logical** pixels, colours `[f32; 3]` straight
  RGB 0..1, alpha is a separate argument.
- A frame is produced only after input or while something animates (`State::animating()`); `host.redraw = true`
  forces one more. Idle programs draw nothing.
- Input is level + edge: `ui.mouse`, `ui.held` (button down), `ui.click` (the frame the press began), `ui.double`,
  `ui.scroll` (wheel, + is down), `ui.mods` (`ctrl/alt/shift`). There is **no release event**: a drag ends when
  `ui.held` turns false. Only the left button reaches `Ui`; other buttons come through `App::raw_pointer`.
- Hover = `ui.hit(rect)`. Clicking = `ui.hit(r) && ui.click`. Ask for a cursor with `ui.want_cursor(Cursor::..)`
  (`Default Text Pointer Grab Grabbing Move ResizeH ResizeV ResizeNwse ResizeNesw NotAllowed Wait Crosshair`).
- To make something under a popup deaf, overwrite `ui.mouse = [-1000.0; 2]; ui.click = false; ui.scroll = 0.0` for the
  calls under it and restore afterwards (the composer's `block` closure).

## 2. Skeleton

```rust
use chebrium::app::{self, App, Config, Decorations, Host, KeyEvent, Keysym, Modifiers};
use chebrium::draw::Align;
use chebrium::ui::{inside, Cursor, Ui};

struct My { /* state */ }
impl App for My {
    fn draw(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) { /* widgets */ }
    // optional: start(waker), tick(host), raw_key, raw_pointer, key, clipboard, dropped,
    //           menus()/menu_action(), style(look), background(look)
}
fn main() { app::run(Config::new("Title", "app_id").size(1100, 700).decorations(Decorations::Client), My {}); }
```

`Config`: `.size(w,h)`, `.decorations(Server|Client|None)`, `.resizable(bool)`, fields `min_size`, `app_id`.

`Host` (flags you set, runtime reads after the frame): `quit`, `title`, `redraw`, `fullscreen`, `set_size`,
`set_min_size`, `minimize`, `toggle_maximize`, `drag`, `resize`, `copy: Option<String>`, `copy_image`, `paste`,
`cursor`. Values the runtime sets: `scale` (physical px per logical px: render your own pictures at `n * scale`),
`appearance`, `maximized`, `menu_bar` (the shell shows `App::menus`, so draw your own menu strip only if false),
`activated`, `fixed`.

Keyboard: `raw_key(&KeyEvent{keysym, utf8, raw_code, time}, &Modifiers{ctrl,alt,shift,..}, serial, host) -> bool`
(true = consumed). Match `Keysym::Left/Escape/Return/BackSpace/Delete/...`; letters via `event.keysym.key_char()`.
For shortcuts independent of the layout match `raw_code` (Z=44, Y=21, C=46, V=47, A=30, X=45; evdev codes) so Ctrl+Z
works on a Ukrainian layout. `App::key(Key, KeyMods, host)` is the simplified path (`Key::Char/Up/Down/Enter/Esc/
Delete/F2...`), called only when no text field used the key. Clipboard: set `host.copy`, or `host.paste = true` and
read the text in `App::clipboard`.

Other threads: `app::channel()` / `Inbox`, `Waker::wake()` (keep the waker from `App::start`), read in `App::tick`.

## 3. Painting API (`Ui` derefs the `Draw` trait)

| call | notes |
|---|---|
| `ui.fill(r, radius, rgb, alpha)` | rounded rectangle; `radius` ≥ h/2 gives a pill/circle |
| `ui.grad(r, radius, top, bottom, alpha)` | vertical gradient |
| `ui.glyph(cx, cy, size, "lucide-name", rgb, alpha)` | Lucide icon, **centre** coordinates; name must be in the atlas |
| `ui.text(x, baseline_y, s, size, bold, rgb, alpha, Align::{Left,Center,Right})` | goes through i18n `tr`; `text_raw` shows data untranslated |
| `ui.measure(s, size, bold)` / `measure_raw` | width |
| `ui.push_clip(r)` / `pop_clip()` | nest freely; for scroll areas |
| `ui.picture(rect, &Arc<Pic>, src_rect, alpha)` | bitmap, bilinear + mips. `Pic::from_rgba(w,h,&straight_rgba)` |
| `ui.glass(r, radius, strength)` | theme glass panel (the shell's droplet in its liquid style: `drop.wgsl`, `canvas::DropRay`) |

There is **no line / path / polygon primitive**. For vector overlays rasterise yourself with `resvg::tiny_skia`
(`resvg` is a dependency of the desktop crate: `resvg::{tiny_skia, usvg}`) into a `Pixmap`, convert and upload as a
`Pic` (cache it; rebuild only when something changed). `svgedit::rasterize(svg, px)` turns SVG text into an
`RgbaImage` (fitted and centred, straight alpha).

Font and icons are the desktop's (since 2026-12-05). Text: GTK's `gtk-font-name`, else fontconfig `system-ui`
(`CHEBRIUM_FONT=<family>`, or `bundled` for Inter). Icons: a name listed in `sysicons.rs` is drawn with the icon
theme's `-symbolic` picture (kdeglobals / GTK setting, `CHEBRIUM_ICON_THEME=<theme>`, or `lucide`), else Lucide.
Both are read at start; tests always use the bundled ones.

Icons: names live in `chebrium/src/lucide.rs` (`ICONS`, atlas max 256). Add one = drop the SVG into
`chebrium/assets/lucide/` + list it; the full Lucide set is in `chebrium/assets/lucide-all/` to copy from.
Check with `grep '"name"' chebrium/src/lucide.rs`.

## 4. Widgets

`ui.button(r, label, primary) -> bool`, `icon_button(r, glyph, label, primary) -> bool`, `toggle(x, y, &mut bool)`,
`slider(r, &mut f32, min, max, unit)` (its number: drag sideways, or click to type a number or arithmetic), `number_field(r, key, &mut f32, min, max, unit)` (takes `5+5`, `5/8`, `2^10`, `sqrt(2)`, `pi/4`, `3,5*2`: shows `= result` while typed, applies on Enter; `chebrium::calc::eval` for your own fields), `gradient_slider(r, &mut f32 /*0..1*/, &|t| rgb)`,
`segmented(r, &[labels], &mut usize) -> changed`, `text_field(r, key, &mut String) -> changed`, `design::confirm(ui, area, title, message, "Delete") -> Option<bool>` (ask before destroying; draw what is under it between `hold_input` and `release_input`), `design::paper(ui) -> (colour, alpha)` (the sheet a window's content lies on beside a floating sidebar, as in Myelin and Sommerso), `danger_button(r, label)`, `field(r, key, &mut String, Field { icon, hint, bare, password, size })` (a hint or sign that stays while focused: never draw one over a field yourself), `search_field(r, key, &mut String, hint)` (the same with a magnifier),
`password_field`, `begin_edit(key, text)` (start editing with everything selected, e.g. F2). Fields have a caret, selection (Shift+arrows, Ctrl+A), Home/End/Delete, Ctrl+Backspace for a word and Ctrl+C/X/V through the runtime (`State::clip_out`, `State::want_paste`, `State::insert_text`), `row(x,y,label)`, `section(x,y,label)`,
`tinted(Tone, |ui| ..)`. `ui.changed` is set when a control changed a value this frame.

`Form::new(x, y, content_width, pitch)` stacks rows: `slider(ui,label,&mut v,lo,hi,unit)`, `toggle`, `pick(ui,label,
&mut v,&[(value,"name")])`, `stepper`, `text`, `note`, `skip(dy)`; fields `x y cw`. The composer also has local
helpers (`swatch`, `pick`, `percent`, `section_icon`, `reset_link`) in `apps/sommerso/src/main.rs`; `fit` is `chebrium::widgets::fit`.

`ui.slider_bare(r, &mut v, min, max) -> dragging` is the slider without the number after it (true while held, so act
on the release). For a widget of your own: `ui.grab(key, hot) -> held` claims the pointer for a drag (key with high
bits, not a small `id`), `ui.grabbed(key)`, and `ui.recall(key)` reads a value kept with `ui.snap` (where a drag began).

**Numbers you drag, and digits that roll.** `ui.scrub(r, &mut v, min, max, "unit") -> changed` is a number you take hold of and drag
sideways (the whole range is about 220 px, Shift makes it ten times finer; a soft pill shows on hover, the pointer is ↔). `ui.slider` uses it
for the number after the rail, so every slider's value can be dragged too. The digits of such a number roll like an odometer: a digit that
changes slides out while the new one comes in from below when the value went up, from above when it went down
(`ui.rolling(key, x, y, text, size, bold, ink, alpha, dir)` is the same without the dragging; `key` is `ROLL_KEYS + n * 4096`, `n` from `ui.id()`).
Every digit has one width, so the number does not shiver; the unit after it is plain text. The state lives in `State::anims`, which a program
clears when its page changes, so numbers do not roll from the old page's values.

### Shared widgets (`chebrium::widgets`)

Use these instead of drawing your own; they keep the programs alike.

- **Scrolling.** `let s = widgets::scroll_area(ui, rect, content_h, &mut self.scroll);` takes the wheel/touchpad over
  `rect` (used up only when it moved something), clamps `self.scroll` (the target, 0 = top; set it yourself to jump),
  glides the shown offset, handles the bar (thin thumb at the right edge, widens on hover; drag it, or press beside it
  to jump; hidden when everything fits; a press on it is not seen by the content) and **pushes a clip**. Draw the
  content at `s.y(content_y)`, loop `for i in s.rows(row_h, n)` for uniform rows, light rows with `s.hit(ui, r)`,
  then **`s.end(ui)`** (pops the clip, draws the bar on top). `.fence(ui)` after the call makes the widgets inside deaf
  to a pointer outside the viewport (settings pages scrolling under a header). `s.offset` (shown), `s.max`, `s.scrolls()`.
  `widgets::reveal(&mut offset, top, bottom, viewport_h)` keeps a keyboard cursor row in view. Leave `widgets::BAR_ZONE`
  (12 px) at the right edge free of controls or accept that the bar sits over them.
- `widgets::scrollbar(ui, track, content_h, viewport_h, &mut offset) -> dragging` is the bar alone, for views that
  scroll their own way (bottom-anchored chat/history: convert `from_top = max - from_bottom`; a terminal's history).
  `track = widgets::bar_track(viewport)`. Call it before the content so its press is not also the content's.
- `widgets::list_row(ui, r, radius, key, hovered, selected)`: a row's background, accent 0.28 when selected, an eased
  ink wash under the pointer.
- `widgets::round_button(ui, cx, cy, "glyph", Round::ink(30.0).glyph(17.0).enabled(b)) -> pressed`: round icon
  button with an eased wash; `Round::light(d)` is white for over pictures/film, `.alpha(a)` fades it (below 0.3 it
  takes no presses), `.on(b)` puts it on the accent.
- `widgets::seek_bar(ui, r, &mut v /*0..1*/, alpha, fill) -> Seek { hover, dragging, at }`: a seek line or volume over
  a picture/film; the rail and knob grow under the pointer; `dragging` turning false is the release.
- `widgets::wave_bar(ui, r, &mut v, alpha, fill, rail, playing) -> Seek`: the same, with the played part a wave that
  runs while `playing` and lies flat when paused or held (a music player's seek line).
- `widgets::jelly_button(ui, cx, cy, d, "play", colour /*None: accent*/, alpha) -> pressed`: a program's main round
  button in coloured jelly (like the Memrium icon plates); swells under the pointer, gives when pressed, whatever the
  theme.
- Themes are `.css` files (DESIGN.md, "Style files"), chosen by the user in Settings › Controls. A program draws with
  `ui.button`, `ui.slider`, `ui.segmented` ... and wears the theme for free.
- `widgets::fit(ui, text, size, bold, max_w)` / `fit_start(..)`: text cut with an ellipsis at the end / start.
- `widgets::facts_panel(ui, x, y, w, &[("Name", value)])`: glass card of name/value lines (photo or film details).

### Before you write a UI piece of your own: the shared ones (`chebrium::design`, `chebrium::glide`)

**Rule: look here first. If a program needs something that another program also draws, it belongs in `chebrium`, with a line in this
list; never a second copy in a `bin/`.** (In December 2026 four programs each had their own sliding sidebar highlight, six had their own
`card`, three their own chip, and the tooltips of the rail, the tabs and the dock all looked different. This section is what came of it.)

| Need | Use | Notes |
|---|---|---|
| Highlight that slides to the chosen row of a list or sidebar | `glide::Highlight` | `hl.follow(Some(rect), ui.dt(), far) -> moving` then `hl.paint(ui, radius, colour, alpha)`; `paint_with(.., \|y\| area.y(y))` for a scrolled list. The edge it heads for runs ahead and the other lags, so it stretches while it travels and squeezes back; `far` = rows after which it jumps instead of gliding (`f32::MAX` never). Add `host.redraw \|= moving`. Keep it in your own state: `ui.anims` is cleared when a page opens |
| Tooltip | `design::tooltip(ui, at, Side::Right/Below/Above, "text")` | a plate with a small point towards what it names; `at` is the edge of that thing |
| Pill with a word | `design::chip(ui, x, y, text, tint) -> width` | quiet grey, or tinted |
| Tag at the end of a row ("Installed") | `design::badge(ui, right, cy, text, colour) -> left` | |
| Tab bar with icons, the open one showing its name letter by letter | `design::TabPill` | check `moving()` when you draw only on demand |
| Tabs of documents/windows (title row of an editor, browser, terminal): glide, drag to reorder, close, `+` | `tabs::TabStrip` | `strip.draw(ui, rect, &[TabSpec::new(id, title).icon(..).dirty(..)], open, &TabStyle::default().page(colour, alpha)) -> Out { events, used, moving }`; `events` are `Select/Close/New/Move{from,to}/Context`; `id` must stay with a tab through reordering; `host.redraw \|= out.moving`; `used` goes to `chrome::integrated`. Looks are fields of `TabStyle`: `shape` (Chrome, Pill, Underline, Flat), `close` (Hover, Always, Active, Never) and `close_side`, `icons`, `separators`, `feet`, `gap`, `radius`, `min_width/max_width/pinned_width`, `active_grow`, `overflow` (Shrink, Scroll), `glide`/`follow` (0 = no animation), `reorder`, `wheel_switch`, `new_button` (Inline, Edge, None). Reference: `apps/diple`, `apps/term` (strip drawn over a pixel-painted toolbar) |
| Box for a group of rows | `ui.card(rect, radius)` | made by the theme (`container`); do not paint your own fill + hairline |
| Colours of a surface, a card, a chosen row | `design::Tonal::new(accent, dark)` | tinted by the accent: `surface` (page), `container` (cards, sidebars), `container_high`, `primary_container` |
| Ask for a file or a folder | `filedialog::FileDialog` | `FileDialog::open(title).filter("Pictures", &["*.png"]).ask(move \|\| waker.wake()) -> Asked`, `asked.poll()` in `tick`; also `save(title, name)`, `folder(title)`, `.multiple()`, `.at(folder)`. Memrium Files when it is installed, else the desktop's dialog through the XDG portal |
| Search in any list | `find::Finder` | see "Searching a list" |
| Cut an object out of a picture, read its text, search pictures by meaning | crate `memrium-vision` (`crates/vision`) | carries the neural networks: in a long-running program use `memrium_vision::client` (asks the `memrium_vision` program), not the engine |
| Dictation / voice to text | `memrium_core::speech` | whisper.cpp on this computer; the same for the shell and Notes |
| Reminders in text, the notes store | `memrium_core::remind`, `memrium_core::notes` | |
| Markdown text (a README, a note, a description) | `markdown::MarkdownView` | `MarkdownView::new(&text)`; `view.show(ui, rect) -> Option<url>` scrolls by itself and answers `#anchor` links; `height(ui, w)` + `draw(ui, x, y, w, [top, bottom])` for a page that scrolls on its own; `set_image(url, pic)` for pictures (`images_wanted()` lists them); GitHub flavour (tables, task lists, alerts, footnotes). Parser: `crates/markdown` |
| A look into a file or a download without opening it (picture, film frame, cover, text, document, font, 3D model, PDF, archive, folder, Markdown) | `memrium_quicklook` (`crates/quicklook`) | `Previews::get_source(&Source) -> Option<Preview>` makes it on a thread and wakes the app; `memrium_quicklook::draw(ui, size, &src.entry()?, preview.as_ref(), icon, &mut scroll, &mut zoom) -> Action::{None, Close, Open}` draws the card over the window. `Source::path(p)`, `Source::bytes(name, data)` (a download, an attachment: the name's extension decides the kind; fetching a URL is the host's job), `Source::Entry`. Call `Previews::start(waker)` in `App::start`; keep `scroll` and `zoom: [1.0, 0.0]` in your state; the press that opens the card must not close it the same frame. Esc and the pointer are yours to route (the card takes a click outside as `Close`). In use: Files (Space), Web (the eye in the list of downloads, Space over a row) |
| Scrolling, round buttons, seek lines, rows | `widgets::*` | see above |

When you add a piece: put it in `chebrium`, give it a doc comment with a usage example, add a row above, and move the programs that
had their own over to it in the same change. Programs that draw only when asked need a way to know the piece is still moving (a
`moving()` or the return value of `follow`) and must set `host.redraw` from it.

Finding copies: `grep -rn "fn card(\|fn chip(\|fn badge(\|side_hl\|Spring::new" shell/src/bin` shows what has not moved yet.

### Context menus and drops

`chebrium::popmenu::PopMenu::new(at, Vec<appmenu::Item>)` is a right-click menu drawn in the window (submenus on hover,
keys, red `Item::danger()` entries). Open it from `App::raw_pointer` (button 0x111). Each frame: `let held = popmenu::shield(ui)`
before the window's widgets (they go deaf), then `menu.draw(ui, held, size)` last -> `Outcome::{Open, Chosen(id), Closed}`;
while it is open send keys to `PopMenu::key` first. `Host::drag_over` is where files dragged from another program are over
the window (also set while `App::dropped` runs, so a drop can go to the row under it). `ui.edit_text(key)` reads a field's
text while it is typed (a live filter). Reference: `apps/files/src`.

## 5. Animation

- `ui.ease(key_u64, target, speed)` → current value (speed ~22 for hovers). Keys are yours; hash an id into them.
  `ui.snap(key, v)` jumps. `ui.dt()` = frame seconds.
- `chebrium::spring::Spring::new(x, stiffness, damping_ratio)`, `.update(dt)`, `.at_rest()`, `.kick(impulse)`, `.x`.
  Call `host.redraw = true` while a spring is not at rest.
- Menus/pop-ins use the theme's named effects (`an.step(..)`); see the design skill's Motion section.

## 6. Window chrome (client-side decorations)

In `draw`: `chrome::resize_borders(ui, host, size)` first; paint content; **last**
`chrome::integrated(ui, host, size, bar_h, used)` (window buttons over your content + drag area; `used` = a press hit
your own toolbar widget). `chrome::titlebar(ui, host, w, title) -> height` for a classic header, `chrome::controls`
for just the buttons. `App::background(look)` is the glass (don't paint the window opaque).

## Dialog windows (settings, warnings, questions)
A program may have any number of windows beside its main one, painted from the same state, no threads or channels.
`App::dialogs()` lists the wanted ones (`DialogSpec::new(id, title, (w, h))`; asked after every frame, one no longer listed
closes), `App::draw_dialog(id, ui, size, host)` paints one, `App::dialog_closed(id)` says the user shut it (close, Esc, the
desktop). Inside, `host.drag` moves the window and `host.quit` closes that dialog only. `app::alert(ui, size, host, icon,
heading, message, &["Cancel", "Delete"])` paints a whole warning (400 x 180 fits two lines) and returns the button pressed.
A dialog is fixed-size and software drawn: no menus, GPU layer, drag and drop or clipboard. Example: Endorphin's settings
and its "Remove this folder?".

## 7. Menus in the shell's bar

`fn menus(&self) -> Vec<Menu>`: `Menu::new("Edit", vec![Item::new(10, "Undo").key("Ctrl+Z").enabled(b).checked(b)
.icon("undo-2"), Item::sep(), Item::parent("Sub", vec![..])])`; handle `menu_action(id, host)`. Called every frame,
sent only on change. Without `host.menu_bar` the menus go in your header bar (below), or draw your own strip (see `draw_menu_strip` in sommerso).

### Menus in the header bar (desktops with no menu bar: KDE without Global Menu, GNOME...)
Implement `App::menus` / `App::menu_action` as for the shell's bar, then call once in the header row, before the widgets that
come after it: `let w = chrome::header_menus(ui, host, &self.menus(), x, cy, max_w);` and continue the header at `x + w`
(count the pointer over `[x, 0, w, bar_h]` as `used` for `chrome::integrated`). It draws File Edit View... as names with hover
and open states, falls back to one ≡ button when the names do not fit `max_w`, returns 0 and draws nothing when
`host.menu_bar` is true or the program has no menus. The open menu is drawn over the whole window by the runtime
(`chrome::strip_begin` / `strip_end`; a test `Rig` that draws the app itself calls them around `app.draw` the same way), the
window is shielded from the pointer meanwhile, arrows/Enter/Esc work, and the picked entry arrives in `menu_action`.
`chrome::menu_names_width` tells the width the names need, to plan a toolbar (Files' `toolbar_plan` drops buttons by priority).
Reference: `memrium_files/dolphin.rs` (`dolphin_toolbar`) and `games_ui::header_title` (the three games).

## 8. Tests without a window (`Rig` pattern)

From `sommerso` tests: build `State::default()`, `Gfx::new()`, `Host::default()`, then per frame
```rust
let mut buf = vec![0u8; W*H*4];
let mut canvas = Canvas::new(&mut buf, W, H);
let mut painter = SoftDraw::new(&mut canvas, &mut gfx);
let dt = state.begin_frame();
let mut ui = Ui::new(&mut painter, &mut state, Style::new(true, [0.23,0.55,1.0]), dt);
app.draw(&mut ui, [W as f32, H as f32], &mut host);
let seen = ui.edit_seen; state.end_frame(seen);
```
Input: `state.pointer_move(p)`, `pointer_down(p)`, `pointer_up()`, `pointer_scroll(dy)`; keys through
`app.raw_key(&KeyEvent{time:0, raw_code:0, keysym, utf8}, &Modifiers{ctrl,..Default}, 0, &mut host)`. Run a frame after
each step. Screenshot: the buffer is premultiplied **BGRA**; swap channels 0/2 and save with `image::save_buffer`
(the composer does it when `TMP_SHOT=path` is set). Tests that share on-disk state need a `Mutex` and `XDG_DATA_HOME`
pointing to a temp dir.

## 9. Build / run recipes (NixOS)

- Everything needs the nix shell: `nix-shell --run 'cargo build --release --bin sommerso'`.
- Run: `nix-shell --run ./target/release/sommerso` (needs `LD_LIBRARY_PATH` from `shell.nix`).
- One test with screenshot: `TMP_SHOT=/path/out.png nix-shell --run 'cargo test --release --bin sommerso <name>'`.
- Examples: `cargo run --release --example glass_shot -- <icon> out.png`; chebrium gallery:
  `cargo run -p chebrium --example gallery -- . bench`. `CHEBRIUM_PERF=1` prints frame costs.

## 10. GPU-heavy apps (pictures, video, camera)

The toolkit itself is CPU-only: widgets, text and glass go through `SoftDraw` into a shared-memory buffer, so a plain
app needs no GPU context. Big or fast-changing pixels (photo zoom/pan, video, a live camera preview) should not be
pushed through that path; they go to the GPU through **one** mechanism, the picture layer (`src/layer.rs`, feature `gpu`).

How it works
- The runtime opens a subsurface *below* the window surface and wgpu presents to it (`GpuLayer`). Your toolkit pixels
  stay on top; the window background is made see-through where the layer shows.
- You do not touch wgpu. Each frame set `host.layer = Some(PictureLayer { pic: Arc<Pic>, dest, src, alpha, ground })`
  (`dest` in logical window px, `src` = visible part in picture px, `ground` = opaque colour filling the window).
  Only do it when `host.gpu_layer` is true; otherwise draw with `ui.picture(..)` / `Canvas::blit_pic` on the CPU.
  Setting `host.layer = None` hides the layer. Reference use: `memrium_view` (`main.rs`, search `host.layer`).
- Build a `Pic` with `Pic::from_bgra(w, h, data, opaque, mips)` (premultiplied BGRA) or `Pic::from_rgba`. `Pic::id` is the
  identity: the GPU keeps the last 3 textures (`KEEP`) and re-uploads only when the id is new. `mips = true` for stills
  (trilinear when shown small), `false` for video/camera frames (upload cost matters, they are shown near 1:1).
- `render` skips drawing and presenting when pic id, size, rect, src, alpha and ground are unchanged.
- Zoom is sampled bilinear, switching to nearest above 3x so pixels stay crisp; lod is picked from the on-screen scale.

Device policy and switches
- The adapter is requested with `PowerPreference::LowPower` (the integrated card): the layer only samples a texture, and
  waking the dedicated GPU on a hybrid laptop for that would cost far more power than it saves. Heavy *compute* (see
  `iconrender/gpu.rs` in the shell crate) is a separate decision with its own device choice.
- `CHEBRIUM_NO_GPU=1` forces the CPU path. If device creation fails the runtime logs it, sets `host.gpu_layer = false`
  and the app falls back by itself, so always keep the CPU path working and tested (the `Rig` in section 8 is CPU-only).
- Surface format is non-sRGB on purpose: bytes go through unchanged, matching the CPU path.

Live frames (camera, video) — `chebrium::live`
- A capture thread builds `Frame::new(w, h, PixelFormat::{Bgra|Nv12|Yuyv}, Color::default(), bytes)` (tightly packed; `None`
  if the length does not fit) and `Mailbox::put`s it, then `Waker::wake()` (keep the waker from `App::start`). The mailbox
  holds only the newest frame, so a slow window drops stale ones (`Mailbox::dropped()` counts them) instead of queueing.
- In `draw`: `if let Some(f) = mailbox.take() { self.frame = Some(f) }`, then
  `host.live = Some(LiveLayer::fitted(frame, [0.0, 0.0, w, h], GROUND).mirrored(selfie))` when `host.gpu_layer`.
  `LiveLayer` takes `dest`/`src`/`alpha`/`ground` like `PictureLayer`; `live::fit` letterboxes. Set `host.redraw = true`
  while frames keep coming. `host.live` wins over `host.layer`.
- On the card (`GpuLayer::render_live`): one texture set per format and size, kept across frames and written in place
  (`Bgra8` / NV12 = `R8` + `Rg8` / YUYV = `Rgba8` at half width); YUV -> RGB runs in the shader. A frame already shown, in
  the same place, costs nothing; a new size or format makes new textures. `Color { limited, bt709 }` picks range and matrix
  (webcams: limited, BT.601 = the default; JPEG-style: `limited: false`).
- Without a card (`gpu_layer` false) draw `ui.picture(.., &Arc::new(frame.to_pic()), ..)`; `to_pic` is the same
  conversion on the processor and the reference the shader is checked against. Mirroring is card-only.
- Live textures have no mips: a 1080p frame in a small window is sampled bilinear and can shimmer. YUYV is read with exact
  texel loads (no chroma smoothing). NV12 chroma is sampled bilinear at its half-size grid, no siting correction.
- Example: `cargo run -p chebrium --release --example live_frames` (`1/2/3` format, `m` mirror, `p` CPU path;
  `LIVE_FORMAT`, `LIVE_CPU` for headless). Headless recipe:
  `target/release/memrium_compositor --headless --exec 'env LIVE_FORMAT=nv12 <path>/live_frames' --shot out.png --after-ms 4000`.
  Verified headless 2026-10-29: colour bars correct in all three formats; ~25 fps on the card vs ~17 fps on the processor
  from a 60 fps source (the headless output is probably what caps it). Not checked in a live session.
- Not done: dmabuf import from V4L2/PipeWire (frames are copied in), MJPEG decoding (do it on the capture thread, then hand
  over YUV/BGRA), mips for downscaled frames, GPU-side effects (filters, crop, histogram), chroma siting, frame stride/padding
  (frames must be tightly packed).
- Keep capture and conversion off the UI thread. `CHEBRIUM_PERF=1` prints frame costs. A real-session check on the hybrid
  laptop is still needed before calling a GPU path done (see the compositor notes about PRIME).

Your own drawing on the card — `chebrium::scene` (feature `gpu`)
- For 3D views and anything a picture cannot carry: implement `scene::Scene::render(&mut self, gpu: &Gpu, target, size)`
  (`gpu.device`, `gpu.queue`, `gpu.id`; make pipelines on the first call and again when `gpu.id` changes; `target` is a
  `scene::FORMAT` (Rgba8Unorm, display values, no sRGB) texture of `size` device px, clear it yourself).
- Each frame (only when `host.gpu_layer`): `host.scene = Some(SceneLayer { scene: Arc<Mutex<dyn Scene>>, version, dest,
  ground })`. Bump `version` whenever anything shown changed: same version + same size = nothing is drawn. The runtime
  renders the scene into a texture of `dest`'s size on the picture layer's card, then shows it like a picture (glass
  panels over it work). Priority: `live` > `scene` > `layer`.
- `scene::Offscreen::new(low_power)?.render(&mut scene, [w, h])` draws on a card of its own and reads back BGRA bytes:
  use it in `Rig` tests (skip the test when it returns Err). Reference: `apps/maps/src` (`gpu.rs`, `card.rs`,
  `tests.rs::card_frame`).
- Keep a processor fallback for `gpu_layer == false` (the maps app keeps its old CPU renderer).

## 11. Conventions

- Docs and comments in English; talk to the user in Ukrainian.
- Use only `ui.ink` / `ui.accent` / `ui.dark` for colours so every theme works; status colours excepted.
- Never leave a new motion static: ease hovers, spring pop-ins, glide selections.
- Keep a module per feature next to `main.rs` (`shell/src/bin/<app>/<module>.rs`, `mod x;`) instead of growing `main.rs`
  (sommerso was one file of 6100 lines before it was split).

### Searching a list: `chebrium::find`

Do not filter a list with `to_lowercase().contains(..)`: that misses `kadanov` for "Каданов" and every word typed in
the wrong keyboard layout. Every list a person types into uses `Finder`, so all the programs agree:

```rust
let finder = chebrium::find::Finder::new(&self.search);       // once per change of the text
let shown: Vec<usize> = finder.rank(&names);                  // matching indices, best first
let ok = finder.matches(&format!("{} {}", title, artist));    // or one text at a time
```

`score` is 0 for no match; as written beats by sound, the start of a word beats the middle. An empty search matches
everything (`is_empty`). Texts that belong together (a song's title, artist and album) go in as one string. On the
phone, `MusicActivity.best(typed, texts)` asks the same code over JNI (`nativeScores`). `find::skeleton` is the sound of
a text, if you need to index by it.

## 12. Desktop widgets that are programs of their own

A widget on the desktop does not have to be compiled into the shell. Any chebrium app can be one; the shell starts it, puts
its window on the desktop and moves it. Reference: `widgets/src/disk.rs` (a whole widget in about 130 lines, with a test).

**What you write**
- An ordinary app with `Config::new("Title", "memrium.widget.<name>").size(w, h).resizable(false).decorations(Decorations::None)`.
  The app id decides everything: `memrium.widget.<name>` is the widget `<name>`.
- `App::background` returns `([0.0; 3], 0.0)`: the **shell draws the glass card** behind the window, in the theme's look, so the
  program paints only what lies on the card (text, bars, pictures) with `ui.ink` / `ui.accent`. A widget that is all
  its own picture (a record, big glass digits) says `card = false` in its manifest.
- Keep it asleep when nothing changes: wake it with a `Waker` from a thread (`App::start`), refresh in `App::tick`, set
  `host.redraw` only while something animates.
- Pointer events arrive as in any window (hover, clicks, wheel). The widget never gets the keyboard (it is never focused).
  In edit mode the shell takes the pointer to move the widget; the right button opens the shell's widget menu.

**The manifest** `<name>.toml` (what the shell must know before the program runs):

```toml
label = "Disk (program)"        # name in the "Add Widget" list (default: <name>)
exec  = "memrium_widget_disk"   # next to the shell's binary, or on PATH (default: memrium_widget_<name>)
size  = [270, 84]               # logical px until the window tells its own size (the window's size wins)
card  = true                    # the shell's glass card behind it (default)
```

Manifests are read at the shell's start from `$MEMRIUM_WIDGETS` (a `:` list), `~/.local/share/memrium/widgets`, `../share/memrium/widgets`
next to the shell binary (the Nix package puts them there), `widgets/manifests` of a checkout run from `target/<profile>`, and
`$XDG_DATA_DIRS/memrium/widgets`. The first place that has a name wins.

**How the shell treats it** (`shell/src/bin/memrium_compositor/desk_apps.rs`)
- The desktop's right-click menu has **Add Widget** with every installed manifest. The entry is `[[desk_widgets]] kind = "ext:<name>"`
  with a `uid` in `config.toml`; the shell starts the program for each entry, once per session (a program that exits is not
  started again: take the widget off and add it again). A program started by hand is put on the desktop the same way.
- Its window is an xdg toplevel with `Win::desk` (and `or`, the flag that keeps a window out of the Dock, Alt-Tab, the overview,
  focus and the desktop switch): the lowest windows, no frame or shadow, on every desktop, above the shell's own widgets,
  below every other window, and it fades in the overview. Minimize, maximize, fullscreen, move and resize requests are ignored.
- Dragging in edit mode changes the entry (snapping, guides and the "−" are the same as for the built-in widgets); the window
  follows each frame. Taking the entry off closes the window and stops the program the shell started.
- Look at one headless (the widget starts by itself from a config with the entry):
  `XDG_CONFIG_HOME=<dir> target/release/memrium_compositor --headless --shot out.png --after-ms 5000` where
  `<dir>/memrium/config.toml` holds `[[desk_widgets]]`, `kind = "ext:disk"`, `x = 300.0`, `y = 200.0`.
- Not done: restarting a widget that crashed, a widget with its own settings page in Settings (it can keep a file of its own
  or draw its own controls), a picture of an external widget in Fettle's Widgets tab (it is added from the desktop menu).

## Writing to the theme

A program must look right in every theme, pale ones and outlined ones included.

| Need | Use | Never |
|---|---|---|
| Corner of a card, pill, tile, chip | `ui.corner(18.0)` (the radius at full roundness) | a bare number |
| A group of rows | `ui.card(r, radius)` | `ui.fill(r, .., ui.ink, 0.05)` |
| A clickable tile, chip or tab of your own | `ui.plate(r, radius, chosen, hovered)` | a fill of ink or accent |
| Text or an icon on a chosen plate | `ui.on_plate()` | `[1.0; 3]` (unreadable in pale themes) |
| What plates lie in (tab bar, rail) | `ui.bed(r, radius)` | |
| Text and lines | `ui.ink`, `ui.accent` | a grey or a colour of your own (greys come from the accent) |
| A bar or pill floating over the content | `ui.sheet(r, radius)` | a white or black fill of your own |
| Delete, Remove | `ui.danger_button` | a button tinted red by hand |
| A surface no widget covers | `ui.boxed("selector", state, r, radius, fade)` | drawing shadows and fades by hand |

A new look is a theme file, never a branch in Rust.

## Bringing a program up to these rules

1. Place pages with `chebrium::layout` (LAYOUT.md): no positions or heights computed by hand. Settings' converted pages
   (`shell/src/settings_more.rs`) are the examples.
2. Search the program for `ui.fill(` and `[1.0; 3]` and replace what the table above covers.
3. A long list of things becomes tiles with a search field on top (`ui.search_field`, `layout::grid`), as on the Phone
   page (`shell/src/settings_phone.rs`).
4. Ask before something is destroyed: `design::confirm`.
5. If the window has no title bar, page tabs stand in the title row, level with the window buttons.
6. Look at it in at least Memrium Design, Keys, Mono and Breeze, light and dark.

## Picture in picture

One small window over everything, for any program (`app::PipSpec`, `app::pip_controls`; `src/app/pip.rs`):

```rust
fn pip(&mut self) -> Option<PipSpec> { self.playing.then(|| PipSpec::new("Video", (420, 236))) }
fn draw_pip(&mut self, ui: &mut Ui, size: [f32; 2], host: &mut Host) {
    // paint the whole size, then the buttons; they also move and size the window
    match app::pip_controls(ui, size, host, !self.paused) { Some(PipAction::Close) => self.playing = false, _ => {} }
}
fn pip_closed(&mut self) { self.playing = false; }
```

- Read what other threads sent in `App::tick`: it runs before the little window's frames too, and a hidden main window
  gets none of its own.
- layer-shell (Plasma, Hyprland, Sway): an overlay. Elsewhere a window with app id `<id>.pip`, which the Memrium
  compositor keeps on top; GNOME leaves that to the user.
- A video drawn another way (graphics buffers, `Host::live`) has to be turned into a `Pic` for it.
- To try: `cargo run -p chebrium --example pip_demo`.
