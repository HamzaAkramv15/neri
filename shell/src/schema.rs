// The settings schema (Q2a): one row says what a setting is, and everything that used to be written by hand in six places follows from it:
// the row on its page, the click that changes it, the entry in settings search, and the checks that the setting has a default, a place,
// a plain label and a document row. A setting is still a field of `Settings` (the type is the truth about its value); the row says how a
// person meets it. Pages move onto rows one at a time; old hand-written rows keep working until they are moved. The games page is first.
//
// Adding a yes/no setting: the field and its default in config.rs, one row below, and its rows in docs/CONFIG.md and .ru.md (a test checks
// them). No click handler, no search entry, no drawing code.
// i18n: the labels are Russian keys like everywhere else (PAIRS)

use crate::app::State;
use crate::config::Settings;
use crate::gfx::R;
use crate::ui::{Act, Ui};
use std::sync::OnceLock;

/// how much of a person's attention a setting deserves: Quick (a handful of big switches), Area (the page of its area), Everything (the
/// token editor, behind "show more")
// Quick and Everything are for the customize mode and the Look editor (CU3, CU4): the rows carry the level now so they do not have to be
// revisited then
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Quick,
    Area,
    Everything,
}

/// what a setting is: a yes/no, or a whole number in a range that moves by `step` (shown as a slider with a unit)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Bool,
    Int { min: i32, max: i32, step: i32, unit: &'static str },
}

#[allow(dead_code)] // `level`: see Level
pub struct Row {
    /// the field of `Settings` (snake_case): what `Act::SBool` carries
    pub field: &'static str,
    /// the key in shell.json (camelCase)
    pub key: &'static str,
    /// the settings page it lives on (settings::tabs ids)
    pub tab: &'static str,
    /// the label (a Russian key of the translation table)
    pub label: &'static str,
    /// the line under the label: what it does, in plain words
    pub hint: &'static str,
    /// other words a person may type to find it
    pub words: &'static str,
    pub kind: Kind,
    pub level: Level,
}

use Level::Area;

