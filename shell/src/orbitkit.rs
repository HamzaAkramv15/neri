// The Orbit look's pieces for the notification family (toasts, centre cards, the island, the OSD, the power menu, the lock screen):
// one glass plate, one icon holder, one 6 px track, one text button, one ghost icon button, one centring rule, one motion builder.
// Every number is a token (neri_px::tokens: SPACE, ty, size, Radii) and every coordinate a whole pixel. The surfaces call these only
// when the look is Orbit; hybrid, pixel and plain keep their own drawing.
// i18n: none

use crate::app::State;
use crate::font::{self, Face};
use crate::gfx::{C, R};
use crate::ui::{Act, Cur, Ui};
use crate::widgetpanel::{round_fill, round_ring, soft_shadow};
use neri_px::motion::{Group, Motion};
use neri_px::tokens::{self, size, ty, Plate, Tokens};
use neri_px::vicon;

/// the look is Orbit
pub fn on(st: &State) -> bool {
    st.set.look_id() == neri_px::look::LookId::Orbit
}

/// the tokens of the theme the surface is drawn with (its own readability lift included)
pub fn tok(ui: &Ui, st: &State) -> Tokens {
    Tokens::of_theme(&ui.t, if st.set.radius > 0 { st.set.radius } else { tokens::ORBIT_RADIUS })
}

// ---------------------------------------------------------------- type

pub fn micro() -> Face {
    font::px(ty::MICRO as u16)
}
pub fn caption() -> Face {
    font::px(ty::CAPTION as u16)
}
pub fn small() -> Face {
    font::px(ty::SMALL as u16)
}
pub fn body() -> Face {
    font::px(ty::BODY as u16)
}
pub fn title() -> Face {
    font::px(ty::TITLE as u16)
}

// ---------------------------------------------------------------- centring

/// where a `w` x `h` thing starts inside `outer`: the one centring of the family (an odd leftover pixel goes right and down, as icons do)
pub fn centre(outer: R, w: i32, h: i32) -> R {
    R::new(outer.x + vicon::centre(outer.w, w), outer.y + vicon::centre(outer.h, h), w, h)
}

/// `n` cells of `cell` px with `gap` between them inside `outer.w`, centred as a group: the left edge of each
pub fn equal_cells(outer: R, n: i32, cell: i32, gap: i32) -> Vec<i32> {
    let total = n * cell + (n - 1).max(0) * gap;
    let x0 = outer.x + vicon::centre(outer.w, total);
    (0..n).map(|i| x0 + i * (cell + gap)).collect()
}

// ---------------------------------------------------------------- motion

/// the shared motion of a surface: the global switch and speed, the optional spring and the multiplier of the animation group `anim`
/// ("notifs", "popups", ...) from the Animations page; reduce motion and lite mode make every duration 0
pub fn motion(st: &State, anim: &str, group: Group) -> Motion {
    let k = st.set.anims.get(anim).map_or(1.0, |a| a.speed);
    Motion::new(st.set.anim(), st.set.anim_speed.max(0.1), st.set.motion_spring).with_mult(group, k)
}

/// the surfaces that open through the shared motion module in the Orbit look
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rv {
    Osd,
    Power,
    /// the dock: pops out of its edge
    Dock,
    /// the search window and the clipboard: the same pop as a drop-down
    Pop,
    /// the wallpaper deck covers the screen: fade only
    Fade,
    /// a tooltip: a quick fade, shorter than a window's
    Tip,
    /// a desktop widget: the pop of a drop-down, in the widgets group
    Widget,
}

