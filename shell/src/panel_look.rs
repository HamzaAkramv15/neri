// Panel look: what the top bar adds on top of its geometry (bar.rs), in one place, so the shared material look (frost / glass, planned) can
// take over the plate in one function and the bar's own choices stay settings:
//   * `plate_fill`  the one function that paints a bar plate (strip, floating, split and pill plates) and `popup_fill` for the pop-ups that follow it;
//   * `blur`        the bar's blur request, honouring `barBlur` (niri blurs a whole surface; only on/off is ours);
//   * `shade`       the room a plate's shadow needs, from `barShadowSize` / `barShadowDy`;
//   * `workspaces`  the workspace module as boxes, dots, numbers or circles (`barWsStyle`);
//   * `hover_under` the pointer feedback behind a module (`barHover`);
//   * `gap_of`, `each` pills per module (`barPillUnit`).
// Notch and island drawing stay in bar.rs / island.rs.

use crate::app::State;
use crate::config::Settings;
use crate::gfx::{BoxStyle, C, R};
use crate::theme::CLEAR;
use crate::ui::{Act, Cur, Ui};

/// the room right of and below a plate that its shadow needs, px: the larger of spread and offset (the default look needs 3)
pub fn shade(s: &Settings) -> i32 {
    s.bar_shadow_size.max(s.bar_shadow_dy).clamp(0, 24)
}

/// ask for blur under `r` unless the bar's blur is off
pub fn blur(ui: &mut Ui, s: &Settings, r: R, n: i32) {
    if s.bar_blur {
        ui.cv.blur_rect(r, n);
    }
}

/// one plate of the bar: the chosen plate style, or the theme's classic box. `r` is the plate, the shadow falls outside it
pub fn plate_fill(ui: &mut Ui, st: &State, r: R) {
    let s = &st.set;
    if crate::widgetpanel::valid_style(&s.bar_panel) {
        crate::widgetpanel::paint_opts(ui, st, &s.bar_panel, s.bar_alpha, crate::widgetpanel::Opts::bar(s), r);
    } else {
        let t = ui.t;
        let mut b = BoxStyle::new(t.glass_panel(), t.border);
        if s.bar_shadow_size > 0 && s.bar_shadow > 0 {
            b = b.shadow(shade(s));
        }
        ui.cv.pxbox(r, &b);
    }
}

/// the full-width strip: the same style without corners and shadow, a line towards the desktop
pub fn strip_fill(ui: &mut Ui, st: &State, r: R, line_at: i32) {
    let s = &st.set;
    let t = ui.t;
    blur(ui, s, r, 0);
    if crate::widgetpanel::valid_style(&s.bar_panel) {
        let mut o = crate::widgetpanel::Opts::bar(s);
        // flush with the screen edges: no corners, no shadow
        o.radius = 0;
        o.shadow = 0;
        crate::widgetpanel::paint_opts(ui, st, &s.bar_panel, s.bar_alpha, o, r);
    } else if s.bar_alpha > 0.0 {
        ui.cv.fill(r, t.panel.alpha(s.bar_alpha));
    } else {
        ui.cv.fill(r, t.glass_panel());
    }
    ui.cv.fill(R::new(r.x, line_at, r.w, 1), t.border);
}

/// the plate of a pop-up that follows the bar (the panel style, or the classic box)
pub fn popup_fill(ui: &mut Ui, st: &State, r: R, alpha: f32, window: bool) {
    let s = &st.set;
    if crate::widgetpanel::valid_style(&s.bar_panel) {
        let mut o = crate::widgetpanel::Opts::bar(s);
        o.spread_cap = o.spread_cap.max(6);
        crate::widgetpanel::paint_opts(ui, st, &s.bar_panel, alpha, o, r);
    } else {
        let t = ui.t;
        blur(ui, s, r, 0);
        let fill = if window { t.glass_bg() } else if alpha > 0.0 { t.panel.alpha(alpha) } else { t.glass_bg() };
        ui.cv.pxbox(r, &BoxStyle::new(fill, t.border).shadow(6));
    }
}

/// every module is its own capsule (pills on, split bar, `barPillUnit` = module)
pub fn each(s: &Settings) -> bool {
    crate::bar::pills(s) && s.bar_pill_unit == "module"
}

/// the space between two modules: the capsules of neighbours must not touch, so with a capsule per module it is at least two paddings and a gap
pub fn gap_of(s: &Settings, pad_in: i32) -> i32 {
    let g = s.num("bar_gap");
    if each(s) { g.max(2 * pad_in + s.bar_split_gap) } else { g }
}

