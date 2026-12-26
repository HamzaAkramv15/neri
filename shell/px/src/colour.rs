// Colour maths for the picker (colourpick.rs), the wallpaper picker and the modules: pure functions on sRGB bytes, no drawing, no settings.
// HSV, OKLab/OKLCH (gamut-mapped by lowering chroma, never by clipping a channel), hex with optional alpha, WCAG contrast with the
// readability floors, harmony, tint/shade ramps, a nearest colour name, colour-blind simulation and the copy formats.
// i18n: none (names are keys; the picker translates them)

/// the readability floors of the desktop: text and icons
pub const FLOOR_TEXT: f32 = 4.5;
pub const FLOOR_ICON: f32 = 3.0;

pub type Rgb = [u8; 3];
pub type Rgba = [u8; 4];

/// `#rgb`, `#rrggbb` or `#rrggbbaa` (the `#` is optional, case does not matter)
pub fn parse_hex(s: &str) -> Option<Rgba> {
    let h = s.trim().trim_start_matches('#');
    if !h.is_ascii() || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok();
    match h.len() {
        3 => Some([v(0, 1)? * 17, v(1, 1)? * 17, v(2, 1)? * 17, 255]),
        6 => Some([v(0, 2)?, v(2, 2)?, v(4, 2)?, 255]),
        8 => Some([v(0, 2)?, v(2, 2)?, v(4, 2)?, v(6, 2)?]),
        _ => None,
    }
}

/// `#rrggbb`, with `aa` appended only when the colour is not opaque
pub fn hex(c: Rgba) -> String {
    if c[3] == 255 {
        format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
    } else {
        format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])
    }
}

fn lin(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn gamma(l: f32) -> f32 {
    let l = l.clamp(0.0, 1.0);
    if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }
}

fn byte(v: f32) -> u8 {
    (gamma(v) * 255.0).round() as u8
}

/// hue 0..360, saturation and value 0..1
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
}

pub fn to_hsv(c: Rgb) -> Hsv {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0) * 60.0
    } else if mx == g {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    Hsv { h, s: if mx == 0.0 { 0.0 } else { d / mx }, v: mx }
}

pub fn from_hsv(c: Hsv) -> Rgb {
    let h = c.h.rem_euclid(360.0) / 60.0;
    let (s, v) = (c.s.clamp(0.0, 1.0), c.v.clamp(0.0, 1.0));
    let (i, f) = (h.floor(), h - h.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    let (r, g, b) = match i as i32 % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8]
}

/// OKLab lightness 0..1, chroma 0..~0.37, hue 0..360
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

/// the biggest chroma the picker offers
pub const MAX_CHROMA: f32 = 0.4;

fn oklab(c: Rgb) -> (f32, f32, f32) {
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s)
}

/// linear sRGB of an OKLab colour, not clamped
fn linear_of(l: f32, a: f32, b: f32) -> (f32, f32, f32) {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    (4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3, -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_4 * s3, -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3)
}

pub fn to_oklch(c: Rgb) -> Oklch {
    let (l, a, b) = oklab(c);
    let ch = a.hypot(b);
    Oklch { l, c: ch, h: if ch < 1e-4 { 0.0 } else { b.atan2(a).to_degrees().rem_euclid(360.0) } }
}

fn in_gamut(l: f32, a: f32, b: f32) -> bool {
    let (r, g, bl) = linear_of(l, a, b);
    let e = 0.0005;
    [r, g, bl].iter().all(|v| *v >= -e && *v <= 1.0 + e)
}

/// the colour of an OKLCH triple; when it is outside sRGB the chroma is lowered (lightness and hue kept) until it fits.
/// The second value says whether that happened
pub fn from_oklch(c: Oklch) -> (Rgb, bool) {
    let l = c.l.clamp(0.0, 1.0);
    let (hs, hc) = c.h.to_radians().sin_cos();
    let mut ch = c.c.clamp(0.0, MAX_CHROMA);
    let mapped = !in_gamut(l, ch * hc, ch * hs);
    if mapped {
        let (mut lo, mut hi) = (0.0f32, ch);
        for _ in 0..18 {
            let mid = (lo + hi) / 2.0;
            if in_gamut(l, mid * hc, mid * hs) { lo = mid } else { hi = mid }
        }
        ch = lo;
    }
    let (r, g, b) = linear_of(l, ch * hc, ch * hs);
    ([byte(r), byte(g), byte(b)], mapped)
}

