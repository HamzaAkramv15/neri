// Symbols the smooth sans does not carry (arrows, the root sign, comparisons, a check, a cross, the delete key), drawn from shapes
// (shape::sd_capsule: round-ended strokes, one pixel of coverage) so that text in the Orbit and plain looks is not set in the pixel
// face for these few characters. The pixel look keeps Tiny5's own versions on purpose: `font.rs` asks here only when the line is set in a
// smooth face.
//
// Rules, as for the line icons: the stroke is a whole number of pixels (the sans' stem rounded, at least 1, one more in bold), the
// centre lines lie on pixel centres (odd stroke) or on pixel edges (even stroke), the arrow heads are exactly 45 degrees, and every
// glyph sits on the same maths axis as the sans' own + and - (0.353 em above the baseline) so that "a + b -> c" reads as one line.

use crate::shape::{cover, sd_capsule};

/// height of the maths axis of Noto Sans (its + and minus signs centre there), in em
const AXIS: f32 = 0.353;
/// the sans' stem and its bold stem, in em
const STEM: f32 = 0.075;
const STEM_BOLD: f32 = 0.115;

/// one stroke of a glyph: from, to (pixels, y down from the baseline)
type Seg = ((f32, f32), (f32, f32));

/// the characters drawn here
pub fn has(c: char) -> bool {
    matches!(c, '←' | '↑' | '→' | '↓' | '↔' | '↕' | '√' | '≤' | '≥' | '≠' | '≈' | '∞' | '✓' | '✕' | '⌫')
}

/// the pen advance in layout pixels for a face whose em is `em` layout pixels
pub fn advance(c: char, em: f32) -> i32 {
    let w = match c {
        '←' | '→' | '↑' | '↓' | '↔' | '↕' => 0.85,
        '⌫' => 0.95,
        '√' => 0.66,
        '∞' => 0.8,
        '✓' | '✕' => 0.8,
        _ => 0.572,
    };
    ((w * em).round() as i32).max(1)
}

/// the pixels of one symbol: coverage `w` x `h`, its top left `left`, `top` from the pen (the baseline), as the font glyphs give them
pub struct Ink {
    pub left: i32,
    pub top: i32,
    pub w: i32,
    pub h: i32,
    pub cov: Vec<u8>,
}

/// the stroke in buffer pixels for an em of `s` buffer pixels
pub fn stroke(s: f32, bold: bool) -> f32 {
    let t = (STEM * s).round().max(1.0);
    if !bold {
        return t;
    }
    // bold only where a second pixel does not close the gaps of the signs (below 20 px of em it equals the regular stroke)
    if s >= 20.0 {
        ((STEM_BOLD * s).round()).max(t + 1.0)
    } else {
        t
    }
}

