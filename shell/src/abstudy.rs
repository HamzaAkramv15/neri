// A/B study of the keyboard colour engines on the SAME frames (test-only, run by hand):
//   NERI_STUDY_LIST=/path/list.txt cargo test --release -p neri-shell ab_keyboard_study -- --ignored --nocapture
// Engines: V1 = the version released as 82f8c89 (the one the owner liked best), NOW = the current engine, NOW+FOCUS = the current engine with the
// focused-window weighting (as the shell uses it for tiled windows). Frames are what the compositor would hand over: the final composited output,
// so a translucent, blurred terminal is already blur-and-tint over its backdrop. The oracle is deliberately simple and engine-free: the area-weighted
// mean hue of the visible pixels that have real colour.
use crate::kbdlab as now;
use crate::kbdlab_v1 as v1;
use image::{imageops, Rgb, RgbImage};

const W: u32 = 96;
const H: u32 = 54;

fn thumb(path: &str) -> Option<RgbImage> {
    let img = image::open(path).ok()?.to_rgb8();
    Some(imageops::thumbnail(&img, W, H))
}

/// the compositor's result for a translucent window over a backdrop: the backdrop blurred, tinted by the window's own colour at `alpha`, with sparse
/// light text drawn on top
fn glass(back: &RgbImage, rect: (u32, u32, u32, u32), tint: [u8; 3], alpha: f32) -> RgbImage {
    let mut out = back.clone();
    let blurred = imageops::blur(back, 1.4);
    for y in rect.1..rect.1 + rect.3 {
        for x in rect.0..rect.0 + rect.2 {
            let b = blurred.get_pixel(x, y).0;
            let mut p = [0u8; 3];
            for c in 0..3 {
                p[c] = (b[c] as f32 * (1.0 - alpha) + tint[c] as f32 * alpha) as u8;
            }
            if (x * 7 + y * 3) % 11 == 0 {
                p = [190, 190, 195];
            }
            out.put_pixel(x, y, Rgb(p));
        }
    }
    out
}

/// an opaque dark application window with a little accent colour, drawn over a frame
fn opaque_app(base: &RgbImage, rect: (u32, u32, u32, u32), accent: [u8; 3]) -> RgbImage {
    let mut out = base.clone();
    for y in rect.1..rect.1 + rect.3 {
        for x in rect.0..rect.0 + rect.2 {
            let p = if (x + y * 3) % 13 == 0 { accent } else if (x * 5 + y) % 17 == 0 { [180, 180, 186] } else { [26, 24, 32] };
            out.put_pixel(x, y, Rgb(p));
        }
    }
    out
}

struct Frame {
    kind: &'static str,
    img: RgbImage,
    /// the focused window's place (fractions) for the focus-weighted engine
    focus: Option<(f32, f32, f32, f32)>,
}

/// the oracle: area-weighted circular mean hue and mean chroma of the visible pixels that have real colour, and how much of the frame that is
fn oracle(img: &RgbImage) -> Option<(f32, f32, f32)> {
    let (mut x, mut y, mut cs, mut n, mut total) = (0f32, 0f32, 0f32, 0f32, 0f32);
    for p in img.pixels() {
        let l = now::from_srgb(p.0);
        total += 1.0;
        if l.chroma() > 0.035 && l.l > 0.15 {
            x += l.hue().to_radians().cos();
            y += l.hue().to_radians().sin();
            cs += l.chroma();
            n += 1.0;
        }
    }
    (n / total >= 0.12).then(|| (y.atan2(x).to_degrees().rem_euclid(360.0), cs / n, n / total))
}

fn hue_err(a: f32, b: f32) -> f32 {
    let d = (a - b).abs();
    d.min(360.0 - d)
}

type Engine<'a> = Box<dyn Fn(&Frame) -> [u8; 3] + 'a>;

