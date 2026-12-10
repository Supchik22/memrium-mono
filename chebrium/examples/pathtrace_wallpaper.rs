//! A path tracer on the graphics card for wallpapers: rows of tall rounded slabs (glossy, painted) and stadium-shaped glass
//! tubes (clear, tinted by what the light passes through) standing on a glossy dark floor, lit by a studio softbox.
//! Everything is signed-distance shapes; light bounces between them, refracts through the glass and reflects in the floor.
//!
//!   cargo run -p chebrium --release --example pathtrace_wallpaper -- <out.png> [width height] [palette] [seed] [spp]
//!   palette: red | wine | sunset | pink       (spp = samples per pixel, 256 by default)

use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    w: u32,
    h: u32,
    batch: u32,
    nobj: u32,
    frame: u32,
    seed: u32,
    _p: [u32; 2],
    cam_o: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4],
    // x: the width of the picture plane in world units
    view: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Obj {
    // xyz position, w yaw
    at: [f32; 4],
    // slab: half sizes + corner radius; tube: half length, half height, radius, wall
    size: [f32; 4],
    // colour (albedo, or the absorption of glass) and w = kind (0 slab, 1 tube)
    col: [f32; 4],
    // x: 0 painted, 1 glass; y: the index of refraction
    extra: [f32; 4],
}

fn hash(n: f32) -> f32 {
    let s = (n * 127.1 + 311.7).sin() * 43758.547;
    s - s.floor()
}

fn palette(name: &str) -> Vec<[f32; 3]> {
    match name {
        "pink" => vec![[0.80, 0.14, 0.40], [0.95, 0.45, 0.62], [0.62, 0.07, 0.30], [0.98, 0.70, 0.76], [0.45, 0.04, 0.22]],
        "wine" => vec![[0.48, 0.03, 0.10], [0.72, 0.09, 0.18], [0.30, 0.02, 0.08], [0.88, 0.28, 0.30], [0.60, 0.05, 0.14]],
        "sunset" => vec![[0.85, 0.10, 0.12], [0.95, 0.40, 0.14], [0.70, 0.07, 0.32], [0.98, 0.62, 0.22], [0.50, 0.04, 0.22]],
        _ => vec![[0.80, 0.04, 0.08], [0.95, 0.20, 0.14], [0.55, 0.02, 0.07], [0.90, 0.12, 0.26], [0.99, 0.42, 0.30], [0.38, 0.01, 0.05]],
    }
}

fn scene(pal: &[[f32; 3]], seed: f32) -> Vec<Obj> {
    let col = |i: usize| pal[i % pal.len()];
    let mut objs = Vec::new();
    for k in 0..20 {
        let f = k as f32;
        let z = (f - 9.5) * 0.86 + 0.12 * (hash(f + 7.0 + seed) - 0.5);
        let hl = 2.2 + 3.2 * hash(f * 2.3 + seed);
        let x = (hash(f * 5.1 + seed) - 0.5) * 6.0 + 0.0;
        let hh = 0.9 + 1.9 * hash(f * 1.7 + seed + 3.0);
        let t = 0.24 + 0.14 * hash(f + 60.0 + seed);
        if k % 3 == 1 {
            // a stadium of clear glass; a painted slab stands low inside it
            let rad = 0.50 + 0.12 * hash(f + 9.0 + seed);
            let c = col(k + 2);
            let abs = [(1.0 - c[0]).max(0.02) * 3.0 + 0.2, (1.0 - c[1]).max(0.02) * 3.0 + 0.2, (1.0 - c[2]).max(0.02) * 3.0 + 0.2];
            objs.push(Obj { at: [x, hh * 0.92, z, 0.0], size: [hl * 0.8, hh * 0.92, rad, 0.24], col: [abs[0], abs[1], abs[2], 1.0], extra: [1.0, 1.5, 0.0, 0.0] });
            let c2 = col(k + 4);
            objs.push(Obj { at: [x, hh * 0.40, z, 0.0], size: [hl * 0.8 + rad * 0.5, hh * 0.40, rad * 0.45, rad * 0.44], col: [c2[0], c2[1], c2[2], 0.0], extra: [0.0, 0.0, 0.0, 0.0] });
        } else {
            let c = col(k);
            objs.push(Obj { at: [x, hh, z, 0.0], size: [hl, hh, t, t * 0.98], col: [c[0], c[1], c[2], 0.0], extra: [0.0, 0.0, 0.0, 0.0] });
        }
    }
    objs
}

fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).cloned().unwrap_or_else(|| "pathtrace.png".into());
    let w: u32 = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1920);
    let h: u32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1080);
    let pal = palette(a.get(4).map(|s| s.as_str()).unwrap_or("red"));
    let seed: f32 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let spp: u32 = a.get(6).and_then(|v| v.parse().ok()).unwrap_or(256);
    let objs = scene(&pal, seed);

    let d = norm([-0.62, -0.62, -0.48]);
    let right = norm([d[2], 0.0, -d[0]]);
    let up = {
        let u = [right[1] * d[2] - right[2] * d[1], right[2] * d[0] - right[0] * d[2], right[0] * d[1] - right[1] * d[0]];
        let u = norm(u);
        if u[1] < 0.0 { [-u[0], -u[1], -u[2]] } else { u }
    };
    let centre = [0.0f32, 0.9, 0.0];
    let dist = 26.0f32;
    let cam = [centre[0] - d[0] * dist, centre[1] - d[1] * dist, centre[2] - d[2] * dist];

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::VULKAN, ..Default::default() });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).expect("no adapter");
    eprintln!("on {}", adapter.get_info().name);
    let limits = adapter.limits();
    let required = wgpu::Limits { max_storage_buffer_binding_size: limits.max_storage_buffer_binding_size, max_buffer_size: limits.max_buffer_size, ..wgpu::Limits::default() };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("pathtrace"), required_limits: required, ..Default::default() })).expect("device");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("pathtrace"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::COMPUTE, ty, count: None };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("pathtrace"),
        entries: &[
            entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            entry(1, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }),
            entry(2, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None }),
        ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout], push_constant_ranges: &[] });
    let pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("pathtrace"), layout: Some(&pl), module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });

    let px = w as u64 * h as u64;
    let params_buf = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<Params>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let objs_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&objs), usage: wgpu::BufferUsages::STORAGE });
    let acc = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: px * 16, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let read = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: px * 16, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: params_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: objs_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: acc.as_entire_binding() },
        ],
    });
    // zero the accumulator
    {
        let mut enc = device.create_command_encoder(&Default::default());
        enc.clear_buffer(&acc, 0, None);
        queue.submit([enc.finish()]);
    }
    let zoom = 9.4f32;
    let batch = 2u32;
    let mut done = 0u32;
    let mut frame = 0u32;
    let t0 = std::time::Instant::now();
    while done < spp {
        let n = batch.min(spp - done);
        let p = Params {
            w,
            h,
            batch: n,
            nobj: objs.len() as u32,
            frame,
            seed: (seed * 1000.0) as u32,
            _p: [0; 2],
            cam_o: [cam[0], cam[1], cam[2], 0.0],
            right: [right[0], right[1], right[2], 0.0],
            up: [up[0], up[1], up[2], 0.0],
            fwd: [d[0], d[1], d[2], 0.0],
            view: [zoom * (w as f32 / h as f32), zoom, centre[0], 0.0],
        };
        queue.write_buffer(&params_buf, 0, bytemuck::bytes_of(&p));
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        let idx = queue.submit([enc.finish()]);
        // one batch at a time, so the driver's watchdog never sees a long job
        let _ = device.poll(wgpu::PollType::WaitForSubmissionIndex(idx));
        done += n;
        frame += 1;
        if frame % 16 == 0 {
            eprintln!("{done}/{spp} samples, {:.0}s", t0.elapsed().as_secs_f32());
        }
    }
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(&acc, 0, &read, 0, px * 16);
    let idx = queue.submit([enc.finish()]);
    let slice = read.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::WaitForSubmissionIndex(idx));
    let data: Vec<f32> = bytemuck::cast_slice(&slice.get_mapped_range()).to_vec();
    let inv = 1.0 / spp as f32;
    let mut img = vec![0u8; (px * 3) as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let i = (y * w as usize + x) * 4;
            let mut c = [data[i] * inv, data[i + 1] * inv, data[i + 2] * inv];
            // a gentle vignette
            let (fx, fy) = (x as f32 / w as f32 - 0.5, y as f32 / h as f32 - 0.5);
            let vig = 1.0 - 0.28 * (fx * fx + fy * fy) * 1.6;
            for (k, v) in c.iter_mut().enumerate() {
                let e = (*v * 1.3 * vig).max(0.0);
                // ACES (Narkowicz)
                let m = ((e * (2.51 * e + 0.03)) / (e * (2.43 * e + 0.59) + 0.14)).clamp(0.0, 1.0);
                let s = if m <= 0.0031308 { m * 12.92 } else { 1.055 * m.powf(1.0 / 2.4) - 0.055 };
                // a little noise against banding in the dark floor
                let dither = (hash((x * 3 + y * 7 + k) as f32 * 0.37) - 0.5) / 255.0;
                img[(y * w as usize + x) * 3 + k] = ((s + dither).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    image::save_buffer(&out, &img, w, h, image::ColorType::Rgb8).expect("save");
    println!("{out}  ({:.0}s)", t0.elapsed().as_secs_f32());
}

const SHADER: &str = r#"
struct Params {
  w: u32, h: u32, batch: u32, nobj: u32,
  frame: u32, seed: u32, p0: u32, p1: u32,
  cam_o: vec4<f32>, right: vec4<f32>, up: vec4<f32>, fwd: vec4<f32>, view: vec4<f32>,
};
struct Obj { at: vec4<f32>, size: vec4<f32>, col: vec4<f32>, extra: vec4<f32> };
@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read> objs: array<Obj>;
@group(0) @binding(2) var<storage, read_write> acc: array<vec4<f32>>;

var<private> rng: u32;
fn next() -> f32 {
  rng = rng * 747796405u + 2891336453u;
  var w = ((rng >> ((rng >> 28u) + 4u)) ^ rng) * 277803737u;
  w = (w >> 22u) ^ w;
  return f32(w) / 4294967296.0;
}

const KEY: vec3<f32> = vec3<f32>(-0.4, 0.80, 0.45);
const RIM: vec3<f32> = vec3<f32>(0.75, 0.35, -0.55);

fn env(d: vec3<f32>) -> vec3<f32> {
  var c = mix(vec3<f32>(0.02, 0.005, 0.01), vec3<f32>(1.15, 0.65, 0.66), smoothstep(-0.2, 1.0, d.y));
  let k = max(dot(d, normalize(KEY)), 0.0);
  c += vec3<f32>(1.0, 0.84, 0.76) * 4.2 * smoothstep(0.76, 0.97, k);
  let r = max(dot(d, normalize(RIM)), 0.0);
  c += vec3<f32>(1.0, 0.45, 0.50) * 1.6 * smoothstep(0.88, 0.99, r);
  return c;
}

fn sd_obj(o: Obj, p: vec3<f32>) -> f32 {
  var q = p - o.at.xyz;
  let s = sin(o.at.w);
  let c = cos(o.at.w);
  q = vec3<f32>(c * q.x + s * q.z, q.y, -s * q.x + c * q.z);
  if (o.col.w < 0.5) {
    let r = o.size.w;
    let d = abs(q) - o.size.xyz + vec3<f32>(r);
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0) - r;
  }
  let dx = q.x - clamp(q.x, -o.size.x, o.size.x);
  let ring = abs(length(vec2<f32>(dx, q.z)) - o.size.z) - o.size.w * 0.5;
  let hgt = abs(q.y) - o.size.y;
  let r = 0.03;
  let d = vec2<f32>(ring + r, hgt + r);
  return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

fn map(p: vec3<f32>) -> vec2<f32> {
  var best = vec2<f32>(p.y, f32(P.nobj));
  for (var i = 0u; i < P.nobj; i++) {
    let d = sd_obj(objs[i], p);
    if (d < best.x) { best = vec2<f32>(d, f32(i)); }
  }
  return best;
}

fn dist(p: vec3<f32>) -> f32 { return map(p).x; }

fn normal(p: vec3<f32>) -> vec3<f32> {
  let e = vec2<f32>(0.0012, -0.0012);
  return normalize(e.xyy * dist(p + e.xyy) + e.yyx * dist(p + e.yyx) + e.yxy * dist(p + e.yxy) + e.xxx * dist(p + e.xxx));
}

fn march(o: vec3<f32>, dir: vec3<f32>, inside: bool) -> vec2<f32> {
  var t = 0.0;
  for (var i = 0; i < 180; i++) {
    let m = map(o + dir * t);
    let d = select(m.x, -m.x, inside);
    if (d < 0.0004 * (1.0 + t * 0.15)) { return vec2<f32>(t, m.y); }
    t += d;
    if (t > 70.0) { break; }
  }
  return vec2<f32>(-1.0, 0.0);
}

fn cosine(n: vec3<f32>) -> vec3<f32> {
  let u1 = next();
  let u2 = next();
  let r = sqrt(u1);
  let ph = 6.2831853 * u2;
  let a = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.y) < 0.9);
  let t = normalize(cross(a, n));
  let b = cross(n, t);
  return normalize(t * (r * cos(ph)) + b * (r * sin(ph)) + n * sqrt(1.0 - u1));
}

