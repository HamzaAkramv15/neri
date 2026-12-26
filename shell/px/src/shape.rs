// The one rounded shape of the desktop. Every pill, tile, disc, ring, plate, shadow and blur mask is this signed distance function, so a fill, its
// border and its shadow can never disagree about where the edge is (they used to: three formulas, row-wise coverage and stair steps).
//
// Rules, in one place:
//  - geometry is float and centred on the box: a d x d box with radius d/2 is a true circle for odd and even d alike;
//  - a radius that reaches (m - 1) / 2 of the shorter side m means "as round as it gets" (the caller's integer floor of a half is a full half);
//  - the edge is one pixel of coverage: cover(d) = clamp(0.5 - d); the inner edge of a border `bw` thick is the same distance moved by `bw`;
//  - fill and border are composited into one premultiplied pixel (`mix`), so the outer edge is covered once, not twice, on translucent glass.

use crate::gfx::{Canvas, C, R};

/// a rounded rectangle in float pixels (the origin does not matter: `dist` takes points in the same space)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rad: f32,
}

impl RRect {
    pub fn new(x: f32, y: f32, w: f32, h: f32, rad: f32) -> RRect {
        RRect { x, y, w, h, rad: rad.clamp(0.0, (w.min(h) / 2.0).max(0.0)) }
    }

    /// signed distance from (px, py) to the edge: negative inside
    pub fn dist(&self, px: f32, py: f32) -> f32 {
        let (hw, hh) = (self.w / 2.0, self.h / 2.0);
        let (qx, qy) = ((px - self.x - hw).abs() - (hw - self.rad), (py - self.y - hh).abs() - (hh - self.rad));
        (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - self.rad
    }
}

/// coverage of a pixel whose centre is at signed distance `d` from an edge
#[inline]
pub fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// the radius a caller's integer `rad` means in a box of `w` x `h`: itself, or the full half of the shorter side when it is within one pixel of it
pub fn effective_radius(rad: i32, w: f32, h: f32) -> f32 {
    let m = w.min(h);
    if rad as f32 * 2.0 >= m - 1.0 {
        m / 2.0
    } else {
        (rad as f32).max(0.0)
    }
}

/// signed distance from point `p` to a disc of radius `r` centred on `c` (negative inside), for glyphs drawn with `Canvas::shape`
#[inline]
pub fn sd_circle(p: (f32, f32), c: (f32, f32), r: f32) -> f32 {
    (p.0 - c.0).hypot(p.1 - c.1) - r
}

/// signed distance from point `p` to a round-ended line from `a` to `b` of radius `r`
#[inline]
pub fn sd_capsule(p: (f32, f32), a: (f32, f32), b: (f32, f32), r: f32) -> f32 {
    let (pa, ba) = ((p.0 - a.0, p.1 - a.1), (b.0 - a.0, b.1 - a.1));
    let h = ((pa.0 * ba.0 + pa.1 * ba.1) / (ba.0 * ba.0 + ba.1 * ba.1).max(1e-6)).clamp(0.0, 1.0);
    (pa.0 - ba.0 * h).hypot(pa.1 - ba.1 * h) - r
}

/// one premultiplied pixel of a plate: `fill` inside the inner edge (coverage `ci`), `border` over `fill` between the edges, all scaled by the
/// outer coverage `co`. With no border `ci == co` and this is `fill * co`; with no fill it is `border * (co - ci)`.
pub fn mix(fill: u32, border: u32, co: f32, ci: f32) -> u32 {
    let ab = (border >> 24) as f32 / 255.0;
    let ring = co - ci;
    let ch = |s: u32| {
        let (f, b) = (((fill >> s) & 255) as f32, ((border >> s) & 255) as f32);
        ((f * ci + ring * (b + f * (1.0 - ab))).round().clamp(0.0, 255.0) as u32) << s
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

/// the paint of a plate: a fill, an optional border `bw` px thick, an optional 1 px highlight just inside the top edge
#[derive(Clone, Copy, Debug)]
pub struct Coat {
    pub fill: C,
    pub border: C,
    pub bw: i32,
    pub hi: C,
}

impl Coat {
    pub const NONE: C = C(0);

    pub fn fill(c: C) -> Coat {
        Coat { fill: c, border: Coat::NONE, bw: 0, hi: Coat::NONE }
    }

    /// a ring with nothing inside it
    pub fn ring(c: C, bw: i32) -> Coat {
        Coat { fill: Coat::NONE, border: c, bw, hi: Coat::NONE }
    }

    pub fn with_border(mut self, c: C, bw: i32) -> Coat {
        self.border = c;
        self.bw = bw;
        self
    }

    pub fn with_highlight(mut self, c: C) -> Coat {
        self.hi = c;
        self
    }
}

/// the soft shadow outside a rounded shape (it is not drawn under the shape itself, so glass does not darken): the same distance as the plate,
/// squared falloff over `spread` px, `amp` strongest, moved down by `dy`. The shadow of a plate that stands still is the same run list every
/// frame and building it costs one distance per pixel of the halo (4 ms for a notch), so the last six are kept and replayed as plain fills
pub fn soft_shadow(cv: &mut Canvas, r: R, rad: i32, color: C, amp: f32, spread: i32, dy: i32) {
    type Key = (R, i32, u32, i32, i32, u32);
    type Runs = Vec<(R, C)>;
    thread_local! {
        static LAST: std::cell::RefCell<Vec<(Key, Runs)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let key: Key = (r, rad, (amp * 1000.0).round() as u32, spread, dy, color.0);
    let hit = LAST.with(|l| l.borrow().iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()));
    if let Some(runs) = hit {
        for (rr, c) in runs {
            cv.fill(rr, c);
        }
        return;
    }
    let mut out: Vec<(R, C)> = vec![];
    let rf = effective_radius(rad, r.w as f32, r.h as f32);
    let sp = spread.max(1) as f32;
    let own_shape = RRect::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32, rf);
    let moved = RRect { y: own_shape.y + dy as f32, ..own_shape };
    let (x0, x1) = (r.x - spread, r.right() + spread);
    let (y0, y1) = (r.y - spread + dy.min(0), r.bottom() + spread + dy.max(0));
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let mut run: Option<(i32, u32)> = None;
        let flush = |out: &mut Vec<(R, C)>, run: &mut Option<(i32, u32)>, end: i32| {
            if let Some((start, q)) = run.take() {
                if q > 0 {
                    out.push((R::new(start, y, end - start, 1), color.alpha(q as f32 / 255.0)));
                }
            }
        };
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            let own = cover(own_shape.dist(px, py));
            let d = moved.dist(px, py);
            let fall = if d <= 0.0 { 1.0 } else { (1.0 - d / sp).max(0.0).powi(2) };
            let q = ((amp * fall * (1.0 - own)).clamp(0.0, 1.0) * 255.0).round() as u32;
            match run {
                Some((_, rq)) if rq == q => {}
                _ => {
                    flush(&mut out, &mut run, x);
                    run = Some((x, q));
                }
            }
        }
        flush(&mut out, &mut run, x1);
    }
    for (rr, c) in &out {
        cv.fill(*rr, *c);
    }
    LAST.with(|l| {
        let mut l = l.borrow_mut();
        if l.len() >= 6 {
            l.remove(0);
        }
        l.push((key, out));
    });
}

