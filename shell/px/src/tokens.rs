// The design-token engine of the Orbit look (docs/DESIGN-TOKENS.md). One place for what every surface asks: the ten colour roles, the
// glass alpha tiers, borders, radii, shadows, the type scale, the spacing scale and the control sizes.
//
// Two steps, both pure functions (no I/O, so they are unit-tested on every kind of wallpaper):
//   1. `Roles`  the ten editable colours (background, surface, accent, accent2, text, text_sub, border, success, warning, error).
//               They come from a wallpaper's two leading hues (`Roles::from_seed`, the method of SPEC part A 2.1 in our own words),
//               from one accent (`Roles::from_accent`) or from a finished `Theme` (`Roles::of_theme`: any look, with the person's
//               own colour overrides and high contrast already applied).
//   2. `Tokens` everything derived from the roles plus the person's opacity and radius: surfaces, glass plates, borders, radii.
//
// Readability: the roles are lifted until text >= 4.5:1 (the floors below are the stricter of the spec and the project rule), icons and
// status colours >= 3:1 against the background AND the surface they sit on. The alpha tiers are the DESIGN density; the guard's
// scrim (`Theme::scrim_for`) still backs text on a plate that is more see-through than `SCRIM_FLOOR`.

use crate::gfx::C;
use crate::theme::{contrast, Theme, WHITE};

// ---------------------------------------------------------------- colour helpers (HSL, as the spec derives its roles)

