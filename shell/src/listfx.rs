// The motion of lists and of things that switch, in one language (Orbit look): a page that changes along an axis (the calendar's month),
// the rows of a list that come in and go out (the notification centre), the order of things that glide when a neighbour leaves.
//   every duration is a token of neri_px::motion asked through a `Motion` (the person's speed, the group's multiplier, 0 with motion off)
//   every clock is an `Instant` kept here, so a strip of the `shot` tool can set the time it asks about (`force`) and draw the same picture
// A thing seen for the first time is already finished: opening a popup or a page never replays the motion of what was already there.
// i18n: none

use crate::gfx::R;
use crate::ui::Ui;
use neri_px::motion::{Motion, RowFrame};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Instant;

/// the notification centre (the calendar popup), the notch card's page and the dock: the lists that animate their rows
pub const SLOT_CENTRE: u32 = 1;
pub const SLOT_NOTCH: u32 = 2;
pub const SLOT_DOCK: u32 = 3;
pub const SLOT_TASKS: u32 = 4;
pub const SLOT_LAUNCH: u32 = 5;
pub const SLOT_CLIP: u32 = 6;

/// the first key of the shared `Follower` (neri_px::motion::follow_ms) for each thing that glides here: far outside any x of a rectangle, so no
/// control of the toolkit (which keys by its place) can share a value with them
pub mod ns {
    pub const CAPSULE: i32 = 9_100_000;
    pub const WORKSPACE: i32 = 9_200_000;
    pub const DOCK: i32 = 9_300_000;
    pub const TASKS: i32 = 9_400_000;
    pub const EDIT: i32 = 9_600_000;
    pub const ICONS: i32 = 9_900_000;
    pub const HOVER: i32 = 9_700_000;
    pub const LIST: i32 = 9_800_000;
}

/// a value gliding to `to` over the fast token of the group (the person's speed and multiplier; 0 with motion off): the shared follower
/// with a key of its own; `anim` is set while it moves
pub fn glide(
    key: (i32, i32),
    to: f32,
    m: &Motion,
    g: neri_px::motion::Group,
    anim: &mut bool,
) -> f32 {
    let (v, run) = neri_px::motion::follow_ms(key, to, m.fast(g));
    if run {
        *anim = true;
    }
    v
}

/// a list that has not been drawn for this long is a list that has just been opened: nothing in it is new
const STALE_MS: u128 = 1500;
/// more than this many remembered things are forgotten at once (a list never holds this many visible rows)
const CAP: usize = 256;

thread_local! {
    static SWITCH: RefCell<HashMap<u64, (i64, Instant, i32)>> = RefCell::new(HashMap::new());
    static LISTS: RefCell<HashMap<u32, List>> = RefCell::new(HashMap::new());
    /// the `shot` tool: every clock of this module reads this many ms (None: the real one)
    static FORCE: Cell<Option<f32>> = const { Cell::new(None) };
    /// the `shot` tool: the direction of the switch it draws
    static FORCE_DIR: Cell<i32> = const { Cell::new(1) };
}

/// make every clock of this module read `ms` (None: back to the real one); for the animation strips of the `shot` tool
pub fn force(ms: Option<f32>, dir: i32) {
    FORCE.with(|f| f.set(ms));
    FORCE_DIR.with(|f| f.set(dir));
}

fn since(at: Instant) -> f32 {
    let real = at.elapsed().as_secs_f32() * 1000.0;
    // a moment that is more than half a minute old is "long ago" for the strips too
    match FORCE.with(|f| f.get()) {
        Some(ms) if real < 30_000.0 => ms,
        _ => real,
    }
}

/// close the place of row `id` as `vanish` does, in the lists the strips of the `shot` tool have just drawn, whatever the time they were drawn at
pub fn vanish_now(id: u64) {
    LISTS.with(|l| {
        for l in l.borrow_mut().values_mut() {
            l.last = Some(Instant::now());
        }
    });
    vanish(id);
}

/// forget everything (a screenshot run draws many pictures in one process, none may inherit a motion)
pub fn reset() {
    SWITCH.with(|s| s.borrow_mut().clear());
    LISTS.with(|s| s.borrow_mut().clear());
}

