// Icon designs of the bar's modules: one glyph set (neri_px::vicon), eight drawings, picked for the whole bar or for one module.
// `iconStyle` (line or pixel, or "" = follow the look) stays what it was for panels and the control panel and is the fallback here:
// `barIconStyle` "" means "as iconStyle says", and `barIconStyles` has the designs of single modules. The bar draws each module
// inside a `Scope` that sets the design for the icons it draws and puts the previous one back.

use crate::config::Settings;
#[cfg(test)]
use neri_px::vicon::DESIGNS;
use neri_px::vicon::Design;

/// the design ids, in the order the picker shows them; "pixel" is the 7x7 bitmap set
pub const IDS: [&str; 8] = ["line", "bold", "minimal", "duotone", "filled", "capsule", "badge", "pixel"];

/// the modules that draw an icon of their own (the ones a design can be chosen for one by one)
pub const MODULES: [&str; 14] = ["launcher", "net", "bt", "vol", "bat", "profile", "night", "caffeine", "media", "weather", "clock", "notif", "power", "control"];

/// the click keys of the picker tiles (`Act::SCycle` carries a static string): "" is "as the panels' icons"
pub fn pick_key(id: &str) -> &'static str {
    match id {
        "line" => "bar_icon:line",
        "bold" => "bar_icon:bold",
        "minimal" => "bar_icon:minimal",
        "duotone" => "bar_icon:duotone",
        "filled" => "bar_icon:filled",
        "capsule" => "bar_icon:capsule",
        "badge" => "bar_icon:badge",
        "pixel" => "bar_icon:pixel",
        _ => "bar_icon:",
    }
}

/// the click key of a module's own design: the module id after "bar_icon_of:"
pub fn module_key(m: &str) -> &'static str {
    match m {
        "launcher" => "bar_icon_of:launcher",
        "net" => "bar_icon_of:net",
        "bt" => "bar_icon_of:bt",
        "vol" => "bar_icon_of:vol",
        "bat" => "bar_icon_of:bat",
        "profile" => "bar_icon_of:profile",
        "night" => "bar_icon_of:night",
        "caffeine" => "bar_icon_of:caffeine",
        "media" => "bar_icon_of:media",
        "weather" => "bar_icon_of:weather",
        "clock" => "bar_icon_of:clock",
        "notif" => "bar_icon_of:notif",
        "power" => "bar_icon_of:power",
        _ => "bar_icon_of:control",
    }
}

/// a click on a picker tile or a module's button: the new settings value
pub fn click(s: &mut Settings, key: &str) -> bool {
    if let Some(id) = key.strip_prefix("bar_icon:") {
        s.bar_icon_style = id.to_string();
        return true;
    }
    if let Some(m) = key.strip_prefix("bar_icon_of:") {
        // inherit -> every design -> inherit
        let next = match s.bar_icon_styles.get(m).and_then(|c| IDS.iter().position(|i| i == c)) {
            None => Some(IDS[0]),
            Some(i) => IDS.get(i + 1).copied(),
        };
        match next {
            Some(id) => s.bar_icon_styles.insert(m.to_string(), id.to_string()),
            None => s.bar_icon_styles.remove(m),
        };
        return true;
    }
    false
}

pub fn valid(id: &str) -> bool {
    IDS.contains(&id)
}

/// the name of a design in plain words (a Russian key of the translation table)
pub fn label(id: &str) -> &'static str {
    match id {
        "line" => "тонкая линия",
        "bold" => "жирная линия",
        "minimal" => "лёгкий контур",
        "duotone" => "мягкая заливка",
        "filled" => "сплошные",
        "capsule" => "в кольце",
        "badge" => "на круге",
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
    was: (bool, Design),
}

pub fn enter(p: Pick) -> Scope {
    let was = (neri_px::gfx::vector_icons(), neri_px::gfx::icon_design());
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
    }
}

/// the scope of one module of the bar
pub fn scope(s: &Settings, module: &str) -> Scope {
    // a script's module ("x:name") has the bar's design
    enter(pick(s, module))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_design_has_an_id_a_label_and_round_trips() {
        for (i, id) in IDS.iter().enumerate() {
            assert!(valid(id));
            assert!(Pick::from_id(id).is_some(), "{id}");
            if i < DESIGNS.len() {
                assert_eq!(DESIGNS[i].id(), *id, "the picker order is the design order");
            }
        }
        assert_eq!(IDS.len(), DESIGNS.len() + 1);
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
