// The Clipboard page of Settings: every row is a schema row (schema.rs), so the toggle, the slider, the search entry and the
// document check come with the field. i18n: the section titles are Russian keys (PAIRS); the labels live in schema.rs.

use crate::app::State;
use crate::gfx::R;
use crate::ui::Ui;

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let (l, r) = (b.x, b.x + half + 20);
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, "окно: положение и вид");
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_at_pointer", None);
    crate::schema::slider(ui, st, R::new(r, y, half, 40), "clip_alpha");
    y += 46;
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_blur", None);
    crate::schema::toggle(ui, st, R::new(r, y, half, 40), "clip_dim", None);
    y += 46;
    crate::schema::slider(ui, st, R::new(l, y, half, 40), "clip_radius");
    crate::schema::slider(ui, st, R::new(r, y, half, 40), "clip_border");
    y += 46;
    crate::schema::slider(ui, st, R::new(l, y, half, 40), "clip_shadow");
    y += 52;
    y = crate::settings::title(ui, b.x, y, b.w, "вид окна истории буфера");
    crate::schema::slider(ui, st, R::new(l, y, half, 40), "clip_width");
    crate::schema::slider(ui, st, R::new(r, y, half, 40), "clip_rows");
    y += 46;
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_compact", None);
    crate::schema::toggle(ui, st, R::new(r, y, half, 40), "clip_kind_tiles", None);
    y += 46;
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_show_source", None);
    crate::schema::toggle(ui, st, R::new(r, y, half, 40), "clip_show_age", None);
    y += 46;
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_show_badges", None);
    crate::schema::toggle(ui, st, R::new(r, y, half, 40), "clip_show_footer", None);
    y += 52;
    y = crate::settings::title(ui, b.x, y, b.w, "полоса фильтров");
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_tab_pinned", None);
    crate::schema::toggle(ui, st, R::new(r, y, half, 40), "clip_tab_text", None);
    y += 46;
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_tab_links", None);
    crate::schema::toggle(ui, st, R::new(r, y, half, 40), "clip_tab_code", None);
    y += 46;
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_tab_images", None);
    y += 52;
    y = crate::settings::title(ui, b.x, y, b.w, "клавиши");
    crate::schema::toggle(ui, st, R::new(l, y, half, 40), "clip_preview", None);
    crate::schema::toggle(ui, st, R::new(r, y, half, 40), "clip_digits_plain", None);
    y += 52;
    y = crate::settings::title(ui, b.x, y, b.w, "приватность и память");
    crate::schema::toggle(ui, st, R::new(l, y, b.w, 40), "clip_skip_passwords", None);
    y += 46;
    crate::schema::slider(ui, st, R::new(l, y, half, 40), "clip_max_items");
    crate::schema::slider(ui, st, R::new(r, y, half, 40), "clip_auto_clear_days");
    y += 46;
    let ex = if st.set.clip_exclude.trim().is_empty() { crate::tf!("не заданы", "none set", "nenhum definido") } else { st.set.clip_exclude.clone() };
    let line = crate::tf!("программы, копии которых не хранятся: {}", "apps whose copies are never kept: {}", "apps cujas cópias nunca são guardadas: {}", ex);
    y += ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 40), &line, t.text, 2) + 4;
    let how = crate::tf!("изменить: neri clip exclude add|remove|list ИМЯ-ПРОГРАММЫ; пауза записи: neri clip pause", "change: neri clip exclude add|remove|list APP-ID; pause recording: neri clip pause", "alterar: neri clip exclude add|remove|list ID-DO-APP; pausar a gravação: neri clip pause");
    ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 40), &how, t.text_faint, 2);
}
