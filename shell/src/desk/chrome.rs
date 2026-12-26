// Заголовок окна в режиме «стол», вид Orbit: плоская стеклянная полоса с верхними скруглёнными углами, значок и название слева,
// три кнопки (свернуть, развернуть, закрыть) справа или слева. Кнопки — тихие круги, при наведении подсвечиваются, закрытие — красным.
// Все числа — токены, все координаты целые, центровка общая (orbitkit::centre).

use crate::app::{State, TITLE_H};
use crate::config::Settings;
use crate::gfx::R;
use crate::icons;
use crate::orbitkit::{self, centre};
use crate::ui::{Act, Cur, Ui};
use crate::widgetpanel::round_fill;

/// ширина одной кнопки (зона нажатия) и круг подсветки в ней
pub const BTN_W: i32 = 32;
const DISC: i32 = 22;
/// знак кнопки
const GLYPH: i32 = 14;
const PAD: i32 = 10;
const ICON: i32 = 16;

/// высота полосы заголовка: 30 px, с настройкой «низкие заголовки» 24
pub fn title_h(set: &Settings) -> i32 {
    if set.desk_title_compact { TITLE_COMPACT } else { TITLE_H }
}
pub const TITLE_COMPACT: i32 = 24;

/// где какая кнопка: порядок слева направо при кнопках справа (Windows) и слева (macOS, Ubuntu: закрыть первой)
pub fn button_order(left: bool) -> [&'static str; 3] {
    if left { ["close", "min", "max"] } else { ["min", "max", "close"] }
}

/// x кнопок и прямоугольник названия внутри полосы шириной `w`: (кнопки по порядку, место названия, x значка)
pub fn layout(w: i32, left: bool, th: i32) -> ([i32; 3], R, i32) {
    let strip = 3 * BTN_W;
    if left {
        let bx = [PAD / 2, PAD / 2 + BTN_W, PAD / 2 + 2 * BTN_W];
        let x = PAD / 2 + strip + 4;
        ([bx[0], bx[1], bx[2]], R::new(x + ICON + 8, 0, (w - x - ICON - 8 - PAD).max(0), th), x)
    } else {
        let x0 = w - PAD / 2 - strip;
        ([x0, x0 + BTN_W, x0 + 2 * BTN_W], R::new(PAD + ICON + 8, 0, (x0 - PAD - ICON - 8 - 4).max(0), th), PAD)
    }
}

pub fn draw(ui: &mut Ui, st: &State, id: u64, w: i32, h: i32) {
    let Some(win) = st.niri.win(id) else { return };
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let focused = win.focused;
    let left = st.set.title_left;
    // полоса выше окна на радиус: нижние углы ушли за край поверхности, верхние скруглены
    let rad = tk.radii.lg.min(h);
    let tall = R::new(0, 0, w, h + rad);
    let fill = if focused { roles.surface.alpha(0.97) } else { roles.background.lerp(roles.surface, 0.45).alpha(0.93) };
    let border = if focused { roles.accent.alpha(0.6) } else { roles.border };
    ui.cv.plate(tall, rad, &neri_px::shape::Coat::fill(fill).with_border(border, 1).with_highlight(tk.border.highlight));
    ui.zone(R::new(0, 0, w, h), Act::TDrag(id), Cur::Default);

    let (bx, title, ix) = layout(w, left, h);
    let icon = icons::icon_for(&st.apps, &win.app_id);
    ui.app_icon(&icon, ix, centre(R::new(0, 0, w, h), 0, ICON).y, ICON, if focused { 1.0 } else { 0.6 });
    let name = if win.title.is_empty() { win.app_id.clone() } else { win.title.clone() };
    ui.text_in(orbitkit::small(), title, &name, if focused { roles.text } else { roles.text_sub });

    for (i, kind) in button_order(left).iter().enumerate() {
        let cell = R::new(bx[i], 0, BTN_W, h);
        let hot = ui.hover(cell);
        let act = match *kind {
            "min" => Act::TMin(id),
            "max" => Act::TMax(id),
            _ => Act::TClose(id),
        };
        let danger = *kind == "close";
        let mut ink = if focused { roles.text_sub } else { roles.text_sub.alpha(0.7) };
        if hot {
            let disc = DISC.min(h - 4);
            let d = centre(cell, disc, disc);
            if danger {
                round_fill(ui, d, disc / 2, roles.error.alpha(0.92));
                ink = tk.on_accent;
            } else {
                round_fill(ui, d, disc / 2, tk.surface_hover.alpha(0.9));
                ink = roles.text;
            }
        }
        ui.note(neri_px::a11y::Role::Button, kind_name(kind), "", cell, false, false, true, 0.0);
        // знак «свернуть» нарисован ниже середины значка: в низкой полосе его поднимаем на 1 px, чтобы чёрточка стояла на уровне середины квадрата и крестика (в высокой — 3 px поднимали лишнее: чёрточка висела на 2,5 px выше)
        let lift = if *kind == "min" && h < TITLE_H { 1 } else { 0 };
        orbitkit::glyph(ui, kind, R::new(cell.x, cell.y - lift, cell.w, cell.h), GLYPH, ink);
        ui.zone(cell, act, Cur::Pointer);
    }
    if let Some(s) = st.titles.get(&id) {
        for c in &s.covered {
            ui.cv.set(*c, crate::theme::CLEAR);
        }
    }
}

fn kind_name(k: &str) -> &'static str {
    match k {
        "min" => "свернуть",
        "max" => "развернуть",
        _ => "закрыть",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_title_never_overlap_on_either_side() {
        for left in [false, true] {
            for w in [200, 320, 800, 1920] {
                for th in [TITLE_H, TITLE_COMPACT] {
                let (bx, t, ix) = layout(w, left, th);
                assert_eq!(t.h, th, "the title text rect is as tall as the strip");
                for b in bx {
                    assert!(b >= 0 && b + BTN_W <= w, "button inside the strip (w {w}, left {left})");
                }
                assert_eq!(bx[1] - bx[0], BTN_W);
                assert_eq!(bx[2] - bx[1], BTN_W);
                let (b0, b2) = (bx[0], bx[2] + BTN_W);
                assert!(t.right() <= b0 || t.x >= b2, "the title text clears the buttons (w {w}, left {left})");
                assert!(ix + ICON <= t.x, "the icon clears the title");
            }
            }
        }
    }

    #[test]
    fn the_compact_strip_is_lower_and_still_holds_the_buttons() {
        let mut set = Settings::default();
        assert_eq!(title_h(&set), TITLE_H);
        set.desk_title_compact = true;
        assert_eq!(title_h(&set), TITLE_COMPACT);
        assert!(TITLE_COMPACT < TITLE_H && TITLE_COMPACT >= DISC.min(TITLE_COMPACT - 4) + 4);
    }

    #[test]
    fn close_leads_on_the_left_and_ends_on_the_right() {
        assert_eq!(button_order(false)[2], "close");
        assert_eq!(button_order(true)[0], "close");
    }
}
