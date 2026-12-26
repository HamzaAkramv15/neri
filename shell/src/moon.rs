// Виджет «луна»: фаза по расчёту (ничего не опрашивает, меняется медленно — обновляется вместе с минутным тиком). Классический дизайн — диск,
// проценты освещённости и стрелка роста или убывания (без слов: не зависит от языка). Японский — диск, традиционное название фазы вертикально
// (三日月, 上弦の月, 十三夜, 満月, 十六夜, 下弦の月, 有明月, 新月) и 月齢 — возраст луны в сутках.

use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{C, R};
use crate::ui::Ui;

pub const DESIGNS: &[(&str, &str)] = &[("", "классический"), ("washi", "японский")];

/// средний синодический месяц, сутки
const SYNODIC: f64 = 29.530_588_853;
/// юлианская дата новолуния 2000-01-06 18:14 UT
const NEW_MOON_JD: f64 = 2_451_550.1;

/// возраст луны в сутках (0 — новолуние) для юлианской даты
pub fn age(jd: f64) -> f64 {
    (jd - NEW_MOON_JD).rem_euclid(SYNODIC)
}

/// юлианская дата по местному дню и часу (UT приближённо равен местному: разница меньше суток, фаза за сутки сдвигается на 3 %)
pub fn jd_of(year: i32, mon: u32, day: u32, hour: u32) -> f64 {
    crate::widgets::days_from_civil(year, mon, day) as f64 + 2_440_587.5 + hour as f64 / 24.0
}

/// доля цикла 0..1 и освещённая доля диска
pub fn phase(age: f64) -> (f64, f64) {
    let p = age / SYNODIC;
    (p, (1.0 - (std::f64::consts::TAU * p).cos()) / 2.0)
}

/// традиционное название фазы по возрасту (в сутках)
pub fn name_jp(age: f64) -> &'static str {
    match age {
        a if !(1.0..SYNODIC - 1.0).contains(&a) => "新月",
        a if a < 6.0 => "三日月",
        a if a < 9.0 => "上弦の月",
        a if a < 13.0 => "十三夜",
        a if a < 16.5 => "満月",
        a if a < 19.5 => "十六夜",
        a if a < 23.5 => "下弦の月",
        _ => "有明月",
    }
}

/// the disc: a dark base and the lit part, both from the distance to their edges (shape.rs coverage), so the rim, the terminator and the disc
/// itself are antialiased and the disc is a true circle (it was filled row by row with rounded span ends: a white staircase). The lit part is the
/// disc cut by the terminator, an ellipse of half-width `k * rad` (waxing: lit on the right, waning: on the left)
fn disc(ui: &mut Ui, cx: i32, cy: i32, rad: i32, p: f64, lit: C, dark: C) { // shape-ok: the moon's phase painter
    let k = (std::f64::consts::TAU * p).cos() as f32;
    let rf = rad as f32 + 0.5;
    let right = p < 0.5;
    let (c0, c1) = (cx as f32 + 0.5, cy as f32 + 0.5);
    let r = R::new(cx - rad - 1, cy - rad - 1, 2 * rad + 3, 2 * rad + 3);
    let at = (c0 - r.x as f32, c1 - r.y as f32);
    // distance of a point to the terminator (positive on the lit side), and to the disc: the two halves are complementary, so the rim is
    // covered once and no dark fringe shows round the lit part
    let t_of = move |x: f32, y: f32| {
        let (dx, dy) = (x - at.0, y - at.1);
        let hw = (rf * rf - dy * dy).max(0.0).sqrt();
        let edge = if right { hw * k } else { -hw * k };
        // the terminator leans by k * dy / hw per row: dividing by the slope turns the horizontal gap into a true distance
        let slope = if hw > 0.5 { (k * dy / hw).hypot(1.0) } else { 1.0 };
        (if right { dx - edge } else { edge - dx }) / slope
    };
    let disc_of = move |x: f32, y: f32| (x - at.0).hypot(y - at.1) - rf;
    ui.cv.shape(r, dark, move |x, y| disc_of(x, y).max(t_of(x, y))); // shape-ok: the crescent is a disc cut by an ellipse, not a rounded box
    ui.cv.shape(r, lit, move |x, y| disc_of(x, y).max(-t_of(x, y))); // shape-ok: same crescent
}

/// образец для картинок (`shot`): возраст луны задан, чтобы эталон не зависел от даты
static MOCK_AGE: std::sync::Mutex<Option<f64>> = std::sync::Mutex::new(None);

