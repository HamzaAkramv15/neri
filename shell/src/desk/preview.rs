// Картинки режима «стол» для `neri-shell shot` (desk:titles, desk:titles-left, desk:titles-hover, desk:titles-hover-left, desk:snap):
// выдуманные окна под настоящими заголовками и подсказка прилипания над выдуманным столом. Живой код тут не нужен.

use super::{chrome, hint, snap};
use crate::app::{State, TITLE_H};
use crate::gfx::R;
use crate::ui::Ui;
use crate::widgetpanel::{round_fill, round_ring};

/// размер картинки
pub fn size(arg: &str) -> (i32, i32) {
    if arg.starts_with("icons") {
        (760, 430)
    } else if arg.starts_with("start") {
        // размер зависит от наполнения: считает `start_size` после `start_setup`
        (super::start::W + 2 * SW_MARGIN, 600)
    } else if arg.starts_with("tbhover") {
        let (w, h) = super::tbhover::size(3);
        (w + 2 * SW_MARGIN, h + 2 * SW_MARGIN)
    } else if arg.starts_with("switcher") {
        let (_, _, w, h) = super::switcher::layout(switcher_wins(arg).len(), 1280);
        (w + 2 * SW_MARGIN, h + 2 * SW_MARGIN)
    } else if arg.starts_with("flyout") {
        super::flyout::size(super::snap::layouts(false).len())
    } else if arg.starts_with("snap") {
        (760, 430)
    } else if arg.starts_with("taskbar-left") || arg.starts_with("taskbar-right") {
        (super::taskbar::TB_H, 360)
    } else if arg.starts_with("taskbar") {
        (1180, super::taskbar::TB_H)
    } else {
        (740, 284)
    }
}

/// прямоугольники двух виджетов-макетов на картинке `icons-widgets`
const ICON_WIDGETS: [(i32, i32, i32, i32); 2] = [(10, 10, 280, 150), (480, 220, 270, 200)];

/// значки для картинок `icons`, `icons-sel`, `icons-drag`, `icons-rename`, `icons-large`, `icons-small`, `icons-empty`, `icons-missing`
pub fn icons_setup(st: &mut State, arg: &str) {
    use super::icons::{Entry, Kind};
    let e = |name: &str, label: &str, kind: Kind, ext: &str, icon: &str, mtime: u64| Entry { name: name.into(), label: label.into(), path: std::path::PathBuf::from(name), kind, icon: icon.into(), mtime, ext: ext.into() };
    st.icons = super::icons::IconsState::default();
    if arg.contains("missing") {
        st.icons.missing = true;
    } else if !arg.contains("empty") {
        st.icons.entries = vec![
            e("Projects", "Projects", Kind::Dir, "", "folder", 9),
            e("Documents", "Documents", Kind::Dir, "", "folder", 8),
            e("report.pdf", "report.pdf", Kind::File, "pdf", "application-pdf", 7),
            e("photo.png", "photo.png", Kind::File, "png", "image-x-generic", 6),
            e("notes.txt", "A long file name that wraps to two lines.txt", Kind::File, "txt", "text-x-generic", 5),
            e("trailer.mkv", "trailer.mkv", Kind::File, "mkv", "video-x-generic", 4),
            e("backup.zip", "backup.zip", Kind::File, "zip", "package-x-generic", 3),
            e("firefox.desktop", "Firefox", Kind::App, "desktop", "firefox", 2),
        ];
    }
    if arg.contains("trash") {
        st.icons.entries.push(super::icons::trash_entry(false));
    }
    st.set.desk_icon_size = if arg.contains("large") { "large" } else if arg.contains("small") { "small" } else { "medium" }.into();
    st.set.desk_icon_sort = "name".into();
    if arg.contains("sel") {
        st.icons.sel = Some("photo.png".into());
    }
    if arg.contains("rename") {
        st.icons.sel = Some("report.pdf".into());
        let mut f = crate::ui::Field::default();
        f.set("report-2026.pdf");
        st.icons.rename = Some(("report.pdf".into(), f));
    }
    if arg.contains("widgets") {
        // два виджета на столе: значки обтекают их (в picture рисуются карточками ниже)
        st.icons.holes.insert(String::new(), ICON_WIDGETS.iter().map(|r| R::new(r.0, r.1, r.2, r.3)).collect());
    }
    if arg.contains("drag") {
        // «report.pdf» несут к пустому месту справа
        st.icons.sel = Some("report.pdf".into());
        st.icons.drag = Some(("report.pdf".into(), (60, 60), (420, 150)));
        st.set.desk_icon_sort = "manual".into();
    }
}