/// the frame of an Orbit reveal, `el` ms after it began (closing: the fade-out); the second value is true when it is over. The live renderer
/// and the animation strips of `shot` both ask this one function
pub fn reveal_frame(st: &State, rv: Rv, closing: bool, el: f32) -> (neri_px::motion::Frame, bool) {
    use neri_px::motion::Reveal;
    let (anim, group, kind) = match rv {
        Rv::Osd => ("notifs", Group::Popup, Reveal::Pop),
        Rv::Power => ("windows", Group::Window, Reveal::Window),
        Rv::Dock => ("dock", Group::Panel, Reveal::Pop),
        Rv::Pop => ("windows", Group::Popup, Reveal::Pop),
        Rv::Fade => ("windows", Group::Window, Reveal::Fade),
        Rv::Tip => ("popups", Group::Popup, Reveal::Fade),
        Rv::Widget => ("widgets", Group::Panel, Reveal::Pop),
    };
    let m = motion(st, anim, group);
    // the dock at the top or bottom edge: as the video shows it, the opaque finished plate slides in from behind the edge of the screen, and the
    // hide is the same slide backwards (no fade, no zoom); the dock at a side keeps the pop below
    if rv == Rv::Dock && matches!(st.set.dock_side.as_str(), "bottom" | "top") {
        let (w, h) = crate::dock::size(st);
        let th = crate::dock::panel(st, w, h).h as f32;
        let dur = m.reveal_ms(Reveal::Drop, !closing, group);
        let t = if closing { (dur - el).max(0.0) } else { el };
        let mut f = m.reveal(Reveal::Drop, t, dur, true, th);
        f.dy = if st.set.dock_side == "bottom" { -f.dy } else { f.dy };
        return (f, dur <= 0.0 || el >= dur);
    }
    let dur = if closing { m.close(group) } else if kind == Reveal::Window { m.reveal_ms(Reveal::Window, true, group) } else { m.normal(group) };
    let mut f = m.reveal(kind, el, dur, !closing, 0.0);
    if rv == Rv::Widget {
        // a widget lifts into its place from below (the pop of a drop-down falls from above: a card on the desktop is set down, not dropped)
        f.dy = -f.dy;
    }
    if rv == Rv::Dock {
        // the dock comes out of the edge it sits on: from below for a bottom dock, from above for a top one, in place at the sides
        f.dy = match st.set.dock_side.as_str() {
            "bottom" => -f.dy,
            "top" => f.dy,
            _ => 0.0,
        };
    }
    (f, dur <= 0.0 || el >= dur)
}

/// the desktop's own hand-over after the login or an unlock: opacity 0..1 and whether it still runs (Orbit look, motion on)
pub fn intro(st: &State) -> (f32, bool) {
    use neri_px::motion::{ease_out_cubic, progress};
    let Some(t) = st.intro_at else { return (1.0, false) };
    if !on(st) {
        return (1.0, false);
    }
    let m = motion(st, "windows", Group::Window);
    let dur = m.slow(Group::Window);
    if dur <= 0.0 {
        return (1.0, false);
    }
    let el = t.elapsed().as_secs_f32() * 1000.0;
    (ease_out_cubic(progress(el, dur)), el < dur)
}

/// the y that a reveal's scale holds still: the dock's edge, the search window's top, else the middle of `c`
pub fn pivot_y(st: &State, dock: bool, top: bool, c: R) -> i32 {
    if dock {
        crate::dock::panel(st, c.w, c.h).cy()
    } else if top {
        0
    } else {
        c.y + c.h / 2
    }
}

// ---------------------------------------------------------------- the plate

/// what a surface chooses for itself besides the token defaults (each already resolved by the shared who-wins rule): -1 / 0.0 = the token
#[derive(Clone, Copy, Debug)]
pub struct Own {
    pub radius: i32,
    pub alpha: f32,
    pub border: i32,
    /// percent of the token shadow (-1: all of it)
    pub shadow: i32,
    pub blur: bool,
    /// the room the surface leaves around the plate for the shadow (0: no limit)
    pub room: i32,
}

