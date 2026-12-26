// Графика в shm-буфер. В пиксельном стиле — только целые пиксели, без сглаживания; что меняется
// в других стилях (углы, тени, значки), решает style.rs.
// Буфер — ARGB8888 с предумноженной альфой (как ждёт wl_shm), цвет C — обычный 0xAARRGGBB.

use crate::font::{Fonts, Face};
pub use crate::shape::Coat;
use crate::style::{Corners, Shadow, Style};
use crate::theme::Theme;
use crate::vicon::St;

/// обычные (векторные) значки вместо пиксельных: выбирает шелл по настройке `iconStyle`
static VECTOR_ICONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_vector_icons(on: bool) {
    VECTOR_ICONS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// the design the line icons are drawn in right now (the bar sets it for each module; everything else draws `Line`)
static ICON_DESIGN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn set_icon_design(d: crate::vicon::Design) {
    let i = crate::vicon::DESIGNS.iter().position(|x| *x == d).unwrap_or(0);
    ICON_DESIGN.store(i as u8, std::sync::atomic::Ordering::Relaxed);
}

/// the container drawn behind each line icon: shape (vicon::SHAPES index, 0 none), fill (0 none: no frame, 1 outline, 2 soft, 3 accent, 4 glass) and the accent
static ICON_BOX: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static ICON_ACCENT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0xff8b7bff);

pub fn set_icon_container(shape: usize, fill: usize, accent: C) {
    ICON_BOX.store((shape as u32) | ((fill as u32) << 8), std::sync::atomic::Ordering::Relaxed);
    ICON_ACCENT.store(accent.0, std::sync::atomic::Ordering::Relaxed);
}

/// `f` runs with no container behind line icons (a glyph that sits inside a bigger container of its module)
pub fn without_icon_container<T>(f: impl FnOnce() -> T) -> T {
    let old = ICON_BOX.swap(0, std::sync::atomic::Ordering::Relaxed);
    let v = f();
    ICON_BOX.store(old, std::sync::atomic::Ordering::Relaxed);
    v
}

pub fn icon_container() -> (usize, usize) {
    let v = ICON_BOX.load(std::sync::atomic::Ordering::Relaxed);
    ((v & 0xff) as usize, ((v >> 8) & 0xff) as usize)
}

/// the size of a line icon in px (the glyph grid is 16 units: 16 draws it 1:1); the bar sets it from its thickness
static ICON_PX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(14);

pub fn set_icon_px(px: i32) {
    ICON_PX.store(px.clamp(12, 24), std::sync::atomic::Ordering::Relaxed);
}

pub fn icon_px() -> i32 {
    ICON_PX.load(std::sync::atomic::Ordering::Relaxed)
}

