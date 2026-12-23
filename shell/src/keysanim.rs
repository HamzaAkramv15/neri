//! Motion of the shortcuts page: the recording chip, a row that appears or goes, the hint colour.
//! Pure easing (`Tween`, `row_in`, `slide`, `breath`) takes seconds as numbers so it is tested without a clock;
//! the drawing code asks `amount` (a chip, or the hint line under its own id) / `appear` / `gone_shift` and sets `ui.anim` while `busy` is true.
//! Animations off or reduce motion: every answer is the final value at once.
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

/// a chip changing between "idle" and "recording"
pub const CHIP_S: f32 = 0.14;
/// a new row fading in and sliding to its place
pub const ROW_IN_S: f32 = 0.18;
/// the rows below a removed one closing the gap
pub const ROW_GONE_S: f32 = 0.16;
/// one breath of the recording border
pub const BREATH_S: f32 = 1.4;

/// ease-out cubic: fast start, soft landing (the same curve the windows use to open)
pub fn out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// a value that moves from `from` to `to` over `dur` seconds, started at `t0`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub t0: f32,
}

impl Tween {
    pub fn settled(v: f32) -> Tween {
        Tween { from: v, to: v, t0: 0.0 }
    }
    pub fn at(&self, now: f32, dur: f32) -> f32 {
        let k = if dur <= 0.0 { 1.0 } else { (now - self.t0) / dur };
        self.from + (self.to - self.from) * out(k)
    }
    pub fn done(&self, now: f32, dur: f32) -> bool {
        dur <= 0.0 || self.from == self.to || now - self.t0 >= dur
    }
    /// aim at a new target: starts from where the value is now, so a reversal in the middle does not jump
    pub fn aim(&mut self, to: f32, now: f32, dur: f32) {
        if (self.to - to).abs() > f32::EPSILON {
            *self = Tween { from: self.at(now, dur), to, t0: now };
        }
    }
}

/// 0..1 progress of a new row (0: just born, 1: in place)
pub fn row_in(age: f32) -> f32 {
    out(age / ROW_IN_S)
}

/// how many pixels the rows below a removed row still have to travel up (`gap` px at the start, 0 at the end)
pub fn slide(age: f32, gap: i32) -> i32 {
    (gap as f32 * (1.0 - out(age / ROW_GONE_S))).round() as i32
}

/// a soft 0..1 breath, 0 at the start of each period
pub fn breath(t: f32) -> f32 {
    0.5 - 0.5 * (t / BREATH_S * std::f32::consts::TAU).cos()
}

#[derive(Default)]
struct Store {
    chips: HashMap<String, Tween>,
    /// the row index of the row that was just added and when
    born: Option<(usize, f32)>,
    /// the row index of the row that was just removed and when
    gone: Option<(usize, f32)>,
}

thread_local! {
    /// pictures: no time-driven motion, so a picture is the same every time
    static STILL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static EPOCH: Instant = Instant::now();
    static STORE: RefCell<Store> = RefCell::new(Store::default());
}

/// strength 0.55..1 of the recording border at this moment (always 1 for pictures)
pub fn border_breath() -> f32 {
    if STILL.with(|s| s.get()) {
        return 1.0;
    }
    0.55 + 0.45 * breath(now())
}

/// pictures call this: the border does not breathe
pub fn still() {
    STILL.with(|s| s.set(true));
}

pub fn now() -> f32 {
    EPOCH.with(|e| e.elapsed().as_secs_f32())
}

/// pictures and tests start from a clean state
pub fn reset() {
    STORE.with(|s| *s.borrow_mut() = Store::default());
}

/// a custom row was added at `i`: it fades in
pub fn row_added(i: usize) {
    row_added_after(i, 0.0);
}

/// the same, starting `delay` seconds from now: the row is added while another window is still handing over to the settings,
/// so its motion starts when the page is on screen and not underneath the window's own reveal
pub fn row_added_after(i: usize, delay: f32) {
    STORE.with(|s| s.borrow_mut().born = Some((i, now() + delay.max(0.0))));
}

/// a custom row was removed at `i`: the rows after it slide up
pub fn row_removed(i: usize) {
    STORE.with(|s| s.borrow_mut().gone = Some((i, now())));
}

/// 0..1 "recording" amount of a chip; `on` is the wanted state, `animate` false: at once
pub fn amount(id: &str, on: bool, animate: bool) -> f32 {
    let t = now();
    let target = if on { 1.0 } else { 0.0 };
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        // a chip seen for the first time is settled (a page that opens with a chip already recording does not animate)
        let tw = s.chips.entry(id.to_string()).or_insert_with(|| Tween::settled(target));
        if !animate {
            *tw = Tween::settled(target);
            return target;
        }
        tw.aim(target, t, CHIP_S);
        tw.at(t, CHIP_S)
    })
}

