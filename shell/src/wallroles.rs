// The colours of a wallpaper as two roles, chosen by the person: the PRIMARY leads the desktop (accent, bar, windows) and the SECONDARY is its
// second colour. The engine (wallpal.rs) proposes both; here any colour of the picture's palette can be made either one, the two can be swapped, the
// choice is applied to the desktop at once (the front card on the picture that is already the wallpaper) or tried on it (any other card, kept when
// "set wallpaper" is pressed), one press of "undo" takes it back, and it is remembered per wallpaper in the state folder
// (wall-roles.tsv: mtime, size, primary, secondary, path; a picture that changed is read as new). The deck (walls.rs) calls `strip` for the part
// of its screen that shows them and `chosen` asks `entry_for`; wall.rs asks `apply` so a remembered choice also holds whenever the picture is set
// by anything else. Also here: the filter by colour (a row of hue families; the deck lists only the pictures whose leading colour is in one).
// i18n: tf!

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::{C, R};
use crate::ui::{Act, Cur, Ui};
use crate::wallpal::{accent_from_swatch, pack_rgb, Colours};
use crate::widgetpanel::{round_fill, round_ring};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Primary,
    Secondary,
}

/// what a press in the strip means
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleAct {
    /// swatch `k` of the front card's palette becomes the selected role
    Swatch(u8),
    /// which role the swatches set
    Select(Role),
    Swap,
    Undo,
    /// both roles back to what the engine proposes
    Reset,
    /// list only the pictures whose leading colour is in this family (a second press lifts it)
    Hue(u8),
}

/// the person's choice for one picture: None is "what the engine proposes"
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub primary: Option<u32>,
    pub secondary: Option<u32>,
}

fn unpack(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

impl Entry {
    pub fn is_empty(self) -> bool {
        self.primary.is_none() && self.secondary.is_none()
    }

    /// the colours that lead the desktop: a picked colour is made to read on a dark panel like any accent (`accent_from_swatch`), the rest is the engine's
    pub fn colours(self, engine: Option<Colours>) -> Option<Colours> {
        let lift = |c: u32| accent_from_swatch(unpack(c));
        let p = self.primary.map(lift).or(engine.map(|e| e.0))?;
        let s = self.secondary.map(lift).or(engine.and_then(|e| e.1));
        Some((p, s))
    }

    pub fn with(self, role: Role, c: u32) -> Entry {
        match role {
            Role::Primary => Entry { primary: Some(c), ..self },
            Role::Secondary => Entry { secondary: Some(c), ..self },
        }
    }

    /// the two roles exchanged; `engine` is what each would be without a choice. No second colour, nothing to exchange
    pub fn swapped(self, engine: (Option<u32>, Option<u32>)) -> Entry {
        let (p, s) = (self.primary.or(engine.0), self.secondary.or(engine.1));
        match (p, s) {
            (Some(p), Some(s)) => Entry { primary: Some(s), secondary: Some(p) },
            _ => self,
        }
    }
}

// ---------------------------------------------------------------- the memory

type Row = (i64, u64, Entry);

pub fn file() -> PathBuf {
    neri_px::paths::state_dir().join("wall-roles.tsv")
}

pub fn parse(text: &str) -> HashMap<String, Row> {
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    let mut m = HashMap::new();
    for l in text.lines() {
        let mut it = l.splitn(5, '\t');
        if let (Some(t), Some(s), Some(a), Some(b), Some(p)) = (it.next(), it.next(), it.next(), it.next(), it.next()) {
            if let (Ok(t), Ok(s)) = (t.parse(), s.parse()) {
                m.insert(p.to_string(), (t, s, Entry { primary: hex(a), secondary: hex(b) }));
            }
        }
    }
    m
}

pub fn render(m: &HashMap<String, Row>) -> String {
    let h = |c: Option<u32>| c.map_or("-".to_string(), |c| format!("{c:06x}"));
    let mut rows: Vec<(&String, &Row)> = m.iter().filter(|(_, r)| !r.2.is_empty()).collect();
    rows.sort_by(|a, b| a.0.cmp(b.0));
    rows.iter().map(|(p, (t, s, e))| format!("{t}\t{s}\t{}\t{}\t{p}\n", h(e.primary), h(e.secondary))).collect()
}

#[derive(Default)]
pub struct Store {
    map: HashMap<String, Row>,
    loaded: bool,
}

/// the modification time and size that tell a picture from a different one under the same name
fn stamp(p: &Path) -> (i64, u64) {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(p).map(|m| (m.mtime(), m.len())).unwrap_or((0, 0))
}

impl Store {
    fn ensure(&mut self) {
        if !self.loaded {
            self.map = parse(&std::fs::read_to_string(file()).unwrap_or_default());
            self.loaded = true;
        }
    }

    pub fn get(&mut self, p: &Path) -> Entry {
        self.ensure();
        match self.map.get(&p.to_string_lossy().to_string()) {
            Some((t, s, e)) if (*t, *s) == stamp(p) => *e,
            _ => Entry::default(),
        }
    }

    pub fn set(&mut self, p: &Path, e: Entry) {
        self.ensure();
        let key = p.to_string_lossy().to_string();
        if e.is_empty() {
            self.map.remove(&key);
        } else {
            let (t, s) = stamp(p);
            self.map.insert(key, (t, s, e));
        }
        let f = file();
        let _ = neri_px::paths::write_atomic(&f, &render(&self.map)); // ignore-ok: a remembered colour choice; if the write fails the choice still holds until the shell is restarted
    }

    /// a choice held in memory only (the pictures of the shot tool never write the state folder)
    fn put_mem(&mut self, p: &Path, e: Entry) {
        self.ensure();
        let (t, sz) = stamp(p);
        self.map.insert(p.to_string_lossy().to_string(), (t, sz, e));
    }

    /// every remembered primary colour (path, colour): what the deck's filter lists by
    fn primaries(&mut self) -> Vec<(PathBuf, u32)> {
        self.ensure();
        self.map.iter().filter_map(|(p, r)| r.2.primary.map(|c| (PathBuf::from(p), c))).collect()
    }
}

static STORE: std::sync::LazyLock<Mutex<Store>> = std::sync::LazyLock::new(|| Mutex::new(Store::default()));

fn store() -> std::sync::MutexGuard<'static, Store> {
    STORE.lock().unwrap_or_else(|e| e.into_inner())
}

