// The 3D map on the card (see gpu.rs): sky, ground tiles on the terrain, buildings / bridges / towers, wires, and the
// sun's shadow map. World coordinates are logical pixels at the view's zoom from the view's centre: x east, y south,
// z up (the centre's ground is at 0). Meshes keep metres from their own origin; `it.model` places them.
// Colours are display (sRGB) values; light is worked out on them directly, as the flat map's colours are.

struct Globals {
    vp: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    // the eye (world px) and the camera's distance
    eye: vec4<f32>,
    // towards the sun (a direction), w: how strong it is
    sun: vec4<f32>,
    sky_top: vec4<f32>,
    haze: vec4<f32>,
    // fog start, fog end (world px from the eye), rise (0..1), night (0..1)
    fog: vec4<f32>,
    // target width, height (device px), device px per logical px, the horizon's height (NDC y)
    view: vec4<f32>,
    // hover pid, selected pid
    ids: vec4<u32>,
    // ground darkness in shade, wire alpha, the centre's ground height (metres), how much hills are shaded
    look: vec4<f32>,
    // shadow centre (world px), radius (world px), shadows on
    shadow_at: vec4<f32>,
    // ambient light colour, w: ambient strength
    ambient: vec4<f32>,
    accent: vec4<f32>,
    // wire colour
    wire: vec4<f32>,
    // the colours of the vector map (vmesh.rs)
    pal: array<vec4<f32>, 48>,
};

struct Item {
    model: mat4x4<f32>,
    // ground: uv offset (xy) and scale (z) into the tile texture
    uv: vec4<f32>,
    extra: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<uniform> it: Item;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_s: sampler_comparison;
@group(2) @binding(0) var tile: texture_2d<f32>;
@group(2) @binding(1) var tile_s: sampler;

// Heights grow out of the plane at the centre's ground with `rise`.
fn risen(z: f32, base: f32) -> f32 {
    let c = g.look.z;
    let b = c + (base - c) * g.fog.z;
    return b + (z - base) * g.fog.z;
}

fn place(p: vec3<f32>) -> vec3<f32> {
    return (it.model * vec4<f32>(p, 1.0)).xyz;
}

fn fogged(c: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let d = length(world - g.eye.xyz);
    let f = smoothstep(g.fog.x, g.fog.y, d) * 0.94;
    return mix(c, g.haze.rgb, f);
}

fn in_shadow(world: vec3<f32>) -> f32 {
    if (g.shadow_at.w < 0.5) {
        return 1.0;
    }
    let lp = g.light_vp * vec4<f32>(world, 1.0);
    let uv = vec2<f32>(lp.x * 0.5 + 0.5, -lp.y * 0.5 + 0.5);
    if (uv.x <= 0.0 || uv.y <= 0.0 || uv.x >= 1.0 || uv.y >= 1.0 || lp.z >= 1.0 || lp.z <= 0.0) {
        return 1.0;
    }
    let texel = 1.0 / f32(textureDimensions(shadow_map).x);
    var s = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            s += textureSampleCompareLevel(shadow_map, shadow_s, uv + vec2<f32>(f32(dx), f32(dy)) * texel * 1.2, lp.z - 0.0008);
        }
    }
    s /= 9.0;
    // the shadows end softly where the map of them ends
    let d = length(world.xy - g.shadow_at.xy) / g.shadow_at.z;
    return mix(s, 1.0, smoothstep(0.7, 0.98, d));
}

fn hash3(a: f32, b: f32, c: f32) -> f32 {
    return fract(sin(a * 12.9898 + b * 78.233 + c * 37.719) * 43758.5453);
}

// ------------------------------------------------------------------------------------------------- sky

struct SkyOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var o: SkyOut;
    o.pos = vec4<f32>(p[i], 0.0, 1.0);
    return o;
}

@fragment
fn fs_sky(v: SkyOut) -> @location(0) vec4<f32> {
    let y = 1.0 - 2.0 * v.pos.y / g.view.y;
    let h = g.view.w;
    let t = clamp((y - h) / max(1.0 - h, 0.05), 0.0, 1.0);
    let c = mix(g.haze.rgb, g.sky_top.rgb, smoothstep(0.0, 0.7, t));
    return vec4<f32>(c, 1.0);
}

// ------------------------------------------------------------------------------------------------- shadow pass

@vertex
fn vs_shadow(@location(0) pos: vec3<f32>, @location(1) base: f32) -> @builtin(position) vec4<f32> {
    let w = place(vec3<f32>(pos.xy, risen(pos.z, base)));
    return g.light_vp * vec4<f32>(w, 1.0);
}

