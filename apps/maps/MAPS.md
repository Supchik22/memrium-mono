# Memrium Maps

## Idea
Memrium's own map application: written in Rust, drawn by itself on the GPU, and independent of other people's services
wherever that is possible. The place, the data and the look belong to the user, not to a cloud. It should feel native to
Memrium and close to Myelin: a sidebar, a sheet of map, pills for controls.

## What it does today
- **Map in 2D and 3D.** The flat map is drawn from vector data on the GPU. 3D has buildings, terrain with hill shading,
  bridges and power lines.
- **Data.** OpenFreeMap vector tiles (MVT, up to zoom 14), Terrarium elevation tiles, buildings and roads from
  OpenStreetMap.
- **Search** through Nominatim. A result can be made the destination.
- **Routes.** Our own router: walk, bike, car. Shows time, distance and the steps; the line is drawn on the map and the
  map fits the route into the window.
- **My places.** Saved points kept in a file.
- **Labels and badges.** Names and icons of points of interest (cafes, pharmacies, parks, ...); labels never overlap.
- **Smoothness.** Tiles fade in over a quarter of a second, and while zooming the parent or child tiles stand in, so
  nothing disappears or pops in.

## Look and interface
- **Sidebar** on the left strip of the window. Plain paper by default; a glass mode is a switch in the app settings.
  Sections: Explore (search and quick categories), Directions, Saved, Layers & settings.
- **The map is a sheet** to the right of the sidebar, as in Myelin. Camera, mouse, labels and markers work inside that
  sheet.
- **Toolbar** on the sheet, made of pills: menu with the title, search, 2D/3D switch.
- **Backings on the map are flat:** paper at high opacity and a hairline rim, no glass, no shadow. Glass stays only for
  the sidebar in its glass mode.
- **Squircle corners** on backings, fields and switches; the rim follows the same smoothed contour as the fill.
- **Neutral palette**, no warm tint. Light and dark themes; the dark map is a separate switch.
- **Keys:** B (saved), L (layers), D (directions), `/` or Ctrl+F (search), Esc cancels picking a point.

## Architecture (short)
- **Tiles:** `tiles.rs` and `vector.rs` load and decode; `vmesh.rs` turns features into meshes (polygons through
  `earcut.rs`); `map3d.wgsl` draws fills and lines on the GPU with anti-aliasing, dashes and fade-in.
- **Camera and 3D:** `camera.rs`, `card.rs`, `gpu.rs`, `mesh.rs`, `ground.rs`, `terrain.rs`. A tilted or 3D view still
  uses the raster path (blur and pop-in remain there).
- **Roads and routes:** `roads.rs`, `route.rs`, `directions.rs`.
- **Interface:** `sidebar.rs`, `overlay.rs`, `places.rs`, `labels.rs`, on the Chebrium toolkit.
- **User data:** `mydata.rs`, `settings.rs`.
- Tests: 79 pass, 8 ignored (they need real data and a graphics card; they write screenshots to `TMP_SHOT_DIR`, and
  `TMP_SCALE` sets the pixel density).

## What is not there yet
It is not ready for everyday life:
- Geolocation ("you are here") and turn-by-turn navigation with voice.
- Public transport: stops, minibuses, schedule, price, time.
- Offline regions.
- Search by category ("pharmacies near me", "open now").
- The route line in the 3D view.
- Reliable data: roads and buildings still come from Overpass, which is flaky.
- Traffic.
- Ukrainian translation of the new strings.
- Live verification: most changes were seen only in screenshots from the graphics card, not in a real window.

## Ideas
- **Geolocation.** Main source: the phone through Memrium Link (real GPS). Fallback: GeoClue through the Location portal,
  only with consent. Off by default; a switch "Show my location". Without the service the button just hides. The last
  position is kept locally and can be erased.
- **Navigation:** a card of turns, voice, rerouting, several stops, alternative routes, elevation profile for bike and
  walking.
- **Offline:** draw an area and download it with the size shown; our own offline search and routing.
- **Transport:** minibuses and trams, schedule, price, "when to leave".
- **Memrium integration:** Quick Look for GPX files, addresses from Myelin or Legramium, the map as a desktop widget,
  "send the route to the phone".
- **Satellite layer** (EOX Sentinel-2 cloudless; non-commercial licence), animated camera flights, street names along
  the route.
- **Data:** our own vector tiles instead of Overpass, a tile cache that cleans itself (the disk is nearly full).
- **3D from vector data** instead of the raster path.

## Principles
- Privacy: nothing leaves the machine without need; location only with consent.
- One look: no foreign widgets, everything from Chebrium.
- Everything is checked by tests and by screenshots in the light and dark themes.

## Open questions
1. Geolocation before offline regions?
2. Is the satellite layer worth its licence?
3. Where to get transport data, as OpenStreetMap has little of it?
4. Show traffic, and from which source?