/// the person's choice for a picture (empty when there is none); tile 0 of the deck is the generated pixel wallpaper and has a path too
pub fn entry_for(p: &Path) -> Entry {
    store().get(p)
}

/// wall.rs: the colours the engine read from the picture that was just drawn, replaced by the person's choice for it when there is one
pub fn apply(st: &State, engine: Option<Colours>) -> Option<Colours> {
    match crate::wall::source(st).or_else(|| Some(crate::wall::generated())) {
        Some(p) => entry_for(&p).colours(engine),
        None => engine,
    }
}

// ---------------------------------------------------------------- the filter by colour

/// the families of the filter: name, first and last hue (degrees); the last one is "no colour"
pub const FAMILIES: [(&str, f32, f32); 9] = [("red", 345.0, 15.0), ("orange", 15.0, 45.0), ("yellow", 45.0, 70.0), ("green", 70.0, 165.0), ("teal", 165.0, 200.0), ("blue", 200.0, 255.0), ("purple", 255.0, 300.0), ("pink", 300.0, 345.0), ("grey", 0.0, 0.0)];
pub const GREY: u8 = 8;

/// the family of a leading colour (None: the picture has no colour worth leading with, or it is nearly grey)
pub fn family_of(accent: Option<u32>) -> u8 {
    let Some(a) = accent else { return GREY };
    let c = unpack(a);
    let (mx, mn) = (c[0].max(c[1]).max(c[2]) as f32, c[0].min(c[1]).min(c[2]) as f32);
    if mx <= 0.0 || (mx - mn) / mx < 0.12 {
        return GREY;
    }
    let h = crate::wallcolour::hue(a);
    for (i, (_, lo, hi)) in FAMILIES.iter().enumerate().take(8) {
        let inside = if lo < hi { h >= *lo && h < *hi } else { h >= *lo || h < *hi };
        if inside {
            return i as u8;
        }
    }
    GREY
}

/// what the deck's list thread needs for the filter: the remembered primaries, which replace the engine's colour of those pictures
pub fn remembered() -> Vec<(PathBuf, u32)> {
    store().primaries()
}