pub const ROWS: &[Row] = &[
    Row { field: "crt_strength", key: "crtStrength", tab: "look", label: "сила линий развёртки", hint: "how dark the CRT lines are; 22 is the classic look", words: "crt scanlines strength dark old monitor", kind: Kind::Int { min: 5, max: 60, step: 1, unit: "%" }, level: Area },
    Row { field: "crt_pitch", key: "crtPitch", tab: "look", label: "толщина линий развёртки", hint: "how many rows are in one line", words: "crt scanlines thickness pitch", kind: Kind::Int { min: 1, max: 4, step: 1, unit: "px" }, level: Area },
    Row { field: "crt_grille", key: "crtGrille", tab: "look", label: "цветная маска (RGB)", hint: "the red, green and blue columns of an old tube; 0 is off", words: "crt rgb mask aperture grille shadow subpixel", kind: Kind::Int { min: 0, max: 40, step: 5, unit: "%" }, level: Area },
    Row { field: "crt_vignette", key: "crtVignette", tab: "look", label: "затемнение по краям", hint: "darkens the corners of a panel; 0 is off", words: "crt vignette corners dark edges", kind: Kind::Int { min: 0, max: 60, step: 5, unit: "%" }, level: Area },
    Row { field: "crt_vertical", key: "crtVertical", tab: "look", label: "вертикальные линии", hint: "lines run top to bottom instead of left to right", words: "crt vertical lines", kind: Kind::Bool, level: Area },
    Row { field: "crt_bar", key: "crtBar", tab: "look", label: "развёртка на баре", hint: "the CRT effect on the bar", words: "crt bar scanlines where", kind: Kind::Bool, level: Area },
    Row { field: "crt_panels", key: "crtPanels", tab: "look", label: "развёртка на окнах и меню", hint: "the CRT effect on windows, menus, popups, the dock and widgets", words: "crt panels windows menus popups dock widgets where", kind: Kind::Bool, level: Area },
    Row { field: "crt_auto", key: "crtAuto", tab: "look", label: "слабее на светлой теме", hint: "the lines are much weaker on a light theme so text stays readable", words: "crt light theme readable weaker auto", kind: Kind::Bool, level: Area },
    Row { field: "game_fullscreen", key: "gameFullscreen", tab: "games", label: "сразу на весь экран", hint: "Steam, gamescope и свои ниже", words: "games fullscreen", kind: Kind::Bool, level: Area },
    Row { field: "game_vrr", key: "gameVrr", tab: "games", label: "VRR в играх", hint: "экраны → VRR «в играх»", words: "", kind: Kind::Bool, level: Area },
    Row { field: "game_workspace", key: "gameWorkspace", tab: "games", label: "игры — на своём рабочем столе", hint: "a workspace named games", words: "games workspace desk separate", kind: Kind::Bool, level: Area },
    Row { field: "game_tearing", key: "gameTearing", tab: "games", label: "разрывы (tearing)", hint: "меньше задержка, возможны разрывы", words: "games tearing latency", kind: Kind::Bool, level: Area },
    Row { field: "game_dnd", key: "gameDnd", tab: "games", label: "не беспокоить", hint: "уведомления — молча в историю", words: "dnd do not disturb silent quiet notifications mute focus", kind: Kind::Bool, level: Area },
    Row { field: "game_profile", key: "gameProfile", tab: "games", label: "профиль «производительность»", hint: "потом — как было", words: "", kind: Kind::Bool, level: Area },
    Row { field: "game_gamemode", key: "gameGamemode", tab: "games", label: "GameMode", hint: "игра в фокусе — сама", words: "games gamemode performance", kind: Kind::Bool, level: Area },
    Row { field: "game_ntsync", key: "gameNtsync", tab: "games", label: "ntsync для Proton", hint: "PROTON_USE_NTSYNC=1", words: "games ntsync proton wine", kind: Kind::Bool, level: Area },
    Row { field: "game_cache", key: "gameCache", tab: "games", label: "большой кеш шейдеров", hint: "меньше фризов в новых сценах", words: "", kind: Kind::Bool, level: Area },
    Row { field: "game_gpu_eco_ok", key: "gameGpuEcoOk", tab: "games", label: "дискретная видеокарта выключена намеренно", hint: "экономия батареи: страница перестаёт считать это проблемой", words: "games gpu nvidia eco battery dedicated graphics", kind: Kind::Bool, level: Area },
    Row { field: "title_left", key: "titleLeft", tab: "windows", label: "кнопки окна слева", hint: "закрыть, свернуть, развернуть слева от названия", words: "buttons left macos ubuntu close minimize maximize title bar side", kind: Kind::Bool, level: Area },
    Row { field: "desk_taskbar", key: "deskTaskbar", tab: "windows", label: "панель задач", hint: "окна у края: щелчок прячет или возвращает", words: "taskbar windows list minimize restore panel", kind: Kind::Bool, level: Area },
    Row { field: "desk_title_compact", key: "deskTitleCompact", tab: "windows", label: "низкие заголовки", hint: "полоса 24 px вместо 30: больше места окну", words: "compact title bar height small thin header desk", kind: Kind::Bool, level: Area },
    Row { field: "desk_taskbar_list", key: "deskTaskbarList", tab: "windows", label: "список окон у записи", hint: "курсор на записи: названия её окон", words: "taskbar hover list titles preview windows group", kind: Kind::Bool, level: Area },
    Row { field: "desk_task_labels", key: "deskTaskLabels", tab: "windows", label: "названия на панели задач", hint: "у записей — название окна; выкл.: одни значки", words: "taskbar labels names titles icons only compact text", kind: Kind::Bool, level: Area },
    Row { field: "desk_start", key: "deskStart", tab: "windows", label: "меню «пуск»", hint: "кнопка панели: закреплённые, недавние, все программы", words: "start menu taskbar button pinned recent all apps launcher", kind: Kind::Bool, level: Area },
    Row { field: "desk_tray", key: "deskTray", tab: "windows", label: "трей и часы на панели", hint: "справа: трей, сеть и звук, часы, показать стол", words: "taskbar tray clock calendar network volume battery show desktop", kind: Kind::Bool, level: Area },
    Row { field: "desk_icons", key: "deskIcons", tab: "windows", label: "значки на столе", hint: "папка Desktop: выбор, открытие, переименование, свои места", words: "desktop icons files folders desktop folder grid rename sort drag", kind: Kind::Bool, level: Area },
    Row { field: "desk_switcher", key: "deskSwitcher", tab: "windows", label: "Alt+Tab от шелла", hint: "названия и значки; выкл. — встроенный Alt+Tab", words: "alt tab switcher windows apps cycle task", kind: Kind::Bool, level: Area },
    Row { field: "desk_icons_trash", key: "deskIconsTrash", tab: "windows", label: "корзина на столе", hint: "значок: открыть корзину, очистить — в меню", words: "desktop icons trash bin recycle empty rubbish", kind: Kind::Bool, level: Area },
    Row { field: "desk_snap", key: "deskSnap", tab: "windows", label: "прилипание к краям", hint: "к краю: половина, четверть или весь экран", words: "snap edges half quarter maximize aero tile", kind: Kind::Bool, level: Area },
    Row { field: "dock_size", key: "dockSize", tab: "dock", label: "размер значков", hint: "the size of the icons in the dock, in pixels", words: "icon size dock", kind: Kind::Int { min: 24, max: 64, step: 4, unit: "px" }, level: Area },
    Row { field: "kbd_adaptive", key: "kbdAdaptive", tab: "power", label: "цвет клавиатуры по экрану", hint: "the keyboard follows the colours of your screen", words: "keyboard rgb colour color backlight adaptive asus", kind: Kind::Bool, level: Area },
    Row { field: "saver_calm", key: "saverCalm", tab: "power", label: "тише в режиме экономии", hint: "animations stand still while the power profile is power-saver", words: "battery power saver animations calm", kind: Kind::Bool, level: Area },
    Row { field: "bar_pills", key: "barPills", tab: "bar", label: "таблетки", hint: "each group between separators is its own capsule", words: "bar pills capsules split groups islands separate", kind: Kind::Bool, level: Area },
    Row { field: "bar_blur", key: "barBlur", tab: "bar", label: "размытие под баром", hint: "frosted glass behind the bar", words: "bar blur frosted glass background", kind: Kind::Bool, level: Area },
    Row { field: "bar_sort_alpha", key: "barSortAlpha", tab: "bar", label: "модули по алфавиту", hint: "every zone of the bar keeps its modules in alphabetical order after each drop; off: the order you place", words: "bar modules alphabetical alphabet sort order a-z", kind: Kind::Bool, level: Area },
    Row { field: "bar_ring", key: "barRing", tab: "bar", label: "кольца у значков", hint: "Wi-Fi, Bluetooth and sound as round ring buttons", words: "bar ring round button status icons circle", kind: Kind::Bool, level: Area },
    Row { field: "bar_clock_glyph", key: "barClockGlyph", tab: "bar", label: "значок у часов", hint: "a clock glyph and a divider in the clock", words: "bar clock glyph icon divider", kind: Kind::Bool, level: Area },
    Row { field: "bar_highlight", key: "barHighlight", tab: "bar", label: "блик на кромке", hint: "light line on the top edge", words: "bar highlight sheen shine edge light", kind: Kind::Bool, level: Area },
    Row { field: "bar_shadow", key: "barShadow", tab: "bar", label: "сила тени", hint: "how dark the plate's shadow is; 0 is none, 100 is the style's own", words: "bar shadow strength dark drop", kind: Kind::Int { min: 0, max: 150, step: 10, unit: "%" }, level: Area },
    Row { field: "bar_shadow_size", key: "barShadowSize", tab: "bar", label: "размер тени", hint: "how far the shadow spreads around the plate", words: "bar shadow size spread blur radius", kind: Kind::Int { min: 0, max: 24, step: 1, unit: "px" }, level: Area },
    Row { field: "bar_shadow_dy", key: "barShadowDy", tab: "bar", label: "сдвиг тени вниз", hint: "how far below the plate the shadow sits", words: "bar shadow offset down", kind: Kind::Int { min: 0, max: 12, step: 1, unit: "px" }, level: Area },
    Row { field: "popup_blur", key: "popupBlur", tab: "bar", label: "размытие под всплывашками", hint: "frosted glass behind them", words: "popup dropdown blur frosted glass background", kind: Kind::Bool, level: Area },
    Row { field: "popup_shadow", key: "popupShadow", tab: "bar", label: "сила тени всплывашек", hint: "how dark the drop-downs' shadow is; 0 is none", words: "popup dropdown shadow strength dark", kind: Kind::Int { min: 0, max: 150, step: 10, unit: "%" }, level: Area },
    Row { field: "dock_margin", key: "dockMargin", tab: "dock", label: "отступ от края экрана", hint: "the gap between the dock and the screen edge, in pixels", words: "dock margin gap edge distance", kind: Kind::Int { min: 0, max: 24, step: 2, unit: "px" }, level: Area },
    Row { field: "clip_width", key: "clipWidth", tab: "clipboard", label: "ширина окна буфера", hint: "ширина всплывающего окна истории буфера", words: "clipboard history width size popup", kind: Kind::Int { min: 320, max: 640, step: 20, unit: "px" }, level: Area },
    Row { field: "clip_rows", key: "clipRows", tab: "clipboard", label: "строк в списке буфера", hint: "сколько записей видно сразу", words: "clipboard history rows items shown height size", kind: Kind::Int { min: 4, max: 12, step: 1, unit: "" }, level: Area },
    Row { field: "clip_max_items", key: "clipMaxItems", tab: "clipboard", label: "записей в истории буфера", hint: "сколько записей хранить; старые уходят", words: "clipboard history keep limit max items", kind: Kind::Int { min: 50, max: 2000, step: 50, unit: "" }, level: Area },
    Row { field: "clip_auto_clear_days", key: "clipAutoClearDays", tab: "clipboard", label: "стирать записи старше (дней)", hint: "0 — не стирать; закреплённое остаётся", words: "clipboard history auto clear days old erase privacy", kind: Kind::Int { min: 0, max: 365, step: 1, unit: "d" }, level: Area },
    Row { field: "clip_radius", key: "clipRadius", tab: "clipboard", label: "скругление углов буфера", hint: "-1 follows the global corner radius", words: "clipboard history corner radius round rounded corners", kind: Kind::Int { min: -1, max: 32, step: 1, unit: "px" }, level: Area },
    Row { field: "clip_border", key: "clipBorder", tab: "clipboard", label: "рамка буфера", hint: "-1 follows the theme", words: "clipboard history border outline frame", kind: Kind::Int { min: -1, max: 6, step: 1, unit: "px" }, level: Area },
    Row { field: "clip_shadow", key: "clipShadow", tab: "clipboard", label: "тень буфера", hint: "strength in %, 0 is none, -1 follows the theme", words: "clipboard history shadow drop shadow", kind: Kind::Int { min: -1, max: 99, step: 5, unit: "%" }, level: Area },
    Row { field: "clip_at_pointer", key: "clipAtPointer", tab: "clipboard", label: "открывать у курсора мыши", hint: "у указателя; выкл — по центру", words: "clipboard history position pointer mouse cursor centre center popup where", kind: Kind::Bool, level: Area },
    Row { field: "clip_alpha", key: "clipAlpha", tab: "clipboard", label: "плотность окна буфера", hint: "0 — как у других окон; ниже 35 % держится на 35 %, чтобы текст читался", words: "clipboard history opacity transparency alpha glass density window", kind: Kind::Int { min: 0, max: 100, step: 5, unit: "%" }, level: Area },
    Row { field: "clip_blur", key: "clipBlur", tab: "clipboard", label: "размытие под окном буфера", hint: "стекло за окном истории", words: "clipboard history blur glass frost background effect", kind: Kind::Bool, level: Area },
    Row { field: "clip_dim", key: "clipDim", tab: "clipboard", label: "затемнять экран за окном буфера", hint: "выкл — всплывающее окно", words: "clipboard history dim darken backdrop dialog overlay", kind: Kind::Bool, level: Area },
    Row { field: "clip_compact", key: "clipCompact", tab: "clipboard", label: "плотный список", hint: "строки ниже, помещается больше", words: "clipboard history density compact", kind: Kind::Bool, level: Area },
    Row { field: "clip_kind_tiles", key: "clipKindTiles", tab: "clipboard", label: "значок вида слева", hint: "текст, ссылка, код, картинка…", words: "clipboard history kind icon tile", kind: Kind::Bool, level: Area },
    Row { field: "clip_show_source", key: "clipShowSource", tab: "clipboard", label: "программа-источник", hint: "откуда скопировано (если известно)", words: "clipboard history source app", kind: Kind::Bool, level: Area },
    Row { field: "clip_show_age", key: "clipShowAge", tab: "clipboard", label: "возраст записи", hint: "«3м», «1ч» рядом с программой", words: "clipboard history age time", kind: Kind::Bool, level: Area },
    Row { field: "clip_show_badges", key: "clipShowBadges", tab: "clipboard", label: "номера 1–9", hint: "цифра справа: Alt+цифра копирует", words: "clipboard history number badge keys", kind: Kind::Bool, level: Area },
    Row { field: "clip_show_footer", key: "clipShowFooter", tab: "clipboard", label: "строка подсказок клавиш", hint: "внизу окна", words: "clipboard history footer hints keys", kind: Kind::Bool, level: Area },
    Row { field: "clip_preview", key: "clipPreview", tab: "clipboard", label: "просмотр по пробелу", hint: "картинка крупно, текст с поиском", words: "clipboard history preview space zoom", kind: Kind::Bool, level: Area },
    Row { field: "clip_digits_plain", key: "clipDigitsPlain", tab: "clipboard", label: "цифры без Alt, пока поиск пуст", hint: "1–9 копируют, если поиск пуст", words: "clipboard history digits keys paste number", kind: Kind::Bool, level: Area },
    Row { field: "clip_skip_passwords", key: "clipSkipPasswords", tab: "clipboard", label: "не сохранять копии из менеджеров паролей", hint: "включено: пароли в историю не попадают", words: "clipboard history password manager privacy skip secret", kind: Kind::Bool, level: Area },
    Row { field: "clip_tab_pinned", key: "clipTabPinned", tab: "clipboard", label: "вкладка «закреплённые»", hint: "в полосе фильтров", words: "clipboard history tab filter pinned", kind: Kind::Bool, level: Area },
    Row { field: "clip_tab_text", key: "clipTabText", tab: "clipboard", label: "вкладка «текст»", hint: "в полосе фильтров", words: "clipboard history tab filter text", kind: Kind::Bool, level: Area },
    Row { field: "clip_tab_links", key: "clipTabLinks", tab: "clipboard", label: "вкладка «ссылки»", hint: "в полосе фильтров", words: "clipboard history tab filter links", kind: Kind::Bool, level: Area },
    Row { field: "clip_tab_code", key: "clipTabCode", tab: "clipboard", label: "вкладка «код»", hint: "в полосе фильтров", words: "clipboard history tab filter code", kind: Kind::Bool, level: Area },
    Row { field: "clip_tab_images", key: "clipTabImages", tab: "clipboard", label: "вкладка «картинки»", hint: "в полосе фильтров", words: "clipboard history tab filter images", kind: Kind::Bool, level: Area },
    Row { field: "search_labels", key: "searchLabels", tab: "launcher", label: "названия групп слева", hint: "group names in a left column", words: "search launcher groups labels column krunner", kind: Kind::Bool, level: Area },
    Row { field: "search_learn", key: "searchLearn", tab: "launcher", label: "помнить, что выбираю", hint: "what you pick often rises", words: "search launcher learn frequency recent history ranking", kind: Kind::Bool, level: Area },
    Row { field: "search_files", key: "searchFiles", tab: "launcher", label: "искать файлы", hint: "Documents, Downloads, Desktop", words: "search launcher files folders documents downloads desktop", kind: Kind::Bool, level: Area },
    Row { field: "search_per_group", key: "searchPerGroup", tab: "launcher", label: "строк в группе", hint: "how many results each group shows", words: "search launcher results per group number", kind: Kind::Int { min: 1, max: 10, step: 1, unit: "" }, level: Area },
    Row { field: "search_total", key: "searchTotal", tab: "launcher", label: "строк всего", hint: "the most results on the screen", words: "search launcher results total number", kind: Kind::Int { min: 4, max: 30, step: 2, unit: "" }, level: Area },
    Row { field: "search_icon", key: "searchIcon", tab: "launcher", label: "размер значка в поиске", hint: "the size of program icons in the results, in pixels", words: "search launcher icon size", kind: Kind::Int { min: 12, max: 32, step: 2, unit: "px" }, level: Area },
    Row { field: "search_width", key: "searchWidth", tab: "launcher", label: "ширина поиска", hint: "the width of the search window, px", words: "search launcher width size krunner", kind: Kind::Int { min: 480, max: 1104, step: 12, unit: "px" }, level: Area },
    Row { field: "search_rows", key: "searchRows", tab: "launcher", label: "видимых строк", hint: "the window grows to this many rows, then scrolls", words: "search launcher rows visible height maximum scroll", kind: Kind::Int { min: 4, max: 16, step: 1, unit: "" }, level: Area },
    Row { field: "search_row_h", key: "searchRowH", tab: "launcher", label: "высота строки поиска", hint: "row height in the results, px", words: "search launcher row height density compact", kind: Kind::Int { min: 24, max: 48, step: 2, unit: "px" }, level: Area },
    Row { field: "search_top", key: "searchTop", tab: "launcher", label: "высота окна над столом", hint: "top of the window, % of the screen height", words: "search launcher position vertical top centre center", kind: Kind::Int { min: 5, max: 60, step: 1, unit: "%" }, level: Area },
    Row { field: "search_left", key: "searchLeft", tab: "launcher", label: "положение поиска по горизонтали", hint: "left to right, % of the screen width; 50 is the centre", words: "search launcher position horizontal left right centre center", kind: Kind::Int { min: 0, max: 100, step: 5, unit: "%" }, level: Area },
    Row { field: "dock_radius", key: "dockRadius", tab: "dock", label: "скругление углов дока", hint: "-1 follows the global corner radius", words: "dock corner radius round rounded corners", kind: Kind::Int { min: -1, max: 32, step: 1, unit: "px" }, level: Area },
    Row { field: "dock_border", key: "dockBorder", tab: "dock", label: "рамка дока", hint: "-1 follows the theme", words: "dock border outline frame", kind: Kind::Int { min: -1, max: 6, step: 1, unit: "px" }, level: Area },
    Row { field: "dock_shadow", key: "dockShadow", tab: "dock", label: "тень дока", hint: "strength in %, 0 is none, -1 follows the theme", words: "dock shadow drop shadow", kind: Kind::Int { min: -1, max: 99, step: 5, unit: "%" }, level: Area },
    Row { field: "dock_alpha", key: "dockAlpha", tab: "dock", label: "непрозрачность дока", hint: "0 follows the popup opacity", words: "dock opacity transparency alpha transparent", kind: Kind::Int { min: 0, max: 100, step: 5, unit: "%" }, level: Area },
    Row { field: "dock_blur", key: "dockBlur", tab: "dock", label: "размытие под доком", hint: "the compositor's blur behind the dock; its strength is global", words: "dock blur frosted glass background effect", kind: Kind::Bool, level: Area },
    Row { field: "launcher_radius", key: "launcherRadius", tab: "launcher", label: "скругление углов поиска", hint: "-1 follows the global corner radius", words: "search launcher corner radius round rounded corners", kind: Kind::Int { min: -1, max: 24, step: 1, unit: "px" }, level: Area },
    Row { field: "launcher_border", key: "launcherBorder", tab: "launcher", label: "рамка поиска", hint: "-1 follows the theme", words: "search launcher border outline frame", kind: Kind::Int { min: -1, max: 6, step: 1, unit: "px" }, level: Area },
    Row { field: "launcher_shadow", key: "launcherShadow", tab: "launcher", label: "тень поиска", hint: "strength in %, 0 is none, -1 follows the theme", words: "search launcher shadow drop shadow", kind: Kind::Int { min: -1, max: 99, step: 5, unit: "%" }, level: Area },
    Row { field: "launcher_alpha", key: "launcherAlpha", tab: "launcher", label: "непрозрачность поиска", hint: "0 follows the window opacity; never below the readable minimum", words: "search launcher opacity transparency alpha transparent", kind: Kind::Int { min: 0, max: 100, step: 5, unit: "%" }, level: Area },
    Row { field: "launcher_blur", key: "launcherBlur", tab: "launcher", label: "размытие под поиском", hint: "the compositor's blur behind the window; its strength is global", words: "search launcher blur frosted glass background effect", kind: Kind::Bool, level: Area },
];

