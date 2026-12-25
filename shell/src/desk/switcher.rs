// Alt+Tab, нарисованный шеллом (настройка deskSwitcher, по умолчанию выключена: тогда работает встроенный переключатель niri).
// Пока Alt зажат, на экране стоит плашка с карточками (значок, название), по недавности; Tab / Shift+Tab присылает niri командой
// `neri-shell msg switcher next|prev`, стрелки, Enter и Esc приходят самой плашке (у неё эксклюзивная клавиатура), отпустил Alt —
// окно в фокусе. Два вида: «окна» (карточка на окно) и «программы» (карточка на программу, окна вместе). Поверхность живёт только
// пока Alt зажат: в покое нет ни поверхности, ни таймера. Миниатюр нет: ни один безопасный источник не найден (см. CHANGELOG).

use crate::app::{App, SKind, State};
use crate::gfx::R;
use crate::icons;
use crate::niri::Win;
use crate::orbitkit::{self, centre};
use crate::ui::{Act, Cur, Ui};
use crate::widgetpanel::{round_fill, round_ring};
use calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use std::time::Duration;

/// что показывает переключатель
pub const MODES: &[(&str, &str)] = &[("windows", "окна"), ("apps", "программы")];

const CARD_W: i32 = 148;
const CARD_H: i32 = 118;
const GAP: i32 = 10;
const PAD: i32 = 16;
const HEAD_H: i32 = 34;
const ICON: i32 = 48;
/// рядов на экране не больше: дальше окно рядов едет за выбранной карточкой
const MAX_ROWS: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// окно, которое выйдет вперёд (у программы — самое недавнее)
    pub id: u64,
    pub app_id: String,
    pub title: String,
    /// сколько окон у карточки (у окна — одно)
    pub count: usize,
    pub urgent: bool,
    pub min: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sw {
    pub apps: bool,
    /// только окна этой программы (Alt+`)
    pub scope: Option<String>,
    pub items: Vec<Item>,
    pub sel: usize,
    pub cols: usize,
    pub first_row: usize,
    pub sid: u32,
}

/// карточки: окна по недавности (focus_timestamp, у окна в фокусе он последний), у программ — по самому недавнему окну
pub fn build(wins: &[Win], is_min: &dyn Fn(&Win) -> bool, apps: bool, scope: Option<&str>) -> Vec<Item> {
    let mut v: Vec<&Win> = wins.iter().filter(|w| scope.is_none_or(|a| w.app_id == a)).collect();
    v.sort_by(|a, b| b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal).then(b.id.cmp(&a.id)));
    let mut out: Vec<Item> = vec![];
    for w in v {
        let min = is_min(w);
        if apps && !w.app_id.is_empty() {
            if let Some(it) = out.iter_mut().find(|i| i.app_id == w.app_id) {
                it.count += 1;
                it.urgent |= w.urgent;
                it.min &= min;
                continue;
            }
        }
        out.push(Item { id: w.id, app_id: w.app_id.clone(), title: if w.title.is_empty() { w.app_id.clone() } else { w.title.clone() }, count: 1, urgent: w.urgent, min });
    }
    out
}

impl Sw {
    /// первый выбор: Tab — прошлое окно (следующее после того, что в фокусе), Shift+Tab — самое давнее
    pub fn start(&mut self, dir: i32) {
        self.sel = if self.items.len() < 2 { 0 } else if dir >= 0 { 1 } else { self.items.len() - 1 };
        self.scroll();
    }
    /// на шаг по кругу
    pub fn step(&mut self, dir: i32) {
        let n = self.items.len() as i32;
        if n > 0 {
            self.sel = (self.sel as i32 + dir).rem_euclid(n) as usize;
        }
        self.scroll();
    }
    /// стрелка вверх или вниз: на ряд, с переходом с первого ряда на последний
    pub fn row(&mut self, dir: i32) {
        let n = self.items.len();
        if n == 0 || self.cols == 0 {
            return;
        }
        let rows = n.div_ceil(self.cols) as i32;
        let (r, c) = ((self.sel / self.cols) as i32, self.sel % self.cols);
        let r = (r + dir).rem_euclid(rows) as usize;
        self.sel = (r * self.cols + c).min(n - 1);
        self.scroll();
    }
    pub fn go(&mut self, i: usize) {
        self.sel = i.min(self.items.len().saturating_sub(1));
        self.scroll();
    }
    /// выбранная карточка всегда в видимых рядах
    pub fn scroll(&mut self) {
        let rows = self.items.len().div_ceil(self.cols.max(1));
        let r = self.sel / self.cols.max(1);
        if r < self.first_row {
            self.first_row = r;
        } else if r >= self.first_row + MAX_ROWS {
            self.first_row = r + 1 - MAX_ROWS;
        }
        self.first_row = self.first_row.min(rows.saturating_sub(MAX_ROWS));
    }
    pub fn target(&self) -> Option<&Item> {
        self.items.get(self.sel)
    }
}

