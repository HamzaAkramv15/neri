// The motion module of the Orbit look (docs/DESIGN-TOKENS.md, part "Motion"). Pure functions: no clock, no I/O. A surface keeps the time
// it started (an `Instant` or a frame counter), asks `Motion` for a duration and then for a `Frame` of the reveal at that moment.
//
//   tokens    FAST 140 ms, NORMAL 240 ms, SLOW 350 ms; six groups with their own multiplier (the person's per-group settings)
//   easing    out_cubic (everything big), out_back (small things: buttons, tiles, dots, popup scale), spring (optional replacement)
//   reveals   pop (scale + fade + a small rise), slide (from under the bar), fade, page switch, hover and press scales
//   rules     opening comes from the trigger, closing is faster, colours always animate, reduced motion = every duration 0
// With animations off (`enabled == false`: the person's switch, "reduce motion", light mode) every duration is 0, `progress` is 1 at once
// and every `Frame` is the final one: no surface needs its own reduce-motion branch.

use crate::gfx::C;

/// base durations, ms
pub const FAST: f32 = 140.0;
pub const NORMAL: f32 = 240.0;
pub const SLOW: f32 = 350.0;
/// a close is faster than an open (fade only)
pub const CLOSE: f32 = 110.0;
/// measured from the owner's reference video (docs: MOTION-CATALOGUE.md, 30 fps, +-33 ms)
/// the control center slides down from under the bar: 6 frames, out-cubic
pub const SLIDE_MS: f32 = 200.0;
/// a panel that closes in place (control center before Settings opens): fade, 5 frames
pub const PANEL_CLOSE_MS: f32 = 165.0;
/// a window (Settings) fades in over 9 frames, out-cubic
pub const WINDOW_MS: f32 = 270.0;
/// a bar popup (sound, network, Bluetooth) is on screen in 3-4 frames: fade only, at its final size and place
pub const POPUP_OPEN_MS: f32 = 120.0;
/// and leaves in 7-8 frames: fade only, no movement
pub const POPUP_CLOSE_MS: f32 = 240.0;
/// the wallpaper deck rises like a critically damped spring of this rate (1/s): no overshoot, within 1 % at 0.55 s
pub const DECK_RISE_W: f32 = 13.0;
/// the island / notch morphs between its states (pill to panel, panel to panel) as a first-order exponential approach of this rate (1/s):
/// measured on the island video, three morphs, the remaining distance shrinks by 0.69-0.72 per frame at 30 fps (about 10.7/s); no overshoot;
/// within 2 % after 11 frames (370 ms). Token for the island helper (branch notif-motion), not used by the shell core
pub const ISLAND_MORPH_RATE: f32 = 10.7;
/// the volume OSD fades in over 4 frames (about 135 ms) with a small settle, from the QOL video; a bar slider steps 4 % per press
pub const OSD_OPEN_MS: f32 = 135.0;
/// the wallpaper deck leaves (hand down, header up, the screen's own wallpaper comes back) in this long; not in the video, kept from the first design
pub const DECK_LEAVE_MS: f32 = 300.0;
/// the celebration of a wallpaper that was just set (rings, light sweep) before the deck closes; the video has only the cross-fade (230 ms), kept
pub const SET_FX_MS: f32 = 700.0;
/// a hover fill, a hovered row or tab, a selection ring changing owner: measured on the main desktop video (f255-259 and f1217-1221, 30 fps):
/// the fill is at its final value within 2-3 frames both ways and a hover that lasts one frame already reaches full strength, so about 80 ms
/// (+-33 ms), out-cubic; no scale, no lift. Press, toggle knobs and sliders are not in any video and keep FAST
pub const FOLLOW_MS: f32 = 80.0;
/// the on-screen display holds this long; a toast this long
pub const OSD_HOLD: f32 = 1800.0;
pub const TOAST_HOLD: f32 = 5000.0;
/// one turn of a loading spinner
pub const SPIN: f32 = 900.0;
/// default shape of the optional spring (unit mass; time in seconds)
pub const SPRING_STIFFNESS: f32 = 150.0;
pub const SPRING_DAMPING: f32 = 18.0;
/// the person's overshoot multiplier default (the control for it is 0.25..2)
pub const OVERSHOOT_MULT: f32 = 1.2;
/// overshoot of the OutBack curve for each kind of thing
pub const OVERSHOOT_BUTTON: f32 = 1.1;
pub const OVERSHOOT_POPUP: f32 = 1.15;
pub const OVERSHOOT_PANEL: f32 = 1.05;
/// scale of a hovered and of a pressed button
pub const HOVER_SCALE: f32 = 1.08;
pub const PRESS_SCALE: f32 = 0.88;
/// where a popup starts: scale and rise in px (it grows out of its trigger, never flies in)
pub const POP_FROM: f32 = 0.94;
pub const POP_RISE: f32 = 10.0;
/// where a window starts
pub const WINDOW_FROM: f32 = 0.92;
/// where the slide from under the bar starts: opacity and scale
pub const SLIDE_ALPHA_FROM: f32 = 0.35;
pub const SLIDE_SCALE_FROM: f32 = 0.97;
/// a page switch fades from this opacity and shifts this many px
pub const PAGE_ALPHA_FROM: f32 = 0.55;
pub const PAGE_SHIFT: f32 = 4.0;
/// a toast slides this far along x from the edge it hangs on
pub const SIDE_FROM: f32 = 24.0;
/// a page switched along an axis (a calendar month) slides this far: half of a toast's slide
pub const PAGE_SLIDE: f32 = SIDE_FROM / 2.0;
/// the rows of a list that opens come in one after another: this many ms apart, for the first `STAGGER_ROWS` rows
pub const STAGGER_MS: f32 = 24.0;
pub const STAGGER_ROWS: usize = 6;

/// the six groups of the person's animation settings (the old ids map onto them: `Group::of_anim_id`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Window,
    Popup,
    Element,
    Tab,
    Hover,
    Panel,
}