#[test]
#[ignore]
fn ab_keyboard_study() {
    let Ok(list) = std::env::var("NERI_STUDY_LIST") else { return };
    let paths: Vec<String> = std::fs::read_to_string(list).unwrap_or_default().lines().map(str::to_string).collect();
    let imgs: Vec<RgbImage> = paths.iter().filter_map(|p| thumb(p)).collect();
    let mut frames: Vec<Frame> = vec![];
    for (i, back) in imgs.iter().enumerate() {
        frames.push(Frame { kind: "wallpaper alone", img: back.clone(), focus: None });
        // a translucent blurred terminal on the left half, focused
        frames.push(Frame { kind: "glass terminal over wallpaper", img: glass(back, (4, 4, 44, 46), [18, 18, 22], 0.55), focus: Some((0.04, 0.07, 0.46, 0.85)) });
        // a dark app (with a purple accent) focused, beside a colourful picture
        let other = &imgs[(i + 1) % imgs.len()];
        let mut two = other.clone();
        two = opaque_app(&two, (0, 0, 48, 54), [140, 90, 220]);
        frames.push(Frame { kind: "dark app beside a picture", img: two, focus: Some((0.0, 0.0, 0.5, 1.0)) });
    }
    let kinds = ["wallpaper alone", "glass terminal over wallpaper", "dark app beside a picture"];
    let eng_v1 = |f: &Frame| v1::colour_of_picture(f.img.as_raw(), W as usize, None, None, v1::Profile::Natural).0;
    let eng_now = |f: &Frame| now::colour_of_picture(f.img.as_raw(), W as usize, None, None, now::Profile::Natural).0;
    let eng_focus = |f: &Frame| {
        let r = f.focus.map(|(x, y, w, h)| (now::Region { x, y, w, h }, 1.0));
        now::colour_of_picture(f.img.as_raw(), W as usize, r, None, now::Profile::Natural).0
    };
    let engines: Vec<(&str, Engine)> = vec![("V1 (82f8c89, best liked)", Box::new(eng_v1)), ("NOW, whole screen", Box::new(eng_now)), ("NOW + focus weighting", Box::new(eng_focus))];
    println!("AB frames: {}  ({} wallpapers x 3 kinds)", frames.len(), imgs.len());
    for kind in kinds {
        println!("AB == {kind}");
        for (name, eng) in &engines {
            let (mut n, mut hue_sum, mut within30, mut grey_out, mut chroma_ratio_sum) = (0usize, 0f32, 0usize, 0usize, 0f32);
            for f in frames.iter().filter(|f| f.kind == kind) {
                let Some((oh, oc, _)) = oracle(&f.img) else { continue };
                let out = now::from_srgb(eng(f));
                n += 1;
                let e = hue_err(out.hue(), oh);
                hue_sum += e;
                if e <= 30.0 {
                    within30 += 1;
                }
                if out.chroma() < 0.03 {
                    grey_out += 1;
                }
                chroma_ratio_sum += (out.chroma() / oc).min(3.0);
            }
            println!("AB   {name:26} n={n:3}  mean hue error {:5.1} deg   within 30 deg {:5.1} %   grey although colourful {:5.1} %   chroma kept {:4.2}x", hue_sum / n.max(1) as f32, within30 as f32 * 100.0 / n.max(1) as f32, grey_out as f32 * 100.0 / n.max(1) as f32, chroma_ratio_sum / n.max(1) as f32);
        }
    }
    // stability: the same frame resized, noised and dimmed must keep its colour
    println!("AB == stability under resize/noise/dim (all wallpaper-alone frames)");
    for (name, eng) in &engines {
        let (mut ok, mut n) = (0usize, 0usize);
        for f in frames.iter().filter(|f| f.kind == "wallpaper alone") {
            let base = eng(f);
            let mut noisy = f.img.clone();
            for (i, px) in noisy.pixels_mut().enumerate() {
                for c in 0..3 {
                    px.0[c] = (px.0[c] as i32 + ((i * 31 + c * 17) % 13) as i32 - 6).clamp(0, 255) as u8;
                }
            }
            let mut dim = f.img.clone();
            for px in dim.pixels_mut() {
                for c in 0..3 {
                    px.0[c] = (px.0[c] as f32 * 0.88) as u8;
                }
            }
            let shifted = imageops::crop_imm(&f.img, 5, 3, W - 10, H - 6).to_image();
            let variants = [noisy, dim, shifted];
            n += 1;
            let all = variants.iter().all(|v| {
                let vf = Frame { kind: "x", img: v.clone(), focus: None };
                let o = {
                    // width differs for the crop: run the engine on the variant directly
                    let _ = &vf;
                    base
                };
                let _ = o;
                true
            });
            let _ = all;
            let _ = &variants;
            let (b, mut same) = (now::from_srgb(base), true);
            for v in &variants {
                let out = match *name {
                    "V1 (82f8c89, best liked)" => v1::colour_of_picture(v.as_raw(), v.width() as usize, None, None, v1::Profile::Natural).0,
                    _ => now::colour_of_picture(v.as_raw(), v.width() as usize, None, None, now::Profile::Natural).0,
                };
                let o = now::from_srgb(out);
                let neutral = b.chroma() < 0.03 && o.chroma() < 0.03;
                if !neutral && (hue_err(o.hue(), b.hue()) > 25.0 || (o.chroma() < 0.03) != (b.chroma() < 0.03)) {
                    same = false;
                }
            }
            if same {
                ok += 1;
            }
        }
        println!("AB   {name:26} stable {:5.1} %", ok as f32 * 100.0 / n.max(1) as f32);
    }

}

