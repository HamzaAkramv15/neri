// The clipboard history window (CB-1..CB-6): its own surface (Modal::Clipboard), its own state, keys and drawing.
// Layout after the owner's design (a search field, a strip of filter tabs, rows with a kind tile, the text, "app · age" and a number
// badge, a line of key hints, a preview page), drawn with Neri's own box, icons, Theme colours and plain sans.
// What stays private: the content of an entry is read only to copy, preview or pin it, never logged; images live in memory only while
// the window is open; the notes (time, app) never hold content (clipwatch.rs).
// i18n: strings with values use tf!; the few Russian keys go through the translation table

use crate::app::{App, Msg, SKind, State};
use crate::clipkind::{classify, ClipKind};
use crate::config::{self, Settings};
use crate::font::PX;
use crate::gfx::{BoxStyle, Img, R};
use crate::ui::{Act, Cur, Field, Tone, Ui};
use calloop::channel::Sender;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

// the operations carried by Act::Clip(op, index)
pub const OP_ROW: u8 = 0;
pub const OP_TAB: u8 = 1;
pub const OP_PIN: u8 = 2;
pub const OP_DEL: u8 = 3;
pub const OP_CHECK: u8 = 4;
pub const OP_PREVIEW: u8 = 5;
pub const OP_BACK: u8 = 6;
pub const OP_COPY: u8 = 7;
pub const OP_PAUSE: u8 = 8;
pub const OP_WIPE: u8 = 9;
pub const OP_SETTINGS: u8 = 10;
pub const OP_BODY: u8 = 11;

const TILE: i32 = 32;
const SWATCH_MAX: usize = 9;
/// more thumbnails than this are not decoded per opening
const MAX_THUMBS: usize = 40;
/// the biggest side of a previewed image in memory
const PREVIEW_PX: u32 = 1600;
/// a text preview keeps this many characters
const PREVIEW_CHARS: usize = 20_000;

// ── helpers that do not touch the screen (also used by the old launcher tab through copies of their own) ─────────────────────

/// the row index (0..8) for the raw keysym of the digit keys 1..9, else None
pub fn digit_row(raw: u32) -> Option<usize> {
    (0x31..=0x39).contains(&raw).then(|| (raw - 0x31) as usize)
}

/// text for "paste as plain text": lossy UTF-8, no NULs, edges trimmed, line ends unified
pub fn plain_text(data: &[u8]) -> String {
    String::from_utf8_lossy(data).replace(['\r', '\0'], "").trim().to_string()
}

/// the folder of the pinned copies and of the notes: ours only (0700), the same folder the launcher tab always used
pub(crate) fn clip_dir() -> PathBuf {
    config::data_dir().join("neri-clip")
}

pub(crate) fn clip_dir_private() -> PathBuf {
    use std::os::unix::fs::DirBuilderExt;
    let d = clip_dir();
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&d);
    config::chmod(&d, 0o700);
    d
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct Pin {
    pub id: String,
    pub file: String,
    pub mime: String,
    pub image: bool,
    pub name: String,
    pub ts: i64,
    /// an image too big for cliphist (it drops anything over 5 MB): kept by us as a plain recent entry, not pinned
    #[serde(default)]
    pub big: bool,
}

/// save an image that cliphist cannot take (see clipwatch::CLIPHIST_MAX) as a recent entry of our own
pub fn keep_big_image(data: &[u8]) {
    let (mime, ext) = mime_of(data);
    if !mime.starts_with("image/") {
        return;
    }
    let id = format!("{:016x}", neri_px::fnv(neri_px::FNV0, data));
    let mut pins = load_pins();
    if pins.iter().any(|p| p.id == id) {
        return;
    }
    let file = format!("{id}.{ext}");
    config::put_bytes(clip_dir_private().join(&file), data, "a clipboard image");
    // SAFETY: time(NULL) writes nothing and cannot fail with a null pointer.
    let ts = unsafe { libc::time(std::ptr::null_mut()) } as i64;
    let name = crate::tf!("картинка {} МБ", "image {} MB", "imagem {} MB", data.len() / 1_000_000);
    pins.insert(0, Pin { id, file, mime: mime.into(), image: true, name, ts, big: true });
    let mut seen = 0;
    let mut drop_ids = vec![];
    for p in pins.iter().filter(|p| p.big) {
        seen += 1;
        if seen > crate::clipwatch::BIG_KEEP {
            drop_ids.push(p.id.clone());
        }
    }
    for id in &drop_ids {
        if let Some(p) = pins.iter().find(|p| p.id == *id) {
            config::rm_file(clip_dir().join(&p.file));
        }
    }
    pins.retain(|p| !drop_ids.contains(&p.id));
    save_pins(&pins);
}