pub fn row(field: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.field == field)
}

fn json(s: &Settings) -> serde_json::Map<String, serde_json::Value> {
    serde_json::from_str::<serde_json::Value>(&s.to_json()).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// the value of a yes/no setting by its field name; None when the field is not a schema row or not a yes/no
pub fn get_bool(s: &Settings, field: &str) -> Option<bool> {
    let r = row(field)?;
    json(s).get(r.key)?.as_bool()
}

/// flip a yes/no setting by its field name. True when it was a schema row and was flipped. The new file goes through the same
/// `lenient` + sanitising path as any file, so a schema row can never put a value into Settings that a hand edit could not.
pub fn toggle_field(s: &mut Settings, field: &str) -> bool {
    let Some(r) = row(field) else { return false };
    let mut m = json(s);
    let Some(cur) = m.get(r.key).and_then(|v| v.as_bool()) else { return false };
    m.insert(r.key.to_string(), serde_json::Value::Bool(!cur));
    let text = serde_json::to_string(&serde_json::Value::Object(m)).unwrap_or_default();
    *s = Settings::lenient(&text);
    true
}

/// the value of a whole-number setting by its field name
pub fn get_int(s: &Settings, field: &str) -> Option<i32> {
    let r = row(field)?;
    matches!(r.kind, Kind::Int { .. }).then_some(())?;
    json(s).get(r.key)?.as_i64().map(|n| n as i32)
}

/// set a whole-number setting: clamped to its range and rounded to its step, through the same `lenient` path as a file. True when done.
pub fn set_int(s: &mut Settings, field: &str, v: f32) -> bool {
    let Some(r) = row(field) else { return false };
    let Kind::Int { min, max, step, .. } = r.kind else { return false };
    let n = (((v / step as f32).round() as i32) * step).clamp(min, max);
    let mut m = json(s);
    if m.get(r.key).and_then(|x| x.as_i64()).is_none() {
        return false;
    }
    m.insert(r.key.to_string(), serde_json::Value::from(n));
    *s = Settings::lenient(&serde_json::to_string(&serde_json::Value::Object(m)).unwrap_or_default());
    true
}

/// a slider for a whole-number setting
pub fn slider(ui: &mut Ui, st: &State, r: R, field: &'static str) {
    let Some(row) = row(field) else { return };
    let Kind::Int { min, max, step, unit } = row.kind else { return };
    let v = get_int(&st.set, field).unwrap_or(min);
    ui.slider(r, row.label, (v - min) as f32 / (max - min) as f32, &format!("{v} {unit}"), (max - min) / step, Act::SSlider(field, min as f32, max as f32, (max - min) / step));
}

/// the row on its page: a toggle with the schema's label and hint (`hint`: a line that depends on the machine replaces the plain one)
pub fn toggle(ui: &mut Ui, st: &State, r: R, field: &'static str, hint: Option<&str>) {
    let Some(row) = row(field) else { return };
    let on = get_bool(&st.set, field).unwrap_or(false);
    ui.toggle(r, row.label, hint.unwrap_or(row.hint), on, Act::SBool(field));
}

/// the schema's rows as entries of the settings search
pub fn entries() -> &'static [crate::setindex::Entry] {
    static E: OnceLock<Vec<crate::setindex::Entry>> = OnceLock::new();
    E.get_or_init(|| ROWS.iter().map(|r| crate::setindex::Entry { tab: r.tab, label: r.label, kw: r.words }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> serde_json::Map<String, serde_json::Value> {
        json(&Settings::default())
    }

    #[test]
    fn every_row_is_a_real_setting_with_a_place_a_label_and_a_hint() {
        let d = defaults();
        let mut seen = vec![];
        for r in ROWS {
            match r.kind {
                Kind::Bool => assert!(d.get(r.key).is_some_and(|v| v.is_boolean()), "{}: «{}» is not a yes/no key of the settings", r.field, r.key),
                Kind::Int { min, max, step, .. } => {
                    let v = d.get(r.key).and_then(|v| v.as_i64()).unwrap_or_else(|| panic!("{}: «{}» is not a whole number key", r.field, r.key)) as i32;
                    assert!(min < max && step > 0 && (max - min) % step == 0, "{}: a range that the step does not divide", r.field);
                    assert!((min..=max).contains(&v) && (v - min) % step == 0, "{}: the default {v} is not on the grid {min}..{max} by {step}", r.field);
                }
            }
            assert!(crate::settings::find(r.tab).is_some(), "{}: no settings page «{}»", r.field, r.tab);
            assert!(!r.label.is_empty() && !r.hint.is_empty(), "{}: label and hint are required", r.field);
            assert!(!seen.contains(&r.field), "{} twice", r.field);
            seen.push(r.field);
            // the snake_case field and the camelCase key name the same thing
            let camel: String = r.field.split('_').enumerate().map(|(i, w)| if i == 0 { w.to_string() } else { w[..1].to_uppercase() + &w[1..] }).collect();
            assert_eq!(camel, r.key, "{}: the field and the key disagree", r.field);
        }
    }

    #[test]
    fn a_row_flips_its_setting_and_only_that_one() {
        let mut s = Settings::default();
        let before = json(&s);
        let was = get_bool(&s, "game_ntsync").unwrap();
        assert!(toggle_field(&mut s, "game_ntsync"));
        assert_eq!(get_bool(&s, "game_ntsync"), Some(!was));
        let after = json(&s);
        for (k, v) in &before {
            if k != "gameNtsync" {
                assert_eq!(after.get(k), Some(v), "{k} changed when only gameNtsync was flipped");
            }
        }
        assert!(toggle_field(&mut s, "game_ntsync"));
        assert_eq!(json(&s), before, "twice is back where it started");
        assert!(!toggle_field(&mut s, "no_such_field"));
    }

    #[test]
    fn a_number_row_clamps_and_snaps_to_its_step() {
        let mut s = Settings::default();
        assert!(set_int(&mut s, "dock_size", 47.0));
        assert_eq!(get_int(&s, "dock_size"), Some(48), "47 snaps to the step of 4");
        assert!(set_int(&mut s, "dock_size", 500.0));
        assert_eq!(get_int(&s, "dock_size"), Some(64), "clamped to the top");
        assert!(set_int(&mut s, "dock_size", -5.0));
        assert_eq!(get_int(&s, "dock_size"), Some(24), "and the bottom");
        assert!(!set_int(&mut s, "game_vrr", 1.0), "a yes/no is not a number");
        assert!(!set_int(&mut s, "nonsense", 1.0));
    }

    #[test]
    fn the_rows_are_found_by_settings_search() {
        let hits = crate::setindex::search("tearing");
        assert!(hits.iter().any(|e| e.label == "разрывы (tearing)"), "a schema row is in the search");
        assert!(crate::setindex::tab_has_hit("games", "proton"), "and its tab lights up");
    }

    /// a default changes on purpose or not at all: `shell/data/defaults.json` is the record (neri-shell config example | grep -v '^\s*//')
    #[test]
    fn a_default_changes_only_when_the_record_does() {
        let text = include_str!("../data/defaults.json");
        let rec: serde_json::Value = serde_json::from_str(text).expect("defaults.json is JSON");
        let rec = rec.as_object().unwrap();
        let now = defaults();
        let tidy = |v: &serde_json::Value| -> String { crate::cli::tidy_for_tests(v) };
        let mut changed = vec![];
        for (k, v) in &now {
            match rec.get(k) {
                Some(r) if tidy(r) == tidy(v) => {}
                Some(_) => changed.push(format!("{k} (changed)")),
                None => changed.push(format!("{k} (new: add it to shell/data/defaults.json)")),
            }
        }
        for k in rec.keys() {
            if !now.contains_key(k) {
                changed.push(format!("{k} (removed)"));
            }
        }
        assert!(changed.is_empty(), "defaults differ from shell/data/defaults.json: {changed:?}. If it is on purpose: neri-shell config example | grep -v '^\\s*//' > shell/data/defaults.json");
    }
}

/// the schema as JSON, with the default and the current value of each row: what `neri-shell config schema` prints
pub fn export_json(cur: &Settings) -> String {
    let def = Settings::default();
    let rows: Vec<serde_json::Value> = ROWS
        .iter()
        .map(|r| {
            let (kind, extra, d, c) = match r.kind {
                Kind::Bool => ("bool", serde_json::json!({}), serde_json::json!(get_bool(&def, r.field)), serde_json::json!(get_bool(cur, r.field))),
                Kind::Int { min, max, step, unit } => ("int", serde_json::json!({"min": min, "max": max, "step": step, "unit": unit}), serde_json::json!(get_int(&def, r.field)), serde_json::json!(get_int(cur, r.field))),
            };
            serde_json::json!({
                "key": r.key, "page": r.tab, "label": crate::i18n::tr(r.label), "hint": r.hint, "kind": kind, "range": extra,
                "default": d, "value": c, "level": format!("{:?}", r.level).to_lowercase(),
            })
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({ "settings": rows })).unwrap_or_default()
}

#[cfg(test)]
mod export_tests {
    use super::*;

    #[test]
    fn the_export_lists_every_row_with_its_default() {
        let v: serde_json::Value = serde_json::from_str(&export_json(&Settings::default())).unwrap();
        let a = v["settings"].as_array().unwrap();
        assert_eq!(a.len(), ROWS.len());
        let dock = a.iter().find(|r| r["key"] == "dockSize").unwrap();
        assert_eq!((dock["kind"].as_str(), dock["default"].as_i64(), dock["range"]["max"].as_i64()), (Some("int"), Some(40), Some(64)));
        assert!(a.iter().all(|r| r["default"] == r["value"]), "with default settings every value is the default");
    }
}
