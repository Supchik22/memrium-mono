//! Voice notes: the microphone is recorded (PipeWire, `pw-record`) into a WAV that goes into the note as a card, and
//! the words in it are written out under the card (`memrium_core::speech`, on this computer).

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

const PREFIX: &str = "Voice ";

/// A recording made here (such a card plays in the note; other songs go to the player).
pub fn is_voice(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.to_string_lossy().starts_with(PREFIX)) && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav"))
}

/// The file name of a recording started at the local time `t`.
pub fn name(t: &libc::tm) -> String {
    format!("{PREFIX}{}-{:02}-{:02} {:02}.{:02}.{:02}.wav", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec)
}

/// How many bars a card's wave has.
pub const BARS: usize = 56;

/// The length in milliseconds of a recording (16 kHz mono, as made here) and its loudness bar by bar.
pub fn shape(wav: &[u8]) -> (u64, Vec<f32>) {
    let data = wav.windows(4).take(256).position(|w| w == b"data").map_or(&[][..], |at| wav.get(at + 8..).unwrap_or_default());
    let samples: Vec<f32> = data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
    if samples.is_empty() {
        return (0, Vec::new());
    }
    let step = samples.len().div_ceil(BARS).max(1);
    let mut wave: Vec<f32> = samples.chunks(step).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    // the loudest bar is full, but a recording of silence stays flat
    let top = wave.iter().copied().fold(0.04f32, f32::max);
    wave.iter_mut().for_each(|v| *v /= top);
    (samples.len() as u64 / 16, wave)
}

pub struct Recording {
    child: Option<Child>,
    file: PathBuf,
    pub since: Instant,
}

impl Recording {
    pub fn start(name: &str) -> Result<Recording, String> {
        let dir = std::env::temp_dir().join(format!("memrium-voice-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join(name);
        // 16 kHz mono is what the speech model reads
        let child = Command::new("pw-record").args(["--rate", "16000", "--channels", "1", "--format", "s16"]).arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        Ok(Recording { child: Some(child), file, since: Instant::now() })
    }

    /// How loud the last tenth of a second was, 0..1.
    pub fn level(&self) -> f32 {
        let read = || -> std::io::Result<Vec<u8>> {
            let mut f = std::fs::File::open(&self.file)?;
            f.seek(SeekFrom::End(-3200))?;
            let mut buf = vec![0; 3200];
            f.read_exact(&mut buf)?;
            Ok(buf)
        };
        read().map_or(0.0, |buf| {
            let sum: f64 = buf.chunks_exact(2).map(|b| (i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0).powi(2)).sum();
            ((sum / (buf.len() / 2) as f64).sqrt() * 6.0).min(1.0) as f32
        })
    }

    /// Stop and give the finished file.
    pub fn stop(mut self) -> PathBuf {
        if let Some(mut c) = self.child.take() {
            // SIGINT lets pw-record write the end of the file
            // SAFETY: a signal to our own child process
            unsafe {
                libc::kill(c.id() as i32, libc::SIGINT);
            }
            let _ = c.wait();
        }
        self.file.clone()
    }
}

impl Drop for Recording {
    /// A recording thrown away (not stopped): the microphone is let go and the file removed.
    fn drop(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
            let _ = std::fs::remove_file(&self.file);
        }
    }
}
