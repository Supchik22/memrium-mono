//! The 3D map drawn by the graphics card (a `chebrium::scene::Scene`): the sky, the ground tiles laid on the terrain,
//! buildings, bridges and towers lit by the sun with shadows from a shadow map, and the wires, multisampled.
//!
//! The program (main thread) decides what is drawn and hands it over as a [`Frame3d`]; the scene keeps what it uploaded
//! (tile textures, ground grids, meshes) by key and frees what was not used for a while.

use crate::ground::Cell;
use crate::mesh::{self, GroundMesh, GroundVert, LineVert, Mesh, Vert};
use crate::tiles::Tile;
use bytemuck::{Pod, Zeroable};
use chebrium::scene::{wgpu, Gpu, Scene, FORMAT};
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

const SHADER: &str = include_str!("map3d.wgsl");
const SAMPLES: u32 = 4;
const SHADOW_SIDE: u32 = 2048;
/// what stays on the card unused this many frames goes
const FORGET_AFTER: u64 = 240;
const MAX_TEXTURES: usize = 360;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Globals {
    pub vp: [[f32; 4]; 4],
    pub light_vp: [[f32; 4]; 4],
    pub eye: [f32; 4],
    pub sun: [f32; 4],
    pub sky_top: [f32; 4],
    pub haze: [f32; 4],
    pub fog: [f32; 4],
    pub view: [f32; 4],
    pub ids: [u32; 4],
    pub look: [f32; 4],
    pub shadow_at: [f32; 4],
    pub ambient: [f32; 4],
    pub accent: [f32; 4],
    pub wire: [f32; 4],
    pub pal: [[[f32; 4]; 16]; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Item {
    model: [[f32; 4]; 4],
    uv: [f32; 4],
    extra: [f32; 4],
}

/// A ground tile to draw.
pub struct GroundItem {
    pub cell: Cell,
    /// changes when the terrain under it changed
    pub stamp: u64,
    pub mesh: Arc<GroundMesh>,
    /// the texture: tile key and dark look, with the tile itself (uploaded the first time it is seen)
    pub tex: Option<((u8, u32, u32, bool), Arc<Tile>)>,
    /// offset (x, y) and scale (z) of this cell inside the texture's tile
    pub uv: [f32; 4],
    pub model: [[f32; 4]; 4],
}

/// Buildings of a data tile, or the bridges and power lines.
pub struct ChunkItem {
    pub id: u64,
    pub stamp: u64,
    pub mesh: Arc<Mesh>,
    pub model: [[f32; 4]; 4],
}

/// A vector tile to draw (flat, in the 2D view).
pub struct VecItem {
    pub key: (u8, u32, u32),
    pub mesh: Arc<crate::vmesh::VMesh>,
    pub model: [[f32; 4]; 4],
    /// world pixels per metre
    pub ppm: f32,
    /// 0..1: a tile that has just come fades in
    pub alpha: f32,
}

/// Everything one frame shows.
pub struct Frame3d {
    pub vector: Vec<VecItem>,
    pub globals: Globals,
    pub ground: Vec<GroundItem>,
    pub chunks: Vec<ChunkItem>,
    /// what the ground is where no tile is drawn
    pub plain: [f32; 3],
    pub shadows: bool,
}

struct Pipelines {
    sky: wgpu::RenderPipeline,
    ground: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    vfill: wgpu::RenderPipeline,
    vseg: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    uniforms_layout: wgpu::BindGroupLayout,
    shadow_layout: wgpu::BindGroupLayout,
    tile_layout: wgpu::BindGroupLayout,
}

struct GpuGround {
    buf: wgpu::Buffer,
    used: u64,
}

struct GpuTex {
    bind: wgpu::BindGroup,
    used: u64,
}

struct GpuVec {
    fills: Option<wgpu::Buffer>,
    fill_count: u32,
    segs: Option<wgpu::Buffer>,
    seg_count: u32,
    used: u64,
}

struct GpuChunk {
    verts: Option<wgpu::Buffer>,
    idx: Option<wgpu::Buffer>,
    count: u32,
    lines: Option<wgpu::Buffer>,
    line_count: u32,
    used: u64,
}

struct Targets {
    size: [u32; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

struct State {
    device_id: u64,
    p: Pipelines,
    globals: wgpu::Buffer,
    shadow_view: wgpu::TextureView,
    shadow_bind: wgpu::BindGroup,
    /// a shadow map with nothing in it, for frames without shadows
    tile_sampler: wgpu::Sampler,
    ground_idx: wgpu::Buffer,
    ground_count: u32,
    plain_tex: wgpu::BindGroup,
    targets: Option<Targets>,
    grounds: HashMap<(Cell, u64), GpuGround>,
    textures: HashMap<(u8, u32, u32, bool), GpuTex>,
    chunks: HashMap<(u64, u64), GpuChunk>,
    vecs: HashMap<(u8, u32, u32), GpuVec>,
    frame: u64,
}

#[derive(Default)]
pub struct MapScene {
    pub frame: Option<Frame3d>,
    state: Option<State>,
    /// how long the last frame took on the processor side (ms), for MEMRIUM_MAPS_PERF
    pub last_ms: f32,
}

impl Scene for MapScene {
    fn render(&mut self, gpu: &Gpu<'_>, target: &wgpu::TextureView, size: [u32; 2]) {
        let t0 = std::time::Instant::now();
        if self.state.as_ref().map(|s| s.device_id) != Some(gpu.id) {
            self.state = Some(State::new(gpu));
        }
        let (Some(st), Some(f)) = (self.state.as_mut(), self.frame.as_ref()) else {
            clear(gpu, target, [0.5, 0.5, 0.5]);
            return;
        };
        st.draw(gpu, target, size, f);
        self.last_ms = t0.elapsed().as_secs_f32() * 1000.0;
    }
}

fn clear(gpu: &Gpu<'_>, target: &wgpu::TextureView, c: [f32; 3]) {
    let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("map clear") });
    {
        let _p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("map clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: c[0] as f64, g: c[1] as f64, b: c[2] as f64, a: 1.0 }), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
    }
    gpu.queue.submit([enc.finish()]);
}

fn vertex_layouts() -> (wgpu::VertexBufferLayout<'static>, wgpu::VertexBufferLayout<'static>, wgpu::VertexBufferLayout<'static>) {
    const SOLID: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Uint32, 4 => Float32x2, 5 => Unorm8x4, 6 => Uint32];
    const GROUND: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
    const LINE: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32];
    (
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &SOLID },
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<GroundVert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &GROUND },
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<LineVert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &LINE },
    )
}

