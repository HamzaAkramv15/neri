// Настройки → программы → поиск: как выглядит и что ищет окно лаунчера (поиск v2). Все строки — строки схемы (schema.rs),
// поэтому у каждой есть подпись, подсказка, запись в поиске настроек и строка в docs/CONFIG. Папки для поиска файлов
// задаёт searchFolders (в shell.json или `neri-shell config set`); здесь — включить обычные три.
// i18n: ключи — русские подписи строк схемы

use crate::app::State;
use crate::gfx::R;
use crate::ui::Ui;

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let half = (b.w - 20) / 2;
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, "поиск");
    crate::schema::toggle(ui, st, R::new(b.x, y, half, 40), "search_labels", None);
    crate::schema::toggle(ui, st, R::new(b.x + half + 20, y, half, 40), "search_learn", None);
    y += 46;
    crate::schema::toggle(ui, st, R::new(b.x, y, half, 40), "search_files", None);
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "search_per_group");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "search_total");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "search_icon");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "search_width");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "search_rows");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "search_row_h");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "search_top");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "search_left");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "launcher_radius");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "launcher_border");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "launcher_shadow");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "launcher_alpha");
    y += 50;
    crate::schema::toggle(ui, st, R::new(b.x, y, half, 40), "launcher_blur", None);
    y += 50;
    // если общее главнее хотя бы в одной группе, строки выше этих значений не действуют — об этом строка
    {
        use crate::overrides::{surface_values_apply, Group};
        let s = &st.set;
        if ![Group::Radius, Group::Opacity, Group::Blur, Group::Shadow].into_iter().all(|g| surface_values_apply(s, g)) {
            let t = ui.t;
            ui.text_in(neri_px::font::PX, R::new(b.x, y, b.w, 24), "общее главнее: свои значения не действуют", t.text_faint);
            y += 28;
        }
    }
    // кто главнее: общее или своё окна; режим на всё и свой у каждой группы
    y = crate::settings::title(ui, b.x, y, b.w, "кто главнее");
    let mode = |m: &str| match m {
        "global" => "общее главнее: свои значения не действуют",
        "surface" => "своё окна главнее общего",
        _ => "как общий режим",
    };
    let s = &st.set;
    for (label, val, key) in [
        ("общий режим", s.override_mode.as_str(), "override_mode"),
        ("скругление", s.override_radius.as_str(), "override_radius"),
        ("непрозрачность", s.override_opacity.as_str(), "override_opacity"),
        ("размытие", s.override_blur.as_str(), "override_blur"),
        ("тень", s.override_shadow.as_str(), "override_shadow"),
    ] {
        crate::settings::opt_btn(ui, R::new(b.x, y, b.w, 26), label, mode(val), crate::ui::Act::SCycle(key));
        y += 32;
    }
}