fn load_pins() -> Vec<Pin> {
    std::fs::read_to_string(clip_dir().join("index.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_pins(p: &[Pin]) {
    let _ = config::write_state(&clip_dir_private().join("index.json"), &serde_json::to_string_pretty(p).unwrap_or_default(), "the clipboard index");
}

fn mime_of(d: &[u8]) -> (&'static str, &'static str) {
    if d.starts_with(b"\x89PNG") {
        ("image/png", "png")
    } else if d.starts_with(&[0xff, 0xd8, 0xff]) {
        ("image/jpeg", "jpg")
    } else if d.starts_with(b"GIF8") {
        ("image/gif", "gif")
    } else if d.len() > 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" {
        ("image/webp", "webp")
    } else {
        ("text/plain;charset=utf-8", "txt")
    }
}

fn cliphist(args: &[&str], input: &str) -> Vec<u8> {
    use std::io::Write;
    let Ok(mut c) = std::process::Command::new("cliphist").args(args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn() else { return vec![] };
    if let Some(mut i) = c.stdin.take() {
        let _ = i.write_all(input.as_bytes());
    }
    c.wait_with_output().map(|o| o.stdout).unwrap_or_default()
}

pub(crate) fn wl_copy(data: Vec<u8>, mime: &str) {
    use std::io::Write;
    if let Ok(mut c) = std::process::Command::new("setsid").args(["-f", "wl-copy", "--type", mime]).stdin(std::process::Stdio::piped()).spawn() {
        if let Some(mut i) = c.stdin.take() {
            let _ = i.write_all(&data);
        }
        let _ = c.wait();
    }
}

/// every word of the query is somewhere in the text (any order, any case); an empty query matches all
fn all_words(text: &str, q: &str) -> bool {
    let t = text.to_lowercase();
    q.split_whitespace().all(|w| t.contains(&w.to_lowercase()))
}

// ── the model ────────────────────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    All,
    Pinned,
    Text,
    Links,
    Code,
    Images,
}

impl Tab {
    fn label(self) -> String {
        match self {
            Tab::All => crate::tf!("все", "All", "Tudo"),
            Tab::Pinned => crate::tf!("закреплённые", "Pinned", "Fixados"),
            Tab::Text => crate::tf!("текст", "Text", "Texto"),
            Tab::Links => crate::tf!("ссылки", "Links", "Links"),
            Tab::Code => crate::tf!("код", "Code", "Código"),
            Tab::Images => crate::tf!("картинки", "Images", "Imagens"),
        }
    }
    fn takes(self, e: &Entry) -> bool {
        match self {
            Tab::All => true,
            Tab::Pinned => e.pinned,
            Tab::Text => matches!(e.kind, ClipKind::Text | ClipKind::Number | ClipKind::Email),
            Tab::Links => e.kind == ClipKind::Link,
            Tab::Code => e.kind == ClipKind::Code,
            Tab::Images => e.kind == ClipKind::Image,
        }
    }
}

/// the tabs the settings allow, in their fixed order ("All" is always there)
pub fn tabs(set: &Settings) -> Vec<Tab> {
    let mut v = vec![Tab::All];
    for (on, t) in [(set.clip_tab_pinned, Tab::Pinned), (set.clip_tab_text, Tab::Text), (set.clip_tab_links, Tab::Links), (set.clip_tab_code, Tab::Code), (set.clip_tab_images, Tab::Images)] {
        if on {
            v.push(t);
        }
    }
    v
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// "c:ID" for a history entry, "p:ID" for a pinned copy
    pub key: String,
    /// the cliphist line (history entries only)
    pub line: Option<String>,
    pub pinned: bool,
    pub text: String,
    pub kind: ClipKind,
    /// unix seconds, 0 = unknown
    pub ts: i64,
    /// app-id of the window that was focused when it was copied; empty = unknown (nothing is shown, never a guess)
    pub app: String,
}

pub struct Preview {
    pub key: String,
    pub text: Option<String>,
    pub img: Option<Img>,
    pub zoom: f32,
    pub pan: (i32, i32),
    pub scroll: usize,
    pub find: Field,
    pub finding: bool,
    pub kind: ClipKind,
    pub app: String,
}

#[derive(Default)]
pub struct ClipState {
    pub entries: Vec<Entry>,
    /// indexes into `entries` after the filter tab and the search
    pub shown: Vec<usize>,
    pub field: Field,
    pub tab: usize,
    pub cur: usize,
    pub scroll: usize,
    pub sel: HashSet<String>,
    pub loaded: bool,
    pub paused: bool,
    /// a first Del / "clear" press waiting for its second within three seconds
    pub confirm: Option<(u8, Instant)>,
    pub thumbs: HashMap<String, Option<Img>>,
    pub tgen: Arc<AtomicU64>,
    pub preview: Option<Preview>,
}

impl ClipState {
    fn tabs_now(&self, set: &Settings) -> Vec<Tab> {
        tabs(set)
    }

    /// rebuild `shown` from the entries, the tab and the query; the selection stays on the same entry when it is still there
    pub fn refilter(&mut self, set: &Settings) {
        let keep = self.cur_entry().map(|e| e.key.clone());
        let tabs = self.tabs_now(set);
        if self.tab >= tabs.len() {
            self.tab = 0;
        }
        let tab = tabs[self.tab];
        let q = self.field.text.trim().to_lowercase();
        self.shown = self.entries.iter().enumerate().filter(|(_, e)| tab.takes(e) && all_words(&e.text, &q)).map(|(i, _)| i).collect();
        self.cur = keep.and_then(|k| self.shown.iter().position(|&i| self.entries[i].key == k)).unwrap_or(0).min(self.shown.len().saturating_sub(1));
        self.scroll = self.scroll.min(self.shown.len().saturating_sub(1));
        self.keep_visible(set.clip_rows.max(1) as usize);
        self.sel.retain(|k| self.entries.iter().any(|e| e.key == *k));
    }

    pub fn cur_entry(&self) -> Option<&Entry> {
        self.shown.get(self.cur).and_then(|&i| self.entries.get(i))
    }

    pub fn keep_visible(&mut self, rows: usize) {
        if self.cur < self.scroll {
            self.scroll = self.cur;
        }
        if self.cur >= self.scroll + rows {
            self.scroll = self.cur + 1 - rows;
        }
    }

    fn move_cur(&mut self, d: i32, set: &Settings) {
        let n = self.shown.len();
        if n == 0 {
            return;
        }
        self.cur = (self.cur as i32 + d).clamp(0, n as i32 - 1) as usize;
        self.keep_visible(set.clip_rows.max(1) as usize);
    }
}

/// the entries: pinned copies first, then the history newest first, with the notes (time, app) of each
/// Ctrl+C on a picture in a file manager puts the file's PATH on the clipboard (text, not image data): such a line is an image of its own,
/// shown with its thumbnail, listed under Images and pasted as the picture. Only a path that exists and has a picture's extension counts.
pub fn image_file(text: &str) -> Option<PathBuf> {
    let t = text.trim();
    if t.is_empty() || t.contains('\n') || binary_label(t).is_some() {
        return None;
    }
    let raw = t.strip_prefix("file://").unwrap_or(t).as_bytes();
    let mut bytes = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let hex = (raw[i] == b'%' && i + 2 < raw.len()).then(|| std::str::from_utf8(&raw[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        match hex {
            Some(v) => {
                bytes.push(v);
                i += 3;
            }
            None => {
                bytes.push(raw[i]);
                i += 1;
            }
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    let path = match path.strip_prefix("~/") {
        Some(rest) => neri_px::paths::home().join(rest),
        None => PathBuf::from(&path),
    };
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    (path.is_absolute() && ["png", "jpg", "jpeg", "webp", "gif", "bmp", "avif", "tif", "tiff"].contains(&ext.as_str()) && path.is_file()).then_some(path)
}

pub fn build_entries(lines: &[String], pins: &[Pin], meta: &HashMap<String, (i64, String)>) -> Vec<Entry> {
    let mut out = vec![];
    for p in pins {
        let kind = if p.image { ClipKind::Image } else { classify(&p.name) };
        out.push(Entry { key: format!("p:{}", p.id), line: None, pinned: !p.big, text: p.name.clone(), kind, ts: p.ts, app: String::new() });
    }
    // big images are recent entries, not pins: they go right after the real pins, newest first
    out.sort_by_key(|e| (!e.pinned, if e.pinned { 0 } else { -e.ts }));
    let same = |n: &str| pins.iter().any(|p| p.name == n || (n.chars().count() > 40 && p.name.starts_with(&n.chars().take(40).collect::<String>())));
    for l in lines {
        let (id, prev) = l.split_once('\t').unwrap_or(("", l));
        let text = prev.split_whitespace().collect::<Vec<_>>().join(" ");
        if id.is_empty() || same(&text) {
            continue;
        }
        let kind = if image_file(&text).is_some() { ClipKind::Image } else { classify(&text) };
        let (ts, app) = meta.get(id).cloned().unwrap_or((0, String::new()));
        out.push(Entry { key: format!("c:{id}"), line: Some(l.clone()), pinned: false, text, kind, ts, app });
        if out.len() > 600 {
            break;
        }
    }
    out
}

/// "3m", "1h", "2d" (nothing when the time is not known)
pub fn age_text(ts: i64, now: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let s = (now - ts).max(0);
    match s {
        0..=44 => crate::tf!("сейчас", "now", "agora"),
        45..=3599 => crate::tf!("{}м", "{}m", "{}min", (s / 60).max(1)),
        3600..=86399 => crate::tf!("{}ч", "{}h", "{}h", s / 3600),
        _ => crate::tf!("{}д", "{}d", "{}d", s / 86400),
    }
}

/// the group of a row for the header above the list
fn group_label(e: &Entry, now: i64) -> String {
    if e.pinned {
        return crate::tf!("ЗАКРЕПЛЁННОЕ", "PINNED", "FIXADOS");
    }
    if e.ts <= 0 {
        return crate::tf!("ИСТОРИЯ", "HISTORY", "HISTÓRICO");
    }
    let day = |t: i64| {
        let tm = neri_px::time::local_tm(t);
        (tm.year, tm.mon, tm.day)
    };
    let (d, today) = (day(e.ts), day(now));
    if d == today {
        crate::tf!("СЕГОДНЯ", "TODAY", "HOJE")
    } else if day(now - 86400) == d {
        crate::tf!("ВЧЕРА", "YESTERDAY", "ONTEM")
    } else {
        crate::tf!("РАНЬШЕ", "EARLIER", "ANTES")
    }
}

/// a `#rgb`/`#rrggbb` text as a colour for the swatch
fn hex_colour(t: &str) -> Option<crate::gfx::C> {
    let h = t.trim().strip_prefix('#')?;
    let v = |s: &str| u32::from_str_radix(s, 16).ok();
    let (r, g, b) = match h.len() {
        3 | 4 => (v(&h[0..1])? * 17, v(&h[1..2])? * 17, v(&h[2..3])? * 17),
        6 | 8 => (v(&h[0..2])?, v(&h[2..4])?, v(&h[4..6])?),
        _ => return None,
    };
    Some(crate::gfx::C(0xff00_0000 | (r << 16) | (g << 8) | b))
}

// ── size and place ───────────────────────────────────────────────────────────────────────────────────────────────────────────

fn row_h(set: &Settings) -> i32 {
    if set.clip_compact {
        38
    } else {
        48
    }
}

struct Layout {
    head: R,
    field: R,
    tabs: R,
    ghead: R,
    list: R,
    foot: R,
    h: i32,
}

fn layout(set: &Settings, w: i32) -> Layout {
    let fx = 14;
    let head = R::new(1, 1, w - 2, 30);
    let field = R::new(fx, head.bottom() + 12, w - 28, 32);
    let tabs = R::new(fx, field.bottom() + 8, w - 28, 28);
    let ghead = R::new(fx, tabs.bottom() + 8, w - 28, 18);
    let list = R::new(fx, ghead.bottom() + 2, w - 28, set.clip_rows.max(1) * row_h(set));
    let foot_h = if set.clip_show_footer { 28 } else { 6 };
    let foot = R::new(fx, list.bottom() + 6, w - 28, foot_h);
    let h = foot.bottom() + 6;
    Layout { head, field, tabs, ghead, list, foot, h }
}

/// the size of the surface for the settings: the window plus the 8 pixels the plate draws its shadow in
pub fn size(set: &Settings) -> (i32, i32) {
    let w = set.clip_width;
    (w + 8, layout(set, w).h + 8)
}

/// Where the window opens. None = the usual place (centred): the setting is off, the compositor is too old to say where the pointer is
/// (`niri msg pointer-position` arrived with the rebased build), or the pointer is on another output than the one we open on.
/// `out_name`/`out` are the output's name and logical size, `win` the window size; the result is the window's top-left.
pub fn place_at_pointer(ptr: &(String, f64, f64), out_name: &str, out: (i32, i32), win: (i32, i32)) -> Option<(i32, i32)> {
    (ptr.0 == out_name).then(|| place_near(ptr.1, ptr.2, out, win))
}

/// where the pointer is now: (output name, x, y), None when the setting is off or the compositor cannot say
pub fn pointer_now(set: &Settings) -> Option<(String, f64, f64)> {
    if !set.clip_at_pointer {
        return None;
    }
    let raw = std::process::Command::new("niri").args(["msg", "--json", "pointer-position"]).output().ok().filter(|o| o.status.success())?;
    parse_pointer(&String::from_utf8_lossy(&raw.stdout))
}

/// `{"output":"eDP-1","x":749.2,"y":668.6}`
pub fn parse_pointer(json: &str) -> Option<(String, f64, f64)> {
    let v: serde_json::Value = serde_json::from_str(json.trim()).ok()?;
    Some((v.get("output")?.as_str()?.to_string(), v.get("x")?.as_f64()?, v.get("y")?.as_f64()?))
}

/// just below and right of the pointer; when that would run off the screen, to its left or up, and always at least 8 px inside
pub fn place_near(px: f64, py: f64, out: (i32, i32), win: (i32, i32)) -> (i32, i32) {
    const GAP: i32 = 10;
    const EDGE: i32 = 8;
    let (px, py) = (px.round() as i32, py.round() as i32);
    let mut x = px + GAP;
    if x + win.0 > out.0 - EDGE {
        x = px - GAP - win.0;
    }
    let mut y = py + GAP;
    if y + win.1 > out.1 - EDGE {
        y = out.1 - EDGE - win.1;
    }
    (x.clamp(EDGE, (out.0 - win.0 - EDGE).max(EDGE)), y.clamp(EDGE, (out.1 - win.1 - EDGE).max(EDGE)))
}

// ── drawing ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────

fn kind_icon(k: ClipKind) -> &'static str {
    match k {
        ClipKind::Text => "menu",
        ClipKind::Link => "net",
        ClipKind::Code => "term",
        ClipKind::Colour => "drop",
        ClipKind::Image => "image",
        ClipKind::Path => "folder",
        ClipKind::Number => "calc",
        ClipKind::Email => "send",
    }
}

/// the vector glyph of a kind in the Orbit look (the hybrid look keeps its pixel glyphs)
fn orbit_kind_icon(k: ClipKind) -> &'static str {
    match k {
        ClipKind::Text => "text",
        ClipKind::Link => "link",
        ClipKind::Code => "code",
        ClipKind::Colour => "palette",
        ClipKind::Image => "image",
        ClipKind::Path => "folder",
        ClipKind::Number => "calc",
        ClipKind::Email => "mail",
    }
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, _h: i32) {
    let t = ui.t;
    let set = &st.set;
    let c = &st.clip;
    let lay = layout(set, w - 8);
    let fr = R::new(0, 0, w - 8, lay.h);
    // the Orbit look draws the window with the shared kits; the other looks keep their drawing
    let orb = crate::orbitkit::on(st);
    let tk = crate::orbitkit::tok(ui, st);
    let c_ = tk.roles;
    if orb {
        let s = set;
        let own = crate::overrides::plate_own(s, s.clip_radius, s.clip_alpha, s.clip_border, s.clip_shadow, s.clip_blur, 0.35, -1, 8);
        crate::orbitkit::plate(ui, st, fr, neri_px::tokens::Plate::Popup, &own);
        ui.zone(fr, Act::Block, Cur::Default);
    } else if crate::bar::window_plate(ui, st, fr) {
        ui.zone(fr, Act::Block, Cur::Default);
    } else {
        ui.frame(fr, true);
    }
    let now = neri_px::time::unix_now() as i64;
    let orbit = crate::orbitkit::on(st);
    let wiping = c.confirm.is_some_and(|(k, t0)| k == OP_WIPE && t0.elapsed().as_secs() < 3);
    if orbit {
        orbit_head(ui, st, &lay, wiping);
    }
    // header: title, the count, buttons
    if !orbit {
        ui.header(lay.head, "", "история буфера", &c.shown.len().to_string());
    }
    let mut bx = lay.head.right() - 6;
    let mut btn = |ui: &mut Ui, label: &str, icon: &str, tone: Tone, sel: bool, act: Act| {
        let bw = if label.is_empty() { 22 } else { ui.f.width(PX, label) + 14 };
        bx -= bw;
        ui.button(R::new(bx, lay.head.y + 5, bw, 20), label, icon, tone, sel, true, act);
        bx -= 6;
    };
    if !orbit {
        btn(ui, "", "close", Tone::Danger, false, Act::CloseModal);
        btn(ui, "", "gear", Tone::Ghost, false, Act::Clip(OP_SETTINGS, 0));
        btn(ui, "", if c.paused { "play" } else { "pause" }, Tone::Ghost, c.paused, Act::Clip(OP_PAUSE, 0));
        btn(ui, "", "trash", Tone::Ghost, wiping, Act::Clip(OP_WIPE, 0));
    }

    if let Some(p) = &c.preview {
        draw_preview(ui, st, &lay, p);
        return;
    }
    if orbit {
        orbit_page(ui, st, &lay, now, wiping);
        return;
    }
    // search
    let hint = crate::tf!("ищи в истории…", "Search your clipboard…", "Busque no histórico…");
    if orb {
        crate::popkit::search(ui, st, lay.field, &c.field, &hint, "", Act::Block);
    } else {
        ui.field(lay.field, &c.field, &hint, true, false, Act::Block);
    }
    // filter tabs in one strip
    let tabs = tabs(set);
    let labels: Vec<String> = tabs.iter().map(|tb| tb.label()).collect();
    let need: Vec<i32> = labels.iter().map(|l| ui.f.width(PX, l) + 16).collect();
    let spare = (lay.tabs.w - 4 - need.iter().sum::<i32>()).max(0) / tabs.len() as i32;
    if orb {
        let counts: Vec<(String, String)> = tabs.iter().zip(&labels).map(|(tb, l)| (l.clone(), c.entries.iter().filter(|e| tb.takes(e)).count().to_string())).collect();
        crate::popkit::chips(ui, st, lay.tabs, &counts, c.tab, |i| Act::Clip(OP_TAB, i));
    } else {
        ui.cv.pxbox(lay.tabs, &BoxStyle::new(t.surface, t.border));
    }
    let mut tx = lay.tabs.x + 2;
    for (i, label) in labels.iter().enumerate().filter(|_| !orb) {
        let last = i + 1 == labels.len();
        let wd = if last { lay.tabs.right() - 2 - tx } else { need[i] + spare };
        let r = R::new(tx, lay.tabs.y + 2, wd, lay.tabs.h - 4);
        tx += wd;
        let on = i == c.tab;
        if on {
            ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, t.red).bevel(true));
        } else if ui.hover(r) {
            ui.cv.fill(r, t.surface_hi.alpha(0.5));
        }
        ui.zone(r, Act::Clip(OP_TAB, i), Cur::Pointer);
        ui.cv.text_center(ui.f, PX, r, label, if on { t.text_hi } else { t.text_dim });
    }
    // group header and count
    if let Some(e) = c.shown.get(c.scroll).and_then(|&i| c.entries.get(i)) {
        let ink = if orb { c_.text_sub } else { t.text_faint };
        ui.cv.text_in(ui.f, PX, lay.ghead, &group_label(e, now), ink);
        ui.cv.text_right(ui.f, PX, lay.ghead, &c.shown.len().to_string(), ink);
    }
    if c.paused {
        let msg = crate::tf!("на паузе", "paused", "em pausa");
        ui.cv.text_right(ui.f, PX, R::new(lay.ghead.x, lay.ghead.y, lay.ghead.w - 34, lay.ghead.h), &msg, t.warn);
    }
    // the list
    let rh = row_h(set);
    let rows = set.clip_rows.max(1) as usize;
    let scroll = c.scroll.min(c.shown.len().saturating_sub(rows));
    let q = c.field.text.trim().to_string();
    ui.cv.push_clip(lay.list);
    let ge = neri_px::motion::Group::Element;
    let fxm = crate::orbitkit::motion(st, "windows", ge);
    if orb {
        // the chosen row's plate glides between rows; the rows stagger in when the window opens (listfx)
        if c.cur >= scroll && c.cur <= scroll + rows && c.cur < c.shown.len() {
            let r = R::new(lay.list.x, lay.list.y + (c.cur - scroll) as i32 * rh, lay.list.w, rh);
            crate::popkit::chosen_glide(ui, st, 2, Some(R::new(r.x, r.y + 1, r.w, r.h - 2)), true);
        }
        crate::listfx::begin(crate::listfx::SLOT_CLIP);
    }
    for (vi, &ei) in c.shown.iter().enumerate().skip(scroll).take(rows + 1) {
        let Some(e) = c.entries.get(ei) else { continue };
        let r = R::new(lay.list.x, lay.list.y + (vi - scroll) as i32 * rh, lay.list.w, rh);
        // a row that starts below the list is clipped away completely: do not draw (or hit-test) it
        if r.y >= lay.list.bottom() {
            break;
        }
        let cur = vi == c.cur;
        let hov = ui.hover(r);
        let picked = c.sel.contains(&e.key);
        let was_op = ui.cv.opacity;
        if orb {
            ui.cv.opacity = was_op * crate::listfx::fade_row(crate::listfx::SLOT_CLIP, crate::listfx::key_of(&e.key), vi - scroll, &fxm, ge);
            crate::popkit::list_row(ui, st, R::new(r.x, r.y + 1, r.w, r.h - 2), picked && !cur, hov && !cur, false);
        } else if cur || hov || picked {
            ui.cv.pxbox(R::new(r.x, r.y, r.w, r.h - 2), &BoxStyle::new(if cur || picked { t.selection } else { t.surface_hi }, if cur { t.red } else { t.border }).bevel(cur));
        }
        ui.zone(r, Act::Clip(OP_ROW, vi), Cur::Pointer);
        let mut x = r.x + 8;
        let cy = r.y + (r.h - 2) / 2;
        if set.clip_kind_tiles {
            let tile = R::new(x, cy - TILE / 2, TILE, TILE);
            match (e.kind, c.thumbs.get(&e.key)) {
                (ClipKind::Image, Some(Some(img))) => {
                    if orb {
                        crate::popkit::fill(ui, R::new(tile.x - 1, tile.y - 1, TILE + 2, TILE + 2), tk.radii.sm.min(TILE / 2) + 1, tk.border.soft);
                        ui.cv.round_photo(tile, tk.radii.sm.min(TILE / 2), |cv| cv.blit(img, tile.x, tile.y));
                    } else {
                        ui.cv.fill(R::new(tile.x - 1, tile.y - 1, TILE + 2, TILE + 2), t.border);
                        ui.cv.blit(img, tile.x, tile.y);
                    }
                }
                (ClipKind::Colour, _) if hex_colour(&e.text).is_some() => {
                    if orb {
                        crate::popkit::fill(ui, tile, tk.radii.sm, hex_colour(&e.text).unwrap_or(t.surface));
                        crate::popkit::ring(ui, tile, tk.radii.sm, tk.border.glass);
                    } else {
                        ui.cv.pxbox(tile, &BoxStyle::new(hex_colour(&e.text).unwrap_or(t.surface), t.border));
                    }
                }
                _ if orb => {
                    let ink = match e.kind {
                        ClipKind::Link => c_.accent,
                        ClipKind::Code => c_.success,
                        _ => c_.text_sub,
                    };
                    crate::popkit::kind_tile(ui, st, tile, kind_vicon(e.kind), ink);
                }
                _ => {
                    ui.cv.pxbox(tile, &BoxStyle::new(t.surface, t.border));
                    let ic = match e.kind {
                        ClipKind::Link => t.red,
                        ClipKind::Code => t.ok,
                        _ => t.text_dim,
                    };
                    ui.cv.icon_in(kind_icon(e.kind), tile, 2, ic);
                }
            }
            x += TILE + 10;
        } else {
            x += 4;
        }
        let right_pad = 8 + if set.clip_show_badges && vi < SWATCH_MAX { 30 } else { 0 } + if !c.sel.is_empty() { 22 } else { 0 };
        let maxw = (r.right() - right_pad - x).max(10);
        // the first line: the content (an image has no text: its size line from cliphist)
        let first = if e.kind == ClipKind::Image {
            binary_label(&e.text).unwrap_or_else(|| ClipKind::Image.label())
        } else {
            e.text.clone()
        };
        let sub = sub_line(set, e, now);
        let two = !sub.is_empty();
        let line1 = R::new(x, if two { r.y + 4 } else { r.y }, maxw, if two { 20 } else { r.h - 2 });
        let nc = if orb { c_.text } else if cur { t.text_hi } else { t.text };
        for (a, z) in neri_px::matchx::spans(&first, &q) {
            let x0 = x + ui.f.width(PX, &first[..a]);
            let wd = ui.f.width(PX, &first[a..z]);
            if x0 + wd <= x + maxw {
                ui.cv.fill(R::new(x0, line1.y + 3, wd, line1.h - 6), if orb { c_.accent.alpha(0.28) } else { t.red.alpha(if cur { 0.45 } else { 0.30 }) });
            }
        }
        ui.cv.text_in(ui.f, PX, line1, &first, nc);
        if two {
            ui.cv.text_in(ui.f, PX, R::new(x, r.y + 4 + 20, maxw, 16), &sub, if orb { c_.text_sub } else if cur { t.text } else { t.text_dim });
        }
        // the right edge: badge, pin mark, check
        let mut rx = r.right() - 8;
        if set.clip_show_badges && vi < SWATCH_MAX {
            if orb {
                crate::popkit::keycap(ui, st, R::new(rx - 22, cy - crate::popkit::KEY_H / 2, 22, crate::popkit::KEY_H), &(vi + 1).to_string());
            } else {
                let b = R::new(rx - 22, cy - 10, 22, 20);
                ui.cv.pxbox(b, &BoxStyle::new(if cur { t.red } else { t.surface }, if cur { t.red } else { t.border }));
                ui.cv.text_center(ui.f, PX, b, &(vi + 1).to_string(), if cur { t.on_accent } else { t.text_dim });
            }
            rx -= 30;
        }
        if !c.sel.is_empty() {
            let b = R::new(rx - 14, cy - 7, 14, 14);
            if orb {
                crate::popkit::fill(ui, b, 7, if picked { c_.accent } else { tk.glass.card });
                crate::popkit::ring(ui, b, 7, if picked { c_.accent } else { tk.border.glass });
                if picked {
                    crate::popkit::icon_in(ui, "check", b, 10, tk.on_accent);
                }
            } else {
                ui.cv.pxbox(b, &BoxStyle::new(if picked { t.red } else { t.surface }, if picked { t.red } else { t.border }));
                if picked {
                    ui.cv.icon_in("check", b, 1, t.on_accent);
                }
            }
            ui.zone(R::new(b.x - 4, b.y - 4, b.w + 8, b.h + 8), Act::Clip(OP_CHECK, vi), Cur::Pointer);
            rx -= 22;
        }
        if e.pinned && !(cur || hov) {
            if orb {
                crate::popkit::icon_in(ui, "pin", R::new(rx - 14, cy - 7, 14, 14), 14, c_.accent);
            } else {
                ui.cv.icon("pin", rx - 14, cy - 7, 2, t.red);
            }
        }
        if (cur || hov) && orb {
            let hs = crate::orbitkit::HOLDER;
            crate::orbitkit::icon_button(ui, st, R::new(rx - hs, cy - hs / 2, hs, hs), "trash", Act::Clip(OP_DEL, vi), c_.text_sub, c_.error);
            crate::orbitkit::icon_button(ui, st, R::new(rx - 2 * hs - 2, cy - hs / 2, hs, hs), "pin", Act::Clip(OP_PIN, vi), if e.pinned { c_.accent } else { c_.text_sub }, c_.text);
        } else if cur || hov {
            ui.button(R::new(rx - 24, r.y + (r.h - 2 - 22) / 2, 24, 22), "", "trash", Tone::Ghost, false, true, Act::Clip(OP_DEL, vi));
            ui.button(R::new(rx - 52, r.y + (r.h - 2 - 22) / 2, 24, 22), "", "pin", Tone::Ghost, e.pinned, true, Act::Clip(OP_PIN, vi));
        }
        ui.cv.opacity = was_op;
    }
    if orb {
        crate::listfx::end(crate::listfx::SLOT_CLIP, &fxm, ge, &mut ui.anim);
    }
    ui.cv.pop_clip();
    if c.shown.is_empty() {
        let msg = if !c.loaded {
            crate::tf!("читаю историю…", "reading the history…", "lendo o histórico…")
        } else if !q.is_empty() {
            crate::tf!("в буфере такого нет", "nothing like that in the clipboard", "nada assim na área de transferência")
        } else if c.tab > 0 {
            crate::tf!("в этой вкладке пусто", "nothing in this tab", "nada nesta aba")
        } else {
            crate::tf!("буфер пуст", "the clipboard is empty", "a área de transferência está vazia")
        };
        let help = if q.is_empty() && c.tab == 0 && c.loaded { crate::tf!("скопируй что-нибудь — оно появится здесь", "copy something and it shows up here", "copie algo e aparece aqui") } else { String::new() };
        let faint = if orb { c_.text_sub } else { t.text_faint };
        ui.cv.text_center(ui.f, PX, R::new(lay.list.x, lay.list.y + 24, lay.list.w, 20), &msg, faint);
        if !help.is_empty() {
            ui.cv.text_center(ui.f, PX, R::new(lay.list.x, lay.list.y + 48, lay.list.w, 20), &help, faint);
        }
    }
    // key hints
    if set.clip_show_footer {
        let del_n = if c.sel.is_empty() { 1 } else { c.sel.len() };
        let hint = if c.confirm.is_some_and(|(k, t0)| k == OP_DEL && t0.elapsed().as_secs() < 3) {
            crate::tf!("Del ещё раз — удалить: {}", "Press Del again to delete {}", "Del de novo para apagar {}", del_n)
        } else if wiping {
            crate::tf!("нажми корзину ещё раз — стереть всё", "press the bin again to erase all", "toque na lixeira de novo para apagar tudo")
        } else {
            crate::tf!("Alt+1–9 копия · Пробел вид · Tab вкладки · ^P пин", "Alt+1-9 copy · Space preview · Tab tabs · ^P pin", "Alt+1-9 copiar · Espaço ver · Tab abas · ^P fixar")
        };
        ui.cv.text_in(ui.f, PX, lay.foot, &hint, if orb { c_.text_sub } else { t.text_faint });
    }
}

/// the line glyph of a kind in the Orbit look
fn kind_vicon(k: ClipKind) -> &'static str {
    match k {
        ClipKind::Text => "text",
        ClipKind::Link => "link",
        ClipKind::Code => "code",
        ClipKind::Colour => "drop",
        ClipKind::Image => "image",
        ClipKind::Path => "folder",
        ClipKind::Number => "calc",
        ClipKind::Email => "mail",
    }
}

