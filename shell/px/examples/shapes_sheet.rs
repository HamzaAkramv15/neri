// Contact sheet of every rounded shape kind, for looking at (and for the before/after of the shape work):
//   cargo run --release -p neri-px --example shapes_sheet -- OUT.png
// Rows: radii 2..32 on a 80x72 plate and discs of diameter 6..64. Columns: fill, ring, fill+ring, glass, on a dark and a light ground.
// The PNG is 1x; enlarge it with nearest neighbour (8x) to see every pixel.
use neri_px::gfx::{Canvas, C, R};

const RADII: [i32; 12] = [2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 32];
const DIAS: [i32; 16] = [6, 7, 8, 9, 10, 12, 13, 16, 17, 20, 24, 25, 32, 33, 48, 64];

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "shapes.png".into());
    let (cw, ch) = (96, 80);
    let kinds = 4;
    let grounds = [C(0xff1b1d27), C(0xffe9ebf0)];
    let (w, h) = (cw * kinds * 2, ch * (RADII.len() as i32) + 80 * 9);
    let mut buf = vec![0u32; (w * h) as usize];
    let mut cv = Canvas::new(&mut buf, w, h);
    for (g, ground) in grounds.iter().enumerate() {
        let gx = g as i32 * cw * kinds;
        cv.fill(R::new(gx, 0, cw * kinds, h), *ground);
        let ink = if g == 0 { C(0xffffffff) } else { C(0xff202433) };
        for (row, &rad) in RADII.iter().enumerate() {
            let y = row as i32 * ch;
            let plate = |k: i32| R::new(gx + k * cw + 8, y + 4, cw - 16, ch - 8);
            cv.rounded(plate(0), rad, ink.alpha(0.55));
            cv.round_outline(plate(1), rad, ink.alpha(0.9));
            let p = plate(2);
            cv.rounded(p, rad, ink.alpha(0.25));
            cv.round_outline(p, rad, ink.alpha(0.9));
            cv.glass(plate(3), rad, ink.alpha(0.2), ink.alpha(0.6), ink.alpha(0.3), 0);
        }
        // discs, left to right, wrapping into three bands
        for (i, &d) in DIAS.iter().enumerate() {
            let band = (i / 6) as i32;
            let (cx, cy) = (gx + 10 + (i % 6) as i32 * 62, RADII.len() as i32 * ch + band * 80 + 8);
            cv.rounded(R::new(cx, cy, d, d), d / 2, ink.alpha(0.9));
            let cy2 = cy + 3 * 80;
            cv.round_outline(R::new(cx, cy2, d, d), d / 2, ink.alpha(0.9));
            let cy3 = cy + 6 * 80;
            cv.rounded(R::new(cx, cy3, d, d), d / 2, ink.alpha(0.25));
            cv.round_outline(R::new(cx, cy3, d, d), d / 2, ink.alpha(0.9));
        }
    }
    let mut im = image::RgbaImage::new(w as u32, h as u32);
    for (i, p) in buf.iter().enumerate() {
        let a = (p >> 24) as u8;
        let _ = a;
        im.put_pixel((i as i32 % w) as u32, (i as i32 / w) as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]));
    }
    if let Err(e) = im.save(&out) {
        eprintln!("{out}: {e}");
        std::process::exit(1);
    }
}