/// столбцов и рядов на экране и размер плашки для `n` карточек на экране шириной `screen_w`
pub fn layout(n: usize, screen_w: i32) -> (usize, usize, i32, i32) {
    let fit = ((screen_w * 9 / 10 - 2 * PAD + GAP) / (CARD_W + GAP)).clamp(2, 9) as usize;
    let cols = n.clamp(1, fit);
    let rows = n.div_ceil(cols).clamp(1, MAX_ROWS);
    let w = 2 * PAD + cols as i32 * CARD_W + (cols as i32 - 1) * GAP;
    let h = PAD + HEAD_H + 8 + rows as i32 * CARD_H + (rows as i32 - 1) * GAP + PAD;
    (cols, rows, w.max(380), h)
}

/// карточка `i` (видимый ряд `row`, столбец `col`) в плашке шириной `w`
pub fn card_rect(w: i32, cols: usize, row: usize, col: usize) -> R {
    let used = cols as i32 * CARD_W + (cols as i32 - 1) * GAP;
    let x0 = (w - used) / 2;
    R::new(x0 + col as i32 * (CARD_W + GAP), PAD + HEAD_H + 8 + row as i32 * (CARD_H + GAP), CARD_W, CARD_H)
}

/// подсказка клавиш справа в шапке
const HINT: &str = "Tab · Enter · Esc";

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let Some(sw) = st.switcher.as_ref() else { return };
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let faint = roles.text_sub.alpha(0.6);
    let own = orbitkit::Own { radius: tk.radii.lg, alpha: 0.0, border: -1, shadow: -1, blur: st.set.blur_on(), room: 0 };
    orbitkit::plate(ui, st, R::new(0, 0, w, h), neri_px::tokens::Plate::Popup, &own);
    // шапка: две вкладки вида слева, подсказка клавиш справа
    let mut x = PAD;
    for (apps, label) in [(false, "окна"), (true, "программы")] {
        let tw = ui.w(orbitkit::small(), label) + 24;
        let r = R::new(x, PAD, tw, 26);
        let on = sw.apps == apps;
        if on {
            round_fill(ui, r, 13, roles.accent.alpha(0.18));
            round_ring(ui, r, 13, 1, roles.accent.alpha(0.4));
        } else if ui.hover(r) {
            round_fill(ui, r, 13, tk.surface_hover.alpha(0.9));
        }
        ui.text_center(orbitkit::small(), r, label, if on { roles.text } else { roles.text_sub });
        ui.note(neri_px::a11y::Role::Button, label, "", r, false, on, true, 0.0);
        ui.zone(r, Act::SwMode(apps), Cur::Pointer);
        x += tw + 6;
    }
    if let Some(a) = &sw.scope {
        let name = crate::dock::app_for(&st.apps, a).map(|d| d.name.clone()).unwrap_or_else(|| a.clone());
        ui.text_in(orbitkit::small(), R::new(x + 8, PAD, w / 3, 26), &name, faint);
    }
    ui.text_right(orbitkit::caption(), R::new(PAD, PAD, w - 2 * PAD, 26), HINT, faint);
    // карточки
    let rows = sw.items.len().div_ceil(sw.cols.max(1));
    for (i, it) in sw.items.iter().enumerate() {
        let (row, col) = (i / sw.cols, i % sw.cols);
        if row < sw.first_row || row >= sw.first_row + MAX_ROWS {
            continue;
        }
        let c = card_rect(w, sw.cols, row - sw.first_row, col);
        let sel = i == sw.sel;
        let hot = ui.hover(c);
        if sel {
            round_fill(ui, c, tk.radii.md, roles.accent.alpha(0.16));
            round_ring(ui, c, tk.radii.md, 1, roles.accent.alpha(0.5));
        } else if hot {
            round_fill(ui, c, tk.radii.md, tk.surface_hover.alpha(0.9));
        }
        let icon = icons::icon_for(&st.apps, &it.app_id);
        let ip = centre(R::new(c.x, c.y + 12, c.w, ICON), ICON, ICON);
        ui.app_icon(&icon, ip.x, ip.y, ICON, if it.min { 0.45 } else { 1.0 });
        if it.count > 1 {
            let n = it.count.min(99).to_string();
            let bw = 16 + 7 * (n.len() as i32 - 1);
            let b = R::new(ip.right() - 8, ip.y - 6, bw, 16);
            round_fill(ui, R::new(b.x - 1, b.y - 1, b.w + 2, b.h + 2), 9, roles.surface);
            round_fill(ui, b, 8, roles.accent);
            ui.text_center(neri_px::font::px(11), b, &n, tk.on_accent);
        }
        if it.urgent {
            round_fill(ui, R::new(ip.right() + 6, ip.y - 2, 7, 7), 4, roles.warning);
        }
        let name = if it.title.is_empty() { "без названия" } else { it.title.as_str() };
        // название по центру, в две строки; у свёрнутого под ним тихая пометка
        let tr = (ui.tr)(name).to_string();
        let lines = ui.f.wrap(orbitkit::small(), &tr, c.w - 20, 2);
        let ink = if sel { roles.text } else { roles.text_sub };
        let mut ty = c.y + 12 + ICON + 10;
        for l in &lines {
            ui.text_center(orbitkit::small(), R::new(c.x + 10, ty, c.w - 20, 16), l, ink);
            ty += 16;
        }
        if it.min {
            ui.text_center(orbitkit::micro(), R::new(c.x, ty + 1, c.w, 14), "свёрнуто", faint);
        }
        ui.note(neri_px::a11y::Role::Button, name, "", c, false, sel, true, 0.0);
        ui.zone(c, Act::SwPick(i), Cur::Pointer);
    }
    // ещё есть ряды выше или ниже: тонкие метки у края
    if rows > MAX_ROWS {
        let more = format!("{}/{}", (sw.sel / sw.cols.max(1)) + 1, rows);
        ui.text_right(orbitkit::micro(), R::new(PAD, h - PAD - 12, w - 2 * PAD, 12), &more, faint);
    }
}