impl Pipelines {
    fn new(device: &wgpu::Device) -> Pipelines {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("map3d"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let uniform = |binding, dynamic| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: None },
            count: None,
        };
        let uniforms_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("map uniforms"), entries: &[uniform(0, false), uniform(1, true)] });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map shadow"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None },
            ],
        });
        let tile_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map tile"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let main_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("map main"), bind_group_layouts: &[&uniforms_layout, &shadow_layout, &tile_layout], push_constant_ranges: &[] });
        let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("map shadow pass"), bind_group_layouts: &[&uniforms_layout], push_constant_ranges: &[] });
        let (solid_vb, ground_vb, line_vb) = vertex_layouts();
        let ms = wgpu::MultisampleState { count: SAMPLES, mask: !0, alpha_to_coverage_enabled: false };
        // reversed depth: near is 1, far 0
        let depth = |write: bool, compare| Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: write, depth_compare: compare, stencil: Default::default(), bias: Default::default() });
        let target = |blend| Some(wgpu::ColorTargetState { format: FORMAT, blend, write_mask: wgpu::ColorWrites::ALL });
        let make = |label: &str, vs: &str, fs: &str, buffers: &[wgpu::VertexBufferLayout], blend, depth_state: Option<wgpu::DepthStencilState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&main_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), buffers, compilation_options: Default::default() },
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), targets: &[target(blend)], compilation_options: Default::default() }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: depth_state,
                multisample: ms,
                multiview: None,
                cache: None,
            })
        };
        let sky = make("map sky", "vs_sky", "fs_sky", &[], None, depth(false, wgpu::CompareFunction::Always));
        let ground = make("map ground", "vs_ground", "fs_ground", &[ground_vb], None, depth(true, wgpu::CompareFunction::GreaterEqual));
        let solid = make("map solid", "vs_solid", "fs_solid", &[solid_vb.clone()], None, depth(true, wgpu::CompareFunction::GreaterEqual));
        let lines = make("map wires", "vs_line", "fs_line", &[line_vb], Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), depth(false, wgpu::CompareFunction::GreaterEqual));
        const FILL: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x4];
        const SEG: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let fill_vb = wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &FILL };
        let seg_vb = wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Instance, attributes: &SEG };
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let vfill = make("map vector fills", "vs_vfill", "fs_vfill", &[fill_vb], over, depth(false, wgpu::CompareFunction::Always));
        let vseg = make("map vector lines", "vs_vseg", "fs_vseg", &[seg_vb], over, depth(false, wgpu::CompareFunction::Always));
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("map shadow"),
            layout: Some(&shadow_pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_shadow"), buffers: &[solid_vb], compilation_options: Default::default() },
            fragment: None,
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        Pipelines { sky, ground, solid, lines, vfill, vseg, shadow, uniforms_layout, shadow_layout, tile_layout }
    }
}