/// the Orbit header: a tile with the clipboard glyph, the title, the count as a soft chip, and the round icon buttons on the right
fn orbit_head(ui: &mut Ui, st: &State, lay: &Layout, wiping: bool) {
    use crate::orbitkit::{body, caption, icon_button, BTN};
    let t = crate::popkit::tokens(ui, &st.set);
    let c = t.roles;
    let h = lay.head;
    let tile = R::new(h.x + 13, h.y + (h.h - 24) / 2, 24, 24);
    crate::popkit::fill(ui, tile, t.radii.sm.min(12), t.tile_on_fill);
    crate::popkit::ring(ui, tile, t.radii.sm.min(12), t.tile_on_border);
    crate::popkit::icon_in(ui, "clipboard", tile, 14, c.accent);
    let tx = tile.right() + 10;
    let title = crate::tf!("Буфер обмена", "Clipboard", "Área de transferência");
    let wd = ui.text_in(body(), R::new(tx, h.y, 160, h.h), &title, c.text);
    let n = st.clip.shown.len().to_string();
    let cw = ui.f.width(caption(), &n) + 14;
    let chip = R::new(tx + wd + 8, h.y + (h.h - 18) / 2, cw, 18);
    crate::popkit::fill(ui, chip, 9, t.glass.card);
    ui.cv.text_center(ui.f, caption(), chip, &n, c.text_sub);
    let mut bx = h.right() - 8 - BTN;
    let y = h.y + (h.h - BTN) / 2;
    let paused = st.clip.paused;
    for (icon, act, on) in [
        ("close", Act::CloseModal, false),
        ("gear", Act::Clip(OP_SETTINGS, 0), false),
        (if paused { "play" } else { "pause" }, Act::Clip(OP_PAUSE, 0), paused),
        ("trash", Act::Clip(OP_WIPE, 0), wiping),
    ] {
        let ink = if on { c.accent } else { c.text_sub };
        icon_button(ui, st, R::new(bx, y, BTN, BTN), icon, act, ink, c.text);
        bx -= BTN + 2;
    }
}