// ------------------------------------------------------------------------------------------------- ground

struct GroundOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) nrm: vec3<f32>,
};

@vertex
fn vs_ground(@location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>) -> GroundOut {
    var o: GroundOut;
    let w = place(vec3<f32>(pos.xy, risen(pos.z, g.look.z)));
    o.pos = g.vp * vec4<f32>(w, 1.0);
    o.uv = it.uv.xy + uv * it.uv.z;
    o.world = w;
    o.nrm = nrm;
    return o;
}

@fragment
fn fs_ground(v: GroundOut) -> @location(0) vec4<f32> {
    // (a cell with no tile yet shows the plain ground colour)
    let c = select(textureSample(tile, tile_s, v.uv).rgb, it.extra.rgb, it.uv.w > 0.5);
    let n = normalize(v.nrm);
    let sun = normalize(g.sun.xyz);
    // hills: lit as the sun meets them, against flat ground (the map's own colours on the flat)
    let flat_lit = max(sun.z, 0.1);
    let hill = clamp(max(dot(n, sun), 0.0) / flat_lit, 0.45, 1.4);
    let k = 1.0 + (hill - 1.0) * g.look.w * g.fog.z;
    let sh = in_shadow(v.world + vec3<f32>(0.0, 0.0, 0.5));
    let shade = mix(g.look.x, 1.0, sh);
    var col = c * k * shade;
    return vec4<f32>(fogged(col, v.world), 1.0);
}

// ------------------------------------------------------------------------------------------------- solids

struct SolidOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) flags: u32,
    @location(5) @interpolate(flat) pid: u32,
};

@vertex
fn vs_solid(
    @location(0) pos: vec3<f32>,
    @location(1) base: f32,
    @location(2) nrm: vec3<f32>,
    @location(3) pid: u32,
    @location(4) uv: vec2<f32>,
    @location(5) color: vec4<f32>,
    @location(6) flags: u32,
) -> SolidOut {
    var o: SolidOut;
    let w = place(vec3<f32>(pos.xy, risen(pos.z, base)));
    o.pos = g.vp * vec4<f32>(w, 1.0);
    o.world = w;
    o.nrm = nrm;
    o.uv = uv;
    o.color = color;
    o.flags = flags;
    o.pid = pid;
    return o;
}