impl State {
    fn new(gpu: &Gpu<'_>) -> State {
        let device = gpu.device;
        let p = Pipelines::new(device);
        let globals = device.create_buffer(&wgpu::BufferDescriptor { label: Some("map globals"), size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("map shadow map"),
            size: wgpu::Extent3d { width: SHADOW_SIDE, height: SHADOW_SIDE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let cmp = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("map shadow"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() });
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map shadow"),
            layout: &p.shadow_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&shadow_view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&cmp) }],
        });
        let tile_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("map tiles"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let idx = mesh::ground_indices();
        let ground_idx = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("map ground grid"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX });
        // a one-texel texture bound for cells without a tile (they show `Item::extra`'s colour)
        let plain = upload_texture(gpu, &[0xFFFF_FFFFu32], 1);
        let plain_tex = tile_bind(device, &p.tile_layout, &plain, &tile_sampler);
        State {
            device_id: gpu.id,
            p,
            globals,
            shadow_view,
            shadow_bind,
            tile_sampler,
            ground_idx,
            ground_count: idx.len() as u32,
            plain_tex,
            targets: None,
            grounds: HashMap::new(),
            textures: HashMap::new(),
            chunks: HashMap::new(),
            vecs: HashMap::new(),
            frame: 0,
        }
    }

    fn targets(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.targets.as_ref().map(|t| t.size) == Some(size) {
            return;
        }
        let make = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: SAMPLES,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        self.targets = Some(Targets { size, color: make("map colour", FORMAT), depth: make("map depth", wgpu::TextureFormat::Depth32Float) });
    }

    fn draw(&mut self, gpu: &Gpu<'_>, target: &wgpu::TextureView, size: [u32; 2], f: &Frame3d) {
        let device = gpu.device;
        self.frame += 1;
        let frame = self.frame;
        self.targets(device, size);
        let mut g = f.globals;
        g.view[0] = size[0] as f32;
        g.view[1] = size[1] as f32;
        gpu.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));

        // what is not on the card yet goes up
        for item in &f.ground {
            let key = (item.cell, item.stamp);
            if let Some(e) = self.grounds.get_mut(&key) {
                e.used = frame;
            } else {
                let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("map ground"), contents: bytemuck::cast_slice(&item.mesh.verts), usage: wgpu::BufferUsages::VERTEX });
                self.grounds.insert(key, GpuGround { buf, used: frame });
            }
            if let Some((k, tile)) = &item.tex {
                if let Some(e) = self.textures.get_mut(k) {
                    e.used = frame;
                } else {
                    let tex = upload_texture(gpu, &tile.px, tile.side as u32);
                    let bind = tile_bind(device, &self.p.tile_layout, &tex, &self.tile_sampler);
                    self.textures.insert(*k, GpuTex { bind, used: frame });
                }
            }
        }
        for c in &f.chunks {
            let key = (c.id, c.stamp);
            if let Some(e) = self.chunks.get_mut(&key) {
                e.used = frame;
            } else {
                let m = &c.mesh;
                let verts = (!m.verts.is_empty()).then(|| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("map mesh"), contents: bytemuck::cast_slice(&m.verts), usage: wgpu::BufferUsages::VERTEX }));
                let idx = (!m.idx.is_empty()).then(|| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("map mesh idx"), contents: bytemuck::cast_slice(&m.idx), usage: wgpu::BufferUsages::INDEX }));
                let lines = (!m.lines.is_empty()).then(|| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("map wires"), contents: bytemuck::cast_slice(&m.lines), usage: wgpu::BufferUsages::VERTEX }));
                self.chunks.insert(key, GpuChunk { verts, idx, count: m.idx.len() as u32, lines, line_count: m.lines.len() as u32, used: frame });
            }
        }
        for t in &f.vector {
            if let Some(e) = self.vecs.get_mut(&t.key) {
                // (a mesh made again under the same key is rare: it is told by its size)
                if e.fill_count as usize == t.mesh.fills.len() && e.seg_count as usize == t.mesh.segs.len() {
                    e.used = frame;
                    continue;
                }
            }
            let m = &t.mesh;
            let fills = (!m.fills.is_empty()).then(|| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("map vector fills"), contents: bytemuck::cast_slice(&m.fills), usage: wgpu::BufferUsages::VERTEX }));
            let segs = (!m.segs.is_empty()).then(|| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("map vector lines"), contents: bytemuck::cast_slice(&m.segs), usage: wgpu::BufferUsages::VERTEX }));
            self.vecs.insert(t.key, GpuVec { fills, fill_count: m.fills.len() as u32, segs, seg_count: m.segs.len() as u32, used: frame });
        }
        self.forget(frame);

        // the per-draw blocks, one buffer
        let align = device.limits().min_uniform_buffer_offset_alignment as usize;
        let stride = std::mem::size_of::<Item>().div_ceil(align) * align;
        let count = 1 + f.ground.len() + f.chunks.len() + f.vector.len();
        let mut bytes = vec![0u8; stride * count];
        let put = |bytes: &mut Vec<u8>, i: usize, item: Item| bytes[i * stride..i * stride + std::mem::size_of::<Item>()].copy_from_slice(bytemuck::bytes_of(&item));
        put(&mut bytes, 0, Item { model: identity(), ..Item::default() });
        for (i, gi) in f.ground.iter().enumerate() {
            let plain = gi.tex.is_none();
            let c = f.plain;
            put(&mut bytes, 1 + i, Item { model: gi.model, uv: if plain { [0.0, 0.0, 0.0, 1.0] } else { gi.uv }, extra: [c[0], c[1], c[2], 1.0] });
        }
        for (i, c) in f.chunks.iter().enumerate() {
            put(&mut bytes, 1 + f.ground.len() + i, Item { model: c.model, ..Item::default() });
        }
        for (i, t) in f.vector.iter().enumerate() {
            put(&mut bytes, 1 + f.ground.len() + f.chunks.len() + i, Item { model: t.model, uv: [0.0; 4], extra: [t.ppm, t.alpha, 0.0, 0.0] });
        }
        let items = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("map items"), contents: &bytes, usage: wgpu::BufferUsages::UNIFORM });
        let uniforms = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map uniforms"),
            layout: &self.p.uniforms_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.globals.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &items, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<Item>() as u64) }) },
            ],
        });
        let off = |i: usize| (i * stride) as u32;
        let chunk_off = |i: usize| off(1 + f.ground.len() + i);

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("map") });
        // the sun's view of what stands up
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("map shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.shadow_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            if f.shadows {
                pass.set_pipeline(&self.p.shadow);
                for (i, c) in f.chunks.iter().enumerate() {
                    let Some(gc) = self.chunks.get(&(c.id, c.stamp)) else { continue };
                    let (Some(v), Some(ix)) = (&gc.verts, &gc.idx) else { continue };
                    pass.set_bind_group(0, &uniforms, &[chunk_off(i)]);
                    pass.set_vertex_buffer(0, v.slice(..));
                    pass.set_index_buffer(ix.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..gc.count, 0, 0..1);
                }
            }
        }
        let t = self.targets.as_ref().expect("targets were made");
        {
            let c = f.plain;
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("map"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.color,
                    resolve_target: Some(target),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: c[0] as f64, g: c[1] as f64, b: c[2] as f64, a: 1.0 }), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(1, &self.shadow_bind, &[]);
            pass.set_bind_group(2, &self.plain_tex, &[]);
            pass.set_pipeline(&self.p.sky);
            pass.set_bind_group(0, &uniforms, &[0]);
            pass.draw(0..3, 0..1);

            pass.set_pipeline(&self.p.ground);
            pass.set_index_buffer(self.ground_idx.slice(..), wgpu::IndexFormat::Uint32);
            for (i, gi) in f.ground.iter().enumerate() {
                let Some(gg) = self.grounds.get(&(gi.cell, gi.stamp)) else { continue };
                let bind = gi.tex.as_ref().and_then(|(k, _)| self.textures.get(k)).map(|t| &t.bind).unwrap_or(&self.plain_tex);
                pass.set_bind_group(0, &uniforms, &[off(1 + i)]);
                pass.set_bind_group(2, bind, &[]);
                pass.set_vertex_buffer(0, gg.buf.slice(..));
                pass.draw_indexed(0..self.ground_count, 0, 0..1);
            }

            // the flat vector map: each tile, the coarse ones first
            for (i, t) in f.vector.iter().enumerate() {
                let Some(gv) = self.vecs.get(&t.key) else { continue };
                let off_v = off(1 + f.ground.len() + f.chunks.len() + i);
                pass.set_bind_group(0, &uniforms, &[off_v]);
                if let Some(b) = &gv.fills {
                    pass.set_pipeline(&self.p.vfill);
                    pass.set_vertex_buffer(0, b.slice(..));
                    pass.draw(0..gv.fill_count, 0..1);
                }
                if let Some(b) = &gv.segs {
                    pass.set_pipeline(&self.p.vseg);
                    pass.set_vertex_buffer(0, b.slice(..));
                    pass.draw(0..6, 0..gv.seg_count);
                }
            }

            pass.set_pipeline(&self.p.solid);
            for (i, c) in f.chunks.iter().enumerate() {
                let Some(gc) = self.chunks.get(&(c.id, c.stamp)) else { continue };
                let (Some(v), Some(ix)) = (&gc.verts, &gc.idx) else { continue };
                pass.set_bind_group(0, &uniforms, &[chunk_off(i)]);
                pass.set_vertex_buffer(0, v.slice(..));
                pass.set_index_buffer(ix.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..gc.count, 0, 0..1);
            }

            pass.set_pipeline(&self.p.lines);
            for (i, c) in f.chunks.iter().enumerate() {
                let Some(gc) = self.chunks.get(&(c.id, c.stamp)) else { continue };
                let Some(l) = &gc.lines else { continue };
                pass.set_bind_group(0, &uniforms, &[chunk_off(i)]);
                pass.set_vertex_buffer(0, l.slice(..));
                pass.draw(0..gc.line_count, 0..1);
            }
        }
        gpu.queue.submit([enc.finish()]);
    }

    fn forget(&mut self, frame: u64) {
        let old = |used: u64| frame.saturating_sub(used) > FORGET_AFTER;
        // ground grids come and go as the view moves: only the recent ones stay
        self.grounds.retain(|_, v| frame.saturating_sub(v.used) < 30);
        self.chunks.retain(|_, v| !old(v.used));
        self.vecs.retain(|_, v| !old(v.used));
        if self.textures.len() > MAX_TEXTURES {
            let mut by_age: Vec<(u64, (u8, u32, u32, bool))> = self.textures.iter().filter(|(_, v)| v.used != frame).map(|(k, v)| (v.used, *k)).collect();
            by_age.sort_unstable_by_key(|a| a.0);
            let extra = self.textures.len() - MAX_TEXTURES;
            for (_, k) in by_age.into_iter().take(extra) {
                self.textures.remove(&k);
            }
        }
        self.textures.retain(|_, v| !old(v.used));
    }
}

