// Neri's name and mark: the geometric ivory wordmark (letters from the traced logo, three round dots in red, olive and blue).
// The mark stands where the jellyfish used to be: the lock screen, the first-run wizard, the wallpaper corner, fastfetch.
// It is drawn here, not loaded: the letter outlines are polygons in logo units (wordmark_data.rs, from the logo vector file),
// filled with exact horizontal coverage and 8 sub-rows per pixel, the dots are circles with a one-pixel soft edge, so it is
// sharp at any size and takes colours from the theme.

use crate::gfx::{Img, C};
use crate::ui::{Action, Ui};

/// the name of the desktop on screen. Commands, folders and packages stay neri: modules, updates and configs of those who came from neri hang on them
pub const NAME: &str = "Neri";

/// Neri version. The package version (CARGO_PKG_VERSION, VERSION) stays the neri one Neri stands on: update, rollback and module compatibility depend on it, and it must not become 0.1
pub const VERSION: &str = "0.1.0";

/// the logo box in logo units: the red dot's left edge to the blue dot's right edge, the blue dot's top to the red dot's bottom
const BOX: (f32, f32, f32, f32) = (248.8, 226.5, 1527.0, 641.3);
/// the dots: centre x, centre y, radius (red, olive, blue)
const DOTS: [(f32, f32, f32); 3] = [(348.0, 542.1, 99.2), (836.1, 415.2, 57.3), (1453.3, 300.4, 73.9)];
/// the brand colours of the dots
pub const RED: C = C::hex(0xbe2c36);
pub const OLIVE: C = C::hex(0x909552);
pub const BLUE: C = C::hex(0x32667d);
/// the ivory of the letters
pub const IVORY: C = C::hex(0xf7eac9);
/// the letters on a light surface
pub const INK: C = C::hex(0x141114);

/// width of the mark for a height (the logo is 3.08 : 1)
pub fn wordmark_size(h: i32) -> (i32, i32) {
    let h = h.max(8);
    (((BOX.2 - BOX.0) / (BOX.3 - BOX.1) * h as f32).round() as i32, h)
}

/// the letters and the dots for a surface: ivory letters on a dark one, ink on a light one; the dots keep the brand colours
pub fn colours(bg: C) -> (C, [C; 3]) {
    let (r, g, b) = bg.rgbf();
    let light = 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.55;
    (if light { INK } else { IVORY }, [RED, OLIVE, BLUE])
}

