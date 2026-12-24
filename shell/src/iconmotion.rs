// Icon state motion: the level of a glyph (volume waves, Wi-Fi bars) glides and a bell swings when something arrives, both through the
// shared motion module (neri_px::motion: the fast token, out-cubic, the ring key frames), so reduce motion and the speed setting rule them.

use crate::app::State;
use crate::gfx::{C, R};
use crate::ui::Ui;
use neri_px::motion::{Group, Motion};
use neri_px::vicon::St;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

thread_local! {
    /// per key: (from, to, since) of a level and (last count, ring start) of a bell
    static LEVELS: RefCell<HashMap<&'static str, (f32, f32, Instant)>> = RefCell::new(HashMap::new());
    static RINGS: RefCell<HashMap<&'static str, (u32, Option<Instant>)>> = RefCell::new(HashMap::new());
}

/// pictures and the e2e runs use frozen clocks: motion is drawn settled
fn frozen() -> bool {
    std::env::var_os("NERI_FROZEN_NOW").is_some()
}

fn motion(st: &State) -> Motion {
    Motion::new(st.set.anim(), st.set.anim_speed.max(0.1), false)
}

/// the level to draw now for a target: it glides from where it was when the target changed
pub fn level(ui: &mut Ui, st: &State, key: &'static str, target: f32) -> f32 {
    // pictures (NERI_FROZEN_NOW) show the settled level, not whatever frame of the glide the machine reached
    if frozen() {
        return target;
    }
    let m = motion(st);
    let now = Instant::now();
    LEVELS.with(|l| {
        let mut l = l.borrow_mut();
        let e = l.entry(key).or_insert((target, target, now));
        let cur = m.level(e.0, e.1, now.duration_since(e.2).as_secs_f32() * 1000.0, Group::Hover);
        if (e.1 - target).abs() > 1e-3 {
            *e = (cur, target, now);
        }
        if (cur - target).abs() > 1e-3 {
            ui.anim = true;
        }
        cur
    })
}

/// the swing of a bell in degrees: it rings when `count` grows (never on the first look)
pub fn swing(ui: &mut Ui, st: &State, key: &'static str, count: u32) -> f32 {
    if frozen() {
        return 0.0;
    }
    let m = motion(st);
    let now = Instant::now();
    RINGS.with(|r| {
        let mut r = r.borrow_mut();
        let e = r.entry(key).or_insert((count, None));
        if count > e.0 {
            e.1 = Some(now);
        }
        e.0 = count;
        let Some(t0) = e.1 else { return 0.0 };
        let ms = now.duration_since(t0).as_secs_f32() * 1000.0;
        if ms > 600.0 * m.speed.max(1.0) {
            e.1 = None;
            return 0.0;
        }
        ui.anim = true;
        m.ring(ms, Group::Hover)
    })
}

/// a glyph in its state, 14 px centred in the cell; in the pixel style (or when the line set lacks it) the plain pixel glyph
pub fn draw(ui: &mut Ui, name: &str, cell: R, c: C, state: St) {
    if neri_px::gfx::vector_icons() && ui.cv.icon_st(name, cell, neri_px::gfx::icon_px(), c, state) {
        return;
    }
    ui.cv.icon_in(name, cell, 2, c);
}