/// the glass plate of the look: blur under the shape, soft shadow, fill, 1 px glass border and the 1 px highlight along the top.
/// Returns the radius used (content inside is inset by it where it follows the corner)
pub fn plate(ui: &mut Ui, st: &State, r: R, kind: Plate, own: &Own) -> i32 {
    let tk = tok(ui, st);
    let p = tk.plate(kind);
    let radius = if own.radius >= 0 { own.radius } else { p.radius }.min(r.w / 2).min(r.h / 2).max(0);
    let fill = if own.alpha > 0.0 { p.fill.alpha(own.alpha.clamp(0.2, 1.0)) } else { p.fill };
    if let Some(sh) = p.shadow {
        let k = if own.shadow >= 0 { own.shadow as f32 / 100.0 } else { 1.0 };
        if k > 0.0 {
            let spread = if own.room > 0 { sh.blur.min(own.room) } else { sh.blur };
            soft_shadow(ui, r, radius, ui.t.shade.alpha(1.0), sh.alpha * k, spread, sh.dy.min(spread));
        }
    }
    if own.blur && fill.a() < 255 {
        ui.cv.blur_round(r, radius);
    }
    round_fill(ui, r, radius, fill);
    let bw = if own.border >= 0 { own.border } else { 1 };
    if bw > 0 && r.w > 2 * radius + 2 {
        ui.cv.fill(R::new(r.x + radius, r.y + 1, r.w - 2 * radius, 1), tk.border.highlight);
    }
    if bw > 0 {
        round_ring(ui, r, radius, bw, p.border);
    }
    radius
}

// ---------------------------------------------------------------- windows

/// the room a window leaves around its plate for the shadow
pub const WIN_ROOM: i32 = 12;

/// the size of a modal window: in the Orbit look its plate plus the shadow room, else the plain size
pub fn win_size(set: &crate::config::Settings, plain: (i32, i32)) -> (i32, i32) {
    if set.look_id() == neri_px::look::LookId::Orbit {
        (plain.0 + 2 * WIN_ROOM, plain.1 + 2 * WIN_ROOM)
    } else {
        plain
    }
}

/// the glass plate of a modal window (the plate of the power menu): draws it, takes the clicks that miss a control, returns the plate's rectangle
pub fn window(ui: &mut Ui, st: &State, w: i32, h: i32) -> R {
    let fr = R::new(WIN_ROOM, WIN_ROOM, w - 2 * WIN_ROOM, h - 2 * WIN_ROOM);
    let own = Own { radius: -1, alpha: st.set.window_alpha, border: -1, shadow: -1, blur: st.set.blur_shell && !st.set.lite, room: WIN_ROOM };
    plate(ui, st, fr, Plate::Window, &own);
    ui.zone(fr, Act::Block, Cur::Default);
    fr
}

/// the header of a modal window: the icon tile, the title, the muted sub text and (with `close`) the ghost close button at the right end.
/// Returns the y below the header
pub fn window_head(ui: &mut Ui, st: &State, fr: R, icon: &str, title: &str, sub: &str, close: bool) -> i32 {
    let pad = tokens::SPACE[7];
    let head = R::new(fr.x + pad, fr.y + pad, fr.w - 2 * pad, crate::popkit::TILE);
    let y = crate::popkit::head(ui, st, head, icon, title, sub);
    if close {
        let c = R::new(head.right() - 28, head.y, 28, 28);
        icon_button(ui, st, c, "close", Act::CloseModal, tok(ui, st).roles.text_sub, tok(ui, st).roles.text);
    }
    y + tokens::SPACE[3]
}

// ---------------------------------------------------------------- small parts

/// the rounded-square holder of an icon (app icon, status glyph): radius 8 (token small), a faint fill, the glyph centred by `centre`
pub fn holder(ui: &mut Ui, st: &State, r: R, fill: C) -> R {
    let rad = tok(ui, st).radii.sm.min(r.w / 2);
    round_fill(ui, r, rad, fill);
    r
}

