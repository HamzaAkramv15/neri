// Шпаргалка по клавишам: окно со всеми биндами (свои и встроенные, с текущими сочетаниями из настроек),
// строка поиска вверху — печатай «обои», «super+t», «скриншот», остаётся подходящее. Открывается
// командой `neri msg cheat` (и клавишей Super+F1 по умолчанию), закрывается Esc. Вкладка «клавиши» в
// настройках остаётся для переназначения; здесь — только посмотреть быстро.

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::keys::{self, BINDS, CATS};
use crate::ui::{Act, Cur, Field, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub const SIZE: (i32, i32) = (1040, 580);

/// the size of the window for the look in use
pub fn size(set: &crate::config::Settings) -> (i32, i32) {
    crate::orbitkit::win_size(set, SIZE)
}
const ROW: i32 = 28;

#[derive(Default)]
pub struct Cheat {
    pub field: Field,
    /// сколько строк уехало вверх
    pub scroll: i32,
}

pub enum Row {
    Head(String),
    Bind { title: String, key: String },
}

/// все строки: категории по порядку, внутри — бинды с сочетанием; свои команды — в конце
pub fn rows(st: &State, query: &str) -> Vec<Row> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
    let hit = |hay: &str| words.is_empty() || neri_px::matchx::all_words_in(&hay.to_lowercase(), &words); // no query: everything
    let mut out = vec![];
    for (id, ru, en) in CATS {
        let cat_name = crate::i18n::select(ru, en).to_string();
        let mut items: Vec<Row> = vec![];
        if *id == "custom" {
            for c in &st.set.custom_binds {
                if !c.key.is_empty() && hit(&format!("{} {} {} {cat_name}", c.cmd, c.key, keys::shown(&c.key))) {
                    items.push(Row::Bind { title: c.cmd.clone(), key: keys::shown(&c.key) });
                }
            }
        } else {
            for b in BINDS.iter().filter(|b| b.cat == *id) {
                let key = keys::key_of(&st.set, b);
                let title = keys::title_of(b).to_string();
                if !key.is_empty() && hit(&format!("{title} {} {} {key} {} {cat_name}", b.ru, b.en, keys::shown(&key))) {
                    items.push(Row::Bind { title, key: keys::shown(&key) });
                }
            }
        }
        if !items.is_empty() {
            out.push(Row::Head(cat_name));
            out.extend(items);
        }
    }
    out
}

/// the Orbit window: a glass plate, the header, the search field and two columns of rows; a key is a keycap, a category a small caption
fn draw_orbit(ui: &mut Ui, st: &State, w: i32, h: i32) {
    use crate::orbitkit as ok;
    let tk = ok::tok(ui, st);
    let fr = ok::window(ui, st, w, h);
    let pad = 16;
    let y = ok::window_head(ui, st, fr, "keys", "шпаргалка", "", true);
    let sr = R::new(fr.x + pad, y, fr.w - 2 * pad, 36);
    crate::popkit::search(ui, st, sr, &st.cheat.field, "поиск: обои, super+t, скриншот", "", Act::Block);
    let list = R::new(fr.x + pad, sr.bottom() + 12, fr.w - 2 * pad, fr.bottom() - pad - 22 - (sr.bottom() + 12) - 8);
    let all = rows(st, &st.cheat.field.text);
    if all.is_empty() {
        // plain placeholder: the shared empty-state kit replaces it
        ui.text_center(ok::body(), R::new(list.x, list.y + 40, list.w, 24), "ничего не нашлось", tk.roles.text);
        ui.text_center(ok::small(), R::new(list.x, list.y + 68, list.w, 20), "попробуй другое слово или Esc, чтобы стереть запрос", tk.roles.text_sub);
    }
    let per = (all.len() as i32 + 1) / 2;
    let colw = (list.w - 24) / 2;
    ui.cv.push_clip(list);
    for (n, row) in all.iter().enumerate() {
        let n = n as i32;
        let (col, i) = if n < per { (0, n) } else { (1, n - per) };
        let y = list.y + (i - st.cheat.scroll) * ROW;
        if i < st.cheat.scroll || y + ROW > list.bottom() + 2 {
            continue;
        }
        let x = list.x + col * (colw + 24);
        let rr = R::new(x, y, colw, ROW - 2);
        match row {
            Row::Head(name) => {
                crate::popkit::caption(ui, st, x + 8, y + 2, colw, name);
            }
            Row::Bind { title, key } => {
                let hot = ui.hover(rr);
                if hot {
                    crate::popkit::fill(ui, rr, tk.radii.sm, tk.glass.card_hover);
                }
                let key = &keys::show(key);
                let kw = (crate::popkit::keycap_w(ui, key)).min(colw / 2);
                ui.text_in(ok::small(), R::new(x + 8, y, colw - kw - 24, ROW - 2), title, tk.roles.text);
                crate::popkit::keycap(ui, st, R::new(rr.right() - 6 - kw, y + crate::orbitkit::centre(rr, 0, crate::popkit::KEY_H).y - y, kw, crate::popkit::KEY_H), key);
            }
        }
    }
    ui.cv.pop_clip();
    ui.zone(list, Act::CheatScroll, Cur::Default);
    ui.text_in(ok::micro(), R::new(fr.x + pad, fr.bottom() - pad - 14, fr.w - 2 * pad, 16), "Esc — закрыть · стрелки — прокрутка · переназначить: настройки → клавиши", tk.roles.text_sub);
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if crate::orbitkit::on(st) {
        return draw_orbit(ui, st, w, h);
    }
    let t = ui.t;
    let fr = R::new(0, 0, w - 6, h - 6);
    ui.frame(fr, false);
    ui.header(R::new(1, 1, fr.w - 2, 30), "keys", "шпаргалка", "");
    ui.ghost(R::new(fr.right() - 28, 5, 24, 22), "close", Act::CloseModal);
    ui.field(R::new(14, 40, fr.w - 28, 28), &st.cheat.field, "поиск: обои, super+t, скриншот", true, false, Act::Block);
    let list = R::new(14, 78, fr.w - 28, fr.h - 78 - 38);
    let all = rows(st, &st.cheat.field.text);
    if all.is_empty() {
        neri_px::states::empty_state(ui, R::new(list.x, list.y, list.w, list.h.min(170)), "search", "ничего не нашлось", "попробуй другое слово или Esc, чтобы стереть запрос", None);
    }
    // две колонки: сначала первая половина, потом вторая
    let per = (all.len() as i32 + 1) / 2;
    let vis = list.h / ROW;
    let colw = (list.w - 20) / 2;
    ui.cv.push_clip(list);
    for (n, row) in all.iter().enumerate() {
        let n = n as i32;
        let (col, i) = if n < per { (0, n) } else { (1, n - per) };
        let y = list.y + (i - st.cheat.scroll) * ROW;
        if i < st.cheat.scroll || y + ROW > list.bottom() + 2 {
            continue;
        }
        let x = list.x + col * (colw + 20);
        match row {
            Row::Head(name) => {
                ui.cv.fill(R::new(x, y + 11, 4, 4), t.red.alpha(0.7));
                ui.text_in(PX, R::new(x + 10, y, colw - 10, ROW - 2), name, t.text_faint);
            }
            Row::Bind { title, key } => {
                let key = &keys::show(key);
                let kw = (ui.w(PX, key) + 16).min(colw / 2);
                ui.text_in(PX, R::new(x + 6, y, colw - kw - 18, ROW - 2), title, t.text);
                let chip = R::new(x + colw - kw, y + 2, kw, ROW - 6);
                ui.cv.pxbox(chip, &BoxStyle::new(t.surface, t.border));
                ui.text_center(PX, chip, key, t.text_dim);
            }
        }
    }
    ui.cv.pop_clip();
    ui.zone(list, Act::CheatScroll, Cur::Default);
    let _ = vis;
    ui.text_in(PX, R::new(14, fr.h - 30, fr.w - 28, 22), "Esc — закрыть · стрелки — прокрутка · переназначить: настройки → клавиши", t.text_faint);
}

