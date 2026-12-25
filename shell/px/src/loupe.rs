// The eyedropper's magnifier: which pixels of a frozen screen picture the loupe shows around the pointer, and how it is drawn. Pure on a picture
// (`Img`), so it is tested with synthetic pictures and never needs the live screen. The picture is in device pixels; the pointer is in the logical
// pixels of the surface, so `scale` (device pixels per logical pixel) maps one to the other.
// i18n: none (the caller passes the words)
// ui-ok: the loupe is the one place that draws screen pixels as colour

use crate::colour::{self, Rgb};
use crate::gfx::{Img, C, R};
use crate::ui::{Action, Ui};

/// cells across the loupe (odd: the middle one is the pixel that will be picked)
pub const CELLS: i32 = 15;
/// device pixels each cell is drawn as
const ZOOM: i32 = 10;

/// the device pixel under a logical point (clamped into the picture)
pub fn device_xy(img: &Img, scale: f32, lx: i32, ly: i32) -> (i32, i32) {
    let x = (lx as f32 * scale).floor() as i32;
    let y = (ly as f32 * scale).floor() as i32;
    (x.clamp(0, (img.w - 1).max(0)), y.clamp(0, (img.h - 1).max(0)))
}

/// the colour of the device pixel at (x, y), None outside the picture
pub fn at(img: &Img, x: i32, y: i32) -> Option<Rgb> {
    if x < 0 || y < 0 || x >= img.w || y >= img.h {
        return None;
    }
    let p = *img.px.get((y * img.w + x) as usize)?;
    Some([(p >> 16) as u8, (p >> 8) as u8, p as u8])
}

/// the picked colour for a logical point
pub fn pick(img: &Img, scale: f32, lx: i32, ly: i32) -> Option<Rgb> {
    let (x, y) = device_xy(img, scale, lx, ly);
    at(img, x, y)
}

/// the CELLS x CELLS block of device pixels around a logical point, row by row; None where the block runs off the picture
pub fn block(img: &Img, scale: f32, lx: i32, ly: i32) -> Vec<Option<Rgb>> {
    let (cx, cy) = device_xy(img, scale, lx, ly);
    let half = CELLS / 2;
    let mut v = Vec::with_capacity((CELLS * CELLS) as usize);
    for j in -half..=half {
        for i in -half..=half {
            v.push(at(img, cx + i, cy + j));
        }
    }
    v
}

/// where the loupe's top-left corner goes for a pointer at (px, py) in a surface of w x h: below and right of the pointer, flipped to the other
/// side near an edge, and always wholly inside
pub fn place(px: i32, py: i32, w: i32, h: i32, lw: i32, lh: i32, gap: i32) -> (i32, i32) {
    let x = if px + gap + lw <= w { px + gap } else { px - gap - lw };
    let y = if py + gap + lh <= h { py + gap } else { py - gap - lh };
    (x.clamp(0, (w - lw).max(0)), y.clamp(0, (h - lh).max(0)))
}

/// the loupe's size in logical pixels: the round magnifier, and under it the label pill
pub fn size() -> (i32, i32) {
    (CELLS * ZOOM + 2 * RING, CELLS * ZOOM + 2 * RING + GAP + LABEL_H)
}

const LABEL_H: i32 = 30;
const GAP: i32 = 8;
/// the rim round the magnifier
const RING: i32 = 3;

/// premultiplied pixel of an opaque colour with coverage k
fn px(c: Rgb, k: f32) -> u32 {
    let a = (255.0 * k).round();
    let m = |v: u8| (v as f32 * k).round() as u32;
    (a as u32) << 24 | m(c[0]) << 16 | m(c[1]) << 8 | m(c[2])
}

