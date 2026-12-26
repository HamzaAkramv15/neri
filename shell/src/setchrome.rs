// The chrome of the Settings window in the flat looks (Orbit, neutral): a card sidebar of 15 sections with icon tiles, the big page header
// (title, subtitle, controls beside it) and the strip of pages inside a section. The 35 pages of `settings::GROUPS` stay as they are; a
// section only decides which pages sit together (the pages of a section show as pills under the header). Reference: SPEC.md C8.

use crate::app::State;
use crate::gfx::{BoxStyle, R};
use crate::settings::{find, tab_matches, Tab};
use crate::ui::{Act, Cur, Ui};
use neri_px::font::{bold, PX, PXB};

pub struct Section {
    pub name: &'static str,
    pub icon: &'static str,
    pub tabs: &'static [&'static str],
}

const fn sec(name: &'static str, icon: &'static str, tabs: &'static [&'static str]) -> Section {
    Section { name, icon, tabs }
}

/// every page of `settings::GROUPS` is in exactly one section (a unit test keeps it so)
pub const SECTIONS: &[Section] = &[
    sec("сводка", "home", &["diag", "changed", "history", "privacy"]),
    sec("система", "activity", &["system", "power", "updates", "startup", "agents"]),
    sec("внешний вид", "palette", &["color", "fonts", "look", "windows", "login"]),
    sec("панель", "panel", &["bar", "dock", "launcher", "clipboard"]),
    sec("медиаплеер", "music", &["sound", "shots", "games"]),
    sec("сеть", "net", &["network", "bt", "phone"]),
    sec("уведомления", "bell", &["notif"]),
    sec("клавиатура", "keys", &["keys", "access"]),
    sec("указатель", "cursor", &["mouse"]),
    sec("экраны", "screen", &["screens", "comfort"]),
    sec("обои", "image", &["wall"]),
    sec("виджеты", "grid", &["widgets"]),
    sec("анимации", "slides", &["anim"]),
    sec("язык и время", "translate", &["region"]),
    sec("о шелле", "about", &["about"]),
];

pub const FRAME_PAD: i32 = 12;
pub const SIDE_W: i32 = 208;
pub const BODY_X: i32 = FRAME_PAD + SIDE_W + 20;
const ITEM_H: i32 = 32;
const ITEM_STRIDE: i32 = 34;
pub const TILE: i32 = 24;
const PILL_H: i32 = 28;
/// where the page content starts (below the header) and where the strip sits
const HEAD_BOTTOM: i32 = 76;
const STRIP_Y: i32 = 78;

/// the Settings window draws its pages the Orbit way (the same test `settings.rs` makes)
pub fn flat_page() -> bool {
    crate::settings::flat()
}

pub fn section_of(tab: &str) -> usize {
    SECTIONS.iter().position(|s| s.tabs.contains(&tab)).unwrap_or(0)
}

/// the pages of the open section that are shown (module present); empty while searching
pub fn strip_tabs(st: &State) -> Vec<&'static Tab> {
    if !st.search_field.text.trim().is_empty() {
        return vec![];
    }
    let v: Vec<&Tab> = SECTIONS[section_of(st.stab)].tabs.iter().filter_map(|id| find(id)).filter(|t| st.mods_here.shows(t.id)).collect();
    if v.len() > 1 { v } else { vec![] }
}

/// the visible part of the page content
pub fn body_of(st: &State, w: i32, h: i32) -> R {
    let top = if strip_tabs(st).is_empty() { HEAD_BOTTOM + 8 } else { STRIP_Y + PILL_H + 12 };
    let fr = R::new(0, 0, w - 6, h - 6);
    R::new(BODY_X, top, fr.right() - BODY_X - 30, fr.h - top - 14)
}

fn listed(st: &State, tb: &Tab, q: &str) -> bool {
    st.mods_here.shows(tb.id) && tab_matches(tb, q)
}

/// first listed page of a section: the open one if it is inside, else the first
fn target(st: &State, i: usize, q: &str) -> Option<&'static str> {
    let ids = SECTIONS[i].tabs;
    if ids.contains(&st.stab) && find(st.stab).is_some_and(|t| listed(st, t, q)) {
        return Some(find(st.stab)?.id);
    }
    ids.iter().filter_map(|id| find(id)).find(|t| listed(st, t, q)).map(|t| t.id)
}

