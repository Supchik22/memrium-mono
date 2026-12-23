//! The four S.T.A.L.K.E.R. games, redrawn by the pictures Steam gives them: a round sign of radiation that holds the whole scene.
//! `stalker_icons <out.png> [save]`: the first look large, the others and small sizes under it.
use memrium_de::icondoc::{self, Appearance, Background, FillKind, Glass, IconDoc, Kind, Layer, Node, Props, Shape, Variants};
use memrium_de::iconrender::{load_tune, Renderer};

/// A point at `angle` degrees (clockwise from the right) and `r` from the middle of the 1200 squares the scenes are drawn on.
fn at(angle: f32, r: f32) -> (f32, f32) {
    let (s, c) = angle.to_radians().sin_cos();
    (600.0 + c * r, 600.0 + s * r)
}

/// A blade of the sign, 60 degrees wide.
fn blade(from: f32, inner: f32, outer: f32) -> String {
    let (a, b, c, d) = (at(from, inner), at(from, outer), at(from + 60.0, outer), at(from + 60.0, inner));
    format!("M{:.0} {:.0} L{:.0} {:.0} A{outer} {outer} 0 0 1 {:.0} {:.0} L{:.0} {:.0} A{inner} {inner} 0 0 0 {:.0} {:.0} Z ", a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1, a.0, a.1)
}

/// The three blades that start at `first`.
fn blades(first: f32, inner: f32, outer: f32) -> String {
    (0..3).map(|i| blade(first + i as f32 * 120.0, inner, outer)).collect()
}

fn radial(id: &str, r: f32, stops: &[(f32, &str, f32)]) -> String {
    let stops: String = stops.iter().map(|(o, c, a)| format!("<stop offset=\"{o}\" stop-color=\"{c}\" stop-opacity=\"{a}\"/>")).collect();
    format!("<radialGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" cx=\"600\" cy=\"600\" r=\"{r}\">{stops}</radialGradient>")
}

fn linear(id: &str, [x1, y1, x2, y2]: [f32; 4], stops: &[(f32, &str, f32)]) -> String {
    let stops: String = stops.iter().map(|(o, c, a)| format!("<stop offset=\"{o}\" stop-color=\"{c}\" stop-opacity=\"{a}\"/>")).collect();
    format!("<linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{x1}\" y1=\"{y1}\" x2=\"{x2}\" y2=\"{y2}\">{stops}</linearGradient>")
}

const ALL: &str = "filterUnits=\"userSpaceOnUse\" x=\"0\" y=\"0\" width=\"1200\" height=\"1200\"";

/// Clouds of one colour over what is painted with it (`grain`: how fine; `cut`: how much of it stays empty).
fn clouds(id: &str, grain: f32, seed: u32, [r, g, b]: [f32; 3], strength: f32, cut: f32) -> String {
    format!("<filter id=\"{id}\" {ALL} color-interpolation-filters=\"sRGB\"><feTurbulence type=\"fractalNoise\" baseFrequency=\"{grain}\" numOctaves=\"4\" seed=\"{seed}\" result=\"n\"/><feColorMatrix in=\"n\" type=\"matrix\" values=\"0 0 0 0 {r} 0 0 0 0 {g} 0 0 0 0 {b} {strength} 0 0 0 {}\" result=\"c\"/><feComposite in=\"c\" in2=\"SourceGraphic\" operator=\"in\"/></filter>", -strength * cut)
}

/// A closed outline through `points`, its edge eaten away by up to `amount`.
fn rough(points: &[(f32, f32)], amount: f32, seed: u32) -> String {
    let mut state = seed.wrapping_mul(2_654_435_761) | 1;
    let mut jitter = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state % 1000) as f32 / 500.0 - 1.0
    };
    let mut d = String::new();
    for (i, (x0, y0)) in points.iter().enumerate() {
        let (x1, y1) = points[(i + 1) % points.len()];
        let n = ((x1 - x0).hypot(y1 - y0) / 13.0).ceil().max(1.0) as u32;
        for k in 0..n {
            let t = k as f32 / n as f32;
            let (x, y) = (x0 + (x1 - x0) * t + jitter() * amount, y0 + (y1 - y0) * t + jitter() * amount);
            d += &format!("{}{x:.1} {y:.1} ", if d.is_empty() { "M" } else { "L" });
        }
    }
    d + "Z "
}

/// The outline of a blade as points.
fn corners(from: f32, inner: f32, outer: f32) -> Vec<(f32, f32)> {
    (0..=12).map(|i| at(from + i as f32 * 5.0, outer)).chain((0..=6).map(|i| at(from + 60.0 - i as f32 * 10.0, inner))).collect()
}

fn rough_blades(first: f32, inner: f32, outer: f32, amount: f32) -> String {
    (0..3).map(|i| rough(&corners(first + i as f32 * 120.0, inner, outer), amount, 7 + i)).collect()
}