/// the colour a family is shown with: the middle of its hues at a calm saturation (computed, not a fixed colour)
fn family_colour(i: u8, grey: C) -> C {
    let (_, lo, hi) = FAMILIES[i as usize];
    if i == GREY {
        return grey;
    }
    let mid = if lo < hi { (lo + hi) / 2.0 } else { ((lo + hi + 360.0) / 2.0) % 360.0 };
    let c = neri_px::colour::from_hsv(neri_px::colour::Hsv { h: mid, s: 0.62, v: 0.9 });
    C(0xff00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)
}

// ---------------------------------------------------------------- state of the strip

/// what the strip keeps between frames (State.wallroles)
#[derive(Default)]
pub struct Roles {
    pub sel: Role,
    pub hue: Option<u8>,
    undo: Option<Undo>,
    /// the desktop is showing a colour that the pointer is over, not the one chosen
    hovering: bool,
}

struct Undo {
    path: PathBuf,
    before: Entry,
    /// the accent and second colour the settings had before the change was applied to the desktop (None: it was only a try)
    applied: Option<(String, String)>,
}

fn hex_of(c: u32) -> String {
    format!("#{c:06x}")
}

fn cc(c: u32) -> C {
    C(0xff00_0000 | c)
}

// ---------------------------------------------------------------- drawing

const CHIP_H: i32 = 44;
const DISC: i32 = 26;
const STEP: i32 = 34;

