// Notification cards in the Orbit look: the toast stack, the card anatomy (icon holder, app name and time, title, body, image, progress
// track, text actions) and its motion. The old looks keep notif.rs's own drawing. The plate and parts come from orbitkit.rs; the card
// follows the video's preview card (title, body clamped with an ellipsis, accent text actions) and the spec's normal size
// (352 wide, padding 12 x 10, radius 16, icon box 32, fonts 9 / 12 / 11 / 8, actions 22 high).
// i18n: none

use crate::app::State;
use crate::font::Fonts;
use crate::gfx::R;
use crate::notif::{pack_actions, Note};
use crate::orbitkit::{self as ok, Own};
use crate::ui::{Act, Cur, Ui};
use neri_px::motion::{Group, Reveal};
use neri_px::tokens::Plate;

/// the normal toast width (the spec's 352), the padding of the card and the gap between the icon box and the text
pub const W: i32 = 352;
pub const PADX: i32 = 12;
pub const PADY: i32 = 10;
pub const GAP: i32 = 10;
/// the room around a card for its shadow (the spec's toast margin)
pub const MARGIN: i32 = 12;
/// the gap between stacked cards
pub const STACK_GAP: i32 = 8;
/// the header row (app name, time) and the largest image in a card
const HEAD_H: i32 = ok::BTN;
const IMG_MAX: (i32, i32) = (84, 64);
const BODY_LINES: usize = 3;
/// how far a finished card slips towards its screen edge while it fades
const SIDE_OUT: f32 = 12.0;

/// the card whose reply field is open (0: none), set by `sync`: the height of a card and its buttons depend on it
static REPLYING: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// the height of the reply field row under the buttons, and the gap above it
const REPLY_H: i32 = 30;

static CARD_W: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(W);

/// the width of a card for a bar of this thickness: the spec's 352 at the usual 40, wider for a thicker bar, narrower for a thin one
pub fn width_for(bar_h: i32) -> i32 {
    (bar_h * 88 / 10).clamp(304, 400)
}

/// the card width now (set from the bar's geometry by `sync`)
pub fn card_w() -> i32 {
    CARD_W.load(std::sync::atomic::Ordering::Relaxed)
}

/// take the card width from the bar the cards belong to
pub fn sync(st: &State) {
    CARD_W.store(width_for(st.set.num("bar_height")), std::sync::atomic::Ordering::Relaxed);
    REPLYING.store(st.notifs.replying.unwrap_or(0), std::sync::atomic::Ordering::Relaxed);
}

/// the corner radius of a card for a bar radius (-1: the bar follows the theme): the bar's own, kept inside what a card can carry
pub fn radius_for(bar_radius: i32) -> i32 {
    if bar_radius < 0 { -1 } else { bar_radius.clamp(6, 22) }
}

fn text_w() -> i32 {
    card_w() - 2 * PADX - ok::HOLDER - GAP
}

/// size of the image inside the card: fitted into 84 x 64, never enlarged
fn img_size(n: &Note) -> (i32, i32) {
    let Some(img) = n.image.as_deref() else { return (0, 0) };
    let (w, h) = (img.w.max(1), img.h.max(1));
    let k = (IMG_MAX.0 as f32 / w as f32).min(IMG_MAX.1 as f32 / h as f32).min(1.0);
    (((w as f32 * k).round() as i32).max(1), ((h as f32 * k).round() as i32).max(1))
}

/// the card's own reply field is open: the "reply" button gives way to it
fn replying(n: &Note) -> bool {
    n.id != 0 && REPLYING.load(std::sync::atomic::Ordering::Relaxed) == n.id
}

fn action_labels(n: &Note) -> Vec<&String> {
    n.actions.iter().filter(|a| a.0 != "default" && !(a.0 == "inline-reply" && replying(n))).map(|a| &a.1).collect()
}

/// the height of a card: padding, header, title (2 lines), body (4), image, progress, action rows, padding; never below the icon box
pub fn card_h(f: &mut Fonts, n: &Note) -> i32 {
    let tw = text_w();
    let mut h = PADY + HEAD_H + f.wrap_height(ok::title(), &n.summary, tw, 2);
    if !n.body.is_empty() {
        h += 2 + f.wrap_height(ok::body(), &n.body, tw, BODY_LINES);
    }
    let (_, ih) = img_size(n);
    if ih > 0 {
        h += 6 + ih;
    }
    if n.progress.is_some() {
        h += 6 + 6;
    }
    let widths: Vec<i32> = action_labels(n).iter().map(|l| ok::action_w(f, l)).collect();
    let rows = pack_actions(&widths, tw + ok::ACTION_PAD, ok::ACTION_GAP).len() as i32;
    if rows > 0 {
        h += 4 + rows * ok::ACTION_H + (rows - 1) * ok::ACTION_GAP;
    }
    if replying(n) {
        h += 6 + REPLY_H;
    }
    (h + PADY).max(ok::HOLDER + 2 * PADY)
}

