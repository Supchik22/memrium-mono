---
name: icon-creator
description: Draw a new app icon from scratch for the Memrium icon themes (vector layers + glass, saved as a .memicon document), preview it in all looks, then wire it to the app and rebuild the theme. Use when asked to draw, redesign or make an icon for a Memrium app (memrium-packages, memrium-files, ...).
---

# Icon creator

An icon is an `IconDoc` (`src/icondoc.rs`): a plate (`Background`) plus layers back to front. Each layer is a whole SVG
document (viewBox 0 0 512 512) with one shape, plus `Props` (opacity, scale, offset, `Glass`). The renderer
(`src/iconrender.rs`, GPU with CPU fallback) adds the glass and draws the looks: Default, Dark, Clear, Tinted (light/dark).
Reference implementation: `package_icon.example.rs` here (the Memrium Packages icon; copy it to `examples/` to run).

## Steps

0. **Keep the original composition.** When the app already has an icon (in Papirus, hicolor, the flatpak, a saved
   `.memicon`), redraw the same picture: same shapes, same layout, same proportions, and change only the colours,
   the plate and the glass. Do not invent a new symbol for an app that has a recognisable one (Sober is the tilted
   split square, Scrap Mechanic an orange disc with a grey middle and lines at the sides). Look at the original
   (`find ~/.local/share/icons -name '<icon>*'`, or the user's screenshot) before drawing, and keep the user's
   own saved document as a backup before replacing it. Free design is for apps that have no icon of their own.
   Pixel art stays pixel art (an `<image>` layer with `image-rendering:pixelated` on a plate).
0. **Keep the app's own colour.** The plate takes the colour the app already has (DeckCraft is orange, a file
   manager is yellow); look at its current icon or launcher entry before choosing a hue. Only invent a colour
   for apps with none, and make it differ from the neighbours.
1. **Look at the references first.** Ask for or look at the user's screenshots of icons they like (kwrite, Brave, gvim,
   discord, see memory `feedback-icon-style-recipe`). Their style: one-colour squircle plate (lighter top, deeper
   bottom), one big white frosted-glass symbol (~65-75% of the canvas), an optional round badge at the lower right.
   "Bold" = chunkier shapes, saturated colours, thick round joins. "Translucent" = `Glass.translucency` 0.3-0.5,
   `blur` ~0.2-0.3, `refraction` 0.5-0.7, optional `glow`.
2. **Draw the symbol as separate layers**, one polygon/path each, so glass and opacity work per face. For a solid object
   use an isometric cube: top (256,114) (384,188) (256,262) (128,188); left (128,188) (256,262) (256,404) (128,330);
   right (256,262) (384,188) (384,330) (256,404). Round the corners by stroking with the fill colour
   (`stroke-linejoin=round`, width 14 for soft, 26-30 for bold). Different opacity per face gives the 3D shading
   on white glass (left 0.6, right 0.8, top 0.95).
3. **Props:** `scale` > 1 and an `offset` enlarge/move a group of layers together; a badge or spark that must stay in
   place gets its own default props (scale 1, offset 0). Scale grows around the canvas centre, so shapes near the
   edge can leave the canvas: place them with coordinates instead.
4. **Write the example** `examples/<name>_icon.rs`: build `IconDoc::new("<icon name>")`, set `margin`, `background`
   (Squircle, Gradient, glass enabled), push `Node`s with `Layer { svg, props: Variants::new(props) }` (take ids from
   `doc.next_id`), render the four looks side by side with `Renderer` (`tune = GlassTune::load()`), and with the
   argument `save` call `icondoc::save(&icondoc::doc_path(name), &doc)`.
   Run: `nix-shell --run "cargo build --release --example X; ./target/release/examples/X <scratch>/out.png [save]"`.
   (Never `nix develop` in memrium; use `nix-shell`; temp files go to the scratchpad.)
5. **Look at the PNG** (Read it), iterate: size, colours, glass amounts. Only `save` a document you made yourself;
   never overwrite the user's documents in `~/.local/share/memrium/icons` without asking.
6. **Wire it up.** The editor (`sommerso`) lists the icons of installed applications, so the name must be used:
   change the icon column of the app's row in `src/apps.rs` (`OWN`) to the new name, rebuild the editor and the
   compositor (`cargo build --release --bin sommerso --bin memrium_compositor`).
