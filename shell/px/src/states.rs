// What a screen says when there is nothing to show, when it is waiting, when something failed, when something is not there on this machine,
// and when a person is about to destroy something: ONE kit, one anatomy (project rule 1: never fail silently). In the Orbit look a state is a
// soft tinted tile with a line icon (the tile of the Settings sidebar, with a faint halo ring and a satellite dot in the Full size), a title, one
// calm line, and when it makes sense a button; the other looks keep the old plain layout. Three sizes: Full (a panel or a page), Inline (a
// card row inside a list), Compact (one line inside a small popup). Colours are the roles of the tokens only: accent for neutral, error for
// failure and danger, warning for offline, success for done, text_sub for "not on this machine". The texts are the caller's (and already
// translated by `Ui::tr` when drawn through `ui.text_*`).
//
// The old four calls (`empty_state`, `empty_lines`, `loading_state`, `error_state`) keep their signatures: modules that build against an
// older tag keep working, and the shell's 14 call sites get the new look without a change.

use crate::font::{self, Face};
use crate::gfx::{C, R};
use crate::orbit;
use crate::tokens::{self, ty, Tokens};
use crate::ui::{Action, Cur, Tone, Ui};

/// how much room a state takes
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    /// a page or a whole panel: the tile with its halo, the title, up to three lines, the button
    Full,
    /// a card row inside a list or a popup: the tile on the left, text beside it, the button on the right
    Inline,
    /// one small line in a tight place: a small tile and one or two lines of text
    Compact,
}

/// the colour family of a state
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    /// nothing here yet, a hint: the accent
    Neutral,
    /// failed, danger: the error role
    Error,
    /// offline, waiting for a service: the warning role
    Warn,
    /// done: the success role
    Success,
    /// not on this machine (no battery, no bluetooth): the quiet text role
    Muted,
}

/// one state to show: build it with `empty`, `error`, `offline`, `unavailable`, `success` or `hint`, then `show` it
pub struct State<'a, A> {
    pub size: Size,
    pub mood: Mood,
    pub icon: &'a str,
    /// which kind it is for the icon-frames setting (`frames::KINDS`)
    pub kind: &'static str,
    pub title: &'a str,
    pub line: &'a str,
    /// what to do about it, in the colour of the state (a second, shorter line)
    pub fix: &'a str,
    pub action: Option<(&'a str, A)>,
    /// a small close button (first-run hints)
    pub dismiss: Option<A>,
}

impl<'a, A: Action> State<'a, A> {
    fn of(mood: Mood, icon: &'a str, title: &'a str, line: &'a str) -> Self {
        let kind = match mood {
            Mood::Neutral => "empty",
            Mood::Error => "error",
            Mood::Warn => "warn",
            Mood::Success => "success",
            Mood::Muted => "unavailable",
        };
        State { size: Size::Full, mood, icon, kind, title, line, fix: "", action: None, dismiss: None }
    }
    /// nothing here (no notifications, no results, an empty library)
    pub fn empty(icon: &'a str, title: &'a str, line: &'a str) -> Self {
        Self::of(Mood::Neutral, icon, title, line)
    }
    /// something failed: what happened (title), why when it is known (line)
    pub fn error(title: &'a str, line: &'a str) -> Self {
        Self::of(Mood::Error, "warning", title, line)
    }
    /// a warning that is not an error (a thing that is missing and what to do about it)
    pub fn warn(icon: &'a str, title: &'a str, line: &'a str) -> Self {
        Self::of(Mood::Warn, icon, title, line)
    }
    /// no network or a service that is not running
    pub fn offline(title: &'a str, line: &'a str) -> Self {
        Self::of(Mood::Warn, "wifi-off", title, line)
    }
    /// this machine has no such thing (no battery, no bluetooth adapter, no GPU data), or no permission for it
    pub fn unavailable(icon: &'a str, title: &'a str, line: &'a str) -> Self {
        Self::of(Mood::Muted, icon, title, line)
    }
    /// a brief done
    pub fn success(title: &'a str, line: &'a str) -> Self {
        Self::of(Mood::Success, "success", title, line)
    }
    /// a first-run hint: a card that says what a thing is for and can be dismissed
    pub fn hint(icon: &'a str, title: &'a str, line: &'a str) -> Self {
        State { size: Size::Inline, kind: "hint", ..Self::of(Mood::Neutral, icon, title, line) }
    }
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
    pub fn icon(mut self, icon: &'a str) -> Self {
        self.icon = icon;
        self
    }
    pub fn fix(mut self, fix: &'a str) -> Self {
        self.fix = fix;
        self
    }
    pub fn action(mut self, label: &'a str, act: A) -> Self {
        self.action = Some((label, act));
        self
    }
    pub fn dismiss(mut self, act: A) -> Self {
        self.dismiss = Some(act);
        self
    }
}

// ---------------------------------------------------------------- shared pieces