pub const GROUPS: [Group; 6] = [Group::Window, Group::Popup, Group::Element, Group::Tab, Group::Hover, Group::Panel];

impl Group {
    pub fn id(self) -> &'static str {
        match self {
            Group::Window => "window",
            Group::Popup => "popup",
            Group::Element => "element",
            Group::Tab => "tab",
            Group::Hover => "hover",
            Group::Panel => "panel",
        }
    }
    pub fn from_id(s: &str) -> Option<Group> {
        GROUPS.iter().copied().find(|g| g.id() == s)
    }
    /// the group of the existing per-group settings (`ANIM_GROUPS` in config.rs): windows, popups, menus, notifs, widgets, dock
    pub fn of_anim_id(s: &str) -> Group {
        match s {
            "windows" => Group::Window,
            "popups" | "notifs" => Group::Popup,
            "menus" => Group::Element,
            _ => Group::Panel,
        }
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// the person's multiplier range per group
pub const MULT_MIN: f32 = 0.25;
pub const MULT_MAX: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// false: every duration is 0 (animations off, reduce motion, lite mode)
    pub enabled: bool,
    /// the global speed: 1.0 = the tokens as they are, 2.0 = twice as long
    pub speed: f32,
    /// the optional spring replaces out_cubic for movement
    pub spring: bool,
    pub stiffness: f32,
    pub damping: f32,
    pub overshoot: f32,
    mult: [f32; 6],
}

impl Default for Motion {
    fn default() -> Motion {
        Motion { enabled: true, speed: 1.0, spring: false, stiffness: SPRING_STIFFNESS, damping: SPRING_DAMPING, overshoot: OVERSHOOT_MULT, mult: [1.0; 6] }
    }
}

impl Motion {
    /// the state a look builds from its settings: the switch, the global speed and the optional spring
    pub fn new(enabled: bool, speed: f32, spring: bool) -> Motion {
        Motion { enabled, speed: if speed.is_finite() { speed } else { 1.0 }, spring, ..Motion::default() }
    }

    /// everything instant
    pub fn off() -> Motion {
        Motion { enabled: false, ..Motion::default() }
    }

    pub fn with_mult(mut self, g: Group, k: f32) -> Motion {
        self.mult[g.index()] = if k.is_finite() { k.clamp(MULT_MIN, MULT_MAX) } else { 1.0 };
        self
    }

    pub fn mult(&self, g: Group) -> f32 {
        self.mult[g.index()]
    }

