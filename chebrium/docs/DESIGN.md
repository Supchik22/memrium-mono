# Memrium Design

**This is the reference style of the project** (decided 2026-12-10): new controls, programs and the Qt and GTK themes are
judged against it. `cargo run -p chebrium --release --example design_demo` shows it.

A design language for the Memrium desktop and every Chebrium program: **between Apple and Google's Material**.

| From Apple | From Material |
|---|---|
| soft continuous corners (squircle) | a *tonal* palette made from one accent |
| calm, quiet type; generous space | depth told by tone, not by shadows |
| motion that settles, no bounce | a 4 px grid, targets of 40+ px |
| restraint: one accent, few colours | clear states: filled, tonal, outlined |

## Tokens (`chebrium::design`)

* `space::{XS 4, S 8, M 12, L 16, XL 24, XXL 32}`: the only gaps.
* `radius::{S 8, M 14, L 22}`: fields and chips, cards and menus, sheets and windows. Buttons are rounded rectangles (about 14 px); only switches are full pills.
* `text::{CAPTION 11, LABEL 12.5 bold, BODY 13.5, TITLE 17 bold, HEADLINE 24 bold, DISPLAY 34 bold}`.
* `motion::{FAST 120, BASE 220, SLOW 360}` ms.
* `TARGET` = 40 px. `CONTROL` 34 (a button, a field), `KNOB` 20 (a slider handle, a switch knob), `RAIL` 10 (a slider rail): the proportions of libadwaita; the default switch is the liquid Drop.
* `Tonal::new(accent, dark)`: `surface`, `container`, `container_high`, `on_surface`, `on_surface_variant`, `outline`,
  `outline_variant`, `primary`, `on_primary`, `primary_container`, `on_primary_container`; `elevated(0..5)` is the colour of a
  raised surface (tone, not shadow). All lean towards the accent's hue; a grey accent leaves them neutral.
* `controls()`: how controls are built: flat fills, no gradient or gloss; rounded buttons (Flat: filled accent, tonal grey);
  Disc sliders (an accent rail, a pale bed, a round handle `DOT` 16 in a 3 px gap); Drop switches; Square check boxes; Dot radios; Filled text fields; the chosen segment in the accent.

## Using it

* In Settings → controls, **Preset → Memrium Design** applies `controls()`.
* In the widgets demo (`cargo run -p chebrium --release --example widgets_demo`) the Theme panel's **Design** switch shows
  the language with its own tonal surface; `DEMO_DESIGN=1` starts with it.
* A program that wants its colours from the language takes `Tonal::new(ui.accent, ui.dark)` and uses the scales above
  instead of numbers of its own.

## Containers

`design::container(ui, &tonal, rect, radius::L)`: the `container` tone with a hairline of `outline_variant` round it.

## Tabs: the compact pill

For the pages of one place (the tabs of a Settings entry), `design::TabPill`: a pill `TARGET` tall, centred over the
page, where each tab is only its sign and the open one also has its name, filled with the accent.

* It stays at the top while the page scrolls under it.
* A closed tab says its name under the pointer, so every tab needs both a sign and a name, and no two signs alike.
* The widths glide to the new tab; nothing bounces.
* Up to about six tabs. For two or three choices that are values rather than places, use `Ui::segmented`.

```rust
// self.tabs: TabPill, kept by the program
if let Some(i) = self.tabs.draw(ui, [x, y, w, TabPill::HEIGHT], &[("layers", "Themes"), ("palette", "Colours")], open) {
    open = i;
}
```

## Variants of the slider and the switch

`design::Variant` has seven, and they are meant to be used side by side:

| Variant | Looks like | Suits |
|---|---|---|
| Plain | an accent rail and a round handle, the Drop switch | anything |
| Drop | a liquid knob that lifts a bubble with the value | a value that is read while dragging |
| Wave | a wave as high as the value | sound |
| Comb | bars that rise where the value is | fine settings |
| Beads | an abacus | small counts |
| Arc | a bow of dots, a ring for a switch | something that is turned up |
| Ink | dots that soak | quiet places |

```rust
ui.variant(Variant::Wave, |ui| ui.slider(r, &mut volume, 0.0, 100.0, "%"));
```

A variant named in code is that variant whatever the desktop chose. Settings → controls picks the look of every control
that does not name one.

## Style files