fn tone_of(m: Mood) -> Tone {
    match m {
        Mood::Error => Tone::Danger,
        Mood::Neutral | Mood::Success | Mood::Warn | Mood::Muted => Tone::Primary,
    }
}

fn colour(k: &Tokens, m: Mood) -> C {
    let r = &k.roles;
    match m {
        Mood::Neutral => r.accent,
        Mood::Error => r.error,
        Mood::Warn => r.warning,
        Mood::Success => r.success,
        Mood::Muted => r.text_sub,
    }
}

/// text in the colour of a state, lifted to 4.5:1 on both grounds of the theme
fn ink(k: &Tokens, c: C) -> C {
    tokens::ensure_contrast(c, &[k.roles.background, k.roles.surface], 4.5, k.roles.light)
}

fn title_face(size: Size) -> Face {
    match size {
        Size::Full => font::bold(ty::TITLE as u16),
        Size::Inline | Size::Compact => font::bold(ty::SMALL as u16),
    }
}

fn line_face(size: Size) -> Face {
    match size {
        Size::Full => font::px(ty::BODY as u16 - 1),
        Size::Inline | Size::Compact => font::px(ty::SMALL as u16),
    }
}

/// is the icon of this kind drawn in a tile? (the icon-frames setting: `auto` keeps the tile only where it is big)
fn framed(kind: &str, big: bool) -> bool {
    crate::frames::kind_icons(kind, big)
}

/// the tile: a tinted rounded square with the line glyph centred in it (the anatomy of `orbit::file_tile`: fill 0.15, border 0.5); without the
/// frame the bare glyph, `bare` px, in the colour of the mood
fn tile(cv: &mut crate::gfx::Canvas, k: &Tokens, icon: &str, r: R, c: C, frame: bool, bare: i32) {
    if !frame {
        orbit::glyph_on(cv, k, icon, r, bare.min(r.w), c);
        return;
    }
    let rad = (r.w / 3).clamp(k.radii.sm.min(r.w / 2), k.radii.lg);
    cv.rounded(r, rad, c.alpha(0.15));
    cv.round_outline(r, rad, c.alpha(0.5));
    orbit::glyph_on(cv, k, icon, r, orbit::glyph_size(r.w), c);
}

/// the tile of the Full size with a halo: a faint ring around it and a satellite dot on the ring (the Orbit motif)
fn tile_halo(cv: &mut crate::gfx::Canvas, k: &Tokens, icon: &str, centre: (i32, i32), side: i32, c: C) {
    let ring = side + 28;
    let rr = R::new(centre.0 - ring / 2, centre.1 - ring / 2, ring, ring);
    cv.round_outline(rr, ring / 2, c.alpha(0.16));
    let outer = ring + 22;
    let ro = R::new(centre.0 - outer / 2, centre.1 - outer / 2, outer, outer);
    cv.round_outline(ro, outer / 2, c.alpha(0.07));
    // the satellite sits on the inner ring at 45 degrees, up and to the right
    let (dx, dy) = (ring as f32 / 2.0 * std::f32::consts::FRAC_1_SQRT_2, ring as f32 / 2.0 * std::f32::consts::FRAC_1_SQRT_2);
    let d = 6;
    let (sx, sy) = (centre.0 + dx.round() as i32 - d / 2, centre.1 - dy.round() as i32 - d / 2);
    cv.rounded(R::new(sx - 2, sy - 2, d + 4, d + 4), (d + 4) / 2, c.alpha(0.15));
    cv.rounded(R::new(sx, sy, d, d), d / 2, c.alpha(0.9));
    tile(cv, k, icon, R::new(centre.0 - side / 2, centre.1 - side / 2, side, side), c, true, 0);
}

/// wrapped text, each line centred; the height it took
#[allow(clippy::too_many_arguments)]
fn centred(ui: &mut Ui<impl Action>, x: i32, y: i32, w: i32, face: Face, s: &str, c: C, lines: usize) -> i32 {
    if s.is_empty() {
        return 0;
    }
    let s = (ui.tr)(s);
    let lh = ui.f.line(face) + 3;
    let rows = ui.f.wrap(face, s, w, lines);
    for (i, l) in rows.iter().enumerate() {
        ui.cv.text_center(ui.f, face, R::new(x, y + i as i32 * lh, w, lh), l, c);
    }
    rows.len() as i32 * lh
}

fn lines_h(ui: &mut Ui<impl Action>, face: Face, s: &str, w: i32, lines: usize) -> i32 {
    if s.is_empty() {
        return 0;
    }
    let s = (ui.tr)(s);
    let lh = ui.f.line(face) + 3;
    ui.f.wrap(face, s, w, lines).len() as i32 * lh
}

fn button_w(ui: &mut Ui<impl Action>, label: &str) -> i32 {
    (ui.w(font::PX, label) + 40).max(112)
}

// ---------------------------------------------------------------- the one entry

