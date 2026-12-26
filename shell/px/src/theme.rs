// Тема из одного акцента: все оттенки выводятся из него.
// Набор цветов уходит в ~/.local/state/neri/palette.json — по нему tools/theme.py
// перекрашивает Qt, KDE, GTK, kitty, fastfetch, рамки niri и рисует обои.

use crate::gfx::C;

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub accent: u32,
}

pub const PRESETS: &[Preset] = &[
    // Neri: сиреневый на тёмном графите; первый в списке и палитра по умолчанию
    Preset { id: "neri", name: "Neri", accent: 0xa78bfa },
    Preset { id: "blood", name: "кровь", accent: 0xc4161c },
    Preset { id: "ash", name: "пепел", accent: 0xa8a29c },
    Preset { id: "sakura", name: "сакура", accent: 0xd9577c },
    Preset { id: "amber", name: "янтарь", accent: 0xd98e1f },
    Preset { id: "venom", name: "яд", accent: 0x5fae34 },
    Preset { id: "ice", name: "лёд", accent: 0x3a9fd0 },
    Preset { id: "dusk", name: "сумрак", accent: 0x8a5cf0 },
];

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub bg: C,
    pub panel: C,
    pub surface: C,
    pub surface_hi: C,
    pub code_bg: C,
    pub border: C,
    pub dim: C,
    pub red: C,
    pub blood: C,
    pub glow: C,
    pub ember: C,
    pub selection: C,
    pub text: C,
    pub text_dim: C,
    pub text_faint: C,
    pub on_accent: C,
    /// самый контрастный текст (наведение, выбранное): белый в тёмной теме, почти чёрный в светлой
    pub text_hi: C,
    /// жёсткая пиксельная тень под панелями и кнопками
    pub shade: C,
    pub ok: C,
    pub warn: C,
    /// a destructive action (delete, reset): red whatever the accent is, so it never looks like a selected thing
    pub err: C,
    /// the second accent (Orbit look, wallpaper's second colour); other looks derive it from the accent
    pub accent2: C,
    pub glass: f32,
    /// the density the readability guard keeps behind text (`SCRIM_FLOOR`); 0 with the guard off
    pub plate_floor: f32,
    pub light: bool,
}

pub const WHITE: C = C(0xffffffff);
pub const CLEAR: C = C(0);