/// the first letter in capitals (the page names are lower case in the source: the flat looks title-case them)
pub fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// icon centred in a square of side `side` (the one helper for every icon tile)
pub fn icon_tile(ui: &mut Ui, r: R, icon: &str, fill: crate::gfx::C, ink: crate::gfx::C) {
    // the icon-frames setting of the settings window: off is the bare glyph
    if neri_px::frames::app_icons("settings") {
        skin(ui, r, 1, 1, fill, crate::theme::CLEAR, 0);
    }
    let cell = if r.w >= 32 { 3 } else { 2 };
    ui.cv.icon_in(icon, r, cell, ink);
}

/// the y of the selection pill: moves from where it was to `to` over the shared tab duration; asks for frames while it moves
fn glide(ui: &mut Ui, st: &State, to: i32) -> i32 {
    let m = neri_px::motion::Motion::new(st.set.anim(), st.set.anim_speed, false);
    let dur = m.fast(neri_px::motion::Group::Tab);
    let now = std::time::Instant::now();
    let (from, goal, at) = st.side_fx.get();
    let Some(at) = at.filter(|_| dur > 0.0) else {
        st.side_fx.set((to, to, Some(now)));
        return to;
    };
    let el = at.elapsed().as_secs_f32() * 1000.0;
    let cur = if el < dur { from + ((goal - from) as f32 * m.ease(neri_px::motion::progress(el, dur))).round() as i32 } else { goal };
    if goal != to {
        st.side_fx.set((cur, to, Some(now)));
    }
    if goal != to || el < dur {
        ui.anim = true;
    }
    cur
}

/// sidebar card, logo row, search field, the sections, the version line
pub fn side(ui: &mut Ui, st: &State, h: i32, foot: &str) {
    let t = ui.t;
    neri_px::motion::set_enabled(neri_px::motion::Motion::new(st.set.anim(), st.set.anim_speed, false).fast(neri_px::motion::Group::Hover) > 0.0);
    let card = R::new(FRAME_PAD, FRAME_PAD, SIDE_W, h - 6 - 2 * FRAME_PAD);
    skin(ui, card, 0, 1, t.surface.alpha(0.6 * t.glass.max(0.5)), t.border.alpha(0.55), 0);
    // logo row
    ui.cv.icon_in("gear", R::new(card.x + 14, card.y + 12, 24, 24), 3, t.red);
    ui.cv.text_in(ui.f, bold(18), R::new(card.x + 46, card.y + 12, card.w - 56, 24), &cap((ui.tr)("настройки")), t.text_hi);
    // search over the sections
    let query = st.search_field.text.clone();
    let focused = st.field_focus == Some("set_search");
    ui.field(R::new(card.x + 10, card.y + 46, card.w - 20, 28), &st.search_field, "поиск", focused, false, Act::SField("set_search"));
    if !query.trim().is_empty() {
        ui.ghost(R::new(card.right() - 34, card.y + 48, 24, 24), "close", Act::SCycle("search_clear"));
    }
    ui.zone(card, Act::SSideScroll, Cur::Default);
    let open = section_of(st.stab);
    let top = card.y + 86;
    // the selection pill glides to the open section (shared motion: Tab group, fast token, the shared easing)
    let slot = SECTIONS.iter().take(open).filter(|s| s.tabs.iter().filter_map(|id| find(id)).any(|tb| listed(st, tb, &query))).count() as i32;
    let y_open = top + slot * ITEM_STRIDE;
    let gy = glide(ui, st, y_open);
    if SECTIONS[open].tabs.iter().filter_map(|id| find(id)).any(|tb| listed(st, tb, &query)) {
        let r = R::new(card.x + 8, gy, card.w - 16, ITEM_H);
        skin(ui, r, 1, 1, t.red.alpha(0.16), crate::theme::CLEAR, 0);
        skin(ui, R::new(r.x, r.y + 7, 3, r.h - 14), 32, 1, t.red, crate::theme::CLEAR, 0);
    }
    let mut y = top;
    for (i, s) in SECTIONS.iter().enumerate() {
        let Some(go) = target(st, i, &query) else { continue };
        let r = R::new(card.x + 8, y, card.w - 16, ITEM_H);
        let on = i == open;
        let hov = ui.hover(r);
        if !on && hov {
            skin(ui, r, 1, 1, t.surface_hi.alpha(0.5), crate::theme::CLEAR, 0);
        }
        let tile = R::new(r.x + 8, r.y + (r.h - TILE) / 2, TILE, TILE);
        icon_tile(ui, tile, s.icon, if on { t.red.alpha(0.18) } else { t.surface_hi.alpha(if hov { 0.7 } else { 0.4 }) }, if on { t.red } else { t.text_dim });
        let name = cap((ui.tr)(s.name));
        let name = ui.f.elide(if on { PXB } else { PX }, &name, r.w - 48);
        ui.cv.text_in(ui.f, if on { PXB } else { PX }, R::new(r.x + 40, r.y, r.w - 44, r.h), &name, if on { t.text_hi } else { t.text });
        ui.note(neri_px::a11y::Role::Button, s.name, "", r, false, on, true, 0.0);
        ui.zone(r, Act::STab(go), Cur::Pointer);
        y += ITEM_STRIDE;
    }
    ui.text_in(PX, R::new(card.x + 14, card.bottom() - 28, card.w - 28, 22), foot, t.text_faint);
}