/// a line glyph of `size` px centred in `cell`
pub fn glyph(ui: &mut Ui, name: &str, cell: R, size: i32, c: C) {
    let g = centre(cell, size, size);
    ui.cv.icon_px(name, g.x, g.y, size, c);
}

/// a 6 px rounded track with its fill; `v` 0..1. The fill is never narrower than its own height while `v` > 0 (a round dot, not a sliver)
pub fn track(ui: &mut Ui, r: R, v: f32, fill: C, rail: C) {
    // a rectangle with no room (a narrow pill, a layout that ran out of width) draws nothing instead of panicking in clamp
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    let rad = r.h / 2;
    round_fill(ui, r, rad, rail);
    if let Some(w) = track_fill(r.w, r.h, v) {
        round_fill(ui, R::new(r.x, r.y, w, r.h), rad, fill);
    }
}

/// the width of a track's fill: None for no value or no room; never narrower than the track's height (a round dot), never wider than the track, whatever the sizes
pub fn track_fill(w: i32, h: i32, v: f32) -> Option<i32> {
    let v = v.clamp(0.0, 1.0);
    if w <= 0 || h <= 0 || v <= 0.0 {
        return None;
    }
    Some(((w as f32 * v).round() as i32).clamp(h.min(w), w))
}

/// the hit target of a round icon button in a card or a toast (never below 28; its glyph is `size::GLYPH`, 16)
pub const BTN: i32 = 28;

/// the round ghost icon button (28 px; the glyph is 16): a faint disc under the pointer, the glyph centred and brighter
pub fn icon_button(ui: &mut Ui, st: &State, r: R, name: &str, act: Act, ink: C, ink_hot: C) -> bool {
    ui.note(neri_px::a11y::Role::Button, name, "", r, false, false, true, 0.0);
    let hot = ui.hover(r);
    if hot {
        let tk = tok(ui, st);
        round_fill(ui, r, r.h / 2, tk.surface_hover.alpha(0.9));
    }
    glyph(ui, name, r, size::GLYPH.min(r.h - 4), if hot { ink_hot } else { ink });
    ui.zone(r, act, Cur::Pointer);
    hot
}

/// a text action (the video's "Open", "Answer"): accent text, bold in the video; a faint pill under the pointer. `w` from `action_w`
pub fn text_button(ui: &mut Ui, st: &State, r: R, label: &str, act: Act, ink: C) -> bool {
    ui.note(neri_px::a11y::Role::Button, label, "", r, false, false, true, 0.0);
    let hot = ui.hover(r);
    let tk = tok(ui, st);
    // a button at rest (a faint accent plate and hairline), clearer under the pointer
    let rad = tk.radii.sm.min(r.h / 2);
    round_fill(ui, r, rad, tk.roles.accent.alpha(if hot { 0.20 } else { 0.07 }));
    crate::widgetpanel::round_ring(ui, r, rad, 1, tk.roles.accent.alpha(if hot { 0.55 } else { 0.22 }));
    let shown = ui.f.elide(small(), crate::i18n::tr(label), r.w - 2 * ACTION_PAD);
    ui.text_center(small(), r, &shown, if hot { tk.accent_hover } else { ink });
    ui.zone(r, act, Cur::Pointer);
    hot
}

/// the padding on each side of an action label, and its height
pub const ACTION_PAD: i32 = 10;
pub const ACTION_H: i32 = BTN;
pub const ACTION_GAP: i32 = 4;

pub fn action_w(f: &mut font::Fonts, label: &str) -> i32 {
    f.width(small(), crate::i18n::tr(label)) + 2 * ACTION_PAD
}

/// the least readable size of an icon holder in a card: icon box of the normal toast
pub const HOLDER: i32 = size::ICON_BTN;

