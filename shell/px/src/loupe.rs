// The eyedropper's magnifier: which pixels of a frozen screen picture the loupe shows around the pointer, and how it is drawn. Pure on a picture
// (`Img`), so it is tested with synthetic pictures and never needs the live screen. The picture is in device pixels; the pointer is in the logical
// pixels of the surface, so `scale` (device pixels per logical pixel) maps one to the other.
// i18n: none (the caller passes the words)
// ui-ok: the loupe is the one place that draws screen pixels as colour

use crate::colour::{self, Rgb};
use crate::gfx::{BoxStyle, Img, C, R};
use crate::ui::{Action, Ui};

/// cells across the loupe (odd: the middle one is the pixel that will be picked)
pub const CELLS: i32 = 11;
/// device pixels each cell is drawn as
const ZOOM: i32 = 12;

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

/// the loupe's size in logical pixels: the zoomed block, and under it a label strip
pub fn size() -> (i32, i32) {
    (CELLS * ZOOM, CELLS * ZOOM + LABEL_H)
}

const LABEL_H: i32 = 28;

/// draw the loupe with its top-left at (x, y): the block of pixels, a frame around the middle one, and under it the colour, its hex and `name`
pub fn draw<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, cells: &[Option<Rgb>], name: &str) {
    let t = ui.t;
    let (w, h) = size();
    let all = R::new(x, y, w, h);
    ui.cv.pxbox(R::new(all.x - 3, all.y - 3, all.w + 6, all.h + 6), &BoxStyle { notch: 6, ..BoxStyle::new(t.panel, t.border) }.shadow(6));
    ui.cv.push_clip(R::new(x, y, w, CELLS * ZOOM));
    for (n, c) in cells.iter().enumerate() {
        let (i, j) = (n as i32 % CELLS, n as i32 / CELLS);
        let r = R::new(x + i * ZOOM, y + j * ZOOM, ZOOM, ZOOM);
        match c {
            Some(c) => ui.cv.fill(r, C(0xff00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)),
            None => ui.cv.fill(r, t.surface),
        }
    }
    ui.cv.pop_clip();
    // the middle cell: a light frame over a dark one reads on any colour
    let mid = R::new(x + (CELLS / 2) * ZOOM, y + (CELLS / 2) * ZOOM, ZOOM, ZOOM);
    ui.cv.outline(R::new(mid.x - 1, mid.y - 1, mid.w + 2, mid.h + 2), C(0xff00_0000), 1);
    ui.cv.outline(mid, C(0xffff_ffff), 1);
    let cur = cells.get((CELLS * CELLS / 2) as usize).copied().flatten().unwrap_or([0, 0, 0]);
    let strip = R::new(x, y + CELLS * ZOOM, w, LABEL_H);
    ui.cv.fill(strip, t.panel);
    let chip = R::new(strip.x + 8, strip.y + 6, 16, 16);
    ui.cv.pxbox(chip, &BoxStyle { notch: 3, ..BoxStyle::new(C(0xff00_0000 | (cur[0] as u32) << 16 | (cur[1] as u32) << 8 | cur[2] as u32), t.border) });
    let label = format!("{}  {}", colour::hex([cur[0], cur[1], cur[2], 255]), name);
    ui.text_in(crate::font::PX, R::new(chip.right() + 8, strip.y, strip.w - 40, strip.h), &label, t.text);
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
        assert_eq!(b[0], Some([15, 10, 7]));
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