/// A band `w` wide along `line`, with rough edges: a piece of charred wood.
fn piece(line: &[(f32, f32)], w: f32, amount: f32, seed: u32) -> String {
    let side = |sign: f32| -> Vec<(f32, f32)> {
        (0..line.len()).map(|i| {
            let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            (line[i].0 - (b.1 - a.1) / len * w / 2.0 * sign, line[i].1 + (b.0 - a.0) / len * w / 2.0 * sign)
        }).collect()
    };
    let mut points = side(1.0);
    points.extend(side(-1.0).into_iter().rev());
    rough(&points, amount, seed)
}

fn blur(id: &str, by: f32) -> String {
    format!("<filter id=\"{id}\" {ALL}><feGaussianBlur stdDeviation=\"{by}\"/></filter>")
}

fn clip(id: &str, d: &str) -> String {
    format!("<clipPath id=\"{id}\"><path d=\"{d}\"/></clipPath>")
}

fn bird(x: f32, y: f32, s: f32, c: &str) -> String {
    format!("<path d=\"M{} {} q{} {} {} {} q{} {} {} {}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>", x - s, y - s * 0.5, s * 0.7, -s * 0.2, s, s * 0.6, s * 0.3, -s * 0.9, s, -s * 0.9, s * 0.32)
}

fn sign(name: &str, layers: Vec<(&str, String)>, scale: f32) -> IconDoc {
    let mut doc = IconDoc::new(name);
    doc.margin = 0.0;
    let plate = Background { shape: Shape::Squircle, fill: FillKind::Gradient, top: [0.16, 0.16, 0.17], bottom: [0.02, 0.02, 0.02], glass: Glass { enabled: true, specular: 0.7, shadow_amount: 0.4, ..Glass::default() } };
    doc.background = Variants::new(plate);
    for (i, (layer, body)) in layers.into_iter().enumerate() {
        let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\"><g transform=\"translate(256 256) scale({scale}) translate(-600 -600)\">{body}</g></svg>");
        // (the disc lies on the plate; what is painted on it has no glass of its own)
        let glass = if i == 0 { Glass { enabled: true, specular: 0.35, shadow_amount: 0.5, ..Glass::default() } } else { Glass { enabled: false, ..Glass::default() } };
        let props = Props { glass, ..Props::default() };
        let id = doc.next_id;
        doc.next_id += 1;
        let mut node = Node { id, name: layer.into(), kind: Kind::Layer(Layer { svg: svg.into(), props: Variants::new(props) }) };
        // the clear and tinted looks only recolour the picture: glass on every part would wash it out
        let plain = Props { glass: Glass { enabled: true, specular: 0.0, bevel: 0.0, blur: 0.0, refraction: 0.0, translucency: 0.0, shadow_amount: 0.0, ..Glass::default() }, ..props };
        for look in [Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark] {
            node.props_mut().pin(look, plain);
        }
        doc.nodes.push(node);
    }
    doc
}

/// The ventilation stack of the power station, a pipe in its cage with platforms, from `top` to `foot`.
fn stack(top: f32, foot: f32, pipe: &str, steel: &str) -> String {
    let steps = ((foot - top) / 46.0).round() as u32;
    let (mut braces, mut decks) = (String::new(), String::new());
    for i in 0..steps {
        let (y0, y1) = (top + i as f32 * 46.0, top + (i + 1) as f32 * 46.0);
        braces += &format!("M750 {y0} L800 {y1} M800 {y0} L750 {y1} ");
        decks += &format!("<rect x=\"738\" y=\"{}\" width=\"74\" height=\"10\" rx=\"4\" fill=\"{steel}\"/>", y0 - 5.0);
    }
    format!("<rect x=\"758\" y=\"{}\" width=\"34\" height=\"{}\" fill=\"{pipe}\"/><path d=\"{braces}\" stroke=\"{steel}\" stroke-width=\"5\"/><path d=\"M749 {top} V{foot} M801 {top} V{foot}\" stroke=\"{steel}\" stroke-width=\"8\"/>{decks}", top - 34.0, foot - top + 34.0)
}