/// программы для картинки меню «пуск»: название, значок, id; закреплены первые восемь, недавними идут шесть
const START_APPS: &[(&str, &str)] = &[
    ("Files", "neri-files"),
    ("Terminal", "kitty"),
    ("Firefox", "firefox"),
    ("Telegram", "telegram"),
    ("Steam", "steam"),
    ("Image viewer", "neri-view"),
    ("Chromium", "chromium"),
    ("Calculator", "neri-calc"),
    ("Settings", "neri-settings"),
    ("System monitor", "neri-monitor"),
    ("Music", "neri-play"),
    ("Screenshot", "neri-shot"),
    ("Archive manager", "file-roller"),
    ("Blender", "blender"),
    ("Discord", "discord"),
    ("GIMP", "gimp"),
    ("Inkscape", "inkscape"),
    ("LibreOffice Writer", "libreoffice-writer"),
    ("Obsidian", "obsidian"),
    ("OBS Studio", "com.obsproject.Studio"),
    ("Visual Studio Code", "code"),
    ("VLC", "vlc"),
];

/// данные для картинок `start`, `start-all`, `start-search`, `start-empty`, `start-nav`: программы, закреплённые, недавние, вкладка, запрос; возвращает размер
pub fn start_setup(st: &mut State, arg: &str) -> (i32, i32) {
    // what their .desktop files would say, for the sections of the all-apps list
    let cats = |id: &str| -> Vec<String> {
        let c: &[&str] = match id {
            "kitty" | "neri-monitor" | "neri-settings" => &["System"],
            "firefox" | "chromium" | "telegram" | "discord" => &["Network"],
            "steam" => &["Game"],
            "neri-view" | "gimp" | "inkscape" | "blender" => &["Graphics"],
            "neri-play" | "vlc" | "com.obsproject.Studio" => &["AudioVideo"],
            "libreoffice-writer" => &["Office"],
            "code" => &["Development"],
            _ => &["Utility"],
        };
        c.iter().map(|s| s.to_string()).collect()
    };
    st.apps = START_APPS.iter().map(|(n, id)| neri_px::icons::App { id: (*id).into(), name: (*n).into(), icon: (*id).into(), categories: cats(id), ..Default::default() }).collect();
    st.set.desk_start_order = if arg.contains("cats") { "category" } else { "alpha" }.into();
    let empty = arg.contains("empty");
    st.set.dock_pins = if empty { vec![] } else { START_APPS.iter().take(8).map(|a| a.1.to_string()).collect() };
    st.start = super::start::StartState::default();
    if !empty {
        st.start.recent = [8, 12, 3, 17, 20, 10].iter().map(|i| START_APPS[*i].1.to_string()).collect();
    }
    st.start.all = arg.contains("all");
    if arg.contains("search") {
        st.start.field.set("ob");
        st.start.nav = true;
    }
    if arg.contains("nav") {
        st.start.nav = true;
        st.start.cur = 9;
    }
    st.popup = Some(crate::app::Popup { kind: "start", at: (String::new(), 0, 0), tb: true });
    let (w, h) = super::start::size(st);
    (w + 2 * SW_MARGIN, h + 12 + 2 * SW_MARGIN)
}

