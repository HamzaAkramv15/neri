// The «sage» mouse cursor: a soft, smooth pointer in the Orbit design (rounded shapes, a thin dark rim, a gentle shadow, the palette's
// accent). Every shape is a distance field in a 32×32 box, drawn at each size with anti-aliasing, so it stays crisp at 24, 32, 48 and 64 px.
// The generator is pure (no files); recolor_art.rs writes the Xcursor files from these frames.

/// the colours a sage cursor is drawn with (0xAARRGGBB)
#[derive(Clone, Copy)]
pub struct Ink {
    /// the body: the text colour of the palette
    pub body: u32,
    /// the rim around the body: dark in a dark theme, light in a light one
    pub rim: u32,
    /// the accent parts (rings, dots, badges)
    pub accent: u32,
    /// the mark on an accent part
    pub on_accent: u32,
    /// the soft shadow under everything
    pub shadow: u32,
    /// a red for the «not allowed» sign
    pub stop: u32,
}

/// one cursor: its name and the hot spot in 32-box units
pub struct Shape {
    pub name: &'static str,
    pub hot: (f32, f32),
}

pub const SHAPES: [Shape; 13] = [
    Shape { name: "default", hot: (3.0, 2.2) },
    Shape { name: "pointer", hot: (16.0, 16.0) },
    Shape { name: "text", hot: (16.0, 16.0) },
    Shape { name: "crosshair", hot: (16.0, 16.0) },
    Shape { name: "not-allowed", hot: (16.0, 16.0) },
    Shape { name: "grab", hot: (16.0, 16.0) },
    Shape { name: "grabbing", hot: (16.0, 16.0) },
    Shape { name: "move", hot: (16.0, 16.0) },
    Shape { name: "ns-resize", hot: (16.0, 16.0) },
    Shape { name: "ew-resize", hot: (16.0, 16.0) },
    Shape { name: "nwse-resize", hot: (16.0, 16.0) },
    Shape { name: "nesw-resize", hot: (16.0, 16.0) },
    Shape { name: "help", hot: (3.0, 2.2) },
];
/// «wait» is drawn apart: a ring with a running arc
pub const WAIT_FRAMES: usize = 12;

type P = (f32, f32);

fn len(p: P) -> f32 {
    (p.0 * p.0 + p.1 * p.1).sqrt()
}

fn capsule(p: P, a: P, b: P, r: f32) -> f32 {
    let (pa, ba) = ((p.0 - a.0, p.1 - a.1), (b.0 - a.0, b.1 - a.1));
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1)).clamp(0.0, 1.0);
    len((pa.0 - ba.0 * h, pa.1 - ba.1 * h)) - r
}

fn circle(p: P, c: P, r: f32) -> f32 {
    len((p.0 - c.0, p.1 - c.1)) - r
}

fn ring(p: P, c: P, r: f32, w: f32) -> f32 {
    (len((p.0 - c.0, p.1 - c.1)) - r).abs() - w / 2.0
}

fn rbox(p: P, c: P, half: P, r: f32) -> f32 {
    let q = ((p.0 - c.0).abs() - half.0 + r, (p.1 - c.1).abs() - half.1 + r);
    len((q.0.max(0.0), q.1.max(0.0))) + q.0.max(q.1).min(0.0) - r
}