/// draw a state in `r` (centred in it for Full and Compact, a card row for Inline)
pub fn show<A: Action>(ui: &mut Ui<A>, r: R, s: State<A>) {
    if !orbit::on() {
        return legacy(ui, r, &s);
    }
    match s.size {
        Size::Full => full(ui, r, s),
        Size::Inline => inline(ui, r, s),
        Size::Compact => compact(ui, r, s),
    }
}

fn full<A: Action>(ui: &mut Ui<A>, r: R, s: State<A>) {
    let k = orbit::tok(ui);
    let c = colour(&k, s.mood);
    let cw = (r.w - 32).clamp(120, 380);
    let x = r.x + (r.w - cw) / 2;
    let (tf, lf) = (title_face(Size::Full), line_face(Size::Full));
    let th = lines_h(ui, tf, s.title, cw, 2);
    let lh = lines_h(ui, lf, s.line, cw, 3);
    let fh = lines_h(ui, lf, s.fix, cw, 2);
    let btn_h = if s.action.is_some() { 20 + 30 } else { 0 };
    let body = 6 + th + if lh > 0 { 4 + lh } else { 0 } + if fh > 0 { 6 + fh } else { 0 } + btn_h;
    // the frame (the tile with its halo) is the icon-frames setting; without it the bare glyph stands alone, with no ring and no dot
    let frame = framed(s.kind, true);
    // the halo needs 110 px of height; a short area gets the bare tile
    let halo = frame && r.h >= 110 + body;
    let head = if halo {
        98
    } else if frame {
        56
    } else {
        44
    };
    let total = head + body;
    ui.cv.reach = ui.cv.reach.max(r.y + total.min(r.h.max(total)));
    let top = if r.h > total { r.y + (r.h - total) / 2 } else { r.y };
    let cx = r.x + r.w / 2;
    if halo {
        tile_halo(&mut ui.cv, &k, s.icon, (cx, top + head / 2), 56, c);
    } else if frame {
        tile(&mut ui.cv, &k, s.icon, R::new(cx - 28, top, 56, 56), c, true, 0);
    } else {
        tile(&mut ui.cv, &k, s.icon, R::new(cx - 22, top, 44, 44), c, false, 40);
    }
    let mut y = top + head + 6;
    y += centred(ui, x, y, cw, tf, s.title, k.roles.text, 2);
    if lh > 0 {
        y += 4;
        y += centred(ui, x, y, cw, lf, s.line, k.roles.text_sub, 3);
    }
    if fh > 0 {
        y += 6;
        y += centred(ui, x, y, cw, lf, s.fix, ink(&k, c), 2);
    }
    if let Some((label, act)) = s.action {
        let bw = button_w(ui, label);
        orbit::btn(ui, R::new(cx - bw / 2, y + 20, bw, 30), label, "", tone_of(s.mood), false, true, act);
    }
}

fn inline<A: Action>(ui: &mut Ui<A>, r: R, s: State<A>) {
    let k = orbit::tok(ui);
    let c = colour(&k, s.mood);
    let (tf, lf) = (title_face(Size::Inline), line_face(Size::Inline));
    let pad = 14;
    let frame = framed(s.kind, false);
    // without the frame the glyph is smaller and takes less room: the text moves left, the row gets lower
    let tile_s = if frame { 40 } else { 28 };
    let btn_w = s.action.as_ref().map_or(0, |(l, _)| button_w(ui, l).min(r.w * 2 / 5));
    let close = if s.dismiss.is_some() { 28 } else { 0 };
    let tx = r.x + pad + tile_s + 12;
    let beside = (r.right() - pad - close - if btn_w > 0 { btn_w + 12 } else { 0 } - tx).max(40);
    // a narrow card puts its button on a row of its own, under the text, instead of squeezing the words
    let stacked = btn_w > 0 && beside < 170;
    let tw = if stacked { (r.right() - pad - close - tx).max(40) } else { beside };
    let lh_title = ui.f.line(tf) + 3;
    let line_h = lines_h(ui, lf, s.line, tw, 2) + lines_h(ui, lf, s.fix, tw, 1);
    let extra = if stacked { 38 } else { 0 };
    let h = (pad * 2 + (lh_title + line_h).max(tile_s) + extra).min(r.h.max(60));
    let y0 = r.y + (r.h - h).max(0) / 2;
    let card = R::new(r.x, y0, r.w, h);
    // a page that grows with what it drew (Settings) must count the card, which has no text at its lower edge
    ui.cv.reach = ui.cv.reach.max(card.bottom());
    let rad = k.radii.lg.min(h / 2);
    ui.cv.rounded(card, rad, k.glass.card);
    ui.cv.round_outline(card, rad, if s.mood == Mood::Neutral || s.mood == Mood::Muted { k.border.soft } else { c.alpha(0.4) });
    let body_h = h - extra;
    tile(&mut ui.cv, &k, s.icon, R::new(r.x + pad, y0 + (body_h - tile_s) / 2, tile_s, tile_s), c, frame, 26);
    let block = lh_title + line_h;
    let mut y = y0 + (body_h - block) / 2;
    ui.cv.text_in(ui.f, tf, R::new(tx, y, tw, lh_title), (ui.tr)(s.title), k.roles.text);
    y += lh_title;
    if !s.line.is_empty() {
        let shown = (ui.tr)(s.line);
        let rows = ui.f.wrap(lf, shown, tw, 2);
        let lh = ui.f.line(lf) + 3;
        for (i, l) in rows.iter().enumerate() {
            ui.cv.text_in(ui.f, lf, R::new(tx, y + i as i32 * lh, tw, lh), l, k.roles.text_sub);
        }
        y += rows.len() as i32 * lh;
    }
    if !s.fix.is_empty() {
        let shown = (ui.tr)(s.fix);
        let lh = ui.f.line(lf) + 3;
        ui.cv.text_in(ui.f, lf, R::new(tx, y, tw, lh), shown, ink(&k, c));
    }
    let mut right = r.right() - pad;
    if let Some(d) = s.dismiss {
        let b = R::new(right - 24, y0 + (body_h - 24) / 2, 24, 24);
        orbit::icon_btn(ui, b, "close", false, true, d);
        right -= close;
    }
    if let Some((label, act)) = s.action {
        let by = if stacked { y0 + h - pad - 28 + 2 } else { y0 + (h - 28) / 2 };
        orbit::btn(ui, R::new(right - btn_w, by, btn_w, 28), label, "", tone_of(s.mood), false, true, act);
    }
}