/// окна для картинки панели задач: пять окон, активное, свёрнутое и зовущее; `many` — двадцать
pub fn taskbar_setup(st: &mut State, arg: &str) {
    use crate::niri::Win;
    let apps = [("kitty", "~/projects/neri"), ("firefox", "niri wiki — Firefox"), ("org.kde.dolphin", "Documents"), ("mpv", "trailer.mkv"), ("telegram", "Telegram")];
    let n = if arg.contains("many") { 20 } else if arg.contains("group") { 9 } else { apps.len() };
    // правый край панели: сеть по Wi-Fi, батарея и пара значков в трее
    st.sys.online = true;
    st.sys.wifi = true;
    st.sys.bat = Some(crate::sys::Bat { pct: 64, ..Default::default() });
    st.tray = ["nm-applet", "steam"].iter().map(|id| crate::dbus::TrayItem { service: (*id).into(), bus: String::new(), path: String::new(), id: (*id).into(), title: (*id).into(), status: "Active".into(), icon: (*id).into(), file: None, pixmap: None, menu: String::new(), is_menu: false }).collect();
    // the bell with the unread count and the clipboard button (desk/place.rs)
    if arg.contains("tray") {
        crate::desk::place::put(&mut st.set, "notifications", "tray");
        crate::desk::place::put(&mut st.set, "clipboard", "tray");
    }
    // a count only on the bell picture: the state outlives the picture, and the next ones start from none
    st.notifs.unread = if arg.contains("tray") { 3 } else { 0 };
    // the dock's pinned apps stand in the taskbar: three pinned (two of them open) in front of the windows
    if arg.contains("pins") {
        st.set.dock = true;
        crate::desk::place::put(&mut st.set, "dock", "taskbar");
        st.set.dock_pins = vec!["kitty".into(), "firefox".into(), "steam".into(), "org.kde.dolphin".into()];
        st.apps = [("kitty", "Terminal"), ("firefox", "Firefox"), ("steam", "Steam"), ("org.kde.dolphin", "Files")].iter().map(|(id, n)| neri_px::icons::App { id: (*id).into(), name: (*n).into(), icon: (*id).into(), exec: (*id).into(), ..Default::default() }).collect();
    }
    // the clock and the status glyphs left on the bar
    if arg.contains("bare") {
        crate::desk::place::put(&mut st.set, "calendar", "bar");
        crate::desk::place::put(&mut st.set, "control", "bar");
    }
    st.niri.wins.clear();
    for i in 0..n {
        let (app, title) = apps[i % apps.len()];
        st.niri.wins.push(Win { id: i as u64 + 1, app_id: app.into(), title: title.into(), ws: Some(1), focused: i == 0, urgent: i == 4 && n == 5, floating: true, ..Default::default() });
    }
    if n == 5 {
        st.niri.hidden.push(4);
    }
}

/// поле вокруг плашки переключателя в картинке: видно размытие и тень
const SW_MARGIN: i32 = 28;

/// окна для картинки переключателя: шесть, у двух одна программа, одно свёрнуто; `many` — двадцать шесть (ряды прокручиваются), `one` — одно
fn switcher_wins(arg: &str) -> Vec<crate::niri::Win> {
    use crate::niri::Win;
    let apps = [("kitty", "~/projects/neri"), ("firefox", "niri wiki — Firefox"), ("org.kde.dolphin", "Documents"), ("mpv", "trailer.mkv"), ("telegram", "Telegram"), ("kitty", "cargo test")];
    let n = if arg.contains("many") { 26 } else if arg.contains("one") { 1 } else { apps.len() };
    (0..n)
        .map(|i| {
            let (app, title) = apps[i % apps.len()];
            Win { id: i as u64 + 1, app_id: app.into(), title: if i >= apps.len() { format!("{title} {}", i + 1) } else { title.into() }, ws: Some(1), focused: i == 0, urgent: i == 4, ts: 100.0 - i as f64, ..Default::default() }
        })
        .collect()
}

/// плашка переключателя: окна (или программы, `apps`), выбор на второй карточке; возвращает центр карточки для наведения (`hover`)
pub fn switcher_setup(st: &mut State, arg: &str) -> Option<(f64, f64)> {
    let wins = switcher_wins(arg);
    st.niri.wins = wins.clone();
    if arg.contains("one") {
        st.niri.hidden.clear();
    } else {
        st.niri.hidden.push(4);
    }
    let apps = arg.contains("apps");
    let items = super::switcher::build(&wins, &|w| st.niri.is_min(w), apps, None);
    let (cols, _, pw, _) = super::switcher::layout(items.len(), 1280);
    let mut sw = super::switcher::Sw { apps, scope: None, items, sel: 0, cols, first_row: 0, sid: 0 };
    sw.start(1);
    if arg.contains("many") {
        sw.go(17);
    }
    let hover = arg.contains("hover").then(|| {
        let c = super::switcher::card_rect(pw, cols, 0, 3);
        ((SW_MARGIN + c.x + c.w / 2) as f64, (SW_MARGIN + c.y + c.h / 2) as f64)
    });
    st.switcher = Some(sw);
    hover
}

/// где в картинке стоит кнопка закрытия (для наведения указателя)
pub fn close_centre(arg: &str) -> (f64, f64) {
    let left = arg.contains("left");
    let (bx, _, _) = chrome::layout(WIN_A.2, left, TITLE_H);
    let i = chrome::button_order(left).iter().position(|k| *k == "close").unwrap_or(2);
    ((WIN_A.0 + bx[i] + chrome::BTN_W / 2) as f64, (WIN_A.1 + TITLE_H / 2) as f64)
}