/// true on a light theme: the tinted design keeps the ink there (its colours are made for dark plates)
static ICON_LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_icon_light(on: bool) {
    ICON_LIGHT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// the colour of a glyph kind in the tinted design (RGB), or none when the glyph keeps the ink
pub fn icon_tint(name: &str) -> Option<u32> {
    Some(match name {
        "wifi" | "wifi-off" | "lan" => 0x5ab0ff,
        "bt" | "bluetooth" => 0x7a8cff,
        "speaker" | "volume-high" | "volume-mid" | "volume-low" | "mute" | "volume-mute" => 0x4dd0c8,
        "battery" | "battery-charging" | "bolt" | "zap" | "run" => 0x6ddb7c,
        "bell" | "bell-off" | "bellx" | "dnd" => 0xffc24d,
        "clock" | "gauge" => 0xb8a4ff,
        "moon" | "sleep" => 0xb39dff,
        "coffee" => 0xffa24d,
        "sun" => 0xffd24d,
        "cloud" | "cloudsun" | "rain" | "snow" | "storm" | "fog" => 0x9ad0ff,
        "music" => 0xff7eb6,
        _ => return None,
    })
}

pub fn icon_design() -> crate::vicon::Design {
    crate::vicon::DESIGNS.get(ICON_DESIGN.load(std::sync::atomic::Ordering::Relaxed) as usize).copied().unwrap_or(crate::vicon::Design::Line)
}

pub fn vector_icons() -> bool {
    VECTOR_ICONS.load(std::sync::atomic::Ordering::Relaxed)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct C(pub u32);

impl C {
    pub const fn hex(rgb: u32) -> C {
        C(0xff000000 | rgb)
    }
    pub fn from_f(r: f32, g: f32, b: f32) -> C {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        C(0xff000000 | q(r) << 16 | q(g) << 8 | q(b))
    }
    pub fn a(self) -> u32 {
        self.0 >> 24
    }
    pub fn rgbf(self) -> (f32, f32, f32) {
        (((self.0 >> 16) & 255) as f32 / 255.0, ((self.0 >> 8) & 255) as f32 / 255.0, (self.0 & 255) as f32 / 255.0)
    }
    pub fn alpha(self, a: f32) -> C {
        C(self.0 & 0xffffff | ((a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24)
    }
    /// умножить прозрачность
    pub fn fade(self, k: f32) -> C {
        C(self.0 & 0xffffff | ((self.a() as f32 * k.clamp(0.0, 1.0)).round() as u32) << 24)
    }
    pub fn lerp(self, o: C, t: f32) -> C {
        let t = t.clamp(0.0, 1.0);
        let ch = |s: u32| {
            let a = ((self.0 >> s) & 255) as f32;
            let b = ((o.0 >> s) & 255) as f32;
            ((a + (b - a) * t).round() as u32) << s
        };
        C(ch(24) | ch(16) | ch(8) | ch(0))
    }
    pub fn hex_str(self) -> String {
        format!("#{:06x}", self.0 & 0xffffff)
    }
    /// предумноженное значение для буфера
    pub fn premul(self) -> u32 {
        let a = self.a();
        if a == 255 {
            return self.0;
        }
        let m = |s: u32| (((self.0 >> s) & 255) * a + 127) / 255;
        a << 24 | m(16) << 16 | m(8) << 8 | m(0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl R {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> R {
        R { x, y, w, h }
    }
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x as f64 && py >= self.y as f64 && px < (self.x + self.w) as f64 && py < (self.y + self.h) as f64
    }
    pub fn inset(&self, d: i32) -> R {
        R::new(self.x + d, self.y + d, (self.w - 2 * d).max(0), (self.h - 2 * d).max(0))
    }
    pub fn inter(&self, o: &R) -> R {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = (self.x + self.w).min(o.x + o.w);
        let y1 = (self.y + self.h).min(o.y + o.h);
        R::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn cy(&self) -> i32 {
        self.y + self.h / 2
    }
    pub fn empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

/// Готовая картинка: предумноженные ARGB-пиксели
#[derive(Clone)]
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// the three colours of a battery icon: the body, the charge and the empty part
#[derive(Clone, Copy)]
pub struct BatteryColors {
    pub body: C,
    pub fill: C,
    pub empty: C,
}

/// the soft card behind a block of text: how far it reaches past the letters (solid), how far it then fades, and how close two texts
/// must be to share one card
pub const CARD_PAD: i32 = 8;
pub const CARD_FEATHER: i32 = 16;
pub const CARD_GAP: i32 = 30;
/// the margin of the frame that stays at the chosen opacity when one plate covers the whole surface
pub const CARD_FRAME: i32 = 6;

/// groups rectangles that lie within `gap` of each other (directly or through others) into their bounding boxes
pub fn cluster(rects: &[R], gap: i32) -> Vec<R> {
    let mut out: Vec<R> = vec![];
    for r in rects {
        let mut cur = *r;
        // merge with every block it touches, repeatedly (a new bigger block may touch another)
        loop {
            let hit = out.iter().position(|b| {
                cur.x < b.x + b.w + gap && b.x < cur.x + cur.w + gap && cur.y < b.y + b.h + gap && b.y < cur.y + cur.h + gap
            });
            let Some(i) = hit else { break };
            let b = out.swap_remove(i);
            let (x0, y0) = (cur.x.min(b.x), cur.y.min(b.y));
            let (x1, y1) = ((cur.x + cur.w).max(b.x + b.w), (cur.y + cur.h).max(b.y + b.h));
            cur = R::new(x0, y0, x1 - x0, y1 - y0);
        }
        out.push(cur);
    }
    out
}

pub struct Canvas<'a> {
    pub buf: &'a mut [u32],
    /// ширина и высота раскладки: всё, что зовёт приложение, считается в них
    pub w: i32,
    pub h: i32,
    /// пикселей буфера на пиксель раскладки (дробный масштаб экрана); 1.0 — как раньше
    pub s: f32,
    /// размер буфера: w×h при масштабе 1, иначе больше
    pw: i32,
    ph: i32,
    pub ox: i32,
    pub oy: i32,
    clip: R,
    clips: Vec<R>,
    /// общая прозрачность (ступенчатое появление панелей)
    pub opacity: f32,
    /// где под поверхностью размывать фон: только сами стеклянные панели, без полей под тенью
    pub blur: Vec<R>,
    /// самый нижний край зон Ui с последнего сброса (до обрезки): так окно с прокруткой узнаёт,
    /// сколько содержимого нарисовала вкладка
    pub reach: i32,
    /// цвет жёсткой тени (из темы, set_shade)
    pub shade: C,
    /// тень у букв (виджеты прямо на обоях): каждая буква сначала этим цветом на «пиксель
    /// шрифта» ниже и правее
    pub text_shade: Option<C>,
    /// the readability guard's first pass: where the text of the surface lies (absolute rectangles); `paint_cards` turns them into soft cards
    pub collect: Option<Vec<R>>,
    /// углы, тени, значки (style.rs)
    pub style: Style,
    /// зеркало слева направо (языки с письмом справа налево): раскладка считается как обычно, а на буфер ложится отражённой по ширине;
    /// строки и картинки не переворачиваются — отражается только их место
    pub mirror: bool,
}

/// проверка вёрстки для `shot --fit`: где лёг каждый текст (координаты буфера), под какой
/// обрезкой, в каком буфере и обрезан ли он многоточием или по числу строк
#[derive(Clone, Debug)]
pub struct Laid {
    pub r: R,
    pub clip: R,
    pub buf: usize,
    pub s: String,
    pub cut: bool,
    /// у обрезанного: сколько букв влезло (без многоточия)
    pub fit: usize,
    /// слой: диалог или фишка в руке поверх страницы начинают новый, тексты разных слоёв друг другу не мешают
    pub layer: u32,
}
static LAYER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static WATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LAID: std::sync::Mutex<Vec<Laid>> = std::sync::Mutex::new(Vec::new());
/// знаки без глифа в надписях, нарисованных под наблюдением: (знак, надпись) — на их месте была бы пустота
static NOGLYPH: std::sync::Mutex<Vec<(char, String)>> = std::sync::Mutex::new(Vec::new());

/// the offscreen renderer can leave the text out (`neri-shell shot --no-text`): the readability lab compares a surface with and without
/// its text to find the pixels that are text and what lies behind them (tools/readability.py)
pub static NO_TEXT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// начать (или бросить) запись текстов; в обычной работе выключено и стоит один atomic load
pub fn watch_text(on: bool) {
    WATCH.store(on, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut l) = LAID.lock() {
        l.clear();
    }
}
/// how many texts are recorded so far, and drop those after `n` (a sample drawn into a picture of its own is a picture, not text on the page)
pub fn laid_len() -> usize {
    LAID.lock().map(|l| l.len()).unwrap_or(0)
}
pub fn laid_truncate(n: usize) {
    if let Ok(mut l) = LAID.lock() {
        l.truncate(n);
    }
}
pub fn take_text() -> Vec<Laid> {
    LAID.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default()
}
/// дальше рисуется поверх уже нарисованного (диалог, перетаскиваемое): для проверки вёрстки это не наложение
pub fn text_layer() {
    LAYER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// `shot --fit`: что не так с надписями, нарисованными с прошлого вызова: обрезана многоточием или по
/// числу строк, вылезла за свой клип, налезла на другую надпись того же слоя (тень той же строки — не наложение)
pub fn fit_report() -> Vec<String> {
    let laid = take_text();
    let mut out: Vec<String> = NOGLYPH.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default().into_iter().map(|(c, s)| format!("no glyph «{c}» (U+{:04X}) in «{s}»", c as u32)).collect();
    let vis: Vec<(R, &Laid)> = laid.iter().map(|l| (l.r.inter(&l.clip), l)).filter(|(r, _)| r.w > 0 && r.h > 0).collect();
    for (_, l) in &vis {
        if l.cut && (l.s.contains("~/") || l.s.starts_with('/')) {
            // длинный путь и должен сокращаться многоточием
        } else if l.cut {
            out.push(format!("cut «{}» (fits {} of {})", l.s, l.fit, l.s.chars().count()));
        } else if l.r.x < l.clip.x || l.r.right() > l.clip.right() {
            out.push(format!("past the edge «{}»", l.s));
        }
    }
    // наложение считается по буквам, не по строке: у строки сверху и снизу поля, две строки подряд
    // (имя и подпись под ним) задевают друг друга только ими
    let ink = |r: &R| R::new(r.x, r.y + r.h / 4, r.w, r.h - r.h / 4 * 2);
    for (i, (ra, a)) in vis.iter().enumerate() {
        for (rb, b) in &vis[i + 1..] {
            if a.buf != b.buf || a.layer != b.layer || a.s == b.s {
                continue;
            }
            let o = ink(ra).inter(&ink(rb));
            if o.w >= 2 && o.h >= 3 {
                out.push(format!("overlap «{}» × «{}»", a.s, b.s));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
/// последний записанный текст — обрезанная часть строки s
fn laid_cut(s: &str) {
    if !WATCH.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if let Ok(mut l) = LAID.lock() {
        if let Some(x) = l.last_mut() {
            x.cut = true;
            x.fit = x.s.chars().filter(|c| *c != '…').count();
            x.s = s.to_string();
        }
    }
}

/// цвет тени для всех новых холстов процесса: тема одна на процесс, а холстов много
static SHADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0xb4000000);

pub fn set_shade(c: C) {
    SHADE.store(c.0, std::sync::atomic::Ordering::Relaxed);
}

/// узор проявления панелей (настройки → вид → эффекты)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reveal {
    /// матрица Байера 4×4 — исходный вид
    Dither,
    /// строки через одну, как развёртка старого экрана
    Scan,
    /// случайные клетки
    Noise,
    /// диагональ из угла со ступенчатым краем
    Wipe,
    /// Байер, но клетки вдвое крупнее
    Blocks,
    /// плавно, по прозрачности (не пиксельные стили)
    Fade,
    /// сразу, без проявления
    Off,
}

impl Reveal {
    pub const ALL: [(&'static str, Reveal); 5] = [("dither", Reveal::Dither), ("scan", Reveal::Scan), ("noise", Reveal::Noise), ("wipe", Reveal::Wipe), ("blocks", Reveal::Blocks)];
    /// ALL — то, что предлагают настройки шелла; здесь ещё и то, что можно задать в style.json
    const ANY: [(&'static str, Reveal); 7] = [("dither", Reveal::Dither), ("scan", Reveal::Scan), ("noise", Reveal::Noise), ("wipe", Reveal::Wipe), ("blocks", Reveal::Blocks), ("fade", Reveal::Fade), ("none", Reveal::Off)];
    pub fn from_id(s: &str) -> Reveal {
        Reveal::ANY.iter().find(|(id, _)| *id == s).map(|x| x.1).unwrap_or(Reveal::Dither)
    }
}

static REVEAL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static GRAIN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// узор и крупность клеток проявления для всего процесса; grain — множитель клетки (1–4)
pub fn set_reveal(r: Reveal, grain: i32) {
    let i = Reveal::ANY.iter().position(|x| x.1 == r).unwrap_or(0) as u8;
    REVEAL.store(i, std::sync::atomic::Ordering::Relaxed);
    GRAIN.store(grain.clamp(1, 4) as u8, std::sync::atomic::Ordering::Relaxed);
}

fn reveal() -> (Reveal, i32) {
    let i = REVEAL.load(std::sync::atomic::Ordering::Relaxed) as usize;
    let r = Reveal::ANY.get(i).map(|x| x.1).unwrap_or(Reveal::Dither);
    (r, GRAIN.load(std::sync::atomic::Ordering::Relaxed) as i32)
}

const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/// порядок строк при развёртке: через одну, потом в промежутки (как чересстрочный кадр)
const SCAN: [u8; 16] = [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];

/// дешёвый хеш клетки: шум без генератора случайных чисел, одинаковый в каждом кадре
#[inline]
fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 12)
}

impl<'a> Canvas<'a> {
    pub fn new(buf: &'a mut [u32], w: i32, h: i32) -> Canvas<'a> {
        Canvas { buf, w, h, s: 1.0, pw: w, ph: h, ox: 0, oy: 0, clip: R::new(0, 0, w, h), clips: vec![], opacity: 1.0, blur: vec![], reach: 0, shade: C(SHADE.load(std::sync::atomic::Ordering::Relaxed)), text_shade: None, collect: None, style: crate::style::current(), mirror: false }
    }

    /// холст на буфере в физических пикселях: приложение по-прежнему раскладывает в w×h, а
    /// примитивы пишут в буфер, увеличенный в s раз. Текст при этом рисуется в родном разрешении
    /// экрана (на дробном масштабе 1.25 он больше не растягивается кусками), остальное — те же
    /// клетки: пиксельный вид остаётся пиксельным
    pub fn scaled(buf: &'a mut [u32], w: i32, h: i32, s: f32) -> Canvas<'a> {
        // меньше 1 — это уже не наш случай: такой экран выводит композитор, а холст остаётся логическим
        let s = s.max(1.0);
        let (pw, ph) = phys(w, h, s as f64);
        let mut cv = Canvas::new(buf, w, h);
        cv.s = s;
        cv.pw = pw.max(1);
        cv.ph = ph.max(1);
        cv
    }

    #[inline]
    fn dx(&self, x: i32) -> i32 {
        if self.s == 1.0 {
            x
        } else {
            (x as f32 * self.s).round() as i32
        }
    }

    /// прямоугольник буфера раскладки → пиксели буфера
    #[inline]
    fn dev(&self, r: R) -> R {
        if self.s == 1.0 {
            return r;
        }
        let (x0, y0) = (self.dx(r.x), self.dx(r.y));
        R::new(x0, y0, self.dx(r.right()) - x0, self.dx(r.bottom()) - y0)
    }

    #[inline]
    fn dclip(&self) -> R {
        self.dev(self.clip)
    }

    /// проявление панели: при k клетка видна, если её порог ниже k. Узор — из настроек
    /// (set_reveal): Байер, строки, шум, диагональ или крупные блоки
    pub fn dissolve(&mut self, k: f32, cell: i32) {
        let r = R::new(-self.ox, -self.oy, self.w, self.h);
        self.dissolve_rect(r, k, cell);
    }

    /// то же проявление, но только внутри r (появление отдельных значков, меню внутри окна)
    pub fn dissolve_rect(&mut self, r: R, k: f32, cell: i32) {
        let (style, grain) = reveal();
        self.dissolve_rect_as(r, k, cell, style, grain);
    }

    /// проявление своим узором (у каждой панели шелла он может быть свой); grain — крупность 1–4
    pub fn dissolve_as(&mut self, k: f32, cell: i32, style: Reveal, grain: i32) {
        let r = R::new(-self.ox, -self.oy, self.w, self.h);
        self.dissolve_rect_as(r, k, cell, style, grain);
    }

    /// то же внутри r (карточки уведомлений, образцы во вкладке анимаций)
    pub fn dissolve_rect_as(&mut self, r: R, k: f32, cell: i32, style: Reveal, grain: i32) {
        let grain = grain.clamp(1, 4) * if style == Reveal::Blocks { 2 } else { 1 };
        if k >= 1.0 {
            return;
        }
        let r = R::new(r.x + self.ox, r.y + self.oy, r.w, r.h).inter(&R::new(0, 0, self.w, self.h));
        if r.empty() {
            return;
        }
        if style == Reveal::Off {
            return;
        }
        let dr = self.dev(r);
        // узор — по клеткам раскладки: на дробном масштабе клетка приходится на 1–2 пикселя буфера
        let cell = (cell * grain).max(1);
        let cols = (r.w + cell - 1) / cell;
        // границы клеток по x в пикселях буфера, считаются один раз на вызов
        let xb: Vec<(i32, i32)> = (0..cols).map(|cx| (self.dx(r.x + cx * cell), self.dx(r.x + ((cx + 1) * cell).min(r.w)))).collect();
        if style == Reveal::Fade {
            let m = (k.clamp(0.0, 1.0) * 256.0) as u32;
            for y in dr.y..dr.bottom() {
                let row = (y * self.pw + dr.x) as usize;
                for p in &mut self.buf[row..row + dr.w as usize] {
                    let v = *p;
                    let rb = (((v & 0x00ff_00ff) * m) >> 8) & 0x00ff_00ff;
                    let ag = (((v >> 8 & 0x00ff_00ff) * m) >> 8) & 0x00ff_00ff;
                    *p = ag << 8 | rb;
                }
            }
            return;
        }
        // порог клетки в 0..256; клетка видна, если порог < lvl
        let lvl = (k.clamp(0.0, 1.0) * 256.0) as i32;
        let rows = (r.h + cell - 1) / cell;
        let span = (cols + rows).max(1);
        // скрыта ли клетка: Байер сравнивается со ступенью lvl/16 (как раньше), остальные — с порогом 0..256
        let hidden = |cx: i32, cy: i32| -> bool {
            match style {
                Reveal::Dither | Reveal::Blocks => (BAYER[(cy & 3) as usize][(cx & 3) as usize] as i32) >= lvl / 16,
                Reveal::Scan => (SCAN[(cy & 15) as usize] as i32 * 16) >= lvl,
                Reveal::Noise => ((hash(cx, cy) & 255) as i32) >= lvl,
                // диагональ сверху-слева, край — ступенями Байера
                _ => ((cx + cy) * 200 / span) + BAYER[(cy & 3) as usize][(cx & 3) as usize] as i32 * 3 >= lvl,
            }
        };
        let mut hide = vec![false; cols as usize];
        let mut last_band = i32::MIN;
        for y in dr.y..dr.bottom() {
            // строка клеток: по ней постоянен узор (у диагонали и шума тоже)
            let ly = ((y as f32 / self.s).floor() as i32 - r.y).clamp(0, r.h - 1);
            let band = ly / cell;
            if band != last_band {
                last_band = band;
                for (cx, h) in hide.iter_mut().enumerate() {
                    *h = hidden(cx as i32, band);
                }
            }
            let row = (y * self.pw) as usize;
            for (cx, &(a, b)) in xb.iter().enumerate() {
                if hide[cx] {
                    let (a, b) = ((a - dr.x).max(0) as usize, (b - dr.x).min(dr.w) as usize);
                    if b > a {
                        self.buf[row + dr.x as usize + a..row + dr.x as usize + b].fill(0);
                    }
                }
            }
        }
    }

    /// строки развёртки: каждая вторая строка темнее на долю k (только где что-то нарисовано;
    /// предумноженный цвет — множим каналы, альфу не трогаем)
    pub fn scanlines(&mut self, k: f32) {
        self.scanlines_in(R::new(0, 0, self.w, self.h), k)
    }

    /// то же, но только в прямоугольнике: у дока развёртка ложится на панель, а не поверх значков и подписи
    pub fn scanlines_in(&mut self, r: R, k: f32) {
        let m = ((1.0 - k.clamp(0.0, 1.0)) * 256.0) as u32;
        let r = self.dev(r.inter(&R::new(0, 0, self.w, self.h)));
        if r.empty() {
            return;
        }
        for y in (r.y.max(1)..r.bottom()).filter(|y| ((*y as f32 / self.s).floor() as i32) % 2 == 1) {
            let row = (y * self.pw) as usize;
            for p in &mut self.buf[row + r.x as usize..row + r.right() as usize] {
                let v = *p;
                if v >> 24 == 0 {
                    continue;
                }
                let rb = (((v & 0x00ff_00ff) * m) >> 8) & 0x00ff_00ff;
                let g = (((v & 0x0000_ff00) * m) >> 8) & 0x0000_ff00;
                *p = (v & 0xff00_0000) | rb | g;
            }
        }
    }

    /// the CRT effect with its options (scanlines.rs is the plain version: `Crt::plain(k)` draws exactly that): bands of `pitch` logical rows or columns,
    /// every second one darker by `k`; an RGB aperture grille (`grille`: how much the two other channels are dimmed at each pixel, 0 = off) and a soft
    /// vignette (`vignette`: the darkening of the corners, 0 = off). Only where something is drawn, premultiplied colour: the channels are scaled, alpha is kept
    pub fn crt_in(&mut self, r: R, o: &Crt) {
        let r = self.dev(r.inter(&R::new(0, 0, self.w, self.h)));
        if r.empty() {
            return;
        }
        let pitch = o.pitch.clamp(1, 8);
        let mk = ((1.0 - o.k.clamp(0.0, 1.0)) * 256.0) as u32;
        let mg = ((1.0 - o.grille.clamp(0.0, 0.6)) * 256.0) as u32;
        let (cx, cy) = ((r.x + r.right()) as f32 / 2.0, (r.y + r.bottom()) as f32 / 2.0);
        let (hx, hy) = ((r.w as f32 / 2.0).max(1.0), (r.h as f32 / 2.0).max(1.0));
        let vig = o.vignette.clamp(0.0, 0.8);
        let scale = |v: u32, m: u32| (((v & 0x00ff_00ff) * m) >> 8) & 0x00ff_00ff | (((v & 0x0000_ff00) * m) >> 8) & 0x0000_ff00;
        for y in r.y.max(0)..r.bottom() {
            let band_y = ((y as f32 / self.s).floor() as i32 / pitch) % 2 == 1;
            let row = (y * self.pw) as usize;
            let dy = (y as f32 - cy) / hy;
            for x in r.x..r.right() {
                let p = &mut self.buf[row + x as usize];
                let mut v = *p;
                if v >> 24 == 0 {
                    continue;
                }
                let band = if o.vertical { ((x as f32 / self.s).floor() as i32 / pitch) % 2 == 1 } else { band_y };
                if band && (o.vertical || y >= 1) {
                    v = (v & 0xff00_0000) | scale(v, mk);
                }
                if o.grille > 0.0 {
                    // the pixel's own channel stays, the other two are dimmed: red, green, blue columns
                    let keep = match x % 3 {
                        0 => 0x00ff_0000u32,
                        1 => 0x0000_ff00,
                        _ => 0x0000_00ff,
                    };
                    let dim = scale(v & !keep & 0x00ff_ffff, mg);
                    v = (v & 0xff00_0000) | (v & keep) | dim;
                }
                if vig > 0.0 {
                    let d = (((x as f32 - cx) / hx).powi(2) + dy * dy) / 2.0;
                    let m = ((1.0 - vig * d.min(1.0).powi(2)) * 256.0) as u32;
                    v = (v & 0xff00_0000) | scale(v, m);
                }
                *p = v;
            }
        }
    }

    /// пунктир по контуру («бегущие муравьи»): phase сдвигает штрихи
    pub fn ants(&mut self, r: R, c: C, dash: i32, phase: i32) {
        let d = dash.max(1);
        let on = |i: i32| ((i + phase).rem_euclid(2 * d)) < d;
        for i in 0..r.w {
            if on(i) {
                self.fill(R::new(r.x + i, r.y, 1, 1), c);
            }
            if on(i + r.h) {
                self.fill(R::new(r.right() - 1 - i, r.bottom() - 1, 1, 1), c);
            }
        }
        for j in 0..r.h {
            if on(j + r.w) {
                self.fill(R::new(r.right() - 1, r.y + j, 1, 1), c);
            }
            if on(j) {
                self.fill(R::new(r.x, r.bottom() - 1 - j, 1, 1), c);
            }
        }
    }

    pub fn clear(&mut self, c: C) {
        let v = c.premul();
        self.buf[..(self.pw * self.ph) as usize].fill(v);
    }

    pub fn push_clip(&mut self, r: R) {
        self.clips.push(self.clip);
        let r = self.phys(r);
        self.clip = self.clip.inter(&r);
    }
    /// текущая обрезка в координатах буфера (как у зон Ui)
    pub fn clip_rect(&self) -> R {
        self.clip
    }

    /// прямоугольник буфера → его отражение по ширине (при выключенном зеркале — как есть)
    #[inline]
    pub fn mir(&self, r: R) -> R {
        if self.mirror {
            R::new(self.w - r.x - r.w, r.y, r.w, r.h)
        } else {
            r
        }
    }

    /// прямоугольник раскладки → место на буфере: сдвиг холста и зеркало
    #[inline]
    pub fn phys(&self, r: R) -> R {
        self.mir(R::new(r.x + self.ox, r.y + self.oy, r.w, r.h))
    }

    /// обратное: прямоугольник буфера (зоны, рамки узлов) → координаты раскладки
    pub fn logical(&self, p: R) -> R {
        let p = self.mir(p);
        R::new(p.x - self.ox, p.y - self.oy, p.w, p.h)
    }

    /// нарисовать блок, который нельзя переворачивать (строка, картинка, векторный значок) шириной w в месте x раскладки:
    /// при зеркале — на отражённом месте и без зеркала внутри
    fn unmirrored<T>(&mut self, x: i32, w: i32, f: impl FnOnce(&mut Self, i32) -> T) -> T {
        if !self.mirror {
            return f(self, x);
        }
        let px = self.w - (x + self.ox) - w;
        let (ox, m) = (self.ox, self.mirror);
        self.mirror = false;
        self.ox = 0;
        let r = f(self, px);
        self.mirror = m;
        self.ox = ox;
        r
    }
    pub fn pop_clip(&mut self) {
        if let Some(c) = self.clips.pop() {
            self.clip = c;
        }
    }

    #[inline]
    fn blend_at(&mut self, i: usize, src: u32) {
        self.buf[i] = over(self.buf[i], src);
    }

    fn eff(&self, c: C) -> u32 {
        if self.opacity >= 1.0 {
            c.premul()
        } else {
            c.fade(self.opacity).premul()
        }
    }

    pub fn fill(&mut self, r: R, c: C) {
        if c.a() == 0 {
            return;
        }
        let r = self.dev(self.phys(r)).inter(&self.dclip());
        if r.empty() {
            return;
        }
        let src = self.eff(c);
        let w = self.pw as usize;
        for y in r.y..r.y + r.h {
            let row = y as usize * w;
            let span = &mut self.buf[row + r.x as usize..row + (r.x + r.w) as usize];
            if src >> 24 == 255 {
                span.fill(src);
            } else {
                over_row(span, src);
            }
        }
    }

    /// заменить пиксели (без смешивания) — «дырка» в прозрачность
    pub fn set(&mut self, r: R, c: C) {
        let r = self.dev(self.phys(r)).inter(&self.dclip());
        if r.empty() {
            return;
        }
        let src = c.premul();
        let w = self.pw as usize;
        for y in r.y..r.y + r.h {
            let row = y as usize * w;
            self.buf[row + r.x as usize..row + (r.x + r.w) as usize].fill(src);
        }
    }

    /// пиксель с готовой (уже предумноженной) альфой — для картинок и значков. Один пиксель
    /// раскладки на дробном масштабе — клетка в 1–2 пикселя буфера, как при увеличении
    #[inline]
    fn put(&mut self, x: i32, y: i32, src: u32) {
        let bx = if self.mirror { self.w - 1 - (x + self.ox) } else { x + self.ox };
        let by = y + self.oy;
        let cl = self.dclip();
        if self.s == 1.0 {
            if bx < cl.x || by < cl.y || bx >= cl.right() || by >= cl.bottom() {
                return;
            }
            let i = by as usize * self.pw as usize + bx as usize;
            self.blend_at(i, src);
            return;
        }
        let (x0, x1, y0, y1) = (self.dx(bx), self.dx(bx + 1), self.dx(by), self.dx(by + 1));
        let (xl, xr, yt, yb) = (x0.max(cl.x), x1.min(cl.right()), y0.max(cl.y), y1.min(cl.bottom()));
        if xl >= xr || yt >= yb {
            return;
        }
        let w = self.pw as usize;
        for yy in yt..yb {
            let row = yy as usize * w;
            for xx in xl..xr {
                self.blend_at(row + xx as usize, src);
            }
        }
    }

    /// пиксель буфера (уже в физических пикселях): текст в родном разрешении
    #[inline]
    fn put_dev(&mut self, x: i32, y: i32, src: u32, cl: R) {
        if x < cl.x || y < cl.y || x >= cl.right() || y >= cl.bottom() {
            return;
        }
        let i = y as usize * self.pw as usize + x as usize;
        self.blend_at(i, src);
    }

    pub fn outline(&mut self, r: R, c: C, s: i32) {
        self.fill(R::new(r.x, r.y, r.w, s), c);
        self.fill(R::new(r.x, r.bottom() - s, r.w, s), c);
        self.fill(R::new(r.x, r.y + s, s, r.h - 2 * s), c);
        self.fill(R::new(r.right() - s, r.y + s, s, r.h - 2 * s), c);
    }

    /// прямоугольник со срезанными углами (px.rs notched_fill)
    pub fn notched(&mut self, r: R, n: i32, c: C) {
        match self.style.corners {
            Corners::Square => return self.fill(r, c),
            Corners::Round => return self.rounded(r, self.rad(r, n), c),
            Corners::Notch => {}
        }
        if r.w <= 2 * n || r.h <= 2 * n {
            self.fill(r, c);
            return;
        }
        self.fill(R::new(r.x + n, r.y, r.w - 2 * n, r.h), c);
        self.fill(R::new(r.x, r.y + n, n, r.h - 2 * n), c);
        self.fill(R::new(r.right() - n, r.y + n, n, r.h - 2 * n), c);
    }

    /// фаска a без фаски b: жёсткая тень только там, где её не закрывает панель. Под полупрозрачным
    /// стеклом тень иначе просвечивает второй рамкой со сдвигом (#16)
    pub fn notched_minus(&mut self, a: R, b: R, n: i32, c: C) {
        let n = if self.style.corners == Corners::Square { 0 } else { n };
        let span = |r: R, y: i32| -> Option<(i32, i32)> {
            if y < r.y || y >= r.bottom() {
                return None;
            }
            let cut = r.w > 2 * n && r.h > 2 * n && (y < r.y + n || y >= r.bottom() - n);
            Some(if cut { (r.x + n, r.right() - n) } else { (r.x, r.right()) })
        };
        // полосы, внутри которых обе строки не меняются
        let mut ys = [a.y, a.y + n, a.bottom() - n, a.bottom(), b.y, b.y + n, b.bottom() - n, b.bottom()].map(|y| y.clamp(a.y, a.bottom()));
        ys.sort_unstable();
        for w in ys.windows(2) {
            let (y0, y1) = (w[0], w[1]);
            let Some((a0, a1)) = span(a, y0).filter(|_| y1 > y0) else { continue };
            match span(b, y0) {
                Some((b0, b1)) if b0 < a1 && b1 > a0 => {
                    if b0 > a0 {
                        self.fill(R::new(a0, y0, b0 - a0, y1 - y0), c);
                    }
                    if b1 < a1 {
                        self.fill(R::new(b1, y0, a1 - b1, y1 - y0), c);
                    }
                }
                _ => self.fill(R::new(a0, y0, a1 - a0, y1 - y0), c),
            }
        }
    }

    /// размыть фон под r (углы с фаской n остаются чистыми)
    pub fn blur_rect(&mut self, r: R, n: i32) {
        let rad = self.rad(r, n);
        let n = if self.style.corners == Corners::Square { 0 } else { n };
        let r = self.phys(r);
        if self.blur.iter().any(|b| b.x <= r.x && b.y <= r.y && b.right() >= r.right() && b.bottom() >= r.bottom()) {
            return;
        }
        if self.style.corners == Corners::Round && rad > 0 {
            // the mask of the plate: the pixels whose centres are inside its shape (shape.rs), not a staircase of its own
            self.blur.extend(crate::shape::mask_runs(r, rad));
        } else if n > 0 {
            self.blur.push(R::new(r.x, r.y + n, r.w, r.h - 2 * n));
            self.blur.push(R::new(r.x + n, r.y, r.w - 2 * n, r.h));
        } else {
            self.blur.push(r);
        }
    }

    /// размытие под скруглением в пикселях (rad — настоящий радиус формы, а не число фасок, как у blur_rect): размытие не выходит за углы формы
    pub fn blur_round(&mut self, r: R, rad: i32) {
        let r = self.phys(r);
        if self.blur.iter().any(|b| b.x <= r.x && b.y <= r.y && b.right() >= r.right() && b.bottom() >= r.bottom()) {
            return;
        }
        if rad <= 0 {
            self.blur.push(r);
            return;
        }
        self.blur.extend(crate::shape::mask_runs(r, rad));
    }

    /// радиус скругления для фаски n: мелкие элементы круглятся меньше панелей
    fn rad(&self, r: R, n: i32) -> i32 {
        if self.style.corners != Corners::Round || n <= 0 {
            return 0;
        }
        (self.style.radius as i32 * n / 2).min(r.w / 2).min(r.h / 2).max(0)
    }

    /// draw a picture (or anything rectangular) so that it keeps the round corners of the plate under it: the four corner squares are saved,
    /// `draw` runs, and each corner pixel is mixed back by the same distance as every plate (shape.rs), so the picture ends in an
    /// antialiased arc instead of a square corner sticking out of the card
    pub fn round_photo(&mut self, r: R, rad: i32, draw: impl FnOnce(&mut Self)) {
        let keep = self.keep_corners(r, rad);
        draw(self);
        self.restore_corners(keep);
    }

    /// the first half of `round_photo` for code that cannot put its drawing in a closure: save the corners, draw, then `restore_corners`
    pub fn keep_corners(&self, r: R, rad: i32) -> CornerKeep {
        // device pixels: at a scale above 1 the buffer is bigger than the layout, and the radius grows with it
        let p = self.dev(self.phys(r));
        let rad = self.dx(rad).min(p.w / 2).min(p.h / 2).max(0);
        let (bw, bh) = (self.pw, self.ph);
        let corners = [(p.x, p.y), (p.right() - rad, p.y), (p.x, p.bottom() - rad), (p.right() - rad, p.bottom() - rad)];
        let mut saved: Vec<u32> = Vec::new();
        if rad > 0 {
            for &(cx, cy) in &corners {
                for y in cy..cy + rad {
                    for x in cx..cx + rad {
                        saved.push(if x >= 0 && y >= 0 && x < bw && y < bh { self.buf[(y * bw + x) as usize] } else { 0 });
                    }
                }
            }
        }
        CornerKeep { p, rad, saved }
    }

    /// mix the saved corners back by the arc of the plate (see `keep_corners`)
    pub fn restore_corners(&mut self, keep: CornerKeep) {
        let CornerKeep { p, rad, saved } = keep;
        if rad == 0 {
            return;
        }
        let (bw, bh) = (self.pw, self.ph);
        let corners = [(p.x, p.y), (p.right() - rad, p.y), (p.x, p.bottom() - rad), (p.right() - rad, p.bottom() - rad)];
        let shape = crate::shape::RRect::new(p.x as f32, p.y as f32, p.w as f32, p.h as f32, rad as f32);
        let mix = |o: u32, n: u32, k: f32| {
            let ch = |s: u32| {
                let (a, b) = (((o >> s) & 255) as f32, ((n >> s) & 255) as f32);
                ((a + (b - a) * k).round() as u32).min(255) << s
            };
            ch(24) | ch(16) | ch(8) | ch(0)
        };
        let mut it = saved.into_iter();
        for &(cx, cy) in &corners {
            for y in cy..cy + rad {
                for x in cx..cx + rad {
                    let old = it.next().unwrap_or(0);
                    if x < 0 || y < 0 || x >= bw || y >= bh {
                        continue;
                    }
                    let k = crate::shape::cover(shape.dist(x as f32 + 0.5, y as f32 + 0.5));
                    if k < 1.0 {
                        let q = &mut self.buf[(y * bw + x) as usize];
                        *q = mix(old, *q, k);
                    }
                }
            }
        }
    }

    /// a rounded rectangle, antialiased (shape.rs: the one distance every fill, border and shadow shares)
    pub fn rounded(&mut self, r: R, rad: i32, c: C) {
        self.plate(r, rad, &Coat::fill(c));
    }

    /// a 1 px ring with round corners (the border of a tile or a pill drawn without the glass plate)
    pub fn round_outline(&mut self, r: R, rad: i32, c: C) {
        self.plate(r, rad.max(1), &Coat::ring(c, 1));
    }

    /// a ring of thickness `s` with round corners
    pub fn round_ring(&mut self, r: R, rad: i32, s: i32, c: C) {
        self.plate(r, rad, &Coat::ring(c, s));
    }

    /// the plate: fill, border and highlight of one rounded rectangle, drawn together from one distance in device pixels (sharp at every scale,
    /// the same at the four corners, the border and the fill composited once per pixel). Straight runs are plain fills; only the corner squares
    /// and the highlight row evaluate the distance
    pub fn plate(&mut self, r: R, rad: i32, p: &Coat) {
        let d = self.dev(self.phys(r));
        if d.empty() || (p.fill.a() == 0 && (p.border.a() == 0 || p.bw <= 0)) {
            return;
        }
        let s = self.s;
        let (w, h) = (d.w, d.h);
        let rf = (crate::shape::effective_radius(rad, r.w as f32, r.h as f32) * s).min(w.min(h) as f32 / 2.0);
        let bw = if p.bw > 0 && p.border.a() > 0 { ((p.bw as f32 * s).round() as i32).clamp(1, (w.min(h) / 2).max(1)) } else { 0 };
        let (f, b) = (self.eff(p.fill), if bw > 0 { self.eff(p.border) } else { 0 });
        let bf = over(f, b);
        let cl = self.dclip();
        let k = rf.ceil() as i32;
        let rr = crate::shape::RRect::new(0.0, 0.0, w as f32, h as f32, rf);
        let span = |cv: &mut Canvas, x0: i32, x1: i32, y: i32, px: u32| {
            let (x0, x1) = ((d.x + x0).max(cl.x), (d.x + x1).min(cl.right()));
            let y = d.y + y;
            if px >> 24 == 0 || x0 >= x1 || y < cl.y || y >= cl.bottom() {
                return;
            }
            let row = y as usize * cv.pw as usize;
            over_row(&mut cv.buf[row + x0 as usize..row + x1 as usize], px);
        };
        let (kx, mid) = (k.min((w + 1) / 2), k.min((h + 1) / 2));
        for j in 0..h {
            let edge = j < bw || j >= h - bw;
            if j >= mid && j < h - mid {
                if edge {
                    span(self, 0, w, j, bf);
                    continue;
                }
                // a straight row: border, fill, border
                if bw > 0 {
                    span(self, 0, bw, j, bf);
                    span(self, w - bw, w, j, bf);
                }
                span(self, bw, w - bw, j, f);
                continue;
            }
            // a row of the top or bottom band: the straight middle, then the two corner runs from the distance
            if w > 2 * kx {
                span(self, kx, w - kx, j, if edge { bf } else { f });
            }
            let jt = j.min(h - 1 - j);
            if j != jt {
                continue;
            }
            for i in 0..kx {
                let dd = rr.dist(i as f32 + 0.5, jt as f32 + 0.5);
                let co = crate::shape::cover(dd);
                if co <= 0.0 {
                    continue;
                }
                let ci = if bw > 0 { crate::shape::cover(dd + bw as f32) } else { co };
                let px = crate::shape::mix(f, b, co, ci);
                // the four mirror images, once each (a box of odd size has one middle row and column)
                let (xr, yb) = (w - 1 - i, h - 1 - jt);
                span(self, i, i + 1, jt, px);
                if xr != i {
                    span(self, xr, xr + 1, jt, px);
                }
                if yb != jt {
                    span(self, i, i + 1, yb, px);
                    if xr != i {
                        span(self, xr, xr + 1, yb, px);
                    }
                }
            }
        }
        if p.hi.a() > 0 {
            self.highlight(r, rad, bw as f32 / s, p.hi);
        }
    }

    /// the 1 px light line just inside the top edge of a round shape, ending in the arcs the way the shape does (antialiased from the same
    /// distance as the plate; it used to stop at a hard end where the arc starts, which read as a flat step in the corner)
    pub fn highlight(&mut self, r: R, rad: i32, bw: f32, hi: C) {
        let d = self.dev(self.phys(r));
        let s = self.s;
        let bw = (bw * s).round().max(0.0) as i32;
        if d.empty() || hi.a() == 0 || d.h <= 2 * bw + 2 {
            return;
        }
        let rf = (crate::shape::effective_radius(rad, r.w as f32, r.h as f32) * s).min(d.w.min(d.h) as f32 / 2.0);
        let rr = crate::shape::RRect::new(0.0, 0.0, d.w as f32, d.h as f32, rf);
        let hi = self.eff(hi);
        let (cl, y) = (self.dclip(), d.y + bw);
        if y < cl.y || y >= cl.bottom() {
            return;
        }
        for x in 0..d.w {
            let ci = crate::shape::cover(rr.dist(x as f32 + 0.5, bw as f32 + 0.5) + bw as f32);
            let px = d.x + x;
            if ci > 0.0 && px >= cl.x && px < cl.right() {
                let i = y as usize * self.pw as usize + px as usize;
                self.blend_at(i, if ci >= 1.0 { hi } else { scale_premul(hi, ci) });
            }
        }
    }

    /// the glass plate of the Orbit look for programs that have no widget panel code (the auth dialog): blur under the shape, soft shadow of
    /// `spread` px, the fill, a 1 px border, the 1 px highlight along the top
    pub fn glass(&mut self, r: R, rad: i32, fill: C, border: C, highlight: C, spread: i32) {
        if spread > 0 {
            crate::shape::soft_shadow(self, r, rad, self.shade.alpha(1.0), 0.55, spread, 0);
        }
        if fill.a() < 255 {
            self.blur_round(r, rad);
        }
        self.plate(r, rad, &Coat::fill(fill).with_border(border, 1).with_highlight(highlight));
    }

    pub fn pxbox(&mut self, r: R, st: &BoxStyle) {
        if self.style.corners != Corners::Notch || self.style.shadow != Shadow::Hard {
            return self.box_styled(r, st);
        }
        let n = st.notch;
        // стеклянная панель с тенью — верхний уровень, под ней размытие
        if st.shadow > 0 && st.fill.a() < 255 {
            self.blur_rect(r, n);
        }
        if st.shadow > 0 && !st.pressed {
            self.notched_minus(R::new(r.x + st.shadow, r.y + st.shadow, r.w, r.h), r, n, self.shade);
        }
        self.notched(r, n, st.fill);
        if st.bevel {
            let hi = st.fill.lerp(C(0xffffffff), if st.pressed { 0.0 } else { 0.22 });
            let lo = st.fill.lerp(C(0xff000000), if st.pressed { 0.1 } else { 0.45 });
            self.fill(R::new(r.x + n, r.y, r.w - 2 * n, 1), hi);
            self.fill(R::new(r.x, r.y + n, 1, r.h - 2 * n), hi);
            self.fill(R::new(r.x + n, r.bottom() - 1, r.w - 2 * n, 1), lo);
            self.fill(R::new(r.right() - 1, r.y + n, 1, r.h - 2 * n), lo);
        }
        let s = st.stroke;
        if s > 0 && st.outline.a() > 0 {
            let o = st.outline;
            self.fill(R::new(r.x + n, r.y, r.w - 2 * n, s), o);
            self.fill(R::new(r.x + n, r.bottom() - s, r.w - 2 * n, s), o);
            self.fill(R::new(r.x, r.y + n, s, r.h - 2 * n), o);
            self.fill(R::new(r.right() - s, r.y + n, s, r.h - 2 * n), o);
            if n > s {
                let k = n - s;
                self.fill(R::new(r.x + s, r.y + s, k, k), o);
                self.fill(R::new(r.right() - n, r.y + s, k, k), o);
                self.fill(R::new(r.x + s, r.bottom() - n, k, k), o);
                self.fill(R::new(r.right() - n, r.bottom() - n, k, k), o);
            }
        }
    }

    /// pxbox не пиксельных стилей: те же стекло и обводка, а углы и тень — из стиля
    fn box_styled(&mut self, r: R, st: &BoxStyle) {
        let n = if self.style.corners == Corners::Square { 0 } else { st.notch };
        let rad = self.rad(r, n);
        if st.shadow > 0 && st.fill.a() < 255 {
            self.blur_rect(r, n);
        }
        if st.shadow > 0 && !st.pressed {
            match self.style.shadow {
                Shadow::Hard if rad > 0 => crate::shape::hard_shadow(self, r, rad, st.shadow, self.shade),
                Shadow::Hard => self.notched_minus(R::new(r.x + st.shadow, r.y + st.shadow, r.w, r.h), r, n, self.shade),
                Shadow::Soft => crate::shape::soft_shadow(self, r, rad, self.shade.alpha(1.0), 0.55, st.shadow * 3, 0),
                Shadow::Off => {}
            }
        }
        self.notched(r, n, st.fill);
        if st.bevel && self.style.bevel {
            let hi = st.fill.lerp(C(0xffffffff), if st.pressed { 0.0 } else { 0.22 });
            let lo = st.fill.lerp(C(0xff000000), if st.pressed { 0.1 } else { 0.45 });
            let m = n.max(rad);
            self.fill(R::new(r.x + m, r.y, r.w - 2 * m, 1), hi);
            self.fill(R::new(r.x, r.y + m, 1, r.h - 2 * m), hi);
            self.fill(R::new(r.x + m, r.bottom() - 1, r.w - 2 * m, 1), lo);
            self.fill(R::new(r.right() - 1, r.y + m, 1, r.h - 2 * m), lo);
        }
        let s = st.stroke;
        if s > 0 && st.outline.a() > 0 {
            match self.style.corners {
                Corners::Round if rad > s => self.round_ring(r, rad, s, st.outline),
                Corners::Notch => {
                    let o = st.outline;
                    self.fill(R::new(r.x + n, r.y, r.w - 2 * n, s), o);
                    self.fill(R::new(r.x + n, r.bottom() - s, r.w - 2 * n, s), o);
                    self.fill(R::new(r.x, r.y + n, s, r.h - 2 * n), o);
                    self.fill(R::new(r.right() - s, r.y + n, s, r.h - 2 * n), o);
                    if n > s {
                        let k = n - s;
                        self.fill(R::new(r.x + s, r.y + s, k, k), o);
                        self.fill(R::new(r.right() - n, r.y + s, k, k), o);
                        self.fill(R::new(r.x + s, r.bottom() - n, k, k), o);
                        self.fill(R::new(r.right() - n, r.bottom() - n, k, k), o);
                    }
                }
                _ => self.outline(r, st.outline, s),
            }
        }
    }

    /// иконка 7×7 из битмапа клетками cell (в сглаженных стилях — со скруглением; линейные значки —
    /// векторные, если они есть в vicon, иначе то же самое)
    pub fn icon(&mut self, name: &str, x: i32, y: i32, cell: i32, c: C) {
        if self.mirror && (vector_icons() || self.style.smooth) {
            // гладкие и векторные значки не отражаем: только место
            return self.unmirrored(x, 7 * cell, |cv, px| cv.icon(name, px - cv.ox, y, cell, c));
        }
        // the bar draws its 14 px icons at the size its thickness allows (a token, see baricons::px_for_bar), centred on the same cell
        let d = if cell == 2 { icon_px() - 14 } else { 0 };
        if vector_icons() && self.icon_vector(name, x - d / 2, y - d / 2, 7 * cell + d, c, St::FULL) {
            return;
        }
        if self.style.smooth {
            return self.icon_smooth(name, x, y, cell, c);
        }
        if let Some(rows) = icon7(name) {
            for (j, row) in rows.iter().enumerate() {
                for (i, ch) in row.bytes().enumerate() {
                    if ch == b'#' {
                        self.fill(R::new(x + i as i32 * cell, y + j as i32 * cell, cell, cell), c);
                    }
                }
            }
        }
    }
    /// a line icon in a size x size square (12, 14, 16, 22 px or any other) when the line style is on and the glyph exists; otherwise the
    /// pixel glyph in the nearest whole cells, centred in the square
    pub fn icon_px(&mut self, name: &str, x: i32, y: i32, size: i32, c: C) {
        if self.mirror && vector_icons() {
            return self.unmirrored(x, size, |cv, px| cv.icon_px(name, px - cv.ox, y, size, c));
        }
        if vector_icons() && self.icon_vector(name, x, y, size, c, St::FULL) {
            return;
        }
        let cell = (size / 7).max(1);
        let o = (size - 7 * cell) / 2;
        self.icon(name, x + o, y + o, cell, c)
    }
    /// a line icon of `size` px centred in `cell` (one shared centring: `vicon::centre`), in a state (waves, bars, fill, swing); false when
    /// the glyph is not in the line set
    pub fn icon_st(&mut self, name: &str, cell: R, size: i32, c: C, st: St) -> bool {
        let (x, y) = (cell.x + crate::vicon::centre(cell.w, size), cell.y + crate::vicon::centre(cell.h, size));
        if self.mirror {
            self.unmirrored(x, size, |cv, px| {
                cv.icon_vector(name, px - cv.ox, y, size, c, st);
            });
            return true;
        }
        self.icon_vector(name, x, y, size, c, st)
    }
    /// обычный (линейный) значок в квадрате size×size; false — такого нет, рисуй пиксельный
    fn icon_vector(&mut self, name: &str, x: i32, y: i32, size: i32, c: C, st: St) -> bool {
        let design = icon_design();
        // a ring or disc around the glyph is a pixel larger than the cell on every side
        let (x, y, size) = if design.grows() { (x - 1, y - 1, size + 2) } else { (x, y, size) };
        let tag = if design == crate::vicon::Design::Line { String::new() } else { format!("{}:", design.id()) };
        let key = if st == St::FULL { format!("v:{tag}{name}") } else { format!("v:{tag}{name}:{}:{}", st.key().0, st.key().1) };
        let c = match icon_tint(name) {
            Some(rgb) if design == crate::vicon::Design::Tinted && !ICON_LIGHT.load(std::sync::atomic::Ordering::Relaxed) => C((c.0 & 0xff00_0000) | rgb),
            _ => c,
        };
        let c = self.icon_container_behind(x, y, size, c);
        let src = self.eff(c);
        if self.s > 1.0 {
            // на крупном буфере значок рисуется контурами в его пикселях, а не растягивается блоками
            let (x0, y0) = (self.dx(x + self.ox), self.dx(y + self.oy));
            let dsize = (self.dx(x + self.ox + size) - x0).min(self.dx(y + self.oy + size) - y0).max(1);
            let cl = self.dclip();
            return ICONS.with(|m| {
                let mut m = m.borrow_mut();
                let cov = m.entry((key.clone(), dsize)).or_insert_with(|| crate::vicon::coverage_design(name, dsize, st, design).unwrap_or_default());
                if cov.len() != (dsize * dsize) as usize {
                    return false;
                }
                for j in 0..dsize {
                    for i in 0..dsize {
                        let v = cov[(j * dsize + i) as usize];
                        if v > 0 {
                            self.put_dev(x0 + i, y0 + j, if v == 255 { src } else { scale_premul(src, v as f32 / 255.0) }, cl);
                        }
                    }
                }
                true
            });
        }
        ICONS.with(|m| {
            let mut m = m.borrow_mut();
            let cov = m.entry((key.clone(), size)).or_insert_with(|| crate::vicon::coverage_design(name, size, st, design).unwrap_or_default());
            if cov.len() != (size * size) as usize {
                return false;
            }
            for j in 0..size {
                for i in 0..size {
                    let v = cov[(j * size + i) as usize];
                    if v > 0 {
                        self.put(x + i, y + j, if v == 255 { src } else { scale_premul(src, v as f32 / 255.0) });
                    }
                }
            }
            true
        })
    }
    /// the container of the icon at (x, y) of `size` px (shape and fill from `set_icon_container`), drawn centred on the glyph; returns the colour
    /// the glyph is drawn in (on a solid accent it is the dark or the light ink, whichever reads)
    fn icon_container_behind(&mut self, x: i32, y: i32, size: i32, c: C) -> C {
        let (shape, fill) = icon_container();
        if shape == 0 || shape >= crate::vicon::SHAPES.len() || icon_design().grows() {
            return c;
        }
        let (bw, bh) = crate::vicon::container_box(shape, size);
        let (bx, by) = (x - (bw - size) / 2, y - (bh - size) / 2);
        self.draw_container(bx, by, bw, bh, shape, fill, c)
    }

    /// the container of the bar's icons (shape and fill from `set_icon_container`) around a text module: drawn exactly in `r`
    pub fn text_container(&mut self, r: R, c: C) {
        let (shape, fill) = icon_container();
        if shape == 0 || shape >= crate::vicon::SHAPES.len() || r.w < 4 || r.h < 4 {
            return;
        }
        // a wide box (text) takes a capsule where a circle, ring or hexagon would shrink to its height
        let shape = if matches!(shape, 1 | 2 | 7) && r.w * 2 > r.h * 3 { 5 } else { shape };
        self.draw_container(r.x, r.y, r.w, r.h, shape, fill, c);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_container(&mut self, bx: i32, by: i32, bw: i32, bh: i32, shape: usize, fill: usize, c: C) -> C {
        let accent = C(ICON_ACCENT.load(std::sync::atomic::Ordering::Relaxed));
        let white = C(0xffff_ffff);
        // (colour of the body, colour of the line) for the fill; none draws the line only
        let (body, line, glyph): (Option<C>, Option<C>, C) = match fill {
            _ if shape == 2 => (None, Some(c.alpha(0.85)), c),
            0 => (None, None, c),
            2 => (Some(c.alpha(0.18)), None, c),
            3 => {
                let lum = (accent.0 >> 16 & 0xff) as f32 * 0.2126 + (accent.0 >> 8 & 0xff) as f32 * 0.7152 + (accent.0 & 0xff) as f32 * 0.0722;
                (Some(accent), None, if lum > 150.0 { C(0xff10_1014) } else { white })
            }
            4 => (Some(white.alpha(0.14)), Some(white.alpha(0.34)), c),
            _ => (None, Some(c.alpha(0.6)), c),
        };
        let (fm, em) = crate::vicon::container_masks(shape, bw, bh);
        let (fm, em, dw, dh, x0, y0) = if self.s > 1.0 {
            let (x0, y0) = (self.dx(bx + self.ox), self.dx(by + self.oy));
            let (dw, dh) = ((self.dx(bx + self.ox + bw) - x0).max(1), (self.dx(by + self.oy + bh) - y0).max(1));
            let (f, e) = crate::vicon::container_masks(shape, dw, dh);
            (f, e, dw, dh, x0, y0)
        } else {
            (fm, em, bw, bh, bx, by)
        };
        let cl = self.dclip();
        for j in 0..dh {
            for i in 0..dw {
                let idx = (j * dw + i) as usize;
                for (mask, col) in [(&fm, body), (&em, line)] {
                    let Some(col) = col else { continue };
                    let v = mask[idx];
                    if v == 0 {
                        continue;
                    }
                    let col = self.eff(col);
                    let px = if v == 255 { col } else { scale_premul(col, v as f32 / 255.0) };
                    if self.s > 1.0 {
                        self.put_dev(x0 + i, y0 + j, px, cl);
                    } else {
                        self.put(x0 + i, y0 + j, px);
                    }
                }
            }
        }
        glyph
    }
    fn icon_smooth(&mut self, name: &str, x: i32, y: i32, cell: i32, c: C) {
        let src = self.eff(c);
        let size = 7 * cell;
        if self.s > 1.0 {
            // покрытие считается в пикселях буфера: скруглённый значок не рассыпается на клетки
            let (x0, y0) = (self.dx(x + self.ox), self.dx(y + self.oy));
            let dcell = ((self.dx(x + self.ox + size) - x0) / 7).max(1);
            let dsize = 7 * dcell;
            let cl = self.dclip();
            ICONS.with(|m| {
                let mut m = m.borrow_mut();
                let cov = m.entry((format!("s:{name}"), dcell)).or_insert_with(|| icon7(name).map(|rows| smooth_glyph(rows, dcell)).unwrap_or_default());
                if cov.len() != (dsize * dsize) as usize {
                    return;
                }
                for j in 0..dsize {
                    for i in 0..dsize {
                        let v = cov[(j * dsize + i) as usize];
                        if v > 0 {
                            self.put_dev(x0 + i, y0 + j, if v == 255 { src } else { scale_premul(src, v as f32 / 255.0) }, cl);
                        }
                    }
                }
            });
            return;
        }
        ICONS.with(|m| {
            let mut m = m.borrow_mut();
            let key = (name.to_string(), cell);
            let cov = m.entry(key).or_insert_with(|| icon7(name).map(|rows| smooth_glyph(rows, cell)).unwrap_or_default());
            if cov.len() != (size * size) as usize {
                return;
            }
            for j in 0..size {
                for i in 0..size {
                    let v = cov[(j * size + i) as usize];
                    if v > 0 {
                        self.put(x + i, y + j, if v == 255 { src } else { scale_premul(src, v as f32 / 255.0) });
                    }
                }
            }
        });
    }

    /// батарейка клетками, как значки icon7: корпус 10×7 с фасками и «пипкой» (11 клеток в ширину),
    /// внутри 6 столбиков заряда; погасшие — цветом `empty`. frac > 0 зажигает хотя бы один
    pub fn battery(&mut self, x: i32, y: i32, cell: i32, frac: f32, colors: BatteryColors) {
        let BatteryColors { body, fill, empty } = colors;
        if vector_icons() {
            return self.battery_vector(x, y, cell, frac, colors);
        }
        let c = |i: i32, j: i32, w: i32, h: i32| R::new(x + i * cell, y + j * cell, w * cell, h * cell);
        for r in [c(1, 0, 8, 1), c(1, 6, 8, 1), c(0, 1, 1, 5), c(9, 1, 1, 5), c(10, 2, 1, 3)] {
            self.fill(r, body);
        }
        let lit = if frac <= 0.0 { 0 } else { ((frac.min(1.0) * 6.0).ceil() as i32).max(1) };
        for k in 0..6 {
            self.fill(c(2 + k, 2, 1, 3), if k < lit { fill } else { empty });
        }
    }
    /// батарейка в обычном стиле: скруглённый корпус, «пипка», заряд полосой; те же 11×7 клеток
    fn battery_vector(&mut self, x: i32, y: i32, cell: i32, frac: f32, colors: BatteryColors) {
        let BatteryColors { body, fill, empty } = colors;
        // на крупном буфере батарейка считается контурами в пикселях буфера, а не клетками
        let dev = self.s > 1.0;
        let c = cell as f32 * if dev { self.s } else { 1.0 };
        let cw = (11.0 * c).round() as i32;
        let ch = (7.0 * c).round() as i32;
        let (px0, py0) = if dev {
            let bx = if self.mirror { self.w - (x + self.ox) - cw } else { x + self.ox };
            (self.dx(bx), self.dx(y + self.oy))
        } else {
            (x, y)
        };
        let cl = self.dclip();
        use crate::vicon::Design as D;
        let design = icon_design();
        let s = match design {
            D::Bold => (c * 1.1).max(1.9),
            D::Filled => (c * 0.9).max(1.5),
            _ => (c * 0.8).max(1.3),
        };
        let (body, fill, empty) = (self.eff(body), self.eff(fill), self.eff(empty));
        let lit = frac.clamp(0.0, 1.0);
        let lit_w = if frac <= 0.0 { 0.0 } else { (6.0 * c * lit).max(c) };
        let mut paint = |px: i32, py: i32, color: u32, k: f32| {
            if k > 0.0 {
                let v = if k >= 1.0 { color } else { scale_premul(color, k) };
                if dev {
                    self.put_dev(px0 + px, py0 + py, v, cl);
                } else {
                    self.put(x + px, y + py, v);
                }
            }
        };
        for j in 0..ch {
            for i in 0..cw {
                let (fx, fy) = (i as f32 + 0.5, j as f32 + 0.5);
                let ring = crate::vicon::rect_cov(crate::vicon::RRect { x: s / 2.0, y: s / 2.0, w: 10.0 * c - s, h: 7.0 * c - s, r: c * 1.2, stroke: s }, fx, fy);
                let nub = crate::vicon::rect_cov(crate::vicon::RRect { x: 10.0 * c - 0.2, y: 2.0 * c, w: c + 0.2, h: 3.0 * c, r: c * 0.5, stroke: 0.0 }, fx, fy);
                // duotone: a soft body; filled: a solid body with the charge in a dark well
                let tint = match design {
                    D::Filled => crate::vicon::rect_cov(crate::vicon::RRect { x: 0.0, y: 0.0, w: 10.0 * c, h: 7.0 * c, r: c * 1.2, stroke: 0.0 }, fx, fy),
                    _ => 0.0,
                };
                paint(i, j, body, ring.max(nub).max(tint));
                let inner = crate::vicon::rect_cov(crate::vicon::RRect { x: 2.0 * c, y: 2.0 * c, w: 6.0 * c, h: 3.0 * c, r: c * 0.5, stroke: 0.0 }, fx, fy);
                let on = crate::vicon::rect_cov(crate::vicon::RRect { x: 2.0 * c, y: 2.0 * c, w: lit_w, h: 3.0 * c, r: c * 0.5, stroke: 0.0 }, fx, fy);
                paint(i, j, empty, (inner - on).max(0.0));
                paint(i, j, fill, on);
            }
        }
    }
    /// иконка по центру прямоугольника
    pub fn icon_in(&mut self, name: &str, r: R, cell: i32, c: C) {
        let s = 7 * cell;
        self.icon(name, r.x + crate::vicon::centre(r.w, s), r.y + crate::vicon::centre(r.h, s), cell, c);
    }

    pub fn image(&mut self, img: &Img, x: i32, y: i32, k: f32) {
        if self.mirror {
            return self.unmirrored(x, img.w, |cv, px| cv.image(img, px, y, k));
        }
        let k = k * self.opacity;
        if self.s > 1.0 {
            // буфер крупнее раскладки: картинку пересчитываем сразу в пикселях буфера, а не блоками
            let d = self.dev(R::new(x + self.ox, y + self.oy, img.w, img.h));
            return self.stretch(img, d, k, true);
        }
        for j in 0..img.h {
            for i in 0..img.w {
                let p = img.px[(j * img.w + i) as usize];
                if p >> 24 == 0 {
                    continue;
                }
                let p = if k >= 1.0 { p } else { scale_premul(p, k) };
                self.put(x + i, y + j, p);
            }
        }
    }

    /// a picture already made in buffer pixels (its size is `scale` times the layout size), put with its top left at the layout point (x, y):
    /// copied 1:1 instead of resampled on every frame. At scale 1 (and under a mirror) it is `image`
    pub fn image_px(&mut self, img: &Img, x: i32, y: i32, k: f32) {
        if self.s <= 1.0 || self.mirror {
            return self.image(img, x, y, k);
        }
        let d = self.dev(R::new(x + self.ox, y + self.oy, 1, 1));
        let o = R::new(d.x, d.y, img.w, img.h);
        let dd = o.inter(&self.dclip());
        if dd.empty() || img.px.len() < (img.w as usize) * (img.h as usize) {
            return;
        }
        let k = k * self.opacity;
        for yy in dd.y..dd.bottom() {
            let sy = (yy - o.y) as usize * img.w as usize;
            let row = yy as usize * self.pw as usize;
            for xx in dd.x..dd.right() {
                let p = img.px[sy + (xx - o.x) as usize];
                if p >> 24 == 0 {
                    continue;
                }
                let p = if k >= 1.0 { p } else { scale_premul(p, k) };
                let i = row + xx as usize;
                self.buf[i] = over(self.buf[i], p);
            }
        }
    }

    /// a picture stretched over `r` and clipped to its rounded rectangle of radius `rad` (photos, thumbnails, covers in round cards): the edge is the
    /// same signed distance as `plate` and `rounded` (shape::RRect), one pixel of coverage, drawn in buffer pixels at every scale, so the four corners
    /// mirror each other exactly and a plate of the same box lies flush under it. `k` is the opacity
    pub fn image_rrect(&mut self, img: &Img, r: R, rad: i32, k: f32) {
        self.image_rrect_in(img, r, r, rad, k);
    }

    /// the same, for a picture bigger than its window (a wallpaper covering a card): stretched over `r`, shown only inside the rounded rectangle `win`
    pub fn image_rrect_in(&mut self, img: &Img, r: R, win: R, rad: i32, k: f32) {
        if self.mirror {
            // a picture is not flipped: both rectangles go to their mirrored places and the canvas draws unmirrored
            let (w, ox) = (self.w, self.ox);
            let flip = |q: R| R::new(w - (q.x + ox) - q.w, q.y, q.w, q.h);
            let (rm, wm) = (flip(r), flip(win));
            return self.unmirrored(r.x, r.w, |cv, _| cv.image_rrect_in(img, rm, wm, rad, k));
        }
        if img.w <= 0 || img.h <= 0 || r.empty() || win.empty() || img.px.len() < (img.w as usize) * (img.h as usize) {
            return;
        }
        let d = self.dev(self.phys(r));
        let dw = self.dev(self.phys(win));
        let dd = d.inter(&dw).inter(&self.dclip());
        if d.empty() || dd.empty() {
            return;
        }
        let k = k * self.opacity;
        let rf = (crate::shape::effective_radius(rad, win.w as f32, win.h as f32) * self.s).min(dw.w.min(dw.h) as f32 / 2.0);
        let rr = crate::shape::RRect::new(0.0, 0.0, dw.w as f32, dw.h as f32, rf);
        let (iw, ih) = (img.w as usize, img.h as usize);
        let smooth = self.style.smooth;
        let (sx, sy) = (img.w as f32 / d.w as f32, img.h as f32 / d.h as f32);
        for yy in dd.y..dd.bottom() {
            let fy = (yy - d.y) as f32 * sy;
            let row = yy as usize * self.pw as usize;
            for xx in dd.x..dd.right() {
                let cov = crate::shape::cover(rr.dist((xx - dw.x) as f32 + 0.5, (yy - dw.y) as f32 + 0.5));
                if cov <= 0.0 {
                    continue;
                }
                let fx = (xx - d.x) as f32 * sx;
                let p = if smooth { bilinear(img, fx, fy) } else { img.px[(fy as usize).min(ih - 1) * iw + (fx as usize).min(iw - 1)] };
                if p >> 24 == 0 {
                    continue;
                }
                let f = cov * k;
                let p = if f >= 1.0 { p } else { scale_premul(p, f) };
                let i = row + xx as usize;
                self.buf[i] = over(self.buf[i], p);
            }
        }
    }

    /// картинка в прямоугольник буфера (пиксели буфера, не раскладки): соседом в пиксельном
    /// стиле, сглаженно — в гладком. blend — накладывать, иначе заменить; k — прозрачность
    fn stretch(&mut self, img: &Img, d: R, k: f32, blend: bool) {
        if img.w <= 0 || img.h <= 0 || d.w <= 0 || d.h <= 0 || img.px.len() < (img.w as usize) * (img.h as usize) {
            return;
        }
        let dd = d.inter(&self.dclip());
        if dd.empty() {
            return;
        }
        let (iw, ih) = (img.w as usize, img.h as usize);
        let smooth = self.style.smooth;
        let (sx, sy) = (img.w as f32 / d.w as f32, img.h as f32 / d.h as f32);
        for yy in dd.y..dd.bottom() {
            let fy = (yy - d.y) as f32 * sy;
            let row = yy as usize * self.pw as usize;
            for xx in dd.x..dd.right() {
                let fx = (xx - d.x) as f32 * sx;
                let p = if smooth {
                    bilinear(img, fx, fy)
                } else {
                    img.px[(fy as usize).min(ih - 1) * iw + (fx as usize).min(iw - 1)]
                };
                if blend {
                    if p >> 24 == 0 {
                        continue;
                    }
                    let p = if k >= 1.0 { p } else { scale_premul(p, k) };
                    let i = row + xx as usize;
                    self.buf[i] = over(self.buf[i], p);
                } else {
                    self.buf[row + xx as usize] = p;
                }
            }
        }
    }

    /// непрозрачная картинка 1:1 — построчным копированием (замороженный экран)
    pub fn blit(&mut self, img: &Img, x: i32, y: i32) {
        if self.mirror {
            return self.unmirrored(x, img.w, |cv, px| cv.blit(img, px, y));
        }
        let o = R::new(x + self.ox, y + self.oy, img.w, img.h);
        let d = self.clip.inter(&o);
        if d.empty() {
            return;
        }
        if self.s > 1.0 {
            return self.stretch(img, self.dev(o), 1.0, false);
        }
        let w = self.pw as usize;
        for row in d.y..d.bottom() {
            let sy = (row - o.y) as usize;
            let sx = (d.x - o.x) as usize;
            let src = &img.px[sy * img.w as usize + sx..sy * img.w as usize + sx + d.w as usize];
            let dst = row as usize * w + d.x as usize;
            self.buf[dst..dst + d.w as usize].copy_from_slice(src);
        }
    }

    /// картинка, растянутая без сглаживания в прямоугольник (обои, обложки)
    pub fn image_scaled(&mut self, img: &Img, r: R, k: f32) {
        if self.mirror {
            return self.unmirrored(r.x, r.w, |cv, px| cv.image_scaled(img, R::new(px, r.y, r.w, r.h), k));
        }
        if img.w == 0 || img.h == 0 || r.empty() {
            return;
        }
        let k = k * self.opacity;
        if self.s > 1.0 {
            let d = self.dev(self.phys(r));
            return self.stretch(img, d, k, true);
        }
        for j in 0..r.h {
            let sy = (j as i64 * img.h as i64 / r.h as i64) as i32;
            for i in 0..r.w {
                let sx = (i as i64 * img.w as i64 / r.w as i64) as i32;
                let p = img.px[(sy * img.w + sx) as usize];
                if p >> 24 == 0 {
                    continue;
                }
                let p = if k >= 1.0 { p } else { scale_premul(p, k) };
                self.put(r.x + i, r.y + j, p);
            }
        }
    }

    /// готовый кусок буфера (премножённый ARGB, sw × sh) на r с плавным масштабированием (билинейно): так виджет, нарисованный в своём
    /// размере, растягивается на карточку любого размера без ступенек и без вылезания содержимого за край
    pub fn image_smooth(&mut self, src: &[u32], sw: i32, sh: i32, r: R) {
        if self.mirror {
            return self.unmirrored(r.x, r.w, |cv, px| cv.image_smooth(src, sw, sh, R::new(px, r.y, r.w, r.h)));
        }
        if sw <= 0 || sh <= 0 || r.empty() || src.len() < (sw as usize) * (sh as usize) {
            return;
        }
        // the picture is exactly as big as its place (a cached sample at scale 1): no resampling, one pixel in, one pixel out
        if sw == r.w && sh == r.h && self.s <= 1.0 {
            let (x0, y0) = (self.dx(r.x + self.ox), self.dx(r.y + self.oy));
            let cl = self.dclip();
            let k = self.opacity;
            for j in 0..sh {
                for i in 0..sw {
                    let q = src[(j * sw + i) as usize];
                    if q >> 24 == 0 {
                        continue;
                    }
                    let q = if k >= 1.0 { q } else { scale_premul(q, k) };
                    self.put_dev(x0 + i, y0 + j, q, cl);
                }
            }
            return;
        }
        let k = self.opacity;
        for j in 0..r.h {
            let fy = ((j as f32 + 0.5) * sh as f32 / r.h as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
            let (y0, ty) = (fy.floor() as i32, fy.fract());
            let y1 = (y0 + 1).min(sh - 1);
            for i in 0..r.w {
                let fx = ((i as f32 + 0.5) * sw as f32 / r.w as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
                let (x0, tx) = (fx.floor() as i32, fx.fract());
                let x1 = (x0 + 1).min(sw - 1);
                let p = |x: i32, y: i32| src[(y * sw + x) as usize];
                let (p00, p10, p01, p11) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
                if (p00 | p10 | p01 | p11) >> 24 == 0 {
                    continue;
                }
                let mix = |shift: u32| {
                    let c = |q: u32| ((q >> shift) & 255) as f32;
                    let top = c(p00) + (c(p10) - c(p00)) * tx;
                    let bot = c(p01) + (c(p11) - c(p01)) * tx;
                    ((top + (bot - top) * ty).round() as u32).min(255) << shift
                };
                let q = mix(24) | mix(16) | mix(8) | mix(0);
                if q >> 24 == 0 {
                    continue;
                }
                let q = if k >= 1.0 { q } else { scale_premul(q, k) };
                self.put(r.x + i, r.y + j, q);
            }
        }
    }

    /// the size of the buffer in physical pixels (w x h at scale 1)
    /// the buffer size a canvas of this layout size and scale needs
    pub fn phys_of(w: i32, h: i32, s: f32) -> (i32, i32) {
        phys(w, h, s.max(1.0) as f64)
    }

    pub fn phys_size(&self) -> (i32, i32) {
        (self.pw, self.ph)
    }

    /// the physical pixels now lying under the layout rectangle `r` (the canvas offset and scale applied): a picture of a row that may leave the
    /// screen, to be laid back with `blit_dev` while it fades. None when the rectangle is not wholly inside the buffer, or the canvas is mirrored
    pub fn copy_dev(&self, r: R) -> Option<(Vec<u32>, i32, i32)> {
        if self.mirror || r.w <= 0 || r.h <= 0 {
            return None;
        }
        let (x0, y0) = (self.dx(r.x + self.ox), self.dx(r.y + self.oy));
        let (x1, y1) = (self.dx(r.x + self.ox + r.w), self.dx(r.y + self.oy + r.h));
        if x0 < 0 || y0 < 0 || x1 > self.pw || y1 > self.ph || x1 <= x0 || y1 <= y0 {
            return None;
        }
        let (w, h) = (x1 - x0, y1 - y0);
        let mut out = Vec::with_capacity((w * h) as usize);
        for j in y0..y1 {
            let a = (j * self.pw + x0) as usize;
            out.extend_from_slice(self.buf.get(a..a + w as usize)?);
        }
        Some((out, w, h))
    }

    /// a picture drawn in physical pixels (by a canvas of the same scale) laid on `r` as it is: no resampling, so text stays sharp at 1.25, 1.5, 2
    pub fn blit_dev(&mut self, src: &[u32], sw: i32, sh: i32, r: R) {
        if self.mirror || self.s <= 1.0 {
            return self.image_smooth(src, sw, sh, r);
        }
        if sw <= 0 || sh <= 0 || src.len() < (sw as usize) * (sh as usize) {
            return;
        }
        let (x0, y0) = (self.dx(r.x + self.ox), self.dx(r.y + self.oy));
        let cl = self.dclip();
        let k = self.opacity;
        for j in 0..sh {
            for i in 0..sw {
                let q = src[(j * sw + i) as usize];
                if q >> 24 == 0 {
                    continue;
                }
                let q = if k >= 1.0 { q } else { scale_premul(q, k) };
                self.put_dev(x0 + i, y0 + j, q, cl);
            }
        }
    }

    /// a ready premultiplied ARGB picture (sw x sh) turned by `angle` (radians, clockwise) and scaled by `scale` about its centre,
    /// which lands on (cx, cy): the card hand of the wallpaper deck. Output pixels are whole; the source is read bilinearly and
    /// outside it is clear, so the edge of the turned card is soft instead of stepped
    #[allow(clippy::too_many_arguments)]
    pub fn image_xform(&mut self, src: &[u32], sw: i32, sh: i32, cx: i32, cy: i32, angle: f32, scale: f32, k: f32) {
        if self.mirror {
            let cx = self.w - 1 - cx;
            let a = -angle;
            self.mirror = false;
            self.image_xform(src, sw, sh, cx, cy, a, scale, k);
            self.mirror = true;
            return;
        }
        if sw <= 0 || sh <= 0 || scale <= 0.0 || src.len() < (sw as usize) * (sh as usize) {
            return;
        }
        let k = k * self.opacity;
        let (sn, cs) = angle.sin_cos();
        let (hw, hh) = (sw as f32 * 0.5 * scale, sh as f32 * 0.5 * scale);
        let ex = (hw * cs.abs() + hh * sn.abs()).ceil() as i32 + 1;
        let ey = (hw * sn.abs() + hh * cs.abs()).ceil() as i32 + 1;
        let bb = R::new(cx - ex, cy - ey, 2 * ex, 2 * ey).inter(&R::new(0, 0, self.w, self.h));
        let inv = 1.0 / scale;
        let at = |x: i32, y: i32| -> u32 {
            if x < 0 || y < 0 || x >= sw || y >= sh {
                0
            } else {
                src[(y * sw + x) as usize]
            }
        };
        // the common case (scale 1.0): the same arithmetic as the general loop below, without the per-pixel calls to floor/round (no SSE4.1 in the
        // baseline build: each was a library call), `put` and the clip test, and only over the part of the box the clip lets through
        if self.s == 1.0 {
            let cl = self.dclip();
            let pw = self.pw as usize;
            let (y0, y1) = (cl.y.max(0) as usize, (cl.bottom().max(0) as usize).min(self.buf.len() / pw.max(1)));
            if y1 > y0 {
                let it = Xform { src, sw, sh, cx, cy, angle, scale, k };
                xform_band(&mut self.buf[y0 * pw..y1 * pw], pw, y0 as i32, (y1 - y0) as i32, cl, self.ox, self.oy, &it);
            }
            return;
        }
        for y in bb.y..bb.bottom() {
            for x in bb.x..bb.right() {
                let (dx, dy) = ((x - cx) as f32 + 0.5, (y - cy) as f32 + 0.5);
                // back into the card: turn by -angle, undo the scale
                let u = (dx * cs + dy * sn) * inv + sw as f32 * 0.5 - 0.5;
                let v = (-dx * sn + dy * cs) * inv + sh as f32 * 0.5 - 0.5;
                if u < -1.0 || v < -1.0 || u > sw as f32 || v > sh as f32 {
                    continue;
                }
                let (x0, y0) = (u.floor() as i32, v.floor() as i32);
                let (tx, ty) = (u - x0 as f32, v - y0 as f32);
                let (p00, p10, p01, p11) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
                if (p00 | p10 | p01 | p11) >> 24 == 0 {
                    continue;
                }
                let mix = |shift: u32| {
                    let c = |q: u32| ((q >> shift) & 255) as f32;
                    let top = c(p00) + (c(p10) - c(p00)) * tx;
                    let bot = c(p01) + (c(p11) - c(p01)) * tx;
                    ((top + (bot - top) * ty).round() as u32).min(255) << shift
                };
                let q = mix(24) | mix(16) | mix(8) | mix(0);
                if q >> 24 == 0 {
                    continue;
                }
                let q = if k >= 1.0 { q } else { scale_premul(q, k) };
                self.put(x, y, q);
            }
        }
    }

    /// several turned pictures one after the other over the same canvas (the card hand of the wallpaper deck). Same result as `image_xform` for each in
    /// order, but the rows of the clip are shared out between a few threads and each thread lays every picture over its own rows (a 1080p hand is a
    /// million blended pixels per frame, which on one core is longer than a frame of a 144 Hz screen)
    pub fn image_xform_batch(&mut self, items: &[Xform]) {
        let threaded = !self.mirror && self.s == 1.0 && items.len() > 1;
        if !threaded {
            for it in items {
                self.image_xform(it.src, it.sw, it.sh, it.cx, it.cy, it.angle, it.scale, it.k);
            }
            return;
        }
        let op = self.opacity;
        let list: Vec<Xform> = items.iter().filter(|it| it.sw > 0 && it.sh > 0 && it.scale > 0.0 && it.src.len() >= (it.sw as usize) * (it.sh as usize)).map(|it| Xform { k: it.k * op, ..*it }).collect();
        let cl = self.dclip();
        let pw = self.pw as usize;
        let (y0, y1) = (cl.y.max(0) as usize, (cl.bottom().max(0) as usize).min(self.buf.len() / pw.max(1)));
        if list.is_empty() || y1 <= y0 {
            return;
        }
        let (ox, oy) = (self.ox, self.oy);
        // only the rows the pictures can reach are shared out (a hand sits in the lower third: equal bands of the whole clip would leave most threads idle)
        let (mut top, mut bot) = (i32::MAX, i32::MIN);
        for it in &list {
            let (sn, cs) = it.angle.sin_cos();
            let (hw, hh) = (it.sw as f32 * 0.5 * it.scale, it.sh as f32 * 0.5 * it.scale);
            let ey = (hw * sn.abs() + hh * cs.abs()).ceil() as i32 + 1;
            top = top.min(it.cy - ey + oy);
            bot = bot.max(it.cy + ey + oy);
        }
        let (y0, y1) = (y0.max(top.max(0) as usize), y1.min(bot.max(0) as usize));
        if y1 <= y0 {
            return;
        }
        let rows = y1 - y0;
        // one thread per about 48 rows, and never more than a few: the work is short, and the machine has other things to do
        let n = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 6).min(rows / 48).max(1);
        let per = rows.div_ceil(n);
        let band = &mut self.buf[y0 * pw..y1 * pw];
        if n == 1 {
            for it in &list {
                xform_band(band, pw, y0 as i32, rows as i32, cl, ox, oy, it);
            }
            return;
        }
        std::thread::scope(|sc| {
            let list = &list;
            let mut chunks = band.chunks_mut(per * pw).enumerate();
            let first = chunks.next();
            for (bi, chunk) in chunks {
                let r0 = (y0 + bi * per) as i32;
                sc.spawn(move || {
                    let h = (chunk.len() / pw) as i32;
                    for it in list {
                        xform_band(chunk, pw, r0, h, cl, ox, oy, it);
                    }
                });
            }
            if let Some((bi, chunk)) = first {
                let r0 = (y0 + bi * per) as i32;
                let h = (chunk.len() / pw) as i32;
                for it in list {
                    xform_band(chunk, pw, r0, h, cl, ox, oy, it);
                }
            }
        });
    }

    /// everything drawn so far, scaled by `scale` about the layout point (cx, cy): the grow of a popup that comes out of its trigger
    /// (motion.rs `Frame::scale`). The copy is read bilinearly and the edge of the scaled picture is soft; with `scale` 1 nothing is touched
    pub fn zoom_about(&mut self, cx: f32, cy: f32, scale: f32) {
        if (scale - 1.0).abs() < 0.002 || scale <= 0.0 {
            return;
        }
        let (pw, ph) = (self.pw, self.ph);
        if self.buf.len() < (pw * ph) as usize {
            return;
        }
        let src: Vec<u32> = self.buf[..(pw * ph) as usize].to_vec();
        let (ax, ay) = ((cx + self.ox as f32) * self.s, (cy + self.oy as f32) * self.s);
        let inv = 1.0 / scale;
        let at = |x: i32, y: i32| -> u32 {
            if x < 0 || y < 0 || x >= pw || y >= ph {
                0
            } else {
                src[(y * pw + x) as usize]
            }
        };
        for y in 0..ph {
            for x in 0..pw {
                let u = (x as f32 + 0.5 - ax) * inv + ax - 0.5;
                let v = (y as f32 + 0.5 - ay) * inv + ay - 0.5;
                let (x0, y0) = (u.floor() as i32, v.floor() as i32);
                let (tx, ty) = (u - x0 as f32, v - y0 as f32);
                let (p00, p10, p01, p11) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
                let mix = |shift: u32| {
                    let c = |q: u32| ((q >> shift) & 255) as f32;
                    let top = c(p00) + (c(p10) - c(p00)) * tx;
                    let bot = c(p01) + (c(p11) - c(p01)) * tx;
                    ((top + (bot - top) * ty).round() as u32).min(255) << shift
                };
                self.buf[(y * pw + x) as usize] = mix(24) | mix(16) | mix(8) | mix(0);
            }
        }
    }

    /// картинка ближайшим соседом на r без смешивания и прозрачности (обои на весь экран):
    /// строка картинки пересчитывается один раз, её повтор — копия готовой строки, при равной
    /// ширине — копия строки целиком. На 1080p это ~1 мс против ~10 у image_scaled
    pub fn image_fast(&mut self, img: &Img, r: R) {
        if self.mirror {
            return self.unmirrored(r.x, r.w, |cv, px| cv.image_fast(img, R::new(px, r.y, r.w, r.h)));
        }
        if img.w <= 0 || img.h <= 0 || r.empty() || img.px.len() < (img.w as usize) * (img.h as usize) {
            return;
        }
        let o = R::new(r.x + self.ox, r.y + self.oy, r.w, r.h);
        let d = o.inter(&self.clip);
        if d.empty() {
            return;
        }
        if self.s > 1.0 {
            return self.stretch(img, self.dev(o), 1.0, false);
        }
        let (w, n, iw) = (self.pw as usize, d.w as usize, img.w as usize);
        let xs: Vec<usize> = (d.x..d.right()).map(|x| (((x - o.x) as i64 * img.w as i64 / o.w as i64) as usize).min(iw - 1)).collect();
        let mut prev: Option<(i32, usize)> = None;
        for y in d.y..d.bottom() {
            let sy = (((y - o.y) as i64 * img.h as i64 / o.h as i64) as i32).clamp(0, img.h - 1);
            let row = y as usize * w + d.x as usize;
            if let Some((py, prow)) = prev.filter(|p| p.0 == sy) {
                self.buf.copy_within(prow..prow + n, row);
                prev = Some((py, row));
                continue;
            }
            let src = &img.px[sy as usize * iw..(sy as usize + 1) * iw];
            for (p, &sx) in self.buf[row..row + n].iter_mut().zip(&xs) {
                *p = src[sx];
            }
            prev = Some((sy, row));
        }
    }

    /// a fill whose edge fades out over `feather` pixels (rings of falling alpha around a solid core): no visible box edge
    pub fn fill_soft(&mut self, r: R, c: C, feather: i32) {
        let a = c.a() as f32;
        for k in 0..feather {
            // ring k lies (feather - k) pixels outside the core; the alpha rises smoothly from the outer edge to the core
            let (o, i) = (feather - k, feather - k - 1);
            let t = (k as f32 + 1.0) / (feather as f32 + 1.0);
            let ring = C((c.0 & 0x00ff_ffff) | (((a * t * t * (3.0 - 2.0 * t)) as u32) << 24));
            let (ox, oy, ow, oh) = (r.x - o, r.y - o, r.w + 2 * o, r.h + 2 * o);
            let (ix, iy, iw, ih) = (r.x - i, r.y - i, r.w + 2 * i, r.h + 2 * i);
            self.fill(R::new(ox, oy, ow, iy - oy), ring);
            self.fill(R::new(ox, iy + ih, ow, oy + oh - (iy + ih)), ring);
            self.fill(R::new(ox, iy, ix - ox, ih), ring);
            self.fill(R::new(ix + iw, iy, ox + ow - (ix + iw), ih), ring);
        }
        self.fill(r, c);
    }

    /// the readability guard's second pass: the text found by the first pass (`collect`) is grouped into blocks (texts closer than `CARD_GAP`
    /// belong together) and each block gets one soft card of colour `c` behind it. The panel keeps the opacity chosen; the content sits on a card
    pub fn paint_cards(&mut self, c: C) {
        let rects = self.collect.take().unwrap_or_default();
        let (ox, oy) = (self.ox, self.oy);
        (self.ox, self.oy) = (0, 0);
        // RG-1: ONE even plate under the whole surface, a little inside the frame, never a patch per block of text: patches made a see-through
        // panel look stained and ragged (owner 2026-12-22). A surface with no text gets no plate.
        if !rects.is_empty() {
            self.fill_soft(R::new(CARD_FRAME, CARD_FRAME, self.w - 2 * CARD_FRAME, self.h - 2 * CARD_FRAME), c, CARD_FRAME);
        }
        (self.ox, self.oy) = (ox, oy);
    }

    // ── текст ───────────────────────────────────────────────────────────────
    /// строка от левого края; y — верх строки высотой face.line(). Возвращает ширину.
    pub fn text(&mut self, fonts: &mut Fonts, face: Face, x: i32, y: i32, s: &str, c: C) -> i32 {
        if self.mirror {
            // строка не переворачивается: отражается её место
            let w = fonts.width(face, s);
            return self.unmirrored(x, w, |cv, px| cv.text(fonts, face, px - cv.ox, y, s, c));
        }
        if self.collect.is_some() {
            // the readability guard's first pass: remember where this text lies (also with `NO_TEXT`, which the readability lab uses)
            let (w, h) = (fonts.width(face, s), fonts.line(face));
            let r = R::new(x + self.ox, y + self.oy, w, h);
            if w > 0 {
                if let Some(v) = self.collect.as_mut() {
                    v.push(r);
                }
            }
        }
        if let Some(sh) = self.text_shade {
            // сдвиг — на «пиксель» шрифта: у Tiny5 это 1/8 кегля, у мелкого текста — 1 px
            let d = (fonts.line(face) / 16).max(1);
            self.glyphs(fonts, face, x + d, y + d, s, sh);
        }
        // the lowest text counts for the length of a scrolled page, like the zones do
        self.reach = self.reach.max(y + fonts.line(face));
        let w = self.glyphs(fonts, face, x, y, s, c);
        if WATCH.load(std::sync::atomic::Ordering::Relaxed) {
            // знак без глифа (или с пустым) — пустота на экране: в отчёт `shot --fit`
            // невидимые по замыслу знаки (соединитель эмодзи, селекторы начертания, нулевая ширина, метки направления) глифа не имеют
            // эмодзи и арабское письмо берут системные шрифты: в проверочной среде их нет, и это не ошибка надписи
            let system_font = |c: &char| matches!(*c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF | 0x1F000..=0x1FAFF | 0x2600..=0x27BF);
            let invisible = |c: &char| system_font(c) || matches!(*c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0xFE00..=0xFE0F | 0xE0100..=0xE01EF);
            for ch in s.chars().filter(|c| !c.is_whitespace() && !c.is_control() && !invisible(c)) {
                if !fonts.glyph(face, ch).is_some_and(|g| g.w > 0) {
                    if let Ok(mut m) = NOGLYPH.lock() {
                        if !m.iter().any(|(c, _)| *c == ch) {
                            m.push((ch, s.chars().take(40).collect()));
                        }
                    }
                }
            }
        }
        if WATCH.load(std::sync::atomic::Ordering::Relaxed) && w > 0 {
            let r = R::new(x + self.ox, y + self.oy, w, fonts.line(face));
            if let Ok(mut l) = LAID.lock() {
                l.push(Laid { r, clip: self.clip, buf: self.buf.as_ptr() as usize, s: s.to_string(), cut: false, fit: 0, layer: LAYER.load(std::sync::atomic::Ordering::Relaxed) });
            }
        }
        w
    }

    fn glyphs(&mut self, fonts: &mut Fonts, face: Face, x: i32, y: i32, s: &str, c: C) -> i32 {
        let no_text = NO_TEXT.load(std::sync::atomic::Ordering::Relaxed);
        let col = self.eff(c);
        let mut pen = x;
        let base = y + fonts.ascent(face);
        let vis = crate::rtl::visual(s);
        let dev = self.s;
        let cl = self.dclip();
        // покрытие знака — в пикселях буфера: при масштабе 1.25 текст рисуется в родном разрешении
        // экрана, а не растягивается клетками (шаг пера остаётся в пикселях раскладки)
        for ch in vis.chars() {
            if ch == '\n' {
                continue;
            }
            let g = fonts.glyph_at(face, ch, dev);
            if let Some(g) = g {
                let gx = self.dx(pen + self.ox) + g.left;
                let gy = self.dx(base + self.oy) + g.top;
                for j in 0..g.h {
                    for i in 0..g.w {
                        let cov = g.cov[(j * g.w + i) as usize];
                        if cov == 0 || no_text {
                            continue;
                        }
                        let p = if cov == 255 { col } else { scale_premul(col, cov as f32 / 255.0) };
                        self.put_dev(gx + i, gy + j, p, cl);
                    }
                }
                pen += g.adv;
            }
        }
        pen - x
    }

    /// a vector shape painted at the screen's own resolution (sharp at every scale, 1.25 and 1.5 included): `dist(x, y)` is the signed distance in
    /// layout px (negative inside) of the point (x, y) measured from the top-left corner of `r`; the edge is one device pixel of coverage
    pub fn shape(&mut self, r: R, c: C, dist: impl Fn(f32, f32) -> f32) {
        if self.mirror || c.a() == 0 {
            return;
        }
        let col = self.eff(c);
        let (s, cl) = (self.s, self.dclip());
        let (ox, oy) = ((r.x + self.ox) as f32 * s, (r.y + self.oy) as f32 * s);
        let (x0, y0) = (ox.round() as i32, oy.round() as i32);
        let (x1, y1) = (((r.x + r.w + self.ox) as f32 * s).round() as i32, ((r.y + r.h + self.oy) as f32 * s).round() as i32);
        for dy in y0..y1 {
            for dx in x0..x1 {
                let d = dist((dx as f32 + 0.5 - ox) / s, (dy as f32 + 0.5 - oy) / s);
                let cov = (0.5 - d * s).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.put_dev(dx, dy, if cov >= 1.0 { col } else { scale_premul(col, cov) }, cl);
                }
            }
        }
    }

    /// a line turned a quarter turn anticlockwise: it reads from the bottom up, the letter tops point left. (x, y) is the top-left of the
    /// box that is face.line() wide and as tall as the text; returns the text length. Same glyphs, same coverage, whole device pixels
    pub fn text_up(&mut self, fonts: &mut Fonts, face: Face, x: i32, y: i32, s: &str, c: C) -> i32 {
        let len = fonts.width(face, s);
        if NO_TEXT.load(std::sync::atomic::Ordering::Relaxed) || self.mirror {
            return len;
        }
        let col = self.eff(c);
        let dev = self.s;
        let cl = self.dclip();
        let bx = self.dx(x + self.ox + fonts.ascent(face));
        let mut pen = self.dx(y + self.oy + len);
        for ch in crate::rtl::visual(s).chars() {
            let Some(g) = fonts.glyph_at(face, ch, dev) else { continue };
            let (gw, gh, gl, gt, adv) = (g.w, g.h, g.left, g.top, g.adv);
            for j in 0..gh {
                for i in 0..gw {
                    let cov = g.cov[(j * gw + i) as usize];
                    if cov == 0 {
                        continue;
                    }
                    let p = if cov == 255 { col } else { scale_premul(col, cov as f32 / 255.0) };
                    self.put_dev(bx + gt + j, pen - (gl + i) - 1, p, cl);
                }
            }
            pen -= self.dx(adv);
        }
        len
    }

    /// текст, отцентрированный по вертикали в r; обрезается многоточием по ширине r
    pub fn text_in(&mut self, fonts: &mut Fonts, face: Face, r: R, s: &str, c: C) -> i32 {
        let y = r.y + (r.h - fonts.line(face)) / 2;
        if fonts.width(face, s) <= r.w {
            self.text(fonts, face, r.x, y, s, c)
        } else {
            let e = fonts.elide(face, s, r.w);
            let w = self.text(fonts, face, r.x, y, &e, c);
            laid_cut(s);
            w
        }
    }
    pub fn text_center(&mut self, fonts: &mut Fonts, face: Face, r: R, s: &str, c: C) -> i32 {
        let w = fonts.width(face, s).min(r.w);
        self.text_in(fonts, face, R::new(r.x + (r.w - w) / 2, r.y, w, r.h), s, c)
    }
    pub fn text_right(&mut self, fonts: &mut Fonts, face: Face, r: R, s: &str, c: C) -> i32 {
        let w = fonts.width(face, s).min(r.w);
        self.text_in(fonts, face, R::new(r.right() - w, r.y, w, r.h), s, c)
    }
    /// перенос по словам; возвращает высоту
    pub fn text_wrap(&mut self, fonts: &mut Fonts, face: Face, r: R, s: &str, c: C, max_lines: usize) -> i32 {
        let lines = fonts.wrap(face, s, r.w, max_lines);
        let lh = fonts.line(face) + 2;
        for (i, l) in lines.iter().enumerate() {
            self.text(fonts, face, r.x, r.y + i as i32 * lh, l, c);
        }
        // не влезло в max_lines: хвост пропал
        let solid = |t: &str| t.chars().filter(|c| !c.is_whitespace()).count();
        if WATCH.load(std::sync::atomic::Ordering::Relaxed) && lines.iter().map(|l| solid(l)).sum::<usize>() < solid(s) {
            laid_cut(s);
        }
        lines.len() as i32 * lh
    }

    // ── составные элементы ───────────────────────────────────────────────
    /// шапка окна: матовая полоса и линия снизу
    pub fn header(&mut self, t: &Theme, r: R) {
        self.blur_rect(r, 0);
        self.fill(r, t.glass_panel());
        self.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.border);
    }

    /// сегментная шкала с блеском сверху; пустые клетки видны
    pub fn gauge(&mut self, r: R, segments: i32, value: f32, c: C, empty: C, gap: i32) {
        let v = value.clamp(0.0, 1.0);
        if !self.style.cells {
            self.notched(r, 2, empty);
            let fw = (r.w as f32 * v).round() as i32;
            if fw > 0 {
                self.notched(R::new(r.x, r.y, fw, r.h), 2, c);
            }
            return;
        }
        let cw = r.w / segments.max(1);
        for i in 0..segments {
            let x = r.x + i * cw;
            let cell = R::new(x, r.y, cw - gap, r.h);
            self.fill(cell, empty);
            let amount = (v * segments as f32 - i as f32).clamp(0.0, 1.0);
            let fw = (cell.w as f32 * amount).round() as i32;
            if fw > 0 {
                self.fill(R::new(x, r.y, fw, r.h), c);
                self.fill(R::new(x, r.y, fw, 1), c.lerp(C(0xffffffff), 0.35));
            }
        }
    }

    /// пунктирный разделитель бара
    pub fn sep(&mut self, x: i32, cy: i32, c: C) {
        for i in 0..4 {
            self.fill(R::new(x, cy - 8 + i * 4, 2, 2), c);
        }
    }
}

/// one picture to turn and lay over the canvas (`Canvas::image_xform` and `image_xform_batch`)
#[derive(Clone, Copy)]
pub struct Xform<'a> {
    pub src: &'a [u32],
    pub sw: i32,
    pub sh: i32,
    pub cx: i32,
    pub cy: i32,
    pub angle: f32,
    pub scale: f32,
    pub k: f32,
}

/// the turned picture over the rows `r0 .. r0 + band_rows` of the device buffer (`buf` holds exactly those rows, `pw` wide): the whole clip at once for
/// `image_xform`, or one horizontal band of it for a thread of `image_xform_batch`. Layout y is device y minus `oy`
#[allow(clippy::too_many_arguments)]
fn xform_band(buf: &mut [u32], pw: usize, r0: i32, band_rows: i32, cl: R, ox: i32, oy: i32, it: &Xform) {
    let Xform { src, sw, sh, cx, cy, angle, scale, k } = *it;
    let (sn, cs) = angle.sin_cos();
    let (hw, hh) = (sw as f32 * 0.5 * scale, sh as f32 * 0.5 * scale);
    let ex = (hw * cs.abs() + hh * sn.abs()).ceil() as i32 + 1;
    let ey = (hw * sn.abs() + hh * cs.abs()).ceil() as i32 + 1;
    let bb = R::new(cx - ex, cy - ey, 2 * ex, 2 * ey);
    let inv = 1.0 / scale;
    let at = |x: i32, y: i32| -> u32 {
        if x < 0 || y < 0 || x >= sw || y >= sh {
            0
        } else {
            src[(y * sw + x) as usize]
        }
    };
    // the clip, cut to this band, in layout coordinates
    let band = R::new(cl.x, r0, cl.w, band_rows).inter(&cl);
    let vis = bb.inter(&R::new(band.x - ox, band.y - oy, band.w, band.h));
        let (fw, fh) = (sw as f32, sh as f32);
        let flo = |v: f32| -> i32 {
            let t = v as i32;
            if (t as f32) > v {
                t - 1
            } else {
                t
            }
        };
        // two channels at a time in one word (0x00RR00BB and 0x00AA00GG): a blend of two pixels is one multiply-add per word, the lanes are 16 bits
        // wide and never carry into each other (255 * 256 < 65536). Weights are 8-bit; each stage rounds to nearest (so within one level of the float version)
        const M: u32 = 0x00ff_00ff;
        let lerp = |a: u32, b: u32, w: u32| -> u32 { ((a * (256 - w) + b * w + 0x0080_0080) >> 8) & M };
        let k8 = if k >= 1.0 { 256 } else { (k * 256.0 + 0.5) as u32 };
        let (cu, cv_) = (cs * inv, -sn * inv);
        for y in vis.y..vis.bottom() {
            let dy = (y - cy) as f32 + 0.5;
            let row = (y + oy - r0) as usize * pw;
            // the columns of this row that can land inside the card (u and v are straight lines in x): the rest of the turned box is not even looked at
            let (u0, v0) = (((vis.x - cx) as f32 + 0.5) * cu + dy * sn * inv + fw * 0.5 - 0.5, ((vis.x - cx) as f32 + 0.5) * cv_ + dy * cs * inv + fh * 0.5 - 0.5);
            let (mut xa, mut xb) = (0i32, vis.w);
            for (b0, d, hi) in [(u0, cu, fw), (v0, cv_, fh)] {
                if d.abs() < 1e-6 {
                    if b0 < -1.0 || b0 > hi {
                        xb = 0;
                    }
                } else {
                    let (p, q) = ((-1.0 - b0) / d, (hi - b0) / d);
                    let (lo, up) = if p < q { (p, q) } else { (q, p) };
                    xa = xa.max(lo.floor() as i32 - 1);
                    xb = xb.min(up.ceil() as i32 + 2);
                }
            }
            for x in (vis.x + xa.max(0))..(vis.x + xb.min(vis.w)) {
                let dx = (x - cx) as f32 + 0.5;
                let u = (dx * cs + dy * sn) * inv + fw * 0.5 - 0.5;
                let v = (-dx * sn + dy * cs) * inv + fh * 0.5 - 0.5;
                if u < -1.0 || v < -1.0 || u > fw || v > fh {
                    continue;
                }
                let (x0, y0) = (flo(u), flo(v));
                let wx = (((u - x0 as f32) * 256.0) as u32).min(255);
                let wy = (((v - y0 as f32) * 256.0) as u32).min(255);
                let (p00, p10, p01, p11) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
                if (p00 | p10 | p01 | p11) >> 24 == 0 {
                    continue;
                }
                let rb = lerp(lerp(p00 & M, p10 & M, wx), lerp(p01 & M, p11 & M, wx), wy);
                let ag = lerp(lerp((p00 >> 8) & M, (p10 >> 8) & M, wx), lerp((p01 >> 8) & M, (p11 >> 8) & M, wx), wy);
                let (rb, ag) = if k8 >= 256 { (rb, ag) } else { (((rb * k8 + 0x0080_0080) >> 8) & M, ((ag * k8 + 0x0080_0080) >> 8) & M) };
                let q = ag << 8 | rb;
                if q >> 24 == 0 {
                    continue;
                }
                let i = row + (x + ox) as usize;
                buf[i] = over(buf[i], q);
            }
        }
}


/// src поверх d (оба предумножены)
/// `over` для целой строки одним цветом: два канала за раз в одном слове. Тот же результат, что у `over`, до бита
/// (проверено перебором): деление на 255 с округлением — ((x+127) + ((x+127)>>8) + 1) >> 8
pub fn over_row(row: &mut [u32], src: u32) {
    let sa = src >> 24;
    if sa == 0 {
        return;
    }
    if sa == 255 {
        row.fill(src);
        return;
    }
    let inv = 255 - sa;
    let (srb, sag) = (src & 0x00ff_00ff, (src >> 8) & 0x00ff_00ff);
    // x/255 по каналам-половинкам слова; каждая половинка < 65536, переносов между ними нет
    let div = |x: u32| {
        let t = x + 0x007f_007f;
        ((t + ((t >> 8) & 0x00ff_00ff) + 0x0001_0001) >> 8) & 0x00ff_00ff
    };
    // сумма с потолком 255 в каждой половинке
    let sat = |v: u32| (v | (((v >> 8) & 0x0001_0001) * 255)) & 0x00ff_00ff;
    for p in row {
        let d = *p;
        let rb = sat(srb + div((d & 0x00ff_00ff) * inv));
        let ag = sat(sag + div(((d >> 8) & 0x00ff_00ff) * inv));
        *p = ag << 8 | rb;
    }
}

#[inline]
pub fn over(d: u32, src: u32) -> u32 {
    let sa = src >> 24;
    if sa == 255 {
        return src;
    }
    if sa == 0 {
        return d;
    }
    let inv = 255 - sa;
    let ch = |s: u32| {
        let sv = (src >> s) & 255;
        let dv = (d >> s) & 255;
        ((sv + (dv * inv + 127) / 255).min(255)) << s
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

#[inline]
pub fn scale_premul(p: u32, k: f32) -> u32 {
    let m = |s: u32| ((((p >> s) & 255) as f32 * k).round() as u32).min(255) << s;
    m(24) | m(16) | m(8) | m(0)
}

/// пиксель картинки между четырьмя соседями (предумноженные каналы, 8-битная доля) — гладкое
/// увеличение в гладком стиле: иконки и обложки не рассыпаются на клетки
fn bilinear(img: &Img, fx: f32, fy: f32) -> u32 {
    let (w, h) = (img.w as usize, img.h as usize);
    if w == 0 || h == 0 {
        return 0;
    }
    let fx = fx.clamp(0.0, (w - 1) as f32);
    let fy = fy.clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (fx as usize, fy as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (((fx - x0 as f32) * 256.0) as u32, ((fy - y0 as f32) * 256.0) as u32);
    let p = |x: usize, y: usize| img.px[y * w + x];
    let mix = |a: u32, b: u32, t: u32| {
        let it = 256 - t;
        let rb = ((a & 0x00ff_00ff) * it + (b & 0x00ff_00ff) * t) >> 8 & 0x00ff_00ff;
        let ag = ((a >> 8 & 0x00ff_00ff) * it + (b >> 8 & 0x00ff_00ff) * t) >> 8 & 0x00ff_00ff;
        ag << 8 | rb
    };
    mix(mix(p(x0, y0), p(x1, y0), tx), mix(p(x0, y1), p(x1, y1), tx), ty)
}

thread_local! {
    /// сглаженные значки: (имя, клетка) → покрытие; значков в интерфейсе десятки
    static ICONS: std::cell::RefCell<std::collections::HashMap<(String, i32), Vec<u8>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// битмап 7×7 → сглаженное покрытие: маска с запасом, размытие и порог (углы круглятся), затем
/// усреднение до размера значка
fn smooth_glyph(rows: &[&str; 7], cell: i32) -> Vec<u8> {
    const OVER: i32 = 4;
    let cell = cell.max(1);
    let n = 7 * cell * OVER;
    let mut mask = vec![0u8; (n * n) as usize];
    for (j, row) in rows.iter().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            if ch != b'#' {
                continue;
            }
            let (x0, y0) = (i as i32 * cell * OVER, j as i32 * cell * OVER);
            for y in y0..y0 + cell * OVER {
                let a = (y * n + x0) as usize;
                mask[a..a + (cell * OVER) as usize].fill(1);
            }
        }
    }
    // сумма по окну (две суммы по осям: окно размером с треть клетки)
    let rad = (cell * OVER / 3).max(1);
    let wide = 2 * rad + 1;
    let mut acc = vec![0u32; ((n + 1) * (n + 1)) as usize];
    for y in 0..n {
        let mut line = 0u32;
        for x in 0..n {
            line += mask[(y * n + x) as usize] as u32;
            acc[((y + 1) * (n + 1) + x + 1) as usize] = acc[(y * (n + 1) + x + 1) as usize] + line;
        }
    }
    let area = |x0: i32, y0: i32, x1: i32, y1: i32| -> u32 {
        let (x0, y0, x1, y1) = (x0.clamp(0, n), y0.clamp(0, n), x1.clamp(0, n), y1.clamp(0, n));
        let at = |x: i32, y: i32| acc[(y * (n + 1) + x) as usize];
        at(x1, y1) + at(x0, y0) - at(x0, y1) - at(x1, y0)
    };
    let size = 7 * cell;
    let mut out = vec![0u8; (size * size) as usize];
    for j in 0..size {
        for i in 0..size {
            let mut hit = 0;
            for sy in 0..OVER {
                for sx in 0..OVER {
                    let (px, py) = (i * OVER + sx, j * OVER + sy);
                    if area(px - rad, py - rad, px - rad + wide, py - rad + wide) * 2 >= (wide * wide) as u32 {
                        hit += 1;
                    }
                }
            }
            out[(j * size + i) as usize] = (hit * 255 / (OVER * OVER)) as u8;
        }
    }
    out
}

/// the corner pixels saved by `Canvas::keep_corners`
pub struct CornerKeep {
    p: R,
    rad: i32,
    saved: Vec<u32>,
}

#[derive(Clone, Copy)]
pub struct BoxStyle {
    pub fill: C,
    pub outline: C,
    pub notch: i32,
    pub stroke: i32,
    pub shadow: i32,
    pub bevel: bool,
    pub pressed: bool,
}

impl BoxStyle {
    pub fn new(fill: C, outline: C) -> BoxStyle {
        BoxStyle { fill, outline, notch: 2, stroke: 1, shadow: 0, bevel: false, pressed: false }
    }
    pub fn shadow(mut self, s: i32) -> Self {
        self.shadow = s;
        self
    }
    pub fn bevel(mut self, b: bool) -> Self {
        self.bevel = b;
        self
    }
    pub fn pressed(mut self, b: bool) -> Self {
        self.pressed = b;
        self
    }
}

/// иконки 7×7 (px.rs Icon)
pub fn icon7(name: &str) -> Option<&'static [&'static str; 7]> {
    Some(match name {
        "home" => &["...#...", "..###..", ".#####.", "#######", ".##.##.", ".##.##.", ".#####."],
        "activity" => &[".......", "....#..", "....#..", "##..#.#", "..#.#..", "..###..", "......."],
        "palette" => &[".#####.", "#.....#", "#.#.#.#", "#.....#", "#.#...#", ".#...#.", "..###.."],
        "panel" => &["#######", "#.....#", "#######", "#.....#", "#.....#", "#.....#", "#######"],
        "translate" => &[".#####.", "#.#.#.#", "#.#.#.#", "#######", "#.#.#.#", "#.#.#.#", ".#####."],
        "keys" => &[".......", "#######", "#.#.#.#", "#######", "##...##", "#######", "......."],
        "copy" => &["####...", "#..#...", "#.####.", "#.#..#.", "###..#.", "..#..#.", "..####."],
        "send" => &["#......", "###....", "#####..", "#######", "#####..", "###....", "#......"],
        "stop" => &[".......", ".#####.", ".#####.", ".#####.", ".#####.", ".#####.", "......."],
        "plus" => &["...#...", "...#...", "...#...", "#######", "...#...", "...#...", "...#..."],
        "gear" => &["#.###.#", ".#####.", "##...##", "##...##", "##...##", ".#####.", "#.###.#"],
        "close" => &["#.....#", ".#...#.", "..#.#..", "...#...", "..#.#..", ".#...#.", "#.....#"],
        "max" => &["#######", "#######", "#.....#", "#.....#", "#.....#", "#.....#", "#######"],
        "restore" => &["..#####", "..#...#", "#####.#", "#####.#", "#...###", "#...#..", "#####.."],
        "min" => &[".......", ".......", ".......", ".......", ".......", "#######", "#######"],
        "search" => &[".###...", "#...#..", "#...#..", "#...#..", ".####..", "....##.", ".....##"],
        "down" => &["...#...", "...#...", "...#...", "#..#..#", ".#.#.#.", "..###..", "...#..."],
        "up" => &["...#...", "..###..", ".#.#.#.", "#..#..#", "...#...", "...#...", "...#..."],
        "left" => &["...#...", "..#....", ".#.....", "#######", ".#.....", "..#....", "...#..."],
        "right" => &["...#...", "....#..", ".....#.", "#######", ".....#.", "....#..", "...#..."],
        "check" => &["......#", ".....##", "#...##.", "##.##..", ".###...", "..#....", "......."],
        "folder" => &["###....", "#..####", "#.....#", "#.....#", "#.....#", "#######", "......."],
        "trash" => &["..###..", "#######", ".#.#.#.", ".#.#.#.", ".#.#.#.", ".#.#.#.", "..###.."],
        "pin" => &["..###..", ".#####.", ".#####.", "..###..", "...#...", "...#...", "...#..."],
        "drop" => &["...#...", "..###..", ".#####.", ".##.##.", "##.####", "#######", ".#####."],
        "image" => &["#######", "#.....#", "#.#...#", "#...#.#", "#..####", "#.#####", "#######"],
        "power" => &["...#...", ".#.#.#.", "#..#..#", "#.....#", "#.....#", ".#...#.", "..###.."],
        "user" => &["..###..", "..###..", "..###..", ".......", ".#####.", "#######", "#######"],
        "bolt" => &["....##.", "...##..", "..##...", ".#####.", "...##..", "..##...", ".##...."],
        "leaf" => &["....###", "..#####", ".###..#", ".##..##", "#.#.##.", "#..##..", "#......"],
        "gauge" => &["..###..", ".#...#.", "#...#.#", "#..#..#", "#.....#", ".#...#.", "..#.#.."],
        "lock" => &["..###..", ".#...#.", ".#...#.", "#######", "###.###", "###.###", "#######"],
        "speaker" => &["...#...", "..##.#.", "####..#", "####..#", "####..#", "..##.#.", "...#..."],
        "mute" => &["...#...", "..##...", "####.#.", "####..#", "####.#.", "..##...", "...#..."],
        "mic" => &["..###..", "..###..", "..###..", "#.###.#", ".#####.", "...#...", "..###.."],
        "float" => &["####...", "#..#...", "#.#####", "###...#", "..#...#", "..#...#", "..#####"],
        "tile" => &["###.###", "#.#.#.#", "#.#.#.#", "#.#.#.#", "#.#.#.#", "#.#.#.#", "###.###"],
        "moon" => &["..###..", ".##....", "##.....", "##.....", "##.....", ".##...#", "..####."],
        "coffee" => &[".#.#...", "#.#....", "#####..", "#####.#", "#####.#", ".###.#.", "#####.."],
        "sun" => &["...#...", ".#...#.", "..###..", "#.###.#", "..###..", ".#...#.", "...#..."],
        "calc" => &["#######", "#.....#", "#######", "#.#.#.#", "#######", "#.#.#.#", "#######"],
        "qr" => &["###.###", "#.#.#.#", "###.###", ".......", "###.#.#", "#.#..#.", "###.#.#"],
        "term" => &[".......", "#......", ".#.....", "..#....", ".#.....", "#..###.", "......."],
        "reboot" => &["..####.", ".#...##", "#...###", "#......", "#.....#", ".#...#.", "..###.."],
        "exit" => &["####...", "#......", "#...#..", "#.#####", "#...#..", "#......", "####..."],
        "top" => &["#######", ".......", "...#...", "..###..", ".#.#.#.", "...#...", "...#..."],
        "shade" => &["#######", "#######", ".......", ".......", ".......", ".......", "......."],
        "sticky" => &["..####.", "..#..#.", "####.#.", "#..###.", "#..#...", "####...", "......."],
        "wifi" => &[".#####.", "#.....#", "..###..", ".#...#.", "...#...", "..#.#..", "...#..."],
        "net" => &["...#...", "..###..", ".#.#.#.", "...#...", "...#...", "...#...", "#######"],
        // погода (weather.rs): облако, солнце за облаком, дождь, снег, гроза, туман
        "cloud" => &[".......", "..##...", ".####..", ".#####.", "#######", "#######", "......."],
        "cloudsun" => &["#.#....", ".##....", "#..##..", "..####.", ".######", "#######", "......."],
        "rain" => &["..##...", ".####..", "#######", "#######", ".......", "#.#.#..", ".#.#.#."],
        "snow" => &["..##...", ".####..", "#######", ".......", "#..#..#", ".......", ".#..#.."],
        "storm" => &["..##...", ".####..", "#######", "...#...", "..##...", "...#...", "..#...."],
        "fog" => &[".......", "#####..", ".......", ".######", ".......", "#####..", "......."],
        // проводная сеть: узел и два компьютера (модуль `net` бара)
        "lan" => &["..###..", "..###..", "...#...", ".#####.", ".#...#.", "###.###", "###.###"],
        "bt" => &["...##..", "#..#.#.", ".#.#.#.", "..##...", ".#.#.#.", "#..#.#.", "...##.."],
        "play" => &[".#.....", ".##....", ".###...", ".####..", ".###...", ".##....", ".#....."],
        "pause" => &[".##.##.", ".##.##.", ".##.##.", ".##.##.", ".##.##.", ".##.##.", ".##.##."],
        "shuffle" => &["#....#.", ".#..###", "..#..#.", "...#...", "..#..#.", ".#..###", "#....#."],
        "repeat" => &["....#..", ".######", "#...#..", "#.....#", "..#...#", "######.", "..#...."],
        "next" => &["#...#.#", "##..#.#", "###.#.#", "####..#", "###.#.#", "##..#.#", "#...#.#"],
        "prev" => &["#.#...#", "#.#..##", "#.#.###", "#..####", "#.#.###", "#.#..##", "#.#...#"],
        "bell" => &["...#...", "..###..", ".#####.", ".#####.", ".#####.", "#######", "...#..."],
        "bellx" => &["#..#...", ".####..", ".##.##.", ".###.#.", ".####.#", "#######", "...#..."],
        "cpu" => &[".#.#.#.", "#######", ".#...#.", "##.#.##", ".#...#.", "#######", ".#.#.#."],
        "temp" => &["..##...", "..#.#..", "..##...", "..#.#..", ".####..", "######.", ".####.."],
        "ram" => &["#######", "#.#.#.#", "#.#.#.#", "#######", ".#.#.#.", ".#.#.#.", "......."],
        "clock" => &["..###..", ".#.#.#.", "#..#..#", "#..##.#", "#.....#", ".#...#.", "..###.."],
        "cal" => &["#.#.#.#", "#######", "#.....#", "#.#.#.#", "#.....#", "#.#.#.#", "#######"],
        "grid" => &[".......", ".##.##.", ".##.##.", ".......", ".##.##.", ".##.##.", "......."],
        "drag" => &["#.#.#.#", ".......", "#.#.#.#", ".......", "#.#.#.#", ".......", "#.#.#.#"],
        "eye" => &[".......", "..###..", ".#...#.", "#..#..#", ".#...#.", "..###..", "......."],
        "music" => &["..####.", "..#..#.", "..#..#.", "..#..#.", "###.###", "###.###", "......."],
        "about" => &[".#####.", "#.....#", "#.#.#.#", "#.....#", ".#.#.#.", "..###..", "......."],
        "chart" => &["......#", ".....##", "...#.##", "..##.##", "#.##.##", "#.##.##", "#######"],
        "menu" => &[".......", "#######", ".......", "#######", ".......", "#######", "......."],
        "dots" => &[".......", ".......", ".......", "#..#..#", ".......", ".......", "......."],
        // скриншотер
        "camera" => &[".......", "..##...", "#######", "#..#..#", "#.#.#.#", "#..#..#", "#######"],
        "cursor" => &["#......", "##.....", "###....", "####...", "#####..", "##.....", "#.#...."],
        "pen" => &[".....##", "....###", "...###.", "..###..", ".###...", "##.....", "#......"],
        "rect" => &[".......", "#######", "#.....#", "#.....#", "#.....#", "#######", "......."],
        "arrow" => &["...####", ".....##", "....#.#", "...#..#", "..#....", ".#.....", "#......"],
        "marker" => &["....##.", "...###.", "..###..", ".###...", ".##....", ".......", "..#####"],
        "mosaic" => &["##..##.", "##..##.", "..##..#", "..##..#", "##..##.", "##..##.", "..##..#"],
        "count" => &[".#####.", "##.#.##", "#..#..#", "##.#.##", "#..#..#", "##...##", ".#####."],
        "text" => &["#######", "#..#..#", "...#...", "...#...", "...#...", "...#...", "..###.."],
        "window" => &["#######", "#######", "#.....#", "#.....#", "#.....#", "#.....#", "#######"],
        "screen" => &["#######", "#.....#", "#.....#", "#.....#", "#######", "...#...", "..###.."],
        "timer" => &["..###..", "...#...", ".#####.", "#..#..#", "#..##.#", "#.....#", ".#####."],
        // просмотрщик
        "rotl" => &[".####..", "#....#.", "#.....#", "###...#", ".#....#", "......#", "..####."],
        "rotr" => &["..####.", ".#....#", "#.....#", "#...###", "#....#.", "#......", ".####.."],
        "fliph" => &["...#...", "#..#..#", "##.#.##", "####.##", "##.#.##", "#..#..#", "...#..."],
        "fit" => &["##...##", "#.....#", "..###..", "..###..", "..###..", "#.....#", "##...##"],
        "one" => &["...#...", "..##...", "...#...", "...#...", "...#...", "...#...", "..###.."],
        "full" => &["###.###", "#.....#", "#.....#", ".......", "#.....#", "#.....#", "###.###"],
        "zoomin" => &[".###...", "#.#.#..", "#####..", "#.#.#..", ".####..", "....##.", ".....##"],
        "zoomout" => &[".###...", "#...#..", "#####..", "#...#..", ".####..", "....##.", ".....##"],
        "crop" => &[".#.....", ".######", ".#...#.", ".#...#.", ".#...#.", "######.", ".....#."],
        "save" => &["######.", "#....##", "#.....#", "#######", "#.###.#", "#.###.#", "#######"],
        "slides" => &["#######", "#.....#", "#.#...#", "#.##..#", "#.#...#", "#.....#", "#######"],
        "redo" => &[".......", "...#...", "....#..", "#######", "....#..", "...#...", "......."],
        _ => return None,
    })
}

/// grim -t ppm: P6, ширина, высота, 255, RGB
fn parse_ppm(b: &[u8]) -> Option<Img> {
    let mut fields = vec![];
    let mut i = 0;
    while fields.len() < 4 && i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b.get(i) == Some(&b'#') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let s = i;
        while i < b.len() && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        fields.push(String::from_utf8_lossy(&b[s..i]).to_string());
    }
    i += 1;
    if fields.first().map(|f| f != "P6").unwrap_or(true) {
        return None;
    }
    let w: i32 = fields.get(1)?.parse().ok()?;
    let h: i32 = fields.get(2)?.parse().ok()?;
    let data = b.get(i..i + (w * h * 3) as usize)?;
    let px = data.as_chunks::<3>().0.iter().map(|p| 0xff000000 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
    Some(Img { w, h, px })
}

/// снимок монитора через grim (скриншотер, шторка трансляций)
pub fn grab_output(out: &str) -> Option<Img> {
    grab_output_with(out, false)
}

/// the same, with the mouse pointer in the picture when `cursor` (grim -c)
pub fn grab_output_with(out: &str, cursor: bool) -> Option<Img> {
    let mut c = std::process::Command::new("grim");
    if cursor {
        c.arg("-c");
    }
    let o = c.args(["-o", out, "-t", "ppm", "-"]).output().ok()?;
    if !o.status.success() {
        return None;
    }
    parse_ppm(&o.stdout)
}

/// Размер буфера в физических пикселях для логического w×h при масштабе вывода `scale`
/// (1.0, 1.25, 2.0 — из wp_fractional_scale, preferred_scale / 120).
pub fn phys(w: i32, h: i32, scale: f64) -> (i32, i32) {
    (((w as f64) * scale).round().max(1.0) as i32, ((h as f64) * scale).round().max(1.0) as i32)
}

/// Пиксельно-точное увеличение (ближайший сосед) логического холста src (w×h) в буфер dst
/// (pw×ph): на 4K с масштабом 2 каждый пиксель шелла — ровно 2×2, без мыла от
/// билинейного растяжения композитором. Дробный масштаб даёт чуть неровные клетки, но чётко.
pub fn upscale(src: &[u32], w: i32, h: i32, dst: &mut [u32], pw: i32, ph: i32) {
    if crate::style::current().smooth {
        return upscale_smooth(src, w, h, dst, pw, ph);
    }
    let (w, h, pw, ph) = (w as usize, h as usize, pw as usize, ph as usize);
    if w == 0 || h == 0 || src.len() < w * h || dst.len() < pw * ph {
        return;
    }
    if pw % w == 0 && ph % h == 0 && pw / w == ph / h {
        // целый масштаб: строку растянуть один раз, потом копировать
        let k = pw / w;
        for y in 0..h {
            let row = &src[y * w..y * w + w];
            let first = y * k * pw;
            {
                let out = &mut dst[first..first + pw];
                for (x, &p) in row.iter().enumerate() {
                    out[x * k..x * k + k].fill(p);
                }
            }
            for r in 1..k {
                dst.copy_within(first..first + pw, first + r * pw);
            }
        }
        return;
    }
    let xs: Vec<usize> = (0..pw).map(|x| (x * w / pw).min(w - 1)).collect();
    let mut last = usize::MAX;
    for y in 0..ph {
        let sy = (y * h / ph).min(h - 1);
        let out = y * pw;
        if sy == last {
            dst.copy_within(out - pw..out, out);
            continue;
        }
        last = sy;
        let row = &src[sy * w..sy * w + w];
        for (x, &sx) in xs.iter().enumerate() {
            dst[out + x] = row[sx];
        }
    }
}

/// Увеличение билинейно: для сглаженных стилей, где ступеньки ближайшего соседа заметнее мягкости
fn upscale_smooth(src: &[u32], w: i32, h: i32, dst: &mut [u32], pw: i32, ph: i32) {
    let (w, h, pw, ph) = (w as usize, h as usize, pw as usize, ph as usize);
    if w == 0 || h == 0 || src.len() < w * h || dst.len() < pw * ph {
        return;
    }
    // индекс и дробь левого соседа для каждого столбца: считаются один раз на кадр
    let map = |n: usize, m: usize| -> Vec<(usize, usize, u32)> {
        (0..m)
            .map(|i| {
                let f = ((i as f32 + 0.5) * n as f32 / m as f32 - 0.5).clamp(0.0, (n - 1) as f32);
                let a = f as usize;
                (a, (a + 1).min(n - 1), ((f - a as f32) * 256.0) as u32)
            })
            .collect()
    };
    let (xs, ys) = (map(w, pw), map(h, ph));
    let mix = |a: u32, b: u32, t: u32| {
        let it = 256 - t;
        let rb = ((a & 0x00ff_00ff) * it + (b & 0x00ff_00ff) * t) >> 8 & 0x00ff_00ff;
        let ag = ((a >> 8 & 0x00ff_00ff) * it + (b >> 8 & 0x00ff_00ff) * t) >> 8 & 0x00ff_00ff;
        ag << 8 | rb
    };
    for (y, &(ya, yb, ty)) in ys.iter().enumerate() {
        let (ra, rb) = (&src[ya * w..ya * w + w], &src[yb * w..yb * w + w]);
        let out = &mut dst[y * pw..y * pw + pw];
        for (p, &(xa, xb, tx)) in out.iter_mut().zip(&xs) {
            *p = mix(mix(ra[xa], ra[xb], tx), mix(rb[xa], rb[xb], tx), ty);
        }
    }
}

/// Наложить логический холст src (w×h, предумноженный ARGB, прозрачное — 0) поверх физического
/// буфера dst (pw×ph) с увеличением ближайшим соседом: интерфейс плеера поверх кадра видео,
/// который уже нарисован в полном разрешении. Прозрачные клетки пропускаются целиком.
pub fn overlay_up(src: &[u32], w: i32, h: i32, dst: &mut [u32], pw: i32, ph: i32) {
    let (w, h, pw, ph) = (w as usize, h as usize, pw as usize, ph as usize);
    if w == 0 || h == 0 || src.len() < w * h || dst.len() < pw * ph {
        return;
    }
    let xs: Vec<usize> = (0..pw).map(|x| (x * w / pw).min(w - 1)).collect();
    for y in 0..ph {
        let row = &src[(y * h / ph).min(h - 1) * w..][..w];
        if row.iter().all(|&p| p >> 24 == 0) {
            continue;
        }
        let out = &mut dst[y * pw..y * pw + pw];
        for (x, &sx) in xs.iter().enumerate() {
            let s = row[sx];
            let a = s >> 24;
            if a == 255 {
                out[x] = s;
            } else if a > 0 {
                let d = out[x];
                let inv = 255 - a;
                let ch = |sh: u32| (((s >> sh) & 255) + (((d >> sh) & 255) * inv + 127) / 255).min(255) << sh;
                out[x] = 0xff00_0000 | ch(16) | ch(8) | ch(0);
            }
        }
    }
}

#[cfg(test)]
mod over_row_tests {
    use super::*;

    /// то же, что `over`, для каждой прозрачности и множества цветов фона и источника
    #[test]
    fn the_packed_blend_equals_the_plain_one() {
        let mut seed = 0x1234_5678u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for sa in 0..=255u32 {
            for _ in 0..200 {
                // предумноженный источник: каждый канал не больше альфы; фон — любой допустимый предумноженный
                let ch = |m: u32, r: u32| r % (m + 1);
                let (r0, r1, r2) = (rnd(), rnd(), rnd());
                let src = sa << 24 | ch(sa, r0) << 16 | ch(sa, r1) << 8 | ch(sa, r2);
                let da = rnd() & 255;
                let (q0, q1, q2) = (rnd(), rnd(), rnd());
                let d = da << 24 | ch(da, q0) << 16 | ch(da, q1) << 8 | ch(da, q2);
                let mut row = [d];
                over_row(&mut row, src);
                assert_eq!(row[0], over(d, src), "src {src:08x} dst {d:08x}");
            }
        }
    }
}


#[cfg(test)]
mod scale_tests {
    use super::*;
    use crate::font::{Fonts, PX};

    fn opaque(buf: &[u32]) -> usize {
        buf.iter().filter(|p| **p >> 24 != 0).count()
    }

    #[test]
    fn a_filled_rectangle_covers_its_device_block_without_holes() {
        let (w, h, s) = (10, 4, 1.25f32);
        let (pw, ph) = phys(w, h, s as f64);
        let mut buf = vec![0u32; (pw * ph) as usize];
        Canvas::scaled(&mut buf, w, h, s).fill(R::new(2, 1, 4, 2), C::hex(0xffffff));
        let (x0, x1) = ((2.0f32 * s).round() as i32, (6.0f32 * s).round() as i32);
        let (y0, y1) = ((1.0f32 * s).round() as i32, (3.0f32 * s).round() as i32);
        assert_eq!(opaque(&buf), ((x1 - x0) * (y1 - y0)).max(0) as usize);
        for y in 0..ph {
            for x in 0..pw {
                let want = x >= x0 && x < x1 && y >= y0 && y < y1;
                assert_eq!(buf[(y * pw + x) as usize] >> 24 == 255, want, "pixel {x},{y} of a logical rect");
            }
        }
    }

    #[test]
    fn every_logical_pixel_is_a_whole_block_so_the_pixel_look_survives() {
        let (w, h, s) = (13, 3, 1.25f32);
        let (pw, ph) = phys(w, h, s as f64);
        let mut buf = vec![0u32; (pw * ph) as usize];
        Canvas::scaled(&mut buf, w, h, s).fill(R::new(0, 0, w, h), C::hex(0xffffff));
        assert_eq!(opaque(&buf), (pw * ph) as usize, "the whole buffer is painted");
        assert!(buf.iter().all(|p| *p == 0xffff_ffff), "no seams between the blocks of neighbouring pixels");
    }

    #[test]
    fn text_at_a_fractional_scale_is_drawn_in_device_pixels_and_returns_the_same_width() {
        let mut f = Fonts::new();
        if !f.has_glyph(PX, 'W') || !f.has_glyph(PX, 'g') {
            return;
        }
        let draw = |s: f32, f: &mut Fonts| {
            let (w, h) = (120, 30);
            let (pw, ph) = phys(w, h, s as f64);
            let mut buf = vec![0u32; (pw * ph) as usize];
            let width = Canvas::scaled(&mut buf, w, h, s).text(f, PX, 4, 2, "Wg", C::hex(0xffffff));
            (width, opaque(&buf))
        };
        let (w1, ink1) = draw(1.0, &mut f);
        let (w2, ink2) = draw(1.25, &mut f);
        assert_eq!(w1, w2, "the layout width must not depend on the screen scale");
        assert!(ink2 as f32 > ink1 as f32 * 1.2, "at 1.25 the glyphs are rasterised larger: {ink2} ink against {ink1}");
    }

    #[test]
    fn dissolve_shows_more_cells_as_the_animation_advances() {
        let (w, h, s) = (40, 20, 1.25f32);
        let (pw, ph) = phys(w, h, s as f64);
        let total = (pw * ph) as usize;
        let mut buf = vec![0u32; total];
        let ink = |buf: &mut Vec<u32>, style: Reveal, k: f32| {
            Canvas::scaled(buf, w, h, s).clear(C::hex(0xffffff));
            let mut cv = Canvas::scaled(buf, w, h, s);
            cv.dissolve_rect_as(R::new(0, 0, w, h), k, 2, style, 1);
            drop(cv);
            opaque(buf)
        };
        for style in [Reveal::Dither, Reveal::Scan, Reveal::Noise, Reveal::Wipe, Reveal::Blocks] {
            let (quarter, three_quarters, full) = (ink(&mut buf, style, 0.25), ink(&mut buf, style, 0.75), ink(&mut buf, style, 1.0));
            assert_eq!(full, total, "{style:?} at k=1 shows everything");
            assert!(quarter <= three_quarters, "{style:?}: more of the panel shows later ({quarter} → {three_quarters})");
            assert!(three_quarters < total, "{style:?}: at k=0.75 some cells are still hidden");
            // Байер прячет всё в начале, остальные узоры оставляют свою долю клеток видимой и при k=0 (как раньше)
            if matches!(style, Reveal::Dither | Reveal::Blocks) {
                assert_eq!(ink(&mut buf, style, 0.0), 0, "{style:?} at k=0 hides every cell");
            }
        }
    }

    #[test]
    fn an_image_fills_its_device_rect_without_gaps() {
        let (w, h, s) = (10, 4, 1.25f32);
        let (pw, ph) = phys(w, h, s as f64);
        let img = Img { w: 2, h: 2, px: vec![0xff00_0000, 0xff00_0000, 0xff00_0000, 0xff00_0000] };
        let mut buf = vec![0u32; (pw * ph) as usize];
        Canvas::scaled(&mut buf, w, h, s).image_fast(&img, R::new(2, 1, 4, 2));
        let (x0, x1) = ((2.0f32 * s).round() as i32, (6.0f32 * s).round() as i32);
        let (y0, y1) = ((1.0f32 * s).round() as i32, (3.0f32 * s).round() as i32);
        assert_eq!(opaque(&buf), ((x1 - x0) * (y1 - y0)) as usize, "every device pixel of the rect is painted");
    }

    /// a round-clipped picture: the four corners are the same, the middle is the picture, the outside stays clear, at several sizes and scales
    #[test]
    fn image_rrect_has_mirror_corners_and_a_clear_outside() {
        for (w, h, rad, s) in [(40, 30, 8, 1.0), (41, 31, 9, 1.0), (33, 33, 16, 1.0), (40, 30, 8, 1.5), (37, 29, 10, 2.0), (30, 30, 99, 1.0)] {
            let (pw, ph) = phys(w, h, s as f64);
            let img = Img { w: 24, h: 24, px: vec![0xffff_ffff; 24 * 24] };
            let mut buf = vec![0u32; (pw * ph) as usize];
            Canvas::scaled(&mut buf, w, h, s).image_rrect(&img, R::new(0, 0, w, h), rad, 1.0);
            let a = |x: i32, y: i32| buf[(y * pw + x) as usize] >> 24;
            for y in 0..ph {
                for x in 0..pw {
                    assert_eq!(a(x, y), a(pw - 1 - x, y), "left-right mirror at {x},{y} ({w}x{h} r{rad} s{s})");
                    assert_eq!(a(x, y), a(x, ph - 1 - y), "top-bottom mirror at {x},{y} ({w}x{h} r{rad} s{s})");
                }
            }
            assert_eq!(a(0, 0), 0, "the very corner is clear ({w}x{h} r{rad} s{s})");
            assert!(a(pw / 2, ph / 2) >= 250, "the middle is the picture");
            assert!(a(pw / 2, 0) >= 250, "a straight edge is solid, not faded");
            assert!((1..255).any(|y| (0..pw).any(|x| a(x, y) > 0 && a(x, y) < 255)), "the corner edge is antialiased");
        }
    }

    /// a mirrored canvas (right-to-left layout) puts the picture and its window at their mirrored places and does not flip the picture
    #[test]
    fn image_rrect_in_under_a_mirror_keeps_the_picture_upright_in_its_window() {
        let (w, h) = (60, 20);
        // left half red, right half blue
        let img = Img { w: 20, h: 20, px: (0..400).map(|i| if i % 20 < 10 { 0xffff_0000 } else { 0xff00_00ff }).collect() };
        let mut buf = vec![0u32; (w * h) as usize];
        let mut cv = Canvas::new(&mut buf, w, h);
        cv.mirror = true;
        cv.image_rrect_in(&img, R::new(0, 0, 20, 20), R::new(0, 0, 20, 20), 4, 1.0);
        let at = |x: i32, y: i32| buf[(y * w + x) as usize];
        // the 20 px box at layout x 0 lands at the right edge (x 40..60), red still on its left
        assert_eq!(at(2, 10), 0, "nothing at the left");
        assert_eq!(at(45, 10) >> 16 & 255, 255, "red on the left of the mirrored box");
        assert_eq!(at(55, 10) & 255, 255, "blue on its right");
    }

    /// a round-clipped picture and a plate of the same box agree on the silhouette (nothing of the picture sticks out of the plate)
    #[test]
    fn image_rrect_silhouette_equals_the_plate() {
        let (w, h) = (45, 28);
        let img = Img { w: 12, h: 12, px: vec![0xffff_ffff; 144] };
        let mut p = vec![0u32; (w * h) as usize];
        let mut q = p.clone();
        Canvas::new(&mut p, w, h).image_rrect(&img, R::new(0, 0, w, h), 11, 1.0);
        Canvas::new(&mut q, w, h).rounded(R::new(0, 0, w, h), 11, C::hex(0xffffff));
        for (i, (a, b)) in p.iter().zip(&q).enumerate() {
            assert!((*a >> 24).abs_diff(*b >> 24) <= 1, "pixel {i}: picture {} plate {}", a >> 24, b >> 24);
        }
    }

    #[test]
    fn bilinear_blends_between_the_neighbours() {
        // белый слева, чёрный справа: половина между ними — ровно половина
        let img = Img { w: 2, h: 1, px: vec![0xffff_ffff, 0xff00_0000] };
        let half = bilinear(&img, 0.5, 0.0);
        assert_eq!(half >> 24, 255);
        for sh in [16, 8, 0] {
            let c = (half >> sh) & 255;
            assert!((127..=128).contains(&c), "channel {sh} is {c}");
        }
        // и края не выходят за картинку
        assert_eq!(bilinear(&img, -3.0, 0.0), 0xffff_ffff);
        assert_eq!(bilinear(&img, 9.0, 0.0), 0xff00_0000);
    }

    #[test]
    fn scanlines_follow_logical_rows_at_a_fractional_scale() {
        let (w, h, s) = (20, 6, 1.25f32);
        let (pw, ph) = phys(w, h, s as f64);
        let mut buf = vec![0u32; (pw * ph) as usize];
        let mut cv = Canvas::scaled(&mut buf, w, h, s);
        cv.clear(C::hex(0xffffff));
        cv.scanlines(0.5);
        for y in 0..ph {
            let logical = (y as f32 / s).floor() as i32;
            let dark = buf[(y * pw) as usize] & 0x00ff_ffff != 0x00ff_ffff;
            assert_eq!(dark, logical % 2 == 1, "row {y} (logical {logical})");
        }
    }
}

/// the options of the CRT effect (`Canvas::crt_in`)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crt {
    /// how much darker the dark bands are, 0..1
    pub k: f32,
    /// logical rows (or columns) in one band, 1..8
    pub pitch: i32,
    /// vertical bands instead of horizontal ones
    pub vertical: bool,
    /// RGB aperture grille strength, 0 = off
    pub grille: f32,
    /// corner darkening, 0 = off
    pub vignette: f32,
}

impl Crt {
    /// the classic effect: every second logical row darker by `k`
    pub fn plain(k: f32) -> Crt {
        Crt { k, pitch: 1, vertical: false, grille: 0.0, vignette: 0.0 }
    }
}

#[cfg(test)]
mod crt_tests {
    use super::*;

    fn white(w: i32, h: i32, s: f32) -> (Vec<u32>, i32) {
        let (pw, ph) = phys(w, h, s as f64);
        (vec![0xffff_ffffu32; (pw * ph) as usize], pw)
    }

    #[test]
    fn the_plain_crt_is_the_classic_scanlines_to_the_bit() {
        let (w, h, s) = (23, 17, 1.25f32);
        let (mut a, _) = white(w, h, s);
        let (mut b, _) = white(w, h, s);
        Canvas::scaled(&mut a, w, h, s).scanlines(0.22);
        Canvas::scaled(&mut b, w, h, s).crt_in(R::new(0, 0, w, h), &Crt::plain(0.22));
        assert_eq!(a, b);
    }

    #[test]
    fn pitch_makes_wider_bands_and_vertical_swaps_the_axis() {
        let (w, h) = (12, 12);
        let (mut buf, pw) = white(w, h, 1.0);
        Canvas::new(&mut buf, w, h).crt_in(R::new(0, 0, w, h), &Crt { k: 0.5, pitch: 2, vertical: false, grille: 0.0, vignette: 0.0 });
        let dark = |buf: &Vec<u32>, x: i32, y: i32| buf[(y * pw + x) as usize] != 0xffff_ffff;
        assert!(!dark(&buf, 3, 0) && !dark(&buf, 3, 1) && dark(&buf, 3, 2) && dark(&buf, 3, 3) && !dark(&buf, 3, 4));
        let (mut v, _) = white(w, h, 1.0);
        Canvas::new(&mut v, w, h).crt_in(R::new(0, 0, w, h), &Crt { k: 0.5, pitch: 1, vertical: true, grille: 0.0, vignette: 0.0 });
        assert!(!dark(&v, 0, 5) && dark(&v, 1, 5) && !dark(&v, 2, 5) && dark(&v, 1, 0));
    }

    #[test]
    fn the_grille_dims_two_channels_and_the_vignette_only_the_corners() {
        let (w, h) = (30, 30);
        let (mut buf, pw) = white(w, h, 1.0);
        Canvas::new(&mut buf, w, h).crt_in(R::new(0, 0, w, h), &Crt { k: 0.0, pitch: 1, vertical: false, grille: 0.5, vignette: 0.0 });
        let px = |x: i32| buf[(5 * pw + x) as usize];
        assert_eq!(px(0) & 0x00ff_0000, 0x00ff_0000, "red column keeps red");
        assert!(px(0) & 0x0000_ff00 < 0x0000_ff00 && px(1) & 0x00ff_0000 < 0x00ff_0000);
        let (mut c, pw) = white(w, h, 1.0);
        Canvas::new(&mut c, w, h).crt_in(R::new(0, 0, w, h), &Crt { k: 0.0, pitch: 1, vertical: false, grille: 0.0, vignette: 0.5 });
        assert_eq!(c[(15 * pw + 15) as usize], 0xffff_ffff, "the centre is untouched");
        assert!(c[0] != 0xffff_ffff, "the corner is darker");
    }
}

#[cfg(test)]
mod mirror_tests {
    use super::*;

    fn canvas(buf: &mut Vec<u32>, w: i32, h: i32, mirror: bool) -> Canvas<'_> {
        let mut cv = Canvas::new(buf, w, h);
        cv.mirror = mirror;
        cv
    }

    fn cols(buf: &[u32], w: i32, y: i32) -> Vec<i32> {
        (0..w).filter(|x| buf[(y * w + x) as usize] >> 24 != 0).collect()
    }

    #[test]
    fn a_rectangle_lands_at_the_mirrored_place_and_keeps_its_width() {
        let (w, h) = (100, 4);
        let mut a = vec![0u32; (w * h) as usize];
        canvas(&mut a, w, h, false).fill(R::new(10, 0, 30, 4), C::hex(0xffffff));
        let mut b = vec![0u32; (w * h) as usize];
        canvas(&mut b, w, h, true).fill(R::new(10, 0, 30, 4), C::hex(0xffffff));
        assert_eq!(cols(&a, w, 1), (10..40).collect::<Vec<_>>());
        assert_eq!(cols(&b, w, 1), (60..90).collect::<Vec<_>>(), "x 10..40 becomes 60..90 on a 100 px surface");
    }

    #[test]
    fn the_canvas_offset_is_applied_before_the_mirror() {
        let (w, h) = (100, 2);
        let mut b = vec![0u32; (w * h) as usize];
        let mut cv = canvas(&mut b, w, h, true);
        cv.ox = 5;
        cv.fill(R::new(10, 0, 20, 2), C::hex(0xffffff));
        drop(cv);
        assert_eq!(cols(&b, w, 0), (65..85).collect::<Vec<_>>(), "layout x 10..30 + offset 5 = 15..35, mirrored 65..85");
    }

    #[test]
    fn physical_and_layout_rectangles_convert_both_ways() {
        let mut b = vec![0u32; 200 * 10];
        let mut cv = canvas(&mut b, 200, 10, true);
        cv.ox = 7;
        cv.oy = 3;
        let r = R::new(12, 1, 40, 5);
        assert_eq!(cv.logical(cv.phys(r)), r);
        cv.mirror = false;
        assert_eq!(cv.logical(cv.phys(r)), r);
        assert_eq!(cv.phys(r), R::new(19, 4, 40, 5));
    }

    #[test]
    fn an_image_keeps_its_orientation_and_only_moves() {
        let (w, h) = (20, 1);
        // слева красный пиксель, справа зелёный: после отражения места порядок остаётся тем же
        let img = Img { w: 2, h: 1, px: vec![C::hex(0xff0000).premul(), C::hex(0x00ff00).premul()] };
        let mut b = vec![0u32; (w * h) as usize];
        canvas(&mut b, w, h, true).image(&img, 3, 0, 1.0);
        // слой 3..5 на 20 px отражается в 15..17, красный остаётся левым
        assert_eq!(cols(&b, w, 0), vec![15, 16]);
        assert_eq!(b[15], C::hex(0xff0000).premul());
        assert_eq!(b[16], C::hex(0x00ff00).premul());
    }

    #[test]
    fn clipping_follows_the_mirror() {
        let (w, h) = (100, 1);
        let mut b = vec![0u32; (w * h) as usize];
        let mut cv = canvas(&mut b, w, h, true);
        cv.push_clip(R::new(0, 0, 20, 1));
        cv.fill(R::new(0, 0, 100, 1), C::hex(0xffffff));
        drop(cv);
        assert_eq!(cols(&b, w, 0), (80..100).collect::<Vec<_>>(), "a clip on the left of the layout is on the right of the surface");
    }
}

#[cfg(test)]
mod zoom_tests {
    use super::*;

    #[test]
    fn zoom_about_keeps_the_anchor_and_grows_the_rest() {
        let (w, h) = (40, 40);
        let mut buf = vec![0u32; (w * h) as usize];
        let mut cv = Canvas::new(&mut buf, w, h);
        cv.fill(R::new(10, 0, 20, 20), C(0xffffffff));
        cv.zoom_about(20.0, 0.0, 1.5);
        // the top edge stays on the anchor row, the width grows from 20 to 30 about x = 20
        let on = |x: i32, y: i32| buf[(y * w + x) as usize] >> 24 > 127;
        assert!(on(20, 0) && on(6, 5) && on(33, 5), "grown sideways");
        assert!(!on(3, 5) && !on(37, 5));
        assert!(on(20, 29) && !on(20, 32), "grown downwards to 30 rows");
        // scale 1 is a no-op
        let before = buf.clone();
        Canvas::new(&mut buf, w, h).zoom_about(20.0, 0.0, 1.0);
        assert_eq!(before, buf);
    }
}

#[cfg(test)]
mod xform_tests {
    /// the card of the deck is 212 x 300 pixels (walls.rs CARD_W, CARD_H)
    const CARD_PX: (i32, i32) = (212, 300);
    use super::*;

    /// the first version of `image_xform` (floor/round calls, one `put` per pixel), kept as the reference the fast path must equal bit for bit
    fn reference(buf: &mut [u32], w: i32, h: i32, src: &[u32], sw: i32, sh: i32, cx: i32, cy: i32, angle: f32, scale: f32, k: f32, clip: R) {
        let (sn, cs) = angle.sin_cos();
        let (hw, hh) = (sw as f32 * 0.5 * scale, sh as f32 * 0.5 * scale);
        let ex = (hw * cs.abs() + hh * sn.abs()).ceil() as i32 + 1;
        let ey = (hw * sn.abs() + hh * cs.abs()).ceil() as i32 + 1;
        let bb = R::new(cx - ex, cy - ey, 2 * ex, 2 * ey).inter(&R::new(0, 0, w, h));
        let inv = 1.0 / scale;
        let at = |x: i32, y: i32| -> u32 { if x < 0 || y < 0 || x >= sw || y >= sh { 0 } else { src[(y * sw + x) as usize] } };
        for y in bb.y..bb.bottom() {
            for x in bb.x..bb.right() {
                let (dx, dy) = ((x - cx) as f32 + 0.5, (y - cy) as f32 + 0.5);
                let u = (dx * cs + dy * sn) * inv + sw as f32 * 0.5 - 0.5;
                let v = (-dx * sn + dy * cs) * inv + sh as f32 * 0.5 - 0.5;
                if u < -1.0 || v < -1.0 || u > sw as f32 || v > sh as f32 {
                    continue;
                }
                let (x0, y0) = (u.floor() as i32, v.floor() as i32);
                let (tx, ty) = (u - x0 as f32, v - y0 as f32);
                let (p00, p10, p01, p11) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
                if (p00 | p10 | p01 | p11) >> 24 == 0 {
                    continue;
                }
                let mix = |shift: u32| {
                    let c = |q: u32| ((q >> shift) & 255) as f32;
                    let top = c(p00) + (c(p10) - c(p00)) * tx;
                    let bot = c(p01) + (c(p11) - c(p01)) * tx;
                    ((top + (bot - top) * ty).round() as u32).min(255) << shift
                };
                let q = mix(24) | mix(16) | mix(8) | mix(0);
                if q >> 24 == 0 {
                    continue;
                }
                let q = if k >= 1.0 { q } else { scale_premul(q, k) };
                if x < clip.x || y < clip.y || x >= clip.right() || y >= clip.bottom() {
                    continue;
                }
                let i = (y * w + x) as usize;
                buf[i] = over(buf[i], q);
            }
        }
    }

    #[test]
    fn the_fast_card_transform_equals_the_first_version_pixel_for_pixel() {
        let (sw, sh) = (37, 29);
        let mut seed = 12345u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed
        };
        let mut src = vec![0u32; (sw * sh) as usize];
        for p in src.iter_mut() {
            let a = (next() >> 24) & 255;
            let ch = |v: u32| (((v >> 16) & 255) * a / 255) << 0;
            let (r, g, b) = (ch(next()), ch(next()), ch(next()));
            *p = if a < 40 { 0 } else { a << 24 | r << 16 | g << 8 | b };
        }
        let (w, h) = (120, 90);
        let clip = R::new(10, 7, 90, 70);
        for (angle, scale, k) in [(0.0f32, 1.0f32, 1.0f32), (0.2, 1.7, 1.0), (-0.45, 0.6, 0.6), (1.3, 2.3, 0.35), (0.0, 0.33, 1.0)] {
            let base: Vec<u32> = (0..(w * h)).map(|i| 0xff00_0000 | (i as u32 * 2654435761) >> 8).collect();
            let (mut a, mut b) = (base.clone(), base);
            reference(&mut a, w, h, &src, sw, sh, 55, 41, angle, scale, k, clip);
            let mut cv = Canvas::new(&mut b, w, h);
            cv.push_clip(clip);
            cv.image_xform(&src, sw, sh, 55, 41, angle, scale, k);
            // the packed integer blend rounds each stage: within two levels of the float reference, and the same pixels are touched
            let worst = a.iter().zip(&b).map(|(p, q)| (0..4).map(|c| ((p >> (8 * c)) & 255).abs_diff((q >> (8 * c)) & 255)).max().unwrap_or(0)).max().unwrap_or(0);
            assert!(worst <= 2, "angle {angle} scale {scale} k {k}: worst channel difference {worst}");
        }
    }
    #[test]
    fn the_batch_of_turned_pictures_equals_one_by_one() {
        let (w, h) = (300, 400);
        let src: Vec<u32> = (0..64 * 90).map(|i| 0xff00_0000 | (i as u32).wrapping_mul(2654435761) >> 8).collect();
        let items = [
            Xform { src: &src, sw: 64, sh: 90, cx: 90, cy: 200, angle: -0.3, scale: 2.0, k: 0.5 },
            Xform { src: &src, sw: 64, sh: 90, cx: 130, cy: 210, angle: 0.0, scale: 2.4, k: 1.0 },
            Xform { src: &src, sw: 64, sh: 90, cx: 200, cy: 190, angle: 0.4, scale: 3.0, k: 1.0 },
        ];
        let base: Vec<u32> = (0..(w * h)).map(|i| 0xff10_2030 | (i as u32 * 7)).collect();
        let (mut a, mut b) = (base.clone(), base);
        {
            let mut cv = Canvas::new(&mut a, w, h);
            cv.push_clip(R::new(5, 3, 280, 380));
            for it in &items {
                cv.image_xform(it.src, it.sw, it.sh, it.cx, it.cy, it.angle, it.scale, it.k);
            }
        }
        {
            let mut cv = Canvas::new(&mut b, w, h);
            cv.push_clip(R::new(5, 3, 280, 380));
            cv.image_xform_batch(&items);
        }
        assert!(a == b, "the threaded hand is the same picture as the one-by-one hand");
    }

    /// `cargo test --release -p neri-px hand_speed -- --ignored --nocapture`: nine cards the size of the deck's on a 1080p canvas, one core against the threads
    #[test]
    #[ignore]
    fn hand_speed() {
        let (w, h) = (1920, 1080);
        let (sw, sh) = (CARD_PX.0, CARD_PX.1);
        let src: Vec<u32> = (0..sw * sh).map(|i| 0xff00_0000 | (i as u32).wrapping_mul(2654435761) >> 8).collect();
        let mut items = vec![];
        for i in -4..=4 {
            let a = i as f32 * 0.09;
            let sc = if i == 0 { 1.35 } else { 0.9 };
            items.push(Xform { src: &src, sw, sh, cx: 960 + i * 190, cy: 900 + i * i * 12, angle: a, scale: sc, k: 1.0 });
            items.push(Xform { src: &src, sw, sh, cx: 960 + i * 190 + 3, cy: 900 + i * i * 12 + 6, angle: a, scale: sc * 1.03, k: 0.3 });
        }
        let mut buf = vec![0xff20_2020u32; (w * h) as usize];
        let time = |f: &mut dyn FnMut()| {
            f();
            let t = std::time::Instant::now();
            for _ in 0..20 {
                f();
            }
            t.elapsed().as_secs_f32() * 1000.0 / 20.0
        };
        let one = time(&mut || {
            let mut cv = Canvas::new(&mut buf, w, h);
            for it in &items {
                cv.image_xform(it.src, it.sw, it.sh, it.cx, it.cy, it.angle, it.scale, it.k);
            }
        });
        let many = time(&mut || {
            let mut cv = Canvas::new(&mut buf, w, h);
            cv.image_xform_batch(&items);
        });
        eprintln!("hand of 9 cards + shadows at 1080p: one by one {one:.2} ms, threaded {many:.2} ms");
    }
}