fn compact<A: Action>(ui: &mut Ui<A>, r: R, s: State<A>) {
    let k = orbit::tok(ui);
    let c = colour(&k, s.mood);
    let (tf, lf) = (title_face(Size::Compact), line_face(Size::Compact));
    let frame = framed(s.kind, false);
    let tile_s = if frame { 30 } else { 22 };
    let lh = ui.f.line(tf) + 2;
    let title = (ui.tr)(s.title);
    let line = (ui.tr)(s.line);
    let btn_w = s.action.as_ref().map_or(0, |(l, _)| (ui.w(font::PX, l) + 28).max(80));
    let room = (r.w - 24 - tile_s - 10 - if btn_w > 0 { btn_w + 10 } else { 0 }).max(40);
    // a title that does not fit on one line takes a second one instead of being cut
    let tlines = ui.f.wrap(tf, title, room, 2);
    let tw = tlines.iter().map(|l| ui.f.width(tf, l)).max().unwrap_or(0).max(if line.is_empty() { 0 } else { ui.f.width(lf, line) }).min(room);
    let group = tile_s + 10 + tw + if btn_w > 0 { 10 + btn_w } else { 0 };
    let x0 = r.x + (r.w - group).max(0) / 2;
    let rows = tlines.len() as i32 + if line.is_empty() { 0 } else { 1 };
    let h = tile_s.max(lh * rows);
    let y0 = r.y + (r.h - h).max(0) / 2;
    tile(&mut ui.cv, &k, s.icon, R::new(x0, y0 + (h - tile_s) / 2, tile_s, tile_s), c, frame, 22);
    let tx = x0 + tile_s + 10;
    let top = y0 + (h - lh * rows) / 2;
    for (i, l) in tlines.iter().enumerate() {
        ui.cv.text_in(ui.f, tf, R::new(tx, top + i as i32 * lh, tw + 2, lh), l, k.roles.text);
    }
    if !line.is_empty() {
        let fl = ui.f.wrap(lf, line, tw.max(40), 1);
        ui.cv.text_in(ui.f, lf, R::new(tx, top + tlines.len() as i32 * lh, tw + 2, lh), fl.first().map_or(line, |x| x.as_str()), k.roles.text_sub);
    }
    if let Some((label, act)) = s.action {
        orbit::btn(ui, R::new(tx + tw + 10, y0 + (h - 26) / 2, btn_w, 26), label, "", Tone::Ghost, false, true, act);
    }
}

