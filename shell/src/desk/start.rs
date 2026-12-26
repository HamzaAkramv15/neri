// Меню «пуск» панели задач режима «стол»: поле поиска, закреплённые программы (те же, что в доке), недавние и список всех программ A-Z;
// внизу имя пользователя и кнопки блокировки, сна и выключения. Список программ тот же, что у лаунчера (`st.apps`, счётчики запусков из
// launch-last.json): второго индекса нет. Всплывашка «start» открывается кнопкой панели у её края (panels.rs `popup_place`).
// Клавиши: набор текста ищет сразу, стрелки ходят, Enter запускает, Tab открывает «все программы», Esc отменяет поиск, возвращает назад, закрывает.

use crate::app::{App, SKind, State};
use crate::gfx::R;
use crate::orbitkit;
use crate::ui::{Act, Cur, Field, Ui};
use crate::popkit::{fill as round_fill, ring};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub const W: i32 = 470;
/// порядок списка «все программы»: по алфавиту или по разделам (desk/cats.rs)
pub const ORDERS: &[(&str, &str)] = &[("alpha", "по алфавиту"), ("category", "по разделам")];

/// закреплённые: столбцов, строк не больше; клетка
const COLS: usize = 6;
const MAX_PIN_ROWS: usize = 3;
const TILE_H: i32 = 76;
/// недавние: два столбца, строка
const REC_COLS: usize = 2;
const REC_ROWS: usize = 3;
const REC_H: i32 = 40;
/// список «все программы» и результаты поиска: строка и сколько строк видно сразу
const ROW_H: i32 = 36;
pub const LIST_ROWS: usize = 11;
const SEARCH_H: i32 = 36;
const FOOT_H: i32 = 48;
const CAP_H: i32 = 24;
const GAP: i32 = 12;
/// высота пустого раздела: состояние из набора states
const EMPTY_H: i32 = 64;

#[derive(Default)]
pub struct StartState {
    pub field: Field,
    /// открыта вкладка «все программы»
    pub all: bool,
    /// выбранная клетка по всем разделам подряд; видна, когда `nav` (нажимали стрелки) или идёт поиск
    pub cur: usize,
    pub nav: bool,
    /// первая видимая строка списка
    pub scroll: usize,
    /// id недавних программ, самые свежие первыми
    pub recent: Vec<String>,
}

/// что показано сейчас: индексы в `st.apps`
#[derive(Default, Debug, PartialEq)]
pub struct View {
    pub pinned: Vec<usize>,
    pub recent: Vec<usize>,
    /// список (все программы A-Z или результаты поиска); пуст на главной вкладке
    pub list: Vec<usize>,
    pub searching: bool,
}

impl View {
    /// разделы для хождения стрелками: (сколько клеток, столбцов)
    pub fn sections(&self) -> Vec<(usize, usize)> {
        if self.searching || !self.list.is_empty() {
            vec![(self.list.len(), 1)]
        } else {
            vec![(self.pinned.len(), COLS), (self.recent.len(), REC_COLS)]
        }
    }
    /// id программы клетки `cur` (клетки идут по разделам подряд)
    pub fn at(&self, cur: usize) -> Option<usize> {
        if !self.list.is_empty() || self.searching {
            return self.list.get(cur).copied();
        }
        if cur < self.pinned.len() {
            return self.pinned.get(cur).copied();
        }
        self.recent.get(cur - self.pinned.len()).copied()
    }
    pub fn total(&self) -> usize {
        self.sections().iter().map(|s| s.0).sum()
    }
}