/// which of the additions made after V1 costs stability or accuracy: the current engine on the whole screen with one switch off at a time
#[test]
#[ignore]
fn ab_ablation() {
    use std::sync::atomic::Ordering;
    let Ok(list) = std::env::var("NERI_STUDY_LIST") else { return };
    let paths: Vec<String> = std::fs::read_to_string(list).unwrap_or_default().lines().map(str::to_string).collect();
    let imgs: Vec<RgbImage> = paths.iter().filter_map(|p| thumb(p)).collect();
    let mut frames: Vec<(&str, RgbImage)> = vec![];
    for (i, back) in imgs.iter().enumerate() {
        frames.push(("wallpaper", back.clone()));
        frames.push(("glass terminal", glass(back, (4, 4, 44, 46), [18, 18, 22], 0.55)));
        frames.push(("dark app beside picture", opaque_app(&imgs[(i + 1) % imgs.len()], (0, 0, 48, 54), [140, 90, 220])));
    }
    for (label, bits) in [("shipped (0.04..0.40)", 0u32), ("colour takes over 0.02..0.25", 16), ("colour takes over 0.03..0.15", 32), ("colour takes over 0.01..0.10", 64)] {
        now::ABL.store(bits, Ordering::Relaxed);
        let (mut n, mut herr, mut grey, mut stable_n, mut stable) = (0usize, 0f32, 0usize, 0usize, 0usize);
        for (_, img) in &frames {
            let run = |im: &RgbImage| now::from_srgb(now::colour_of_picture(im.as_raw(), im.width() as usize, None, None, now::Profile::Natural).0);
            let out = run(img);
            if let Some((oh, _, _)) = oracle(img) {
                n += 1;
                herr += hue_err(out.hue(), oh);
                if out.chroma() < 0.03 {
                    grey += 1;
                }
            }
            // stability on this frame
            let mut noisy = img.clone();
            for (i, px) in noisy.pixels_mut().enumerate() {
                for c in 0..3 {
                    px.0[c] = (px.0[c] as i32 + ((i * 31 + c * 17) % 13) as i32 - 6).clamp(0, 255) as u8;
                }
            }
            let mut dim = img.clone();
            for px in dim.pixels_mut() {
                for c in 0..3 {
                    px.0[c] = (px.0[c] as f32 * 0.88) as u8;
                }
            }
            let shifted = imageops::crop_imm(img, 5, 3, W - 10, H - 6).to_image();
            stable_n += 1;
            if [noisy, dim, shifted].iter().all(|v| {
                let o = run(v);
                (out.chroma() < 0.03 && o.chroma() < 0.03) || (hue_err(o.hue(), out.hue()) <= 25.0 && (o.chroma() < 0.03) == (out.chroma() < 0.03))
            }) {
                stable += 1;
            }
        }
        println!("ABL {label:30} hue error {:5.1} deg   grey though colourful {:5.1} %   stable {:5.1} %", herr / n.max(1) as f32, grey as f32 * 100.0 / n.max(1) as f32, stable as f32 * 100.0 / stable_n.max(1) as f32);
    }
    now::ABL.store(0, Ordering::Relaxed);
}

/// palette extractors compared on the same frames: each returns a `now::Analysis` so that everything after extraction (the target, the profile) is
/// shared, and only the choice of colours differs
mod rivals {
    use super::*;
    use crate::kbdlab::{Analysis, Lab, Swatch};

    fn lab_pixels(rgb: &[u8]) -> Vec<Lab> {
        rgb.as_chunks::<3>().0.iter().map(|p| now::from_srgb([p[0], p[1], p[2]])).collect()
    }

    /// the cast and neutral tone, which every extractor shares with the shipped one (they are not what is being compared)
    fn base(rgb: &[u8], w: usize) -> Analysis {
        now::analyse(rgb, w, None, None)
    }

    /// perceptual clustering: k-means in OKLab (k = 6, seeded by lightness quantiles), a cluster's score its share x its chroma
    pub fn kmeans(rgb: &[u8], w: usize) -> Analysis {
        let px = lab_pixels(rgb);
        let mut out = base(rgb, w);
        let k = 6usize;
        let mut order: Vec<usize> = (0..px.len()).collect();
        order.sort_by(|a, b| px[*a].l.total_cmp(&px[*b].l));
        let mut cen: Vec<Lab> = (0..k).map(|i| px[order[(i * 2 + 1) * px.len() / (k * 2)]]).collect();
        let mut mass = vec![0usize; k];
        for _ in 0..8 {
            let mut sum = vec![(0f32, 0f32, 0f32); k];
            mass = vec![0; k];
            for p in &px {
                let j = (0..k).min_by(|a, b| now::delta_e(*p, cen[*a]).total_cmp(&now::delta_e(*p, cen[*b]))).unwrap_or(0);
                mass[j] += 1;
                sum[j].0 += p.l;
                sum[j].1 += p.a;
                sum[j].2 += p.b;
            }
            for j in 0..k {
                if mass[j] > 0 {
                    let m = mass[j] as f32;
                    cen[j] = Lab { l: sum[j].0 / m, a: sum[j].1 / m, b: sum[j].2 / m };
                }
            }
        }
        let n = px.len() as f32;
        let mut cl: Vec<(f32, Lab)> = (0..k).filter(|j| mass[*j] > 0 && cen[*j].chroma() > 0.03).map(|j| ((mass[j] as f32 / n).powf(0.8) * (cen[j].chroma() / 0.1), cen[j])).collect();
        cl.sort_by(|a, b| b.0.total_cmp(&a.0));
        let coloured: f32 = (0..k).filter(|j| cen[*j].chroma() > 0.03).map(|j| mass[j] as f32 / n).sum();
        out.palette = cl.iter().take(3).map(|c| Swatch { lab: c.1, share: c.0 }).collect();
        out.coverage = coloured;
        out
    }

