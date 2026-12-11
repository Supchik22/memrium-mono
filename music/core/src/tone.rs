//! The colour of a cover, for the play button: the strongest hue in the picture, made deep enough for a white glyph.
//! Both the computer and the phone ask here, so a record has one colour on both.

const HUES: usize = 24;

/// Hue (0..6), saturation, value.
fn hsv([r, g, b]: [f32; 3]) -> [f32; 3] {
    let max = r.max(g).max(b);
    let d = max - r.min(g).min(b);
    let h = if d <= 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h, if max > 0.0 { d / max } else { 0.0 }, max]
}

fn rgb([h, s, v]: [f32; 3]) -> [f32; 3] {
    let f = |n: f32| {
        let k = (n + h).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)]
}

/// The colour of the picture `rgba` (straight, 4 bytes a pixel); `None` for a black, white or grey one.
pub fn tone(rgba: &[u8]) -> Option<[u8; 3]> {
    let mut weight = [0.0f32; HUES];
    let mut sum = [[0.0f32; 3]; HUES];
    let mut seen = 0usize;
    for p in rgba.chunks_exact(4).filter(|p| p[3] > 200) {
        seen += 1;
        let c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
        let [h, s, v] = hsv(c);
        if s < 0.25 || v < 0.2 {
            continue;
        }
        let k = ((h / 6.0 * HUES as f32) as usize).min(HUES - 1);
        let w = s * s * v;
        weight[k] += w;
        for i in 0..3 {
            sum[k][i] += c[i] * w;
        }
    }
    // a hue and its two neighbours together, so one that lies on a border is not split in two
    let around = |k: usize| [(k + HUES - 1) % HUES, k, (k + 1) % HUES];
    let total = |k: usize| around(k).iter().map(|&j| weight[j]).sum::<f32>();
    let best = (0..HUES).max_by(|&a, &b| total(a).total_cmp(&total(b)))?;
    let all = total(best);
    // a few coloured specks are not the colour of a cover
    if seen == 0 || all < seen as f32 * 0.01 {
        return None;
    }
    let mut c = [0.0f32; 3];
    for j in around(best) {
        for i in 0..3 {
            c[i] += sum[j][i] / all;
        }
    }
    let [h, s, v] = hsv(c);
    let mut c = rgb([h, s.clamp(0.45, 0.85), v.clamp(0.55, 0.9)]);
    // yellow and its like are too light under white
    let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    if light > 0.55 {
        c = c.map(|x| x * 0.55 / light);
    }
    Some(c.map(|x| (x * 255.0).round() as u8))
}

#[cfg(test)]
mod tests {
    use super::tone;

    fn picture(parts: &[([u8; 3], usize)]) -> Vec<u8> {
        parts.iter().flat_map(|&([r, g, b], n)| [r, g, b, 255].repeat(n)).collect()
    }

    #[test]
    fn the_strongest_hue_wins_over_a_larger_grey() {
        let c = tone(&picture(&[([40, 40, 40], 700), ([20, 60, 220], 200), ([200, 30, 30], 50)])).unwrap();
        assert!(c[2] > c[0] && c[2] > c[1], "blue: {c:?}");
    }

    #[test]
    fn a_grey_cover_has_no_colour_and_yellow_is_deepened() {
        assert_eq!(tone(&picture(&[([128, 128, 128], 100), ([250, 250, 250], 100)])), None);
        assert_eq!(tone(&[]), None);
        let c = tone(&picture(&[([255, 240, 20], 100)])).unwrap();
        assert!(c[0] < 200 && c[2] < c[1], "a deeper yellow: {c:?}");
    }
}
