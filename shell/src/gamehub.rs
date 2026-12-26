// The Games hub (Modal::Games): the library of every launcher on one shelf, a profile drawer per game, the performance page and the couch layout.
// Orbit look: one glass plate, popkit rows and cards, orbitkit buttons and faces, whole pixels, token spacing. The window only draws and reports clicks;
// the list of games comes from `neri-game list --json` (the launchers are read there, read-only), the settings of a game from `neri-game show`.
// A reading the machine cannot give is shown as "Not available", never as 0. i18n: tf! (Russian, English, Brazilian Portuguese)

use crate::app::State;
use crate::gfx::{Img, C, R};
use crate::orbitkit::{body, caption, icon_button, small, BTN};
use crate::popkit;
use crate::ui::{Act, Cur, Field, Ui};
use neri_px::font::bold;
use neri_px::tokens::{self, hsl, Tokens};
use neri_px::vicon;
use crate::gamekeys::{self, Cmd, Ctx, Key, Pane};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub const SIZE: (i32, i32) = (1120, 700);
/// the room the plate leaves for its shadow
const EDGE: i32 = 8;
const HEAD_H: i32 = 56;
/// the line of keys at the foot of the window
const HINT_H: i32 = 34;
const PAD: i32 = 12;
const RAIL_W: i32 = 184;
const DRAWER_W: i32 = 324;
/// a cover in the grid: 2:3, like the posters of the launchers
pub const COVER_W: i32 = 124;
const GAP: i32 = 14;
/// the grid: as many columns as fit at the least cover width, the covers stretched evenly to fill the row (always 2:3)
fn grid_of(w: i32) -> (i32, i32, i32) {
    let cols = ((w + GAP) / (COVER_W + GAP)).max(1);
    let tw = (w - (cols - 1) * GAP) / cols;
    (cols, tw, tw * 3 / 2)
}
/// the room kept at the right of the grid for its scroll thumb
const SCROLL_W: i32 = 10;
/// how many covers are decoded for one opening of the window
const MAX_COVERS: usize = 80;
/// the room the text under a cover takes
const LABEL_H: i32 = 8 + 18 + 16;
/// the width of the content column (what the grid gets)
fn content_w(drawer: bool) -> i32 {
    SIZE.0 - EDGE - PAD - (PAD + RAIL_W + PAD) - if drawer { DRAWER_W + PAD } else { 0 } - SCROLL_W
}
/// the rail's rows after the filters: All, Recent and the six sources come first, so Performance is the ninth
const RAIL_PERF: usize = 8;
const HERO_H: i32 = 160;
const POSTER: (i32, i32) = (96, 144);

// the operations carried by Act::Hub(op, index)
pub const OP_SELECT: u8 = 0;
pub const OP_PLAY: u8 = 1;
pub const OP_FILTER: u8 = 2;
pub const OP_SORT: u8 = 3;
pub const OP_PAGE: u8 = 4;
pub const OP_CYCLE: u8 = 5;
pub const OP_TOGGLE: u8 = 6;
pub const OP_CLOSE_DRAWER: u8 = 7;
pub const OP_SETTINGS: u8 = 8;
pub const OP_COUCH: u8 = 9;
pub const OP_REPLAY: u8 = 10;
pub const OP_SHOT: u8 = 11;
/// the whole drawer: the wheel over it scrolls the profile; a click on it does nothing
pub const OP_DRAWER: u8 = 12;
/// a text row of the profile (launch options): opens the field
pub const OP_EDIT: u8 = 13;
/// the profile of a game Neri has not listed yet: add the Steam library to Neri's list
pub const OP_ADD: u8 = 14;
/// a click in the search box: the keyboard goes there
pub const OP_FOCUS: u8 = 15;

/// where a game comes from
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Src {
    Steam,
    Heroic,
    Lutris,
    Bottles,
    Native,
    Added,
}

pub const SRCS: [Src; 6] = [Src::Steam, Src::Heroic, Src::Lutris, Src::Bottles, Src::Native, Src::Added];

impl Src {
    pub fn of(s: &str) -> Src {
        match s {
            "steam" => Src::Steam,
            "heroic" => Src::Heroic,
            "lutris" => Src::Lutris,
            "bottles" => Src::Bottles,
            "native" => Src::Native,
            _ => Src::Added,
        }
    }
    pub fn label(self) -> String {
        match self {
            Src::Steam => "Steam".into(),
            Src::Heroic => "Heroic".into(),
            Src::Lutris => "Lutris".into(),
            Src::Bottles => "Bottles".into(),
            Src::Native => crate::tf!("Системные", "Installed", "Instalados"),
            Src::Added => crate::tf!("Добавленные", "Added by you", "Adicionados"),
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Src::Steam => "gamepad",
            Src::Heroic => "star",
            Src::Lutris => "play-disc",
            Src::Bottles => "disk",
            Src::Native => "term",
            Src::Added => "plus",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub src: Src,
    /// unix seconds; None: the launcher does not say
    pub last: Option<i64>,
    /// minutes played; None: the launcher does not say
    pub mins: Option<u32>,
    /// a real cover picture is loaded (otherwise the art is drawn from the name)
    pub cover: bool,
    /// the first step of a start that fails (`neri-game doctor`)
    pub problem: Option<String>,
    /// the command that starts it (empty in the pictures)
    pub launch: Vec<String>,
}

/// a game as `neri-game list --json` prints it
#[derive(Clone, Debug, serde::Deserialize)]
pub struct LibRow {
    pub id: String,
    pub name: String,
    pub source: String,
    #[serde(default)]
    pub last: Option<i64>,
    #[serde(default)]
    pub mins: Option<u32>,
    #[serde(default)]
    pub cover: Option<std::path::PathBuf>,
    #[serde(default)]
    pub launch: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Library,
    Perf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Recent,
    From(Src),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Recent,
    Name,
    Time,
}

/// which launchers exist on this machine (the rail greys the others out)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found(pub Vec<Src>);

/// the readings the performance page shows
#[derive(Clone, Default)]
pub struct Reads {
    pub cpu: f32,
    pub temp: f32,
    pub has_gpu: bool,
    pub gpu_sleep: bool,
    pub gpu_load: f32,
    pub gpu_temp: f32,
    pub mem: f32,
    pub mem_used: f64,
    pub mem_total: f64,
    pub h_cpu: Vec<f32>,
    pub h_gpu: Vec<f32>,
    pub h_mem: Vec<f32>,
}

impl Reads {
    fn of(s: &crate::sys::Sys) -> Reads {
        Reads { cpu: s.cpu, temp: s.temp, has_gpu: s.has_gpu, gpu_sleep: s.gpu_sleep, gpu_load: s.gpu_load, gpu_temp: s.gpu_temp, mem: s.mem, mem_used: s.mem_used, mem_total: s.mem_total, h_cpu: s.h_cpu.tail(24), h_gpu: s.h_gpu_load.tail(24), h_mem: s.h_mem.tail(24) }
    }
}

/// a frame-rate reading: the game, the newest sample, the average and the slowest 1%
#[derive(Clone, Debug, PartialEq)]
pub struct FpsRead {
    pub game: String,
    pub now: u32,
    pub avg: u32,
    pub low1: u32,
}

impl FpsRead {
    /// one line of `neri-game fps`
    pub fn parse(line: &str) -> Option<FpsRead> {
        let mut f = line.trim().split('\t');
        Some(FpsRead { game: f.next()?.to_string(), now: f.next()?.parse().ok()?, avg: f.next()?.parse().ok()?, low1: f.next()?.parse().ok()? })
    }
}

/// the recording programs found: the recorder at all, one that can keep the last seconds (gpu-screen-recorder), the screenshot module
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rec {
    pub recorder: bool,
    pub replay: bool,
    pub shot: bool,
}

impl Rec {
    pub fn found() -> Rec {
        let have = crate::proc::have;
        Rec { recorder: have("gpu-screen-recorder") || have("wf-recorder"), replay: have("gpu-screen-recorder"), shot: have("neri-shot") }
    }
}

/// a text setting of the profile while its field is open
pub struct Edit {
    pub key: String,
    pub field: Field,
    /// what `neri-game set` said when it refused the text
    pub err: Option<String>,
}

/// pictures made for a game: (id, width, height, scale in percent)
type ArtCache = HashMap<(String, i32, i32, i32), Rc<Img>>;

#[derive(Default)]
pub struct Hub {
    pub items: Vec<Item>,
    pub found: Found,
    pub loaded: bool,
    pub page: Option<Page>,
    pub filter: Option<Filter>,
    pub sort: Option<Sort>,
    pub sel: Option<usize>,
    pub drawer: bool,
    pub scroll: i32,
    pub field: Field,
    /// (label, value) of the open game's settings as `neri-game show` prints them
    pub profile: Vec<(String, String)>,
    /// `neri-game show` answered for the open game (an empty profile after it means the game is not in Neri's list)
    pub profile_loaded: bool,
    /// the profile's scroll (px) and what the last drawing found as the most it can go
    pub dscroll: i32,
    pub dmax: std::cell::Cell<i32>,
    /// the height of the profile's view, as the last drawing found it
    pub dview: Cell<i32>,
    /// the game the profile rows belong to (the id `neri-game show` was asked about)
    pub profile_for: Option<String>,
    pub gmax: std::cell::Cell<i32>,
    /// the height of the grid's view and the room one row of covers takes, as the last drawing found them (the keys keep the chosen game in view)
    pub gview: Cell<i32>,
    /// who has the keyboard; the rail's row, and the drawer's row (-1: the Play button) under the keyboard cursor
    pub focus: Pane,
    pub rail: usize,
    pub prow: i32,
    /// when the page last changed and when the drawer last opened (the motion of each; None: nothing is moving)
    pub fx: Cell<Option<(Page, std::time::Instant)>>,
    pub dfx: Cell<Option<std::time::Instant>>,
    /// a text row being edited (launch options)
    pub edit: Option<Edit>,
    pub couch: bool,
    /// instant replay is running (`neri-game record status`)
    pub replay: bool,
    /// the frame rate of the game running with in-game stats (`neri-game fps`), asked every two seconds while the Performance page is shown
    pub fps: Option<FpsRead>,
    pub fps_at: Option<std::time::Instant>,
    /// what can record here: set when the window opens (None for a program that is missing)
    pub rec: Rec,
    /// readings for the pictures (None: the machine's own, from `Sys`)
    pub fake: Option<Reads>,
    /// cover pictures as the launchers keep them, small (decoded once, off the draw path)
    pub covers: HashMap<String, image::RgbaImage>,
    cache: RefCell<ArtCache>,
}

impl Hub {
    pub fn filter(&self) -> Filter {
        self.filter.unwrap_or(Filter::All)
    }
    pub fn sort(&self) -> Sort {
        self.sort.unwrap_or(Sort::Recent)
    }
    pub fn page(&self) -> Page {
        self.page.unwrap_or(Page::Library)
    }
    /// the shown games: filter, search words, sort. Indexes into `items`
    pub fn shown(&self) -> Vec<usize> {
        let words: Vec<String> = self.field.text.to_lowercase().split_whitespace().map(String::from).collect();
        let mut v: Vec<usize> = (0..self.items.len())
            .filter(|&i| {
                let it = &self.items[i];
                let f = match self.filter() {
                    Filter::All => true,
                    Filter::Recent => it.last.is_some(),
                    Filter::From(s) => it.src == s,
                };
                f && (words.is_empty() || neri_px::matchx::all_words_in(&it.name.to_lowercase(), &words))
            })
            .collect();
        match self.sort() {
            Sort::Recent => v.sort_by_key(|&i| std::cmp::Reverse(self.items[i].last.unwrap_or(0))),
            Sort::Name => v.sort_by_key(|&i| self.items[i].name.to_lowercase()),
            Sort::Time => v.sort_by_key(|&i| std::cmp::Reverse(self.items[i].mins.unwrap_or(0))),
        }
        v
    }
    /// the height of a profile row: a switch, a cycling row, or a text row (taller while it is open, with the reason a text was refused)
    pub fn row_h(&self, k: &str) -> i32 {
        match self.edit.as_ref().filter(|e| e.key == k) {
            _ if is_switch(k) => 32,
            Some(e) => 46 + e.err.as_ref().map_or(0, |_| 34),
            None => 36,
        }
    }
    /// the game played last, if any launcher said when
    pub fn latest(&self) -> Option<usize> {
        (0..self.items.len()).filter(|&i| self.items[i].last.is_some()).max_by_key(|&i| self.items[i].last)
    }
    pub fn count(&self, f: Filter) -> usize {
        self.items.iter().filter(|it| match f {
            Filter::All => true,
            Filter::Recent => it.last.is_some(),
            Filter::From(s) => it.src == s,
        }).count()
    }
    /// the picture of a game at a size, made in buffer pixels (`s` = the canvas scale): its cover cropped to the shape, or art drawn from its
    /// name; corners rounded. A scaled canvas copies it 1:1 (resampling a dozen covers on every frame was most of the draw time at 2x and 4x)
    pub fn art(&self, it: &Item, w: i32, h: i32, rad: i32, s: f32) -> Rc<Img> {
        let s = if s > 1.0 { s } else { 1.0 };
        let key = (it.id.clone(), w, h, (s * 100.0).round() as i32);
        if let Some(i) = self.cache.borrow().get(&key) {
            return i.clone();
        }
        let (pw, ph, pr) = (((w as f32 * s).round() as i32).max(1), ((h as f32 * s).round() as i32).max(1), (rad as f32 * s).round() as i32);
        let rgba = match self.covers.get(&it.id) {
            Some(c) => from_cover(c, pw, ph, pr),
            None => drawn_art(&it.name, pw, ph, pr),
        };
        let img = Rc::new(crate::icons::from_rgba(&rgba));
        self.cache.borrow_mut().insert(key, img.clone());
        img
    }
}

#[allow(clippy::too_many_arguments)]
/// a game's picture put at (x, y) in the layout: the one made for this canvas's scale
fn put_art(ui: &mut Ui, hub: &Hub, it: &Item, x: i32, y: i32, w: i32, h: i32, rad: i32, k: f32) {
    let s = if ui.cv.mirror { 1.0 } else { ui.cv.s };
    let art = hub.art(it, w, h, rad, s);
    ui.cv.image_px(&art, x, y, k);
}

// ---------------------------------------------------------------- art

/// a colour that lives on the cover art, not on the theme (white lettering and black shadow stay legible on any art)
fn ink(r: f32, g: f32, b: f32, a: f32) -> C {
    C::from_f(r, g, b).alpha(a)
}

fn hash(s: &str) -> u64 {
    neri_px::fnv(neri_px::FNV0, s.as_bytes())
}

/// 0 outside the rounded rectangle, 1 inside, soft on the edge (whole-pixel corners, one pixel of smoothing)
fn corner_cover(x: i32, y: i32, w: i32, h: i32, rad: i32) -> f32 {
    let rr = neri_px::shape::RRect::new(0.0, 0.0, w as f32, h as f32, neri_px::shape::effective_radius(rad, w as f32, h as f32));
    neri_px::shape::cover(rr.dist(x as f32 + 0.5, y as f32 + 0.5))
}

/// the cover of a launcher, scaled to fill `w` x `h` (centre crop) with rounded corners
pub fn from_cover(src: &image::RgbaImage, w: i32, h: i32, rad: i32) -> image::RgbaImage {
    let (sw, sh) = (src.width().max(1) as f32, src.height().max(1) as f32);
    let k = (w as f32 / sw).max(h as f32 / sh);
    let (rw, rh) = (((sw * k).round() as u32).max(w as u32), ((sh * k).round() as u32).max(h as u32));
    let big = image::imageops::resize(src, rw, rh, image::imageops::FilterType::Triangle);
    let (ox, oy) = ((rw - w as u32) / 2, (rh - h as u32) / 2);
    let mut out = image::RgbaImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let mut p = *big.get_pixel(ox + x as u32, oy + y as u32);
            p.0[3] = (p.0[3] as f32 * corner_cover(x, y, w, h, rad)).round() as u8;
            out.put_pixel(x as u32, y as u32, p);
        }
    }
    out
}