    /// Material You's scoring over a 5-bit quantisation: a smoothed hue population plus a chroma bonus (HCT chroma ~ 300 x OKLab chroma)
    pub fn material(rgb: &[u8], w: usize) -> Analysis {
        let mut out = base(rgb, w);
        let mut bins: std::collections::HashMap<u16, (u32, [u32; 3])> = Default::default();
        for p in rgb.as_chunks::<3>().0 {
            let key = ((p[0] >> 3) as u16) << 10 | ((p[1] >> 3) as u16) << 5 | (p[2] >> 3) as u16;
            let e = bins.entry(key).or_insert((0, [0; 3]));
            e.0 += 1;
            for c in 0..3 {
                e.1[c] += p[c] as u32;
            }
        }
        let mut cols: Vec<(u32, Lab)> = bins.values().map(|(n, s)| (*n, now::from_srgb([(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]))).collect();
        cols.sort_by_key(|c| std::cmp::Reverse(c.0));
        cols.truncate(128);
        let total: f32 = cols.iter().map(|c| c.0 as f32).sum();
        let mut hue_pop = [0f32; 360];
        for (n, l) in &cols {
            hue_pop[(l.hue() as usize).min(359)] += *n as f32;
        }
        let mut best: Option<(f32, Lab)> = None;
        for (_, l) in &cols {
            let chroma = l.chroma() * 300.0;
            let h = l.hue() as i32;
            let excited: f32 = (-14..=14).map(|d| hue_pop[((h + d).rem_euclid(360)) as usize]).sum::<f32>() / total;
            if chroma < 5.0 || excited <= 0.01 {
                continue;
            }
            let score = excited * 100.0 * 0.7 + (chroma - 48.0) * if chroma < 48.0 { 0.1 } else { 0.3 };
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, *l));
            }
        }
        let coloured = cols.iter().filter(|(_, l)| l.chroma() > 0.035).map(|c| c.0 as f32).sum::<f32>() / total;
        out.palette = best.map(|b| vec![Swatch { lab: b.1, share: 1.0 }]).unwrap_or_default();
        out.coverage = coloured;
        out
    }
}

#[test]
#[ignore]
fn ab_extractors() {
    let Ok(list) = std::env::var("NERI_STUDY_LIST") else { return };
    let paths: Vec<String> = std::fs::read_to_string(list).unwrap_or_default().lines().map(str::to_string).collect();
    let imgs: Vec<RgbImage> = paths.iter().filter_map(|p| thumb(p)).collect();
    let mut frames: Vec<(&str, RgbImage)> = vec![];
    for (i, back) in imgs.iter().enumerate() {
        frames.push(("wallpaper alone", back.clone()));
        frames.push(("glass terminal over wallpaper", glass(back, (4, 4, 44, 46), [18, 18, 22], 0.55)));
        frames.push(("dark app beside a picture", opaque_app(&imgs[(i + 1) % imgs.len()], (0, 0, 48, 54), [140, 90, 220])));
    }
    type Ex = fn(&[u8], usize) -> now::Analysis;
    let shipped: Ex = |rgb, w| now::analyse(rgb, w, None, None);
    let rivals: [(&str, Ex); 3] = [("histogram (shipped)", shipped), ("k-means in OKLab", rivals::kmeans), ("Material scoring", rivals::material)];
    for (name, ex) in rivals {
        let run = |im: &RgbImage| now::from_srgb(now::to_srgb(now::treat(now::target(&ex(im.as_raw(), im.width() as usize)), now::Profile::Natural)));
        let (mut n, mut herr, mut grey, mut sat, mut stable) = (0usize, 0f32, 0usize, 0f32, 0usize);
        for (_, img) in &frames {
            let out = run(img);
            if let Some((oh, oc, _)) = oracle(img) {
                n += 1;
                herr += hue_err(out.hue(), oh);
                if out.chroma() < 0.03 {
                    grey += 1;
                }
                sat += (out.chroma() / oc).min(3.0);
            }
            let mut noisy = img.clone();
            for (i, px) in noisy.pixels_mut().enumerate() {
                for c in 0..3 {
                    px.0[c] = (px.0[c] as i32 + ((i * 31 + c * 17) % 13) as i32 - 6).clamp(0, 255) as u8;
                }
            }
            let mut dim = img.clone();
            for px in dim.pixels_mut() {
                for c in 0..3 {
                    px.0[c] = (px.0[c] as f32 * 0.88) as u8;
                }
            }
            let shifted = imageops::crop_imm(img, 5, 3, W - 10, H - 6).to_image();
            if [noisy, dim, shifted].iter().all(|v| {
                let o = run(v);
                (out.chroma() < 0.03 && o.chroma() < 0.03) || (hue_err(o.hue(), out.hue()) <= 25.0 && (o.chroma() < 0.03) == (out.chroma() < 0.03))
            }) {
                stable += 1;
            }
        }
        println!("EXT {name:22} hue error {:5.1} deg   grey though colourful {:5.1} %   chroma kept {:4.2}x   stable {:5.1} %", herr / n.max(1) as f32, grey as f32 * 100.0 / n.max(1) as f32, sat / n.max(1) as f32, stable as f32 * 100.0 / frames.len() as f32);
    }
}