/// how many cards of a stack are drawn in full; older ones fold behind them under a "and N more" chip (one more card is not worth a chip)
pub const FULL: usize = 3;
/// the chip that folds and unfolds the rest, and how far each folded card peeks out under the last full one
pub const CHIP_H: i32 = ok::ACTION_H;
pub const PEEK: i32 = 5;

/// of `total` cards: how many are drawn in full and how many fold behind them
pub fn fold(total: usize, more: bool) -> (usize, usize) {
    if more || total <= FULL + 1 {
        (total, 0)
    } else {
        (FULL, total - FULL)
    }
}

/// the height under the last card for the chip row and the peeking plates (0: no chip)
fn chip_room(total: usize, hidden: usize) -> i32 {
    if total <= FULL + 1 {
        return 0;
    }
    STACK_GAP + hidden.min(2) as i32 * PEEK + CHIP_H
}

/// the gap between a detached card and the bar's plate
const DETACH: i32 = 6;

/// a card under a split or pills bar: the plate it would hang on is only the small groups at the ends (the pill in the middle is its own plate), so the
/// card does not claim to be part of the bar: a whole rounded card a little under it, not a flat top with fillets onto nothing
fn detached(st: &State) -> bool {
    crate::island::on(st) && st.set.bar_split
}

/// the cards of the stack that take part: in the island look the short ones are the pill's business
fn visible(st: &State) -> Vec<&Note> {
    // beside a vertical rail every note is shown: the short ones as a pill, the others as a card
    let island = crate::island::on(st);
    st.notifs.popups.iter().filter_map(|id| st.notifs.get(*id)).filter(|n| !island || crate::notif::card_visible(st, n)).collect()
}

/// a note that is a pill beside a vertical rail (short, and its card is not dropped): a capsule, not a card
fn is_pill(st: &State, n: &Note) -> bool {
    crate::island::side(st) && !crate::notif::card_visible(st, n)
}

/// the height of what is drawn for a note: a pill beside a rail, else the card
fn shown_h(st: &State, f: &mut Fonts, n: &Note) -> i32 {
    if is_pill(st, n) { crate::island::side_h(st.set.num("bar_height")) } else { card_h(f, n) }
}

/// the width of what is drawn for a note
fn shown_w(st: &State, f: &mut Fonts, n: &Note) -> i32 {
    if is_pill(st, n) { crate::island::side_pill_w(f, n, st.set.num("bar_height")) } else { card_w() }
}

/// the surface for the visible cards: a card and its shadow room on every side
pub fn size(st: &State, f: &mut Fonts) -> (i32, i32) {
    sync(st);
    let island = crate::island::on(st);
    let side = crate::island::side(st);
    let cards = visible(st);
    let (full, hidden) = fold(cards.len(), st.notifs.more);
    let mut h = -STACK_GAP;
    for n in cards.iter().take(full) {
        h += shown_h(st, f, n) + STACK_GAP;
    }
    h = h.max(0) + chip_room(cards.len(), hidden);
    if side {
        // the fillets above the first and under the last card need EAR rows of the surface; the width is the widest thing shown
        let w = cards.iter().take(full).map(|n| shown_w(st, f, n)).max().unwrap_or(card_w());
        (w + crate::island::SEAM, h.max(1) + 2 * EAR)
    } else if island {
        (card_w() + 16, h.max(1) + 8 + if detached(st) { DETACH } else { 0 })
    } else {
        (card_w() + 2 * MARGIN, h.max(1) + 2 * MARGIN)
    }
}

/// the plate choices of toasts: the notification centre's own radius, opacity, border, shadow and blur, resolved by the shared who-wins rule
pub fn own(st: &State) -> Own {
    let (alpha, o) = crate::notifcentre::plate(&st.set);
    // a radius the user gave the cards wins; otherwise the cards take the bar's corner language
    Own { radius: if o.radius >= 0 { o.radius } else { radius_for(st.set.bar_radius) }, alpha, border: o.border, shadow: o.shadow, blur: crate::notifcentre::blur_on(&st.set), room: MARGIN }
}