/// куда ведёт стрелка из клетки `cur` по разделам `secs` (длина, столбцов): внутри раздела на столбцы, дальше — в соседний раздел
pub fn step(secs: &[(usize, usize)], cur: usize, dir: Dir) -> usize {
    let total: usize = secs.iter().map(|s| s.0).sum();
    if total == 0 {
        return 0;
    }
    let cur = cur.min(total - 1);
    // раздел и место в нём
    let (mut base, mut sec) = (0, 0);
    while sec < secs.len() && cur >= base + secs[sec].0 {
        base += secs[sec].0;
        sec += 1;
    }
    let (len, cols) = secs[sec];
    let i = cur - base;
    let col = i % cols;
    match dir {
        Dir::Right => (cur + 1).min(total - 1),
        Dir::Left => cur.saturating_sub(1),
        Dir::Down => {
            if i + cols < len {
                return cur + cols;
            }
            // последняя строка раздела: в следующий непустой раздел, тот же столбец
            let mut nb = base + len;
            for &(nl, nc) in &secs[sec + 1..] {
                if nl > 0 {
                    return nb + col.min(nc - 1).min(nl - 1);
                }
                nb += nl;
            }
            // дальше нет: в последнюю клетку, если в строке ниже что-то осталось
            cur
        }
        Dir::Up => {
            if i >= cols {
                return cur - cols;
            }
            let mut pb = base;
            for k in (0..sec).rev() {
                let (pl, pc) = secs[k];
                pb -= pl;
                if pl > 0 {
                    let last_row = (pl - 1) / pc * pc;
                    return pb + (last_row + col.min(pc - 1)).min(pl - 1);
                }
            }
            cur
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// совпадение запроса с программой: название весит больше всего, потом общее имя и ключевые слова (0 — нет совпадения)
fn match_score(a: &neri_px::icons::App, q: &str) -> i32 {
    let n = crate::launcher::score(&a.name, q) * 3;
    let g = crate::launcher::score(&a.generic, q) * 2;
    let k = crate::launcher::score(&a.keywords, q);
    n.max(g).max(k)
}

/// видимое по запросу, вкладке и данным: закреплённые из дока (только установленные), недавние, все по алфавиту или найденные
pub fn view(st: &State) -> View {
    let apps = &st.apps;
    let q = st.start.field.text.trim().to_lowercase();
    if !q.is_empty() {
        let mut hits: Vec<(i32, usize)> = apps.iter().enumerate().filter(|(_, a)| !a.name.is_empty()).filter_map(|(i, a)| Some((match_score(a, &q), i)).filter(|s| s.0 > 0)).collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then(apps[a.1].name.to_lowercase().cmp(&apps[b.1].name.to_lowercase())));
        return View { list: hits.into_iter().map(|h| h.1).collect(), searching: true, ..Default::default() };
    }
    if st.start.all {
        let mut v: Vec<usize> = (0..apps.len()).filter(|i| !apps[*i].name.is_empty()).collect();
        if st.set.desk_start_order == "category" {
            v.sort_by_cached_key(|i| (super::cats::rank(super::cats::of(&apps[*i].categories)), apps[*i].name.to_lowercase()));
        } else {
            v.sort_by_cached_key(|i| apps[*i].name.to_lowercase());
        }
        return View { list: v, ..Default::default() };
    }
    let pinned: Vec<usize> = st.set.dock_pins.iter().filter_map(|id| apps.iter().position(|a| &a.id == id)).take(COLS * MAX_PIN_ROWS).collect();
    let recent: Vec<usize> = st.start.recent.iter().filter_map(|id| apps.iter().position(|a| &a.id == id)).take(REC_COLS * REC_ROWS).collect();
    View { pinned, recent, ..Default::default() }
}

/// недавние из launch-last.json: id, самые свежие первыми
pub fn load_recent() -> Vec<String> {
    let m: std::collections::HashMap<String, u64> = std::fs::read_to_string(crate::config::state_dir().join("launch-last.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut v: Vec<(String, u64)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter().map(|x| x.0).collect()
}

/// размер всплывашки: ширина постоянная, высота по содержимому (закреплённые и недавние занимают сколько им нужно, список — одиннадцать строк)
pub fn size(st: &State) -> (i32, i32) {
    let v = view(st);
    let body = SEARCH_H + GAP + if v.searching || st.start.all { CAP_H + list_rows(&v) as i32 * ROW_H } else { main_h(&v) } + GAP + FOOT_H;
    (W, body + 18)
}

/// сколько строк занимает список: все программы — полные одиннадцать, поиск — сколько нашлось (не меньше трёх, там живёт «ничего не нашлось»)
fn list_rows(v: &View) -> usize {
    if v.searching { v.list.len().clamp(3, LIST_ROWS) } else { LIST_ROWS }
}

fn main_h(v: &View) -> i32 {
    let pin_rows = v.pinned.len().div_ceil(COLS).clamp(1, MAX_PIN_ROWS) as i32;
    let rec_rows = v.recent.len().div_ceil(REC_COLS).clamp(1, REC_ROWS) as i32;
    // пустой раздел показывает состояние (значок и две строки): ему нужно больше строки списка
    let rec_h = if v.recent.is_empty() { EMPTY_H } else { rec_rows * REC_H };
    CAP_H + pin_rows * TILE_H + 8 + CAP_H + rec_h
}

pub fn draw(ui: &mut Ui, st: &State, b: R) {
    let tk = crate::popkit::tokens(ui, &st.set);
    let c = tk.roles;
    let s = &st.start;
    let v = view(st);
    // поиск
    let sr = R::new(b.x, b.y, b.w, SEARCH_H);
    crate::popkit::search(ui, st, sr, &s.field, "найти программу…", "", Act::Block);
    let mut y = b.y + SEARCH_H + GAP;
    let foot = R::new(b.x, b.bottom() - FOOT_H, b.w, FOOT_H);
    let show_cur = s.nav || v.searching;
    if v.searching || s.all {
        // список: заголовок, строки, прокрутка
        let head = if v.searching { crate::tf!("найдено: {}", "found: {}", "encontrados: {}", v.list.len()) } else { crate::tf!("все программы: {}", "all apps: {}", "todos os programas: {}", v.list.len()) };
        let by_cat = st.set.desk_start_order == "category" && !v.searching;
        ui.text_in(neri_px::font::px(14), R::new(b.x + 2, y, b.w - 164 - if v.searching { 0 } else { ORDER_W + 6 }, CAP_H), &head.to_uppercase(), c.text_sub);
        if !v.searching {
            order_chip(ui, st, R::new(b.right() - 156 - 6 - ORDER_W, y - 2, ORDER_W, CAP_H + 2));
            back_button(ui, st, R::new(b.right() - 156, y - 2, 156, CAP_H + 2), "закреплённые", "left", Act::StartAll(false));
        }
        y += CAP_H;
        let area = R::new(b.x, y, b.w, list_rows(&v) as i32 * ROW_H);
        if v.list.is_empty() {
            neri_px::states::empty_lines_i(ui, area, "search", "ничего не нашлось", Some("проверь написание или открой «все программы»"));
        }
        let first = s.scroll.min(v.list.len().saturating_sub(LIST_ROWS));
        let mut prev_letter = if first > 0 { letter(&st.apps[v.list[first - 1]].name) } else { None };
        for (row, &ai) in v.list.iter().enumerate().skip(first).take(LIST_ROWS) {
            let a = &st.apps[ai];
            let r = R::new(b.x, y + (row - first) as i32 * ROW_H, b.w - 8, ROW_H - 2);
            let sel = show_cur && s.cur == row;
            row_bg(ui, st, r, sel);
            let ic = R::new(r.x + 10, r.y + (r.h - 24) / 2, 24, 24);
            let l = letter(&a.name);
            // по разделам: над первой программой раздела тонкая черта, название раздела — справа в её строке
            let cat = super::cats::of(&a.categories);
            if by_cat && (row == 0 || super::cats::of(&st.apps[v.list[row - 1]].categories) != cat) {
                if row > first {
                    ui.cv.fill(R::new(r.x + 8, r.y - 1, r.w - 16, 1), c.text_sub.alpha(0.18));
                }
                ui.text_right(orbitkit::small(), R::new(r.x + r.w / 2, r.y, r.w / 2 - 14, r.h), crate::i18n::tr(super::cats::name(cat)), c.accent);
            }
            // группа A-Я: буква в узкой колонке слева у первой программы группы
            let gut = if v.searching || by_cat { 0 } else { 22 };
            if !v.searching && !by_cat && l != prev_letter {
                if let Some(l) = l {
                    ui.text_center(orbitkit::small(), R::new(r.x + 6, r.y, 22, r.h), &l.to_string(), c.accent);
                }
            }
            prev_letter = l;
            let ic = R::new(r.x + 10 + gut, ic.y, 24, 24);
            ui.app_icon(&a.icon, ic.x, ic.y, 24, 1.0);
            let tx = ic.right() + 12;
            ui.text_in(orbitkit::body(), R::new(tx, r.y, r.right() - tx - 12, r.h), &a.name, c.text);
            ui.note(neri_px::a11y::Role::Button, &a.name, "", r, false, sel, true, 0.0);
            ui.zone(r, Act::StartApp(a.id.clone()), Cur::Pointer);
        }
        // полоса прокрутки: тонкая дорожка справа, если строк больше, чем видно
        if v.list.len() > LIST_ROWS {
            let track = R::new(b.right() - 4, area.y + 2, 4, area.h - 4);
            round_fill(ui, track, 2, c.text_sub.alpha(0.12));
            let th = (track.h * LIST_ROWS as i32 / v.list.len() as i32).max(24);
            let ty = track.y + (track.h - th) * first as i32 / (v.list.len() - LIST_ROWS).max(1) as i32;
            round_fill(ui, R::new(track.x, ty, 4, th), 2, c.text_sub.alpha(0.45));
            ui.zone(area, Act::StartScroll, Cur::Default);
        }
    } else {
        // закреплённые
        ui.text_in(neri_px::font::px(14), R::new(b.x + 2, y, b.w - 164, CAP_H), &crate::i18n::tr("закреплённые").to_uppercase(), c.text_sub);
        back_button(ui, st, R::new(b.right() - 156, y - 2, 156, CAP_H + 2), "все программы", "right", Act::StartAll(true));
        y += CAP_H;
        if v.pinned.is_empty() {
            neri_px::states::empty_lines_i(ui, R::new(b.x, y, b.w, TILE_H), "pin", "ничего не закреплено", Some("правый щелчок по программе закрепляет её"));
        }
        let tw = b.w / COLS as i32;
        for (i, &ai) in v.pinned.iter().enumerate() {
            let a = &st.apps[ai];
            let r = R::new(b.x + (i % COLS) as i32 * tw, y + (i / COLS) as i32 * TILE_H, tw, TILE_H - 2);
            let sel = show_cur && s.cur == i;
            row_bg(ui, st, r.inset(2), sel);
            ui.app_icon(&a.icon, r.x + (r.w - 32) / 2, r.y + 10, 32, 1.0);
            let nm = fit(ui, &a.name, r.w - 6);
            ui.text_center(orbitkit::small(), R::new(r.x + 3, r.y + 10 + 32 + 6, r.w - 6, 16), &nm, c.text_sub);
            ui.note(neri_px::a11y::Role::Button, &a.name, "", r, false, sel, true, 0.0);
            ui.zone(r, Act::StartApp(a.id.clone()), Cur::Pointer);
        }
        y += v.pinned.len().div_ceil(COLS).clamp(1, MAX_PIN_ROWS) as i32 * TILE_H + 8;
        // недавние
        ui.text_in(neri_px::font::px(14), R::new(b.x + 2, y, b.w, CAP_H), &crate::i18n::tr("недавние").to_uppercase(), c.text_sub);
        y += CAP_H;
        if v.recent.is_empty() {
            neri_px::states::empty_lines_i(ui, R::new(b.x, y, b.w, EMPTY_H), "clock", "пока ничего не запускали", None);
        }
        let rw = b.w / REC_COLS as i32;
        for (i, &ai) in v.recent.iter().enumerate() {
            let a = &st.apps[ai];
            let r = R::new(b.x + (i % REC_COLS) as i32 * rw, y + (i / REC_COLS) as i32 * REC_H, rw - 4, REC_H - 2);
            let sel = show_cur && s.cur == v.pinned.len() + i;
            row_bg(ui, st, r, sel);
            ui.app_icon(&a.icon, r.x + 8, r.y + (r.h - 24) / 2, 24, 1.0);
            ui.text_in(orbitkit::small(), R::new(r.x + 40, r.y, r.w - 46, r.h), &a.name, c.text);
            ui.note(neri_px::a11y::Role::Button, &a.name, "", r, false, sel, true, 0.0);
            ui.zone(r, Act::StartApp(a.id.clone()), Cur::Pointer);
        }
    }
    footer(ui, st, foot);
}

/// первая буква названия заглавной: метка раздела в списке «все программы»
fn letter(name: &str) -> Option<char> {
    name.chars().next().map(|c| c.to_uppercase().next().unwrap_or(c))
}

/// название, обрезанное до `w` пикселей с многоточием
fn fit(ui: &mut Ui, s: &str, w: i32) -> String {
    if ui.w(orbitkit::small(), s) <= w {
        return s.to_string();
    }
    let ch: Vec<char> = s.chars().collect();
    let mut n = ch.len();
    while n > 1 {
        n -= 1;
        let t: String = ch[..n].iter().collect::<String>() + "…";
        if ui.w(orbitkit::small(), &t) <= w {
            return t;
        }
    }
    "…".into()
}

/// фон клетки: при наведении светлее, у выбранной клавишами — акцентное кольцо
fn row_bg(ui: &mut Ui, st: &State, r: R, sel: bool) {
    let tk = crate::popkit::tokens(ui, &st.set);
    let rad = tk.radii.md.min(r.h / 2);
    let hot = ui.hover(r);
    if sel {
        round_fill(ui, r, rad, tk.roles.accent.alpha(0.14));
        ring(ui, r, rad, tk.roles.accent.alpha(0.45));
    } else if hot {
        round_fill(ui, r, rad, tk.surface_hover.alpha(0.9));
    }
}

/// маленькая кнопка в углу раздела: «все программы ›» или «‹ закреплённые»
/// ширина кнопки порядка списка в заголовке «всех программ»
const ORDER_W: i32 = 124;

/// кнопка порядка: показывает, как список упорядочен сейчас; щелчок меняет (по алфавиту ⇄ по разделам)
fn order_chip(ui: &mut Ui, st: &State, r: R) {
    let tk = crate::popkit::tokens(ui, &st.set);
    let hot = ui.hover(r);
    if hot {
        round_fill(ui, r, tk.radii.sm, tk.surface_hover.alpha(0.9));
    }
    let col = if hot { tk.roles.text } else { tk.roles.text_sub };
    let label = crate::i18n::tr(crate::widgets::name_of(ORDERS, &st.set.desk_start_order)).to_string();
    ui.cv.icon_px("swap", r.x + 6, r.y + (r.h - 12) / 2, 12, col);
    ui.text_in(orbitkit::small(), R::new(r.x + 24, r.y, r.w - 26, r.h), &label, col);
    ui.note(neri_px::a11y::Role::Button, &label, "", r, false, false, true, 0.0);
    ui.zone(r, Act::StartOrder, Cur::Pointer);
}

fn back_button(ui: &mut Ui, st: &State, r: R, label: &str, dir: &str, act: Act) {
    let tk = crate::popkit::tokens(ui, &st.set);
    let hot = ui.hover(r);
    if hot {
        round_fill(ui, r, tk.radii.sm, tk.surface_hover.alpha(0.9));
    }
    let col = if hot { tk.roles.text } else { tk.roles.text_sub };
    let tr = crate::i18n::tr(label).to_string();
    let g = R::new(if dir == "left" { r.x + 4 } else { r.right() - 18 }, r.y, 14, r.h);
    ui.cv.icon_px(if dir == "left" { "left" } else { "right" }, g.x, g.y + (r.h - 12) / 2, 12, col);
    let (tx, tw) = if dir == "left" { (r.x + 20, r.w - 22) } else { (r.x + 4, r.w - 24) };
    if dir == "right" {
        ui.text_right(orbitkit::small(), R::new(tx, r.y, tw, r.h), &tr, col);
    } else {
        ui.text_in(orbitkit::small(), R::new(tx, r.y, tw, r.h), &tr, col);
    }
    ui.note(neri_px::a11y::Role::Button, &tr, "", r, false, false, true, 0.0);
    ui.zone(r, act, Cur::Pointer);
}

/// низ меню: кружок с буквой имени, имя; справа блокировка, сон, выключение (выключение просит второго нажатия, как везде)
fn footer(ui: &mut Ui, st: &State, r: R) {
    let tk = crate::popkit::tokens(ui, &st.set);
    let c = tk.roles;
    ui.cv.fill(R::new(r.x, r.y, r.w, 1), tk.border.soft);
    let name = std::env::var("USER").unwrap_or_default();
    let cy = r.y + 6 + (r.h - 6) / 2;
    let av = R::new(r.x + 2, cy - 15, 30, 30);
    round_fill(ui, av, 15, tk.tile_on_fill);
    ring(ui, av, 15, tk.tile_on_border);
    let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into());
    ui.text_center(orbitkit::body(), av, &initial, c.accent);
    ui.text_in(orbitkit::body(), R::new(av.right() + 10, cy - 12, r.w - 200, 24), if name.is_empty() { "Neri" } else { &name }, c.text);
    let framed = neri_px::frames::app_icons("bar");
    let btns: [(&str, &str, &'static str); 3] = [("lock", "заблокировать", "lock"), ("moon", "сон", "sleep"), ("power", "выключить", "poweroff")];
    for (k, (icon, label, what)) in btns.iter().enumerate() {
        let br = R::new(r.right() - 3 * 36 + k as i32 * 36, cy - 16, 32, 32);
        let hot = ui.hover(br);
        let armed = crate::power::armed(st, what);
        if hot || armed {
            round_fill(ui, br, tk.radii.sm, if armed { c.error.alpha(0.2) } else { tk.surface_hover.alpha(0.9) });
        } else if framed {
            round_fill(ui, br, tk.radii.sm, c.surface.alpha(0.7));
        }
        orbitkit::glyph(ui, icon, br, 16, if armed { c.error } else if hot { c.text } else { c.text_sub });
        ui.note(neri_px::a11y::Role::Button, label, "", br, false, armed, true, 0.0);
        ui.zone(br, Act::StartPow(what), Cur::Pointer);
    }
}

impl App {
    /// всплывашка открылась: читаем недавние и сбрасываем поиск; программы читаются, как у лаунчера, только если папки менялись
    pub fn start_open(&mut self) {
        let stamp = crate::icons::apps_stamp();
        if self.st.apps.is_empty() || stamp != self.st.apps_stamp {
            self.st.apps = crate::icons::load_apps();
            self.st.apps_stamp = stamp;
        }
        self.st.start = StartState { recent: load_recent(), ..Default::default() };
        self.st.field_focus = Some("start");
    }

    /// кнопка «пуск» на панели `out`: левая открывает меню (настройка deskStart), иначе — список лаунчера
    pub fn start_toggle(&mut self, out: &str) {
        if self.st.locked {
            return;
        }
        if !self.st.set.desk_start {
            self.toggle_list(false);
            return;
        }
        self.close_modal();
        let (w, _) = size(&self.st);
        // у нижнего и верхнего края — у левого угла панели, у бокового — у её начала
        self.open_popup_from("start", out, (crate::desk::taskbar::MARGIN + w / 2, 0), true);
    }

    /// программа запускается, меню закрывается; счётчики запусков те же, что у лаунчера
    pub fn start_launch(&mut self, id: &str) {
        self.close_popup();
        self.launch_by_id(id, None);
        let l = &self.st.launcher;
        let _ = crate::config::write_state(&crate::config::state_dir().join("launch.json"), &serde_json::to_string(&l.counts).unwrap_or_default(), "the launcher usage counts");
        let _ = crate::config::write_state(&crate::config::state_dir().join("launch-last.json"), &serde_json::to_string(&l.last).unwrap_or_default(), "the last launched app");
    }

    /// правый щелчок: закрепить в доке или открепить (то же, что у дока)
    pub fn start_pin(&mut self, id: &str) {
        self.dock_op(id, "pin");
        self.dirty(&SKind::Popup);
        self.resize_popup();
    }

    pub fn start_all(&mut self, on: bool) {
        let s = &mut self.st.start;
        s.all = on;
        s.cur = 0;
        s.scroll = 0;
        s.nav = false;
        s.field.clear();
        self.resize_popup();
        self.dirty(&SKind::Popup);
    }

    /// порядок «всех программ» сменили (кнопкой в меню или в настройках): список с начала, меню перерисовать
    pub fn start_order_changed(&mut self) {
        let s = &mut self.st.start;
        s.cur = 0;
        s.scroll = 0;
        s.nav = false;
        self.dirty(&SKind::Popup);
    }

    pub fn start_scroll(&mut self, by: i32) {
        let n = view(&self.st).list.len();
        let s = &mut self.st.start;
        s.scroll = (s.scroll as i32 + by).clamp(0, n.saturating_sub(LIST_ROWS) as i32) as usize;
        self.dirty(&SKind::Popup);
    }

    pub fn start_power(&mut self, what: &str) {
        if self.sys_action(what) {
            self.close_popup();
        }
        self.dirty(&SKind::Popup);
    }

    /// одна клавиша меню; true — поглощена
    pub fn start_key(&mut self, e: &KeyEvent) -> bool {
        let v = view(&self.st);
        let secs = v.sections();
        let typed = !self.st.start.field.text.is_empty();
        let mut changed = false;
        let dir = match e.keysym {
            Keysym::Up => Some(Dir::Up),
            Keysym::Down => Some(Dir::Down),
            // в списке и при наборе стрелки вбок двигают курсор в поле; на сетке закреплённых ходят по клеткам
            Keysym::Left if !typed => Some(Dir::Left),
            Keysym::Right if !typed => Some(Dir::Right),
            _ => None,
        };
        if let Some(d) = dir {
            let s = &mut self.st.start;
            s.nav = true;
            s.cur = step(&secs, s.cur, d);
            self.start_keep_visible(&v);
            self.dirty(&SKind::Popup);
            return true;
        }
        match e.keysym {
            Keysym::Escape => {
                let s = &mut self.st.start;
                if typed {
                    s.field.clear();
                    s.cur = 0;
                    s.scroll = 0;
                    changed = true;
                } else if s.all {
                    self.start_all(false);
                    return true;
                } else {
                    self.close_popup();
                    return true;
                }
            }
            Keysym::Return | Keysym::KP_Enter => {
                let ai = if typed || self.st.start.nav { v.at(self.st.start.cur) } else { v.at(0).filter(|_| typed) };
                if let Some(ai) = ai {
                    let id = self.st.apps[ai].id.clone();
                    self.start_launch(&id);
                }
                return true;
            }
            Keysym::Tab | Keysym::ISO_Left_Tab if !typed => {
                let on = !self.st.start.all;
                self.start_all(on);
                return true;
            }
            Keysym::Home if !typed => {
                self.st.start.cur = 0;
                self.start_keep_visible(&v);
            }
            Keysym::End if !typed => {
                self.st.start.cur = v.total().saturating_sub(1);
                self.start_keep_visible(&v);
            }
            _ => {
                let mods = self.mods;
                let before = self.st.start.field.text.clone();
                App::edit_field(&mut self.st.start.field, e, &mods);
                changed = before != self.st.start.field.text;
            }
        }
        if changed {
            let s = &mut self.st.start;
            s.cur = 0;
            s.scroll = 0;
            s.nav = false;
            self.resize_popup();
        }
        self.dirty(&SKind::Popup);
        true
    }

    fn start_keep_visible(&mut self, v: &View) {
        let s = &mut self.st.start;
        if v.list.is_empty() {
            return;
        }
        if s.cur < s.scroll {
            s.scroll = s.cur;
        } else if s.cur >= s.scroll + LIST_ROWS {
            s.scroll = s.cur + 1 - LIST_ROWS;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_walk_the_pinned_grid_and_drop_into_the_recent_list() {
        // 8 закреплённых по шесть в ряд (6 + 2), недавних пять в два столбца (2 + 2 + 1)
        let secs = [(8, 6), (5, 2)];
        assert_eq!(step(&secs, 0, Dir::Right), 1);
        assert_eq!(step(&secs, 0, Dir::Left), 0, "the first cell stays");
        assert_eq!(step(&secs, 1, Dir::Down), 7, "second row, same column");
        assert_eq!(step(&secs, 7, Dir::Up), 1);
        assert_eq!(step(&secs, 7, Dir::Down), 8 + 1, "last pinned row: the recent list, same column (mapped to its two)");
        assert_eq!(step(&secs, 2, Dir::Down), 9, "column 2 has no cell below: the nearest recent column");
        assert_eq!(step(&secs, 8, Dir::Up), 6, "the first recent goes back to the last pinned row, same column");
        assert_eq!(step(&secs, 12, Dir::Right), 12, "the last cell stays");
        assert_eq!(step(&secs, 12, Dir::Down), 12);
        assert_eq!(step(&secs, 10, Dir::Down), 12, "recent: a row down in two columns");
    }

    #[test]
    fn an_empty_section_is_skipped_and_nothing_to_walk_is_safe() {
        assert_eq!(step(&[(0, 6), (3, 2)], 0, Dir::Down), 2);
        assert_eq!(step(&[(3, 6), (0, 2)], 1, Dir::Down), 1);
        assert_eq!(step(&[(0, 6), (0, 2)], 0, Dir::Down), 0);
        // a list is one column
        assert_eq!(step(&[(4, 1)], 0, Dir::Down), 1);
        assert_eq!(step(&[(4, 1)], 3, Dir::Down), 3);
        assert_eq!(step(&[(4, 1)], 0, Dir::Up), 0);
    }

    #[test]
    fn the_view_cells_follow_the_sections() {
        let v = View { pinned: vec![5, 6], recent: vec![9], ..Default::default() };
        assert_eq!(v.total(), 3);
        assert_eq!((v.at(0), v.at(1), v.at(2), v.at(3)), (Some(5), Some(6), Some(9), None));
        let l = View { list: vec![3, 4], searching: true, ..Default::default() };
        assert_eq!((l.at(1), l.total()), (Some(4), 2));
    }

    #[test]
    fn the_start_popup_is_tall_enough_for_its_content_and_one_height_for_lists() {
        let few = View { pinned: vec![0; 3], recent: vec![0; 2], ..Default::default() };
        let many = View { pinned: vec![0; 18], recent: vec![0; 6], ..Default::default() };
        assert!(main_h(&many) > main_h(&few));
        let empty = View::default();
        assert!(main_h(&empty) > CAP_H * 2, "the empty hints get room");
    }
}