/// WCAG relative luminance
pub fn luminance(c: Rgb) -> f32 {
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// WCAG contrast ratio, 1..21
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// a colour with alpha laid over an opaque background
pub fn over(fg: Rgba, bg: Rgb) -> Rgb {
    let a = fg[3] as f32 / 255.0;
    let m = |f: u8, b: u8| (f as f32 * a + b as f32 * (1.0 - a)).round() as u8;
    [m(fg[0], bg[0]), m(fg[1], bg[1]), m(fg[2], bg[2])]
}

/// how a contrast ratio stands against the floors
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    /// under the icon floor: unreadable
    Fail,
    /// fine for icons and large shapes, not for text
    Icon,
    /// fine for text
    Text,
}

pub fn grade(ratio: f32) -> Grade {
    if ratio >= FLOOR_TEXT {
        Grade::Text
    } else if ratio >= FLOOR_ICON {
        Grade::Icon
    } else {
        Grade::Fail
    }
}

/// the nearest colour to `c` (same hue and chroma) that reaches `ratio` against `bg`, found by moving lightness; `c` itself when it already does
pub fn lift(c: Rgb, bg: Rgb, ratio: f32) -> Rgb {
    if contrast(c, bg) >= ratio {
        return c;
    }
    let k = to_oklch(c);
    let up = luminance(bg) < 0.5;
    let (mut ok, mut bad) = (if up { 1.0 } else { 0.0 }, k.l);
    for _ in 0..16 {
        let mid = (ok + bad) / 2.0;
        if contrast(from_oklch(Oklch { l: mid, ..k }).0, bg) >= ratio { ok = mid } else { bad = mid }
    }
    from_oklch(Oklch { l: ok, ..k }).0
}

/// the harmonies of the picker
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harmony {
    Complement,
    Analogous,
    Triad,
    Split,
    Tetrad,
}

pub const HARMONIES: [Harmony; 5] = [Harmony::Complement, Harmony::Analogous, Harmony::Triad, Harmony::Split, Harmony::Tetrad];

/// colours that go with `c` (without `c` itself), at the same OKLCH lightness and chroma
pub fn harmony(c: Rgb, kind: Harmony) -> Vec<Rgb> {
    let k = to_oklch(c);
    let turns: &[f32] = match kind {
        Harmony::Complement => &[180.0],
        Harmony::Analogous => &[-30.0, 30.0],
        Harmony::Triad => &[120.0, 240.0],
        Harmony::Split => &[150.0, 210.0],
        Harmony::Tetrad => &[90.0, 180.0, 270.0],
    };
    turns.iter().map(|d| from_oklch(Oklch { h: (k.h + d).rem_euclid(360.0), ..k }).0).collect()
}