/// ms since `t`; the pictures (the clock is frozen there) take it in whole 10 ms steps, so a few ms of drawing time never change a frame
fn since_ms(t: std::time::Instant) -> f32 {
    let ms = t.elapsed().as_secs_f32() * 1000.0;
    static FROZEN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *FROZEN.get_or_init(|| std::env::var_os("NERI_FROZEN_NOW").is_some()) {
        (ms / 10.0).round() * 10.0
    } else {
        ms
    }
}

/// the stack of toasts. The newest card is on top; the ones behind move down when a new one comes (they follow their place), a card that
/// goes folds its slot shut so the rest close up, older cards beyond `FULL` fold behind the last full one under a chip
pub fn draw(ui: &mut Ui, st: &State, w: i32) {
    sync(st);
    let island = crate::island::on(st);
    // beside a vertical rail: the flat side of every shape is on the rail (in drawn coordinates, so a mirrored canvas keeps it there)
    let rail = crate::island::side(st);
    let flat_l = crate::island::flat_left(&st.set.bar_pos, ui.cv.mirror);
    if rail {
        crate::island::pill_hover_reset();
    }
    let low = crate::bar::low(&st.set);
    let m = ok::motion(st, "notifs", Group::Popup);
    let pos = st.set.notif_pos.as_str();
    // the side a card comes from: its screen edge (left corners the left, centred ones none)
    let side = if pos.ends_with("left") { -1.0 } else if matches!(pos, "top" | "bottom") { 0.0 } else { 1.0 };
    let cards = visible(st);
    let (full, hidden) = fold(cards.len(), st.notifs.more);
    let top = if island { if detached(st) { DETACH } else { 0 } } else if rail { EAR } else { MARGIN };
    let mut y = top as f32;
    let mut last_bottom = top;
    for n in cards.iter().take(full) {
        let pill = is_pill(st, n);
        let ch = shown_h(st, ui.f, n);
        let leaving = st.notifs.leaving_since(n.id);
        let (elapsed, opening, dur) = match leaving {
            Some(at) => (since_ms(at), false, st.notifs.leave_s * 1000.0),
            None => (since_ms(n.born), true, m.normal(Group::Popup)),
        };
        // an island card unfolds out of the pill it hangs on (it comes down from under the bar, clipped by the bar's edge) and folds back up into it,
        // eased, through the shared motion; the others come from their screen edge
        let kind = if island || rail { Reveal::Slide } else if side == 0.0 { Reveal::Fade } else { Reveal::Side };
        let cw = shown_w(st, ui.f, n);
        // beside a rail the card comes out of the rail along x: the slide's travel is its width
        let mut fr = m.reveal(kind, elapsed, dur, opening, if rail { cw as f32 } else { ch as f32 });
        let shut = if opening { 0.0 } else { neri_px::motion::ease_out_cubic(neri_px::motion::progress(elapsed, dur)) };
        if rail && !opening {
            fr.dy = -(cw as f32) * 0.5 * shut;
        } else if island && !opening {
            fr.dy = -(ch as f32) * 0.5 * shut;
        } else if !opening && side != 0.0 {
            // a card that is done slips a little towards its edge while it fades
            fr.dx = SIDE_OUT * shut;
        }
        if dur > 0.0 && elapsed < dur {
            ui.anim = true;
        }
        // the place the card belongs to, and the place it is drawn at: it glides there when a card above came or went
        let (dy, run) = neri_px::motion::follow((n.id as i32, -9000), y);
        ui.anim |= run;
        let slot = ch as f32 * (1.0 - shut);
        let z0 = ui.zones.len();
        let x = if rail {
            (if flat_l { crate::island::SEAM } else { w - crate::island::SEAM - cw }) + (if flat_l { fr.dy } else { -fr.dy }).round() as i32
        } else if island {
            (w - cw) / 2
        } else if side < 0.0 {
            MARGIN
        } else if side == 0.0 {
            (w - cw) / 2
        } else {
            w - MARGIN - cw
        } + (fr.dx * side).round() as i32;
        let r = R::new(x, dy.round() as i32 + if island && !rail { fr.dy.round() as i32 } else { 0 }, cw, ch);
        // the card ends where its slot ends: what the shut slot gave up is not painted over the cards that closed up
        let shutting = leaving.is_some() && slot < ch as f32;
        if shutting {
            ui.cv.push_clip(R::new(0, y.round() as i32 - MARGIN, w, slot.round() as i32 + MARGIN));
        }
        ui.cv.opacity = fr.alpha;
        let tk = ok::tok(ui, st);
        let hot = leaving.is_none() && ui.hover(r);
        let (lift, run) = neri_px::motion::follow((n.id as i32, -9001), if hot { 1.0 } else { 0.0 });
        ui.anim |= run;
        let pressed = hot && ui.down;
        let rad = if rail {
            // beside the rail: the flat side is on the rail, the far side is rounded, the fillets above and under it join the rail's plate
            let tk = ok::tok(ui, st);
            let fill = tk.plate(Plate::Bar).fill;
            let rad = if pill { ch / 2 } else { tk.radii.lg };
            let edge = if n.critical { ui.t.err } else { tk.border.glass };
            ui.cv.push_clip(r);
            hung_shape(ui, r, flat_l, rad, fill, edge);
            ui.cv.pop_clip();
            side_ears(ui, r, flat_l, fill);
            ui.cv.push_clip(r);
            rad
        } else if island && !detached(st) {
            // the flat side hangs on the bar, the far side is rounded: bar and card read as one shape
            ui.cv.push_clip(r);
            let (rt, rb) = if low { (tk.radii.lg, 0) } else { (0, tk.radii.lg) };
            let fill = tk.plate(Plate::Bar).fill;
            crate::notif::pill2(ui, r, rt, rb, fill, if n.critical { ui.t.err } else { tk.border.glass });
            // the flat side sits on the bar: no border row across it, so the card joins the bar plate without a seam
            let seam = if low { R::new(r.x + 1, r.bottom() - 1, r.w - 2, 1) } else { R::new(r.x + 1, r.y, r.w - 2, 1) };
            ui.cv.fill(seam, fill);
            ui.cv.pop_clip();
            ears(ui, r, low, fill);
            ui.cv.push_clip(r);
            tk.radii.lg
        } else {
            let rad = ok::plate(ui, st, r, Plate::Toast, &own(st));
            if n.critical {
                crate::widgetpanel::round_ring(ui, r, rad, 1, ui.t.err.alpha(0.85));
            }
            if !n.critical && n.life > 0.0 {
                time_line(ui, st, n, r, rad);
            }
            rad
        };
        // under the pointer the plate brightens a little (it eases in and out), a press darkens it: the card answers before it does anything
        if !island || detached(st) {
            let (up, down) = if pressed { (0.0, 0.07) } else { (0.045 * lift, 0.0) };
            // beside a rail the shape reaches past its flat side (clipped there), so the tint has no rounded corners at the rail
            let tint = if rail { if flat_l { R::new(r.x - rad - 2, r.y, r.w + rad + 2, r.h) } else { R::new(r.x, r.y, r.w + rad + 2, r.h) } } else { r };
            if up > 0.0 {
                crate::widgetpanel::round_fill(ui, tint, rad, ui.t.text_hi.alpha(up));
            }
            if down > 0.0 {
                crate::widgetpanel::round_fill(ui, tint, rad, ui.t.shade.alpha(down));
            }
        }
        ui.zone(r, Act::NotifClick(n.id), Cur::Pointer);
        if pill {
            // the content keeps clear of the flat side, where the rail is
            let inner = if flat_l { R::new(r.x + 4, r.y, r.w - 4, r.h) } else { R::new(r.x, r.y, r.w - 4, r.h) };
            crate::island::side_pill(ui, st, n, inner);
        } else {
            draw_card(ui, st, n, r, true);
        }
        if (island && !detached(st)) || rail {
            ui.cv.pop_clip();
        }
        if shutting {
            ui.cv.pop_clip();
        }
        if leaving.is_some() {
            ui.zones.truncate(z0);
        }
        last_bottom = y.round() as i32 + ch;
        y += slot + STACK_GAP as f32 * (1.0 - shut);
    }
    ui.cv.opacity = 1.0;
    if cards.len() > FULL + 1 {
        stack_chip(ui, st, w, last_bottom, hidden, cards.len(), if rail { Some(flat_l) } else { None });
    }
}