/// a stable key from a name (a group of notifications, a dock item)
pub fn key_of(s: &str) -> u64 {
    let mut h = neri_px::FNV0;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h | (1 << 40)
}

// ---------------------------------------------------------------- a page that switches

/// the thing at `key` shows `value` now: how many ms ago did it change, and which way (+1 / -1; 0 for a first sighting). A first sighting is
/// "long ago", so the first picture of anything is the finished one
pub fn switched(key: u64, value: i64) -> (f32, i32) {
    if let Some(ms) = FORCE.with(|f| f.get()) {
        return (ms, FORCE_DIR.with(|d| d.get()));
    }
    SWITCH.with(|s| {
        let mut s = s.borrow_mut();
        if s.len() > CAP {
            s.clear();
        }
        let now = Instant::now();
        match s.get_mut(&key) {
            None => {
                s.insert(key, (value, now, 0));
                (1.0e9, 0)
            }
            Some(e) => {
                if e.0 != value {
                    *e = (value, now, (value - e.0).signum() as i32);
                }
                (e.1.elapsed().as_secs_f32() * 1000.0, e.2)
            }
        }
    })
}

/// the frame of a page that changed along an axis (the month of the calendar): None when it has settled; `anim` is set while it moves
pub fn page_dir(
    m: &Motion,
    key: u64,
    value: i64,
    g: neri_px::motion::Group,
    anim: &mut bool,
) -> Option<neri_px::motion::Frame> {
    let (el, dir) = switched(key, value);
    let dur = m.fast(g);
    if dir == 0 || dur <= 0.0 || el >= dur {
        return None;
    }
    *anim = true;
    Some(m.page_dir(el, dur, dir))
}

// ---------------------------------------------------------------- the rows of a list

#[derive(Default)]
struct List {
    last: Option<Instant>,
    /// the ids and heights as the last frame drew them (the order of the list)
    order: Vec<(u64, i32)>,
    /// the same in the frame being drawn
    now: Vec<(u64, i32)>,
    born: HashMap<u64, Instant>,
    ghosts: Vec<Ghost>,
    fresh: bool,
    /// when the list was opened (its first frame after a pause): the rows of it stagger in from this moment
    opened: Option<Instant>,
    /// the last picture of each row drawn
    pics: HashMap<u64, Pic>,
}

#[derive(Clone)]
struct Ghost {
    /// the row that stood above it (None: it was the first)
    after: Option<u64>,
    h: i32,
    at: Instant,
    /// what the row looked like when it was last drawn: it fades out while its place closes
    pic: Option<Pic>,
}

/// the device pixels of a row as it was drawn, with the logical width it covered
#[derive(Clone)]
pub struct Pic {
    px: std::rc::Rc<Vec<u32>>,
    w: i32,
    h: i32,
    lw: i32,
    lx: i32,
}

/// start drawing the list `slot`
pub fn begin(slot: u32) {
    LISTS.with(|l| {
        let mut l = l.borrow_mut();
        let l = l.entry(slot).or_default();
        l.fresh = l.last.is_none_or(|t| t.elapsed().as_millis() > STALE_MS);
        if l.fresh {
            l.born.clear();
            l.ghosts.clear();
            l.order.clear();
            l.opened = Some(Instant::now());
        }
        l.now.clear();
    });
}

/// a row `id` of height `h` is drawn now: how much of it to show (`grow` of its height, `alpha` its opacity)
pub fn row(slot: u32, id: u64, h: i32, m: &Motion, g: neri_px::motion::Group) -> RowFrame {
    row_of(slot, id, h, m, g, true)
}

fn row_of(
    slot: u32,
    id: u64,
    h: i32,
    m: &Motion,
    g: neri_px::motion::Group,
    register: bool,
) -> RowFrame {
    LISTS.with(|l| {
        let mut l = l.borrow_mut();
        let l = l.entry(slot).or_default();
        if register {
            l.now.push((id, h));
        }
        if l.born.len() > CAP {
            l.born.clear();
        }
        let known = l.fresh || l.order.iter().any(|o| o.0 == id) || l.born.contains_key(&id);
        let at = *l.born.entry(id).or_insert_with(|| {
            if known {
                Instant::now() - std::time::Duration::from_secs(60)
            } else {
                Instant::now()
            }
        });
        let dur = m.fast(g);
        if dur <= 0.0 {
            return RowFrame {
                alpha: 1.0,
                grow: 1.0,
            };
        }
        let el = since(at);
        if el >= dur {
            return RowFrame {
                alpha: 1.0,
                grow: 1.0,
            };
        }
        m.row(el, dur, true)
    })
}