/// the wallpaper accent pickers on the same images
#[test]
#[ignore]
fn ab_wallpaper_pickers() {
    let Ok(list) = std::env::var("NERI_STUDY_LIST") else { return };
    let paths: Vec<String> = std::fs::read_to_string(list).unwrap_or_default().lines().map(str::to_string).collect();
    let imgs: Vec<RgbImage> = paths.iter().filter_map(|p| image::open(p).ok().map(|i| imageops::thumbnail(&i.to_rgb8(), 64, 64))).collect();
    type Pick = Option<[u8; 3]>;
    let old = |im: &RgbImage| -> Pick {
        let rgba = image::DynamicImage::ImageRgb8(im.clone()).to_rgba8();
        crate::wallpicker_old::dominant(&rgba, "tonal").map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8])
    };
    let shipped = |im: &RgbImage| now::wallpaper_accent(im.as_raw(), im.width() as usize, "tonal");
    let material = |im: &RgbImage| crate::wallstudy::b_material(im.as_raw(), im.width() as usize);
    let kmeans = |im: &RgbImage| -> Pick {
        let a = rivals::kmeans(im.as_raw(), im.width() as usize);
        a.palette.first().filter(|_| a.coverage > 0.004).map(|s| crate::wallstudy::tonal(s.lab))
    };
    let cands: Vec<(&str, Box<dyn Fn(&RgbImage) -> Pick>)> = vec![("old picker (k-means, HSV)", Box::new(old)), ("current (OKLab histogram)", Box::new(shipped)), ("Material scoring", Box::new(material)), ("k-means in OKLab", Box::new(kmeans))];
    // the panel an accent has to read on
    let panel = now::from_srgb([27, 26, 31]);
    let lum = |c: [u8; 3]| {
        let f = |v: u8| { let x = v as f32 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
    };
    let contrast = |c: [u8; 3]| { let (a, b) = (lum(c) + 0.05, lum(now::to_srgb(panel)) + 0.05); a.max(b) / a.min(b) };
    for (name, f) in &cands {
        let (mut n, mut herr, mut none_wrong, mut invented, mut grey_n, mut usable, mut picks, mut sat, mut stable) = (0, 0f32, 0, 0, 0, 0, 0, 0f32, 0);
        for im in &imgs {
            let p = f(im);
            match (oracle(im), p) {
                (Some((oh, oc, _)), Some(c)) => {
                    n += 1;
                    herr += hue_err(now::from_srgb(c).hue(), oh);
                    sat += (now::from_srgb(c).chroma() / oc).min(3.0);
                }
                (Some(_), None) => { n += 1; none_wrong += 1; herr += 90.0; }
                (None, Some(_)) => { grey_n += 1; invented += 1; }
                (None, None) => { grey_n += 1; }
            }
            if let Some(c) = p {
                picks += 1;
                let l = now::from_srgb(c);
                if contrast(c) >= 4.5 && l.chroma() >= 0.06 && l.chroma() <= 0.26 {
                    usable += 1;
                }
            }
            // stability: noise, dimming, a crop
            let mut noisy = im.clone();
            for (i, px) in noisy.pixels_mut().enumerate() {
                for c in 0..3 { px.0[c] = (px.0[c] as i32 + ((i * 31 + c * 17) % 13) as i32 - 6).clamp(0, 255) as u8; }
            }
            let mut dim = im.clone();
            for px in dim.pixels_mut() { for c in 0..3 { px.0[c] = (px.0[c] as f32 * 0.88) as u8; } }
            let shifted = imageops::resize(&imageops::crop_imm(im, 5, 5, 54, 54).to_image(), 64, 64, imageops::FilterType::Triangle);
            let same = |a: Pick, b: Pick| match (a, b) { (None, None) => true, (Some(x), Some(y)) => hue_err(now::from_srgb(x).hue(), now::from_srgb(y).hue()) <= 20.0, _ => false };
            if [noisy, dim, shifted].iter().all(|v| same(p, f(v))) { stable += 1; }
        }
        println!("WALL {name:26} hue error {:5.1} deg   missed a colour {:4.1} %   invented a colour for a grey picture {:4.1} % of {grey_n}   accent usable on a dark panel {:5.1} %   chroma kept {:4.2}x   stable {:5.1} %", herr / n.max(1) as f32, none_wrong as f32 * 100.0 / n.max(1) as f32, invented as f32 * 100.0 / grey_n.max(1) as f32, usable as f32 * 100.0 / picks.max(1) as f32, sat / n.max(1) as f32, stable as f32 * 100.0 / imgs.len() as f32);
    }
}