/// во вложенной проверочной сессии (NERI_TEST_IPC) Alt никто не держит: отпускание и таймер выбора её не трогают, `t:swalt` делает это сам
pub fn test_hold() -> bool {
    std::env::var_os("NERI_TEST_IPC").is_some()
}

impl App {
    /// `msg switcher next|prev|app-next|app-prev`: открыть или шагнуть дальше; app-… — окна программы в фокусе (Alt+`)
    pub fn switcher_cmd(&mut self, arg: &str) {
        if self.st.locked || !self.st.set.desk_switcher {
            return;
        }
        let dir = if arg.ends_with("prev") { -1 } else { 1 };
        if self.st.switcher.is_some() {
            if let Some(sw) = self.st.switcher.as_mut() {
                sw.step(dir);
            }
            self.dirty(&SKind::Switcher);
            return;
        }
        let scope = arg.starts_with("app-").then(|| self.st.niri.focused_win().map(|w| w.app_id.clone())).flatten();
        let apps = scope.is_none() && self.st.set.desk_switcher_mode == "apps";
        let items = build(&self.st.niri.wins, &|w| self.st.niri.is_min(w), apps, scope.as_deref());
        if items.is_empty() {
            return;
        }
        let out = self.focus_out();
        let (sw_w, _) = self.output_size(&out);
        let (cols, _, w, h) = layout(items.len(), sw_w);
        let sid = self.mk(SKind::Switcher, &out, Layer::Overlay, "neri-switcher", Anchor::empty(), (w, h), (0, 0, 0, 0), -1, KeyboardInteractivity::Exclusive);
        let mut sw = Sw { apps, scope, items, sel: 0, cols, first_row: 0, sid };
        sw.start(dir);
        self.st.switcher = Some(sw);
        // Alt могли отпустить, пока шелл ещё запускался: если клавиатура так и не пришла к плашке — выбор уже сделан
        let _ = self.handle.insert_source(Timer::from_duration(Duration::from_millis(700)), move |_, _, app: &mut App| {
            if app.st.switcher.as_ref().is_some_and(|s| s.sid == sid) && app.kb_surf != Some(sid) && !test_hold() {
                app.switcher_commit(None);
            }
            TimeoutAction::Drop
        });
    }