impl App {
    pub fn cheat_open(&mut self) {
        self.st.cheat = Cheat::default();
    }

    pub fn cheat_scroll(&mut self, d: i32) {
        let n = rows(&self.st, &self.st.cheat.field.text).len() as i32;
        let per = (n + 1) / 2;
        let vis = (SIZE.1 - 6 - 78 - 38) / ROW;
        self.st.cheat.scroll = (self.st.cheat.scroll + d).clamp(0, (per - vis).max(0));
        self.dirty(&SKind::Modal);
    }

    pub fn cheat_key(&mut self, e: &KeyEvent) {
        match e.keysym {
            // the empty-result hint promises "Esc erases the query": the first Esc does, the next one closes
            Keysym::Escape if !self.st.cheat.field.text.is_empty() => {
                self.st.cheat.field.clear();
                self.st.cheat.scroll = 0;
                self.dirty(&SKind::Modal);
            }
            Keysym::Escape => self.close_modal(),
            Keysym::Down => self.cheat_scroll(1),
            Keysym::Up => self.cheat_scroll(-1),
            Keysym::Page_Down => self.cheat_scroll(8),
            Keysym::Page_Up => self.cheat_scroll(-8),
            _ => {
                let mods = self.mods;
                if App::edit_field(&mut self.st.cheat.field, e, &mods) {
                    self.st.cheat.scroll = 0;
                }
                self.dirty(&SKind::Modal);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> State {
        State::new(crate::config::Settings::default(), Default::default())
    }

    #[test]
    fn every_category_with_binds_is_listed_and_search_narrows() {
        let s = st();
        let all = rows(&s, "");
        let heads = all.iter().filter(|r| matches!(r, Row::Head(_))).count();
        assert!(heads >= 5, "{heads} categories");
        let n_all = all.len();
        let some = rows(&s, "lock");
        assert!(!some.is_empty() && some.len() < n_all);
        assert!(rows(&s, "zzzzqq").is_empty());
    }

    #[test]
    fn a_bind_is_found_by_its_key_and_by_its_name() {
        let s = st();
        // the key is Super on screen, but the niri name still finds it
        for q in ["super+t", "mod+t"] {
            let by_key = rows(&s, q);
            assert!(by_key.iter().any(|r| matches!(r, Row::Bind { key, .. } if key.eq_ignore_ascii_case("super+t"))), "{q}");
        }
        assert!(rows(&s, "launcher").iter().any(|r| matches!(r, Row::Bind { .. })));
    }

    #[test]
    fn binds_without_a_key_are_not_shown() {
        let s = st();
        assert!(rows(&s, "").iter().all(|r| match r {
            Row::Bind { key, .. } => !key.is_empty(),
            Row::Head(_) => true,
        }));
    }
}