/// a polygon (any simple one), grown by `round` so its corners are round
fn poly(p: P, v: &[P], round: f32) -> f32 {
    let mut d = (p.0 - v[0].0) * (p.0 - v[0].0) + (p.1 - v[0].1) * (p.1 - v[0].1);
    let mut s = 1.0f32;
    let n = v.len();
    let mut j = n - 1;
    for i in 0..n {
        let e = (v[j].0 - v[i].0, v[j].1 - v[i].1);
        let w = (p.0 - v[i].0, p.1 - v[i].1);
        let t = ((w.0 * e.0 + w.1 * e.1) / (e.0 * e.0 + e.1 * e.1)).clamp(0.0, 1.0);
        let b = (w.0 - e.0 * t, w.1 - e.1 * t);
        d = d.min(b.0 * b.0 + b.1 * b.1);
        let c = [p.1 >= v[i].1, p.1 < v[j].1, e.0 * w.1 > e.1 * w.0];
        if c.iter().all(|x| *x) || c.iter().all(|x| !*x) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt() - round
}

fn rot(p: P, c: P, deg: f32) -> P {
    let (s, co) = deg.to_radians().sin_cos();
    let (x, y) = (p.0 - c.0, p.1 - c.1);
    (c.0 + x * co - y * s, c.1 + x * s + y * co)
}

fn union(a: f32, b: f32) -> f32 {
    a.min(b)
}

/// the arrow: a soft pointer whose tip is the hot spot
fn arrow(p: P) -> f32 {
    poly(p, &[(4.6, 3.8), (4.6, 23.0), (9.6, 18.4), (13.2, 26.0), (16.8, 24.4), (13.4, 17.0), (20.4, 17.0)], 1.1)
}

/// a double-headed arrow standing upright (the resize cursors rotate it)
fn double_arrow(p: P) -> f32 {
    let head_t = poly(p, &[(16.0, 5.6), (21.0, 11.4), (11.0, 11.4)], 0.9);
    let head_b = poly(p, &[(16.0, 26.4), (21.0, 20.6), (11.0, 20.6)], 0.9);
    union(union(head_t, head_b), capsule(p, (16.0, 11.0), (16.0, 21.0), 1.7))
}

fn single_arrow(p: P, deg: f32) -> f32 {
    // a small round head only: neighbours stay apart by more than the width of the rim, so the four never fuse into a block
    let q = rot(p, (16.0, 16.0), -deg);
    poly(q, &[(16.0, 5.2), (19.4, 9.6), (12.6, 9.6)], 0.8)
}

fn question(p: P, c: P) -> f32 {
    // the hook of «?»: a ring open at the lower left, a stem, a dot
    let hook = ring(p, (c.0, c.1 - 1.4), 2.5, 1.5).max(-(rbox(p, (c.0 - 1.9, c.1 + 0.9), (2.0, 2.0), 0.2)));
    let stem = capsule(p, (c.0 + 0.1, c.1 + 1.0), (c.0 + 0.1, c.1 + 2.0), 0.75);
    union(union(hook, stem), circle(p, (c.0 + 0.1, c.1 + 4.0), 0.95))
}

struct Layer {
    /// the signed distance of the whole silhouette (rim included is added by the caller)
    body: f32,
    /// the accent parts inside the body
    accent: f32,
    /// the marks on the accent
    mark: f32,
    /// the red parts (not-allowed)
    stop: f32,
}

const FAR: f32 = 1000.0;

fn layer(name: &str, frame: usize, p: P) -> Layer {
    let mut l = Layer { body: FAR, accent: FAR, mark: FAR, stop: FAR };
    let c = (16.0, 16.0);
    match name {
        "default" => l.body = arrow(p),
        "help" => {
            let badge = circle(p, (23.0, 23.0), 6.6);
            l.body = union(arrow(p), badge);
            l.accent = badge;
            l.mark = question(p, (23.0, 23.0));
        }
        "pointer" => {
            // the Orbit pointer: a ring with a bright centre, the thing under it is the thing you press
            let r = ring(p, c, 8.2, 3.2);
            let dot = circle(p, c, 3.0);
            l.body = union(r, dot);
            l.accent = r;
        }
        "text" => {
            let stem = capsule(p, (16.0, 6.5), (16.0, 25.5), 1.5);
            let top = capsule(p, (12.0, 6.5), (20.0, 6.5), 1.5);
            let bot = capsule(p, (12.0, 25.5), (20.0, 25.5), 1.5);
            l.body = union(union(stem, top), bot);
        }
        "crosshair" => {
            let mut d = FAR;
            for (a, b) in [((16.0, 6.5), (16.0, 12.0)), ((16.0, 20.0), (16.0, 25.5)), ((6.5, 16.0), (12.0, 16.0)), ((20.0, 16.0), (25.5, 16.0))] {
                d = union(d, capsule(p, a, b, 1.3));
            }
            let dot = circle(p, c, 2.2);
            l.body = union(d, dot);
            l.accent = dot;
        }
        "not-allowed" => {
            let r = ring(p, c, 9.4, 3.4);
            let slash = capsule(p, (9.4, 9.4), (22.6, 22.6), 1.7);
            l.body = union(r, slash);
            l.stop = l.body;
        }
        "grab" | "grabbing" => {
            let closed = name == "grabbing";
            let palm = rbox(p, (16.0, if closed { 19.0 } else { 20.0 }), (7.4, if closed { 5.6 } else { 6.2 }), 3.6);
            let mut d = palm;
            let (top, bot) = if closed { (13.4, 15.6) } else { (8.0, 15.0) };
            for (i, x) in [11.6f32, 14.5, 17.5, 20.4].iter().enumerate() {
                let t = if closed { top } else { top + [1.8, 0.0, 0.0, 1.8][i] };
                d = union(d, capsule(p, (*x, t + 1.6), (*x, bot), 1.55));
            }
            if !closed {
                d = union(d, capsule(p, (8.6, 18.0), (11.0, 21.0), 1.6));
            }
            l.body = d;
            l.accent = circle(p, (16.0, if closed { 19.4 } else { 21.0 }), 1.7);
        }
        "move" => {
            let up = single_arrow(p, 0.0);
            let mut d = union(up, single_arrow(p, 90.0));
            d = union(d, union(single_arrow(p, 180.0), single_arrow(p, 270.0)));
            let dot = circle(p, c, 2.3);
            l.body = union(d, dot);
            l.accent = dot;
        }
        "ns-resize" => l.body = double_arrow(p),
        "ew-resize" => l.body = double_arrow(rot(p, c, -90.0)),
        "nwse-resize" => l.body = double_arrow(rot(p, c, 45.0)),
        "nesw-resize" => l.body = double_arrow(rot(p, c, -45.0)),
        "wait" => {
            let track = ring(p, c, 9.0, 3.0);
            // the running arc: a 110° piece of the ring that moves a twelfth of a turn per frame
            let a0 = (frame as f32) * 30.0;
            let (x, y) = (p.0 - c.0, p.1 - c.1);
            let ang = (y.atan2(x).to_degrees() - a0).rem_euclid(360.0);
            let arc_edge = |t: f32| -> P { let a = (a0 + t).to_radians(); (c.0 + 9.0 * a.cos(), c.1 + 9.0 * a.sin()) };
            let in_arc = if ang <= 110.0 { track } else { FAR };
            let caps = union(circle(p, arc_edge(0.0), 1.5), circle(p, arc_edge(110.0), 1.5));
            l.body = track;
            l.accent = union(in_arc, caps);
        }
        _ => {}
    }
    l
}

/// the colours that the shell's own previews and the theme writer share
pub const BLACK: u32 = 0xff000000;
pub const WHITE: u32 = 0xffffffff;
pub const STOP_RED: u32 = 0xffe5484d;

/// the ink of a preview or a theme from the body, rim and accent colours of the palette (`dark`: a dark body with a light rim)
pub fn ink_of(bg: u32, text: u32, accent: u32, dark: bool) -> Ink {
    let (body, rim) = if dark { (mix(bg, BLACK, 0.55), mix(text, WHITE, 0.35)) } else { (text, mix(bg, BLACK, 0.7)) };
    Ink { body, rim, accent, on_accent: bg, shadow: BLACK, stop: STOP_RED }
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let m = |s: u32| (((a >> s) & 255) as f32 * (1.0 - t) + ((b >> s) & 255) as f32 * t).round() as u32;
    (m(24) << 24) | (m(16) << 16) | (m(8) << 8) | m(0)
}

/// coverage of a distance at a pixel of `px` units: 1 inside, 0 outside, a one-pixel soft edge
fn cov(d: f32, px: f32) -> f32 {
    (0.5 - d / px).clamp(0.0, 1.0)
}

/// source-over of a colour with coverage `a` onto an ARGB pixel (both straight alpha, in floats)
fn over(dst: [f32; 4], c: u32, a: f32) -> [f32; 4] {
    let sa = ((c >> 24) & 255) as f32 / 255.0 * a;
    let out_a = sa + dst[3] * (1.0 - sa);
    if out_a <= 0.0 {
        return [0.0; 4];
    }
    let ch = |s: u32, d: f32| (((c >> s) & 255) as f32 * sa + d * dst[3] * (1.0 - sa)) / out_a;
    [ch(16, dst[0]), ch(8, dst[1]), ch(0, dst[2]), out_a]
}

/// one frame of one cursor at `size` px: premultiplied ARGB as Xcursor wants it
pub fn frame(name: &str, frame_no: usize, size: u32, ink: &Ink) -> Vec<u32> {
    let scale = 32.0 / size as f32;
    let px = scale; // one pixel in box units
    let rim_w = 1.5;
    let sh = (0.9, 1.5);
    let mut out = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let p = ((x as f32 + 0.5) * scale, (y as f32 + 0.5) * scale);
            let mut px_c = [0.0f32; 4];
            // shadow: the silhouette moved down a little and blurred (a wide soft edge)
            let sd = layer(name, frame_no, (p.0 - sh.0, p.1 - sh.1));
            let sdist = sd.body - rim_w;
            let sa = (0.5 - sdist / (2.6 * px.max(1.0))).clamp(0.0, 1.0);
            px_c = over(px_c, ink.shadow, sa * sa * 0.9);
            let l = layer(name, frame_no, p);
            // the rim
            px_c = over(px_c, ink.rim, cov(l.body - rim_w, px));
            // the body: the text colour, a touch of accent toward the bottom of the box
            let body = mix(ink.body, ink.accent, 0.20 * (p.1 / 32.0));
            px_c = over(px_c, body, cov(l.body, px));
            px_c = over(px_c, ink.accent, cov(l.accent, px) * cov(l.body, px));
            px_c = over(px_c, ink.stop, cov(l.stop, px) * cov(l.body, px));
            px_c = over(px_c, ink.on_accent, cov(l.mark, px) * cov(l.accent, px));
            let a = px_c[3];
            let q = |v: f32| ((v * a).round().clamp(0.0, 255.0)) as u32;
            out.push(((a * 255.0).round() as u32) << 24 | q(px_c[0]) << 16 | q(px_c[1]) << 8 | q(px_c[2]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink() -> Ink {
        Ink { body: 0xffe6e7ea, rim: 0xff0a0c10, accent: 0xff7493d4, on_accent: 0xff11111b, shadow: 0xff000000, stop: 0xffe5484d }
    }

    #[test]
    fn every_cursor_draws_something_and_stays_in_its_box() {
        for s in SHAPES.iter().map(|s| s.name).chain(["wait"]) {
            for size in [24u32, 32, 48, 64] {
                let f = frame(s, 0, size, &ink());
                assert_eq!(f.len(), (size * size) as usize);
                let lit = f.iter().filter(|p| **p >> 24 > 200).count();
                assert!(lit > (size * size) as usize / 40, "{s} at {size}: only {lit} solid pixels");
                // the outermost ring of pixels stays clear (the shadow must not be cut at the edge) for the centred ones
                if !matches!(s, "default" | "help") {
                    let edge = (0..size).any(|i| (f[i as usize] >> 24) > 40 || (f[((size - 1) * size + i) as usize] >> 24) > 40);
                    assert!(!edge, "{s} at {size} touches the top or bottom edge");
                }
            }
        }
    }

    /// writes /tmp/sage-sheet.ppm for a look (cargo test dump_sage_sheet -- --ignored)
    #[test]
    #[ignore]
    fn dump_sage_sheet() {
        let names: Vec<&str> = SHAPES.iter().map(|s| s.name).chain(["wait"]).collect();
        let (cell, cols) = (96usize, 7usize);
        let rows = names.len().div_ceil(cols);
        let (w, h) = (cell * cols, cell * rows * 2);
        let mut img = vec![[40u8, 44, 52]; w * h];
        for (k, n) in names.iter().enumerate() {
            for (row, bg) in [(0usize, [40u8, 44, 52]), (1, [226, 228, 232])] {
                let f = frame(n, 3, 64, &ink());
                let (ox, oy) = ((k % cols) * cell + 16, ((k / cols) * 2 + row) * cell + 16);
                for y in 0..cell {
                    for x in 0..cell {
                        img[(oy - 16 + y) * w + ox - 16 + x] = bg;
                    }
                }
                for y in 0..64usize {
                    for x in 0..64usize {
                        let p = f[y * 64 + x];
                        let a = (p >> 24) as f32 / 255.0;
                        let px = &mut img[(oy + y) * w + ox + x];
                        for (i, sh) in [16u32, 8, 0].into_iter().enumerate() {
                            let c = ((p >> sh) & 255) as f32; // premultiplied
                            px[i] = (c + px[i] as f32 * (1.0 - a)).round().min(255.0) as u8;
                        }
                    }
                }
            }
        }
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in img {
            out.extend_from_slice(&p);
        }
        std::fs::write("/tmp/sage-sheet.ppm", out).unwrap();
    }

    #[test]
    fn the_wait_arc_runs() {
        let a = frame("wait", 0, 32, &ink());
        let b = frame("wait", 6, 32, &ink());
        assert_ne!(a, b);
    }
}