/// progress 0..1 of the row at `i` appearing (1 when it is not the new one or animations are off)
pub fn appear(i: usize, animate: bool) -> f32 {
    if !animate {
        return 1.0;
    }
    STORE.with(|s| match s.borrow().born {
        Some((b, t0)) if b == i => row_in((now() - t0).max(0.0)),
        _ => 1.0,
    })
}

/// pixels the row at `i` and the controls below it are still shifted down after a removal above them
pub fn gone_shift(i: usize, gap: i32, animate: bool) -> i32 {
    if !animate {
        return 0;
    }
    STORE.with(|s| match s.borrow().gone {
        Some((g, t0)) if i >= g => slide(now() - t0, gap),
        _ => 0,
    })
}

/// something is still moving: the caller keeps drawing frames (`ui.anim = true`)
pub fn busy(animate: bool) -> bool {
    if !animate {
        return false;
    }
    let t = now();
    STORE.with(|s| {
        let s = s.borrow();
        s.chips.values().any(|w| !w.done(t, CHIP_S))
            || s.born.is_some_and(|(_, t0)| t - t0 < ROW_IN_S)
            || s.gone.is_some_and(|(_, t0)| t - t0 < ROW_GONE_S)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_starts_at_zero_ends_at_one_and_never_overshoots() {
        assert_eq!(out(0.0), 0.0);
        assert_eq!(out(1.0), 1.0);
        assert_eq!(out(5.0), 1.0);
        assert_eq!(out(-1.0), 0.0);
        let mut last = 0.0;
        for i in 0..=100 {
            let v = out(i as f32 / 100.0);
            assert!(v >= last && v <= 1.0);
            last = v;
        }
    }

    #[test]
    fn a_reversal_in_the_middle_starts_from_where_the_value_is() {
        let mut w = Tween::settled(0.0);
        w.aim(1.0, 10.0, CHIP_S);
        let mid = w.at(10.0 + CHIP_S / 2.0, CHIP_S);
        assert!(mid > 0.0 && mid < 1.0);
        w.aim(0.0, 10.0 + CHIP_S / 2.0, CHIP_S);
        // no jump at the moment of the turn
        assert!((w.at(10.0 + CHIP_S / 2.0, CHIP_S) - mid).abs() < 1e-5);
        assert!(w.at(20.0, CHIP_S).abs() < 1e-5);
    }

    #[test]
    fn aiming_at_the_same_target_does_not_restart() {
        let mut w = Tween::settled(0.0);
        w.aim(1.0, 1.0, CHIP_S);
        let before = w;
        w.aim(1.0, 1.05, CHIP_S);
        assert_eq!(w, before);
    }

    #[test]
    fn a_new_row_and_a_closing_gap_last_between_120_and_200_ms() {
        for d in [ROW_IN_S, ROW_GONE_S, CHIP_S] {
            assert!((0.12..=0.2).contains(&d), "{d}");
        }
        assert_eq!(row_in(0.0), 0.0);
        assert_eq!(row_in(ROW_IN_S), 1.0);
        assert_eq!(slide(0.0, 30), 30);
        assert_eq!(slide(ROW_GONE_S, 30), 0);
        assert!(slide(ROW_GONE_S / 2.0, 30) < 30);
    }

    #[test]
    fn the_breath_stays_between_zero_and_one() {
        assert!(breath(0.0).abs() < 1e-6);
        assert!((breath(BREATH_S / 2.0) - 1.0).abs() < 1e-5);
        for i in 0..200 {
            let v = breath(i as f32 * 0.01);
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn animations_off_make_everything_instant() {
        reset();
        assert_eq!(amount("a", false, false), 0.0);
        assert_eq!(amount("a", true, false), 1.0);
        assert_eq!(amount("a", false, false), 0.0);
        row_added(3);
        row_removed(1);
        assert_eq!(appear(3, false), 1.0);
        assert_eq!(gone_shift(5, 30, false), 0);
        assert!(!busy(false));
    }

    #[test]
    fn a_chip_seen_first_is_settled_and_a_change_animates() {
        reset();
        assert_eq!(amount("c", true, true), 1.0);
        assert!(!busy(true));
        let v = amount("c", false, true);
        assert!(v > 0.9 && v <= 1.0, "starts from where it was: {v}");
        assert!(busy(true));
        row_added(2);
        assert!(appear(2, true) < 1.0);
        assert_eq!(appear(1, true), 1.0);
        row_removed(0);
        assert!(gone_shift(4, 30, true) > 0);
        reset();
    }

    #[test]
    fn a_row_added_after_a_delay_waits_then_moves() {
        reset();
        row_added_after(1, 0.5);
        assert_eq!(appear(1, true), 0.0, "before its start it sits at the start of the motion, not mid-way");
        assert!(busy(true), "the page keeps drawing frames while it waits");
        reset();
    }
}
