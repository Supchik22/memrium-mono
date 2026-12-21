//! Memrium's map engine, apart from any window: where things are on the world (`geo`, `camera`), where the data comes from
//! (`net`, `tiles`, `vector`, `osm`, `buildings`, `terrain`, `search`), how it is turned into shapes (`style`, `vmesh`,
//! `mesh`, `earcut`, `ground`, `render`), how the graphics card draws it (`gpu`), and the roads with our own router
//! (`roads`, `roads_vec`, `route`, `directions`).
//!
//! `MapView` (`widget`) is all of it as a piece of a window: the camera and its glides, the layers, the workers, the
//! frame on the card (`card`) or the processor, the names over it (`labels`) and the pointer. Maps is an interface round
//! one `MapView`; another program puts a map in a rectangle of its window like this:
//!
//! ```ignore
//! // once
//! let mut map = MapView::new(tiles::Source::Vector, buildings::Source::Overpass)
//!     .centre(30.52, 50.45)
//!     .zoom(15.0)
//!     .markers(vec![Marker::new(30.52, 50.45).label("Here")]);
//! map.start(waker); // in App::start
//! // each frame, in App::draw
//! for e in map.frame(ui, host, [x, y, w, h], pointer_on_my_controls) {
//!     match e {
//!         MapEvent::Marker(i) => { /* .. */ }
//!         MapEvent::Point { lon, lat, .. } => { /* only while map.point_mode is on */ }
//!         MapEvent::Building(id) => { /* a building picked in 3D */ }
//!     }
//! }
//! // App::raw_pointer: map.raw_pointer(..); App::key: map.key(..)
//! ```
//!
//! The map on the card is the window's one 3D scene (`Host::scene`), so a window holds one live `MapView`.

pub mod buildings;
pub mod camera;
pub mod card;
pub mod directions;
pub mod earcut;
pub mod geo;
pub mod gpu;
pub mod ground;
pub mod labels;
pub mod mesh;
pub mod net;
pub mod osm;
pub mod pick;
pub mod render;
pub mod roads;
pub mod roads_vec;
pub mod route;
pub mod search;
pub mod style;
pub mod terrain;
pub mod tiles;
pub mod vector;
pub mod vmesh;
pub mod widget;

pub use widget::{MapEvent, MapView, Marker};