/// the old look (hybrid, pixel, plain): a large pixel icon, a sentence, a hint, a button
fn legacy<A: Action>(ui: &mut Ui<A>, r: R, s: &State<A>) {
    let t = ui.t;
    let icon = match (s.mood, s.icon) {
        (Mood::Error, _) => "close",
        (Mood::Success, _) => "check",
        (_, i) => i,
    };
    let c = match s.mood {
        Mood::Error => t.red,
        Mood::Success => t.ok,
        Mood::Warn => t.warn,
        Mood::Neutral | Mood::Muted => t.text_faint,
    };
    if s.size == Size::Compact {
        // one row: a small icon and the sentence (the old bare line, with the icon of its kind)
        let tw = ui.w(font::PX, s.title);
        let x0 = r.x + (r.w - (22 + tw)).max(0) / 2;
        ui.cv.icon(icon, x0, r.y + (r.h - 14) / 2, 2, c);
        ui.text_in(font::PX, R::new(x0 + 22, r.y, tw + 2, r.h), s.title, t.text_faint);
        return;
    }
    if s.size == Size::Inline {
        // a card row: the icon, the title with its line under it, the button on the right
        let bw = s.action.as_ref().map_or(0, |(l, _)| button_w(ui, l).min(r.w / 3));
        let tx = r.x + 40;
        let tw = (r.w - 40 - if bw > 0 { bw + 12 } else { 0 }).max(40);
        ui.cv.pxbox(R::new(r.x, r.y, r.w, 60), &crate::gfx::BoxStyle::new(t.surface, t.border));
        ui.cv.icon(icon, r.x + 12, r.y + 23, 2, c);
        ui.text_in(font::PX, R::new(tx, r.y + 6, tw, 24), s.title, if s.mood == Mood::Error { t.text } else { t.text_dim });
        let l = if s.line.is_empty() { s.fix } else { s.line };
        if !l.is_empty() {
            ui.text_in(font::PX, R::new(tx, r.y + 30, tw, 22), l, t.text_faint);
        }
        if let Some((label, act)) = s.action.clone() {
            ui.button(R::new(r.right() - bw - 8, r.y + 16, bw, 28), label, "", Tone::Plain, false, true, act);
        }
        return;
    }
    let y = r.y + 30;
    ui.cv.icon(icon, r.x + r.w / 2 - 14, y, 4, c);
    let mut yy = y + 44;
    ui.text_center(font::PX, R::new(r.x, yy, r.w, 24), s.title, if s.mood == Mood::Error { t.text } else { t.text_dim });
    yy += 26;
    if !s.line.is_empty() {
        yy += centred(ui, r.x + 20, yy, r.w - 40, font::PX, s.line, if s.mood == Mood::Error { t.text_dim } else { t.text_faint }, 3) + 4;
    }
    if !s.fix.is_empty() {
        ui.text_center(font::PX, R::new(r.x, yy, r.w, 24), s.fix, t.text_faint);
        yy += 28;
    }
    if let Some((label, act)) = s.action.clone() {
        let bw = button_w(ui, label);
        ui.button(R::new(r.x + (r.w - bw) / 2, yy + 6, bw, 26), label, "", if s.mood == Mood::Error { Tone::Primary } else { Tone::Plain }, false, true, act);
    }
}

// ---------------------------------------------------------------- the four old calls (same signatures)

/// the standard state: an icon, a sentence, a hint; with `action` a button under them. `r` is the area it is centred in.
pub fn empty_state<A: Action>(ui: &mut Ui<A>, r: R, icon: &str, line: &str, hint: &str, action: Option<(&str, A)>) {
    let mut s = State::empty(icon, line, hint);
    s.action = action;
    show(ui, r, s);
}

/// the quiet variant for a list that is empty or found nothing: a line and a hint (the Compact size: a small tile beside them)
pub fn empty_lines<A: Action>(ui: &mut Ui<A>, r: R, line: &str, hint: Option<&str>) {
    let icon = if line.contains("найд") || line.contains("found") { "search" } else { "sparkle" };
    empty_lines_i(ui, r, icon, line, hint)
}

/// `empty_lines` with the icon the caller chooses
pub fn empty_lines_i<A: Action>(ui: &mut Ui<A>, r: R, icon: &str, line: &str, hint: Option<&str>) {
    if !orbit::on() {
        let t = ui.t;
        ui.text_center(font::PX, R::new(r.x, r.y + 20, r.w, 20), line, t.text_faint);
        if let Some(h) = hint {
            ui.text_center(font::PX, R::new(r.x, r.y + 46, r.w, 20), h, t.text_faint);
        }
        return;
    }
    show(ui, R::new(r.x, r.y, r.w, r.h.clamp(56, 96)), State::empty(icon, line, hint.unwrap_or("")).size(Size::Compact));
}

/// something failed: what happened, why when it is known, what to do; with `action` a button. The icon and the colour say it is an error.
pub fn error_state<A: Action>(ui: &mut Ui<A>, r: R, what: &str, why: &str, fix: &str, action: Option<(&str, A)>) {
    let mut s = State::error(what, why).fix(fix);
    s.action = action;
    show(ui, r, s);
}

/// no network, a service that is not running
pub fn offline_state<A: Action>(ui: &mut Ui<A>, r: R, what: &str, why: &str, action: Option<(&str, A)>) {
    let mut s = State::offline(what, why);
    s.action = action;
    show(ui, r, s);
}

/// this machine has no such thing, or there is no permission for it
pub fn unavailable_state<A: Action>(ui: &mut Ui<A>, r: R, icon: &str, what: &str, why: &str) {
    show(ui, r, State::unavailable(icon, what, why));
}

/// a brief done
pub fn success_state<A: Action>(ui: &mut Ui<A>, r: R, what: &str, line: &str) {
    show(ui, r, State::success(what, line));
}

// ---------------------------------------------------------------- loading: a skeleton with a shimmer

