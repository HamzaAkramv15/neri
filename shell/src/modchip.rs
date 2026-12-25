// Module designs of the bar: what stands behind (or around) every module. Eleven shapes that differ at a glance: none, a round pill, a thin
// outline, a sharp square, an accent plate, an underline, a dot, corner brackets and a side tag. One per bar (`barModuleStyle`)
// or one per module (`barModuleStyles`); each reacts to the pointer (rest, hover, press) through the shared 140 ms tween, and all of them are
// drawn with low-alpha fills and strokes under the module's own ink, so text and icons keep their contrast.

use crate::app::State;
use crate::config::Settings;
use crate::gfx::{C, R};
use crate::ui::Ui;

pub const IDS: [&str; 9] = ["none", "pill", "outline", "square", "accent", "underline", "dot", "bracket", "tag"];

/// plates that are no longer offered (too close to another one) and the plate an old settings file gets instead
const RENAMED: [(&str, &str); 2] = [("glass", "square"), ("hatch", "underline")];

/// the density choices: the gap between modules
pub const DENSITIES: [&str; 3] = ["compact", "", "roomy"];

pub fn valid(id: &str) -> bool {
    IDS.contains(&id) || RENAMED.iter().any(|r| r.0 == id)
}

pub fn valid_density(id: &str) -> bool {
    DENSITIES.contains(&id)
}

/// the name of a design in plain words (a Russian key of the translation table)
pub fn label(id: &str) -> &'static str {
    match id {
        "pill" => "таблетка",
        "outline" => "рамка",
        "square" => "квадрат",
        "accent" => "акцент",
        "underline" => "подчёркивание",
        "dot" => "точка",
        "bracket" => "скобки",
        "tag" => "метка",
        _ => "без плашки",
    }
}

pub fn density_label(id: &str) -> &'static str {
    match id {
        "compact" => "тесно",
        "roomy" => "просторно",
        _ => "стандартно",
    }
}

/// true when a module design draws something that reaches beyond the module (a plate, a frame, corner marks, a side tag)
pub fn reaches_out(s: &Settings) -> bool {
    let wide = |id: &str| matches!(id, "pill" | "outline" | "square" | "accent" | "bracket" | "tag");
    wide(pick(s, "")) || s.bar_module_styles.values().any(|i| wide(i))
}

/// the plates stand 4 px outside their module: so two neighbours need those 8 px plus a clear gap (3 px, a little more on a tall bar)
pub fn plate_gap(bar_h: i32) -> i32 {
    8 + (bar_h / 12).max(3)
}

/// extra pixels between modules for a density
pub fn density_gap(s: &Settings) -> i32 {
    match s.bar_density.as_str() {
        "compact" => -3,
        "roomy" => 6,
        _ => 0,
    }
}

/// the design of a module: its own, else the bar's, else none
pub fn pick<'a>(s: &'a Settings, module: &str) -> &'a str {
    let id = s.bar_module_styles.get(module).map(String::as_str).filter(|i| valid(i)).or(Some(s.bar_module_style.as_str()).filter(|i| valid(i))).unwrap_or("none");
    RENAMED.iter().find(|r| r.0 == id).map(|r| r.1).unwrap_or(id)
}

/// the click keys are static strings: one leaked copy per distinct key
pub fn key(prefix: &str, id: &str) -> &'static str {
    thread_local! {
        static KEYS: std::cell::RefCell<std::collections::HashMap<String, &'static str>> = std::cell::RefCell::new(std::collections::HashMap::new());
    }
    KEYS.with(|k| *k.borrow_mut().entry(format!("{prefix}{id}")).or_insert_with_key(|s| Box::leak(s.clone().into_boxed_str())))
}

