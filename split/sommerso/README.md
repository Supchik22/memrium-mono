<p align="center">
  <img src="icon.png" width="128" height="128" alt="Sommerso, light icon">
  &nbsp;&nbsp;
  <img src="icon-dark.png" width="128" height="128" alt="Sommerso, dark icon">
</p>

# Sommerso

A picture and icon editor: layers of Liquid Glass, vectors, pictures, 3D objects, blend modes, icon themes. Named after the Murano technique of one colour of glass submerged in another. It was called Memrium Icons before.

Part of [Memrium](https://github.com/Supchik22/memrium-desktop), a configurable Wayland desktop. The program is built on
[Chebrium](https://github.com/Supchik22/chebrium), the desktop's UI toolkit, and runs as a standalone Wayland client.
It follows the look of the shell when one is running and has a sensible look of its own otherwise.

## Build and run

```
cargo run --release
```

It opens its own `.sommerso` documents (a ZIP archive with `document.json` and the drawings and pictures as plain files) and the older `.memicon`, Apple `.icon` folders, SVG (as its shapes) and pictures, and writes PNG, WebP, JPEG, ICO and ICNS.
Without a window: `sommerso --export drawing.svg icon.ico`.

The first build is slow: the dependencies (Chebrium and the Memrium shell library) are fetched from GitHub. To build the
whole desktop at once, use [memrium-desktop](https://github.com/Supchik22/memrium-desktop).

For packages: `data/sommerso.desktop` and `data/sommerso.xml` (the file types).

License: [GPL 3.0 or later](LICENSE).