/// art for a game with no cover: two hues from the name, a soft light and a shape; the same name always gives the same picture
pub fn drawn_art(name: &str, w: i32, h: i32, rad: i32) -> image::RgbaImage {
    let s = hash(name);
    let hue = (s % 360) as f32;
    let hue2 = hue + 38.0 + ((s >> 9) % 56) as f32;
    let (top, bot) = (hsl(hue, 0.52, 0.34), hsl(hue2, 0.58, 0.12));
    let shape = (s >> 17) % 3;
    let mut out = image::RgbaImage::new(w as u32, h as u32);
    for y in 0..h {
        let t = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;
            let mut c = top.lerp(bot, t);
            match shape {
                // a low sun
                0 => {
                    let (dx, dy) = (u - 0.68, t - 0.36);
                    let d = (dx * dx * (w as f32 / h as f32).powi(2) + dy * dy).sqrt();
                    let glow = (1.0 - d / 0.42).clamp(0.0, 1.0);
                    c = c.lerp(hsl(hue + 18.0, 0.7, 0.72), glow * glow * 0.85);
                }
                // a diagonal band
                1 => {
                    let d = (u * 0.8 + t * 0.6 - 0.62).abs();
                    c = c.lerp(hsl(hue2, 0.6, 0.62), ((0.12 - d) / 0.12).clamp(0.0, 1.0) * 0.32);
                }
                // two ridges
                _ => {
                    let r1 = 0.62 + 0.10 * ((u * 7.0 + (s % 5) as f32).sin());
                    let r2 = 0.74 + 0.07 * ((u * 5.0 + 1.3 + (s % 3) as f32).sin());
                    if t > r1 {
                        c = c.lerp(hsl(hue2, 0.5, 0.20), 0.7);
                    }
                    if t > r2 {
                        c = c.lerp(hsl(hue, 0.5, 0.08), 0.8);
                    }
                }
            }
            let (r, g, b) = c.rgbf();
            let a = corner_cover(x, y, w, h, rad);
            out.put_pixel(x as u32, y as u32, image::Rgba([(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, (a * 255.0) as u8]));
        }
    }
    out
}

/// "AB" for "Alpha Beta": the first letters of the first two words
pub fn initials(name: &str) -> String {
    let mut it = name.split_whitespace().filter(|w| w.chars().any(|c| c.is_alphanumeric()));
    let a = it.next().and_then(|w| w.chars().find(|c| c.is_alphanumeric()));
    let b = it.next().and_then(|w| w.chars().find(|c| c.is_alphanumeric()));
    a.into_iter().chain(b).flat_map(|c| c.to_uppercase()).collect()
}

// ---------------------------------------------------------------- words

pub fn ago(now: i64, ts: i64) -> String {
    let d = (now - ts).max(0);
    if d < 3600 {
        crate::tf!("только что", "just now", "agora há pouco")
    } else if d < 86400 {
        crate::tf!("{} ч назад", "{} h ago", "há {} h", d / 3600)
    } else if d < 86400 * 60 {
        crate::tf!("{} дн. назад", "{} d ago", "há {} d", d / 86400)
    } else {
        crate::tf!("{} мес. назад", "{} mo ago", "há {} meses", d / (86400 * 30))
    }
}

pub fn played(mins: u32) -> String {
    if mins < 60 {
        crate::tf!("{} мин", "{} min", "{} min", mins)
    } else if mins < 600 {
        crate::tf!("{} ч {} мин", "{} h {} min", "{} h {} min", mins / 60, mins % 60)
    } else {
        crate::tf!("{} ч", "{} h", "{} h", mins / 60)
    }
}

fn na() -> String {
    crate::tf!("Нет данных", "Not available", "Indisponível")
}

// ---------------------------------------------------------------- drawing

fn tk(ui: &Ui, st: &State) -> Tokens {
    popkit::tokens(ui, &st.set)
}

/// a pill with a label: the chosen one carries the accent fill, the others a faint card
fn chip(ui: &mut Ui, st: &State, r: R, label: &str, on_: bool, act: Act) {
    let t = tk(ui, st);
    let hv = popkit::hot(ui, st, r, !on_);
    if on_ {
        popkit::fill(ui, r, r.h / 2, t.tile_on_fill);
        popkit::ring(ui, r, r.h / 2, t.tile_on_border);
    } else {
        popkit::fill(ui, r, r.h / 2, popkit::card_fill(&t, t.glass.card, hv));
        popkit::ring(ui, r, r.h / 2, t.border.soft.lerp(t.border.glass_hover, hv.0));
    }
    let ink = if on_ { popkit::safe(ui, st, t.roles.accent) } else { t.roles.text };
    ui.text_center(small(), r, label, ink);
    ui.zone(r, act, Cur::Pointer);
}

pub fn chip_w(ui: &mut Ui, label: &str) -> i32 {
    ui.w(small(), label) + 24
}

/// the filled accent button of the play action: a pill, the play glyph and the word, both centred as one group
fn play_button(ui: &mut Ui, st: &State, r: R, label: &str, act: Act) {
    let t = tk(ui, st);
    let hv = popkit::hot(ui, st, r, true);
    let rad = r.h / 2;
    popkit::fill(ui, R::new(r.x, r.y + 2, r.w, r.h), rad, ink(0.0, 0.0, 0.0, 0.18 * (1.0 - hv.0 * 0.5)));
    popkit::fill(ui, r, rad, t.roles.accent.lerp(t.accent_hover, hv.0));
    ui.note(neri_px::a11y::Role::Button, label, "", r, false, false, true, 0.0);
    let gw = 14;
    let lw = ui.w(body(), label);
    let total = gw + 8 + lw;
    let x0 = r.x + vicon::centre(r.w, total);
    popkit::icon_in(ui, "play", R::new(x0, r.y, gw, r.h), gw, t.on_accent);
    ui.text_in(body(), R::new(x0 + gw + 8, r.y, lw + 2, r.h), label, t.on_accent);
    ui.zone(r, act, Cur::Pointer);
}

/// a quiet button with a label (ghost): used beside the play button
fn quiet_button(ui: &mut Ui, st: &State, r: R, icon: &str, label: &str, act: Act) {
    quiet_button_if(ui, st, r, icon, label, act, true);
}

/// the same button, dimmed and dead when `on_` is false (a program it needs is missing)
fn quiet_button_if(ui: &mut Ui, st: &State, r: R, icon: &str, label: &str, act: Act, on_: bool) {
    let t = tk(ui, st);
    let hv = popkit::hot(ui, st, r, on_);
    popkit::fill(ui, r, r.h / 2, if on_ { popkit::card_fill(&t, t.glass.card, hv) } else { t.glass.card.alpha(0.5) });
    popkit::ring(ui, r, r.h / 2, if on_ { t.border.glass.lerp(t.border.glass_hover, hv.0) } else { t.border.soft });
    ui.note(neri_px::a11y::Role::Button, label, "", r, false, false, on_, 0.0);
    let gw = if icon.is_empty() { 0 } else { 14 + 8 };
    let lw = ui.w(small(), label);
    let x0 = r.x + vicon::centre(r.w, gw + lw);
    let (ic, tc) = if on_ { (t.roles.text_sub, t.roles.text) } else { (t.roles.text_sub.alpha(0.55), t.roles.text_sub.alpha(0.75)) };
    if !icon.is_empty() {
        popkit::icon_in(ui, icon, R::new(x0, r.y, 14, r.h), 14, ic);
    }
    ui.text_in(small(), R::new(x0 + gw, r.y, lw + 2, r.h), label, tc);
    ui.zone(r, if on_ { act } else { Act::Block }, if on_ { Cur::Pointer } else { Cur::Default });
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let fr = R::new(0, 0, w - EDGE, h - EDGE);
    if crate::bar::window_plate(ui, st, fr) {
        ui.zone(fr, Act::Block, Cur::Default);
    } else {
        ui.frame(fr, true);
    }
    if st.hub.couch {
        return couch(ui, st, fr);
    }
    head(ui, st, fr);
    let body_y = HEAD_H;
    let body_h = fr.h - body_y - HINT_H;
    let rail = R::new(PAD, body_y, RAIL_W, body_h);
    rail_draw(ui, st, rail);
    let cx = rail.right() + PAD;
    let drawer = st.hub.page() == Page::Library && st.hub.drawer && st.hub.sel.is_some();
    let cw = fr.w - PAD - cx - if drawer { DRAWER_W + PAD } else { 0 };
    // the page switch: the page fades in from 55 % and rises 4 px (the shared page token); the first drawing and `shot` show it finished
    let (alpha, dy) = page_fx(ui, st);
    let was = ui.cv.opacity;
    ui.cv.opacity = was * alpha;
    let content = R::new(cx, body_y + dy, cw, body_h - dy);
    match st.hub.page() {
        Page::Library if st.hub.items.is_empty() => empty(ui, st, content),
        Page::Library => library(ui, st, content),
        Page::Perf => perf(ui, st, content),
    }
    ui.cv.opacity = was;
    if drawer {
        // the drawer comes in from the right: it fades in and slides 24 px (the shared side token)
        let (alpha, dx) = drawer_fx(ui, st);
        ui.cv.opacity = was * alpha;
        let d = R::new(fr.w - PAD - DRAWER_W + dx, body_y, DRAWER_W, body_h);
        drawer_draw(ui, st, d);
        ui.cv.opacity = was;
    }
    hint_line(ui, st, R::new(0, fr.h - HINT_H, fr.w, HINT_H));
}

/// the motion tokens of this window: the Animations page's speed for windows, reduce motion and lite mode make it 0
fn motion(st: &State, g: neri_px::motion::Group) -> neri_px::motion::Motion {
    crate::orbitkit::motion(st, "windows", g)
}

/// (alpha, dy) of the page that was just switched to; draws on until it is over
fn page_fx(ui: &mut Ui, st: &State) -> (f32, i32) {
    let now = std::time::Instant::now();
    let page = st.hub.page();
    let at = match st.hub.fx.get() {
        Some((p, at)) if p == page => at,
        // the first drawing: finished (a window that opens has its own reveal)
        None => now - std::time::Duration::from_secs(1),
        Some(_) => now,
    };
    st.hub.fx.set(Some((page, at)));
    let m = motion(st, neri_px::motion::Group::Tab);
    let dur = m.fast(neri_px::motion::Group::Tab);
    let el = at.elapsed().as_secs_f32() * 1000.0;
    if dur > 0.0 && el < dur {
        ui.anim = true;
    }
    let f = m.page(el, dur);
    (f.alpha, f.dy.round() as i32)
}

/// (alpha, dx) of the drawer that was just opened
fn drawer_fx(ui: &mut Ui, st: &State) -> (f32, i32) {
    let Some(at) = st.hub.dfx.get() else { return (1.0, 0) };
    let g = neri_px::motion::Group::Panel;
    let m = motion(st, g);
    let dur = m.reveal_ms(neri_px::motion::Reveal::Side, true, g);
    let el = at.elapsed().as_secs_f32() * 1000.0;
    if dur <= 0.0 || el >= dur {
        st.hub.dfx.set(None);
        return (1.0, 0);
    }
    ui.anim = true;
    let f = m.reveal(neri_px::motion::Reveal::Side, el, dur, true, 0.0);
    (f.alpha, f.dx.round() as i32)
}

/// the keys of the pane that has the keyboard, in one quiet line at the foot of the window
fn hint_line(ui: &mut Ui, st: &State, r: R) {
    let t = tk(ui, st);
    let h = &st.hub;
    let keys: Vec<(&str, String)> = if h.edit.is_some() {
        vec![("Enter", crate::tf!("сохранить", "save", "salvar")), ("Esc", crate::tf!("отменить", "cancel", "cancelar"))]
    } else {
        match h.focus {
            Pane::Search => vec![("Enter", crate::tf!("к играм", "to the games", "aos jogos")), ("Esc", crate::tf!("выйти из поиска", "leave search", "sair da busca"))],
            Pane::Rail => vec![
                ("↑↓", crate::tf!("выбрать", "choose", "escolher")),
                ("Enter", crate::tf!("открыть", "open", "abrir")),
                ("→", crate::tf!("к играм", "to the games", "aos jogos")),
                ("Tab", crate::tf!("панели", "panes", "painéis")),
                ("F", if h.page() == Page::Perf { crate::tf!("игры", "games", "jogos") } else { crate::tf!("нагрузка", "performance", "desempenho") }),
                ("Esc", crate::tf!("назад", "back", "voltar")),
            ],
            Pane::Drawer => vec![
                ("↑↓", crate::tf!("выбрать", "choose", "escolher")),
                ("Enter", if h.prow < 0 { crate::tf!("играть", "play", "jogar") } else { crate::tf!("изменить", "change", "mudar") }),
                ("←", crate::tf!("к играм", "to the games", "aos jogos")),
                ("Tab", crate::tf!("панели", "panes", "painéis")),
                ("Esc", crate::tf!("закрыть", "close", "fechar")),
            ],
            Pane::Shelf => vec![
                ("←↑↓→", crate::tf!("выбрать", "choose", "escolher")),
                ("Enter", crate::tf!("играть", "play", "jogar")),
                ("P", crate::tf!("профиль", "profile", "perfil")),
                ("/", crate::tf!("поиск", "search", "busca")),
                ("F", crate::tf!("нагрузка", "performance", "desempenho")),
                ("Tab", crate::tf!("панели", "panes", "painéis")),
                ("Esc", crate::tf!("назад", "back", "voltar")),
            ],
        }
    };
    ui.cv.fill(R::new(PAD, r.y, r.w - 2 * PAD, 1), t.border.soft);
    let items: Vec<(&str, &str)> = keys.iter().map(|(k, l)| (*k, l.as_str())).collect();
    keybar(ui, st, PAD + 4, r.y + vicon::centre(r.h, 24), r.right() - PAD, &items);
}

const KEY_ARROW: i32 = 14;

/// the line icons for a key written with arrow characters ("←↑↓→"); empty when the key is anything else
fn key_arrows(k: &str) -> Vec<&'static str> {
    let v: Vec<&'static str> = k.chars().map_while(|c| match c { '←' => Some("arrow-left"), '→' => Some("arrow-right"), '↑' => Some("arrow-up"), '↓' => Some("arrow-down"), _ => None }).collect();
    if v.len() == k.chars().count() { v } else { Vec::new() }
}