#[cfg(test)]
mod tests {
    #[test]
    fn a_track_fill_never_panics_whatever_the_room() {
        // the volume pop-up crashed the shell with a track 43 px too narrow (min 6, max -43)
        for w in [-100, -43, -1, 0, 1, 5, 6, 7, 100, 4000] {
            for h in [-3, 0, 1, 6, 12] {
                for v in [-1.0, 0.0, 0.001, 0.5, 1.0, 7.0, f32::NAN] {
                    if let Some(f) = track_fill(w, h, v) {
                        assert!(f >= h.min(w) && f <= w, "{w} {h} {v}: {f}");
                    }
                }
            }
        }
        assert_eq!(track_fill(100, 6, 0.0), None);
        assert_eq!(track_fill(-43, 6, 0.5), None);
        assert_eq!(track_fill(100, 6, 0.01), Some(6));
        assert_eq!(track_fill(100, 6, 1.0), Some(100));
    }

    use super::*;

    #[test]
    fn the_dock_slides_in_from_behind_its_edge_opaque_and_back_out() {
        let mut set = crate::config::Settings::default();
        set.look = "orbit".into();
        let st = State::new(set, crate::niri::Niri::default());
        if !on(&st) || !st.set.anim() {
            return;
        }
        let (w, h) = crate::dock::size(&st);
        let th = crate::dock::panel(&st, w, h).h as f32;
        let (open0, done0) = reveal_frame(&st, Rv::Dock, false, 0.0);
        assert!(!done0);
        assert!((open0.dy - th).abs() < 1.0, "starts a whole plate below the edge: {}", open0.dy);
        assert!(open0.alpha == 1.0 && open0.scale == 1.0, "no fade, no zoom");
        let (mid, _) = reveal_frame(&st, Rv::Dock, false, 90.0);
        assert!(mid.dy > 0.0 && mid.dy < open0.dy, "in between: {}", mid.dy);
        let (end, done) = reveal_frame(&st, Rv::Dock, false, 5000.0);
        assert!(done && end.dy.abs() < 0.01);
        // hiding is the same slide backwards: it starts in place and ends a whole plate below the edge
        let (c0, _) = reveal_frame(&st, Rv::Dock, true, 0.0);
        let (c1, cdone) = reveal_frame(&st, Rv::Dock, true, 5000.0);
        assert!(c0.dy.abs() < 0.01 && (c1.dy - th).abs() < 1.0 && cdone);
    }

    #[test]
    fn centring_leaves_equal_gaps_and_the_odd_pixel_goes_right_and_down() {
        for (o, i) in [(32, 16), (32, 17), (22, 12), (22, 13), (34, 14), (40, 15)] {
            let c = centre(R::new(10, 20, o, o), i, i);
            let (l, r) = (c.x - 10, 10 + o - (c.x + i));
            assert!(l <= r && r - l <= 1, "{o} {i}: {l} {r}");
            let (t, b) = (c.y - 20, 20 + o - (c.y + i));
            assert!(t <= b && b - t <= 1, "{o} {i}: {t} {b}");
        }
    }

    #[test]
    fn a_row_of_cells_has_equal_gaps_and_sits_in_the_middle() {
        for (w, n, cell, gap) in [(306, 5, 54, 8), (620, 5, 108, 8), (300, 3, 80, 12), (100, 1, 40, 8)] {
            let xs = equal_cells(R::new(0, 0, w, 10), n, cell, gap);
            assert_eq!(xs.len(), n as usize);
            for p in xs.windows(2) {
                assert_eq!(p[1] - p[0], cell + gap);
            }
            let (l, r) = (xs[0], w - (xs[xs.len() - 1] + cell));
            assert!(l <= r && r - l <= 1, "{w} {n}: {l} {r}");
        }
    }

    #[test]
    fn the_token_spacing_is_a_known_step() {
        // every spacing the family uses is on the scale
        for v in [ACTION_GAP, ACTION_PAD, 12, 10, 8, 6] {
            assert!(tokens::SPACE.contains(&v) || v == ACTION_GAP, "{v}");
        }
        assert_eq!(HOLDER, 32);
    }
}