@fragment
fn fs_solid(v: SolidOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let fw = fwidth(v.uv);
    let mat = v.flags & 255u;
    // lattice towers: bars, with the gaps cut out while they are near enough to see
    if (mat == 5u && max(fw.x, fw.y) < 0.45) {
        let d1 = fract((v.uv.x + v.uv.y) / 3.2);
        let d2 = fract((v.uv.x - v.uv.y) / 3.2);
        let hz = fract(v.uv.y / 3.2);
        let bar = 0.09;
        if (d1 > bar && d2 > bar && hz > 0.05) {
            discard;
        }
    }
    var albedo = v.color.rgb;
    let to_eye = normalize(g.eye.xyz - v.world);
    var n = normalize(v.nrm);
    // thin and open things are seen from both sides
    if (dot(n, to_eye) < 0.0 && (mat == 5u || mat == 0u)) {
        n = -n;
    }
    let sun = normalize(g.sun.xyz);
    let night = g.fog.w;

    // the building under the pointer, the one picked
    if (v.pid != 0u && v.pid == g.ids.y) {
        albedo = mix(albedo, g.accent.rgb, 0.55);
    } else if (v.pid != 0u && v.pid == g.ids.x) {
        albedo = mix(albedo, g.accent.rgb, 0.32);
    }

    var glow = vec3<f32>(0.0);
    var spec_k = 0.0;
    let wall = abs(n.z) < 0.6;
    if ((mat == 1u || mat == 4u) && wall) {
        // windows: a storey high, about three metres apart
        let storey = max(v.color.a * 25.5, 2.6);
        let cw = select(3.1, 1.6, mat == 4u);
        let cu = v.uv.x / cw;
        let cv = v.uv.y / storey;
        let du = fw.x / cw;
        let dv = fw.y / storey;
        let fu = fract(cu);
        let fv = fract(cv);
        var u0 = 0.27;
        var u1 = 0.73;
        var v0 = 0.30;
        var v1 = 0.84;
        if (mat == 4u) {
            u0 = 0.05; u1 = 0.95; v0 = 0.06; v1 = 0.94;
        }
        let ea = max(du, 0.002);
        let eb = max(dv, 0.002);
        let inu = smoothstep(u0 - ea, u0 + ea, fu) * (1.0 - smoothstep(u1 - ea, u1 + ea, fu));
        let inv = smoothstep(v0 - eb, v0 + eb, fv) * (1.0 - smoothstep(v1 - eb, v1 + eb, fv));
        var m = inu * inv;
        // far away the pattern becomes its average
        let far = smoothstep(0.2, 0.55, max(du, dv));
        m = mix(m, (u1 - u0) * (v1 - v0), far);
        // nothing under the first metre
        m *= smoothstep(0.6, 1.0, v.uv.y);
        // glass: dark, with the sky in it as it is seen more sideways
        let fres = pow(1.0 - max(dot(n, to_eye), 0.0), 3.0);
        let sky = mix(g.haze.rgb, g.sky_top.rgb, 0.5);
        let glass = mix(vec3<f32>(0.20, 0.25, 0.31), sky, 0.25 + 0.55 * fres);
        albedo = mix(albedo, glass, m);
        spec_k = m * 0.6;
        if (night > 0.0) {
            // some windows are lit at night
            let cell = floor(cu) + floor(cv) * 97.0;
            let on = step(0.74, hash3(cell, f32(v.pid % 4096u), floor(cv)));
            let warm = mix(vec3<f32>(1.0, 0.78, 0.45), vec3<f32>(0.85, 0.9, 1.0), hash3(cell, 3.0, f32(v.pid % 977u)));
            let lit = mix(on, 0.26, far);
            glow = warm * m * lit * night * 0.95;
        }
    }
    if (mat == 3u) {
        spec_k = 0.9;
    }

    // light: the sky all round, the sun where it is not in shadow
    let d = max(dot(n, sun), 0.0);
    var sh = 1.0;
    if (d > 0.0) {
        sh = in_shadow(v.world + n * 0.6);
    }
    let amb = g.ambient.w * (0.82 + 0.18 * n.z) * g.ambient.rgb;
    var light = amb + vec3<f32>(d * g.sun.w * sh);
    // a little darker where walls meet the ground
    if (wall && mat != 6u) {
        light *= mix(0.74, 1.0, smoothstep(0.0, 4.0, v.uv.y));
    }
    var col = albedo * light;
    if (spec_k > 0.0) {
        let r = reflect(-sun, n);
        let s = pow(max(dot(r, to_eye), 0.0), 28.0) * spec_k * sh * g.sun.w * 1.6;
        col += vec3<f32>(1.0, 0.95, 0.82) * s;
    }
    col += glow;
    return vec4<f32>(fogged(col, v.world), 1.0);
}

// ------------------------------------------------------------------------------------------------- wires

struct LineOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) alpha: f32,
};

@vertex
fn vs_line(@location(0) a: vec3<f32>, @location(1) t: f32, @location(2) b: vec3<f32>, @location(3) side: f32) -> LineOut {
    var o: LineOut;
    let c = g.look.z;
    let wa = place(vec3<f32>(a.xy, c + (a.z - c) * g.fog.z));
    let wb = place(vec3<f32>(b.xy, c + (b.z - c) * g.fog.z));
    let ca = g.vp * vec4<f32>(wa, 1.0);
    let cb = g.vp * vec4<f32>(wb, 1.0);
    let me = select(ca, cb, t > 0.5);
    let w = select(wa, wb, t > 0.5);
    o.world = w;
    if (ca.w < g.eye.w * 0.002 || cb.w < g.eye.w * 0.002) {
        // behind the camera: nothing
        o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        o.alpha = 0.0;
        return o;
    }
    let sa = ca.xy / ca.w * g.view.xy;
    let sb = cb.xy / cb.w * g.view.xy;
    var dir = sb - sa;
    if (length(dir) < 1e-4) {
        dir = vec2<f32>(1.0, 0.0);
    }
    dir = normalize(dir);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let px = 1.15 * g.view.z;
    let off = nrm * side * px / g.view.xy;
    o.pos = vec4<f32>(me.xy + off * me.w, me.z, me.w);
    o.alpha = g.look.y * g.fog.z;
    return o;
}

@fragment
fn fs_line(v: LineOut) -> @location(0) vec4<f32> {
    let c = fogged(g.wire.rgb, v.world);
    let d = length(v.world - g.eye.xyz);
    let a = v.alpha * (1.0 - smoothstep(g.fog.x * 0.6, g.fog.y * 0.8, d));
    return vec4<f32>(c * a, a);
}