/// a row of key caps with what each does, from `x`; whatever would run past `x_max` is left out
fn keybar(ui: &mut Ui, st: &State, x: i32, y: i32, x_max: i32, keys: &[(&str, &str)]) {
    let t = tk(ui, st);
    let c = t.roles;
    let mut x = x;
    for (k, l) in keys {
        // arrows are line icons of the set, not the arrow glyphs of whatever font has them (those came out as lumpy pixel arrows)
        let arrows = key_arrows(k);
        let kw = if arrows.is_empty() { (ui.w(small(), k) + 16).max(26) } else { arrows.len() as i32 * (KEY_ARROW + 2) + 14 };
        let lw = ui.w(small(), l);
        if x + kw + 8 + lw > x_max {
            break;
        }
        let cap = R::new(x, y, kw, 24);
        popkit::fill(ui, cap, 7, t.glass.card_active);
        popkit::ring(ui, cap, 7, t.border.glass);
        if arrows.is_empty() {
            ui.text_center(small(), cap, k, c.text);
        } else {
            let mut ax = cap.x + (kw - (arrows.len() as i32 * (KEY_ARROW + 2) - 2)) / 2;
            for a in &arrows {
                popkit::icon_in(ui, a, R::new(ax, cap.y, KEY_ARROW, cap.h), KEY_ARROW, c.text);
                ax += KEY_ARROW + 2;
            }
        }
        ui.text_in(small(), R::new(x + kw + 8, y, lw + 2, 24), l, c.text_sub);
        x += kw + 8 + lw + 22;
    }
}

#[allow(clippy::too_many_arguments)]
/// a text box in the Orbit look: card glass, a ring that turns to the focus colour, an optional glyph, the text with a slim cursor
fn text_box(ui: &mut Ui, st: &State, r: R, f: &Field, hint: &str, focused: bool, icon: &str, act: Act) {
    let t = tk(ui, st);
    ui.note(neri_px::a11y::Role::TextInput, hint, &f.text, r, false, focused, true, 0.0);
    let rad = t.radii.md.min(r.h / 2);
    popkit::fill(ui, r, rad, t.glass.card);
    popkit::ring(ui, r, rad, if focused { t.border.focus } else { t.border.soft });
    let mut x = r.x + popkit::FIELD_PAD;
    if !icon.is_empty() {
        popkit::icon_in(ui, icon, R::new(x, r.y, popkit::FIELD_ICON, r.h), popkit::FIELD_ICON, if focused { t.roles.accent } else { t.roles.text_sub });
        x += popkit::FIELD_ICON + 8;
    }
    let right = r.right() - popkit::FIELD_PAD - if !focused && f.text.is_empty() && icon == "search" { 24 } else { 0 };
    ui.field_text(R::new(x, r.y, (right - x).max(0), r.h), f, hint, focused, false, Some((t.roles.text_sub, t.roles.accent)));
    ui.zone(r, act, Cur::Text);
}

fn head(ui: &mut Ui, st: &State, fr: R) {
    let t = tk(ui, st);
    let c = t.roles;
    let h = R::new(0, 0, fr.w, HEAD_H);
    let tile = R::new(PAD + 4, (HEAD_H - 28) / 2, 28, 28);
    popkit::fill(ui, tile, t.radii.sm.min(14), t.tile_on_fill);
    popkit::ring(ui, tile, t.radii.sm.min(14), t.tile_on_border);
    popkit::icon_in(ui, "gamepad", tile, 16, c.accent);
    let title = crate::tf!("Игры", "Games", "Jogos");
    let tw = ui.text_in(bold(18), R::new(tile.right() + 12, 0, 200, HEAD_H), &title, c.text);
    let n = st.hub.items.len().to_string();
    let cw = ui.w(caption(), &n) + 14;
    let chip_r = R::new(tile.right() + 12 + tw + 10, (HEAD_H - 18) / 2, cw, 18);
    popkit::fill(ui, chip_r, 9, t.glass.card);
    ui.text_center(caption(), chip_r, &n, c.text_sub);
    // right side: close, settings, then the search field
    let mut bx = h.right() - 10 - BTN;
    let by = (HEAD_H - BTN) / 2;
    icon_button(ui, st, R::new(bx, by, BTN, BTN), "close", Act::CloseModal, c.text_sub, c.text);
    bx -= BTN + 2;
    icon_button(ui, st, R::new(bx, by, BTN, BTN), "gear", Act::Hub(OP_SETTINGS, 0), c.text_sub, c.text);
    bx -= 12 + 280;
    if st.hub.page() == Page::Library {
        let hint = crate::tf!("Найти игру…", "Find a game…", "Procurar um jogo…");
        let foc = st.hub.focus == Pane::Search;
        let r = R::new(bx, (HEAD_H - 30) / 2, 280, 30);
        text_box(ui, st, r, &st.hub.field, &hint, foc, "search", Act::Hub(OP_FOCUS, 0));
        // the key that gets here, until the field is in use
        if !foc && st.hub.field.text.is_empty() {
            let kr = R::new(r.right() - 8 - 20, r.y + vicon::centre(r.h, popkit::KEY_H), 20, popkit::KEY_H);
            popkit::keycap(ui, st, kr, "/");
        }
    }
    ui.cv.fill(R::new(PAD, HEAD_H - 1, fr.w - 2 * PAD, 1), t.border.soft);
}

fn rail_draw(ui: &mut Ui, st: &State, r: R) {
    let hub = &st.hub;
    let mut y = r.y + 8;
    let n = std::cell::Cell::new(0usize);
    let row = |ui: &mut Ui, y: &mut i32, icon: &str, name: &str, note: String, on_: bool, enabled: bool, act: Act| {
        let rr = R::new(r.x, *y, r.w, 36);
        popkit::row(ui, st, rr, icon, name, &note, on_, enabled, act);
        // the keyboard cursor: an accent ring round the row it stands on
        if hub.focus == Pane::Rail && hub.rail == n.get() {
            popkit::ring(ui, R::new(rr.x - 2, rr.y - 2, rr.w + 4, rr.h + 4), 14, popkit::safe(ui, st, tk(ui, st).roles.accent));
        }
        n.set(n.get() + 1);
        *y += 40;
    };
    let lib = hub.page() == Page::Library;
    let f = hub.filter();
    let all = crate::tf!("Все игры", "All games", "Todos os jogos");
    row(ui, &mut y, "grid", &all, hub.count(Filter::All).to_string(), lib && f == Filter::All, true, Act::Hub(OP_FILTER, 0));
    let recent = crate::tf!("Недавние", "Recently played", "Recentes");
    row(ui, &mut y, "history", &recent, hub.count(Filter::Recent).to_string(), lib && f == Filter::Recent, true, Act::Hub(OP_FILTER, 1));
    y += 8;
    y = popkit::caption(ui, st, r.x + 4, y, r.w - 8, &crate::tf!("Источники", "Sources", "Fontes"));
    for (i, s) in SRCS.iter().enumerate() {
        let n = hub.count(Filter::From(*s));
        // a source that is not on this machine is greyed out and says so; "added" and "installed" are always there
        let there = hub.found.0.contains(s) || n > 0 || matches!(s, Src::Added);
        let note = if n > 0 { n.to_string() } else if there { "0".into() } else { "—".into() };
        row(ui, &mut y, s.icon(), &s.label(), note, lib && f == Filter::From(*s), there, Act::Hub(OP_FILTER, 2 + i));
    }
    // the pages that are not the library sit at the foot of the rail
    let t = tk(ui, st);
    let foot_h = 3 * 40 + 8;
    let fy = r.bottom() - foot_h;
    ui.cv.fill(R::new(r.x + 4, fy - 6, r.w - 8, 1), t.border.soft);
    let mut y = fy;
    row(ui, &mut y, "gauge", &crate::tf!("Нагрузка", "Performance", "Desempenho"), String::new(), hub.page() == Page::Perf, true, Act::Hub(OP_PAGE, 1));
    row(ui, &mut y, "screen", &crate::tf!("Режим дивана", "Couch mode", "Modo sofá"), String::new(), false, true, Act::Hub(OP_COUCH, 0));
    row(ui, &mut y, "gear", &crate::tf!("Настройки игр", "Game settings", "Ajustes de jogos"), String::new(), false, true, Act::Hub(OP_SETTINGS, 0));
}

fn empty(ui: &mut Ui, st: &State, r: R) {
    let t = tk(ui, st);
    let box_ = R::new(r.x + vicon::centre(r.w, 480), r.y + vicon::centre(r.h, 300) - 20, 480, 300);
    let tile = R::new(box_.x + vicon::centre(box_.w, 72), box_.y, 72, 72);
    popkit::fill(ui, tile, 22, t.tile_on_fill);
    popkit::ring(ui, tile, 22, t.tile_on_border);
    popkit::icon_in(ui, "gamepad", tile, 34, t.roles.accent);
    let h = crate::tf!("Здесь появятся твои игры", "Your games will show up here", "Seus jogos aparecem aqui");
    ui.text_center(bold(20), R::new(box_.x, box_.y + 88, box_.w, 30), &h, t.roles.text);
    let s = crate::tf!("Neri читает библиотеки лаунчеров, ничего в них не меняя.", "Neri reads your launchers' libraries and changes nothing in them.", "O Neri lê as bibliotecas dos lançadores e não muda nada nelas.");
    for (i, l) in ui.f.wrap(small(), &s, box_.w, 2).iter().enumerate() {
        ui.text_center(small(), R::new(box_.x, box_.y + 124 + i as i32 * 22, box_.w, 20), l, t.roles.text_sub);
    }
    // what was looked for
    let mut y = box_.y + 176;
    let cw = 144;
    for (i, s) in SRCS.iter().take(5).enumerate() {
        // three on the first row, two centred under them
        let (row, col, n) = if i < 3 { (0, i as i32, 3) } else { (1, i as i32 - 3, 2) };
        let x0 = box_.x + vicon::centre(box_.w, n * cw + (n - 1) * 14);
        let cell = R::new(x0 + col * (cw + 14), y + row * 34, cw, 28);
        let there = st.hub.found.0.contains(s);
        popkit::fill(ui, cell, 14, t.glass.card);
        popkit::icon_in(ui, if there { "check" } else { s.icon() }, R::new(cell.x + 6, cell.y, 20, 28), 14, if there { t.roles.success } else { t.roles.text_sub });
        ui.text_in(small(), R::new(cell.x + 30, cell.y, cell.w - 34, 28), &s.label(), if there { t.roles.text } else { t.roles.text_sub });
    }
    y += 82;
    let label = crate::tf!("Добавить игру", "Add a game", "Adicionar um jogo");
    quiet_button(ui, st, R::new(box_.x + vicon::centre(box_.w, 180), y, 180, 36), "plus", &label, Act::Hub(OP_SETTINGS, 1));
}

fn library(ui: &mut Ui, st: &State, r: R) {
    let t = tk(ui, st);
    let hub = &st.hub;
    let now = neri_px::time::unix_now() as i64;
    let shown = hub.shown();
    let mut y = r.y + 4;
    // continue playing: the game played last, as a wide card (only on the unfiltered shelf)
    if let (Some(i), true) = (hub.latest(), hub.field.text.is_empty() && hub.filter() == Filter::All) {
        hero(ui, st, R::new(r.x, y, r.w, HERO_H), &hub.items[i], i, now);
        y += HERO_H + 16;
    }
    // the heading row: the name of the shelf, its count, the sort chips
    let title = match hub.filter() {
        Filter::All => crate::tf!("Все игры", "All games", "Todos os jogos"),
        Filter::Recent => crate::tf!("Недавние", "Recently played", "Jogados recentemente"),
        Filter::From(s) => s.label(),
    };
    let up = title.to_uppercase();
    let hw = ui.text_in(bold(14), R::new(r.x + 2, y, 400, 28), &up, popkit::safe(ui, st, t.roles.text_sub));
    let cnt = shown.len().to_string();
    ui.text_in(caption(), R::new(r.x + 2 + hw + 8, y, 60, 28), &cnt, t.roles.text_sub);
    let sorts = [(Sort::Recent, crate::tf!("Недавние", "Recent", "Recentes")), (Sort::Name, crate::tf!("А–Я", "A–Z", "A–Z")), (Sort::Time, crate::tf!("По времени", "Time played", "Tempo de jogo"))];
    let mut sx = r.right();
    for (i, (s, l)) in sorts.iter().enumerate().rev() {
        let cw = chip_w(ui, l);
        sx -= cw;
        chip(ui, st, R::new(sx, y, cw, 28), l, hub.sort() == *s, Act::Hub(OP_SORT, i));
        sx -= 6;
    }
    // the ring round the chosen cover reaches 4 px past it: the grid starts 6 px lower and its clip is 6 px wider than its covers, so no ring is cut
    y += 44;
    let grid = R::new(r.x, y, r.w - SCROLL_W, r.bottom() - y);
    if shown.is_empty() {
        let m = crate::tf!("Ничего не нашлось", "Nothing found", "Nada encontrado");
        ui.text_center(body(), R::new(grid.x, grid.y + 40, grid.w, 30), &m, t.roles.text_sub);
        return;
    }
    let (cols, tw, ch) = grid_of(grid.w);
    let tile_h = ch + LABEL_H;
    let x0 = grid.x;
    let rows = (shown.len() as i32 + cols - 1) / cols;
    let total = rows * (tile_h + GAP) - GAP;
    let max = (total - grid.h).max(0);
    hub.gmax.set(max);
    hub.gview.set(grid.h);
    let scroll = hub.scroll.clamp(0, max);
    ui.cv.push_clip(R::new(grid.x - 6, grid.y - 6, grid.w + 12, grid.h + 6));
    for (n, &i) in shown.iter().enumerate() {
        let (col, row) = (n as i32 % cols, n as i32 / cols);
        let tx = x0 + col * (tw + GAP);
        let ty = grid.y + row * (tile_h + GAP) - scroll;
        if ty + tile_h < grid.y - 4 || ty > grid.bottom() + 4 {
            continue;
        }
        game_tile(ui, st, R::new(tx, ty, tw, ch), &hub.items[i], i, hub.sel == Some(i), now);
    }
    ui.cv.pop_clip();
    if max > 0 {
        let th = (grid.h * grid.h / total).max(32);
        let ty = grid.y + (grid.h - th) * scroll / max;
        popkit::fill(ui, R::new(grid.right() + 4, ty, 4, th), 2, t.border.glass.alpha(0.8));
    }
}