/// strokes of the glyph, relative to the pen at the baseline. `em` is layout pixels, `dev` the screen scale (the buffer is `dev` times bigger)
fn segs(c: char, em: f32, dev: f32, t: f32) -> Vec<Seg> {
    let s = em * dev;
    let adv = advance(c, em) as f32 * dev;
    // centre lines of odd strokes lie on pixel centres, of even ones on pixel edges
    let ph = if (t as i32) % 2 == 1 { 0.5 } else { 0.0 };
    let cx = (adv / 2.0).floor() + ph;
    let l = |e: f32| (e * s).round();
    let ya = -l(AXIS) + ph;
    // a point `x`, `y` em right of the centre and above the baseline
    let p = |x: f32, y: f32| (cx + l(x), -l(y) + ph);
    let h = l(0.2).max(2.0 * t);
    let mut v: Vec<Seg> = vec![];
    let poly = |v: &mut Vec<Seg>, pts: &[(f32, f32)]| v.extend(pts.windows(2).map(|w| (w[0], w[1])));
    let both = matches!(c, '↔' | '↕');
    let len = l(if both { 0.34 } else { 0.3 }).max(3.0);
    let h = if both { l(0.17).max(2.0 * t).min((len * 0.8).floor()).max(2.0) } else { h };
    match c {
        '←' | '→' | '↔' => {
            let (xl, xr) = (cx - len, cx + len);
            v.push(((xl, ya), (xr, ya)));
            if c != '→' {
                poly(&mut v, &[(xl + h, ya - h), (xl, ya), (xl + h, ya + h)]);
            }
            if c != '←' {
                poly(&mut v, &[(xr - h, ya - h), (xr, ya), (xr - h, ya + h)]);
            }
        }
        '↑' | '↓' | '↕' => {
            let (yt, yb) = (ya - len, ya + len);
            v.push(((cx, yt), (cx, yb)));
            if c != '↓' {
                poly(&mut v, &[(cx - h, yt + h), (cx, yt), (cx + h, yt + h)]);
            }
            if c != '↑' {
                poly(&mut v, &[(cx - h, yb - h), (cx, yb), (cx + h, yb - h)]);
            }
        }
        '√' => poly(&mut v, &[p(-0.27, 0.27), p(-0.21, 0.31), p(-0.10, 0.0 + t / s / 2.0), p(0.08, 0.68), p(0.30, 0.68)]),
        '≤' | '≥' => {
            let dir = if c == '≤' { 1.0 } else { -1.0 };
            let (a, b, m) = (p(0.2 * dir, 0.64), p(-0.2 * dir, 0.48), p(0.2 * dir, 0.32));
            poly(&mut v, &[a, b, m]);
            v.push((p(-0.2, 0.09), p(0.2, 0.09)));
        }
        '≠' => {
            // the bars stay a pixel apart however heavy the stroke
            let off = l(0.1).max(t + 1.0);
            v.push(((cx - l(0.235), ya - off), (cx + l(0.235), ya - off)));
            v.push(((cx - l(0.235), ya + off), (cx + l(0.235), ya + off)));
            v.push((p(-0.14, 0.10), p(0.14, 0.60)));
        }
        '≈' => {
            for dy in [0.1, -0.1] {
                let pts: Vec<(f32, f32)> = (0..=16)
                    .map(|i| {
                        let u = i as f32 / 16.0;
                        (cx + (u - 0.5) * 0.47 * s, -(AXIS + dy) * s - (u * std::f32::consts::TAU).sin() * 0.055 * s + ph)
                    })
                    .collect();
                poly(&mut v, &pts);
            }
        }
        '∞' => {
            // the lemniscate of Bernoulli, as a closed line of 48 pieces
            let a = 0.31 * s;
            let pts: Vec<(f32, f32)> = (0..=48)
                .map(|i| {
                    let u = i as f32 / 48.0 * std::f32::consts::TAU;
                    let k = 1.0 + u.sin().powi(2);
                    (cx + a * u.cos() / k, ya + a * u.sin() * u.cos() / k * 1.8)
                })
                .collect();
            poly(&mut v, &pts);
        }
        '✓' => poly(&mut v, &[p(-0.24, 0.30), p(-0.08, 0.14), p(0.24, 0.54)]),
        '✕' => {
            let e = l(0.2).max(2.0);
            v.push(((cx - e, ya - e), (cx + e, ya + e)));
            v.push(((cx - e, ya + e), (cx + e, ya - e)));
        }
        '⌫' => {
            // a key with a pointed left end and a cross in it
            let (hh, x0, x1) = (l(0.26).max(3.0), cx - l(0.42), cx + l(0.40));
            let nose = l(0.2).max(2.0);
            poly(&mut v, &[(x0, ya), (x0 + nose + hh * 0.0, ya - hh), (x1, ya - hh), (x1, ya + hh), (x0 + nose, ya + hh), (x0, ya)]);
            let e = (hh * 0.4).round().max(1.0);
            let mx = (x0 + nose + x1) / 2.0 + 1.0;
            v.push(((mx - e, ya - e), (mx + e, ya + e)));
            v.push(((mx - e, ya + e), (mx + e, ya - e)));
        }
        _ => {}
    }
    v
}

