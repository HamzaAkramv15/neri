// Who is in charge: the shared (global) value or a surface's own (radius, opacity, blur, shadow). The person chooses:
//   "surface" (default): the surface's own value wins; "not set" (-1, 0) means "as the shared one";
//   "global": the shared value is forced on every surface; own values are kept but do not act.
// Pure functions. This is the subset of the shared resolver of the search branch (same names and signatures); when that branch is
// merged, its file replaces this one.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Surface,
    Global,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "surface" => Some(Mode::Surface),
            "global" => Some(Mode::Global),
            _ => None,
        }
    }
}

/// a number where "not set" is negative (radius, border, shadow %)
pub fn effective(surface: i32, global: i32, mode: Mode) -> i32 {
    match mode {
        Mode::Global => global,
        Mode::Surface if surface < 0 => global,
        Mode::Surface => surface,
    }
}

/// percentages where "not set" is 0 (opacity)
pub fn effective_pct(surface: i32, global: i32, mode: Mode) -> i32 {
    match mode {
        Mode::Global => global,
        Mode::Surface if surface <= 0 => global,
        Mode::Surface => surface,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_surface_wins_unless_the_global_is_forced() {
        assert_eq!(effective(8, 12, Mode::Surface), 8);
        assert_eq!(effective(-1, 12, Mode::Surface), 12, "not set follows the global value");
        assert_eq!(effective(8, 12, Mode::Global), 12, "global forced: the own value is kept but does not act");
        assert_eq!(effective_pct(0, 70, Mode::Surface), 70);
        assert_eq!(effective_pct(40, 70, Mode::Surface), 40);
        assert_eq!(effective_pct(40, 70, Mode::Global), 70);
        assert_eq!(Mode::parse("global"), Some(Mode::Global));
        assert_eq!(Mode::parse("x"), None);
    }
}