#[allow(clippy::too_many_arguments)]
fn game_tile(ui: &mut Ui, st: &State, at: R, it: &Item, idx: usize, sel: bool, now: i64) {
    let (x, y, tw, th) = (at.x, at.y, at.w, at.h);
    let t = tk(ui, st);
    let c = t.roles;
    let cover = R::new(x, y, tw, th);
    let hot = ui.hover(R::new(x, y, tw, th + LABEL_H - 16));
    let rad = t.radii.md.min(14);
    // the selected one gets an accent ring a few pixels outside, the hovered one a soft one
    if sel {
        // the keyboard is in another pane: the ring stays but quietens
        let k = if st.hub.focus == Pane::Shelf { 1.0 } else { 0.5 };
        popkit::ring(ui, R::new(x - 4, y - 4, tw + 8, th + 8), rad + 4, c.accent.alpha(k));
        popkit::ring(ui, R::new(x - 3, y - 3, tw + 6, th + 6), rad + 3, c.accent.alpha(0.45 * k));
    } else if hot {
        popkit::ring(ui, R::new(x - 3, y - 3, tw + 6, th + 6), rad + 3, t.border.glass_hover);
    }
    let lift = if hot { -2 } else { 0 };
    let cover = R::new(cover.x, cover.y + lift, cover.w, cover.h);
    popkit::fill(ui, R::new(cover.x + 2, cover.y + 6, cover.w - 4, cover.h - 4), rad, ink(0.0, 0.0, 0.0, if hot { 0.36 } else { 0.22 }));
    put_art(ui, &st.hub, it, cover.x, cover.y, tw, th, rad, 1.0);
    if !it.cover {
        let ini = initials(&it.name);
        let r = R::new(cover.x, cover.y + cover.h * 52 / 100, cover.w, 44);
        ui.text_center(bold(34), r, &ini, ink(1.0, 1.0, 1.0, 0.92));
    }
    popkit::ring(ui, cover, rad, ink(1.0, 1.0, 1.0, 0.10));
    // where it comes from: a small dark disc in the corner
    let badge = R::new(cover.x + 8, cover.y + 8, 24, 24);
    popkit::fill(ui, badge, 12, ink(0.0, 0.0, 0.0, 0.55));
    popkit::icon_in(ui, it.src.icon(), badge, 14, ink(1.0, 1.0, 1.0, 0.92));
    if it.problem.is_some() {
        let b = R::new(cover.right() - 8 - 24, cover.y + 8, 24, 24);
        popkit::fill(ui, b, 12, c.warning);
        popkit::icon_in(ui, "warning", b, 14, ink(0.1, 0.07, 0.02, 1.0));
    }
    // the play button rises on the cover under the pointer
    if hot {
        let pb = R::new(cover.x + vicon::centre(cover.w, 44), cover.bottom() - 44 - 12, 44, 44);
        let hv = ui.hover(pb);
        popkit::fill(ui, R::new(pb.x, pb.y + 2, 44, 44), 22, ink(0.0, 0.0, 0.0, 0.3));
        popkit::fill(ui, pb, 22, if hv { t.accent_hover } else { c.accent });
        popkit::icon_in(ui, "play", R::new(pb.x + 1, pb.y, 44, 44), 18, t.on_accent);
        ui.zone(pb, Act::Hub(OP_PLAY, idx), Cur::Pointer);
    }
    ui.zone(R::new(x, y, tw, th), Act::Hub(OP_SELECT, idx), Cur::Pointer);
    ui.note(neri_px::a11y::Role::Button, &it.name, "", R::new(x, y, tw, th), false, sel, true, 0.0);
    let ny = y + th + 8;
    ui.text_in(small(), R::new(x + 2, ny, tw - 4, 18), &it.name, if sel { popkit::safe(ui, st, c.accent) } else { c.text });
    let meta = match (it.last, it.mins) {
        (Some(l), _) => ago(now, l),
        (None, Some(m)) if m > 0 => played(m),
        _ => it.src.label(),
    };
    ui.text_in(caption(), R::new(x + 2, ny + 18, tw - 4, 16), &meta, c.text_sub);
}

fn hero(ui: &mut Ui, st: &State, r: R, it: &Item, idx: usize, now: i64) {
    let t = tk(ui, st);
    let c = t.roles;
    let rad = t.radii.lg.min(22);
    popkit::fill(ui, r, rad, t.glass.card);
    // a wash of the game's own colour from the poster side, fading out to the right
    let hue = (hash(&it.name) % 360) as f32;
    let tint = hsl(hue, 0.55, 0.45);
    let (x_from, x_to) = (r.x + rad, r.right() - rad);
    let steps = ((x_to - x_from) / 6).max(1);
    for k in 0..steps {
        // faded in over the first 24 px so there is no hard edge at the rounded corner, then out to the right
        let fade_in = ((k * 6) as f32 / 24.0).min(1.0);
        let a = 0.26 * fade_in * (1.0 - k as f32 / steps as f32).powi(2);
        let x = x_from + k * (x_to - x_from) / steps;
        let x2 = x_from + (k + 1) * (x_to - x_from) / steps;
        ui.cv.fill(R::new(x, r.y + 1, x2 - x, r.h - 2), tint.alpha(a));
    }
    popkit::ring(ui, r, rad, t.border.soft);
    // the poster sits with the same room (14 px) above, below and at the left
    let ph = r.h - 28;
    let pw_ = ph * 2 / 3;
    let poster = R::new(r.x + 14, r.y + 14, pw_, ph);
    popkit::fill(ui, R::new(poster.x + 2, poster.y + 6, poster.w - 4, poster.h - 4), 12, ink(0.0, 0.0, 0.0, 0.30));
    put_art(ui, &st.hub, it, poster.x, poster.y, poster.w, poster.h, 12, 1.0);
    if !it.cover {
        ui.text_center(bold(28), R::new(poster.x, poster.y + poster.h * 52 / 100, poster.w, 36), &initials(&it.name), ink(1.0, 1.0, 1.0, 0.92));
    }
    popkit::ring(ui, poster, 12, ink(1.0, 1.0, 1.0, 0.10));
    let x = poster.right() + 20;
    let cap = crate::tf!("Продолжить", "Continue playing", "Continuar jogando").to_uppercase();
    ui.text_in(bold(14), R::new(x, r.y + 18, 260, 18), &cap, popkit::safe(ui, st, c.accent));
    ui.text_in(bold(24), R::new(x, r.y + 40, r.w - (x - r.x) - 190, 32), &it.name, c.text);
    let mut meta = it.src.label();
    if let Some(l) = it.last {
        meta = format!("{meta}  ·  {}", ago(now, l));
    }
    ui.text_in(small(), R::new(x, r.y + 76, r.w - (x - r.x) - 190, 20), &meta, c.text_sub);
    let by = poster.bottom() - 38;
    let label = crate::tf!("Играть", "Play", "Jogar");
    let pw = (ui.w(body(), &label) + 14 + 8 + 56).max(132);
    play_button(ui, st, R::new(x, by, pw, 38), &label, Act::Hub(OP_PLAY, idx));
    let pl = crate::tf!("Профиль", "Profile", "Perfil");
    let qw = ui.w(small(), &pl) + 14 + 8 + 40;
    quiet_button(ui, st, R::new(x + pw + 8, by, qw, 38), "sliders", &pl, Act::Hub(OP_SELECT, idx));
    // the figures at the right: only what the launcher said
    let rx = r.right() - 20 - 150;
    let stat = |ui: &mut Ui, y: i32, cap: String, val: String, known: bool| {
        ui.text_in(caption(), R::new(rx, y, 150, 16), &cap.to_uppercase(), c.text_sub);
        ui.text_in(if known { bold(20) } else { small() }, R::new(rx, y + 18, 150, 28), &val, if known { c.text } else { c.text_sub });
    };
    stat(ui, r.y + 22, crate::tf!("Время в игре", "Time played", "Tempo de jogo"), it.mins.map(played).unwrap_or_else(na), it.mins.is_some());
    stat(ui, r.y + 82, crate::tf!("Последний раз", "Last played", "Último jogo"), it.last.map(|l| ago(now, l)).unwrap_or_else(na), it.last.is_some());
}

fn drawer_draw(ui: &mut Ui, st: &State, r: R) {
    let t = tk(ui, st);
    let c = t.roles;
    let Some(it) = st.hub.sel.and_then(|i| st.hub.items.get(i)) else { return };
    let idx = st.hub.sel.unwrap_or(0);
    let now = neri_px::time::unix_now() as i64;
    let rad = t.radii.lg.min(22);
    popkit::fill(ui, r, rad, t.glass.card);
    popkit::ring(ui, r, rad, t.border.soft);
    ui.zone(r, Act::Hub(OP_DRAWER, 0), Cur::Default);
    let x = r.x + 16;
    let wd = r.w - 32;
    icon_button(ui, st, R::new(r.right() - 8 - BTN, r.y + 8, BTN, BTN), "close", Act::Hub(OP_CLOSE_DRAWER, 0), c.text_sub, c.text);
    let poster = R::new(x, r.y + 18, POSTER.0, POSTER.1);
    popkit::fill(ui, R::new(poster.x + 2, poster.y + 6, poster.w - 4, poster.h - 4), 12, ink(0.0, 0.0, 0.0, 0.30));
    put_art(ui, &st.hub, it, poster.x, poster.y, POSTER.0, POSTER.1, 12, 1.0);
    if !it.cover {
        ui.text_center(bold(28), R::new(poster.x, poster.y + poster.h * 52 / 100, poster.w, 36), &initials(&it.name), ink(1.0, 1.0, 1.0, 0.92));
    }
    popkit::ring(ui, poster, 12, ink(1.0, 1.0, 1.0, 0.10));
    let tx = poster.right() + 14;
    let tw = r.right() - 16 - tx;
    let nh = ui.wrap(bold(18), R::new(tx, poster.y, tw - 28, 48), &it.name, c.text, 2);
    // the source chip
    let sl = it.src.label();
    let cw = ui.w(caption(), &sl) + 16 + 18;
    let chip_r = R::new(tx, poster.y + nh + 6, cw, 22);
    popkit::fill(ui, chip_r, 11, t.glass.card_active);
    popkit::icon_in(ui, it.src.icon(), R::new(chip_r.x + 6, chip_r.y, 14, 22), 12, c.text_sub);
    ui.text_in(caption(), R::new(chip_r.x + 24, chip_r.y, cw - 24, 22), &sl, c.text_sub);
    // the figures: a launcher that does not say shows "Not available"
    let mut y = chip_r.bottom() + 10;
    let lines = [
        (crate::tf!("Последний раз", "Last played", "Último jogo"), it.last.map(|l| ago(now, l))),
        (crate::tf!("Время в игре", "Time played", "Tempo de jogo"), it.mins.map(played)),
    ];
    for (k, v) in lines {
        ui.text_in(caption(), R::new(tx, y, tw, 16), &k, c.text_sub);
        let known = v.is_some();
        ui.text_in(small(), R::new(tx, y + 16, tw, 18), &v.unwrap_or_else(na), if known { c.text } else { c.text_sub });
        y += 38;
    }
    y = poster.bottom().max(y) + 14;
    let label = crate::tf!("Играть", "Play", "Jogar");
    play_button(ui, st, R::new(x, y, wd, 40), &label, Act::Hub(OP_PLAY, idx));
    if st.hub.focus == Pane::Drawer && st.hub.prow < 0 {
        popkit::ring(ui, R::new(x - 3, y - 3, wd + 6, 46), 23, popkit::safe(ui, st, c.accent));
    }
    y += 40 + 10;
    if let Some(p) = &it.problem {
        let hh = ui.wrap(caption(), R::new(x + 2, y, wd - 4, 36), p, popkit::safe(ui, st, c.warning), 2);
        y += hh + 8;
    }
    y = popkit::caption(ui, st, x + 2, y, wd, &crate::tf!("Профиль игры", "Game profile", "Perfil do jogo"));
    y += 4;
    profile_rows(ui, st, R::new(x, y, wd, (r.bottom() - 8 - y).max(0)), it);
}

/// the rows of the profile, scrolled inside their own box (the drawer's top stays): a switch, a cycling row, or a text row
fn profile_rows(ui: &mut Ui, st: &State, area: R, it: &Item) {
    let t = tk(ui, st);
    let c = t.roles;
    let hub = &st.hub;
    if hub.profile.is_empty() {
        if hub.profile_loaded {
            // the game is not in Neri's list: say so, and offer what can be done
            let steam = it.src == Src::Steam;
            let msg = if steam { crate::tf!("Neri ещё не знает эту игру. Добавь библиотеку Steam, и тут появятся её настройки.", "Neri does not list this game yet. Add the Steam library and its settings appear here.", "O Neri ainda não lista este jogo. Adicione a biblioteca da Steam e as configurações aparecem aqui.") } else { crate::tf!("Настройки есть у игр, которые запускает сам Neri. Эту запускает её лаунчер.", "Settings are kept for games Neri starts itself. This one is started by its launcher.", "As configurações valem para jogos que o próprio Neri inicia. Este é iniciado pelo lançador dele.") };
            let hh = ui.wrap(small(), R::new(area.x + 2, area.y + 2, area.w - 4, 80), &msg, c.text_sub, 4);
            if steam {
                quiet_button(ui, st, R::new(area.x, area.y + hh + 14, area.w, 36), "plus", &crate::tf!("Добавить игры Steam", "Add the Steam games", "Adicionar jogos da Steam"), Act::Hub(OP_ADD, 0));
            }
        }
        return;
    }
    // the layout first (heights), then the visible part
    let h_of = |k: &str| hub.row_h(k);
    let total: i32 = hub.profile.iter().map(|(k, _)| h_of(k)).sum();
    let max = (total - area.h).max(0);
    hub.dmax.set(max);
    hub.dview.set(area.h);
    let scroll = hub.dscroll.clamp(0, max);
    ui.cv.push_clip(R::new(area.x - 4, area.y - 3, area.w + 8, area.h + 3));
    let mut y = area.y - scroll;
    for (i, (k, v)) in hub.profile.iter().enumerate() {
        let hh = h_of(k);
        // a row that is only partly in view fades by how much of it shows (and one that is mostly out of view is not drawn): no cut-off sliver under the caption
        let vis = ((y + hh).min(area.bottom()) - y.max(area.y)) as f32 / hh as f32;
        let was = ui.cv.opacity;
        if vis > 0.85 {
            ui.cv.opacity = was * if vis >= 0.999 { 1.0 } else { ((vis - 0.85) / 0.15).powi(2) };
            let rr = R::new(area.x, y, area.w - if max > 0 { 8 } else { 0 }, 32);
            if hub.focus == Pane::Drawer && hub.prow == i as i32 {
                popkit::ring(ui, R::new(rr.x - 2, y - 2, rr.w + 4, 36), 14, popkit::safe(ui, st, c.accent));
            }
            if is_switch(k) {
                let on_ = v == "on";
                popkit::switch(ui, st, R::new(rr.x + 4, y + 2, rr.w - 8, 28), &profile_label(k), on_, Act::Hub(OP_TOGGLE, i));
            } else if let Some(e) = hub.edit.as_ref().filter(|e| e.key == *k) {
                let hint = crate::tf!("слова через пробел", "words with spaces", "palavras com espaços");
                ui.text_in(caption(), R::new(rr.x + 2, y, rr.w, 14), &profile_label(k), c.text_sub);
                text_box(ui, st, R::new(rr.x, y + 14, rr.w, 28), &e.field, &hint, true, "", Act::Block);
                if let Some(err) = &e.err {
                    ui.wrap(caption(), R::new(rr.x + 2, y + 46, rr.w - 4, 32), err, popkit::safe(ui, st, c.warning), 2);
                }
            } else if v == "@steam" {
                popkit::row(ui, st, R::new(rr.x, y, rr.w, 32), profile_icon(k), &profile_label(k), &crate::tf!("в Steam", "Set in Steam", "Na Steam"), false, false, Act::Block);
            } else {
                let act = if k == "options" { Act::Hub(OP_EDIT, i) } else { Act::Hub(OP_CYCLE, i) };
                popkit::row(ui, st, R::new(rr.x, y, rr.w, 32), profile_icon(k), &profile_label(k), &profile_value(k, v), false, true, act);
            }
        }
        ui.cv.opacity = was;
        y += hh;
    }
    ui.cv.pop_clip();
    if max > 0 {
        let th = (area.h * area.h / total).max(24);
        let ty = area.y + (area.h - th) * scroll / max;
        popkit::fill(ui, R::new(area.right() - 4, ty, 4, th), 2, t.border.glass.alpha(0.8));
    }
}

/// the settings that are plain on/off (the others cycle through words, even when one of the words is "off")
fn is_switch(k: &str) -> bool {
    matches!(k, "gamemode" | "backup_saves")
}

fn profile_icon(k: &str) -> &'static str {
    match k {
        "preset" => "sliders",
        "gpu" => "gpu",
        "dnd" => "bell-off",
        "kbd" => "keys",
        "options" => "term",
        "runner" => "braces",
        "window" => "window",
        "upscale" => "image",
        "fps" => "gauge",
        "scale" => "screen",
        "sync" => "timer",
        "shader_cache" => "disk",
        "overlay" => "activity",
        "gamemode" => "zap",
        "backup_saves" => "download",
        _ => "dot",
    }
}