/// big bold title, one-line subtitle; the controls are drawn by the caller on the right of the same rows
pub fn head(ui: &mut Ui, title: &str, sub: &str, w: i32) -> i32 {
    let t = ui.t;
    let tw = ui.cv.text_in(ui.f, bold(26), R::new(BODY_X, 14, w - BODY_X - 330, 34), &cap((ui.tr)(title)), t.text_hi);
    if !sub.is_empty() {
        let s = cap((ui.tr)(sub));
        let s = ui.f.elide(PX, &s, w - BODY_X - 60);
        ui.cv.text_in(ui.f, PX, R::new(BODY_X, 50, w - BODY_X - 60, 20), &s, t.text_faint);
    }
    BODY_X + tw
}

/// a box of the Settings window: in the flat pages (Orbit design) one round plate of the shared shape (`notch` says what it is: 32 a pill or a dot, 1 a small
/// tile, anything else a card; a fill with no border and a clear `line` is drawn as a plain fill), in the other looks the pixel box with that
/// notch. `shadow` is the pixel look's shadow size; Orbit gets the soft one
pub fn skin(ui: &mut Ui, r: R, notch: i32, stroke: i32, fill: crate::gfx::C, line: crate::gfx::C, shadow: i32) {
    if !flat_page() {
        ui.cv.pxbox(r, &BoxStyle { notch, stroke, ..BoxStyle::new(fill, line) }.shadow(shadow));
        return;
    }
    let rd = neri_px::orbit::tok_of(&ui.t, if ui.cv.style.radius > 0 { ui.cv.style.radius as i32 } else { neri_px::tokens::ORBIT_RADIUS }).radii;
    let rad = match notch {
        32 => r.h.min(r.w) / 2,
        1 => rd.sm,
        _ => rd.lg,
    };
    if shadow > 0 {
        neri_px::shape::soft_shadow(&mut ui.cv, r, rad, if ui.t.light { ui.t.text } else { ui.t.bg }, 0.22, 6, 2);
    }
    let mut coat = neri_px::shape::Coat::fill(fill);
    if line.a() > 0 && stroke > 0 {
        coat = coat.with_border(line, stroke);
    }
    ui.cv.plate(r, rad, &coat);
}