/// `n` steps from nearly white to nearly black through `c` (OKLCH lightness 0.97 .. 0.2, hue kept, chroma eased to the lightness)
pub fn ramp(c: Rgb, n: usize) -> Vec<Rgb> {
    let k = to_oklch(c);
    (0..n.max(2))
        .map(|i| {
            let t = i as f32 / (n.max(2) - 1) as f32;
            let l = 0.97 - t * 0.77;
            from_oklch(Oklch { l, c: k.c * (1.0 - (2.0 * (l - 0.62)).powi(2) * 0.6).clamp(0.2, 1.0), h: k.h }).0
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vision {
    Protan,
    Deutan,
    Tritan,
}

pub const VISIONS: [Vision; 3] = [Vision::Protan, Vision::Deutan, Vision::Tritan];

/// how a person with this colour blindness sees `c` (Machado, Oliveira, Fernandes 2009, severity 1, in linear light)
pub fn simulate(c: Rgb, v: Vision) -> Rgb {
    let m: [[f32; 3]; 3] = match v {
        Vision::Protan => [[0.152_286, 1.052_583, -0.204_868], [0.114_503, 0.786_281, 0.099_216], [-0.003_882, -0.048_116, 1.051_998]],
        Vision::Deutan => [[0.367_322, 0.860_646, -0.227_968], [0.280_085, 0.672_501, 0.047_413], [-0.011_820, 0.042_940, 0.968_881]],
        Vision::Tritan => [[1.255_528, -0.076_749, -0.178_779], [-0.078_411, 0.930_809, 0.147_602], [0.004_733, 0.691_367, 0.303_900]],
    };
    let l = [lin(c[0]), lin(c[1]), lin(c[2])];
    let o = |r: &[f32; 3]| byte(r[0] * l[0] + r[1] * l[1] + r[2] * l[2]);
    [o(&m[0]), o(&m[1]), o(&m[2])]
}

/// the formats of "copy as"
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Hex,
    Rgb,
    Hsl,
    Oklch,
}

pub const FORMATS: [Format; 4] = [Format::Hex, Format::Rgb, Format::Hsl, Format::Oklch];

pub fn format(c: Rgba, f: Format) -> String {
    let a = if c[3] == 255 { String::new() } else { format!(" / {:.0}%", c[3] as f32 / 2.55) };
    match f {
        Format::Hex => hex(c),
        Format::Rgb => {
            if c[3] == 255 { format!("rgb({}, {}, {})", c[0], c[1], c[2]) } else { format!("rgb({} {} {}{a})", c[0], c[1], c[2]) }
        }
        Format::Hsl => {
            let h = to_hsv([c[0], c[1], c[2]]);
            let l = h.v * (1.0 - h.s / 2.0);
            let s = if l == 0.0 || l == 1.0 { 0.0 } else { (h.v - l) / l.min(1.0 - l) };
            format!("hsl({:.0} {:.0}% {:.0}%{a})", h.h, s * 100.0, l * 100.0)
        }
        Format::Oklch => {
            let k = to_oklch([c[0], c[1], c[2]]);
            format!("oklch({:.0}% {:.3} {:.0}{a})", k.l * 100.0, k.c, k.h)
        }
    }
}

/// a plain name of the nearest of about forty colours: a key the picker translates ("name.teal")
pub fn name_key(c: Rgb) -> &'static str {
    const NAMES: [(&str, u32); 24] = [
        ("black", 0x000000), ("white", 0xffffff), ("grey", 0x808080), ("silver", 0xc0c0c0), ("red", 0xe53935), ("maroon", 0x7b1e1e), ("orange", 0xfb8c00),
        ("brown", 0x795548), ("yellow", 0xfdd835), ("olive", 0x827717), ("lime", 0xaeea00), ("green", 0x43a047), ("forest", 0x1b5e20), ("teal", 0x00897b),
        ("cyan", 0x00bcd4), ("sky", 0x4fc3f7), ("blue", 0x1e88e5), ("navy", 0x0d2a6b), ("indigo", 0x3f51b5), ("purple", 0x8e24aa), ("violet", 0xb388ff),
        ("magenta", 0xd81b8c), ("pink", 0xf48fb1), ("beige", 0xe8dcc0),
    ];
    let me = oklab(c);
    NAMES
        .iter()
        .min_by(|a, b| {
            let d = |n: &(&str, u32)| {
                let o = oklab([(n.1 >> 16) as u8, (n.1 >> 8) as u8, n.1 as u8]);
                (o.0 - me.0).powi(2) + (o.1 - me.1).powi(2) + (o.2 - me.2).powi(2)
            };
            d(a).total_cmp(&d(b))
        })
        .map_or("grey", |n| n.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_and_rejects_junk() {
        assert_eq!(parse_hex("#ff8000"), Some([255, 128, 0, 255]));
        assert_eq!(parse_hex("F80"), Some([255, 136, 0, 255]));
        assert_eq!(parse_hex("#11223380"), Some([17, 34, 51, 128]));
        for bad in ["", "#", "#12", "#12345", "#gg0000", "#1234567", "ä12345"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
        for c in [[0, 0, 0, 255], [255, 255, 255, 255], [1, 2, 3, 4], [200, 100, 50, 255]] {
            assert_eq!(parse_hex(&hex(c)), Some(c));
        }
    }

    #[test]
    fn hsv_round_trips_over_the_cube() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let c = [r as u8, g as u8, b as u8];
                    assert_eq!(from_hsv(to_hsv(c)), c);
                }
            }
        }
    }

    #[test]
    fn oklch_round_trips_inside_the_gamut_and_maps_outside_it() {
        for r in (0..=255).step_by(17) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(17) {
                    let c = [r as u8, g as u8, b as u8];
                    let (back, mapped) = from_oklch(to_oklch(c));
                    assert!(!mapped || c.iter().any(|v| *v == 0 || *v == 255), "{c:?}");
                    for i in 0..3 {
                        assert!((back[i] as i32 - c[i] as i32).abs() <= 1, "{c:?} -> {back:?}");
                    }
                }
            }
        }
        // a chroma no screen can show: lightness and hue stay, the colour is a valid one with less chroma
        let (c, mapped) = from_oklch(Oklch { l: 0.7, c: 0.4, h: 200.0 });
        assert!(mapped);
        let k = to_oklch(c);
        assert!((k.l - 0.7).abs() < 0.02 && k.c < 0.4 && (k.h - 200.0).abs() < 6.0, "{k:?}");
    }

    #[test]
    fn contrast_matches_wcag() {
        assert!((contrast([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
        assert!((contrast([119, 119, 119], [255, 255, 255]) - 4.48).abs() < 0.05);
        assert_eq!(contrast([9, 9, 9], [9, 9, 9]), 1.0);
        assert_eq!(grade(4.5), Grade::Text);
        assert_eq!(grade(3.2), Grade::Icon);
        assert_eq!(grade(2.9), Grade::Fail);
        assert_eq!(over([255, 255, 255, 0], [10, 20, 30]), [10, 20, 30]);
        assert_eq!(over([255, 255, 255, 255], [10, 20, 30]), [255, 255, 255]);
    }

    #[test]
    fn lift_reaches_the_floor_and_keeps_the_hue() {
        let bg = [24, 26, 32];
        let dim = [60, 70, 140];
        assert!(contrast(dim, bg) < FLOOR_TEXT);
        let l = lift(dim, bg, FLOOR_TEXT);
        assert!(contrast(l, bg) >= FLOOR_TEXT - 0.02, "{}", contrast(l, bg));
        assert!((to_oklch(l).h - to_oklch(dim).h).abs() < 8.0);
        assert_eq!(lift([250, 250, 250], bg, FLOOR_TEXT), [250, 250, 250]);
        // on a light ground it goes darker
        let d = lift([200, 200, 120], [250, 250, 250], FLOOR_TEXT);
        assert!(contrast(d, [250, 250, 250]) >= FLOOR_TEXT - 0.02);
    }

    #[test]
    fn harmony_ramp_names_and_formats() {
        let red = [229, 57, 53];
        assert_eq!(harmony(red, Harmony::Complement).len(), 1);
        assert_eq!(harmony(red, Harmony::Triad).len(), 2);
        assert_eq!(harmony(red, Harmony::Tetrad).len(), 3);
        let r = ramp(red, 7);
        assert_eq!(r.len(), 7);
        assert!(luminance(r[0]) > luminance(r[3]) && luminance(r[3]) > luminance(r[6]));
        assert_eq!(name_key([0, 0, 0]), "black");
        assert_eq!(name_key([250, 250, 250]), "white");
        assert_eq!(name_key([20, 120, 230]), "blue");
        assert_eq!(format([255, 0, 0, 255], Format::Rgb), "rgb(255, 0, 0)");
        assert_eq!(format([255, 0, 0, 255], Format::Hsl), "hsl(0 100% 50%)");
        assert!(format([255, 0, 0, 255], Format::Oklch).starts_with("oklch(63%"));
        assert_eq!(format([255, 0, 0, 128], Format::Hex), "#ff000080");
    }

    #[test]
    fn colour_blind_simulation_keeps_grey_and_changes_red_green() {
        for v in VISIONS {
            let g = simulate([128, 128, 128], v);
            assert!(g.iter().all(|c| (*c as i32 - 128).abs() <= 3), "{v:?} {g:?}");
        }
        let (r, g) = (simulate([220, 40, 40], Vision::Deutan), simulate([40, 160, 40], Vision::Deutan));
        let apart = |a: Rgb, b: Rgb| (to_oklch(a).h - to_oklch(b).h).abs();
        assert!(apart(r, g) < apart([220, 40, 40], [40, 160, 40]));
    }
}
