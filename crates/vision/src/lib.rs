//! What Memrium sees in pictures. Everything runs on this computer: `cutout` lifts an object out of a photo, `ocr` reads the
//! text in a picture, `semsearch` finds files by what is in them. Users: the viewer (Alt+drag, Live Text), the shell (the
//! Copilot key, the index of pictures, the launcher's search) and `memrium_semindex`.

pub mod cutout;
pub mod ocr;
pub mod semsearch;