/// one pill (page strips, widget pages): tinted with accent text when open, a faint plate otherwise; the label is centred in it
pub fn pill(ui: &mut Ui, r: R, label: &str, on: bool) {
    let t = ui.t;
    let hov = ui.hover(r);
    let (fill, line) = if on { (t.red.alpha(0.18), t.red.alpha(0.55)) } else { (t.surface.alpha(if hov { 0.8 } else { 0.5 }), t.border.alpha(if hov { 0.9 } else { 0.5 })) };
    skin(ui, r, 32, 1, fill, line, 0);
    let label = ui.f.elide(if on { PXB } else { PX }, label, r.w - 12);
    // Orbit: the accent as text is lifted to read on the glass over any wallpaper (the tint behind it stays the accent)
    let ink = if neri_px::orbit::on() { neri_px::orbit::tok_of(&t, 0).accent_ink } else { t.red };
    ui.cv.text_center(ui.f, if on { PXB } else { PX }, r, &label, if on { ink } else { t.text_dim });
}

/// the pages of the open section as pills; the open one is a tinted pill with accent text
pub fn strip(ui: &mut Ui, st: &State, w: i32) {
    let tabs = strip_tabs(st);
    if tabs.is_empty() {
        return;
    }
    let room = w - 6 - BODY_X - 30;
    let mut want: Vec<i32> = tabs.iter().map(|tb| ui.w(PX, tb.name) + 28).collect();
    let total: i32 = want.iter().sum::<i32>() + 6 * (want.len() as i32 - 1);
    if total > room {
        let k = (room - 6 * (want.len() as i32 - 1)) as f32 / (total - 6 * (want.len() as i32 - 1)) as f32;
        want.iter_mut().for_each(|x| *x = (*x as f32 * k) as i32);
    }
    let mut x = BODY_X;
    for (tb, pw) in tabs.iter().zip(want) {
        let r = R::new(x, STRIP_Y, pw, PILL_H);
        let on = tb.id == st.stab;
        pill(ui, r, &cap((ui.tr)(tb.name)), on);
        ui.note(neri_px::a11y::Role::Button, tb.name, "", r, false, on, true, 0.0);
        ui.zone(r, Act::STab(tb.id), Cur::Pointer);
        x += pw + 6;
    }
}


/// space between two section cards, taken from the title position of the lower one
const CARD_GAP: i32 = 12;

/// Section cards of the pages. A page calls `settings::title` for each section; the card behind a section needs the section's height,
/// which is only known after the page is drawn, so the extents of the last draw of the same page are kept (relative to the page origin)
/// and the first draw of a page is made once invisibly to learn them.
#[derive(Default)]
struct Sect {
    tab: &'static str,
    origin: i32,
    /// the page's left edge and width: the cards span the page, whatever width a title was given
    span: (i32, i32),
    prev: Vec<i32>,
    prev_end: i32,
    cur: Vec<i32>,
    cur_end: i32,
    measured: bool,
}

thread_local! {
    static SECT: std::cell::RefCell<Sect> = std::cell::RefCell::new(Sect::default());
}

/// a page starts drawing at `origin` (its top, scrolled); true when the extents of the sections are not known yet
pub fn sect_begin(tab: &'static str, origin: i32, span: (i32, i32)) -> bool {
    SECT.with(|s| {
        let mut s = s.borrow_mut();
        if s.tab != tab {
            *s = Sect { tab, ..Default::default() };
        } else if !s.cur.is_empty() {
            s.prev = std::mem::take(&mut s.cur);
            s.prev_end = s.cur_end;
        }
        s.origin = origin;
        s.span = span;
        !s.measured && s.prev.is_empty()
    })
}

/// forget every measured extent (a picture of one page must not use the cards of the page drawn before it in the same run)
pub fn sect_forget() {
    SECT.with(|s| *s.borrow_mut() = Sect::default());
}

/// the page is drawn: its bottom edge (`reach`); true when the sections moved since the last draw (draw once more)
pub fn sect_end(reach: i32) -> bool {
    SECT.with(|s| {
        let mut s = s.borrow_mut();
        s.cur_end = reach.saturating_sub(s.origin);
        s.measured = true;
        s.cur != s.prev || (!s.cur.is_empty() && s.cur_end != s.prev_end)
    })
}

thread_local! {
    /// the page that has just opened: ms since it opened, the length of one section's fade, the wait between two sections (all 0: settled)
    static SECT_OPACITY: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
    static STAGGER: std::cell::Cell<(f32, f32, f32)> = const { std::cell::Cell::new((1.0e9, 0.0, 0.0)) };
}