/// the Orbit page: tabs as one soft strip with a raised pill, a quiet group caption, calm rows (a rounded kind tile, the text, "app · age",
/// a small key cap), the selected row outlined in the accent, key hints as key caps
fn orbit_page(ui: &mut Ui, st: &State, lay: &Layout, now: i64, wiping: bool) {
    use crate::orbitkit::{body, caption, icon_button, small, BTN};
    let t = crate::popkit::tokens(ui, &st.set);
    let (r0, set, c) = (t.roles, &st.set, &st.clip);
    let hint = crate::tf!("ищи в истории…", "Search your clipboard…", "Busque no histórico…");
    ui.field(lay.field, &c.field, &hint, true, false, Act::Block);
    // tabs
    let tabs = tabs(set);
    let labels: Vec<String> = tabs.iter().map(|tb| tb.label()).collect();
    let need: Vec<i32> = labels.iter().map(|l| ui.f.width(small(), l) + 18).collect();
    let spare = (lay.tabs.w - 6 - need.iter().sum::<i32>()).max(0) / tabs.len() as i32;
    crate::popkit::fill(ui, lay.tabs, lay.tabs.h / 2, t.glass.card);
    let mut tx = lay.tabs.x + 3;
    for (i, label) in labels.iter().enumerate() {
        let last = i + 1 == labels.len();
        let wd = if last { lay.tabs.right() - 3 - tx } else { need[i] + spare };
        let r = R::new(tx, lay.tabs.y + 3, wd, lay.tabs.h - 6);
        tx += wd;
        let on = i == c.tab;
        if on {
            crate::popkit::fill(ui, r, r.h / 2, t.tile_on_fill);
            crate::popkit::ring(ui, r, r.h / 2, t.tile_on_border);
        } else if ui.hover(r) {
            crate::popkit::fill(ui, r, r.h / 2, t.glass.card_hover);
        }
        ui.zone(r, Act::Clip(OP_TAB, i), Cur::Pointer);
        ui.cv.text_center(ui.f, small(), r, label, if on { t.accent_ink } else { r0.text_sub });
    }
    // group caption + count
    if let Some(e) = c.shown.get(c.scroll).and_then(|&i| c.entries.get(i)) {
        let up = group_label(e, now).to_uppercase();
        ui.cv.text_in(ui.f, caption(), lay.ghead, &up, r0.text_sub);
        // the count leaves room for the «paused» word whatever its language (Arabic is wider than the 52 px of the short ones)
        let hold = if c.paused { ui.f.width(caption(), &crate::tf!("на паузе", "paused", "em pausa")) + 12 } else { 0 };
        ui.cv.text_right(ui.f, caption(), R::new(lay.ghead.x, lay.ghead.y, lay.ghead.w - hold, lay.ghead.h), &c.shown.len().to_string(), r0.text_sub);
    }
    if c.paused {
        let msg = crate::tf!("на паузе", "paused", "em pausa");
        ui.cv.text_right(ui.f, caption(), lay.ghead, &msg, ui.t.warn);
    }
    // rows
    let rh = row_h(set);
    let rows = set.clip_rows.max(1) as usize;
    let scroll = c.scroll.min(c.shown.len().saturating_sub(rows));
    let q = c.field.text.trim().to_string();
    let now_ts = now;
    ui.cv.push_clip(lay.list);
    let ge = neri_px::motion::Group::Element;
    let fxm = crate::orbitkit::motion(st, "windows", ge);
    // the chosen row's plate glides between rows (the measured hover token); the rows stagger in when the window opens (listfx)
    if c.cur >= scroll && c.cur <= scroll + rows && c.cur < c.shown.len() {
        let r = R::new(lay.list.x, lay.list.y + (c.cur - scroll) as i32 * rh, lay.list.w, rh);
        let (y, run) = neri_px::motion::follow_ms((crate::listfx::ns::LIST + 2, 0), (r.y + 1) as f32, crate::panel_look::fill_ms(st));
        ui.anim |= run;
        let card = R::new(r.x, y.round() as i32, r.w, r.h - 2);
        let rad = t.radii.md.min(card.h / 2);
        crate::listfx::begin(crate::listfx::SLOT_CLIP);
        let was_op = ui.cv.opacity;
        let ke = c
            .shown
            .get(c.cur)
            .and_then(|&i| c.entries.get(i))
            .map_or(0, |e| crate::listfx::key_of(&e.key));
        ui.cv.opacity = was_op
            * crate::listfx::fade_peek(crate::listfx::SLOT_CLIP, ke, c.cur - scroll, &fxm, ge);
        crate::popkit::fill(ui, card, rad, t.tile_on_fill);
        crate::popkit::ring(ui, card, rad, t.tile_on_border);
        ui.cv.opacity = was_op;
    } else {
        crate::listfx::begin(crate::listfx::SLOT_CLIP);
    }
    for (vi, &ei) in c.shown.iter().enumerate().skip(scroll).take(rows + 1) {
        let Some(e) = c.entries.get(ei) else { continue };
        let r = R::new(lay.list.x, lay.list.y + (vi - scroll) as i32 * rh, lay.list.w, rh);
        if r.y >= lay.list.bottom() {
            break;
        }
        let cur = vi == c.cur;
        let hov = ui.hover(r);
        let picked = c.sel.contains(&e.key);
        let card = R::new(r.x, r.y + 1, r.w, r.h - 2);
        let rad = t.radii.md.min(card.h / 2);
        let was_op = ui.cv.opacity;
        ui.cv.opacity = was_op * crate::listfx::fade_row(crate::listfx::SLOT_CLIP, crate::listfx::key_of(&e.key), vi - scroll, &fxm, ge);
        if picked && !cur {
            crate::popkit::fill(ui, card, rad, t.tile_on_fill);
            crate::popkit::ring(ui, card, rad, t.tile_on_border);
        } else if hov && !cur {
            crate::popkit::fill(ui, card, rad, t.glass.card_hover);
        }
        ui.zone(r, Act::Clip(OP_ROW, vi), Cur::Pointer);
        let mut x = r.x + 10;
        let cy = r.y + r.h / 2;
        if set.clip_kind_tiles {
            let tile = R::new(x, cy - TILE / 2, TILE, TILE);
            let trad = t.radii.sm.min(TILE / 2);
            match (e.kind, c.thumbs.get(&e.key)) {
                (ClipKind::Image, Some(Some(img))) => {
                    crate::popkit::fill(ui, R::new(tile.x - 1, tile.y - 1, TILE + 2, TILE + 2), trad, t.border.soft);
                    // the picture ends in the same arc as the colour tile next to it (it was a square on a round tile)
                    ui.cv.round_photo(tile, trad, |cv| cv.blit(img, tile.x, tile.y));
                }
                (ClipKind::Colour, _) if hex_colour(&e.text).is_some() => {
                    crate::popkit::fill(ui, tile, trad, hex_colour(&e.text).unwrap_or(t.glass.card));
                    crate::popkit::ring(ui, tile, trad, t.border.soft);
                }
                _ => {
                    crate::popkit::fill(ui, tile, trad, t.glass.card);
                    crate::popkit::ring(ui, tile, trad, t.border.soft);
                    let ic = match e.kind {
                        ClipKind::Link => r0.accent,
                        ClipKind::Code => ui.t.ok,
                        _ => r0.text_sub,
                    };
                    crate::popkit::icon_in(ui, orbit_kind_icon(e.kind), tile, 16, ic);
                }
            }
            x += TILE + 12;
        } else {
            x += 4;
        }
        let right_pad = 10 + if set.clip_show_badges && vi < SWATCH_MAX { 30 } else { 0 } + if !c.sel.is_empty() { 24 } else { 0 } + if cur || hov { 64 } else { 0 };
        let maxw = (r.right() - right_pad - x).max(10);
        let first = if e.kind == ClipKind::Image { binary_label(&e.text).unwrap_or_else(|| ClipKind::Image.label()) } else { e.text.clone() };
        let sub = sub_line(set, e, now_ts);
        let two = !sub.is_empty();
        let line1 = R::new(x, if two { r.y + 6 } else { r.y }, maxw, if two { 20 } else { r.h });
        let shown = ui.f.elide(body(), &first, maxw);
        for (a, z) in neri_px::matchx::spans(&shown, &q) {
            let x0 = x + ui.f.width(body(), &shown[..a]);
            let wd = ui.f.width(body(), &shown[a..z]);
            if x0 + wd <= x + maxw {
                crate::popkit::fill(ui, R::new(x0, line1.y + 3, wd, line1.h - 6), 3, r0.accent.alpha(0.28));
            }
        }
        ui.cv.text_in(ui.f, body(), line1, &shown, r0.text);
        if two {
            let s2 = ui.f.elide(small(), &sub, maxw);
            ui.cv.text_in(ui.f, small(), R::new(x, r.y + 6 + 20, maxw, 16), &s2, r0.text_sub);
        }
        // the right edge: key cap, check, hover buttons
        let mut rx = r.right() - 10;
        if set.clip_show_badges && vi < SWATCH_MAX {
            let b = R::new(rx - 22, cy - 11, 22, 22);
            crate::popkit::fill(ui, b, 7, if cur { t.accent_hover } else { t.glass.card });
            if !cur {
                crate::popkit::ring(ui, b, 7, t.border.soft);
            }
            ui.cv.text_center(ui.f, caption(), b, &(vi + 1).to_string(), if cur { t.on_accent } else { r0.text_sub });
            rx -= 30;
        }
        if !c.sel.is_empty() {
            let b = R::new(rx - 16, cy - 8, 16, 16);
            crate::popkit::fill(ui, b, 5, if picked { r0.accent } else { t.glass.card });
            if !picked {
                crate::popkit::ring(ui, b, 5, t.border.glass);
            } else {
                crate::popkit::icon_in(ui, "check", b, 12, t.on_accent);
            }
            ui.zone(R::new(b.x - 4, b.y - 4, b.w + 8, b.h + 8), Act::Clip(OP_CHECK, vi), Cur::Pointer);
            rx -= 24;
        }
        if cur || hov {
            let by = cy - BTN / 2;
            icon_button(ui, st, R::new(rx - BTN, by, BTN, BTN), "trash", Act::Clip(OP_DEL, vi), r0.text_sub, r0.text);
            icon_button(ui, st, R::new(rx - 2 * BTN - 2, by, BTN, BTN), "pin", Act::Clip(OP_PIN, vi), if e.pinned { r0.accent } else { r0.text_sub }, r0.text);
        } else if e.pinned {
            crate::popkit::icon_in(ui, "pin", R::new(rx - 20, cy - 10, 20, 20), 14, r0.accent);
        }
        ui.cv.opacity = was_op;
    }
    crate::listfx::end(crate::listfx::SLOT_CLIP, &fxm, ge, &mut ui.anim);
    ui.cv.pop_clip();
    if c.shown.is_empty() {
        let msg = if !c.loaded {
            crate::tf!("читаю историю…", "reading the history…", "lendo o histórico…")
        } else if !q.is_empty() {
            crate::tf!("в буфере такого нет", "nothing like that in the clipboard", "nada assim na área de transferência")
        } else if c.tab > 0 {
            crate::tf!("в этой вкладке пусто", "nothing in this tab", "nada nesta aba")
        } else {
            crate::tf!("буфер пуст", "the clipboard is empty", "a área de transferência está vazia")
        };
        ui.cv.text_center(ui.f, body(), R::new(lay.list.x, lay.list.y + 24, lay.list.w, 22), &msg, r0.text_sub);
        if q.is_empty() && c.tab == 0 && c.loaded {
            let help = crate::tf!("скопируй что-нибудь — оно появится здесь", "copy something and it shows up here", "copie algo e aparece aqui");
            ui.cv.text_center(ui.f, small(), R::new(lay.list.x, lay.list.y + 50, lay.list.w, 20), &help, r0.text_sub);
        }
    }
    // key hints as key caps
    if set.clip_show_footer {
        let del_n = if c.sel.is_empty() { 1 } else { c.sel.len() };
        if c.confirm.is_some_and(|(k, t0)| k == OP_DEL && t0.elapsed().as_secs() < 3) {
            let m = crate::tf!("Del ещё раз — удалить: {}", "Press Del again to delete {}", "Del de novo para apagar {}", del_n);
            ui.cv.text_in(ui.f, small(), lay.foot, &m, ui.t.warn);
        } else if wiping {
            let m = crate::tf!("нажми корзину ещё раз — стереть всё", "press the bin again to erase all", "toque na lixeira de novo para apagar tudo");
            ui.cv.text_in(ui.f, small(), lay.foot, &m, ui.t.warn);
        } else {
            let hints: [(&str, String); 4] = [
                ("Alt+1–9", crate::tf!("копия", "copy", "copiar")),
                ("Space", crate::tf!("вид", "preview", "ver")),
                ("Tab", crate::tf!("вкладки", "tabs", "abas")),
                ("^P", crate::tf!("пин", "pin", "fixar")),
            ];
            let mut x = lay.foot.x;
            let cy = lay.foot.y + lay.foot.h / 2;
            for (k, label) in hints.iter() {
                let kw = ui.f.width(caption(), k) + 12;
                let kr = R::new(x, cy - 10, kw, 20);
                crate::popkit::fill(ui, kr, 6, t.glass.card);
                crate::popkit::ring(ui, kr, 6, t.border.soft);
                ui.cv.text_center(ui.f, caption(), kr, k, r0.text_sub);
                x += kw + 6;
                let lw = ui.f.width(small(), label);
                ui.cv.text_in(ui.f, small(), R::new(x, cy - 10, lw + 2, 20), label, r0.text_sub);
                x += lw + 14;
            }
        }
    }
}

