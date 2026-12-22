# Sommerso, the editor: from an icon composer to a program for everybody

Goal (2026-12-22): the icon composer (`apps/sommerso`) becomes a general, non-destructive picture editor that needs neither the
Memrium desktop nor its icon library, with its own name and its own file format.
It was called Memrium Icons until then. Icons stay one of the things it does well.

## Done

- **Files of their own.** A document lives in the icon library (`Home::Library`, as before), in a file the user chose
  (`Home::File`), or is a draft (`Home::Draft`, kept in `icons-drafts/` until Save As). Only library documents reach the icon theme.
- **In:** `.sommerso`, `.memicon`, Apple `.icon` folders, SVG (as its shapes), PNG, JPEG, WebP, GIF, BMP, TIFF, ICO (as a picture layer, turned
  as the camera says, at most 2048 pixels a side). Open, Place, drop onto the window, a path on the command line.
- **Out:** PNG, WebP (lossless), JPEG, ICO, ICNS; 64 to 2048 pixels; one look or all; `--export <in> <out> [pixels]` without a window.
- **Dialogs without the desktop:** `chebrium::filedialog` asks Memrium Files, else the XDG portal.

## The format

`.sommerso` (`core/src/sommerso.rs`): a ZIP archive, so that other programs and scripts can read it.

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

## Order of work

1. Name (Sommerso), format and converter: done. Left: moving the library, a preview in the file, a thumbnailer for other desktops.
2. A canvas of any size (now it is a 512 square), rulers and guides in pixels, zoom and pan over the whole picture, crop.
3. Adjustments as layers, nothing overwritten: exposure, contrast, highlights and shadows, white balance, saturation, curves,
   sharpness, blur, grain, with a histogram. On the card, through Biformis, with the same code on the processor.
4. Masks: painted, gradient, from a shape; selections; cutting out an object (`memrium-vision` has it).
5. Raster brushes: brush, eraser, clone, heal. Text layers.
6. Out: SVG (what is vector), PDF, export presets, a batch.
7. Before release: a start page, templates, keyboard shortcuts in one list, translations, Flatpak, the icon library as a mode one
   may leave off.