    /// выбрать карточку `pick` (или ту, что выбрана) и закрыть плашку
    pub fn switcher_commit(&mut self, pick: Option<usize>) {
        let Some(sw) = self.st.switcher.take() else { return };
        self.destroy(sw.sid);
        let it = sw.items.get(pick.unwrap_or(sw.sel));
        if let Some(it) = it {
            self.st.niri.toggle_minimize_or_focus(it.id);
        }
    }

    pub fn switcher_cancel(&mut self) {
        if let Some(sw) = self.st.switcher.take() {
            self.destroy(sw.sid);
        }
    }

    /// переключить вид «окна» / «программы», выбор остаётся на той же программе или окне
    pub fn switcher_mode(&mut self, apps: bool) {
        let Some(sw) = self.st.switcher.as_mut() else { return };
        if sw.apps == apps || sw.scope.is_some() {
            return;
        }
        let keep = sw.target().map(|t| (t.id, t.app_id.clone()));
        sw.items = build(&self.st.niri.wins, &|w| self.st.niri.is_min(w), apps, None);
        sw.apps = apps;
        sw.sel = keep.and_then(|(id, app)| sw.items.iter().position(|i| i.id == id || (apps && !app.is_empty() && i.app_id == app))).unwrap_or(0);
        sw.first_row = 0;
        sw.scroll();
        self.dirty(&SKind::Switcher);
    }

    /// средняя кнопка по карточке закрывает окно (у программы — самое недавнее)
    pub fn switcher_close_card(&mut self, i: usize) {
        let Some(sw) = self.st.switcher.as_mut() else { return };
        let Some(it) = sw.items.get(i).cloned() else { return };
        self.st.niri.close_window(it.id);
        if it.count > 1 {
            if let Some(x) = sw.items.get_mut(i) {
                x.count -= 1;
            }
        } else {
            sw.items.remove(i);
        }
        if sw.items.is_empty() {
            self.switcher_cancel();
            return;
        }
        sw.sel = sw.sel.min(sw.items.len() - 1);
        sw.scroll();
        self.dirty(&SKind::Switcher);
    }

    pub fn switcher_key(&mut self, e: &KeyEvent) {
        let shift = self.mods.shift || e.keysym == Keysym::ISO_Left_Tab;
        self.switcher_sym(e.keysym, shift);
    }

    /// одна клавиша плашки (и для проверок: `t:swnav`)
    pub fn switcher_sym(&mut self, sym: Keysym, shift: bool) {
        let Some(sw) = self.st.switcher.as_mut() else { return };
        match sym {
            Keysym::Escape => self.switcher_cancel(),
            Keysym::Return | Keysym::KP_Enter => self.switcher_commit(None),
            Keysym::Tab | Keysym::ISO_Left_Tab => sw.step(if shift { -1 } else { 1 }),
            Keysym::Right => sw.step(1),
            Keysym::Left => sw.step(-1),
            Keysym::Down => sw.row(1),
            Keysym::Up => sw.row(-1),
            Keysym::Home => sw.go(0),
            Keysym::End => sw.go(usize::MAX),
            Keysym::g | Keysym::G => {
                let apps = !sw.apps;
                self.switcher_mode(apps);
            }
            Keysym::Delete | Keysym::w | Keysym::W => {
                let i = sw.sel;
                self.switcher_close_card(i);
            }
            _ => {}
        }
        self.dirty(&SKind::Switcher);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: u64, app: &str, ts: f64) -> Win {
        Win { id, app_id: app.into(), title: format!("t{id}"), ts, ..Default::default() }
    }