fn identity() -> [[f32; 4]; 4] {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// A square tile (`0xAARRGGBB` texels) on the card, with its mip levels.
fn upload_texture(gpu: &Gpu<'_>, px: &[u32], side: u32) -> wgpu::Texture {
    let levels = 32 - side.leading_zeros();
    let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("map tile"),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut level: Vec<u32> = px.to_vec();
    let mut s = side;
    for l in 0..levels {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: l, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(&level),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s * 4), rows_per_image: Some(s) },
            wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
        );
        if s == 1 {
            break;
        }
        let h = s / 2;
        let mut next = vec![0u32; (h * h) as usize];
        for y in 0..h as usize {
            for x in 0..h as usize {
                let at = |dx: usize, dy: usize| level[(y * 2 + dy) * s as usize + x * 2 + dx];
                let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
                let ch = |sh: u32| (((a >> sh & 255) + (b >> sh & 255) + (c >> sh & 255) + (d >> sh & 255) + 2) / 4) << sh;
                next[y * h as usize + x] = ch(24) | ch(16) | ch(8) | ch(0);
            }
        }
        level = next;
        s = h;
    }
    tex
}

fn tile_bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, tex: &wgpu::Texture, sampler: &wgpu::Sampler) -> wgpu::BindGroup {
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("map tile"),
        layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) }],
    })
}

