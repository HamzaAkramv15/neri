// Размеры окна поиска. По умолчанию — как у KRunner (KDE Plasma): окно не имеет своей высоты, оно растёт вниз
// вместе с числом результатов, прижато к верху и стоит на трети высоты экрана (в исходниках KRunner:
// `AnchorTop`, верхний отступ = высота экрана / 3). Числа сняты с эталонной картинки (1920×1080, масштаб 1):
//   ширина окна 732; верх окна → поле 10; поле 34; поле → первая строка 4; строка 36; низ после строк 11.
//   Пустое окно (ничего не набрано) — только поле: 10 + 34 + 10 = 54.
// Высота = 48 + 36·строк + 11 (строк не больше `rows_max`, дальше прокрутка).
//   0 строк → 54, 1 → 95, 5 → 239, 10 → 419 (при 10 видимых).
// Всё это настраивается: ширина, строк до прокрутки, высота строки, положение сверху.

use crate::config::Settings;

pub const WIDTH: i32 = 732;
pub const ROW: i32 = 36;
pub const ROWS_MAX: i32 = 10;
pub const TOP_PCT: i32 = 33;
pub const PAD: i32 = 10;
pub const FIELD_H: i32 = 34;
pub const GAP: i32 = 4;
pub const PAD_BOTTOM: i32 = 11;
/// поле стоит в окне по краям на этот отступ; поля рамки для тени — 8
pub const FRAME: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geo {
    pub width: i32,
    pub row: i32,
    pub rows_max: i32,
    pub top_pct: i32,
}

impl Default for Geo {
    fn default() -> Self {
        Geo { width: WIDTH, row: ROW, rows_max: ROWS_MAX, top_pct: TOP_PCT }
    }
}

impl Geo {
    pub fn of(s: &Settings) -> Geo {
        Geo { width: s.search_width, row: s.search_row_h, rows_max: s.search_rows, top_pct: s.search_top }
    }

    /// высота окна при `rows` строках результатов (0 — только поле)
    pub fn box_h(&self, rows: usize) -> i32 {
        if rows == 0 {
            return PAD + FIELD_H + PAD;
        }
        PAD + FIELD_H + GAP + (rows as i32).min(self.rows_max) * self.row + PAD_BOTTOM
    }

    /// поверхность: самое высокое окно плюс поля рамки (окно внутри рисуется ниже, по высоте результатов)
    pub fn surface(&self) -> (i32, i32) {
        (self.width + FRAME, self.box_h(self.rows_max as usize) + FRAME)
    }

    /// верхний отступ поверхности от края экрана высотой `screen_h`: треть (или сколько выбрано), но окно не уходит вниз за экран
    pub fn top_margin(&self, screen_h: i32, surface_h: i32) -> i32 {
        (screen_h * self.top_pct / 100).min((screen_h - surface_h).max(0)).max(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_grows_with_the_results_like_krunner() {
        let g = Geo::default();
        assert_eq!(g.box_h(0), 54, "nothing typed: only the search bar");
        assert_eq!(g.box_h(1), 95);
        assert_eq!(g.box_h(5), 239);
        assert_eq!(g.box_h(10), 419);
    }

    #[test]
    fn eight_rows_match_the_measured_picture() {
        // эталон: окно 355..702 при восьми строках
        assert_eq!(Geo::default().box_h(8), 347);
    }

    #[test]
    fn more_results_than_rows_scroll_instead_of_growing() {
        let g = Geo::default();
        assert_eq!(g.box_h(11), g.box_h(10));
        assert_eq!(g.box_h(500), g.box_h(10));
        assert_eq!(Geo { rows_max: 6, ..g }.box_h(10), g.box_h(6));
    }

    #[test]
    fn the_height_never_shrinks_when_a_row_is_added() {
        let g = Geo::default();
        for n in 0..20 {
            assert!(g.box_h(n + 1) >= g.box_h(n));
        }
    }

    #[test]
    fn the_surface_holds_the_tallest_box_and_the_frame() {
        let g = Geo::default();
        assert_eq!(g.surface(), (740, 427));
    }

    #[test]
    fn the_window_stands_on_the_third_and_never_leaves_the_screen() {
        let g = Geo::default();
        assert_eq!(g.top_margin(1080, 427), 356);
        assert_eq!(g.top_margin(600, 427), 173);
        assert_eq!(g.top_margin(300, 427), 0);
        assert_eq!(Geo { top_pct: 10, ..g }.top_margin(1080, 427), 108);
    }

    #[test]
    fn a_denser_or_wider_setting_changes_the_numbers() {
        let g = Geo { row: 28, width: 600, ..Geo::default() };
        assert_eq!(g.box_h(5), 10 + 34 + 4 + 140 + 11);
        assert_eq!(g.surface().0, 608);
    }
}
