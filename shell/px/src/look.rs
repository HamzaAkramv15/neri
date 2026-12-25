// Вид модуля: цвета, стиль, шрифт, язык, анимации. Источники по порядку:
//   ~/.config/neri/style.json        общий вид всех модулей (его пишет шелл, первая настройка или человек);
//   ~/.config/neri/style.<app>.json  свой вид модуля, только отличия;
//   нет style.json, но есть настройки шелла — они (шелл ещё не успел выложить файл);
//   нет ничего — пресет plain: нейтральный вид, светлая или тёмная тема как в системе.
// Файлы перечитываются, когда меняются: модули перекрашиваются без перезапуска.

use crate::motion::{Group, Motion};
use crate::style::{self, Corners, Shadow, Style};
use crate::tokens::{Roles, Tokens, ORBIT_OPACITY};
use crate::theme::{parse_hex, Theme, PRESETS};
use serde_json::{Map, Value};
use std::time::SystemTime;

/// акцент нейтрального вида, если свой не задан
const PLAIN_ACCENT: u32 = 0x3584e4;
/// the accent of the Orbit look when the person has chosen none (the default blue of its palette)
const ORBIT_ACCENT: u32 = 0x89b4fa;

/// which look the person chose (the `look` setting). Orbit is the new default look; Hybrid is what Neri was until 2026-12 (pixel icons, notched
/// corners, hard shadow); Pixel is accepted as a name and draws as Hybrid until its own design is decided; Plain is the neutral look
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookId {
    Orbit,
    Hybrid,
    Pixel,
    Plain,
}

impl LookId {
    pub const ALL: [LookId; 4] = [LookId::Orbit, LookId::Hybrid, LookId::Pixel, LookId::Plain];

    pub fn id(self) -> &'static str {
        match self {
            LookId::Orbit => "orbit",
            LookId::Hybrid => "hybrid",
            LookId::Pixel => "pixel",
            LookId::Plain => "plain",
        }
    }

    pub fn from_id(s: &str) -> Option<LookId> {
        LookId::ALL.into_iter().find(|l| l.id() == s)
    }

    /// the look of a settings file: the `look` key; a file that has none (older than the key) is read by its `preset`
    pub fn resolve(look: &str, preset: &str) -> LookId {
        LookId::from_id(look).unwrap_or(if preset == "plain" { LookId::Plain } else { LookId::Hybrid })
    }

    /// the looks that are not drawn from pixels: plain sans, smooth icons, fade reveal
    pub fn smooth(self) -> bool {
        matches!(self, LookId::Orbit | LookId::Plain)
    }
}

#[derive(Clone)]
pub struct Look {
    pub theme: Theme,
    pub style: Style,
    pub id: LookId,
    /// the design tokens of this look (docs/DESIGN-TOKENS.md): colour roles, glass tiers, borders, radii; derived from `theme`
    pub tokens: Tokens,
    /// the motion module's state: durations, groups, spring, reduce motion
    pub motion: Motion,
    /// "" (по языку системы), "ru", "en", "pt-BR"
    pub lang: String,
    pub animations: bool,
    pub anim_speed: f32,
    pub icon_theme: String,
    pub blur: bool,
    /// значки программ пиксельными в палитре
    pub icon_pixel: bool,
    /// пиксельные значки в тонах палитры, а не в своих цветах
    pub icon_tint: bool,
    /// шрифты: шелла и отдельно файлов и просмотрщика ("" — как у шелла)
    pub font_shell: String,
    pub font_files: String,
    pub font_view: String,
    /// команда «сделать обоями» вне шелла neri: {} заменяется на путь (пусто — пункта нет)
    pub wallpaper_cmd: String,
    /// нейтральный пресет: у него свой шрифт по умолчанию
    plain: bool,
    /// какой модуль читает (style.<app>.json)
    app: String,
    stamp: [Option<SystemTime>; 3],
}

fn mtime(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn stamp(app: &str) -> [Option<SystemTime>; 3] {
    [mtime(&crate::paths::style_file()), mtime(&crate::paths::style_app_file(app)), mtime(&crate::paths::shell_settings())]
}

fn read_json(p: &std::path::Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

/// светлая ли тема в системе: настройка GTK, затем gsettings; ничего не нашлось — тёмная
fn system_light() -> bool {
    let cfg = crate::paths::config_dir();
    for v in ["gtk-4.0", "gtk-3.0"] {
        let Ok(t) = std::fs::read_to_string(cfg.join(v).join("settings.ini")) else { continue };
        for l in t.lines() {
            let Some((k, val)) = l.split_once('=') else { continue };
            let val = val.trim().to_lowercase();
            match k.trim() {
                "gtk-application-prefer-dark-theme" => return val == "0" || val == "false",
                "gtk-theme-name" if val.contains("dark") => return false,
                _ => {}
            }
        }
    }
    let out = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).stderr(std::process::Stdio::null()).output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("prefer-light"))
}