/// the words of the profile keys (the technical names MangoHud and gamescope use stay as they are)
pub fn profile_label(k: &str) -> String {
    match k {
        "preset" => crate::tf!("Пресет", "Preset", "Predefinição"),
        "gpu" => crate::tf!("Видеокарта", "Graphics card", "Placa de vídeo"),
        "window" => crate::tf!("Окно", "Window", "Janela"),
        "upscale" => crate::tf!("Масштабирование", "Upscaling", "Ampliação"),
        "fps" => crate::tf!("Лимит кадров", "Frame limit", "Limite de quadros"),
        "overlay" => crate::tf!("Показатели в игре", "In-game stats", "Dados no jogo"),
        "gamemode" => "GameMode".into(),
        "backup_saves" => crate::tf!("Копия сохранений", "Back up saves", "Copiar saves"),
        "scale" => crate::tf!("Масштаб картинки", "Render scale", "Escala"),
        "sync" => crate::tf!("Синхронизация", "Sync", "Sincronização"),
        "dnd" => crate::tf!("Уведомления", "Notifications", "Notificações"),
        "kbd" => crate::tf!("Подсветка клавиатуры", "Keyboard light", "Luz do teclado"),
        "options" => crate::tf!("Параметры", "Launch options", "Opções"),
        "runner" => crate::tf!("Версия Proton", "Proton version", "Versão do Proton"),
        "shader_cache" => crate::tf!("Кеш шейдеров", "Shader cache", "Cache de shaders"),
        _ => k.replace('_', " "),
    }
}

pub fn profile_value(k: &str, v: &str) -> String {
    let none = crate::tf!("нет", "none", "nenhum");
    match (k, v) {
        ("dnd", "default") => crate::tf!("общие", "as set", "padrão"),
        ("dnd", "on") => crate::tf!("тишина", "silent", "silêncio"),
        ("dnd", "off") => crate::tf!("показывать", "show them", "mostrar"),
        ("kbd", "default") => crate::tf!("общие", "as set", "padrão"),
        ("kbd", "accurate") => crate::tf!("точный", "accurate", "preciso"),
        ("kbd", "natural") => crate::tf!("естественный", "natural", "natural"),
        ("kbd", "vivid") => crate::tf!("яркий", "vivid", "vívido"),
        ("kbd", "cinematic") => crate::tf!("кино", "cinematic", "cinema"),
        ("kbd", "subtle") => crate::tf!("мягкий", "subtle", "suave"),
        ("runner", "") => crate::tf!("новейшая", "newest", "mais nova"),
        ("options", "") => crate::tf!("нет", "none", "nenhuma"),
        (_, "" | "0" | "off") => none,
        ("preset", "balanced") => crate::tf!("Баланс", "Balanced", "Equilibrado"),
        ("preset", "performance") => crate::tf!("Скорость", "Performance", "Desempenho"),
        ("preset", "quality") => crate::tf!("Качество", "Quality", "Qualidade"),
        ("preset", "compatibility") => crate::tf!("Совместимость", "Compatibility", "Compatibilidade"),
        ("gpu", "auto") => crate::tf!("авто", "auto", "auto"),
        ("gpu", "integrated") => crate::tf!("встроенная", "integrated", "integrada"),
        ("gpu", "discrete") => crate::tf!("дискретная", "discrete", "dedicada"),
        ("overlay", "fps") => "FPS".into(),
        ("overlay", "full") => crate::tf!("полные", "full", "completo"),
        ("fps", n) => n.to_string(),
        _ => v.to_string(),
    }
}

// ---------------------------------------------------------------- performance

/// the tail of a series as a row of bars (the newest on the right): `n` bars of `bw` px with 1 px between, drawn in the card's accent
fn spark(ui: &mut Ui, r: R, vals: &[f32], full: f32, ink: C) {
    let n = vals.len() as i32;
    if n == 0 || full <= 0.0 {
        return;
    }
    // the bars share the whole width, flush with the card's text at both ends, 2 px apart
    for (i, v) in vals.iter().enumerate() {
        let i = i as i32;
        let x0 = r.x + i * r.w / n;
        let x1 = r.x + (i + 1) * r.w / n - 2;
        let hh = (((v / full).clamp(0.0, 1.0) * r.h as f32).round() as i32).max(2);
        popkit::fill(ui, R::new(x0, r.bottom() - hh, (x1 - x0).max(1), hh), ((x1 - x0) / 2).max(1), ink.alpha(0.35 + 0.65 * (i as f32 / n as f32)));
    }
}

/// one reading card: icon holder and name, the figure, a line of detail, and the spark line when there is a series
#[allow(clippy::too_many_arguments)]
fn reading(ui: &mut Ui, st: &State, r: R, icon: &str, name: &str, value: Option<String>, detail: String, series: Option<(&[f32], f32)>) {
    let t = tk(ui, st);
    let c = t.roles;
    popkit::card(ui, st, r, false);
    let holder = R::new(r.x + 14, r.y + 14, 28, 28);
    if neri_px::frames::app_icons("games") {
        popkit::fill(ui, holder, 9, t.tile_on_fill);
    }
    popkit::icon_in(ui, icon, holder, 16, c.accent);
    ui.text_in(body(), R::new(holder.right() + 10, r.y + 14, r.w - 70, 28), name, c.text);
    match &value {
        Some(v) => {
            ui.text_in(bold(28), R::new(r.x + 16, r.y + 52, r.w - 32, 36), v, c.text);
        }
        None => {
            ui.text_in(body(), R::new(r.x + 16, r.y + 56, r.w - 32, 28), &na(), c.text_sub);
        }
    }
    ui.wrap(caption(), R::new(r.x + 16, r.y + 92, r.w - 32, 40), &detail, c.text_sub, 2);
    if let (Some((v, full)), true) = (series, value.is_some()) {
        spark(ui, R::new(r.x + 16, r.y + 122, r.w - 32, 32), v, full, c.accent);
    }
}

fn sys_fps(st: &State) -> Option<FpsRead> {
    st.hub.fps.clone()
}

fn perf(ui: &mut Ui, st: &State, r: R) {
    let t = tk(ui, st);
    let c = t.roles;
    let sys = &st.hub.fake.clone().unwrap_or_else(|| Reads::of(&st.sys));
    let mut y = r.y + 4;
    ui.text_in(bold(20), R::new(r.x + 2, y, r.w, 30), &crate::tf!("Производительность", "Performance", "Desempenho"), c.text);
    y += 32;
    let sub = crate::tf!("Показания машины прямо сейчас. Чего нет, тут не выдумывается.", "What the machine reports right now. A reading it cannot give is not made up.", "O que a máquina informa agora. O que ela não informa não é inventado.");
    ui.text_in(small(), R::new(r.x + 2, y, r.w, 20), &sub, c.text_sub);
    y += 32;
    let cw = (r.w - 3 * 12) / 4;
    let cell = |i: i32| R::new(r.x + i * (cw + 12), y, cw, 166);
    let cpu_t = if sys.temp > 0.0 { format!("{:.0} °C", sys.temp) } else { na() };
    let cpu_tail = sys.h_cpu.clone();
    reading(ui, st, cell(0), "cpu", &crate::tf!("Процессор", "Processor", "Processador"), Some(format!("{:.0} %", sys.cpu * 100.0)), crate::tf!("температура: {}", "temperature: {}", "temperatura: {}", cpu_t), Some((&cpu_tail, 1.0)));
    let gpu_ok = sys.has_gpu && !sys.gpu_sleep;
    let gpu_tail = sys.h_gpu.clone();
    let gpu_detail = if !sys.has_gpu {
        crate::tf!("нечем спросить: нет amdgpu и nvidia-smi", "no reader: no amdgpu or nvidia-smi", "sem leitor: sem amdgpu nem nvidia-smi")
    } else if sys.gpu_sleep {
        crate::tf!("карта спит, её не будим", "the card is asleep, not woken", "a placa dorme, não a acordamos")
    } else {
        crate::tf!("температура: {:.0} °C", "temperature: {:.0} °C", "temperatura: {:.0} °C", sys.gpu_temp)
    };
    reading(ui, st, cell(1), "gpu", &crate::tf!("Видеокарта", "Graphics", "Placa de vídeo"), gpu_ok.then(|| format!("{:.0} %", sys.gpu_load * 100.0)), gpu_detail, Some((&gpu_tail, 1.0)));
    let mem_tail = sys.h_mem.clone();
    reading(ui, st, cell(2), "ram", &crate::tf!("Память", "Memory", "Memória"), Some(format!("{:.0} %", sys.mem * 100.0)), crate::tf!("{:.1} из {:.0} ГБ", "{:.1} of {:.0} GB", "{:.1} de {:.0} GB", sys.mem_used, sys.mem_total), Some((&mem_tail, 1.0)));
    let (fv, fd) = match &sys_fps(st) {
        Some(f) => (Some(format!("{}", f.now)), crate::tf!("в среднем {}, худший 1 %: {} · {}", "average {}, slowest 1%: {} · {}", "média {}, 1% mais lento: {} · {}", f.avg, f.low1, f.game)),
        None => (None, crate::tf!("включи «Показатели в игре» в профиле игры", "turn on In-game stats in the game's profile", "ative «Dados no jogo» no perfil do jogo")),
    };
    reading(ui, st, cell(3), "activity", &crate::tf!("Кадры/с", "Frame rate", "Quadros/s"), fv, fd, None);
    y += 166 + 16;
    // recording and what is on while playing
    let half = (r.w - 12) / 2;
    let rec = R::new(r.x, y, half, 190);
    popkit::card(ui, st, rec, false);
    ui.text_in(body(), R::new(rec.x + 16, rec.y + 12, rec.w - 32, 28), &crate::tf!("Запись и снимки", "Recording and shots", "Gravação e capturas"), c.text);
    let rec_on = st.hub.replay_on();
    let rc = st.hub.rec;
    if rc.recorder {
        popkit::switch(ui, st, R::new(rec.x + 16, rec.y + 50, rec.w - 32, 28), &crate::tf!("Повтор последних 30 секунд", "Instant replay, last 30 seconds", "Replay dos últimos 30 segundos"), rec_on, Act::Hub(OP_REPLAY, 0));
        let hint = if rec_on {
            crate::tf!("Идёт. «Сохранить» запишет последние секунды в Видео/neri-replays.", "Running. Save writes the last seconds to Videos/neri-replays.", "Em andamento. Salvar grava os últimos segundos em Vídeos/neri-replays.")
        } else if rc.replay {
            crate::tf!("Включая, ты выберешь окно или экран.", "Turning it on asks which screen or window.", "Ao ligar, você escolhe a tela ou a janela.")
        } else {
            crate::tf!("Есть только wf-recorder: запись идёт, повтора нет.", "Only wf-recorder is here: it records, it cannot keep a replay.", "Só o wf-recorder está aqui: grava, mas não mantém replay.")
        };
        ui.wrap(caption(), R::new(rec.x + 16 + 44, rec.y + 78, rec.w - 32 - 44, 32), &hint, c.text_sub, 2);
    } else {
        ui.text_in(small(), R::new(rec.x + 16, rec.y + 52, rec.w - 32, 24), &na(), c.text_sub);
        let hint = crate::tf!("Нужен gpu-screen-recorder или wf-recorder.", "Needs gpu-screen-recorder or wf-recorder.", "Precisa de gpu-screen-recorder ou wf-recorder.");
        ui.wrap(caption(), R::new(rec.x + 16, rec.y + 78, rec.w - 32, 32), &hint, c.text_sub, 2);
    }
    let b1 = crate::tf!("Сохранить повтор", "Save the replay", "Salvar o replay");
    let b2 = crate::tf!("Снимок экрана", "Screenshot", "Captura de tela");
    let (w1, w2) = (ui.w(small(), &b1) + 14 + 8 + 28, ui.w(small(), &b2) + 14 + 8 + 28);
    quiet_button_if(ui, st, R::new(rec.x + 16, rec.y + 124, w1, 36), "play-disc", &b1, Act::Hub(OP_REPLAY, 1), rec_on && rc.replay);
    quiet_button_if(ui, st, R::new(rec.x + 16 + w1 + 8, rec.y + 124, w2, 36), "image", &b2, Act::Hub(OP_SHOT, 0), rc.shot);
    if !rc.shot {
        let m = crate::tf!("Снимки: {} (нужен модуль neri-shot)", "Screenshots: {} (the neri-shot module)", "Capturas: {} (módulo neri-shot)", na());
        ui.text_in(caption(), R::new(rec.x + 16, rec.y + 124 + 36 + 6, rec.w - 32, 14), &m, c.text_sub);
    }
    let own = R::new(r.x + half + 12, y, half, 190);
    popkit::card(ui, st, own, false);
    ui.text_in(body(), R::new(own.x + 16, own.y + 12, own.w - 32, 28), &crate::tf!("Пока ты играешь", "While you play", "Enquanto você joga"), c.text);
    let s = &st.set;
    let rows = [
        (crate::tf!("Не беспокоить", "Do not disturb", "Não perturbe"), s.game_dnd),
        (crate::tf!("Профиль питания «производительность»", "Power profile: performance", "Perfil de energia: desempenho"), s.game_profile),
        (crate::tf!("GameMode", "GameMode", "GameMode"), s.game_gamemode),
    ];
    for (i, (l, on_)) in rows.into_iter().enumerate() {
        let ry = own.y + 50 + i as i32 * 34;
        let dot = R::new(own.x + 16, ry + 5, 18, 18);
        popkit::fill(ui, dot, 9, if on_ { t.tile_on_fill } else { t.glass.card_active });
        popkit::icon_in(ui, if on_ { "check" } else { "minus" }, dot, 12, if on_ { c.success } else { c.text_sub });
        ui.text_in(small(), R::new(dot.right() + 10, ry, own.w - 60, 28), &l, if on_ { c.text } else { c.text_sub });
    }
    perf_foot(ui, st, R::new(r.x, y + 190 + 12, r.w, 132));
}