/// where the shimmer band is, 0..1 across the area: a sweep every 1.4 s; still (and the same every time) in a picture or with motion off
pub fn shimmer_phase(ms: u128, frozen: bool, motion: bool) -> f32 {
    if frozen || !motion {
        return 0.42;
    }
    (ms % 1400) as f32 / 1400.0
}

fn phase_now() -> f32 {
    let frozen = std::env::var_os("NERI_FROZEN_NOW").is_some();
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    shimmer_phase(ms, frozen, crate::motion::enabled())
}

/// a bar of the skeleton with the shimmer band over it: three soft steps of the band are drawn through a clip, so the rounded ends stay round
fn bar(cv: &mut crate::gfx::Canvas, k: &Tokens, r: R, rad: i32, band_x: i32) {
    let base = k.roles.text.alpha(if k.roles.light { 0.07 } else { 0.08 });
    cv.rounded(r, rad, base);
    for (half, a) in [(46, 0.035f32), (28, 0.045), (12, 0.06)] {
        let b = R::new(band_x - half, r.y, half * 2, r.h);
        let clip = b.inter(&r);
        if clip.w > 0 && clip.h > 0 {
            cv.push_clip(clip);
            cv.rounded(r, rad, k.roles.text.alpha(a));
            cv.pop_clip();
        }
    }
}

/// placeholder rows while something loads: a tile and two bars per row, with a light band sweeping across them (the shimmer rides the
/// shared motion switch). `rows` is capped by the height of `r`.
pub fn skeleton<A: Action>(ui: &mut Ui<A>, r: R, rows: usize) {
    if !orbit::on() {
        let t = ui.t;
        for i in 0..rows.min((r.h / 36).max(1) as usize) {
            let y = r.y + i as i32 * 36;
            ui.cv.fill(R::new(r.x, y + 6, r.w * 6 / 10 - i as i32 * 8, 8), t.border);
            ui.cv.fill(R::new(r.x, y + 20, r.w * 3 / 10, 6), t.border);
        }
        return;
    }
    let k = orbit::tok(ui);
    let p = phase_now();
    let band_x = r.x - 60 + (p * (r.w + 120) as f32) as i32;
    let row_h = 48;
    let n = rows.min((r.h / row_h).max(1) as usize);
    // a tall placeholder list is a big surface: `auto` keeps the avatar blocks there and drops them in a small one
    let frame = framed("loading", r.h >= 180);
    for i in 0..n {
        let y = r.y + i as i32 * row_h;
        let rr = R::new(r.x, y + 4, r.w, row_h - 8);
        let rad = k.radii.lg.min(rr.h / 2);
        ui.cv.rounded(rr, rad, k.glass.card);
        // the avatar block is the placeholder of an icon tile: without frames the text bars start where the row starts
        let tx = if frame { 54 } else { 14 };
        if frame {
            bar(&mut ui.cv, &k, R::new(rr.x + 10, rr.y + 6, 32, 32), k.radii.md.min(16), band_x);
        }
        let w1 = (rr.w - tx - 12) * [68, 52, 76, 44][i % 4] / 100;
        let w2 = (rr.w - tx - 12) * [40, 30, 46, 34][i % 4] / 100;
        bar(&mut ui.cv, &k, R::new(rr.x + tx, rr.y + 9, w1.max(24), 9), 4, band_x);
        bar(&mut ui.cv, &k, R::new(rr.x + tx, rr.y + 25, w2.max(18), 7), 3, band_x);
    }
    if crate::motion::enabled() && std::env::var_os("NERI_FROZEN_NOW").is_none() {
        ui.anim = true;
    }
}

/// waiting for something: the sentence (never the skeleton alone) and placeholder rows that shimmer
pub fn loading_state<A: Action>(ui: &mut Ui<A>, r: R, line: &str) {
    if !orbit::on() {
        let t = ui.t;
        ui.text_center(font::PX, R::new(r.x, r.y + 40, r.w, 24), line, t.text_dim);
        // a picture (NERI_FROZEN_NOW) holds the dots still so it is the same every time
        let phase = if std::env::var_os("NERI_FROZEN_NOW").is_some() { 1 } else { (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0) / 300 % 3) as i32 };
        for i in 0..3 {
            let c = if i == phase { t.red } else { t.border };
            ui.cv.fill(R::new(r.x + r.w / 2 - 14 + i * 12, r.y + 72, 6, 6), c);
        }
        ui.anim = true;
        return;
    }
    let k = orbit::tok(ui);
    let face = line_face(Size::Inline);
    let w = (r.w - 32).clamp(120, 420);
    let x = r.x + (r.w - w) / 2;
    let mut y = r.y + 12;
    // a small pulsing dot before the sentence says it is alive; it stands still when motion is off
    ui.cv.rounded(R::new(x, y + 8, 8, 8), 4, k.roles.accent);
    let shown = (ui.tr)(line);
    ui.cv.text_in(ui.f, face, R::new(x + 18, y, w - 18, 24), shown, k.roles.text_sub);
    y += 34;
    skeleton(ui, R::new(x, y, w, (r.bottom() - y).max(48)), 3);
}

