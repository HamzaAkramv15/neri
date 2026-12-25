// Немедленный UI: каждый кадр рисуем заново и записываем зоны (прямоугольник → действие).
// Клик ищет верхнюю зону под курсором и выполняет её действие; наведение — просто
// «курсор внутри прямоугольника» в момент рисования, без анимаций, а значит без мерцания.

use crate::font::{self, Face, Fonts};
use crate::gfx::{BoxStyle, Canvas, C, R};
use crate::icons::Icons;
use crate::theme::{Theme, CLEAR};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cur {
    Default,
    Pointer,
    Grab,
    Text,
    /// угол окна: тянуть — размер
    Resize,
}

#[derive(Clone, Debug)]
pub struct Zone<A> {
    pub r: R,
    pub act: A,
    pub cur: Cur,
}

/// однострочное поле ввода
#[derive(Default, Clone)]
pub struct Field {
    pub text: String,
    pub cur: usize,
    /// весь текст выделен (Ctrl+A): ввод заменяет его, стирание убирает целиком
    pub all: bool,
    /// прошлые состояния для Ctrl+Z (текст, курсор), не больше UNDO_MAX; и отменённые — для Ctrl+Shift+Z
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
    /// пароль: Ctrl+C/X ничего не копируют, Ctrl+Z ничего не помнит
    pub secret: bool,
}

/// сколько шагов назад помнит поле
const UNDO_MAX: usize = 64;

/// клавиша для поля ввода, без привязки к тулкиту: keysym (X11/xkb), evdev-код клавиши, набранный текст и модификаторы.
/// Так одно и то же поведение работает в шелле и во всех программах (KB: «Ctrl+A не выделял всё в neri-files»)
pub struct KeyIn<'a> {
    pub sym: u32,
    pub code: u32,
    pub text: Option<&'a str>,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// что поле сделало с клавишей
#[derive(Debug, PartialEq, Eq)]
pub enum Edited {
    /// не его клавиша (Enter, Esc, Tab, стрелки вверх-вниз…): пусть решает окно
    No,
    /// текст или курсор поменялись
    Changed,
    /// текст тот же (копирование, курсор упёрся в край)
    Same,
}

/// латинская буква сочетания: по символу (AZERTY, Dvorak), а в нелатинской раскладке — по месту клавиши (evdev),
/// чтобы Ctrl+C работал и в русской, и в арабской раскладке
pub fn latin_of(sym: u32, code: u32) -> Option<char> {
    if (0x41..=0x5a).contains(&sym) || (0x61..=0x7a).contains(&sym) {
        return Some((sym as u8 as char).to_ascii_uppercase());
    }
    const ROWS: [(u32, &str); 3] = [(16, "QWERTYUIOP"), (30, "ASDFGHJKL"), (44, "ZXCVBNM")];
    ROWS.iter().find_map(|(first, letters)| code.checked_sub(*first).and_then(|i| letters.chars().nth(i as usize)))
}

/// скопировать текст в буфер обмена (wl-copy в своей нити: окно не ждёт)
pub fn copy(text: &str) {
    let t = text.to_string();
    std::thread::spawn(move || {
        use std::io::Write;
        if let Ok(mut ch) = std::process::Command::new("wl-copy").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
            if let Some(mut i) = ch.stdin.take() {
                let _ = i.write_all(t.as_bytes());
            }
            let _ = ch.wait();
        }
    });
}

impl Field {
    /// одна клавиша, как в любом поле ввода: стрелки, Home/End, Backspace/Delete (с Ctrl — по словам), Ctrl+A/C/X/V,
    /// Ctrl+Z и Ctrl+Shift+Z (или Ctrl+Y), Ctrl+U — стереть всё, набранный текст. Буфер обмена — wl-copy/wl-paste
    pub fn key(&mut self, k: &KeyIn) -> Edited {
        const BACKSPACE: u32 = 0xff08;
        const DELETE: u32 = 0xffff;
        const KP_DELETE: u32 = 0xff9f;
        const LEFT: u32 = 0xff51;
        const RIGHT: u32 = 0xff53;
        const HOME: u32 = 0xff50;
        const END: u32 = 0xff57;
        let before = (self.text.clone(), self.cur, self.all);
        let edit = |f: &mut Field| f.remember();
        match k.sym {
            BACKSPACE => {
                edit(self);
                self.backspace(k.ctrl);
            }
            DELETE | KP_DELETE => {
                edit(self);
                if k.ctrl { self.delete_word() } else { self.delete() }
            }
            LEFT if k.ctrl => self.word_left(),
            RIGHT if k.ctrl => self.word_right(),
            LEFT => self.left(),
            RIGHT => self.right(),
            HOME => self.home(),
            END => self.end(),
            _ if k.ctrl && !k.alt => match latin_of(k.sym, k.code) {
                Some('A') => self.select_all(),
                Some('C' | 'X') if self.secret => {}
                Some('C') => {
                    if let Some(t) = self.selected() {
                        copy(t);
                    }
                }
                Some('X') => {
                    if let Some(t) = self.selected().map(str::to_string) {
                        copy(&t);
                        edit(self);
                        self.clear();
                    }
                }
                Some('V') => {
                    if let Some(t) = paste() {
                        edit(self);
                        self.insert(&t);
                    }
                }
                Some('U') => {
                    edit(self);
                    self.clear();
                }
                Some('Z') if k.shift => self.redo(),
                Some('Y') => self.redo(),
                Some('Z') => self.undo(),
                _ => return Edited::No,
            },
            _ => match k.text {
                // Alt не мешает: AltGr и правый Alt в некоторых раскладках дают буквы (и пароли из них должны набираться)
                Some(t) if !t.is_empty() && !t.chars().any(|c| c.is_control()) => {
                    edit(self);
                    self.insert(t);
                }
                _ => return Edited::No,
            },
        }
        if (self.text.as_str(), self.cur, self.all) == (before.0.as_str(), before.1, before.2) {
            // ничего не поменялось: шаг отмены, записанный впустую, не нужен
            if self.undo.last().is_some_and(|u| u.0 == self.text && u.1 == self.cur) {
                self.undo.pop();
            }
            Edited::Same
        } else {
            Edited::Changed
        }
    }