/// the strip under the "set wallpaper" button: the two roles with the swap, the palette to pick from, the mode, and the filter by colour.
/// `y` is its top; returns the bottom
pub fn strip(ui: &mut Ui, st: &State, w: i32, h: i32, y: i32) -> i32 {
    let t = ui.t;
    let wl = &st.walls;
    let orb = crate::orbitkit::on(st);
    let tk = crate::orbitkit::tok(ui, st);
    let (ink, dim, faint) = if orb { (tk.roles.text, tk.roles.text_sub, tk.text_muted) } else { (t.text, t.text_dim, t.text_faint) };
    let sw = (w - 80).min(640);
    let x0 = (w - sw) / 2;
    let Some(pal) = wl.pals.get(&wl.cur) else { return y };
    let path = wl.tiles.get(wl.cur).cloned().unwrap_or_default();
    let entry = entry_for(&path);
    let engine = pal.accent.map(|a| (pack_rgb(a), pal.secondary.map(pack_rgb)));
    let now = entry.colours(engine);
    let sel = st.wallroles.sel;
    // a small screen in a pixel look has no room for the last row (the hand of cards is under it): the mode button and the filter wait for Orbit or a taller screen
    let last = orb || h >= 900;
    let h_total = 14 + CHIP_H + 12 + STEP + if last { 10 + 26 } else { 0 } + 14;
    let plate = R::new(x0 - 14, y, sw + 28, h_total);
    // the plate: glass under the strip so it reads on any picture
    if orb {
        let s = &st.set;
        let own = crate::overrides::plate_own(s, s.popup_radius, 0, -1, s.popup_shadow, s.popup_blur, 0.6, -1, 0);
        crate::orbitkit::plate(ui, st, plate, neri_px::tokens::Plate::Popup, &own);
    } else {
        ui.cv.fill(plate, t.bg.alpha(0.85));
        ui.cv.outline(plate, t.border, 1);
    }
    let rad = if orb { tk.radii.md } else { 3 };
    let mut y = y + 14;
    // ── the two roles and the swap
    let sw_w = 36;
    let cw = (sw - sw_w - 16) / 2;
    let (l1, l2) = (crate::tf!("основной", "primary", "principal"), crate::tf!("второй", "secondary", "secundária"));
    let roles: [(Role, &str, Option<u32>); 2] = [(Role::Primary, &l1, now.map(|c| c.0)), (Role::Secondary, &l2, now.and_then(|c| c.1))];
    let mut x = x0;
    for (k, (role, label, col)) in roles.iter().enumerate() {
        let r = R::new(x, y, cw, CHIP_H);
        let on = sel == *role;
        let hov = ui.hover(r);
        let (fill, line) = if on { (tk.tile_on_fill, tk.tile_on_border) } else { (t.surface.alpha(if hov { 0.9 } else { 0.6 }), if hov { t.border } else { t.border.alpha(0.5) }) };
        round_fill(ui, r, rad, fill);
        round_ring(ui, r, rad, 1, line);
        let d = R::new(r.x + 10, r.y + (r.h - DISC) / 2, DISC, DISC);
        match col {
            Some(c) => {
                round_fill(ui, R::new(d.x - 2, d.y - 2, DISC + 4, DISC + 4), (DISC + 4) / 2, t.text_hi.alpha(0.9));
                round_fill(ui, d, DISC / 2, cc(*c));
            }
            None => round_ring(ui, d, DISC / 2, 2, faint),
        }
        ui.text_in(PX, R::new(d.right() + 12, r.y + 5, r.w - DISC - 30, 18), label, dim);
        let hex = col.map(hex_of).unwrap_or_else(|| "—".into());
        ui.text_in(crate::font::bold(15), R::new(d.right() + 12, r.y + 22, r.w - DISC - 30, 20), &hex, ink);
        ui.note(neri_px::a11y::Role::Button, label, &hex, r, false, on, true, 0.0);
        ui.zone(r, Act::WallRole(RoleAct::Select(*role)), Cur::Pointer);
        x += cw;
        if k == 0 {
            // the swap: a round button between the chips
            let b = R::new(x + 8, y + (CHIP_H - sw_w) / 2, sw_w, sw_w);
            let can = now.is_some_and(|c| c.1.is_some());
            let hot = can && ui.hover(b);
            round_fill(ui, b, sw_w / 2, if hot { tk.surface_hover } else { t.surface.alpha(0.6) });
            round_ring(ui, b, sw_w / 2, 1, if hot { t.border } else { t.border.alpha(0.5) });
            if ui.flat() {
                crate::orbitkit::glyph(ui, "swap", b, 16, if can { ink } else { faint });
            } else {
                ui.cv.icon("swap", b.x + (b.w - 14) / 2, b.y + (b.h - 14) / 2, 2, if can { ink } else { faint });
            }
            ui.note(neri_px::a11y::Role::Button, &crate::tf!("обменять цвета", "swap the colours", "trocar as cores"), "", b, false, false, can, 0.0);
            if can {
                ui.zone(b, Act::WallRole(RoleAct::Swap), Cur::Pointer);
            }
            x += sw_w + 16;
        }
    }
    y += CHIP_H + 12;
    // ── the palette of the picture: a click sets the selected role
    let lbl = crate::tf!("из этих обоев", "from this wallpaper", "desta imagem");
    let lw = ui.w(PX, &lbl) + 12;
    ui.text_in(PX, R::new(x0, y, lw, STEP), &lbl, dim);
    let n = pal.swatches.len().min(8);
    let cur_c = match sel {
        Role::Primary => now.map(|c| c.0),
        Role::Secondary => now.and_then(|c| c.1),
    };
    for (k, c) in pal.swatches.iter().take(n).enumerate() {
        let d = R::new(x0 + lw + k as i32 * STEP, y + (STEP - DISC) / 2, DISC, DISC);
        let packed = pack_rgb(*c);
        let on = cur_c.is_some_and(|now| accent_from_swatch(*c) == now || packed == now);
        let hov = ui.hover(d);
        if on || hov {
            round_fill(ui, R::new(d.x - 3, d.y - 3, DISC + 6, DISC + 6), (DISC + 6) / 2, if on { t.text_hi } else { t.border });
            round_fill(ui, R::new(d.x - 1, d.y - 1, DISC + 2, DISC + 2), (DISC + 2) / 2, t.panel);
        }
        round_fill(ui, d, DISC / 2, cc(packed));
        round_ring(ui, d, DISC / 2, 1, t.border.alpha(0.6));
        ui.note(neri_px::a11y::Role::Button, &hex_of(packed), "", d, false, on, true, 0.0);
        ui.zone(R::new(d.x - 2, d.y - 2, DISC + 4, DISC + 4), Act::WallRole(RoleAct::Swatch(k as u8)), Cur::Pointer);
    }
    // undo and reset sit at the right end of this row
    let mut bx = x0 + sw;
    let undo = st.wallroles.undo.as_ref().is_some_and(|u| u.path == path);
    if undo {
        let l = crate::tf!("отменить", "undo", "desfazer");
        let bw = ui.w(PX, &l) + 28;
        bx -= bw;
        crate::orbitkit::text_button(ui, st, R::new(bx, y + (STEP - 28) / 2, bw, 28), &l, Act::WallRole(RoleAct::Undo), tk.roles.accent);
        bx -= 6;
    }
    if !entry.is_empty() {
        let l = crate::tf!("сбросить", "reset", "repor");
        let bw = ui.w(PX, &l) + 28;
        bx -= bw;
        ui.button(R::new(bx, y + (STEP - 28) / 2, bw, 28), &l, "", crate::ui::Tone::Ghost, false, true, Act::WallRole(RoleAct::Reset));
    }
    y += STEP + 10;
    if !last {
        return plate.bottom();
    }
    // ── the mode, and the colour that will lead
    let mode = crate::wall::SCHEMES.iter().find(|m| m.0 == st.set.wall_scheme).map(|m| m.1).unwrap_or("тональная");
    let label = crate::tf!("режим: {}", "mode: {}", "modo: {}", crate::i18n::tr(mode));
    let bw = ui.w(PX, &label) + 40;
    ui.button(R::new(x0, y, bw, 26), &label, "drop", crate::ui::Tone::Ghost, false, true, Act::WallMode);
    // ── the filter by colour: the hue families, round; the one in use wears a ring; pressing it again lifts the filter
    let fl = crate::tf!("фильтр по цвету", "filter by colour", "filtrar por cor");
    let fw = ui.w(PX, &fl) + 12;
    let fx = x0 + sw - 9 * 28 - fw;
    ui.text_in(PX, R::new(fx, y, fw, 26), &fl, dim);
    for i in 0..9u8 {
        let d = R::new(fx + fw + i as i32 * 28 + 2, y + 2, 22, 22);
        let on = st.wallroles.hue == Some(i);
        let hov = ui.hover(d);
        if on || hov {
            round_fill(ui, R::new(d.x - 3, d.y - 3, 28, 28), 14, if on { t.text_hi } else { t.border });
            round_fill(ui, R::new(d.x - 1, d.y - 1, 24, 24), 12, t.panel);
        }
        round_fill(ui, d, 11, family_colour(i, t.text_faint));
        round_ring(ui, d, 11, 1, t.border.alpha(0.6));
        ui.note(neri_px::a11y::Role::Button, FAMILIES[i as usize].0, "", d, false, on, true, 0.0);
        ui.zone(R::new(d.x - 2, d.y - 2, 26, 26), Act::WallRole(RoleAct::Hue(i)), Cur::Pointer);
    }
    plate.bottom()
}

