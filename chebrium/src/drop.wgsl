// The optics of the droplet glass, one recipe for the shell (`src/glass.wgsl`) and for programs (`layer.rs`; the
// processor's copy of it is `canvas::DropRay`). After the Shadertoy "Liquid glASS" (tfyXRz): the normal stands straight
// at the viewer inside and turns outward at the edge, the picture is bent by Snell's law (three colours apart), a
// Fresnel reflection goes dark at the very edge, a thin line and a soft shade run down the sides, a bright line inside.
struct DropP {
    a: vec4<f32>,   // curve, reflection, brightness, share of the frost taken off at the rim
    b: vec4<f32>,   // light direction (x, y), light from below, strength of the pale swell
    c: vec4<f32>,   // inset of the bright line, width of the dark line, reach of the soft shade, outline (0 / 1)
    e: vec4<f32>,   // strength of the dark line, of the soft shade, how much they keep to the sides, -
}

struct DropO {
    s: f32,             // how far the normal has turned, 0 inside .. 1 at the edge
    r: vec2<f32>,       // where red, green and blue are read from, px from the pixel
    g: vec2<f32>,
    bl: vec2<f32>,
    mirror: vec2<f32>,  // where the reflection is read from
    fres: f32,
    ggx: f32,
}

fn drop_ggx(NdotL: f32, NdotV: f32, NdotH: f32) -> f32 {
    if (NdotL <= 0.0) { return 0.0; }
    let r = 0.5;
    let a = r * r;
    let nh2 = NdotH * NdotH;
    let d = a / (3.14159265 * pow(nh2 * (a - 1.0) + 1.0, 2.0));
    let k = r * 0.5;
    let v = 1.0 / ((NdotL * (1.0 - k) + k) * (clamp(NdotV, 0.0, 1.0) * (1.0 - k) + k));
    return NdotL * d * v;
}

// `reach`: how far (px) the ray goes before it meets the picture; `ab`: how far the colours part
fn drop_optics(depth: f32, bezel: f32, reach: f32, ab: f32, n: vec2<f32>, curve: f32) -> DropO {
    var o: DropO;
    o.s = pow(1.0 - clamp(depth / bezel, 0.0, 1.0), curve);
    let nrm = normalize(mix(vec3(0.0, 0.0, -1.0), vec3(n, 0.0), o.s));
    let I = vec3(0.0, 0.0, 1.0);
    let V = vec3(0.0, 0.0, -1.0);
    let rr = refract(I, nrm, 1.0003 / (1.5 - ab));
    let rg = refract(I, nrm, 1.0003 / (1.5 - 0.9 * ab));
    let rb = refract(I, nrm, 1.0003 / (1.5 + 0.5 * ab));
    o.r = rr.xy / max(abs(rr.z), 0.001) * reach;
    o.g = rg.xy / max(abs(rg.z), 0.001) * reach;
    o.bl = rb.xy / max(abs(rb.z), 0.001) * reach;
    let NdotV = clamp(dot(V, nrm), 0.0, 1.0);
    o.fres = 0.04 + 0.96 * pow(1.0 - NdotV, 5.0);
    let Rv = reflect(I, nrm);
    let hl = Rv + V;
    let H = hl / max(length(hl), 0.0001);
    // (its peak, 1 / (pi * 0.25^2) at the middle, is taken as 1: the glass does not light up in an sRGB picture)
    o.ggx = drop_ggx(dot(nrm, Rv), NdotV, dot(nrm, H)) * (3.14159265 * 0.0625);
    o.mirror = Rv.xy / max(abs(Rv.z), 0.001) * reach;
    return o;
}

// the bent picture and what it reflects, together. The reflection only adds light (screened on, so a bright picture does
// not clip): it never takes the picture away, so a strong reflection cannot turn the rim black. The dark rim is the
// outline's own line (`drop_light`)
fn drop_mix(col: vec3<f32>, refl: vec3<f32>, o: DropO, d: DropP) -> vec3<f32> {
    let add = clamp(refl * o.ggx * o.fres * d.a.y, vec3(0.0), vec3(1.0));
    return 1.0 - (1.0 - col) * (1.0 - add);
}

// the lit side and the dark sides; `depth` and the lengths in `d` are in one unit
fn drop_light(col: vec3<f32>, depth: f32, bezel: f32, n: vec2<f32>, d: DropP, rim: f32, px: f32) -> vec3<f32> {
    var c = col;
    if (depth < 40.0 * px) {
        let nd = dot(n, d.b.xy);
        let top = pow(max(nd, 0.0), 2.2);
        let bottom = pow(max(-nd, 0.0), 3.0) * d.b.z;
        let rim_k = mix(1.0, 0.45, smoothstep(0.45, 0.9, dot(c, vec3(0.299, 0.587, 0.114))));
        let line = exp(-abs(depth - d.c.x) / px);
        c += vec3(1.0) * rim_k * line * (0.10 + 0.70 * (top + bottom)) * rim;
        let swell = max(bezel * 0.22, 3.0 * px);
        let band = exp(-pow((depth - swell) / (swell * 0.8), 2.0));
        c += vec3(1.0) * rim_k * band * (0.55 + 0.45 * top + 0.35 * bottom) * 0.12 * d.b.w * rim;
    }
    // (the shade is gone by twice the band's width: |n.x| jumps along the medial axis of a rectangle)
    let sides = pow(abs(n.x), d.e.z);
    let dark_line = exp(-depth / d.c.y) * d.e.x * d.c.w;
    let dark_soft = exp(-depth / min(d.c.z, max(bezel * 0.6, 3.0 * px))) * d.e.y * (1.0 - smoothstep(bezel, bezel * 2.2, depth));
    return c * (1.0 - clamp((dark_line + dark_soft) * sides, 0.0, 1.0));
}