// ---- the vector map: tiles drawn as shapes and lines, at the exact size they are shown
// An item is a tile: `model` puts its 0..1 coordinates on the world (a scale and an offset), `extra.x` is the world
// pixels per metre. Nothing is stretched, a road's width is worked out here from the zoom.

struct VFillOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) colour: vec4<f32>,
};

fn local_of(world: vec2<f32>) -> vec2<f32> {
    return (world - it.model[3].xy) / it.model[0].x;
}

@vertex
fn vs_vfill(@location(0) v: vec4<f32>) -> VFillOut {
    var o: VFillOut;
    let w = (it.model * vec4<f32>(v.xy, 0.0, 1.0)).xy;
    o.pos = g.vp * vec4<f32>(w, 0.0, 1.0);
    o.local = v.xy;
    let c = g.pal[u32(v.z + 0.5)];
    o.colour = vec4<f32>(c.rgb, v.w * c.a);
    return o;
}

@fragment
fn fs_vfill(v: VFillOut) -> @location(0) vec4<f32> {
    // (what lies over the tile's edge belongs to the tile next to it)
    if (v.local.x < 0.0 || v.local.y < 0.0 || v.local.x > 1.0 || v.local.y > 1.0) {
        discard;
    }
    let a = v.colour.a * it.extra.y;
    return vec4<f32>(v.colour.rgb * a, a);
}

struct VSegOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) world: vec2<f32>,
    @location(1) pa: vec2<f32>,
    @location(2) pb: vec2<f32>,
    // half width, colour number, opacity, run so far (px)
    @location(3) info: vec4<f32>,
    // dash, gap (px)
    @location(4) dash: vec2<f32>,
};

@vertex
fn vs_vseg(@builtin(vertex_index) vi: u32, @location(0) ab: vec4<f32>, @location(1) p1: vec4<f32>, @location(2) p2: vec4<f32>) -> VSegOut {
    var corners = array<vec2<f32>, 6>(vec2<f32>(0.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(0.0, 1.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0));
    let c = corners[vi];
    let pa = (it.model * vec4<f32>(ab.xy, 0.0, 1.0)).xy;
    let pb = (it.model * vec4<f32>(ab.zw, 0.0, 1.0)).xy;
    let scale = it.model[0].x;
    let fill_w = max(p1.z * it.extra.x, p1.w);
    var w = fill_w + p2.x;
    var visible = 1.0;
    // an outline is left out of a road too narrow to have one (a bridge keeps it)
    if (p2.x > 0.0 && p2.x < 2.5 && fill_w < 2.0) {
        visible = 0.0;
    }
    let hw = 0.5 * w;
    let reach = hw + 1.0;
    let d = pb - pa;
    let len = max(length(d), 1e-4);
    let dir = d / len;
    let nrm = vec2<f32>(-dir.y, dir.x);
    let xy = mix(pa, pb, c.x) + dir * (c.x * 2.0 - 1.0) * reach + nrm * c.y * reach;
    var o: VSegOut;
    o.pos = g.vp * vec4<f32>(xy, 0.0, 1.0);
    if (visible < 0.5) {
        o.pos = vec4<f32>(0.0, 0.0, -2.0, 1.0);
    }
    o.world = xy;
    o.pa = pa;
    o.pb = pb;
    o.info = vec4<f32>(hw, p1.y, p2.w, p1.x * scale);
    o.dash = p2.yz;
    return o;
}

@fragment
fn fs_vseg(v: VSegOut) -> @location(0) vec4<f32> {
    let l = local_of(v.world);
    if (l.x < 0.0 || l.y < 0.0 || l.x > 1.0 || l.y > 1.0) {
        discard;
    }
    let d = v.pb - v.pa;
    let len = max(length(d), 1e-4);
    let dir = d / len;
    let t = clamp(dot(v.world - v.pa, dir), 0.0, len);
    let dist = length(v.world - (v.pa + dir * t));
    var a = clamp(v.info.x - dist + 0.5, 0.0, 1.0);
    if (v.dash.x > 0.0) {
        let run = v.info.w + t;
        let cycle = v.dash.x + v.dash.y;
        a = a * select(0.0, 1.0, run - floor(run / cycle) * cycle < v.dash.x);
    }
    if (a <= 0.0) {
        discard;
    }
    let c = g.pal[u32(v.info.y + 0.5)];
    let alpha = a * v.info.z * it.extra.y;
    return vec4<f32>(c.rgb * alpha, alpha);
}