7. **Rebuild the theme** so the shell and launcher show it: `nix-shell --run ./target/release/examples/build_icons`
   (writes every look and size, ~10-20 s; identical documents become alias symlinks). Check
   `~/.local/share/icons/Memrium-Icons/256x256/apps/<name>.png`.
8. **Show it live:** start the editor (`nohup nix-shell --run ./target/release/sommerso`) or the nested compositor
   (`./target/release/memrium_compositor` opens a window; `--session` is the real session, never start it from here).
   The running real session needs a restart to pick up a rebuilt theme and binary.

## White plates

A white plate is drawn as Apple draws it (Health icon): pure white at the top (`#FDFDFD`) fading to a light neutral grey
at the bottom (`#E4E6E4`, no blue cast), a bright white rim all round (plate glass `specular: 1.0`) and a soft neutral
shadow (`shadow_amount: 0.4`). `white_doc(name)` in `shell/examples/app_icons.rs` does it.

## Glass settings as Apple's Icon Composer has them

Translucency is a gradient down the layer (opaque at the top, see-through at the bottom; `TRANSLUCENT_FADE` in
`iconrender.rs`, the same on the GPU in `glass.wgsl`), not an even amount. `shell/examples/glass_params.rs` draws the five
settings (blur, shadow, specular, opacity, translucency) for comparison with Apple's picture. Known differences left:
our specular rim is scaled by the layer's opacity (Apple shows a rim round an empty layer), and our shadow is softer.

## Fill the plate

The symbol must fill the plate: its widest part should reach about 80-90% of the plate's width (a round symbol
like Scrap Mechanic's disc about 90%), with no big empty margin around it. Draw the symbol large and use `scale`
(1.05-1.35) and `offset` to enlarge and centre the group; keep it inside the squircle's rounded corners. Look at the
preview for empty space before saving. A symbol drawn at the default scale 1.0 often fills only 60-70%.

## Tinted looks