/// the pixels of `c` for a face of `em` layout pixels at screen scale `dev`; None when it is not one of ours
pub fn raster(c: char, em: f32, dev: f32, bold: bool) -> Option<Ink> {
    if !has(c) || em <= 0.0 {
        return None;
    }
    let t = stroke(em * dev, bold);
    let v = segs(c, em, dev, t);
    let r = t / 2.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (a, b) in &v {
        for q in [a, b] {
            x0 = x0.min(q.0);
            y0 = y0.min(q.1);
            x1 = x1.max(q.0);
            y1 = y1.max(q.1);
        }
    }
    let (left, top) = ((x0 - r - 1.0).floor() as i32, (y0 - r - 1.0).floor() as i32);
    let (w, h) = (((x1 + r + 1.0).ceil() as i32 - left).max(1), ((y1 + r + 1.0).ceil() as i32 - top).max(1));
    let mut cov = vec![0u8; (w * h) as usize];
    for j in 0..h {
        for i in 0..w {
            let q = ((left + i) as f32 + 0.5, (top + j) as f32 + 0.5);
            let d = v.iter().map(|(a, b)| sd_capsule(q, *a, *b, r)).fold(f32::MAX, f32::min);
            cov[(j * w + i) as usize] = (cover(d) * 255.0).round() as u8;
        }
    }
    Some(Ink { left, top, w, h, cov })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [char; 15] = ['←', '↑', '→', '↓', '↔', '↕', '√', '≤', '≥', '≠', '≈', '∞', '✓', '✕', '⌫'];

    fn bbox(ink: &Ink) -> (f32, f32, f32, f32) {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for j in 0..ink.h {
            for i in 0..ink.w {
                if ink.cov[(j * ink.w + i) as usize] >= 128 {
                    x0 = x0.min(i);
                    y0 = y0.min(j);
                    x1 = x1.max(i);
                    y1 = y1.max(j);
                }
            }
        }
        ((ink.left + x0) as f32, (ink.top + y0) as f32, (ink.left + x1 + 1) as f32, (ink.top + y1 + 1) as f32)
    }

    /// the ink of every symbol sits in the middle of its advance (within a pixel), between the baseline and the cap height, at sizes 12 to 30
    #[test]
    fn every_symbol_is_centred_and_inside_the_line() {
        for px in 12..=30 {
            let em = px as f32 * 0.875;
            for c in ALL {
                let ink = raster(c, em, 1.0, false).unwrap();
                let (x0, y0, x1, y1) = bbox(&ink);
                let adv = advance(c, em) as f32;
                assert!((((x0 + x1) / 2.0) - adv / 2.0).abs() <= 1.0, "{c} at {px}: ink {x0}..{x1} in advance {adv}");
                assert!(y1 <= (em * 0.06).ceil() + 1.0 && y0 >= -(em * 0.8), "{c} at {px}: ink rows {y0}..{y1} leave the line");
            }
        }
    }

    /// the weight: the commonest run of ink across a stroke is the stroke itself, never a smear; bold is heavier
    #[test]
    fn the_stroke_is_whole_and_bold_is_heavier() {
        for px in 12..=30 {
            let em = px as f32 * 0.875;
            let (t, tb) = (stroke(em, false), stroke(em, true));
            assert_eq!(t, t.round());
            assert!(tb >= t, "{px}: bold {tb} not heavier than {t}");
            // the minus-like bar of ≠: its rows are `t` solid pixels
            let ink = raster('≠', em, 1.0, false).unwrap();
            let solid = (0..ink.h).filter(|&j| (0..ink.w).filter(|&i| ink.cov[(j * ink.w + i) as usize] == 255).count() as f32 >= em * 0.3).count() as f32;
            assert_eq!(solid, 2.0 * t, "{px}: the two bars of ≠ are {solid} solid rows, wanted two strokes of {t}");
        }
    }

    /// arrows: the shaft lies on the maths axis of the sans and the left and right arrows are mirrors of each other
    #[test]
    fn arrows_sit_on_the_axis_and_mirror() {
        for px in 12..=30 {
            let em = px as f32 * 0.875;
            let l = raster('←', em, 1.0, false).unwrap();
            let r = raster('→', em, 1.0, false).unwrap();
            assert_eq!((l.w, l.h, l.top), (r.w, r.h, r.top));
            for j in 0..l.h {
                for i in 0..l.w {
                    assert_eq!(l.cov[(j * l.w + i) as usize], r.cov[(j * l.w + (l.w - 1 - i)) as usize], "{px}: ← is not the mirror of → at {i},{j}");
                }
            }
            let (_, y0, _, y1) = bbox(&l);
            let mid = -((y0 + y1) / 2.0);
            assert!((mid - AXIS * em).abs() <= 1.0, "{px}: arrow centre {mid} px above the baseline, the axis is {}", AXIS * em);
        }
    }

    /// at a fractional screen scale the symbol is drawn in screen pixels, with the same advance in layout pixels
    #[test]
    fn scale_changes_the_pixels_not_the_advance() {
        let em = 14.0;
        for c in ALL {
            let a = raster(c, em, 1.0, false).unwrap();
            let b = raster(c, em, 1.5, false).unwrap();
            assert!(b.w > a.w && b.h > a.h, "{c}: no bigger at 1.5");
            assert!(advance(c, em) > 0);
        }
        assert!(raster('a', em, 1.0, false).is_none());
    }

    /// a drawn sheet for looking at: SYMBOLS_PNG=path cargo test -p neri-px symbol_sheet
    #[test]
    fn symbol_sheet() {
        let Ok(path) = std::env::var("SYMBOLS_PNG") else { return };
        let sizes = [12, 14, 16, 20, 30];
        let k = 6;
        let (cw, rh) = (40, 40);
        let (w, h) = (ALL.len() as i32 * cw * k, sizes.len() as i32 * rh * k * 2);
        let mut im = image::RgbaImage::from_pixel(w as u32, h as u32, image::Rgba([0x16, 0x18, 0x20, 255]));
        for (row, px) in sizes.iter().enumerate() {
            for (col, c) in ALL.iter().enumerate() {
                for (bi, bold) in [false, true].into_iter().enumerate() {
                    let em = *px as f32 * 0.875;
                    let ink = raster(*c, em, 1.0, bold).unwrap();
                    let (ox, oy) = (col as i32 * cw + 8, (row as i32 * 2 + bi as i32) * rh + 28);
                    // the baseline and the axis, faint
                    for x in 0..cw * k {
                        for (yy, col2) in [(oy * k, [0x3a, 0x1c, 0x28]), ((oy - (AXIS * em).round() as i32) * k, [0x1c, 0x30, 0x3a])] {
                            im.put_pixel((col as i32 * cw * k + x) as u32, yy as u32, image::Rgba([col2[0], col2[1], col2[2], 255]));
                        }
                    }
                    for j in 0..ink.h {
                        for i in 0..ink.w {
                            let v = ink.cov[(j * ink.w + i) as usize] as u32;
                            for dy in 0..k {
                                for dx in 0..k {
                                    let (xp, yp) = (((ox + ink.left + i) * k + dx) as u32, ((oy + ink.top + j) * k + dy) as u32);
                                    let b = im.get_pixel(xp, yp).0;
                                    let m = |bg: u8| (bg as u32 + (0xe8u32.saturating_sub(bg as u32)) * v / 255) as u8;
                                    im.put_pixel(xp, yp, image::Rgba([m(b[0]), m(b[1]), m(b[2]), 255]));
                                }
                            }
                        }
                    }
                }
            }
        }
        im.save(path).unwrap();
    }
}
