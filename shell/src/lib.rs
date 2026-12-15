// What programs share with the shell lives in `memrium_core` (see docs/ARCHITECTURE.md); it is re-exported here so the
// shell keeps reaching it as `crate::apps`, `memrium_de::fsops` ...
pub use memrium_core::{notes, remind, speech, 
    appleicon, apprules, apps, appscope, archive, colour, files, fsops, gpu, icondoc, iconrender, mimeapps, quickmore,
    recent, softapps, solid, svgedit, sysmon, thumbcache, thumbs, video, wallpapers,
};
pub use memrium_vision::{client as vision, cutout, ocr, semsearch};
pub mod phonerules;
pub mod audiotap;
pub mod cctiles;
pub mod controlcenter;
pub mod cursor;
pub mod cursor_theme;
pub mod decor;
pub mod desktop;
pub mod dockwidget;
pub mod efficiency;
pub mod gtk;
pub mod gtkcss;
pub use chebrium::i18n;
pub mod input;
pub mod touchpad;
pub mod kdecolors;
pub mod launcher;
pub mod launch_flight;
pub mod launchpad;
pub mod live;
pub mod menu;
pub mod pam;
pub mod iconstyle;
pub mod renderer;
pub mod scene;
pub mod settings;
pub mod sysctl;
pub mod sysinfo;
pub mod taskwidgets;
pub mod shots;
pub mod sound;
pub mod idle;
pub mod keys;
pub mod privacy;
pub mod smartclip;
pub mod display;
pub mod deskwidgets;
pub mod figlet;
pub mod plugsearch;
pub mod theme;
pub mod tiling;
pub mod tray;
pub mod widget;