    /// a token (ms) for a group: scaled by the global speed and the group's multiplier; 0 when motion is off
    pub fn ms(&self, token: f32, g: Group) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        token * self.speed.clamp(0.1, 5.0) * self.mult[g.index()]
    }
    pub fn fast(&self, g: Group) -> f32 {
        self.ms(FAST, g)
    }
    pub fn normal(&self, g: Group) -> f32 {
        self.ms(NORMAL, g)
    }
    pub fn slow(&self, g: Group) -> f32 {
        self.ms(SLOW, g)
    }
    pub fn close(&self, g: Group) -> f32 {
        self.ms(CLOSE, g)
    }
    /// duration of the reveal `kind` opening / closing, from the measured tokens (0 with motion off)
    pub fn reveal_ms(&self, kind: Reveal, opening: bool, g: Group) -> f32 {
        let t = match (kind, opening) {
            (Reveal::Drop, true) => SLIDE_MS,
            (Reveal::Drop, false) => PANEL_CLOSE_MS,
            (Reveal::Window, true) => WINDOW_MS,
            (Reveal::Fade, true) => POPUP_OPEN_MS,
            (Reveal::Fade, false) => POPUP_CLOSE_MS,
            (_, true) => NORMAL,
            (_, false) => CLOSE,
        };
        self.ms(t, g)
    }
    /// how far an island morph has come, 0..1, `secs` after it began (first-order approach, never above 1)
    pub fn island_morph(&self, secs: f32) -> f32 {
        if !self.enabled {
            return 1.0;
        }
        (1.0 - (-ISLAND_MORPH_RATE * secs.max(0.0) / self.speed.clamp(0.1, 5.0)).exp()).clamp(0.0, 1.0)
    }
    /// the deck's rise 0..1 after `secs` (critically damped spring, never above 1)
    pub fn deck_rise(&self, secs: f32) -> f32 {
        if !self.enabled {
            return 1.0;
        }
        spring_at(secs / self.speed.clamp(0.1, 5.0), DECK_RISE_W * DECK_RISE_W, 2.0 * DECK_RISE_W).min(1.0)
    }

    /// the curve of a movement: out_cubic, or the spring when the person chose it
    pub fn ease(&self, t: f32) -> f32 {
        if self.spring {
            spring_unit(t, self.stiffness, self.damping)
        } else {
            ease_out_cubic(t)
        }
    }

    /// OutBack with the person's overshoot multiplier; with the spring on, the spring (it overshoots by itself)
    pub fn back(&self, t: f32, overshoot: f32) -> f32 {
        if self.spring {
            spring_unit(t, self.stiffness, self.damping)
        } else {
            out_back(t, overshoot * self.overshoot)
        }
    }

    /// the frame of a reveal. `elapsed` ms since it began, `dur` the duration from `ms` (0: done), `opening` false = closing (fade only,
    /// no movement). `extent` px is how far a slide travels (the popup's own height)
    pub fn reveal(&self, kind: Reveal, elapsed: f32, dur: f32, opening: bool, extent: f32) -> Frame {
        let t = progress(elapsed, dur);
        if !opening {
            return Frame { alpha: 1.0 - ease_out_cubic(t), ..Frame::IDENTITY };
        }
        match kind {
            Reveal::Fade => Frame { alpha: ease_out_cubic(t), ..Frame::IDENTITY },
            Reveal::Pop => Frame { alpha: ease_out_cubic(t), scale: POP_FROM + (1.0 - POP_FROM) * self.back(t, OVERSHOOT_POPUP), dy: -POP_RISE * (1.0 - self.ease(t).min(1.0)), clip: false, ..Frame::IDENTITY },
            Reveal::Window => Frame { alpha: ease_out_cubic(t), scale: WINDOW_FROM + (1.0 - WINDOW_FROM) * self.back(t, OVERSHOOT_BUTTON), ..Frame::IDENTITY },
            Reveal::Side => Frame { alpha: ease_out_cubic(t), dx: SIDE_FROM * (1.0 - self.ease(t).min(1.0)), ..Frame::IDENTITY },
            // measured: an opaque slab at its final size slides down from behind the bar edge (clipped there); no fade, no scale
            Reveal::Drop => Frame { dy: -extent * (1.0 - ease_out_cubic(t)), clip: true, ..Frame::IDENTITY },
            Reveal::Slide => Frame {
                alpha: SLIDE_ALPHA_FROM + (1.0 - SLIDE_ALPHA_FROM) * ease_out_cubic(t),
                scale: SLIDE_SCALE_FROM + (1.0 - SLIDE_SCALE_FROM) * self.back(t, OVERSHOOT_PANEL),
                dy: -extent * (1.0 - ease_out_cubic(t)),
                clip: true,
                dx: 0.0,
            },
        }
    }

    /// the content of a page that was just switched to: it fades in from 0.55 and rises 4 px
    pub fn page(&self, elapsed: f32, dur: f32) -> Frame {
        let t = ease_out_cubic(progress(elapsed, dur));
        Frame { alpha: PAGE_ALPHA_FROM + (1.0 - PAGE_ALPHA_FROM) * t, dy: PAGE_SHIFT * (1.0 - t), ..Frame::IDENTITY }
    }

    /// scale of a button at `t` (0..1) of its hover-in (from 1.0 to 1.08) or press-in (to 0.88): out_back
    pub fn button_scale(&self, to: f32, t: f32) -> f32 {
        1.0 + (to - 1.0) * self.back(t.clamp(0.0, 1.0), OVERSHOOT_BUTTON)
    }

    /// a colour changing to another: always animated, never snapped (the theme, hover fills, borders)
    pub fn colour(&self, from: C, to: C, elapsed: f32, dur: f32) -> C {
        from.lerp(to, ease_out_cubic(progress(elapsed, dur)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reveal {
    /// scale 0.94 -> 1 with a small overshoot, fade, 10 px rise: bar popups
    Pop,
    /// from under the bar by its own height (clipped by the bar's edge), fade 0.35 -> 1, scale 0.97 -> 1: the control center
    Slide,
    /// the control center as the reference video shows it: the finished slab slides from behind the bar edge, opaque, unscaled, clipped
    Drop,
    /// fade only
    Fade,
    /// from the screen edge it hangs on: fade and a slide of `SIDE_FROM` px along x (toasts); a close fades only
    Side,
    /// scale 0.92 -> 1 and fade: windows (settings, studio)
    Window,
}

/// what to draw at a moment of a reveal: alpha 0..1, scale about the plate's centre, dy px (negative = above the final place), and whether the
/// result must be clipped to the edge it comes out of
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub alpha: f32,
    pub scale: f32,
    pub dy: f32,
    pub clip: bool,
    /// px along x (positive = towards the right edge); only `Reveal::Side` moves it
    pub dx: f32,
}

impl Frame {
    pub const IDENTITY: Frame = Frame { alpha: 1.0, scale: 1.0, dy: 0.0, clip: false, dx: 0.0 };
}

/// 0..1 of `elapsed` over `dur`; a zero (or negative) duration is "already done"
pub fn progress(elapsed: f32, dur: f32) -> f32 {
    if dur <= 0.0 {
        1.0
    } else {
        (elapsed / dur).clamp(0.0, 1.0)
    }
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

pub fn ease_in_out_quad(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

pub fn ease_in_out_sine(t: f32) -> f32 {
    -((std::f32::consts::PI * t.clamp(0.0, 1.0)).cos() - 1.0) / 2.0
}

/// OutBack as the toolkit that the look comes from defines it: (t-1)^2 ((s+1)(t-1) + s) + 1, `s` the overshoot (1.70158 is the classic one)
pub fn out_back(t: f32, s: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    u * u * ((s + 1.0) * u + s) + 1.0
}

/// the step response of a damped spring (unit mass, `stiffness`, `damping`), `t` 0..1 mapped onto the time it takes to settle: 0 at the
/// start, about 1 at the end (it may overshoot on the way), exactly 1 at t >= 1
pub fn spring_unit(t: f32, stiffness: f32, damping: f32) -> f32 {
    if t >= 1.0 {
        return 1.0;
    }
    if t <= 0.0 {
        return 0.0;
    }
    spring_at(t * spring_settle_secs(stiffness, damping), stiffness, damping)
}

/// seconds until the spring stays within 0.5 % of its target
pub fn spring_settle_secs(stiffness: f32, damping: f32) -> f32 {
    let k = stiffness.max(1.0);
    let zeta = damping.max(0.0) / (2.0 * k.sqrt());
    let w = k.sqrt();
    // the envelope e^(-zeta w t) falls under 0.005: t = ln(200) / (zeta w); capped for an undamped spring
    (5.3 / (zeta * w).max(0.5)).min(2.0)
}

/// the position at `secs` of a spring that starts at 0 and is pulled to 1
pub fn spring_at(secs: f32, stiffness: f32, damping: f32) -> f32 {
    let k = stiffness.max(1.0);
    let w = k.sqrt();
    let zeta = damping.max(0.0) / (2.0 * w);
    let t = secs.max(0.0);
    if zeta < 1.0 {
        let wd = w * (1.0 - zeta * zeta).sqrt();
        1.0 - (-zeta * w * t).exp() * ((wd * t).cos() + zeta * w / wd * (wd * t).sin())
    } else {
        // critically damped or over: no overshoot
        1.0 - (-w * t).exp() * (1.0 + w * t)
    }
}

/// the wrong-password shake: (dx px, ms) key frames; total 304 ms
pub const SHAKE: [(f32, f32); 6] = [(-12.0, 48.0), (12.0, 64.0), (-9.0, 56.0), (8.0, 52.0), (-4.0, 44.0), (0.0, 40.0)];

pub fn shake_total_ms() -> f32 {
    SHAKE.iter().map(|k| k.1).sum()
}

/// a value along key frames (target, ms), linear between them, 0 before and after
fn keys(frames: &[(f32, f32)], elapsed: f32) -> f32 {
    if elapsed <= 0.0 {
        return 0.0;
    }
    let (mut from, mut at) = (0.0f32, 0.0f32);
    for &(to, ms) in frames {
        if elapsed < at + ms {
            return from + (to - from) * ((elapsed - at) / ms);
        }
        from = to;
        at += ms;
    }
    0.0
}

/// the horizontal offset of the shake at `elapsed` ms
pub fn shake_dx(elapsed: f32) -> f32 {
    keys(&SHAKE, elapsed)
}

/// the bell: swing in degrees (target, ms), a damped ring of 540 ms
pub const RING: [(f32, f32); 6] = [(14.0, 90.0), (-11.0, 110.0), (8.0, 100.0), (-5.0, 90.0), (2.0, 80.0), (0.0, 70.0)];

impl Motion {
    /// the swing of a ringing bell at `elapsed` ms (0 with motion off)
    pub fn ring(&self, elapsed: f32, g: Group) -> f32 {
        if !self.enabled {
            return 0.0;
        }
        keys(&RING, elapsed / (self.speed.clamp(0.1, 5.0) * self.mult[g.index()]))
    }

    /// the level of a state glyph (volume waves, Wi-Fi bars, battery fill) going from `from` to `to`: one fast out-cubic move
    pub fn level(&self, from: f32, to: f32, elapsed: f32, g: Group) -> f32 {
        from + (to - from) * ease_out_cubic(progress(elapsed, self.fast(g)))
    }

    /// a page that is switched along an axis (the calendar's month): the page that arrives comes from the side the person is going to
    /// (`dir` > 0: from the right), fades from `PAGE_ALPHA_FROM` and slides `PAGE_SLIDE` px; no movement up or down
    pub fn page_dir(&self, elapsed: f32, dur: f32, dir: i32) -> Frame {
        let t = ease_out_cubic(progress(elapsed, dur));
        Frame { alpha: PAGE_ALPHA_FROM + (1.0 - PAGE_ALPHA_FROM) * t, dx: PAGE_SLIDE * dir.signum() as f32 * (1.0 - t), ..Frame::IDENTITY }
    }

    /// a row of a list that comes in (`entering`) or goes out: its opacity and how much of its height it takes (0..1). An entering row
    /// opens its space first and fades in after; a leaving row fades out first and closes its space after, so a neighbour never
    /// slides under text that is still readable
    pub fn row(&self, elapsed: f32, dur: f32, entering: bool) -> RowFrame {
        let t = progress(elapsed, dur);
        if entering {
            RowFrame { alpha: ease_out_cubic(((t - 0.25) / 0.75).max(0.0)), grow: ease_in_out_quad((t / 0.75).min(1.0)) }
        } else {
            RowFrame { alpha: 1.0 - ease_out_cubic((t / 0.6).min(1.0)), grow: 1.0 - ease_in_out_quad(((t - 0.25) / 0.75).max(0.0)) }
        }
    }

    /// the wait before row `i` of a list that has just opened starts to come in: `STAGGER_MS` per row, the first `STAGGER_ROWS` rows only
    /// (the rest come with the last of them, a long list never makes the person wait), 0 with motion off
    pub fn stagger(&self, i: usize, g: Group) -> f32 {
        self.ms(STAGGER_MS, g) * i.min(STAGGER_ROWS) as f32
    }

    /// a position gliding from `from` to `to` (a dock icon, a workspace pill): the movement curve of the person's choice
    pub fn glide(&self, from: f32, to: f32, elapsed: f32, dur: f32) -> f32 {
        from + (to - from) * self.ease(progress(elapsed, dur))
    }
}

/// what a row of a list shows at a moment of its entry or exit
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowFrame {
    pub alpha: f32,
    /// the part of its height the row takes (the rows after it are `1 - grow` of a row higher while it closes)
    pub grow: f32,
}

// ---- controls that follow a target (switch knob, hover grow, card lift) ----
// A control asks `follow(key, target)` every frame; `key` is the control's place (x, y). The value moves to a new target over FAST with out-cubic,
// and `running` says another frame is needed. A control seen for the first time starts at its target (scrolling a page never animates).
// With motion off (`set_enabled(false)`: the switch, reduced motion, lite mode) the value is the target at once.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// is motion on (the switch, reduced motion and lite mode turn it off): loops such as the shimmer of a skeleton stand still when it is not
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

#[derive(Default)]
pub struct Follower {
    at: HashMap<(i32, i32), (f32, f32, f32, f32)>,
}

impl Follower {
    /// one control at time `now` (ms): the value to draw and whether it is still moving
    pub fn step(&mut self, key: (i32, i32), to: f32, now: f32, on: bool) -> (f32, bool) {
        self.step_ms(key, to, now, on, FAST)
    }

    /// the same with the glide lasting `dur` ms (a token); a change of target in flight starts from where the value is and takes `dur` again
    pub fn step_ms(&mut self, key: (i32, i32), to: f32, now: f32, on: bool, dur: f32) -> (f32, bool) {
        if !on {
            self.at.remove(&key);
            return (to, false);
        }
        if self.at.len() > 512 {
            self.at.clear();
        }
        let e = self.at.entry(key).or_insert((to, to, now - dur, dur));
        let cur = if now - e.2 < e.3 { e.0 + (e.1 - e.0) * ease_out_cubic(progress(now - e.2, e.3)) } else { e.1 };
        if (e.1 - to).abs() > f32::EPSILON {
            *e = (cur, to, now, dur);
            return (cur, true);
        }
        (cur, now - e.2 < e.3)
    }
}

thread_local! {
    static FOLLOWER: std::cell::RefCell<(Follower, std::time::Instant)> = std::cell::RefCell::new((Follower::default(), std::time::Instant::now()));
}

/// forget every control seen so far: the next frame of each starts at its target (a screenshot run draws many pictures in one process, none may inherit a glide)
pub fn reset_follow() {
    FOLLOWER.with(|f| f.borrow_mut().0.at.clear());
}

pub fn follow(key: (i32, i32), to: f32) -> (f32, bool) {
    follow_ms(key, to, FAST)
}

/// a hover fill / row / tab highlight: the measured `FOLLOW_MS`, with the person's speed and "element" multiplier left to the caller's `Motion` where it has one
pub fn follow_hover(key: (i32, i32), to: f32) -> (f32, bool) {
    follow_ms(key, to, FOLLOW_MS)
}

pub fn follow_ms(key: (i32, i32), to: f32, dur: f32) -> (f32, bool) {
    FOLLOWER.with(|f| {
        let mut f = f.borrow_mut();
        let now = f.1.elapsed().as_secs_f32() * 1000.0;
        f.0.step_ms(key, to, now, ENABLED.load(Ordering::Relaxed), dur)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bell_rings_and_stops_and_the_level_glides() {
        let m = Motion::default();
        assert_eq!(m.ring(0.0, Group::Hover), 0.0);
        assert!(m.ring(90.0, Group::Hover) > 13.9);
        assert!(m.ring(200.0, Group::Hover) < -10.0);
        assert_eq!(m.ring(600.0, Group::Hover), 0.0);
        assert_eq!(Motion::off().ring(90.0, Group::Hover), 0.0);
        assert_eq!(m.level(0.0, 1.0, 0.0, Group::Hover), 0.0);
        assert_eq!(m.level(0.0, 1.0, 140.0, Group::Hover), 1.0);
        assert_eq!(Motion::off().level(0.2, 0.8, 0.0, Group::Hover), 0.8);
    }

    #[test]
    fn the_tokens_scale_with_the_speed_and_the_group() {
        let m = Motion::default();
        assert_eq!((m.fast(Group::Popup), m.normal(Group::Popup), m.slow(Group::Popup)), (140.0, 240.0, 350.0));
        let slow = Motion { speed: 2.0, ..Motion::default() }.with_mult(Group::Hover, 0.5);
        assert_eq!(slow.fast(Group::Window), 280.0);
        assert_eq!(slow.fast(Group::Hover), 140.0);
        assert_eq!(Motion::default().with_mult(Group::Tab, 99.0).mult(Group::Tab), MULT_MAX);
        assert_eq!(Motion::default().with_mult(Group::Tab, f32::NAN).mult(Group::Tab), 1.0);
    }

    #[test]
    fn with_motion_off_everything_is_done_at_once() {
        let m = Motion::off();
        for g in GROUPS {
            assert_eq!(m.fast(g) + m.normal(g) + m.slow(g) + m.close(g), 0.0);
        }
        for kind in [Reveal::Pop, Reveal::Slide, Reveal::Drop, Reveal::Fade, Reveal::Window, Reveal::Side] {
            let f = m.reveal(kind, 0.0, m.normal(Group::Popup), true, 300.0);
            assert_eq!((f.alpha, f.scale, f.dy, f.dx), (1.0, 1.0, 0.0, 0.0), "{kind:?}");
        }
        assert_eq!(m.page(0.0, m.fast(Group::Tab)).alpha, 1.0);
        let c = m.colour(C::hex(0x000000), C::hex(0xffffff), 0.0, 0.0);
        assert_eq!(c, C::hex(0xffffff));
    }

    #[test]
    fn the_measured_tokens_are_sampled_at_fixed_times() {
        let m = Motion::default();
        // control center: out-cubic over 200 ms, measured bottom edge .33/.63/.80/.92/.99 of the travel at frames 1..5 after f210
        let at = |ms: f32| ease_out_cubic(progress(ms, SLIDE_MS));
        assert!((at(100.0) - 0.875).abs() < 1e-3 && at(200.0) == 1.0);
        assert_eq!(m.reveal_ms(Reveal::Drop, true, Group::Panel), 200.0);
        assert_eq!(m.reveal_ms(Reveal::Drop, false, Group::Panel), 165.0);
        // the slab is opaque and unscaled the whole way (video f211: already solid), its bottom edge follows the out-cubic
        let d0 = m.reveal(Reveal::Drop, 33.3, 200.0, true, 300.0);
        assert_eq!((d0.alpha, d0.scale, d0.clip), (1.0, 1.0, true));
        assert!(((300.0 + d0.dy) / 300.0 - 0.42).abs() < 0.01);
        assert_eq!(m.reveal_ms(Reveal::Window, true, Group::Window), 270.0);
        // window alpha after 4 frames (133 ms) is about .88 (video .85)
        assert!((ease_out_cubic(progress(133.3, WINDOW_MS)) - 0.867).abs() < 0.01);
        // popup: fade only, full size from the first frame, 120 ms open, 240 close
        let o = m.reveal(Reveal::Fade, 40.0, m.reveal_ms(Reveal::Fade, true, Group::Popup), true, 0.0);
        assert_eq!((o.scale, o.dy), (1.0, 0.0));
        assert_eq!(m.reveal_ms(Reveal::Fade, false, Group::Popup), 240.0);
        let c = m.reveal(Reveal::Fade, 100.0, 240.0, false, 0.0);
        assert!(c.alpha > 0.1 && c.alpha < 0.4, "tail of the close at 100 ms: {}", c.alpha);
        // deck rise: a critically damped spring, monotone, no overshoot, settled by 0.55 s
        let mut last = 0.0;
        for i in 1..=14 {
            let v = m.deck_rise(i as f32 / 30.0);
            assert!(v >= last && v <= 1.0);
            last = v;
        }
        assert!(m.deck_rise(0.55) > 0.99 && m.deck_rise(0.1) < 0.65);
        // motion off: everything instant
        let off = Motion::off();
        assert_eq!(off.reveal_ms(Reveal::Fade, true, Group::Popup), 0.0);
        assert_eq!(off.deck_rise(0.0), 1.0);
    }

    #[test]
    fn the_curves_start_at_zero_end_at_one_and_have_the_right_shape() {
        for f in [ease_out_cubic, ease_in_out_quad, ease_in_out_sine] {
            assert!(f(0.0).abs() < 1e-6 && (f(1.0) - 1.0).abs() < 1e-6);
        }
        // out_cubic is fast first: half way in time is far more than half way in value
        assert!((ease_out_cubic(0.5) - 0.875).abs() < 1e-6);
        assert!(ease_out_cubic(0.1) > 0.27);
        // out_back passes 1 and returns; with overshoot 0 it is a plain ease
        let peak = (0..=100).map(|i| out_back(i as f32 / 100.0, OVERSHOOT_BUTTON)).fold(0.0f32, f32::max);
        assert!(peak > 1.0 && peak < 1.08, "{peak}");
        assert!((out_back(0.0, 1.1)).abs() < 1e-6 && (out_back(1.0, 1.1) - 1.0).abs() < 1e-6);
        let bigger = (0..=100).map(|i| out_back(i as f32 / 100.0, 1.7)).fold(0.0f32, f32::max);
        assert!(bigger > peak);
        // input out of range is clamped
        assert_eq!(ease_out_cubic(-1.0), 0.0);
        assert_eq!(ease_out_cubic(9.0), 1.0);
        assert!((ease_in_out_quad(0.5) - 0.5).abs() < 1e-6 && (ease_in_out_sine(0.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_spring_overshoots_a_little_and_settles_exactly() {
        assert_eq!(spring_unit(0.0, 150.0, 18.0), 0.0);
        assert_eq!(spring_unit(1.0, 150.0, 18.0), 1.0);
        let peak = (1..100).map(|i| spring_unit(i as f32 / 100.0, 150.0, 18.0)).fold(0.0f32, f32::max);
        assert!(peak > 1.0 && peak < 1.1, "overshoot {peak}");
        // the end of the run is near the target already (no jump at t = 1)
        assert!((spring_unit(0.995, 150.0, 18.0) - 1.0).abs() < 0.01);
        // an over-damped spring never passes 1
        let max = (1..100).map(|i| spring_unit(i as f32 / 100.0, 150.0, 80.0)).fold(0.0f32, f32::max);
        assert!(max <= 1.0 + 1e-4, "{max}");
        assert!(spring_settle_secs(150.0, 18.0) < 1.0);
    }

    #[test]
    fn a_pop_grows_out_of_its_trigger_and_a_close_only_fades() {
        let m = Motion::default();
        let d = m.normal(Group::Popup);
        let a = m.reveal(Reveal::Pop, 0.0, d, true, 0.0);
        assert_eq!((a.alpha, a.scale, a.dy), (0.0, POP_FROM, -POP_RISE));
        let z = m.reveal(Reveal::Pop, d, d, true, 0.0);
        assert_eq!((z.alpha, z.scale, z.dy), (1.0, 1.0, 0.0));
        let mid = m.reveal(Reveal::Pop, d * 0.5, d, true, 0.0);
        assert!(mid.alpha > 0.5 && mid.dy < 0.0 && mid.dy > -POP_RISE);
        let c = m.reveal(Reveal::Pop, d * 0.5, d, false, 0.0);
        assert_eq!((c.scale, c.dy), (1.0, 0.0), "closing does not move");
        assert!(c.alpha < 0.2 && c.alpha > 0.0);
        assert!(m.close(Group::Popup) < m.normal(Group::Popup), "closing is faster");
    }

    #[test]
    fn a_side_reveal_slides_in_along_x_and_only_fades_out() {
        let m = Motion::default();
        let d = m.normal(Group::Popup);
        let a = m.reveal(Reveal::Side, 0.0, d, true, 0.0);
        assert_eq!((a.dx, a.alpha, a.dy, a.scale), (SIDE_FROM, 0.0, 0.0, 1.0));
        let z = m.reveal(Reveal::Side, d, d, true, 0.0);
        assert_eq!((z.dx, z.alpha), (0.0, 1.0));
        let mut last = SIDE_FROM + 1.0;
        for i in 0..=20 {
            let f = m.reveal(Reveal::Side, d * i as f32 / 20.0, d, true, 0.0);
            assert!(f.dx <= last && f.dx >= 0.0, "never leaves the edge side: {}", f.dx);
            last = f.dx;
        }
        let c = m.reveal(Reveal::Side, d * 0.5, d, false, 0.0);
        assert_eq!((c.dx, c.scale), (0.0, 1.0));
    }

    #[test]
    fn a_drop_is_opaque_and_unscaled_and_ends_in_place() {
        let m = Motion::default();
        for i in 0..=20 {
            let f = m.reveal(Reveal::Drop, 10.0 * i as f32, 200.0, true, 264.0);
            assert_eq!((f.alpha, f.scale, f.dx), (1.0, 1.0, 0.0));
            assert!(f.dy <= 0.0 && f.dy >= -264.0);
        }
        assert_eq!(m.reveal(Reveal::Drop, 200.0, 200.0, true, 264.0).dy, 0.0);
    }

    #[test]
    fn a_slide_starts_hidden_under_its_edge_and_is_clipped() {
        let m = Motion::default();
        let d = m.normal(Group::Panel);
        let a = m.reveal(Reveal::Slide, 0.0, d, true, 264.0);
        assert_eq!((a.dy, a.alpha, a.clip), (-264.0, SLIDE_ALPHA_FROM, true));
        let z = m.reveal(Reveal::Slide, d, d, true, 264.0);
        assert_eq!((z.dy, z.alpha, z.scale), (0.0, 1.0, 1.0));
        // the scale may overshoot a very little on the way
        let top = (0..=100).map(|i| m.reveal(Reveal::Slide, d * i as f32 / 100.0, d, true, 100.0).scale).fold(0.0f32, f32::max);
        assert!((1.0..1.02).contains(&top), "{top}");
    }

    #[test]
    fn a_page_fades_from_55_percent_and_rises_4_px() {
        let m = Motion::default();
        let a = m.page(0.0, 140.0);
        assert_eq!((a.alpha, a.dy), (PAGE_ALPHA_FROM, PAGE_SHIFT));
        let z = m.page(140.0, 140.0);
        assert_eq!((z.alpha, z.dy), (1.0, 0.0));
    }

    #[test]
    fn a_month_comes_from_the_side_the_person_is_going_to() {
        let m = Motion::default();
        let (a, b) = (m.page_dir(0.0, 140.0, 1), m.page_dir(0.0, 140.0, -1));
        assert_eq!((a.alpha, a.dx, a.dy), (PAGE_ALPHA_FROM, PAGE_SLIDE, 0.0));
        assert_eq!(b.dx, -PAGE_SLIDE);
        let z = m.page_dir(140.0, 140.0, 1);
        assert_eq!((z.alpha, z.dx), (1.0, 0.0));
        // half-way it has done more than half (out-cubic) and never overshoots
        let h = m.page_dir(70.0, 140.0, 1);
        assert!(h.dx < PAGE_SLIDE / 2.0 && h.alpha > 0.55 + 0.45 / 2.0 && h.alpha <= 1.0);
    }

    #[test]
    fn a_row_opens_its_space_first_and_a_leaving_row_fades_before_it_closes() {
        let m = Motion::default();
        let (e0, e1) = (m.row(0.0, 200.0, true), m.row(200.0, 200.0, true));
        assert_eq!((e0.alpha, e0.grow, e1.alpha, e1.grow), (0.0, 0.0, 1.0, 1.0));
        let (x0, x1) = (m.row(0.0, 200.0, false), m.row(200.0, 200.0, false));
        assert_eq!((x0.alpha, x0.grow, x1.alpha, x1.grow), (1.0, 1.0, 0.0, 0.0));
        // a third of the way out the text is mostly gone but the space is still there
        let x = m.row(70.0, 200.0, false);
        assert!(x.alpha < 0.5 && x.grow > 0.9, "{x:?}");
        // a third of the way in the space is open but the row has hardly appeared
        let e = m.row(70.0, 200.0, true);
        assert!(e.grow > 0.3 && e.alpha < 0.4, "{e:?}");
        // monotone both ways
        for kind in [true, false] {
            let mut last = m.row(0.0, 200.0, kind);
            for i in 1..=20 {
                let f = m.row(i as f32 * 10.0, 200.0, kind);
                let s = if kind { 1.0 } else { -1.0 };
                assert!(s * (f.alpha - last.alpha) >= -1e-5 && s * (f.grow - last.grow) >= -1e-5);
                last = f;
            }
        }
        // motion off: done at once (a zero duration is "finished")
        assert_eq!(Motion::off().row(0.0, 0.0, false), RowFrame { alpha: 0.0, grow: 0.0 });
        assert_eq!(Motion::off().row(0.0, 0.0, true), RowFrame { alpha: 1.0, grow: 1.0 });
    }

    #[test]
    fn a_list_staggers_its_first_rows_only_and_scales_with_the_speed() {
        let m = Motion::default();
        assert_eq!(m.stagger(0, Group::Popup), 0.0);
        assert_eq!(m.stagger(3, Group::Popup), 3.0 * STAGGER_MS);
        assert_eq!(m.stagger(500, Group::Popup), STAGGER_ROWS as f32 * STAGGER_MS);
        assert_eq!(Motion::new(true, 2.0, false).stagger(2, Group::Popup), 4.0 * STAGGER_MS);
        assert_eq!(Motion::off().stagger(5, Group::Popup), 0.0);
    }

    #[test]
    fn a_glide_goes_from_one_place_to_the_other_and_stops_there() {
        let m = Motion::default();
        assert_eq!(m.glide(10.0, 50.0, 0.0, 140.0), 10.0);
        assert_eq!(m.glide(10.0, 50.0, 140.0, 140.0), 50.0);
        assert!(m.glide(10.0, 50.0, 40.0, 140.0) > 30.0, "out-cubic is past half-way early");
        assert_eq!(m.glide(10.0, 50.0, 0.0, 0.0), 50.0, "a zero duration is done");
    }

    #[test]
    fn hover_and_press_scales_end_where_the_tokens_say() {
        let m = Motion::default();
        assert!((m.button_scale(HOVER_SCALE, 1.0) - HOVER_SCALE).abs() < 1e-5);
        assert!((m.button_scale(PRESS_SCALE, 1.0) - PRESS_SCALE).abs() < 1e-5);
        assert_eq!(m.button_scale(HOVER_SCALE, 0.0), 1.0);
    }

    #[test]
    fn the_island_morph_follows_the_measured_decay() {
        let m = Motion::default();
        // video: the remaining distance after 1, 2, 3, 5, 8 frames (33.3 ms each) is about .52 .37 .26 .13 .06 of the first step's start
        let rem = |f: f32| 1.0 - m.island_morph(f / 30.0);
        for (f, want) in [(1.0, 0.70), (3.0, 0.34), (5.0, 0.17), (8.0, 0.07)] {
            assert!((rem(f) - want).abs() < 0.04, "frame {f}: {}", rem(f));
        }
        assert!(rem(11.0) < 0.03 && m.island_morph(5.0) <= 1.0);
        assert_eq!(Motion::off().island_morph(0.0), 1.0);
    }

    #[test]
    fn the_wrong_password_shake_is_the_listed_304_ms() {
        assert_eq!(shake_total_ms(), 304.0);
        assert_eq!(shake_dx(0.0), 0.0);
        assert_eq!(shake_dx(48.0), -12.0);
        assert_eq!(shake_dx(48.0 + 64.0), 12.0);
        assert_eq!(shake_dx(304.0), 0.0);
        assert_eq!(shake_dx(5000.0), 0.0);
        assert!(shake_dx(24.0) < 0.0 && shake_dx(24.0) > -12.0);
    }

    #[test]
    fn the_group_ids_round_trip_and_the_old_groups_map_onto_them() {
        for g in GROUPS {
            assert_eq!(Group::from_id(g.id()), Some(g));
        }
        assert_eq!(Group::from_id("nope"), None);
        for (old, new) in [("windows", Group::Window), ("popups", Group::Popup), ("notifs", Group::Popup), ("menus", Group::Element), ("widgets", Group::Panel), ("dock", Group::Panel)] {
            assert_eq!(Group::of_anim_id(old), new, "{old}");
        }
    }

    #[test]
    fn colours_always_animate_between_two_values() {
        let m = Motion::default();
        let (a, b) = (C::hex(0x000000), C::hex(0xffffff));
        assert_eq!(m.colour(a, b, 0.0, 240.0), a);
        assert_eq!(m.colour(a, b, 240.0, 240.0), b);
        let mid = m.colour(a, b, 120.0, 240.0);
        assert!(mid.0 & 0xff > 0x80, "out_cubic is ahead of linear");
    }

    #[test]
    fn nothing_asks_for_another_frame_once_settled_or_when_never_moved() {
        // every reveal is the identity frame once its time is up, and a zero duration (motion off, hidden, idle) is done at the first call
        let m = Motion::default();
        for kind in [Reveal::Pop, Reveal::Slide, Reveal::Drop, Reveal::Fade, Reveal::Window, Reveal::Side] {
            let d = m.reveal_ms(kind, true, Group::Popup);
            assert_eq!(m.reveal(kind, d, d, true, 200.0), Frame { alpha: 1.0, scale: 1.0, dy: 0.0, clip: m.reveal(kind, d, d, true, 200.0).clip, dx: 0.0 }, "{kind:?}");
            assert_eq!(progress(d + 1.0, d), 1.0);
            assert_eq!(progress(0.0, 0.0), 1.0, "a zero duration is done");
        }
        assert_eq!(m.deck_rise(5.0), 1.0);
        assert_eq!((DECK_LEAVE_MS, SET_FX_MS), (300.0, 700.0));
        // a slower speed setting stretches the rise
        assert!(Motion::new(true, 2.0, false).deck_rise(0.2) < m.deck_rise(0.2));
        // a control that was only scrolled into view never asks for frames; a settled one stops after FAST; one that moves asks until FAST is over
        let mut f = Follower::default();
        assert_eq!(f.step((1, 1), 0.0, 1000.0, true), (0.0, false));
        assert_eq!(f.step((1, 1), 0.0, 1016.0, true), (0.0, false), "first sight: no animation");
        let (_, run) = f.step((1, 1), 1.0, 1100.0, true);
        assert!(run);
        let (_, run) = f.step((1, 1), 1.0, 1100.0 + FAST * 0.5, true);
        assert!(run);
        let (v, run) = f.step((1, 1), 1.0, 1100.0 + FAST + 1.0, true);
        assert_eq!((v, run), (1.0, false), "settled: no more frames are wanted");
        // motion off: always the target, never running
        assert_eq!(f.step((1, 1), 0.0, 5000.0, false), (0.0, false));
    }

    #[test]
    fn a_hover_fill_is_done_in_the_measured_80_ms_and_retargets_without_a_jump() {
        let mut f = Follower::default();
        assert_eq!(f.step_ms((2, 2), 0.0, 1000.0, true, FOLLOW_MS), (0.0, false));
        let (v0, run) = f.step_ms((2, 2), 1.0, 1000.0, true, FOLLOW_MS);
        assert!(run && v0 == 0.0);
        // CurveSample: out-cubic at 1/3, 2/3 and the end of 80 ms (frames of the 30 fps video are 33 ms apart)
        for (t, want) in [(26.7, 0.704), (53.3, 0.963), (80.0, 1.0)] {
            let (v, _) = f.step_ms((2, 2), 1.0, 1000.0 + t, true, FOLLOW_MS);
            assert!((v - want).abs() < 0.06, "{t} ms: {v} vs {want}");
        }
        assert_eq!(f.step_ms((2, 2), 1.0, 1000.0 + 81.0, true, FOLLOW_MS), (1.0, false));
        // the pointer leaves half way: the glide back starts at the value reached, not at 1
        let mut g = Follower::default();
        g.step_ms((3, 3), 0.0, 0.0, true, FOLLOW_MS);
        g.step_ms((3, 3), 1.0, 10.0, true, FOLLOW_MS);
        let (mid, _) = g.step_ms((3, 3), 0.0, 10.0 + 30.0, true, FOLLOW_MS);
        assert!(mid > 0.5 && mid < 1.0);
        let (back, run) = g.step_ms((3, 3), 0.0, 10.0 + 30.0 + 1.0, true, FOLLOW_MS);
        assert!(run && back <= mid + 1e-3 && back > mid - 0.1);
        // reduce motion: the target at once, never running
        assert_eq!(g.step_ms((3, 3), 1.0, 9999.0, false, FOLLOW_MS), (1.0, false));
    }

    #[test]
    fn a_control_follows_its_target_over_the_fast_token() {
        let mut f = Follower::default();
        // first sight: no animation
        assert_eq!(f.step((1, 1), 0.0, 1000.0, true), (0.0, false));
        // the target flips: it starts where it was and runs
        let (v0, run) = f.step((1, 1), 1.0, 1010.0, true);
        assert!(run && v0.abs() < 1e-6);
        let (mid, run) = f.step((1, 1), 1.0, 1010.0 + FAST / 2.0, true);
        assert!(run && mid > 0.5 && mid < 1.0, "out-cubic is past halfway at half the time: {mid}");
        let (end, run) = f.step((1, 1), 1.0, 1010.0 + FAST + 1.0, true);
        assert_eq!((end, run), (1.0, false));
        // motion off: the target at once
        assert_eq!(f.step((1, 1), 0.0, 5000.0, false), (0.0, false));
    }
}