/// h in degrees, s and l in 0..1
pub fn hsl(h: f32, s: f32, l: f32) -> C {
    let (h, s, l) = (h.rem_euclid(360.0), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    C::from_f(r + m, g + m, b + m)
}

/// (h degrees, s, l) of a colour
pub fn to_hsl(c: C) -> (f32, f32, f32) {
    let (r, g, b) = c.rgbf();
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

/// the colour with its lightness moved in steps of 0.025 (up on a dark ground, down on a light one, at most 32 steps) until it has
/// `ratio` against the WORST of `grounds`
pub fn ensure_contrast(c: C, grounds: &[C], ratio: f32, light: bool) -> C {
    let worst = |c: C| grounds.iter().map(|g| contrast(c.alpha(1.0), g.alpha(1.0))).fold(f32::MAX, f32::min);
    let (h, s, mut l) = to_hsl(c);
    let mut out = c.alpha(1.0);
    for _ in 0..32 {
        if worst(out) >= ratio {
            return out;
        }
        l = if light { l - 0.025 } else { l + 0.025 };
        out = hsl(h, s, l);
    }
    // a hue that cannot reach the ratio by lightness alone (very saturated): go to the extreme
    let end = if light { C::hex(0x000000) } else { WHITE };
    for i in 1..=16 {
        let t = i as f32 / 16.0;
        let o = out.lerp(end, t);
        if worst(o) >= ratio {
            return o;
        }
    }
    end
}

// ---------------------------------------------------------------- lifting in a perceptual space

/// sRGB (0..1 per channel) to Oklab (L, a, b)
fn to_oklab(c: C) -> (f32, f32, f32) {
    let lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = c.rgbf();
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    (0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s)
}

/// Oklab to sRGB channels (0..1, linear light converted back); None when the colour is outside the sRGB gamut
fn from_oklab(l: f32, a: f32, b: f32) -> Option<C> {
    let (l_, m_, s_) = (l + 0.396_337_78 * a + 0.215_803_76 * b, l - 0.105_561_346 * a - 0.063_854_17 * b, l - 0.089_484_18 * a - 1.291_485_5 * b);
    let (l3, m3, s3) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    let rgb = [4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3, -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3, -0.004_196_086 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3];
    if rgb.iter().any(|v| !(-0.000_5..=1.000_5).contains(v)) {
        return None;
    }
    let gam = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    };
    Some(C::from_f(gam(rgb[0]), gam(rgb[1]), gam(rgb[2])))
}

/// the colour at lightness `l` with the hue of (a, b) and as much of the chroma `want` as the sRGB gamut allows
fn at_lightness(l: f32, a: f32, b: f32, want: f32) -> C {
    let h = b.atan2(a);
    let (mut lo, mut hi) = (0.0f32, want);
    if let Some(c) = from_oklab(l, want * h.cos(), want * h.sin()) {
        return c;
    }
    for _ in 0..18 {
        let mid = (lo + hi) / 2.0;
        if from_oklab(l, mid * h.cos(), mid * h.sin()).is_some() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    from_oklab(l, lo * h.cos(), lo * h.sin()).unwrap_or(C::hex(0x808080))
}

/// like `ensure_contrast`, but the lightness is moved in Oklch, so the hue stays and the chroma stays as high as the gamut allows at the
/// new lightness (`boost` > 1 asks for a little more chroma than the colour had). The HSL lift of `ensure_contrast` keeps the saturation
/// number while the lightness goes up, which on a dark ground turns every accent into a pastel that nobody can tell from white at 14 px
pub fn ensure_contrast_keeping_hue(c: C, grounds: &[C], ratio: f32, light: bool, boost: f32) -> C {
    let worst = |c: C| grounds.iter().map(|g| contrast(c.alpha(1.0), g.alpha(1.0))).fold(f32::MAX, f32::min);
    let (l0, a, b) = to_oklab(c);
    let want = (a * a + b * b).sqrt() * boost.max(1.0);
    if worst(c) >= ratio {
        return c.alpha(1.0);
    }
    let mut l = l0;
    for _ in 0..80 {
        l += if light { -0.01 } else { 0.01 };
        if !(0.0..=1.0).contains(&l) {
            break;
        }
        let out = at_lightness(l, a, b, want);
        if worst(out) >= ratio {
            return out;
        }
    }
    ensure_contrast(c, grounds, ratio, light)
}

fn hue_gap(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

// ---------------------------------------------------------------- the ten roles

/// the floors the roles are lifted to (WCAG ratios against the background and the surface)
pub const TEXT_MIN: f32 = 10.0;
pub const TEXT_SUB_MIN: f32 = 5.0;
pub const ACCENT_MIN: f32 = 4.6;
pub const STATUS_MIN: f32 = 4.5;
/// the least an icon or a status colour may have (project rule: icons >= 3:1)
pub const ICON_MIN: f32 = 3.0;
/// the nominal ratio small text keeps on the worst backdrop that shows through glass (a thin stroke measures about 0.85 of it: above 4.5:1)
pub const INK_NOMINAL_ACCENT: f32 = 6.3;
/// the quiet text role (14 px captions, counts, ages) loses more to antialiasing than the accent: it needs 8:1 nominal to measure 4.5:1
pub const INK_NOMINAL_SUB: f32 = 8.0;
/// accent text may ask for this much more chroma than the accent role has (as far as the gamut allows at the lifted lightness)
pub const ACCENT_INK_BOOST: f32 = 1.12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roles {
    pub background: C,
    pub surface: C,
    pub accent: C,
    pub accent2: C,
    pub text: C,
    pub text_sub: C,
    pub border: C,
    pub success: C,
    pub warning: C,
    pub error: C,
    pub light: bool,
}

/// the two leading hues of a wallpaper (or of an accent): hue in degrees, saturation 0..1
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seed {
    pub hue: f32,
    pub sat: f32,
}

/// the fallback seed of a grey picture: a calm blue
pub const GREY_SEED: Seed = Seed { hue: 215.0, sat: 0.65 };
/// the second hue sits this far from the first when the picture has no other colour
pub const SECOND_HUE_STEP: f32 = 45.0;
/// a picture's other colour counts as a second hue only this far from the first
pub const SECOND_HUE_GAP: f32 = 38.0;

impl Roles {
    /// the method of the spec: background saturation from the primary's, fixed lightness steps, then lifted to the floors.
    /// `secondary` None (or too near the primary): primary + 45 degrees
    pub fn from_seed(primary: Seed, secondary: Option<Seed>, light: bool) -> Roles {
        let ps = primary.sat.clamp(0.48, 0.88);
        let (h1, h2, s2) = match secondary.filter(|s| hue_gap(s.hue, primary.hue) >= SECOND_HUE_GAP) {
            Some(s) => (primary.hue, s.hue, s.sat.clamp(0.42, 0.86)),
            None => (primary.hue, primary.hue + SECOND_HUE_STEP, (ps * 0.92).clamp(0.42, 0.82)),
        };
        let bg_sat = (ps * 0.28).clamp(0.08, 0.22);
        if light {
            let background = hsl(h1, bg_sat, 0.96);
            let surface = hsl(h1, bg_sat * 0.95, 0.90);
            let g = [background, surface];
            Roles {
                background,
                surface,
                border: hsl(h1, bg_sat * 0.9, 0.78),
                text: ensure_contrast(hsl(h1, bg_sat * 0.5, 0.14), &g, TEXT_MIN, true),
                text_sub: ensure_contrast(hsl(h1, bg_sat * 0.45, 0.35), &g, TEXT_SUB_MIN, true),
                accent: ensure_contrast(hsl(h1, ps.clamp(0.55, 0.90), 0.42), &g, ACCENT_MIN, true),
                accent2: ensure_contrast(hsl(h2, s2.clamp(0.50, 0.86), 0.44), &g, STATUS_MIN, true),
                success: ensure_contrast(hsl(145.0, 0.55, 0.36), &g, STATUS_MIN, true),
                warning: ensure_contrast(hsl(36.0, 0.72, 0.38), &g, STATUS_MIN, true),
                error: ensure_contrast(hsl(350.0, 0.68, 0.44), &g, STATUS_MIN, true),
                light,
            }
        } else {
            let background = hsl(h1, bg_sat, 0.085);
            let surface = hsl(h1, bg_sat * 0.95, 0.155);
            let g = [background, surface];
            Roles {
                background,
                surface,
                border: hsl(h1, bg_sat * 0.9, 0.28),
                text: ensure_contrast(hsl(h1, bg_sat * 0.5, 0.91), &g, TEXT_MIN, false),
                text_sub: ensure_contrast(hsl(h1, bg_sat * 0.45, 0.70), &g, TEXT_SUB_MIN, false),
                accent: ensure_contrast(hsl(h1, ps.clamp(0.55, 0.90), 0.68), &g, ACCENT_MIN, false),
                accent2: ensure_contrast(hsl(h2, s2.clamp(0.50, 0.86), 0.72), &g, STATUS_MIN, false),
                success: ensure_contrast(hsl(142.0, 0.55, 0.68), &g, STATUS_MIN, false),
                warning: ensure_contrast(hsl(40.0, 0.78, 0.72), &g, STATUS_MIN, false),
                error: ensure_contrast(hsl(350.0, 0.76, 0.68), &g, STATUS_MIN, false),
                light,
            }
        }
    }

    /// the seed of a colour: its hue and saturation (a grey colour has no hue worth following: the grey fallback)
    pub fn seed_of(c: C) -> Seed {
        let (h, s, _) = to_hsl(c);
        if s < 0.08 {
            GREY_SEED
        } else {
            Seed { hue: h, sat: s }
        }
    }

    /// from the person's accent (and the second accent when they have one): the neutral colours follow the accent's hue, the accent itself
    /// stays the person's colour and is only lifted where it would not read
    pub fn from_accent(accent: C, accent2: Option<C>, light: bool) -> Roles {
        let mut r = Roles::from_seed(Roles::seed_of(accent), accent2.map(Roles::seed_of), light);
        let g = [r.background, r.surface];
        r.accent = ensure_contrast(accent, &g, ACCENT_MIN, light);
        if let Some(a2) = accent2 {
            r.accent2 = ensure_contrast(a2, &g, STATUS_MIN, light);
        }
        r
    }

    /// how much of the accent's hue the neutral colours (background, surface, text, border) keep: 1 = as designed, 0 = plain greys. The
    /// person's `tint` slider; the accent itself is never touched
    pub fn with_tint(mut self, tint: f32) -> Roles {
        let k = tint.clamp(0.0, 1.0);
        if k < 1.0 {
            let grey = |c: C| {
                let (r, g, b) = c.rgbf();
                let y = 0.299 * r + 0.587 * g + 0.114 * b;
                C::from_f(y, y, y).alpha(c.a() as f32 / 255.0).lerp(c, k)
            };
            for c in [&mut self.background, &mut self.surface, &mut self.text, &mut self.text_sub, &mut self.border] {
                *c = grey(*c);
            }
        }
        self
    }

    /// the roles of an existing theme: any look, the person's colour overrides and high contrast included
    pub fn of_theme(t: &Theme) -> Roles {
        Roles {
            background: t.bg.alpha(1.0),
            surface: t.surface.alpha(1.0),
            accent: t.red,
            accent2: t.accent2,
            text: t.text,
            text_sub: t.text_dim,
            border: t.border,
            success: t.ok,
            warning: t.warn,
            error: t.err,
            light: t.light,
        }
    }

    /// the ink of a line icon: `c` lifted (in lightness steps) until it has `ICON_MIN` (3:1) on both grounds; a colour that has it is kept
    pub fn icon_ink(&self, c: C) -> C {
        if self.on_grounds(c) >= ICON_MIN {
            return c;
        }
        ensure_contrast(c, &[self.background, self.surface], ICON_MIN, self.light)
    }
    /// quiet icons (the bar, the control panel's tiles that are off): the secondary text role
    pub fn icon(&self) -> C {
        self.icon_ink(self.text_sub)
    }
    /// icons that are on or selected: the accent
    pub fn icon_active(&self) -> C {
        self.icon_ink(self.accent)
    }

    /// the smallest ratio of `c` against the two grounds the roles are drawn on
    pub fn on_grounds(&self, c: C) -> f32 {
        [self.background, self.surface].iter().map(|g| contrast(c.alpha(1.0), *g)).fold(f32::MAX, f32::min)
    }
}

// ---------------------------------------------------------------- the scales (constants: the same for every look)

/// the spacing scale, logical px at scale 1 (base unit 4)
pub const SPACE: [i32; 10] = [2, 4, 6, 8, 10, 12, 14, 16, 18, 24];
pub const GAP_ROW: i32 = 8;
pub const GAP_ISLAND: i32 = 8;
pub const GAP_INNER: i32 = 6;
pub const PAD_CARD: i32 = 16;
pub const PAD_POPUP: i32 = 16;

/// the type scale, logical px (bar and popup text are small on purpose: dense, quiet type)
pub mod ty {
    // The faces are Tiny5-fitted: a sans of size N draws about 0.875 N px tall. Helper text must reach 12 px real, so nothing in the Orbit
    // family is smaller than 14 here (it was 8..12: 7 to 10 px real, the 'tiny' toasts and menus of the owner's report)
    pub const MICRO: i32 = 14;
    pub const CAPTION: i32 = 14;
    pub const SMALL: i32 = 14;
    pub const BODY: i32 = 16;
    pub const TITLE: i32 = 17;
    pub const BAR: i32 = 13;
    pub const HEAD: i32 = 14;
    pub const HEAD_LG: i32 = 16;
    pub const PAGE: i32 = 20;
    pub const BIG: i32 = 24;
    /// the clock widget's digits follow the card: clamp(28, 64, height * 0.38)
    pub fn clock_digits(card_h: i32) -> i32 {
        ((card_h as f32 * 0.38).round() as i32).clamp(28, 64)
    }
    /// the date line: clamp(11, 18, height * 0.12)
    pub fn clock_date(card_h: i32) -> i32 {
        ((card_h as f32 * 0.12).round() as i32).clamp(11, 18)
    }
}

/// control sizes, logical px
pub mod size {
    pub const ICON_BTN: i32 = 32;
    pub const ICON: i32 = 17;
    /// the smallest glyph of a dropdown, menu or toast (header tiles, list rows, close and action icons); the hit target around it is 28 or more
    pub const GLYPH: i32 = 16;
    /// the height of a choice row (one of a list) and the step to the next
    pub const CHOICE_H: i32 = 32;
    pub const TILE_H: i32 = 58;
    pub const TRACK_H: i32 = 6;
    pub const THUMB: i32 = 14;
    pub const THUMB_PRESSED: i32 = 18;
    pub const SWITCH_W: i32 = 34;
    pub const SWITCH_H: i32 = 18;
    pub const FIELD_H: i32 = 30;
    pub const BUTTON_H: i32 = 28;
    pub const CHIP_H: i32 = 28;
    pub const ROW_H: i32 = 36;
    pub const BAR_H: i32 = 40;
    pub const BAR_TOP: i32 = 6;
    pub const SIDEBAR_W: i32 = 208;
}

/// the radius scale. It follows the person's global `radius` (the large radius IS the global one): small 1/2, medium 3/4, extra-large 5/4
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radii {
    pub sm: i32,
    pub md: i32,
    pub lg: i32,
    pub xl: i32,
}

/// the radius of a pill: half the height of the thing
pub fn pill(h: i32) -> i32 {
    h / 2
}

impl Radii {
    pub fn from_global(radius: i32) -> Radii {
        let lg = radius.clamp(0, 64);
        Radii { sm: lg / 2, md: lg * 3 / 4, lg, xl: (lg * 5 / 4).min(80) }
    }
}

/// the default global radius of the Orbit look (the large radius of the spec)
pub const ORBIT_RADIUS: i32 = 16;
/// how much of the person's `glass` a popup plate keeps. Was 0.82 over a lighter fill, which let 34% of the wallpaper through at glass 0.8 (now 24%) and
/// made every dropdown 55% brighter than the same dropdown of the hybrid look (lum 29 -> 45 over a mid wallpaper); now the dropdowns are
/// as dense and as dark as the hybrid ones. Nothing in the look washes or brightens the surfaces behind it
pub const POPUP_DENSITY: f32 = 0.95;
/// how far the dark popup fill is pulled toward black so a dropdown lands at the brightness of the hybrid look's (about 31 over a mid wallpaper)
pub const POPUP_SHADE: f32 = 0.30;
/// the default glass multiplier of the Orbit look
pub const ORBIT_OPACITY: f32 = 0.8;

/// a shadow: blur radius px, alpha, offset down
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowTok {
    pub blur: i32,
    pub alpha: f32,
    pub dy: i32,
}

/// the text on an accent fill: the dark ink or the light one, whichever has the better contrast (never below 4.5 for a role that passed `ACCENT_MIN`)
pub fn on_accent(accent: C) -> C {
    let best = |a: C, b: C| if contrast(a, accent) >= contrast(b, accent) { a } else { b };
    let soft = best(C::hex(0x11111b), C::hex(0xf5f7ff));
    // a mid-tone accent (violet, blue) is under 4.5:1 for both soft inks: pure black or white always reaches it (the worst case is 4.58:1)
    if contrast(soft, accent) >= 4.5 {
        soft
    } else {
        best(C::hex(0x000000), C::hex(0xffffff))
    }
}

// ---------------------------------------------------------------- the derived tokens

/// what a plate is made of: fill (alpha included), border, radius and shadow; `blur` is the default for the surface (the compositor's
/// strength is one global number: this is only the on or off of the surface's own rectangle)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateTok {
    pub fill: C,
    pub border: C,
    pub radius: i32,
    pub shadow: Option<ShadowTok>,
    pub blur: bool,
}

/// the kinds of plate the Orbit look draws
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plate {
    Bar,
    Popup,
    PopupSolid,
    Card,
    Window,
    Toast,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    pub bar: C,
    pub bar_hover: C,
    pub bar_active: C,
    pub popup: C,
    pub popup_solid: C,
    pub card: C,
    pub card_hover: C,
    pub card_active: C,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Borders {
    pub glass: C,
    pub glass_hover: C,
    pub focus: C,
    pub soft: C,
    /// the 1 px top highlight line of a plate
    pub highlight: C,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub roles: Roles,
    /// the glass multiplier (the person's `glass`)
    pub opacity: f32,
    pub radii: Radii,
    pub bg_crust: C,
    pub bg_mantle: C,
    pub bg_base: C,
    pub surface_hover: C,
    pub surface_active: C,
    pub accent_hover: C,
    pub on_accent: C,
    /// the accent as the colour of small TEXT (chip labels, action buttons, app names): lifted until it reads on the worst backdrop that can
    /// show through the glass (fills and rings keep `roles.accent`)
    pub accent_ink: C,
    pub text_muted: C,
    pub glass: Glass,
    pub border: Borders,
    /// the "on" tile: accent at 0.15 fill, 0.50 border
    pub tile_on_fill: C,
    pub tile_on_border: C,
    pub shadow_popup: ShadowTok,
    pub shadow_bar: ShadowTok,
}

impl Tokens {
    /// `opacity` is the glass multiplier (0..1, the person's `glass`), `radius` the global corner radius
    pub fn derive(roles: Roles, opacity: f32, radius: i32) -> Tokens {
        let r = roles;
        let o = opacity.clamp(0.0, 1.0);
        let white = WHITE;
        let a = |c: C, k: f32| c.alpha((k * o).clamp(0.0, 1.0));
        let mix = |x: C, y: C, t: f32| x.alpha(1.0).lerp(y.alpha(1.0), t);
        let bg_mix = |t: f32| mix(r.background, r.surface, t);
        let surf = |t: f32| mix(r.surface, white, t);
        let hl = if r.light { 0.35 } else { 0.07 };
        // the dark plates that sit directly on the wallpaper are pulled toward black (never lighter than the hybrid look's)
        let deep = |c: C| if r.light { c } else { c.lerp(C::hex(0x000000), POPUP_SHADE) };
        Tokens {
            roles,
            opacity: o,
            radii: Radii::from_global(radius),
            bg_crust: r.background,
            bg_mantle: bg_mix(0.20),
            bg_base: bg_mix(0.41),
            surface_hover: surf(0.09),
            surface_active: surf(0.20),
            accent_hover: mix(r.accent, white, 0.35),
            on_accent: on_accent(r.accent),
            accent_ink: r.accent,
            text_muted: if r.light { C::hex(0x6c6f85) } else { C::hex(0x6c7086) },
            glass: Glass {
                bar: a(deep(bg_mix(0.30)), 0.72),
                bar_hover: a(bg_mix(0.90), 0.82),
                bar_active: a(surf(0.07), 0.90),
                popup: a(deep(bg_mix(0.04)), POPUP_DENSITY),
                popup_solid: a(if r.light { bg_mix(0.16) } else { bg_mix(0.16).lerp(C::hex(0x000000), POPUP_SHADE / 2.0) }, 0.96),
                card: a(r.surface, 0.60),
                card_hover: a(surf(0.075), 0.75),
                card_active: a(surf(0.15), 0.85),
            },
            border: Borders {
                glass: r.border.alpha(0.55),
                glass_hover: r.border.alpha(0.95),
                focus: r.accent.alpha(0.50),
                soft: r.border.alpha(0.25),
                highlight: white.alpha(hl),
            },
            tile_on_fill: r.accent.alpha(0.15),
            tile_on_border: r.accent.alpha(0.50),
            shadow_popup: ShadowTok { blur: 16, alpha: 0.35, dy: 4 },
            shadow_bar: ShadowTok { blur: 8, alpha: 0.25, dy: 2 },
        }
    }

    /// the tokens of a finished theme (any look): `glass` and `radius` are the person's settings
    pub fn of_theme(t: &Theme, radius: i32) -> Tokens {
        let mut k = Tokens::derive(Roles::of_theme(t), t.glass, radius);
        // text on see-through glass: the ground is the theme's background with the worst wallpaper (white behind a dark theme, black behind a
        // light one) showing through as much as the guard allows; the accent and the quiet text are lifted to 6.3:1 (accent) and 8:1 (quiet text) there (small strokes lose
        // about a third of the nominal ratio to antialiasing)
        if t.plate_floor > 0.0 {
            let worst = if t.light { C::hex(0x000000) } else { WHITE };
            let ground = t.bg.alpha(1.0).lerp(worst, 1.0 - t.plate_floor);
            // accent text mostly sits on an accent tint (a selected pill, a chip): that tint is part of the ground
            let tinted = ground.lerp(k.roles.accent, 0.25);
            k.accent_ink = ensure_contrast_keeping_hue(k.roles.accent, &[ground, tinted], INK_NOMINAL_ACCENT, t.light, ACCENT_INK_BOOST);
            k.roles.text_sub = ensure_contrast(k.roles.text_sub, &[ground], INK_NOMINAL_SUB, t.light);
        } else {
            k.accent_ink = k.roles.accent;
        }
        k
    }

    /// the default plate of a kind: the starting point that a per-surface setting then adjusts (shell/src/overrides.rs `effective`)
    pub fn plate(&self, kind: Plate) -> PlateTok {
        let g = &self.glass;
        let rd = &self.radii;
        let (fill, radius, shadow, blur) = match kind {
            Plate::Bar => (g.bar, rd.xl, Some(self.shadow_bar), true),
            Plate::Popup => (g.popup, rd.lg, Some(self.shadow_popup), true),
            Plate::PopupSolid => (g.popup_solid, rd.lg, Some(self.shadow_popup), true),
            Plate::Card => (g.card, rd.lg, None, false),
            Plate::Window => (g.popup_solid, rd.xl, Some(self.shadow_popup), true),
            Plate::Toast => (g.popup, rd.md, Some(self.shadow_popup), true),
        };
        PlateTok { fill, border: self.border.glass, radius, shadow, blur }
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    /// the lift in Oklch keeps the hue and more chroma than the HSL lift at the same contrast
    #[test]
    fn accent_ink_keeps_its_colour() {
        let ground = C::hex(0x3a3846);
        for acc in [0x8b6cf6u32, 0x3b82f6, 0x14b8a6, 0xf43f5e, 0xf59e0b, 0x22c55e] {
            let c = C::hex(acc);
            let ok = ensure_contrast_keeping_hue(c, &[ground], 6.3, false, 1.0);
            let hs = ensure_contrast(c, &[ground], 6.3, false);
            assert!(contrast(ok, ground) >= 6.3, "{acc:x}: {}", contrast(ok, ground));
            let chroma = |c: C| {
                let (_, a, b) = to_oklab(c);
                (a * a + b * b).sqrt()
            };
            let hue = |c: C| {
                let (_, a, b) = to_oklab(c);
                b.atan2(a).to_degrees()
            };
            eprintln!("{acc:06x}: hsl {} chroma {:.3} | oklch {} chroma {:.3}", hs.hex_str(), chroma(hs), ok.hex_str(), chroma(ok));
            assert!(chroma(ok) + 0.004 >= chroma(hs).min(chroma(c)), "{acc:x}");
            let d = (hue(ok) - hue(c)).rem_euclid(360.0);
            assert!(d.min(360.0 - d) < 6.0, "{acc:x} hue moved {d}");
        }
    }

    use super::*;

    fn all_grounds(r: &Roles) -> [C; 2] {
        [r.background, r.surface]
    }

    fn check(r: &Roles, who: &str) {
        let g = all_grounds(r);
        let worst = |c: C| g.iter().map(|b| contrast(c, *b)).fold(f32::MAX, f32::min);
        for (name, c, need) in [("text", r.text, TEXT_MIN), ("text_sub", r.text_sub, TEXT_SUB_MIN), ("accent", r.accent, ACCENT_MIN), ("accent2", r.accent2, STATUS_MIN), ("success", r.success, STATUS_MIN), ("warning", r.warning, STATUS_MIN), ("error", r.error, STATUS_MIN)] {
            let got = worst(c);
            assert!(got >= need - 0.02, "{who}: {name} has {got:.2}:1 on the worst ground, needs {need}");
            assert!(got >= ICON_MIN, "{who}: {name} as an icon");
        }
    }

    /// line icons read at 3:1 on both grounds whatever the hue, in both modes, and whatever colour a caller asks for
    #[test]
    fn icon_inks_reach_three_to_one() {
        for light in [false, true] {
            for h in (0..360).step_by(15) {
                for s in [0.0f32, 0.4, 1.0] {
                    let r = Roles::from_seed(Seed { hue: h as f32, sat: s }, None, light);
                    for c in [r.icon(), r.icon_active(), r.icon_ink(C::hex(0x808080)), r.icon_ink(r.background), r.icon_ink(r.surface), r.icon_ink(C::hex(0xffff00)), r.icon_ink(C::hex(0x101010))] {
                        assert!(r.on_grounds(c) >= ICON_MIN - 0.02, "hue {h} sat {s} light {light}: {:.2}:1", r.on_grounds(c));
                    }
                }
            }
        }
    }

    #[test]
    fn hsl_round_trips_and_matches_known_colours() {
        assert_eq!(hsl(0.0, 1.0, 0.5), C::hex(0xff0000));
        assert_eq!(hsl(120.0, 1.0, 0.5), C::hex(0x00ff00));
        assert_eq!(hsl(240.0, 1.0, 0.25), C::hex(0x000080));
        for c in [0x89b4fa, 0x11111b, 0xf38ba8, 0x808080] {
            let (h, s, l) = to_hsl(C::hex(c));
            let back = hsl(h, s, l);
            for sh in [16, 8, 0] {
                let d = ((back.0 >> sh) & 255) as i32 - ((C::hex(c).0 >> sh) & 255) as i32;
                assert!(d.abs() <= 1, "{c:06x}");
            }
        }
    }

    #[test]
    fn every_hue_and_saturation_keeps_the_floors_light_and_dark() {
        for light in [false, true] {
            for h in (0..360).step_by(10) {
                for s in [0.0f32, 0.2, 0.5, 0.75, 1.0] {
                    let r = Roles::from_seed(Seed { hue: h as f32, sat: s }, None, light);
                    check(&r, &format!("hue {h} sat {s} light {light}"));
                    let second = Roles::from_seed(Seed { hue: h as f32, sat: s }, Some(Seed { hue: h as f32 + 120.0, sat: 0.8 }), light);
                    check(&second, &format!("hue {h}+120 light {light}"));
                    assert_eq!(second.light, light);
                }
            }
        }
    }

    #[test]
    fn a_second_hue_too_near_the_first_is_replaced_by_plus_45() {
        let near = Roles::from_seed(Seed { hue: 200.0, sat: 0.7 }, Some(Seed { hue: 210.0, sat: 0.7 }), false);
        let none = Roles::from_seed(Seed { hue: 200.0, sat: 0.7 }, None, false);
        assert_eq!(near.accent2, none.accent2);
        let far = Roles::from_seed(Seed { hue: 200.0, sat: 0.7 }, Some(Seed { hue: 330.0, sat: 0.7 }), false);
        assert_ne!(far.accent2, none.accent2);
    }

    #[test]
    fn the_background_is_dark_in_dark_mode_and_light_in_light_mode() {
        let d = Roles::from_seed(Seed { hue: 30.0, sat: 0.9 }, None, false);
        let l = Roles::from_seed(Seed { hue: 30.0, sat: 0.9 }, None, true);
        assert!(crate::theme::lightness(d.background) < 0.2 && crate::theme::lightness(l.background) > 0.9);
        assert!(contrast(d.text, d.background) >= 10.0 && contrast(l.text, l.background) >= 10.0);
    }

    #[test]
    fn a_persons_accent_stays_theirs_unless_it_cannot_be_read() {
        let a = C::hex(0x89b4fa);
        let r = Roles::from_accent(a, None, false);
        assert_eq!(r.accent, a, "it already reads on the dark ground");
        // a dark accent on the dark ground is lifted, and stays the same hue family
        let dark = Roles::from_accent(C::hex(0x1a2a6c), None, false);
        assert!(dark.on_grounds(dark.accent) >= ACCENT_MIN - 0.02);
        let (h0, _, _) = to_hsl(C::hex(0x1a2a6c));
        let (h1, _, _) = to_hsl(dark.accent);
        assert!(hue_gap(h0, h1) < 12.0, "{h0} -> {h1}");
        // a pale accent on paper goes darker
        let pale = Roles::from_accent(C::hex(0xf9e2af), Some(C::hex(0xcba6f7)), true);
        assert!(pale.on_grounds(pale.accent) >= ACCENT_MIN - 0.02 && pale.on_grounds(pale.accent2) >= STATUS_MIN - 0.02);
    }

    /// the grey picture has no hue: the fallback seed gives a calm blue, never a random tint
    #[test]
    fn grey_accents_fall_back_to_the_calm_blue() {
        let s = Roles::seed_of(C::hex(0x808080));
        assert_eq!(s, GREY_SEED);
        check(&Roles::from_accent(C::hex(0x808080), None, false), "grey dark");
        check(&Roles::from_accent(C::hex(0x808080), None, true), "grey light");
    }

    /// the Orbit plates never brighten what is behind them (owner report 2026-12-24): at the owner's glass 0.8 over a mid-grey wallpaper (75) the
    /// popup and the bar land at the hybrid look's brightness (about 29) or below, in the dark mode
    #[test]
    fn plates_do_not_brighten_a_mid_wallpaper() {
        let r = Roles::from_seed(Seed { hue: 222.0, sat: 0.6 }, None, false);
        let t = Tokens::derive(r, 0.8, 16);
        let wall = 75.0;
        let lum = |c: C| 0.299 * c.rgbf().0 * 255.0 + 0.587 * c.rgbf().1 * 255.0 + 0.114 * c.rgbf().2 * 255.0;
        let over = |c: C| {
            let a = c.a() as f32 / 255.0;
            a * lum(c) + (1.0 - a) * wall
        };
        assert!(over(t.glass.popup) <= 30.0, "popup {:.1}", over(t.glass.popup));
        assert!(over(t.glass.popup_solid) <= 34.0, "solid popup {:.1}", over(t.glass.popup_solid));
        assert!(over(t.glass.bar) <= 45.0, "bar {:.1}", over(t.glass.bar));
    }

    #[test]
    fn the_glass_tiers_follow_the_spec_and_the_opacity() {
        let r = Roles::from_seed(Seed { hue: 200.0, sat: 0.6 }, None, false);
        let t = Tokens::derive(r, 1.0, 16);
        assert_eq!(t.glass.bar.a(), (0.72f32 * 255.0).round() as u32);
        assert_eq!(t.glass.popup.a(), (POPUP_DENSITY * 255.0).round() as u32);
        assert_eq!(t.glass.popup_solid.a(), (0.96f32 * 255.0).round() as u32);
        assert_eq!(t.glass.card.a(), (0.60f32 * 255.0).round() as u32);
        let half = Tokens::derive(r, 0.5, 16);
        assert_eq!(half.glass.bar.a(), (0.36f32 * 255.0).round() as u32);
        // the colours do not move with the opacity
        assert_eq!(half.glass.popup.0 & 0xffffff, t.glass.popup.0 & 0xffffff);
        // tiers keep their order: a hover is denser than the idle plate
        assert!(t.glass.bar_hover.a() > t.glass.bar.a() && t.glass.card_active.a() > t.glass.card_hover.a() && t.glass.card_hover.a() > t.glass.card.a());
        // the borders are the spec's alphas, 1 px lines
        assert_eq!(t.border.glass.a(), (0.55f32 * 255.0).round() as u32);
        assert_eq!(t.border.focus.0 & 0xffffff, r.accent.0 & 0xffffff);
        // the highlight rises on paper
        let l = Tokens::derive(Roles::from_seed(Seed { hue: 200.0, sat: 0.6 }, None, true), 1.0, 16);
        assert!(l.border.highlight.a() > t.border.highlight.a());
    }

    #[test]
    fn the_text_on_an_accent_is_readable() {
        for light in [false, true] {
            for h in (0..360).step_by(15) {
                let r = Roles::from_seed(Seed { hue: h as f32, sat: 0.8 }, None, light);
                let t = Tokens::derive(r, 0.8, 16);
                assert!(contrast(t.on_accent, r.accent) >= 4.5, "hue {h} light {light}: {:.2}", contrast(t.on_accent, r.accent));
                assert!(contrast(t.text_muted, r.background) >= 3.0 || light, "muted text keeps its place, hue {h}");
            }
        }
    }

    #[test]
    fn radii_follow_the_global_radius() {
        assert_eq!(Radii::from_global(16), Radii { sm: 8, md: 12, lg: 16, xl: 20 });
        assert_eq!(Radii::from_global(0), Radii { sm: 0, md: 0, lg: 0, xl: 0 });
        let big = Radii::from_global(200);
        assert_eq!(big.lg, 64);
        assert!(big.sm <= big.md && big.md <= big.lg && big.lg <= big.xl);
        assert_eq!(pill(40), 20);
        let t = Tokens::derive(Roles::from_seed(GREY_SEED, None, false), 0.8, 10);
        assert_eq!(t.plate(Plate::Popup).radius, 10);
        assert_eq!(t.plate(Plate::Bar).radius, 12);
    }

    #[test]
    fn the_clock_scale_is_clamped() {
        assert_eq!(ty::clock_digits(150), 57);
        assert_eq!(ty::clock_digits(40), 28);
        assert_eq!(ty::clock_digits(900), 64);
        assert_eq!(ty::clock_date(150), 18);
        assert_eq!(ty::clock_date(40), 11);
    }

    #[test]
    fn the_tint_slider_greys_the_neutrals_but_never_the_accent() {
        let r = Roles::from_accent(C::hex(0x7c5cff), None, false);
        let g = r.clone().with_tint(0.0);
        let (br, bg, bb) = g.background.rgbf();
        assert!((br - bg).abs() < 0.01 && (bg - bb).abs() < 0.01, "the background is grey at tint 0");
        assert_eq!(g.accent, r.accent);
        assert_eq!(r.clone().with_tint(1.0).background, r.background);
    }

    #[test]
    fn the_spacing_scale_is_on_the_grid_of_two() {
        assert!(SPACE.windows(2).all(|w| w[0] < w[1]) && SPACE.iter().all(|v| v % 2 == 0));
    }

    #[test]
    fn tokens_of_a_theme_keep_its_colours() {
        let th = Theme::new(0xa78bfa, 1.0, 0.6, 0.0, 1.0, false);
        let t = Tokens::of_theme(&th, 16);
        assert_eq!(t.roles.accent, th.red);
        assert_eq!(t.opacity, 0.6);
        assert_eq!(t.roles.error, th.err);
    }
}
