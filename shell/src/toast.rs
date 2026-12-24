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

fn action_labels(n: &Note) -> Vec<&String> {
    n.actions.iter().filter(|a| a.0 != "default").map(|a| &a.1).collect()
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
    (h + PADY).max(ok::HOLDER + 2 * PADY)
}

/// the surface for the visible cards: a card and its shadow room on every side
pub fn size(st: &State, f: &mut Fonts) -> (i32, i32) {
    sync(st);
    let island = crate::island::on(st);
    let mut h = 0;
    for id in &st.notifs.popups {
        if let Some(n) = st.notifs.get(*id) {
            if island && !crate::notif::card_visible(st, n) {
                continue;
            }
            h += card_h(f, n) + STACK_GAP;
        }
    }
    if island {
        (card_w() + 16, (h - STACK_GAP).max(1) + 8)
    } else {
        (card_w() + 2 * MARGIN, (h - STACK_GAP).max(1) + 2 * MARGIN)
    }
}

/// the plate choices of toasts: the notification centre's own radius, opacity, border, shadow and blur, resolved by the shared who-wins rule
pub fn own(st: &State) -> Own {
    let (alpha, o) = crate::notifcentre::plate(&st.set);
    // a radius the user gave the cards wins; otherwise the cards take the bar's corner language
    Own { radius: if o.radius >= 0 { o.radius } else { radius_for(st.set.bar_radius) }, alpha, border: o.border, shadow: o.shadow, blur: crate::notifcentre::blur_on(&st.set), room: MARGIN }
}

/// the stack of toasts
pub fn draw(ui: &mut Ui, st: &State, w: i32) {
    sync(st);
    let island = crate::island::on(st);
    let low = crate::bar::low(&st.set);
    let m = ok::motion(st, "notifs", Group::Popup);
    let pos = st.set.notif_pos.as_str();
    // the side a card comes from: its screen edge (left corners the left, centred ones none)
    let side = if pos.ends_with("left") { -1.0 } else if matches!(pos, "top" | "bottom") { 0.0 } else { 1.0 };
    let mut y = if island { 0 } else { MARGIN };
    for id in &st.notifs.popups {
        let Some(n) = st.notifs.get(*id) else { continue };
        if island && !crate::notif::card_visible(st, n) {
            continue;
        }
        let ch = card_h(ui.f, n);
        let leaving = st.notifs.leaving_since(n.id);
        let (elapsed, opening, dur) = match leaving {
            Some(at) => (at.elapsed().as_secs_f32() * 1000.0, false, st.notifs.leave_s * 1000.0),
            None => (n.born.elapsed().as_secs_f32() * 1000.0, true, m.normal(Group::Popup)),
        };
        // an island card unfolds out of the pill it hangs on (it comes down from under the bar, clipped by the bar's edge) and folds back up into it,
        // eased, through the shared motion; the others come from their screen edge
        let kind = if island { Reveal::Slide } else if side == 0.0 { Reveal::Fade } else { Reveal::Side };
        let mut fr = m.reveal(kind, elapsed, dur, opening, ch as f32);
        if island && !opening {
            let e = neri_px::motion::ease_out_cubic(neri_px::motion::progress(elapsed, dur));
            fr.dy = -(ch as f32) * 0.5 * e;
        }
        if dur > 0.0 && elapsed < dur {
            ui.anim = true;
        }
        let z0 = ui.zones.len();
        let cw = card_w();
        let x = if island {
            (w - cw) / 2
        } else if side < 0.0 {
            MARGIN
        } else if side == 0.0 {
            (w - cw) / 2
        } else {
            w - MARGIN - cw
        } + (fr.dx * side).round() as i32;
        let r = R::new(x, y + if island { fr.dy.round() as i32 } else { 0 }, cw, ch);
        ui.cv.opacity = fr.alpha;
        let tk = ok::tok(ui, st);
        if island {
            // the flat side hangs on the bar, the far side is rounded: bar and card read as one shape
            let vis = r;
            ui.cv.push_clip(vis);
            let (rt, rb) = if low { (tk.radii.lg, 0) } else { (0, tk.radii.lg) };
            let fill = tk.plate(Plate::Bar).fill;
            crate::notif::pill2(ui, r, rt, rb, fill, if n.critical { ui.t.err } else { tk.border.glass });
            // the flat side sits on the bar: no border row across it, so the card joins the bar plate without a seam
            let seam = if low { R::new(r.x + 1, r.bottom() - 1, r.w - 2, 1) } else { R::new(r.x + 1, r.y, r.w - 2, 1) };
            ui.cv.fill(seam, fill);
        } else {
            let rad = ok::plate(ui, st, r, Plate::Toast, &own(st));
            if n.critical {
                crate::widgetpanel::round_ring(ui, r, rad, 1, ui.t.err.alpha(0.85));
            }
            if !n.critical && n.life > 0.0 {
                time_line(ui, st, n, r, rad);
            }
        }
        ui.zone(r, Act::NotifClick(n.id), Cur::Pointer);
        draw_card(ui, st, n, r, true);
        if island {
            ui.cv.pop_clip();
        }
        if leaving.is_some() {
            ui.zones.truncate(z0);
        }
        y += ch + STACK_GAP;
    }
    ui.cv.opacity = 1.0;
}

