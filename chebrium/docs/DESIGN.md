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

`rail`, `color`, `bed` and the knob are for the `disc` look. Check boxes, fields and the Qt and GTK themes do not read
style files yet.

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
