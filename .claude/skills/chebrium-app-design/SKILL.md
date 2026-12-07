---
name: chebrium-app-design
description: Design recipe for Chebrium apps in the macOS-Tahoe "liquid glass" style (Finder, Messages): integrated title bar, floating glass sidebar, paper content pane, pill toolbars. Use when building or restyling any app on chebrium::app (files, messenger, mail, notes...).
---

# Chebrium app design: integrated title bar + floating glass

Reference look: macOS Finder and Messages. Reference implementation: `src/bin/memrium_files/main.rs`.
Write docs/comments in English.

## Window skeleton
1. `Config::new(..).decorations(Decorations::Client)`: the app owns the whole window, the compositor clips it to the theme radius.
2. `chrome::resize_borders(ui, host, size)` first in `draw`.
3. Background is the desktop glass by default (`App::background`); do not paint the whole window opaque.
4. **Last** in the frame call `chrome::integrated(ui, host, size, bar_h, used)`. It draws the window buttons in the desktop's style (traffic lights left on Mac, right otherwise) over your content, and makes the bare top `bar_h` px a drag area (double click maximises). `used` = a press landed on one of your toolbar widgets (`ui.hit(rect)`).

## Layout
- Sidebar: a floating rounded panel inset 8 px from the window edge, radius ~18, `paper` fill at ~0.42 alpha (light) / 0.06 (dark) plus a 1 px white rim on top. It runs the full height, so the traffic lights sit on it; start its first row at y = 56.
- Content: one sheet of paper (white at 0.78 alpha, black at 0.32 in dark) from the sidebar's right edge to the window's edges, full height. The toolbar lives in its top row (`TOP_H` 52), not in a separate strip.
- Toolbar: pills (height 32, radius 16, `ink` at 0.065) grouping icon buttons (30 px, round hover wash 0.10). Back/forward pill left, title (15 px bold) with a dim subtitle (11 px, 0.5 alpha) next, an actions pill right. No divider line under the toolbar.
- Rows: radius 10, selected row = `ink` at 0.09, icons tinted with the accent, text 13.5 px; selection on content lists may use the accent at 0.28.
- Dark mode: pick `paper` from `ink[0] > 0.5`; never hard-code white.

## Messenger-style variant (design example, not to be built now)
- Two columns: left glass sidebar (search pill on top, a row of round avatar "pins", then the conversation list), right conversation sheet. The conversation may carry a full-bleed photo/wallpaper backdrop behind the bubbles; keep text on bubbles legible, not on the photo.
- Selected conversation row: solid accent fill, radius 12, white text. Unread: small accent dot at the row's left.
- Bubbles: radius 18; sent = accent fill, white text, right aligned; received = frosted grey (ink 0.12 over the backdrop), left aligned, small avatar at the bubble's bottom-left in groups, sender name in 10 px dim above the first bubble of a run.
- Group title: a round avatar centred at the top of the thread with the name under it. Header buttons (compose, video) are round 32 px glass buttons in the corners.
- Composer: a pill field with a round "+" button left and an emoji button right, sitting 8 px above the bottom edge.

## Rules of thumb
- Use only `ink`/`accent`/`paper` from `Ui`, so every theme works. No hard-coded colours except status colours.
- Radii nest: window radius > panel 18 > row 10-12 > pill = height / 2.
- Animate hovers with `ui.ease(key, target, 22.0)`; redraw only while something moves.
- Check the result with a screenshot (see the run recipes in memory) in a light and a dark theme, and at the min size.

## Motion: most things should move (like the shell's option menu)
Static is the exception. The shell's menus (`src/menu.rs`) are the benchmark; copy their feel with `chebrium::spring::Spring`:
- **Pop-in**: a popup, sheet or panel opens with a spring (`Spring::new(0.0, 1100.0, 0.85)` towards 1) that scales from ~0.92 to 1 and fades in. A slight overshoot (clamp at ~1.06) is the point.
- **Sliding highlight**: one selection/hover highlight per list that glides between rows on springs for x, y, w, h (stiffness ~2200, damping 1.0) and fades in/out (~2400), instead of each row flashing on its own. It may turn red over destructive entries.
- **Submenus and nested panels**: pop in on their own spring (~1500, 0.8); when another row's panel takes the place, the background glides to the new rectangle (~900) and the content crossfades.
- **Hover/press washes**: `ui.ease(key, target, 22.0)`, never an instant colour change.
- **Layout changes**: sidebar selection, tab switches, list inserts/removals, toolbar state changes (enabled/disabled), scroll position (drawn value eases to the target) all animate; nothing teleports.
- **Respect the theme**: step springs through the theme's animation settings (`an.step("name", &mut spring, dt)`; add a named effect for each new motion) so the user can tune or disable them.
- **Cost**: keep the app light. Ask for another frame (`host.redraw`) only while a spring has not settled; idle windows draw nothing.