pub fn set_mock_age(a: Option<f64>) {
    if let Ok(mut m) = MOCK_AGE.lock() {
        *m = a;
    }
}

pub(crate) fn draw(ui: &mut Ui, st: &crate::app::State, w: &Widget, r: R, c: C) {
    crate::widgets::panel(ui, st, w, r);
    let t = ui.t;
    let a = MOCK_AGE.lock().ok().and_then(|m| *m).unwrap_or_else(|| {
        let tm = crate::clock::local_now();
        age(jd_of(tm.year, tm.mon, tm.day, tm.hour))
    });
    let (p, frac) = phase(a);
    let pad = if w.frame { 14 } else { 4 };
    let rad = match w.size.as_str() {
        "s" => 24,
        "l" => 46,
        _ => 34,
    };
    let (cx, cy) = (pad + rad + 2, r.h / 2);
    disc(ui, cx, cy, rad, p, t.text_hi, t.border.alpha(0.55));
    let x0 = cx + rad + 18;
    if w.design == "washi" {
        let jf = font::jp(16);
        let name = name_jp(a);
        let lh = 18;
        let mut y = pad + 2;
        let col_x = r.w - pad - lh;
        for ch in name.chars() {
            let g = ch.to_string();
            let gw = ui.f.width(jf, &g);
            ui.text(jf, col_x + (lh - gw) / 2, y, &g, t.text_hi);
            y += lh;
        }
        // 月齢 — возраст в сутках, под диском слева направо
        let age_line = format!("月齢 {a:.1}");
        ui.text(jf, x0, cy - 16, &age_line, c);
        let pct = format!("{:.0}%", frac * 100.0);
        ui.text(PX, x0, cy + 6, &pct, t.text_dim);
    } else {
        let big = font::px(if w.size == "s" { 32 } else { 48 });
        let pct = format!("{:.0}%", frac * 100.0);
        let bh = ui.f.line(big);
        ui.text(big, x0, cy - bh / 2 - 4, &pct, t.text_hi);
        // рост ▲ или убывание ▼ — треугольник из пикселей, под числом
        let (tx, ty) = (x0 + 2, cy + bh / 2 + 2);
        let up = p < 0.5;
        for i in 0..5 {
            let half = if up { i } else { 4 - i };
            ui.cv.fill(R::new(tx + 4 - half, ty + i * 2, half * 2 + 1, 2), c);
        }
        if (0.02..0.98).contains(&p) {
            // возраст в сутках цифрами: «8.4» — язык не нужен
            let age_s = format!("{a:.1}");
            ui.text(PX, tx + 16, ty - 4, &age_s, t.text_dim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_age_matches_known_moons() {
        // новолуние 2000-01-06 ~18:14 UT: возраст ≈ 0
        assert!(age(2_451_550.1) < 0.01);
        // полнолуние 2000-01-21 ~04:40 UT (JD 2451564.69): возраст ≈ 14.6
        let a = age(2_451_564.69);
        assert!((a - 14.77).abs() < 0.7, "{a}");
        // новолуние 2024-01-11 11:57 UT (JD 2460320.998)
        let b = age(2_460_320.998);
        assert!(b < 0.7 || b > SYNODIC - 0.7, "{b}");
        // полнолуние 2024-01-25 17:54 UT (JD 2460335.246)
        assert!((age(2_460_335.246) - 14.77).abs() < 0.8);
    }

    #[test]
    fn julian_date_of_a_known_day() {
        // 2000-01-01 12:00 UT — JD 2451545.0
        assert!((jd_of(2000, 1, 1, 12) - 2_451_545.0).abs() < 1e-6);
    }

    #[test]
    fn the_lit_fraction_is_zero_at_new_and_one_at_full() {
        assert!(phase(0.0).1 < 1e-9);
        assert!((phase(SYNODIC / 2.0).1 - 1.0).abs() < 1e-9);
        assert!((phase(SYNODIC / 4.0).1 - 0.5).abs() < 1e-9);
    }

    #[test]
    fn every_age_has_a_japanese_name() {
        let mut seen = std::collections::BTreeSet::new();
        let mut a = 0.0;
        while a < SYNODIC {
            seen.insert(name_jp(a));
            a += 0.25;
        }
        assert_eq!(seen.len(), 8);
        assert_eq!(name_jp(0.2), "新月");
        assert_eq!(name_jp(14.8), "満月");
        assert_eq!(name_jp(7.4), "上弦の月");
        assert_eq!(name_jp(22.1), "下弦の月");
    }
}