The reference style is `chebrium/assets/memrium.css`. A copy at `~/.config/memrium/style.css` stands over the desktop's
choice of controls in Chebrium programs (a program reads it when it starts and when the desktop's look changes); a file
only needs the lines it changes. `DEMO_STYLE=file.css` shows one live in `design_demo`.

Understood: `@define-color`, `@dark { }`, the colours `accent`, `text`, `white`, `black`, `#rrggbb`, `rgb()`, `tone()`,
`alpha()`, `mix()`, and these rules:

| Selector | Properties |
|---|---|
| `*` | `roundness` (%) |
| `button`, `button.primary` | `background`, `color`; `:hover` with `background` |
| `slider` | `look`, `rail`, `color`, `bed` |
| `slider knob` | `size`, `gap` |
| `switch` | `look` |
| `container` | `background`, `border`, `radius` |

`rail`, `color`, `bed` and the knob are for the `disc` look.

The rest of what is understood:

| selector | declarations |
|---|---|
| `*` | `roundness`, `ink-tint` (0%..100%: how much of the accent is in the colour of text, lines and grounds; 0% neutral, as Memrium Design has it), `motion` (40%..250% of the designed speed), `font` (read when a program starts) |
| `check`, `check:checked` | `background`, `border`, `radius`; `background`, `color` (radio buttons too) |
| `field`, `field:hover`, `field:focus` | `background`, `radius`; `background`; `border` |
| `menu`, `menu:selected` | `background`, `border`, `radius`; `background` |
| `row:hover`, `row:selected` | `background` |
| `scrollbar` | `color`, `width` |
| `segmented`, `segmented:selected` | `background`; `background`, `color` |
| `slider.NAME`, `switch.NAME` | `look`, `color` of one place, where a program draws it with `Ui::place(NAME, ..)` (Endorphin's `volume`) |

Optional, left out by Memrium Design: `window { background }`, `button { border }`, `button:hover { border }`,
`field { border }`, `check:checked { border }`, `slider knob { color; border }`. **`breeze`** uses them all to look like
KDE Plasma's own style, light and dark; its blue is `#3daee9` (choose it as the accent), and another accent takes its place.

While a style is chosen it stands over the "Controls" choices of Settings; choose "Off" to use those again.

Spacing is not part of a style: programs lay out their own windows.

**Themes are files**, apart from the programs. `NAME.css` is looked for in `$MEMRIUM_STYLES`,
`~/.config/memrium/styles/`, `~/.local/share/memrium/styles/` and `share/memrium/styles/` of the installation and of
`$XDG_DATA_DIRS`; of two with one name the earlier stands, so a user's copy replaces the system's. Only `memrium` is
also carried inside the toolkit, as the base every file is read over. `compact`, `soft`, `wave` and `breeze` come as
files (`chebrium/styles/`).

**Choosing.** `~/.config/memrium/style-name` names the style, or `off`, or nothing for `style.css`. Settings > Appearance > Style file chooses one and turns
its measures; what is turned there is saved as `styles/mine.css`.

**Qt and GTK** get the same values: only the Rust reader understands style files. When the user has a `style.css`, or the
controls are the Memrium Design preset, the shell adds the worked-out values to `appearance.toml` (`style_*` keys, read
by the Qt style; `cargo run -p chebrium --example style_export` prints them) and to the GTK stylesheet it writes. Both
follow at the desktop's next change of look. The looks drawn by code (drop, wave and the rest) are Chebrium's only: GTK
has a small dot in a pale track for a switch, Qt Widgets has no switch.

### Themes and surfaces

Every look is a theme file; no theme is drawn by code of its own. The toolkit carries `memrium` (the base every other
one is laid over), `keys`, `flat`, `mono`, `jelly` and `adwaita` (`assets/themes/`); more are read from the style folders.
Settings → Controls shows them all as tiles, each drawn with its own widgets.

A surface is a shadow, a line round it and a fill:

```css
button {
    background: gradient(white, rgb(237, 240, 245));   /* or one colour */
    border: 2.5px white;                               /* width and colour or gradient; `none` */
    shadow: 0px 3px 0px alpha(black, 22%);             /* x (unused), down, blur, colour; `none` */
}
```

This holds for `button`, `button.primary`, `field`, `check`, `container`, `bed` (under a tab bar, a rail, a switch),
`segmented`, `knob` and their states. The Depth setting scales shadows and gradients, Roundness scales the theme's own
`roundness`.

## Rules

1. One accent. Everything else is a tone of the surface.
2. Say "raised" with a lighter tone (dark) or a darker one (light), never with a hard shadow.
3. Three kinds of action: *filled* (the one main thing), *tonal* (the others), *outlined* (the rare quiet one).
4. Corners: rounded rectangles for what is pressed, `radius::M` for what holds things.
5. Nothing moves without a reason and nothing bounces; use `motion::BASE` unless the thing is tiny (`FAST`) or large (`SLOW`).

## Dialogs

Settings are a window of their own, not a menu: a title at 17 bold top left, a round close button top right, rows of
label and control (`form::Form`, pitch 44), the main action bottom left or right. A warning or question is `app::alert`:
accent disc with an icon, heading, one or two lines, buttons bottom right with the safe one first. The empty part of a
dialog drags it; Esc closes it.
