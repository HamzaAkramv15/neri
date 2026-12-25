// Icon frames: does an icon sit inside a rounded tinted tile (a "frame"), or is it a bare glyph? One setting for the whole desktop, a choice per
// program, a choice per kind of state or alert, and the three answers on, off and auto. The shell writes the choice into style.json
// (`iconFrames`, `iconFrameApps`, `iconFrameKinds`), the programs read it through `look::Look`, and every tile of the kit asks here.
//
// Precedence, the narrowest wins: a kind of state (`error`, `empty`...) beats the program (`files`, `bar`...), the program beats the
// global choice, and `auto` at all three levels means "what the surface itself prefers": the framed look where it is big (the Full size
// of a state, the dock-like holders of the shell) and the bare glyph where it is small, and the bare folder glyph in the file grid.
// Pure data and one lookup: the tests below pin the precedence down.

use serde_json::Value;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

/// the programs and shell surfaces that draw icon tiles (the ids of the setting)
pub const APPS: [&str; 11] = ["files", "view", "play", "shot", "calc", "monitor", "bar", "settings", "games", "notif", "clipboard"];
/// the kinds of state and alert (the ids of the setting): the states kit moods, loading, the danger confirm and the two alert levels of a notification
pub const KINDS: [&str; 10] = ["empty", "error", "warn", "unavailable", "success", "hint", "loading", "danger", "info", "critical"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    /// what the surface prefers
    #[default]
    Auto,
    On,
    Off,
}

impl Mode {
    pub fn id(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::On => "on",
            Mode::Off => "off",
        }
    }
    pub fn from_id(s: &str) -> Option<Mode> {
        [Mode::Auto, Mode::On, Mode::Off].into_iter().find(|m| m.id() == s)
    }
    /// the order a cycle button walks: auto, on, off
    pub fn next(self) -> Mode {
        match self {
            Mode::Auto => Mode::On,
            Mode::On => Mode::Off,
            Mode::Off => Mode::Auto,
        }
    }
    fn bits(self) -> u64 {
        self as u64
    }
    fn of_bits(b: u64) -> Mode {
        match b & 3 {
            1 => Mode::On,
            2 => Mode::Off,
            _ => Mode::Auto,
        }
    }
}

/// the whole choice: the global answer, one per program, one per kind
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Cfg {
    pub global: Mode,
    pub apps: [Mode; APPS.len()],
    pub kinds: [Mode; KINDS.len()],
}

pub fn app_ix(id: &str) -> Option<usize> {
    APPS.iter().position(|a| *a == id)
}
pub fn kind_ix(id: &str) -> Option<usize> {
    KINDS.iter().position(|a| *a == id)
}

impl Cfg {
    /// from style.json or shell.json: `iconFrames` ("auto", "on", "off"), `iconFrameApps` and `iconFrameKinds` (id -> the same words); anything else means auto
    pub fn from_json(v: &Value) -> Cfg {
        let mode = |x: Option<&Value>| x.and_then(|x| x.as_str()).and_then(Mode::from_id).unwrap_or_default();
        let mut c = Cfg { global: mode(v.get("iconFrames")), ..Cfg::default() };
        if let Some(o) = v.get("iconFrameApps").and_then(|x| x.as_object()) {
            for (k, x) in o {
                if let Some(i) = app_ix(k) {
                    c.apps[i] = mode(Some(x));
                }
            }
        }
        if let Some(o) = v.get("iconFrameKinds").and_then(|x| x.as_object()) {
            for (k, x) in o {
                if let Some(i) = kind_ix(k) {
                    c.kinds[i] = mode(Some(x));
                }
            }
        }
        c
    }

    /// is the icon framed? `auto` is what the surface prefers when nothing says otherwise
    pub fn resolve(&self, app: Option<usize>, kind: Option<usize>, auto: bool) -> bool {
        let said = kind.map(|i| self.kinds[i]).filter(|m| *m != Mode::Auto).or_else(|| app.map(|i| self.apps[i]).filter(|m| *m != Mode::Auto)).unwrap_or(self.global);
        match said {
            Mode::On => true,
            Mode::Off => false,
            Mode::Auto => auto,
        }
    }

    fn pack(&self) -> u64 {
        let mut v = self.global.bits();
        for (i, m) in self.apps.iter().chain(self.kinds.iter()).enumerate() {
            v |= m.bits() << (2 * (i + 1));
        }
        v
    }

    fn unpack(v: u64) -> Cfg {
        let mut c = Cfg { global: Mode::of_bits(v), ..Cfg::default() };
        for (i, m) in c.apps.iter_mut().enumerate() {
            *m = Mode::of_bits(v >> (2 * (i + 1)));
        }
        for (i, m) in c.kinds.iter_mut().enumerate() {
            *m = Mode::of_bits(v >> (2 * (APPS.len() + i + 1)));
        }
        c
    }
}

static CFG: AtomicU64 = AtomicU64::new(0);
/// the program this process is (an index of `APPS`), 255 for the shell and for a process that is none of them
static APP: AtomicU8 = AtomicU8::new(255);

