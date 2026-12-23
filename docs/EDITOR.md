# Sommerso, the editor: from an icon composer to a program for everybody

Goal (2026-12-22): the icon composer (`apps/sommerso`) becomes a general, non-destructive picture editor that needs neither the
Memrium desktop nor its icon library, with its own name and its own file format.
It was called Memrium Icons until then. Icons stay one of the things it does well.

## Done

- **Files of their own.** A document lives in the icon library (`Home::Library`, as before), in a file the user chose
  (`Home::File`), or is a draft (`Home::Draft`, kept in `icons-drafts/` until Save As). Only library documents reach the icon theme.
- **In:** `.sommerso`, `.memicon`, Apple `.icon` folders, SVG (as its shapes), PNG, JPEG, WebP, GIF, BMP, TIFF, ICO (as a picture layer, turned
  as the camera says, at most 8192 pixels a side). Open, Place, drop onto the window, a path on the command line.
- **Out:** PNG, WebP (lossless), JPEG, ICO, ICNS; 64 to 2048 pixels or the picture's own size;
  one look or all; `--export <in> <out> [pixels]` without a window (up to 8192).
- **Dialogs without the desktop:** `chebrium::filedialog` asks Memrium Files, else the XDG portal.

## The format

`.sommerso` (`crates/sommerso-engine/src/sommerso.rs`): a ZIP archive, so that other programs and scripts can read it.

```
mimetype           application/x-sommerso, first and not packed
document.json      version, canvas, plate, layers, looks
assets/<hash>.*    drawings (SVG), pictures and 3D objects (JSON), each once
```

A picture in a drawing is a file beside it, so an unpacked drawing opens anywhere. What `document.json` does not say has its
default, so new settings need no conversion; a file of a newer version is refused, as saving it would lose what is new. `.memicon` stays
readable for good.

`sommerso --convert <folder> <to>` writes old documents in the new format, reads them back, draws both in all six looks and reports the
difference. Library of 2026-12-22: 512 documents, all settings identical, 511 pictures identical, one (a 3D object) with single pixels off
by 1 of 255. **The library itself is still `.memicon`**: an installed shell from before this change does not see `.sommerso` files, so
it is moved only together with a new build. `icondoc::doc_path` prefers a `.sommerso` file where there is one.

## The engine

`crates/sommerso-engine` is all that opens, draws and writes a document without a window: the document model and its format, the
glass, the 3D objects, SVG reading and editing, Apple's `.icon`. It uses neither Chebrium nor `memrium-core`. The aim is that another
program can show **live** icons with it: drawn on that program's own graphics card, over what is really behind them.

What stays outside: the icon library and the icon themes (`memrium-core`: `icondoc`, `iconrender`, which re-export the engine), the
window and its tools (`apps/sommerso`), neural networks (`memrium-vision`; the engine gets a finished mask). A C library
(`libsommer.so`) is not planned for now.

1. The crate, moved as it was: done 2026-12-22. All 512 documents in six looks came out the same to the byte, on the card and on the
   processor (`shell/examples/icon_sums.rs` before and after, then `diff`).
2. No global state: done 2026-12-22, pictures again the same to the byte. A program makes an `Engine` (which card, who is told what
   it draws on) and gives it to its `Renderer`s, whose fields are all that a picture hangs on: tuning, tint, clear style. `Palette` is
   what the clear and tinted looks are made of, `Stop` gives up pictures out of date, `Error` says what is wrong with a file. The
   user's tuning, the accent, the GPU preset and `MEMRIUM_ICONS_CPU` are `memrium_core::iconrender`'s now. Two things are still one a
   process, and change no picture: texts of 3D objects as they were read, and the counters of `icon_bench`.
3. Live drawing: done 2026-12-22. `Engine::on_device` takes the card a program has opened, `Live` keeps a document in a texture there,
   over what the program has behind it, drawn only when something changed; nothing is waited for or copied to memory.
   `examples/live.rs` shows it in a window; with `--bench` it measures. A frame while the light moves, RTX 3050 laptop, at
   256/512/1024 pixels: Firefox 1.9/7.3/30 ms (4.3/18/112 at first), Files 1.1/4.6/23, Vinegar (a 3D object) 5.4/9.7/36. What made it
   faster: rasters are sent only when they are new, a layer's blurred alpha stays on the card (it does not hang on the light; at
   most 256 MB), and the blur of big pictures. The editor's picture is drawn the same way. Icons of one engine share what is kept:
   several live ones in turn push each other out of it.
4. The vector model out of `apps/sommerso/src/vector.rs`, the interface stays there.
5. Edits as operations with undo, instead of copies of the document.

## Order of work

Steps 1 to 3 of the engine come before the canvas and the adjustments, which change its heart anyway.


1. Name (Sommerso), format and converter: done. Left: moving the library, a preview in the file, a thumbnailer for other desktops.
2. A canvas of any size, crop, rulers in pixels: done 2026-12-22. The engine still draws a square; `Canvas` says which part of it is
   the picture (`frame`) and how many pixels that has (`size`), so a crop loses nothing. A photo opens at its own size and goes out
   pixel for pixel (it used to get an icon's border and was blurred). Icons of the library stay squares. A file that is no plain
   square is version 2 of the format. Since 2026-12-23 a photo of up to 8192 pixels a side is kept as the file it was (also one lying
   on its side: the drawing turns it), and the picture is zoomed up to 800 % and moved: Ctrl and the wheel, the wheel, the middle
   button, or the space bar held (`apps/sommerso/src/view.rs`). A document with no glass, plate, gradient of a layer or 3D object is
   drawn in parts, `Renderer::render_part`: only what is seen, at any size, and written out whole at any size. A photo is read once
   an engine and kept with smaller copies of it (`photo.rs`). 8192 x 6144: a part of 2000 x 1500 in 5 to 80 ms, about 0.7 GB in all.
   Left: guides kept in the file; a picture with glass is still drawn whole, at most 2048 pixels on the stage and 4096 written out,
   and stretched beyond; photos of more than 8192; opening and saving wait on the window's thread (0.9 s and 0.14 s for that one).
3. Adjustments as layers, nothing overwritten: exposure, contrast, highlights and shadows, white balance, saturation, curves,
   sharpness, blur, grain, with a histogram. On the card, through Biformis, with the same code on the processor.
   Begun 2026-12-23: exposure, contrast, highlights, shadows, warmth, tint and saturation, with a histogram of the whole picture
   (`crates/sommerso-engine/src/adjust.rs`). They are settings of a layer for now (`Props::adjust`, so a look can have its own, and
   Undo and copying know of them), shown for a layer with a photo in it; a layer that changes all under it is still to come. A file
   with them is version 4 of the format (`.memicon`: 10). All but the saturation come down to a table of 256 steps for each colour,
   and with that the processor is quicker than the way to the card and back: 3 megapixels in 5 ms, the card 9; 50 in 74 and 341.
   The kernels are Biformis's, so they can go on the card once the picture stays there. Highlights and shadows go by the pixel's
   own colour, not by what is around it. Left: curves, sharpness, blur, grain, photos of more than 8 bits.
4. Masks: painted, gradient, from a shape; selections; cutting out an object (`memrium-vision` has it).
5. Raster brushes: brush, eraser, clone, heal. Text layers.
6. Out: SVG (what is vector), PDF, export presets, a batch.
7. Before release: a start page, templates, keyboard shortcuts in one list, translations, Flatpak, the icon library as a mode one
   may leave off.
