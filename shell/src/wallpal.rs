// The wallpaper palette engine: what colours a wallpaper has, which of them matter, and the palettes the modes make of them. It is separate from the
// keyboard's colour engine (kbdlab.rs, which it only borrows colour conversions from) on purpose: the keyboard has to follow a screen that changes ten
// times a second; this has to understand one picture well.
//
// The pipeline, each stage kept apart so that a bad colour can be traced to the stage that made it:
//
//   1. DECODE   the wallpaper itself (never a card thumbnail), upright, aspect kept, at most 384 px on the long side         -> `from_image`
//   2. EXTRACT  OKLab k-means (k = 12), seeded by farthest-first from the densest colour, run on every pixel, near duplicates
//               merged; each cluster keeps its share of the picture and its SPREAD (in how many of 8 x 6 regions it really
//               appears: a colour that fills one corner is not the picture's colour)                                       -> `extract`
//   3. RANK     Material's score (a smoothed hue population plus a chroma bonus, constants from material-color-utilities) times
//               a spread factor, so a colour that is everywhere outranks one that is only somewhere                          -> `rank`
//   4. PALETTE  one function per mode: As in picture keeps the actual colours, Tonal builds tonal palettes round a seed,
//               Vivid keeps the picture's real strong colours, Muted and Mono restrain them                                   -> `palette`
//   5. THEME    the palette's roles (accent, secondary, neutral tint) are what the desktop theme receives                      -> `Palette`
//
// Nothing in 2-4 depends on the theme, and nothing in 5 re-reads the picture.

use crate::kbdlab::{delta_e, from_srgb, mix, to_srgb, Lab};

/// the grid that decides how widespread a colour is
const GX: usize = 8;
const GY: usize = 6;
/// clusters made by the extraction
const K: usize = 12;
/// the long side of the analysed picture
pub const LONG_SIDE: u32 = 384;

/// one colour of the picture
#[derive(Clone, Copy, Debug)]
pub struct Cluster {
    pub lab: Lab,
    /// the part of the picture it covers, 0..1
    pub share: f32,
    /// the part of the picture's 8 x 6 regions where it is really present, 0..1
    pub spread: f32,
}

/// what stage 2 found
#[derive(Clone, Debug, Default)]
pub struct Extraction {
    /// biggest first
    pub clusters: Vec<Cluster>,
}

/// the analysed picture: decoded, upright (the caller's job), shrunk with its aspect kept
pub fn from_image(img: &image::DynamicImage) -> (Vec<u8>, usize, usize) {
    let (w, h) = (img.width().max(1), img.height().max(1));
    let k = (w.max(h) as f32 / LONG_SIDE as f32).max(1.0);
    let (nw, nh) = (((w as f32 / k).round() as u32).max(1), ((h as f32 / k).round() as u32).max(1));
    let small = if k > 1.0 { img.resize_exact(nw, nh, image::imageops::FilterType::Triangle) } else { img.clone() };
    let rgb = small.to_rgb8();
    (rgb.as_raw().clone(), rgb.width() as usize, rgb.height() as usize)
}

/// the visible part of a wallpaper that fills a screen of aspect `screen_aspect` (width / height): the centre crop, as the desktop will show it
pub fn visible_crop(rgb: &[u8], w: usize, h: usize, screen_aspect: f32) -> (Vec<u8>, usize, usize) {
    let pic = w as f32 / h as f32;
    let (cw, ch) = if pic > screen_aspect { (((h as f32 * screen_aspect).round() as usize).clamp(1, w), h) } else { (w, ((w as f32 / screen_aspect).round() as usize).clamp(1, h)) };
    let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
    let mut out = Vec::with_capacity(cw * ch * 3);
    for y in y0..y0 + ch {
        out.extend_from_slice(&rgb[(y * w + x0) * 3..(y * w + x0 + cw) * 3]);
    }
    (out, cw, ch)
}

fn chroma(l: Lab) -> f32 {
    l.a.hypot(l.b)
}

fn hue_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).abs();
    d.min(360.0 - d)
}

