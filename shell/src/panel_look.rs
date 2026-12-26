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

/// who wins when a surface has its own value and there is a global one: "surface" (own value wins; -1 follows the global) or "global".
/// The shared resolver (`overrides::effective`, the master `overrideMode`) replaces these two when it lands; the signature is the same
const OVERRIDE_MODE: &str = "surface";

pub fn effective(surface: i32, global: i32, mode: &str) -> i32 {
    if mode == "global" || surface < 0 { global } else { surface }
}

/// ask for blur under `r` unless the bar's blur is off
pub fn blur(ui: &mut Ui, s: &Settings, r: R, n: i32) {
    if s.bar_blur && !previewing() {
        ui.cv.blur_rect(r, n);
    }
}

thread_local! {
    /// the bar is being drawn as a sample inside the settings window: no blur behind it, no traces on the real bar
    static PREVIEW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    /// the sample is a design tile (a few dozen px high): rails and notches get the room they need to read
    static TILE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn is_tile() -> bool {
    TILE.with(|t| t.get())
}

pub fn previewing() -> bool {
    PREVIEW.with(|p| p.get())
}

/// a live sample of the bar with the current settings, drawn by the same code as the real one over a two-tone backdrop (so transparency shows).
/// Every module of the real bar is in it (a bar too long for the room is scaled down whole, never cut). Clicks on it do nothing; hover and
/// workspace styles react to the pointer like the real bar. The notch shape is drawn as its slab (`sample_set`)
fn preview_body(ui: &mut Ui, st: &State, r: R) {
    let s = &st.set;
    let t = ui.t;
    // one backdrop for every design: a smooth wash from the theme's neutral to its accent (a stand-in for a wallpaper, no seam to cut through the bar),
    // drawn in 4 px columns
    let (left, right) = (t.surface_hi, t.red.lerp(t.bg, 0.55));
    let step = 4;
    let mut x = 0;
    while x < r.w {
        let k = (x as f32 + step as f32 / 2.0) / r.w as f32;
        ui.cv.fill(R::new(r.x + x, r.y, step.min(r.w - x), r.h), left.lerp(right, k));
        x += step;
    }
    // the notch shape never gets here: `sample_set` turns it into its slab
    let (m, side, th) = crate::bar::geo(s, r.w);
    let vertical = crate::bar::vert(s);
    let out = st.niri.ws.first().map(|w| w.output.clone()).unwrap_or_default();
    PREVIEW.with(|p| p.set(true));
    crate::widgetpanel::set_preview(true);
    ui.cv.push_clip(r);
    let n = ui.zones.len();
    // the sample is a picture: the texts it draws are not part of the page's layout (the fit check would find them overlapping)
    let laid = neri_px::gfx::laid_len();
    // every module of the real bar is drawn: at its own size when it fits, else the whole bar is scaled down evenly (never a module dropped)
    let nat = crate::bar::natural_len(ui, st, &out, is_tile());
    let room = if vertical { r.h - 8 } else { r.w - 2 * side.min(8) - 8 };
    if !vertical && nat <= r.w - 2 * side {
        let sw = (r.w - 2 * side).max(40);
        let y0 = if crate::bar::low(s) { r.bottom() - m - th } else { r.y + m };
        let (ox, oy) = (r.x + side, y0);
        ui.cv.ox += ox;
        ui.cv.oy += oy;
        crate::bar::draw_preview(ui, st, &out, sw, th);
        ui.cv.ox -= ox;
        ui.cv.oy -= oy;
    } else {
        // the bar at its natural size in a buffer of its own, then one smooth scaling onto the sample
        // (the room an embedded notch keeps under the bar for its open card is not part of the sample)
        let seen = if crate::bar::embedded(s) { th - crate::bar::EXP } else { th };
        // a rail on a tile (a picture a few dozen px high): the top of the rail at a size that can be read, cut off at the picture's edge,
        // instead of the whole rail shrunk to a thread
        let tile = vertical && is_tile();
        let (bw, bh) = if vertical { (crate::bar::bar_h(), if tile { nat.min(((r.h - 4) as f32 / 0.8) as i32) } else { nat }) } else { (nat, m + seen) };
        let mut tmp = vec![0u32; (bw * bh) as usize];
        // SAFETY: `tmp` lives to the end of this block; the canvas on it replaces the window's only while the bar is drawn and is dropped before `tmp`.
        let slice: &mut [u32] = unsafe { std::slice::from_raw_parts_mut(tmp.as_mut_ptr(), tmp.len()) };
        let mut small = neri_px::gfx::Canvas::new(slice, bw, bh);
        small.shade = ui.cv.shade;
        small.text_shade = ui.cv.text_shade;
        let saved = std::mem::replace(&mut ui.cv, small);
        let oy = if vertical || crate::bar::low(s) { 0 } else { m };
        ui.cv.oy += oy;
        crate::bar::draw_preview(ui, st, &out, if vertical { bw } else { nat }, if vertical { nat } else { th });
        drop(std::mem::replace(&mut ui.cv, saved));
        let k = if tile { 0.8 } else { (room as f32 / if vertical { bh } else { bw } as f32).min(1.0) };
        let (dw, dh) = (((bw as f32 * k).round() as i32).max(1), ((bh as f32 * k).round() as i32).max(1));
        let (dx, dy) = (if vertical && s.bar_pos == "right" { r.right() - 8 - dw } else if vertical { r.x + 8 } else { r.x + (r.w - dw) / 2 }, r.y + (r.h - dh) / 2);
        ui.cv.image_smooth(&tmp, bw, bh, R::new(dx, dy, dw, dh));
    }
    ui.zones.truncate(n);
    neri_px::gfx::laid_truncate(laid);
    ui.cv.pop_clip();
    crate::widgetpanel::set_preview(false);
    PREVIEW.with(|p| p.set(false));
}

/// a finished sample: key, width, height, pixels
type Pic = (u64, i32, i32, Vec<u32>);

thread_local! {
    /// the pictures of finished samples: (key, width, height, pixels); a handful, dropped whole when more are wanted
    static PICS: std::cell::RefCell<Vec<Pic>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// a hash of what a sample looks like: the settings, the colours of the theme, the size and the half minute (clock and battery move slowly)
pub fn set_hash(s: &Settings) -> u64 {
    use std::hash::{Hash, Hasher};
    thread_local! {
        /// the hash of the last few settings seen: spelling a whole Settings out costs more than comparing it with a copy
        static SEEN: std::cell::RefCell<Vec<(Settings, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    SEEN.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(i) = m.iter().position(|(c, _)| c == s) {
            return m[i].1;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{s:?}").hash(&mut h);
        let v = h.finish();
        if m.len() >= 16 {
            m.remove(0);
        }
        m.push((s.clone(), v));
        v
    })
}

fn pic_key(ui: &Ui, set_hash: u64, r: R, timed: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    set_hash.hash(&mut h);
    let t = ui.t;
    (t.red.0, t.bg.0, t.surface.0, t.surface_hi.0, t.text.0, t.text_faint.0, t.light, r.w, r.h).hash(&mut h);
    // (a tile of a library is not re-made as the minutes pass)
    (if timed && std::env::var_os("NERI_FROZEN_NOW").is_none() { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 30).unwrap_or(0) } else { 0 }).hash(&mut h);
    h.finish()
}

/// draws a sample from a picture kept from its last drawing while nothing it shows has changed; `make` builds the State of the sample (only when
/// the picture has to be drawn again)
fn cached(ui: &mut Ui, set_hash: u64, extra: usize, r: R, lazy: bool, draw: &mut dyn FnMut(&mut Ui, R)) -> bool {
    // a mirrored (right-to-left) screen and the tests draw live; every other scale keeps a picture in its own pixels
    if cfg!(test) || ui.cv.mirror || r.w <= 0 || r.h <= 0 || std::env::var_os("NERI_NO_PIC_CACHE").is_some() {
        draw(ui, r);
        return true;
    }
    let key = pic_key(ui, set_hash, r, !lazy) ^ ((ui.cv.s * 1000.0) as u64).wrapping_mul(0x1000_0000_01b3) ^ (extra as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let hit = PICS.with(|p| p.borrow().iter().position(|e| e.0 == key));
    if hit.is_none() {
        // a lazy sample (one of many tiles) is made only while this frame's budget lasts; the rest wait for the next frame
        if lazy && BUDGET.with(|b| b.get()) == 0 && !EAGER.load(std::sync::atomic::Ordering::Relaxed) {
            return false;
        }
        if lazy {
            BUDGET.with(|b| b.set(b.get() - 1));
        }
        let sc = ui.cv.s;
        let (pw, ph) = if sc > 1.0 { neri_px::gfx::Canvas::phys_of(r.w, r.h, sc) } else { (r.w, r.h) };
        let mut buf = vec![0u32; (pw * ph) as usize];
        {
            // SAFETY: `buf` outlives this block; the canvas on it replaces the window's only until it is swapped back and dropped here.
            let slice: &mut [u32] = unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr(), buf.len()) };
            let mut small = if sc > 1.0 { neri_px::gfx::Canvas::scaled(slice, r.w, r.h, sc) } else { neri_px::gfx::Canvas::new(slice, r.w, r.h) };
            small.shade = ui.cv.shade;
            small.text_shade = ui.cv.text_shade;
            let saved = std::mem::replace(&mut ui.cv, small);
            let (n, laid) = (ui.zones.len(), neri_px::gfx::laid_len());
            draw(ui, R::new(0, 0, r.w, r.h));
            ui.zones.truncate(n);
            neri_px::gfx::laid_truncate(laid);
            drop(std::mem::replace(&mut ui.cv, saved));
        }
        PICS.with(|p| {
            let mut p = p.borrow_mut();
            if p.len() >= 64 {
                p.remove(0);
            }
            p.push((key, pw, ph, buf));
        });
    }
    PICS.with(|p| {
        if let Some(e) = p.borrow().iter().find(|e| e.0 == key) {
            if ui.cv.s > 1.0 {
                ui.cv.blit_dev(&e.3, e.1, e.2, r);
            } else {
                ui.cv.image_smooth(&e.3, e.1, e.2, r);
            }
        }
    });
    true
}

thread_local! {
    /// how many lazy samples may still be made in this frame
    static BUDGET: std::cell::Cell<u32> = const { std::cell::Cell::new(2) };
}

/// every sample is made at once (a picture of a page is one frame)
pub static EAGER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// a frame starts: `n` lazy samples may be made in it
pub fn frame_budget(n: u32) {
    BUDGET.with(|b| b.set(n));
}

/// a sample of the bar of this State's settings
pub fn preview(ui: &mut Ui, st: &State, r: R) {
    let _ = cached(ui, set_hash(&st.set), st.niri.ws.len(), r, false, &mut |ui, rr| {
        if crate::bar::shape(&st.set) == "notch" {
            with_scratch(st.set.clone(), |st2| preview_body(ui, st2, rr));
        } else {
            preview_body(ui, st, rr);
        }
    });
}

thread_local! {
    /// the State the candidate samples are drawn with: built once (it scans the desktop files), only its settings change
    static SCRATCH: std::cell::RefCell<Option<State>> = const { std::cell::RefCell::new(None) };
}

/// the notch shape is a surface of its own; a sample draws its slab as a floating plate hanging from the top edge
pub fn sample_set(s: &Settings) -> Settings {
    let mut n = s.clone();
    if crate::bar::shape(&n) == "notch" {
        // the notch's slab: one plate hanging from the top edge in the middle, with the modules of the notch (its dynamic part is the clock)
        let mods: Vec<String> = n.bar_notch_mods.iter().filter(|m| m.as_str() != "sep").map(|m| if m == "notchdyn" { "clock".to_string() } else { m.clone() }).collect();
        n.bar_shape = String::new();
        n.bar_float = true;
        n.bar_split = true;
        n.bar_pills = false;
        n.bar_margin = 0;
        n.bar_left.clear();
        n.bar_right.clear();
        n.bar_center = mods;
    }
    n
}

fn with_scratch(set: Settings, f: impl FnOnce(&State)) {
    let set = sample_set(&set);
    let mut st = SCRATCH.with(|s| s.borrow_mut().take()).unwrap_or_else(|| State::new(set.clone(), crate::niri::Niri::default()));
    st.t = set.theme().apply();
    st.set = set;
    if crate::shot::ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        crate::shot::mock_sys(&mut st.sys);
    }
    f(&st);
    SCRATCH.with(|s| *s.borrow_mut() = Some(st));
}

