//! Biformis: one kernel, two forms.
//!
//! A kernel is a plain Rust function of an index (`fn k(i: u32, ...) -> R`) inside a module marked
//! `#[biformis::module]`. On the processor it is that function, called for every index on all cores. While the crate
//! builds, the attribute also translates it (with the structs, constants and helper functions it calls) to WGSL and has
//! naga check the result, so a kernel the graphics card cannot run is a compile error, not a surprise at run time. Each
//! kernel `k` gets a module `k` with `k::run(&device, n, args...) -> Vec<R>`, which runs it on whatever [`Device`] is
//! given: the processor, or any graphics card wgpu reaches (Vulkan, then OpenGL). If the card fails, the same call
//! finishes on the processor.
//!
//! ```ignore
//! #[biformis::module]
//! mod shader {
//!     #[kernel]
//!     pub fn double(i: u32, xs: &[f32], k: f32) -> f32 { xs[i as usize] * k }
//! }
//! let gpu = biformis::Device::auto();
//! let out = shader::double::run(&gpu, 4, &[1.0, 2.0, 3.0, 4.0], 2.0);
//! ```
//!
//! What a kernel may use is a subset of Rust; see `BIFORMIS.md`.

pub use biformis_macros::module;
pub use bytemuck;

mod gpu;
mod vec;

pub use gpu::Gpu;
pub use vec::{v2, v3, v4, V2, V3, V4};

/// What a translated kernel is: its name, its WGSL and how many input buffers it binds.
pub struct Kernel {
    pub name: &'static str,
    pub wgsl: &'static str,
    pub inputs: usize,
}

/// The scalar arguments of a kernel, in order, as the bytes the graphics card reads them from.
#[derive(Default, Clone)]
pub struct Params(pub Vec<u8>);

/// A value a kernel takes by value: 4 bytes on the graphics card.
pub trait Scalar: Copy {
    fn bytes(self) -> [u8; 4];
}
impl Scalar for u32 {
    fn bytes(self) -> [u8; 4] {
        self.to_le_bytes()
    }
}
impl Scalar for i32 {
    fn bytes(self) -> [u8; 4] {
        self.to_le_bytes()
    }
}
impl Scalar for f32 {
    fn bytes(self) -> [u8; 4] {
        self.to_le_bytes()
    }
}

impl Params {
    pub fn push<T: Scalar>(&mut self, v: T) {
        self.0.extend_from_slice(&v.bytes());
    }
}

/// A slice as the bytes it is sent to the graphics card in.
pub fn bytes<T: bytemuck::Pod>(s: &[T]) -> &[u8] {
    bytemuck::cast_slice(s)
}

/// The processor: a kernel runs on all its cores, each taking the next run of indices.
#[derive(Clone, Debug)]
pub struct Cpu {
    pub threads: usize,
}

impl Default for Cpu {
    fn default() -> Cpu {
        Cpu { threads: std::thread::available_parallelism().map_or(4, |n| n.get()) }
    }
}

impl Cpu {
    /// `f(i)` for every `i` below `n`, on all threads.
    pub fn map<R: bytemuck::Zeroable + Copy + Send, F: Fn(u32) -> R + Sync>(&self, n: u32, f: F) -> Vec<R> {
        let mut out = vec![R::zeroed(); n as usize];
        // runs of indices handed out in turn, so a slow part of the picture does not keep one thread busy alone: at least
        // 16 runs a thread (where some indices cost far more than others, as glass in a picture, the last runs even out),
        // 64 to 1024 indices each
        let threads = self.threads.max(1);
        let run_len = (n as usize / (threads * 16)).clamp(64, 1024);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let runs: Vec<std::sync::Mutex<&mut [R]>> = out.chunks_mut(run_len).map(std::sync::Mutex::new).collect();
        let threads = threads.min(runs.len().max(1));
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(run) = runs.get(k) else { break };
                    let mut run = run.lock().unwrap();
                    let base = k * run_len;
                    for (j, slot) in run.iter_mut().enumerate() {
                        *slot = f((base + j) as u32);
                    }
                });
            }
        });
        drop(runs);
        out
    }
}

/// Where a kernel runs.
pub enum Device {
    Cpu(Cpu),
    Gpu(Gpu),
}

impl Device {
    /// The processor, on all its cores.
    pub fn cpu() -> Device {
        Device::Cpu(Cpu::default())
    }

    /// The fastest graphics card: a dedicated one before an integrated one, a software one (llvmpipe) last.
    pub fn gpu() -> Option<Device> {
        Gpu::all().into_iter().next().map(Device::Gpu)
    }

    /// The dedicated graphics card, opening no other (an integrated one is often no faster than the processor).
    pub fn dedicated() -> Option<Device> {
        Gpu::dedicated().map(Device::Gpu)
    }

    /// Every graphics card wgpu reaches, the fastest kind first.
    pub fn gpus() -> Vec<Device> {
        Gpu::all().into_iter().map(Device::Gpu).collect()
    }

    /// A real graphics card if there is one, else the processor.
    pub fn auto() -> Device {
        match Gpu::all().into_iter().find(|g| !g.software()) {
            Some(g) => Device::Gpu(g),
            None => Device::cpu(),
        }
    }

    pub fn name(&self) -> String {
        match self {
            Device::Cpu(c) => format!("processor ({} threads)", c.threads),
            Device::Gpu(g) => g.describe(),
        }
    }

    /// Runs a kernel: `f` on the processor, the WGSL on a graphics card (or `f` after all, if the card fails).
    /// The kernel modules made by `#[biformis::module]` call this; it is public for them.
    pub fn map<R, F>(&self, kernel: &Kernel, n: u32, f: F, inputs: &[&[u8]], params: &Params) -> Vec<R>
    where
        R: bytemuck::Pod + Send,
        F: Fn(u32) -> R + Sync,
    {
        match self {
            Device::Cpu(c) => c.map(n, f),
            Device::Gpu(g) => match g.map(kernel, n, inputs, params) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("biformis: `{}` failed on {} ({e}); running it on the processor", kernel.name, g.describe());
                    Cpu::default().map(n, f)
                }
            },
        }
    }
}
