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
}