/// Shadow of Chornobyl: the yellow sign, fire between the blades and the dead town in them.
fn shadow() -> IconDoc {
    let dark = blades(0.0, 118.0, 488.0);
    let disc = radial("g", 540.0, &[(0.0, "#F0702A", 1.0), (0.3, "#EE8A22", 1.0), (0.62, "#F6C41E", 1.0), (0.9, "#FFE51C", 1.0), (1.0, "#E8B60C", 1.0)]) + &clouds("n", 0.02, 2, [0.72, 0.42, 0.04], 2.6, 0.58) + &format!("<path d=\"{0}\" fill=\"url(#g)\"/><path d=\"{0}\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.8\"/>", rough(&(0..72).map(|i| at(i as f32 * 5.0, 532.0)).collect::<Vec<_>>(), 1.6, 3));
    // left: yellow smoke that turns to fire; right: fire; below: a glare on the ground
    let fire = clip("k", &blades(60.0, 100.0, 490.0))
        + &linear("a", [600.0, 640.0, 150.0, 250.0], &[(0.0, "#D8421A", 1.0), (0.45, "#E98A3C", 0.9), (0.75, "#FBD93A", 0.9), (1.0, "#FFE92A", 1.0)])
        + &linear("b", [640.0, 620.0, 1010.0, 250.0], &[(0.0, "#F28A34", 1.0), (0.35, "#C23A14", 1.0), (0.75, "#E0651A", 1.0), (1.0, "#8E5A3C", 1.0)])
        + &linear("c", [600.0, 690.0, 600.0, 1100.0], &[(0.0, "#F0A824", 1.0), (0.3, "#E9B93A", 1.0), (0.6, "#FFF9DC", 1.0), (0.82, "#FFFDEB", 1.0), (0.88, "#FFEA22", 1.0), (1.0, "#F7CF12", 1.0)])
        + &clouds("n", 0.008, 3, [0.62, 0.16, 0.04], 3.4, 0.52)
        + &clouds("m", 0.012, 11, [1.0, 0.86, 0.45], 3.2, 0.55)
        + &format!("<g clip-path=\"url(#k)\"><path d=\"{}\" fill=\"url(#a)\"/><path d=\"{}\" fill=\"url(#b)\"/><path d=\"{}\" fill=\"url(#c)\"/><path d=\"{}{}\" fill=\"#fff\" filter=\"url(#n)\"/><path d=\"{}{}\" fill=\"#fff\" filter=\"url(#m)\"/></g>", blade(180.0, 90.0, 495.0), blade(300.0, 90.0, 495.0), blade(60.0, 90.0, 495.0), blade(180.0, 90.0, 430.0), blade(300.0, 90.0, 495.0), blade(180.0, 90.0, 495.0), blade(300.0, 90.0, 495.0))
        // the stack of the power station against the fire, a stalker and his friend on the ground
        + &stack(424.0, 608.0, "#5A1C08", "#FFD52E") + "<rect x=\"750\" y=\"382\" width=\"50\" height=\"14\" rx=\"5\" fill=\"#FFE76A\"/>"
        + "<path d=\"M748 1078 L754 1000 Q746 960 764 938 Q782 958 776 1002 L782 1078 Z M784 1066 L790 1012 Q800 992 808 1014 L812 1056 Z\" fill=\"#8E1E0A\"/><path d=\"M420 950 a18 18 0 1 1 2 0 L428 1000\" fill=\"#5A1E10\" stroke=\"#5A1E10\" stroke-width=\"8\"/>"
        + &bird(360.0, 344.0, 24.0, "#4A1A08") + &bird(824.0, 374.0, 18.0, "#3A1206");
    let night = blur("h", 10.0)
        + &linear("d", [600.0, 110.0, 600.0, 500.0], &[(0.0, "#1C4A70", 1.0), (0.3, "#235A80", 1.0), (0.55, "#0E1A2A", 1.0), (1.0, "#090B12", 1.0)])
        + &radial("e", 490.0, &[(0.0, "#0A0D15", 1.0), (0.6, "#0C1420", 1.0), (1.0, "#0A0E18", 1.0)])
        + &clouds("n", 0.012, 7, [0.35, 0.68, 0.9], 2.4, 0.56)
        + &format!("<path d=\"{dark}\" fill=\"none\" stroke=\"#FFF2A0\" stroke-width=\"30\" stroke-linejoin=\"round\" filter=\"url(#h)\"/><path d=\"{dark}\" fill=\"#0A0D15\" stroke=\"#FFE760\" stroke-width=\"11\" stroke-linejoin=\"round\"/><path d=\"{0}\" fill=\"url(#d)\"/><path d=\"{1}{2}\" fill=\"url(#e)\"/><path d=\"{0}\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.7\"/>", blade(240.0, 118.0, 488.0), blade(0.0, 118.0, 488.0), blade(120.0, 118.0, 488.0));
    let windows: String = (0..5).flat_map(|j| (0..5).map(move |i| (i, j))).map(|(i, j)| format!("<rect x=\"{}\" y=\"{}\" width=\"14\" height=\"15\" fill=\"#0C1B2B\"/>", 286 + i * 29, 652 + j * 28 + i * 3)).collect();
    let town = linear("w", [0.0, 620.0, 0.0, 900.0], &[(0.0, "#5FB4E2", 1.0), (0.5, "#33799F", 1.0), (1.0, "#0C1B2B", 1.0)])
        + "<path d=\"M268 650 L300 626 H380 V640 L424 652 V730 L438 738 V800 L280 764 Z M166 612 H196 V660 L180 668 Z\" fill=\"url(#w)\"/>" + &windows
        + "<path d=\"M272 764 L380 772 L456 822 L330 812 Z\" fill=\"#4F8FB3\"/>"
        // the station: the stack goes down behind the third block; the fourth in its sarcophagus, buttresses along the wall, steps at the end
        + &stack(622.0, 720.0, "#1F506F", "#7CC6EC")
        + "<path d=\"M706 732 L834 692 V856 H770 Z\" fill=\"url(#w)\"/><path d=\"M706 732 L834 692\" stroke=\"#A8DDF6\" stroke-width=\"8\"/><path d=\"M730 742 V780 M750 736 V800 M770 730 V820 M790 724 V830 M810 718 V836\" stroke=\"#0B1826\" stroke-width=\"9\"/>"
        + "<path d=\"M826 712 L858 664 L918 640 H966 L1000 668 H1052 V728 H1022 V782 H992 V836 H962 V890 H826 Z\" fill=\"url(#w)\"/><path d=\"M858 664 L918 640 H966 L1000 668 L892 690 Z\" fill=\"#8FD0EE\"/><path d=\"M826 712 L892 690 L1052 670\" fill=\"none\" stroke=\"#B9E6FA\" stroke-width=\"8\"/>"
        + "<path d=\"M846 726 L838 892 H856 L858 722 Z M880 716 L874 892 H892 L892 712 Z M914 708 L910 892 H928 L926 706 Z M948 704 L946 892 H962 L960 702 Z\" fill=\"#9AD6F2\" fill-opacity=\"0.85\"/><path d=\"M864 724 L862 892 M898 716 L898 892 M932 710 L934 892\" stroke=\"#0B1826\" stroke-width=\"11\"/><path d=\"M1000 700 H1048 M984 754 H1018 M968 808 H990\" stroke=\"#0B1826\" stroke-width=\"7\"/>"
        + "<path d=\"M322 856 l16 14 M340 884 l18 14 M352 910 l16 12 M776 856 l8 30 M812 870 l10 24\" stroke=\"#9AD0EC\" stroke-width=\"13\" stroke-linecap=\"round\"/>"
        + &bird(654.0, 164.0, 30.0, "#07111D") + &bird(432.0, 214.0, 20.0, "#07111D") + &bird(590.0, 276.0, 20.0, "#6FBDE6") + &bird(668.0, 326.0, 24.0, "#6FBDE6")
        // (mist over the town: it is seen at night)
        + &clip("k", &(blade(0.0, 118.0, 480.0) + &blade(120.0, 118.0, 480.0))) + &clouds("n", 0.018, 21, [0.03, 0.06, 0.1], 4.0, 0.53)
        + "<g clip-path=\"url(#k)\"><rect x=\"100\" y=\"600\" width=\"1000\" height=\"440\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.75\"/></g>"
        + "<circle cx=\"600\" cy=\"600\" r=\"98\" fill=\"#0A0D15\" stroke=\"#FFDF45\" stroke-width=\"38\"/><circle cx=\"600\" cy=\"600\" r=\"80\" fill=\"none\" stroke=\"#FFF6B8\" stroke-width=\"5\"/><path d=\"M604 640 Q650 630 640 580\" fill=\"none\" stroke=\"#1F4560\" stroke-width=\"16\" stroke-linecap=\"round\"/>";
    sign("steam_icon_2427410", vec![("sign", disc), ("fire", fire), ("night", night), ("town", town)], 0.434)
}

