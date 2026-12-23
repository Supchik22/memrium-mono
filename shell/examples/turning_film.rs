//! A film of a saved 3D icon turning (dry the first time round, sprayed with water the second, wet the third), on plain white and on plain black, and nothing else, with the user's own glass:
//! `turning_film icon-name white.mp4 black.mp4 [width height [seconds a turn [frames]]]`, 60 frames a second. Every frame is drawn with
//! all the care, twice as large as it is shown.
use memrium_de::icondoc::{self, Appearance, Kind};
use memrium_de::iconrender::{wait_for_card, load_tune, Renderer};
use memrium_de::solid::{touch, Solid, View};
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let num = |i: usize, d: usize| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, h, turn) = (num(4, 1920), num(5, 1080), num(6, 5) * 60);
    let frames = num(7, turn * 3);
    let mut doc = icondoc::saved_docs().into_iter().find(|d| d.name == a[1]).expect("a saved icon of that name");
    let mut first: Vec<(u32, Solid)> = doc.layers().iter().filter_map(|n| match &n.kind { Kind::Layer(l) => Some((n.id, Solid::from_svg(&l.svg)?)), _ => None }).collect();
    let side = (h * 8 / 9).min(2048 / 2);
    wait_for_card(std::time::Duration::from_secs(60));
    let mut r = Renderer::new();
    r.all_cores = true;
    r.tune = load_tune();
    let start = |to: &str| std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{w}x{h}"), "-r", "60", "-i", "-", "-vf", "scale=out_color_matrix=bt709:out_range=tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-c:v", "libx264", "-preset", "medium", "-crf", "14", "-pix_fmt", "yuv420p", "-movflags", "+faststart", to])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut films = [(255.0f32, &a[2]), (0.0, &a[3])].map(|(paper, to)| {
        let mut film = start(to);
        let pipe = film.stdin.take().unwrap();
        (paper, film, pipe, vec![paper as u8; w * h * 3])
    });
    let (x0, y0) = ((w - side) / 2, (h - side) / 2);
    let mut seed = 7u32;
    let mut next = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let begun = std::time::Instant::now();
    for k in 0..frames {
        let t = k as f32 / turn as f32 * std::f32::consts::TAU;
        for (id, s) in &mut first {
            let mut now = Solid { turn: s.turn + t.to_degrees(), tilt: s.tilt + 14.0 * t.sin(), ..s.clone() };
            if (turn..turn * 2).contains(&k) {
                let view = View { centre: [500.0; 2], unit: 430.0, samples: 1, plate: [0.0, 1000.0], card: false, shadow: false };
                let at = [[next() * 1000.0, next() * 1000.0], [next() * 1000.0, next() * 1000.0], [next() * 1000.0, next() * 1000.0], [next() * 1000.0, next() * 1000.0]];
                for [at, up] in touch(memrium_de::iconrender::engine(), &now, &view, &at).into_iter().flatten() {
                    s.wet(at, up, 0.008 + 0.05 * next().powi(5));
                }
                now.drops = s.drops.clone();
            }
            if let Some(Kind::Layer(l)) = doc.find_mut(*id).map(|n| &mut n.kind) {
                l.svg = now.to_svg().into();
            }
        }
        let img = r.render(&doc, Appearance::Default, side as u32 * 2);
        for (paper, _, pipe, buf) in &mut films {
            for y in 0..side {
                for x in 0..side {
                    let mut sum = [0.0f32; 3];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let p = img.get_pixel((x * 2 + dx) as u32, (y * 2 + dy) as u32).0;
                        let al = p[3] as f32 / 255.0;
                        for c in 0..3 {
                            sum[c] += p[c] as f32 * al + *paper * (1.0 - al);
                        }
                    }
                    let at = ((y0 + y) * w + x0 + x) * 3;
                    for c in 0..3 {
                        buf[at + c] = (sum[c] / 4.0).round() as u8;
                    }
                }
            }
            pipe.write_all(buf).unwrap();
        }
    }
    for (_, mut film, pipe, _) in films {
        drop(pipe);
        assert!(film.wait().unwrap().success());
    }
    eprintln!("{frames} frames in {:.0} s", begun.elapsed().as_secs_f32());
}
