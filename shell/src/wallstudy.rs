// A study of wallpaper accent pickers (test-only, run by hand): NERI_STUDY_LIST=/path/list.txt cargo test --release -p neri-shell wall_picker_study -- --ignored --nocapture
// Candidates: A = the engine as shipped (kbdlab::wallpaper_accent), B = Material You's published scoring (quantised colours, a smoothed hue
// population, a chroma bonus), C = A's colours scored the Material way. Each is judged on ROBUSTNESS: does the pick survive a resize, a crop, noise
// and a dimming (hue within 20 degrees, or both give nothing)?

use crate::kbdlab::{from_srgb, to_srgb, Lab};

type Pick = Option<[u8; 3]>;

/// the scheme mapping of the shipped engine (tonal), so the candidates differ only in WHICH colour they choose
pub(crate) fn tonal(lab: Lab) -> [u8; 3] {
    to_srgb(Lab::lch(lab.l.clamp(0.70, 0.86), (lab.chroma() * 1.1).clamp(0.09, 0.16), lab.hue()))
}

fn a_shipped(rgb: &[u8], w: usize) -> Pick {
    crate::kbdlab::wallpaper_accent(rgb, w, "tonal")
}

/// Material You's Score, as published (material-color-utilities): hues are smoothed over +-14 degrees, a colour scores its hue's proportion
/// (x 0.7) plus a chroma bonus above the target chroma; HCT chroma is approximated as 300 x OKLab chroma
pub(crate) fn b_material(rgb: &[u8], _w: usize) -> Pick {
    let mut bins: std::collections::HashMap<u16, (u32, [u32; 3])> = Default::default();
    for p in rgb.chunks_exact(3) {
        let key = ((p[0] >> 3) as u16) << 10 | ((p[1] >> 3) as u16) << 5 | (p[2] >> 3) as u16;
        let e = bins.entry(key).or_insert((0, [0; 3]));
        e.0 += 1;
        for k in 0..3 {
            e.1[k] += p[k] as u32;
        }
    }
    let mut cols: Vec<(u32, Lab)> = bins.values().map(|(n, s)| (*n, from_srgb([(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8]))).collect();
    cols.sort_by_key(|c| std::cmp::Reverse(c.0));
    cols.truncate(128);
    let total: f32 = cols.iter().map(|c| c.0 as f32).sum();
    let mut hue_pop = [0f32; 360];
    for (n, lab) in &cols {
        hue_pop[(lab.hue() as usize).min(359)] += *n as f32;
    }
    let mut best: Option<(f32, Lab)> = None;
    for (_, lab) in &cols {
        let chroma = lab.chroma() * 300.0;
        let h = lab.hue() as i32;
        let excited: f32 = (-14..=14).map(|d| hue_pop[((h + d).rem_euclid(360)) as usize]).sum::<f32>() / total;
        if chroma < 5.0 || excited <= 0.01 {
            continue;
        }
        let weight = if chroma < 48.0 { 0.1 } else { 0.3 };
        let score = excited * 100.0 * 0.7 + (chroma - 48.0) * weight;
        if best.is_none_or(|b| score > b.0) {
            best = Some((score, *lab));
        }
    }
    best.map(|b| tonal(b.1))
}

/// A's colours (chroma-weighted palette, dark tints included), scored the Material way: smoothed hue proportion plus a chroma bonus
fn c_hybrid(rgb: &[u8], w: usize) -> Pick {
    let a = crate::kbdlab::analyse_n(rgb, w, None, None, 6, 0.03);
    let total: f32 = a.palette.iter().map(|s| s.share).sum();
    if a.palette.is_empty() || total <= 0.0 {
        return None;
    }
    let mut best: Option<(f32, Lab)> = None;
    for s in &a.palette {
        let chroma = s.lab.chroma() * 300.0;
        // the coloured share of this hue band and of its neighbours within 28 degrees
        let excited: f32 = a.palette.iter().map(|o| {
            let d = (o.lab.hue() - s.lab.hue()).abs();
            if d.min(360.0 - d) <= 28.0 { o.share } else { 0.0 }
        }).sum::<f32>() / total * a.coverage.min(1.0);
        if chroma < 5.0 || excited <= 0.01 {
            continue;
        }
        let weight = if chroma < 48.0 { 0.1 } else { 0.3 };
        let score = excited * 100.0 * 0.7 + (chroma - 48.0) * weight;
        if best.is_none_or(|b| score > b.0) {
            best = Some((score, s.lab));
        }
    }
    best.map(|b| tonal(b.1))
}

fn hue_diff(a: [u8; 3], b: [u8; 3]) -> f32 {
    let d = (from_srgb(a).hue() - from_srgb(b).hue()).abs();
    d.min(360.0 - d)
}

fn same(a: Pick, b: Pick) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => hue_diff(x, y) <= 20.0,
        _ => false,
    }
}