/// coverage of the letters (0..1) in a w×h box, row by row
fn letters(w: i32, h: i32) -> Vec<f32> {
    use crate::wordmark_data::{LOOPS, PTS};
    const SS: i32 = 8;
    let k = h as f32 / (BOX.3 - BOX.1);
    let mut loops: Vec<&[(i16, i16)]> = vec![];
    let mut at = 0;
    for n in LOOPS {
        loops.push(&PTS[at..at + n]);
        at += n;
    }
    let mut cov = vec![0f32; (w * h) as usize];
    let mut xs: Vec<f32> = vec![];
    for j in 0..h {
        for s in 0..SS {
            let y = BOX.1 + (j as f32 + (s as f32 + 0.5) / SS as f32) / k;
            xs.clear();
            for l in &loops {
                for i in 0..l.len() {
                    let (a, b) = (l[i], l[(i + 1) % l.len()]);
                    let (ay, by) = (a.1 as f32, b.1 as f32);
                    if (ay <= y) != (by <= y) {
                        let t = (y - ay) / (by - ay);
                        xs.push((a.0 as f32 + t * (b.0 as f32 - a.0 as f32) - BOX.0) * k);
                    }
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.as_chunks::<2>().0 {
                let (x0, x1) = (pair[0].clamp(0.0, w as f32), pair[1].clamp(0.0, w as f32));
                let (i0, i1) = (x0.floor() as i32, (x1.ceil() as i32).min(w));
                for i in i0..i1 {
                    let c = (x1.min(i as f32 + 1.0) - x0.max(i as f32)).max(0.0);
                    cov[(j * w + i) as usize] += c / SS as f32;
                }
            }
        }
    }
    cov
}

/// the mark as a picture (premultiplied ARGB) of height `h`, in the given colours
pub fn render(h: i32, letter: C, dots: [C; 3]) -> Img {
    let (w, h) = wordmark_size(h);
    let k = h as f32 / (BOX.3 - BOX.1);
    let cov = letters(w, h);
    let mut px = vec![0u32; (w * h) as usize];
    let (lr, lg, lb) = letter.rgbf();
    for j in 0..h {
        for i in 0..w {
            let a = cov[(j * w + i) as usize].min(1.0);
            let (mut r, mut g, mut b, mut al) = (lr * a, lg * a, lb * a, a);
            for (n, &(cx, cy, rad)) in DOTS.iter().enumerate() {
                let (px_, py_) = ((i as f32 + 0.5) / k + BOX.0, (j as f32 + 0.5) / k + BOX.1);
                let d = ((px_ - cx).powi(2) + (py_ - cy).powi(2)).sqrt() * k;
                let c = (rad * k - d + 0.5).clamp(0.0, 1.0);
                if c > 0.0 {
                    let (dr, dg, db) = dots[n].rgbf();
                    r = dr * c + r * (1.0 - c);
                    g = dg * c + g * (1.0 - c);
                    b = db * c + b * (1.0 - c);
                    al = c + al * (1.0 - c);
                }
            }
            let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
            px[(j * w + i) as usize] = q(al) << 24 | q(r) << 16 | q(g) << 8 | q(b);
        }
    }
    Img { w, h, px }
}

/// coverage of the whole mark (letters and dots as one silhouette, 0..255) fitted by width into a w×h box and centred: fastfetch and icon recolouring
pub fn mask(w: i32, h: i32) -> Vec<u8> {
    let (mw, mh) = wordmark_size((w as f32 * (BOX.3 - BOX.1) / (BOX.2 - BOX.0)).round() as i32);
    let (mw, mh) = if mh > h { wordmark_size(h) } else { (mw, mh) };
    let img = render(mh, C::hex(0xffffff), [C::hex(0xffffff); 3]);
    let mut out = vec![0u8; (w.max(0) * h.max(0)) as usize];
    let (x0, y0) = ((w - mw) / 2, (h - mh) / 2);
    for j in 0..img.h {
        for i in 0..img.w {
            let (x, y) = (x0 + i, y0 + j);
            if x >= 0 && y >= 0 && x < w && y < h {
                out[(y * w + x) as usize] = (img.px[(j * img.w + i) as usize] >> 24) as u8;
            }
        }
    }
    out
}

type Cached = ((i32, [u32; 4]), Img);

thread_local! {
    static CACHE: std::cell::RefCell<Option<Cached>> = const { std::cell::RefCell::new(None) };
}

/// draw the mark with its top left at (x, y), `h` tall; `fade` 1.0 is full colour. Returns the width. On a surface bigger than the layout
/// (a scaled buffer) the picture is made in buffer pixels, so the edge stays sharp
pub fn wordmark<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, h: i32, fade: f32) -> i32 {
    let (letter, dots) = colours(ui.t.bg);
    let s = ui.cv.s.max(1.0);
    let hd = (h as f32 * s).round() as i32;
    let key = (hd, [letter.0, dots[0].0, dots[1].0, dots[2].0]);
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().map(|m| m.0) != Some(key) {
            *c = Some((key, render(hd, letter, dots)));
        }
        let (_, img) = c.as_ref().expect("just filled");
        ui.cv.image_px(img, x, y, fade);
    });
    wordmark_size(h).0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the silhouette is the wordmark: solid in the n's stem, the red dot's centre, empty above the red dot and in the corners
    #[test]
    fn the_mark_is_the_wordmark() {
        let (w, h) = (308, 100);
        let m = mask(w, h);
        let at = |x: f32, y: f32| m[((y * h as f32 / 415.0) as i32 * w + (x * w as f32 / 1278.0) as i32) as usize];
        let (ox, oy) = (248.8, 226.5);
        assert_eq!(at(10.0, 10.0), 0, "the top left corner is empty");
        assert_eq!(at(1270.0, 400.0), 255, "the i is solid at the bottom right");
        assert_eq!(at(348.0 - ox, 542.0 - oy), 255, "the red dot is solid");
        assert_eq!(at(450.0 - ox, 300.0 - oy), 255, "the n is solid");
        assert!(at(836.0 - ox, 415.0 - oy) > 200, "the olive dot is solid");
    }

    /// the size keeps the logo's proportions; the colours follow the surface
    #[test]
    fn size_and_colours() {
        let (w, h) = wordmark_size(100);
        assert_eq!(h, 100);
        assert!((305..=311).contains(&w), "{w}");
        assert_eq!(colours(C::hex(0x101018)).0, IVORY);
        assert_eq!(colours(C::hex(0xf4f4f0)).0, INK);
    }
}