fn sphere() -> vec3<f32> {
  let z = next() * 2.0 - 1.0;
  let ph = 6.2831853 * next();
  let r = sqrt(max(1.0 - z * z, 0.0));
  return vec3<f32>(r * cos(ph), z, r * sin(ph));
}

fn trace(ro: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
  var o = ro;
  var dir = rd;
  var inside = false;
  var tp = vec3<f32>(1.0);
  var rad = vec3<f32>(0.0);
  for (var b = 0; b < 12; b++) {
    let h = march(o, dir, inside);
    if (h.x < 0.0) {
      rad += tp * env(dir);
      break;
    }
    let p = o + dir * h.x;
    let n = normal(p);
    let id = u32(h.y);
    if (id == P.nobj) {
      // the floor: dark wine, glossy; brighter in the middle, a soft pool of colour under the shapes
      let r = length(p.xz);
      let alb = mix(vec3<f32>(0.34, 0.045, 0.09), vec3<f32>(0.07, 0.010, 0.025), smoothstep(1.0, 10.0, r));
      let cosv = max(dot(-dir, n), 0.0);
      let f = 0.03 + 0.97 * pow(1.0 - cosv, 5.0);
      if (next() < f * 0.8) {
        dir = normalize(reflect(dir, n) + sphere() * 0.03);
        if (dir.y < 0.0) { dir.y = -dir.y; }
      } else {
        dir = cosine(n);
        tp *= alb;
      }
      o = p + n * 0.003;
      continue;
    }
    let ob = objs[id];
    if (ob.extra.x > 0.5) {
      // clear glass: reflects by Fresnel, otherwise bends in or out; inside, the light is tinted by the way it has gone
      if (inside) { tp *= exp(-ob.col.xyz * h.x); }
      let nn = select(n, -n, inside);
      let ior = ob.extra.y;
      let eta = select(1.0 / ior, ior, inside);
      let cosi = clamp(dot(-dir, nn), 0.0, 1.0);
      let r0 = pow((1.0 - ior) / (1.0 + ior), 2.0);
      var f = r0 + (1.0 - r0) * pow(1.0 - cosi, 5.0);
      let rf = refract(dir, nn, eta);
      let tir = dot(rf, rf) < 1e-6;
      if (tir || next() < f) {
        dir = reflect(dir, nn);
        o = p + nn * 0.003;
      } else {
        dir = normalize(rf);
        o = p - nn * 0.003;
        inside = !inside;
      }
      continue;
    }
    // a painted slab: a coat of clear lacquer over a diffuse colour
    let cosv = max(dot(-dir, n), 0.0);
    let f = 0.04 + 0.96 * pow(1.0 - cosv, 5.0);
    if (next() < f) {
      dir = normalize(reflect(dir, n) + sphere() * 0.045);
      if (dot(dir, n) < 0.0) { dir = reflect(dir, n); }
    } else {
      dir = cosine(n);
      tp *= ob.col.xyz;
    }
    o = p + n * 0.003;
    // Russian roulette keeps the long paths cheap
    if (b > 4) {
      let q = clamp(max(tp.x, max(tp.y, tp.z)), 0.1, 0.95);
      if (next() > q) { break; }
      tp /= q;
    }
  }
  return rad;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
  if (gid.x >= P.w || gid.y >= P.h) { return; }
  let idx = gid.y * P.w + gid.x;
  rng = (idx * 1973u + P.frame * 9277u + P.seed * 26699u) | 1u;
  for (var i = 0u; i < 4u; i++) { next(); }
  var sum = vec3<f32>(0.0);
  for (var s = 0u; s < P.batch; s++) {
    let fx = (f32(gid.x) + next()) / f32(P.w) - 0.5;
    let fy = 0.5 - (f32(gid.y) + next()) / f32(P.h);
    let tgt = P.cam_o.xyz + P.fwd.xyz * 26.0 + P.right.xyz * (fx * P.view.x) + P.up.xyz * (fy * P.view.y);
    let dir = normalize(tgt - P.cam_o.xyz);
    let c = trace(P.cam_o.xyz + P.right.xyz * (fx * P.view.x) + P.up.xyz * (fy * P.view.y), dir);
    if (all(c == c) && c.x < 1e4 && c.y < 1e4 && c.z < 1e4) { sum += min(c, vec3<f32>(9.0)); }
  }
  acc[idx] += vec4<f32>(sum, 0.0);
}
"#;
