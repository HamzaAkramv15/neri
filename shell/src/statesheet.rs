// The sheet of the state kit (neri_px::states) in the Orbit look: every family (empty, error, offline, not on this machine, success, hint,
// loading, danger) in its three sizes, drawn by the same code the shell uses. Golden pictures `states:empty` ... `states:danger` and the
// whole `states:sheet`; the component gallery shows the same families. The words are real shell strings (they are translated like any other).

use crate::app::State;
use crate::gfx::R;
use crate::ui::{Act, Ui};
use neri_px::states::{self, Ask, Focus, Size, State as S};

pub const W: i32 = 920;
/// the families, in the order of the full sheet
pub const FAMILIES: [&str; 8] = ["empty", "error", "offline", "unavailable", "success", "hint", "loading", "danger"];

/// the height of one family's row
fn row_h(name: &str) -> i32 {
    match name {
        "danger" => 330,
        "hint" => 120,
        _ => 292,
    }
}

pub fn size(arg: &str) -> (i32, i32) {
    if arg == "sheet" {
        (W, 24 + FAMILIES.iter().map(|f| row_h(f) + 48).sum::<i32>())
    } else {
        (W, 24 + row_h(arg) + 48 + 8)
    }
}

pub fn draw(ui: &mut Ui, _st: &State, arg: &str, w: i32, h: i32) {
    let t = ui.t;
    ui.cv.clear(t.bg.alpha(1.0));
    let mut y = 16;
    if arg == "sheet" {
        for f in FAMILIES {
            y = family(ui, 20, y, w - 40, f);
        }
    } else {
        family(ui, 20, y, w - 40, arg);
    }
    ui.cv.reach = ui.cv.reach.max(h);
}

fn cell(ui: &mut Ui, r: R) {
    let f = neri_px::orbit::card_fill(ui);
    neri_px::orbit::card(ui, r, f);
}

fn label(ui: &mut Ui, x: i32, y: i32, text: &str) {
    let k = neri_px::orbit::tok(ui);
    ui.cv.text(ui.f, crate::font::px(14), x, y + 12, text, k.roles.text_sub);
}