// ------------------------------------------------------------------------------------------------- matrices

pub type M4 = [[f64; 4]; 4];

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut r = [[0.0; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            r[i][j] = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    r
}

/// Row-major f64 to the column-major f32 WGSL reads.
pub fn to_gpu(m: &M4) -> [[f32; 4]; 4] {
    let mut r = [[0.0f32; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            r[j][i] = m[i][j] as f32;
        }
    }
    r
}

/// World px -> clip space for a view (reversed depth, near plane at `near` px).
pub fn view_proj(v: &crate::camera::View) -> M4 {
    let (sb, cb) = v.cam.bearing.to_radians().sin_cos();
    let (sp, cp) = v.cam.pitch.to_radians().sin_cos();
    let d = v.d;
    let view: M4 = [[cb, sb, 0.0, 0.0], [-sb * cp, cb * cp, -sp, 0.0], [sb * sp, -cb * sp, -cp, d], [0.0, 0.0, 0.0, 1.0]];
    let near = d * 0.002;
    let proj: M4 = [[2.0 * d / v.w, 0.0, 0.0, 0.0], [0.0, -2.0 * d / v.h, 0.0, 0.0], [0.0, 0.0, 0.0, near], [0.0, 0.0, 1.0, 0.0]];
    mul(&proj, &view)
}

/// An orthographic view from the sun over a square of `radius` world px around `c` (depth 0..1 over `depth` px each way).
pub fn light_proj(sun: [f64; 3], c: [f64; 3], radius: f64, depth: f64) -> M4 {
    let f = [-sun[0], -sun[1], -sun[2]];
    let n = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
    let f = [f[0] / n, f[1] / n, f[2] / n];
    let up = [0.0, 0.0, 1.0];
    let cr = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let r = cr(f, up);
    let rl = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt().max(1e-9);
    let r = [r[0] / rl, r[1] / rl, r[2] / rl];
    let u = cr(r, f);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let row = |a: [f64; 3], k: f64, add: f64| [a[0] * k, a[1] * k, a[2] * k, -dot(a, c) * k + add];
    [row(r, 1.0 / radius, 0.0), row(u, 1.0 / radius, 0.0), row(f, 0.5 / depth, 0.5), [0.0, 0.0, 0.0, 1.0]]
}

/// Mesh metres (origin `o`, `mpu` metres per unit) -> world px of the view, with heights in metres above `elev`.
pub fn model(v: &crate::camera::View, o: [f64; 2], mpu: f64, ppm: f64, elev: f64) -> M4 {
    let mut dx = o[0] - v.cam.center[0];
    dx -= dx.round();
    let ox = dx * v.ws;
    let oy = (o[1] - v.cam.center[1]) * v.ws;
    let s = v.ws / mpu;
    [[s, 0.0, 0.0, ox], [0.0, s, 0.0, oy], [0.0, 0.0, ppm, -elev * ppm], [0.0, 0.0, 0.0, 1.0]]
}

/// The same for a ground cell, whose column may be a copy of the world beside this one (no wrapping).
pub fn model_cell(v: &crate::camera::View, o: [f64; 2], mpu: f64, ppm: f64, elev: f64) -> M4 {
    let ox = (o[0] - v.cam.center[0]) * v.ws;
    let oy = (o[1] - v.cam.center[1]) * v.ws;
    let s = v.ws / mpu;
    [[s, 0.0, 0.0, ox], [0.0, s, 0.0, oy], [0.0, 0.0, ppm, -elev * ppm], [0.0, 0.0, 0.0, 1.0]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::{Camera, View};

    #[test]
    fn the_card_projects_like_the_processor() {
        let cam = Camera { center: crate::geo::to_merc(30.52, 50.45), zoom: 16.0, bearing: 33.0, pitch: 50.0 };
        let v = View::new(cam, 1280.0, 800.0, 1.0);
        let m = view_proj(&v);
        for &(x, y, z) in &[(0.0, 0.0, 0.0), (120.0, -300.0, 40.0), (-500.0, 200.0, 0.0)] {
            let c = [0, 1, 2, 3].map(|i| m[i][0] * x + m[i][1] * y + m[i][2] * z + m[i][3]);
            let p = v.project(x, y, z).unwrap();
            let sx = (c[0] / c[3] * 0.5 + 0.5) * v.w;
            let sy = (0.5 - c[1] / c[3] * 0.5) * v.h;
            assert!((sx - p.x).abs() < 1e-6 && (sy - p.y).abs() < 1e-6, "{x},{y},{z}: {sx},{sy} vs {p:?}");
            let depth = c[2] / c[3];
            assert!(depth > 0.0 && depth <= 1.0);
        }
    }

    #[test]
    fn the_sun_sees_the_centre_in_the_middle() {
        let l = light_proj([-0.4, 0.6, 0.7], [10.0, 20.0, 0.0], 500.0, 2000.0);
        let c = [0, 1, 2].map(|i| l[i][0] * 10.0 + l[i][1] * 20.0 + l[i][3]);
        assert!(c[0].abs() < 1e-9 && c[1].abs() < 1e-9 && (c[2] - 0.5).abs() < 1e-9);
    }
}