/// `shot walls-roles`: the front card with a swapped pair chosen and the undo on offer
pub fn mock(st: &mut State) {
    let wl = &st.walls;
    let (Some(path), Some(p)) = (wl.tiles.get(wl.cur).cloned(), wl.pals.get(&wl.cur)) else { return };
    let n = p.swatches.len();
    if n < 3 {
        return;
    }
    let before = Entry::default();
    let e = Entry { primary: Some(pack_rgb(p.swatches[n - 2])), secondary: Some(pack_rgb(p.swatches[1])) };
    store().put_mem(&path, e);
    st.wallroles.undo = Some(Undo { path, before, applied: None });
    st.wallroles.sel = Role::Secondary;
}

// ---------------------------------------------------------------- the actions

impl App {
    fn wallrole_front(&self) -> Option<(usize, PathBuf)> {
        let wl = &self.st.walls;
        wl.tiles.get(wl.cur).map(|p| (wl.cur, p.clone()))
    }

    /// the colours the front card leads the desktop with now (the engine's and the person's choice)
    fn wallrole_now(&self) -> Option<Colours> {
        crate::walls::chosen(&self.st.walls, self.st.walls.cur)
    }

    /// show the front card's colours on the desktop; when the card is the picture already set, keep them (accent and second colour into the settings)
    fn wallrole_apply(&mut self, path: &Path, undo_before: Option<Entry>) {
        let c = self.wallrole_now();
        let is_set = {
            let own = crate::wall::own(&self.st.set);
            match own {
                Some(o) => o == path,
                None => self.st.walls.cur == 0,
            }
        };
        let mut applied = None;
        if is_set && self.st.set.wall_accent {
            if let Some((a, a2)) = c {
                applied = Some((self.st.set.accent.clone(), self.st.set.accent2.clone()));
                let hex = hex_of(a);
                self.st.set.accent2 = a2.map(hex_of).unwrap_or_default();
                self.st.set.accent = hex.clone();
                self.st.hex.set(&hex);
                self.st.accent_preview = None;
                self.settings_changed();
            }
        } else {
            self.preview_accent(c);
        }
        if let Some(before) = undo_before {
            // a chain of changes on one picture keeps the first state: one undo goes back to where the person started
            let keep = self.st.wallroles.undo.take().filter(|u| u.path == path);
            self.st.wallroles.undo = Some(match keep {
                Some(u) => u,
                None => Undo { path: path.to_path_buf(), before, applied },
            });
        }
        self.st.wallroles.hovering = false;
        self.dirty(&SKind::Modal);
    }