/// the hard shadow of a round shape: the same shape moved by (`d`, `d`), drawn only where the shape itself does not cover it (under glass it
/// would show through as a second border), with the same antialiased edge on both
pub fn hard_shadow(cv: &mut Canvas, r: R, rad: i32, d: i32, color: C) {
    if d <= 0 {
        return;
    }
    let rf = effective_radius(rad, r.w as f32, r.h as f32);
    let own = RRect::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32, rf);
    let moved = RRect { x: own.x + d as f32, y: own.y + d as f32, ..own };
    for y in r.y..r.bottom() + d {
        let py = y as f32 + 0.5;
        let mut run: Option<(i32, u32)> = None;
        let flush = |run: &mut Option<(i32, u32)>, end: i32, cv: &mut Canvas| {
            if let Some((start, q)) = run.take() {
                if q > 0 {
                    cv.fill(R::new(start, y, end - start, 1), color.alpha(color.a() as f32 / 255.0 * q as f32 / 255.0));
                }
            }
        };
        for x in r.x..r.right() + d {
            let px = x as f32 + 0.5;
            let q = (cover(moved.dist(px, py)) * (1.0 - cover(own.dist(px, py))) * 255.0).round() as u32;
            match run {
                Some((_, rq)) if rq == q => {}
                _ => {
                    flush(&mut run, x, cv);
                    run = Some((x, q));
                }
            }
        }
        flush(&mut run, r.right() + d, cv);
    }
}