/// the width of the fillet where a hanging card meets its bar: the room the surface leaves on each side of the card
pub const EAR: i32 = 8;

/// the rows of one fillet, from the bar's edge: how far from the card's side the concave curve reaches (EAR at the bar, 0 at the end)
pub fn ear_rows(e: i32) -> Vec<i32> {
    (0..e).map(|dy| e - (((e * e) as f32 - ((e - dy) * (e - dy)) as f32 + 0.0).max(0.0).sqrt().round() as i32).min(e)).collect()
}

/// the two fillets that make the card grow out of the bar's plate instead of touching it with a straight line
fn ears(ui: &mut Ui, r: R, low: bool, fill: crate::gfx::C) {
    let rows = ear_rows(EAR);
    for (dy, w) in rows.iter().enumerate() {
        if *w <= 0 {
            continue;
        }
        let y = if low { r.bottom() - 1 - dy as i32 } else { r.y + dy as i32 };
        ui.cv.fill(R::new(r.x - w, y, *w, 1), fill);
        ui.cv.fill(R::new(r.right(), y, *w, 1), fill);
    }
}

/// a shape that hangs on a vertical rail inside `r`: rounded on the far side, flat where it meets the rail. It is drawn as a full rounded
/// rectangle that reaches past the flat side and is clipped to `r`, so the flat side has no border and the radius is the same all round
fn hung_shape(ui: &mut Ui, r: R, flat_l: bool, rad: i32, fill: crate::gfx::C, edge: crate::gfx::C) {
    let grown = if flat_l { R::new(r.x - rad - 2, r.y, r.w + rad + 2, r.h) } else { R::new(r.x, r.y, r.w + rad + 2, r.h) };
    crate::widgetpanel::round_fill(ui, grown, rad, fill);
    crate::widgetpanel::round_ring(ui, grown, rad, 1, edge);
}

