// Дизайны часов-виджета: у вида теперь не одна вёрстка с цветом, а несколько настоящих дизайнов (widgetkind::Kind::designs).
// Классический — прежний (в конфиге поле пустое). «японский» — круг энсо кистью, время в нём, дата вертикально справа налево,
// день недели, «малый сезон» (七十二候, 72 малых сезона по ~5 дней) и красная печать. «газета» — полоса-шапка с номером недели
// и днём года, большое время и тонкие линейки. Настоящий японский текст, а не набор иероглифов: числа записаны японскими
// цифрами, год — по эре Рэйва, сезоны — из традиционного списка (границы ±1 день от года к году).

use crate::clock::{local_now, RU_DAY_FULL, RU_MON};
use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{C, R};
use crate::ui::Ui;

pub const DESIGNS: &[(&str, &str)] = &[("", "классический"), ("washi", "японский"), ("editorial", "газетный"), ("koku", "двойной час"), ("bigdate", "большая дата"), ("slab", "плита"), ("hud", "табло"), ("ring", "кольцо"), ("terminal", "терминал"), ("wasteland", "пустошь")];

/// японская запись числа 1..=99: 九, 十二, 二十一, 三十一
pub fn kanji_num(n: u32) -> String {
    const D: [char; 10] = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    let n = n.min(99);
    let mut s = String::new();
    if n >= 10 {
        if n / 10 > 1 {
            s.push(D[(n / 10) as usize]);
        }
        s.push('十');
    }
    if !n.is_multiple_of(10) || n == 0 {
        s.push(D[(n % 10) as usize]);
    }
    s
}

/// год по эре Рэйва (с 2019: 元年, 二年…); до неё — пусто
pub fn reiwa(year: i32) -> String {
    if year < 2019 {
        return String::new();
    }
    let n = (year - 2018) as u32;
    format!("令和{}年", if n == 1 { "元".to_string() } else { kanji_num(n) })
}

/// 曜日: 日月火水木金土 (0 — воскресенье, как tm.wday)
pub fn weekday(wday: u32) -> String {
    format!("{}曜日", ['日', '月', '火', '水', '木', '金', '土'][(wday % 7) as usize])
}

/// начало каждого из 72 малых сезонов (месяц, день) и его название, по порядку года с 1 января
const SEASONS: [(u32, u32, &str); 72] = [
    (1, 1, "雪下出麦"), (1, 5, "芹乃栄"), (1, 10, "水泉動"), (1, 15, "雉始雊"), (1, 20, "款冬華"), (1, 25, "水沢腹堅"), (1, 30, "鶏始乳"),
    (2, 4, "東風解凍"), (2, 9, "黄鶯睍睆"), (2, 14, "魚上氷"), (2, 19, "土脉潤起"), (2, 24, "霞始靆"),
    (3, 1, "草木萌動"), (3, 6, "蟄虫啓戸"), (3, 11, "桃始笑"), (3, 16, "菜虫化蝶"), (3, 21, "雀始巣"), (3, 26, "桜始開"), (3, 31, "雷乃発声"),
    (4, 5, "玄鳥至"), (4, 10, "鴻雁北"), (4, 15, "虹始見"), (4, 20, "葭始生"), (4, 25, "霜止出苗"), (4, 30, "牡丹華"),
    (5, 5, "蛙始鳴"), (5, 10, "蚯蚓出"), (5, 15, "竹笋生"), (5, 21, "蚕起食桑"), (5, 26, "紅花栄"), (5, 31, "麦秋至"),
    (6, 6, "螳螂生"), (6, 11, "腐草為蛍"), (6, 16, "梅子黄"), (6, 21, "乃東枯"), (6, 27, "菖蒲華"),
    (7, 2, "半夏生"), (7, 7, "温風至"), (7, 12, "蓮始開"), (7, 17, "鷹乃学習"), (7, 22, "桐始結花"), (7, 28, "土潤溽暑"),
    (8, 2, "大雨時行"), (8, 7, "涼風至"), (8, 13, "寒蝉鳴"), (8, 18, "蒙霧升降"), (8, 23, "綿柎開"), (8, 28, "天地始粛"),
    (9, 2, "禾乃登"), (9, 8, "草露白"), (9, 13, "鶺鴒鳴"), (9, 18, "玄鳥去"), (9, 23, "雷乃収声"), (9, 28, "蟄虫坏戸"),
    (10, 3, "水始涸"), (10, 8, "鴻雁来"), (10, 13, "菊花開"), (10, 18, "蟋蟀在戸"), (10, 23, "霜始降"), (10, 28, "霎時施"),
    (11, 2, "楓蔦黄"), (11, 7, "山茶始開"), (11, 12, "地始凍"), (11, 17, "金盞香"), (11, 22, "虹蔵不見"), (11, 27, "朔風払葉"),
    (12, 2, "橘始黄"), (12, 7, "閉塞成冬"), (12, 12, "熊蟄穴"), (12, 17, "鱖魚群"), (12, 22, "乃東生"), (12, 27, "麋角解"),
];