/// own поверх base: ключ заменяется целиком, только цвета сливаются по одному
fn merge(base: &mut Map<String, Value>, own: Map<String, Value>) {
    for (k, v) in own {
        match (k.as_str(), base.get_mut(&k), v) {
            ("colors", Some(Value::Object(b)), Value::Object(o)) => b.extend(o),
            (_, _, v) => {
                base.insert(k, v);
            }
        }
    }
}

/// the motion module from the style file: the switch, the speed, the optional spring and the per-group multipliers (`motionMult`)
fn motion_from(v: &Value, enabled: bool, speed: f32) -> Motion {
    let mut m = Motion::new(enabled, speed, v.get("motionSpring").and_then(|x| x.as_bool()).unwrap_or(false));
    if let Some(o) = v.get("motionMult").and_then(|x| x.as_object()) {
        for (k, x) in o {
            if let (Some(g), Some(k)) = (Group::from_id(k), x.as_f64()) {
                m = m.with_mult(g, k as f32);
            }
        }
    }
    m
}

impl Look {
    pub fn load(app: &str) -> Look {
        Look::load_mode(app, None)
    }

    /// light: Some — тема поверх настроек (снимки `shot --theme light`)
    pub fn load_mode(app: &str, light: Option<bool>) -> Look {
        let shared = read_json(&crate::paths::style_file())
            .or_else(|| read_json(&crate::paths::shell_settings()))
            .unwrap_or_else(|| serde_json::json!({ "preset": "plain" }));
        let mut map = match shared {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        if let Some(Value::Object(own)) = read_json(&crate::paths::style_app_file(app)) {
            merge(&mut map, own);
        }
        let mut l = Look::from_json(&Value::Object(map), light);
        l.app = app.to_string();
        crate::frames::set_app(app);
        l.stamp = stamp(app);
        l
    }

    /// вид из JSON: style.json, настройки шелла (там нет ключа preset — значит, вид neri) или копия,
    /// которую шелл выкладывает экрану входа
    pub fn from_json(v: &Value, light: Option<bool>) -> Look {
        let f = |k: &str, d: f32| v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).unwrap_or(d);
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let b = |k: &str, d: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
        let id = LookId::resolve(&s("look"), &s("preset"));
        let plain = id.smooth();
        let base = match id {
            LookId::Orbit => Style::ORBIT,
            LookId::Plain => Style::PLAIN,
            _ => Style::PIXEL,
        };
        let style = Style {
            // the smooth looks (Orbit, plain) are round: a stored `corners: notch` or `shadow: hard` is a pixel-look choice that stays in the file
            // (it applies again under Hybrid) but must not chamfer an Orbit pill or drop a hard black stair under it
            corners: match Corners::from_id(&s("corners")) {
                Some(Corners::Notch) if plain => base.corners,
                Some(c) => c,
                None => base.corners,
            },
            radius: v.get("radius").and_then(|x| x.as_i64()).map(|x| x.clamp(0, 64) as u8).unwrap_or(base.radius),
            shadow: match Shadow::from_id(&s("shadow")) {
                Some(Shadow::Hard) if plain => base.shadow,
                Some(sh) => sh,
                None => base.shadow,
            },
            bevel: b("bevel", base.bevel),
            cells: b("cells", base.cells),
            smooth: b("smooth", base.smooth),
        };
        style::set(style);
        style::set_orbit(id == LookId::Orbit);
        crate::frames::set(crate::frames::Cfg::from_json(v));
        let reveal = s("reveal");
        let reveal = if reveal.is_empty() && plain { "fade" } else { &reveal };
        crate::gfx::set_reveal(crate::gfx::Reveal::from_id(reveal), v.get("revealGrain").and_then(|x| x.as_i64()).unwrap_or(1) as i32);
        let palette = s("palette");
        let accent = parse_hex(&s("accent")).unwrap_or_else(|| match PRESETS.iter().find(|p| p.id == palette) {
            Some(p) => p.accent,
            None if id == LookId::Orbit => ORBIT_ACCENT,
            None if plain => PLAIN_ACCENT,
            None => PRESETS[0].accent,
        });
        let is_light = light.or_else(|| v.get("light").and_then(|x| x.as_bool())).unwrap_or_else(|| plain && system_light());
        let guard = b("readabilityGuard", true);
        let mut theme = if id == LookId::Orbit {
            // the ten roles follow the accent (and the wallpaper's second colour when there is one); every old slot is filled from them
            let second = v.get("colors").and_then(|c| c.get("accent2")).and_then(|x| x.as_str()).and_then(parse_hex).map(crate::gfx::C::hex);
            let roles = Roles::from_accent(crate::gfx::C::hex(accent), second, is_light).with_tint(f("tint", 1.0));
            let mut t = Theme::from_roles(&roles, f("glass", ORBIT_OPACITY), f("inner", 1.0));
            if !guard {
                t.plate_floor = 0.0;
            }
            t
        } else {
            let make = if guard { Theme::new } else { Theme::new_unguarded };
            make(accent, f("tint", if plain { 0.6 } else { 1.0 }), f("glass", if plain { 1.0 } else { 0.55 }), f("lift", if plain { 0.25 } else { 0.0 }), f("inner", 1.0), is_light)
        };
        if let Some(c) = v.get("colors").and_then(|x| x.as_object()) {
            theme.override_colors(c);
        }
        // доступность: высокая контрастность поверх любой палитры (theme.rs: high_contrast), «меньше движения» гасит анимации
        if b("highContrast", false) {
            theme = theme.high_contrast();
        }
        let lite = b("lite", false);
        let font = s("font");
        let animations = b("animations", true) && !lite && !b("reduceMotion", false);
        let motion = motion_from(v, animations, f("animSpeed", 1.0));
        let theme = theme.apply();
        Look {
            tokens: Tokens::of_theme(&theme, style.radius as i32),
            motion,
            id,
            theme,
            style,
            lang: s("lang"),
            // лёгкий режим шелла (слабая или виртуальная машина) выключает анимации и здесь
            animations,
            anim_speed: f("animSpeed", 1.0),
            icon_theme: s("iconTheme"),
            blur: b("blur", b("blurShell", !plain)) && !lite,
            icon_pixel: b("iconPixel", !plain),
            icon_tint: b("iconTint", false),
            font_shell: if font.is_empty() { s("fontShell") } else { font },
            font_files: s("fontFiles"),
            font_view: s("fontView"),
            wallpaper_cmd: s("wallpaperCmd"),
            plain,
            app: String::new(),
            stamp: [None; 3],
        }
    }