// ---------------------------------------------------------------- the confirm card (danger)

/// which button has the keyboard focus on a confirm card
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Focus {
    /// the safe button: cancel (the default, always)
    Safe,
    /// the destructive button
    Danger,
}

/// the keys a confirm card answers (the caller maps its toolkit's keys to these)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Enter,
    Esc,
    Tab,
    Left,
    Right,
}

/// what a key did
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// the card stays
    Pending,
    /// the person backed out
    Cancel,
    /// the person chose the destructive button, on purpose
    Accept,
}

/// the state of an open confirm card: only the focus. It always starts on the safe button, so a stray Enter never destroys anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Confirm {
    pub focus: Focus,
}

impl Default for Confirm {
    fn default() -> Self {
        Confirm { focus: Focus::Safe }
    }
}

impl Confirm {
    /// Esc cancels. Enter presses the focused button: on the safe one that cancels, on the destructive one that accepts. Tab and the arrows
    /// move the focus between the two. Nothing else is accepted.
    pub fn key(&mut self, k: Key) -> Verdict {
        match k {
            Key::Esc => Verdict::Cancel,
            Key::Enter => match self.focus {
                Focus::Safe => Verdict::Cancel,
                Focus::Danger => Verdict::Accept,
            },
            Key::Tab | Key::Left | Key::Right => {
                self.focus = if self.focus == Focus::Safe { Focus::Danger } else { Focus::Safe };
                Verdict::Pending
            }
        }
    }
}

/// the words of a confirm card: say what will happen in plain words
pub struct Ask<'a> {
    pub icon: &'a str,
    pub title: &'a str,
    /// the consequence, plainly ("the 12 items will be gone for good")
    pub consequence: &'a str,
    /// the destructive button ("delete")
    pub danger: &'a str,
    /// the safe button ("keep")
    pub safe: &'a str,
}

/// the size of the card for a width: (w, h)
pub fn confirm_size(ui: &mut Ui<impl Action>, a: &Ask, avail_w: i32) -> (i32, i32) {
    let w = (avail_w - 32).clamp(240, 400);
    let tw = w - 40;
    let th = lines_h(ui, title_face(Size::Full), a.title, tw, 2);
    let ch = lines_h(ui, line_face(Size::Full), a.consequence, tw, 5);
    (w, 20 + 48 + 12 + th + 6 + ch + 20 + 34 + 20)
}

/// the confirm card: a red-tinted plate with the error tile, the title, the consequence and two buttons, the safe one first and focused by
/// default; the focused button wears a ring (the accent on the safe one, red on the destructive one)
pub fn confirm_card<A: Action>(ui: &mut Ui<A>, r: R, a: &Ask, focus: Focus, accept: A, cancel: A) {
    let k = orbit::tok(ui);
    let red = k.roles.error;
    let on = orbit::on();
    if on {
        let rad = k.radii.lg + 4;
        let fill = k.glass.popup_solid;
        let fill = fill.alpha((fill.a() as f32 / 255.0).max(0.97));
        ui.cv.glass(r, rad, fill, red.alpha(0.45), k.border.highlight, 6);
        ui.cv.rounded(r, rad, red.alpha(0.07));
        ui.cv.round_outline(r, rad, red.alpha(0.45));
    } else {
        let t = ui.t;
        ui.cv.pxbox(r, &crate::gfx::BoxStyle::new(t.surface, t.red));
    }
    let tw = r.w - 40;
    let (tf, lf) = (title_face(Size::Full), line_face(Size::Full));
    let mut y = r.y + 20;
    let frame = framed("danger", true);
    if on {
        if frame {
            tile(&mut ui.cv, &k, a.icon, R::new(r.x + (r.w - 48) / 2, y, 48, 48), red, true, 0);
        } else {
            tile(&mut ui.cv, &k, a.icon, R::new(r.x + (r.w - 48) / 2, y, 48, 48), red, false, 40);
        }
    } else {
        ui.cv.icon(a.icon, r.x + r.w / 2 - 14, y + 4, 4, ui.t.red);
    }
    y += 48 + 12;
    let (tcol, ccol) = if on { (k.roles.text, k.roles.text_sub) } else { (ui.t.text, ui.t.text_dim) };
    y += centred(ui, r.x + 20, y, tw, tf, a.title, tcol, 2) + 6;
    centred(ui, r.x + 20, y, tw, lf, a.consequence, ccol, 5);
    // the buttons sit on the bottom edge, side by side, equal
    let bh = 34;
    let gap = 12;
    let bw = (tw - gap) / 2;
    let by = r.bottom() - 20 - bh;
    let safe = R::new(r.x + 20, by, bw, bh);
    let bad = R::new(r.x + 20 + bw + gap, by, bw, bh);
    orbit::btn(ui, safe, a.safe, "", Tone::Plain, false, true, cancel);
    orbit::btn(ui, bad, a.danger, "", Tone::Danger, false, true, accept);
    // the focus ring: two outlines, one px apart, in the colour of what the button does
    let (fr, fc) = if focus == Focus::Safe { (safe, k.roles.accent) } else { (bad, red) };
    let ring = fr.inset(-3);
    let rad = if on { tokens::pill(fr.h) + 3 } else { 3 };
    if on {
        ui.cv.round_outline(ring, rad, fc.alpha(0.9));
        ui.cv.round_outline(ring.inset(-1), rad + 1, fc.alpha(0.3));
    } else {
        ui.cv.outline(ring, fc, 1);
    }
}