/// a capsule on a vertical rail (the volume capsule): the plate of the bar, rounded on the far side, with the fillets
pub fn hang_capsule(ui: &mut Ui, st: &State, r: R, flat_l: bool) {
    let tk = ok::tok(ui, st);
    let fill = tk.plate(Plate::Bar).fill;
    ui.cv.push_clip(r);
    hung_shape(ui, r, flat_l, r.h / 2, fill, tk.border.glass);
    ui.cv.pop_clip();
    side_ears(ui, r, flat_l, fill);
}

/// the two fillets of a shape on a vertical rail: above and under it, concave, from the rail's edge outwards, in the plate's colour
fn side_ears(ui: &mut Ui, r: R, flat_l: bool, fill: crate::gfx::C) {
    // the rail's own border column under the card and its fillets is covered: the rail and the card are one body
    let seam = if flat_l { r.x - crate::island::SEAM } else { r.right() };
    ui.cv.fill(R::new(seam, r.y - EAR, crate::island::SEAM, r.h + 2 * EAR), fill);
    for (dx, h) in ear_rows(EAR).iter().enumerate() {
        if *h <= 0 {
            continue;
        }
        let x = if flat_l { r.x + dx as i32 } else { r.right() - 1 - dx as i32 };
        ui.cv.fill(R::new(x, r.y - h, 1, *h), fill);
        ui.cv.fill(R::new(x, r.bottom(), 1, *h), fill);
    }
}

/// what hangs under the last full card of a long stack: the folded cards peeking out (each narrower and fainter than the one before it)
/// and the chip that unfolds them ("and 3 more") or folds them again
fn stack_chip(ui: &mut Ui, st: &State, w: i32, bottom: i32, hidden: usize, total: usize, rail: Option<bool>) {
    let tk = ok::tok(ui, st);
    let cw = card_w();
    let x = if let Some(flat_l) = rail {
        if flat_l { crate::island::SEAM } else { w - crate::island::SEAM - cw }
    } else if st.set.notif_pos.ends_with("left") && !crate::island::on(st) {
        MARGIN
    } else if matches!(st.set.notif_pos.as_str(), "top" | "bottom") || crate::island::on(st) {
        (w - cw) / 2
    } else {
        w - MARGIN - cw
    };
    let rad = tk.radii.lg.min(CHIP_H);
    // the folded cards sit behind the last full one: only what hangs below its edge is painted
    ui.cv.push_clip(R::new(0, bottom, w, STACK_GAP + 2 * PEEK));
    for k in (1..=hidden.min(2) as i32).rev() {
        let inset = 8 * k;
        let r = R::new(x + inset, bottom - rad, cw - 2 * inset, rad + k * PEEK);
        let a = 1.0 - 0.28 * k as f32;
        crate::widgetpanel::round_fill(ui, r, rad.min(12), tk.plate(Plate::Toast).fill.alpha(a));
        crate::widgetpanel::round_ring(ui, r, rad.min(12), 1, tk.border.glass.alpha(a));
    }
    ui.cv.pop_clip();
    let y = bottom + STACK_GAP + hidden.min(2) as i32 * PEEK;
    let label = if hidden > 0 { crate::tf!("и ещё {}", "and {} more", "e mais {}", total - FULL) } else { crate::tf!("скрыть лишние", "show fewer", "mostrar menos") };
    ok::text_button(ui, st, R::new(x, y, cw, CHIP_H), &label, Act::NotifMore, tk.accent_ink);
}

