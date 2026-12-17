// The colour science of the adaptive keyboard (kbdcolor.rs): pure functions, no hardware, no screen, so every step can be tested with synthetic pictures.
//
//   pixels (sRGB bytes) → OKLab → a PALETTE by chroma-weighted hue (a vivid area beats a washed-out one; a pale yellow is still yellow; greys
//   barely vote) → one TARGET (the dominant colour, mixed towards the picture's neutral tone when colour covers only a little of it) →
//   a PROFILE (accurate, natural, vivid, cinematic, subtle) → fitted into the sRGB gamut keeping lightness and hue → device RGB.
//
// OKLab (Björn Ottosson, 2020) is used because distances and blends in it follow what the eye sees: a mix of two colours does not go muddy, a hue
// stays a hue when its lightness changes, and "how different are these two colours" is one number (`delta_e`, about 0.02 is the least that can be seen).

/// a colour in OKLab: lightness 0..1, and the two opponent axes (green-red `a`, blue-yellow `b`)
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Lab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

impl Lab {
    pub fn chroma(self) -> f32 {
        self.a.hypot(self.b)
    }
    pub fn hue(self) -> f32 {
        self.b.atan2(self.a).to_degrees().rem_euclid(360.0)
    }
    pub fn lch(l: f32, c: f32, h: f32) -> Lab {
        Lab { l, a: c * h.to_radians().cos(), b: c * h.to_radians().sin() }
    }
}

/// how different two colours look: Euclidean distance in OKLab (≈ 0.02 is just noticeable, ≈ 0.1 clearly different, > 0.3 a different colour)
pub fn delta_e(x: Lab, y: Lab) -> f32 {
    ((x.l - y.l).powi(2) + (x.a - y.a).powi(2) + (x.b - y.b).powi(2)).sqrt()
}

/// a blend in OKLab (t 0..1): no muddy middle between two hues
pub fn mix(x: Lab, y: Lab, t: f32) -> Lab {
    Lab { l: x.l + (y.l - x.l) * t, a: x.a + (y.a - x.a) * t, b: x.b + (y.b - x.b) * t }
}

fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(c: f32) -> f32 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB bytes → OKLab (through linear light, as the model wants)
pub fn from_srgb(c: [u8; 3]) -> Lab {
    // the 256 values of the transfer curve are the same for every pixel: computed once
    static LUT: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    let lut = LUT.get_or_init(|| std::array::from_fn(|i| to_linear(i as f32 / 255.0)));
    let (r, g, b) = (lut[c[0] as usize], lut[c[1] as usize], lut[c[2] as usize]);
    let l = (0.41222147 * r + 0.53633254 * g + 0.051445993 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let s = (0.08830246 * r + 0.28171884 * g + 0.6299787 * b).cbrt();
    Lab { l: 0.21045426 * l + 0.7936178 * m - 0.004072047 * s, a: 1.9779985 * l - 2.4285922 * m + 0.4505937 * s, b: 0.025904037 * l + 0.78277177 * m - 0.80867577 * s }
}

/// OKLab → linear sRGB (may fall outside 0..1: the colour is then outside what a screen or LED can show)
fn to_linear_rgb(c: Lab) -> [f32; 3] {
    let l = (c.l + 0.39633778 * c.a + 0.21580376 * c.b).powi(3);
    let m = (c.l - 0.105561346 * c.a - 0.06385417 * c.b).powi(3);
    let s = (c.l - 0.08948418 * c.a - 1.2914855 * c.b).powi(3);
    [4.0767417 * l - 3.3077116 * m + 0.23096993 * s, -1.268438 * l + 2.6097574 * m - 0.3413194 * s, -0.0041960863 * l - 0.7034186 * m + 1.7076147 * s]
}

fn in_gamut(rgb: [f32; 3]) -> bool {
    rgb.iter().all(|v| (-0.002..=1.002).contains(v))
}

/// OKLab → sRGB bytes. A colour outside the gamut is brought in by taking chroma away (lightness and hue stay): a too-vivid yellow becomes the
/// most vivid yellow there is, not a different colour
pub fn to_srgb(c: Lab) -> [u8; 3] {
    let c = Lab { l: c.l.clamp(0.0, 1.0), ..c };
    let mut rgb = to_linear_rgb(c);
    if !in_gamut(rgb) {
        let (chroma, hue) = (c.chroma(), c.hue());
        let (mut lo, mut hi) = (0.0f32, chroma);
        for _ in 0..14 {
            let mid = (lo + hi) / 2.0;
            if in_gamut(to_linear_rgb(Lab::lch(c.l, mid, hue))) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        rgb = to_linear_rgb(Lab::lch(c.l, lo, hue));
    }
    [(from_linear(rgb[0].clamp(0.0, 1.0)) * 255.0).round() as u8, (from_linear(rgb[1].clamp(0.0, 1.0)) * 255.0).round() as u8, (from_linear(rgb[2].clamp(0.0, 1.0)) * 255.0).round() as u8]
}

/// where the focused window lies on the screen, as fractions of it (x, y, width, height, each 0..1): the colours inside it count more (a tiling
/// desktop shows several windows of different colours: the one you are working in leads, its neighbours still tint it)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// how much a pixel inside the focused window counts (outside: 1, or 0 in the "window only" mode)
const LEAD: f32 = 3.0;

/// one colour of the picture and how much of the coloured part of it is this colour (0..1)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swatch {
    pub lab: Lab,
    pub share: f32,
}

/// what the picture contains
#[derive(Clone, Debug, Default)]
pub struct Analysis {
    /// up to three colours, strongest first (empty: the picture has no colour worth naming)
    pub palette: Vec<Swatch>,
    /// the tone of the uncoloured part (greys, whites, blacks): lightness is what matters
    pub neutral: Lab,
    /// how much of the picture is coloured, 0..1 (the mean of the pixels' votes)
    pub coverage: f32,
    /// the hue of the strongest colour, to be given back next time (see `analyse`)
    pub hue: Option<f32>,
}

const BUCKETS: usize = 24;
const WIDTH: f32 = 360.0 / BUCKETS as f32;

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// the palette of a picture (`rgb`: tightly packed red, green, blue bytes, `width` pixels per row). `region` is the focused window and how much the
/// rest counts; `prev_hue` is the hue chosen last time: it is kept unless a clearly stronger one takes over (a video's noise does not flicker)
pub fn analyse(rgb: &[u8], width: usize, region: Option<(Region, f32)>, prev_hue: Option<f32>) -> Analysis {
    let n = rgb.len() / 3;
    let width = width.max(1);
    let height = (n / width).max(1);
    // per hue bucket: the vote, and the votes of lightness, a and b (to take the mean colour of a band)
    let mut vote = [0f32; BUCKETS];
    let mut sums = [[0f32; 3]; BUCKETS];
    let (mut total, mut coloured, mut neutral_l, mut neutral_m) = (0f32, 0f32, 0f32, 0f32);
    for (i, p) in rgb.as_chunks::<3>().0.iter().enumerate() {
        // how much this pixel counts: where it lies against the focused window
        let m = match region {
            None => 1.0,
            Some((r, outside)) => {
                let (fx, fy) = ((i % width) as f32 / width as f32, (i / width) as f32 / height as f32);
                if fx >= r.x && fx < r.x + r.w && fy >= r.y && fy < r.y + r.h { LEAD } else { outside }
            }
        };
        if m == 0.0 {
            continue;
        }
        let lab = from_srgb([p[0], p[1], p[2]]);
        // a pixel's vote for its colour grows smoothly with its chroma (a pale yellow votes, a grey does not) and fades in the very dark and very
        // bright, where chroma is unreliable; text edges and anti-aliasing are mostly grey mixes and so barely vote
        let w = smoothstep(0.02, 0.10, lab.chroma()) * smoothstep(0.12, 0.30, lab.l) * (1.0 - 0.5 * smoothstep(0.96, 1.0, lab.l)) * m;
        total += m;
        coloured += w;
        neutral_l += (1.0 - w) * lab.l * m;
        neutral_m += (1.0 - w) * m;
        if w > 0.0 {
            let b = ((lab.hue() / WIDTH) as usize).min(BUCKETS - 1);
            vote[b] += w;
            sums[b][0] += w * lab.l;
            sums[b][1] += w * lab.a;
            sums[b][2] += w * lab.b;
        }
    }
    if total == 0.0 {
        return Analysis { neutral: Lab { l: 0.1, a: 0.0, b: 0.0 }, ..Default::default() };
    }
    let mut out = Analysis { coverage: coloured / total, neutral: Lab { l: if neutral_m > 0.0 { neutral_l / neutral_m } else { 0.1 }, a: 0.0, b: 0.0 }, ..Default::default() };
    if out.coverage < 0.004 {
        return out;
    }
    // the strongest bands, each counting its two neighbours (a hue on a bucket edge is not split); after one is taken its bands are cleared
    let strength = |v: &[f32; BUCKETS], i: usize| v[i] + 0.6 * (v[(i + 1) % BUCKETS] + v[(i + BUCKETS - 1) % BUCKETS]);
    let mut left = vote;
    let mut taken_total = 0f32;
    for k in 0..3 {
        let mut best = (0..BUCKETS).max_by(|a, b| strength(&left, *a).total_cmp(&strength(&left, *b))).unwrap_or(0);
        if k == 0 {
            if let Some(ph) = prev_hue {
                // the remembered hue may sit on the edge of two buckets: the strongest of the three is "its" band; it is kept unless the new one is
                // a third stronger
                let pb0 = ((ph / WIDTH) as usize).min(BUCKETS - 1);
                let pb = [(pb0 + BUCKETS - 1) % BUCKETS, pb0, (pb0 + 1) % BUCKETS].into_iter().max_by(|a, b| strength(&left, *a).total_cmp(&strength(&left, *b))).unwrap_or(pb0);
                if strength(&left, best) < 1.33 * strength(&left, pb) {
                    best = pb;
                }
            }
        }
        let s = strength(&left, best);
        if s <= 0.0 {
            break;
        }
        // the mean colour of the band: the votes' own L, a, b (a mean taken in OKLab stays a colour of that hue)
        let (mut sl, mut sa, mut sb, mut sw) = (0f32, 0f32, 0f32, 0f32);
        for d in [BUCKETS - 1, 0, 1] {
            let i = (best + d) % BUCKETS;
            sl += sums[i][0];
            sa += sums[i][1];
            sb += sums[i][2];
            sw += vote[i];
        }
        if sw <= 0.0 {
            break;
        }
        let lab = Lab { l: sl / sw, a: sa / sw, b: sb / sw };
        taken_total += s;
        out.palette.push(Swatch { lab, share: s });
        if k == 0 {
            out.hue = Some(lab.hue());
        }
        for d in [BUCKETS - 1, 0, 1] {
            left[(best + d) % BUCKETS] = 0.0;
        }
    }
    // shares of the coloured part; a swatch that is hardly there is dropped
    for s in out.palette.iter_mut() {
        s.share /= taken_total.max(f32::MIN_POSITIVE);
    }
    out.palette.retain(|s| s.share >= 0.12);
    out
}

/// the one colour the picture stands for, before any profile: the dominant colour, mixed towards the neutral tone when colour covers only a
/// little of the picture (a small logo on black gives almost black, a colourful chart on a white page gives a white with a hint of it, a green
/// landscape gives green, a grey screen gives grey)
pub fn target(a: &Analysis) -> Lab {
    let Some(first) = a.palette.first() else { return a.neutral };
    // colour takes over from the neutral tone as coverage grows: next to nothing under 4 %, all of it from 40 % (a chart on a white page gives a
    // hint, a landscape or a yellow page gives the colour itself)
    let k = smoothstep(0.04, 0.40, a.coverage);
    // a lightness that belongs to the colour itself (the mean of its pixels) once it leads, the neutral one while it does not
    let colour = Lab { l: first.lab.l, ..first.lab };
    mix(a.neutral, colour, k)
}

/// the look of the lighting: how a target is turned into what the keyboard shows
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Profile {
    /// the picture's own colours, as close as an LED allows
    Accurate,
    /// slightly lifted for comfortable keyboard light
    #[default]
    Natural,
    /// more colour, the hue untouched
    Vivid,
    /// richer and a little darker: atmosphere
    Cinematic,
    /// softer, less distracting
    Subtle,
}

impl Profile {
    pub fn from_name(s: &str) -> Profile {
        match s {
            "accurate" => Profile::Accurate,
            "vivid" => Profile::Vivid,
            "cinematic" => Profile::Cinematic,
            "subtle" => Profile::Subtle,
            _ => Profile::Natural,
        }
    }

    /// (chroma gain, lightness floor, lightness ceiling, lightness scale)
    fn params(self) -> (f32, f32, f32, f32) {
        match self {
            Profile::Accurate => (1.0, 0.18, 0.97, 1.0),
            Profile::Natural => (1.15, 0.36, 0.93, 1.0),
            Profile::Vivid => (1.55, 0.62, 0.90, 1.0),
            Profile::Cinematic => (1.3, 0.26, 0.80, 0.85),
            Profile::Subtle => (0.75, 0.22, 0.66, 0.8),
        }
    }
}

/// a target made into what the keyboard shows: chroma scaled (never a grey made colourful: a grey has no chroma to scale), lightness kept inside
/// the profile's band so the glow is never lost or glaring, then fitted into the gamut
pub fn treat(t: Lab, p: Profile) -> Lab {
    let (gain, floor, ceil, scale) = p.params();
    let l = (t.l * scale).clamp(floor, ceil);
    let c = t.chroma() * gain;
    Lab::lch(l, c, t.hue())
}

/// the keyboard colour for a picture, start to end
#[cfg(test)]
pub fn colour_of_picture(rgb: &[u8], width: usize, region: Option<(Region, f32)>, prev_hue: Option<f32>, p: Profile) -> ([u8; 3], Option<f32>) {
    let a = analyse(rgb, width, region, prev_hue);
    (to_srgb(treat(target(&a), p)), a.hue)
}

/// how a change from `from` to `to` is shown: (steps, pause between steps in ms). A change nobody could see is one step; a small one glides
/// slowly and softly; a scene change is fast so the keyboard does not lag behind the screen. Every step takes a few ms on the device, so the whole
/// glide stays under a third of a second
pub fn glide_plan(from: Lab, to: Lab) -> (u32, u64) {
    let d = delta_e(from, to);
    if d < 0.02 {
        (1, 0)
    } else if d < 0.10 {
        (6, 40)
    } else {
        (3, 30)
    }
}

/// how much of a new target is taken: a small change is filtered (noise, a blinking cursor), a big one passes at once (a scene change)
pub fn follow_gain(shown: Lab, new: Lab) -> f32 {
    let d = delta_e(shown, new);
    if d > 0.12 {
        1.0
    } else if d > 0.04 {
        0.6
    } else {
        0.35
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(rgb: [u8; 3], n: usize) -> Vec<u8> {
        rgb.iter().copied().cycle().take(n * 3).collect()
    }

    fn hue_of(c: [u8; 3]) -> f32 {
        from_srgb(c).hue()
    }

    fn chroma_of(c: [u8; 3]) -> f32 {
        from_srgb(c).chroma()
    }

    fn pick(rgb: &[u8], width: usize) -> [u8; 3] {
        colour_of_picture(rgb, width, None, None, Profile::Accurate).0
    }

    #[test]
    fn colour_spaces_round_trip() {
        for c in [[0, 0, 0], [255, 255, 255], [255, 220, 40], [20, 90, 200], [128, 128, 128], [10, 200, 90]] {
            let back = to_srgb(from_srgb(c));
            for k in 0..3 {
                assert!((back[k] as i32 - c[k] as i32).abs() <= 1, "{c:?} came back as {back:?}");
            }
        }
        // white is lightness 1 with no chroma; black is 0
        assert!((from_srgb([255, 255, 255]).l - 1.0).abs() < 0.01 && from_srgb([255, 255, 255]).chroma() < 0.01);
        assert!(from_srgb([0, 0, 0]).l < 0.01);
    }

    #[test]
    fn a_colour_outside_the_gamut_keeps_its_hue_and_lightness() {
        // far more chroma than sRGB has at this lightness and hue
        let wild = Lab::lch(0.8, 0.5, 100.0);
        let c = to_srgb(wild);
        assert!((hue_of(c) - 100.0).abs() < 6.0, "the hue moved: {c:?}");
        assert!((from_srgb(c).l - 0.8).abs() < 0.03, "the lightness moved: {c:?}");
    }

    #[test]
    fn a_blend_of_red_and_green_in_oklab_is_not_a_brown_mud() {
        let (r, g) = (from_srgb([220, 30, 30]), from_srgb([30, 200, 30]));
        let mid = to_srgb(mix(r, g, 0.5));
        let rgb_mid = [(220 + 30) / 2, (30 + 200) / 2, 30];
        assert!(chroma_of(mid) > chroma_of(rgb_mid), "OKLab keeps more chroma than a plain RGB average: {mid:?} vs {rgb_mid:?}");
    }

    #[test]
    fn a_large_yellow_image_is_yellow_not_grey() {
        // the Firefox regression: grey browser chrome (a toolbar and tabs, 12 % of the picture) above a yellow page
        let (w, h) = (100, 50);
        let mut px = vec![];
        for y in 0..h {
            for _ in 0..w {
                px.extend(if y < 6 { [70u8, 72, 76] } else { [250, 210, 20] });
            }
        }
        for profile in [Profile::Accurate, Profile::Natural, Profile::Vivid, Profile::Cinematic, Profile::Subtle] {
            let (c, _) = colour_of_picture(&px, w, None, None, profile);
            assert!((hue_of(c) - hue_of([250, 210, 20])).abs() < 10.0, "{profile:?}: not yellow: {c:?}");
            assert!(chroma_of(c) > 0.06, "{profile:?}: grey: {c:?}");
        }
    }

    #[test]
    fn a_pale_yellow_stays_a_pale_yellow() {
        // cream: the kind of page the old hard saturation cut-off turned into white or grey
        let c = pick(&flat([250, 240, 190], 400), 20);
        assert!((hue_of(c) - hue_of([250, 240, 190])).abs() < 12.0, "{c:?}");
        assert!(c[0] > 200 && c[1] > 190, "still light: {c:?}");
        assert!(c[2] < c[0] - 15, "and yellow, not white: {c:?}");
    }

    #[test]
    fn the_primary_colours_come_out_as_themselves() {
        for (src, name) in [([20u8, 200, 40], "green"), ([210, 30, 30], "red"), ([30, 80, 220], "blue"), ([230, 120, 20], "orange")] {
            let c = pick(&flat(src, 400), 20);
            assert!((hue_of(c) - hue_of(src)).abs() < 8.0, "{name}: {c:?}");
        }
    }

    #[test]
    fn grey_screens_stay_grey_and_never_invent_a_colour() {
        for g in [0u8, 60, 128, 200, 250] {
            let c = pick(&flat([g, g, g], 400), 20);
            assert!(chroma_of(c) < 0.02, "grey {g} gave {c:?}");
        }
        // black stays dark but not out (the keys can be found), white stays light
        assert!(pick(&flat([0, 0, 0], 400), 20).iter().all(|v| *v < 60));
        assert!(pick(&flat([250, 250, 250], 400), 20).iter().all(|v| *v > 200));
    }

    #[test]
    fn a_tiny_red_cursor_does_not_overpower_a_blue_screen() {
        let mut px = flat([30, 70, 210], 990);
        px.extend(flat([255, 0, 0], 10));
        let c = pick(&px, 100);
        assert!((hue_of(c) - hue_of([30, 70, 210])).abs() < 10.0, "{c:?}");
    }

    #[test]
    fn a_small_logo_on_black_does_not_light_the_keyboard_like_a_red_wall() {
        let mut px = flat([0, 0, 0], 970);
        px.extend(flat([255, 0, 0], 30));
        let c = pick(&px, 100);
        let wall = pick(&flat([255, 0, 0], 1000), 100);
        assert!(from_srgb(c).l < from_srgb(wall).l - 0.25, "logo {c:?} vs wall {wall:?}");
    }

    #[test]
    fn a_white_page_with_a_colourful_chart_is_a_white_with_a_hint() {
        let mut px = flat([250, 250, 250], 900);
        px.extend(flat([220, 40, 40], 60));
        px.extend(flat([40, 90, 220], 40));
        let c = pick(&px, 100);
        assert!(from_srgb(c).l > 0.85, "stays light: {c:?}");
        // a hint, not a wash: some chroma, far less than a red wall
        assert!(chroma_of(c) > 0.01 && chroma_of(c) < 0.15, "{c:?}");
    }

    #[test]
    fn red_and_green_do_not_average_to_brown_and_the_bigger_area_wins() {
        let mut px = flat([200, 20, 20], 300);
        px.extend(flat([20, 200, 20], 100));
        let c = pick(&px, 100);
        assert!((hue_of(c) - hue_of([200, 20, 20])).abs() < 10.0, "red should win: {c:?}");
        assert!(chroma_of(c) > 0.12, "a clear colour, not mud: {c:?}");
    }

    #[test]
    fn a_hue_is_kept_until_a_clearly_stronger_one_takes_over() {
        let mut px = flat([200, 20, 20], 55);
        px.extend(flat([20, 200, 20], 45));
        let green = colour_of_picture(&flat([20, 200, 20], 100), 100, None, None, Profile::Accurate).1;
        let (c, _) = colour_of_picture(&px, 100, None, green, Profile::Accurate);
        assert!((hue_of(c) - hue_of([20, 200, 20])).abs() < 15.0, "stays green: {c:?}");
        let (c, _) = colour_of_picture(&px, 100, None, None, Profile::Accurate);
        assert!((hue_of(c) - hue_of([200, 20, 20])).abs() < 15.0, "without a past the bigger area wins: {c:?}");
    }

    #[test]
    fn the_palette_names_a_second_colour_and_its_share() {
        let mut px = flat([30, 80, 220], 600);
        px.extend(flat([240, 200, 20], 400));
        let a = analyse(&px, 100, None, None);
        assert_eq!(a.palette.len(), 2);
        assert!(a.palette[0].share > a.palette[1].share);
        assert!((a.palette[0].share + a.palette[1].share - 1.0).abs() < 0.01);
        assert!((a.palette[0].lab.hue() - hue_of([30, 80, 220])).abs() < 10.0);
        assert!((a.palette[1].lab.hue() - hue_of([240, 200, 20])).abs() < 10.0);
    }

    #[test]
    fn the_focused_window_leads_on_a_tiling_screen() {
        let mut px = vec![];
        for _ in 0..2 {
            for x in 0..10 {
                px.extend(if x < 5 { [20u8, 200, 40] } else { [210, 30, 30] });
            }
        }
        let left = Region { x: 0.0, y: 0.0, w: 0.5, h: 1.0 };
        let right = Region { x: 0.5, y: 0.0, w: 0.5, h: 1.0 };
        let lead = |r, outside| colour_of_picture(&px, 10, Some((r, outside)), None, Profile::Accurate).0;
        assert!((hue_of(lead(left, 1.0)) - hue_of([20, 200, 40])).abs() < 15.0);
        assert!((hue_of(lead(right, 1.0)) - hue_of([210, 30, 30])).abs() < 15.0);
        // "window only": the neighbour does not count at all
        let only = lead(left, 0.0);
        assert!((hue_of(only) - hue_of([20, 200, 40])).abs() < 10.0 && chroma_of(only) > 0.1);
    }

    #[test]
    fn the_five_profiles_differ_in_the_way_they_are_named() {
        let t = from_srgb([200, 120, 40]);
        let out = |p| treat(t, p);
        let (acc, nat, viv, cin, sub) = (out(Profile::Accurate), out(Profile::Natural), out(Profile::Vivid), out(Profile::Cinematic), out(Profile::Subtle));
        assert!(viv.chroma() > nat.chroma() && nat.chroma() > acc.chroma(), "more colour: vivid > natural > accurate");
        assert!(sub.chroma() < acc.chroma(), "subtle has less colour");
        assert!(cin.l < acc.l && sub.l < acc.l, "cinematic and subtle are darker");
        assert!(viv.l >= 0.62, "vivid is bright");
        // and none of them moves the hue
        for p in [acc, nat, viv, cin, sub] {
            assert!((p.hue() - t.hue()).abs() < 1.0);
        }
    }

    #[test]
    fn a_dark_interface_gives_a_low_but_present_glow() {
        // a dark theme: near-black with a muted blue panel
        let mut px = flat([14, 16, 22], 800);
        px.extend(flat([30, 40, 70], 200));
        let c = colour_of_picture(&px, 100, None, None, Profile::Natural).0;
        assert!(c.iter().any(|v| *v > 40), "the glow is not lost: {c:?}");
        assert!(from_srgb(c).l < 0.6, "and it is not glaring: {c:?}");
    }

    #[test]
    fn a_change_nobody_can_see_is_one_step_and_a_scene_change_is_fast() {
        let a = from_srgb([100, 120, 140]);
        assert_eq!(glide_plan(a, a).0, 1);
        let b = from_srgb([104, 122, 142]);
        assert_eq!(glide_plan(a, b).0, 1);
        let small = from_srgb([140, 130, 120]);
        let (steps, pause) = glide_plan(a, small);
        assert!(steps >= 4 && steps as u64 * pause <= 300, "a small change glides softly: {steps} x {pause}");
        let scene = from_srgb([255, 20, 20]);
        let (steps, pause) = glide_plan(a, scene);
        assert!(steps as u64 * pause <= 120, "a scene change does not lag: {steps} x {pause}");
        assert!(follow_gain(a, b) < follow_gain(a, scene), "small changes are filtered, big ones pass");
    }

    /// how long the analysis of a 96 x 54 picture takes (run by hand: prints it)
    #[test]
    #[ignore]
    fn analysis_cost() {
        let px: Vec<u8> = (0..96 * 54 * 3).map(|i| ((i * 37) % 251) as u8).collect();
        let t = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(colour_of_picture(&px, 96, None, None, Profile::Natural));
        }
        eprintln!("ANALYSIS ms each: {:.3}", t.elapsed().as_secs_f64() * 1000.0 / 200.0);
    }
}