/// the page being drawn opened `el` ms ago (the shared page motion): its sections come in one after another, `per` ms apart
pub fn stagger_set(el: f32, dur: f32, per: f32) {
    STAGGER.with(|s| s.set((el, dur, per)));
}

/// a section starts at `y`: draw its card (from the extents of the last draw) and the caption; returns the y of the first row
pub fn section(ui: &mut Ui, x: i32, y: i32, w: i32, caption: &str) -> i32 {
    let t = ui.t;
    let mut first = false;
    // the sections of a page that has just opened fade up one after another (the first six; the rest come with the sixth)
    let n = SECT.with(|s| s.borrow().cur.len());
    let (el, dur, per) = STAGGER.with(|s| s.get());
    if dur > 0.0 && el < dur + per * neri_px::motion::STAGGER_ROWS as f32 {
        let p = ((el - per * n.min(neri_px::motion::STAGGER_ROWS) as f32) / dur).clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - p).powi(3);
        let base = SECT_OPACITY.with(|o| {
            if n == 0 {
                o.set(ui.cv.opacity);
            }
            o.get()
        });
        ui.cv.opacity = base * (neri_px::motion::PAGE_ALPHA_FROM + (1.0 - neri_px::motion::PAGE_ALPHA_FROM) * e);
    }
    let plate = SECT.with(|s| {
        let mut s = s.borrow_mut();
        let i = s.cur.len();
        first = i == 0;
        let rel = y - s.origin;
        s.cur.push(rel);
        let top = *s.prev.get(i)? + if i == 0 { 0 } else { CARD_GAP };
        let end = s.prev.get(i + 1).map_or(s.prev_end + 12, |n| n + 2);
        Some(R::new(s.span.0 - 12, s.origin + top, s.span.1 + 24, (end - top).max(40)))
    });
    if let Some(r) = plate {
        skin(ui, r, 2, 1, t.surface.alpha(0.72), t.border.alpha(0.45), 1);
        // a hairline of light along the top edge: the glass catches it
        ui.cv.fill(R::new(r.x + 18, r.y + 1, r.w - 36, 1), t.text_hi.alpha(0.07));
    }
    // the caption sits in the card, below the gap that separates it from the card above
    let top = y + if first { 0 } else { CARD_GAP };
    // section title: 16 px bold in the strong colour with a short accent tick (hierarchy over the 14 px rows below it)
    let cap_s = cap((ui.tr)(caption).to_lowercase().as_str());
    skin(ui, R::new(x, top + 17, 3, 14), 32, 1, t.red, crate::theme::CLEAR, 0);
    ui.cv.text_in(ui.f, PXB, R::new(x + 11, top + 14, w - 11, 22), &cap_s, t.text_hi);
    top + 50
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_in_exactly_one_section() {
        for tb in crate::settings::tabs() {
            let n = SECTIONS.iter().filter(|s| s.tabs.contains(&tb.id)).count();
            assert_eq!(n, 1, "page {} is in {} sections", tb.id, n);
        }
        for s in SECTIONS {
            for id in s.tabs {
                assert!(find(id).is_some(), "section {} lists the unknown page {}", s.name, id);
            }
        }
    }

    #[test]
    fn icons_sit_on_whole_pixels_in_their_tiles() {
        // icon_tile draws cell 3 (21 px) in tiles of 32 or more and cell 2 (14 px) in smaller ones: the leftover must be even
        for tile in [TILE, crate::setcard::TILE] {
            let cell = if tile >= 32 { 3 } else { 2 };
            assert_eq!((tile - 7 * cell) % 2, 0, "a {tile} px tile cannot centre a {} px icon on whole pixels", 7 * cell);
        }
    }

    #[test]
    fn the_sidebar_fits_the_window() {
        // card: logo 12..36, search 46..74, items from 86, version line 28 from the bottom
        let last = 86 + ITEM_STRIDE * SECTIONS.len() as i32;
        assert!(last + 28 <= crate::settings::SIZE.1 - 6 - 2 * FRAME_PAD, "sidebar needs {last}");
    }
}