/// draw the loupe with its top-left at (x, y): the pixels magnified in a disc, the middle one framed, and under it a pill with the colour, its hex and `name`
pub fn draw<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, cells: &[Option<Rgb>], name: &str) {
    let t = ui.t;
    let d = CELLS * ZOOM;
    let disc = R::new(x + RING, y + RING, d, d);
    let rim = R::new(x, y, d + 2 * RING, d + 2 * RING);
    // the rim and a soft shadow under it
    ui.cv.rounded(R::new(rim.x - 1, rim.y + 2, rim.w + 2, rim.h + 2), (rim.w + 2) / 2, t.shade.alpha(0.30));
    ui.cv.rounded(rim, rim.w / 2, t.panel);
    ui.cv.round_ring(rim, rim.w / 2, 1, t.border);
    // the magnified pixels, clipped to the disc by per-pixel coverage
    let rf = d as f32 / 2.0;
    let mut img = Vec::with_capacity((d * d) as usize);
    for j in 0..d {
        for i in 0..d {
            let (dx, dy) = (i as f32 + 0.5 - rf, j as f32 + 0.5 - rf);
            let k = (rf - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            let (ci, cj) = (i / ZOOM, j / ZOOM);
            let c = cells.get((cj * CELLS + ci) as usize).copied().flatten();
            // a faint seam between the pixels, so each one reads as a pixel
            let seam = i % ZOOM == 0 || j % ZOOM == 0;
            let base = c.unwrap_or([(t.surface.0 >> 16) as u8, (t.surface.0 >> 8) as u8, t.surface.0 as u8]);
            let shade = if seam { 0.88 } else { 1.0 };
            let c = [(base[0] as f32 * shade) as u8, (base[1] as f32 * shade) as u8, (base[2] as f32 * shade) as u8];
            img.push(px(c, k));
        }
    }
    ui.cv.image_smooth(&img, d, d, disc);
    // the middle cell: a light frame over a dark one reads on any colour
    let mid = R::new(disc.x + (CELLS / 2) * ZOOM, disc.y + (CELLS / 2) * ZOOM, ZOOM, ZOOM);
    ui.cv.outline(R::new(mid.x - 1, mid.y - 1, mid.w + 2, mid.h + 2), t.shade, 1);
    ui.cv.outline(mid, t.text_hi, 1);
    // the pill: the colour, its hex and its name
    let cur = cells.get((CELLS * CELLS / 2) as usize).copied().flatten().unwrap_or([0, 0, 0]);
    let col = C(0xff00_0000 | (cur[0] as u32) << 16 | (cur[1] as u32) << 8 | cur[2] as u32);
    let label = format!("{}  {}", colour::hex([cur[0], cur[1], cur[2], 255]), name);
    let tw = ui.w(crate::font::PX, &label);
    let pw = (tw + 16 + 8 + 16 + 12).min(size().0.max(tw + 52));
    let pr = R::new(x + (rim.w - pw) / 2, y + rim.h + GAP, pw, LABEL_H);
    ui.cv.rounded(R::new(pr.x - 1, pr.y + 2, pr.w + 2, pr.h + 1), pr.h / 2, t.shade.alpha(0.30));
    ui.cv.rounded(pr, pr.h / 2, t.panel);
    ui.cv.round_ring(pr, pr.h / 2, 1, t.border);
    let chip = R::new(pr.x + 8, pr.y + (pr.h - 16) / 2, 16, 16);
    ui.cv.rounded(chip, 8, t.border);
    ui.cv.rounded(R::new(chip.x + 1, chip.y + 1, 14, 14), 7, col);
    ui.text_in(crate::font::PX, R::new(chip.right() + 8, pr.y, pr.w - 40, pr.h), &label, t.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a picture whose pixel (x, y) is colour (x, y, 7): every pixel is told apart
    fn pic(w: i32, h: i32) -> Img {
        Img { w, h, px: (0..w * h).map(|i| 0xff00_0000 | ((i % w) as u32) << 16 | ((i / w) as u32) << 8 | 7).collect() }
    }

    #[test]
    fn pick_reads_the_exact_pixel_at_scale_one() {
        let img = pic(40, 30);
        assert_eq!(pick(&img, 1.0, 12, 9), Some([12, 9, 7]));
        assert_eq!(pick(&img, 1.0, 0, 0), Some([0, 0, 0 + 7]));
    }

    #[test]
    fn pick_maps_logical_to_device_pixels_at_scale_two() {
        let img = pic(80, 60);
        // logical (12, 9) is device (24, 18): the top-left device pixel of that logical pixel
        assert_eq!(pick(&img, 2.0, 12, 9), Some([24, 18, 7]));
        assert_eq!(pick(&img, 1.5, 10, 10), Some([15, 15, 7]));
    }

    #[test]
    fn a_point_off_the_picture_is_clamped_not_lost() {
        let img = pic(40, 30);
        assert_eq!(pick(&img, 1.0, 500, 500), Some([39, 29, 7]));
        assert_eq!(pick(&img, 1.0, -5, -5), Some([0, 0, 7]));
    }

    #[test]
    fn the_block_is_centred_on_the_pixel_and_blank_past_the_edge() {
        let img = pic(40, 30);
        let b = block(&img, 1.0, 20, 15);
        assert_eq!(b.len(), (CELLS * CELLS) as usize);
        assert_eq!(b[(CELLS * CELLS / 2) as usize], Some([20, 15, 7]));
        assert_eq!(b[0], Some([13, 8, 7]));
        let corner = block(&img, 1.0, 0, 0);
        assert_eq!(corner[0], None);
        assert_eq!(corner[(CELLS * CELLS / 2) as usize], Some([0, 0, 7]));
    }

    #[test]
    fn the_loupe_flips_near_the_edges_and_stays_inside() {
        let (lw, lh) = size();
        assert_eq!(place(100, 100, 1920, 1080, lw, lh, 20), (120, 120));
        let (x, y) = place(1900, 1070, 1920, 1080, lw, lh, 20);
        assert!(x + lw <= 1920 && y + lh <= 1080 && x < 1900 && y < 1070);
        let (x, y) = place(5, 5, 100, 100, lw, lh, 20);
        assert!(x >= 0 && y >= 0);
    }
}