    /// запомнить состояние перед правкой (Ctrl+Z вернёт его); новая правка забывает отменённое
    fn remember(&mut self) {
        if self.secret {
            return;
        }
        if self.undo.last().map(|u| (u.0.as_str(), u.1)) != Some((self.text.as_str(), self.cur)) {
            self.undo.push((self.text.clone(), self.cur));
            if self.undo.len() > UNDO_MAX {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }
    pub fn undo(&mut self) {
        if let Some((t, c)) = self.undo.pop() {
            self.redo.push((std::mem::replace(&mut self.text, t), self.cur));
            self.cur = c;
            self.all = false;
        }
    }
    pub fn redo(&mut self) {
        if let Some((t, c)) = self.redo.pop() {
            self.undo.push((std::mem::replace(&mut self.text, t), self.cur));
            self.cur = c;
            self.all = false;
        }
    }
    /// курсор к началу слова слева / к концу слова справа (Ctrl+стрелки)
    pub fn word_left(&mut self) {
        self.all = false;
        let c: Vec<char> = self.text.chars().collect();
        let mut i = self.cur.min(c.len());
        while i > 0 && !c[i - 1].is_alphanumeric() {
            i -= 1;
        }
        while i > 0 && c[i - 1].is_alphanumeric() {
            i -= 1;
        }
        self.cur = i;
    }
    pub fn word_right(&mut self) {
        self.all = false;
        let c: Vec<char> = self.text.chars().collect();
        let mut i = self.cur.min(c.len());
        while i < c.len() && !c[i].is_alphanumeric() {
            i += 1;
        }
        while i < c.len() && c[i].is_alphanumeric() {
            i += 1;
        }
        self.cur = i;
    }
    /// Ctrl+Delete: слово справа от курсора
    pub fn delete_word(&mut self) {
        if self.take_all() {
            return;
        }
        let from = self.cur;
        self.word_right();
        let (a, b) = (self.byte(from), self.byte(self.cur));
        self.text.replace_range(a..b, "");
        self.cur = from;
    }

    pub fn set(&mut self, s: &str) {
        self.text = s.to_string();
        self.cur = self.text.chars().count();
        self.all = false;
        self.undo.clear();
        self.redo.clear();
    }
    /// выделить всё (пустое поле выделять нечего)
    pub fn select_all(&mut self) {
        self.all = !self.text.is_empty();
        self.cur = self.text.chars().count();
    }
    /// выделенный текст (для копирования)
    pub fn selected(&self) -> Option<&str> {
        self.all.then_some(self.text.as_str())
    }
    /// снять выделение вместе с текстом; true — было что снимать
    fn take_all(&mut self) -> bool {
        if self.all {
            self.clear();
            true
        } else {
            false
        }
    }
    fn byte(&self, ci: usize) -> usize {
        self.text.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(self.text.len())
    }
    pub fn insert(&mut self, s: &str) {
        self.take_all();
        let b = self.byte(self.cur);
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        self.text.insert_str(b, &s);
        self.cur += s.chars().count();
    }
    pub fn backspace(&mut self, word: bool) {
        if self.take_all() || self.cur == 0 {
            return;
        }
        let chars: Vec<char> = self.text.chars().collect();
        let mut from = self.cur - 1;
        if word {
            while from > 0 && chars[from] == ' ' {
                from -= 1;
            }
            while from > 0 && chars[from - 1] != ' ' {
                from -= 1;
            }
        }
        let (a, b) = (self.byte(from), self.byte(self.cur));
        self.text.replace_range(a..b, "");
        self.cur = from;
    }
    pub fn delete(&mut self) {
        if self.take_all() {
            return;
        }
        let n = self.text.chars().count();
        if self.cur < n {
            let (a, b) = (self.byte(self.cur), self.byte(self.cur + 1));
            self.text.replace_range(a..b, "");
        }
    }
    pub fn left(&mut self) {
        // как в любом поле: стрелка снимает выделение и встаёт к его краю
        if std::mem::take(&mut self.all) {
            self.cur = 0;
            return;
        }
        self.cur = self.cur.saturating_sub(1);
    }
    pub fn right(&mut self) {
        self.all = false;
        self.cur = (self.cur + 1).min(self.text.chars().count());
    }
    pub fn home(&mut self) {
        self.all = false;
        self.cur = 0;
    }
    pub fn end(&mut self) {
        self.all = false;
        self.cur = self.text.chars().count();
    }
    pub fn clear(&mut self) {
        self.text.clear();
        self.cur = 0;
        self.all = false;
    }

    /// стереть (пароль): байты затираются нулями, а не просто отпускаются (и прошлые состояния для Ctrl+Z тоже)
    pub fn wipe(&mut self) {
        for (t, _) in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            wipe(t);
        }
        self.undo.clear();
        self.redo.clear();
        wipe(&mut self.text);
        self.cur = 0;
        self.all = false;
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    Primary,
    Danger,
    Ghost,
}

thread_local! {
    /// рамки с подсказками, собранные отрисовкой (Ui::tip); поле в Ui сломало бы модули, что собирают его литералом
    static TIPS: std::cell::RefCell<Vec<(R, &'static str)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// size of the pill switch (SPEC.md: 34x18)
/// the polished controls (halo on the switch, value chip on the slider, focus ring, key-lip on buttons) are the Settings window's: it turns this on
/// while it draws; popups, lock and login keep their own look
pub static SETTINGS_POLISH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn polish() -> bool {
    SETTINGS_POLISH.load(std::sync::atomic::Ordering::Relaxed)
}
pub const SWITCH_W: i32 = 40;
pub const SWITCH_H: i32 = 22;

pub struct Ui<'a, 'b, A> {
    pub cv: Canvas<'b>,
    pub f: &'a mut Fonts,
    pub ic: &'a mut Icons,
    pub t: Theme,
    pub zones: Vec<Zone<A>>,
    pub ptr: Option<(f64, f64)>,
    pub down: bool,
    /// нужен ещё кадр (идёт анимация)
    pub anim: bool,
    /// мигание курсора ввода
    pub blink: bool,
    /// перевод надписей приложения (у каждого своя таблица)
    pub tr: fn(&str) -> &str,
}

/// действие зоны: каждое приложение со своим набором; `block` глушит клики по фону рамки
pub trait Action: Clone {
    fn block() -> Self;
}

impl<'a, 'b, A: Action> Ui<'a, 'b, A> {
    pub fn hover(&self, r: R) -> bool {
        let r = self.cv.phys(r);
        self.ptr.map(|(x, y)| r.contains(x, y)).unwrap_or(false)
    }
    /// для дерева доступности (a11y.rs): элемент с этой рамкой; ничего не стоит, пока запись выключена
    /// record a control for the screen reader (buttons, toggles, sliders and fields do it themselves; an app calls this for what it draws by hand, e.g. the rows of a list)
    #[allow(clippy::too_many_arguments)]
    pub fn note(&self, role: crate::a11y::Role, name: &str, value: &str, r: R, checked: bool, selected: bool, enabled: bool, fraction: f32) {
        if !crate::a11y::enabled() {
            return;
        }
        let abs = self.cv.phys(r);
        let vis = abs.inter(&self.cv.clip_rect());
        crate::a11y::push(crate::a11y::Node {
            role,
            name: (self.tr)(name).to_string(),
            value: value.to_string(),
            rect: abs,
            checked,
            selected,
            enabled,
            fraction,
            visible: vis.w > 0 && vis.h > 0,
        });
    }

    /// зона щелчка; её часть за обрезкой холста не ловит ничего: строка, прокрученная под шапку
    /// списка, не перехватывает щелчки шапки
    pub fn zone(&mut self, r: R, act: A, cur: Cur) {
        self.cv.reach = self.cv.reach.max(r.y + r.h);
        let r = self.cv.phys(r).inter(&self.cv.clip_rect());
        if r.w > 0 && r.h > 0 {
            self.zones.push(Zone { r, act, cur });
        }
    }

    /// подсказка для этой рамки; ключ разбирает приложение
    pub fn tip(&mut self, r: R, key: &'static str) {
        let r = self.cv.phys(r).inter(&self.cv.clip_rect());
        if r.w > 0 && r.h > 0 {
            TIPS.with(|t| t.borrow_mut().push((r, key)));
        }
    }

    /// подсказки, собранные при последней отрисовке этого потока (рамка, ключ); список очищается
    pub fn take_tips() -> Vec<(R, &'static str)> {
        TIPS.with(|t| std::mem::take(&mut *t.borrow_mut()))
    }

    pub fn text(&mut self, face: Face, x: i32, y: i32, s: &str, c: C) -> i32 {
        let s = (self.tr)(s);
        self.cv.text(self.f, face, x, y, s, c)
    }
    pub fn text_in(&mut self, face: Face, r: R, s: &str, c: C) -> i32 {
        let s = (self.tr)(s);
        self.cv.text_in(self.f, face, r, s, c)
    }
    pub fn text_center(&mut self, face: Face, r: R, s: &str, c: C) -> i32 {
        let s = (self.tr)(s);
        self.cv.text_center(self.f, face, r, s, c)
    }
    pub fn text_right(&mut self, face: Face, r: R, s: &str, c: C) -> i32 {
        let s = (self.tr)(s);
        self.cv.text_right(self.f, face, r, s, c)
    }
    pub fn wrap(&mut self, face: Face, r: R, s: &str, c: C, lines: usize) -> i32 {
        let s = (self.tr)(s);
        self.cv.text_wrap(self.f, face, r, s, c, lines)
    }
    pub fn w(&mut self, face: Face, s: &str) -> i32 {
        let s = (self.tr)(s);
        self.f.width(face, s)
    }

    pub fn app_icon(&mut self, name: &str, x: i32, y: i32, size: i32, k: f32) {
        if let Some(img) = self.ic.app(name, size) {
            self.cv.image(&img, x, y, k);
        }
    }

    /// кнопка с фаской (px.rs Button): светлая грань сверху-слева, тёмная снизу-справа,
    /// жёсткая тень; при нажатии вдавливается на пиксель
    #[allow(clippy::too_many_arguments)]
    pub fn button(&mut self, r: R, text: &str, icon: &str, tone: Tone, selected: bool, enabled: bool, act: A) -> bool {
        // у значка без подписи имя — название значка (диктор скажет хоть что-то)
        self.note(crate::a11y::Role::Button, if text.is_empty() { icon } else { text }, "", r, false, selected, enabled, 0.0);
        let t = self.t;
        let hov = enabled && self.hover(r);
        let down = hov && self.down;
        // the hover fill glides over the measured FOLLOW_MS (video: 2-3 frames) instead of snapping
        let (h, hrun) = crate::motion::follow_hover((r.x, r.y + 4_000_000), if hov { 1.0 } else { 0.0 });
        self.anim |= hrun;
        let mut base = match tone {
            Tone::Primary => t.red,
            Tone::Danger => t.err,
            Tone::Ghost => CLEAR,
            Tone::Plain => t.surface,
        };
        if selected {
            base = t.blood;
        }
        if !enabled {
            base = base.lerp(t.surface, 0.7);
        }
        let fill = if tone == Tone::Ghost && !selected {
            t.selection.alpha(0.6 * h)
        } else if tone == Tone::Primary && !selected {
            base.lerp(t.ember, h * 0.45)
        } else {
            base.lerp(t.surface_hi, h)
        };
        // на глубоком акценте (выбранное, «опасные») — белый в обеих темах
        let on_deep = if crate::theme::lightness(fill) > 0.6 { crate::gfx::C::hex(0x0b0909) } else { crate::theme::WHITE };
        let fg = if !enabled {
            // on the light theme the faint grey on a light fill is hard to read: disabled text takes the dim grey there
            if t.light { t.text_dim.lerp(t.text_faint, 0.35) } else { t.text_faint }
        } else if tone == Tone::Ghost && !selected {
            t.text_dim.lerp(t.text_hi, h)
        } else if tone == Tone::Plain && !selected {
            t.text
        } else if tone == Tone::Primary && !selected {
            t.on_accent
        } else {
            on_deep
        };
        // the flat looks press by shrinking the plate (shared follow motion); the pixel looks shift by one pixel
        let flat = self.flat();
        let (pr, run) = if flat { crate::motion::follow((r.x, r.y + 1_000_000), if down { 1.0 } else { 0.0 }) } else { (0.0, false) };
        self.anim |= run;
        let d = if down && !flat { 1 } else { 0 };
        let inset = (pr * 2.0).round() as i32;
        if tone != Tone::Ghost || selected || hov {
            let solid = tone != Tone::Ghost || selected;
            let outline = if tone == Tone::Plain && !selected { t.border.lerp(t.red, h) } else { CLEAR };
            let st = BoxStyle::new(fill, outline).shadow(if solid { 2 } else { 0 }).bevel(solid).pressed(down);
            let pr_r = if flat { R::new(r.x + inset, r.y + inset, r.w - 2 * inset, r.h - 2 * inset) } else { R::new(r.x + d, r.y + d, r.w, r.h) };
            self.cv.pxbox(pr_r, &st);
            if flat && polish() && solid && pr_r.w > 24 {
                // the glass edge: a hairline of light along the top of a raised button
                self.cv.fill(R::new(pr_r.x + 8, pr_r.y + 1, pr_r.w - 16, 1), crate::gfx::C(0xffffffff).alpha(0.14));
            }
        }
        // содержимое по центру
        let face = font::PX;
        let tw = if text.is_empty() { 0 } else { self.w(face, text) };
        // длинная надпись (другой язык) важнее значка: значок уступает ей место
        // the flat looks draw a 16 px line glyph (the floor of the dropdown icons); the pixel looks keep the 7 px grid at 2x
        let isz = if self.flat() { crate::tokens::size::GLYPH } else { 14 };
        let iw = if icon.is_empty() || (tw > 0 && tw + isz + 15 > r.w) { 0 } else { isz };
        let gap = if tw > 0 && iw > 0 { 7 } else { 0 };
        let total = tw + iw + gap;
        let mut x = (r.x + (r.w - total) / 2).max(r.x + 4) + d;
        if iw > 0 {
            if isz == 14 {
                self.cv.icon(icon, x, r.y + (r.h - 14) / 2 + d, 2, fg);
            } else {
                self.cv.icon_px(icon, x, r.y + (r.h - isz) / 2 + d, isz, fg);
            }
            x += iw + gap;
        }
        if tw > 0 {
            let avail = r.right() - x - 4;
            self.text_in(face, R::new(x, r.y + d, avail.max(0), r.h), text, fg);
        }
        if enabled {
            self.zone(r, act, Cur::Pointer);
        }
        hov
    }

    /// маленькая кнопка-иконка без подложки
    pub fn ghost(&mut self, r: R, icon: &str, act: A) -> bool {
        self.button(r, "", icon, Tone::Ghost, false, true, act)
    }

    /// the flat looks (Orbit, neutral): round corners and no bevel; the controls become a switch and a slider with a knob
    pub fn flat(&self) -> bool {
        !self.cv.style.bevel && self.cv.style.corners == crate::style::Corners::Round
    }

    /// the pill switch of the flat looks at animation value `k` (0 off, 1 on): the track and the knob move and blend together
    pub fn switch(&mut self, sw: R, k: f32) {
        let t = self.t;
        let (fill, line) = (t.surface_hi.lerp(t.red, k), t.border.lerp(t.red, k));
        if k > 0.02 && polish() {
            // the lit track glows a little: a soft halo in the accent
            self.cv.rounded(R::new(sw.x - 2, sw.y - 2, sw.w + 4, sw.h + 4), (sw.h + 4) / 2, t.red.alpha(0.16 * k));
        }
        self.cv.pxbox(sw, &BoxStyle { notch: 32, ..BoxStyle::new(fill, line) });
        if polish() {
            self.cv.fill(R::new(sw.x + sw.h / 2, sw.y + 1, sw.w - sw.h, 1), t.text_hi.alpha(0.10));
        }
        let knob = SWITCH_H - 4;
        let kx = sw.x + 2 + (k * (sw.w - 4 - knob) as f32).round() as i32;
        self.cv.pxbox(R::new(kx, sw.y + 2, knob, knob), &BoxStyle { notch: 32, ..BoxStyle::new(t.text_dim.lerp(t.on_accent, k), CLEAR).shadow(1) });
    }

    /// пиксельный флажок: квадрат с «лампочкой» внутри и подпись; в плоских видах — переключатель 34x18 справа
    pub fn toggle(&mut self, r: R, text: &str, hint: &str, on: bool, act: A) {
        self.note(crate::a11y::Role::Toggle, text, hint, r, on, false, true, 0.0);
        let t = self.t;
        let hov = self.hover(r);
        if self.flat() {
            let (hk, hrun) = crate::motion::follow_hover((r.x, r.y + 2_000_000), if hov { 1.0 } else { 0.0 });
            self.anim |= hrun;
            if polish() && hk > 0.01 {
                self.cv.pxbox(R::new(r.x - 8, r.y - 2, r.w + 16, r.h + 2), &BoxStyle { notch: 2, ..BoxStyle::new(t.surface_hi.alpha(0.38 * hk), CLEAR) });
            } else if !polish() && hov {
                self.cv.pxbox(R::new(r.x - 4, r.y, r.w + 8, r.h), &BoxStyle::new(t.surface_hi.alpha(0.35), CLEAR));
            }
            let sw = R::new(r.right() - SWITCH_W, r.y + 1, SWITCH_W, SWITCH_H);
            let (k, run) = crate::motion::follow((sw.x, sw.y), if on { 1.0 } else { 0.0 });
            self.anim |= run;
            self.switch(sw, k);
            // row label 14-15 px in the strong text colour, helper smaller and muted: two clear levels
            if polish() {
                self.text_in(font::PX, R::new(r.x, r.y + 1, r.w - SWITCH_W - 10, 20), text, t.text_hi);
                if !hint.is_empty() {
                    self.text_in(font::px(14), R::new(r.x, r.y + 21, r.w - SWITCH_W - 10, 16), hint, t.text_dim.lerp(t.text_faint, 0.25));
                }
            } else {
                self.text_in(font::PX, R::new(r.x, r.y + 2, r.w - SWITCH_W - 10, 20), text, if hov { t.text_hi } else { t.text });
                if !hint.is_empty() {
                    self.text_in(font::PX, R::new(r.x, r.y + 22, r.w, 16), hint, t.text_dim.lerp(t.text_faint, 0.4));
                }
            }
            self.zone(r, act, Cur::Pointer);
            return;
        }
        let b = R::new(r.x, r.y + 4, 16, 16);
        self.cv.pxbox(b, &BoxStyle::new(t.code_bg, if hov { t.red } else { t.border }));
        if on {
            self.cv.fill(R::new(b.x + 4, b.y + 4, 8, 8), t.ember);
        }
        self.text_in(font::PX, R::new(r.x + 26, r.y + 2, r.w - 26, 20), text, if hov { t.text_hi } else { t.text });
        if !hint.is_empty() {
            self.text_in(font::PX, R::new(r.x + 26, r.y + 22, r.w - 26, 16), hint, t.text_faint);
        }
        self.zone(r, act, Cur::Pointer);
    }

    /// ползунок из клеток: подпись, значение справа, шкала под ними
    #[allow(clippy::too_many_arguments)]
    pub fn slider(&mut self, r: R, text: &str, v: f32, vtext: &str, segments: i32, act: A) {
        self.note(crate::a11y::Role::Slider, text, vtext, R::new(r.x, r.y, r.w, 40), false, false, true, v);
        let t = self.t;
        let flat = self.flat();
        let pol = flat && polish();
        self.text_in(font::PX, R::new(r.x, r.y, r.w - 80, 20), text, if pol { t.text_hi } else { t.text });
        let hov = self.hover(R::new(r.x, r.y + 18, r.w, 22));
        if pol {
            // the value sits in a chip (accent tint, bold, accent mixed toward the text colour for the readability floor)
            let vf = font::bold(14);
            let cw = self.f.width(vf, vtext) + 16;
            let chip = R::new(r.right() - cw, r.y - 1, cw, 20);
            self.cv.pxbox(chip, &BoxStyle { notch: 32, ..BoxStyle::new(t.red.alpha(0.16), t.red.alpha(0.3)) });
            self.cv.text_center(self.f, vf, chip, vtext, t.red.lerp(t.text_hi, 0.45));
        } else {
            // the value is lifted a little toward the text colour: accent text alone fell under the readability floor on busy pictures at low glass
            self.text_right(font::PX, R::new(r.x, r.y, r.w, 20), vtext, t.red.lerp(t.text_hi, 0.3));
        }
        if flat {
            let tr = R::new(r.x, r.y + 26, r.w, 8);
            self.cv.pxbox(tr, &BoxStyle { notch: 32, ..BoxStyle::new(t.surface_hi, CLEAR) });
            let fw = ((tr.w - 18) as f32 * v.clamp(0.0, 1.0)).round() as i32 + 9;
            self.cv.pxbox(R::new(tr.x, tr.y, fw, tr.h), &BoxStyle { notch: 32, ..BoxStyle::new(t.red.lerp(t.ember, 0.35), CLEAR) });
            let (g, run) = crate::motion::follow_hover((tr.x, tr.y), if hov { 1.0 } else { 0.0 });
            self.anim |= run;
            let k = 18 + 2 * g.round() as i32;
            let kr = R::new(tr.x + fw - 9 - (k - 18) / 2, tr.cy() - k / 2, k, k);
            self.cv.pxbox(kr, &BoxStyle { notch: 32, stroke: 2, ..BoxStyle::new(t.text_hi, t.red).shadow(1) });
            if pol && hov && self.down {
                // while dragging a bubble with the value rides above the knob
                let bw = self.f.width(font::bold(14), vtext) + 18;
                let b = R::new((kr.x + kr.w / 2 - bw / 2).clamp(r.x, r.right() - bw), kr.y - 30, bw, 24);
                self.cv.pxbox(b, &BoxStyle { notch: 8, ..BoxStyle::new(t.surface_hi, t.red.alpha(0.7)).shadow(1) });
                self.cv.text_center(self.f, font::bold(14), b, vtext, t.text_hi);
            }
            self.zone(R::new(r.x, r.y + 18, r.w, 22), act, Cur::Pointer);
            return;
        }
        let g = R::new(r.x, r.y + 24, r.w, 12);
        self.cv.gauge(g, segments, v, if hov { t.ember } else { t.red }, if hov { t.surface_hi } else { t.surface.lerp(t.border, 0.3) }, 2);
        self.zone(R::new(r.x, r.y + 18, r.w, 22), act, Cur::Pointer);
    }

    /// поле ввода: тёмное, рамка, при фокусе — акцент, курсор-уголь
    pub fn field(&mut self, r: R, f: &Field, placeholder: &str, focused: bool, masked: bool, act: A) {
        self.note(crate::a11y::Role::TextInput, placeholder, if masked { "" } else { &f.text }, r, false, focused, true, 0.0);
        let t = self.t;
        if focused && self.flat() && polish() {
            // focus ring: a soft accent halo around the field
            self.cv.rounded(R::new(r.x - 3, r.y - 3, r.w + 6, r.h + 6), (r.h + 6) / 2 - 2, t.red.alpha(0.22));
        }
        self.cv.pxbox(r, &BoxStyle::new(t.code_bg, if focused { t.red } else { t.border }));
        self.field_text(R::new(r.x + 10, r.y, r.w - 20, r.h), f, placeholder, focused, masked, None);
        self.zone(r, act, Cur::Text);
    }

    /// the text of a field inside `inner`: the typed text (scrolled so the cursor shows) or the hint, the selection and the cursor. A look draws
    /// its own box around it (`field` is the pixel one); `slim` = (hint colour, cursor colour) draws a 2 px cursor that does not cover the hint
    pub fn field_text(&mut self, inner: R, f: &Field, placeholder: &str, focused: bool, masked: bool, slim: Option<(C, C)>) {
        let t = self.t;
        let r = inner;
        let face = font::PX;
        let shown: String = if masked { "■".repeat(f.text.chars().count()) } else { f.text.clone() };
        let before: String = shown.chars().take(f.cur).collect();
        // введённое — как есть, без перевода интерфейса (набранное «сон» не станет «sleep»)
        let bw = self.f.width(face, &before);
        // прокрутка: курсор всегда виден
        let shift = (bw - (inner.w - 10)).max(0);
        self.cv.push_clip(inner);
        if shown.is_empty() {
            // в фокусе подсказка начинается за курсором, иначе он закрывает её первую букву
            let off = if focused { if slim.is_none() { 12 } else { 4 } } else { 0 };
            self.text_in(face, R::new(inner.x + off, inner.y, inner.w - off, inner.h), placeholder, slim.map_or(t.text_faint, |s| s.0));
        } else {
            let y = inner.y + (inner.h - self.f.line(face)) / 2;
            if f.all {
                // выделение — подложка цвета выделения под всем текстом
                let tw = self.f.width(face, &shown);
                self.cv.fill(R::new(inner.x - shift - 1, y - 1, tw + 2, self.f.line(face) + 2), t.selection);
            }
            self.cv.text(self.f, face, inner.x - shift, y, &shown, if f.all { t.text_hi } else { t.text });
        }
        if focused && self.blink {
            let lh = self.f.line(face);
            self.cv.fill(R::new(inner.x - shift + bw, r.y + (r.h - lh) / 2, if slim.is_some() { 2 } else { 8 }, lh), slim.map_or(t.ember, |s| s.1));
        }
        self.cv.pop_clip();
    }

    /// шапка панели: квадрат-маркер, заголовок, справа — кнопки
    pub fn header(&mut self, r: R, icon: &str, title: &str, sub: &str) {
        self.note(crate::a11y::Role::Heading, title, sub, r, false, false, true, 0.0);
        let t = self.t;
        self.cv.header(&t, r);
        let mut x = r.x + 10;
        if icon.is_empty() {
            self.cv.fill(R::new(x, r.cy() - 3, 6, 6), t.red);
            x += 14;
        } else {
            self.cv.icon(icon, x, r.cy() - 7, 2, t.red);
            x += 22;
        }
        let w = self.text_in(font::PX, R::new(x, r.y, r.w - x - 40, r.h - 1), title, t.text);
        if !sub.is_empty() {
            self.text_in(font::PX, R::new(x + w + 8, r.y, r.w / 2, r.h - 1), sub, t.text_faint);
        }
    }

    /// рамка окна шелла: стекло, контур, тень
    pub fn frame(&mut self, r: R, accent: bool) {
        let t = self.t;
        // flat looks: a thin rim that leans to the accent
        let rim = if accent { t.red } else if self.flat() { t.border.lerp(t.red, 0.4) } else { t.border };
        self.cv.pxbox(r, &BoxStyle::new(t.glass_bg(), rim).shadow(6));
        self.zone(r, A::block(), Cur::Default);
    }
}

/// затереть строку нулями и очистить (пароли не остаются в отпущенной памяти)
pub fn wipe(s: &mut String) {
    // SAFETY: нули — допустимый UTF-8
    wipe_bytes(unsafe { s.as_mut_vec() });
    s.clear();
}

/// затереть байты нулями так, что компилятор не выбросит запись: память дальше никто не читает,
/// и обычная запись (write_bytes) перед освобождением — «мёртвая», её вправе убрать оптимизатор
pub fn wipe_bytes(b: &mut [u8]) {
    for p in b.iter_mut() {
        // SAFETY: p — ссылка на живой байт среза
        unsafe { std::ptr::write_volatile(p, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// текст из буфера обмена для поля ввода: не дольше секунды и не больше 64 КБ — зависшая
/// программа-владелец буфера не должна замораживать окно
pub fn paste() -> Option<String> {
    use std::io::Read;
    let mut ch = std::process::Command::new("wl-paste").args(["-n", "-t", "text"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().ok()?;
    let mut out = ch.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = (&mut out).take(64 * 1024).read_to_end(&mut b);
        let _ = tx.send(b);
    });
    let r = rx.recv_timeout(std::time::Duration::from_secs(1)).ok();
    let _ = ch.kill();
    let _ = ch.wait();
    r.map(|b| String::from_utf8_lossy(&b).replace(['\n', '\r'], " "))
}

#[cfg(test)]
mod wipe_tests {
    #[test]
    fn wiping_zeroes_every_byte_and_empties_the_string() {
        let mut b = *b"hunter2 secret";
        super::wipe_bytes(&mut b);
        assert!(b.iter().all(|&x| x == 0));
        let mut s = String::from("пароль-123");
        super::wipe(&mut s);
        assert!(s.is_empty());
        let mut z: Vec<u8> = vec![];
        super::wipe_bytes(&mut z);
    }
}

#[cfg(test)]
mod field_key_tests {
    use super::{Edited, Field, KeyIn};

    fn ctrl(c: char) -> KeyIn<'static> {
        KeyIn { sym: c.to_ascii_lowercase() as u32, code: 0, text: None, ctrl: true, shift: false, alt: false }
    }
    fn typed(t: &'static str) -> KeyIn<'static> {
        KeyIn { sym: 0, code: 0, text: Some(t), ctrl: false, shift: false, alt: false }
    }
    fn sym(s: u32, ctrl: bool) -> KeyIn<'static> {
        KeyIn { sym: s, code: 0, text: None, ctrl, shift: false, alt: false }
    }

    #[test]
    fn ctrl_a_then_typing_replaces_everything() {
        let mut f = Field::default();
        f.set("report.txt");
        assert_eq!(f.key(&ctrl('A')), Edited::Changed);
        assert_eq!(f.selected(), Some("report.txt"));
        f.key(&typed("x"));
        assert_eq!(f.text, "x");
    }

    #[test]
    fn shortcuts_work_by_key_position_in_other_layouts() {
        // Ctrl+A в русской раскладке: keysym «ф» (0x6c6), клавиша A (evdev 30)
        let mut f = Field::default();
        f.set("текст");
        f.key(&KeyIn { sym: 0x6c6, code: 30, text: None, ctrl: true, shift: false, alt: false });
        assert!(f.all);
        assert_eq!(super::latin_of(0x6c6, 46), Some('C'));
        assert_eq!(super::latin_of(0x71, 30), Some('Q'), "AZERTY: the letter wins over the position");
    }

    #[test]
    fn undo_and_redo_walk_the_edits() {
        let mut f = Field::default();
        for t in ["a", "b", "c"] {
            f.key(&typed(t));
        }
        f.key(&ctrl('Z'));
        assert_eq!(f.text, "ab");
        f.key(&ctrl('Z'));
        assert_eq!(f.text, "a");
        f.key(&KeyIn { shift: true, ..ctrl('Z') });
        assert_eq!(f.text, "ab");
        f.key(&typed("x"));
        f.key(&ctrl('Y'));
        assert_eq!(f.text, "abx", "a new edit forgets what was undone");
    }

    #[test]
    fn words_jump_and_delete() {
        let mut f = Field::default();
        f.set("open the file");
        f.key(&sym(0xff51, true));
        assert_eq!(f.cur, 9);
        f.key(&sym(0xff51, true));
        assert_eq!(f.cur, 5);
        f.key(&sym(0xffff, true));
        assert_eq!(f.text, "open  file");
        f.key(&sym(0xff53, true));
        assert_eq!(f.cur, 10);
    }

    #[test]
    fn a_secret_field_neither_copies_nor_remembers() {
        let mut f = Field { secret: true, ..Default::default() };
        f.key(&typed("hunter2"));
        f.key(&ctrl('A'));
        f.key(&ctrl('X'));
        assert_eq!(f.text, "hunter2", "cut does nothing in a password");
        f.key(&typed("z"));
        f.key(&ctrl('Z'));
        assert_eq!(f.text, "z", "no history to go back to");
    }

    #[test]
    fn a_letter_typed_with_alt_held_still_goes_in() {
        let mut f = Field { secret: true, ..Default::default() };
        f.key(&KeyIn { sym: 0x40, code: 0, text: Some("@"), ctrl: false, shift: false, alt: true });
        assert_eq!(f.text, "@", "AltGr / right Alt letters reach a password field");
    }

    #[test]
    fn keys_that_are_not_the_fields_go_back_to_the_window() {
        let mut f = Field::default();
        assert_eq!(f.key(&sym(0xff0d, false)), Edited::No, "Enter");
        assert_eq!(f.key(&sym(0xff1b, false)), Edited::No, "Esc");
        assert_eq!(f.key(&ctrl('P')), Edited::No);
    }
}