/// the third row of the performance page: what the game doctor found, and the controllers
fn perf_foot(ui: &mut Ui, st: &State, r: R) {
    let t = tk(ui, st);
    let c = t.roles;
    let half = (r.w - 12) / 2;
    let doc = R::new(r.x, r.y, half, 132);
    popkit::card(ui, st, doc, false);
    ui.text_in(body(), R::new(doc.x + 16, doc.y + 12, doc.w - 32, 28), &crate::tf!("Проверка игр", "Game doctor", "Médico dos jogos"), c.text);
    let bad: Vec<&Item> = st.hub.items.iter().filter(|i| i.problem.is_some()).collect();
    if bad.is_empty() {
        let ok = R::new(doc.x + 16, doc.y + 54, 22, 22);
        popkit::fill(ui, ok, 11, t.tile_on_fill);
        popkit::icon_in(ui, "check", ok, 14, c.success);
        let m = if st.hub.items.is_empty() { crate::tf!("Игр пока нет.", "No games yet.", "Ainda não há jogos.") } else { crate::tf!("Все игры запускаются без проблем.", "Every game starts cleanly.", "Todos os jogos iniciam sem problemas.") };
        ui.text_in(small(), R::new(ok.right() + 10, ok.y - 2, doc.w - 70, 26), &m, c.text);
    } else {
        let n = bad.len();
        let head = crate::tf!("Не запустятся: {}", "Would not start: {}", "Não iniciariam: {}", n);
        ui.text_in(small(), R::new(doc.x + 16, doc.y + 48, doc.w - 32, 22), &head, popkit::safe(ui, st, c.warning));
        let first = format!("{}: {}", bad[0].name, bad[0].problem.as_deref().unwrap_or(""));
        ui.wrap(caption(), R::new(doc.x + 16, doc.y + 74, doc.w - 32, 40), &first, c.text_sub, 2);
    }
    let pad = R::new(r.x + half + 12, r.y, half, 132);
    popkit::card(ui, st, pad, false);
    ui.text_in(body(), R::new(pad.x + 16, pad.y + 12, pad.w - 32, 28), &crate::tf!("Геймпады", "Controllers", "Controles"), c.text);
    ui.text_in(small(), R::new(pad.x + 16, pad.y + 50, pad.w - 32, 22), &na(), c.text_sub);
    let why = crate::tf!("Neri ещё не читает подключённые геймпады: заряд и кнопки не показываются.", "Neri does not read connected controllers yet: their battery and buttons are not shown.", "O Neri ainda não lê os controles conectados: bateria e botões não aparecem.");
    ui.wrap(caption(), R::new(pad.x + 16, pad.y + 76, pad.w - 32, 40), &why, c.text_sub, 2);
}

impl Hub {
    pub fn replay_on(&self) -> bool {
        self.replay
    }
}

// ---------------------------------------------------------------- couch

/// the full-screen layout for a sofa: big covers, one in focus, the name and the play button, the keys at the foot
fn couch(ui: &mut Ui, st: &State, fr: R) {
    let t = tk(ui, st);
    let c = t.roles;
    let hub = &st.hub;
    let shown = hub.shown();
    let now = neri_px::time::unix_now() as i64;
    ui.text_in(bold(18), R::new(40, 24, 300, 32), &crate::tf!("Игры", "Games", "Jogos"), c.text);
    let clock = neri_px::time::clock_text(&neri_px::time::local_now(), false);
    ui.text_right(body(), R::new(fr.w - 340, 24, 300, 32), &clock, c.text_sub);
    let Some(&cur) = shown.get(hub.sel.and_then(|s| shown.iter().position(|&i| i == s)).unwrap_or(0)) else { return };
    let pos = shown.iter().position(|&i| i == cur).unwrap_or(0) as i32;
    let it = &hub.items[cur];
    // the focused cover is bigger; the others sit left and right at the same baseline
    let (fw, fh) = (216, 324);
    let (sw, sh) = (156, 234);
    let cy = 96;
    let centre = fr.w / 2;
    let base = cy + fh;
    for (k, &i) in shown.iter().enumerate() {
        let d = k as i32 - pos;
        if d.abs() > 4 {
            continue;
        }
        let (w, h) = if d == 0 { (fw, fh) } else { (sw, sh) };
        let x = if d == 0 { centre - fw / 2 } else { centre + d.signum() * (fw / 2 + 28) + (d - d.signum()) * (sw + 20) + if d < 0 { -sw } else { 0 } };
        let r = R::new(x, base - h, w, h);
        if r.right() < 0 || r.x > fr.w {
            continue;
        }
        let item = &hub.items[i];
        popkit::fill(ui, R::new(r.x + 4, r.y + 12, r.w - 8, r.h - 6), 16, ink(0.0, 0.0, 0.0, if d == 0 { 0.45 } else { 0.25 }));
        put_art(ui, hub, item, r.x, r.y, w, h, 16, if d == 0 { 1.0 } else { 0.62 });
        if !item.cover && r.x >= 0 && r.right() <= fr.w {
            ui.text_center(bold(if d == 0 { 46 } else { 34 }), R::new(r.x, r.y + h * 52 / 100, w, 56), &initials(&item.name), ink(1.0, 1.0, 1.0, if d == 0 { 0.92 } else { 0.55 }));
        }
        if d == 0 {
            popkit::ring(ui, R::new(r.x - 5, r.y - 5, w + 10, h + 10), 20, c.accent);
            popkit::ring(ui, R::new(r.x - 4, r.y - 4, w + 8, h + 8), 19, c.accent.alpha(0.4));
        }
        ui.zone(r, Act::Hub(OP_SELECT, i), Cur::Pointer);
    }
    let ty = base + 28;
    ui.text_center(bold(30), R::new(0, ty, fr.w, 40), &it.name, c.text);
    let mut meta = it.src.label();
    if let Some(l) = it.last {
        meta = format!("{meta}  ·  {}", ago(now, l));
    }
    if let Some(m) = it.mins {
        meta = format!("{meta}  ·  {}", played(m));
    }
    ui.text_center(body(), R::new(0, ty + 44, fr.w, 24), &meta, c.text_sub);
    let label = crate::tf!("Играть", "Play", "Jogar");
    play_button(ui, st, R::new(centre - 90, ty + 84, 180, 48), &label, Act::Hub(OP_PLAY, cur));
    // the keys
    let keys = [
        ("←→", crate::tf!("выбрать", "choose", "escolher")),
        ("Enter", crate::tf!("играть", "play", "jogar")),
        ("P", crate::tf!("профиль", "profile", "perfil")),
        ("Esc", crate::tf!("назад", "back", "voltar")),
    ];
    let mut widths = vec![];
    for (k, l) in &keys {
        let kw = if key_arrows(k).is_empty() { ui.w(small(), k) + 18 } else { key_arrows(k).len() as i32 * (KEY_ARROW + 2) + 14 };
        widths.push(kw + 8 + ui.w(small(), l));
    }
    let total: i32 = widths.iter().sum::<i32>() + 28 * (keys.len() as i32 - 1);
    let mut x = fr.w / 2 - total / 2;
    let y = fr.h - 52;
    for ((k, l), w) in keys.iter().zip(&widths) {
        let arrows = key_arrows(k);
        let kw = if arrows.is_empty() { ui.w(small(), k) + 18 } else { arrows.len() as i32 * (KEY_ARROW + 2) + 14 };
        let cap = R::new(x, y, kw, 26);
        popkit::fill(ui, cap, 8, t.glass.card_active);
        popkit::ring(ui, cap, 8, t.border.glass);
        if arrows.is_empty() {
            ui.text_center(small(), cap, k, c.text);
        } else {
            let mut ax = cap.x + (kw - (arrows.len() as i32 * (KEY_ARROW + 2) - 2)) / 2;
            for a in &arrows {
                popkit::icon_in(ui, a, R::new(ax, cap.y, KEY_ARROW, cap.h), KEY_ARROW, c.text);
                ax += KEY_ARROW + 2;
            }
        }
        ui.text_in(small(), R::new(x + kw + 8, y, w - kw - 8 + 2, 26), l, c.text_sub);
        x += w + 28;
    }
}


/// read the library (`neri-game list --json`) and decode the covers: slow, so never on the drawing thread
/// `neri-game record status` in words: a recording (the instant replay) is running
fn replay_running() -> bool {
    let o = std::process::Command::new("neri-game").args(["record", "status"]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    o.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).starts_with("recording"))
}

/// the Play button of game `i`: `run` gets its launch line; a game with no launch line, or no game `i`, runs nothing. True when something ran.
fn play_with(hub: &Hub, i: usize, run: &mut dyn FnMut(&[String])) -> bool {
    match hub.items.get(i).filter(|it| !it.launch.is_empty()) {
        Some(it) => {
            run(&it.launch);
            true
        }
        None => false,
    }
}

