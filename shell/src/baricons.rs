// Icon designs of the bar's modules: one glyph set (neri_px::vicon), seven drawings, picked for the whole bar or for one module.
// `iconStyle` (line or pixel, or "" = follow the look) stays what it was for panels and the control panel and is the fallback here:
// `barIconStyle` "" means "as iconStyle says", and `barIconStyles` has the designs of single modules. The bar draws each module
// inside a `Scope` that sets the design for the icons it draws and puts the previous one back.

use crate::config::Settings;
#[cfg(test)]
use neri_px::vicon::DESIGNS;
use neri_px::vicon::Design;

/// the design ids, in the order the picker shows them; "pixel" is the 7x7 bitmap set
pub const IDS: [&str; 8] = ["line", "filled", "capsule", "badge", "tile", "tinted", "dot", "pixel"];

/// the modules that draw an icon of their own (the ones a design can be chosen for one by one)
pub const MODULES: [&str; 14] = ["launcher", "net", "bt", "vol", "bat", "profile", "night", "caffeine", "media", "weather", "clock", "notif", "power", "control"];

/// the click keys of the picker tiles (`Act::SCycle` carries a static string): "" is "as the panels' icons"
pub fn pick_key(id: &str) -> &'static str {
    match id {
        "line" => "bar_icon:line",
        "bold" => "bar_icon:bold",
        "filled" => "bar_icon:filled",
        "capsule" => "bar_icon:capsule",
        "badge" => "bar_icon:badge",
        "tile" => "bar_icon:tile",
        "tinted" => "bar_icon:tinted",
        "dot" => "bar_icon:dot",
        "pixel" => "bar_icon:pixel",
        _ => "bar_icon:",
    }
}

/// a click on a picker tile: the new settings value
pub fn click(s: &mut Settings, key: &str) -> bool {
    if let Some(id) = key.strip_prefix("bar_icon_shape:") {
        s.bar_icon_shape = if id == "none" { String::new() } else { id.to_string() };
        return true;
    }
    if let Some(id) = key.strip_prefix("bar_icon_fill:") {
        s.bar_icon_fill = if id == "none" { String::new() } else { id.to_string() };
        return true;
    }
    if let Some(rest) = key.strip_prefix("bar_icon_fillpick:") {
        let Some((m, id)) = rest.split_once(':') else { return false };
        if id.is_empty() {
            s.bar_icon_fills.remove(m);
        } else {
            s.bar_icon_fills.insert(m.to_string(), id.to_string());
        }
        return true;
    }
    if let Some(rest) = key.strip_prefix("bar_icon_shapepick:") {
        let Some((m, id)) = rest.split_once(':') else { return false };
        if id.is_empty() {
            s.bar_icon_shapes.remove(m);
        } else {
            s.bar_icon_shapes.insert(m.to_string(), id.to_string());
        }
        return true;
    }
    if let Some(id) = key.strip_prefix("bar_icon:") {
        s.bar_icon_style = id.to_string();
        return true;
    }
    false
}

/// the glyph that stands for an icon of the bar in the pickers and the tests
pub fn glyph_of(module: &str) -> &'static str {
    match module {
        "launcher" => "grid",
        "net" => "wifi",
        "bt" => "bt",
        "vol" => "speaker",
        "bat" => "battery",
        "profile" => "gauge",
        "night" => "moon",
        "caffeine" => "coffee",
        "media" => "music",
        "weather" => "cloudsun",
        "clock" => "clock",
        "notif" => "bell",
        "power" => "power",
        _ => "gear",
    }
}

/// the size of the bar's icons for a bar thickness: the glyph grid is 16 units, so a bar with room draws it 1:1 (the reference bars do)
pub fn px_for_bar(bar_h: i32) -> i32 {
    if bar_h >= 36 { 16 } else { 14 }
}

/// the container shapes (none first) and fills of an icon: the shape is chosen for the whole bar or per icon, the fill for the whole bar
pub const SHAPES: [&str; 8] = neri_px::vicon::SHAPES;
pub const FILLS: [&str; 5] = ["none", "outline", "soft", "accent", "glass"];

pub fn shape_label(id: &str) -> &'static str {
    match id {
        "circle" => "круг",
        "ring" => "кольцо",
        "hexagon" => "шестиугольник",
        "squircle" => "сквиркл",
        "rounded" => "скруглённый",
        "capsule" => "капсула",
        "square" => "квадратный",
        _ => "без контейнера",
    }
}

pub fn fill_label(id: &str) -> &'static str {
    match id {
        "outline" => "контур",
        "soft" => "мягкая",
        "accent" => "цвет акцента",
        "glass" => "стекло",
        _ => "без рамки",
    }
}

/// the shape of an icon: its own, else the bar's, else none
pub fn shape_of<'a>(s: &'a Settings, module: &str) -> &'a str {
    s.bar_icon_shapes.get(module).map(String::as_str).filter(|i| SHAPES.contains(i)).or(Some(s.bar_icon_shape.as_str()).filter(|i| SHAPES.contains(i))).unwrap_or("none")
}

/// the fill of an icon's container: its own, else the bar's, else none
pub fn fill_of<'a>(s: &'a Settings, module: &str) -> &'a str {
    s.bar_icon_fills.get(module).map(String::as_str).filter(|i| FILLS.contains(i)).or(Some(s.bar_icon_fill.as_str()).filter(|i| FILLS.contains(i))).unwrap_or("none")
}

/// a design that is no longer offered (too close to the fine line) but still loads from an old settings file
pub const LEGACY: [&str; 1] = ["bold"];

pub fn valid(id: &str) -> bool {
    IDS.contains(&id) || LEGACY.contains(&id)
}