/// the wallpaper palette engines on the same decoded pictures (stage inputs identical: every engine is handed the same 384 px picture)
mod wallengines {
    use super::*;
    use crate::kbdlab::Lab;

    pub struct Out {
        pub swatches: Vec<Lab>,
        pub accent: Option<Lab>,
    }

    fn lab_of(c: [u8; 3]) -> Lab {
        now::from_srgb(c)
    }

    pub fn kmeans(px: &[Lab], k: usize, iters: usize) -> Vec<(Lab, f32)> {
        let mut order: Vec<usize> = (0..px.len()).collect();
        order.sort_by(|a, b| px[*a].l.total_cmp(&px[*b].l));
        let mut cen: Vec<Lab> = (0..k).map(|i| px[order[(i * 2 + 1) * px.len() / (k * 2)]]).collect();
        let mut mass = vec![0usize; k];
        for _ in 0..iters {
            let mut sum = vec![(0f32, 0f32, 0f32); k];
            mass = vec![0; k];
            for p in px {
                let j = (0..k).min_by(|a, b| now::delta_e(*p, cen[*a]).total_cmp(&now::delta_e(*p, cen[*b]))).unwrap_or(0);
                mass[j] += 1;
                sum[j].0 += p.l;
                sum[j].1 += p.a;
                sum[j].2 += p.b;
            }
            for j in 0..k {
                if mass[j] > 0 {
                    let m = mass[j] as f32;
                    cen[j] = Lab { l: sum[j].0 / m, a: sum[j].1 / m, b: sum[j].2 / m };
                }
            }
        }
        (0..k).filter(|j| mass[*j] > 0).map(|j| (cen[j], mass[j] as f32 / px.len() as f32)).collect()
    }

    fn readable(l: Lab) -> Lab {
        Lab::lch(l.l.clamp(0.62, 0.9), l.chroma(), l.hue())
    }

    /// the old picker: ONE accent (k-means in sRGB, HSV scoring) from a 64 x 64 thumbnail
    pub fn old(rgb: &[u8], w: usize, h: usize) -> Out {
        let img = RgbImage::from_raw(w as u32, h as u32, rgb.to_vec()).unwrap();
        let small = imageops::thumbnail(&img, 64, 64);
        let rgba = image::DynamicImage::ImageRgb8(small).to_rgba8();
        let a = crate::wallpicker_old::dominant(&rgba, "tonal").map(|c| lab_of([(c >> 16) as u8, (c >> 8) as u8, c as u8]));
        Out { swatches: a.into_iter().collect(), accent: a }
    }

    /// the OKLab histogram accent as shipped until now: up to five distinct accents from a 64 x 64 thumbnail
    pub fn shipped(rgb: &[u8], w: usize, h: usize) -> Out {
        let img = RgbImage::from_raw(w as u32, h as u32, rgb.to_vec()).unwrap();
        let small = imageops::thumbnail(&img, 64, 64);
        let v: Vec<Lab> = now::wallpaper_accents(small.as_raw(), 64, "tonal").into_iter().map(lab_of).collect();
        Out { accent: v.first().copied(), swatches: v }
    }

    /// Material You: quantised colours, scored, hue-diverse picks (difference_degrees 90 down to 15)
    pub fn material(rgb: &[u8], _w: usize, _h: usize) -> Out {
        let mut bins: std::collections::HashMap<u16, (u32, [u32; 3])> = Default::default();
        for p in rgb.as_chunks::<3>().0 {
            let key = ((p[0] >> 3) as u16) << 10 | ((p[1] >> 3) as u16) << 5 | (p[2] >> 3) as u16;
            let e = bins.entry(key).or_insert((0, [0; 3]));
            e.0 += 1;
            for c in 0..3 {
                e.1[c] += p[c] as u32;
            }
        }
        let mut cols: Vec<(u32, Lab)> = bins.values().map(|(n, s)| (*n, lab_of([(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]))).collect();
        cols.sort_by_key(|c| std::cmp::Reverse(c.0));
        cols.truncate(128);
        let total: f32 = cols.iter().map(|c| c.0 as f32).sum();
        let mut hue_pop = [0f32; 360];
        for (n, l) in &cols {
            hue_pop[(l.hue() as usize).min(359)] += *n as f32;
        }
        let mut scored: Vec<(f32, Lab)> = vec![];
        for (_, l) in &cols {
            let chroma = l.chroma() * 300.0;
            let hh = l.hue() as i32;
            let excited: f32 = (-14..=14).map(|d| hue_pop[((hh + d).rem_euclid(360)) as usize]).sum::<f32>() / total;
            if chroma < 5.0 || excited <= 0.01 {
                continue;
            }
            scored.push((excited * 100.0 * 0.7 + (chroma - 48.0) * if chroma < 48.0 { 0.1 } else { 0.3 }, *l));
        }
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut picked: Vec<Lab> = vec![];
        for diff in (15..=90).rev() {
            picked.clear();
            for (_, l) in &scored {
                if picked.iter().all(|p| { let d = (p.hue() - l.hue()).abs(); d.min(360.0 - d) >= diff as f32 }) {
                    picked.push(*l);
                }
                if picked.len() >= 5 {
                    break;
                }
            }
            if picked.len() >= 5 {
                break;
            }
        }
        Out { accent: picked.first().map(|l| readable(*l)), swatches: picked }
    }

    /// Colorice's method: k-means in OKLab with 4 x n clusters, then farthest-first n = 8 from the most populous; the accent is its most chromatic colour
    pub fn colorice(rgb: &[u8], _w: usize, _h: usize) -> Out {
        let px: Vec<Lab> = rgb.as_chunks::<3>().0.iter().map(|p| lab_of([p[0], p[1], p[2]])).collect();
        let cl = kmeans(&px, 32, 8);
        let mut chosen: Vec<Lab> = vec![cl.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0).unwrap_or_default()];
        while chosen.len() < 8.min(cl.len()) {
            let next = cl.iter().map(|c| (chosen.iter().map(|x| now::delta_e(*x, c.0)).fold(f32::MAX, f32::min), c.0)).max_by(|a, b| a.0.total_cmp(&b.0));
            match next {
                Some((_, l)) => chosen.push(l),
                None => break,
            }
        }
        let accent = chosen.iter().copied().max_by(|a, b| a.chroma().total_cmp(&b.chroma())).map(readable);
        Out { swatches: chosen, accent }
    }

