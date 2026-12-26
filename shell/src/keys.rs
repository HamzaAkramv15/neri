// Клавиши: все сочетания niri и шелла. Шелл — их хозяин: таблица по умолчанию здесь,
// переопределения — в настройках (`binds`: id → "Mod+X", "" — выключено) и свои команды
// (`customBinds`), итог пишется в ~/.config/neri/niri/binds.kdl. Руками поверх — свой config.kdl niri:
// он подключён позже, его сочетания перекрывают наши.
//
// i18n: inline pairs — у каждого бинда русское и английское название рядом.
//
// Вкладка «клавиши»: щелчок по сочетанию — запись (niri на это время отдаёт все клавиши
// шеллу через keyboard-shortcuts-inhibit), Backspace — снять, Esc — отмена.

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use serde::{Deserialize, Serialize};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym, Modifiers};

#[derive(PartialEq, Debug)]
pub struct Bind {
    pub id: &'static str,
    pub cat: &'static str,
    pub key: &'static str,
    /// флаги niri перед действием: repeat=false, allow-when-locked=true…
    pub opts: &'static str,
    pub act: &'static str,
    pub ru: &'static str,
    pub en: &'static str,
    /// показывать в подсказке niri (Mod+Shift+/)
    pub overlay: bool,
}

const fn b(id: &'static str, cat: &'static str, key: &'static str, opts: &'static str, act: &'static str, (ru, en): (&'static str, &'static str), overlay: bool) -> Bind {
    Bind { id, cat, key, opts, act, ru, en, overlay }
}

const NR: &str = "repeat=false";
const LK: &str = "allow-when-locked=true";

pub const CATS: &[(&str, &str, &str)] = &[
    ("shell", "оболочка", "shell"),
    ("windows", "окна", "windows"),
    ("focus", "фокус", "focus"),
    ("move", "перемещение", "moving"),
    ("ws", "столы", "workspaces"),
    ("dock", "док", "dock"),
    ("shots", "скриншоты", "screenshots"),
    ("media", "система", "media, system"),
    ("custom", "свои", "custom"),
    ("layout", "раскладка", "layout"),
];

/// сочетания переключения раскладки (опции xkb); Super+Space занят меню программ
pub const SWITCHES: &[(&str, &str)] = &[
    ("grp:alt_shift_toggle", "Alt+Shift"),
    ("grp:ctrl_shift_toggle", "Ctrl+Shift"),
    ("grp:caps_toggle", "Caps Lock"),
    ("grp:alt_space_toggle", "Alt+Space"),
    ("", "нет"),
];

/// раскладка и вариант из настроек клавиатуры самой системы (то, что ставят localectl, установщик
/// дистрибутива или GNOME): «us,ara» и «,». Формат /etc/vconsole.conf (XKBLAYOUT=us,ara) или
/// /etc/X11/xorg.conf.d/00-keyboard.conf (Option "XkbLayout" "us,ara")
pub fn parse_xkb(text: &str) -> Option<(String, String)> {
    let grab = |keys: [&str; 2]| -> Option<String> {
        text.lines().find_map(|l| {
            let l = l.trim();
            if let Some(v) = l.strip_prefix(keys[0]).and_then(|r| r.strip_prefix('=')) {
                return Some(v.trim().trim_matches('"').to_string());
            }
            let mut q = l.split('"').filter(|p| !p.trim().is_empty());
            (q.next()?.trim() == "Option" && q.next()? == keys[1]).then(|| q.next().unwrap_or("").to_string())
        })
    };
    let clean = |s: String, extra: &str| s.chars().filter(|c| c.is_ascii_alphanumeric() || extra.contains(*c)).collect::<String>();
    let layout = clean(grab(["XKBLAYOUT", "XkbLayout"])?, "_-(),");
    let variant = clean(grab(["XKBVARIANT", "XkbVariant"]).unwrap_or_default(), "_-,");
    (!layout.trim_matches(',').is_empty()).then_some((layout, variant))
}

fn system_xkb() -> Option<(String, String)> {
    if std::env::var_os("NERI_FROZEN_NOW").is_some() {
        return None; // pictures do not depend on the keyboard layout of the machine
    }
    ["/etc/vconsole.conf", "/etc/X11/xorg.conf.d/00-keyboard.conf"].iter().find_map(|p| parse_xkb(&std::fs::read_to_string(p).ok()?))
}