/// the opacity of row number `vi` of a list whose rows keep their places (the launcher, the clipboard): when the list opens the rows come in one
/// after another (`STAGGER_MS` apart), afterwards a row that was not in the list a moment ago fades up and the others stay still
pub fn fade_row(slot: u32, id: u64, vi: usize, m: &Motion, g: neri_px::motion::Group) -> f32 {
    fade_of(slot, id, vi, m, g, true)
}

/// what `fade_row` says for a row without counting it as drawn (the plate of the chosen row is drawn before the rows, with the opacity of its row)
pub fn fade_peek(slot: u32, id: u64, vi: usize, m: &Motion, g: neri_px::motion::Group) -> f32 {
    fade_of(slot, id, vi, m, g, false)
}

fn fade_of(
    slot: u32,
    id: u64,
    vi: usize,
    m: &Motion,
    g: neri_px::motion::Group,
    register: bool,
) -> f32 {
    let dur = m.fast(g);
    let f = row_of(slot, id, 0, m, g, register);
    if dur <= 0.0 {
        return 1.0;
    }
    let opened = LISTS.with(|l| l.borrow().get(&slot).and_then(|l| l.opened));
    if let Some(o) = opened {
        let el = since(o) - m.stagger(vi, g);
        if since(o) < dur + m.stagger(neri_px::motion::STAGGER_ROWS, g) {
            return neri_px::motion::ease_out_cubic(neri_px::motion::progress(el.max(0.0), dur));
        }
    }
    f.alpha
}

