//! Chebrium: the UI/UX toolkit behind every Memrium program.
//!
//! It is made to build pretty, animated and *very light* programs:
//!
//! * [`spring`] and [`anim`]: the motion that gives everything its liquid feel. Both know when they are at
//!   rest, so a program that is not moving draws nothing and uses no CPU.
//! * [`canvas`]: a small anti-aliased software painter over a shared-memory ARGB buffer. No GPU context, no
//!   toolkit runtime: a window costs a few megabytes.
//! * [`lucide`], [`text`]: the bundled icon set and the Inter typeface.
//! * [`record`]: the frame store behind [`app`]: widgets are recorded as commands, a frame identical to the last
//!   one is skipped, and otherwise only the changed rectangle is painted again.
//! * [`draw`], [`ui`], [`form`]: an immediate-mode widget kit (buttons, switches, sliders, segmented
//!   controls, text fields, settings forms) written against the [`draw::Draw`] trait, so the same code
//!   paints with the software canvas here ([`soft`]) or with the desktop's GPU glass renderer.
//! * [`widgets`]: the pieces many programs share on top of those: scroll areas with a bar, list rows, round icon
//!   buttons, text cut to fit, a details card.
//! * [`popmenu`]: a context menu drawn inside the window (right click), with submenus and keyboard use.
//! * [`app`]: the window runtime (Wayland, shared memory, frame callbacks): a program is one `App` impl and a
//!   call to [`app::run`]. It redraws only on input and while something animates.
//! * [`chrome`]: a header drawn in the desktop's style for programs that decorate their own windows.
//! * [`mem`]: fewer allocator arenas and `trim`, so a long-running program does not hold on to what it freed.
//! * [`theme`]: the look of the desktop (light or dark, accent, glass, window shape) the program follows live.
//! * [`i18n`]: translations; every text a widget shows goes through it (English is the key).
//! * [`input`]: the keys and modifiers the widgets understand.
//!
//! A program keeps a [`ui::State`] between frames, builds a [`ui::Ui`] over a [`draw::Draw`] each frame,
//! calls the widgets and asks [`ui::Ui::animating`] whether another frame is needed.

mod playful;
pub mod stylesheet;
pub mod anim;
pub mod calc;
#[cfg(feature = "appmenu")]
pub mod appmenu;
#[cfg(feature = "app")]
pub mod app;
pub mod canvas;
#[cfg(feature = "app")]
pub mod dmabuf;
#[cfg(feature = "app")]
mod shadow;
#[cfg(feature = "app")]
pub mod chrome;
pub mod design;
pub mod draw;
pub mod layout;
mod boxes;
pub mod filedialog;
pub mod find;
pub mod fonts;
pub mod form;
#[cfg(feature = "app")]
pub mod games;
pub mod glide;
pub mod glyphs;
pub mod i18n;
pub mod input;
#[cfg(feature = "gpu")]
pub mod layer;
#[cfg(feature = "gpu")]
pub mod scene;
pub mod lucide;
pub mod markdown;
pub mod mem;
pub mod paths;
/// The Android runtime (feature `android`, built for Android only).
#[cfg(all(feature = "android", target_os = "android"))]
pub mod mobile;
pub mod live;
pub mod picture;
#[cfg(feature = "appmenu")]
pub mod popmenu;
pub mod record;
pub mod retro;
pub mod sleep;
pub mod soft;
pub mod spring;
pub mod style;
pub mod tabs;
pub mod sysicons;
pub mod text;
pub mod theme;
pub mod ui;
pub mod widgets;
/// Jelly as layers, for a renderer that is not a [`ui::Ui`] (the desktop draws its window buttons with it).
pub use ui::texture::{jelly_layers, jelly_rim_layers, JellyLayer};

/// Tests that measure the process's memory, and tests that open a graphics card (whose driver takes a lot of it), do
/// not run at the same time.
#[cfg(test)]
pub(crate) static MEMORY_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());