fn rgb_of(img: &image::RgbImage) -> Vec<u8> {
    img.as_raw().clone()
}

#[test]
#[ignore]
fn wall_picker_study() {
    let Ok(list) = std::env::var("NERI_STUDY_LIST") else { return };
    let paths: Vec<String> = std::fs::read_to_string(list).unwrap_or_default().lines().map(str::to_string).collect();
    let cands: [(&str, fn(&[u8], usize) -> Pick); 3] = [("A shipped", a_shipped), ("B material", b_material), ("C hybrid", c_hybrid)];
    let mut stable = [0usize; 3];
    let mut none = [0usize; 3];
    let mut n = 0usize;
    let mut rows = vec![];
    for p in &paths {
        let Ok(src) = image::open(p) else { continue };
        let src = src.to_rgb8();
        n += 1;
        let thumb = |im: &image::RgbImage, s: u32| image::imageops::thumbnail(im, s, s);
        let base = thumb(&src, 64);
        // perturbations: a smaller thumbnail, a centre crop, noise, a dimming
        let small = thumb(&src, 40);
        let (w, h) = src.dimensions();
        let crop = image::imageops::crop_imm(&src, w / 10, h / 10, w * 8 / 10, h * 8 / 10).to_image();
        let crop = thumb(&crop, 64);
        let mut noisy = base.clone();
        for (i, px) in noisy.pixels_mut().enumerate() {
            for c in 0..3 {
                let d = ((i * 31 + c * 17) % 13) as i32 - 6;
                px.0[c] = (px.0[c] as i32 + d).clamp(0, 255) as u8;
            }
        }
        let mut dim = base.clone();
        for px in dim.pixels_mut() {
            for c in 0..3 {
                px.0[c] = (px.0[c] as f32 * 0.88) as u8;
            }
        }
        let variants = [(&small, 40usize), (&crop, 64), (&noisy, 64), (&dim, 64)];
        let mut line = format!("{p}");
        for (ci, (name, f)) in cands.iter().enumerate() {
            let a = f(&rgb_of(&base), 64);
            if a.is_none() {
                none[ci] += 1;
            }
            let ok = variants.iter().all(|(v, w)| same(a, f(&rgb_of(v), *w)));
            if ok {
                stable[ci] += 1;
            }
            line += &format!("\t{name}:{}", a.map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).unwrap_or("none".into()));
        }
        rows.push(line);
    }
    println!("images: {n}");
    for (ci, (name, _)) in cands.iter().enumerate() {
        println!("{name:12} stable under resize+crop+noise+dim: {:5.1} %   gave none: {:5.1} %", stable[ci] as f32 * 100.0 / n as f32, none[ci] as f32 * 100.0 / n as f32);
    }
    let _ = std::fs::write(std::env::var("NERI_STUDY_OUT").unwrap_or("/tmp/wall-study.tsv".into()), rows.join("\n")); // ignore-ok: a developer study output
}

