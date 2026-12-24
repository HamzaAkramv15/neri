// Дизайн «японский» для виджета-календаря: месяц крупным вертикальным столбцом иероглифов слева (十二月), под ним год по эре Рэйва,
// справа сетка с заголовком 日月火水木金土 (воскресенье красным, суббота акцентом, как в японских календарях), сегодня — квадрат-печать.
// Числа остаются арабскими (так они и пишутся в японских календарях); строки подстраиваются под фактическое число недель месяца.

use crate::clock::local_now;
use crate::clockdesign::{kanji_num, reiwa};
use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, R};
use crate::ui::Ui;
use crate::widgets::{days_from_civil, days_in_month, is_weekend, readable, week_start_col};

pub const DESIGNS: &[(&str, &str)] = &[("", "классический"), ("washi", "японский"), ("boxed", "в рамке")];

/// 月火水木金土日 — по столбцам с понедельника, как и весь остальной код календаря (0 = пн … 6 = вс)
const KANJI_DAY: [char; 7] = ['月', '火', '水', '木', '金', '土', '日'];

pub(crate) fn washi(ui: &mut Ui, st: &crate::app::State, w: &Widget, r: R, c: crate::gfx::C) {
    let t = ui.t;
    let ar = readable(t.red, t.bg, 4.5);
    let now = local_now();
    let (y, m) = (now.year, now.mon);
    let pad = if w.frame { 12 } else { 4 };
    let jf = font::jp(16);
    let lh = ui.f.line(jf);
    // левый столбец: месяц крупно (двойной размер знаков) сверху вниз, под ним год по эре
    let big = font::jp(32);
    let bl = ui.f.line(big);
    let month = format!("{}月", kanji_num(m));
    let mut yy = pad;
    for ch in month.chars() {
        let g = ch.to_string();
        let gw = ui.f.width(big, &g);
        ui.text(big, pad + (bl - gw) / 2, yy, &g, c);
        yy += bl;
    }
    let era = reiwa(y);
    // год по эре — только если помещается целиком (4 знака): обрезанный столбец хуже, чем его отсутствие
    if !era.is_empty() && yy + 6 + 4 * lh <= r.h - pad {
        yy += 6;
        for ch in era.chars() {
            let g = ch.to_string();
            let gw = ui.f.width(jf, &g);
            ui.text(jf, pad + (bl - gw) / 2, yy, &g, t.text_faint);
            yy += lh;
        }
    }
    // сетка справа
    let gx = pad + bl + 12;
    let gw = r.w - gx - pad;
    let cw = gw / 7;
    let first_col = week_start_col(&st.set.week_start);
    for i in 0..7 {
        let day = (first_col + i) % 7;
        let g = KANJI_DAY[day as usize].to_string();
        let col = if day == 6 { ar } else if day == 5 { c } else { t.text_dim };
        let tw = ui.f.width(jf, &g);
        ui.text(jf, gx + i * cw + (cw - tw) / 2, pad, &g, col);
    }
    ui.cv.fill(R::new(gx, pad + lh + 2, gw, 1), t.border);
    let first = days_from_civil(y, m, 1);
    let wd = ((first + 3).rem_euclid(7) as i32 - first_col).rem_euclid(7);
    let dim = days_in_month(y, m) as i32;
    let rows = ((wd + dim + 6) / 7).clamp(4, 6);
    let top = pad + lh + 8;
    let ch = ((r.h - top - pad) / rows).max(16);
    for d in 1..=dim {
        let cell = d - 1 + wd;
        let (cx, cy) = (gx + (cell % 7) * cw, top + (cell / 7) * ch);
        let rr = R::new(cx + 1, cy, cw - 2, ch - 2);
        let today = d == now.day as i32;
        if today {
            ui.cv.pxbox(rr, &BoxStyle::new(c, t.ember).bevel(true));
        }
        let col_day = (first_col + cell % 7) % 7;
        let col = if today {
            t.on_accent
        } else if col_day == 6 {
            ar
        } else if is_weekend(col_day, &st.set.weekend) {
            ar.lerp(t.text, 0.4)
        } else {
            t.text
        };
        ui.text_center(PX, rr, &d.to_string(), col);
    }
}