    fn sw(items: Vec<Item>, cols: usize) -> Sw {
        Sw { apps: false, scope: None, items, sel: 0, cols, first_row: 0, sid: 0 }
    }

    fn many(n: usize) -> Vec<Item> {
        (0..n).map(|i| Item { id: i as u64, app_id: "a".into(), title: String::new(), count: 1, urgent: false, min: false }).collect()
    }

    #[test]
    fn windows_come_most_recent_first_and_apps_fold_together() {
        let v = vec![w(1, "kitty", 1.0), w(2, "firefox", 5.0), w(3, "kitty", 9.0), w(4, "", 3.0), w(5, "", 2.0)];
        let none = |_: &Win| false;
        let a = build(&v, &none, false, None);
        assert_eq!(a.iter().map(|i| i.id).collect::<Vec<_>>(), [3, 2, 4, 5, 1]);
        let b = build(&v, &none, true, None);
        assert_eq!(b.iter().map(|i| (i.id, i.count)).collect::<Vec<_>>(), [(3, 2), (2, 1), (4, 1), (5, 1)], "kitty twice in one card, windows without an app id stay apart");
        let only = build(&v, &none, false, Some("kitty"));
        assert_eq!(only.iter().map(|i| i.id).collect::<Vec<_>>(), [3, 1], "Alt+` keeps one app");
        let min = |x: &Win| x.id == 1;
        assert!(build(&v, &min, false, None).iter().find(|i| i.id == 1).unwrap().min);
        assert!(!build(&v, &min, true, None).iter().find(|i| i.app_id == "kitty").unwrap().min, "an app card is minimized only when all its windows are");
    }

    #[test]
    fn tab_picks_the_previous_window_and_shift_tab_the_oldest() {
        let mut s = sw(many(5), 5);
        s.start(1);
        assert_eq!(s.sel, 1);
        s.step(1);
        s.step(1);
        s.step(1);
        s.step(1);
        assert_eq!(s.sel, 0, "round the whole list back to the window in focus");
        s.start(-1);
        assert_eq!(s.sel, 4);
        let mut one = sw(many(1), 1);
        one.start(1);
        assert_eq!(one.sel, 0, "a single window: nothing to switch to");
        assert_eq!(one.target().map(|t| t.id), Some(0));
    }

    #[test]
    fn arrows_walk_rows_and_the_selection_stays_on_screen() {
        let mut s = sw(many(23), 6);
        s.sel = 2;
        s.row(1);
        assert_eq!(s.sel, 8);
        s.row(-1);
        s.row(-1);
        assert_eq!(s.sel, 20, "up from the first row wraps to the last row, same column");
        s.sel = 5;
        s.row(-1);
        assert_eq!(s.sel, 22, "the last row is short: the last card");
        for i in 0..23 {
            s.go(i);
            let row = s.sel / 6;
            assert!(row >= s.first_row && row < s.first_row + MAX_ROWS, "card {i} is visible");
        }
        s.go(usize::MAX);
        assert_eq!(s.sel, 22);
    }

    #[test]
    fn the_plate_holds_its_cards_on_every_screen() {
        for screen in [800, 1280, 1920, 3840] {
            for n in [1, 2, 5, 9, 14, 40] {
                let (cols, rows, pw, ph) = layout(n, screen);
                assert!(cols >= 1 && rows >= 1 && rows <= MAX_ROWS);
                assert!(pw <= screen, "the plate fits the screen ({n} cards, {screen} px)");
                for r in 0..rows {
                    for c in 0..cols {
                        let k = card_rect(pw, cols, r, c);
                        assert!(k.x >= PAD && k.right() <= pw - PAD + 1 && k.y >= PAD + HEAD_H && k.bottom() <= ph - PAD, "card ({r},{c}) inside the plate");
                    }
                }
            }
        }
    }
}