    /// шрифт приложения: свой или общий; пустой общий — Tiny5 у вида neri и системный у нейтрального
    pub fn font(&self, app: &str) -> &str {
        let own = match app {
            "files" => &self.font_files,
            "view" => &self.font_view,
            _ => &self.font_shell,
        };
        match (own.is_empty(), self.font_shell.is_empty()) {
            (false, _) => own,
            (true, false) => &self.font_shell,
            (true, true) if self.plain => "sans",
            (true, true) => "",
        }
    }

    /// настройки вида изменились с прошлой загрузки
    pub fn stale(&self) -> bool {
        stamp(&self.app) != self.stamp
    }

    /// длительность анимации с учётом скорости из настроек; 0 — анимации выключены
    pub fn dur(&self, ms: f32) -> f32 {
        if self.animations {
            ms * self.anim_speed.max(0.1)
        } else {
            0.0
        }
    }

    /// можно ли сделать картинку обоями: шелл neri или своя команда в style.json
    pub fn can_set_wallpaper(&self) -> bool {
        crate::paths::shell_settings().exists() || !self.wallpaper_cmd.is_empty()
    }
}

/// «сделать обоями» из файлов и просмотрщика. Есть настройки шелла — путь в них, остальное не трогаем
/// (шелл замечает новый файл настроек сам и готовит картинку, wall.rs). Нет шелла — своя команда
/// из style.json («swww img {}»); путь уходит отдельным аргументом, через оболочку не идёт
pub fn set_wallpaper(p: &std::path::Path, cmd: &str) -> bool {
    let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let path = crate::paths::shell_settings();
    if let Some(mut v) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        let Some(o) = v.as_object_mut() else { return false };
        o.insert("wallpaper".into(), Value::String(abs.to_string_lossy().to_string()));
        return crate::paths::write_atomic(&path, &(serde_json::to_string_pretty(&v).unwrap_or_default() + "\n")).is_ok();
    }
    let mut args = cmd.split_whitespace();
    let Some(prog) = args.next() else { return false };
    let a: Vec<std::ffi::OsString> = args.map(|x| if x == "{}" { abs.clone().into_os_string() } else { x.into() }).collect();
    std::process::Command::new(prog).args(a).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_without_a_preset_keep_the_neri_look() {
        let l = Look::from_json(&json!({ "palette": "ash" }), Some(false));
        assert_eq!(l.style, Style::PIXEL);
        assert_eq!(l.font("files"), "");
        assert!(l.icon_pixel);
    }

    #[test]
    fn the_look_key_decides_and_an_old_file_is_read_by_its_preset() {
        assert_eq!(LookId::resolve("orbit", "plain"), LookId::Orbit);
        assert_eq!(LookId::resolve("", "plain"), LookId::Plain);
        assert_eq!(LookId::resolve("", "neri"), LookId::Hybrid);
        assert_eq!(LookId::resolve("nonsense", ""), LookId::Hybrid);
        let o = Look::from_json(&json!({ "look": "orbit", "palette": "ash" }), Some(false));
        assert_eq!((o.id, o.style), (LookId::Orbit, Style::ORBIT));
        assert!(!o.icon_pixel && o.font("files") == "sans");
        let h = Look::from_json(&json!({ "look": "hybrid", "preset": "plain" }), Some(false));
        assert_eq!((h.id, h.style), (LookId::Hybrid, Style::PIXEL), "the look key wins over the preset");
        let p = Look::from_json(&json!({ "look": "pixel" }), Some(false));
        assert_eq!(p.style, Style::PIXEL);
        // the radius setting moves the whole radius scale
        let r = Look::from_json(&json!({ "look": "orbit", "radius": 10 }), Some(false));
        assert_eq!((r.tokens.radii.lg, r.tokens.radii.sm), (10, 5));
    }

    #[test]
    fn the_orbit_theme_keeps_the_floors_and_follows_the_accent_and_the_second_colour() {
        for light in [false, true] {
            let l = Look::from_json(&json!({ "look": "orbit", "accent": "#d9577c", "colors": { "accent2": "#7fd0c0" } }), Some(light));
            let t = &l.theme;
            assert_eq!(l.tokens.roles.light, light);
            assert!(crate::theme::contrast(t.text, t.bg) >= 10.0);
            assert!(crate::theme::contrast(t.text_dim, t.bg) >= 5.0 && crate::theme::contrast(t.text_faint, t.bg) >= 4.5, "light {light}");
            assert!(crate::theme::contrast(t.on_accent, t.red) >= 4.5);
            assert_eq!(t.accent2.hex_str(), l.tokens.roles.accent2.hex_str());
        }
    }

    #[test]
    fn motion_follows_the_switches_and_the_group_multipliers() {
        let l = Look::from_json(&json!({ "animSpeed": 2.0, "motionSpring": true, "motionMult": { "popup": 0.5, "nope": 3.0 } }), Some(false));
        assert!(l.motion.enabled && l.motion.spring);
        assert_eq!(l.motion.fast(Group::Popup), 140.0);
        assert_eq!(l.motion.fast(Group::Window), 280.0);
        let off = Look::from_json(&json!({ "reduceMotion": true }), Some(false));
        assert_eq!(off.motion.normal(Group::Window), 0.0);
        let lite = Look::from_json(&json!({ "lite": true }), Some(false));
        assert!(!lite.motion.enabled);
    }

    #[test]
    fn plain_is_neutral_and_every_part_can_be_changed() {
        let l = Look::from_json(&json!({ "preset": "plain" }), Some(false));
        assert_eq!(l.style, Style::PLAIN);
        assert_eq!(l.font("files"), "sans");
        assert!(!l.icon_pixel);
        let l = Look::from_json(&json!({ "preset": "plain", "corners": "square", "shadow": "none", "radius": 99, "font": "Inter" }), Some(false));
        assert_eq!((l.style.corners, l.style.shadow, l.style.radius), (Corners::Square, Shadow::Off, 64));
        assert_eq!(l.font("view"), "Inter");
    }

    #[test]
    fn own_colours_win_and_merge_key_by_key() {
        let mut base = json!({ "colors": { "bg": "#101010", "text": "#eeeeee" }, "radius": 4 }).as_object().unwrap().clone();
        let own = json!({ "colors": { "bg": "#202020" }, "radius": 12 }).as_object().unwrap().clone();
        merge(&mut base, own);
        let l = Look::from_json(&Value::Object(base), Some(false));
        assert_eq!(l.style.radius, 12);
        assert_eq!(l.theme.bg.hex_str().to_lowercase(), "#202020");
        assert_eq!(l.theme.text.hex_str().to_lowercase(), "#eeeeee");
    }
}