/// малый сезон (七十二候) этого дня
pub fn micro_season(mon: u32, day: u32) -> &'static str {
    SEASONS.iter().rev().find(|(m, d, _)| (*m, *d) <= (mon, day)).map_or(SEASONS[0].2, |s| s.2)
}

/// порядковый номер дня в году и сколько дней в году
fn day_of_year(year: i32, mon: u32, day: u32) -> (i64, i64) {
    let first = crate::widgets::days_from_civil(year, 1, 1);
    let this = crate::widgets::days_from_civil(year, mon, day);
    let next = crate::widgets::days_from_civil(year + 1, 1, 1);
    (this - first + 1, next - first)
}

/// столбец знаков сверху вниз; возвращает высоту
fn column(ui: &mut Ui, face: font::Face, x: i32, y: i32, s: &str, c: C) -> i32 {
    let lh = ui.f.line(face);
    let mut yy = y;
    for ch in s.chars() {
        let g = ch.to_string();
        let w = ui.f.width(face, &g);
        ui.text(face, x + (lh - w) / 2, yy, &g, c);
        yy += lh;
    }
    yy - y
}

/// кистевой круг энсо: толстый в начале, тоньше и суше к концу, разрыв сверху справа; (cx, cy) — середина, d — внешний диаметр
fn enso(ui: &mut Ui, cx: i32, cy: i32, d: i32, thick: i32, c: C) {
    let ro = d as f32 / 2.0;
    // дуга идёт по часовой от -60° (верх справа) на 320°
    let (a0, sweep) = (-60.0_f32.to_radians(), 320.0_f32.to_radians());
    for py in -(d / 2)..=(d / 2) {
        for px in -(d / 2)..=(d / 2) {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let rad = (fx * fx + fy * fy).sqrt();
            let mut a = fy.atan2(fx) - a0;
            while a < 0.0 {
                a += std::f32::consts::TAU;
            }
            let t = a / sweep;
            if t > 1.0 {
                continue;
            }
            // толщина мазка: от thick до ~30 % к концу; центр линии на ro - thick/2
            let th = thick as f32 * (1.0 - 0.7 * t.powf(1.5));
            let mid = ro - thick as f32 / 2.0 - 1.0;
            if (rad - mid).abs() > th / 2.0 {
                continue;
            }
            // сухая кисть: к концу мазка в нём остаются прогалы волокон (детерминированно по клетке)
            if t > 0.72 {
                let h = (px.wrapping_mul(73856093) ^ py.wrapping_mul(19349663)) as u32 % 100;
                if (h as f32) < (t - 0.72) * 260.0 {
                    continue;
                }
            }
            let alpha = 1.0 - 0.35 * t;
            ui.cv.fill(R::new(cx + px, cy + py, 1, 1), c.alpha(alpha));
        }
    }
}