/// Clear Sky: blades of bleached white with the marsh in them, a storm between them.
fn sky() -> IconDoc {
    let d = blades(0.0, 158.0, 500.0);
    let disc = linear("g", [250.0, 150.0, 950.0, 1050.0], &[(0.0, "#1B2150", 1.0), (0.5, "#131638", 1.0), (1.0, "#0C0D24", 1.0)]) + "<circle cx=\"600\" cy=\"600\" r=\"548\" fill=\"url(#g)\"/>";
    let storm = clip("k", &blades(60.0, 60.0, 530.0)) + &blur("b", 26.0)
        + &linear("a", [600.0, 600.0, 1010.0, 280.0], &[(0.0, "#16244A", 1.0), (0.4, "#41688C", 1.0), (0.75, "#7FA6BC", 1.0), (1.0, "#C4DCE2", 1.0)])
        + &linear("c", [0.0, 300.0, 0.0, 600.0], &[(0.0, "#1C1F55", 1.0), (0.6, "#23356B", 1.0), (0.86, "#6F93BE", 1.0), (0.93, "#B8D2E6", 1.0), (1.0, "#1A2450", 1.0)])
        + &clouds("n", 0.009, 14, [0.78, 0.88, 0.97], 3.0, 0.54) + &clouds("m", 0.013, 23, [0.02, 0.02, 0.1], 3.2, 0.5)
        + &format!("<g clip-path=\"url(#k)\"><path d=\"{0}\" fill=\"url(#a)\"/><path d=\"{1}\" fill=\"url(#c)\"/><ellipse cx=\"890\" cy=\"420\" rx=\"120\" ry=\"46\" transform=\"rotate(-34 890 420)\" fill=\"#EAF6FA\" fill-opacity=\"0.75\" filter=\"url(#b)\"/><path d=\"{0}\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.8\"/><path d=\"{1}{2}\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.35\"/><path d=\"{0}{1}{2}\" fill=\"#fff\" filter=\"url(#m)\" opacity=\"0.5\"/>", blade(300.0, 60.0, 535.0), blade(180.0, 60.0, 535.0), blade(60.0, 60.0, 535.0))
        // lightning over the marsh, its light on the horizon
        + "<path d=\"M322 330 L366 408 L346 416 L398 500 L384 506 L416 560\" fill=\"none\" stroke=\"#A9C6FF\" stroke-width=\"16\" stroke-opacity=\"0.6\" filter=\"url(#b)\"/><path d=\"M322 330 L366 408 L346 416 L398 500 L384 506 L416 560 M366 408 L402 430\" fill=\"none\" stroke=\"#F2F7FF\" stroke-width=\"10\" stroke-linejoin=\"round\"/></g>";
    let edge = rough_blades(0.0, 158.0, 500.0, 3.0);
    let white = clip("k", &d) + &blur("b", 12.0) + &blur("s", 3.0)
        + &radial("g", 500.0, &[(0.3, "#FFFFFF", 1.0), (0.6, "#F4F3EA", 1.0), (1.0, "#E6E4D6", 1.0)])
        + &clouds("n", 0.014, 5, [0.62, 0.6, 0.5], 2.8, 0.56)
        + &format!("<path d=\"{edge}\" fill=\"#05060F\" stroke=\"#05060F\" stroke-width=\"34\" stroke-linejoin=\"round\" filter=\"url(#b)\"/><path d=\"{edge}\" fill=\"url(#g)\"/><g clip-path=\"url(#k)\"><path d=\"{d}\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.65\"/>")
        // the marsh: reeds, a leaning hut on the left, a pylon and dead trees on the right, birds above
        + "<g fill=\"#6B5C48\" stroke=\"#6B5C48\" stroke-linecap=\"round\" filter=\"url(#s)\"><path d=\"M286 748 L300 690 L372 668 L420 712 L414 790 L292 800 Z\" fill-opacity=\"0.85\" stroke=\"none\"/><path d=\"M276 700 L372 652 L434 716\" fill=\"none\" stroke-width=\"14\"/><path d=\"M322 730 h30 v34 h-30 Z M376 722 h22 v68 h-22 Z\" fill=\"#E9E5D6\" stroke=\"none\"/><path d=\"M200 800 Q320 776 470 806\" fill=\"none\" stroke-width=\"9\" stroke-opacity=\"0.7\"/><path d=\"M232 796 l-8 -58 M250 794 l4 -72 M452 800 l8 -60 M438 800 l-2 -44\" fill=\"none\" stroke-width=\"7\"/></g>"
        + "<g fill=\"none\" stroke=\"#5F4F3C\" stroke-linecap=\"round\" filter=\"url(#s)\"><path d=\"M826 800 L856 640 L886 800 M838 738 H874 M844 700 H868 M826 662 H886 M834 798 L874 738 M878 798 L838 738\" stroke-width=\"9\"/><path d=\"M968 808 L964 744 L972 690\" stroke-width=\"11\"/><path d=\"M964 746 L996 704 L1024 692 M984 720 L990 682 M965 738 L934 706 L908 700 M944 716 L940 680 M971 696 L954 660 M971 694 L992 652 M983 670 L1004 664 M962 676 L944 668\" stroke-width=\"6\"/><path d=\"M744 810 Q880 784 1040 812\" stroke-width=\"9\" stroke-opacity=\"0.7\"/><path d=\"M764 804 l-6 -52 M782 802 l6 -66 M1010 804 l8 -52\" stroke-width=\"7\"/></g></g>"
        + &bird(540.0, 200.0, 26.0, "#5B5142") + &bird(640.0, 166.0, 20.0, "#5B5142") + &bird(676.0, 250.0, 24.0, "#6B604F") + &bird(590.0, 290.0, 16.0, "#7A6F5C");
    let light = blur("b", 10.0) + &linear("g", [250.0, 200.0, 900.0, 1050.0], &[(0.0, "#FFFFFF", 1.0), (0.55, "#DCE6EE", 1.0), (0.8, "#AEBBD0", 0.8), (1.0, "#5A6390", 0.55)])
        + &format!("<path d=\"{}\" fill=\"none\" stroke=\"url(#g)\" stroke-width=\"24\"/><circle cx=\"600\" cy=\"600\" r=\"536\" fill=\"none\" stroke=\"url(#g)\" stroke-width=\"14\"/>", rough(&(0..72).map(|i| at(i as f32 * 5.0, 536.0)).collect::<Vec<_>>(), 2.5, 12))
        + "<circle cx=\"600\" cy=\"600\" r=\"136\" fill=\"#07081A\"/><circle cx=\"600\" cy=\"600\" r=\"96\" fill=\"#C9DCFF\" fill-opacity=\"0.8\" filter=\"url(#b)\"/><circle cx=\"600\" cy=\"600\" r=\"86\" fill=\"#FBFBF6\"/><circle cx=\"600\" cy=\"600\" r=\"30\" fill=\"none\" stroke=\"#C9CCD2\" stroke-width=\"9\"/>";
    sign("steam_icon_2427420", vec![("sign", disc), ("storm", storm), ("blades", white), ("light", light)], 0.428)
}