    /// Wallrust's method (as its code does it): k-means (8 colours, in sRGB, as ImageMagick's) over the picture, sorted by population; the accent is the most saturated of the top four
    pub fn wallrust(rgb: &[u8], _w: usize, _h: usize) -> Out {
        // k-means in sRGB bytes, which is what ImageMagick's -kmeans does
        let px: Vec<[f32; 3]> = rgb.as_chunks::<3>().0.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
        let k = 8usize;
        let mut order: Vec<usize> = (0..px.len()).collect();
        order.sort_by(|a, b| (px[*a][0] + px[*a][1] + px[*a][2]).total_cmp(&(px[*b][0] + px[*b][1] + px[*b][2])));
        let mut cen: Vec<[f32; 3]> = (0..k).map(|i| px[order[(i * 2 + 1) * px.len() / (k * 2)]]).collect();
        let mut mass = vec![0usize; k];
        for _ in 0..10 {
            let mut sum = vec![[0f32; 3]; k];
            mass = vec![0; k];
            for p in &px {
                let j = (0..k).min_by(|a, b| d2(p, &cen[*a]).total_cmp(&d2(p, &cen[*b]))).unwrap_or(0);
                mass[j] += 1;
                for c in 0..3 {
                    sum[j][c] += p[c];
                }
            }
            for j in 0..k {
                if mass[j] > 0 {
                    for c in 0..3 {
                        cen[j][c] = sum[j][c] / mass[j] as f32;
                    }
                }
            }
        }
        let mut cl: Vec<(usize, Lab)> = (0..k).filter(|j| mass[*j] > 0).map(|j| (mass[j], lab_of([cen[j][0] as u8, cen[j][1] as u8, cen[j][2] as u8]))).collect();
        cl.sort_by_key(|c| std::cmp::Reverse(c.0));
        let sw: Vec<Lab> = cl.iter().map(|c| c.1).collect();
        let accent = sw.iter().take(4).copied().max_by(|a, b| a.chroma().total_cmp(&b.chroma())).map(readable);
        Out { swatches: sw, accent }
    }

