//! Plumule: the first shoot of a page. Everything a program needs to start the web engine (`web/engine/engine.c`) and
//! to talk to it: the line protocol, pictures as copied pixels or shared graphics buffers, and where the engine and its
//! data are.
//!
//! Memrium Web (`apps/web`) is the one user so far; the programs that will show small pieces of the web (a site as a
//! wallpaper, widgets as snapshots) are to use the same code.

pub mod engine;
pub mod snapshot;
pub mod session;