/// Call of Prypiat: a disc of worn steel, the gratings of the sign glowing round the middle.
fn call() -> IconDoc {
    let d = blades(60.0, 150.0, 494.0);
    let notches: String = (0..15).map(|i| { let (a, b) = (at(175.0 + i as f32 * 11.0, 522.0), at(175.0 + i as f32 * 11.0, 590.0)); format!("M{:.0} {:.0} L{:.0} {:.0} ", a.0, a.1, b.0, b.1) }).collect();
    let disc = linear("g", [180.0, 180.0, 1000.0, 1050.0], &[(0.0, "#A7A0AC", 1.0), (0.3, "#5E5962", 1.0), (0.6, "#1D1B1E", 1.0), (1.0, "#0A0A0B", 1.0)]) + "<circle cx=\"600\" cy=\"600\" r=\"592\" fill=\"url(#g)\"/>" + &format!("<path d=\"{notches}\" stroke=\"#1A181B\" stroke-opacity=\"0.6\" stroke-width=\"7\"/>");
    let face = blur("b", 12.0)
        + &linear("f", [200.0, 150.0, 900.0, 1100.0], &[(0.0, "#504A4A", 1.0), (0.5, "#383332", 1.0), (1.0, "#1C1A1A", 1.0)])
        + &clouds("n", 0.02, 4, [0.72, 0.66, 0.63], 2.6, 0.54)
        + &clouds("m", 0.012, 9, [0.0, 0.0, 0.0], 3.0, 0.5)
        + "<circle cx=\"600\" cy=\"600\" r=\"534\" fill=\"#000\" fill-opacity=\"0.8\" filter=\"url(#b)\"/><circle cx=\"600\" cy=\"600\" r=\"520\" fill=\"url(#f)\"/><circle cx=\"600\" cy=\"600\" r=\"520\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.6\"/><circle cx=\"600\" cy=\"600\" r=\"520\" fill=\"#fff\" filter=\"url(#m)\" opacity=\"0.7\"/>";
    let grid: String = (0..26).map(|i| { let v = 90 + i * 40; format!("M{v} 80 V1120 M80 {v} H1120 ") }).collect();
    let grating = clip("k", &d) + &blur("b", 10.0)
        + &radial("g", 500.0, &[(0.0, "#FF7A3A", 1.0), (0.34, "#F2683A", 1.0), (0.52, "#A8503F", 1.0), (0.7, "#75605C", 1.0), (1.0, "#8C7F78", 1.0)])
        + &radial("h", 500.0, &[(0.0, "#FFD9A0", 1.0), (0.4, "#FFBE84", 1.0), (0.7, "#EBD79A", 1.0), (1.0, "#F3E9AC", 1.0)])
        + &clouds("n", 0.03, 6, [0.93, 0.86, 0.74], 2.8, 0.56)
        + &format!("<path d=\"{d}\" fill=\"#000\" stroke=\"#000\" stroke-width=\"34\" transform=\"translate(6 14)\" filter=\"url(#b)\"/><path d=\"{d}\" fill=\"url(#g)\"/><g clip-path=\"url(#k)\"><path d=\"{grid}\" stroke=\"#2E2022\" stroke-opacity=\"0.55\" stroke-width=\"15\"/><path d=\"{grid}\" stroke=\"#E8CDB8\" stroke-opacity=\"0.35\" stroke-width=\"5\" transform=\"translate(-9 -9)\"/><path d=\"{d}\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.55\"/></g><path d=\"{d}\" fill=\"none\" stroke=\"url(#h)\" stroke-width=\"20\" stroke-linejoin=\"round\"/><path d=\"{edge}\" fill=\"none\" stroke=\"url(#h)\" stroke-width=\"14\" stroke-linejoin=\"round\"/>", edge = rough_blades(60.0, 154.0, 488.0, 6.0));
    let middle = radial("g", 96.0, &[(0.0, "#FFFBD6", 1.0), (0.4, "#FFE79A", 1.0), (1.0, "#EBC25E", 1.0)]) + &blur("b", 14.0) + &blur("s", 7.0)
        + "<circle cx=\"600\" cy=\"600\" r=\"126\" fill=\"#1D1716\" stroke=\"#3A302E\" stroke-width=\"8\"/><circle cx=\"600\" cy=\"600\" r=\"104\" fill=\"#FF8A3C\" fill-opacity=\"0.7\" filter=\"url(#b)\"/><circle cx=\"600\" cy=\"600\" r=\"92\" fill=\"url(#g)\"/>"
        + &format!("<g filter=\"url(#s)\">{}</g>", (0..5).map(|i| { let p = (at(i as f32 * 72.0 - 60.0, 52.0), i); format!("<circle cx=\"{:.0}\" cy=\"{:.0}\" r=\"{}\" fill=\"#EE6A2E\"/>", p.0.0, p.0.1, 20 + p.1 % 2 * 5) }).collect::<String>());
    sign("steam_icon_2427430", vec![("disc", disc), ("face", face), ("gratings", grating), ("middle", middle)], 0.398)
}