/// a sample of the bar with other settings (a candidate look); the State for it is built only when the picture is made
pub fn preview_set(ui: &mut Ui, set: &Settings, r: R) {
    let _ = cached(ui, set_hash(set), 0, r, false, &mut |ui, rr| {
        with_scratch(set.clone(), |st2| preview_body(ui, st2, rr));
    });
}

/// a sample of a candidate look made from the current settings (a design tile): `base` is the hash of the settings it is made from, `salt` tells
/// the candidates apart; `make` builds the candidate only when the picture has to be drawn again
pub fn preview_derived(ui: &mut Ui, base: u64, salt: u64, r: R, lazy: bool, make: &dyn Fn() -> Settings) -> bool {
    let key = base.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt;
    cached(ui, key, 0, r, lazy, &mut |ui, rr| {
        TILE.with(|t| t.set(lazy));
        with_scratch(make(), |st2| preview_body(ui, st2, rr));
        TILE.with(|t| t.set(false));
    })
}

/// the height the sample needs for these settings
pub fn preview_height(s: &Settings) -> i32 {
    if crate::bar::vert(s) {
        return 240;
    }
    let (m, _, th) = crate::bar::geo(s, 600);
    (m + th + 14).max(58)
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

/// the bar's own plate, as numbers and colours, for any surface that should follow the bar by default (the notch card, the island): the style
/// name and options for `widgetpanel::paint_opts`, and the resolved colours. To paint it, call `plate_fill` with the rectangle
#[derive(Clone, Debug)]
#[allow(dead_code)] // the notch card and the island take their default look from here (the island helper wires it)
pub struct BarPlate {
    /// the panel style of the bar ("" when the theme's classic box is used)
    pub style: String,
    pub alpha: f32,
    pub opts: crate::widgetpanel::Opts,
    /// the fill and the border line, as the classic box draws them
    pub fill: C,
    pub border: C,
    /// the text colour that reads on the plate
    pub ink: C,
    pub radius: i32,
    /// the shadow reach in px (0 none) and its colour
    pub shadow: i32,
    pub shadow_color: C,
}

pub fn bar_plate(s: &Settings, t: &crate::theme::Theme) -> BarPlate {
    let styled = crate::widgetpanel::valid_style(&s.bar_panel);
    BarPlate {
        style: if styled { s.bar_panel.clone() } else { String::new() },
        alpha: s.bar_alpha,
        opts: crate::widgetpanel::Opts::bar(s),
        fill: t.glass_panel(),
        border: t.border,
        ink: t.text,
        radius: s.bar_radius,
        shadow: shade(s),
        shadow_color: t.shade,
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
        // the pop-up's own choices; -1 follows the bar
        o.radius = effective(s.popup_radius, o.radius, OVERRIDE_MODE);
        o.border = effective(s.popup_border, o.border, OVERRIDE_MODE);
        o.shadow = s.popup_shadow;
        o.blur = s.popup_blur;
        crate::widgetpanel::paint_opts(ui, st, &s.bar_panel, alpha, o, r);
    } else {
        let t = ui.t;
        if s.popup_blur {
            ui.cv.blur_rect(r, 0);
        }
        let fill = if window { t.glass_bg() } else if alpha > 0.0 { t.panel.alpha(alpha) } else { t.glass_bg() };
        ui.cv.pxbox(r, &BoxStyle::new(fill, t.border).shadow(if s.popup_shadow == 0 { 0 } else { 6 }));
    }
}

/// every module is its own capsule (pills on, split bar, `barPillUnit` = module)
pub fn each(s: &Settings) -> bool {
    crate::bar::pills(s) && s.bar_pill_unit == "module"
}

/// the space between two modules: the capsules of neighbours must not touch, so with a capsule per module it is at least two paddings and a gap
pub fn gap_of(s: &Settings, pad_in: i32) -> i32 {
    let g = s.num("bar_gap");
    let d = crate::modchip::density_gap(s);
    let g = if d == 0 { g } else { (g + d).max(2) };
    let g = if crate::modchip::reaches_out(s) { g.max(crate::modchip::plate_gap(crate::bar::bar_h())) } else { g };
    // an icon container (circle, ring, square...) reaches past the 14 px module on both sides: two neighbours need what it overhangs plus a clear 2 px,
    // else Wi-Fi and the sound circle ran into each other
    let g = g.max(container_gap(s));
    if each(s) { g.max(2 * pad_in + s.bar_split_gap) } else { g }
}

/// the gap two neighbouring icon modules need so that their containers (the bar's icon shape) do not touch; 0 without a container
pub fn container_gap(s: &Settings) -> i32 {
    if !crate::baricons::framed() {
        return 0;
    }
    let shapes = std::iter::once(crate::baricons::shape_of(s, "")).chain(s.bar_icon_shapes.values().map(String::as_str));
    let px = crate::baricons::px_for_bar(crate::bar::bar_h());
    shapes
        .filter_map(|id| crate::baricons::SHAPES.iter().position(|i| *i == id))
        .filter(|&i| i > 0)
        .map(|i| neri_px::vicon::container_box(i, px).0 - 14 + 2)
        .max()
        .unwrap_or(0)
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

// ── motion ──────────────────────────────────────────────────────────────────

/// a value that follows `target` over `ms` (a token of the motion module, see `hover_ms` and `fill_ms`), per `key`: the shared follower, so a
/// change of target in flight starts from where the value is. Asks for more frames until it arrives and jumps straight there when motion is off.
/// Returns 0..1 (the press of a chip goes to 1.6)
pub fn tween(ui: &mut Ui, st: &State, key: (i32, i32), target: f32, ms: f32) -> f32 {
    if !st.set.anim() || previewing() {
        return target;
    }
    let (v, run) = neri_px::motion::follow_ms((key.0 + crate::listfx::ns::HOVER, key.1), target, ms);
    if run {
        ui.anim = true;
    }
    v
}

fn hover_motion(st: &State) -> neri_px::motion::Motion {
    neri_px::motion::Motion::new(st.set.anim(), st.set.anim_speed.max(0.1), false)
}

/// the length of a hover that grows or lifts a thing (a ring, a chip): the fast token of the hover group
pub fn hover_ms(st: &State) -> f32 {
    hover_motion(st).fast(neri_px::motion::Group::Hover).max(1.0)
}

/// the length of a hover fill, a row or a tab under the pointer: the measured `FOLLOW_MS` of the hover group
pub fn fill_ms(st: &State) -> f32 {
    hover_motion(st).ms(neri_px::motion::FOLLOW_MS, neri_px::motion::Group::Hover).max(1.0)
}

/// the length of a change of workspace (the pill, the dot, the orb): the fast token of the panel group
pub fn ws_ms(st: &State) -> f32 {
    crate::orbitkit::motion(st, "windows", neri_px::motion::Group::Panel).fast(neri_px::motion::Group::Panel).max(1.0)
}

/// a round ring button of 24 px with the icon inside: the ring in `c` (the state colour), a faint fill when `on`, a stronger one under the pointer
pub fn ring(ui: &mut Ui, st: &State, x: i32, cy: i32, c: crate::gfx::C, on: bool, hov: bool) {
    // hover: the ring grows a little (the video's 1.08 scale), whole pixels only
    // an even step (2 px, one on each side) so the ring stays centred on the icon to the pixel
    let grow = 2 * tween(ui, st, (1, x), if hov { 1.0 } else { 0.0 }, hover_ms(st)).round() as i32;
    let r = R::new(x - grow / 2, cy - RING / 2 - grow / 2, RING + grow, RING + grow);
    if on || hov {
        crate::widgetpanel::round_fill(ui, r, r.w / 2, c.alpha(if hov { 0.22 } else { 0.10 }));
    }
    // the ring and disc designs carry their own ring: no second one around them
    if !(neri_px::gfx::vector_icons() && neri_px::gfx::icon_design().grows()) {
        crate::widgetpanel::round_ring(ui, r, r.w / 2, 1, c);
    }
}

/// press feedback for a bare bar item: a round wash behind it that glides in under the pointer over the shared hover token (140 ms, the same
/// `popkit::hot` every control uses; at once with reduce motion) and deepens while the button is down. Items that draw their own ring skip it
pub fn touch(ui: &mut Ui, st: &State, r: R, c: crate::gfx::C) {
    let (k, down) = crate::popkit::hot(ui, st, r, true);
    let a = 0.10 * k + if down { 0.10 } else { 0.0 };
    if a > 0.01 {
        let d = r.h.min(r.w.max(24));
        crate::widgetpanel::round_fill(ui, R::new(r.x + (r.w - d) / 2, r.y + (r.h - d) / 2, d, d), d / 2, c.alpha(a));
    }
}

/// width of a ring button
pub const RING: i32 = 24;

/// the left edge of a 14 px icon centred in a ring button that starts at `x` (the one place that rounds this)
pub fn ring_icon_x(x: i32) -> i32 {
    x + neri_px::vicon::centre(RING, ICON)
}

/// the bar's own icons are 14 px (7 cells of 2 px)
pub const ICON: i32 = 14;

/// the top edge of a 14 px icon centred on the row centre `cy`
pub fn icon_y(cy: i32) -> i32 {
    cy - ICON / 2
}

// ── workspaces ──────────────────────────────────────────────────────────────

const DOT: i32 = 8;
const DOT_LONG: i32 = 22;
const DOT_GAP: i32 = 6;
/// one slot of the orbs style: a small dot, the active one bigger and filled
const ORB_SLOT: i32 = 16;
const ORB: i32 = 7;
const ORB_ACTIVE: i32 = 11;
const CELL: i32 = 22;
const CELL_GAP: i32 = 2;

/// the width the workspaces take in this style
pub fn ws_width(n: i32, style: &str, active_at: Option<usize>) -> i32 {
    if n <= 0 {
        return 0;
    }
    match style {
        "dots" => (n - 1) * DOT + (if active_at.is_some() { DOT_LONG } else { DOT }) + (n - 1) * DOT_GAP + 8,
        "orbs" => n * ORB_SLOT,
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
    // numbers and circles: the accent cell is one marker that glides to the active workspace, the numbers are drawn over it afterwards
    let mut marker: Option<(R, i32)> = None;
    let mut labels: Vec<(R, String, crate::gfx::C)> = vec![];
    for ws in list {
        let busy = st.niri.has_windows(ws.id);
        let blink = ws.urgent && !ws.active && (st.started.elapsed().as_millis() / 400) % 2 == 1;
        if ws.urgent && !ws.active {
            ui.anim = true;
        }
        let label = ws.name.as_ref().and_then(|n| n.chars().next()).map(|c| c.to_string()).unwrap_or_else(|| ws.idx.to_string());
        let cell = if style == "orbs" {
            let slot = R::new(wx, cy - 11, ORB_SLOT, 22);
            let hov = ui.hover(slot);
            let grow = tween(ui, st, (2, ws.id as i32), if ws.active { 1.0 } else if hov { 0.5 } else { 0.0 }, ws_ms(st));
            let d = ORB + (grow * (ORB_ACTIVE - ORB) as f32).round() as i32;
            // the colour moves with the size: the orb that was active cools down while the new one warms up
            let on = tween(ui, st, (ws_key(out), 20_000 + ws.id as i32), if ws.active { 1.0 } else { 0.0 }, ws_ms(st)).clamp(0.0, 1.0);
            let rest = if ws.urgent && !ws.active {
                t.ember
            } else if busy || hov {
                t.text_dim
            } else {
                t.text_faint.alpha(0.55)
            };
            let c = if blink { CLEAR } else { rest.lerp(t.red, on) };
            crate::widgetpanel::round_fill(ui, R::new(wx + (ORB_SLOT - d) / 2, cy - d / 2, d, d), d / 2, c);
            wx += ORB_SLOT;
            slot
        } else if style == "dots" {
            // the long pill glides from the workspace that was active to the one that is: each dot grows or shrinks over the workspace token
            // and changes colour with it, so the neighbours make room smoothly
            let grow = tween(ui, st, (ws_key(out), 10_000 + ws.id as i32), if ws.active { 1.0 } else { 0.0 }, ws_ms(st)).clamp(0.0, 1.0);
            let cw = DOT + (grow * (DOT_LONG - DOT) as f32).round() as i32;
            let r = R::new(wx, cy - DOT / 2, cw, DOT);
            let hit = R::new(wx - DOT_GAP / 2, cy - 11, cw + DOT_GAP, 22);
            let hov = ui.hover(hit);
            let rest = if ws.urgent && !ws.active {
                t.ember
            } else if busy || hov {
                t.text_dim
            } else {
                t.text_faint.alpha(0.55)
            };
            let c = if blink { CLEAR } else { rest.lerp(t.red, grow) };
            crate::widgetpanel::round_fill(ui, r, DOT / 2, c);
            wx += cw + DOT_GAP;
            hit
        } else {
            let r = R::new(wx, cy - CELL / 2, CELL, CELL);
            let hov = ui.hover(r);
            let round = if style == "circles" { CELL / 2 } else { 6 };
            if !blink {
                if ws.active {
                    marker = Some((r, round));
                } else if hov {
                    crate::widgetpanel::round_fill(ui, r, round, t.surface_hi);
                } else if style == "circles" && busy {
                    crate::widgetpanel::round_fill(ui, r, round, t.surface);
                }
                let c = if ws.urgent { t.ember } else if busy { t.text } else { t.text_faint };
                labels.push((r, label, c));
            }
            wx += CELL + CELL_GAP;
            r
        };
        ui.zone(cell, Act::Ws(ws.id), Cur::Pointer);
    }
    if let Some((cell, round)) = marker {
        let mx = tween(ui, st, (ws_key(out), 1), cell.x as f32, ws_ms(st)).round() as i32;
        crate::widgetpanel::round_fill(ui, R::new(mx, cell.y, cell.w, cell.h), round, t.red);
        for (r, label, c) in labels {
            // a number ink changes as the marker passes under it
            let cover = ((mx + cell.w).min(r.right()) - mx.max(r.x)).max(0) as f32 / r.w.max(1) as f32;
            ui.text_center(crate::font::PX, r, &label, c.lerp(t.on_accent, cover.clamp(0.0, 1.0)));
        }
    } else {
        for (r, label, c) in labels {
            ui.text_center(crate::font::PX, r, &label, c);
        }
    }
    w
}

/// the key of one bar's workspace glides: a monitor has its own, the shell's keys are global
fn ws_key(out: &str) -> i32 {
    crate::listfx::ns::WORKSPACE + (crate::listfx::key_of(out) % 4000) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_button_is_centred_on_its_icon_to_the_pixel() {
        for x in [0, 1, 7, 100] {
            // horizontal centres agree
            assert_eq!(ring_icon_x(x) * 2 + ICON, x * 2 + RING);
            // vertical: the ring is cy - RING/2 .. cy + RING/2, the icon icon_y(cy) .. + ICON
            for cy in [15, 16, 19, 20] {
                assert_eq!((cy - RING / 2) * 2 + RING, icon_y(cy) * 2 + ICON);
            }
        }
        // the hover step of 2 px is split evenly: the centre does not move
        let (x, grow) = (10, 2);
        assert_eq!((x - grow / 2) * 2 + RING + grow, x * 2 + RING);
    }

    #[test]
    fn icon_containers_keep_a_clear_gap_between_neighbours() {
        let mut s = Settings::default();
        s.bar_icon_shape = "none".into();
        assert_eq!(container_gap(&s), 0, "no container, nothing to clear");
        for shape in ["circle", "ring", "squircle", "square"] {
            s.bar_icon_shape = shape.into();
            let i = crate::baricons::SHAPES.iter().position(|x| *x == shape).unwrap();
            let overhang = neri_px::vicon::container_box(i, crate::baricons::px_for_bar(crate::bar::bar_h())).0 - 14;
            if crate::baricons::framed() {
                assert!(container_gap(&s) >= overhang + 2, "{shape}: the gap clears both overhangs and 2 px");
                assert!(gap_of(&s, 8) >= container_gap(&s), "{shape}: the bar gap honours it");
            }
        }
    }

    #[test]
    fn the_default_shadow_room_follows_its_size() {
        assert_eq!(shade(&Settings::default()), 8);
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

    /// the sample in settings draws every module of the configured bar, in the bar's own order, at any width: a bar too long for the sample
    /// is scaled down whole, never cut
    #[test]
    fn the_sample_draws_exactly_the_modules_of_the_bar_at_any_width() {
        let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut set = Settings::default();
        set.bar_left = strs(&["launcher", "sep", "caffeine", "night", "cpu"]);
        set.bar_center = strs(&["clock"]);
        set.bar_right = strs(&["net", "ram", "sep", "power"]);
        let st = State::new(set.clone(), crate::niri::Niri::default());
        let mut fonts = neri_px::font::Fonts::new();
        let mut icons = neri_px::icons::Icons::new("");
        // the order the bar draws in: the left run, the right run from its outer end, then the middle
        let expected: Vec<String> = ["launcher", "caffeine", "night", "cpu", "power", "ram", "net", "clock"].iter().map(|s| s.to_string()).collect();
        for w in [1600, 700, 320] {
            let (rw, rh) = (w, 90);
            let mut buf = vec![0u32; (rw * rh) as usize];
            let mut ui = Ui { cv: neri_px::gfx::Canvas::new(&mut buf, rw, rh), f: &mut fonts, ic: &mut icons, t: st.t, zones: vec![], ptr: None, down: false, anim: false, blink: false, tr: crate::i18n::tr };
            crate::bar::take_drawn();
            preview(&mut ui, &st, R::new(0, 0, rw, rh));
            assert_eq!(crate::bar::take_drawn(), expected, "at {w} px");
        }
    }

    /// an embedded notch replaces the centre group: the sample is as long as the side groups and the notch need together. It was measured as the
    /// clock it replaces, the notch was squeezed to the room between the side groups and its modules were laid over Wi-Fi and the workspaces
    #[test]
    fn the_sample_of_an_embedded_notch_is_long_enough_for_its_modules() {
        let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut set = Settings::default();
        set.bar_left = strs(&["launcher"]);
        set.bar_center = strs(&["clock"]);
        set.bar_right = strs(&["net", "power"]);
        set.bar_notch = true;
        set.bar_notch_mods = strs(&["notchdyn", "control", "caffeine", "night"]);
        let st = State::new(set.clone(), crate::niri::Niri::default());
        let mut plain = st.set.clone();
        plain.bar_notch = false;
        let st_plain = State::new(plain, crate::niri::Niri::default());
        let mut fonts = neri_px::font::Fonts::new();
        let mut icons = neri_px::icons::Icons::new("");
        let mut buf = vec![0u32; 10];
        let mut ui = Ui { cv: neri_px::gfx::Canvas::new(&mut buf, 5, 2), f: &mut fonts, ic: &mut icons, t: st.t, zones: vec![], ptr: None, down: false, anim: false, blink: false, tr: crate::i18n::tr };
        let with = crate::bar::natural_len(&mut ui, &st, "", false);
        let without = crate::bar::natural_len(&mut ui, &st_plain, "", false);
        let inner = crate::bar::natural_len(&mut ui, &State::new(Settings { bar_left: vec![], bar_right: vec![], bar_center: strs(&["notch"]), ..set.clone() }, crate::niri::Niri::default()), "", false);
        assert!(with >= without, "the notch bar is not shorter than the plain one ({with} < {without})");
        assert!(with >= inner, "the bar holds the notch and its side groups ({with} < {inner})");
    }
}
