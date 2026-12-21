# Biformis

One kernel, two forms. *Ianus biformis* is the two-formed Janus. Here the one thing is a function in plain Rust,
and its two forms are the processor and the graphics card.

```rust
#[biformis::module]
mod shader {
    use biformis::{v3, V3};

    fn shade(n: V3) -> f32 { n.dot(v3(0.0, 1.0, 0.0)).max(0.0) }

    #[kernel]
    pub fn light(i: u32, normals: &[f32], gain: f32) -> f32 {
        let b = (i * 3) as usize;
        shade(v3(normals[b], normals[b + 1], normals[b + 2])) * gain
    }
}

let device = biformis::Device::auto();            // a real graphics card, else the processor
let out: Vec<f32> = shader::light::run(&device, n, &normals, 1.5);
```

## How it works

- `#[biformis::module]` leaves the module alone for the processor. For every `#[kernel]` function it adds a module
  of the same name with `KERNEL` (the WGSL) and `run(&device, n, args...) -> Vec<R>`.
- The WGSL is made at build time from the kernel and everything it reaches: the module's structs, its constants and
  the functions it calls. naga checks it at the same time, so a kernel the card can't run is a compile error. The
  error shows naga's message and the numbered WGSL.
- `Device::Cpu` calls the function for every index on all cores, in runs of 1024 indices handed out in turn.
- `Device::Gpu` is any card wgpu reaches: Vulkan, or OpenGL if Vulkan reaches none. It asks only for WebGPU's
  default limits plus the card's own buffer size, so a kernel that runs on one card runs on all of them.
  - A call is cut into dispatches of at most 4M indices, so the driver never resets a long kernel.
  - Each dispatch is laid out in two dimensions (65535 groups × 64).
  - An input buffer is kept between calls while its bytes stay the same (FNV hash), so a scene is sent once.
  - If the card fails, the same call finishes on the processor.
- `Device::gpus()` lists every card, the fastest kind first: dedicated, integrated, then software (llvmpipe).
  `Device::auto()` takes the first real one.

## What a kernel is

- **Signature.** `fn name(i: u32, slices..., scalars...) -> R`.
  - The first argument is the index.
  - Slices `&[u32] / &[i32] / &[f32]` are read-only buffers, at most 6.
  - Scalars `u32 / i32 / f32` are passed by value.
  - `R` is `u32`, `i32`, `f32` or an array of them (`[f32; 4]`): one result per index.
- **Types.** `f32 u32 i32 bool`, plus:
  - `usize` / `isize`, which are 32-bit on the card;
  - `V2 V3 V4` (`vec2/3/4<f32>`: operators, `dot cross length normalize min max abs clamp mix splat`);
  - fixed arrays `[T; N]` (`N` a number or a constant);
  - structs of the module with named fields.
- **Statements.**
  - `let` and `let mut`, with shadowing; `x = e`, `x op= e` (on fields and elements too).
  - `if / else if / else`, `while`, `loop`, `for i in a..b` and `a..=b` (the end is computed once, as in Rust).
  - `break`, `continue`, `return`, and a tail expression.
  - `debug_assert!` is dropped.
- **Expressions.**
  - All the arithmetic, comparison, logic and bit operators (`!` on a number is `~`); `as` casts.
  - Fields, indexing, struct literals, `[0u32; N]` (zeroed arrays only), and a value `if` with plain branches (`select`).
  - `f32::{MAX, MIN, EPSILON, INFINITY, NEG_INFINITY}`, `u32::MAX`, `i32::{MIN, MAX}`, `std::f32::consts::*`.
  - `f32::from_bits`, `.to_bits()`, `slice.len()`.
  - Methods: `sqrt abs floor ceil round trunc fract signum recip sin cos tan asin acos atan atan2 sinh cosh tanh exp
    exp2 ln log2 powf powi mul_add hypot clamp min max to_radians to_degrees is_nan count_ones leading_zeros
    trailing_zeros reverse_bits wrapping_add/sub/mul`.
  - `fract` and `signum` are spelled out so they mean what they do in Rust.
- **Helpers.** A helper that takes a slice must be passed the kernel's slice under the same name. On the card the
  slice is the kernel's buffer, a module-scope variable.
- **Not supported (yet), each a clear compile error:**
  - `match`; tuples; closures; generics; `self` methods; `&mut` arguments; recursion (naga); macros.
  - Labelled loops; `if let` / `while let`.
  - An unannotated `let x = 0` (the card can't infer the type from later lines).

## Differences to expect

- Floats on the card may be contracted (`a*b+c` as one `fma`), and `sin/cos/exp/pow` are the driver's own. Expect
  ~1e-6 relative differences, and an occasional different decision where a ray grazes a triangle's edge.
- In the 200k-triangle test, 10 of 1,024,000 pixels differ by more than 2/255.
- Integer results are exact (the tests compare them bit for bit).
- Out-of-range indexing panics on the processor and is clamped on the card.
- Division by zero in integers panics on the processor and gives the dividend on the card.

## Measured (2026-12-21, laptop, `examples/bvh.rs`)

A (2,3) torus knot in a BVH, a camera ray and a shadow ray per pixel (best of 3 calls, scene already on the card):

| scene | device | time | Mrays/s |
|---|---|---|---|
| 200k triangles, 1280×800 | processor, 12 threads | 50 ms | 41 |
| | NVIDIA RTX 3050 Laptop (dedicated) | 5.5 ms (kernel 3.4) | 372 |
| | Intel UHD (ADL-S GT0.5, integrated) | 42-82 ms | 25-48 |
| | llvmpipe (software Vulkan) | 85 ms | 24 |
| 1M triangles, 3840×2160 | processor, 12 threads | 449 ms | 37 |
| | NVIDIA RTX 3050 Laptop | 41 ms (kernel 31.5) | 406 |
| | Intel UHD | 589 ms | 28 |

The dedicated card is 9-11× the processor per call and ~14× in the kernel itself. Most of what is left of a call
is hashing the inputs to see that they did not change (6.7 ms for 36 MB): an explicit kept input would remove it.
Result, read-back and parameter buffers are reused between calls of the same size.

Run it: `cargo run --release -p biformis --example bvh <out-dir>`. Env: `W`, `H`, `TRIS` (thousands), `RUNS`.
Run the tests: `cargo test --release -p biformis`; they run every kernel on every device found.

## Next

- An explicit kept input (`device.keep(&slice)`) so a large scene is not hashed every call.
- `match`; `&mut` local helpers (`ptr<function, T>`); structs in buffers (with WGSL's layout rules).
- Writable buffers and atomics.
- A persistent `Bound` input for scenes larger than a hash is worth.
- Port `core/src/solid/trace.rs`'s `Scene::hit` (80% of the icon tracer's time) as the first real user.