/// дизайн «японский»
pub(crate) fn washi(ui: &mut Ui, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { 14 } else { 4 };
    let small = w.size == "s";
    let large = w.size == "l";
    let d = (r.h - 2 * pad).min(r.w / 2);
    let (cx, cy) = if w.date { (pad + d / 2, r.h / 2) } else { (r.w / 2, r.h / 2) };
    enso(ui, cx, cy, d, if large { 9 } else if small { 6 } else { 7 }, c);
    // время внутри круга: один шрифт с датой (пиксельный японский DotGothic16 — те же клетки, что и у Neri)
    let face = font::jp(if large { 48 } else { 32 });
    let hm = format!("{}:{:02}", crate::clock::hour_text(&tm), tm.min);
    let tw = ui.f.width(face, &hm);
    let lh = ui.f.line(face);
    ui.text(face, cx - tw / 2, cy - lh / 2 - 2, &hm, t.text);
    if let Some(p) = crate::clock::ampm(&tm) {
        let pw = ui.f.width(PX, p);
        ui.text(PX, cx - pw / 2, cy + lh / 2 - 2, p, t.text_dim);
    }
    // секунды: бусина бежит по кругу, раз в минуту — один оборот
    if w.seconds {
        let a = (tm.sec as f32 / 60.0) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let rr = d as f32 / 2.0 - 3.0;
        let (bx, by) = (cx + (a.cos() * rr) as i32, cy + (a.sin() * rr) as i32);
        ui.cv.fill(R::new(bx - 2, by - 2, 4, 4), t.text_hi);
    }
    if !w.date {
        return;
    }
    // дата справа налево, как пишут по-японски: сначала правый столбец — месяц и день, левее — день недели, ещё левее — малый сезон
    let jf = font::jp(16);
    let lh = ui.f.line(jf);
    let right = r.w - pad;
    let top = (r.h - 5 * lh).max(2 * pad) / 2;
    let md = format!("{}月{}日", kanji_num(tm.mon), kanji_num(tm.day));
    let h1 = column(ui, jf, right - lh, top, &md, t.text_hi);
    column(ui, jf, right - 2 * lh - 6, top, &weekday(tm.wday), c);
    if !small {
        column(ui, jf, right - 3 * lh - 12, top, micro_season(tm.mon, tm.day), t.text_faint);
    }
    // печать: красный квадрат со знаком 時 («время»), под датой; на малом размере места нет
    if !small && top + h1 + 6 + lh + 2 <= r.h - 4 {
        let s = R::new(right - lh, top + h1 + 6, lh, lh);
        ui.cv.fill(s, c);
        let gw = ui.f.width(jf, "時");
        ui.text(jf, s.x + (lh - gw) / 2, s.y, "時", t.on_accent);
    }
    // эра Рэйва — мелко в нижнем углу круга, только на большом размере
    if large && r.h - pad - lh + 2 >= cy + d / 2 + 2 {
        let y = reiwa(tm.year);
        if !y.is_empty() {
            ui.text(jf, pad, r.h - pad - lh + 2, &y, t.text_faint);
        }
    }
}

/// 十二支 — двенадцать двойных часов (時辰, 刻): 子 с 23 до 1, 丑 с 1 до 3 … 亥 с 21 до 23
pub fn branch(hour: u32) -> char {
    ['子', '丑', '寅', '卯', '辰', '巳', '午', '未', '申', '酉', '戌', '亥'][(hour.div_ceil(2) % 12) as usize]
}