/// what is left of the toast's time: a 2 px rounded line along the bottom edge, inside the corners and one clear row above the plate border (it sat on the border and read as part of it); it stands still under the pointer
fn time_line(ui: &mut Ui, st: &State, n: &Note, r: R, rad: i32) {
    let ticking = !st.notifs.hover;
    let left = n.left - if ticking { st.notifs.last_tick().map(|l| l.elapsed().as_secs_f32()).unwrap_or(0.0) } else { 0.0 };
    let full = r.w - 2 * rad;
    // whole pixels, in steps of 2 like the old bar: one repaint per step
    let lw = ((full as f32 * (left / n.life).clamp(0.0, 1.0)) / 2.0).round() as i32 * 2;
    if lw > 0 {
        crate::widgetpanel::round_fill(ui, R::new(r.x + rad, r.bottom() - 5, lw, 2), 1, ui.t.red.alpha(0.55));
    }
    if ticking {
        ui.anim = true;
    }
}

/// the glyph the icon set can draw: the pixel set has no mail or chat, it falls back to the bell instead of an empty box
fn glyph_name(name: &str) -> &str {
    if crate::gfx::vector_icons() || neri_px::gfx::icon7(name).is_some() { name } else { "bell" }
}

/// the content of a card inside its plate `r`
pub fn draw_card(ui: &mut Ui, st: &State, n: &Note, r: R, close: bool) {
    let t = ui.t;
    let tk = ok::tok(ui, st);
    let (x0, y0) = (r.x + PADX, r.y + PADY);
    // the icon box: a rounded square with a faint surface fill (a faint error tint for an urgent one), the icon centred in it
    let hold = R::new(x0, y0, ok::HOLDER, ok::HOLDER);
    // the icon-frames setting of the notifications: the kind ("critical" or "info") beats the program ("notif")
    if neri_px::frames::scoped("notif", if n.critical { "critical" } else { "info" }, true) {
        ok::holder(ui, st, hold, if n.critical { t.err.alpha(0.16) } else { tk.roles.surface.alpha(0.85) });
    }
    if n.icon.is_empty() {
        ok::glyph(ui, glyph_name(crate::notif::kind_icon(n)), hold, 16, if n.critical { t.err } else { tk.roles.icon_active() });
    } else {
        let g = ok::centre(hold, 20, 20);
        let icon = n.icon.clone();
        ui.app_icon(&icon, g.x, g.y, 20, 1.0);
    }
    let tx = x0 + ok::HOLDER + GAP;
    let tw = r.right() - PADX - tx;
    // header: app name, time, repeat count; the two ghost buttons take the right end
    let btn = ok::BTN;
    let head_w = if close { tw - 4 * (btn + 2) - 4 } else { tw };
    let app = if n.app.is_empty() { crate::i18n::tr("система").to_string() } else { n.app.clone() };
    // the app name is accent text lifted to read on glass, which makes it nearly white: a dot in the accent itself in the gap before it keeps
    // the colour of the desktop visible in the small text (it sits in the gap, so no text moves)
    const DOT: i32 = 4;
    let hr = R::new(tx, y0, head_w.max(0), HEAD_H);
    let app = ui.f.elide(ok::caption(), &app, (head_w - 40).max(24));
    crate::widgetpanel::round_fill(ui, R::new(tx - DOT - 3, y0 + (HEAD_H - DOT) / 2, DOT, DOT), DOT / 2, if n.critical { t.err } else { tk.roles.accent });
    let aw = ui.text_in(ok::caption(), hr, &app, if n.critical { t.err } else { tk.accent_ink });
    let mut hx = tx + aw + 8;
    let timew = ui.text_in(ok::micro(), R::new(hx, y0, (tx + head_w - hx).max(0), HEAD_H), &n.time, tk.roles.text_sub);
    hx += timew + 8;
    if n.count > 1 && hx < tx + head_w {
        ui.text_in(ok::micro(), R::new(hx, y0, (tx + head_w - hx).max(0), HEAD_H), &format!("×{}", n.count), tk.accent_ink);
    }
    if close {
        let by = y0 + ok::centre(R::new(0, 0, 0, HEAD_H), 0, btn).y;
        // copy the text, mark read (off the screen, kept in the history), remind later, close: equal 28 px buttons 2 px apart
        for (k, (icon, act)) in [("copy", Act::NotifCopy(n.id)), ("check", Act::NotifDismiss(n.id)), ("clock", Act::NotifSnooze(n.id)), ("close", Act::NotifDel(n.id))].into_iter().enumerate() {
            let b = R::new(r.right() - PADX - (4 - k as i32) * btn - (3 - k as i32) * 2, by, btn, btn);
            ok::icon_button(ui, st, b, icon, act, tk.roles.text_sub, t.text_hi);
        }
    }
    let mut y = y0 + HEAD_H;
    y += ui.wrap(ok::title(), R::new(tx, y, tw, 40), &n.summary, t.text_hi, 2);
    if !n.body.is_empty() {
        y += 2;
        y += ui.wrap(ok::body(), R::new(tx, y, tw, 80), &n.body, tk.roles.text_sub, BODY_LINES);
    }
    ui.note(neri_px::a11y::Role::Heading, &n.summary, &n.body, r, false, false, true, 0.0);
    if let Some(img) = &n.image {
        y += 6;
        let (iw, ih) = img_size(n);
        let ir = R::new(tx, y, iw, ih);
        // a round card keeps its picture round too (a pixel card has radius 0: the same call draws a square)
        ui.cv.image_rrect(img, ir, ui.cv.style.radius as i32 / 2, 1.0);
        y += ih;
    }
    if let Some(p) = n.progress {
        y += 6;
        let lw = ui.w(ok::small(), "100%");
        let fill = if n.critical { t.err } else { tk.roles.accent };
        ok::track(ui, R::new(tx, y, tw - lw - 8, 6), p as f32 / 100.0, fill, tk.roles.border.alpha(0.45));
        ui.text_right(ok::small(), R::new(r.right() - PADX - lw, y - 6, lw, 18), &format!("{p}%"), tk.roles.text_sub);
        y += 6;
    }
    let acts: Vec<&(String, String)> = n.actions.iter().filter(|a| a.0 != "default" && !(a.0 == "inline-reply" && replying(n))).collect();
    if !acts.is_empty() {
        y += 4;
        let widths: Vec<i32> = acts.iter().map(|(_, l)| ok::action_w(ui.f, l)).collect();
        // the first label lines up with the text column: its pill starts one padding to the left of it
        let avail = tw + ok::ACTION_PAD;
        for row in pack_actions(&widths, avail, ok::ACTION_GAP) {
            let mut ax = tx - ok::ACTION_PAD;
            for i in row {
                let (k, label) = acts[i];
                let bw = widths[i].min(avail);
                ok::text_button(ui, st, R::new(ax, y, bw, ok::ACTION_H), label, Act::NotifAction(n.id, k.clone()), tk.accent_ink);
                ax += bw + ok::ACTION_GAP;
            }
            y += ok::ACTION_H + ok::ACTION_GAP;
        }
    }
    if replying(n) {
        reply_row(ui, st, n, R::new(r.x + PADX, r.bottom() - PADY - REPLY_H, r.w - 2 * PADX, REPLY_H));
    }
}

