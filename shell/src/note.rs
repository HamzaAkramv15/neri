// Виджет «заметка»: текст из ~/.config/neri/note.txt (правится в любом редакторе; изменился файл — изменилась и заметка). Классический — карточка с
// текстом; «стикер» — бумажка цвета акцента с загнутым уголком. Пустой файл или его нет — значок карандаша и путь к файлу.

use crate::config::Widget;
use crate::font::PX;
use crate::gfx::{C, R};
use crate::ui::Ui;

pub const DESIGNS: &[(&str, &str)] = &[("", "классический"), ("sticky", "стикер")];

pub fn file() -> std::path::PathBuf {
    neri_px::paths::config_dir().join("neri").join("note.txt")
}

/// образец для картинок (`shot`): текст задан, файл не читается
static MOCK: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn set_mock(v: Option<String>) {
    if let Ok(mut m) = MOCK.lock() {
        *m = v;
    }
}

fn text() -> String {
    if let Some(m) = MOCK.lock().ok().and_then(|m| m.clone()) {
        return m;
    }
    std::fs::read_to_string(file()).unwrap_or_default()
}

/// строки заметки: абзацы по переводам строк, дальше перенос по словам; больше max строк — последняя кончается «…»
fn lines(ui: &mut Ui, text: &str, width: i32, max: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for para in text.lines() {
        if para.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if cur.is_empty() || ui.f.width(PX, &next) <= width {
                cur = next;
            } else {
                out.push(std::mem::take(&mut cur));
                cur = word.to_string();
            }
        }
        out.push(cur);
    }
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    if out.len() > max {
        out.truncate(max);
        if let Some(last) = out.last_mut() {
            *last = ui.f.elide(PX, &format!("{}…", last.trim_end_matches(['.', ',', ';', ':', ' '])), width);
        }
    }
    out
}

pub(crate) fn draw(ui: &mut Ui, st: &crate::app::State, w: &Widget, r: R, c: C) {
    crate::widgets::panel(ui, st, w, r);
    let t = ui.t;
    let pad = if w.frame { 14 } else { 6 };
    // the paper is a plate: it exists only when the widget has its plate on
    if w.design == "sticky" && w.frame {
        // бумажка: подкраска акцентом по всей карточке и загнутый правый нижний угол
        ui.cv.fill(R::new(4, 4, r.w - 8, r.h - 8), c.alpha(0.16));
        let f = 14;
        ui.cv.fill(R::new(r.w - 4 - f, r.h - 4 - f, f, f), t.bg.alpha(0.55));
        ui.cv.fill(R::new(r.w - 4 - f, r.h - 4 - f, f, 1), c.alpha(0.8));
        ui.cv.fill(R::new(r.w - 4 - f, r.h - 4 - f, 1, f), c.alpha(0.8));
    }
    let body = text();
    let width = r.w - 2 * pad;
    if body.trim().is_empty() {
        let path = file().display().to_string().replace(&std::env::var("HOME").unwrap_or_default(), "~");
        crate::widgets::empty_state(ui, R::new(pad, pad, width, r.h - 2 * pad), "menu", "пока пусто", &path, c);
        return;
    }
    let lh = ui.f.line(PX);
    let max = (((r.h - 2 * pad) / lh).max(1)) as usize;
    let ls = lines(ui, &body, width, max);
    // the first line leads: one step larger and bright, the rest set quieter under it
    let head = if ls.len() > 1 && !ls[0].is_empty() { crate::font::px(16) } else { PX };
    let hh = ui.f.line(head).max(lh);
    for (i, l) in ls.iter().enumerate() {
        if i == 0 {
            ui.cv.text_in(ui.f, head, R::new(pad, pad, width, hh), l, t.text);
        } else {
            ui.text_in(PX, R::new(pad, pad + hh + 2 + (i as i32 - 1) * lh, width, lh), l, t.text);
        }
    }
}
