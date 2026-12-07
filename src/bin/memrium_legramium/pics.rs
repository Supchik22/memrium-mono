//! Pictures made for the messenger: squircle avatars with a lit glass rim, and rounded media tiles. Everything is
//! baked into the pixels once (a decoded picture is drawn many times), so drawing stays a plain `ui.picture`.

use chebrium::picture::Pic;

/// Signed distance in px to the superellipse `|x/a|^p + |y/b|^p = 1` (negative inside) and its outward normal.
fn superellipse(x: f32, y: f32, a: f32, b: f32, p: f32) -> (f32, f32, f32) {
    let (u, v) = (x / a, y / b);
    let f = (u.abs().powf(p) + v.abs().powf(p)).powf(1.0 / p).max(1e-6);
    let k = f.powf(1.0 - p);
    let gx = u.abs().powf(p - 1.0) * u.signum() * k / a;
    let gy = v.abs().powf(p - 1.0) * v.signum() * k / b;
    let g = (gx * gx + gy * gy).sqrt().max(1e-6);
    ((f - 1.0) / g, gx / g, gy / g)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Cut `px` (RGBA, n x n) to a squircle with a smooth edge and light its rim like a glass plate: a crisp bright line
/// along the top that fades round the sides, a faint one at the bottom, and a soft inner glow under the top edge.
pub fn squircle_rim(px: &mut [u8], n: u32) {
    let c = n as f32 / 2.0;
    let nf = n as f32;
    let (w1, w2) = (nf * 0.022 + 0.6, nf * 0.11);
    for y in 0..n {
        for x in 0..n {
            let (d, _nx, ny) = superellipse(x as f32 + 0.5 - c, y as f32 + 0.5 - c, c, c, 4.6);
            let cover = (0.5 - d).clamp(0.0, 1.0);
            let depth = (-d).max(0.0);
            let up = (-ny).max(0.0);
            let down = ny.max(0.0);
            let rim = (1.0 - smoothstep(0.0, w1, depth)) * (0.10 + 0.82 * up.powf(1.3) + 0.16 * down);
            let glow = (1.0 - smoothstep(0.0, w2, depth)) * 0.16 * up;
            let a_white = (rim + glow).clamp(0.0, 0.95);
            let i = ((y * n + x) * 4) as usize;
            for k in 0..3 {
                px[i + k] = (px[i + k] as f32 + (255.0 - px[i + k] as f32) * a_white) as u8;
            }
            px[i + 3] = (px[i + 3] as f32 * cover) as u8;
        }
    }
}

/// A profile photo: cropped square, scaled to `n` px, squircle with the lit rim.
pub fn avatar_photo(bytes: &[u8], n: u32) -> Option<Pic> {
    if bytes.is_empty() {
        return None;
    }
    let img = image::load_from_memory(bytes).ok()?;
    let side = img.width().min(img.height());
    let img = img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side).resize_exact(n, n, image::imageops::FilterType::Lanczos3).to_rgba8();
    let mut px = img.into_raw();
    squircle_rim(&mut px, n);
    Some(Pic::from_rgba(n, n, &px))
}

/// The avatar of a chat without a photo: a colour gradient with the same rim (the initials are drawn over it).
pub fn avatar_plain(c: [f32; 3], n: u32) -> Pic {
    let mut px = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        let t = y as f32 / n as f32;
        let k = 1.0 - 0.26 * t;
        for x in 0..n {
            let i = ((y * n + x) * 4) as usize;
            px[i] = (c[0] * k * 255.0) as u8;
            px[i + 1] = (c[1] * k * 255.0) as u8;
            px[i + 2] = (c[2] * k * 255.0) as u8;
            px[i + 3] = 255;
        }
    }
    squircle_rim(&mut px, n);
    Pic::from_rgba(n, n, &px)
}

/// A media tile: the picture fitted into at most `max` px on its long side, corners rounded by `radius` px (squircle).
pub fn media_tile(bytes: &[u8], max: u32, radius: f32, sticker: bool) -> Option<Pic> {
    if bytes.is_empty() {
        return None;
    }
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = (img.width().max(1), img.height().max(1));
    let s = (max as f32 / w.max(h) as f32).min(1.0);
    let (nw, nh) = (((w as f32 * s) as u32).max(1), ((h as f32 * s) as u32).max(1));
    let img = if s < 1.0 { img.resize_exact(nw, nh, image::imageops::FilterType::Lanczos3) } else { img };
    let mut px = img.to_rgba8().into_raw();
    if !sticker {
        let (a, b) = (nw as f32 / 2.0, nh as f32 / 2.0);
        let r = radius.min(a).min(b);
        for y in 0..nh {
            for x in 0..nw {
                // rounded rectangle with smoothed (squircle) corners
                let (qx, qy) = ((x as f32 + 0.5 - a).abs() - (a - r), (y as f32 + 0.5 - b).abs() - (b - r));
                let d = if qx > 0.0 && qy > 0.0 {
                    let (u, v) = (qx / r, qy / r);
                    ((u.powf(3.4) + v.powf(3.4)).powf(1.0 / 3.4) - 1.0) * r
                } else {
                    qx.max(qy) - r
                };
                let cover = (0.5 - d).clamp(0.0, 1.0);
                let i = ((y * nw + x) * 4 + 3) as usize;
                px[i] = (px[i] as f32 * cover) as u8;
            }
        }
    }
    Some(Pic::from_rgba(nw, nh, &px))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squircle_is_clear_in_the_corner_and_lit_on_top() {
        let c = avatar_plain([0.2, 0.4, 0.8], 64);
        let (px, w, _) = c.pixels();
        let at = |x: usize, y: usize| &px[(y * w + x) * 4..(y * w + x) * 4 + 4];
        // the corner is cut away, the middle is solid
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(32, 32)[3], 255);
        // the top edge is brighter than the bottom edge (BGRA: any colour channel)
        assert!(at(32, 1)[0] as u32 + at(32, 1)[1] as u32 > at(32, 62)[0] as u32 + at(32, 62)[1] as u32);
    }

    #[test]
    fn tile_corners_are_rounded() {
        let mut png = Vec::new();
        let img = image::RgbaImage::from_pixel(40, 30, image::Rgba([200, 50, 50, 255]));
        image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let t = media_tile(&png, 100, 10.0, false).unwrap();
        let (px, w, _) = t.pixels();
        assert_eq!(px[3], 0);
        assert_eq!(px[((15 * w + 20) * 4 + 3) as usize], 255);
        // the straight edges are whole: the middle of the top, bottom, left and right edge is solid
        let h = t.pixels().2;
        for (x, y) in [(w / 2, 0), (w / 2, h - 1), (0, h / 2), (w - 1, h / 2)] {
            assert_eq!(px[((y * w + x) * 4 + 3) as usize], 255, "edge pixel {x},{y}");
        }
    }
}