/// the height still held by the rows that left after `after` (None: before the first row); they close over the fast token. The pictures of
/// those rows are laid at `y` (their own x) one under the other, fading out as their room closes
#[allow(clippy::too_many_arguments)]
pub fn ghosts(
    ui: &mut Ui,
    slot: u32,
    after: Option<u64>,
    y: i32,
    m: &Motion,
    g: neri_px::motion::Group,
) -> i32 {
    let list: Vec<Ghost> = LISTS.with(|l| {
        l.borrow()
            .get(&slot)
            .map(|l| {
                l.ghosts
                    .iter()
                    .filter(|x| x.after == after)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    });
    let dur = m.fast(g);
    let mut adv = 0;
    for gh in list {
        let f = m.row(since(gh.at), dur, false);
        let shown = (gh.h as f32 * f.grow).round() as i32;
        if let (Some(p), true) = (&gh.pic, shown > 0 && f.alpha > 0.0) {
            let was = ui.cv.opacity;
            ui.cv.opacity = was * f.alpha;
            ui.cv.push_clip(R::new(p.lx, y + adv, p.lw, shown));
            ui.cv
                .blit_dev(&p.px, p.w, p.h, R::new(p.lx, y + adv, p.lw, gh.h));
            ui.cv.pop_clip();
            ui.cv.opacity = was;
        }
        adv += shown;
    }
    adv
}

/// the height `ghosts` would hold (no drawing)
#[cfg(test)]
pub fn spacer(slot: u32, after: Option<u64>, m: &Motion, g: neri_px::motion::Group) -> i32 {
    LISTS.with(|l| {
        let l = l.borrow();
        let Some(l) = l.get(&slot) else { return 0 };
        let dur = m.fast(g);
        l.ghosts
            .iter()
            .filter(|x| x.after == after)
            .map(|x| (x.h as f32 * m.row(since(x.at), dur, false).grow).round() as i32)
            .sum()
    })
}

/// remember what row `id` looks like in the rectangle `r` (the canvas is read), so that it can fade when it leaves
pub fn remember(ui: &Ui, slot: u32, id: u64, r: R) {
    if let Some((px, w, h)) = ui.cv.copy_dev(r) {
        LISTS.with(|l| {
            let mut l = l.borrow_mut();
            let l = l.entry(slot).or_default();
            if l.pics.len() > CAP {
                l.pics.clear();
            }
            l.pics.insert(
                id,
                Pic {
                    px: std::rc::Rc::new(px),
                    w,
                    h,
                    lw: r.w,
                    lx: r.x,
                },
            );
        });
    }
}

/// the row `id` is gone (removed, snoozed, cleared) in every list that showed it: its place closes instead of snapping shut
pub fn vanish(id: u64) {
    LISTS.with(|l| {
        for l in l.borrow_mut().values_mut() {
            if l.last.is_none_or(|t| t.elapsed().as_millis() > STALE_MS) {
                continue;
            }
            let Some(i) = l.order.iter().position(|o| o.0 == id) else {
                continue;
            };
            // the row above it holds the place; ghosts that hung on this row move up to the one above it
            let after = if i > 0 { Some(l.order[i - 1].0) } else { None };
            for x in l.ghosts.iter_mut().filter(|x| x.after == Some(id)) {
                x.after = after;
            }
            let h = l.order[i].1;
            let pic = l.pics.remove(&id);
            l.ghosts.push(Ghost {
                after,
                h,
                at: Instant::now(),
                pic,
            });
            // the next frame draws without it
            l.order.remove(i);
        }
    });
}

/// the list is drawn: remember its order, drop the finished ghosts; `anim` is set while anything is still moving
pub fn end(slot: u32, m: &Motion, g: neri_px::motion::Group, anim: &mut bool) {
    LISTS.with(|l| {
        let mut l = l.borrow_mut();
        let Some(l) = l.get_mut(&slot) else { return };
        l.order = std::mem::take(&mut l.now);
        l.last = Some(Instant::now());
        l.fresh = false;
        let dur = m.fast(g);
        l.ghosts.retain(|x| since(x.at) < dur);
        let staggering = l
            .opened
            .is_some_and(|o| since(o) < dur + m.stagger(neri_px::motion::STAGGER_ROWS, g));
        let moving = staggering || !l.ghosts.is_empty() || l.born.values().any(|b| since(*b) < dur);
        if moving {
            *anim = true;
        }
        // rows that left the screen without an event (a filter, a closed group) are forgotten after a while
        if l.born.len() > l.order.len() + 64 {
            let keep: Vec<u64> = l.order.iter().map(|o| o.0).collect();
            l.born.retain(|k, _| keep.contains(k));
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_rows_of_an_opened_list_stagger_and_a_filter_leaves_the_old_rows_still() {
        reset();
        let m = Motion::default();
        let g = Group::Popup;
        force(Some(30.0), 1);
        begin(11);
        let first: Vec<f32> = (0..4)
            .map(|i| fade_row(11, i as u64 + 1, i, &m, g))
            .collect();
        let mut a = false;
        end(11, &m, g, &mut a);
        assert!(a, "the stagger asks for frames");
        assert!(
            first[0] > first[1] && first[1] > first[3] && first[3] == 0.0,
            "the first row is ahead: {first:?}"
        );
        // typing: rows 2 and 3 stay (still), row 9 is new and fades up
        force(Some(1000.0), 1);
        begin(11);
        let v: Vec<f32> = [2u64, 3, 9]
            .iter()
            .enumerate()
            .map(|(i, id)| fade_row(11, *id, i, &m, g))
            .collect();
        end(11, &m, g, &mut a);
        assert_eq!(v[0], 1.0, "{v:?}");
        force(None, 1);
        reset();
    }

    use super::*;
    use neri_px::motion::Group;

    fn mo() -> Motion {
        Motion::default()
    }

    #[test]
    fn the_first_picture_of_anything_is_the_finished_one() {
        reset();
        let (el, dir) = switched(7, 3);
        assert!(el > 1000.0 && dir == 0);
        // a change is a new motion in the direction it went
        let (el, dir) = switched(7, 2);
        assert!(el < 50.0 && dir == -1);
        let (_, dir) = switched(7, 5);
        assert_eq!(dir, 1);
        // the same value again keeps the clock running, not restarting
        let (_, dir) = switched(7, 5);
        assert_eq!(dir, 1);
    }

    #[test]
    fn a_month_page_runs_for_the_fast_token_and_then_settles() {
        reset();
        let mut anim = false;
        assert!(
            page_dir(&mo(), 1, 0, Group::Tab, &mut anim).is_none() && !anim,
            "first sighting is settled"
        );
        let f = page_dir(&mo(), 1, 1, Group::Tab, &mut anim).expect("a change moves");
        assert!(anim && f.dx > 0.0 && f.alpha < 1.0, "{f:?}");
        force(Some(1000.0), 1);
        assert!(page_dir(&mo(), 1, 1, Group::Tab, &mut anim).is_none());
        force(Some(0.0), -1);
        let f = page_dir(&mo(), 1, 1, Group::Tab, &mut anim).unwrap();
        assert!(f.dx < 0.0, "going back comes from the left");
        force(None, 1);
        let mut a = false;
        assert!(page_dir(&Motion::off(), 2, 0, Group::Tab, &mut a).is_none());
        assert!(
            page_dir(&Motion::off(), 2, 1, Group::Tab, &mut a).is_none() && !a,
            "motion off: nothing moves"
        );
        reset();
    }

    fn draw(slot: u32, ids: &[u64], m: &Motion) -> (Vec<RowFrame>, i32) {
        begin(slot);
        let mut out = vec![];
        let mut spare = spacer(slot, None, m, Group::Popup);
        for &id in ids {
            out.push(row(slot, id, 50, m, Group::Popup));
            spare += spacer(slot, Some(id), m, Group::Popup);
        }
        let mut a = false;
        end(slot, m, Group::Popup, &mut a);
        (out, spare)
    }

    #[test]
    fn a_list_that_opens_has_nothing_new_and_a_row_that_arrives_grows_in() {
        reset();
        let m = mo();
        let (a, _) = draw(9, &[1, 2, 3], &m);
        assert!(a.iter().all(|f| f.grow == 1.0 && f.alpha == 1.0));
        let (b, _) = draw(9, &[4, 1, 2, 3], &m);
        assert!(
            b[0].grow < 0.2 && b[0].alpha < 0.2,
            "the new row starts closed: {:?}",
            b[0]
        );
        assert!(b[1..].iter().all(|f| f.grow == 1.0));
        force(Some(1000.0), 1);
        let (c, _) = draw(9, &[4, 1, 2, 3], &m);
        assert_eq!(c[0].grow, 1.0);
        force(None, 1);
        reset();
    }

    #[test]
    fn a_row_that_leaves_keeps_its_place_and_closes_it_over_the_fast_token() {
        reset();
        let m = mo();
        draw(5, &[1, 2, 3], &m);
        vanish(2);
        // the next frame: the list is without 2 but the place is held under 1
        let (_, held) = draw(5, &[1, 3], &m);
        assert!(held >= 45, "the place is still there: {held}");
        force(Some(m.fast(Group::Popup) + 1.0), 1);
        let (_, held) = draw(5, &[1, 3], &m);
        assert_eq!(held, 0, "and closed when the time is up");
        force(None, 1);
        // the first row going leaves a place before the first
        reset();
        draw(5, &[1, 2], &m);
        vanish(1);
        begin(5);
        assert!(spacer(5, None, &m, Group::Popup) >= 45);
        reset();
    }

    #[test]
    fn with_motion_off_a_list_changes_at_once() {
        reset();
        let m = Motion::off();
        draw(6, &[1, 2], &m);
        vanish(1);
        let (rows, held) = draw(6, &[2, 3], &m);
        assert_eq!(held, 0);
        assert!(rows.iter().all(|f| f.grow == 1.0));
        reset();
    }

    #[test]
    fn a_stale_list_forgets_what_it_knew() {
        reset();
        let m = mo();
        draw(8, &[1], &m);
        LISTS.with(|l| {
            l.borrow_mut().get_mut(&8).unwrap().last =
                Some(Instant::now() - std::time::Duration::from_secs(10))
        });
        let (rows, _) = draw(8, &[1, 2], &m);
        assert!(
            rows.iter().all(|f| f.grow == 1.0),
            "a reopened list shows every row at once"
        );
        reset();
    }
}