/// sweep the knobs of the shipped scoring: NERI_STUDY_LIST as above
#[test]
#[ignore]
fn wall_picker_sweep() {
    use crate::kbdlab::{wallpaper_accent_with, AccentTuning};
    let Ok(list) = std::env::var("NERI_STUDY_LIST") else { return };
    let paths: Vec<String> = std::fs::read_to_string(list).unwrap_or_default().lines().map(str::to_string).collect();
    // each image once, with its four perturbations, as packed rgb
    let mut set: Vec<(Vec<u8>, Vec<Vec<u8>>)> = vec![];
    for p in &paths {
        let Ok(src) = image::open(p) else { continue };
        let src = src.to_rgb8();
        let thumb = |im: &image::RgbImage, s: u32| image::imageops::thumbnail(im, s, s);
        let base = thumb(&src, 64);
        let (w, h) = src.dimensions();
        let crop = thumb(&image::imageops::crop_imm(&src, w / 10, h / 10, w * 8 / 10, h * 8 / 10).to_image(), 64);
        let mut noisy = base.clone();
        for (i, px) in noisy.pixels_mut().enumerate() {
            for c in 0..3 {
                px.0[c] = (px.0[c] as i32 + ((i * 31 + c * 17) % 13) as i32 - 6).clamp(0, 255) as u8;
            }
        }
        let mut dim = base.clone();
        for px in dim.pixels_mut() {
            for c in 0..3 {
                px.0[c] = (px.0[c] as f32 * 0.88) as u8;
            }
        }
        // the 40 px version is padded into a 64-wide picture's worth of rows by using its own width below: kept separate
        set.push((rgb_of(&base), vec![rgb_of(&crop), rgb_of(&noisy), rgb_of(&dim)]));
    }
    let mut results = vec![];
    for share_exp in [0.4f32, 0.5, 0.65, 0.8, 1.0] {
        for chroma_exp in [0.8f32, 1.2, 1.6, 2.0] {
            for light_pref in [0.0f32, 0.65] {
                let t = AccentTuning { share_exp, chroma_exp, light_pref };
                let ok = set.iter().filter(|(b, v)| {
                    let a = wallpaper_accent_with(b, 64, "tonal", t);
                    v.iter().all(|x| same(a, wallpaper_accent_with(x, 64, "tonal", t)))
                }).count();
                results.push((ok as f32 * 100.0 / set.len() as f32, t));
            }
        }
    }
    results.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (r, t) in results.iter().take(10) {
        println!("SWEEP {r:5.1} %  share^{} chroma^{} light_pref {}", t.share_exp, t.chroma_exp, t.light_pref);
    }
    let d = AccentTuning::default();
    let cur = results.iter().find(|(_, t)| t.share_exp == d.share_exp && t.chroma_exp == d.chroma_exp && t.light_pref == d.light_pref).map(|r| r.0).unwrap_or(0.0);
    println!("SWEEP shipped now: {cur:.1} %");
}

/// the keyboard's brightness behaviour over a corpus of pictures standing in for screens: for each profile, the spread of the lightness it would
/// send, how often it is nearly dark or glaring, and how well it follows the scene's brightness
#[test]
#[ignore]
fn kbd_brightness_study() {
    use crate::kbdlab::{analyse, target, treat, Profile};
    let Ok(list) = std::env::var("NERI_STUDY_LIST") else { return };
    let paths: Vec<String> = std::fs::read_to_string(list).unwrap_or_default().lines().map(str::to_string).collect();
    let mut scenes = vec![];
    for p in &paths {
        let Ok(src) = image::open(p) else { continue };
        let t = image::imageops::thumbnail(&src.to_rgb8(), 96, 54);
        scenes.push(analyse(&rgb_of(&t), 96, None, None));
    }
    let pearson = |x: &[f32], y: &[f32]| {
        let n = x.len() as f32;
        let (mx, my) = (x.iter().sum::<f32>() / n, y.iter().sum::<f32>() / n);
        let (mut sxy, mut sxx, mut syy) = (0f32, 0f32, 0f32);
        for (a, b) in x.iter().zip(y) {
            sxy += (a - mx) * (b - my);
            sxx += (a - mx).powi(2);
            syy += (b - my).powi(2);
        }
        sxy / (sxx * syy).sqrt().max(1e-9)
    };
    let scene_l: Vec<f32> = scenes.iter().map(|a| a.scene_l).collect();
    println!("BRIGHT scenes: {}  scene lightness p10/p50/p90: {:.2} {:.2} {:.2}", scenes.len(), q(&scene_l, 0.1), q(&scene_l, 0.5), q(&scene_l, 0.9));
    for (name, p) in [("accurate", Profile::Accurate), ("natural", Profile::Natural), ("vivid", Profile::Vivid), ("cinematic", Profile::Cinematic), ("subtle", Profile::Subtle)] {
        let out: Vec<f32> = scenes.iter().map(|a| treat(target(a), p).l).collect();
        let dim = out.iter().filter(|l| **l < 0.30).count() as f32 * 100.0 / out.len() as f32;
        let glare = out.iter().filter(|l| **l > 0.90).count() as f32 * 100.0 / out.len() as f32;
        println!("BRIGHT {name:10} out L p10/p50/p90 {:.2} {:.2} {:.2}   dim(<0.30) {dim:4.1} %   glaring(>0.90) {glare:4.1} %   follows the scene: r = {:.2}", q(&out, 0.1), q(&out, 0.5), q(&out, 0.9), pearson(&scene_l, &out));
    }
}

fn q(v: &[f32], p: f32) -> f32 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((s.len() - 1) as f32 * p) as usize]
}