/// stage 2
pub fn extract(rgb: &[u8], w: usize, h: usize) -> Extraction {
    let n = rgb.len() / 3;
    if n == 0 || w == 0 {
        return Extraction { clusters: vec![] };
    }
    let px: Vec<Lab> = rgb.as_chunks::<3>().0.iter().map(|p| from_srgb([p[0], p[1], p[2]])).collect();
    let cell = |i: usize| ((i / w) * GY / h.max(1)).min(GY - 1) * GX + ((i % w) * GX / w).min(GX - 1);
    // seeding: the densest colour (a 16 x 16 x 16 histogram in OKLab), then farthest-first, with a lean towards colourful pixels so that a small vivid
    // area is not passed over for the tenth shade of the background
    let q = |l: Lab| (((l.l * 15.99) as usize) << 8) | ((((l.a + 0.4) / 0.8 * 15.99).clamp(0.0, 15.0) as usize) << 4) | (((l.b + 0.4) / 0.8 * 15.99).clamp(0.0, 15.0) as usize);
    let mut hist = vec![0u32; 4096];
    for p in &px {
        hist[q(*p).min(4095)] += 1;
    }
    let densest = hist.iter().enumerate().max_by_key(|(_, c)| **c).map(|(i, _)| i).unwrap_or(0);
    let sample: Vec<Lab> = px.iter().step_by((n / 4000).max(1)).copied().collect();
    let first = sample.iter().copied().min_by_key(|l| ((q(*l) as i64 - densest as i64).abs(), 0)).unwrap_or(sample[0]);
    let mut cen = vec![first];
    while cen.len() < K.min(sample.len()) {
        let best = sample
            .iter()
            .copied()
            .map(|s| {
                let d = cen.iter().map(|c| delta_e(s, *c)).fold(f32::MAX, f32::min);
                (d * (0.7 + 0.3 * (chroma(s) / 0.1).min(1.0)), s)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match best {
            Some((d, s)) if d > 0.02 => cen.push(s),
            _ => break,
        }
    }
    // Lloyd's iterations over every pixel
    let mut owner = vec![0u8; n];
    for _ in 0..10 {
        let mut sum = vec![(0f32, 0f32, 0f32, 0u32); cen.len()];
        for (i, p) in px.iter().enumerate() {
            let j = (0..cen.len()).min_by(|a, b| delta_e(*p, cen[*a]).total_cmp(&delta_e(*p, cen[*b]))).unwrap_or(0);
            owner[i] = j as u8;
            let s = &mut sum[j];
            s.0 += p.l;
            s.1 += p.a;
            s.2 += p.b;
            s.3 += 1;
        }
        for (j, s) in sum.iter().enumerate() {
            if s.3 > 0 {
                let m = s.3 as f32;
                cen[j] = Lab { l: s.0 / m, a: s.1 / m, b: s.2 / m };
            }
        }
    }
    // shares and spreads
    let mut count = vec![0u32; cen.len()];
    let mut cells = vec![[0u32; GX * GY]; cen.len()];
    let mut cell_n = [0u32; GX * GY];
    for i in 0..n {
        count[owner[i] as usize] += 1;
        cells[owner[i] as usize][cell(i)] += 1;
        cell_n[cell(i)] += 1;
    }
    let mut out: Vec<Cluster> = (0..cen.len())
        .filter(|j| count[*j] > 0)
        .map(|j| {
            let present = (0..GX * GY).filter(|c| cell_n[*c] > 0 && cells[j][*c] as f32 / cell_n[*c] as f32 >= 0.04).count();
            Cluster { lab: cen[j], share: count[j] as f32 / n as f32, spread: present as f32 / (GX * GY) as f32 }
        })
        .collect();
    // near duplicates are one colour (k-means splits a big smooth area into shades the eye does not tell apart)
    out.sort_by(|a, b| b.share.total_cmp(&a.share));
    let mut merged: Vec<Cluster> = vec![];
    for c in out {
        if let Some(m) = merged.iter_mut().find(|m| delta_e(m.lab, c.lab) < 0.035) {
            let t = m.share + c.share;
            m.lab = mix(m.lab, c.lab, c.share / t);
            m.share = t;
            m.spread = m.spread.max(c.spread);
        } else {
            merged.push(c);
        }
    }
    merged.sort_by(|a, b| b.share.total_cmp(&a.share));
    Extraction { clusters: merged }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// stage 3: the clusters worth being a theme's colour, best first. The structure is Material's score (a hue's population smoothed over +-14 degrees,
/// plus a bonus for chroma above 48 HCT units, ~0.16 in OKLab; constants from material-color-utilities), with three changes a desktop needs:
///   * the population is taken to the power 0.65, so a wide area does not simply win (a small vivid cloud beats a wide dull sky: a regression kept from
///     the earlier picker);
///   * the score is multiplied by how colourful the colour is ((chroma / 0.12) to the power 1.5): a dull colour cannot lead a desktop however big;
///   * a colour that is nearly black cannot lead it either (a navy background is the picture's biggest colour and a poor accent): lightness 0.15..0.45
///     takes the factor from 0.35 to 1, and a colour that is spread through the picture counts for more than one in a corner.
pub fn rank(ex: &Extraction) -> Vec<(f32, Cluster)> {
    let usable: Vec<&Cluster> = ex.clusters.iter().filter(|c| chroma(c.lab) * 300.0 >= 5.0).collect();
    let mut out = vec![];
    for c in &usable {
        let excited: f32 = usable.iter().filter(|o| hue_gap(o.lab.hue(), c.lab.hue()) <= 14.5).map(|o| o.share).sum();
        if excited <= 0.01 {
            continue;
        }
        let ch = chroma(c.lab) * 300.0;
        let score = excited.powf(0.65) * 100.0 * 0.7 + (ch - 48.0) * if ch < 48.0 { 0.1 } else { 0.3 };
        let colourful = (chroma(c.lab) / 0.12).clamp(0.2, 1.8).powf(1.5);
        let light = 0.35 + 0.65 * smoothstep(0.15, 0.45, c.lab.l);
        out.push((score.max(0.0) * colourful * light * (0.6 + 0.4 * c.spread), **c));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out
}

/// the modes: the keys are those of the `wallScheme` setting
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// "content": As in picture: the picture's own colours
    Picture,
    /// "tonal": tonal palettes round a seed from the picture
    Tonal,
    /// "vibrant": Vivid: the picture's strong colours, richer
    Vivid,
    /// "muted": the same colours, restrained
    Muted,
    /// "mono": one hue, almost no colour
    Mono,
}

impl Mode {
    pub fn of(key: &str) -> Mode {
        match key {
            "content" => Mode::Picture,
            "vibrant" => Mode::Vivid,
            "muted" => Mode::Muted,
            "mono" => Mode::Mono,
            _ => Mode::Tonal,
        }
    }
}

/// stage 4's result: the swatches to show, and the roles the desktop theme takes
#[derive(Clone, Debug, Default)]
pub struct Palette {
    /// 5 to 8 colours that stand for the wallpaper in this mode, darkest first
    pub swatches: Vec<[u8; 3]>,
    /// the accent: the colour that leads the desktop; None when the picture has no colour worth leading with
    pub accent: Option<[u8; 3]>,
    /// the second colour of the desktop (focus, on-states): another colour of the picture, or a close relative of the accent
    pub secondary: Option<[u8; 3]>,
    /// the colour surfaces are tinted with: the picture's hue at a whisper of chroma
    pub neutral: Option<[u8; 3]>,
}

/// OKLab lightness for a CIE tone (0 black .. 100 white): OKLab's L is the cube root of luminance, the tone is the cube root of luminance plus an offset
fn tone(t: f32) -> f32 {
    ((t + 16.0) / 116.0).clamp(0.0, 1.0)
}

/// the picture's colours as a diverse, ordered set: farthest-first from the best, each at least `gap` away from the ones chosen
fn diverse(cs: &[(f32, Cluster)], n: usize, gap: f32) -> Vec<Cluster> {
    let mut out: Vec<Cluster> = vec![];
    for (_, c) in cs {
        if out.len() >= n {
            break;
        }
        if out.iter().all(|o| delta_e(o.lab, c.lab) >= gap) {
            out.push(*c);
        }
    }
    out
}

fn srgb(l: Lab) -> [u8; 3] {
    to_srgb(l)
}

/// stage 4
pub fn palette(ex: &Extraction, mode: Mode) -> Palette {
    if ex.clusters.is_empty() {
        return Palette::default();
    }
    let ranked = rank(ex);
    // every cluster as a candidate for the "picture" swatches: share, a lean to colour, spread
    let all: Vec<(f32, Cluster)> = {
        let mut v: Vec<(f32, Cluster)> = ex.clusters.iter().map(|c| (c.share.powf(0.7) * (0.45 + 0.55 * (chroma(c.lab) / 0.08).min(1.0)) * (0.7 + 0.3 * c.spread), *c)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v
    };
    let seeds = diverse(&ranked, 3, 0.08);
    let seed = seeds.first().copied();
    // the neutral: the seed's hue (else the picture's biggest colour's) at a whisper of chroma
    let hue_for_neutral = seed.map(|s| s.lab.hue()).unwrap_or_else(|| ex.clusters[0].lab.hue());
    let tinted = chroma(ex.clusters[0].lab) > 0.008 || seed.is_some();
    let neutral = tinted.then(|| srgb(Lab::lch(tone(10.0), 0.014, hue_for_neutral)));
    match mode {
        Mode::Picture => {
            let mut sw = diverse(&all, 8, 0.07);
            sw.sort_by(|a, b| a.lab.l.total_cmp(&b.lab.l));
            // the accent role must read as a colour on a dark panel: lightness at least 0.62 and chroma at least 0.06 (the swatches themselves are the
            // picture's own colours, untouched)
            let role = |l: Lab| srgb(Lab::lch(l.l.clamp(0.62, 0.92), chroma(l).max(0.06), l.hue()));
            let accent = seed.map(|s| role(s.lab));
            let secondary = seeds.get(1).map(|s| role(s.lab));
            Palette { swatches: sw.iter().map(|c| srgb(c.lab)).collect(), accent, secondary, neutral }
        }
        Mode::Tonal => {
            // a picture with no colour worth a seed: its tones are shown, but no accent is chosen for it (the desktop keeps the accent it had)
            let Some(s) = seed else {
                let mut p = mono(ex, neutral);
                p.accent = None;
                p.secondary = None;
                return p;
            };
            // Material's TonalSpot in OKLab terms: primary (the seed's hue), secondary the same hue, quiet; tertiary a related hue
            let (h, c) = (s.lab.hue(), chroma(s.lab).clamp(0.10, 0.16));
            let tertiary_hue = seeds.get(1).map(|t| t.lab.hue()).filter(|th| (40.0..=140.0).contains(&hue_gap(*th, h))).unwrap_or((h + 60.0) % 360.0);
            let roles = [
                Lab::lch(tone(30.0), c, h),         // primary container
                Lab::lch(tone(60.0), c, h),         // primary, mid
                Lab::lch(tone(80.0), c, h),         // primary
                Lab::lch(tone(80.0), 0.053, h),     // secondary
                Lab::lch(tone(80.0), 0.08, tertiary_hue), // tertiary
                Lab::lch(tone(30.0), 0.027, h),     // neutral variant
            ];
            Palette { swatches: roles.iter().map(|l| srgb(*l)).collect(), accent: Some(srgb(roles[2])), secondary: Some(srgb(Lab::lch(tone(80.0), 0.075, tertiary_hue))), neutral }
        }
        Mode::Vivid => {
            // the picture's REAL strong colours: chroma at least 0.10, ranked by chroma, share and spread; if there are none the picture is not
            // colourful and nothing is forced (no neon from a grey sky)
            let mut v: Vec<(f32, Cluster)> = ex.clusters.iter().filter(|c| chroma(c.lab) >= 0.10).map(|c| (chroma(c.lab).powf(1.3) * c.share.max(0.01).powf(0.5) * (0.5 + 0.5 * c.spread), *c)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            let sw = diverse(&v, 6, 0.09);
            if sw.is_empty() {
                // not a colourful picture: the faithful palette, a little richer, never beyond what is there
                let mut p = palette(ex, Mode::Picture);
                p.swatches.truncate(6);
                return p;
            }
            // richer, within reason: 12 % more chroma, never past 0.26, lightness where colour reads on a dark panel
            let rich = |l: Lab| srgb(Lab::lch(l.l.clamp(0.62, 0.86), (chroma(l) * 1.12).min(0.26), l.hue()));
            let mut swatches: Vec<[u8; 3]> = sw.iter().map(|c| rich(c.lab)).collect();
            // a palette of one colour is poor: it is filled with the picture's next most colourful REAL colours (at their own chroma, 12 % richer at most),
            // never with colours it does not have
            if swatches.len() < 5 {
                let mut rest: Vec<(f32, Cluster)> = ex.clusters.iter().filter(|c| chroma(c.lab) >= 0.045 && !sw.iter().any(|v| delta_e(v.lab, c.lab) < 0.07)).map(|c| (chroma(c.lab) * c.share.max(0.01).powf(0.4), *c)).collect();
                rest.sort_by(|a, b| b.0.total_cmp(&a.0));
                for (_, c) in rest {
                    if swatches.len() >= 6 {
                        break;
                    }
                    let l = Lab::lch(c.lab.l.clamp(0.5, 0.85), (chroma(c.lab) * 1.12).min(0.26), c.lab.hue());
                    if swatches.iter().all(|s| delta_e(from_srgb(*s), l) >= 0.06) {
                        swatches.push(srgb(l));
                    }
                }
            }
            swatches.sort_by_key(|c| (from_srgb(*c).l * 1000.0) as i32);
            let accent = rich(sw[0].lab);
            // the second colour: the next swatch that is a different hue from the accent
            let secondary = swatches.iter().rev().copied().find(|c| hue_gap(from_srgb(*c).hue(), from_srgb(accent).hue()) >= 25.0 && from_srgb(*c).chroma() >= 0.05);
            Palette { swatches, accent: Some(accent), secondary, neutral }
        }
        Mode::Muted => {
            // the same colours, restrained: chroma x 0.55, lightness drawn to the middle (Colorice: x 0.4 and halfway to 0.5; Material TonalSpot: HCT 36)
            let calm = |l: Lab| srgb(Lab::lch(0.5 * l.l + 0.36, chroma(l) * 0.55, l.hue()).clamp_l(0.45, 0.86));
            let mut sw = diverse(&all, 7, 0.06);
            sw.sort_by(|a, b| a.lab.l.total_cmp(&b.lab.l));
            Palette { swatches: sw.iter().map(|c| calm(c.lab)).collect(), accent: seed.map(|s| calm(s.lab)), secondary: seeds.get(1).map(|s| calm(s.lab)), neutral }
        }
        Mode::Mono => mono(ex, neutral),
    }
}

fn mono(ex: &Extraction, neutral: Option<[u8; 3]>) -> Palette {
    let h = ex.clusters[0].lab.hue();
    let sw: Vec<[u8; 3]> = [15.0, 30.0, 50.0, 70.0, 85.0].iter().map(|t| srgb(Lab::lch(tone(*t), 0.012, h))).collect();
    Palette { accent: Some(sw[3]), secondary: Some(sw[2]), swatches: sw, neutral }
}

trait ClampL {
    fn clamp_l(self, lo: f32, hi: f32) -> Lab;
}

impl ClampL for Lab {
    fn clamp_l(self, lo: f32, hi: f32) -> Lab {
        Lab::lch(self.l.clamp(lo, hi), chroma(self), self.hue())
    }
}

/// what the desktop theme takes from a wallpaper: the accent and, when the palette has one, a second colour
pub type Colours = (u32, Option<u32>);

fn pack(c: [u8; 3]) -> u32 {
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}

/// the colours a decoded, upright wallpaper gives in a scheme (the keys of `wallScheme`): the actual picture at up to 384 px, never a thumbnail
pub fn colours_of(img: &image::DynamicImage, scheme: &str) -> Option<Colours> {
    let (rgb, w, h) = from_image(img);
    let p = palette(&extract(&rgb, w, h), Mode::of(scheme));
    p.accent.map(|a| (pack(a), p.secondary.map(pack)))
}

/// the ten colour roles of the Orbit look (docs/DESIGN-TOKENS.md) from a wallpaper's palette: the accent and the second colour the engine chose give
/// the two leading hues; the roles themselves (neutral ground, text, status colours) are built and lifted to the readability floors by
/// `neri_px::tokens::Roles::from_seed`. None when the picture has no colour worth leading with (the desktop keeps the roles it had)
pub fn roles_of(p: &Palette, light: bool) -> Option<neri_px::tokens::Roles> {
    use neri_px::tokens::Roles;
    let seed = |c: [u8; 3]| Roles::seed_of(neri_px::gfx::C::hex(pack(c)));
    let first = seed(p.accent?);
    Some(Roles::from_seed(first, p.secondary.map(seed), light))
}

/// the palette of a card's picture (a deck thumbnail), in a scheme
pub fn palette_of_img(img: &crate::gfx::Img, scheme: &str) -> Palette {
    let step = (img.w.max(img.h) as u32).div_ceil(LONG_SIDE).max(1) as i32;
    let (w, h) = ((img.w + step - 1) / step, (img.h + step - 1) / step);
    let mut rgb = Vec::with_capacity((w * h * 3).max(0) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = img.px[((y * step).min(img.h - 1) * img.w + (x * step).min(img.w - 1)) as usize];
            rgb.extend([(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    palette(&extract(&rgb, w.max(1) as usize, h.max(1) as usize), Mode::of(scheme))
}

/// a colour the person picked among the swatches, made into an accent that reads on a dark panel (the hue and nearly the chroma kept)
pub fn accent_from_swatch(c: [u8; 3]) -> u32 {
    let l = from_srgb(c);
    pack(srgb(Lab::lch(l.l.clamp(0.62, 0.92), chroma(l).max(0.05), l.hue())))
}

pub fn pack_rgb(c: [u8; 3]) -> u32 {
    pack(c)
}

/// `neri-shell wall-palette FILE [--json] [--aspect 1.78]`: every stage of the engine for one wallpaper, as text (or JSON): the picture the algorithm
/// saw, its clusters with their shares and spreads, the ranking, and each mode's palette and roles. Nothing is written anywhere
pub fn probe(args: &[&str]) -> i32 {
    let Some(file) = args.iter().find(|a| !a.starts_with("--")).copied() else {
        eprintln!("usage: neri-shell wall-palette FILE [--json] [--aspect 1.78]   (aspect: analyse the part of the picture a screen of that width/height shows)");
        return 2;
    };
    let json = args.contains(&"--json");
    let aspect = args.iter().position(|a| *a == "--aspect").and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<f32>().ok());
    let path = std::path::Path::new(file);
    let img = match crate::wall::open_any(path) {
        Ok(i) => crate::wall::upright(i, crate::wall::orientation_of(path)),
        Err(e) => {
            eprintln!("wall-palette: {file}: {e}");
            return 1;
        }
    };
    let (orig_w, orig_h) = (img.width(), img.height());
    let (rgb, w, h) = from_image(&img);
    let (rgb, w, h) = match aspect {
        Some(a) => visible_crop(&rgb, w, h, a),
        None => (rgb, w, h),
    };
    let t0 = std::time::Instant::now();
    let ex = extract(&rgb, w, h);
    let took = t0.elapsed();
    let ranked = rank(&ex);
    let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
    let modes = [("content", Mode::Picture), ("tonal", Mode::Tonal), ("vibrant", Mode::Vivid), ("muted", Mode::Muted), ("mono", Mode::Mono)];
    if json {
        let clusters: Vec<serde_json::Value> = ex.clusters.iter().map(|c| serde_json::json!({"hex": hex(srgb(c.lab)), "share": c.share, "spread": c.spread, "L": c.lab.l, "C": chroma(c.lab), "h": c.lab.hue()})).collect();
        let mut pal = serde_json::Map::new();
        for (k, m) in modes {
            let p = palette(&ex, m);
            pal.insert(k.into(), serde_json::json!({"swatches": p.swatches.iter().map(|c| hex(*c)).collect::<Vec<_>>(), "accent": p.accent.map(hex), "secondary": p.secondary.map(hex), "neutral": p.neutral.map(hex)}));
        }
        println!("{}", serde_json::json!({"file": file, "original": [orig_w, orig_h], "analysed": [w, h], "ms": took.as_secs_f64() * 1000.0, "clusters": clusters, "ranked": ranked.iter().map(|(s, c)| serde_json::json!({"hex": hex(srgb(c.lab)), "score": s})).collect::<Vec<_>>(), "palettes": pal}));
        return 0;
    }
    println!("{file}");
    println!("original {orig_w}x{orig_h}; the algorithm saw {w}x{h} ({}), extracted in {:.1} ms", if aspect.is_some() { "the visible crop" } else { "the whole picture" }, took.as_secs_f64() * 1000.0);
    println!("clusters (stage 2): hex, share of the picture, spread over the 8x6 regions, lightness, chroma, hue");
    for c in &ex.clusters {
        println!("  {}  {:5.1} %  spread {:3.0} %   L {:.2}  C {:.3}  h {:3.0}", hex(srgb(c.lab)), c.share * 100.0, c.spread * 100.0, c.lab.l, chroma(c.lab), c.lab.hue());
    }
    println!("ranking (stage 3): the seeds, best first");
    for (s, c) in ranked.iter().take(5) {
        println!("  {}  score {s:6.1}", hex(srgb(c.lab)));
    }
    println!("palettes (stage 4) and the roles the theme gets (stage 5)");
    for (k, m) in modes {
        let p = palette(&ex, m);
        println!("  {k:8} {}", p.swatches.iter().map(|c| hex(*c)).collect::<Vec<_>>().join(" "));
        println!("           accent {}  secondary {}  neutral tint {}", p.accent.map(hex).unwrap_or("-".into()), p.secondary.map(hex).unwrap_or("-".into()), p.neutral.map(hex).unwrap_or("-".into()));
        // the ten roles of the Orbit look (docs/DESIGN-TOKENS.md), dark and light
        for light in [false, true] {
            if let Some(r) = roles_of(&p, light) {
                let h = |c: neri_px::gfx::C| c.hex_str();
                println!("           orbit {:5} bg {} surface {} accent {} accent2 {} text {} sub {} border {} ok {} warn {} err {}", if light { "light" } else { "dark" }, h(r.background), h(r.surface), h(r.accent), h(r.accent2), h(r.text), h(r.text_sub), h(r.border), h(r.success), h(r.warning), h(r.error));
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a picture from rectangles of colour: (share of the picture, colour), laid out as horizontal bands
    fn bands(parts: &[(f32, [u8; 3])], w: usize, h: usize) -> Vec<u8> {
        let mut out = vec![];
        for y in 0..h {
            let f = y as f32 / h as f32;
            let mut acc = 0.0;
            let mut c = parts[parts.len() - 1].1;
            for (s, col) in parts {
                acc += s;
                if f < acc {
                    c = *col;
                    break;
                }
            }
            for _ in 0..w {
                out.extend(c);
            }
        }
        out
    }

    fn hue(c: [u8; 3]) -> f32 {
        from_srgb(c).hue()
    }

    fn has_hue(sw: &[[u8; 3]], target: [u8; 3], tol: f32) -> bool {
        sw.iter().any(|c| hue_gap(hue(*c), hue(target)) <= tol && from_srgb(*c).chroma() > 0.04)
    }

    const NAVY: [u8; 3] = [10, 20, 60];
    const TURQ: [u8; 3] = [20, 190, 190];
    const GREEN: [u8; 3] = [50, 160, 70];
    const ORANGE: [u8; 3] = [240, 140, 30];

    fn island() -> Extraction {
        let img = bands(&[(0.35, NAVY), (0.30, TURQ), (0.20, GREEN), (0.15, ORANGE)], 96, 60);
        extract(&img, 96, 60)
    }

    #[test]
    fn as_in_picture_has_the_pictures_actual_colours_not_five_blues() {
        let p = palette(&island(), Mode::Picture);
        assert!(p.swatches.len() >= 4 && p.swatches.len() <= 8, "{:?}", p.swatches);
        for (name, c) in [("navy", NAVY), ("turquoise", TURQ), ("green", GREEN), ("orange", ORANGE)] {
            assert!(p.swatches.iter().any(|s| delta_e(from_srgb(*s), from_srgb(c)) < 0.08), "{name} is missing from {:?}", p.swatches);
        }
        // and nothing that is not in the picture: every swatch is close to a colour of the picture
        let ex = island();
        for s in &p.swatches {
            assert!(ex.clusters.iter().any(|c| delta_e(c.lab, from_srgb(*s)) < 0.05), "{s:?} was invented");
        }
    }

    #[test]
    fn the_seed_is_a_colour_the_picture_has_and_readable_on_a_dark_panel() {
        let p = palette(&island(), Mode::Picture);
        let a = from_srgb(p.accent.expect("an accent"));
        assert!(a.l >= 0.6, "readable: {a:?}");
        assert!(a.chroma() > 0.06, "a colour, not a grey: {a:?}");
        assert!([TURQ, GREEN, ORANGE].iter().any(|c| hue_gap(a.hue(), hue(*c)) < 25.0), "a picture hue: {a:?}");
    }

    #[test]
    fn tonal_builds_a_coordinated_palette_round_one_seed() {
        let p = palette(&island(), Mode::Tonal);
        assert_eq!(p.swatches.len(), 6);
        let seed = from_srgb(p.accent.unwrap());
        // primary tones share the seed's hue; the secondary is quiet; the tertiary is another hue
        let hues: Vec<f32> = p.swatches.iter().take(4).map(|c| from_srgb(*c).hue()).collect();
        assert!(hues.iter().all(|h| hue_gap(*h, seed.hue()) < 12.0), "{hues:?}");
        assert!(from_srgb(p.swatches[3]).chroma() < from_srgb(p.swatches[2]).chroma(), "the secondary is quieter than the primary");
        assert!(hue_gap(from_srgb(p.swatches[4]).hue(), seed.hue()) > 30.0, "the tertiary is a different hue");
        // tones go from dark to light
        assert!(from_srgb(p.swatches[0]).l < from_srgb(p.swatches[1]).l && from_srgb(p.swatches[1]).l < from_srgb(p.swatches[2]).l);
    }

    #[test]
    fn vivid_keeps_the_pictures_strong_colours_and_does_not_invent_neon() {
        let p = palette(&island(), Mode::Vivid);
        assert!(p.swatches.len() >= 3, "{:?}", p.swatches);
        // the picture's strong colours lead the palette; anything added after them is another real colour of the picture, never beyond 0.26
        assert!(p.swatches.iter().filter(|s| from_srgb(**s).chroma() >= 0.09).count() >= 3, "a vivid palette is colourful: {:?}", p.swatches);
        assert!(p.swatches.iter().all(|s| from_srgb(*s).chroma() <= 0.27), "no neon: {:?}", p.swatches);
        // a pastel picture is not forced into neon: its vivid palette is no stronger than the picture's colours allow
        let pastel = extract(&bands(&[(0.5, [235, 215, 225]), (0.5, [215, 230, 240])], 64, 40), 64, 40);
        let q = palette(&pastel, Mode::Vivid);
        for s in &q.swatches {
            assert!(from_srgb(*s).chroma() < 0.12, "no neon from a pastel: {s:?}");
        }
    }

    #[test]
    fn muted_is_quieter_than_the_picture_and_still_has_its_hues() {
        let (m, pic) = (palette(&island(), Mode::Muted), palette(&island(), Mode::Picture));
        let avg = |p: &Palette| p.swatches.iter().map(|c| from_srgb(*c).chroma()).sum::<f32>() / p.swatches.len() as f32;
        assert!(avg(&m) < 0.75 * avg(&pic), "quieter: {} vs {}", avg(&m), avg(&pic));
        assert!(has_hue(&m.swatches, TURQ, 25.0) || has_hue(&m.swatches, ORANGE, 25.0), "but not all colour gone: {:?}", m.swatches);
    }

    #[test]
    fn the_modes_make_palettes_that_differ_in_substance() {
        let ex = island();
        let sets: Vec<Vec<[u8; 3]>> = [Mode::Picture, Mode::Tonal, Mode::Vivid, Mode::Muted].iter().map(|m| palette(&ex, *m).swatches).collect();
        for i in 0..sets.len() {
            for j in i + 1..sets.len() {
                // the mean distance from each colour of one palette to the nearest of the other
                let d = |a: &Vec<[u8; 3]>, b: &Vec<[u8; 3]>| a.iter().map(|x| b.iter().map(|y| delta_e(from_srgb(*x), from_srgb(*y))).fold(f32::MAX, f32::min)).sum::<f32>() / a.len() as f32;
                let both = (d(&sets[i], &sets[j]) + d(&sets[j], &sets[i])) / 2.0;
                assert!(both > 0.03, "modes {i} and {j} are the same palette (distance {both})");
            }
        }
    }

    #[test]
    fn a_grey_picture_gives_no_accent_and_no_invented_colour() {
        let grey = extract(&bands(&[(0.5, [120, 120, 120]), (0.5, [60, 60, 62])], 64, 40), 64, 40);
        for m in [Mode::Picture, Mode::Vivid, Mode::Muted] {
            let p = palette(&grey, m);
            assert!(p.accent.is_none(), "{m:?} invented an accent: {:?}", p.accent);
            assert!(p.swatches.iter().all(|s| from_srgb(*s).chroma() < 0.03), "{m:?}: {:?}", p.swatches);
        }
    }

    #[test]
    fn the_extraction_is_deterministic_and_survives_noise() {
        let img = bands(&[(0.35, NAVY), (0.30, TURQ), (0.20, GREEN), (0.15, ORANGE)], 96, 60);
        assert_eq!(palette(&extract(&img, 96, 60), Mode::Tonal).accent, palette(&extract(&img, 96, 60), Mode::Tonal).accent);
        let noisy: Vec<u8> = img.iter().enumerate().map(|(i, v)| (*v as i32 + ((i * 31) % 13) as i32 - 6).clamp(0, 255) as u8).collect();
        let (a, b) = (palette(&extract(&img, 96, 60), Mode::Picture), palette(&extract(&noisy, 96, 60), Mode::Picture));
        assert!(hue_gap(hue(a.accent.unwrap()), hue(b.accent.unwrap())) < 15.0);
    }

    #[test]
    fn a_small_vivid_cloud_beats_a_wide_dull_sky() {
        let img = bands(&[(0.5, [88, 106, 140]), (0.15, [242, 112, 150]), (0.35, [120, 90, 150])], 96, 60);
        let p = palette(&extract(&img, 96, 60), Mode::Picture);
        let h = hue(p.accent.unwrap());
        assert!(!(180.0..280.0).contains(&h), "the dull blue sky won: hue {h}");
    }

    #[test]
    fn a_colour_in_one_corner_does_not_outrank_one_that_is_everywhere() {
        // equal shares: red as one block, blue as stripes through the whole picture
        let (w, h) = (96usize, 60usize);
        let mut img = vec![];
        for y in 0..h {
            for x in 0..w {
                let c = if x < 24 && y < 30 { [210, 30, 30] } else if (x / 4 + y / 4) % 2 == 0 { [30, 60, 210] } else { [20, 20, 28] };
                img.extend(c);
            }
        }
        let ex = extract(&img, w, h);
        let r = rank(&ex);
        let red = r.iter().find(|(_, c)| hue_gap(c.lab.hue(), hue([210, 30, 30])) < 20.0);
        let blue = r.iter().find(|(_, c)| hue_gap(c.lab.hue(), hue([30, 60, 210])) < 20.0);
        let (red, blue) = (red.expect("red"), blue.expect("blue"));
        assert!(blue.1.spread > red.1.spread, "the stripes are everywhere: {} vs {}", blue.1.spread, red.1.spread);
    }

    #[test]
    fn the_visible_crop_is_the_centre_in_the_screens_aspect() {
        let (w, h) = (80usize, 40usize);
        let mut img = vec![];
        for _ in 0..h {
            for x in 0..w {
                img.extend(if x < 20 { [200u8, 0, 0] } else if x >= 60 { [0, 0, 200] } else { [0, 200, 0] });
            }
        }
        // a 1:1 screen sees the middle 40 columns of an 80 x 40 picture: only green
        let (c, cw, ch) = visible_crop(&img, w, h, 1.0);
        assert_eq!((cw, ch), (40, 40));
        assert!(c.as_chunks::<3>().0.iter().all(|p| p[1] == 200 && p[0] == 0 && p[2] == 0));
    }

    /// a picture of `w` x `h` made by `f(x, y)`
    fn synth(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        let mut v = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                v.extend(f(x, y));
            }
        }
        v
    }

    /// the token engine on every kind of wallpaper: bright sky, near-black, busy noise, a grey fog, a single saturated colour, in all five
    /// modes and both themes: the text keeps 4.5:1 (the roles are lifted to 10 and 5), icons and statuses 3:1, on the ground and on the surface
    #[test]
    fn the_ten_roles_keep_their_floors_on_bright_dark_busy_and_grey_wallpapers() {
        use neri_px::theme::contrast;
        let (w, h) = (96usize, 60usize);
        let mut seed = 7u32;
        let mut rnd = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 24) as u8
        };
        let noise: Vec<u8> = (0..w * h * 3).map(|_| rnd()).collect();
        let pics: Vec<(&str, Vec<u8>)> = vec![
            ("bright sky", synth(w, h, |_, y| if y < 40 { [235, 242, 250] } else { [250, 200, 120] })),
            ("near black", synth(w, h, |x, _| if x < 6 { [180, 40, 90] } else { [8, 8, 12] })),
            ("busy", noise),
            ("grey fog", synth(w, h, |x, y| { let g = 120 + ((x + y) % 20) as u8; [g, g, g] })),
            ("one colour", synth(w, h, |_, _| [20, 200, 90])),
            ("sunset", synth(w, h, |_, y| [(255 - y * 3) as u8, (90 + y) as u8, (60 + y * 2) as u8])),
        ];
        let mut made = 0;
        for (name, img) in &pics {
            let ex = extract(img, w, h);
            for mode in [Mode::Picture, Mode::Tonal, Mode::Vivid, Mode::Muted, Mode::Mono] {
                let p = palette(&ex, mode);
                for light in [false, true] {
                    let Some(r) = roles_of(&p, light) else { continue };
                    made += 1;
                    let worst = |c| [r.background, r.surface].iter().map(|g| contrast(c, *g)).fold(f32::MAX, f32::min);
                    let who = format!("{name} {mode:?} light={light}");
                    for (role, c, need) in [("text", r.text, 10.0), ("text_sub", r.text_sub, 5.0), ("accent", r.accent, 4.6), ("accent2", r.accent2, 4.5), ("success", r.success, 4.5), ("warning", r.warning, 4.5), ("error", r.error, 4.5)] {
                        let got = worst(c);
                        assert!(got >= need - 0.02, "{who}: {role} {got:.2}:1, needs {need}");
                        assert!(got >= 4.5 || role.starts_with("accent") || role == "success", "{who}: {role}");
                    }
                    let t = neri_px::tokens::Tokens::derive(r, 0.8, 16);
                    assert!(contrast(t.on_accent, r.accent) >= 4.5, "{who}: text on the accent");
                }
            }
        }
        assert!(made >= 30, "the pictures gave roles ({made})");
    }
}