/// Heart of Chornobyl: the sun behind the sign, the Ferris wheel round it, the burnt "2" before it.
fn heart() -> IconDoc {
    let d = rough_blades(0.0, 175.0, 564.0, 8.0);
    let disc = radial("g", 576.0, &[(0.0, "#FFFF3A", 1.0), (0.3, "#FFF01C", 1.0), (0.48, "#F9B914", 1.0), (0.72, "#E57F10", 1.0), (0.93, "#B65A10", 1.0), (1.0, "#6E3A10", 1.0)]) + "<circle cx=\"600\" cy=\"600\" r=\"574\" fill=\"url(#g)\"/>";
    let cabin = |a: f32, r: f32, s: f32, o: f32| { let (x, y) = at(a, r); format!("<g transform=\"translate({x:.0} {y:.0}) scale({s})\" fill=\"#A62A08\" stroke=\"#A62A08\" opacity=\"{o}\"><path d=\"M-40 -22 Q-34 -52 0 -52 Q34 -52 40 -22 Z M-38 8 H38 Q36 48 0 48 Q-36 48 -38 8 Z\" stroke=\"none\"/><path d=\"M-32 -22 V10 M0 -22 V10 M32 -22 V10\" stroke-width=\"7\"/></g>") };
    let spokes: String = [200.0, 214.0, 228.0, 312.0, 326.0, 340.0, 68.0, 90.0, 112.0].iter().map(|a| { let (p, q, w) = (at(*a, 400.0), at(a - 4.0, 250.0), at(a + 6.0, 262.0)); format!("M{:.0} {:.0} L{:.0} {:.0} M{:.0} {:.0} L{:.0} {:.0} ", p.0, p.1, q.0, q.1, p.0, p.1, w.0, w.1) }).collect();
    let arc = |r: f32, a: f32, b: f32| { let (p, q) = (at(a, r), at(b, r)); format!("M{:.0} {:.0} A{r} {r} 0 0 1 {:.0} {:.0} ", p.0, p.1, q.0, q.1) };
    let dots: String = (0..46).map(|i| { let a = [185.0, 305.0, 65.0][i % 3] + (i * 37 % 50) as f32; let (x, y) = at(a, 280.0 + (i * 71 % 250) as f32); format!("<ellipse cx=\"{x:.0}\" cy=\"{y:.0}\" rx=\"{}\" ry=\"5\" transform=\"rotate({} {x:.0} {y:.0})\"/>", 6 + i % 4 * 2, i * 40) }).collect();
    let wheel = format!("<g fill=\"none\" stroke=\"#B23A08\" stroke-width=\"8\" stroke-opacity=\"0.7\"><path d=\"{spokes}{}{}{}{}\"/></g>", arc(392.0, 196.0, 234.0), arc(392.0, 306.0, 344.0), arc(340.0, 64.0, 116.0), arc(372.0, 64.0, 116.0))
        + &[(197.0, 0.75), (213.0, 0.95), (231.0, 0.85), (309.0, 0.7), (327.0, 1.0), (343.0, 0.55)].iter().map(|(a, o)| cabin(*a, 412.0, 1.0, *o)).collect::<String>()
        + &cabin(108.0, 408.0, 1.0, 0.5) + &cabin(69.0, 412.0, 1.0, 0.6) + &format!("<g fill=\"#8E2406\" fill-opacity=\"0.8\">{dots}</g>");
    let lattice: String = (0..13).map(|i| format!("M{0} 560 V1100 ", 70 + i * 36)).chain((0..13).map(|i| format!("M{0} 560 V1100 ", 700 + i * 36))).chain((0..12).map(|i| format!("M60 {0} H500 M700 {0} H1150 ", 632 + i * 34))).collect();
    let earth = clip("k", &d) + &blur("b", 16.0)
        + &radial("g", 566.0, &[(0.28, "#F9C81A", 0.0), (0.4, "#EE7A12", 0.9), (0.55, "#8E2C08", 1.0), (0.78, "#3A1A08", 1.0), (1.0, "#1E1308", 1.0)])
        + &radial("l", 566.0, &[(0.3, "#FFE23A", 1.0), (0.6, "#F0761A", 0.95), (0.85, "#A8420E", 0.45), (1.0, "#6A2A0C", 0.0)])
        + &clouds("n", 0.02, 8, [0.95, 0.42, 0.08], 2.6, 0.58)
        + &format!("<path d=\"{d}\" fill=\"none\" stroke=\"#C22E06\" stroke-width=\"26\" filter=\"url(#b)\" opacity=\"0.8\"/><path d=\"{d}\" fill=\"url(#g)\"/><g clip-path=\"url(#k)\"><path d=\"{lattice}\" stroke=\"url(#l)\" stroke-width=\"9\"/><path d=\"{d}\" fill=\"#fff\" filter=\"url(#n)\" opacity=\"0.6\"/>")
        // the arch and the mast of the power station
        + "<path d=\"M420 236 L584 80 H616 V266 H470 Z\" fill=\"#7A3A10\" fill-opacity=\"0.75\"/><path d=\"M420 236 L586 82 M520 262 V146 M542 262 V124 M564 262 V104 M586 264 V84 M614 264 V84 M614 190 L668 226 L770 186 L800 230 M640 270 L668 226 L700 270\" fill=\"none\" stroke=\"#E08A34\" stroke-width=\"9\"/><path d=\"M440 274 H790 L770 300 H456 Z\" fill=\"#B4561A\"/></g>"
        + "<path d=\"M80 596 V560 M130 600 V556 M226 600 V566 M318 600 V562 M400 604 V570 M80 578 H420 M800 604 V568 M880 600 V560 M972 600 V566 M1008 600 V556 M1078 600 V562 M790 580 H1116\" stroke=\"#C23A08\" stroke-width=\"8\" stroke-opacity=\"0.85\"/>";
    let pieces: [&[(f32, f32)]; 7] = [
        &[(545.0, 634.0), (545.0, 590.0)],
        &[(545.0, 578.0), (546.0, 540.0), (566.0, 512.0), (600.0, 504.0), (634.0, 512.0), (651.0, 540.0), (652.0, 580.0)],
        &[(652.0, 590.0), (650.0, 642.0)],
        &[(646.0, 680.0), (608.0, 838.0)],
        &[(603.0, 850.0), (588.0, 906.0)],
        &[(581.0, 924.0), (556.0, 1024.0)],
        &[(518.0, 1058.0), (684.0, 1058.0)],
    ];
    let band = |w: f32, amount: f32| -> String { pieces.iter().enumerate().map(|(i, l)| piece(l, w, amount, 30 + i as u32)).collect() };
    let two = blur("b", 14.0)
        + &format!("<ellipse cx=\"606\" cy=\"610\" rx=\"104\" ry=\"96\" fill=\"#E8700E\" fill-opacity=\"0.75\" filter=\"url(#b)\"/><path d=\"{0}\" fill=\"#FFE81E\" stroke=\"#FFE81E\" stroke-width=\"22\" filter=\"url(#b)\"/><path d=\"{1}\" fill=\"#2C0E06\" stroke=\"#FFEE30\" stroke-width=\"13\" stroke-linejoin=\"round\"/><path d=\"{1}\" fill=\"#2C0E06\"/>", band(60.0, 0.0), band(60.0, 3.0));
    sign("steam_icon_1643320", vec![("sun", disc), ("wheel", wheel), ("earth", earth), ("two", two)], 0.408)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let docs = [shadow(), sky(), call(), heart()];
    if args.get(2).is_some_and(|a| a == "save") {
        for d in &docs {
            println!("{}: saved {}", d.name, icondoc::save_generated(d).unwrap());
            // the first editions of the games have numbers of their own
            if let Some((_, old)) = [("steam_icon_2427410", "steam_icon_4500"), ("steam_icon_2427420", "steam_icon_20510"), ("steam_icon_2427430", "steam_icon_41700")].iter().find(|(new, _)| *new == d.name) {
                icondoc::save_generated(&IconDoc { name: old.to_string(), ..d.clone() }).unwrap();
            }
        }
    }
    let mut r = Renderer::new();
    r.tune = load_tune();
    let mut out = image::RgbaImage::from_pixel(docs.len() as u32 * 540 + 20, 800, image::Rgba([70, 80, 100, 255]));
    for (i, d) in docs.iter().enumerate() {
        let x = 20 + i as i64 * 540;
        image::imageops::overlay(&mut out, &r.render(d, Appearance::Default, 520), x, 20);
        for (j, look) in [Appearance::Dark, Appearance::ClearLight, Appearance::ClearDark, Appearance::TintedLight, Appearance::TintedDark].into_iter().enumerate() {
            image::imageops::overlay(&mut out, &r.render(d, look, 96), x + j as i64 * 104, 570);
        }
        let mut sx = x;
        for n in [64u32, 48, 32, 24, 16] {
            image::imageops::overlay(&mut out, &r.render(d, Appearance::Default, n), sx, 700);
            sx += n as i64 + 16;
        }
    }
    out.save(&args[1]).unwrap();
}
