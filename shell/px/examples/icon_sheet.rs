// Icon sheets of an icon theme, rendered with the shell's own SVG path (neri_px::icons::svg), for looking at:
//   cargo run --release -p neri-px --example icon_sheet -- sheet THEME_DIR CONTEXT SIZE dark|light OUT.png
//   cargo run --release -p neri-px --example icon_sheet -- zoom THEME_DIR OUT.png dark|light NAME...
// `zoom` draws each name at 16, 20, 24 and 32 px (scales 1.0, 1.25, 1.5, 2.0 of a 16 px icon), each enlarged 4x with nearest
// neighbour so every pixel can be seen. The names of a sheet are printed in drawing order.
use image::{Rgba, RgbaImage};
use std::path::PathBuf;

fn bg(mode: &str) -> [u8; 3] {
    match mode {
        "light" => [0xf1, 0xf2, 0xf5],
        "bright" => [0xff, 0xff, 0xff],
        "mid" => [0x80, 0x80, 0x80],
        "dim" => [0x40, 0x44, 0x50],
        _ => [0x16, 0x18, 0x20],
    }
}

/// the background of a mode at a pixel: flat colours, or "busy": a loud made-up wallpaper (stripes and blobs from dark to bright)
fn bgpx(mode: &str, x: i32, y: i32) -> [u8; 3] {
    if mode != "busy" {
        return bg(mode);
    }
    let t = ((x * 7 + y * 3) / 13 + (x / 9 ^ y / 11)) as u32;
    let v = (t.wrapping_mul(2654435761) >> 24) as u8;
    let hue: [[u8; 3]; 6] = [[0xd8, 0x50, 0x30], [0x30, 0x90, 0x60], [0x40, 0x50, 0xc0], [0xe0, 0xd0, 0x70], [0x70, 0x70, 0x70], [0x20, 0x20, 0x30]];
    let c = hue[((x / 24 + y / 20) as usize) % 6];
    [c[0].saturating_add(v / 4).min(255), c[1].saturating_add(v / 4).min(255), c[2].saturating_add(v / 4).min(255)]
}

fn paint(mode: &str, w: u32, h: u32) -> RgbaImage {
    let mut im = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let b = bgpx(mode, x as i32, y as i32);
            im.put_pixel(x, y, Rgba([b[0], b[1], b[2], 255]));
        }
    }
    im
}

fn sub() -> String {
    std::env::var("ICON_SUB").unwrap_or_else(|_| "scalable".into())
}

fn put(out: &mut RgbaImage, img: &neri_px::gfx::Img, x: i32, y: i32, k: i32, _b: [u8; 3]) {
    for yy in 0..img.h {
        for xx in 0..img.w {
            let p = img.px[(yy * img.w + xx) as usize];
            let a = (p >> 24) as f32 / 255.0;
            // the canvas is premultiplied: colour + background * (1 - alpha)
            for dy in 0..k {
                for dx in 0..k {
                    let (ox, oy) = (x + xx * k + dx, y + yy * k + dy);
                    if ox >= 0 && oy >= 0 && (ox as u32) < out.width() && (oy as u32) < out.height() {
                        let b = out.get_pixel(ox as u32, oy as u32).0;
                        let c = |sh: u32, bb: u8| ((((p >> sh) & 255) as f32) + bb as f32 * (1.0 - a)).min(255.0) as u8;
                        out.put_pixel(ox as u32, oy as u32, Rgba([c(16, b[0]), c(8, b[1]), c(0, b[2]), 255]));
                    }
                }
            }
        }
    }
}

fn load(dir: &str, name: &str, size: i32) -> Option<neri_px::gfx::Img> {
    for ctx in ["places", "mimetypes", "devices", "apps", "emblems"] {
        let p = PathBuf::from(dir).join(sub()).join(ctx).join(format!("{name}.svg"));
        if let Ok(d) = std::fs::read(&p) {
            return neri_px::icons::svg(&d, size);
        }
    }
    None
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("sheet") => {
            let (dir, ctx, size, mode, out) = (&a[1], &a[2], a[3].parse::<i32>().unwrap(), &a[4], &a[5]);
            let mut names: Vec<String> = std::fs::read_dir(PathBuf::from(dir).join(sub()).join(ctx)).unwrap().flatten().filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().into_owned())).collect();
            names.sort();
            let cols = 12;
            let cell = size + size / 2;
            let rows = names.len().div_ceil(cols);
            let b = bg(mode);
            let mut im = paint(mode, (cols as i32 * cell + cell / 2) as u32, (rows as i32 * cell + cell / 2) as u32);
            for (i, n) in names.iter().enumerate() {
                if let Some(img) = load(dir, n, size) {
                    put(&mut im, &img, cell / 2 + (i % cols) as i32 * cell, cell / 2 + (i / cols) as i32 * cell, 1, b);
                }
                println!("{i}: {n}");
            }
            im.save(out).unwrap();
        }
        Some("zoom") => {
            let (dir, out, mode) = (&a[1], &a[2], &a[3]);
            let names = &a[4..];
            let b = bg(mode);
            let w = 4 * (16 + 20 + 24 + 32) + 5 * 16;
            let h = names.len() as i32 * (4 * 32 + 16) + 16;
            let mut im = paint(mode, w as u32, h as u32);
            for (r, n) in names.iter().enumerate() {
                let mut x = 16;
                for s in [16, 20, 24, 32] {
                    if let Some(img) = load(dir, n, s) {
                        put(&mut im, &img, x, 16 + r as i32 * (4 * 32 + 16) + (32 - s) * 2, 4, b);
                    }
                    x += 4 * s + 16;
                }
            }
            im.save(out).unwrap();
        }
        _ => eprintln!("sheet THEME CONTEXT SIZE dark|light OUT | zoom THEME OUT dark|light NAME..."),
    }
}