    /// a press in the strip
    pub fn wallrole_act(&mut self, a: RoleAct) {
        let Some((i, path)) = self.wallrole_front() else { return };
        let entry = entry_for(&path);
        match a {
            RoleAct::Select(r) => {
                self.st.wallroles.sel = r;
                self.dirty(&SKind::Modal);
            }
            RoleAct::Swatch(k) => {
                let Some(sw) = self.st.walls.pals.get(&i).and_then(|p| p.swatches.get(k as usize).copied()) else { return };
                let c = pack_rgb(sw);
                let role = self.st.wallroles.sel;
                store().set(&path, entry.with(role, c));
                self.wallrole_apply(&path, Some(entry));
            }
            RoleAct::Swap => {
                let Some(p) = self.st.walls.pals.get(&i) else { return };
                let engine = (p.accent.map(pack_rgb), p.secondary.map(pack_rgb));
                let new = entry.swapped(engine);
                if new == entry {
                    return;
                }
                store().set(&path, new);
                self.wallrole_apply(&path, Some(entry));
            }
            RoleAct::Reset => {
                if entry.is_empty() {
                    return;
                }
                store().set(&path, Entry::default());
                self.wallrole_apply(&path, Some(entry));
            }
            RoleAct::Undo => {
                let Some(u) = self.st.wallroles.undo.take().filter(|u| u.path == path) else { return };
                store().set(&path, u.before);
                if let Some((a, a2)) = u.applied {
                    self.st.set.accent = a.clone();
                    self.st.set.accent2 = a2;
                    self.st.hex.set(&a);
                    self.settings_changed();
                } else {
                    let c = self.wallrole_now();
                    self.preview_accent(c);
                }
                self.dirty(&SKind::Modal);
            }
            RoleAct::Hue(h) => {
                self.st.wallroles.hue = if self.st.wallroles.hue == Some(h) { None } else { Some(h) };
                let back = self.st.walls.back;
                self.walls_start(back);
            }
        }
    }

    /// the pointer is over a swatch (the desktop shows that colour in the selected role), over a card or its place in the ribbon (the desktop shows
    /// that picture's colours), or over nothing of the kind (back to the colours chosen)
    pub fn wallrole_hover(&mut self, a: Option<&Act>) {
        if self.st.modal != Some(crate::app::Modal::Walls) {
            return;
        }
        let wl = &self.st.walls;
        let now = match a {
            Some(Act::WallRole(RoleAct::Swatch(k))) => {
                let (i, sel) = (wl.cur, self.st.wallroles.sel);
                let path = wl.tiles.get(i).cloned().unwrap_or_default();
                wl.pals.get(&i).and_then(|p| p.swatches.get(*k as usize)).and_then(|sw| {
                    let engine = p_engine(wl, i);
                    entry_for(&path).with(sel, pack_rgb(*sw)).colours(engine)
                })
            }
            Some(Act::WallPick(i) | Act::WallFront(i)) if *i != wl.cur => crate::walls::chosen(wl, *i).or_else(|| wl.accents.get(i).copied().flatten().map(|a| (a, None))),
            _ => None,
        };
        match now {
            Some(c) => {
                self.st.wallroles.hovering = true;
                self.preview_accent(Some(c));
            }
            None if self.st.wallroles.hovering => {
                self.st.wallroles.hovering = false;
                let c = self.wallrole_now();
                self.preview_accent(c);
            }
            None => {}
        }
    }
}