/// pointer feedback behind a module drawn at `r` (before the module itself)
pub fn hover_under(ui: &mut Ui, st: &State, r: R) {
    let mode = st.set.bar_hover.as_str();
    if mode == "module" || mode == "none" || !ui.hover(r) {
        return;
    }
    let t = ui.t;
    if mode == "soft" {
        let hi = if t.light { C(0xff00_0000) } else { t.text_hi };
        crate::widgetpanel::round_fill(ui, r, r.h / 2, hi.alpha(0.12));
    } else {
        ui.cv.fill(R::new(r.x + 2, r.bottom() - 2, (r.w - 4).max(2), 2), t.red);
    }
}

// ── workspaces ──────────────────────────────────────────────────────────────

const DOT: i32 = 8;
const DOT_LONG: i32 = 22;
const DOT_GAP: i32 = 6;
const CELL: i32 = 22;
const CELL_GAP: i32 = 2;

/// the width the workspaces take in this style
pub fn ws_width(n: i32, style: &str, active_at: Option<usize>) -> i32 {
    if n <= 0 {
        return 0;
    }
    match style {
        "dots" => (n - 1) * DOT + (if active_at.is_some() { DOT_LONG } else { DOT }) + (n - 1) * DOT_GAP + 8,
        _ => n * CELL + (n - 1) * CELL_GAP,
    }
}

/// the workspace module in a style other than boxes; returns its width (draw = false only measures)
pub fn workspaces(ui: &mut Ui, st: &State, out: &str, x: i32, cy: i32, measure: bool) -> i32 {
    let t = ui.t;
    let style = st.set.bar_ws_style.as_str();
    let list = st.niri.bar_ws(out);
    let active_at = list.iter().position(|w| w.active);
    let w = ws_width(list.len() as i32, style, active_at);
    if measure {
        return w;
    }
    let mut wx = if style == "dots" { x + 4 } else { x };
    for ws in list {
        let busy = st.niri.has_windows(ws.id);
        let blink = ws.urgent && !ws.active && (st.started.elapsed().as_millis() / 400) % 2 == 1;
        if ws.urgent && !ws.active {
            ui.anim = true;
        }
        let label = ws.name.as_ref().and_then(|n| n.chars().next()).map(|c| c.to_string()).unwrap_or_else(|| ws.idx.to_string());
        let cell = if style == "dots" {
            let cw = if ws.active { DOT_LONG } else { DOT };
            let r = R::new(wx, cy - DOT / 2, cw, DOT);
            let hit = R::new(wx - DOT_GAP / 2, cy - 11, cw + DOT_GAP, 22);
            let hov = ui.hover(hit);
            let c = if blink {
                CLEAR
            } else if ws.active {
                t.red
            } else if ws.urgent {
                t.ember
            } else if busy || hov {
                t.text_dim
            } else {
                t.text_faint.alpha(0.55)
            };
            crate::widgetpanel::round_fill(ui, r, DOT / 2, c);
            wx += cw + DOT_GAP;
            hit
        } else {
            let r = R::new(wx, cy - CELL / 2, CELL, CELL);
            let hov = ui.hover(r);
            let round = if style == "circles" { CELL / 2 } else { 6 };
            if !blink {
                if ws.active {
                    crate::widgetpanel::round_fill(ui, r, round, t.red);
                } else if hov {
                    crate::widgetpanel::round_fill(ui, r, round, t.surface_hi);
                } else if style == "circles" && busy {
                    crate::widgetpanel::round_fill(ui, r, round, t.surface);
                }
                let c = if ws.active { t.on_accent } else if ws.urgent { t.ember } else if busy { t.text } else { t.text_faint };
                ui.text_center(crate::font::PX, r, &label, c);
            }
            wx += CELL + CELL_GAP;
            r
        };
        ui.zone(cell, Act::Ws(ws.id), Cur::Pointer);
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_shadow_needs_the_room_it_always_had() {
        assert_eq!(shade(&Settings::default()), 3);
    }

    #[test]
    fn a_capsule_per_module_keeps_neighbours_apart() {
        let mut s = Settings::default();
        s.bar_split = true;
        s.bar_float = true;
        s.bar_pills = true;
        assert_eq!(gap_of(&s, 8), s.num("bar_gap"), "per group the gap is the person's own");
        s.bar_pill_unit = "module".into();
        assert!(gap_of(&s, 8) >= 16 + s.bar_split_gap);
        s.bar_pills = false;
        assert_eq!(gap_of(&s, 8), s.num("bar_gap"), "without capsules nothing changes");
    }

    #[test]
    fn workspace_widths_follow_the_style() {
        assert_eq!(ws_width(0, "dots", None), 0);
        assert!(ws_width(5, "dots", Some(1)) < ws_width(5, "numbers", Some(1)));
        assert_eq!(ws_width(3, "circles", None), 3 * CELL + 2 * CELL_GAP);
    }
}
