# Chebrium layout

Containers for pages, so that no page computes positions or heights by hand.

## Why

- Card heights are numbers in the code (`314.0`): adding a row means moving everything below it.
- Nobody shares width between neighbours, so text runs over fields.
- A scrolled page finds out how tall it is from what was already drawn (`Draw::cull`), which silently did nothing in
  one painter.

## Rules

1. A page holds no pixel arithmetic. Sizes come from the content, a fixed value or "what is left".
2. Measured and drawn in the same frame. No sizes remembered from the frame before.
3. `chebrium::layout` paints nothing by itself and needs no dependency. Its solver is tested without a window.
4. No hidden state: gaps, padding and looks are parameters.
5. Old widgets stay. A leaf of the layout is just a rectangle handed to them.

## How it works

A page is **described** as a small tree, then **shown**. Describing costs a few allocations per frame.

```
widths   top down    each container shares its width among its children
heights  bottom up   each node answers "how tall am I at this width"
draw     top down    card plates first, then what is on them
```

Because the height is known before anything is drawn, the card's plate goes under its content without tricks, and a
scroll area gets the page height from `measure`.

## API

```rust
use chebrium::layout::{card, column, row, custom, label, section, spacer, Node};
// containers take a Vec: column(vec![a, b])
```

### Containers

| | |
|---|---|
| `column(children)` | top to bottom; every child is as wide as the column |
| `row(children)` | left to right; children are centred on one line |
| `card(child)` | the settings plate with padding round its content |
| `flow(children)` | side by side at their own widths, wrapping to the next line (tags, chips) |

`.gap(px)` and `.pad(px)` change the spacing. Defaults come from `design::space`.

### Width inside a row

| | |
|---|---|
| (nothing) | as wide as its content |
| `.width(px)` | fixed |
| `.fill()` / `.fill_weight(2.0)` | shares what is left |

When a row is too narrow, fixed widths stay, content widths shrink (text ends with "…") and fills get the rest.
Heights always follow the content; `.height(px)` overrides one.

### Leaves

Text: `label` (translated), `name` (somebody's name for something, as it is), `hint` (quiet), `section` (a group's
heading), `note` (wraps, so its height depends on the width). `spacer()` takes what is left of a row.

Controls are given the way to reach their value, not the value, so many controls can edit one state:

```rust
slider(0.2..=1.0, |s: &mut Edit| &mut s.opacity)
toggle(|s: &mut Edit| &mut s.wall_tint)
pick(&[(None, "Auto"), (Some(true), "On")], |s: &mut Edit| &mut s.frost)
field("font", None, "The system font", |s: &mut Edit| &mut s.font)
button("Add", |s: &mut Edit| s.add = true)
danger_button("Remove", |s: &mut Edit| s.remove = true)
```

`tap(child, act)` makes a whole row clickable (put no controls inside). Anything else is
`custom(width, height, |ui, rect, state| ...)`.

`form_row(name, control)` is the usual settings line: the name in a column of one width, the control filling the rest.
It takes over from `form::Form` page by page.

#### Showing

```rust
let mut page = column(vec![ ... ]);
page.show(ui, x, y, width, &mut edit);   // returns the height it came out
```

`measure(width, ui)` gives the height without drawing. A click changes the state while the frame is drawn; when it
changes what the page holds (a row opening), the program asks for one more frame.

## Example

`shell/src/settings_more.rs`, `page_programs`: the state a frame edits is a small struct, clicks that change the list
are written into it and applied after the page is drawn.

```rust
card(column(vec![
    tap(row(vec![icon, name(&rule.name), hint(summary).fill(), chevron]), |e: &mut Edit| e.toggle_open()),
    form_row("Appearance", pick(&LOOKS, |e: &mut Edit| &mut e.dark)),
    row(vec![spacer(), danger_button("Remove", |e: &mut Edit| e.remove = true)]),
]))
```

## What it does not do

No baseline alignment, no animation of sizes. Each is added here when a page needs it, not
patched into the page.

## Draw, afterwards

Once pages scroll by `measure` and a clip, `Draw::mark` and `Draw::cull` can go. The methods that must not be silently
missing (`push_clip`, `pop_clip`, `cover`) lose their empty default bodies, so a painter that forgets one does not
compile. To check first: that the shell's painter clips shapes as well as text.

## State

The solver and the nodes (with `grid`, `group`, `switch_row`, `slider_unit`) are written. In Settings these pages use
them: Programs, Phone, Notifications, Indicator, Date & Time, Sound, Network, Power, Privacy, Dock, Menu Bar, Desktop,
Windows, Tiling, Animations. Still placed by hand: Themes, Colours, Controls, Glass, Icons, Wallpaper, Panels,
Displays, General, Keyboard, Mouse, Touchpad, Cursor, About.
