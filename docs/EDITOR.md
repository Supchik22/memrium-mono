# The editor: from an icon composer to a program for everybody

Goal (2026-12-22): the icon composer (`apps/icons`) becomes a general, non-destructive picture editor that needs neither the
Memrium desktop nor its icon library, with its own name and its own file format. Icons stay one of the things it does well.

## Done

- **Files of their own.** A document lives in the icon library (`Home::Library`, as before), in a file the user chose
  (`Home::File`), or is a draft (`Home::Draft`, kept in `icons-drafts/` until Save As). Only library documents reach the icon theme.
- **In:** `.memicon`, Apple `.icon` folders, SVG (as its shapes), PNG, JPEG, WebP, GIF, BMP, TIFF, ICO (as a picture layer, turned
  as the camera says, at most 2048 pixels a side). Open, Place, drop onto the window, a path on the command line.
- **Out:** PNG, WebP (lossless), JPEG, ICO, ICNS; 64 to 2048 pixels; one look or all; `--export <in> <out> [pixels]` without a window.
- **Dialogs without the desktop:** `chebrium::filedialog` asks Memrium Files, else the XDG portal.

## The new format

A ZIP archive, so that other programs and scripts can read it:

```
document.json      format version, canvas size, layers, looks, adjustments
assets/<hash>.*    pictures, SVG, 3D models as they were brought in, each once
preview.webp       what file managers show
```

Why not extend `.memicon`: its fields are written one after another with no names, so each new setting needs a new version (it is at 8),
and pictures sit in it as base64 text inside SVG. Unknown fields of `document.json` are kept when it is written again.

**Conversion.** `.memicon` stays readable for good. A converter reads each old document, writes the new file, reads it back and draws
both in all six looks at 256 pixels; the pictures must be identical, since the model is the same and only its packing changes. It
prints a table with the largest and the mean difference and writes a sheet of the worst ones. The old files are not removed.

## Order of work

1. Name, then the format and the converter with its report; the library moves only after the report was looked at.
2. A canvas of any size (now it is a 512 square), rulers and guides in pixels, zoom and pan over the whole picture, crop.
3. Adjustments as layers, nothing overwritten: exposure, contrast, highlights and shadows, white balance, saturation, curves,
   sharpness, blur, grain, with a histogram. On the card, through Biformis, with the same code on the processor.
4. Masks: painted, gradient, from a shape; selections; cutting out an object (`memrium-vision` has it).
5. Raster brushes: brush, eraser, clone, heal. Text layers.
6. Out: SVG (what is vector), PDF, export presets, a batch.
7. Before release: a start page, templates, keyboard shortcuts in one list, translations, Flatpak, the icon library as a mode one
   may leave off.