pub fn set(c: Cfg) {
    CFG.store(c.pack(), Ordering::Relaxed);
}
pub fn current() -> Cfg {
    Cfg::unpack(CFG.load(Ordering::Relaxed))
}
/// the program the tiles of this process belong to (`look::Look::load("files")` says it)
pub fn set_app(id: &str) {
    APP.store(app_ix(id).map_or(255, |i| i as u8), Ordering::Relaxed);
}
fn my_app() -> Option<usize> {
    let a = APP.load(Ordering::Relaxed);
    (a != 255).then_some(a as usize)
}

/// what a program prefers for the icons it draws itself: the file grid and its menus are bare (a folder in a tinted box looked like a button),
/// everything else keeps its tile
fn auto_icons(app: usize) -> bool {
    APPS[app] != "files"
}

/// are the icons of this program framed? (`app` is an id of `APPS`; an unknown id counts as framed)
pub fn app_icons(app: &str) -> bool {
    let ix = app_ix(app);
    current().resolve(ix, None, ix.is_none_or(auto_icons))
}

/// are the icons of THIS program framed (the file grid, the menu icons of a dialog): what `orbit::file_tile` asks
pub fn my_icons() -> bool {
    let ix = my_app();
    current().resolve(ix, None, ix.is_none_or(auto_icons))
}

/// is the icon of a state or an alert of this kind framed? `big` is the size it is drawn at (the Full size of a state, a whole panel): that is
/// where `auto` keeps the frame. The program of this process takes part, the narrower kind wins over it
pub fn kind_icons(kind: &str, big: bool) -> bool {
    current().resolve(my_app(), kind_ix(kind), big)
}

/// a shell surface (`app` an id of `APPS`) that shows a kind of alert (`kind` an id of `KINDS`): the kind beats the surface; `auto` is the surface's own preference
pub fn scoped(app: &str, kind: &str, auto: bool) -> bool {
    current().resolve(app_ix(app), kind_ix(kind), auto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn auto_everywhere_is_what_the_surface_prefers() {
        let c = Cfg::default();
        assert!(c.resolve(None, None, true));
        assert!(!c.resolve(None, None, false));
        assert!(c.resolve(app_ix("bar"), kind_ix("empty"), true));
    }

    #[test]
    fn the_global_choice_beats_the_surface_and_the_program_beats_the_global() {
        let mut c = Cfg { global: Mode::Off, ..Cfg::default() };
        assert!(!c.resolve(None, None, true), "global off wins over a surface that likes frames");
        c.apps[app_ix("files").unwrap()] = Mode::On;
        assert!(c.resolve(app_ix("files"), None, false), "the program says on");
        assert!(!c.resolve(app_ix("view"), None, true), "another program keeps the global off");
    }

    #[test]
    fn the_kind_is_the_narrowest_and_beats_the_program() {
        let mut c = Cfg { global: Mode::On, ..Cfg::default() };
        c.apps[app_ix("view").unwrap()] = Mode::Off;
        assert!(!c.resolve(app_ix("view"), kind_ix("empty"), true), "the program is off, the kind says nothing");
        c.kinds[kind_ix("error").unwrap()] = Mode::On;
        assert!(c.resolve(app_ix("view"), kind_ix("error"), false), "the kind on beats the program off");
        c.kinds[kind_ix("error").unwrap()] = Mode::Off;
        c.apps[app_ix("view").unwrap()] = Mode::On;
        assert!(!c.resolve(app_ix("view"), kind_ix("error"), true), "the kind off beats the program on");
    }

    #[test]
    fn the_setting_reads_from_json_and_ignores_what_it_does_not_know() {
        let c = Cfg::from_json(&json!({ "iconFrames": "off", "iconFrameApps": { "files": "on", "nope": "off", "calc": "sideways" }, "iconFrameKinds": { "loading": "off", "x": "on" } }));
        assert_eq!(c.global, Mode::Off);
        assert_eq!(c.apps[app_ix("files").unwrap()], Mode::On);
        assert_eq!(c.apps[app_ix("calc").unwrap()], Mode::Auto, "a word that is not a mode means auto");
        assert_eq!(c.kinds[kind_ix("loading").unwrap()], Mode::Off);
        assert_eq!(Cfg::from_json(&json!({})), Cfg::default());
        assert_eq!(Cfg::from_json(&json!({ "iconFrames": 7 })), Cfg::default());
    }

    #[test]
    fn the_packed_form_keeps_every_entry() {
        let mut c = Cfg { global: Mode::On, ..Cfg::default() };
        for i in 0..APPS.len() {
            c.apps[i] = [Mode::Auto, Mode::On, Mode::Off][i % 3];
        }
        for i in 0..KINDS.len() {
            c.kinds[i] = [Mode::Off, Mode::Auto, Mode::On][i % 3];
        }
        assert_eq!(Cfg::unpack(c.pack()), c);
    }

    #[test]
    fn the_file_grid_is_bare_unless_asked_and_a_cycle_visits_all_three() {
        assert!(!auto_icons(app_ix("files").unwrap()));
        assert!(auto_icons(app_ix("view").unwrap()));
        assert_eq!(Mode::Auto.next().next().next(), Mode::Auto);
        for m in [Mode::Auto, Mode::On, Mode::Off] {
            assert_eq!(Mode::from_id(m.id()), Some(m));
        }
    }
}