The light tinted look makes the artwork light on a tinted plate, and the clear/tinted looks add automatic glass to
every layer. For a picture with detail (a game's art, a raster portrait, pixel art, a dark "2" on a sun) that glass
washes the contrast out: call `plain_tinted(&mut doc)` (see `shell/examples/app_icons.rs`), which pins glass with no effect
into the TintedLight and TintedDark slots of every layer, so the picture is only recoloured. `SHARP_TINT` in
`iconrender.rs` (on by default) already makes the darkest parts of the artwork deeper than the plate in the light
tinted look. Always check `Memrium-Icons-Tinted-Icon/Light/Dark` for the new icon, not only the default look
(`shell/examples/tint_compare.rs` puts two versions of the light tinted look side by side).

## Dark look rule

The Dark look must not be the automatic grey glass. It is the icon's own colours on a black plate: an icon that is
a yellow folder on a light plate is a yellow folder on black in the dark look. Make the Default look a white glass
symbol on a coloured plate if you like, then add a `darken(&mut doc, &[(layer name, "#hex", opacity)])` pass (see
`package_icon.example.rs`): it sets the Dark plate to near black (`[0.12,0.12,0.14]` to `[0.02,0.02,0.03]`) and gives each
white layer a Dark patch with `fill` (the accent colour, a darker/lighter shade per face so it keeps its depth) and
opacity ~1. Layers that already have their own colours (a multicolour globe, an eye, a keyhole) need no patch. Always
look at the Dark column of the preview before saving.

## Lessons from Parakeet (the user's reading list, 2026-12-21)

The user pointed to three posts by Parakeet (Louie Mantia, Luka Grafera): "The Shape of Apps", "Liquid Glass App Icons",
"GrindLab" (parakeet.co/blog). What to apply:

- **Basic shapes first.** "An app icon is only ever as good as its basic shapes": pick a strong, simple silhouette
  (symmetry helps) before any glass. Judge it flat, at small size; effects never save a weak shape.
- **The squircle is a canvas, not a container.** Prefer art that uses the whole plate (a board, a map, a landscape
  printed on it) over a small logo dropped in the middle. An icon tells what the program does; a logo only names who made it.
- **Things printed on the plate have no glass of their own.** A pattern that reaches the edge (a checker board, a grid,
  stripes) goes in with `glass.enabled = false` and `Blend::Multiply` (darker marks) or `Blend::Screen` (lighter marks).
  Then it tints the plate and the plate's rim light and edge shade still show over it. With its own glass every square
  gets its own little rim, and an opaque pattern hides the plate's edge ("why doesn't the light cover the grid").
  See `grids()` in `shell/examples/chess_variants.rs`.
- **The background is the source of the refraction.** (GrindLab: a warm grid behind a glass coffee bean, "bending along
  the edges of the subject".) Glass bends only what is behind it, so put a pattern with contrast behind the glass symbol
  and make the symbol see-through enough to show it: `translucency` ~0.4, `refraction` 1.0, `blur` ~0.1, `specular` 1.0,
  opacity ~0.9. Higher translucency loses the silhouette at the bottom (our translucency fades downward, as on OS 27).
- **Hand-drawn light, little of it.** A facet softly lit (a white gradient clipped to the symbol, fading out, opacity ~0.6)
  and one thin swipe of reflected light along the bottom edge (stroke ~4, opacity ~0.7) seat the object on the plate.
  Hard-edged facet cuts look wrong. "A little bit of texture and shading goes a long way": low contrast.
- **Refraction edges get jagged**: a small blur (5-10%) smooths them at the cost of crispness.
- **Evenly see-through (2026-12-22):** `Glass.even` ("Fully translucent" in the editor) makes `translucency` the same all
  over the layer instead of a gradient down it; at 1.0 only the glass effects are left. Such a document is written as
  MEMICON9, which older builds of the shell cannot open.
- **Two edge settings of our own glass (2026-12-21, format MEMICON8):** `Glass.exterior` (0..1, "Exterior light" in the
  editor) draws the edge light again on the OUTER side of the edge, on what lies under the glass, as Icon Composer's
  "Exterior" specular; it needs `specular` > 0. `Glass.fringe` (0..1, "Coloured edge") is the lens's chromatic fringe:
  a thin warm band outside the edge, a cool one inside, stronger facing the light, and what is behind split much more
  in the refraction. Use fringe 0.3-0.6 on a clear lens or a see-through piece over a busy background; exterior 0.5-1 on
  a glass symbol over a plain plate. `shell/examples/glass_edges.rs` draws both (and `diff` compares CPU and GPU:
  `MEMRIUM_ICONS_CPU=1` vs `MEMRIUM_ICONS_ANY_GPU=1`, they agree within 1/255).
- **Every look is tuned apart**: effects read differently on light and dark plates. Chromatic shadows suit light plates
  and look too strong on dark ones: keep the Dark look's shadow Neutral (our default).
- **Render big, scale down**: small sizes show aliasing; the theme is drawn per size from the vectors anyway, but check
  the 32 px and 16 px pictures for mush.

## Gotchas

- Clear and tinted looks recolour layers automatically, so use white or very light colours for the symbol and put the
  brand colour on the plate; coloured layers on the plate work only in the Default and Dark looks.
- Keep `bevel` at 0 (the user finds the embossed edge too much; the references have none) and glass modest on small details.
- A badge circle: white at opacity 0.8, translucency ~0.55, with a solid coloured symbol on it.

## Folders and file types (no plate)

`IconDoc.context` (`IconContext::{App, Place, MimeType}`, format MEMICON7) says what the icon is. A Place or MimeType icon is
the object itself: the renderer never draws a plate for it nor dresses its layers, and the theme export writes it into
`<size>/places` or `<size>/mimetypes` instead of `apps`. `shell/examples/kind_icons.rs` draws the whole set (folders in 9 colours,
home folders with a Lucide mark pressed into the front, archives, disc image, pages with a coloured badge per type) and
saves it with `save`; `shell/examples/mime_find.rs <name>...` shows which file Files would take. Files asks for the names in
`fsops::icon_names`: give every name there a document (identical documents become links), or Papirus wins for that name.

## Realistic objects (clock, calendar, alarm clock...)

When the user asks for volumetric, "real object" icons (not a flat symbol on a plate), draw the object itself, the way
`shell/examples/clock_calendar_3d.rs` does (a wall clock with a chrome bezel, an alarm clock, a gold watch, a tear-off calendar
with binder rings):
- **Paint the light and shade in the layers, with SVG gradients** (chrome = light top, grey middle, dark bottom; a recessed
  face = a radial gradient with a darker edge; a glass highlight = its own layer: a white ellipse clipped to the face,
  opacity .7 to 0). Do **not** move the highlights and shadows to the renderer's glass settings (`specular`,
  `inner_shadow`, `glow`): the user rejected that ("це погана ідея"). The renderer's only part is the drop shadow:
  `Glass { enabled: true, specular: 0, bevel: 0, blur: 0, refraction: 0, translucency: 0, shadow_amount: 0.4-0.7 }` per layer
  (hands, rings, bezel), and `bevel` stays 0.
- One layer per part (bezel, bezel inside, face, recess shade, ticks, hour hand, minute hand, second hand + hub, glare), so
  every part gets its own shadow. Hands at 10:10 look best.
- Dark look: the same object on the black plate (`darken(&mut d, &[])` changes only the plate); tinted looks: `plain_tinted`.
- **The renderer has no fonts: `<text>` draws nothing.** Draw letters and digits as stroked paths (round caps and joins,
  stroke 9 for small caps like "DEC", 36 for a big "6"); a stroke gradient needs `gradientUnits="userSpaceOnUse"`.
- Keep the app's own colour for the plate, a white plate for white objects (the calendar), graphite for the gold one.
- Not yet done: a neat hand-drawn "6", other digits, today's real date.

## 3D reference icon (the user's standard, 2026-12-18): Vinegar's wine glass

`shell/examples/vinegar_3d.rs` (`N=1024 SINGLE=<dir> VARS=B vinegar_3d x.png` writes a 1024 px picture per look; variant B, burgundy
plate, is the one chosen). Copy its way for every 3D icon:
- **Turned objects are `Form::Model` solids made by a lathe**: a (radius, height) profile run through a Catmull-Rom `spline`
  (8 steps between points, or the silhouette is faceted) and revolved in 72 steps. A hollow thing is one line: the outside
  down and the inside back up. All layers share one space (the unit is fixed), so separate solids line up.
- **One solid per material, one layer each**, back to front: stem/foot (glass), bowl (glass), wine (Plastic, deep colour) drawn
  OVER the bowl. Wine drawn under frosted glass turns pale pink and pearly. Same turn/tilt for all (tilt 14 shows the surface).
- **`rough: 0`** on glass: frosted blur is traced with random rays and makes grain. Samples per pixel are 3 up to 1024 px
  (`draw_solid` in `iconrender.rs`), 2 above.
- **The plate always has its own glass**: `Background { glass: Glass { enabled: true, specular: 0.8, shadow_amount: 0.4, .. }, .. }`.
  Without it the light look is a flat gradient (the dark look looked right only because of the black plate). Chromatic rim light
  and a soft shadow round the edge on every plate, in every look.
- Dark look: `darken` is not needed for solids; the same object on the automatic black plate reads well.

## Real glass and objects held in it (2026-12-21)

`Material::Crystal` ("Clear glass" in the editor) is traced as glass is: Snell refraction in and out, Schlick Fresnel
(the studio's soft boxes mirrored on it, more at a glancing angle, total reflection past the critical angle), colour taken
by the way through (`density`, by its square), dispersion as three rays. The old `Glass` stays the frosted "milk" of the flat
icons. `Solid::inside` holds other solids (paint in a jar, pencils in a glass, a ribbon in a marble) in the main object's
space: they are traced in ONE scene with it, so the glass shows them bent and squeezed at its edges and one hides what it
covers of another. Never draw contents as separate solid layers under or over a glass: each layer is traced alone and put
on over the others (the lowest layer's top shows over the ones above it, the glass washes what is under it to milk).
Several solids of different colours that touch (stacked layers) are one solid with `parts`, or `inside` items.
A jar is ONE closed lathe line: the outside up, round the rim, the inside back down. `shell/examples/paint_3d.rs`:
`glass_round`, designs 12 (jar of rainbow layers) and 16 (pencils in a glass), which the user liked ("сочні").