/// the name of a design in plain words (a Russian key of the translation table)
pub fn label(id: &str) -> &'static str {
    match id {
        "line" => "тонкая линия",
        "bold" => "жирная линия",
        "filled" => "сплошные",
        "capsule" => "в кольце",
        "badge" => "на круге",
        "tile" => "в плитке",
        "tinted" => "цветные",
        "dot" => "с точкой",
        _ => "пиксели",
    }
}

/// what the bar draws a module's icons with
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Pixel,
    Design(Design),
}

impl Pick {
    pub fn from_id(id: &str) -> Option<Pick> {
        if id == "pixel" {
            Some(Pick::Pixel)
        } else {
            Design::from_id(id).map(Pick::Design)
        }
    }
}

/// what `iconStyle` and the look say (no choice of the bar's own)
pub fn follow(s: &Settings) -> Pick {
    if s.vector_icons() { Pick::Design(Design::Line) } else { Pick::Pixel }
}

/// what an icon without a pick of its own gets: the bar's design, else what `iconStyle` says
pub fn inherited(s: &Settings) -> Pick {
    Pick::from_id(&s.bar_icon_style).unwrap_or_else(|| follow(s))
}

/// the design of a module: its own choice, else the bar's, else what `iconStyle` and the look say
pub fn pick(s: &Settings, module: &str) -> Pick {
    s.bar_icon_styles
        .get(module)
        .and_then(|id| Pick::from_id(id))
        .or_else(|| Pick::from_id(&s.bar_icon_style))
        .unwrap_or_else(|| follow(s))
}

/// the design in force until dropped, then the previous one again
pub struct Scope {
    was: (bool, Design, (usize, usize), i32),
}

pub fn enter(p: Pick, light: bool) -> Scope {
    enter_with(p, light, (0, 0), neri_px::gfx::C(0xff8b_7bff))
}

/// the same with a container (shape and fill indexes, the accent)
pub fn enter_with(p: Pick, light: bool, container: (usize, usize), accent: neri_px::gfx::C) -> Scope {
    neri_px::gfx::set_icon_light(light);
    let was = (neri_px::gfx::vector_icons(), neri_px::gfx::icon_design(), neri_px::gfx::icon_container(), neri_px::gfx::icon_px());
    neri_px::gfx::set_icon_px(px_for_bar(crate::bar::bar_h()));
    neri_px::gfx::set_icon_container(container.0, container.1, accent);
    match p {
        Pick::Pixel => neri_px::gfx::set_vector_icons(false),
        Pick::Design(d) => {
            neri_px::gfx::set_vector_icons(true);
            neri_px::gfx::set_icon_design(d);
        }
    }
    Scope { was }
}

impl Drop for Scope {
    fn drop(&mut self) {
        neri_px::gfx::set_vector_icons(self.was.0);
        neri_px::gfx::set_icon_design(self.was.1);
        neri_px::gfx::set_icon_px(self.was.3);
        neri_px::gfx::set_icon_container(self.was.2 .0, self.was.2 .1, neri_px::gfx::C(0xff8b_7bff));
    }
}

/// does the bar draw frames behind its icons (the ring buttons of Wi-Fi, Bluetooth and sound, the container shapes and fills, the disc and
/// tile designs)? The one answer of the icon-frames setting for the bar (`iconFrames.bar`): off removes every one of them for every module
pub fn framed() -> bool {
    neri_px::frames::app_icons("bar")
}

/// the scope of one module of the bar
pub fn scope(s: &Settings, module: &str, accent: neri_px::gfx::C) -> Scope {
    // a script's module ("x:name") has the bar's design
    let framed = framed();
    let shape = if framed { SHAPES.iter().position(|i| *i == shape_of(s, module)).unwrap_or(0) } else { 0 };
    let fill = if framed { FILLS.iter().position(|i| *i == fill_of(s, module)).unwrap_or(0) } else { 0 };
    let p = match pick(s, module) {
        // the designs that draw their glyph inside a disc, ring or square are frames too
        Pick::Design(d) if !framed && d.grows() => Pick::Design(neri_px::vicon::Design::Line),
        p => p,
    };
    enter_with(p, s.light, (shape, fill), accent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_grow_with_the_bar_and_never_shrink_below_the_old_size() {
        assert_eq!(px_for_bar(28), 14);
        assert_eq!(px_for_bar(35), 14);
        assert_eq!(px_for_bar(36), 16);
        assert_eq!(px_for_bar(56), 16);
    }

    #[test]
    fn every_design_has_an_id_a_label_and_round_trips() {
        for (i, id) in IDS.iter().enumerate() {
            assert!(valid(id));
            assert!(Pick::from_id(id).is_some(), "{id}");
            assert!(*id == "pixel" || DESIGNS.iter().any(|d| d.id() == *id), "{id} is a drawn design");
            let _ = i;
        }
        assert_eq!(IDS.len(), DESIGNS.len(), "every drawn design but the legacy bold one, plus the pixels");
        let mut seen = std::collections::HashSet::new();
        for id in IDS {
            assert!(seen.insert(label(id)), "two designs are called «{}»", label(id));
        }
    }

    #[test]
    fn the_choice_falls_back_module_then_bar_then_style() {
        let mut s = Settings::default();
        let follow = pick(&s, "net");
        s.bar_icon_style = "bold".into();
        assert_eq!(pick(&s, "net"), Pick::Design(Design::Bold));
        s.bar_icon_styles.insert("net".into(), "pixel".into());
        assert_eq!(pick(&s, "net"), Pick::Pixel);
        assert_eq!(pick(&s, "vol"), Pick::Design(Design::Bold));
        s.bar_icon_style.clear();
        assert_eq!(pick(&s, "vol"), follow);
    }
}