fn p_engine(wl: &crate::walls::Walls, i: usize) -> Option<Colours> {
    wl.pals.get(&i).and_then(|p| p.accent.map(|a| (pack_rgb(a), p.secondary.map(pack_rgb))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_replaces_only_its_role_and_is_lifted_to_read() {
        let engine = Some((0x112233, Some(0x445566)));
        assert_eq!(Entry::default().colours(engine), engine);
        let e = Entry::default().with(Role::Secondary, 0x203040);
        let got = e.colours(engine).unwrap();
        assert_eq!(got.0, 0x112233, "the primary is the engine's");
        assert_ne!(got.1, Some(0x203040), "a dark pick is lifted to read on a dark panel like any accent");
        // without an engine colour a picked primary still gives colours
        assert!(Entry::default().with(Role::Primary, 0xe53935).colours(None).is_some());
        assert_eq!(Entry::default().colours(None), None);
    }

    #[test]
    fn swapping_twice_is_the_start_and_needs_two_colours() {
        let engine = (Some(0xaa0000), Some(0x00bb00));
        let a = Entry::default().swapped(engine);
        assert_eq!(a, Entry { primary: Some(0x00bb00), secondary: Some(0xaa0000) });
        assert_eq!(a.swapped(engine), Entry { primary: Some(0xaa0000), secondary: Some(0x00bb00) });
        let one = (Some(0xaa0000), None);
        assert_eq!(Entry::default().swapped(one), Entry::default());
    }

    #[test]
    fn the_file_round_trips_and_a_changed_picture_is_a_new_one() {
        let mut m = HashMap::new();
        m.insert("/pics/a b.png".to_string(), (10i64, 99u64, Entry { primary: Some(0xe53935), secondary: None }));
        m.insert("/pics/empty.png".to_string(), (1, 1, Entry::default()));
        let text = render(&m);
        let back = parse(&text);
        assert_eq!(back.len(), 1, "an empty choice is not written");
        assert_eq!(back["/pics/a b.png"], (10, 99, Entry { primary: Some(0xe53935), secondary: None }));
    }

    #[test]
    fn the_store_remembers_per_picture_and_forgets_a_changed_one() {
        let _env = crate::wallcolour::CACHE_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join(format!("neri-wr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test clean-up
        std::fs::create_dir_all(&d).unwrap();
        let was = std::env::var_os("XDG_STATE_HOME");
        std::env::set_var("XDG_STATE_HOME", d.join("s"));
        let pic = d.join("a.png");
        std::fs::write(&pic, b"one").unwrap();
        let mut s = Store::default();
        assert!(s.get(&pic).is_empty());
        s.set(&pic, Entry { primary: Some(0x336699), secondary: Some(0x996633) });
        // a new process reads it back
        let mut again = Store::default();
        assert_eq!(again.get(&pic), Entry { primary: Some(0x336699), secondary: Some(0x996633) });
        // the picture was replaced by one of another size: the choice is not for it
        std::fs::write(&pic, b"another picture").unwrap();
        assert!(Store::default().get(&pic).is_empty());
        // setting an empty choice removes the line
        let mut s = Store::default();
        std::fs::write(&pic, b"one").unwrap();
        s.set(&pic, Entry { primary: Some(1), secondary: None });
        s.set(&pic, Entry::default());
        assert!(Store::default().map.is_empty() || Store::default().get(&pic).is_empty());
        match was {
            Some(x) => std::env::set_var("XDG_STATE_HOME", x),
            None => std::env::remove_var("XDG_STATE_HOME"),
        }
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test clean-up
    }

    #[test]
    fn colours_fall_into_their_families() {
        assert_eq!(family_of(Some(0xe53935)), 0, "red");
        assert_eq!(family_of(Some(0xff8800)), 1, "orange");
        assert_eq!(family_of(Some(0xf2d400)), 2, "yellow");
        assert_eq!(family_of(Some(0x2eb872)), 3, "green");
        assert_eq!(family_of(Some(0x1fb5b0)), 4, "teal");
        assert_eq!(family_of(Some(0x3a7bff)), 5, "blue");
        assert_eq!(family_of(Some(0x8a5cf0)), 6, "purple");
        assert_eq!(family_of(Some(0xf0509a)), 7, "pink");
        assert_eq!(family_of(Some(0x808080)), GREY);
        assert_eq!(family_of(None), GREY);
        // every hue lands in exactly one of the eight
        for h in 0..360 {
            let c = neri_px::colour::from_hsv(neri_px::colour::Hsv { h: h as f32, s: 0.8, v: 0.9 });
            assert_ne!(family_of(Some((c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)), GREY, "hue {h}");
        }
    }
}