/// the reply field inside the card: a rounded field in the glass of the cards with the focus ring once the keyboard is on it, the typed text with a
/// slim cursor, and the round send button at its end (Enter sends too, Escape closes)
fn reply_row(ui: &mut Ui, st: &State, n: &Note, row: R) {
    let tk = ok::tok(ui, st);
    let btn = row.h;
    let field = R::new(row.x, row.y, row.w - btn - 6, row.h);
    let rad = tk.radii.md.min(field.h / 2);
    let focus = st.notifs.reply_focus;
    let f = &st.reply.field;
    ui.note(neri_px::a11y::Role::TextInput, crate::i18n::tr("напиши ответ…"), &f.text, field, false, true, true, 0.0);
    crate::widgetpanel::round_fill(ui, field, rad, tk.glass.card);
    crate::widgetpanel::round_ring(ui, field, rad, 1, if focus { tk.border.focus } else { tk.border.soft });
    let tx = field.x + 12;
    ui.field_text(R::new(tx, field.y, (field.right() - 12 - tx).max(0), field.h), f, crate::i18n::tr("напиши ответ…"), focus, false, Some((tk.roles.text_sub, tk.roles.accent)));
    ui.zone(field, Act::NotifReplyField(n.id), Cur::Text);
    let b = R::new(row.right() - btn, row.y, btn, btn);
    let ready = !f.text.trim().is_empty();
    crate::widgetpanel::round_fill(ui, b, btn / 2, tk.roles.accent.alpha(if ready { 0.9 } else { 0.18 }));
    ok::glyph(ui, "send", b, 14, if ready { tk.on_accent } else { tk.roles.text_sub });
    if ready {
        ui.zone(b, Act::NotifReplySend(n.id), Cur::Pointer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_column_and_the_padding_add_up_to_the_card() {
        assert_eq!(PADX + ok::HOLDER + GAP + text_w() + PADX, W);
    }

    #[test]
    fn a_card_takes_its_width_and_corners_from_the_bar() {
        assert_eq!(width_for(40), 352, "the usual bar keeps the spec width");
        for h in 28..=56 {
            let w = width_for(h);
            assert!((304..=400).contains(&w), "{h}: {w}");
            assert!(width_for(h + 1) >= w, "a thicker bar never gets a narrower card");
        }
        assert_eq!(radius_for(-1), -1, "a bar on the theme radius leaves the card on it too");
        assert_eq!(radius_for(0), 6, "a square bar still gets a card that can carry its text");
        assert_eq!(radius_for(14), 14);
        assert_eq!(radius_for(60), 22, "a full-round bar does not make a bubble of a card");
        // the card plus its room stays inside a 1280-wide output at the widest
        assert!(width_for(56) + 2 * MARGIN < 1280);
    }

    #[test]
    fn a_long_text_stays_within_three_lines_and_ends_with_an_ellipsis() {
        let mut f = neri_px::font::Fonts::new();
        let face = crate::orbitkit::small();
        for text in ["x".repeat(400), "слово ".repeat(80) /* i18n-ok */, "word ".repeat(120), format!("{} {}", "https://example.org/".repeat(12), "end"), "😀".repeat(200)] {
            let lines = f.wrap(face, &text, 280, BODY_LINES);
            assert!(lines.len() <= BODY_LINES, "{} lines for {:.20}", lines.len(), text);
            assert!(lines.iter().all(|l| f.width(face, l) <= 280 + 2), "every line fits the card");
            assert!(lines.last().is_some_and(|l| l.ends_with('…')), "the cut shows: {:?}", lines.last());
        }
    }

    #[test]
    fn a_long_stack_folds_behind_the_newest_cards_and_one_extra_card_is_not_folded() {
        assert_eq!(fold(0, false), (0, 0));
        assert_eq!(fold(FULL + 1, false), (FULL + 1, 0), "one more card is shown, a chip for it would be a bigger thing than the card");
        assert_eq!(fold(FULL + 4, false), (FULL, 4));
        assert_eq!(fold(FULL + 4, true), (FULL + 4, 0), "the chip unfolds all");
        assert_eq!(chip_room(FULL + 1, 0), 0);
        assert_eq!(chip_room(FULL + 4, 4), STACK_GAP + 2 * PEEK + CHIP_H, "two peeking cards at most");
        assert_eq!(chip_room(FULL + 4, 0), STACK_GAP + CHIP_H, "unfolded: only the chip that folds again");
    }

    #[test]
    fn the_fillet_is_widest_at_the_bar_and_closes_in_a_curve() {
        for e in [4, 6, 8] {
            let rows = ear_rows(e);
            assert_eq!(rows.len() as i32, e);
            assert!(rows.windows(2).all(|p| p[0] >= p[1]), "{e}: never widens away from the bar: {rows:?}");
            assert_eq!(*rows.last().unwrap(), 0, "{e}: it ends on the card's side");
            assert!(rows[0] >= e - 2, "{e}: it starts wide");
        }
    }

    #[test]
    fn stacked_cards_keep_the_token_gap() {
        assert!(neri_px::tokens::SPACE.contains(&STACK_GAP) && neri_px::tokens::SPACE.contains(&PADX) && neri_px::tokens::SPACE.contains(&PADY) && neri_px::tokens::SPACE.contains(&GAP));
    }
}