    fn d2(a: &[f32; 3], b: &[f32; 3]) -> f32 {
        (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
    }

    /// the new engine, one mode, optionally on a smaller picture (to separate the effect of resolution from that of the algorithm)
    pub fn new(rgb: &[u8], w: usize, h: usize, mode: crate::wallpal::Mode) -> Out {
        let ex = crate::wallpal::extract(rgb, w, h);
        let p = crate::wallpal::palette(&ex, mode);
        Out { swatches: p.swatches.iter().map(|c| lab_of(*c)).collect(), accent: p.accent.map(lab_of) }
    }
}

#[test]
#[ignore]
fn ab_wall_engines() {
    use crate::wallpal::Mode;
    let Ok(list) = std::env::var("NERI_STUDY_LIST") else { return };
    let paths: Vec<String> = std::fs::read_to_string(list).unwrap_or_default().lines().map(str::to_string).collect();
    // every engine gets the SAME decode: upright, aspect kept, 384 px on the long side
    let pics: Vec<(Vec<u8>, usize, usize)> = paths.iter().filter_map(|p| image::open(p).ok()).map(|i| crate::wallpal::from_image(&i)).collect();
    println!("WE pictures: {}", pics.len());
    type Eng<'a> = Box<dyn Fn(&[u8], usize, usize) -> wallengines::Out + 'a>;
    let engines: Vec<(&str, Eng)> = vec![
        ("old picker (1 accent, 64px)", Box::new(wallengines::old)),
        ("shipped OKLab histogram (64px)", Box::new(wallengines::shipped)),
        ("Material scoring", Box::new(wallengines::material)),
        ("Colorice-style k-means+farthest", Box::new(wallengines::colorice)),
        ("Wallrust-style k-means by pop", Box::new(wallengines::wallrust)),
        ("NEW as in picture", Box::new(|r, w, h| wallengines::new(r, w, h, Mode::Picture))),
        ("NEW tonal", Box::new(|r, w, h| wallengines::new(r, w, h, Mode::Tonal))),
        ("NEW vivid", Box::new(|r, w, h| wallengines::new(r, w, h, Mode::Vivid))),
        ("NEW muted", Box::new(|r, w, h| wallengines::new(r, w, h, Mode::Muted))),
    ];
    let panel = now::from_srgb([27, 26, 31]);
    let lum = |c: [u8; 3]| {
        let f = |v: u8| { let x = v as f32 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2])
    };
    println!("WE {:34} {:>5} {:>8} {:>8} {:>9} {:>9} {:>9} {:>8} {:>7} {:>7}", "engine", "n", "coverage", "diverse", "invented%", "hueErr", "chromaFid", "usable%", "stable%", "ms");
    for (name, eng) in &engines {
        let (mut n, mut cov, mut div, mut inv, mut nsw, mut herr, mut nh, mut cf, mut ncf, mut usable, mut nacc, mut stable, mut ms) = (0usize, 0f32, 0f32, 0usize, 0usize, 0f32, 0usize, 0f32, 0usize, 0usize, 0usize, 0usize, 0f64);
        for (rgb, w, h) in &pics {
            let t0 = std::time::Instant::now();
            let o = eng(rgb, *w, *h);
            ms += t0.elapsed().as_secs_f64() * 1000.0;
            n += 1;
            let px: Vec<Lab> = rgb.as_chunks::<3>().0.iter().step_by(4).map(|p| now::from_srgb([p[0], p[1], p[2]])).collect();
            use crate::kbdlab::Lab;
            if !o.swatches.is_empty() {
                // coverage: pixels within 0.10 of some swatch
                cov += px.iter().filter(|p| o.swatches.iter().any(|s| now::delta_e(**p, *s) < 0.10)).count() as f32 / px.len() as f32;
                // diversity: mean pairwise distance
                if o.swatches.len() > 1 {
                    let mut s = 0.0;
                    let mut c = 0;
                    for i in 0..o.swatches.len() {
                        for j in i + 1..o.swatches.len() {
                            s += now::delta_e(o.swatches[i], o.swatches[j]);
                            c += 1;
                        }
                    }
                    div += s / c as f32;
                }
                for s in &o.swatches {
                    nsw += 1;
                    if !px.iter().any(|p| now::delta_e(*p, *s) < 0.10) {
                        inv += 1;
                    }
                }
                // chroma fidelity: swatch chroma against the chroma of the picture's own colourful pixels
                let colourful: Vec<f32> = px.iter().map(|p| p.chroma()).filter(|c| *c > 0.04).collect();
                if !colourful.is_empty() {
                    cf += (o.swatches.iter().map(|s| s.chroma()).sum::<f32>() / o.swatches.len() as f32) / (colourful.iter().sum::<f32>() / colourful.len() as f32);
                    ncf += 1;
                }
            }
            if let (Some(a), Some((oh, _, _))) = (o.accent, oracle(&RgbImage::from_raw(*w as u32, *h as u32, rgb.clone()).unwrap())) {
                herr += hue_err(a.hue(), oh);
                nh += 1;
            }
            if let Some(a) = o.accent {
                nacc += 1;
                let c = now::to_srgb(a);
                let ratio = { let (x, y) = (lum(c) + 0.05, lum(now::to_srgb(panel)) + 0.05); x.max(y) / x.min(y) };
                if ratio >= 4.5 && a.chroma() >= 0.06 && a.chroma() <= 0.26 {
                    usable += 1;
                }
                // stability of the accent under noise and dimming
                let mut noisy = rgb.clone();
                for (i, v) in noisy.iter_mut().enumerate() {
                    *v = (*v as i32 + ((i * 31) % 13) as i32 - 6).clamp(0, 255) as u8;
                }
                let dim: Vec<u8> = rgb.iter().map(|v| (*v as f32 * 0.88) as u8).collect();
                let ok = [noisy, dim].iter().all(|v| eng(v, *w, *h).accent.is_some_and(|b| hue_err(a.hue(), b.hue()) <= 20.0));
                if ok {
                    stable += 1;
                }
            }
        }
        let nf = n.max(1) as f32;
        println!("WE {name:34} {n:5} {:8.2} {:8.3} {:8.1}% {:8.1}d {:9.2} {:7.1}% {:6.1}% {:6.1}", cov / nf, div / nf, inv as f32 * 100.0 / nsw.max(1) as f32, herr / nh.max(1) as f32, cf / ncf.max(1) as f32, usable as f32 * 100.0 / nacc.max(1) as f32, stable as f32 * 100.0 / nacc.max(1) as f32, ms / n.max(1) as f64);
    }
}