/// what is left of the toast's time: a 2 px rounded line along the bottom edge, inside the corners; it stands still under the pointer
fn time_line(ui: &mut Ui, st: &State, n: &Note, r: R, rad: i32) {
    let ticking = !st.notifs.hover;
    let left = n.left - if ticking { st.notifs.last_tick().map(|l| l.elapsed().as_secs_f32()).unwrap_or(0.0) } else { 0.0 };
    let full = r.w - 2 * rad;
    // whole pixels, in steps of 2 like the old bar: one repaint per step
    let lw = ((full as f32 * (left / n.life).clamp(0.0, 1.0)) / 2.0).round() as i32 * 2;
    if lw > 0 {
        crate::widgetpanel::round_fill(ui, R::new(r.x + rad, r.bottom() - 3, lw, 2), 1, ui.t.red.alpha(0.55));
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
    ok::holder(ui, st, hold, if n.critical { t.err.alpha(0.16) } else { tk.roles.surface.alpha(0.85) });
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
    let hr = R::new(tx, y0, head_w.max(0), HEAD_H);
    let app = ui.f.elide(ok::caption(), &app, (head_w - 40).max(24));
    let aw = ui.text_in(ok::caption(), hr, &app, if n.critical { t.err } else { tk.roles.accent });
    let mut hx = tx + aw + 8;
    let timew = ui.text_in(ok::micro(), R::new(hx, y0, (tx + head_w - hx).max(0), HEAD_H), &n.time, tk.roles.text_sub);
    hx += timew + 8;
    if n.count > 1 && hx < tx + head_w {
        ui.text_in(ok::micro(), R::new(hx, y0, (tx + head_w - hx).max(0), HEAD_H), &format!("×{}", n.count), tk.roles.accent);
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
        if (iw, ih) == (img.w, img.h) {
            ui.cv.image(img, ir.x, ir.y, 1.0);
        } else {
            ui.cv.image_scaled(img, ir, 1.0);
        }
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
    let acts: Vec<&(String, String)> = n.actions.iter().filter(|a| a.0 != "default").collect();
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
                ok::text_button(ui, st, R::new(ax, y, bw, ok::ACTION_H), label, Act::NotifAction(n.id, k.clone()), tk.roles.accent);
                ax += bw + ok::ACTION_GAP;
            }
            y += ok::ACTION_H + ok::ACTION_GAP;
        }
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
    fn stacked_cards_keep_the_token_gap() {
        assert!(neri_px::tokens::SPACE.contains(&STACK_GAP) && neri_px::tokens::SPACE.contains(&PADX) && neri_px::tokens::SPACE.contains(&PADY) && neri_px::tokens::SPACE.contains(&GAP));
    }
}