fn sub_line(set: &Settings, e: &Entry, now: i64) -> String {
    let mut parts: Vec<String> = vec![];
    if set.clip_show_source && !e.app.is_empty() {
        parts.push(app_name(&e.app));
    }
    if set.clip_show_age {
        let a = age_text(e.ts, now);
        if !a.is_empty() {
            parts.push(a);
        }
    }
    if parts.is_empty() && e.kind != ClipKind::Text && e.kind != ClipKind::Image {
        parts.push(e.kind.label());
    }
    parts.join(" · ")
}

/// a readable name from an app-id: "org.mozilla.firefox" -> "firefox"
fn app_name(id: &str) -> String {
    let last = id.rsplit('.').next().unwrap_or(id);
    let last = if last.is_empty() { id } else { last };
    let mut c = last.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// «[[ binary data 23 KiB png 1920x1080 ]]» → «png 1920x1080 · 23 KiB»
fn binary_label(name: &str) -> Option<String> {
    let inner = name.trim().strip_prefix("[[ binary data")?.strip_suffix("]]")?.trim();
    let mut it = inner.split_whitespace();
    let size = format!("{} {}", it.next()?, it.next()?);
    let rest = it.collect::<Vec<_>>().join(" ");
    Some(if rest.is_empty() { size } else { format!("{rest} · {size}") })
}

/// greedy wrap of a text into lines no wider than `w` pixels
fn wrap_lines(ui: &mut Ui, text: &str, w: i32) -> Vec<String> {
    let mut out = vec![];
    for para in text.lines() {
        if para.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut cur = String::new();
        for word in para.split_inclusive(' ') {
            if !cur.is_empty() && ui.f.width(PX, &format!("{cur}{word}")) > w {
                out.push(std::mem::take(&mut cur));
            }
            // a word wider than the line breaks by characters
            for ch in word.chars() {
                if ui.f.width(PX, &format!("{cur}{ch}")) > w && !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                cur.push(ch);
            }
        }
        out.push(cur);
    }
    out
}

fn draw_preview(ui: &mut Ui, st: &State, lay: &Layout, p: &Preview) {
    let t = ui.t;
    let c = &st.clip;
    let top = lay.field.y;
    // the back arrow, the kind and the source; the copy button at the right
    let back = R::new(lay.field.x, top, 28, 26);
    ui.button(back, "", "left", Tone::Plain, false, true, Act::Clip(OP_BACK, 0));
    let mut title = p.kind.label();
    if !p.app.is_empty() {
        title = format!("{title} · {}", app_name(&p.app));
    }
    let cw = ui.f.width(PX, &crate::tf!("копировать", "Copy", "Copiar")) + 24;
    ui.cv.text_in(ui.f, PX, R::new(back.right() + 10, top, lay.field.w - 28 - cw - 20, 26), &title, t.text);
    ui.button(R::new(lay.field.right() - cw, top, cw, 26), &crate::tf!("копировать", "Copy", "Copiar"), "copy", Tone::Primary, false, true, Act::Clip(OP_COPY, 0));
    let body = R::new(lay.field.x, top + 34, lay.field.w, lay.foot.y - top - 34 - 32);
    ui.cv.pxbox(body, &BoxStyle::new(t.code_bg, t.border));
    let inner = R::new(body.x + 8, body.y + 6, body.w - 16, body.h - 12);
    ui.zone(body, Act::Clip(OP_BODY, 0), Cur::Default);
    ui.cv.push_clip(inner);
    if let Some(img) = &p.img {
        // fit, then the zoom factor; the pan moves it
        let fit = (inner.w as f32 / img.w as f32).min(inner.h as f32 / img.h as f32).min(1.0);
        let k = fit * p.zoom;
        let (dw, dh) = (((img.w as f32 * k) as i32).max(1), ((img.h as f32 * k) as i32).max(1));
        let r = R::new(inner.x + (inner.w - dw) / 2 + p.pan.0, inner.y + (inner.h - dh) / 2 + p.pan.1, dw, dh);
        ui.cv.image_scaled(img, r, 1.0);
    } else if let Some(text) = &p.text {
        let q = p.find.text.trim().to_string();
        let lines = wrap_lines(ui, text, inner.w);
        let lh = ui.f.line(PX) + 2;
        let rows = (inner.h / lh).max(1) as usize;
        for (i, l) in lines.iter().enumerate().skip(p.scroll).take(rows) {
            let y = inner.y + (i - p.scroll) as i32 * lh;
            if !q.is_empty() {
                for (a, z) in neri_px::matchx::spans(l, &q) {
                    let x0 = inner.x + ui.f.width(PX, &l[..a]);
                    ui.cv.fill(R::new(x0, y, ui.f.width(PX, &l[a..z]), lh), t.red.alpha(0.40));
                }
            }
            ui.cv.text_in(ui.f, PX, R::new(inner.x, y, inner.w, lh), l, t.text);
        }
    } else {
        ui.cv.text_center(ui.f, PX, inner, &crate::tf!("загружаю…", "loading…", "carregando…"), t.text_faint);
    }
    ui.cv.pop_clip();
    // the find field (text) or the zoom (image) and the key hints
    if p.text.is_some() {
        let ph = crate::tf!("найти в тексте (/)", "find in text (/)", "buscar no texto (/)");
        ui.field(R::new(lay.foot.x, lay.foot.y - 30, lay.foot.w, 26), &p.find, &ph, p.finding, false, Act::Block);
    } else if p.img.is_some() {
        let zt = format!("{}%", (p.zoom * 100.0).round() as i32);
        ui.cv.text_right(ui.f, PX, R::new(lay.foot.x, lay.foot.y - 30, lay.foot.w, 26), &zt, t.text_faint);
    }
    if st.set.clip_show_footer {
        let hint = if p.img.is_some() { crate::tf!("Пробел закрыть · Enter копировать · колесо — масштаб", "Space close · Enter copy · Scroll = zoom", "Espaço fecha · Enter copia · roda = zoom") } else { crate::tf!("Пробел закрыть · Enter копировать · / найти", "Space close · Enter copy · / find", "Espaço fecha · Enter copia · / buscar") };
        ui.cv.text_in(ui.f, PX, lay.foot, &hint, t.text_faint);
    }
    let _ = c;
}

// ── the App side: opening, messages, keys, clicks ────────────────────────────────────────────────────────────────────────────

fn load_list(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let o = std::process::Command::new("cliphist").arg("list").output();
        let lines = o.map(|o| String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default();
        let _ = tx.send(Msg::CList(lines));
    });
}