/// a click on a design tile (`bar_mod:<id>`) or on a module's button (`bar_mod_of:<module>`: inherit, then every design in turn)
pub fn click(s: &mut Settings, k: &str) -> bool {
    if let Some(id) = k.strip_prefix("bar_mod:") {
        s.bar_module_style = id.to_string();
        return true;
    }
    if let Some(m) = k.strip_prefix("bar_mod_of:") {
        let next = match s.bar_module_styles.get(m).and_then(|c| IDS.iter().position(|i| i == c)) {
            None => Some(IDS[0]),
            Some(i) => IDS.get(i + 1).copied(),
        };
        match next {
            Some(id) => s.bar_module_styles.insert(m.to_string(), id.to_string()),
            None => s.bar_module_styles.remove(m),
        };
        return true;
    }
    if k == "bar_density" {
        let i = DENSITIES.iter().position(|d| *d == s.bar_density).unwrap_or(1);
        s.bar_density = DENSITIES[(i + 1) % DENSITIES.len()].to_string();
        return true;
    }
    false
}

#[cfg(test)]
thread_local! {
    static PLATES: std::cell::RefCell<Vec<(String, R)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// what a module stands on: the design's drawing under the module's rectangle `r` (rest, hover and press states); the plain look keeps the
/// bar's hover setting
pub fn under(ui: &mut Ui, st: &State, module: &str, r: R) {
    let id = pick(&st.set, module);
    #[cfg(test)]
    PLATES.with(|p| p.borrow_mut().push((id.to_string(), r)));
    if id == "none" {
        return crate::panel_look::hover_under(ui, st, r);
    }
    draw(ui, st, id, r, ui.hover(r), ui.hover(r) && ui.down, (6000 + IDS.iter().position(|i| *i == id).unwrap_or(0) as i32, r.x));
}

/// one design on a rectangle, in the given pointer state (also used by the picker tiles and the contact sheet)
pub fn draw(ui: &mut Ui, st: &State, id: &str, r: R, hov: bool, down: bool, tween_key: (i32, i32)) {
    let t = ui.t;
    let k = crate::panel_look::tween(ui, st, tween_key, if down { 1.6 } else if hov { 1.0 } else { 0.0 }, crate::panel_look::hover_ms(st)).clamp(0.0, 1.6);
    let ink = if t.light { C(0xff00_0000) } else { t.text_hi };
    let acc = t.red;
    let rad = r.h / 2;
    match id {
        "pill" => crate::widgetpanel::round_fill(ui, r, rad, ink.alpha((0.13 + 0.08 * k).min(0.32))),
        "outline" => {
            if k > 0.02 {
                crate::widgetpanel::round_fill(ui, r, 6, ink.alpha((0.05 * k).min(0.12)));
            }
            crate::widgetpanel::round_ring(ui, r, 6, 1, ink.alpha((0.30 + 0.30 * k).min(0.8)));
        }
        "square" => ui.cv.fill(r, ink.alpha((0.20 + 0.10 * k).min(0.42))),
        "accent" => {
            crate::widgetpanel::round_fill(ui, r, 7, acc.alpha((0.30 + 0.16 * k).min(0.6)));
            crate::widgetpanel::round_ring(ui, r, 7, 2, acc.alpha((0.75 + 0.25 * k).min(1.0)));
        }
        "underline" => {
            // 2 px on the plate's bottom edge, the same line for every module; the rest colour reads at 3:1 on the bar
            let w = r.w - 8;
            ui.cv.fill(R::new(r.x + 4, r.bottom() - 2, w.max(2), 2), if k > 0.02 { acc } else { ink.alpha(0.62) });
        }
        "dot" => {
            let d = R::new(r.x + (r.w - 4) / 2, r.bottom() - 3, 4, 4);
            crate::widgetpanel::round_fill(ui, d, 2, if k > 0.02 { acc } else { ink.alpha(0.70) });
        }
        "bracket" => {
            // four equal corners drawn inside the plate (1 px in from its edge), 2 px strokes 5 px long: never cut by the bar or the neighbour
            let c = if k > 0.02 { acc } else { ink.alpha(0.70) };
            let (a, th) = (5, 2);
            let q = r.inset(1);
            ui.cv.fill(R::new(q.x, q.y, a, th), c);
            ui.cv.fill(R::new(q.x, q.y, th, a), c);
            ui.cv.fill(R::new(q.right() - a, q.y, a, th), c);
            ui.cv.fill(R::new(q.right() - th, q.y, th, a), c);
            ui.cv.fill(R::new(q.x, q.bottom() - th, a, th), c);
            ui.cv.fill(R::new(q.x, q.bottom() - a, th, a), c);
            ui.cv.fill(R::new(q.right() - a, q.bottom() - th, a, th), c);
            ui.cv.fill(R::new(q.right() - th, q.bottom() - a, th, a), c);
        }
        "tag" => {
            // a clean accent edge, 3 px wide, rounded, inside the plate; a faint wash behind the module
            ui.cv.fill(r.inset(1), ink.alpha(if k > 0.02 { (0.06 + 0.06 * k).min(0.14) } else { 0.05 }));
            crate::widgetpanel::round_fill(ui, R::new(r.x + 1, r.y + 3, 3, (r.h - 6).max(3)), 1, acc);
        }
        _ => {}
    }
}

/// the contact sheet (`shot barsheet:modules` and `barsheet:icons`): one row per design, each row the same full bar, so the designs can be told
/// apart side by side. `modules` varies the module plate (icons as the line design), `icons` varies the icon design (no plate)
pub const SHEET_W: i32 = 980;
const SHEET_ROW: i32 = 64;

/// the height of one row of a sheet: the bar heights need room for the tallest bar
fn row_h(arg: &str) -> i32 {
    if arg == "heights" { 88 } else { SHEET_ROW }
}

pub fn sheet_size(arg: &str) -> (i32, i32) {
    let n = match arg {
        "icons" => crate::baricons::IDS.len(),
        "shapes" => crate::baricons::SHAPES.len(),
        "heights" => 4,
        _ => IDS.len(),
    };
    (SHEET_W, n as i32 * row_h(arg) + 8)
}

pub fn sheet(ui: &mut Ui, st: &State, arg: &str) {
    let t = ui.t;
    let ids: Vec<&str> = match arg {
        "icons" => crate::baricons::IDS.to_vec(),
        "shapes" => crate::baricons::SHAPES.to_vec(),
        "heights" => vec!["28", "36", "44", "56"],
        _ => IDS.to_vec(),
    };
    for (i, id) in ids.iter().enumerate() {
        let mut set = st.set.clone();
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        set.bar_left = s(&["launcher", "sep", "workspaces"]);
        set.bar_center = s(&["clock"]);
        set.bar_right = if arg == "shapes" || arg == "heights" { s(&["kb", "cpu", "net", "vol", "bat", "settings", "control", "power"]) } else { s(&["net", "bt", "vol", "bat", "profile", "caffeine", "sep", "power"]) };
        set.bar_module_styles.clear();
        set.bar_icon_styles.clear();
        if arg == "heights" {
            set.bar_height = id.parse().unwrap_or(40);
            set.bar_module_style = "none".into();
            set.bar_icon_style = "line".into();
            set.bar_icon_shape = "circle".into();
            set.bar_icon_fill = "soft".into();
        } else if arg == "shapes" {
            set.bar_module_style = "none".into();
            set.bar_icon_style = "line".into();
            set.bar_icon_shape = id.to_string();
            set.bar_icon_fill = "soft".into();
        } else if arg == "icons" {
            set.bar_module_style = "none".into();
            set.bar_icon_style = id.to_string();
        } else {
            set.bar_module_style = id.to_string();
            set.bar_icon_style = "line".into();
        }
        set.bar_width_pc = 100;
        let mut st2 = State::new(set, crate::niri::Niri::default());
        // the readings are the picture's fixture, not this machine's (a new State reads the real battery: the sheet changed with the charge)
        (st2.sys.bat, st2.sys.wifi, st2.sys.online, st2.sys.at) = (st.sys.bat, st.sys.wifi, st.sys.online, st.sys.at);
        (st2.sys.cpu, st2.sys.mem, st2.sys.temp, st2.sys.iface) = (st.sys.cpu, st.sys.mem, st.sys.temp, st.sys.iface.clone());
        let y = 4 + i as i32 * row_h(arg);
        let name = match arg {
            "icons" => crate::baricons::label(id),
            "shapes" => crate::baricons::shape_label(id),
            "heights" => id,
            _ => label(id),
        };
        ui.text_in(crate::font::PX, R::new(10, y, 130, row_h(arg) - 6), name, t.text);
        crate::panel_look::preview(ui, &st2, R::new(140, y, SHEET_W - 150, row_h(arg) - 6));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_unique_and_every_id_has_one() {
        let mut seen = std::collections::HashSet::new();
        for id in IDS {
            assert!(valid(id));
            assert!(seen.insert(label(id)), "two module designs are called «{}»", label(id));
        }
        assert_eq!(IDS.len(), 9, "nine module designs, each unmistakably different");
    }

    #[test]
    fn the_choice_falls_back_module_then_bar_then_none() {
        let mut s = Settings::default();
        assert_eq!(pick(&s, "net"), "none");
        s.bar_module_style = "pill".into();
        s.bar_module_styles.insert("net".into(), "tag".into());
        assert_eq!(pick(&s, "net"), "tag");
        assert_eq!(pick(&s, "vol"), "pill");
        s.bar_module_styles.insert("vol".into(), "bogus".into());
        assert_eq!(pick(&s, "vol"), "pill", "an unknown design is ignored");
    }

    #[test]
    fn clicks_walk_every_design_and_back_to_inherit() {
        let mut s = Settings::default();
        for id in IDS {
            assert!(click(&mut s, "bar_mod_of:net"));
            assert_eq!(s.bar_module_styles.get("net").map(String::as_str), Some(id));
        }
        assert!(click(&mut s, "bar_mod_of:net"));
        assert!(!s.bar_module_styles.contains_key("net"), "after the last design the module follows the bar again");
        assert!(click(&mut s, "bar_density") && s.bar_density == "roomy");
    }
    /// every design, bar heights 28/36/44/56, scales 1.0/1.5/2.0: no two plates touch (3 px clear), and none comes closer than 8 px to an end of the bar
    /// the bar's icon size is one global: the two drawing tests take turns
    static DRAWING: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn plates_never_touch_each_other_or_the_ends_of_the_bar() {
        let _one = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut fonts = neri_px::font::Fonts::new();
        let mut icons = neri_px::icons::Icons::new("");
        for id in IDS.iter().filter(|i| matches!(**i, "pill" | "outline" | "square" | "accent" | "bracket" | "tag")) {
            for h in [28, 36, 44, 56] {
                for sc in [1.0f32, 1.5, 2.0] {
                    let mut set = Settings::default();
                    set.bar_left = strs(&["launcher", "sep", "workspaces"]);
                    set.bar_center = strs(&["clock"]);
                    set.bar_right = strs(&["net", "bt", "vol", "bat", "profile", "caffeine", "weather", "sep", "power"]);
                    set.bar_module_style = id.to_string();
                    set.bar_height = h;
                    let st = State::new(set, crate::niri::Niri::default());
                    let w = 1100;
                    let (pw, ph) = neri_px::gfx::Canvas::phys_of(w, 80, sc);
                    let mut buf = vec![0u32; (pw * ph) as usize];
                    let mut ui = Ui { cv: neri_px::gfx::Canvas::scaled(&mut buf, w, 80, sc), f: &mut fonts, ic: &mut icons, t: st.t, zones: vec![], ptr: None, down: false, anim: false, blink: false, tr: crate::i18n::tr };
                    // the bar's height is one process-wide value that every other test drawing a bar sets too: draw again until it held still for this draw
                    for _ in 0..40 {
                        PLATES.with(|p| p.borrow_mut().clear());
                        crate::bar::draw_preview(&mut ui, &st, "", w, h);
                        if crate::bar::bar_h() == h {
                            break;
                        }
                    }
                    let mut v: Vec<R> = PLATES.with(|p| p.borrow().iter().filter(|(i, _)| i == id).map(|(_, r)| *r).collect());
                    v.sort_by_key(|r| r.x);
                    assert!(v.len() >= 6, "{id}: only {} plates", v.len());
                    for p in v.windows(2) {
                        assert!(p[1].x - p[0].right() >= 3, "{id} h{h} x{sc}: plates {:?} and {:?} are {} px apart", p[0], p[1], p[1].x - p[0].right());
                    }
                    assert!(v[0].x >= 8 && w - v[v.len() - 1].right() >= 8, "{id} h{h} x{sc}: a plate is {} / {} px from the bar's ends", v[0].x, w - v[v.len() - 1].right());
                    assert!(v.iter().all(|r| r.y >= 2 && r.bottom() <= h - 2), "{id} h{h}: a plate leaves the bar");
                }
            }
        }
    }

    /// the same promise for every bar design of the library: whatever the design lays out, plates never overlap and never cross the bar's ends
    #[test]
    fn plates_keep_apart_in_every_design() {
        let _one = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        let mut fonts = neri_px::font::Fonts::new();
        let mut icons = neri_px::icons::Icons::new("");
        let mut checked = 0;
        for d in crate::barlib::builtin() {
            for id in ["pill", "bracket", "tag"] {
                for h in [28, 44, 56] {
                    let mut set = Settings::default();
                    crate::barlib::apply(&mut set, &d);
                    set.bar_pos = "top".into();
                    set.bar_shape = String::new();
                    set.bar_notch = false;
                    set.bar_module_style = id.to_string();
                    set.bar_height = h;
                    let st = State::new(set, crate::niri::Niri::default());
                    let (w, sc) = (1100, 1.5f32);
                    let (pw, ph) = neri_px::gfx::Canvas::phys_of(w, 80, sc);
                    let mut buf = vec![0u32; (pw * ph) as usize];
                    let mut ui = Ui { cv: neri_px::gfx::Canvas::scaled(&mut buf, w, 80, sc), f: &mut fonts, ic: &mut icons, t: st.t, zones: vec![], ptr: None, down: false, anim: false, blink: false, tr: crate::i18n::tr };
                    // the bar's height is one process-wide value that every other test drawing a bar sets too: draw again until it held still for this draw
                    for _ in 0..40 {
                        PLATES.with(|p| p.borrow_mut().clear());
                        crate::bar::draw_preview(&mut ui, &st, "", w, h);
                        if crate::bar::bar_h() == h {
                            break;
                        }
                    }
                    let mut v: Vec<R> = PLATES.with(|p| p.borrow().iter().filter(|(i, _)| i == id).map(|(_, r)| *r).collect());
                    v.sort_by_key(|r| r.x);
                    for p in v.windows(2) {
                        assert!(p[1].x - p[0].right() >= 2, "{} {id} h{h}: plates {:?} and {:?} are {} px apart", d.id, p[0], p[1], p[1].x - p[0].right());
                    }
                    if let (Some(a), Some(z)) = (v.first(), v.last()) {
                        assert!(a.x >= 2 && z.right() <= w - 2, "{} {id} h{h}: a plate crosses the bar's end ({} .. {})", d.id, a.x, z.right());
                    }
                    assert!(v.iter().all(|r| r.y >= 0 && r.bottom() <= h), "{} {id} h{h}: a plate leaves the bar", d.id);
                    checked += v.len();
                }
            }
        }
        assert!(checked > 500, "only {checked} plates were looked at");
    }
}