/// (x, y, ширина заголовка, высота тела) двух окон
const WIN_A: (i32, i32, i32, i32) = (28, 30, 440, 170);
const WIN_B: (i32, i32, i32, i32) = (250, 76, 450, 150);

fn window(ui: &mut Ui, st: &State, id: u64, (x, y, w, bh): (i32, i32, i32, i32)) {
    let tk = crate::orbitkit::tok(ui, st);
    let rad = tk.radii.lg;
    // тело окна: под полосой, нижние углы скруглены
    let th = chrome::title_h(&st.set);
    let body = R::new(x, y + th - rad, w, bh + rad);
    round_fill(ui, body, rad, tk.roles.background);
    round_ring(ui, body, rad, 1, tk.roles.border);
    // пара «строк содержимого»
    for i in 0..4 {
        let lw = [w * 6 / 10, w * 8 / 10, w * 45 / 100, w * 7 / 10][i as usize];
        round_fill(ui, R::new(x + 18, y + th + 20 + i * 22, lw - 36, 8), 4, tk.roles.text_sub.alpha(0.16));
    }
    // как у настоящей поверхности: всё, что ниже полосы, обрезано
    ui.cv.push_clip(R::new(x, y, w, th));
    ui.cv.ox += x;
    ui.cv.oy += y;
    crate::titles::draw(ui, st, id, w, th);
    ui.cv.ox -= x;
    ui.cv.oy -= y;
    ui.cv.pop_clip();
}

pub fn draw(ui: &mut Ui, st: &State, arg: &str, w: i32, h: i32) {
    let tk = crate::orbitkit::tok(ui, st);
    // стол: тёмный градиент, как у обоев по умолчанию
    for y in 0..h {
        let k = y as f32 / h as f32;
        ui.cv.fill(R::new(0, y, w, 1), tk.bg_crust.lerp(tk.bg_base, 0.2 + 0.8 * k));
    }
    if arg.starts_with("icons") {
        if arg.contains("widgets") {
            let tk = crate::orbitkit::tok(ui, st);
            for r in ICON_WIDGETS {
                let rc = R::new(r.0, r.1, r.2, r.3);
                crate::popkit::fill(ui, rc, tk.radii.lg, tk.roles.surface.alpha(0.9));
                crate::popkit::ring(ui, rc, tk.radii.lg, tk.roles.border);
            }
        }
        super::icons::draw(ui, st, "", w, h);
        return;
    }
    if arg.starts_with("start") {
        ui.cv.ox += SW_MARGIN;
        ui.cv.oy += SW_MARGIN;
        crate::popups::draw(ui, st, w - 2 * SW_MARGIN, h - 2 * SW_MARGIN);
        ui.cv.ox -= SW_MARGIN;
        ui.cv.oy -= SW_MARGIN;
        return;
    }
    if arg.starts_with("tbhover") {
        ui.cv.ox += SW_MARGIN;
        ui.cv.oy += SW_MARGIN;
        super::tbhover::draw(ui, st, w - 2 * SW_MARGIN, h - 2 * SW_MARGIN);
        ui.cv.ox -= SW_MARGIN;
        ui.cv.oy -= SW_MARGIN;
        return;
    }
    if arg.starts_with("switcher") {
        ui.cv.ox += SW_MARGIN;
        ui.cv.oy += SW_MARGIN;
        super::switcher::draw(ui, st, w - 2 * SW_MARGIN, h - 2 * SW_MARGIN);
        ui.cv.ox -= SW_MARGIN;
        ui.cv.oy -= SW_MARGIN;
        return;
    }
    if arg.starts_with("flyout") {
        super::flyout::draw(ui, st, w, h);
        return;
    }
    if arg.starts_with("taskbar") {
        // стол под панелью: тот же градиент, панель по общему рисунку
        super::taskbar::draw(ui, st, "", w, h);
        return;
    }
    if arg.starts_with("snap") {
        let area = R::new(0, 44, w, h - 44);
        round_fill(ui, R::new(8, 6, w - 16, 32), tk.radii.lg.min(16), tk.roles.surface.alpha(0.9));
        let z = snap::zone_rect(area, snap::Zone::TopRight, 8);
        ui.cv.ox += z.x;
        ui.cv.oy += z.y;
        hint::draw(ui, st, z.w, z.h);
        ui.cv.ox -= z.x;
        ui.cv.oy -= z.y;
        // окно, которое тащат: заголовок у правого верхнего угла
        window(ui, st, 1, (w - 330, 70, 300, 130));
        return;
    }
    window(ui, st, 2, WIN_B);
    window(ui, st, 1, WIN_A);
}