/// thumbnails of the images in the list (one thread, newest first); memory only
fn thumbs_start(st: &mut ClipState, tx: Sender<Msg>) {
    let jobs: Vec<(String, Option<String>, Option<PathBuf>)> = st
        .entries
        .iter()
        .filter(|e| e.kind == ClipKind::Image && !st.thumbs.contains_key(&e.key))
        .take(MAX_THUMBS)
        .map(|e| {
            let file = e.key.strip_prefix("p:").and_then(|id| load_pins().into_iter().find(|p| p.id == id)).map(|p| clip_dir().join(p.file));
            match image_file(&e.text) {
                Some(f) => (e.key.clone(), None, Some(f)),
                None => (e.key.clone(), e.line.clone(), file),
            }
        })
        .collect();
    if jobs.is_empty() {
        return;
    }
    let my = st.tgen.fetch_add(1, Ordering::Relaxed) + 1;
    let gen = st.tgen.clone();
    let _ = std::thread::Builder::new().name("clip-thumbs".into()).spawn(move || {
        for (k, line, file) in jobs {
            if gen.load(Ordering::Relaxed) != my {
                break;
            }
            let data = match (&line, &file) {
                (Some(l), _) => cliphist(&["decode"], l),
                (_, Some(p)) => neri_px::paths::read_capped(p, crate::icons::MAX_FILE).unwrap_or_default(),
                _ => vec![],
            };
            let img = mime_of(&data).0.starts_with("image/").then(|| crate::icons::decode(&data, crate::icons::MAX_DECODE)).flatten().map(|d| {
                let (x, y, cw, ch) = crate::wall::cover_rect(d.width(), d.height(), TILE as u32, TILE as u32);
                crate::icons::from_rgba(&d.crop_imm(x, y, cw, ch).thumbnail_exact(TILE as u32, TILE as u32).to_rgba8())
            });
            drop(data);
            if tx.send(Msg::CImg(k, img, false)).is_err() {
                break;
            }
        }
        neri_px::trim_heap();
    });
}

impl App {
    pub fn clip_open(&mut self) {
        let c = &mut self.st.clip;
        c.field.clear();
        c.tab = 0;
        c.cur = 0;
        c.scroll = 0;
        c.sel.clear();
        c.confirm = None;
        c.preview = None;
        c.loaded = false;
        c.entries.clear();
        c.shown.clear();
        c.paused = crate::clipwatch::paused();
        // a window opened while the watchers are down brings them back at once
        std::thread::spawn(|| {
            crate::clipwatch::ensure();
        });
        load_list(self.tx.clone());
    }

    pub fn clip_free(&mut self) {
        let c = &mut self.st.clip;
        c.tgen.fetch_add(1, Ordering::Relaxed);
        c.thumbs = HashMap::new();
        c.preview = None;
        c.entries.clear();
        c.shown.clear();
        c.sel.clear();
        c.loaded = false;
    }

    pub fn clip_list(&mut self, lines: Vec<String>) {
        if self.st.modal != Some(crate::app::Modal::Clipboard) {
            return;
        }
        let meta = crate::clipwatch::read_meta();
        let pins = load_pins();
        let c = &mut self.st.clip;
        c.entries = build_entries(&lines, &pins, &meta);
        c.loaded = true;
        let set = self.st.set.clone();
        self.st.clip.refilter(&set);
        thumbs_start(&mut self.st.clip, self.tx.clone());
        self.dirty(&SKind::Modal);
    }

    pub fn clip_img(&mut self, key: String, img: Option<Img>, full: bool) {
        if self.st.modal != Some(crate::app::Modal::Clipboard) {
            return;
        }
        if full {
            if let Some(p) = self.st.clip.preview.as_mut().filter(|p| p.key == key) {
                p.img = img;
            }
        } else {
            self.st.clip.thumbs.insert(key, img);
        }
        self.dirty(&SKind::Modal);
    }

    /// the data of an entry (a history line or a pinned copy)
    fn clip_data(e: &Entry) -> Vec<u8> {
        if let Some(f) = e.line.as_ref().and(image_file(&e.text)) {
            return neri_px::paths::read_capped(&f, crate::icons::MAX_FILE).unwrap_or_default();
        }
        match (&e.line, e.key.strip_prefix("p:")) {
            (Some(l), _) => cliphist(&["decode"], l),
            (_, Some(id)) => load_pins().into_iter().find(|p| p.id == id).and_then(|p| std::fs::read(clip_dir().join(p.file)).ok()).unwrap_or_default(),
            _ => vec![],
        }
    }

    /// copy the entry to the clipboard (plain: as trimmed text)
    fn clip_copy(&mut self, vi: usize, plain: bool) {
        let Some(e) = self.st.clip.shown.get(vi).and_then(|&i| self.st.clip.entries.get(i)).cloned() else { return };
        std::thread::spawn(move || {
            let data = App::clip_data(&e);
            let (mime, _) = mime_of(&data);
            if mime.starts_with("image/") || !plain {
                wl_copy(data, mime);
            } else {
                wl_copy(plain_text(&data).into_bytes(), "text/plain;charset=utf-8");
            }
        });
        self.close_modal();
        // never the text itself: an entry can be a password the privacy rules keep off the screen
        self.copied_note(&crate::tf!("из истории буфера", "from the clipboard history", "do histórico da área de transferência"));
    }

    fn clip_toggle_pin(&mut self, vi: usize) {
        let Some(e) = self.st.clip.shown.get(vi).and_then(|&i| self.st.clip.entries.get(i)).cloned() else { return };
        let mut pins = load_pins();
        if let Some(id) = e.key.strip_prefix("p:") {
            if let Some(p) = pins.iter_mut().find(|p| p.id == id && p.big) {
                p.big = false; // pinning a big recent image keeps it for good
            } else {
                if let Some(p) = pins.iter().find(|p| p.id == id) {
                    config::rm_file(clip_dir().join(&p.file));
                }
                pins.retain(|p| p.id != id);
            }
        } else {
            let data = App::clip_data(&e);
            if data.is_empty() {
                return;
            }
            let id = format!("{:016x}", neri_px::fnv(neri_px::FNV0, &data));
            if pins.iter().any(|p| p.id == id) {
                return;
            }
            let (mime, ext) = mime_of(&data);
            let file = format!("{id}.{ext}");
            config::put_bytes(clip_dir_private().join(&file), &data, "a clipboard entry");
            let name = if ext == "txt" { String::from_utf8_lossy(&data).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect() } else { e.text.clone() };
            // SAFETY: time(NULL) writes nothing and cannot fail with a null pointer.
            let ts = unsafe { libc::time(std::ptr::null_mut()) } as i64;
            pins.insert(0, Pin { id, file, mime: mime.into(), image: ext != "txt", name, ts, big: false });
        }
        save_pins(&pins);
        self.clip_reload();
    }

    fn clip_reload(&mut self) {
        let meta = crate::clipwatch::read_meta();
        let pins = load_pins();
        let lines: Vec<String> = self.st.clip.entries.iter().filter_map(|e| e.line.clone()).collect();
        self.st.clip.entries = build_entries(&lines, &pins, &meta);
        let set = self.st.set.clone();
        self.st.clip.refilter(&set);
        thumbs_start(&mut self.st.clip, self.tx.clone());
        self.dirty(&SKind::Modal);
    }

