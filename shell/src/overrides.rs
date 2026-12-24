// Кто главнее: общая настройка или своя у окна (скругление, непрозрачность, размытие, тень). Выбирает человек:
//   «surface» (по умолчанию) — своё значение окна главнее; «не задано» (-1, 0 или пусто) значит «как общее»;
//   «global» — общее значение навязано всем окнам, свои значения хранятся, но не действуют (в настройках их видно серыми).
// Режим один на всё (`overrideMode`) и может быть свой у каждой группы (`overrideRadius`, `overrideOpacity`, `overrideBlur`,
// `overrideShadow`: пусто — как общий). Все окна считают значение здесь же, через `effective_*`: лаунчер, буфер, выпадающие,
// и будущий общий «материал». Чистые функции.

use crate::config::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// своё значение окна главнее общего
    Surface,
    /// общее главнее: свои значения не действуют
    Global,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Radius,
    Opacity,
    Blur,
    Shadow,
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

/// режим для группы: свой у группы, если задан, иначе общий
pub fn mode_of(s: &Settings, g: Group) -> Mode {
    let own = match g {
        Group::Radius => &s.override_radius,
        Group::Opacity => &s.override_opacity,
        Group::Blur => &s.override_blur,
        Group::Shadow => &s.override_shadow,
    };
    Mode::parse(own).or_else(|| Mode::parse(&s.override_mode)).unwrap_or(Mode::Surface)
}

/// число с «не задано» = отрицательное (скругление, рамка, тень в процентах): `global` — общее значение (тоже может быть -1: «как у темы»)
pub fn effective(surface: i32, global: i32, mode: Mode) -> i32 {
    match mode {
        Mode::Global => global,
        Mode::Surface if surface < 0 => global,
        Mode::Surface => surface,
    }
}

/// проценты, где «не задано» = 0 (непрозрачность): 0 — как общее
pub fn effective_pct(surface: i32, global: i32, mode: Mode) -> i32 {
    match mode {
        Mode::Global => global,
        Mode::Surface if surface <= 0 => global,
        Mode::Surface => surface,
    }
}

/// переключатель: в режиме surface решает окно, в global — общий
pub fn effective_bool(surface: bool, global: bool, mode: Mode) -> bool {
    match mode {
        Mode::Global => global,
        Mode::Surface => surface,
    }
}

/// the plate choices of a surface in the Orbit look, each resolved by the who-wins rule: its own radius, opacity (percent, 0 follows the popup opacity),
/// border, shadow (percent) and blur against the global ones. `floor` is the least opacity a person may pick (text on the plate: the readability
/// guard); `rad` is the radius used when neither the surface nor the global one says (-1: the token of the plate)
#[allow(clippy::too_many_arguments)]
pub fn plate_own(s: &Settings, radius: i32, alpha: i32, border: i32, shadow: i32, blur: bool, floor: f32, rad: i32, room: i32) -> crate::orbitkit::Own {
    let r = effective(radius, s.radius, mode_of(s, Group::Radius));
    let pct = effective_pct(alpha, (s.popup_alpha * 100.0).round() as i32, mode_of(s, Group::Opacity));
    crate::orbitkit::Own {
        radius: if r >= 0 { r } else { rad },
        alpha: if pct > 0 { (pct as f32 / 100.0).max(floor) } else { 0.0 },
        border,
        shadow: effective(shadow, -1, mode_of(s, Group::Shadow)),
        blur: effective_bool(blur, s.blur_shell, mode_of(s, Group::Blur)) && !s.lite,
        room,
    }
}

/// действуют ли свои значения окна (в настройках: серые, «главное — общее»)
pub fn surface_values_apply(s: &Settings, g: Group) -> bool {
    mode_of(s, g) == Mode::Surface
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_surface_wins_by_default_and_not_set_follows_the_global() {
        assert_eq!(effective(8, 4, Mode::Surface), 8);
        assert_eq!(effective(-1, 4, Mode::Surface), 4);
        assert_eq!(effective(0, 4, Mode::Surface), 0, "zero is a real value: square corners");
    }

    #[test]
    fn the_global_forces_every_surface_when_it_is_in_charge() {
        assert_eq!(effective(8, 4, Mode::Global), 4);
        assert_eq!(effective(-1, 4, Mode::Global), 4);
        assert_eq!(effective(8, -1, Mode::Global), -1, "the global may itself say: like the theme");
    }

    #[test]
    fn opacity_zero_means_follow() {
        assert_eq!(effective_pct(0, 80, Mode::Surface), 80);
        assert_eq!(effective_pct(60, 80, Mode::Surface), 60);
        assert_eq!(effective_pct(60, 80, Mode::Global), 80);
    }

    #[test]
    fn blur_follows_the_chosen_side() {
        assert!(!effective_bool(false, true, Mode::Surface));
        assert!(effective_bool(false, true, Mode::Global));
    }

    #[test]
    fn a_group_can_overrule_the_master() {
        let mut s = Settings::default();
        assert_eq!(mode_of(&s, Group::Radius), Mode::Surface);
        s.override_mode = "global".into();
        assert_eq!(mode_of(&s, Group::Radius), Mode::Global);
        s.override_radius = "surface".into();
        assert_eq!(mode_of(&s, Group::Radius), Mode::Surface);
        assert_eq!(mode_of(&s, Group::Blur), Mode::Global);
        assert!(!surface_values_apply(&s, Group::Opacity));
        s.override_mode = "nonsense".into();
        assert_eq!(mode_of(&s, Group::Opacity), Mode::Surface, "an unknown word is the default");
    }
}