/// the card over a dimmed area, centred: clicks outside it cancel, the card swallows its own clicks. Draw it LAST so its zones win
pub fn confirm_overlay<A: Action>(ui: &mut Ui<A>, area: R, a: &Ask, focus: Focus, accept: A, cancel: A) {
    let k = orbit::tok(ui);
    let scrim = if orbit::on() { k.roles.background.alpha(0.62) } else { ui.t.bg.alpha(0.7) };
    ui.cv.fill(area, scrim);
    ui.zone(area, cancel.clone(), Cur::Default);
    let (w, h) = confirm_size(ui, a, area.w);
    let h = h.min(area.h - 16).max(120);
    let card = R::new(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w, h);
    ui.zone(card, A::block(), Cur::Default);
    confirm_card(ui, card, a, focus, accept, cancel);
}

// ---------------------------------------------------------------- first-run hint

/// a first-run hint card (Inline): what a thing is for, a close button, and an optional action. The caller remembers that it was dismissed.
pub fn hint_card<A: Action>(ui: &mut Ui<A>, r: R, icon: &str, title: &str, line: &str, dismiss: A, action: Option<(&str, A)>) {
    let mut s = State::hint(icon, title, line).dismiss(dismiss);
    s.action = action;
    show(ui, r, s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_confirm_card_starts_on_the_safe_button() {
        assert_eq!(Confirm::default().focus, Focus::Safe);
    }

    #[test]
    fn enter_on_the_safe_button_cancels() {
        let mut c = Confirm::default();
        assert_eq!(c.key(Key::Enter), Verdict::Cancel);
    }

    #[test]
    fn a_stray_enter_never_accepts() {
        // however many Enters come, from the start, nothing is accepted
        let mut c = Confirm::default();
        for _ in 0..5 {
            assert_ne!(c.key(Key::Enter), Verdict::Accept);
        }
    }

    #[test]
    fn esc_cancels_from_either_button() {
        let mut c = Confirm::default();
        assert_eq!(c.key(Key::Esc), Verdict::Cancel);
        c.key(Key::Tab);
        assert_eq!(c.focus, Focus::Danger);
        assert_eq!(c.key(Key::Esc), Verdict::Cancel);
    }

    #[test]
    fn enter_accepts_only_after_the_focus_moved_to_the_danger_button() {
        let mut c = Confirm::default();
        assert_eq!(c.key(Key::Tab), Verdict::Pending);
        assert_eq!(c.focus, Focus::Danger);
        assert_eq!(c.key(Key::Enter), Verdict::Accept);
    }

    #[test]
    fn the_arrows_and_tab_move_the_focus_both_ways() {
        let mut c = Confirm::default();
        assert_eq!(c.key(Key::Right), Verdict::Pending);
        assert_eq!(c.focus, Focus::Danger);
        assert_eq!(c.key(Key::Left), Verdict::Pending);
        assert_eq!(c.focus, Focus::Safe);
        c.key(Key::Tab);
        c.key(Key::Tab);
        assert_eq!(c.focus, Focus::Safe);
    }

    #[test]
    fn the_shimmer_stands_still_in_a_picture_and_with_motion_off() {
        assert_eq!(shimmer_phase(123, true, true), shimmer_phase(9999, true, true));
        assert_eq!(shimmer_phase(123, false, false), shimmer_phase(9999, false, false));
        let a = shimmer_phase(0, false, true);
        let b = shimmer_phase(700, false, true);
        assert!(a < b && (0.0..1.0).contains(&b));
        // it repeats every 1.4 s
        assert_eq!(shimmer_phase(100, false, true), shimmer_phase(1500, false, true));
    }

    #[test]
    fn every_mood_has_a_colour_that_reads_on_both_grounds() {
        for light in [false, true] {
            let t = crate::theme::Theme::new(0x89b4fa, 1.0, 1.0, 0.0, 1.0, light);
            let k = Tokens::of_theme(&t, 16);
            for m in [Mood::Neutral, Mood::Error, Mood::Warn, Mood::Success, Mood::Muted] {
                let c = ink(&k, colour(&k, m));
                for g in [k.roles.background, k.roles.surface] {
                    assert!(crate::theme::contrast(c.alpha(1.0), g.alpha(1.0)) >= 4.4, "{m:?} light={light}");
                }
            }
        }
    }
}