    /// delete the selected entries, or the one under the cursor; the first press only asks
    fn clip_delete(&mut self) {
        let c = &mut self.st.clip;
        if !c.confirm.is_some_and(|(k, t0)| k == OP_DEL && t0.elapsed().as_secs() < 3) {
            c.confirm = Some((OP_DEL, Instant::now()));
            self.dirty(&SKind::Modal);
            return;
        }
        c.confirm = None;
        let keys: Vec<String> = if c.sel.is_empty() { c.cur_entry().map(|e| e.key.clone()).into_iter().collect() } else { c.sel.iter().cloned().collect() };
        let mut pins = load_pins();
        let mut pins_changed = false;
        let mut lines = vec![];
        for k in &keys {
            if let Some(id) = k.strip_prefix("p:") {
                if let Some(p) = pins.iter().find(|p| p.id == id) {
                    config::rm_file(clip_dir().join(&p.file));
                }
                pins.retain(|p| p.id != id);
                pins_changed = true;
            } else if let Some(l) = c.entries.iter().find(|e| e.key == *k).and_then(|e| e.line.clone()) {
                lines.push(l);
            }
        }
        if pins_changed {
            save_pins(&pins);
        }
        c.sel.clear();
        c.entries.retain(|e| !keys.contains(&e.key));
        let set = self.st.set.clone();
        self.st.clip.refilter(&set);
        self.dirty(&SKind::Modal);
        if !lines.is_empty() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let mut all = lines.join("\n");
                all.push('\n');
                cliphist(&["delete"], &all);
                let _ = tx.send(Msg::CList(vec![]));
            });
        }
    }

    fn clip_wipe(&mut self) {
        let c = &mut self.st.clip;
        if !c.confirm.is_some_and(|(k, t0)| k == OP_WIPE && t0.elapsed().as_secs() < 3) {
            c.confirm = Some((OP_WIPE, Instant::now()));
            self.dirty(&SKind::Modal);
            return;
        }
        c.confirm = None;
        // "clear all" erases the history; pinned copies are kept on purpose (unpin them to remove them)
        cliphist(&["wipe"], "");
        config::rm_file(clip_dir().join("meta.tsv"));
        self.clip_reload_after_wipe();
    }

    fn clip_reload_after_wipe(&mut self) {
        let pins = load_pins();
        self.st.clip.entries = build_entries(&[], &pins, &HashMap::new());
        let set = self.st.set.clone();
        self.st.clip.refilter(&set);
        self.dirty(&SKind::Modal);
    }

    fn clip_open_preview(&mut self, vi: usize) {
        let Some(e) = self.st.clip.shown.get(vi).and_then(|&i| self.st.clip.entries.get(i)).cloned() else { return };
        let is_img = e.kind == ClipKind::Image;
        self.st.clip.preview = Some(Preview { key: e.key.clone(), text: None, img: None, zoom: 1.0, pan: (0, 0), scroll: 0, find: Field::default(), finding: false, kind: e.kind, app: e.app.clone() });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let data = App::clip_data(&e);
            if is_img {
                let img = crate::icons::decode(&data, crate::icons::MAX_DECODE).map(|d| crate::icons::from_rgba(&d.thumbnail(PREVIEW_PX, PREVIEW_PX).to_rgba8()));
                let _ = tx.send(Msg::CImg(e.key, img, true));
            } else {
                let text: String = String::from_utf8_lossy(&data).replace('\r', "").chars().take(PREVIEW_CHARS).collect();
                let _ = tx.send(Msg::CText(e.key, text));
            }
        });
        self.dirty(&SKind::Modal);
    }

    pub fn clip_text(&mut self, key: String, text: String) {
        if let Some(p) = self.st.clip.preview.as_mut().filter(|p| p.key == key) {
            p.text = Some(text);
            self.dirty(&SKind::Modal);
        }
    }

    fn clip_pause(&mut self) {
        let on = !self.st.clip.paused;
        self.st.clip.paused = on;
        std::thread::spawn(move || crate::clipwatch::set_paused(on));
        self.dirty(&SKind::Modal);
    }

    pub fn clip_click(&mut self, op: u8, i: usize, button: u32) {
        let rmb = button == crate::click::RMB;
        match op {
            OP_ROW if rmb => self.clip_toggle_pin(i),
            OP_ROW => {
                if self.mods.shift || self.mods.ctrl {
                    self.clip_check(i);
                } else {
                    self.clip_copy(i, false);
                }
            }
            OP_TAB => {
                self.st.clip.tab = i;
                let set = self.st.set.clone();
                self.st.clip.cur = 0;
                self.st.clip.scroll = 0;
                self.st.clip.refilter(&set);
            }
            OP_PIN => self.clip_toggle_pin(i),
            OP_DEL => {
                self.st.clip.cur = i;
                self.st.clip.sel.clear();
                self.clip_delete();
                return;
            }
            OP_CHECK => self.clip_check(i),
            OP_PREVIEW => self.clip_open_preview(i),
            OP_BACK => self.st.clip.preview = None,
            OP_COPY => {
                if let Some(k) = self.st.clip.preview.as_ref().map(|p| p.key.clone()) {
                    if let Some(vi) = self.st.clip.shown.iter().position(|&ei| self.st.clip.entries[ei].key == k) {
                        self.clip_copy(vi, false);
                        return;
                    }
                }
            }
            OP_PAUSE => self.clip_pause(),
            OP_WIPE => self.clip_wipe(),
            OP_SETTINGS => {
                self.close_modal();
                self.open_settings_tab("clipboard");
                return;
            }
            _ => {}
        }
        self.dirty(&SKind::Modal);
    }

    fn clip_check(&mut self, vi: usize) {
        let c = &mut self.st.clip;
        let Some(k) = c.shown.get(vi).and_then(|&i| c.entries.get(i)).map(|e| e.key.clone()) else { return };
        if !c.sel.remove(&k) {
            c.sel.insert(k);
        }
    }

    /// the wheel: the list moves, a preview scrolls or zooms
    pub fn clip_scroll(&mut self, up: bool) {
        let set = self.st.set.clone();
        let c = &mut self.st.clip;
        if let Some(p) = c.preview.as_mut() {
            if p.img.is_some() {
                p.zoom = (p.zoom * if up { 1.15 } else { 1.0 / 1.15 }).clamp(0.25, 8.0);
                if p.zoom <= 1.0 {
                    p.pan = (0, 0);
                }
            } else {
                p.scroll = if up { p.scroll.saturating_sub(3) } else { p.scroll + 3 };
            }
        } else {
            c.move_cur(if up { -1 } else { 1 }, &set);
        }
        self.dirty(&SKind::Modal);
    }

    pub fn clip_key(&mut self, e: &KeyEvent) {
        let set = self.st.set.clone();
        let (ctrl, alt, shift) = (self.mods.ctrl, self.mods.alt, self.mods.shift);
        // the preview page has its own keys
        if self.st.clip.preview.is_some() {
            self.clip_preview_key(e);
            self.dirty(&SKind::Modal);
            return;
        }
        let n = self.st.clip.shown.len();
        let empty_field = self.st.clip.field.text.is_empty();
        let sym = e.keysym;
        // a pending "press again" lapses at the first other key
        if !matches!(sym, Keysym::Delete) {
            self.st.clip.confirm = None;
        }
        match sym {
            Keysym::Escape => {
                let c = &mut self.st.clip;
                if !c.sel.is_empty() {
                    c.sel.clear();
                } else if !c.field.text.is_empty() {
                    c.field.clear();
                    c.refilter(&set);
                } else {
                    self.close_modal();
                    return;
                }
            }
            Keysym::Return | Keysym::KP_Enter if shift => {
                let c = self.st.clip.cur;
                self.clip_copy(c, true);
                return;
            }
            Keysym::Return | Keysym::KP_Enter => {
                let c = self.st.clip.cur;
                self.clip_copy(c, false);
                return;
            }
            Keysym::Down => self.st.clip.move_cur(1, &set),
            Keysym::Up => self.st.clip.move_cur(-1, &set),
            Keysym::Page_Down => self.st.clip.move_cur(set.clip_rows, &set),
            Keysym::Page_Up => self.st.clip.move_cur(-set.clip_rows, &set),
            Keysym::Tab | Keysym::ISO_Left_Tab => {
                let k = tabs(&set).len();
                let c = &mut self.st.clip;
                c.tab = if shift || sym == Keysym::ISO_Left_Tab { (c.tab + k - 1) % k } else { (c.tab + 1) % k };
                c.cur = 0;
                c.scroll = 0;
                c.refilter(&set);
            }
            Keysym::Delete if empty_field || self.st.clip.field.cur == self.st.clip.field.text.chars().count() => {
                self.clip_delete();
                return;
            }
            Keysym::Insert => {
                let c = self.st.clip.cur;
                self.clip_check(c);
                self.st.clip.move_cur(1, &set);
            }
            _ if alt && digit_row(sym.raw()).is_some_and(|d| d < n) => {
                let d = digit_row(sym.raw()).unwrap_or(0);
                self.clip_copy(d, false);
                return;
            }
            _ if set.clip_digits_plain && empty_field && !ctrl && !alt && digit_row(sym.raw()).is_some_and(|d| d < n) => {
                let d = digit_row(sym.raw()).unwrap_or(0);
                self.clip_copy(d, false);
                return;
            }
            _ if sym == Keysym::space && empty_field && set.clip_preview && n > 0 => {
                let c = self.st.clip.cur;
                self.clip_open_preview(c);
            }
            _ if ctrl && crate::keys::latin_letter(e) == Some('P') => {
                let c = self.st.clip.cur;
                self.clip_toggle_pin(c);
            }
            _ if ctrl && sym == Keysym::space => {
                let c = self.st.clip.cur;
                self.clip_check(c);
            }
            _ => {
                let mods = self.mods;
                if App::edit_field(&mut self.st.clip.field, e, &mods) {
                    let c = &mut self.st.clip;
                    c.cur = 0;
                    c.scroll = 0;
                    c.refilter(&set);
                }
            }
        }
        self.dirty(&SKind::Modal);
    }

    fn clip_preview_key(&mut self, e: &KeyEvent) {
        let ctrl = self.mods.ctrl;
        let mods = self.mods;
        let Some(p) = self.st.clip.preview.as_mut() else { return };
        let sym = e.keysym;
        let is_text = p.text.is_some();
        match sym {
            Keysym::Escape if p.finding => {
                p.finding = false;
                p.find.clear();
            }
            Keysym::Escape => self.st.clip.preview = None,
            _ if p.finding => {
                if sym == Keysym::Return || sym == Keysym::KP_Enter {
                    p.finding = false;
                } else if App::edit_field(&mut p.find, e, &mods) {
                    p.scroll = 0;
                }
            }
            Keysym::space => self.st.clip.preview = None,
            Keysym::Return | Keysym::KP_Enter => {
                let k = p.key.clone();
                if let Some(vi) = self.st.clip.shown.iter().position(|&ei| self.st.clip.entries[ei].key == k) {
                    self.clip_copy(vi, false);
                }
            }
            Keysym::slash if is_text => p.finding = true,
            _ if ctrl && is_text && crate::keys::latin_letter(e) == Some('F') => p.finding = true,
            Keysym::Down if is_text => p.scroll += 1,
            Keysym::Up if is_text => p.scroll = p.scroll.saturating_sub(1),
            Keysym::Page_Down if is_text => p.scroll += 12,
            Keysym::Page_Up if is_text => p.scroll = p.scroll.saturating_sub(12),
            Keysym::plus | Keysym::equal | Keysym::KP_Add if !is_text => p.zoom = (p.zoom * 1.25).min(8.0),
            Keysym::minus | Keysym::KP_Subtract if !is_text => p.zoom = (p.zoom / 1.25).max(0.25),
            Keysym::_0 if !is_text => {
                p.zoom = 1.0;
                p.pan = (0, 0);
            }
            Keysym::Left if !is_text => p.pan.0 += 40,
            Keysym::Right if !is_text => p.pan.0 -= 40,
            Keysym::Up if !is_text => p.pan.1 += 40,
            Keysym::Down if !is_text => p.pan.1 -= 40,
            _ => {}
        }
    }
}