pub fn load_lib() -> (Vec<LibRow>, Vec<(String, image::RgbaImage)>) {
    let out = std::process::Command::new("neri-game").args(["list", "--json"]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    let rows: Vec<LibRow> = out.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
    // a cover is decoded to a thumbnail one and a half times the size it is drawn at, at most MAX_COVERS of them
    let mut covers = vec![];
    for r in rows.iter().filter(|r| r.cover.is_some()).take(MAX_COVERS) {
        let Some(path) = &r.cover else { continue };
        let Ok(data) = std::fs::read(path) else { continue };
        if let Some(d) = crate::icons::decode(&data, crate::icons::MAX_DECODE) {
            covers.push((r.id.clone(), d.thumbnail(186, 279).to_rgba8()));
        }
    }
    (rows, covers)
}

// ---------------------------------------------------------------- the window's life

use crate::app::{App, SKind};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

impl App {
    /// the window opens: the library is read in a thread (`neri-game list --json`, covers decoded small there), the doctor in another
    pub fn hub_open(&mut self) {
        self.st.hub = Hub { rec: Rec::found(), ..Hub::default() };
        let tx = self.tx.clone();
        if self.st.hub.rec.recorder {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(crate::app::Msg::HubRec(replay_running()));
            });
        }
        std::thread::spawn(move || {
            let (rows, covers) = load_lib();
            let _ = tx.send(crate::app::Msg::HubLib(rows, covers));
        });
        crate::games::load_async(self.tx.clone());
    }

    /// the window closes: the decoded covers and the pictures made from them are let go
    pub fn hub_close(&mut self) {
        self.st.hub = Hub::default();
    }

    /// the library arrived
    pub fn hub_lib(&mut self, rows: Vec<LibRow>, covers: Vec<(String, image::RgbaImage)>) {
        if self.st.modal != Some(crate::app::Modal::Games) {
            return;
        }
        let probs = self.st.game_list.clone();
        let h = &mut self.st.hub;
        let sel_id = h.sel.and_then(|i| h.items.get(i)).map(|i| i.id.clone());
        let have: std::collections::HashSet<&str> = covers.iter().map(|c| c.0.as_str()).collect();
        let mut found: Vec<Src> = vec![];
        h.items = rows
            .iter()
            .map(|r| {
                let src = Src::of(&r.source);
                if !found.contains(&src) {
                    found.push(src);
                }
                let problem = probs.iter().find(|g| g.id == r.id).and_then(|g| g.problem.clone());
                Item { id: r.id.clone(), name: r.name.clone(), src, last: r.last, mins: r.mins, cover: have.contains(r.id.as_str()), problem, launch: r.launch.clone() }
            })
            .collect();
        // a launcher whose library folder exists is "found" even with no games in it: only Steam is told apart from its games here
        h.found = Found(found);
        h.covers = covers.into_iter().collect();
        h.sel = sel_id.and_then(|id| h.items.iter().position(|i| i.id == id));
        h.loaded = true;
        self.dirty(&SKind::Modal);
    }

    /// the doctor's findings join the items (the registry rows carry them)
    pub fn hub_rows(&mut self, rows: &[crate::games::GameRow]) {
        for it in self.st.hub.items.iter_mut() {
            it.problem = rows.iter().find(|g| g.id == it.id).and_then(|g| g.problem.clone());
        }
    }

    /// the settings of the open game arrived
    pub fn hub_profile(&mut self, id: &str, items: &[(String, String)]) {
        let h = &mut self.st.hub;
        if h.sel.and_then(|i| h.items.get(i)).is_some_and(|it| it.id == id) {
            h.profile = items.to_vec();
            h.profile_loaded = true;
        }
    }

    fn hub_select(&mut self, i: usize) {
        let Some(it) = self.st.hub.items.get(i) else { return };
        let id = it.id.clone();
        self.st.hub.sel = Some(i);
        let h = &mut self.st.hub;
        if !h.drawer {
            h.dfx.set(Some(std::time::Instant::now()));
        }
        h.drawer = true;
        h.profile_for = Some(id.clone());
        h.prow = -1;
        h.profile.clear();
        h.profile_loaded = false;
        h.dscroll = 0;
        h.edit = None;
        crate::games::items_async(id, self.tx.clone());
    }

    /// every two seconds while the Performance page is open: ask for the frame rate (a short `neri-game fps` in a thread); nothing runs otherwise
    pub fn hub_fps_tick(&mut self) {
        let h = &mut self.st.hub;
        if self.st.modal != Some(crate::app::Modal::Games) || h.page() != Page::Perf || h.couch {
            return;
        }
        if h.fps_at.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(2)) {
            return;
        }
        h.fps_at = Some(std::time::Instant::now());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let o = std::process::Command::new("neri-game").arg("fps").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
            let r = o.ok().and_then(|o| FpsRead::parse(&String::from_utf8_lossy(&o.stdout)));
            let _ = tx.send(crate::app::Msg::HubFps(r));
        });
    }

    pub fn hub_fps(&mut self, r: Option<FpsRead>) {
        if self.st.modal == Some(crate::app::Modal::Games) && self.st.hub.fps != r {
            self.st.hub.fps = r;
            self.dirty(&SKind::Modal);
        }
    }

    /// `neri-game record status` says a recording runs
    pub fn hub_rec(&mut self, on_: bool) {
        if self.st.modal == Some(crate::app::Modal::Games) {
            self.st.hub.replay = on_;
            self.dirty(&SKind::Modal);
        }
    }

    /// a change was tried: the settings are read again, and a refused text stays open with the reason
    pub fn hub_set(&mut self, id: &str, key: &str, err: Option<String>, items: &[(String, String)]) {
        if self.st.modal != Some(crate::app::Modal::Games) {
            return;
        }
        let same = self.st.hub.sel.and_then(|i| self.st.hub.items.get(i)).is_some_and(|it| it.id == id);
        if !same {
            return;
        }
        let h = &mut self.st.hub;
        h.profile = items.to_vec();
        h.profile_loaded = true;
        match (err, h.edit.as_mut()) {
            (Some(e), Some(ed)) if ed.key == key => ed.err = Some(e),
            (None, Some(ed)) if ed.key == key => h.edit = None,
            _ => {}
        }
        self.dirty(&SKind::Modal);
    }

    /// run `neri-game ARGS` in a thread (never on the draw path), then read the game's settings again
    fn hub_neri_game(&self, args: Vec<String>, id: String, key: String) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let o = std::process::Command::new("neri-game").args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).output();
            let err = match o {
                Ok(o) if o.status.success() => None,
                Ok(o) => Some(String::from_utf8_lossy(&o.stderr).trim().trim_start_matches("neri-game: ").to_string()).filter(|e| !e.is_empty()),
                Err(_) => Some(crate::tf!("neri-game не найден", "neri-game was not found", "neri-game não foi encontrado")),
            };
            let _ = tx.send(crate::app::Msg::HubSet(id.clone(), key, err, crate::games::load_items(&id)));
        });
    }

    /// "look for games": `neri-game scan --games` (Steam's library and ~/Games into Neri's own list), then the shelf is read again, so the new
    /// games are on it at once (before, only the open game's settings were read again: a game found by the scan stayed hidden until the window was reopened)
    fn hub_scan(&mut self) {
        let tx = self.tx.clone();
        let open = self.st.hub.sel.and_then(|s| self.st.hub.items.get(s)).map(|it| it.id.clone());
        std::thread::spawn(move || {
            let _ = std::process::Command::new("neri-game").args(["scan", "--games"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
            let (rows, covers) = load_lib();
            let _ = tx.send(crate::app::Msg::HubLib(rows, covers));
            if let Some(id) = open {
                let _ = tx.send(crate::app::Msg::HubSet(id.clone(), String::new(), None, crate::games::load_items(&id)));
            }
        });
    }

    fn hub_play(&mut self, i: usize) {
        play_with(&self.st.hub, i, &mut |cmd| crate::app::App::spawn(cmd));
    }

    pub fn hub_click(&mut self, op: u8, i: usize) {
        match op {
            OP_SELECT => {
                self.hub_select(i);
                self.st.hub.focus = Pane::Shelf;
            }
            OP_FOCUS => self.st.hub.focus = Pane::Search,
            OP_PLAY => self.hub_play(i),
            OP_FILTER => {
                let f = match i {
                    0 => Filter::All,
                    1 => Filter::Recent,
                    n => Filter::From(SRCS[(n - 2).min(SRCS.len() - 1)]),
                };
                let h = &mut self.st.hub;
                h.filter = Some(f);
                h.page = Some(Page::Library);
                h.scroll = 0;
                h.focus = Pane::Rail;
                h.rail = i;
            }
            OP_SORT => {
                self.st.hub.sort = Some([Sort::Recent, Sort::Name, Sort::Time][i.min(2)]);
                self.st.hub.scroll = 0;
            }
            OP_PAGE => {
                let h = &mut self.st.hub;
                h.page = Some(if i == 1 { Page::Perf } else { Page::Library });
                h.focus = Pane::Rail;
                h.rail = if i == 1 { RAIL_PERF } else { 0 };
            }
            OP_CLOSE_DRAWER => {
                let h = &mut self.st.hub;
                h.drawer = false;
                h.dfx.set(None);
                if h.focus == Pane::Drawer {
                    h.focus = Pane::Shelf;
                }
            }
            OP_COUCH => self.st.hub.couch = true,
            OP_SETTINGS => {
                self.st.stab = "games";
                self.toggle_modal(crate::app::Modal::Settings, false);
                return;
            }
            OP_CYCLE | OP_TOGGLE => {
                // `neri-game next ID KEY`: the next value of this setting, then the settings are read again
                let h = &self.st.hub;
                if let (Some(it), Some((k, _))) = (h.sel.and_then(|s| h.items.get(s)), h.profile.get(i)) {
                    self.hub_neri_game(vec!["next".into(), it.id.clone(), k.clone()], it.id.clone(), k.clone());
                }
            }
            OP_EDIT => {
                let h = &mut self.st.hub;
                if let Some((k, v)) = h.profile.get(i).cloned() {
                    let mut field = Field::default();
                    field.set(&v);
                    h.edit = Some(Edit { key: k, field, err: None });
                }
            }
            OP_ADD => self.hub_scan(),
            OP_REPLAY => {
                // the switch starts or stops the instant replay (the last 30 seconds are kept); the button saves them
                let rec = self.st.hub.rec;
                let args: Vec<&str> = match (i, self.st.hub.replay) {
                    (0, true) => vec!["record", "stop"],
                    (0, false) if rec.recorder => vec!["record", "start", "30"],
                    (1, true) if rec.replay => vec!["record", "save"],
                    _ => vec![],
                };
                if !args.is_empty() {
                    let args: Vec<String> = args.into_iter().map(String::from).collect();
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let _ = std::process::Command::new("neri-game").args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
                        let _ = tx.send(crate::app::Msg::HubRec(replay_running()));
                    });
                }
            }
            OP_SHOT => {
                // the screenshot module takes the whole screen two seconds after the window is gone
                if self.st.hub.rec.shot {
                    self.close_all();
                    App::spawn(&["neri-shot".into(), "screen".into(), "--delay".into(), "2".into()]);
                    return;
                }
            }
            _ => {}
        }
        self.dirty(&SKind::Modal);
    }

    /// the wheel: over the profile drawer it moves the profile, elsewhere the shelf (both stop at the end the last drawing found)
    pub fn hub_scroll(&mut self, op: u8, up: bool) {
        let h = &mut self.st.hub;
        let step = if up { -60 } else { 60 };
        if matches!(op, OP_DRAWER | OP_CYCLE | OP_TOGGLE | OP_EDIT | OP_CLOSE_DRAWER | OP_ADD) && h.drawer && h.page() == Page::Library {
            h.dscroll = (h.dscroll + step).clamp(0, h.dmax.get());
        } else {
            h.scroll = (h.scroll + step * 3 / 2).clamp(0, h.gmax.get());
        }
        self.dirty(&SKind::Modal);
    }

    pub fn hub_key(&mut self, e: &KeyEvent) {
        // a text row is open: the keys are its own (Enter keeps the text through `neri-game set`, Escape drops it)
        if self.st.hub.edit.is_some() {
            match e.keysym {
                Keysym::Escape => self.st.hub.edit = None,
                Keysym::Return | Keysym::KP_Enter => {
                    let h = &self.st.hub;
                    if let (Some(ed), Some(it)) = (h.edit.as_ref(), h.sel.and_then(|s| h.items.get(s))) {
                        self.hub_neri_game(vec!["set".into(), it.id.clone(), ed.key.clone(), ed.field.text.trim().to_string()], it.id.clone(), ed.key.clone());
                    }
                }
                _ => {
                    let mods = self.mods;
                    if let Some(ed) = self.st.hub.edit.as_mut() {
                        if App::edit_field(&mut ed.field, e, &mods) {
                            ed.err = None;
                        }
                    }
                }
            }
            self.dirty(&SKind::Modal);
            return;
        }
        let h = &self.st.hub;
        let cx = Ctx { focus: h.focus, couch: h.couch };
        let cmd = gamekeys::map(Key::of(e.keysym), self.mods.shift, self.mods.ctrl, cx);
        if cmd == Cmd::Type {
            let mods = self.mods;
            if App::edit_field(&mut self.st.hub.field, e, &mods) {
                self.st.hub.scroll = 0;
            }
        } else if cmd == Cmd::Back && !self.hub_back() {
            return;
        } else {
            self.hub_cmd(cmd);
        }
        self.dirty(&SKind::Modal);
    }

    /// one step back; false when the window itself closed
    fn hub_back(&mut self) -> bool {
        let h = &mut self.st.hub;
        if h.couch {
            h.couch = false;
        } else if h.focus == Pane::Search {
            h.focus = Pane::Shelf;
        } else if h.focus == Pane::Drawer {
            h.drawer = false;
            h.dfx.set(None);
            h.focus = Pane::Shelf;
        } else if h.page() == Page::Perf {
            h.page = Some(Page::Library);
            h.focus = Pane::Shelf;
        } else if !h.field.text.is_empty() {
            h.field.clear();
            h.scroll = 0;
        } else if h.drawer && h.page() == Page::Library {
            h.drawer = false;
            h.dfx.set(None);
        } else {
            self.close_modal();
            return false;
        }
        true
    }

    /// the row of the rail that shows what is chosen now
    fn rail_active(&self) -> usize {
        let h = &self.st.hub;
        if h.page() == Page::Perf {
            return RAIL_PERF;
        }
        match h.filter() {
            Filter::All => 0,
            Filter::Recent => 1,
            Filter::From(s) => 2 + SRCS.iter().position(|x| *x == s).unwrap_or(0),
        }
    }

    /// the rail's rows that can be chosen (a launcher that is not on this machine is greyed out)
    fn rail_enabled(&self) -> Vec<bool> {
        let h = &self.st.hub;
        let mut v = vec![true, true];
        v.extend(SRCS.iter().map(|s| h.found.0.contains(s) || h.count(Filter::From(*s)) > 0 || matches!(s, Src::Added)));
        v.extend([true, true, true]);
        v
    }

    /// the profile rows the keys can stop on: the Play button first, then every row that is not Steam's own
    fn drawer_enabled(&self) -> Vec<bool> {
        let mut v = vec![true];
        v.extend(self.st.hub.profile.iter().map(|(_, val)| val != "@steam"));
        v
    }

    /// the chosen game's place in the shown list; the first game when none is chosen yet
    fn hub_pos(&mut self, shown: &[usize]) -> Option<usize> {
        let h = &mut self.st.hub;
        match h.sel.and_then(|s| shown.iter().position(|&i| i == s)) {
            Some(p) => Some(p),
            None => {
                h.sel = shown.first().copied();
                None
            }
        }
    }

    /// the shelf scrolls just enough to keep the chosen game in view
    fn hub_keep_in_view(&mut self) {
        let shown = self.st.hub.shown();
        let h = &mut self.st.hub;
        let Some(p) = h.sel.and_then(|s| shown.iter().position(|&i| i == s)) else { return };
        let (cols, _, ch) = grid_of(content_w(h.drawer && h.page() == Page::Library));
        let row = p as i32 / cols;
        let tile = ch + LABEL_H;
        h.scroll = gamekeys::follow(row * (tile + GAP), tile, h.gview.get(), h.scroll).clamp(0, h.gmax.get().max(row * (tile + GAP)));
    }

    fn hub_cmd(&mut self, cmd: Cmd) {
        let perf = self.st.hub.page() == Page::Perf;
        match cmd {
            Cmd::Search => {
                let h = &mut self.st.hub;
                h.page = Some(Page::Library);
                h.focus = Pane::Search;
            }
            Cmd::Profile => {
                let shown = self.st.hub.shown();
                self.hub_pos(&shown);
                if let Some(s) = self.st.hub.sel.filter(|s| shown.contains(s)) {
                    let h = &mut self.st.hub;
                    h.couch = false;
                    h.page = Some(Page::Library);
                    self.hub_select(s);
                    self.st.hub.focus = Pane::Drawer;
                    self.st.hub.prow = -1;
                    self.hub_keep_in_view();
                }
            }
            Cmd::Perf => {
                let h = &mut self.st.hub;
                h.page = Some(if perf { Page::Library } else { Page::Perf });
                h.focus = if perf { Pane::Shelf } else { Pane::Rail };
                h.rail = if perf { 0 } else { RAIL_PERF };
            }
            Cmd::Couch => {
                let h = &mut self.st.hub;
                h.couch = !h.couch;
                h.focus = Pane::Shelf;
            }
            Cmd::Pane(d) => {
                let h = &self.st.hub;
                let to = gamekeys::next_pane(h.focus, d, perf, h.drawer && h.sel.is_some());
                self.hub_focus(to);
            }
            Cmd::Play => {
                let shown = self.st.hub.shown();
                if let Some(s) = self.st.hub.sel.filter(|s| shown.contains(s)) {
                    self.hub_play(s);
                }
            }
            Cmd::Activate | Cmd::Left | Cmd::Right | Cmd::Up | Cmd::Down | Cmd::Home | Cmd::End | Cmd::PageUp | Cmd::PageDown => {
                if self.st.hub.couch {
                    self.hub_couch_key(cmd);
                } else {
                    match self.st.hub.focus {
                        Pane::Rail => self.hub_rail_key(cmd),
                        Pane::Drawer => self.hub_drawer_key(cmd),
                        _ => self.hub_shelf_key(cmd),
                    }
                }
            }
            Cmd::Back | Cmd::Type | Cmd::Nothing => {}
        }
    }

    /// the keyboard moves to a pane (its cursor starts where the pane's own state is)
    fn hub_focus(&mut self, to: Pane) {
        let active = self.rail_active();
        let h = &mut self.st.hub;
        h.focus = to;
        match to {
            Pane::Rail => h.rail = active,
            Pane::Drawer => h.prow = -1,
            _ => {}
        }
    }

    fn hub_couch_key(&mut self, cmd: Cmd) {
        let shown = self.st.hub.shown();
        let pos = self.hub_pos(&shown).unwrap_or(0);
        let n = match cmd {
            Cmd::Left => pos.saturating_sub(1),
            Cmd::Right => (pos + 1).min(shown.len().saturating_sub(1)),
            Cmd::Home => 0,
            Cmd::End => shown.len().saturating_sub(1),
            _ => pos,
        };
        self.st.hub.sel = shown.get(n).copied();
    }

    fn hub_shelf_key(&mut self, cmd: Cmd) {
        let shown = self.st.hub.shown();
        if shown.is_empty() {
            return;
        }
        let Some(pos) = self.hub_pos(&shown) else {
            // nothing was chosen: the first key chooses the first game (the drawer, if open, shows it)
            self.hub_follow_drawer();
            return;
        };
        let (cols, _, _) = grid_of(content_w(self.st.hub.drawer));
        let cols = cols as usize;
        let page_rows = ((self.st.hub.gview.get() / (grid_of(content_w(self.st.hub.drawer)).2 + LABEL_H + GAP)).max(1)) as usize;
        let n = match cmd {
            Cmd::Left if pos % cols == 0 => {
                self.hub_focus(Pane::Rail);
                return;
            }
            Cmd::Left => gamekeys::grid_step(pos, shown.len(), cols, -1, 0),
            Cmd::Right => gamekeys::grid_step(pos, shown.len(), cols, 1, 0),
            Cmd::Up => gamekeys::grid_step(pos, shown.len(), cols, 0, -1),
            Cmd::Down => gamekeys::grid_step(pos, shown.len(), cols, 0, 1),
            Cmd::PageUp => pos.saturating_sub(cols * page_rows),
            Cmd::PageDown => (pos + cols * page_rows).min(shown.len() - 1),
            Cmd::Home => 0,
            Cmd::End => shown.len() - 1,
            Cmd::Activate => {
                self.hub_play(shown[pos]);
                return;
            }
            _ => pos,
        };
        self.st.hub.sel = Some(shown[n]);
        self.hub_keep_in_view();
        self.hub_follow_drawer();
    }

    /// an open drawer shows the game the keys are on: its settings are the new game's, not the old one's
    fn hub_follow_drawer(&mut self) {
        let h = &self.st.hub;
        if let (true, Some(s)) = (h.drawer, h.sel) {
            if h.profile_for.as_deref() != h.items.get(s).map(|i| i.id.as_str()) {
                self.hub_select(s);
            }
        }
    }

    fn hub_rail_key(&mut self, cmd: Cmd) {
        let en = self.rail_enabled();
        let cur = self.st.hub.rail.min(en.len() - 1);
        match cmd {
            Cmd::Up => self.st.hub.rail = gamekeys::step_enabled(cur, -1, &en),
            Cmd::Down => self.st.hub.rail = gamekeys::step_enabled(cur, 1, &en),
            Cmd::Home | Cmd::PageUp => self.st.hub.rail = 0,
            Cmd::End | Cmd::PageDown => self.st.hub.rail = en.len() - 1,
            Cmd::Right if self.st.hub.page() == Page::Library => self.hub_focus(Pane::Shelf),
            Cmd::Activate => {
                let (op, i) = match cur {
                    n if n < RAIL_PERF => (OP_FILTER, n),
                    RAIL_PERF => (OP_PAGE, 1),
                    n if n == RAIL_PERF + 1 => (OP_COUCH, 0),
                    _ => (OP_SETTINGS, 0),
                };
                self.hub_click(op, i);
                // the games window has shown the page that was chosen: a game list is for the shelf, the performance page stays on the rail
                self.st.hub.focus = Pane::Rail;
            }
            _ => {}
        }
    }

    fn hub_drawer_key(&mut self, cmd: Cmd) {
        let en = self.drawer_enabled();
        let cur = (self.st.hub.prow + 1).clamp(0, en.len() as i32 - 1) as usize;
        let to = match cmd {
            Cmd::Up => gamekeys::step_enabled(cur, -1, &en),
            Cmd::Down => gamekeys::step_enabled(cur, 1, &en),
            Cmd::Home | Cmd::PageUp => 0,
            Cmd::End | Cmd::PageDown => en.len() - 1,
            Cmd::Left => {
                self.st.hub.focus = Pane::Shelf;
                return;
            }
            Cmd::Activate => {
                let h = &self.st.hub;
                match (h.prow, h.sel) {
                    (p, Some(s)) if p < 0 => self.hub_play(s),
                    (p, _) => {
                        let k = h.profile.get(p as usize).map(|r| r.0.clone()).unwrap_or_default();
                        let op = if is_switch(&k) { OP_TOGGLE } else if k == "options" { OP_EDIT } else { OP_CYCLE };
                        self.hub_click(op, p as usize);
                    }
                }
                return;
            }
            _ => cur,
        };
        let h = &mut self.st.hub;
        h.prow = to as i32 - 1;
        // the profile scrolls to keep the row in view (the Play button is above the scrolled part: back to the top)
        if h.prow < 0 {
            h.dscroll = 0;
        } else {
            let top: i32 = h.profile.iter().take(h.prow as usize).map(|(k, _)| h.row_h(k)).sum();
            let hh = h.profile.get(h.prow as usize).map_or(36, |(k, _)| h.row_h(k));
            h.dscroll = gamekeys::follow(top, hh, h.dview.get(), h.dscroll).clamp(0, h.dmax.get().max(top));
        }
    }
}

