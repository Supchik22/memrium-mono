//! How loud each program and output is right now. One small `pw-record` listens to each (8 kHz, one channel), marked
//! as a peak meter and passive, so that it keeps nothing awake. Microphones are not listened to: that would switch
//! them on.

use chebrium::app::Waker;
use std::collections::HashMap;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// What to listen to: the node's number, PipeWire's serial of it, and whether it is an output device.
pub type Target = (u32, u64, bool);

struct Meter {
    serial: u64,
    child: Child,
    /// 0 ..= STEPS
    level: Arc<AtomicU32>,
}

impl Drop for Meter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const STEPS: u32 = 96;

#[derive(Default)]
pub struct Meters {
    map: HashMap<u32, Meter>,
    waker: Option<Waker>,
}

impl Meters {
    pub fn start(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// Listens to these and no others. Does nothing until [`Meters::start`].
    pub fn sync(&mut self, targets: &[Target]) {
        let Some(waker) = &self.waker else { return };
        self.map.retain(|id, m| targets.iter().any(|t| t.0 == *id && t.1 == m.serial));
        for &(id, serial, sink) in targets {
            if !self.map.contains_key(&id) {
                if let Some(m) = listen(serial, sink, waker.clone()) {
                    self.map.insert(id, m);
                }
            }
        }
    }

    /// 0 .. 1 on a scale of 60 dB, or `None` when nobody listens to it.
    pub fn level(&self, id: u32) -> Option<f32> {
        self.map.get(&id).map(|m| m.level.load(Ordering::Relaxed) as f32 / STEPS as f32)
    }
}

/// The place of a sample's size (0 .. 1) on the scale.
fn scale(peak: f32) -> f32 {
    if peak <= 0.001 {
        0.0
    } else {
        ((20.0 * peak.log10() + 60.0) / 60.0).clamp(0.0, 1.0)
    }
}

fn listen(serial: u64, sink: bool, waker: Waker) -> Option<Meter> {
    let props = format!("{{ node.name=memrium-meter node.passive=true node.dont-reconnect=true stream.monitor=true stream.capture.sink={sink} }}");
    let mut command = Command::new("pw-record");
    command
        .args(["--raw", "--rate", "8000", "--channels", "1", "--format", "s16", "--latency", "40ms"])
        .arg("--target")
        .arg(serial.to_string())
        .arg("-P")
        .arg(props)
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // the recorder goes when the Mixer does, however it ends
    // SAFETY: prctl is a single system call, fit to run between fork and exec
    unsafe {
        command.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let mut child = command.spawn().ok()?;
    let mut out = child.stdout.take()?;
    let level: Arc<AtomicU32> = Arc::default();
    let shared = level.clone();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 640];
        let mut now = 0.0f32;
        // (ends when the recorder is killed or dies)
        while out.read_exact(&mut chunk).is_ok() {
            let peak = chunk.chunks_exact(2).map(|s| (i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).abs()).fold(0.0, f32::max);
            // it jumps up and falls slowly
            now = scale(peak).max(now - 0.04);
            let step = (now.max(0.0) * STEPS as f32).round() as u32;
            if shared.swap(step, Ordering::Relaxed) != step {
                waker.wake();
            }
        }
        if shared.swap(0, Ordering::Relaxed) != 0 {
            waker.wake();
        }
    });
    Some(Meter { serial, child, level })
}

#[cfg(test)]
mod tests {
    use super::scale;

    #[test]
    fn the_scale_runs_from_silence_to_full() {
        assert_eq!((scale(0.0), scale(1.0)), (0.0, 1.0));
        assert!((scale(0.0316) - 0.5).abs() < 0.01);
    }
}