/// дизайн «двойной час»: столбец знаков двойного часа (未時) прямо на обоях, под ним время «час над минутой» без рамки, рядом пунктир шкалы из
/// двенадцати отметок с текущей и дата вертикально. Знаки — тонкий Noto Sans CJK Light, цифры — Liberation Serif (гладкие, не пиксельные).
/// Размеры считаются от высоты карточки, так что подходит и набору s / m / l, и любому своему прямоугольнику. Формат часов — виджета или системный
pub(crate) fn koku(ui: &mut Ui, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { 12 } else { 8 };
    let avail = r.h - 2 * pad - 8;
    let tile = (avail * 34 / 100).clamp(34, 72);
    let cell = ((avail - tile) / 2).clamp(24, 70);
    let gsz = (cell * 88 / 100).max(20) as u16;
    let colw = cell.max(tile);
    let family = if w.font.is_empty() { "Noto Sans CJK JP Light".to_string() } else { w.font.clone() };
    // два знака: двойной час и 時 — тонкие, светлые
    crate::widgets::with_family(ui, &family, |ui| {
        let face = font::px(gsz);
        let mut y = pad;
        for ch in [branch(tm.hour), '時'] {
            let g = ch.to_string();
            let gw = ui.f.width(face, &g);
            ui.text(face, pad + (colw - gw) / 2, y, &g, t.text_hi);
            y += cell;
        }
    });
    // время без рамки: час над минутой, простым гладким шрифтом с засечками, прямо на обоях под знаками
    let tr = R::new(pad + (colw - tile) / 2, pad + 2 * cell + 8, tile, tile);
    let hh = crate::clock::hour_text(&tm);
    let mm = format!("{:02}", tm.min);
    crate::widgets::with_family(ui, "Liberation Serif", |ui| {
        // наибольший кегль, при котором две строки помещаются в отведённое место; жирность — двойной проход со сдвигом на 1 px
        let mut nf = font::px(14);
        for px in [40u16, 36, 32, 28, 24, 20, 18, 16, 14] {
            let f = font::px(px);
            if 2 * ui.f.line(f) <= tile {
                nf = f;
                break;
            }
        }
        let nh = ui.f.line(nf);
        let (hw, mw) = (ui.f.width(nf, &hh), ui.f.width(nf, &mm));
        let gap = (tile - 2 * nh).max(0) / 3;
        for dx in [0, 1] {
            ui.text(nf, pad + (colw - hw) / 2 + dx, tr.y + gap, &hh, t.text_hi);
            ui.text(nf, pad + (colw - mw) / 2 + dx, tr.y + gap * 2 + nh, &mm, t.text_hi);
        }
    });
    // пунктир шкалы: двенадцать отметок, текущий двойной час — акцентом; только если есть ширина
    let sx = pad + colw + 12;
    if r.w < sx + 24 {
        return;
    }
    let (top, bot) = (pad, r.h - pad);
    let cur = tm.hour.div_ceil(2) % 12;
    for i in 0..12i32 {
        let ty = top + (bot - top - 2) * i / 11;
        let on = i as u32 == cur;
        ui.cv.fill(R::new(sx, ty, if on { 8 } else { 4 }, if on { 2 } else { 1 }), if on { c } else { t.text_dim.alpha(0.7) });
    }
    if w.seconds {
        // бусина по шкале: раз в минуту — вниз до конца
        let by = top + (bot - top) * tm.sec as i32 / 60;
        ui.cv.fill(R::new(sx + 10, by - 1, 3, 3), t.text_hi);
    }
    // дата справа налево, тонкими тусклыми знаками: месяц и день, день недели; нужно место на два столбца
    let lh = 20;
    if !w.date || r.w < sx + 24 + 2 * (lh + 6) + 8 {
        return;
    }
    let right = r.w - pad - lh;
    crate::widgets::with_family(ui, &family, |ui| {
        let face = font::px(18);
        for (i, text) in [format!("{}月{}日", kanji_num(tm.mon), kanji_num(tm.day)), weekday(tm.wday)].iter().enumerate() {
            let x = right - i as i32 * (lh + 6);
            let mut y = pad + 2;
            for ch in text.chars() {
                let g = ch.to_string();
                let gw = ui.f.width(face, &g);
                ui.text(face, x + (lh - gw) / 2, y, &g, if i == 0 { t.text_dim } else { t.text_faint });
                y += lh;
            }
        }
    });
}

/// строка с разрядкой: между знаками gap px (для арабского нельзя — буквы соединяются, рисуется как есть)
pub(crate) fn spaced(ui: &mut Ui, face: font::Face, x: i32, y: i32, s: &str, c: C, gap: i32) -> i32 {
    if s.chars().any(|ch| ('\u{0600}'..='\u{06FF}').contains(&ch)) {
        return ui.text(face, x, y, s, c);
    }
    let mut xx = x;
    for ch in s.chars() {
        xx += ui.text(face, xx, y, &ch.to_string(), c) + gap;
    }
    xx - x
}