/// the rows of the blur mask of a rounded shape (what the compositor blurs behind it): every pixel whose centre is inside the shape, as runs,
/// from the same distance as the fill. `r` is in whatever pixels the caller wants the runs in
pub fn mask_runs(r: R, rad: i32) -> Vec<R> {
    let rf = effective_radius(rad, r.w as f32, r.h as f32);
    let k = rf.ceil() as i32;
    let rr = RRect::new(0.0, 0.0, r.w as f32, r.h as f32, rf);
    let mut out = vec![];
    if r.h > 2 * k {
        out.push(R::new(r.x, r.y + k, r.w, r.h - 2 * k));
    }
    for j in 0..k.min((r.h + 1) / 2) {
        let (mut a, mut b) = (0, r.w);
        while a < b && rr.dist(a as f32 + 0.5, j as f32 + 0.5) > 0.0 {
            a += 1;
        }
        while b > a && rr.dist(b as f32 - 0.5, j as f32 + 0.5) > 0.0 {
            b -= 1;
        }
        if b > a {
            out.push(R::new(r.x + a, r.y + j, b - a, 1));
            if r.h - 1 - j != j {
                out.push(R::new(r.x + a, r.bottom() - 1 - j, b - a, 1));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf(w: i32, h: i32) -> Vec<u32> {
        vec![0; (w * h) as usize]
    }

    fn px(b: &[u32], w: i32, x: i32, y: i32) -> u32 {
        b[(y * w + x) as usize]
    }

    #[test]
    fn a_plate_is_mirror_symmetric_in_all_four_corners() {
        for (w, h, rad) in [(40, 30, 8), (41, 31, 8), (33, 33, 16), (64, 64, 32), (7, 7, 3), (6, 6, 3), (20, 9, 4), (30, 30, 2)] {
            let mut b = buf(w, h);
            let mut cv = Canvas::new(&mut b, w, h);
            cv.plate(R::new(0, 0, w, h), rad, &Coat::fill(C(0x80ffffff)).with_border(C(0xffff0000), 1));
            for y in 0..h {
                for x in 0..w {
                    let p = px(&b, w, x, y);
                    assert_eq!(p, px(&b, w, w - 1 - x, y), "{w}x{h} r{rad} horizontal at {x},{y}");
                    assert_eq!(p, px(&b, w, x, h - 1 - y), "{w}x{h} r{rad} vertical at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_photo_on_a_round_plate_keeps_the_arc_and_is_mirror_symmetric() {
        for (w, h, rad) in [(40, 30, 8), (41, 31, 8), (33, 33, 16), (28, 28, 8)] {
            let mut b = buf(w, h);
            let mut cv = Canvas::new(&mut b, w, h);
            cv.rounded(R::new(0, 0, w, h), rad, C(0xff203040));
            // a square picture over the whole plate
            cv.round_photo(R::new(0, 0, w, h), rad, |cv| cv.fill(R::new(0, 0, w, h), C(0xffffffff)));
            // the corner pixel is the outside of the plate (still empty), the middle is the picture
            assert_eq!(px(&b, w, 0, 0) >> 24, 0, "{w}x{h} corner stays empty");
            assert_eq!(px(&b, w, w / 2, h / 2), 0xffffffff, "{w}x{h} the picture inside");
            for y in 0..h {
                for x in 0..w {
                    let p = px(&b, w, x, y);
                    assert_eq!(p, px(&b, w, w - 1 - x, y), "{w}x{h} r{rad} horizontal at {x},{y}");
                    assert_eq!(p, px(&b, w, x, h - 1 - y), "{w}x{h} r{rad} vertical at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_photo_on_a_round_plate_is_right_on_a_scaled_canvas_too() {
        let (w, h, rad) = (40, 30, 8);
        let (pw, ph) = (80, 60);
        let mut b = buf(pw, ph);
        let mut cv = Canvas::scaled(&mut b, w, h, 2.0);
        cv.rounded(R::new(0, 0, w, h), rad, C(0xff203040));
        cv.round_photo(R::new(0, 0, w, h), rad, |cv| cv.fill(R::new(0, 0, w, h), C(0xffffffff)));
        assert_eq!(px(&b, pw, 0, 0) >> 24, 0, "device corner stays empty");
        assert_eq!(px(&b, pw, pw / 2, ph / 2), 0xffffffff, "the picture inside");
        // the arc is as big as on the plate (16 device px), not half of it
        assert!(px(&b, pw, 3, 3) >> 24 < 128, "the corner is cut deeper than a 8 px arc would at the device scale");
        for y in 0..ph {
            for x in 0..pw {
                assert_eq!(px(&b, pw, x, y), px(&b, pw, pw - 1 - x, y), "horizontal at {x},{y}");
                assert_eq!(px(&b, pw, x, y), px(&b, pw, x, ph - 1 - y), "vertical at {x},{y}");
            }
        }
    }

    #[test]
    fn a_disc_of_any_diameter_is_a_symmetric_round_shape() {
        for d in 5..=40 {
            let mut b = buf(d, d);
            let mut cv = Canvas::new(&mut b, d, d);
            cv.rounded(R::new(0, 0, d, d), d / 2, C(0xffffffff));
            // the centre row and column touch the box on both sides: a circle, not a rounded square with flat sides
            assert!(px(&b, d, d / 2, 0) >> 24 >= 200, "d {d} top");
            assert!(px(&b, d, 0, d / 2) >> 24 >= 200, "d {d} left");
            // the corner is empty, the area is that of the circle within a pixel or two
            assert!(px(&b, d, 0, 0) >> 24 < 128, "d {d} corner");
            let area: f32 = b.iter().map(|p| (p >> 24) as f32 / 255.0).sum();
            let want = std::f32::consts::PI * (d as f32 / 2.0).powi(2);
            assert!((area - want).abs() < 0.02 * want + 1.0, "d {d}: area {area}, circle {want}");
            for y in 0..d {
                for x in 0..d {
                    assert_eq!(px(&b, d, x, y), px(&b, d, d - 1 - x, y));
                    assert_eq!(px(&b, d, x, y), px(&b, d, x, d - 1 - y));
                    assert_eq!(px(&b, d, x, y), px(&b, d, y, x), "d {d}: not the same turned a quarter at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn coverage_falls_off_monotonically_along_a_diagonal_ray() {
        let (w, h) = (48, 48);
        let mut b = buf(w, h);
        let mut cv = Canvas::new(&mut b, w, h);
        cv.rounded(R::new(0, 0, w, h), 20, C(0xffffffff));
        let mut last = 255;
        for i in 0..14 {
            let a = (px(&b, w, i, i) >> 24) as i32;
            assert!(a >= last || i == 0, "alpha {a} after {last} at {i}");
            last = a;
        }
        assert_eq!(px(&b, w, 0, 0) >> 24, 0);
        assert_eq!(px(&b, w, 13, 13) >> 24, 255);
    }

    #[test]
    fn border_and_fill_leave_no_gap_and_no_double_dark_seam_on_glass() {
        let (w, h) = (40, 40);
        let mut b = buf(w, h);
        let mut cv = Canvas::new(&mut b, w, h);
        let fill = C(0x66336699);
        let bd = C(0xccffffff);
        cv.plate(R::new(0, 0, w, h), 12, &Coat::fill(fill).with_border(bd, 1));
        // no pixel anywhere on the ring is less covered than the border alone would make it, and none exceeds opaque
        let rr = RRect::new(0.0, 0.0, w as f32, h as f32, 12.0);
        for y in 0..h {
            for x in 0..w {
                let d = rr.dist(x as f32 + 0.5, y as f32 + 0.5);
                let co = cover(d);
                let a = (px(&b, w, x, y) >> 24) as f32 / 255.0;
                // alpha of the plate there: fill alpha inside the inner edge, border over fill between, all times the outer coverage
                let ci = cover(d + 1.0);
                let (af, ab) = (0.4, 0.8);
                let want = ci * af + (co - ci) * (ab + af * (1.0 - ab));
                assert!((a - want).abs() < 0.02, "at {x},{y}: alpha {a}, want {want}");
            }
        }
        // the straight edge: a fill-only plate and a bordered one have the same outside edge
        let mut c = buf(w, h);
        let mut cv = Canvas::new(&mut c, w, h);
        cv.rounded(R::new(0, 0, w, h), 12, fill);
        for y in 0..h {
            for x in 0..w {
                let (a, b2) = (px(&b, w, x, y) >> 24, px(&c, w, x, y) >> 24);
                assert!(a + 2 >= b2, "the bordered plate is covered at least as much as the fill at {x},{y}: {a} < {b2}");
            }
        }
    }

    #[test]
    fn a_ring_is_the_same_shape_as_the_fill_it_goes_with() {
        // fill of radius R, ring of radius R: the ring's outer edge is the fill's edge, pixel by pixel
        for rad in [2, 3, 5, 8, 13, 20] {
            let (w, h) = (rad * 2 + 10, rad * 2 + 6);
            let (mut a, mut b) = (buf(w, h), buf(w, h));
            Canvas::new(&mut a, w, h).rounded(R::new(0, 0, w, h), rad, C(0xffffffff));
            Canvas::new(&mut b, w, h).round_outline(R::new(0, 0, w, h), rad, C(0xffffffff));
            for y in 0..h {
                for x in 0..w {
                    assert!((px(&b, w, x, y) >> 24) <= (px(&a, w, x, y) >> 24) + 1, "ring outside the fill at {x},{y} r{rad}");
                }
            }
        }
    }

    #[test]
    fn the_blur_mask_is_inside_the_shape_and_symmetric() {
        for (w, h, rad) in [(40, 30, 8), (41, 31, 8), (33, 33, 16), (9, 9, 4)] {
            let runs = mask_runs(R::new(0, 0, w, h), rad);
            let mut m = vec![0u8; (w * h) as usize];
            for r in &runs {
                for y in r.y..r.bottom() {
                    for x in r.x..r.right() {
                        m[(y * w + x) as usize] += 1;
                    }
                }
            }
            assert!(m.iter().all(|&c| c <= 1), "{w}x{h}: a pixel in two runs");
            for y in 0..h {
                for x in 0..w {
                    assert_eq!(m[(y * w + x) as usize], m[(y * w + w - 1 - x) as usize]);
                    assert_eq!(m[(y * w + x) as usize], m[((h - 1 - y) * w + x) as usize]);
                }
            }
        }
    }

    #[test]
    fn a_box_with_a_negative_or_empty_size_is_not_a_panic() {
        for (w, h) in [(-5.0, 10.0), (10.0, -1.0), (0.0, 0.0), (-3.0, -3.0), (f32::NAN, 4.0)] {
            let r = RRect::new(0.0, 0.0, w, h, 6.0);
            assert!(r.rad >= 0.0 || r.rad.is_nan());
            let _ = r.dist(1.0, 1.0);
        }
        let mut b = buf(10, 10);
        let mut cv = Canvas::new(&mut b, 10, 10);
        soft_shadow(&mut cv, R::new(2, 2, -4, 3), 5, C(0xff000000), 0.5, 4, 0);
        hard_shadow(&mut cv, R::new(2, 2, 3, -4), 5, 2, C(0xff000000));
    }

    #[test]
    fn a_one_pixel_thin_plate_with_a_border_does_not_panic() {
        for (w, h) in [(1, 1), (1, 20), (20, 1), (2, 1), (1, 2), (3, 3)] {
            let mut b = buf(w, h);
            let mut cv = Canvas::new(&mut b, w, h);
            cv.plate(R::new(0, 0, w, h), 6, &Coat::fill(C(0xff336699)).with_border(C(0xffffffff), 1));
            cv.round_outline(R::new(0, 0, w, h), 4, C(0xffffffff));
            cv.glass(R::new(0, 0, w, h), 4, C(0x80000000), C(0xffffffff), C(0x40ffffff), 0);
        }
    }

    #[test]
    fn a_mirrored_canvas_draws_the_flipped_picture() {
        let (w, h) = (50, 30);
        let (mut a, mut b) = (buf(w, h), buf(w, h));
        let r = R::new(4, 3, 30, 20);
        Canvas::new(&mut a, w, h).plate(r, 9, &Coat::fill(C(0xaa4080c0)).with_border(C(0xffffffff), 1));
        let mut cv = Canvas::new(&mut b, w, h);
        cv.mirror = true;
        cv.plate(r, 9, &Coat::fill(C(0xaa4080c0)).with_border(C(0xffffffff), 1));
        for y in 0..h {
            for x in 0..w {
                assert_eq!(px(&a, w, x, y), px(&b, w, w - 1 - x, y), "at {x},{y}");
            }
        }
    }
}