/// раскладки по языкам системы: LANG и все LC_* (из окружения и /etc/locale.conf). Английский —
/// us (en_GB — gb), любой другой язык добавляет свою; нелатинские идут после us, чтобы сочетания
/// и пароли набирались. Американец получит «us», русский — «us,ru», немец — «de»
pub fn auto_layout() -> String {
    // клавиатура, которую настроила система: arabic-ноутбук с «us,ara» получит обе раскладки, а не
    // одну «us» по английскому LANG
    if let Some((layout, _)) = system_xkb() {
        return layout;
    }
    let mut locs: Vec<String> = ["LC_ALL", "LANG", "LC_MESSAGES", "LC_TIME", "LC_ADDRESS", "LC_NAME", "LC_TELEPHONE", "LC_MONETARY", "LC_PAPER", "LC_MEASUREMENT", "LC_NUMERIC"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .collect();
    if let Ok(t) = std::fs::read_to_string("/etc/locale.conf") {
        locs.extend(t.lines().filter_map(|l| l.split_once('=')).map(|(_, v)| v.trim().trim_matches('"').to_string()));
    }
    let mut out: Vec<&str> = vec![];
    for l in &locs {
        let base = l.split(['.', '@']).next().unwrap_or("");
        let (lang, cc) = base.split_once('_').unwrap_or((base, ""));
        let lay = match (lang, cc) {
            ("" | "C" | "POSIX", _) => continue,
            ("en", "GB") => "gb",
            ("en", _) | ("nl", _) | ("zh", _) | ("vi", _) | ("id", _) | ("ms", _) => "us",
            ("de", "CH") | ("fr", "CH") => "ch",
            ("fr", "CA") => "ca",
            ("fr", "BE") => "be",
            ("pt", "BR") => "br",
            ("es", "ES") | ("es", "") => "es",
            ("es", _) => "latam",
            ("uk", _) => "ua",
            ("be", _) => "by",
            ("kk", _) => "kz",
            ("sr", _) => "rs",
            ("el", _) => "gr",
            ("he", _) => "il",
            ("ar", _) => "ara",
            ("fa", _) => "ir",
            ("hi", _) => "in",
            ("ka", _) => "ge",
            ("hy", _) => "am",
            ("cs", _) => "cz",
            ("sl", _) => "si",
            ("sv", _) => "se",
            ("da", _) => "dk",
            ("nb" | "nn" | "no", _) => "no",
            ("et", _) => "ee",
            ("ja", _) => "jp",
            ("ko", _) => "kr",
            ("ru" | "de" | "fr" | "it" | "pt" | "pl" | "sk" | "hr" | "hu" | "ro" | "fi" | "lv" | "lt" | "tr" | "bg" | "th", _) => lang,
            _ => continue,
        };
        if !out.contains(&lay) {
            out.push(lay);
        }
    }
    const NON_LATIN: &[&str] = &["ru", "ua", "by", "kz", "bg", "rs", "gr", "il", "ara", "ir", "in", "th", "ge", "am", "jp", "kr"];
    if out.iter().any(|l| NON_LATIN.contains(l)) && !out.iter().any(|l| !NON_LATIN.contains(l)) {
        out.insert(0, "us");
    }
    // латинская раскладка — первой (по ней набираются пароли и сочетания)
    out.sort_by_key(|l| NON_LATIN.contains(l));
    if out.is_empty() {
        "us".into()
    } else {
        out.join(",")
    }
}

/// варианты раскладок («,» — у всех основной): свои раскладки — без вариантов, системные — как в системе
pub fn variants(set: &crate::config::Settings) -> String {
    if !layouts_own(set).is_empty() {
        return String::new();
    }
    let v = system_xkb().map(|(_, v)| v).unwrap_or_default();
    if v.trim_matches(',').is_empty() {
        String::new()
    } else {
        v
    }
}

fn layouts_own(set: &crate::config::Settings) -> String {
    let own: String = set.kb_layout.chars().filter(|c| c.is_ascii_alphanumeric() || "_-(),".contains(*c)).collect();
    own.split(',').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(",")
}

/// раскладки, которые уйдут в niri: своё значение (только буквы, цифры, _ - ( ) и запятые) или авто
pub fn layouts(set: &crate::config::Settings) -> String {
    let own: String = set.kb_layout.chars().filter(|c| c.is_ascii_alphanumeric() || "_-(),".contains(*c)).collect();
    let own = own.split(',').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(",");
    if own.is_empty() {
        auto_layout()
    } else {
        own
    }
}

#[rustfmt::skip]
pub const BINDS: &[Bind] = &[
    b("dock-1", "dock", "Mod+Alt+1", NR, r#"spawn "neri-shell" "msg" "dock 1";"#, ("программа 1 из дока: открыть или показать", "Dock app 1: open or show"), false),
    b("dock-2", "dock", "Mod+Alt+2", NR, r#"spawn "neri-shell" "msg" "dock 2";"#, ("программа 2 из дока: открыть или показать", "Dock app 2: open or show"), false),
    b("dock-3", "dock", "Mod+Alt+3", NR, r#"spawn "neri-shell" "msg" "dock 3";"#, ("программа 3 из дока: открыть или показать", "Dock app 3: open or show"), false),
    b("dock-4", "dock", "Mod+Alt+4", NR, r#"spawn "neri-shell" "msg" "dock 4";"#, ("программа 4 из дока: открыть или показать", "Dock app 4: open or show"), false),
    b("dock-5", "dock", "Mod+Alt+5", NR, r#"spawn "neri-shell" "msg" "dock 5";"#, ("программа 5 из дока: открыть или показать", "Dock app 5: open or show"), false),
    b("dock-6", "dock", "Mod+Alt+6", NR, r#"spawn "neri-shell" "msg" "dock 6";"#, ("программа 6 из дока: открыть или показать", "Dock app 6: open or show"), false),
    b("dock-7", "dock", "Mod+Alt+7", NR, r#"spawn "neri-shell" "msg" "dock 7";"#, ("программа 7 из дока: открыть или показать", "Dock app 7: open or show"), false),
    b("dock-8", "dock", "Mod+Alt+8", NR, r#"spawn "neri-shell" "msg" "dock 8";"#, ("программа 8 из дока: открыть или показать", "Dock app 8: open or show"), false),
    b("dock-9", "dock", "Mod+Alt+9", NR, r#"spawn "neri-shell" "msg" "dock 9";"#, ("программа 9 из дока: открыть или показать", "Dock app 9: open or show"), false),
    b("terminal", "shell", "Mod+T", "", r#"spawn "kitty";"#, ("терминал", "Terminal"), true),
    b("launcher", "shell", "Mod+Space", NR, r#"spawn "neri-shell" "msg" "launcher";"#, ("меню программ", "App launcher"), true),
    b("launcher-2", "shell", "Mod+D", NR, r#"spawn "neri-shell" "msg" "launcher";"#, ("меню программ (второе)", "App launcher (second)"), false),
    // без neri-files — файловый менеджер по умолчанию (kdl подменяет действие)
    b("files", "shell", "Mod+E", "", r#"spawn "neri-files";"#, ("файлы", "Files"), true),
    b("clipboard", "shell", "Mod+V", NR, r#"spawn "neri-shell" "msg" "clipboard";"#, ("буфер обмена", "Clipboard"), true),
    b("settings", "shell", "Mod+S", NR, r#"spawn "neri-shell" "msg" "settings";"#, ("настройки шелла", "Shell settings"), true),
    // без клавиши по умолчанию: назначается в настройках → клавиши, ничьё сочетание не занимает
    b("walls", "shell", "", NR, r#"spawn "neri-shell" "msg" "walls";"#, ("выбор обоев", "Wallpaper picker"), true),
    b("lock", "shell", "Mod+Escape", "repeat=false allow-when-locked=false", r#"spawn "neri-shell" "msg" "lock";"#, ("заблокировать", "Lock screen"), true),
    b("power", "shell", "Mod+Shift+E", NR, r#"spawn "neri-shell" "msg" "power";"#, ("меню питания", "Power menu"), true),
    b("power-2", "shell", "Ctrl+Alt+Delete", NR, r#"spawn "neri-shell" "msg" "power";"#, ("меню питания (второе)", "Power menu (second)"), false),
    b("notif-dismiss", "shell", "Mod+Backspace", NR, r#"spawn "neri-shell" "msg" "notif" "dismiss";"#, ("убрать уведомление", "Dismiss notification"), true),
    b("notif-open", "shell", "Mod+Alt+N", NR, r#"spawn "neri-shell" "msg" "notif" "open";"#, ("открыть уведомление", "Open notification"), true),
    b("notif-snooze", "shell", "", NR, r#"spawn "neri-shell" "msg" "notif" "snooze";"#, ("отложить уведомление на 10 минут", "Snooze notification for 10 minutes"), true),
    b("notif-clear", "shell", "Mod+Shift+Backspace", NR, r#"spawn "neri-shell" "msg" "notif" "clear";"#, ("очистить уведомления", "Clear notifications"), true),
    b("undo", "shell", "Mod+Z", NR, r#"spawn "neri-shell" "msg" "undo";"#, ("отменить изменение стола", "Undo desktop change"), true),
    b("displays", "shell", "Mod+P", NR, r#"spawn "neri-shell" "msg" "displays";"#, ("режимы экранов", "Display modes"), true),
    b("bar", "shell", "Mod+B", NR, r#"spawn "neri-shell" "msg" "bar";"#, ("спрятать бар", "Toggle bar"), true),
    b("stacking", "shell", "Mod+Shift+Space", NR, r#"spawn "neri-shell" "msg" "stacking";"#, ("режим: стол / лента", "Mode: desk / tiling"), true),
    b("tb-next", "windows", "Mod+Alt+Right", "", r#"spawn "neri-shell" "msg" "tbwalk" "next";"#, ("панель задач: следующее окно", "Taskbar: next window"), false),
    b("tb-prev", "windows", "Mod+Alt+Left", "", r#"spawn "neri-shell" "msg" "tbwalk" "prev";"#, ("панель задач: прошлое окно", "Taskbar: previous window"), false),
    b("start", "windows", "Mod+Alt+Space", NR, r#"spawn "neri-shell" "msg" "start";"#, ("меню «пуск»", "Start menu"), false),
    b("deskmode", "shell", "Mod+Shift+D", "", r#"spawn "neri-shell" "msg" "deskmode";"#, ("этот стол: стол / лента", "This workspace: desk / tiling"), false),
    b("minimize", "shell", "Mod+N", NR, r#"spawn "neri-shell" "msg" "minimize";"#, ("свернуть окно", "Minimize window"), true),
    b("restore", "shell", "Mod+Shift+N", NR, r#"spawn "neri-shell" "msg" "restore";"#, ("вернуть свёрнутое", "Restore last minimized"), true),
    b("overview", "shell", "Mod+Tab", NR, "toggle-overview;", ("обзор столов", "Overview"), true),
    b("cheat", "shell", "Mod+F1", NR, r#"spawn "neri-shell" "msg" "cheat";"#, ("шпаргалка по клавишам", "Key cheat sheet"), true),
    b("colour", "shell", "Mod+Shift+C", NR, r#"spawn "neri-shell" "msg" "colour";"#, ("выбор цвета", "Colour picker"), true),
    b("hotkeys", "shell", "Mod+Shift+Slash", "", "show-hotkey-overlay;", ("подсказка клавиш", "Show hotkeys"), false),

    b("close", "windows", "Mod+Q", NR, "close-window;", ("закрыть окно", "Close window"), true),
    b("close-2", "windows", "Alt+F4", NR, "close-window;", ("закрыть окно (второе)", "Close window (second)"), false),
    b("maximize", "windows", "Mod+F", "", "maximize-column;", ("развернуть колонку", "Maximize column"), true),
    b("fullscreen", "windows", "Mod+Shift+F", "", "fullscreen-window;", ("на весь экран", "Fullscreen"), true),
    b("windowed-fs", "windows", "Mod+Ctrl+F", "", "toggle-windowed-fullscreen;", ("полноэкранное в окне", "Windowed fullscreen"), false),
    b("float", "windows", "Mod+G", "", "toggle-window-floating;", ("плавающее / в ленте", "Toggle floating"), true),
    b("float-focus", "windows", "Mod+Shift+T", "", "switch-focus-between-floating-and-tiling;", ("фокус: плавающие / лента", "Focus floating / tiling"), false),
    b("tabbed", "windows", "Mod+W", "", "toggle-column-tabbed-display;", ("колонка вкладками", "Tabbed column"), false),
    b("center", "windows", "Mod+C", "", "center-column;", ("колонку в центр", "Center column"), false),
    b("width-preset", "windows", "Mod+R", "", "switch-preset-column-width;", ("ширина: следующая", "Next column width"), false),
    b("height-preset", "windows", "Mod+Shift+R", "", "switch-preset-window-height;", ("высота: следующая", "Next window height"), false),
    b("height-reset", "windows", "Mod+Ctrl+R", "", "reset-window-height;", ("высота: сбросить", "Reset window height"), false),
    b("width-less", "windows", "Mod+Minus", "", r#"set-column-width "-10%";"#, ("уже на 10%", "Narrower by 10%"), false),
    b("width-more", "windows", "Mod+Equal", "", r#"set-column-width "+10%";"#, ("шире на 10%", "Wider by 10%"), false),
    b("height-less", "windows", "Mod+Shift+Minus", "", r#"set-window-height "-10%";"#, ("ниже на 10%", "Shorter by 10%"), false),
    b("height-more", "windows", "Mod+Shift+Equal", "", r#"set-window-height "+10%";"#, ("выше на 10%", "Taller by 10%"), false),
    b("consume-left", "windows", "Mod+BracketLeft", "", "consume-or-expel-window-left;", ("в колонку слева / из неё", "Into / out of the left column"), false),
    b("consume-right", "windows", "Mod+BracketRight", "", "consume-or-expel-window-right;", ("в колонку справа / из неё", "Into / out of the right column"), false),
    b("consume", "windows", "Mod+Comma", "", "consume-window-into-column;", ("забрать окно в колонку", "Consume window into column"), false),
    b("expel", "windows", "Mod+Period", "", "expel-window-from-column;", ("вынуть окно из колонки", "Expel window from column"), false),

    b("focus-left", "focus", "Mod+Left", "", "focus-column-left;", ("колонка слева", "Column on the left"), false),
    b("focus-right", "focus", "Mod+Right", "", "focus-column-right;", ("колонка справа", "Column on the right"), false),
    b("focus-up", "focus", "Mod+Up", "", "focus-window-or-workspace-up;", ("окно / стол выше", "Window / workspace above"), false),
    b("focus-down", "focus", "Mod+Down", "", "focus-window-or-workspace-down;", ("окно / стол ниже", "Window / workspace below"), false),
    b("focus-left-2", "focus", "Mod+H", "", "focus-column-left;", ("колонка слева (vim)", "Column on the left (vim)"), false),
    b("focus-right-2", "focus", "Mod+L", "", "focus-column-right;", ("колонка справа (vim)", "Column on the right (vim)"), false),
    b("focus-up-2", "focus", "Mod+K", "", "focus-window-or-workspace-up;", ("окно / стол выше (vim)", "Window / workspace above (vim)"), false),
    b("focus-down-2", "focus", "Mod+J", "", "focus-window-or-workspace-down;", ("окно / стол ниже (vim)", "Window / workspace below (vim)"), false),
    b("focus-first", "focus", "Mod+Home", "", "focus-column-first;", ("первая колонка", "First column"), false),
    b("focus-last", "focus", "Mod+End", "", "focus-column-last;", ("последняя колонка", "Last column"), false),
    b("wheel-right", "focus", "Mod+Shift+WheelScrollDown", "", "focus-column-right;", ("колёсико: колонка справа", "Wheel: column on the right"), false),
    b("wheel-left", "focus", "Mod+Shift+WheelScrollUp", "", "focus-column-left;", ("колёсико: колонка слева", "Wheel: column on the left"), false),

    b("move-left", "move", "Mod+Ctrl+Left", "", "move-column-left;", ("колонку влево", "Move column left"), false),
    b("move-right", "move", "Mod+Ctrl+Right", "", "move-column-right;", ("колонку вправо", "Move column right"), false),
    b("move-up", "move", "Mod+Ctrl+Up", "", "move-window-up-or-to-workspace-up;", ("окно выше / на стол выше", "Window up / to workspace above"), false),
    b("move-down", "move", "Mod+Ctrl+Down", "", "move-window-down-or-to-workspace-down;", ("окно ниже / на стол ниже", "Window down / to workspace below"), false),
    b("move-left-2", "move", "Mod+Ctrl+H", "", "move-column-left;", ("колонку влево (vim)", "Move column left (vim)"), false),
    b("move-right-2", "move", "Mod+Ctrl+L", "", "move-column-right;", ("колонку вправо (vim)", "Move column right (vim)"), false),
    b("move-up-2", "move", "Mod+Ctrl+K", "", "move-window-up-or-to-workspace-up;", ("окно выше (vim)", "Window up (vim)"), false),
    b("move-down-2", "move", "Mod+Ctrl+J", "", "move-window-down-or-to-workspace-down;", ("окно ниже (vim)", "Window down (vim)"), false),

    b("ws-1", "ws", "Mod+1", "", "focus-workspace 1;", ("стол 1", "Workspace 1"), false),
    b("ws-2", "ws", "Mod+2", "", "focus-workspace 2;", ("стол 2", "Workspace 2"), false),
    b("ws-3", "ws", "Mod+3", "", "focus-workspace 3;", ("стол 3", "Workspace 3"), false),
    b("ws-4", "ws", "Mod+4", "", "focus-workspace 4;", ("стол 4", "Workspace 4"), false),
    b("ws-5", "ws", "Mod+5", "", "focus-workspace 5;", ("стол 5", "Workspace 5"), false),
    b("ws-6", "ws", "Mod+6", "", "focus-workspace 6;", ("стол 6", "Workspace 6"), false),
    b("ws-7", "ws", "Mod+7", "", "focus-workspace 7;", ("стол 7", "Workspace 7"), false),
    b("ws-8", "ws", "Mod+8", "", "focus-workspace 8;", ("стол 8", "Workspace 8"), false),
    b("ws-9", "ws", "Mod+9", "", "focus-workspace 9;", ("стол 9", "Workspace 9"), false),
    b("to-ws-1", "ws", "Mod+Shift+1", "", "move-column-to-workspace 1;", ("колонку на стол 1", "Column to workspace 1"), false),
    b("to-ws-2", "ws", "Mod+Shift+2", "", "move-column-to-workspace 2;", ("колонку на стол 2", "Column to workspace 2"), false),
    b("to-ws-3", "ws", "Mod+Shift+3", "", "move-column-to-workspace 3;", ("колонку на стол 3", "Column to workspace 3"), false),
    b("to-ws-4", "ws", "Mod+Shift+4", "", "move-column-to-workspace 4;", ("колонку на стол 4", "Column to workspace 4"), false),
    b("to-ws-5", "ws", "Mod+Shift+5", "", "move-column-to-workspace 5;", ("колонку на стол 5", "Column to workspace 5"), false),
    b("to-ws-6", "ws", "Mod+Shift+6", "", "move-column-to-workspace 6;", ("колонку на стол 6", "Column to workspace 6"), false),
    b("to-ws-7", "ws", "Mod+Shift+7", "", "move-column-to-workspace 7;", ("колонку на стол 7", "Column to workspace 7"), false),
    b("to-ws-8", "ws", "Mod+Shift+8", "", "move-column-to-workspace 8;", ("колонку на стол 8", "Column to workspace 8"), false),
    b("to-ws-9", "ws", "Mod+Shift+9", "", "move-column-to-workspace 9;", ("колонку на стол 9", "Column to workspace 9"), false),
    b("ws-up", "ws", "Mod+Page_Up", "", "focus-workspace-up;", ("стол выше", "Workspace above"), false),
    b("ws-down", "ws", "Mod+Page_Down", "", "focus-workspace-down;", ("стол ниже", "Workspace below"), false),
    b("to-ws-up", "ws", "Mod+Shift+Page_Up", "", "move-column-to-workspace-up;", ("колонку на стол выше", "Column to workspace above"), false),
    b("to-ws-down", "ws", "Mod+Shift+Page_Down", "", "move-column-to-workspace-down;", ("колонку на стол ниже", "Column to workspace below"), false),
    b("wheel-ws-down", "ws", "Mod+WheelScrollDown", "cooldown-ms=150", "focus-workspace-down;", ("колёсико: стол ниже", "Wheel: workspace below"), false),
    b("wheel-ws-up", "ws", "Mod+WheelScrollUp", "cooldown-ms=150", "focus-workspace-up;", ("колёсико: стол выше", "Wheel: workspace above"), false),

    b("curtain", "shots", "Mod+Shift+H", NR, r#"spawn "neri-shell" "msg" "curtain";"#, ("скрыть экран в трансляции", "Hide the screen from streams"), true),
    b("shot", "shots", "Print", NR, r#"spawn "neri-shell" "msg" "screenshot";"#, ("скриншот", "Screenshot"), true),
    b("shot-2", "shots", "Mod+Shift+S", NR, r#"spawn "neri-shell" "msg" "screenshot";"#, ("скриншот (второе)", "Screenshot (second)"), false),
    b("shot-screen", "shots", "Ctrl+Print", NR, r#"spawn "neri-shell" "msg" "screenshot" "screen";"#, ("скриншот монитора", "Screenshot: monitor"), true),
    b("colorpick", "shots", "Mod+Slash", NR, r#"spawn "neri-shell" "msg" "screenshot" "pick";"#, ("пипетка: цвет с экрана", "Colour picker: take a colour from the screen"), true),
    b("shot-record", "shots", "Shift+Print", NR, r#"spawn "neri-shell" "msg" "screenshot" "record";"#, ("запись экрана (повторно — стоп)", "Record the screen (again to stop)"), true),
    b("replay-save", "shots", "Mod+Alt+R", NR, r#"spawn "neri-game" "record" "save";"#, ("мгновенный повтор: сохранить последние секунды", "Instant replay: save the last seconds"), true),
    b("replay-toggle", "shots", "Mod+Alt+Shift+R", NR, r#"spawn "neri-game" "record" "toggle";"#, ("мгновенный повтор: включить / выключить", "Instant replay: start / stop"), true),
    b("shot-window", "shots", "Alt+Print", NR, r#"spawn "neri-shell" "msg" "screenshot" "window";"#, ("скриншот окна", "Screenshot: window"), true),

    b("vol-up", "media", "XF86AudioRaiseVolume", LK, r#"spawn-sh "wpctl set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 5%+";"#, ("громче", "Volume up"), false),
    b("vol-down", "media", "XF86AudioLowerVolume", LK, r#"spawn-sh "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-";"#, ("тише", "Volume down"), false),
    b("mute", "media", "XF86AudioMute", LK, r#"spawn-sh "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle";"#, ("без звука", "Mute"), false),
    b("mic-mute", "media", "XF86AudioMicMute", LK, r#"spawn-sh "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle";"#, ("микрофон выкл / вкл", "Mute microphone"), false),
    b("play", "media", "XF86AudioPlay", LK, r#"spawn-sh "neri-shell msg media play-pause || playerctl play-pause";"#, ("пауза / играть", "Play / pause"), false),
    b("next", "media", "XF86AudioNext", LK, r#"spawn-sh "neri-shell msg media next || playerctl next";"#, ("следующий трек", "Next track"), false),
    b("prev", "media", "XF86AudioPrev", LK, r#"spawn-sh "neri-shell msg media previous || playerctl previous";"#, ("предыдущий трек", "Previous track"), false),
    b("bright-up", "media", "XF86MonBrightnessUp", LK, r#"spawn "brightnessctl" "set" "5%+";"#, ("ярче", "Brightness up"), false),
    b("bright-down", "media", "XF86MonBrightnessDown", LK, r#"spawn "brightnessctl" "set" "5%-";"#, ("темнее", "Brightness down"), false),
    b("monitors-off", "media", "Mod+Shift+P", "", "power-off-monitors;", ("погасить мониторы", "Power off monitors"), false),
    b("inhibit", "media", "Mod+Ctrl+Escape", "allow-inhibiting=false", "toggle-keyboard-shortcuts-inhibit;", ("отдать все клавиши окну", "Pass all keys to the window"), false),
    b("quit", "media", "Mod+Shift+Ctrl+Q", "", "quit;", ("выйти из niri", "Quit niri"), false),
];

/// своя команда на сочетание: spawn-sh
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Custom {
    pub key: String,
    /// a name the person gave to a custom command (shown instead of the command line); empty: the command itself
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// the command of a custom command shortcut; for an application shortcut the application's name (shown as "Launch NAME")
    pub cmd: String,
    /// desktop id of the application (an application shortcut): empty for a custom command. The shortcut launches the entry itself, so it keeps
    /// working when the command line behind it changes (a Flatpak, an update) and it never shows a command to the person
    #[serde(skip_serializing_if = "String::is_empty")]
    pub app: String,
    /// one of the application's own desktop actions (new window, private window); empty: launch the application
    #[serde(skip_serializing_if = "String::is_empty")]
    pub action: String,
}

/// состояние вкладки: категория, прокрутка, запись сочетания, поле новой команды
#[derive(Default)]
pub struct KeysUi {
    pub cat: &'static str,
    pub scroll: i32,
    /// что сейчас записываем: id бинда, "custom:N" или "new" (новая своя команда)
    pub capture: Option<String>,
    /// снятое из-за конфликта — показать, с чего
    pub note: String,
    pub new_key: String,
    pub cmd: crate::ui::Field,
    /// поле раскладок (раздел «раскладка»)
    pub lay: crate::ui::Field,
    /// поиск по сочетаниям: по названию, самому сочетанию и номеру; пока в нём есть текст — список по всем разделам
    pub q: crate::ui::Field,
    /// "Add application": the launcher is open to pick one
    pub pick_app: bool,
    /// a key that is taken: (the key, the id being recorded): pressing the same key again replaces the other binding
    pub pending: Option<(String, String)>,
    /// the grouped view: the groups that are folded
    pub folded: Vec<&'static str>,
    /// the "add a custom command" form is open (name, command, keys)
    pub add_cmd: bool,
    pub name: crate::ui::Field,
}

/// строка подходит под запрос: каждое слово есть в названии (на языке интерфейса и по-английски), в сочетании или в номере
pub fn key_matches(b: &Bind, key: &str, q: &str) -> bool {
    let hay = crate::searchfold::fold(&format!("{} {} {} {} {}", crate::i18n::tr(b.ru), b.en, key, shown(key), b.id));
    q.split_whitespace().all(|w| hay.contains(&crate::searchfold::fold(w)))
}

/// a key combination as people read it: niri's `Mod` token is the Super key (the config keeps `Mod`)
pub fn show(key: &str) -> String {
    key.split('+').map(|p| if p.eq_ignore_ascii_case("mod") { "Super" } else { p }).collect::<Vec<_>>().join("+")
}

pub fn title_of(b: &Bind) -> &'static str {
    crate::i18n::select(b.ru, b.en)
}

/// текущее сочетание бинда: переопределение или по умолчанию
pub fn key_of(set: &crate::config::Settings, b: &Bind) -> String {
    set.binds.get(b.id).cloned().unwrap_or_else(|| b.key.to_string())
}

/// сочетание годится в KDL как есть: только буквы, цифры, «+» и «_» (Mod+Shift+Return,
/// XF86AudioRaiseVolume). Из файла настроек или чужого импорта может прийти что угодно — с
/// кавычками и скобками строка дописала бы в binds свои команды
/// the second key of an action (empty: none)
pub fn alt_of(set: &crate::config::Settings, b: &Bind) -> String {
    set.binds_alt.get(b.id).cloned().unwrap_or_default()
}

/// a desktop id or an action name that goes into a command line: letters, digits, dot, underscore, dash; at most 200 characters
pub fn ident_ok(s: &str) -> bool {
    s.len() <= 200 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

pub fn key_ok(k: &str) -> bool {
    !k.is_empty() && k.len() <= 64 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '_') && !k.starts_with('+') && !k.ends_with('+')
}

/// строка KDL: кавычки и обратная косая экранируются, переводы строк — \n (в строке KDL 2 их
/// быть не может: команда со строкой из правленого руками JSON сломала бы весь конфиг niri)
pub fn kdl_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// binds.kdl целиком
pub fn kdl(set: &crate::config::Settings) -> String {
    let mut l = vec![
        "// neri: keybindings and keyboard layouts, written by the shell (settings → keys). Rewritten on every change:".to_string(),
        "// add your own in your niri config.kdl, after neri's include line: its keys win.".to_string(),
        "binds {".to_string(),
    ];
    let mut used: Vec<String> = vec![];
    for b in BINDS {
        let key = key_of(set, b);
        if !key_ok(&key) || used.iter().any(|u| same_key(u, &key)) {
            continue;
        }
        used.push(key.clone());
        // the alternate key is the same action under a second key (skipped when it is invalid or someone else has it)
        let alt = alt_of(set, b);
        let alt = (!alt.is_empty() && key_ok(&alt) && !used.iter().any(|u| same_key(u, &alt))).then_some(alt);
        if let Some(a) = &alt {
            used.push(a.clone());
        }
        let mut line = format!("    {key}");
        if !b.opts.is_empty() {
            line += &format!(" {}", b.opts);
        }
        // на «столе» все окна плавают, а maximize-column их не трогает: там Mod+F разворачивает
        // само окно до краёв (niri ≥ 25.11; ниже 26.04 neri не ставится)
        let desk_max = set.stacking && b.id == "maximize";
        // Super+стрелки ставят окно в зону на любом столе режима «стол»; на столе-ленте шелл сам пошлёт фокус (desk/hint.rs snap_key)
        let snap_binds = set.stacking || crate::desk::modes::Modes::load().any_desk();
        if b.overlay {
            let title = if desk_max { crate::tf!("развернуть окно", "Maximize window", "Maximizar janela") } else { title_of(b).to_string() };
            line += &format!(" hotkey-overlay-title={}", kdl_str(&title));
        }
        // neri-files не выбран при установке: домашняя папка в файловом менеджере по умолчанию
        let act = match b.id {
            _ if desk_max => "maximize-window-to-edges;",
            // «стол» с прилипанием: Mod+стрелки ставят окно на половину, четверть или во весь экран (Mod+H/J/K/L двигают фокус, как раньше)
            "focus-left" if snap_binds && set.desk_snap => r#"spawn "neri-shell" "msg" "snap" "left";"#,
            "focus-right" if snap_binds && set.desk_snap => r#"spawn "neri-shell" "msg" "snap" "right";"#,
            "focus-up" if snap_binds && set.desk_snap => r#"spawn "neri-shell" "msg" "snap" "up";"#,
            "focus-down" if snap_binds && set.desk_snap => r#"spawn "neri-shell" "msg" "snap" "down";"#,
            "files" if !crate::proc::have("neri-files") => r#"spawn-sh "xdg-open ~";"#,
            _ => b.act,
        };
        line += &format!(" {{ {act} }}");
        if let Some(a) = &alt {
            // same flags and action, no overlay title (the hotkey list shows the first key only)
            let mut second = format!("    {a}");
            if !b.opts.is_empty() {
                second += &format!(" {}", b.opts);
            }
            second += &format!(" {{ {act} }}");
            l.push(second);
        }
        l.push(line);
    }
    for c in &set.custom_binds {
        if !key_ok(&c.key) || c.cmd.trim().is_empty() || used.iter().any(|u| same_key(u, &c.key)) {
            continue;
        }
        used.push(c.key.clone());
        if !c.app.is_empty() {
            let title = crate::tf!("Запустить {}", "Launch {}", "Abrir {}", c.cmd.trim());
            let action = if c.action.is_empty() { String::new() } else { format!(" {}", kdl_str(&c.action)) };
            l.push(format!("    {} hotkey-overlay-title={} {{ spawn \"neri-shell\" \"msg\" \"launch\" {}{}; }}", c.key, kdl_str(&title), kdl_str(&c.app), action));
            continue;
        }
        let title = if c.name.trim().is_empty() { c.cmd.trim() } else { c.name.trim() };
        l.push(format!("    {} hotkey-overlay-title={} {{ spawn-sh {}; }}", c.key, kdl_str(title), kdl_str(c.cmd.trim())));
    }
    // Alt+Tab шелла (настройка deskSwitcher): niri зовёт шелл на каждое нажатие Tab, пока Alt зажат; встроенный переключатель niri выключен в rules.kdl
    if set.desk_switcher {
        for (key, arg) in [("Alt+Tab", "next"), ("Alt+Shift+Tab", "prev"), ("Alt+grave", "app-next"), ("Alt+Shift+grave", "app-prev")] {
            if !used.iter().any(|u| same_key(u, key)) {
                l.push(format!("    {key} hotkey-overlay-title=null {{ spawn \"neri-shell\" \"msg\" \"switcher\" \"{arg}\"; }}"));
            }
        }
    }
    l.push("}".into());
    // раскладки (settings → keys → layout); input сливается с config.kdl, user.kdl — позже и главнее
    l.push(String::new());
    l.push("input {".into());
    l.push("    keyboard {".into());
    l.push("        xkb {".into());
    l.push(format!("            layout {}", kdl_str(&layouts(set))));
    let v = variants(set);
    if !v.is_empty() {
        l.push(format!("            variant {}", kdl_str(&v)));
    }
    if !set.kb_switch.is_empty() {
        l.push(format!("            options {}", kdl_str(&set.kb_switch)));
    }
    l.push("        }".into());
    l.push("    }".into());
    // фокус за мышью — только в ленте. На «столе» niri по наведению делает окно активным, но
    // не поднимает: клавиатура уходит окну, которое под другим, а заголовки (они по порядку
    // фокуса) лезли поверх переднего окна. На столе — как в DE: щелчок фокусирует и поднимает
    if !set.stacking {
        l.push("    focus-follows-mouse max-scroll-amount=\"0%\"".into());
    }
    l.push("}".into());
    l.join("\n") + "\n"
}

pub fn write(set: &crate::config::Settings) {
    let path = crate::dirs::niri_dir().join("binds.kdl");
    let text = kdl(set);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        let _ = crate::config::write_state(&path, &text, "the key bindings for niri");
    }
}

// ── запись сочетания ────────────────────────────────────────────────────────

/// имя клавиши для niri: по положению (evdev) для букв, цифр и знаков — так сочетание
/// одинаково в русской и английской раскладке; остальное — по keysym.
/// raw_code в SCTK — уже код evdev (xkb-код — это он + 8)
pub fn key_name(e: &KeyEvent) -> Option<String> {
    let code = e.raw_code;
    const ROW: [(u32, &str); 47] = [
        (2, "1"), (3, "2"), (4, "3"), (5, "4"), (6, "5"), (7, "6"), (8, "7"), (9, "8"), (10, "9"), (11, "0"),
        (12, "Minus"), (13, "Equal"), (16, "Q"), (17, "W"), (18, "E"), (19, "R"), (20, "T"), (21, "Y"), (22, "U"),
        (23, "I"), (24, "O"), (25, "P"), (26, "BracketLeft"), (27, "BracketRight"), (30, "A"), (31, "S"), (32, "D"),
        (33, "F"), (34, "G"), (35, "H"), (36, "J"), (37, "K"), (38, "L"), (39, "Semicolon"), (40, "Apostrophe"),
        (41, "Grave"), (43, "Backslash"), (44, "Z"), (45, "X"), (46, "C"), (47, "V"), (48, "B"), (49, "N"), (50, "M"),
        (51, "Comma"), (52, "Period"), (53, "Slash"),
    ];
    if let Some((_, n)) = ROW.iter().find(|(c, _)| *c == code) {
        return Some(n.to_string());
    }
    // Shift+Tab xkb отдаёт как ISO_Left_Tab, а niri ждёт Tab с модификатором Shift
    if e.keysym == Keysym::ISO_Left_Tab {
        return Some("Tab".into());
    }
    let n = e.keysym.name()?;
    let n = n.strip_prefix("XK_").map(String::from).or_else(|| n.strip_prefix("XF86XK_").map(|x| format!("XF86{x}")))?;
    Some(n)
}

/// буква клавиши для сочетаний шелла (Ctrl+A/C/V/U/P в полях, буквы меню питания): в латинской
/// раскладке — та, что подписана на клавише (AZERTY, Dvorak, Colemak), в другой (русская) — по
/// положению, как у QWERTY
pub fn latin_letter(e: &KeyEvent) -> Option<char> {
    let k = e.keysym.raw();
    if (0x41..=0x5a).contains(&k) || (0x61..=0x7a).contains(&k) {
        return Some((k as u8 as char).to_ascii_uppercase());
    }
    key_name(e).filter(|n| n.len() == 1).and_then(|n| n.chars().next()).filter(char::is_ascii_uppercase)
}

fn is_modifier(k: Keysym) -> bool {
    matches!(
        k,
        Keysym::Shift_L | Keysym::Shift_R | Keysym::Control_L | Keysym::Control_R | Keysym::Alt_L | Keysym::Alt_R | Keysym::Super_L | Keysym::Super_R | Keysym::Meta_L | Keysym::Meta_R | Keysym::ISO_Level3_Shift | Keysym::Caps_Lock | Keysym::Num_Lock
    )
}

/// одно сочетание в разных записях («Mod+Shift+Ctrl+Q» и «Super+Control+Shift+q») — одно и то же:
/// niri не различает порядок модификаторов и регистр, а два одинаковых бинда в конфиге — ошибка
pub fn same_key(a: &str, b: &str) -> bool {
    !a.is_empty() && canon(a) == canon(b)
}

fn canon(k: &str) -> (u8, String) {
    let parts: Vec<&str> = k.split('+').collect();
    let (key, mods) = parts.split_last().unwrap_or((&"", &[]));
    let mut m = 0u8;
    for x in mods {
        m |= match x.to_ascii_lowercase().as_str() {
            "mod" | "super" | "win" | "mod4" => 1,
            "ctrl" | "control" => 2,
            "alt" | "mod1" => 4,
            "shift" => 8,
            "iso_level3_shift" | "mod5" => 16,
            _ => 0,
        };
    }
    (m, key.to_ascii_lowercase())
}

/// a shortcut as people read it: the niri token `Mod` (and the old `Win`, `Mod4`) is called Super everywhere on screen.
/// The saved form stays as it is, so config files and old saved keys keep working
pub fn shown(key: &str) -> String {
    key.split('+')
        .map(|p| if matches!(p.to_ascii_lowercase().as_str(), "mod" | "win" | "mod4" | "super") { "Super" } else { p })
        .collect::<Vec<_>>()
        .join("+")
}

pub fn combo(m: &Modifiers, key: &str) -> String {
    let mut s = String::new();
    for (on, n) in [(m.logo, "Mod+"), (m.ctrl, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] {
        if on {
            s += n;
        }
    }
    s + key
}

/// does this action differ from the factory setting (its key or its second key is the person's own)
pub fn is_custom(set: &crate::config::Settings, b: &Bind) -> bool {
    key_of(set, b) != b.key || !alt_of(set, b).is_empty()
}

/// an application shortcut whose entry is no longer installed (the shortcut would only say so when pressed)
pub fn app_missing(apps: &[neri_px::icons::App], c: &Custom) -> bool {
    !c.app.is_empty() && !apps.iter().any(|a| a.id == c.app || a.id.trim_end_matches(".desktop") == c.app.trim_end_matches(".desktop"))
}

/// the name of a custom binding as the lists show it
pub fn custom_label(c: &Custom) -> String {
    if !c.app.is_empty() {
        let what = if c.action.is_empty() { c.cmd.clone() } else { format!("{} — {}", c.cmd, c.action) };
        crate::tf!("Запустить {}", "Launch {}", "Abrir {}", what)
    } else if c.name.trim().is_empty() {
        c.cmd.clone()
    } else {
        c.name.trim().to_string()
    }
}

/// one line of the grouped view
#[derive(Debug, PartialEq)]
pub enum Line {
    /// a group header: (group id, rows in it, folded)
    Head(&'static str, usize, bool),
    Bind(&'static Bind),
    Custom(usize),
}

/// the grouped view: every group (the categories, then the custom bindings) with its rows; a folded group shows its header only
pub fn tree(set: &crate::config::Settings, folded: &[&'static str]) -> Vec<Line> {
    let mut v = vec![];
    for (id, _, _) in CATS.iter().filter(|c| c.0 != "layout") {
        let rows: Vec<Line> = if *id == "custom" { (0..set.custom_binds.len()).map(Line::Custom).collect() } else { BINDS.iter().filter(|b| b.cat == *id).map(Line::Bind).collect() };
        let fold = folded.contains(id);
        v.push(Line::Head(id, rows.len(), fold));
        if !fold {
            v.extend(rows);
        }
    }
    v
}

// ── вкладка ─────────────────────────────────────────────────────────────────

const ROW_H: i32 = 30;

/// раздел «раскладка»: коды xkb и сочетание переключения
pub(crate) fn layout_rows(ui: &mut Ui, st: &State, list: R, mut ry: i32) -> i32 {
    let t = ui.t;
    let s = &st.set;
    let focused = st.field_focus == Some("kb_layout");
    let ph = if s.kb_layout.trim().is_empty() {
        crate::tf!("авто по языкам системы: {}", "automatic from the system languages: {}", "automático pelos idiomas do sistema: {}", auto_layout())
    } else {
        crate::tf!("свои: {}", "your own: {}", "personalizado: {}", layouts(s))
    };
    ui.text_in(PX, R::new(list.x, ry, list.w, 20), "раскладки — коды xkb через запятую, первая по умолчанию", t.text_dim);
    ry += 24;
    ui.field(R::new(list.x, ry, list.w - 130, 26), &st.keys.lay, &ph, focused, false, Act::SField("kb_layout"));
    ui.button(R::new(list.right() - 120, ry, 120, 26), "применить", "check", Tone::Plain, false, true, Act::SCycle("kb_apply"));
    ry += 36;
    let sw = SWITCHES.iter().find(|x| x.0 == s.kb_switch).map(|x| x.1).unwrap_or("свои");
    crate::settings::opt_btn(ui, R::new(list.x, ry, list.w, 26), "переключать раскладку", sw, Act::SCycle("kb_switch"));
    ry += 36;
    ui.wrap(PX, R::new(list.x, ry, list.w, 60), "us, gb, de, fr, es, it, pl, ru, ua… Пустое поле — авто. Свой блок input в конфиге niri главнее.", t.text_faint, 3);
    ry + 60
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let k = &st.keys;
    let cat = if k.cat.is_empty() { "shell" } else { k.cat };
    let b0 = b;
    // поиск сверху; пока в нём что-то есть — список по всем разделам
    ui.field(R::new(b.x, b.y, b.w, 26), &k.q, "поиск по сочетаниям", st.field_focus == Some("keys_q"), false, Act::SField("keys_q"));
    let b = R::new(b.x, b.y + 34, b.w, b.h - 34);
    let query = k.q.text.trim().to_string();
    // категории: две строки кнопок
    // в ряд столько кнопок, сколько позволяет самое длинное название на языке интерфейса (5, 4 или 3)
    let longest = CATS.iter().map(|(_, ru, en)| ui.f.width(PX, crate::i18n::select(ru, en))).max().unwrap_or(0);
    let per = (3..=5).rev().find(|p| (b.w - (p - 1) * 6) / p >= longest + 16).unwrap_or(3);
    let cw = (b.w - (per - 1) * 6) / per;
    // the CATS buttons, then the grouped (tree) view
    let tabs: Vec<(&'static str, String)> = CATS.iter().map(|(id, ru, en)| (*id, crate::i18n::select(ru, en).to_string())).chain(std::iter::once(("tree", crate::tf!("по группам", "grouped", "agrupado")))).collect();
    for (i, (id, name)) in tabs.iter().enumerate() {
        let r = R::new(b.x + (i as i32 % per) * (cw + 6), b.y + (i as i32 / per) * 32, cw, 26);
        ui.button(r, name, "", Tone::Plain, cat == *id, true, Act::KeyCat(id));
    }
    let mut y = b.y + ((tabs.len() as i32 + per - 1) / per) * 32 + 8;
    let custom_rec = k.capture.as_deref().and_then(|c| c.strip_prefix("custom:")).and_then(|n| n.parse::<usize>().ok()).and_then(|i| st.set.custom_binds.get(i)).filter(|c| !c.app.is_empty());
    let rec_hint;
    let hint = if let Some(c) = custom_rec {
        rec_hint = crate::tf!("Нажми сочетание, которое запустит: {} · Esc — отмена, Backspace — снять", "Press the keys that will start: {} · Esc cancels, Backspace clears", "Pressione as teclas que vão abrir: {} · Esc cancela, Backspace limpa", if c.action.is_empty() { c.cmd.clone() } else { format!("{} — {}", c.cmd, c.action) });
        rec_hint.as_str()
    } else if k.capture.is_some() {
        "нажми сочетание… Esc — отмена, Backspace — снять"
    } else if !k.note.is_empty() {
        k.note.as_str()
    } else {
        "щелчок по сочетанию — записать новое, стрелка справа — как было"
    };
    if cat != "layout" {
        let anim = st.set.anim();
        if crate::keysanim::busy(anim) {
            ui.anim = true;
        }
        ui.text_in(PX, R::new(b.x, y, b.w, 20), hint, t.text_faint.lerp(t.red, crate::keysanim::amount("\u{0}hint", k.capture.is_some(), anim)));
        y += 28;
    }
    let _ = b0;
    let list = R::new(b.x, y, b.w, b.bottom() - y);
    // колёсико над списком; строки — поверх (зоны рисуются позже)
    ui.zone(list, Act::KeyScroll, Cur::Default);
    let mut ry = list.y - k.scroll;
    if !query.is_empty() {
        let mut any = false;
        for bind in BINDS.iter().filter(|x| key_matches(x, &key_of(&st.set, x), &query)) {
            any = true;
            let r = R::new(list.x, ry, list.w, ROW_H - 4);
            ry += ROW_H;
            if r.y >= list.y && r.bottom() <= list.bottom() {
                row(ui, st, r, bind);
            }
        }
        if !any {
            neri_px::states::empty_lines(ui, list, "ничего не нашлось", None);
        }
    } else if cat == "custom" {
        ry = custom_rows(ui, st, list, ry);
    } else if cat == "layout" {
        ry = layout_rows(ui, st, list, ry);
    } else if cat == "tree" {
        for line in tree(&st.set, &k.folded) {
            let r = R::new(list.x, ry, list.w, ROW_H - 4);
            ry += ROW_H;
            if r.y < list.y || r.bottom() > list.bottom() {
                continue;
            }
            match line {
                Line::Head(id, n, fold) => {
                    let name = CATS.iter().find(|c| c.0 == id).map(|(_, ru, en)| crate::i18n::select(ru, en)).unwrap_or(id);
                    ui.button(r, &format!("{} {name} ({n})", if fold { "+" } else { "-" }), "", Tone::Plain, false, true, Act::KeyFold(id));
                }
                Line::Bind(bind) => row(ui, st, R::new(r.x + 14, r.y, r.w - 14, r.h), bind),
                Line::Custom(i) => custom_row(ui, st, R::new(r.x + 14, r.y, r.w - 14, r.h), i),
            }
        }
    } else {
        for bind in BINDS.iter().filter(|x| x.cat == cat) {
            let r = R::new(list.x, ry, list.w, ROW_H - 4);
            ry += ROW_H;
            if r.y >= list.y && r.bottom() <= list.bottom() {
                row(ui, st, r, bind);
            }
        }
    }
    let total = ry + k.scroll - list.y;
    if total > list.h {
        // полоса прокрутки
        let th = (list.h * list.h / total).max(16);
        let ty = list.y + (list.h - th) * k.scroll / (total - list.h).max(1);
        ui.cv.fill(R::new(list.right() - 2, ty, 2, th), t.border);
    }
}

fn key_chip(ui: &mut Ui, st: &State, r: R, key: &str, id: &str, label: &str) {
    let t = ui.t;
    let rec = st.keys.capture.as_deref() == Some(id);
    let hov = ui.hover(r);
    // the chip eases into and out of "recording" (one amount 0..1) and its border breathes while it waits for a key
    let anim = st.set.anim();
    let a = crate::keysanim::amount(id, rec, anim);
    let idle = if hov { t.surface_hi } else { t.surface };
    let fill = idle.lerp(t.red.alpha(0.25), a);
    let edge = if hov { t.red } else { t.border }.lerp(t.red, a);
    let breathe = if rec && anim { crate::keysanim::border_breath() } else { 1.0 };
    if crate::settings::flat() {
        return key_caps(ui, st, r, key, id, label, (rec, hov, a));
    }
    ui.cv.pxbox(r, &BoxStyle::new(fill, edge.fade(breathe)).bevel(true));
    if rec && anim {
        ui.anim = true;
    }
    let s = if rec {
        "…".to_string()
    } else if key.is_empty() {
        crate::i18n::tr("нет").to_string()
    } else {
        shown(key)
    };
    // сочетание — не перевод: рисуем как есть
    let s = ui.f.elide(PX, &s, r.w - 8);
    ui.cv.text_center(ui.f, PX, r, &s, if key.is_empty() && !rec { t.text_faint } else { t.text });
    // Tab reaches the chip: its name is the action, its value the key shown (a11y.rs)
    ui.note(neri_px::a11y::Role::Button, label, &s, r, false, rec, true, 0.0);
    ui.zone(r, Act::KeyRec(id.to_string()), Cur::Pointer);
}

/// the key chip of the flat looks: the combination as separate key caps (Super, +, T), a faint dashed-looking slot when empty, an accent ring while it
/// waits for a key
fn key_caps(ui: &mut Ui, st: &State, r: R, key: &str, id: &str, label: &str, (rec, hov, a): (bool, bool, f32)) {
    let t = ui.t;
    if rec && st.set.anim() {
        ui.anim = true;
    }
    let edge = if hov { t.red.alpha(0.7) } else { t.border.alpha(0.0) }.lerp(t.red, a);
    ui.cv.pxbox(r, &BoxStyle { notch: 2, ..BoxStyle::new(t.surface_hi.alpha(if hov { 0.3 } else { 0.0 }).lerp(t.red.alpha(0.18), a), edge) });
    let h = r.h - 6;
    if rec || key.is_empty() {
        let txt = if rec { "…".to_string() } else { crate::i18n::tr("нет").to_string() };
        let slot = R::new(r.x + 4, r.y + 3, r.w - 8, h);
        ui.cv.pxbox(slot, &BoxStyle { notch: 2, ..BoxStyle::new(t.surface.alpha(0.35), if rec { t.red } else { t.border.alpha(0.5) }) });
        ui.cv.text_center(ui.f, PX, slot, &txt, if rec { t.text_hi } else { t.text_faint });
    } else {
        let parts: Vec<String> = shown(key).split('+').map(|p| p.trim().to_string()).collect();
        let widths: Vec<i32> = parts.iter().map(|p| (ui.f.width(PX, p) + 14).max(h)).collect();
        let total: i32 = widths.iter().sum::<i32>() + 4 * (parts.len() as i32 - 1);
        let mut x = r.x + ((r.w - total) / 2).max(2);
        for (p, w) in parts.iter().zip(widths) {
            let cap = R::new(x, r.y + 3, w.min(r.right() - x - 2), h);
            ui.cv.pxbox(cap, &BoxStyle { notch: 2, ..BoxStyle::new(t.surface_hi.alpha(0.85), t.border.alpha(0.8)) });
            // the lip of a key: a darker edge along the bottom, a light hairline on top
            ui.cv.fill(R::new(cap.x + 4, cap.y + 1, cap.w - 8, 1), t.text_hi.alpha(0.12));
            ui.cv.fill(R::new(cap.x + 4, cap.bottom() - 2, cap.w - 8, 1), t.border);
            ui.cv.text_center(ui.f, PX, cap, p, t.text_hi);
            x += w + 4;
        }
    }
    let s = if rec { "…".to_string() } else if key.is_empty() { crate::i18n::tr("нет").to_string() } else { shown(key) };
    ui.note(neri_px::a11y::Role::Button, label, &s, r, false, rec, true, 0.0);
    ui.zone(r, Act::KeyRec(id.to_string()), Cur::Pointer);
}

/// a small label: "default" / "yours" / "app missing"
fn chip(ui: &mut Ui, r: R, text: &str, warn: bool) {
    let t = ui.t;
    ui.cv.pxbox(r, &BoxStyle::new(if warn { t.red.alpha(0.25) } else { t.surface }, if warn { t.red } else { t.border }));
    ui.cv.text_center(ui.f, PX, r, text, if warn { t.text } else { t.text_faint });
}

fn row(ui: &mut Ui, st: &State, r: R, bind: &Bind) {
    let t = ui.t;
    let (name, id) = (title_of(bind), bind.id);
    let key = key_of(&st.set, bind);
    let changed = is_custom(&st.set, bind);
    if ui.hover(r) {
        ui.cv.fill(r, t.surface.alpha(0.5));
    }
    // a mark of which one is active: filled is the person's own key, hollow the factory key; then the key and, beside it, a second key
    let kw = 140;
    let alt = st.set.binds_alt.get(id).cloned().unwrap_or_default();
    ui.text_in(PX, R::new(r.x + 20, r.y, r.w - 2 * kw - 70, r.h), name, if changed { t.text } else { t.text_dim });
    let m = R::new(r.x + 6, r.y + r.h / 2 - 4, 8, 8);
    ui.cv.pxbox(m, &BoxStyle::new(if changed { t.red } else { t.surface }, if changed { t.red } else { t.border }));
    key_chip(ui, st, R::new(r.right() - 2 * kw - 40, r.y, kw, r.h), &key, id, name);
    key_chip(ui, st, R::new(r.right() - kw - 34, r.y, kw, r.h), &alt, &format!("alt:{id}"), name);
    if changed {
        ui.ghost(R::new(r.right() - 28, r.y + 1, 24, r.h - 2), "reboot", Act::KeyReset(id.to_string()));
    }
}

fn custom_row(ui: &mut Ui, st: &State, r: R, i: usize) {
    let t = ui.t;
    let Some(c) = st.set.custom_binds.get(i) else { return };
    let kw = 210;
    let gone = app_missing(&st.apps, c);
    let cw = if gone { 110 } else { 0 };
    // команда — текст пользователя, не перевод; у программы — «Запустить NAME», а если её уже нет, так и сказано
    let label = ui.f.elide(PX, &custom_label(c), r.w - kw - cw - 50);
    ui.cv.text_in(ui.f, PX, R::new(r.x + 6, r.y, r.w - kw - cw - 50, r.h), &label, if gone { t.text_faint } else { t.text });
    if gone {
        chip(ui, R::new(r.right() - kw - cw - 40, r.y + 3, cw, r.h - 6), &crate::tf!("программы нет", "app missing", "app ausente"), true);
    }
    key_chip(ui, st, R::new(r.right() - kw - 34, r.y, kw, r.h), &c.key, &format!("custom:{i}"), &label);
    ui.ghost(R::new(r.right() - 28, r.y + 1, 24, r.h - 2), "close", Act::KeyDel(i));
}

fn custom_rows(ui: &mut Ui, st: &State, list: R, mut ry: i32) -> i32 {
    let t = ui.t;
    let inside = |r: R| r.y >= list.y && r.bottom() <= list.bottom();
    let anim = st.set.anim();
    if crate::keysanim::busy(anim) {
        ui.anim = true;
    }
    let mut shift = 0;
    for i in 0..st.set.custom_binds.len() {
        // a removed row above: this one still sits a little lower and rises into the gap; a new row slides in from below with a fading glow
        shift = crate::keysanim::gone_shift(i, ROW_H, anim);
        let born = crate::keysanim::appear(i, anim);
        let r = R::new(list.x, ry + shift + ((1.0 - born) * 8.0).round() as i32, list.w, ROW_H - 4);
        ry += ROW_H;
        if inside(r) {
            custom_row(ui, st, r, i);
        }
        if born < 1.0 {
            ui.cv.fill(r, t.red.alpha(0.16 * (1.0 - born)));
        }
    }
    ry += 8;
    // the add controls follow the rows: the same shift while a removal settles
    shift = crate::keysanim::gone_shift(st.set.custom_binds.len(), ROW_H, anim).max(shift);
    ry += shift;
    let k = &st.keys;
    let ar = R::new(list.x, ry, 220, 28);
    if inside(ar) {
        ui.button(ar, "добавить программу", "plus", Tone::Primary, false, true, Act::KeyAddApp);
        ui.button(R::new(ar.right() + 8, ry, 240, 28), &crate::tf!("добавить команду", "add a command", "adicionar comando"), "plus", Tone::Plain, k.add_cmd, true, Act::KeyAddCmd);
    }
    ry += 36;
    if inside(R::new(list.x, ry, list.w, 20)) {
        ui.text_in(PX, R::new(list.x, ry, list.w, 20), &if k.add_cmd { crate::tf!("название, команда и сочетание", "name, command and keys", "nome, comando e atalho") } else { crate::tf!("программа — выбором из списка, без команд", "an application: pick it from the list, no commands", "aplicativo: escolha na lista, sem comandos") }, t.text_faint);
    }
    ry += 28;
    if !k.add_cmd {
        return ry;
    }
    let nr = R::new(list.x, ry, list.w - 210 - 40, 26);
    if inside(nr) {
        ui.field(nr, &k.name, &crate::tf!("название (необязательно)", "name (optional)", "nome (opcional)"), st.field_focus == Some("key_name"), false, Act::SField("key_name"));
    }
    ry += 32;
    let fr = R::new(list.x, ry, list.w - 210 - 40, 26);
    if inside(fr) {
        let focused = st.field_focus == Some("key_cmd");
        ui.field(fr, &k.cmd, "команда, например: kitty -e btop", focused, false, Act::SField("key_cmd"));
        key_chip(ui, st, R::new(list.right() - 210 - 34, ry, 210, 26), &k.new_key, "new", &k.new_key);
    }
    ry += 32;
    let br = R::new(list.x, ry, 160, 26);
    if inside(br) {
        ui.button(br, "добавить", "plus", Tone::Plain, false, !k.new_key.is_empty() && !k.cmd.text.trim().is_empty(), Act::KeyAdd);
    }
    // the layout below is not shifted: the scroll length does not jump
    ry - shift + 32
}

impl App {
    pub fn keys_click(&mut self, a: &Act) -> bool {
        match a {
            Act::KeyCat(c) => {
                self.st.keys.cat = c;
                self.st.keys.scroll = 0;
                self.st.keys.note.clear();
                self.keys_capture(None);
            }
            Act::KeyRec(id) => {
                let same = self.st.keys.capture.as_deref() == Some(id.as_str());
                self.st.field_focus = None;
                self.keys_capture(if same { None } else { Some(id.clone()) });
            }
            Act::KeyReset(id) => {
                self.st.set.binds.remove(id.as_str());
                self.st.set.binds_alt.remove(id.as_str());
                self.binds_changed();
            }
            Act::KeyDel(i) => {
                if *i < self.st.set.custom_binds.len() {
                    self.st.set.custom_binds.remove(*i);
                    crate::keysanim::row_removed(*i);
                    self.binds_changed();
                }
            }
            Act::KeyFold(id) => {
                let f = &mut self.st.keys.folded;
                match f.iter().position(|x| x == id) {
                    Some(p) => {
                        f.remove(p);
                    }
                    None => f.push(id),
                }
            }
            Act::KeyAddCmd => {
                self.st.keys.add_cmd = !self.st.keys.add_cmd;
                self.st.field_focus = None;
                self.keys_capture(None);
            }
            Act::KeyAdd => {
                let cmd = self.st.keys.cmd.text.trim().to_string();
                let name = self.st.keys.name.text.trim().to_string();
                let key = std::mem::take(&mut self.st.keys.new_key);
                if !cmd.is_empty() && !key.is_empty() {
                    self.free_key(&key, "");
                    self.st.set.custom_binds.push(Custom { key, cmd, name, ..Default::default() });
                    crate::keysanim::row_added(self.st.set.custom_binds.len() - 1);
                    self.st.keys.cmd.clear();
                    self.st.keys.name.clear();
                    self.st.keys.add_cmd = false;
                    self.st.field_focus = None;
                    self.binds_changed();
                }
            }
            Act::KeyAddApp => {
                self.st.keys.pending = None;
                self.keys_capture(None);
                self.keep_dim = true;
                self.toggle_modal(crate::app::Modal::Launcher, false);
                self.keep_dim = false;
                // after the launcher is open (opening it closes the settings window, which clears this flag)
                self.st.keys.pick_app = true;
                self.st.launcher.pick = true;
                self.launcher_resize(true);
                self.st.launcher.refresh(&self.st.apps, &self.st.niri.wins);
            }
            Act::KeyScroll => {}
            _ => return false,
        }
        self.dirty(&SKind::Modal);
        true
    }

    pub fn keys_wheel(&mut self, d: i32) {
        self.st.keys.scroll = (self.st.keys.scroll + d * ROW_H).clamp(0, 2000);
        let cat = if self.st.keys.cat.is_empty() { "shell" } else { self.st.keys.cat };
        let n = match cat {
            "custom" => self.st.set.custom_binds.len() + 7,
            "tree" => tree(&self.st.set, &self.st.keys.folded).len(),
            _ => BINDS.iter().filter(|b| b.cat == cat).count(),
        };
        // видно строк: высота окна минус шапка, категории и подсказка
        let seen = (crate::settings::SIZE.1 - 64 - 100) / ROW_H;
        let max = (n as i32 - seen).max(0) * ROW_H;
        self.st.keys.scroll = self.st.keys.scroll.min(max);
        self.dirty(&SKind::Modal);
    }

    /// an application was chosen in the launcher for a new shortcut: it becomes a binding "Launch NAME" and the recorder opens on it at once
    pub fn keys_app_picked(&mut self, id: &str, name: &str, action: &str) {
        self.st.keys.pick_app = false;
        self.st.launcher.pick = false;
        // the application already has a shortcut: this one is a second key for it, and the page says so
        let had = self.st.set.custom_binds.iter().find(|c| c.app == id && c.action == action && !c.key.is_empty()).map(|c| c.key.clone());
        self.st.keys.note = match had {
            Some(k) => crate::tf!("{} уже на {}: это будет второе сочетание", "{} already has {}: this will be a second shortcut", "{} já tem {}: este será um segundo atalho", name, shown(&k)),
            None => String::new(),
        };
        self.st.set.custom_binds.push(Custom { key: String::new(), cmd: name.to_string(), app: id.to_string(), action: action.to_string(), ..Default::default() });
        let idx = self.st.set.custom_binds.len() - 1;
        // the page is on screen after the window's own reveal (the part the hand-over skips is not waited for)
        crate::keysanim::row_added_after(idx, 0.4 * self.st.set.anim_ms("windows") / 1000.0);
        // the launcher hands over to the settings window: the dim behind stays (no dip between the two)
        self.keep_dim = true;
        self.close_modal();
        self.open_settings_tab("keys");
        self.keep_dim = false;
        self.st.keys.cat = "custom";
        self.st.keys.scroll = 0;
        self.keys_wheel(i32::MAX / ROW_H);
        self.st.field_focus = None;
        self.keys_capture(Some(format!("custom:{idx}")));
        self.dirty(&SKind::Modal);
    }

    /// Esc or a click outside: closes the window; from the launcher's "add application" pick it goes back to the shortcuts page
    /// (same tab, same scroll) instead of dropping the user on the desktop
    pub fn modal_back(&mut self) {
        let pick = self.st.keys.pick_app;
        if !pick {
            self.close_modal();
            return;
        }
        let (cat, scroll) = (self.st.keys.cat, self.st.keys.scroll);
        self.keep_dim = true;
        self.close_modal();
        self.open_settings_tab("keys");
        self.keep_dim = false;
        self.st.keys.cat = cat;
        self.st.keys.scroll = scroll;
        self.st.field_focus = None;
        self.dirty(&SKind::Modal);
    }

    /// who already has this key (titles), apart from the binding being recorded
    pub fn key_owners(&self, key: &str, except: &str) -> Vec<String> {
        let mut v: Vec<String> = BINDS.iter().filter(|b| (b.id != except && same_key(&key_of(&self.st.set, b), key)) || (format!("alt:{}", b.id) != except && same_key(&alt_of(&self.st.set, b), key))).map(|b| title_of(b).to_string()).collect();
        for (i, c) in self.st.set.custom_binds.iter().enumerate() {
            if format!("custom:{i}") != except && !c.key.is_empty() && same_key(&c.key, key) {
                v.push(custom_label(c));
            }
        }
        v
    }

    /// запись: niri отдаёт шеллу все клавиши, пока она идёт
    pub fn keys_capture(&mut self, id: Option<String>) {
        self.st.keys.capture = id;
        let on = self.st.keys.capture.is_some();
        self.inhibit_shortcuts(on);
    }

    /// клавиша во время записи; true — съедена
    pub fn keys_key(&mut self, e: &KeyEvent) -> bool {
        let Some(id) = self.st.keys.capture.clone() else { return false };
        if is_modifier(e.keysym) {
            return true;
        }
        let m = self.mods;
        let bare = !(m.ctrl || m.alt || m.logo || m.shift);
        let key = if bare && e.keysym == Keysym::Escape {
            None
        } else if bare && e.keysym == Keysym::BackSpace {
            Some(String::new())
        } else {
            key_name(e).map(|k| combo(&m, &k))
        };
        self.keys_got(id, key)
    }

    /// the recorder got its answer (None: cancelled): a key that someone else has is not taken at once; the first press says who has it, the same
    /// keys pressed again replace it. Shared by the real key path and the test driver
    pub fn keys_got(&mut self, id: String, key: Option<String>) -> bool {
        if let Some(k) = key.as_ref().filter(|k| !k.is_empty() && id != "new") {
            let owners = self.key_owners(k, &id);
            if !owners.is_empty() && self.st.keys.pending.as_ref() != Some(&(k.clone(), id.clone())) {
                self.st.keys.note = crate::tf!("{} уже занято: {}. Нажми то же сочетание ещё раз, чтобы заменить, или Esc", "{} is already used by: {}. Press the same keys again to replace it, or Esc", "{} já é usado por: {}. Pressione as mesmas teclas de novo para substituir, ou Esc", shown(k), owners.join(", "));
                self.st.keys.pending = Some((k.clone(), id));
                self.dirty(&SKind::Modal);
                return true;
            }
        }
        self.st.keys.pending = None;
        self.keys_capture(None);
        if let Some(key) = key {
            self.assign(&id, key);
        }
        self.dirty(&SKind::Modal);
        true
    }

    fn assign(&mut self, id: &str, key: String) {
        if id == "new" {
            self.st.keys.new_key = key;
            return;
        }
        if !key.is_empty() {
            self.free_key(&key, id);
        }
        // the second key of an action
        if let Some(base) = id.strip_prefix("alt:") {
            if key.is_empty() {
                self.st.set.binds_alt.remove(base);
            } else {
                self.st.set.binds_alt.insert(base.to_string(), key);
            }
            self.binds_changed();
            return;
        }
        if let Some(i) = id.strip_prefix("custom:").and_then(|n| n.parse::<usize>().ok()) {
            if let Some(c) = self.st.set.custom_binds.get_mut(i) {
                c.key = key.clone();
                // one plain line that says what the key does now (not for a cleared key)
                if !key.is_empty() && !c.app.is_empty() {
                    let what = if c.action.is_empty() { c.cmd.clone() } else { format!("{} — {}", c.cmd, c.action) };
                    let taken = std::mem::take(&mut self.st.keys.note);
                    let line = crate::tf!("{} теперь запускает: {}", "{} now opens: {}", "{} agora abre: {}", shown(&key), what);
                    self.st.keys.note = if taken.is_empty() { line } else { format!("{line} · {taken}") };
                }
            }
        } else if let Some(b) = BINDS.iter().find(|b| b.id == id) {
            if same_key(&key, b.key) {
                self.st.set.binds.remove(id);
            } else {
                self.st.set.binds.insert(id.to_string(), key);
            }
        }
        self.binds_changed();
    }

    /// сочетание занято другим — снять его там и сказать, откуда
    fn free_key(&mut self, key: &str, except: &str) {
        let mut freed = vec![];
        for b in BINDS {
            if b.id != except && same_key(&key_of(&self.st.set, b), key) {
                self.st.set.binds.insert(b.id.to_string(), String::new());
                freed.push(title_of(b).to_string());
            }
            // a second key counts too (not when it is the one being recorded)
            if format!("alt:{}", b.id) != except && same_key(&alt_of(&self.st.set, b), key) {
                self.st.set.binds_alt.remove(b.id);
                freed.push(title_of(b).to_string());
            }
        }
        for (i, c) in self.st.set.custom_binds.iter_mut().enumerate() {
            if format!("custom:{i}") != except && same_key(&c.key, key) {
                c.key.clear();
                freed.push(custom_label(c));
            }
        }
        self.st.keys.note = if freed.is_empty() { String::new() } else { let key = shown(key); crate::tf!("{key} снято с: {}", "{key} taken from: {}", "{key} removido de: {}", freed.join(", ")) };
    }

    /// settings_changed перепишет binds.kdl
    pub fn binds_changed(&mut self) {
        self.settings_changed();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_modifier_is_called_super_on_screen_and_the_saved_form_is_untouched() {
        assert_eq!(super::shown("Mod+Shift+Return"), "Super+Shift+Return");
        assert_eq!(super::shown("Win+P"), "Super+P");
        assert_eq!(super::shown("mod4+x"), "Super+x");
        assert_eq!(super::shown("Ctrl+Alt+Del"), "Ctrl+Alt+Del");
        assert_eq!(super::shown(""), "");
        // the saved form (and the niri file) keep the niri token
        assert!(super::kdl(&crate::config::Settings::default()).contains("Mod+"));
    }

    /// no sentence the person can read names the modifier "Mod" or the "Windows key" (the niri token stays inside the code)
    #[test]
    fn no_user_facing_text_says_mod_plus_or_windows_key() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files: Vec<std::path::PathBuf> = vec![];
        for (dir, ext) in [("src", "rs"), ("../docs", "md"), ("..", "md")] {
            for e in std::fs::read_dir(root.join(dir)).unwrap().flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == ext) {
                    files.push(p);
                }
            }
        }
        let mut bad = vec![];
        for p in files {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            // the table of niri tokens, the picture fixtures, the test driver and the history of changes name them on purpose
            if ["keys.rs", "shot.rs", "testdrive.rs", "CHANGELOG.md", "CHANGELOG.ru.md"].contains(&name.as_str()) {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap_or_default();
            let text = text.split("#[cfg(test)]").next().unwrap_or("");
            for (n, l) in text.lines().enumerate() {
                let low = l.to_lowercase();
                if l.trim_start().starts_with("//") || l.trim_start().starts_with("///") {
                    continue;
                }
                if l.contains("Mod+") || low.contains("windows key") || low.contains("клавиша windows") || low.contains("tecla windows") { // i18n-ok
                    bad.push(format!("{name}:{}: {}", n + 1, l.trim()));
                }
            }
        }
        assert!(bad.is_empty(), "say Super, not Mod or the Windows key:\n{}", bad.join("\n"));
    }

    /// раскладки системы: оба формата, с вариантами; мусор отбрасывается
    #[test]
    fn the_modifier_reads_as_super() {
        assert_eq!(crate::keys::show("Mod+T"), "Super+T");
        assert_eq!(crate::keys::show("mod+shift+h"), "Super+shift+h");
        assert_eq!(crate::keys::show("Alt+F4"), "Alt+F4");
    }

    #[test]
    fn the_system_keyboard_is_read() {
        let vconsole = "KEYMAP=ara\nFONT=eurlatgr\nXKBLAYOUT=us,ara\nXKBVARIANT=,\n";
        assert_eq!(super::parse_xkb(vconsole), Some(("us,ara".to_string(), ",".to_string())));
        let xorg = "Section \"InputClass\"\n        Option \"XkbLayout\" \"us,ara\"\n        Option \"XkbVariant\" \",intl\"\nEndSection\n";
        assert_eq!(super::parse_xkb(xorg), Some(("us,ara".to_string(), ",intl".to_string())));
        assert_eq!(super::parse_xkb("KEYMAP=us\n"), None);
        assert_eq!(super::parse_xkb("XKBLAYOUT=\"us;rm -rf\"\n").map(|p| p.0), Some("usrm-rf".to_string()));
        assert_eq!(super::parse_xkb("XKBLAYOUT=,\n"), None);
    }

    /// Ctrl+буква: QWERTY и русская — по положению, AZERTY и Dvorak — по подписи на клавише
    #[test]
    fn latin_letters_in_any_layout() {
        use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
        let ev = |code: u32, sym: Keysym| KeyEvent { time: 0, raw_code: code, keysym: sym, utf8: None };
        // evdev 30 — место «A» в QWERTY; 16 — место «Q»; 47 — «V»; 52 — «.»
        assert_eq!(super::latin_letter(&ev(30, Keysym::a)), Some('A'));
        assert_eq!(super::latin_letter(&ev(30, Keysym::Cyrillic_ef)), Some('A'));
        assert_eq!(super::latin_letter(&ev(47, Keysym::Cyrillic_em)), Some('V'));
        assert_eq!(super::latin_letter(&ev(16, Keysym::a)), Some('A'), "AZERTY: A where QWERTY has Q");
        assert_eq!(super::latin_letter(&ev(30, Keysym::q)), Some('Q'), "AZERTY: Q where QWERTY has A");
        assert_eq!(super::latin_letter(&ev(52, Keysym::v)), Some('V'), "Dvorak: V where QWERTY has the period");
        assert_eq!(super::latin_letter(&ev(30, Keysym::A)), Some('A'), "Caps Lock");
        assert_eq!(super::latin_letter(&ev(2, Keysym::_1)), None);
    }

    #[test]
    fn keys_cannot_inject() {
        assert!(super::key_ok("Mod+Shift+Return") && super::key_ok("XF86AudioRaiseVolume"));
        assert!(!super::key_ok("Mod+T { spawn \"sh\"; }\nMod+Y") && !super::key_ok("") && !super::key_ok("Mod+"));
        let mut s = crate::config::Settings::default();
        s.binds.insert(super::BINDS[0].id.into(), "Mod+X { spawn \"evil\"; }".into());
        s.custom_binds.push(super::Custom { key: "Mod+Q\"".into(), cmd: "evil".into(), ..Default::default() });
        let k = super::kdl(&s);
        assert!(!k.contains("evil"));
    }
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn the_key_search_finds_by_name_key_or_id() {
        let b = BINDS.iter().find(|b| b.id == "lock").unwrap();
        assert!(key_matches(b, "Mod+Escape", "lock"), "english name");
        assert!(key_matches(b, "Mod+Escape", "escape"), "the key itself");
        assert!(key_matches(b, "Mod+Escape", "LOCK screen"), "several words, any case");
        assert!(!key_matches(b, "Mod+Escape", "volume"));
    }
}

#[cfg(test)]
mod app_bind_tests {
    use super::*;

    #[test]
    fn an_application_shortcut_launches_the_entry_by_its_id_and_never_shows_a_command() {
        let mut s = crate::config::Settings::default();
        s.custom_binds = vec![
            Custom { key: "Ctrl+Alt+Shift+F".into(), cmd: "Firefox".into(), app: "org.mozilla.firefox.desktop".into(), action: String::new(), ..Default::default() },
            Custom { key: "Ctrl+Alt+Shift+G".into(), cmd: "Firefox".into(), app: "org.mozilla.firefox.desktop".into(), action: "new-private-window".into(), ..Default::default() },
            Custom { key: "Mod+Alt+B".into(), cmd: "kitty -e btop".into(), ..Default::default() },
        ];
        let k = kdl(&s);
        assert!(k.contains(r#"Ctrl+Alt+Shift+F hotkey-overlay-title="Launch Firefox" { spawn "neri-shell" "msg" "launch" "org.mozilla.firefox.desktop"; }"#) || k.contains(r#"hotkey-overlay-title="Запустить Firefox""#), "{k}");
        assert!(k.contains(r#""launch" "org.mozilla.firefox.desktop" "new-private-window";"#), "the desktop action is passed by name: {k}");
        assert!(k.contains(r#"spawn-sh "kitty -e btop""#), "a custom command keeps its own form");
        assert!(!k.contains("firefox;") && !k.contains("/usr/bin"), "no command line of the application is written: {k}");
        // an application shortcut with no key is not written at all
        s.custom_binds = vec![Custom { key: String::new(), cmd: "Firefox".into(), app: "x.desktop".into(), action: String::new(), ..Default::default() }];
        assert!(!kdl(&s).contains("x.desktop"), "an unbound entry writes nothing");
    }

    #[test]
    fn the_launch_command_takes_a_desktop_id_and_an_action_and_nothing_else() {
        for ok in ["launch org.mozilla.firefox.desktop", "launch firefox.desktop new-window", "launch a_b-c.d"] {
            assert!(crate::cmd::msg_ok(ok), "{ok}");
        }
        for bad in ["launch", "launch a b c", "launch a;rm", "launch $(x)", "launch a/b", "launch \"x\""] {
            assert!(!crate::cmd::msg_ok(bad), "{bad}");
        }
    }

    #[test]
    fn old_settings_without_the_new_fields_still_load() {
        let c: Custom = serde_json::from_str(r#"{"key":"Mod+B","cmd":"firefox"}"#).unwrap();
        assert!(c.app.is_empty() && c.action.is_empty());
    }
}

#[cfg(test)]
mod alt_tests {
    use super::*;

    #[test]
    fn a_second_key_is_a_second_line_of_the_same_action_and_never_steals() {
        let mut s = crate::config::Settings::default();
        s.binds.insert("files".into(), "Ctrl+Alt+Shift+E".into());
        s.binds_alt.insert("files".into(), "Ctrl+Alt+Shift+R".into());
        let k = kdl(&s);
        let a = k.lines().filter(|l| l.contains("Ctrl+Alt+Shift+E ") || l.contains("Ctrl+Alt+Shift+R ")).collect::<Vec<_>>();
        assert_eq!(a.len(), 2, "{k}");
        let action = |l: &str| l[l.find('{').unwrap()..].to_string();
        assert_eq!(action(a[0]), action(a[1]), "both keys run the same action");
        // an alternate that another action already has is skipped, not written twice
        s.binds_alt.insert("files".into(), "Mod+T".into());
        let k = kdl(&s);
        assert_eq!(k.lines().filter(|l| l.trim_start().starts_with("Mod+T ")).count(), 1, "Mod+T stays with the terminal");
        // an invalid alternate is dropped
        s.binds_alt.insert("files".into(), "not a key".into());
        assert!(!kdl(&s).contains("not a key"));
    }

    #[test]
    fn old_settings_without_alternates_load() {
        let s: crate::config::Settings = serde_json::from_str("{}").unwrap();
        assert!(s.binds_alt.is_empty());
    }

    #[test]
    fn a_row_says_whether_the_key_is_the_default_or_the_persons_own() {
        let mut s = crate::config::Settings::default();
        let b = BINDS.iter().find(|b| b.id == "files").unwrap();
        assert!(!is_custom(&s, b));
        s.binds.insert("files".into(), "Ctrl+Alt+Shift+E".into());
        assert!(is_custom(&s, b));
        // back to default: one removal clears both keys
        s.binds.remove("files");
        s.binds_alt.insert("files".into(), "Ctrl+Alt+Shift+R".into());
        assert!(is_custom(&s, b), "a second key is the person's own too");
        s.binds_alt.remove("files");
        assert!(!is_custom(&s, b));
    }

    #[test]
    fn the_grouped_view_lists_every_group_and_a_folded_one_only_by_its_header() {
        let mut s = crate::config::Settings::default();
        s.custom_binds.push(Custom { key: "Mod+Alt+B".into(), cmd: "kitty -e btop".into(), ..Default::default() });
        let all = tree(&s, &[]);
        let heads: Vec<&str> = all.iter().filter_map(|l| if let Line::Head(id, ..) = l { Some(*id) } else { None }).collect();
        assert_eq!(heads, CATS.iter().map(|c| c.0).filter(|c| *c != "layout").collect::<Vec<_>>());
        assert_eq!(all.iter().filter(|l| matches!(l, Line::Bind(_))).count(), BINDS.len(), "every action is in some group");
        assert!(all.contains(&Line::Custom(0)));
        let folded = tree(&s, &["media", "custom"]);
        assert!(folded.len() < all.len());
        assert!(!folded.iter().any(|l| matches!(l, Line::Bind(b) if b.cat == "media")) && !folded.contains(&Line::Custom(0)));
        assert!(folded.iter().any(|l| matches!(l, Line::Head("custom", 1, true))), "the header keeps its count");
    }

    #[test]
    fn a_shortcut_whose_application_is_gone_is_marked_missing() {
        let app = |id: &str| neri_px::icons::App { id: id.into(), ..Default::default() };
        let c = Custom { key: "Mod+Alt+F".into(), cmd: "Firefox".into(), app: "firefox.desktop".into(), ..Default::default() };
        assert!(!app_missing(&[app("firefox.desktop")], &c));
        assert!(!app_missing(&[app("firefox")], &c), "with or without .desktop");
        assert!(app_missing(&[app("kitty.desktop")], &c), "uninstalled");
        assert!(app_missing(&[], &c));
        let cmd = Custom { key: "Mod+Alt+B".into(), cmd: "btop".into(), ..Default::default() };
        assert!(!app_missing(&[], &cmd), "a custom command has no app to miss");
    }

    #[test]
    fn a_custom_command_can_have_a_name_and_an_application_action_is_named_in_the_row() {
        let mut s = crate::config::Settings::default();
        s.custom_binds = vec![Custom { key: "Ctrl+Alt+Shift+B".into(), name: "System monitor".into(), cmd: "kitty -e btop".into(), ..Default::default() }];
        let k = kdl(&s);
        assert!(k.contains("hotkey-overlay-title=\"System monitor\" { spawn-sh \"kitty -e btop\"; }"), "{k}");
        assert_eq!(custom_label(&s.custom_binds[0]), "System monitor");
        let a = Custom { key: "Ctrl+Alt+Shift+P".into(), cmd: "Firefox".into(), app: "firefox.desktop".into(), action: "Private Window".into(), ..Default::default() };
        assert!(custom_label(&a).contains("Firefox — Private Window"));
        let old: Custom = serde_json::from_str(r#"{"key":"Mod+B","cmd":"firefox"}"#).unwrap();
        assert!(old.name.is_empty());
    }
}