/// дизайн «газетный»: шапка с номером недели и днём года, большое время, линейки, дата и секунды
pub(crate) fn editorial(ui: &mut Ui, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { 14 } else { 4 };
    let big = match w.size.as_str() {
        "s" => 44,
        "l" => 88,
        _ => 60,
    };
    let rule = |ui: &mut Ui, y: i32, strong: bool| {
        ui.cv.fill(R::new(pad, y, r.w - 2 * pad, if strong { 2 } else { 1 }), if strong { t.text_dim } else { t.border });
    };
    // содержимое по высоте посередине карточки: не прижато к верху с пустотой внизу
    let face = font::px(big);
    let lh = ui.f.line(PX);
    let used = if w.date { 5 + lh + 3 + 1 + 6 } else { 0 } + ui.f.line(face) + 4 + if w.date { 1 + 6 + lh } else { 0 };
    let mut y = pad.max((r.h - used) / 2);
    if w.date {
        // шапка: сверху двойная линейка, под ней — № недели слева, день года справа (цифры, без слов: не зависят от языка)
        rule(ui, y, true);
        y += 5;
        let days = crate::widgets::days_from_civil(tm.year, tm.mon, tm.day);
        let (n, total) = day_of_year(tm.year, tm.mon, tm.day);
        let wk = format!("№ {}", crate::widgets::iso_week(days));
        let dy = format!("{n} / {total}");
        spaced(ui, PX, pad, y, &wk, t.text_dim, 1);
        let dw = ui.f.width(PX, &dy) + dy.chars().count() as i32;
        spaced(ui, PX, r.w - pad - dw, y, &dy, t.text_dim, 1);
        y += ui.f.line(PX) + 3;
        rule(ui, y, false);
        y += 6;
    }
    let mut x = pad;
    x += ui.text(face, x, y, &crate::clock::hour_text(&tm), t.text_hi);
    x += ui.text(face, x, y, ":", c);
    x += ui.text(face, x, y, &format!("{:02}", tm.min), t.text_hi);
    if let Some(p) = crate::clock::ampm(&tm) {
        ui.text(PX, x + 6, y + 6, p, t.text_dim);
    }
    y += ui.f.line(face) + 4;
    if w.date {
        rule(ui, y, false);
        y += 6;
        let s = neri_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day as u32, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
        let s = ui.f.elide(PX, &s, r.w - 2 * pad - if w.seconds { 40 } else { 0 });
        ui.text(PX, pad, y, &s, t.text_dim);
    }
    if w.seconds {
        let sec = format!(":{:02}", tm.sec);
        ui.text_right(PX, R::new(pad, y, r.w - 2 * pad, 18), &sec, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_double_hours() {
        // 子 23–1, 丑 1–3, 寅 3–5, 卯 5–7, 辰 7–9, 巳 9–11, 午 11–13, 未 13–15, 申 15–17, 酉 17–19, 戌 19–21, 亥 21–23
        assert_eq!([23, 0, 1, 2, 3, 12, 13, 14, 15, 18, 21, 22].map(branch), ['子', '子', '丑', '丑', '寅', '午', '未', '未', '申', '酉', '亥', '亥']);
    }

    #[test]
    fn japanese_numerals() {
        assert_eq!(kanji_num(1), "一");
        assert_eq!(kanji_num(9), "九");
        assert_eq!(kanji_num(10), "十");
        assert_eq!(kanji_num(12), "十二");
        assert_eq!(kanji_num(20), "二十");
        assert_eq!(kanji_num(21), "二十一");
        assert_eq!(kanji_num(31), "三十一");
    }

    #[test]
    fn era_and_weekday() {
        assert_eq!(reiwa(2019), "令和元年");
        assert_eq!(reiwa(2026), "令和八年");
        assert_eq!(reiwa(2018), "");
        assert_eq!(weekday(0), "日曜日");
        assert_eq!(weekday(3), "水曜日");
        assert_eq!(weekday(6), "土曜日");
    }

    #[test]
    fn the_micro_seasons_cover_the_year() {
        // 72 по возрастанию, без повторов
        assert!(SEASONS.windows(2).all(|p| (p[0].0, p[0].1) < (p[1].0, p[1].1)));
        assert_eq!(micro_season(1, 1), "雪下出麦");
        assert_eq!(micro_season(2, 3), "鶏始乳");
        assert_eq!(micro_season(2, 4), "東風解凍");
        assert_eq!(micro_season(12, 9), "閉塞成冬");
        assert_eq!(micro_season(12, 31), "麋角解");
    }
}