fn hsv(c: C) -> (f32, f32, f32) {
    let (r, g, b) = c.rgbf();
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

fn from_hsv(h: f32, s: f32, v: f32) -> C {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match (i as i32).rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    C::from_f(r, g, b)
}

/// Qt.lighter / Qt.darker: яркость в HSV, лишнее — из насыщенности
pub fn scale_v(c: C, k: f32) -> C {
    let (h, mut s, mut v) = hsv(c);
    v *= k;
    if v > 1.0 {
        s = (s - (v - 1.0)).max(0.0);
        v = 1.0;
    }
    from_hsv(h, s, v)
}

/// относительная яркость по WCAG 2.x
fn luminance(c: C) -> f32 {
    let (r, g, b) = c.rgbf();
    let f = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
}

/// коэффициент контраста двух цветов по WCAG: от 1 (одинаковые) до 21 (чёрный на белом)
pub fn contrast(a: C, b: C) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// сдвинуть `fg` к `toward` ровно до контраста `ratio` с самым трудным из фонов (двоичный поиск); уже хватает — без изменений
fn lift_to(fg: C, bgs: &[C], ratio: f32, toward: C) -> C {
    let worst = |c: C| bgs.iter().map(|b| contrast(c.alpha(1.0), b.alpha(1.0))).fold(f32::MAX, f32::min);
    let fg = fg.alpha(1.0);
    if worst(fg) >= ratio {
        return fg;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..16 {
        let mid = (lo + hi) / 2.0;
        if worst(fg.lerp(toward, mid)) >= ratio {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    fg.lerp(toward, hi)
}

/// K-12 (readability guard): the contrast the two quieter text roles keep against the backgrounds they are drawn on; where a panel is
/// more see-through than `SCRIM_FLOOR` a backing behind the text makes up the density (`scrim_for`)
const DIM_MIN: f32 = 7.0;
const FAINT_MIN: f32 = 5.6;

/// the density the guard keeps behind every text: where the panel is less dense than this, a backing makes up the difference
pub const SCRIM_FLOOR: f32 = 0.80;

/// the alpha of a backing that brings a plate of density `plate` (0..1) up to `floor` behind the text: 1-(1-plate)(1-s) = floor.
/// Zero where the plate is dense enough already (nothing is drawn: the default look is untouched)
pub fn scrim_alpha(plate: f32, floor: f32) -> f32 {
    let plate = plate.clamp(0.0, 0.99);
    if floor <= 0.0 || plate >= floor {
        return 0.0;
    }
    (1.0 - (1.0 - floor) / (1.0 - plate)).clamp(0.0, 1.0)
}

/// the text on a fill: `dark` or white, whichever reaches the higher WCAG contrast on `fill` (a lightness guess left amber at 2.6:1)
pub fn ink_on(fill: C, dark: C) -> C {
    if contrast(dark, fill) >= contrast(WHITE, fill) {
        dark
    } else {
        WHITE
    }
}

pub fn lightness(c: C) -> f32 {
    let (r, g, b) = c.rgbf();
    (r.max(g).max(b) + r.min(g).min(b)) / 2.0
}

pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    u32::from_str_radix(h, 16).ok()
}

impl Theme {
    /// lift — насколько поднять тёмные фоны к светлому графиту; inner — плотность карточек и
    /// графиков внутри панелей (0.2 — почти прозрачные, 1 — сплошные); light — светлая тема
    pub fn new(accent: u32, tint: f32, glass: f32, lift: f32, inner: f32, light: bool) -> Theme {
        Theme::build(accent, tint, glass, lift, inner, light).readable()
    }

    /// the same theme without the readability guard (settings → colors → «readability guard» off): panels may be as see-through as the person
    /// sets them, and the quieter text roles keep the palette's own colours
    pub fn new_unguarded(accent: u32, tint: f32, glass: f32, lift: f32, inner: f32, light: bool) -> Theme {
        let mut t = Theme::build(accent, tint, glass, lift, inner, light);
        t.plate_floor = 0.0;
        t
    }

    /// the quieter text roles keep their hierarchy but never fall under the floor against the backgrounds they are drawn on (they are
    /// moved toward the text colour only as far as needed: the look stays recognisable). The plates' own floor is `glass_bg`/`glass_panel`
    fn readable(mut self) -> Theme {
        let toward = if self.light { C::hex(0x000000) } else { WHITE };
        let bgs = [self.bg, self.panel, self.surface.alpha(1.0), self.surface_hi.alpha(1.0), self.code_bg.alpha(1.0)];
        self.text_dim = lift_to(self.text_dim, &bgs, DIM_MIN, toward);
        self.text_faint = lift_to(self.text_faint, &bgs, FAINT_MIN, toward);
        self
    }

    /// the main text of the Orbit look keeps 11:1 against the worst wallpaper that can show through its glass (a fifth of it, `SCRIM_FLOOR`),
    /// so a tip or a card on a bright picture reads as well as on a dark one; only ever lifted
    fn text_on_glass(mut self) -> Theme {
        let worst = if self.light { C::hex(0x000000) } else { WHITE };
        let ground = self.bg.alpha(1.0).lerp(worst, 1.0 - SCRIM_FLOOR);
        self.text = crate::tokens::ensure_contrast(self.text, &[ground], 11.0, self.light);
        self
    }

    fn build(accent: u32, tint: f32, glass: f32, lift: f32, inner: f32, light: bool) -> Theme {
        if light {
            return Theme::light(accent, tint, glass, lift, inner);
        }
        let a = C::hex(accent);
        let light = C::hex(0x4a4242).lerp(a, 0.12 * tint);
        let lift = lift.clamp(0.0, 1.0) * 0.55;
        let mix = |base: u32, k: f32| C::hex(base).lerp(a, k).lerp(light, lift);
        let inner = inner.clamp(0.2, 1.0);
        let bg = mix(0x080707, 0.035 * tint);
        let panel = mix(0x0e0c0c, 0.055 * tint);
        Theme {
            bg,
            panel,
            surface: mix(0x161313, 0.08 * tint).alpha(inner),
            surface_hi: mix(0x1f1b1b, 0.12 * tint).alpha(inner.max(0.5)),
            code_bg: mix(0x050404, 0.02 * tint).alpha(inner),
            border: panel.lerp(a, 0.3),
            dim: panel.lerp(a, 0.45),
            red: a,
            blood: scale_v(a, 1.0 / 1.6),
            glow: scale_v(a, 1.0 / 1.15),
            ember: scale_v(a, 1.3),
            selection: bg.lerp(a, 0.55),
            text: mix(0xebe5e4, 0.05),
            text_dim: mix(0x8c8282, 0.12),
            text_faint: mix(0x5c5252, 0.1),
            on_accent: ink_on(a, C::hex(0x0b0909)),
            text_hi: WHITE,
            shade: C(0xb4000000),
            ok: C::hex(0x78c878),
            warn: C::hex(0xffaa28),
            err: C::hex(0xb53b3b),
            accent2: scale_v(a, 1.3),
            glass,
            plate_floor: SCRIM_FLOOR,
            light: false,
        }
    }

    /// the Orbit look's theme: the ten roles of `tokens::Roles` fill the legacy slots every surface already reads (so the old drawing code
    /// recolours at once), `glass` is the person's opacity, `inner` the density of cards
    pub fn from_roles(r: &crate::tokens::Roles, glass: f32, inner: f32) -> Theme {
        let a = r.accent;
        let inner = inner.clamp(0.2, 1.0);
        let mix = |t: f32| r.background.lerp(r.surface, t);
        let up = |c: C, k: f32| if r.light { scale_v(c, 1.0 / k) } else { scale_v(c, k) };
        Theme {
            bg: r.background,
            panel: mix(0.20),
            surface: r.surface.alpha(inner),
            surface_hi: r.surface.lerp(if r.light { C::hex(0x000000) } else { WHITE }, 0.09).alpha(inner.max(0.5)),
            code_bg: r.background.alpha(inner),
            border: r.border,
            dim: r.border.lerp(a, 0.45),
            red: a,
            blood: scale_v(a, 1.0 / 1.6),
            glow: scale_v(a, 1.0 / 1.15),
            ember: up(a, 1.3),
            selection: r.background.lerp(a, if r.light { 0.3 } else { 0.55 }),
            text: r.text,
            text_dim: r.text_sub,
            text_faint: if r.light { C::hex(0x6c6f85) } else { C::hex(0x6c7086) }.lerp(r.text_sub, 0.35),
            on_accent: ink_on(a, C::hex(0x11111b)),
            text_hi: if r.light { C::hex(0x000000) } else { WHITE },
            shade: if r.light { r.text.alpha(0.32) } else { C(0xb4000000) },
            ok: r.success,
            warn: r.warning,
            err: r.error,
            accent2: r.accent2,
            glass,
            plate_floor: SCRIM_FLOOR,
            light: r.light,
        }
        .readable()
        .text_on_glass()
    }

    /// светлая тема: бумага вместо графита. Акцент темнеет, пока не станет читаться на светлом
    /// фоне (пепел, янтарь, лёд иначе сливаются), «ярче» здесь значит «глубже»: наведение
    /// уводит цвет в темноту, а не в белое. lift — насколько приглушить белизну к серому.
    fn light(accent: u32, tint: f32, glass: f32, lift: f32, inner: f32) -> Theme {
        let src = C::hex(accent);
        let mut a = src;
        for _ in 0..12 {
            if lightness(a) <= 0.46 {
                break;
            }
            a = scale_v(a, 0.9);
        }
        let grey = C::hex(0xb9b2ae).lerp(src, 0.1 * tint);
        let lift = lift.clamp(0.0, 1.0) * 0.45;
        let mix = |base: u32, k: f32| C::hex(base).lerp(src, k).lerp(grey, lift);
        let inner = inner.clamp(0.2, 1.0);
        let bg = mix(0xf4f0ed, 0.04 * tint);
        let panel = mix(0xebe6e2, 0.06 * tint);
        let text = C::hex(0x1c1717).lerp(a, 0.06);
        Theme {
            bg,
            panel,
            surface: mix(0xddd6d1, 0.08 * tint).alpha(inner),
            surface_hi: mix(0xd0c8c2, 0.12 * tint).alpha(inner.max(0.5)),
            code_bg: mix(0xfbf9f7, 0.02 * tint).alpha(inner),
            border: panel.lerp(a, 0.38),
            dim: panel.lerp(a, 0.55),
            red: a,
            blood: scale_v(a, 1.0 / 1.35),
            glow: scale_v(a, 1.0 / 1.1),
            ember: scale_v(a, 0.82),
            selection: bg.lerp(src, 0.3),
            text,
            text_dim: C::hex(0x5e5555).lerp(a, 0.1),
            text_faint: C::hex(0x958c89).lerp(a, 0.08),
            on_accent: ink_on(a, C::hex(0x0b0909)),
            text_hi: C::hex(0x000000),
            shade: text.alpha(0.32),
            ok: C::hex(0x2e8b3a),
            warn: C::hex(0xb86a00),
            err: C::hex(0xc0392b),
            accent2: scale_v(a, 0.82),
            glass,
            plate_floor: SCRIM_FLOOR,
            light: true,
        }
    }

    /// цвета из style.json поверх выведенных из акцента; ключи — как в palette_json
    pub fn override_colors(&mut self, colors: &serde_json::Map<String, serde_json::Value>) {
        for (k, v) in colors {
            let Some(c) = v.as_str().and_then(parse_hex) else { continue };
            let c = C::hex(c);
            let slot = match k.as_str() {
                "bg" => &mut self.bg,
                "panel" => &mut self.panel,
                "surface" => &mut self.surface,
                "surfaceHi" => &mut self.surface_hi,
                "codeBg" => &mut self.code_bg,
                "border" => &mut self.border,
                "dim" => &mut self.dim,
                "accent" => &mut self.red,
                "deep" => &mut self.blood,
                "glow" => &mut self.glow,
                "bright" => &mut self.ember,
                "selection" => &mut self.selection,
                "text" => &mut self.text,
                "textDim" => &mut self.text_dim,
                "textFaint" => &mut self.text_faint,
                "onAccent" => &mut self.on_accent,
                "textHi" => &mut self.text_hi,
                "ok" => &mut self.ok,
                "warn" => &mut self.warn,
                "accent2" => &mut self.accent2,
                "error" => &mut self.err,
                _ => continue,
            };
            *slot = c;
        }
    }

    /// сделать тему текущей для процесса: то, что холсты берут сами (тень)
    pub fn apply(&self) -> Theme {
        crate::gfx::set_shade(self.shade);
        *self
    }

    /// высокая контрастность: текст и значки читаются на любой подложке (WCAG: основной ≥ 10:1, второй ≥ 7:1, слабый ≥ 4.5:1, акцент и
    /// статусы ≥ 4.5:1), рамки заметны, подложки непрозрачные, матовости нет. Цвета двигаются к белому (тёмная тема) или чёрному (светлая)
    /// ровно настолько, насколько нужно: вид палитры остаётся узнаваемым
    pub fn high_contrast(mut self) -> Theme {
        let toward = if self.light { C::hex(0x000000) } else { WHITE };
        let opaque = |c: C| c.alpha(1.0);
        self.glass = 1.0;
        self.surface = opaque(self.surface);
        self.surface_hi = opaque(self.surface_hi);
        self.code_bg = opaque(self.code_bg);
        let bgs = [self.bg, self.panel, self.surface, self.surface_hi, self.code_bg];
        self.text = lift_to(self.text, &bgs, 10.0, toward);
        self.text_dim = lift_to(self.text_dim, &bgs, 7.0, toward);
        self.text_faint = lift_to(self.text_faint, &bgs, 4.5, toward);
        self.text_hi = lift_to(self.text_hi, &bgs, 12.0, toward);
        self.red = lift_to(self.red, &bgs, 4.5, toward);
        self.ember = lift_to(self.ember, &bgs, 4.5, toward);
        self.ok = lift_to(self.ok, &bgs, 4.5, toward);
        self.warn = lift_to(self.warn, &bgs, 4.5, toward);
        // рамки и линии — граница элемента должна быть видна (≥ 3:1, как требует WCAG для компонентов интерфейса)
        self.border = lift_to(self.border, &bgs, 3.0, toward);
        self.dim = lift_to(self.dim, &bgs, 3.0, toward);
        // текст на акценте: белый или чёрный — что контрастнее
        self.on_accent = if contrast(WHITE, self.red) >= contrast(C::hex(0x000000), self.red) { WHITE } else { C::hex(0x000000) };
        self
    }

    /// the backing for text on a panel of density `plate`: the background colour at the alpha that brings the density behind the text to the
    /// guard's floor; None with the guard off or a dense panel
    pub fn scrim_for(&self, plate: f32) -> Option<C> {
        let a = scrim_alpha(plate, self.plate_floor);
        (a > 0.01).then(|| self.bg.alpha(a))
    }

    /// фон панелей с матовостью
    pub fn glass_bg(&self) -> C {
        self.bg.alpha(self.glass)
    }
    pub fn glass_panel(&self) -> C {
        self.panel.alpha((self.glass + 0.08).min(1.0))
    }

    /// тона для пиксельных значков программ: обводка, затем от тёмного к светлому
    pub fn icon_ramp(&self) -> [u32; 5] {
        // значки одинаковы в обеих темах: тёмная обводка, светлый блик
        if self.light {
            [self.text.0 | 0xff000000, self.blood.0, self.red.0, scale_v(self.red, 1.3).0, self.code_bg.0 | 0xff000000]
        } else {
            [self.code_bg.0, self.blood.0, self.red.0, self.ember.0, self.text.0]
        }
    }

    pub fn palette_json(&self) -> String {
        let pairs = [
            ("bg", self.bg),
            ("panel", self.panel),
            ("surface", self.surface),
            ("surfaceHi", self.surface_hi),
            ("codeBg", self.code_bg),
            ("border", self.border),
            ("dim", self.dim),
            ("accent", self.red),
            ("deep", self.blood),
            ("glow", self.glow),
            ("bright", self.ember),
            ("selection", self.selection),
            ("text", self.text),
            ("textDim", self.text_dim),
            ("textFaint", self.text_faint),
            ("onAccent", self.on_accent),
            ("textHi", self.text_hi),
            ("ok", self.ok),
            ("warn", self.warn),
            ("accent2", self.accent2),
            ("error", self.err),
        ];
        let mut body: Vec<String> = pairs.iter().map(|(k, c)| format!("  \"{k}\": \"{}\"", c.hex_str())).collect();
        body.push(format!("  \"mode\": \"{}\"", if self.light { "light" } else { "dark" }));
        format!("{{\n{}\n}}\n", body.join(",\n"))
    }
}

#[cfg(test)]
mod contrast_tests {
    use super::*;

    fn worst(fg: C, t: &Theme) -> f32 {
        [t.bg, t.panel, t.surface, t.surface_hi, t.code_bg].iter().map(|b| contrast(fg.alpha(1.0), b.alpha(1.0))).fold(f32::MAX, f32::min)
    }

    // every look puts its text on the accent by real contrast: amber was 2.6:1 with white on it
    #[test]
    fn the_text_on_any_accent_reaches_the_floor_in_every_look() {
        let accents = [("amber", 0xffbf00u32), ("yellow", 0xffeb3b), ("lime", 0xa4de02), ("cyan", 0x00e5ff), ("pink", 0xff69b4), ("red", 0xe5484d), ("blue", 0x3b82f6), ("violet", 0x8b5cf6)];
        for (name, hex) in accents {
            for light in [false, true] {
                let t = Theme::new(hex, 1.0, 0.55, 0.0, 1.0, light);
                let got = contrast(t.on_accent, t.red);
                assert!(got >= 4.5, "{name} light={light}: text on the accent is {got:.2}:1");
                // the Orbit look
                let r = crate::tokens::Roles::from_seed(crate::tokens::Seed { hue: hsv(C::hex(hex)).0, sat: 0.85 }, None, light);
                let o = Theme::from_roles(&r, 0.8, 1.0);
                assert!(contrast(o.on_accent, o.red) >= 4.5, "{name} light={light}: Orbit {:.2}:1", contrast(o.on_accent, o.red));
                assert!(contrast(crate::tokens::on_accent(C::hex(hex)), C::hex(hex)) >= 4.5, "{name}: tokens::on_accent");
            }
        }
    }

    #[test]
    fn contrast_matches_the_wcag_reference_values() {
        assert!((contrast(C::hex(0x000000), WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(WHITE, WHITE) - 1.0).abs() < 0.001);
        // #767676 на белом — известный порог 4.5:1 (чуть выше)
        assert!((contrast(C::hex(0x767676), WHITE) - 4.54).abs() < 0.05);
    }

    #[test]
    fn high_contrast_meets_the_table_for_every_palette_dark_and_light() {
        for light in [false, true] {
            for p in PRESETS {
                let t = Theme::new(p.accent, 1.0, 0.55, 0.0, 1.0, light).high_contrast();
                let who = format!("{} {}", p.id, if light { "light" } else { "dark" });
                for (name, c, need) in [("text", t.text, 10.0), ("text_dim", t.text_dim, 7.0), ("text_faint", t.text_faint, 4.5), ("accent", t.red, 4.5), ("ember", t.ember, 4.5), ("ok", t.ok, 4.5), ("warn", t.warn, 4.5), ("border", t.border, 3.0)] {
                    let got = worst(c, &t);
                    assert!(got >= need - 0.05, "{who}: {name} has {got:.2}:1, needs {need}:1");
                }
                assert!(contrast(t.on_accent, t.red) >= 4.5, "{who}: text on the accent");
                assert_eq!(t.surface.a(), 255, "{who}: surfaces are opaque");
            }
        }
    }

    #[test]
    fn colours_that_already_pass_are_left_alone() {
        let t = Theme::new(0xa78bfa, 1.0, 0.55, 0.0, 1.0, false);
        let hc = t.high_contrast();
        assert!(worst(hc.text, &hc) >= 10.0);
        let again = hc.high_contrast();
        assert_eq!(again.text.0, hc.text.0, "applying it twice changes nothing");
    }

    #[test]
    fn the_backing_brings_any_plate_up_to_the_floor_and_a_dense_plate_gets_none() {
        for plate in [0.0f32, 0.15, 0.3, 0.5, 0.7, 0.79] {
            let a = scrim_alpha(plate, SCRIM_FLOOR);
            let density = 1.0 - (1.0 - plate) * (1.0 - a);
            assert!((density - SCRIM_FLOOR).abs() < 0.001, "plate {plate}: density behind the text {density}");
        }
        assert_eq!(scrim_alpha(0.86, SCRIM_FLOOR), 0.0, "the default panel is dense enough: nothing is drawn");
        assert_eq!(scrim_alpha(0.8, SCRIM_FLOOR), 0.0);
        assert_eq!(scrim_alpha(0.3, 0.0), 0.0, "guard off: no floor");
        let on = Theme::new(0xa78bfa, 1.0, 0.3, 0.0, 1.0, false);
        assert!(on.scrim_for(0.3).is_some());
        assert!(on.scrim_for(0.9).is_none());
        let off = Theme::new_unguarded(0xa78bfa, 1.0, 0.3, 0.0, 1.0, false);
        assert!(off.scrim_for(0.1).is_none());
    }
}
