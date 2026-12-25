// Виджет «обратный отсчёт»: сколько дней до ближайших дат. Без настройки считает до следующего Нового года (元日); свои даты — в
// ~/.config/neri/countdown.txt, по одной в строке: «ГГГГ-ММ-ДД подпись». Данные меняются раз в сутки, ничего не опрашивается. Дизайны:
// классический (крупное число и подписи) и японский (あと N 日, 本日 в день события, 元日 для Нового года).

use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{C, R};
use crate::ui::Ui;

pub const DESIGNS: &[(&str, &str)] = &[("", "классический"), ("washi", "японский")];

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// день по календарю (дней с 1970-01-01)
    pub day: i64,
    pub label: String,
}

pub fn file() -> std::path::PathBuf {
    neri_px::paths::config_dir().join("neri").join("countdown.txt")
}

/// «ГГГГ-ММ-ДД подпись»: строка с ошибкой в дате пропускается; пустые и «#…» тоже
pub fn parse(text: &str) -> Vec<Event> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (date, label) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
            let mut it = date.split('-');
            let (y, m, d) = (it.next()?.parse::<i32>().ok()?, it.next()?.parse::<u32>().ok()?, it.next()?.parse::<u32>().ok()?);
            if it.next().is_some() || !(1..=12).contains(&m) || d == 0 || d > crate::widgets::days_in_month(y, m) {
                return None;
            }
            Some(Event { day: crate::widgets::days_from_civil(y, m, d), label: label.trim().to_string() })
        })
        .collect()
}

/// ближайшие события не раньше `today`, по возрастанию; нет ни одного — следующий Новый год (подпись — сама дата)
pub fn upcoming(mut all: Vec<Event>, today: i64, year: i32) -> Vec<Event> {
    all.retain(|e| e.day >= today);
    all.sort_by_key(|e| e.day);
    if all.is_empty() {
        let ny = crate::widgets::days_from_civil(year + 1, 1, 1);
        all.push(Event { day: ny, label: format!("{}-01-01", year + 1) });
    }
    all
}

/// образец для картинок (`shot`): сегодняшний день и список заданы
static MOCK: std::sync::Mutex<Option<(i64, i32, Vec<Event>)>> = std::sync::Mutex::new(None);

pub fn set_mock(v: Option<(i64, i32, Vec<Event>)>) {
    if let Ok(mut m) = MOCK.lock() {
        *m = v;
    }
}

fn state() -> (i64, i32, Vec<Event>) {
    if let Some(m) = MOCK.lock().ok().and_then(|m| m.clone()) {
        return m;
    }
    let tm = crate::clock::local_now();
    let today = crate::widgets::days_from_civil(tm.year, tm.mon, tm.day);
    let mine = std::fs::read_to_string(file()).map(|t| parse(&t)).unwrap_or_default();
    (today, tm.year, mine)
}

pub(crate) fn draw(ui: &mut Ui, st: &crate::app::State, w: &Widget, r: R, c: C) {
    crate::widgets::panel(ui, st, w, r);
    let t = ui.t;
    let (today, year, all) = state();
    // nothing of your own: the count runs to the next New Year, and it is called so (not by the bare date)
    let fallback = all.iter().all(|e| e.day < today);
    let list = upcoming(all, today, year);
    let pad = if w.frame { 14 } else { 4 };
    let rows = match w.size.as_str() {
        "s" => 1,
        "l" => 3,
        _ => 2,
    };
    let washi = w.design == "washi";
    let first = &list[0];
    let n = first.day - today;
    let big = font::px(if w.size == "s" { 48 } else { 64 });
    let bh = ui.f.line(big);
    // главное событие: число крупно, рядом единица, под ним подпись
    let jf = font::jp(16);
    let mut x = pad;
    let top = pad;
    if washi && n > 0 {
        x += ui.text(jf, x, top + bh - 22, "あと", t.text_dim) + 6;
    }
    let num = if n == 0 { String::new() } else { n.to_string() };
    if n == 0 {
        let word = if washi { "本日".to_string() } else { crate::i18n::tr("сегодня").to_string() };
        let face = if washi { font::jp(32) } else { font::px(48) };
        ui.text(face, x, top + 4, &word, t.text_hi);
    } else {
        x += ui.text(big, x, top, &num, t.text_hi) + 8;
        let unit = if washi { "日".to_string() } else { crate::i18n::tr("дн.").to_string() };
        let uf = if washi { font::jp(32) } else { PX };
        ui.text(uf, x, top + bh - if washi { 38 } else { 24 }, &unit, c);
    }
    let label = if washi && first.label.ends_with("-01-01") && first.label.len() == 10 {
        "元日".to_string()
    } else if fallback {
        crate::i18n::tr("Новый год").to_string()
    } else {
        first.label.clone()
    };
    if !label.is_empty() {
        let lf = if washi && !label.is_ascii() { jf } else { PX };
        let l = ui.f.elide(lf, &label, r.w - 2 * pad);
        ui.text(lf, pad, top + bh + 2, &l, t.text_dim);
    }
    // дальше — по строке на событие, мельче
    let mut y = top + bh + 28;
    for e in list.iter().skip(1).take(rows - 1) {
        if y + 18 > r.h - pad {
            break;
        }
        let k = e.day - today;
        let head = if washi { format!("あと{k}日") } else { format!("{k} {}", crate::i18n::tr("дн.")) };
        let hf = if washi { jf } else { PX };
        let hw = ui.text(hf, pad, y, &head, c);
        let l = ui.f.elide(PX, &e.label, (r.w - 2 * pad - hw - 12).max(0));
        ui.text(PX, pad + hw + 12, y, &l, t.text_dim);
        y += 22;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_dates_are_read_and_bad_lines_skipped() {
        let v = parse("# trip\n2027-03-14 Pi day\n2027-02-30 impossible\nnot a date\n2027-07-04\n2027-13-01 x\n");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].label, "Pi day");
        assert_eq!(v[1].label, "");
        assert_eq!(v[0].day, crate::widgets::days_from_civil(2027, 3, 14));
    }

    #[test]
    fn only_the_future_in_order_and_new_year_when_nothing_is_left() {
        let today = crate::widgets::days_from_civil(2026, 12, 9);
        let a = Event { day: today - 1, label: "past".into() };
        let b = Event { day: today + 30, label: "later".into() };
        let c = Event { day: today, label: "today".into() };
        let v = upcoming(vec![b.clone(), a.clone(), c.clone()], today, 2026);
        assert_eq!(v.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), vec!["today", "later"]);
        let v = upcoming(vec![a], today, 2026);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].day - today, 23);
        assert_eq!(v[0].label, "2027-01-01");
    }
}
