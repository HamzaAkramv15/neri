// The wallpaper accent picker as it was before the OKLab engine (k-means in sRGB, HSV scoring), kept for A/B comparison only (test builds): git 3cbce82.
use crate::gfx::C;
use image::RgbaImage;

pub fn dominant(i: &RgbaImage, scheme: &str) -> Option<u32> {
    const K: usize = 16;
    let px: Vec<[f32; 3]> = i.pixels().map(|p| [p.0[0] as f32 / 255.0, p.0[1] as f32 / 255.0, p.0[2] as f32 / 255.0]).collect();
    if px.len() < K {
        return None;
    }
    // начальные центры — по яркости, ровными долями: без случайности, один и тот же ответ на одну картинку
    let lum = |c: &[f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let mut order: Vec<usize> = (0..px.len()).collect();
    order.sort_by(|&a, &b| lum(&px[a]).total_cmp(&lum(&px[b])));
    let mut cen: Vec<[f32; 3]> = (0..K).map(|k| px[order[(k * 2 + 1) * px.len() / (K * 2)]]).collect();
    let mut count = vec![0usize; K];
    for _ in 0..10 {
        let mut sum = [[0f32; 3]; K];
        count = vec![0; K];
        for p in &px {
            let k = (0..K).min_by(|&a, &b| dist2(p, &cen[a]).total_cmp(&dist2(p, &cen[b]))).unwrap_or(0);
            count[k] += 1;
            for c in 0..3 {
                sum[k][c] += p[c];
            }
        }
        for k in 0..K {
            if count[k] > 0 {
                cen[k] = sum[k].map(|v| v / count[k] as f32);
            }
        }
    }
    // как схема взвешивает насыщенность: «яркая» тянется к самому насыщенному цвету
    let se = if scheme == "vibrant" { 2.0 } else { 1.2 };
    let total = px.len() as f32;
    let hsv_of = |c: &[f32; 3]| {
        let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        (hue(c[0], c[1], c[2], mx, mn) / 360.0, if mx > 0.0 { (mx - mn) / mx } else { 0.0 }, mx)
    };
    // два прохода: сначала настоящие цвета, потом (для бледных картинок, вроде фото) мягче
    for (min_s, min_v, floor) in [(0.16f32, 0.16f32, 0.05f32), (0.08, 0.2, 0.0)] {
        let mut groups: Vec<(f32, f32, f32, f32)> = vec![]; // вес, тон (0..1), насыщенность, яркость
        let mut mass = 0f32;
        for k in 0..K {
            let (h, s, v) = hsv_of(&cen[k]);
            let p = count[k] as f32 / total;
            if p == 0.0 || v < min_v {
                continue;
            }
            if s >= 0.25 && v >= 0.3 {
                mass += p;
            }
            let mut w = p.powf(0.65) * s.powf(se) * (0.35 + 0.65 * v) * if s < min_s { floor } else { 1.0 };
            if s > 0.45 && v > 0.6 {
                w *= 1.15;
            }
            groups.push((w, h, s, v));
        }
        let Some(&(best, h0, ..)) = groups.iter().max_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
        // настоящих цветов мало (почти серая картинка): на первом проходе ничего не берём, на втором — тоже
        if best <= 0.0 || (min_s > 0.1 && mass < 0.05) {
            continue;
        }
        if min_s <= 0.1 && !groups.iter().any(|g| g.2 >= 0.1) {
            return None;
        }
        let (mut wsum, mut hx, mut hy, mut ss, mut vs) = (0f32, 0f32, 0f32, 0f32, 0f32);
        for &(w, h, s, v) in &groups {
            let d = (h - h0).abs();
            if d.min(1.0 - d) <= 0.06 {
                wsum += w;
                hx += (h * std::f32::consts::TAU).cos() * w;
                hy += (h * std::f32::consts::TAU).sin() * w;
                ss += s * w;
                vs += v * w;
            }
        }
        let h = hy.atan2(hx).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 360.0;
        let (s0, v0) = (ss / wsum, vs / wsum);
        let (s, v) = match scheme {
            "vibrant" => (s0.clamp(0.8, 1.0), v0.clamp(0.85, 0.96)),
            "content" => (s0.clamp(0.3, 0.95), v0.clamp(0.6, 0.95)),
            "muted" => (s0.clamp(0.22, 0.38), v0.clamp(0.66, 0.82)),
            "mono" => (0.06, v0.clamp(0.7, 0.85)),
            _ => (s0.clamp(0.5, 0.85), v0.clamp(0.74, 0.95)),
        };
        return Some(hsv(h, s, v));
    }
    None
}

fn dist2(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

pub fn hue(r: f32, g: f32, b: f32, mx: f32, mn: f32) -> f32 {
    let d = (mx - mn).max(1e-6);
    let h = if mx == r { (g - b) / d } else if mx == g { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
    (h * 60.0).rem_euclid(360.0)
}

fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    C::from_f(r + v - c, g + v - c, b + v - c).0 & 0xffffff
}