/// the made-up history for pictures (`shot clip...`): never the owner's real history
pub fn mock(st: &mut State, arg: &str) {
    let now = neri_px::time::unix_now() as i64;
    let lines: Vec<String> = [
        "20\tStandup moved to 10:30, launch notes",
        "19\thttps://github.com/example/aurora",
        "18\tgit rebase -i HEAD~3 && git push -f",
        "17\t[[ binary data 812 KiB png 1920x1080 ]]",
        "16\t#FF5C8A",
        "15\t~/Projects/aurora",
        "14\t~/Documents/invoice-0042.pdf",
        "13\t{\"name\":\"aurora\",\"version\":\"2.1.0\",\"private\":true}",
        "12\tmaria@example.com",
        "11\t4096",
    ]
    .map(String::from)
    .to_vec();
    let mut meta = HashMap::new();
    for (id, secs, app) in [("20", 20, "slack"), ("19", 180, "firefox"), ("18", 480, "kitty"), ("17", 840, "grim"), ("16", 1260, "figma"), ("15", 2100, "nautilus"), ("14", 2880, "nautilus"), ("13", 3600, "zed"), ("12", 90000, "thunderbird"), ("11", 200000, "")] {
        meta.insert(id.to_string(), (now - secs, app.to_string()));
    }
    let pins = vec![Pin { id: "pp".into(), file: "pp.txt".into(), mime: "text/plain".into(), image: false, name: "sudo dnf upgrade --refresh".into(), ts: now - 5 * 86400, big: false }];
    let c = &mut st.clip;
    *c = ClipState::default();
    c.loaded = true;
    if arg != "empty" {
        c.entries = build_entries(&lines, &pins, &meta);
    }
    let px = (0..TILE * TILE).map(|i| {
        let (x, y) = (i % TILE, i / TILE);
        0xff00_0000 | ((x * 7) as u32) << 16 | ((y * 3 + 60) as u32) << 8 | 0x80
    });
    c.thumbs.insert("c:17".into(), Some(Img { w: TILE, h: TILE, px: px.collect() }));
    st.set.clip_compact = arg == "compact";
    match arg {
        "search" => c.field.set("launch"),
        "select" => {
            c.sel.insert("c:19".into());
            c.sel.insert("c:16".into());
            c.cur = 1;
        }
        "paused" => c.paused = true,
        "preview" | "zoom" => {
            let zoom = arg == "zoom";
            let key = if zoom { "c:17" } else { "c:13" };
            let text = "{\n  \"name\": \"aurora\",\n  \"version\": \"2.1.0\",\n  \"private\": true,\n  \"scripts\": { \"build\": \"cargo build --release\" }\n}".to_string();
            let img = (0..360 * 200).map(|i| {
                let (x, y) = (i % 360, i / 360);
                0xff00_0000 | ((x * 255 / 360) as u32) << 16 | ((y * 255 / 200) as u32) << 8 | 0x70
            });
            let mut find = Field::default();
            find.set(if zoom { "" } else { "build" });
            c.preview = Some(Preview { key: key.into(), text: (!zoom).then_some(text), img: zoom.then(|| Img { w: 360, h: 200, px: img.collect() }), zoom: if zoom { 1.4 } else { 1.0 }, pan: (0, 0), scroll: 0, find, finding: !zoom, kind: if zoom { ClipKind::Image } else { ClipKind::Code }, app: if zoom { "grim".into() } else { "zed".into() } });
        }
        _ => {}
    }
    let set = st.set.clone();
    st.clip.refilter(&set);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pointer_reply_of_the_compositor_is_read() {
        let (o, x, y) = super::parse_pointer("{\"output\":\"eDP-1\",\"x\":749.25,\"y\":668.68}\n").unwrap();
        assert_eq!(o, "eDP-1");
        assert!((x - 749.25).abs() < 1e-9 && (y - 668.68).abs() < 1e-9);
        assert!(super::parse_pointer("").is_none());
        assert!(super::parse_pointer("error: unknown command").is_none());
    }

    #[test]
    fn the_window_opens_next_to_the_pointer_and_stays_on_the_screen() {
        let (out, win) = ((1920, 1080), (428, 420));
        assert_eq!(super::place_near(500.0, 300.0, out, win), (510, 310), "below and right of the pointer");
        assert_eq!(super::place_near(1800.0, 300.0, out, win).0, 1800 - 10 - 428, "no room on the right: to the left of it");
        assert_eq!(super::place_near(500.0, 1000.0, out, win).1, 1080 - 8 - 420, "no room below: pushed up");
        assert_eq!(super::place_near(0.0, 0.0, out, win), (10, 10));
        let (x, y) = super::place_near(1919.0, 1079.0, out, win);
        assert!(x >= 8 && x + win.0 <= out.0 - 8 && y >= 8 && y + win.1 <= out.1 - 8, "always inside the screen");
        assert_eq!(super::place_near(10.0, 10.0, (300, 300), (428, 420)), (8, 8), "a window bigger than the screen sits at the corner");
    }

    use super::*;

    #[test]
    fn digits_map_to_rows() {
        assert_eq!(digit_row(0x31), Some(0));
        assert_eq!(digit_row(0x39), Some(8));
        assert_eq!(digit_row(0x30), None);
        assert_eq!(digit_row(0x3a), None);
    }

    #[test]
    fn plain_text_is_trimmed() {
        assert_eq!(plain_text(b"  hello\r\nworld \n\n"), "hello\nworld");
        assert_eq!(plain_text(b"a\0b"), "ab");
    }

    fn lines() -> Vec<String> {
        vec!["7\thttps://example.com".into(), "6\tcargo build --release".into(), "5\t[[ binary data 23 KiB png 10x10 ]]".into(), "4\tplain words here".into()]
    }

    #[test]
    fn big_images_are_recent_entries_after_the_real_pins() {
        let mk = |id: &str, big: bool, ts: i64| Pin { id: id.into(), file: format!("{id}.png"), mime: "image/png".into(), image: true, name: "image 6 MB".into(), ts, big };
        let pins = vec![mk("old", true, 10), mk("pin", false, 5), mk("new", true, 20)];
        let lines = vec!["7\thello".to_string()];
        let e = build_entries(&lines, &pins, &HashMap::new());
        let keys: Vec<&str> = e.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, vec!["p:pin", "p:new", "p:old", "c:7"]);
        assert!(e[0].pinned && !e[1].pinned && !e[2].pinned);
        assert!(e[1].kind == ClipKind::Image);
    }

    #[test]
    fn entries_get_kinds_notes_and_pins_come_first() {
        let pin = Pin { id: "aa".into(), file: "aa.txt".into(), mime: "text/plain".into(), image: false, name: "#ff00aa".into(), ts: 50, big: false };
        let mut meta = HashMap::new();
        meta.insert("7".to_string(), (1000, "firefox".to_string()));
        let e = build_entries(&lines(), &[pin], &meta);
        assert_eq!(e.len(), 5);
        assert!(e[0].pinned && e[0].kind == ClipKind::Colour && e[0].key == "p:aa");
        assert_eq!((e[1].kind, e[1].ts, e[1].app.as_str()), (ClipKind::Link, 1000, "firefox"));
        assert_eq!(e[2].kind, ClipKind::Code);
        assert_eq!(e[3].kind, ClipKind::Image);
        assert_eq!((e[4].ts, e[4].app.as_str()), (0, ""), "an entry with no note says nothing");
    }

    #[test]
    fn a_pinned_copy_hides_its_twin_in_the_history() {
        let pin = Pin { id: "aa".into(), file: "aa.txt".into(), mime: "text/plain".into(), image: false, name: "plain words here".into(), ts: 1, big: false };
        let e = build_entries(&lines(), &[pin], &HashMap::new());
        assert_eq!(e.iter().filter(|x| x.text == "plain words here").count(), 1);
    }

    #[test]
    fn tabs_and_search_filter_the_list() {
        let set = Settings::default();
        let mut c = ClipState { entries: build_entries(&lines(), &[], &HashMap::new()), ..Default::default() };
        c.refilter(&set);
        assert_eq!(c.shown.len(), 4);
        c.tab = tabs(&set).iter().position(|t| *t == Tab::Links).unwrap();
        c.refilter(&set);
        assert_eq!(c.shown.len(), 1);
        c.tab = 0;
        c.field.set("build rel");
        c.refilter(&set);
        assert_eq!(c.shown.len(), 1);
        c.field.set("nothing");
        c.refilter(&set);
        assert!(c.shown.is_empty() && c.cur_entry().is_none());
    }

    #[test]
    fn hidden_tabs_are_not_in_the_strip_and_all_stays() {
        let set = Settings { clip_tab_code: false, clip_tab_pinned: false, ..Settings::default() };
        let t = tabs(&set);
        assert_eq!(t, vec![Tab::All, Tab::Text, Tab::Links, Tab::Images]);
        let none = Settings { clip_tab_pinned: false, clip_tab_text: false, clip_tab_links: false, clip_tab_code: false, clip_tab_images: false, ..Settings::default() };
        assert_eq!(tabs(&none), vec![Tab::All]);
    }

    #[test]
    fn ages_are_short_and_silent_when_unknown() {
        assert_eq!(age_text(0, 100), "");
        assert!(!age_text(100, 100).is_empty());
        // the words depend on the language; the numbers do not
        assert!(age_text(100_000 - 180, 100_000).starts_with('3'));
        assert!(age_text(100_000 - 7200, 100_000).starts_with('2'));
        assert!(age_text(1_000_000 - 3 * 86400, 1_000_000).starts_with('3'));
    }

    #[test]
    fn the_window_grows_with_rows_and_density() {
        let a = Settings::default();
        let b = Settings { clip_compact: true, ..Settings::default() };
        let c = Settings { clip_rows: 12, ..Settings::default() };
        assert!(size(&b).1 < size(&a).1 && size(&a).1 < size(&c).1);
        assert_eq!(size(&a).0, a.clip_width + 8);
    }

    #[test]
    fn colours_parse() {
        assert!(hex_colour("#fff").is_some() && hex_colour("#FF5C8A").is_some());
        assert!(hex_colour("fff").is_none() && hex_colour("#12").is_none());
    }

    #[test]
    fn a_copied_picture_path_is_an_image_entry() {
        let dir = std::env::temp_dir().join(format!("neri-clip-img-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a b.png");
        std::fs::write(&f, b"x").unwrap();
        let plain = f.to_string_lossy().to_string();
        assert_eq!(image_file(&plain), Some(f.clone()));
        assert_eq!(image_file(&format!("file://{}", plain.replace(' ', "%20"))), Some(f.clone()), "a file:// uri with %20");
        assert!(image_file(&format!("{}.txt", plain)).is_none() && image_file("/nope/x.png").is_none() && image_file("hello.png").is_none());
        let lines = vec![format!("9\t{plain}")];
        let e = build_entries(&lines, &[], &HashMap::new());
        assert_eq!(e[0].kind, ClipKind::Image, "listed under Images");
        let _ = std::fs::remove_dir_all(&dir); // ignore-ok: test cleanup of a temp folder
    }

    #[test]
    fn the_selection_follows_the_entry_when_the_list_narrows() {
        let set = Settings::default();
        let mut c = ClipState { entries: build_entries(&lines(), &[], &HashMap::new()), ..Default::default() };
        c.refilter(&set);
        c.cur = 1;
        let key = c.cur_entry().unwrap().key.clone();
        c.field.set("build");
        c.refilter(&set);
        assert_eq!(c.cur_entry().unwrap().key, key);
    }
}