// ---------------------------------------------------------------- mock data

fn item(id: &str, name: &str, src: Src, days: Option<i64>, mins: Option<u32>) -> Item {
    let now = neri_px::time::unix_now() as i64;
    Item { id: id.into(), name: name.into(), src, last: days.map(|d| now - d * 86400 - 3 * 3600), mins, cover: false, problem: None, launch: vec![] }
}

/// the pictures of `shot`: names of games that do not exist, so no one's art is shown
pub fn mock(st: &mut State, arg: &str) {
    mock_base(st, arg);
    let hub = &mut st.hub;
    // the keyboard cursor, for the pictures of the keys: `keys-rail`, `keys-drawer`, `keys-search`
    if arg.contains("keys-rail") {
        hub.focus = Pane::Rail;
        hub.rail = 3;
    } else if arg.contains("keys-drawer") {
        hub.focus = Pane::Drawer;
        hub.prow = 3;
    } else if arg.contains("keys-search") {
        hub.focus = Pane::Search;
        hub.field.set("lan");
    }
    // NERI_SHOT_FX=MS: the page switch and the drawer opening caught MS ms in (the strips of the motion)
    if let Some(ms) = std::env::var("NERI_SHOT_FX").ok().and_then(|v| v.parse::<u64>().ok()) {
        let at = std::time::Instant::now() - std::time::Duration::from_millis(ms);
        hub.fx.set(Some((hub.page(), at)));
        if hub.drawer {
            hub.dfx.set(Some(at));
        }
    }
}

fn mock_base(st: &mut State, arg: &str) {
    let hub = &mut st.hub;
    *hub = Hub::default();
    hub.loaded = true;
    hub.found = Found(vec![Src::Steam, Src::Heroic, Src::Native, Src::Added]);
    if arg.starts_with("live") {
        // the real library of this machine, for looking at it (not one of the recorded pictures)
        let (rows, covers) = load_lib();
        hub.items = rows.iter().map(|r| Item { id: r.id.clone(), name: r.name.clone(), src: Src::of(&r.source), last: r.last, mins: r.mins, cover: covers.iter().any(|c| c.0 == r.id), problem: None, launch: r.launch.clone() }).collect();
        hub.found = Found(hub.items.iter().map(|i| i.src).collect());
        hub.covers = covers.into_iter().collect();
        return;
    }
    if arg.starts_with("empty") {
        hub.found = Found(vec![]);
        return;
    }
    let mut v = vec![
        item("lantern-keep", "Lantern Keep", Src::Steam, Some(2), Some(760)),
        item("tidebreak", "Tidebreak", Src::Steam, Some(9), Some(2210)),
        item("orbital-garden", "Orbital Garden", Src::Heroic, Some(1), Some(185)),
        item("kestrel-run", "Kestrel Run", Src::Steam, Some(30), Some(95)),
        item("moss-and-iron", "Moss and Iron", Src::Steam, None, None),
        item("velvet-circuit", "Velvet Circuit", Src::Heroic, Some(14), Some(640)),
        item("pale-harbour", "Pale Harbour", Src::Native, Some(4), None),
        item("ashfall-tactics", "Ashfall Tactics", Src::Added, Some(60), Some(4800)),
        item("two-lamps", "Two Lamps", Src::Steam, Some(120), Some(40)),
        item("rustwood", "Rustwood", Src::Native, None, None),
        item("nine-fathoms", "Nine Fathoms", Src::Heroic, Some(21), Some(1320)),
        item("cinder-and-sail", "Cinder and Sail", Src::Steam, Some(6), Some(305)),
    ];
    v[3].problem = Some(crate::tf!("«runner»: нет Proton: neri-game prepare", "«runner»: no Proton runner: neri-game prepare", "«runner»: sem Proton: neri-game prepare"));
    hub.items = v;
    // the rows `neri-game show` prints (tune::CYCLES in its order, then the two text rows)
    hub.profile = [("gpu", "auto"), ("window", "borderless"), ("scale", "0"), ("upscale", "fsr"), ("fps", "0"), ("sync", "auto"), ("shader_cache", "system"), ("overlay", "off"), ("gamemode", "on"), ("backup_saves", "off"), ("dnd", "default"), ("kbd", "default"), ("options", ""), ("runner", "")]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    hub.profile_loaded = true;
    hub.replay = arg.contains("replay");
    if arg.contains("fps") {
        hub.fps = Some(FpsRead { game: "Tidebreak".into(), now: 58, avg: 61, low1: 44 });
    }
    if arg.contains("rec") {
        hub.rec = Rec { recorder: true, replay: true, shot: true };
    } else if arg.contains("perf-wf") {
        hub.rec = Rec { recorder: true, replay: false, shot: true };
    }
    if arg.contains("perf") {
        hub.page = Some(Page::Perf);
        hub.focus = Pane::Rail;
        hub.rail = RAIL_PERF;
        hub.fake = Some(mock_series());
        return;
    }
    if arg.contains("couch") {
        hub.couch = true;
        hub.sel = Some(1);
        return;
    }
    if arg.contains("detail") || arg.contains("keys-drawer") {
        hub.sel = Some(0);
        hub.drawer = true;
        let set = |hub: &mut Hub, k: &str, v: &str| {
            if let Some(r) = hub.profile.iter_mut().find(|r| r.0 == k) {
                r.1 = v.to_string();
            }
        };
        if arg.contains("custom") {
            set(hub, "dnd", "on");
            set(hub, "kbd", "cinematic");
            set(hub, "options", "-windowed -novid");
            set(hub, "runner", "GE-Proton9-27");
            hub.dscroll = 10_000;
        }
        if arg.contains("options") {
            // the launch options open for typing, and the words `neri-game set` gave back for a text it refused
            let mut field = Field::default();
            field.set("-w 1280 $HOME");
            hub.edit = Some(Edit { key: "options".into(), field, err: Some(crate::tf!("«$» нужна оболочка, а её нет: пиши простые слова", "$ needs a shell, and none is used: write the plain words", "$ precisa de um shell, e nenhum é usado: escreva palavras simples")) });
            hub.dscroll = 10_000;
        }
        if arg.contains("scrolled") {
            hub.dscroll = 10_000;
        }
        if arg.contains("steam") {
            // a Steam game: its launch options and Proton belong to Steam
            hub.sel = Some(1);
            set(hub, "options", "@steam");
            set(hub, "runner", "@steam");
            hub.dscroll = 10_000;
        }
        if arg.contains("unlisted") {
            hub.sel = Some(1);
            hub.profile.clear();
        }
    }
    if arg.contains("steam") {
        hub.filter = Some(Filter::From(Src::Steam));
    }
    if arg.contains("search") {
        hub.field.set("ar");
    }
}

fn mock_series() -> Reads {
    let mk = |f: &dyn Fn(usize) -> f32| (0..24).map(f).collect::<Vec<f32>>();
    Reads {
        cpu: 0.42,
        temp: 61.0,
        has_gpu: true,
        gpu_sleep: false,
        gpu_load: 0.74,
        gpu_temp: 68.0,
        mem: 0.57,
        mem_used: 9.1,
        mem_total: 16.0,
        h_cpu: mk(&|i| 0.30 + 0.25 * ((i as f32) * 0.7).sin().abs()),
        h_gpu: mk(&|i| 0.55 + 0.35 * ((i as f32) * 0.4).cos().abs()),
        h_mem: mk(&|i| 0.52 + 0.004 * i as f32),
    }
}

#[allow(dead_code)]
const _: i32 = tokens::ORBIT_RADIUS;

#[cfg(test)]
mod fps_tests {
    use super::*;

    #[test]
    fn a_line_of_neri_game_fps_is_read_and_junk_is_nothing() {
        assert_eq!(FpsRead::parse("tidebreak\t58\t61\t44\t120\n"), Some(FpsRead { game: "tidebreak".into(), now: 58, avg: 61, low1: 44 }));
        assert_eq!(FpsRead::parse(""), None);
        assert_eq!(FpsRead::parse("x\ty"), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_keys_become_icons_and_other_keys_stay_text() {
        assert_eq!(key_arrows("←↑↓→"), ["arrow-left", "arrow-up", "arrow-down", "arrow-right"]);
        assert_eq!(key_arrows("↑↓").len(), 2);
        assert!(key_arrows("Enter").is_empty() && key_arrows("→x").is_empty() && key_arrows("").is_empty());
    }

    fn hub() -> Hub {
        let mut h = Hub::default();
        h.items = vec![
            item("a", "Alpha Beta", Src::Steam, Some(5), Some(100)),
            item("b", "Bravo", Src::Heroic, Some(1), Some(900)),
            item("c", "Charlie", Src::Steam, None, None),
        ];
        h
    }

    #[test]
    fn the_shelf_filters_searches_and_sorts() {
        let mut h = hub();
        assert_eq!(h.shown(), [1, 0, 2], "recent first, never played last");
        h.sort = Some(Sort::Name);
        assert_eq!(h.shown(), [0, 1, 2]);
        h.sort = Some(Sort::Time);
        assert_eq!(h.shown(), [1, 0, 2]);
        h.filter = Some(Filter::From(Src::Steam));
        assert_eq!(h.shown(), [0, 2]);
        h.filter = Some(Filter::Recent);
        assert_eq!(h.shown(), [1, 0], "recently played = a launcher said when");
        h.filter = None;
        h.field.set("ALPHA be");
        assert_eq!(h.shown(), [0], "every word, any case");
        assert_eq!(h.latest(), Some(1));
        assert_eq!(h.count(Filter::From(Src::Heroic)), 1);
    }

    #[test]
    fn play_runs_the_launch_line_of_that_game_and_nothing_for_a_game_without_one() {
        let mut h = hub();
        h.items[0].launch = vec!["neri-game".into(), "run".into(), "a".into()];
        h.items[1].launch = vec!["steam".into(), "steam://rungameid/9".into()];
        let mut ran: Vec<Vec<String>> = vec![];
        assert!(play_with(&h, 0, &mut |c| ran.push(c.to_vec())));
        assert!(play_with(&h, 1, &mut |c| ran.push(c.to_vec())));
        assert!(!play_with(&h, 2, &mut |c| ran.push(c.to_vec())), "a game with no launch line");
        assert!(!play_with(&h, 9, &mut |c| ran.push(c.to_vec())), "no such game");
        assert_eq!(ran, [vec!["neri-game", "run", "a"], vec!["steam", "steam://rungameid/9"]]);
    }

    #[test]
    fn the_grid_fills_the_row_evenly_and_keeps_two_by_three() {
        for w in [300, 568, 892, 1200] {
            let (cols, tw, ch) = grid_of(w);
            assert!(cols >= 1 && tw >= COVER_W.min(w), "{w}: {cols} {tw}");
            assert_eq!(ch, tw * 3 / 2);
            let used = cols * tw + (cols - 1) * GAP;
            assert!(w - used < cols, "{w}: the leftover is under one pixel per column ({used})");
            assert!(w - used >= 0);
        }
        // the width the keys use is the width the picture uses
        assert_eq!(content_w(false) - (SIZE.0 - EDGE - PAD - (2 * PAD + RAIL_W) - SCROLL_W), 0);
        assert!(content_w(true) < content_w(false));
    }

    #[test]
    fn initials_are_the_first_letters_of_two_words() {
        assert_eq!(initials("Alpha Beta Gamma"), "AB");
        assert_eq!(initials("tidebreak"), "T");
        assert_eq!(initials("  - Nine Fathoms"), "NF");
        assert_eq!(initials(""), "");
        assert_eq!(initials("éclair noir"), "ÉN");
    }

    #[test]
    fn art_is_the_same_for_a_name_rounded_and_the_size_asked_for() {
        let a = drawn_art("Lantern Keep", 124, 186, 12);
        let b = drawn_art("Lantern Keep", 124, 186, 12);
        assert_eq!(a.as_raw(), b.as_raw());
        assert_ne!(a.as_raw(), drawn_art("Tidebreak", 124, 186, 12).as_raw());
        assert_eq!((a.width(), a.height()), (124, 186));
        assert_eq!(a.get_pixel(0, 0).0[3], 0, "the corner is cut");
        assert_eq!(a.get_pixel(62, 93).0[3], 255, "the middle is solid");
        let src = image::RgbaImage::from_pixel(600, 900, image::Rgba([200, 30, 30, 255]));
        let c = from_cover(&src, 100, 100, 8);
        assert_eq!((c.width(), c.height()), (100, 100));
        assert_eq!(c.get_pixel(50, 50).0, [200, 30, 30, 255], "a wide crop of a tall cover keeps its colour");
        assert_eq!(c.get_pixel(0, 0).0[3], 0);
    }

    #[test]
    fn a_row_of_the_library_reads_with_and_without_what_a_launcher_does_not_say() {
        let rows: Vec<LibRow> = serde_json::from_str(r#"[{"id":"steam-480","name":"Spacewar","source":"steam","last":1749418900,"mins":83,"cover":"/c/a.jpg","launch":["steam","steam://rungameid/480"]},{"id":"x","name":"X","source":"native","launch":["gtk-launch","x"]}]"#).unwrap();
        assert_eq!((rows[0].last, rows[0].mins), (Some(1749418900), Some(83)));
        assert_eq!((rows[1].last, rows[1].mins, rows[1].cover.clone()), (None, None, None), "unknown stays unknown");
        assert_eq!(Src::of(&rows[0].source), Src::Steam);
        assert_eq!(Src::of("something-new"), Src::Added);
    }

    #[test]
    fn times_read_plainly() {
        crate::i18n::set("en");
        let now = 1_000_000_000;
        assert_eq!(ago(now, now - 60), "just now");
        assert_eq!(ago(now, now - 7200), "2 h ago");
        assert_eq!(ago(now, now - 3 * 86400), "3 d ago");
        assert_eq!(ago(now, now + 500), "just now", "a clock that is behind never gives a negative age");
        assert_eq!(played(45), "45 min");
        assert_eq!(played(125), "2 h 5 min");
        assert_eq!(played(3000), "50 h");
        crate::i18n::set("ru");
    }

    #[test]
    fn the_mock_has_what_the_pictures_need_and_nothing_else() {
        let mut st = State::new(crate::config::Settings::default(), Default::default());
        mock(&mut st, "detail");
        let h = &st.hub;
        assert_eq!(h.items.len(), 12);
        assert!(h.sel.is_some() && h.drawer);
        assert!(h.items.iter().any(|i| i.last.is_none() && i.mins.is_none()), "a game that no launcher says anything about");
        assert!(h.items.iter().any(|i| i.problem.is_some()));
        mock(&mut st, "empty");
        assert!(st.hub.items.is_empty() && st.hub.found.0.is_empty());
    }
}