/// one family: its heading, then the three sizes side by side (Full, Inline, Compact); returns the y below it
pub fn family(ui: &mut Ui, x: i32, y: i32, w: i32, name: &str) -> i32 {
    label(ui, x + 4, y, &format!("{name}   ·   full · inline · compact"));
    let y0 = y + 26;
    let h = row_h(name);
    let a = Act::SCycle("states");
    let gap = 14;
    let (w1, w2) = (w * 33 / 100, w * 38 / 100);
    let w3 = w - w1 - w2 - 2 * gap;
    let (c1, c2, c3) = (R::new(x, y0, w1, h), R::new(x + w1 + gap, y0, w2, h), R::new(x + w1 + w2 + 2 * gap, y0, w3, h));
    match name {
        "empty" => {
            cell(ui, c1);
            states::show(ui, c1, S::empty("bell", "всё тихо", "новые уведомления появятся здесь"));
            cell(ui, c2);
            states::show(ui, R::new(c2.x + 14, c2.y, c2.w - 28, 120), S::empty("clipboard", "буфер обмена пуст", "скопированное появится здесь").size(Size::Inline));
            states::show(ui, R::new(c2.x + 14, c2.y + 140, c2.w - 28, 120), S::empty("image", "тема ещё не сохранена", "сохрани текущий вид кнопкой ниже").size(Size::Inline).action("сохранить", a.clone()));
            cell(ui, c3);
            states::show(ui, R::new(c3.x, c3.y + 20, c3.w, 70), S::empty("search", "ничего не нашлось", "").size(Size::Compact));
            states::show(ui, R::new(c3.x, c3.y + 110, c3.w, 70), S::empty("sparkle", "у этого нет своих действий", "").size(Size::Compact));
        }
        "error" => {
            cell(ui, c1);
            states::show(ui, c1, S::error("не вышло проверить обновления", "сервер не ответил вовремя").fix("проверь сеть").action("попробовать снова", a.clone()));
            cell(ui, c2);
            states::show(ui, R::new(c2.x + 14, c2.y, c2.w - 28, 120), S::error("не вышло прочитать файл", "нет доступа к папке").size(Size::Inline).action("попробовать снова", a.clone()));
            states::show(ui, R::new(c2.x + 14, c2.y + 140, c2.w - 28, 120), S::error("PAM не запустился", "вход по паролю не заработает").fix("systemctl status greetd").size(Size::Inline));
            cell(ui, c3);
            states::show(ui, R::new(c3.x, c3.y + 20, c3.w, 70), S::error("не удалось запереть экран", "").size(Size::Compact));
            states::show(ui, R::new(c3.x, c3.y + 110, c3.w, 70), S::error("команда не удалась", "код 1").size(Size::Compact));
        }
        "offline" => {
            cell(ui, c1);
            states::show(ui, c1, S::offline("нет сети", "подключись к Wi-Fi или кабелю").action("открыть сети", a.clone()));
            cell(ui, c2);
            states::show(ui, R::new(c2.x + 14, c2.y, c2.w - 28, 120), S::offline("служба не запущена", "bluez не отвечает").size(Size::Inline).action("запустить", a.clone()));
            states::show(ui, R::new(c2.x + 14, c2.y + 140, c2.w - 28, 120), S::offline("не подключено", "ни одной сети рядом").size(Size::Inline));
            cell(ui, c3);
            states::show(ui, R::new(c3.x, c3.y + 20, c3.w, 70), S::offline("нет сети", "").size(Size::Compact));
            states::show(ui, R::new(c3.x, c3.y + 110, c3.w, 70), S::offline("не подключено", "").size(Size::Compact));
        }
        "unavailable" => {
            cell(ui, c1);
            states::show(ui, c1, S::unavailable("battery", "батареи нет", "у этого компьютера нет батареи: заряд показывать нечему"));
            cell(ui, c2);
            states::show(ui, R::new(c2.x + 14, c2.y, c2.w - 28, 120), S::unavailable("bt", "адаптер не найден", "в машине нет bluetooth или не запущена служба bluetooth").size(Size::Inline));
            states::show(ui, R::new(c2.x + 14, c2.y + 140, c2.w - 28, 120), S::unavailable("lock", "нужно разрешение", "программе нельзя читать эту папку").size(Size::Inline).action("разрешить", a.clone()));
            cell(ui, c3);
            states::show(ui, R::new(c3.x, c3.y + 20, c3.w, 70), S::unavailable("gpu", "нет данных о видеокарте", "").size(Size::Compact));
            states::show(ui, R::new(c3.x, c3.y + 110, c3.w, 70), S::unavailable("bt", "выключен", "").size(Size::Compact));
        }
        "success" => {
            cell(ui, c1);
            states::show(ui, c1, S::success("сохранено", "настройки записаны"));
            cell(ui, c2);
            states::show(ui, R::new(c2.x + 14, c2.y, c2.w - 28, 120), S::success("готово", "скриншот скопирован").size(Size::Inline).action("открыть", a.clone()));
            states::show(ui, R::new(c2.x + 14, c2.y + 140, c2.w - 28, 120), S::success("всё обновлено", "").size(Size::Inline));
            cell(ui, c3);
            states::show(ui, R::new(c3.x, c3.y + 20, c3.w, 70), S::success("скопировано", "").size(Size::Compact));
            states::show(ui, R::new(c3.x, c3.y + 110, c3.w, 70), S::success("подключено", "наушники").size(Size::Compact));
        }
        "hint" => {
            let full = R::new(x, y0, w, h);
            cell(ui, full);
            states::hint_card(ui, R::new(x + 16, y0 + 12, w - 32, h - 24), "clipboard", "Win+V открывает буфер обмена", "здесь всё, что ты копировал; закрепи нужное, и оно останется", a.clone(), Some(("понятно", a.clone())));
        }
        "loading" => {
            cell(ui, c1);
            states::loading_state(ui, c1, "ищу рядом…");
            cell(ui, c2);
            states::skeleton(ui, R::new(c2.x + 14, c2.y + 14, c2.w - 28, h - 28), 5);
            cell(ui, c3);
            states::loading_state(ui, R::new(c3.x, c3.y, c3.w, 120), "проверяю…");
        }
        _ => {
            // danger: the card over a window that is still there, once with the safe button focused (the way it opens) and once with the red one
            for (i, (c, focus)) in [(c1, Focus::Safe), (R::new(c2.x, c2.y, c2.w + gap + c3.w, h), Focus::Danger)].into_iter().enumerate() {
                cell(ui, c);
                ui.cv.push_clip(c);
                states::skeleton(ui, R::new(c.x + 14, c.y + 14, c.w - 28, h - 28), 6);
                let q = if i == 0 {
                    Ask { icon: "trash", title: "удалить 12 записей?", consequence: "они пропадут насовсем: вернуть их будет нельзя", danger: "удалить", safe: "оставить" }
                } else {
                    Ask { icon: "power", title: "выключить компьютер?", consequence: "в открытых окнах есть несохранённое: оно пропадёт", danger: "выключить", safe: "не сейчас" }
                };
                states::confirm_overlay(ui, c, &q, focus, a.clone(), a.clone());
                ui.cv.pop_clip();
            }
        }
    }
    y0 + h + 22
}
