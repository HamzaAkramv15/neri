// Настройки шелла: ~/.config/neri/shell.json (до 3.0 — ~/.config/neri-shell.json, его переносит
// dirs.rs, а до переноса читается он). Меняются в панели настроек (Super+S),
// перетаскиванием виджетов и руками — файл перечитывается на лету.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use neri_px::paths::{config_dir, data_dir, home, state_dir};

/// every write of the settings file goes through here: the file as it is now is snapshotted first (at most once in ten minutes),
/// so whatever a person does there is a way back (cfgsnap.rs)
/// may this file be written right now? In safe mode the shell runs on the DEFAULT settings, so writing its own settings file would
/// replace everything the person set with the defaults: it is refused (the file is left exactly as it is, as `Settings::load` promises).
pub fn may_write(path: &std::path::Path, settings: &std::path::Path, safe: bool) -> bool {
    !(safe && path == settings)
}

pub fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    write_checked(path, text, false)
}

/// K-05: removing something that is already gone is fine; any other failure is said on stderr (what, why, where) instead of being dropped
pub fn rm_file(p: impl AsRef<std::path::Path>) {
    let p = p.as_ref();
    if let Err(e) = std::fs::remove_file(p) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("neri: could not remove {}: {e}", p.display());
        }
    }
}

/// K-05: set the mode of a file or folder; a failure is said on stderr
pub fn chmod(p: impl AsRef<std::path::Path>, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let p = p.as_ref();
    if let Err(e) = std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)) {
        eprintln!("neri: could not set the mode of {}: {e}", p.display());
    }
}

/// K-05: write bytes that are not settings (a clipboard entry, a small mark); the failure is said on stderr with what it was
pub fn put_bytes(p: impl AsRef<std::path::Path>, data: impl AsRef<[u8]>, what: &str) {
    let p = p.as_ref();
    if let Err(e) = std::fs::write(p, data) {
        eprintln!("neri: {what}: {e} ({})", p.display());
    }
}

/// K-05: the same for a folder and everything in it
pub fn rm_dir(p: impl AsRef<std::path::Path>) {
    let p = p.as_ref();
    if let Err(e) = std::fs::remove_dir_all(p) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("neri: could not remove {}: {e}", p.display());
        }
    }
}

/// K-05: a folder that cannot be made says so (the write that follows would fail with a less helpful message)
pub fn mkdirs(p: impl AsRef<std::path::Path>) {
    let p = p.as_ref();
    if let Err(e) = std::fs::create_dir_all(p) {
        eprintln!("neri: could not create {}: {e}", p.display());
    }
}

/// SE-3: the same for a file only its owner should read (mode 0600)
fn write_atomic_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    write_checked(path, text, true)
}

/// does a write to this path go through the niri config safety net? Whoever writes it and whatever mode it gets: a part that breaks niri's config is
/// refused in every case
pub(crate) fn guarded(path: &std::path::Path) -> bool {
    crate::cfgguard::watches(path)
}

fn write_checked(path: &std::path::Path, text: &str, private: bool) -> std::io::Result<()> {
    // the safety net: a part of neri's niri config that makes the whole config invalid is put back (cfgguard.rs)
    // (SECURITY-REVIEW 2026-12-23: this used to be `!private &&`, and write_state is always private, so the parts written through it skipped the net)
    if guarded(path) {
        return crate::cfgguard::write(path, text);
    }
    if !may_write(path, &settings_path(), crate::crashlog::safe()) {
        eprintln!("neri: safe mode: {} is not written (your settings are kept as they are)", path.display());
        return Ok(());
    }
    if path == settings_path() {
        crate::cfgsnap::before_write();
    }
    if private {
        neri_px::paths::write_atomic_private(path, text)
    } else {
        neri_px::paths::write_atomic(path, text)
    }
}

/// K-05: a write of state the person depends on (settings, the last good copy, a pending display revert). The error is not dropped:
/// it says what was being saved, why it failed and where, in words a person can act on (disk full, no permission, read-only), and goes
/// to stderr too. Safe mode still refuses silently-by-design to write the settings file (write_atomic says so itself).
pub fn write_state(path: &std::path::Path, text: &str, what: &str) -> Result<(), String> {
    write_atomic_private(path, text).map_err(|e| {
        let why = match e.raw_os_error() {
            Some(28) => "the disk is full".to_string(),
            Some(30) => "the folder is read-only".to_string(),
            Some(13) | Some(1) => "no permission to write there".to_string(),
            Some(122) => "the disk quota is used up".to_string(),
            _ => e.to_string(),
        };
        let m = format!("{what}: {why} ({})", path.display());
        eprintln!("neri: {m}");
        m
    })
}

pub fn settings_path() -> PathBuf {
    neri_px::paths::shell_settings()
}

/// анимация одной группы панелей (настройки → анимации): узор появления и закрытия ("" — общий
/// `reveal`, "none" — сразу), множитель длительности, движение (всплытие, въезд карточек)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Anim {
    pub open: String,
    pub close: String,
    pub speed: f32,
    pub motion: bool,
}

impl Default for Anim {
    fn default() -> Self {
        Anim { open: String::new(), close: String::new(), speed: 1.0, motion: true }
    }
}

/// группы анимаций: id (ключ в `anims`), имя, что в неё входит, длительность открытия в мс при ×1
pub const ANIM_GROUPS: [(&str, &str, &str, f32); 6] = [
    ("windows", "окна", "запуск, настройки, питание, обои", 190.0),
    ("popups", "всплывашки бара", "звук, сеть, музыка, календарь", 160.0),
    ("menus", "меню", "трей, док, окна, виджеты", 120.0),
    ("notifs", "уведомления", "карточки и громкость (OSD)", 140.0),
    ("widgets", "виджеты", "на столе и их панель", 240.0),
    ("dock", "док", "появление и скрытие", 170.0),
];
/// узоры проявления: id и имя ("" — как везде)
pub const REVEALS: [&str; 7] = ["dither", "scan", "noise", "wipe", "blocks", "fade", "none"];
/// шаги длительности группы
pub const ANIM_SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

fn is_zero(v: &i32) -> bool {
    *v == 0
}
fn is_unset(v: &i32) -> bool {
    *v < 0
}
fn is_zero_f(v: &f32) -> bool {
    *v == 0.0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Widget {
    pub id: u32,
    /// clock | graph | net | media | cal | note
    pub kind: String,
    pub on: bool,
    pub x: i32,
    pub y: i32,
    /// graph: cpu | ram | temp | gpu | swap
    pub source: String,
    /// bars | line | blocks | wave | dots
    pub style: String,
    /// scroll | rise | flicker | none
    pub anim: String,
    /// s | m | l
    pub size: String,
    /// accent | bright | ok | warn | text
    pub color: String,
    /// подложка-панель или прямо по обоям
    pub frame: bool,
    pub label: bool,
    /// часы: секунды, дата; заметка: текст
    pub seconds: bool,
    pub date: bool,
    pub text: String,
    /// id раскладки (layouts.rs), из которой виджет пришёл; пусто — поставлен вручную. Новая раскладка заменяет виджеты прежней
    pub layout: String,
    /// стиль подложки этого виджета (widgetpanel::STYLES); пусто — общий
    pub panel: String,
    /// дизайн этого вида виджета (widgetkind::Kind::designs): своя вёрстка, а не только подложка; пусто — классический, как был
    #[serde(skip_serializing_if = "String::is_empty")]
    pub design: String,
    /// свой размер карточки в px (тянется за уголок в режиме расстановки); 0 — размер из набора s / m / l
    /// формат часов этого виджета: пусто — как в системе, «12» или «24»
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hours: String,
    /// свой шрифт виджета (семейство); пусто — как у шелла
    #[serde(skip_serializing_if = "String::is_empty")]
    pub font: String,
    /// цвет текста виджета (#rrggbb); пусто — по теме
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ink: String,
    /// own corner radius, border width (px), shadow (%), fill opacity (0.2..1) of this widget's plate; -1 / 0 = follow the global value
    /// (who wins is `widgetOverrideMode`)
    #[serde(skip_serializing_if = "is_unset")]
    pub radius: i32,
    #[serde(skip_serializing_if = "is_unset")]
    pub border: i32,
    #[serde(skip_serializing_if = "is_unset")]
    pub shadow: i32,
    #[serde(skip_serializing_if = "is_zero_f")]
    pub alpha: f32,
    /// blur behind this widget's own rectangle: -1 as the global `widgetBlur`, 0 off, 1 on
    #[serde(skip_serializing_if = "is_unset")]
    pub blur: i32,
    /// seconds between redraws of the live parts (0 = every second, the default)
    #[serde(skip_serializing_if = "is_zero")]
    pub refresh: i32,
    #[serde(skip_serializing_if = "is_zero")]
    pub cw: i32,
    #[serde(skip_serializing_if = "is_zero")]
    pub ch: i32,
    /// положение в долях монитора (0..1; -1 — ещё не посчитано): при смене разрешения или масштаба виджет остаётся на «том же месте» экрана
    pub fx: f32,
    pub fy: f32,
}

impl Default for Widget {
    fn default() -> Self {
        Widget {
            id: 0,
            kind: "clock".into(),
            on: true,
            x: -1,
            y: -1,
            source: "cpu".into(),
            style: "bars".into(),
            anim: "scroll".into(),
            size: "m".into(),
            color: "accent".into(),
            frame: true,
            label: true,
            seconds: true,
            date: true,
            text: String::new(),
            layout: String::new(),
            panel: String::new(),
            design: String::new(),
            hours: String::new(),
            font: String::new(),
            ink: String::new(),
            radius: -1,
            border: -1,
            shadow: -1,
            alpha: 0.0,
            blur: -1,
            refresh: 0,
            cw: 0,
            ch: 0,
            fx: -1.0,
            fy: -1.0,
        }
    }
}

impl Widget {
    pub fn new(id: u32, kind: &str) -> Widget {
        let mut w = Widget { id, kind: kind.into(), ..Default::default() };
        crate::widgetkind::apply_defaults(&mut w);
        w
    }

    /// a widget the owner adds: no plate unless its kind is a card by nature (sky, state, week...); the plate is a choice, never a default
    pub fn fresh(id: u32, kind: &str) -> Widget {
        let mut w = Widget::new(id, kind);
        w.frame = crate::widgetkind::get(kind).is_some_and(|k| k.card);
        w
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// язык интерфейса: "" — по языку системы, иначе код из neri_px::i18n::LANGS ("ru", "en", "pt-BR", "de"…)
    pub lang: String,
    // цвет: пресет или свой акцент (#rrggbb, пусто — пресет)
    pub palette: String,
    pub accent: String,
    pub tint: f32,
    /// светлая тема (бумага вместо графита) для шелла и всего, что красит recolor
    pub light: bool,
    /// общий вид всех модулей (style.json): neri — пиксельный, plain — нейтральный
    pub preset: String,
    /// the look: orbit (the new look: tokens, glass, rounded), hybrid (what Neri was before), pixel (a name kept for the pixel-only design), plain.
    /// Empty or unknown: read from `preset`. `set_look` keeps `preset` and the companions in step
    pub look: String,
    /// the version of the look migration: 1 = the file was checked once (`migrate_look`); an old file without it is checked on its next start
    pub look_v: u32,
    /// the design of the Settings window: "orbit" (the default: sidebar sections, cards, Orbit controls, whatever the look is), "auto" (flat only when the
    /// look itself is flat) or "classic" (the old pages)
    pub settings_look: String,
    /// the motion module's spring (stiffness 150, damping 18) in place of the out-cubic ease for movement
    pub motion_spring: bool,
    /// notch | round | square; пусто — как у пресета
    pub corners: String,
    /// радиус скругления; -1 — как у пресета
    pub radius: i32,
    /// hard | soft | none; пусто — как у пресета
    pub shadow: String,
    /// свои цвета поверх выведенных из акцента (ключи — как в palette.json)
    pub colors: std::collections::BTreeMap<String, String>,

    // вид
    pub glass: f32,
    /// the readability guard (K-12): text on a see-through panel gets a backing (the panel keeps the opacity chosen, at any value) and the quieter text colours keep their contrast; off: neither, the full
    /// range of the sliders and the palette's own colours
    pub readability_guard: bool,
    /// яркость панелей: 0 — графит почти чёрный, 1 — заметно светлее
    pub lift: f32,
    /// плотность карточек, графиков и полей внутри панелей
    pub inner: f32,
    /// затемнение стола под меню и настройками
    pub dim: f32,
    pub blur_shell: bool,
    pub blur_term: bool,
    /// сила размытия niri, 1–8: проходы и смещение (blur_params); 3 — как было до настройки
    pub blur_strength: i32,
    /// xray (по умолчанию у niri): размывается только обои, окна за панелью видны резко; выкл —
    /// размывается всё под панелью, и вид не зависит от того, есть ли за ней окно. Дороже для видеокарты
    pub blur_xray: bool,
    /// значки шелла: "" — по виду (линейные у Orbit и нейтрального, пиксельные у остальных), line — линейные
    /// (px::vicon, ~130 значков, штрих 1,5 px на 16), pixel — битмапы 7×7; "normal" — прежнее имя line
    pub icon_style: String,
    /// kitty запускает fish, если он стоит: подсказки по истории и подсветка из коробки (kitty.conf:
    /// только терминал, оболочка входа не меняется). Выкл — kitty берёт обычную оболочку
    pub terminal_fish: bool,
    pub animations: bool,
    /// множитель длительности анимаций: 0.5 — быстрее, 2 — медленнее
    pub anim_speed: f32,
    /// узор проявления: dither | scan | noise | wipe | blocks (neri-px gfx::Reveal)
    pub reveal: String,
    /// крупность клеток проявления, 1–4
    pub reveal_grain: i32,
    /// закрывать панели с анимацией (иначе — сразу)
    pub anim_close: bool,
    /// как niri открывает и закрывает окна: look (решает вид) | dissolve | fade | off (winanim.rs)
    pub window_anim: String,
    /// свои анимации групп панелей (ANIM_GROUPS); нет ключа — как везде
    pub anims: std::collections::BTreeMap<String, Anim>,
    /// строки развёртки поверх панелей шелла
    pub scanlines: bool,
    /// CRT: how dark the dark lines are, percent (22 = the classic look; on a light theme it is scaled down as before)
    pub crt_strength: i32,
    /// CRT: logical rows (or columns) in one line, 1-4
    pub crt_pitch: i32,
    /// CRT: RGB aperture grille, percent (0 = off)
    pub crt_grille: i32,
    /// CRT: darkening of the corners of a panel, percent (0 = off)
    pub crt_vignette: i32,
    /// CRT: vertical lines instead of horizontal ones
    pub crt_vertical: bool,
    /// CRT on the bar
    pub crt_bar: bool,
    /// CRT on windows, menus and popups
    pub crt_panels: bool,
    /// CRT lines are weaker on a light theme (the old behaviour)
    pub crt_auto: bool,
    /// лёгкий режим для слабых и виртуальных машин (lite.rs): без размытия, без анимаций шелла
    /// и niri, неактивные окна непрозрачные; свои настройки эффектов при этом не меняются
    pub lite: bool,
    /// части neri в конфиге niri (niricfg.rs): вид niri от neri, клавиши, правила окон, цвета и
    /// курсор, экраны. Выключенная часть просто не включается в neri.kdl: тогда решает твой config.kdl
    pub niri_look: bool,
    pub niri_keys: bool,
    pub niri_rules: bool,
    pub niri_colors: bool,
    pub niri_screens: bool,
    /// мышь: скорость указателя -1..1 (0 — как задано системой) и плавное ускорение (выкл — ровно, как рука; так было всегда)
    pub mouse_speed: f32,
    pub mouse_accel: bool,
    /// тачпад: скорость, ускорение (вкл — как у libinput по умолчанию), касание вместо щелчка, прокрутка «как на телефоне»
    pub touchpad_speed: f32,
    pub touchpad_accel: bool,
    pub touchpad_tap: bool,
    pub touchpad_natural: bool,
    /// режим «стол»: все окна плавают, у каждого заголовок как в DE
    pub stacking: bool,
    pub titlebars: bool,
    /// режим «стол»: окно, отпущенное у края экрана, встаёт на половину, четверть или во весь экран (desk/snap.rs)
    pub desk_snap: bool,
    /// режим «стол»: кнопки окна слева (закрыть первой), как в macOS и Ubuntu
    pub title_left: bool,
    /// режим «стол»: панель задач внизу экрана (desk/taskbar.rs)
    pub desk_taskbar: bool,
    /// режим «стол»: полоса заголовка ниже (24 вместо 30 px), больше места окну
    pub desk_title_compact: bool,
    /// режим «стол»: край экрана с панелью задач: bottom, top, left, right (у бокового края — только значки)
    pub desk_taskbar_edge: String,
    /// режим «стол»: окна одной программы одной записью: never, when-full (когда тесно) или always
    pub desk_group: String,
    /// переключатель окон Alt+Tab рисует шелл (desk/switcher.rs), а не niri; выключен — работает встроенный niri
    pub desk_switcher: bool,
    /// режим «стол»: курсор на записи панели задач — рядом список названий окон записи
    pub desk_taskbar_list: bool,
    /// режим «стол»: у записей панели задач есть названия окон (выкл. — одни значки)
    pub desk_task_labels: bool,
    /// режим «стол»: кнопка «пуск» открывает меню (закреплённые, недавние, все программы); выключено — список программ лаунчера
    pub desk_start: bool,
    /// режим «стол»: правый край панели задач — трей, сеть и звук, часы, «показать стол»
    pub desk_tray: bool,
    /// режим «стол»: значки папки Desktop на столе (desk/icons.rs)
    pub desk_icons: bool,
    /// режим «стол»: значок корзины среди значков стола (открывает корзину; меню: очистить)
    pub desk_icons_trash: bool,
    /// размер значков стола: small, medium, large
    pub desk_icon_size: String,
    /// порядок значков стола: name, type, date, manual (свои места из перетаскивания)
    pub desk_icon_sort: String,
    /// режим «стол»: список «все программы» меню «пуск» — по алфавиту ("alpha") или по разделам ("category", desk/cats.rs)
    pub desk_start_order: String,
    /// что показывает Alt+Tab с шелла: windows (окна) или apps (программы, окна одной программы вместе)
    pub desk_switcher_mode: String,
    /// режим «стол»: с какого стиля начали (windows, macos, gnome или пусто): подсказка для кнопки, сами значения в соседних настройках
    pub desk_style: String,
    /// режим «стол»: где живёт модуль (module id -> значение, desk/place.rs); нет записи — как по умолчанию; панель задач, «пуск», трей и значки
    /// стола хранятся своими настройками выше, здесь остальные
    pub desk_place: std::collections::BTreeMap<String, String>,
    pub icon_theme: String,
    /// значки программ пиксельными: чистая сетка 16–30 клеток (neri-px pixelate)
    pub icon_pixel: bool,
    /// пиксельные значки — в 4 тонах палитры, а не в своих цветах
    pub icon_tint: bool,
    /// рамки значков (плитка со скруглением вокруг значка): auto (как задумано у места), on, off; для всех значков
    pub icon_frames: String,
    /// то же для одной программы или места шелла (neri_px::frames::APPS): files, view, play, shot, calc, monitor, bar, settings, games, notif, clipboard
    #[serde(default)]
    pub icon_frame_apps: std::collections::BTreeMap<String, String>,
    /// то же для вида состояния или тревоги (neri_px::frames::KINDS): empty, error, warn, unavailable, success, hint, loading, danger, info, critical
    #[serde(default)]
    pub icon_frame_kinds: std::collections::BTreeMap<String, String>,
    /// свои обои (путь); пусто — пиксельные обои из палитры
    pub wallpaper: String,
    /// папка выбора обоев (walls.rs); пусто — ~/Pictures/Wallpapers, папка текущих обоев или ~/Pictures
    pub wall_dir: String,
    /// избранные обои (пути): сердечко на карточке колоды и метка на ленте цветов
    #[serde(default)]
    pub wall_favs: Vec<String>,
    /// порядок колоды обоев: name — по имени, new — новые первыми
    #[serde(default)]
    pub wall_sort: String,
    /// пикселизация своих обоев: 1 — как есть, дальше клетки крупнее (wall::cell)
    pub wall_pixel: i32,
    pub wall_kanji: bool,
    /// "fill" — заполнить экран (лишнее обрезать), "fit" — вписать целиком, поля цвета фона
    pub wall_fit: String,
    /// окраска своих обоев: "" — как есть, "tint" — оттенок акцента, "palette" — тона палитры с дизерингом
    pub wall_tone: String,
    /// затемнение обоев к фону темы: 0 — нет, 0.8 — почти фон
    pub wall_dim: f32,
    /// the wallpaper deck (walls.rs): cards each side of the front one (2..6), their size (0.6..1.4), the darkening of the picture behind them
    /// (0..0.8) and how long the hand takes to slide to the next card (ms)
    pub wall_hand: i32,
    pub wall_card: f32,
    pub wall_deck_dim: f32,
    pub wall_slide: i32,
    /// the deck's cards: corner radius (-1 follows the look's), opacity (0.5..1, a floor so the colour rows stay readable) and shadow strength (0..100)
    pub wall_radius: i32,
    pub wall_card_alpha: f32,
    pub wall_shadow: i32,
    /// акцент (а с ним вся палитра) берётся из своих обоев
    pub wall_accent: bool,
    /// the second colour of a wallpaper palette (the theme's `bright` role: focus, on-states), set together with the accent when the colours follow the
    /// wallpaper; "" means derived from the accent as always. Only used while `wallAccent` is on
    pub accent2: String,
    /// схема палитры из обоев (wall.rs SCHEMES)
    pub wall_scheme: String,
    /// свои шаблоны, которые выключены (имена файлов в ~/.config/neri/templates)
    pub templates_off: Vec<String>,
    /// GTK 4 / libadwaita тоже в цветах палитры (при включённом gtk в themeApps)
    pub theme_gtk4: bool,
    /// обои выбирает skwd-wall (skwd.rs): рисует skwd-paper — свои прячутся, нет — картинку рисует шелл
    pub wall_skwd: bool,
    /// акцент и светлая / тёмная тема — из палитры skwd-wall
    pub wall_skwd_colors: bool,

    // бар: модули по сторонам и их порядок
    pub bar_left: Vec<String>,
    pub bar_center: Vec<String>,
    pub bar_right: Vec<String>,
    /// gauge | graph | number
    pub cpu_style: String,
    /// модуль temp: "full" — как цп и память (подпись, шкала или график), "compact" — столбик и число
    pub temp_style: String,
    /// трей: "icons" — значки в баре, "arrow" — одна стрелка, значки во всплывашке
    pub tray_mode: String,
    /// значки трея клетками в тонах палитры, как пиксельные значки дока и лаунчера (#19)
    pub tray_pixel: bool,
    /// модуль bat прячется от сети без зарядки: полная или держит порог заряда (#21)
    pub bat_hide_full: bool,
    /// the battery percentage in the bar: "always", "never", "unplugged" (only while on the battery) or "low" (only when it is 20 % or less)
    pub bar_bat_pct: String,
    /// the % sign after the number
    pub bar_bat_sign: bool,
    /// the volume number beside the speaker in the bar
    pub bar_vol_pct: bool,
    /// the number is drawn in the state colour (green charging, red low) instead of the plain text colour
    pub bar_bat_pct_color: bool,
    /// модуль privacy (privacy.rs): что из трёх он показывает
    pub privacy_mic: bool,
    pub privacy_cam: bool,
    pub privacy_screen: bool,
    /// чужие программы, которые recolor красит по палитре (THEME_APPS; настройки → цвет → программы,
    /// установщик); выключенную neri не трогает. До 2.7 — appThemes: foot, cava, starship сверх остальных
    pub theme_apps: Vec<String>,
    pub clock_seconds: bool,
    pub clock_date: bool,
    /// часы в 12-часовом формате с AM/PM (бар, панель управления, календарь, виджет, экран блокировки)
    pub clock12: bool,
    /// короткая дата в баре: dm «пн 17.11» | md «Mon 11/17» | iso «2026-11-17»
    pub date_style: String,
    /// характер: off — молчит, quiet — о системных событиях, playful — ещё пустые панели
    pub personality: String,
    /// кофе включается само, пока окно на весь экран
    pub caffeine_auto: bool,
    /// «остров»: уведомления и OSD пилюлей вверху по центру, под баром; false — карточки, как раньше
    pub island: bool,
    /// профиль питания на батарее и от сети: пусто — не трогать; power-saver, balanced, performance
    pub profile_battery: String,
    pub profile_ac: String,
    /// animations stand still while the power profile is power-saver (animated widgets, transitions): the battery lasts longer
    pub saver_calm: bool,
    /// the RGB keyboard takes the colour of the kind of program in front of you (kbdcolor.rs; ASUS laptops with asusd); off: not touched, and the
    /// colours you had are put back
    pub kbd_adaptive: bool,
    /// what the adaptive keyboard follows: "screen" (the colours on the screen, the focused window leading), "window" (only the focused window) or "program" (the kind of program in front of you)
    pub kbd_adapt_mode: String,
    /// how the colour is turned into keyboard light: "accurate", "natural" (default), "vivid", "cinematic" or "subtle"
    pub kbd_adapt_profile: String,
    /// how often the screen is looked at: "eco" (once a second at most), "balanced" (twice a second, default) or "fast" (four times a second)
    pub kbd_adapt_rate: String,
    /// the keyboard's response correction, 1.0 to 3.0 (1.0: none): colour bytes are raised to this power before they are sent; `neri-shell kbd-probe --ramp` shows which value suits the LEDs
    pub kbd_adapt_gamma: f32,
    /// how colourful the adaptive keyboard is on top of its look, 0.0 to 2.0 (1.0: the look as it is); chroma in OKLab, the hue is never touched
    pub kbd_adapt_saturation: f32,
    /// how bright the adaptive keyboard is on top of its look, 0.3 to 1.5 (1.0: the look as it is)
    pub kbd_adapt_brightness: f32,
    /// what the screen mode does on battery: "slower" (looks half as often, and stops below 20 %: default), "same" or "off"
    pub kbd_adapt_battery: String,
    /// с какого дня начинается неделя в календаре: mon | sun | sat
    pub week_start: String,
    /// выходные в календаре: satsun — суббота и воскресенье, frisat — пятница и суббота (Египет, Ближний Восток)
    pub weekend: String,
    /// дата по хиджре в календаре (табличный календарь, справочно)
    pub hijri: bool,
    /// номера недель слева в календаре (ISO 8601, по четвергу строки)
    pub week_numbers: bool,
    /// арабско-индийские цифры (٠١٢٣) вместо 0123 во всём тексте
    pub arabic_digits: bool,
    pub task_width: i32,
    /// разделитель-модуль "sep": dots | line | blocks | gap
    pub bar_sep: String,
    /// ширина места под разделитель, px
    pub bar_sep_w: i32,
    /// border | accent | dim
    pub bar_sep_color: String,
    /// промежуток между модулями, px
    pub bar_gap: i32,
    /// от левого и правого края бара до крайних модулей, px
    pub bar_pad_l: i32,
    pub bar_pad_r: i32,
    /// от модулей по бокам до списка окон (и модулей середины), px
    pub bar_mid: i32,
    /// между кнопками окон, px
    pub bar_task_gap: i32,
    /// версия раскладки бара: 0 — разделители ещё ставились сами по группам (переносим)
    #[serde(default)]
    pub bar_v: u32,
    /// бар отдельной плашкой: отступ от краёв экрана, рамка со всех сторон, тень
    pub bar_float: bool,
    /// раздельный бар: три отдельные плашки (левая группа, середина, правая) с просветами между ними; остров — середина
    pub bar_split: bool,
    /// раздельный бар «таблетками»: каждая группа между разделителями — своя плашка (идея bnsplits, BN1)
    pub bar_pills: bool,
    /// плашка таблеток: "group" — на каждую группу между разделителями, "module" — на каждый модуль (панель из отдельных капсул)
    pub bar_pill_unit: String,
    /// размытие под баром и всплывашками от него (niri размывает всю поверхность целиком, а силу задаёт глобально)
    pub bar_blur: bool,
    /// блик у кромки плашки и глянец стиля «иней»
    pub bar_highlight: bool,
    /// Wi-Fi, Bluetooth and sound as round ring buttons (ring in the state colour)
    pub bar_ring: bool,
    /// a small clock glyph and a thin divider in the clock module
    pub bar_clock_glyph: bool,
    /// тень плашки бара: сила в % от задуманной стилем (0 — без тени), размер (px) и сдвиг вниз (px)
    pub bar_shadow: i32,
    pub bar_shadow_size: i32,
    pub bar_shadow_dy: i32,
    /// столы в баре: "boxes" — клетки, "dots" — точки с длинной активной, "numbers" — цифры, "circles" — кружки
    pub bar_ws_style: String,
    /// отклик модуля на наведение: "module" — как задумал модуль, "soft" — мягкая подсветка под ним, "line" — линия акцента снизу, "none"
    pub bar_hover: String,
    /// стиль плашки плавающего и раздельного бара (widgetpanel::STYLES); пусто — классический вид темы
    pub bar_panel: String,
    /// шрифт бара (семейство; пусто — как у шелла), цвет текста и акцента бара (#rrggbb; пусто — по теме), прозрачность плашки (0 — по стилю)
    /// свободная расстановка: модули бара можно перетаскивать куда угодно; сдвиги (px) от обычного места по модулям. Выключена — бар как задумано
    /// форма бара: пусто — обычная (полоса, плавающая, раздельная); «hug» — полоса с вогнутыми «ушами» в нижних углах; «notch» — плашка у середины
    /// верхнего края с «ушами» по бокам. Только у бара сверху
    pub bar_shape: String,
    /// выемка: по содержимому (вкл) или шириной bar_width_pc (тогда в плашке остаётся место для острова)
    pub bar_notch_fit: bool,
    /// выемка живая (динамический остров): вместо часов музыка, событие или время; открывается карточкой с вкладками. Выкл — только плашка
    pub bar_notch_dynamic: bool,
    /// выемка внутри бара: у середины любого верхнего бара (полоса, плавающий, раздельный, таблетки, hug) вместо группы «по центру» — остров со своими
    /// модулями, раскрывающийся карточкой
    pub bar_notch: bool,
    /// прозрачность выемки: 0 — как у бара, иначе 0,2..1
    pub bar_notch_alpha: f32,
    /// размытие под выемкой (если композитор его даёт)
    pub bar_notch_blur: bool,
    pub bar_notch_border: bool,
    pub bar_notch_shadow: bool,
    /// заливка: "" — как у бара, "dark" — тёмная, "accent" — цвет акцента
    pub bar_notch_color: String,
    /// стиль плашки выемки ("" — как у бара), цвет текста и акцента в ней ("" — как у бара)
    pub bar_notch_panel: String,
    pub bar_notch_ink: String,
    pub bar_notch_accent: String,
    /// скорость анимации: "off", "fast", "normal", "slow"
    pub bar_notch_speed: String,
    /// скругление нижних углов, px
    pub bar_notch_radius: i32,
    /// свои модули выемки (четвёртая строка в редакторе бара): живая часть «notchdyn», индикаторы и всё, что захочешь
    pub bar_notch_mods: Vec<String>,
    /// что показывает живая часть: "auto" — музыку, пока играет, иначе часы; "clock" — только часы; "music" — только музыку
    pub bar_notch_show: String,
    /// плашка закрытой выемки в баре: "auto" — как у бара (в раздельном есть, в сплошном нет), "always" — всегда, "never" — никогда
    pub bar_notch_plate: String,
    /// наименьшая ширина закрытой выемки в баре, px (0 — по содержимому) и поля внутри неё
    pub bar_notch_width: i32,
    pub bar_notch_pad: i32,
    /// как открывается: «hover» — при наведении, «click» — по щелчку
    pub bar_notch_open: String,
    /// icon design of the bar's modules: "" follows `iconStyle`, else one of baricons::IDS (line, bold, filled, capsule, badge, tile, pixel)
    pub bar_icon_style: String,
    /// a design for one module (module id -> design id); a module without an entry uses `bar_icon_style`
    pub bar_icon_styles: std::collections::BTreeMap<String, String>,
    /// the container behind each bar icon: a shape (baricons::SHAPES, "" none) for the bar, per icon, and a fill ("" none, soft, accent, glass)
    pub bar_icon_shape: String,
    pub bar_icon_shapes: std::collections::BTreeMap<String, String>,
    pub bar_icon_fill: String,
    pub bar_icon_fills: std::collections::BTreeMap<String, String>,
    /// what stands behind each bar module: "" or "none", or one of modchip::IDS; `bar_module_styles` has single modules' own
    pub bar_module_style: String,
    pub bar_module_styles: std::collections::BTreeMap<String, String>,
    /// the space between modules: "compact", "" (normal) or "roomy"
    pub bar_density: String,
    /// keep every zone of the bar in alphabetical order (by the shown name) after each drop
    pub bar_sort_alpha: bool,
    pub bar_free: bool,
    pub bar_dx: std::collections::BTreeMap<String, i32>,
    pub bar_dy: std::collections::BTreeMap<String, i32>,
    pub bar_font: String,
    pub bar_ink: String,
    pub bar_accent: String,
    pub bar_alpha: f32,
    /// всплывающие панели (сеть, звук, календарь…) и док — как у бара: стиль, прозрачность, цвета и шрифт
    pub popup_follow_bar: bool,
    /// их своя прозрачность: 0 — как у бара (не ниже 60 %), иначе 0,2..1
    pub popup_alpha: f32,
    /// скругление, рамка (-1 — как у бара), сила тени в % и размытие всплывашек и дока
    pub popup_radius: i32,
    pub popup_border: i32,
    pub popup_shadow: i32,
    pub popup_blur: bool,
    /// своя прозрачность лаунчера, шпаргалки и меню питания: 0 — как «плотность панелей», иначе 0,2..1
    pub window_alpha: f32,
    /// радиус скругления плашек бара, px (-1 — как задумано стилем или темой)
    pub bar_radius: i32,
    /// толщина рамки плашек бара, px (-1 — как задумано)
    pub bar_border: i32,
    /// просвет между плашками раздельного бара, px
    pub bar_split_gap: i32,
    /// подсветка клавиатуры: keep — не трогать, idle — гаснет при простое, idle_battery — при простое на батарее (по умолчанию)
    pub kbd_light: String,
    /// через сколько секунд простоя гаснет подсветка
    pub kbd_idle_secs: u32,
    /// ширина бара в процентах ширины монитора (100 — во всю ширину; меньше — по центру)
    pub bar_width_pc: i32,
    /// отступ плавающего бара от краёв экрана, px
    pub bar_margin: i32,
    /// толщина бара, px (у бара сбоку — ширина столбца)
    pub bar_height: i32,
    /// экраны с баром (имена niri: DP-2, eDP-1); пусто — все. Нет ни одного из них — тоже все (#8)
    pub bar_outputs: Vec<String>,
    /// модули середины: "center" — по центру бара, "after-left" — сразу за левыми
    pub bar_center_align: String,
    /// край экрана с баром: "top" или "bottom"
    pub bar_pos: String,

    // экран входа (neri-greet: login.rs выкладывает их в look.json)
    /// "list" — пользователи списком, "name" — имя вводят сами (список не показывается)
    pub greet_users: String,
    /// обои экрана входа: "desktop" — как на столе, "pixel" — пиксельные из палитры, "plain" — цвет темы
    pub greet_wall: String,
    /// своя картинка экрана входа (greetWall = "image"): путь; пусто или файла нет — как на столе
    pub greet_wall_file: String,
    /// плотность вуали над обоями экрана входа (0.2–0.9)
    pub greet_dim: f32,
    pub greet_clock: bool,
    /// формат часов на экране входа: "" — как на столе (clock12), "12" или "24"
    pub greet_hour: String,
    /// ночной свет и на экране входе, если он включён на столе
    pub greet_night: bool,
    pub greet_host: bool,
    /// кнопки сна, перезагрузки и выключения (там, где их пускает logind)
    pub greet_power: bool,
    /// погасить мониторы экрана входа через столько минут простоя (0 — никогда)
    pub greet_off: u32,
    pub greet_numlock: bool,

    // система
    pub lock_after: u32,
    /// запирать экран перед любым сном: крышка, systemctl suspend, таймер системы (sleep.rs)
    pub lock_sleep: bool,
    /// OSD при смене яркости подсветки (ноутбук; bright.rs)
    pub osd_bright: bool,
    /// остров: показывать новый трек (media.rs)
    pub island_media: bool,
    /// остров: тихие сообщения (срочность 0, без хода работы) идут молча в историю, без таблетки и карточки
    pub island_calm: bool,
    /// как приходит уведомление при острове: pill (только таблетка, карточка по наведению), card (карточка у длинных, как раньше), both
    pub notif_style: String,
    /// что раскрывает карточку из таблетки: hover, click, never
    pub notif_drop_on: String,
    /// тихие обстоятельства (набор текста, полный экран, игра): срочные не падают сами, а ждут таблеткой
    pub notif_quiet: bool,
    /// программы, чьи карточки падают сразу (через запятую, как notifMuted)
    pub notif_always_drop: String,
    /// остров: кнопки «позже» и «закрыть» (и пауза и дальше у трека) под курсором
    pub island_hover: bool,
    /// остров: вид (plate — плашка бара, notch — тёмное тело выемки, capsule — круглая капсула)
    pub island_style: String,
    /// остров: своя непрозрачность плашки (0 — как у бара)
    pub island_alpha: f32,
    /// остров: свой радиус углов, px (-1 — как общий `radius`/вид)
    pub island_radius: i32,
    /// остров: своя тень, % (-1 — как у бара)
    pub island_shadow: i32,
    /// остров: размытие под плашкой (-1 — как у бара, 0 — нет, 1 — да)
    pub island_blur: i32,
    /// остров: скорость анимации (1 — как обычно)
    pub island_speed: f32,
    /// остров: громкость, яркость и раскладка показываются на нём (иначе — отдельной всплывашкой)
    pub island_osd: bool,
    /// плитки панели управления (control.rs TILES), по порядку
    pub control_tiles: Vec<String>,
    pub screen_off_after: u32,
    pub dnd: bool,
    pub notif_timeout: u32,
    /// где карточки уведомлений: top-right | top-left | top | bottom-right | bottom-left | bottom
    pub notif_pos: String,
    /// где OSD громкости и яркости: bottom | top | center
    pub osd_pos: String,
    /// отступ карточек уведомлений от края экрана (от бара, если он у того края), px (#8)
    pub notif_offset: i32,
    /// отступ OSD от края экрана (сверху — от низа бара), px; по центру не нужен (#8)
    pub osd_offset: i32,

    /// шторка для трансляций (curtain.rs): "blur", "pixels", "wall"; клетка пикселей в px
    pub curtain_style: String,
    pub curtain_cell: i32,

    // плавающие окна
    pub float_media: bool,
    pub float_pip: bool,
    /// свои app-id через запятую
    pub float_apps: String,
    /// программы, чьи уведомления не всплывают, а сразу идут в историю (через запятую, без учёта регистра)
    pub notif_muted: String,
    /// программы, которых не видят зрители трансляций (app-id через запятую): чёрные в показе экрана
    pub cast_hide: String,
    pub float_w: f32,
    pub float_h: f32,
    /// отступы окон (niri gaps/struts, пишутся в rules.kdl): между окнами и от краёв экрана
    /// (сверху — от бара), px
    pub win_gap: i32,
    pub win_left: i32,
    pub win_right: i32,
    pub win_top: i32,
    pub win_bottom: i32,
    /// скругление углов окон, px (0 — прямые); игры и окна на весь экран — всегда прямые
    pub win_radius: i32,
    /// рамка окна, px (0 — без рамки)
    pub win_border: i32,

    // док
    pub dock: bool,
    /// bottom | top | left | right
    pub dock_side: String,
    /// never | smart | always
    pub dock_hide: String,
    pub dock_size: i32,
    /// the gap between the dock and the screen edge, px
    pub dock_margin: i32,
    /// анимация значков при наведении: grow | wave | lift | none
    pub dock_anim: String,
    /// прыжок значка при запуске
    pub dock_bounce: bool,
    pub dock_labels: bool,
    /// числа и полосы прогресса на значках (от самих программ по шине и из уведомлений)
    pub dock_badges: bool,
    /// на сколько пикселей растёт значок под курсором (0 — не растёт)
    pub dock_zoom: i32,
    /// the dock's own corner radius, px; -1 follows the global radius (Orbit look)
    pub dock_radius: i32,
    /// its border, px; -1 follows the theme
    pub dock_border: i32,
    /// its shadow strength, %; -1 follows the theme
    pub dock_shadow: i32,
    /// its opacity, %; 0 follows the popup opacity
    pub dock_alpha: i32,
    /// the compositor's blur behind it
    pub dock_blur: bool,
    pub dock_running: bool,
    pub dock_launcher: bool,
    pub dock_trash: bool,
    pub dock_pins: Vec<String>,

    // курсор: neri (пиксельный в палитре) | system
    pub cursor: String,
    pub cursor_size: i32,
    /// UI-шрифт программ (GTK, Qt, kitty, браузер), px по сетке Tiny5: 0 — по экрану, 16 | 24 | 32
    pub font_size: i32,
    /// доступность: высокая контрастность (текст ≥ 7:1, рамки заметны, подложки непрозрачные) и «меньше движения» (без анимаций)
    pub high_contrast: bool,
    pub reduce_motion: bool,
    // шрифты (вкладка «шрифты»): семейства fontconfig, "" — по умолчанию
    /// шелл: "" — Tiny5 (пиксельный)
    pub font_shell: String,
    /// neri-files и neri-view: "" — как у шелла
    pub font_files: String,
    pub font_view: String,
    /// программы (GTK, Qt): "" — Tiny5, "sans" — системный, иначе семейство
    pub font_ui: String,
    /// терминал: "" — Monocraft / Terminess, иначе семейство
    pub font_mono: String,
    /// кегль для не пиксельных шрифтов программ, pt: 0 — 11
    pub font_pt: i32,
    /// браузеры Firefox-семейства: меню ПКМ, списки и подсказки в палитре
    pub browser_menus: bool,
    /// и пиксельный шрифт в интерфейсе браузера (не на страницах)
    pub browser_font: bool,

    // виджеты рабочего стола
    pub widgets: Vec<Widget>,
    /// виджеты без подложки — в тон обоям под ними: на светлом месте тёмный текст, на тёмном
    /// светлый, и жёсткая тень у букв (widgets.rs)
    pub widget_contrast: bool,
    /// вид подложек виджетов: plain — как есть, reef — рифовый (линия воды сверху, пузырьки в углу), под обои по умолчанию
    pub widget_look: String,
    /// стиль подложек виджетов (widgetpanel::STYLES): glass, frost, solid, pixel, outline, glow
    pub widget_panel: String,
    /// непрозрачность подложки 0.2…1.0; 0 — как задумано стилем
    pub widget_alpha: f32,
    /// радиус скругления подложек виджетов, px (-1 — как задумано стилем; 0 — прямые углы)
    pub widget_radius: i32,
    /// толщина рамки подложек виджетов, px (-1 — как задумано стилем; 0 — без рамки)
    pub widget_border: i32,
    /// сила тени подложек виджетов, % от задуманной стилем (-1 — как задумано; 0 — без тени)
    pub widget_shadow: i32,
    /// glass blur behind a widget plate (still needs the global blur on): the global value; a widget may have its own
    pub widget_blur: bool,
    /// who wins when a widget has its own radius / border / shadow / opacity / blur: "surface" (the widget's own) or "global" (the shared one)
    pub widget_override_mode: String,

    /// клавиши: id из keys::BINDS → сочетание ("" — выключено); чего нет — по умолчанию
    pub binds: std::collections::BTreeMap<String, String>,
    /// a second key for the same action (id -> key); empty or absent: none
    pub binds_alt: std::collections::BTreeMap<String, String>,
    /// свои команды на сочетания (spawn-sh)
    pub custom_binds: Vec<crate::keys::Custom>,
    /// fastfetch с железом (процессор, видеокарта, память, диск, экран); иначе — короткий
    pub fetch_full: bool,
    /// логотип fastfetch: auto (картинка, если стоит kitty) | image | blocks
    pub fetch_logo: String,
    /// раскладки xkb через запятую («us,ru»); пусто — по языкам системы (keys::auto_layout)
    pub kb_layout: String,
    /// переключение раскладок: опция xkb (grp:alt_shift_toggle) или пусто — без сочетания
    pub kb_switch: String,

    // игры (games.rs): правила игровых окон и игровой режим
    pub game_fullscreen: bool,
    pub game_vrr: bool,
    /// разрывы ради задержки: только на neri-niri
    pub game_tearing: bool,
    /// games open on a workspace of their own, named "games" (so the desk you work on is not taken over)
    pub game_workspace: bool,
    pub game_cache: bool,
    pub game_dnd: bool,
    pub game_profile: bool,
    /// PROTON_USE_NTSYNC=1, если в ядре есть /dev/ntsync
    pub game_ntsync: bool,
    /// регистрировать игру в фокусе у gamemoded
    pub game_gamemode: bool,
    /// дискретная видеокарта выключена прошивкой намеренно (экономия батареи): не напоминать об этом как о проблеме
    pub game_gpu_eco_ok: bool,
    // clipboard history (clipui.rs, clipwatch.rs)
    pub clip_width: i32,
    pub clip_rows: i32,
    pub clip_max_items: i32,
    pub clip_auto_clear_days: i32,
    pub clip_compact: bool,
    pub clip_kind_tiles: bool,
    pub clip_show_source: bool,
    pub clip_show_age: bool,
    pub clip_show_badges: bool,
    pub clip_show_footer: bool,
    pub clip_preview: bool,
    pub clip_digits_plain: bool,
    pub clip_skip_passwords: bool,
    pub clip_tab_pinned: bool,
    pub clip_tab_text: bool,
    pub clip_tab_links: bool,
    pub clip_tab_code: bool,
    pub clip_tab_images: bool,
    /// clipboard history: app-ids whose copies are never kept (comma separated)
    pub clip_exclude: String,
    /// clipboard window: opens at the mouse pointer (false: centred)
    pub clip_at_pointer: bool,
    /// clipboard window: opacity of its plate in percent; 0 = like the other windows (`windowAlpha`)
    pub clip_alpha: i32,
    /// the clipboard window's own corner radius, px; -1 follows the global radius (Orbit look)
    pub clip_radius: i32,
    /// its border, px; -1 follows the theme
    pub clip_border: i32,
    /// its shadow strength, %; -1 follows the theme
    pub clip_shadow: i32,
    /// clipboard window: glass blur behind it (still needs the global blur on)
    pub clip_blur: bool,
    /// clipboard window: darken the screen behind it like a dialog (off: a popup over the desktop)
    pub clip_dim: bool,
    /// the shell is started by systemd as a user service (`neri session enable`) instead of niri's loop
    pub session_units: bool,
    /// открыть при входе программы, что были открыты (session.rs)
    pub session_restore: bool,
    /// ночной свет (wlsunset): температура, координаты «lat, lon» или часы вкл/выкл
    pub night: bool,
    /// ночной свет без расписания: тёплые цвета весь день, пока он включён
    pub night_always: bool,
    pub night_temp: i32,
    /// через сколько минут кофе выключается само после клика (0 — не выключается)
    pub caffeine_minutes: i32,
    pub night_geo: String,
    /// погода (#6): город или «широта, долгота» для Open-Meteo; пусто — погоды нет
    pub weather_city: String,
    /// "c" — °C и км/ч, "f" — °F и mph
    pub weather_units: String,
    /// не беспокоить по расписанию: с какого часа и до какого (через полночь тоже), поверх ручного переключателя
    pub dnd_schedule: bool,
    pub dnd_from: i32,
    pub dnd_to: i32,
    pub night_on_h: i32,
    pub night_off_h: i32,
    /// свои app-id игр: через запятую, `name*` — по началу
    pub game_apps: String,

    // службы (agents.rs): что из D-Bus делает сам шелл; выключенное отдаётся другим программам
    /// сервер уведомлений org.freedesktop.Notifications
    pub agent_notif: bool,
    /// трей (StatusNotifierWatcher)
    pub agent_tray: bool,
    /// карточек на экране сразу и сколько хранит история
    pub notif_max: u32,
    pub notif_history: u32,
    /// картинки в уведомлениях (значки, превью от программ)
    pub notif_images: bool,
    /// уведомления видны в записи и трансляциях (иначе их не видят зрители)
    pub notif_cast: bool,
    /// кто главнее у карточек и центра уведомлений: "surface" (свои значения) или "global" (общие навязаны)
    pub notif_override: String,
    /// радиус карточек и центра, px (-1 — как общий `radius`)
    pub notif_radius: i32,
    /// непрозрачность 0.2…1.0 (0 — как общая `popupAlpha`/стекло)
    pub notif_alpha: f32,
    /// толщина рамки, px (-1 — как задумано стилем)
    pub notif_border: i32,
    /// сила тени, % (-1 — как задумано стилем; 0 — без тени)
    pub notif_shadow: i32,
    /// размытие фона: -1 — как общее (`blurShell`), 0 — выкл, 1 — вкл
    pub notif_blur: i32,
    /// история уведомлений переживает перезапуск (файл 600 в каталоге состояния; тексты в журнал не пишутся)
    pub notif_persist: bool,
    /// число непрочитанных на колокольчике бара
    pub notif_badge: bool,
    /// обложки музыки по ссылкам из сети (иначе — только локальные файлы)
    pub media_art_net: bool,
    /// тексты песен с lrclib.net (иначе — только от плеера и файлы .lrc рядом с треком)
    pub lyrics_net: bool,
    /// когда bluetooth включается, переподключать сопряжённые доверенные устройства (наушники, мыши…; #36)
    pub bt_reconnect: bool,
    /// эквалайзер всплывашки музыки и модуля `media`: стиль виджета (bars, line…) или "off" (#13)
    pub media_viz: String,
    /// что показывает всплывашка музыки: cover | lyrics | both | minimal (#13)
    pub media_view: String,
    /// свои имена звуковых устройств: имя PipeWire (`pactl list sinks`) → как показывать
    pub audio_names: std::collections::BTreeMap<String, String>,
    /// портал: диалог файлов neri-files (иначе GTK)
    pub portal_files: bool,

    // обновления (update.rs)
    /// проверять сама раз в updateEvery часов (0 — только по кнопке)
    pub update_check: bool,
    /// K-16: a program that is making sound keeps full opacity while it is not focused (no fade over a video or a game)
    pub keep_playing_opaque: bool,
    /// a bare widget on a wallpaper too uneven for readable text gets a soft plate by itself (the readability guard for widgets)
    pub widget_auto_plate: bool,
    pub update_every: u32,
    /// "release" — выпуски (теги vX.Y.Z), "main" — каждый коммит ветки
    pub update_channel: String,
    /// подписи выпусков: "auto" — проверять, если в установленной версии есть ключи,
    /// "require" — неподписанное не ставить, "off" — не проверять
    pub update_verify: String,
    /// свой адрес репозитория ("" — откуда ставили; публичный и приватный — один и тот же)
    pub update_repo: String,
    /// папки, где лаунчер ищет файлы по имени (поиск v2); пусто — поиск файлов выключен. Только внутри домашней папки
    pub search_folders: Vec<String>,
    /// поиск файлов ещё и в Документах, Загрузках и на Рабочем столе (сверх searchFolders)
    pub search_files: bool,
    /// название группы слева от строк результатов
    pub search_labels: bool,
    /// частые и недавние выборы поднимают строку выше
    pub search_learn: bool,
    /// сколько строк показывает каждая группа результатов
    pub search_per_group: i32,
    /// сколько строк всего
    pub search_total: i32,
    /// размер значка программы в строке, px
    pub search_icon: i32,
    /// ширина окна поиска, px (по умолчанию как у KRunner)
    pub search_width: i32,
    /// сколько строк видно, дальше прокрутка; окно растёт с результатами до этого числа
    pub search_rows: i32,
    /// высота строки результата, px
    pub search_row_h: i32,
    /// где стоит верх окна, % высоты экрана (33 — как у KRunner)
    pub search_top: i32,
    /// положение по горизонтали, % ширины экрана (50 — по центру)
    pub search_left: i32,
    /// скругление окна поиска, px; -1 — как у темы (общее `radius`)
    pub launcher_radius: i32,
    /// рамка окна поиска, px; -1 — как у темы
    pub launcher_border: i32,
    /// сила тени окна поиска, %; -1 — как у темы
    pub launcher_shadow: i32,
    /// непрозрачность окна поиска, %; 0 — как у `windowAlpha`; меньше порога читаемости не бывает
    pub launcher_alpha: i32,
    /// размытие под окном поиска
    pub launcher_blur: bool,
    /// кто главнее при скруглении, непрозрачности, размытии и тени: "surface" — своё значение окна, "global" — общее (overrides.rs)
    pub override_mode: String,
    /// то же для одной группы; пусто — как `overrideMode`
    pub override_radius: String,
    pub override_opacity: String,
    pub override_blur: String,
    pub override_shadow: String,
}

/// the look a NEW settings file starts with, and the one an old file moves to when its owner never customised the look. It is "orbit" since the surface
/// jobs of the Orbit look (bar, popups, widgets, settings, notifications, launcher) have landed (switched on 2026-12-26; docs/DESIGN-TOKENS.md, "Switching the default");
/// "hybrid" stays selectable and a person who customised the look keeps it
pub const DEFAULT_LOOK: &str = "orbit";

/// the keys that mean "this person made the look their own": a file with none of them has only ever seen the default look
const LOOK_CUSTOM_KEYS: [&str; 24] = [
    "preset", "palette", "accent", "colors", "tint", "glass", "lift", "inner", "light", "corners", "radius", "shadow", "iconPixel", "iconTint", "iconStyle", "fontShell", "fontFiles", "fontView", "font", "blurShell",
    "reveal", "revealGrain", "highContrast", "wallAccent",
];

/// группа модуля — только для переноса старых настроек (migrate_seps)
/// какие ключи настроек принадлежат странице настроек: их сбрасывает «сбросить страницу». Нет в списке —
/// у страницы нет кнопки (клавиши, обновления, Bluetooth, скриншоты: их состояние лежит не только здесь).
/// Ключ с «*» в конце — все ключи с таким началом
pub fn page_keys(tab: &str) -> &'static [&'static str] {
    match tab {
        "color" => &["palette", "accent", "tint", "light", "glass", "readabilityGuard", "windowAlpha", "lift", "inner", "dim", "wallAccent", "wallScheme", "wallSkwd", "wallSkwdColors", "themeGtk4", "themeApps", "templatesOff"],
        "look" => &["look", "settingsLook", "preset", "corners", "radius", "shadow", "blurShell", "blurTerm", "blurStrength", "blurXray", "lite", "scanlines", "crtStrength", "crtPitch", "crtGrille", "crtVignette", "crtVertical", "crtBar", "crtPanels", "crtAuto", "iconPixel", "iconTint", "iconStyle", "iconTheme", "iconFrames", "iconFrameApps", "iconFrameKinds", "cursor", "cursorSize"],
        "fonts" => &["fontShell", "fontFiles", "fontView", "fontUi", "fontPt", "fontSize", "fontMono", "browserMenus", "browserFont", "terminalFish", "fetchFull"],
        "access" => &["highContrast", "reduceMotion"],
        "power" => &["lockAfter", "screenOffAfter", "lockSleep", "profileBattery", "profileAc", "kbdLight", "kbdIdleSecs", "caffeineMinutes", "caffeineAuto"],
        "anim" => &["animations", "animSpeed", "motionSpring", "animClose", "windowAnim", "reveal", "revealGrain", "anims"],
        "wall" => &["wallDir", "wallFit", "wallPixel", "wallTone", "wallDim", "wallHand", "wallCard", "wallDeckDim", "wallSlide", "wallRadius", "wallCardAlpha", "wallShadow", "wallKanji"],
        "bar" => &["bar*", "taskWidth", "cpuStyle", "tempStyle", "trayMode", "trayPixel", "batHideFull", "privacyMic", "privacyCam", "privacyScreen", "mediaViz", "mediaView", "controlTiles"],
        "widgets" => &["widgets", "widgetContrast", "widgetLook", "widgetPanel", "widgetAlpha", "widgetRadius", "widgetBorder", "widgetShadow", "widgetBlur", "widgetOverrideMode"],
        "dock" => &["dock*"],
        "windows" => &["stacking", "titlebars", "deskSnap", "titleLeft", "deskTaskbar", "deskTitleCompact", "deskTaskbarEdge", "deskGroup", "deskStyle", "deskPlace", "deskTaskbarList", "deskTaskLabels", "deskStart", "deskTray", "deskIcons", "deskIconsTrash", "deskIconSize", "deskIconSort", "deskStartOrder", "deskSwitcher", "deskSwitcherMode", "floatMedia", "floatPip", "floatApps", "floatW", "floatH", "winGap", "winLeft", "winRight", "winTop", "winBottom", "winRadius", "winBorder", "castHide"],
        "notif" => &["dnd", "dndSchedule", "dndFrom", "dndTo", "notifTimeout", "notifMax", "notifHistory", "notifPos", "osdPos", "osdBright", "notifOffset", "osdOffset", "notifImages", "island", "notifMuted", "personality", "notifOverride", "notifRadius", "notifAlpha", "notifBorder", "notifShadow", "notifBlur", "notifPersist", "notifBadge", "islandMedia", "islandCalm", "notifStyle", "notifDropOn", "notifQuiet", "notifAlwaysDrop", "islandHover", "islandStyle", "islandAlpha", "islandRadius", "islandShadow", "islandBlur", "islandSpeed", "islandOsd", "overrideMode"],
        "comfort" => &["night", "nightTemp", "nightGeo", "nightOnH", "nightOffH", "nightAlways"],
        "region" => &["lang", "clock12", "clockSeconds", "clockDate", "dateStyle", "weekStart", "weekend", "hijri", "arabicDigits", "weekNumbers"],
        "system" => &["sessionRestore"],
        "games" => &["game*"],
        "clipboard" => &["clip*"],
        "login" => &["greet*"],
        _ => &[],
    }
}

impl Settings {
    /// вернуть ключи страницы к значениям по умолчанию; сколько ключей изменилось
    /// настройка по ключу из Act (snake_case) → имя в shell.json (camelCase), если такая есть
    pub fn json_key(&self, key: &str) -> Option<String> {
        let mut out = String::new();
        let mut up = false;
        for c in key.chars() {
            if c == '_' {
                up = true;
            } else if up {
                out.extend(c.to_uppercase());
                up = false;
            } else {
                out.push(c);
            }
        }
        defaults_json().contains_key(&out).then_some(out)
    }

    /// все настройки, что отличаются от заводских: одним проходом (окно настроек зовёт это раз за кадр, а не на каждую строку)
    pub fn modified_set(&self) -> std::collections::HashSet<String> {
        let d = defaults_json();
        match serde_json::to_value(self) {
            Ok(serde_json::Value::Object(cur)) => cur.into_iter().filter(|(k, v)| d.get(k) != Some(v)).map(|(k, _)| k).collect(),
            _ => Default::default(),
        }
    }

    /// эта настройка отличается от заводской
    pub fn modified(&self, key: &str) -> bool {
        self.json_key(key).is_some_and(|k| self.modified_set().contains(&k))
    }

    /// вернуть одну настройку к заводской (правый щелчок по строке); false — такой нет или она и так заводская
    pub fn reset_key(&mut self, key: &str) -> bool {
        if !self.modified(key) {
            return false;
        }
        let Some(k) = self.json_key(key) else { return false };
        let defaults = serde_json::to_value(Settings::default()).unwrap_or_default();
        let mut cur = serde_json::to_value(&*self).unwrap_or_default();
        if let (Some(c), Some(d)) = (cur.as_object_mut(), defaults.get(&k)) {
            c.insert(k, d.clone());
        }
        match serde_json::from_value::<Settings>(cur) {
            Ok(s) => {
                *self = s;
                true
            }
            Err(_) => false,
        }
    }

    /// что отличается от заводского: (ключ в файле, значение коротко), по алфавиту
    pub fn changed_pairs(&self) -> Vec<(String, String)> {
        let cur = serde_json::to_value(self).unwrap_or_default();
        let mut v: Vec<(String, String)> = self
            .modified_set()
            .into_iter()
            .map(|k| {
                let val = cur.get(&k).map(|x| x.to_string()).unwrap_or_default();
                let short: String = if val.chars().count() > 48 { val.chars().take(47).collect::<String>() + "…" } else { val };
                (k, short)
            })
            .collect();
        v.sort();
        v
    }

    /// вернуть заводское значение ключа файла настроек (страница «изменённое»); false — такого ключа нет или он и так заводской
    pub fn reset_json_key(&mut self, k: &str) -> bool {
        let Some(d) = defaults_json().get(k) else { return false };
        let mut cur = serde_json::to_value(&*self).unwrap_or_default();
        let Some(c) = cur.as_object_mut() else { return false };
        if c.get(k) == Some(d) {
            return false;
        }
        c.insert(k.to_string(), d.clone());
        match serde_json::from_value::<Settings>(cur) {
            Ok(s) => {
                *self = s;
                true
            }
            Err(_) => false,
        }
    }

    pub fn reset_page(&mut self, tab: &str) -> usize {
        let defaults = serde_json::to_value(Settings::default()).unwrap_or_default();
        let mut cur = serde_json::to_value(&*self).unwrap_or_default();
        let (Some(d), Some(c)) = (defaults.as_object(), cur.as_object_mut()) else { return 0 };
        let mut n = 0;
        for k in d.keys() {
            let hit = page_keys(tab).iter().any(|p| p.strip_suffix('*').map_or(*p == k, |pre| k.starts_with(pre)));
            if hit && c.get(k) != d.get(k) {
                c.insert(k.clone(), d[k].clone());
                n += 1;
            }
        }
        if let Ok(s) = serde_json::from_value::<Settings>(cur) {
            *self = s;
        }
        n
    }
}

/// час попадает в окно [from, to): окно через полночь (22 → 7) тоже; from == to — окно пусто (расписание ничего не включает)
pub fn dnd_window(hour: u32, from: u32, to: u32) -> bool {
    if from == to {
        false
    } else if from < to {
        hour >= from && hour < to
    } else {
        hour >= from || hour < to
    }
}

/// заводские значения всех настроек одним объектом, посчитанные один раз на процесс
fn defaults_json() -> &'static serde_json::Map<String, serde_json::Value> {
    static D: std::sync::OnceLock<serde_json::Map<String, serde_json::Value>> = std::sync::OnceLock::new();
    D.get_or_init(|| match serde_json::to_value(Settings::default()) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => Default::default(),
    })
}

/// проходы и смещение размытия niri по силе 1–8: слабее — мягкая дымка, сильнее — матовое стекло
/// (больше проходов — дороже для видеокарты, так что верх шкалы нужен не всем); 3 = прежние 3 и 3
pub fn blur_params(strength: i32) -> (i32, i32) {
    const T: [(i32, i32); 8] = [(1, 2), (2, 2), (3, 3), (3, 5), (4, 6), (4, 8), (5, 10), (5, 12)];
    T[(strength.clamp(1, 8) - 1) as usize]
}



/// виды всплывашки музыки (#13): обложка с эквалайзером, обложка и текст, текст, коротко
/// чужие программы в цветах палитры (themeApps): id, имя, что пишется. Шелл, экран входа, рамки niri и
/// свои шаблоны — всегда; курсор — отдельный ключ cursor
pub const THEME_APPS: &[(&str, &str, &str)] = &[
    ("gtk", "GTK", "тема, шрифт, тёмная или светлая"),
    ("qt", "Qt и KDE", "qt6ct, kdeglobals"),
    ("kitty", "kitty", "строка include в kitty.conf"),
    ("fastfetch", "fastfetch", "свой конфиг с логотипом"),
    ("btop", "btop", "тема Neri"),
    ("firefox", "Firefox", "меню: userChrome.css"),
    ("mangohud", "MangoHud", "только наш конфиг"),
    ("foot", "foot", "include в foot.ini"),
    ("cava", "cava", "градиент полос"),
    ("starship", "starship", "палитра приглашения"),
];
/// ключи прошлых версий: их читает миграция (load), `config check` не зовёт их незнакомыми
const RETIRED: &[&str] = &["appThemes", "shotDir", "shotCopy", "shotSave", "shotLoupe", "shotNotify", "shotDelay", "shotConfirm", "agentPolkit", "automount", "automountOpen", "portalCast"];

pub const MEDIA_VIEWS: &[(&str, &str)] = &[("cover", "обложка"), ("both", "обложка и текст"), ("lyrics", "текст"), ("minimal", "коротко")];

/// числа в пикселях, что меняются стрелками в настройках: ключ, от, до, шаг
pub const NUMS: &[(&str, i32, i32, i32)] = &[
    ("win_gap", 0, 64, 2),
    ("win_left", 0, 128, 2),
    ("win_right", 0, 128, 2),
    ("win_top", 0, 128, 2),
    ("win_bottom", 0, 128, 2),
    ("bar_pad_l", 0, 64, 2),
    ("bar_pad_r", 0, 64, 2),
    ("bar_gap", 0, 32, 2),
    ("bar_sep_w", 2, 32, 2),
    ("bar_mid", 0, 64, 2),
    ("bar_task_gap", 0, 16, 2),
    ("task_width", 60, 400, 10),
    ("bar_width_pc", 30, 100, 5),
    ("bar_notch_radius", 0, 16, 1),
    ("bar_notch_width", 0, 600, 20),
    ("bar_notch_pad", 0, 24, 2),
    ("bar_margin", 0, 32, 2),
    ("bar_height", 28, 56, 2),
    ("win_radius", 0, 24, 2),
    ("win_border", 0, 8, 1),
    ("reveal_grain", 1, 4, 1),
    ("night_temp", 2500, 6000, 250),
    ("caffeine_minutes", 0, 480, 15),
    ("dock_zoom", 0, 32, 4),
    ("night_on_h", 0, 23, 1),
    ("dnd_from", 0, 23, 1),
    ("dnd_to", 0, 23, 1),
    ("night_off_h", 0, 23, 1),
    ("notif_offset", 0, 400, 2),
    ("osd_offset", 0, 400, 4),
];

impl Default for Settings {
    fn default() -> Self {
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Settings {
            lang: String::new(),
            palette: "neri".into(),
            accent: String::new(),
            tint: 1.0,
            light: false,
            glass: 0.86,
            readability_guard: true,
            lift: 0.0,
            inner: 1.0,
            dim: 0.5,
            blur_shell: true,
            blur_term: true,
            blur_strength: 3,
            blur_xray: true,
            icon_style: String::new(),
            terminal_fish: true,
            animations: true,
            anim_speed: 1.0,
            reveal: "dither".into(),
            reveal_grain: 1,
            preset: if DEFAULT_LOOK == "orbit" { "plain" } else { "neri" }.into(),
            look: DEFAULT_LOOK.into(),
            look_v: 1,
            settings_look: "orbit".into(),
            motion_spring: false,
            corners: String::new(),
            radius: -1,
            shadow: "soft".into(),
            colors: Default::default(),
            anim_close: true,
            window_anim: "look".into(),
            anims: Default::default(),
            scanlines: false,
            crt_strength: 22,
            crt_pitch: 1,
            crt_grille: 0,
            crt_vignette: 0,
            crt_vertical: false,
            crt_bar: true,
            crt_panels: true,
            crt_auto: true,
            lite: false,
            niri_look: true,
            niri_keys: true,
            niri_rules: true,
            niri_colors: true,
            niri_screens: true,
            mouse_speed: 0.0,
            mouse_accel: false,
            touchpad_speed: 0.0,
            touchpad_accel: true,
            touchpad_tap: true,
            touchpad_natural: true,
            stacking: false,
            titlebars: true,
            desk_snap: true,
            title_left: false,
            desk_taskbar: true,
            desk_title_compact: false,
            desk_taskbar_edge: "bottom".into(),
            desk_group: "never".into(),
            desk_switcher: false,
            desk_taskbar_list: true,
            desk_task_labels: true,
            desk_start: true,
            desk_tray: true,
            desk_icons: true,
            desk_icons_trash: false,
            desk_icon_size: "medium".into(),
            desk_icon_sort: "name".into(),
            desk_start_order: "alpha".into(),
            desk_switcher_mode: "windows".into(),
            desk_style: String::new(),
            desk_place: std::collections::BTreeMap::new(),
            // the Orbit look draws its apps and files with the Neri icon theme (config/icons/Neri); the others follow the system
            icon_theme: if DEFAULT_LOOK == "orbit" { "Neri".into() } else { String::new() },
            icon_pixel: true,
            icon_tint: false,
            icon_frames: "auto".into(),
            icon_frame_apps: Default::default(),
            icon_frame_kinds: Default::default(),
            wallpaper: crate::wall::DEFAULT_WALL.into(),
            wall_dir: String::new(),
            wall_favs: vec![],
            wall_sort: String::new(),
            wall_pixel: 1,
            wall_kanji: true,
            wall_fit: "fill".into(),
            wall_tone: String::new(),
            wall_dim: 0.0,
            wall_hand: 4,
            wall_card: 1.0,
            wall_deck_dim: 0.0,
            wall_slide: 260,
            wall_radius: -1,
            wall_card_alpha: 1.0,
            wall_shadow: 40,
            wall_accent: false,
            accent2: String::new(),
            wall_scheme: "tonal".into(),
            templates_off: vec![],
            theme_gtk4: true,
            wall_skwd: false,
            wall_skwd_colors: true,
            bar_left: v(&["workspaces"]),
            bar_center: v(&["clock"]),
            bar_right: v(&["net", "bt", "vol", "notif", "bat", "sep", "tray"]),
            cpu_style: "gauge".into(),
            temp_style: "full".into(),
            tray_mode: "icons".into(),
            tray_pixel: false,
            bat_hide_full: false,
            bar_bat_pct: "always".into(),
            bar_bat_sign: true,
            bar_vol_pct: true,
            bar_bat_pct_color: false,
            privacy_mic: true,
            privacy_cam: true,
            privacy_screen: true,
            theme_apps: THEME_APPS.iter().map(|a| a.0.to_string()).collect(),
            clock_seconds: false,
            clock_date: true,
            clock12: false,
            date_style: "dm".into(),
            bar_shape: String::new(),
            bar_notch_fit: true,
            bar_notch_dynamic: true,
            bar_notch: false,
            bar_notch_alpha: 0.0,
            bar_notch_blur: true,
            bar_notch_border: true,
            bar_notch_shadow: true,
            bar_notch_color: String::new(),
            bar_notch_panel: String::new(),
            bar_notch_ink: String::new(),
            bar_notch_accent: String::new(),
            bar_notch_speed: "normal".into(),
            bar_notch_radius: 9,
            bar_notch_mods: v(&["notchdyn"]),
            bar_notch_show: "auto".into(),
            bar_notch_plate: "auto".into(),
            bar_notch_width: 0,
            bar_notch_pad: 10,
            bar_notch_open: "hover".into(),
            bar_free: false,
            bar_icon_shape: String::new(),
            bar_icon_shapes: Default::default(),
            bar_icon_fill: String::new(),
            bar_icon_fills: Default::default(),
            bar_module_style: String::new(),
            bar_module_styles: Default::default(),
            bar_density: String::new(),
            bar_icon_style: String::new(),
            bar_icon_styles: Default::default(),
            bar_sort_alpha: false,
            bar_dx: Default::default(),
            bar_dy: Default::default(),
            bar_font: String::new(),
            bar_ink: String::new(),
            bar_accent: String::new(),
            bar_alpha: 0.0,
            popup_follow_bar: false,
            popup_alpha: 0.0,
            popup_radius: -1,
            popup_border: -1,
            popup_shadow: 100,
            popup_blur: true,
            window_alpha: 0.0,
            personality: "quiet".into(),
            caffeine_auto: false,
            saver_calm: true,
            kbd_adaptive: false,
            kbd_adapt_mode: "window".into(),
            kbd_adapt_profile: "natural".into(),
            kbd_adapt_rate: "balanced".into(),
            kbd_adapt_gamma: 2.2,
            kbd_adapt_saturation: 1.0,
            kbd_adapt_brightness: 1.0,
            kbd_adapt_battery: "slower".into(),
            island: false,
            profile_battery: String::new(),
            profile_ac: String::new(),
            week_start: "mon".into(),
            weekend: "satsun".into(),
            hijri: false,
            week_numbers: false,
            arabic_digits: false,
            task_width: 190,
            bar_sep: "gap".into(),
            bar_sep_w: 10,
            bar_sep_color: "border".into(),
            bar_gap: 8,
            bar_pad_l: 6,
            bar_pad_r: 6,
            bar_mid: 12,
            bar_task_gap: 4,
            bar_v: 1,
            bar_float: true,
            bar_split: false,
            bar_pills: false,
            bar_pill_unit: "group".into(),
            bar_blur: true,
            bar_highlight: true,
            bar_ring: true,
            bar_clock_glyph: true,
            bar_shadow: 70,
            bar_shadow_size: 8,
            bar_shadow_dy: 4,
            bar_ws_style: "orbs".into(),
            bar_hover: "module".into(),
            kbd_light: "idle_battery".into(),
            kbd_idle_secs: 20,
            bar_width_pc: 40,
            bar_outputs: vec![],
            bar_margin: 6,
            bar_height: 40,
            bar_center_align: "center".into(),
            bar_pos: "top".into(),
            greet_users: "list".into(),
            greet_wall: "desktop".into(),
            greet_wall_file: String::new(),
            greet_dim: 0.55,
            greet_clock: true,
            greet_hour: String::new(),
            greet_night: true,
            greet_host: true,
            greet_power: true,
            greet_off: 2,
            greet_numlock: true,
            lock_after: 10,
            lock_sleep: true,
            osd_bright: true,
            island_media: true,
            island_calm: true,
            notif_style: "pill".into(),
            notif_drop_on: "hover".into(),
            notif_quiet: true,
            notif_always_drop: String::new(),
            island_hover: true,
            island_style: "plate".into(),
            island_alpha: 0.0,
            island_radius: -1,
            island_shadow: -1,
            island_blur: -1,
            island_speed: 1.0,
            island_osd: true,
            control_tiles: ["wifi", "bt", "dnd", "night", "mic", "theme"].map(String::from).to_vec(),
            screen_off_after: 15,
            dnd: false,
            notif_timeout: 7,
            notif_pos: "top-right".into(),
            osd_pos: "bottom".into(),
            notif_offset: 10,
            osd_offset: 64,
            curtain_style: "blur".into(),
            curtain_cell: 24,
            float_media: true,
            float_pip: true,
            float_apps: String::new(),
            notif_muted: String::new(),
            cast_hide: String::new(),
            float_w: 0.62,
            float_h: 0.78,
            win_gap: 8,
            win_left: 8,
            win_right: 8,
            win_top: 8,
            win_bottom: 8,
            win_radius: 0,
            win_border: 2,
            dock: true,
            dock_side: "bottom".into(),
            dock_hide: "smart".into(),
            dock_size: 40,
            dock_margin: 6,
            dock_anim: "wave".into(),
            dock_bounce: true,
            dock_labels: true,
            dock_badges: false,
            dock_zoom: 8,
            dock_radius: -1,
            dock_border: -1,
            dock_shadow: -1,
            dock_alpha: 0,
            dock_blur: true,
            dock_running: true,
            dock_launcher: true,
            dock_trash: true,
            cursor: "neri".into(),
            cursor_size: 24,
            font_size: 0,
            high_contrast: false,
            reduce_motion: false,
            font_shell: "sans".into(),
            font_files: "sans".into(),
            font_view: "sans".into(),
            font_ui: "sans".into(),
            font_mono: String::new(),
            font_pt: 0,
            browser_menus: true,
            browser_font: false,
            dock_pins: ["neri-files", "kitty", "librewolf", "firefox", "chromium", "org.telegram.desktop", "steam", "neri-view"].iter().map(|s| s.to_string()).collect(),
            widgets: vec![
                Widget { id: 1, x: 48, y: 72, frame: false, ..Widget::new(1, "clock") },
            ],
            widget_contrast: true,
            widget_look: "plain".into(),
            widget_panel: "glass".into(),
            widget_alpha: 0.0,
            widget_radius: -1,
            widget_border: -1,
            widget_shadow: -1,
            widget_blur: true,
            widget_override_mode: "surface".into(),
            bar_panel: "glass".into(),
            bar_radius: 20,
            bar_border: 1,
            bar_split_gap: 6,
            binds: Default::default(),
            binds_alt: Default::default(),
            custom_binds: vec![],
            fetch_full: false,
            fetch_logo: "distro".into(),
            kb_layout: String::new(),
            kb_switch: "grp:alt_shift_toggle".into(),
            game_fullscreen: true,
            game_vrr: true,
            game_tearing: false,
            game_workspace: false,
            game_cache: true,
            game_dnd: true,
            game_profile: true,
            game_ntsync: true,
            game_gpu_eco_ok: false,
            clip_width: 420,
            clip_rows: 8,
            clip_max_items: 500,
            clip_auto_clear_days: 0,
            clip_compact: false,
            clip_kind_tiles: true,
            clip_show_source: true,
            clip_show_age: true,
            clip_show_badges: true,
            clip_show_footer: true,
            clip_preview: true,
            clip_digits_plain: false,
            clip_skip_passwords: true,
            clip_tab_pinned: true,
            clip_tab_text: true,
            clip_tab_links: true,
            clip_tab_code: true,
            clip_tab_images: true,
            clip_exclude: String::new(),
            clip_at_pointer: true,
            clip_alpha: 0,
            clip_radius: -1,
            clip_border: -1,
            clip_shadow: -1,
            clip_blur: true,
            clip_dim: false,
            session_units: false,
            game_gamemode: true,
            session_restore: false,
            night: false,
            night_always: false,
            night_temp: 4000,
            caffeine_minutes: 0,
            night_geo: String::new(),
            weather_city: "auto".into(),
            weather_units: "c".into(),
            dnd_schedule: false,
            dnd_from: 22,
            dnd_to: 7,
            night_on_h: 20,
            night_off_h: 7,
            game_apps: String::new(),
            agent_notif: true,
            agent_tray: true,
            notif_max: 4,
            notif_history: 50,
            notif_images: true,
            notif_cast: false,
            notif_override: "surface".into(),
            notif_radius: -1,
            notif_alpha: 0.0,
            notif_border: -1,
            notif_shadow: -1,
            notif_blur: -1,
            notif_persist: true,
            notif_badge: true,
            media_art_net: true,
            lyrics_net: false,
            bt_reconnect: true,
            media_viz: "bars".into(),
            media_view: "cover".into(),
            audio_names: Default::default(),
            portal_files: true,
            update_check: true,
            keep_playing_opaque: true,
            widget_auto_plate: false,
            update_every: 6,
            update_channel: "release".into(),
            update_verify: "auto".into(),
            update_repo: String::new(),
            search_folders: vec![],
            search_files: false,
            search_labels: true,
            search_learn: true,
            search_per_group: 5,
            search_total: 20,
            search_icon: 16,
            search_width: 732,
            search_rows: 10,
            search_row_h: 36,
            search_top: 33,
            search_left: 50,
            launcher_radius: -1,
            launcher_border: -1,
            launcher_shadow: -1,
            launcher_alpha: 0,
            launcher_blur: true,
            override_mode: "surface".into(),
            override_radius: String::new(),
            override_opacity: String::new(),
            override_blur: String::new(),
            override_shadow: String::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Settings {
        let p = settings_path();
        // safe mode (repeated crashes) leaves the person's scripts out (plugins.rs) and does not write the file (write_atomic). It still
        // READS it: showing the default desktop looks like everything the person made was deleted.
        match std::fs::read_to_string(&p) {
            Ok(t) => {
                // a file that is not JSON is kept aside before anything can write over it
                let _ = crate::cfgsnap::keep_broken();
                let mut s = Settings::lenient(&t);
                s.migrate(&t);
                s.migrate_theme_apps(&t);
                s.migrate_seps();
                s.migrate_look(&t, DEFAULT_LOOK);
                // Bibata больше не ставится: свой пиксельный курсор
                if s.cursor == "bibata" {
                    s.cursor = "neri".into();
                }
                // виджета агента больше нет
                s.widgets.retain(|w| w.kind != "agent");
                s.sanitize();
                s
            }
            Err(_) => Settings::default(),
        }
    }

    /// строки из файла (правка руками, `neri import`, чужая тема) уходят в конфиги niri, kitty,
    /// GTK и Qt: имена — без управляющих символов, кавычек и разделителей (иначе перевод строки
    /// в имени шрифта дописал бы в kitty.conf свою команду), акцент — только #rrggbb
    pub fn sanitize(&mut self) {
        // папки поиска файлов: не больше восьми, без пустых и управляющих символов; что допустимо по смыслу, решает search::files
        self.search_folders.retain(|f| !f.trim().is_empty() && f.len() <= 300 && !f.chars().any(char::is_control));
        self.search_folders.truncate(8);
        self.search_per_group = self.search_per_group.clamp(1, 10);
        self.search_total = self.search_total.clamp(4, 30);
        self.search_icon = self.search_icon.clamp(12, 32);
        self.search_width = self.search_width.clamp(480, 1104);
        self.search_rows = self.search_rows.clamp(4, 16);
        self.search_row_h = self.search_row_h.clamp(24, 48);
        self.search_top = self.search_top.clamp(5, 60);
        self.search_left = self.search_left.clamp(0, 100);
        for v in [&mut self.override_mode, &mut self.override_radius, &mut self.override_opacity, &mut self.override_blur, &mut self.override_shadow] {
            if !matches!(v.as_str(), "surface" | "global") {
                v.clear();
            }
        }
        if self.override_mode.is_empty() {
            self.override_mode = "surface".into();
        }
        self.dock_radius = self.dock_radius.clamp(-1, 32);
        self.dock_border = self.dock_border.clamp(-1, 6);
        self.dock_shadow = self.dock_shadow.clamp(-1, 100);
        self.dock_alpha = if self.dock_alpha <= 0 { 0 } else { self.dock_alpha.clamp(20, 100) };
        self.launcher_radius = self.launcher_radius.clamp(-1, 24);
        self.launcher_border = self.launcher_border.clamp(-1, 6);
        self.launcher_shadow = self.launcher_shadow.clamp(-1, 100);
        self.launcher_alpha = if self.launcher_alpha <= 0 { 0 } else { self.launcher_alpha.clamp(20, 100) };
        if !matches!(self.notif_style.as_str(), "pill" | "card" | "both") {
            self.notif_style = "pill".into();
        }
        if !matches!(self.notif_drop_on.as_str(), "hover" | "click" | "never") {
            self.notif_drop_on = "hover".into();
        }
        if !matches!(self.island_style.as_str(), "plate" | "notch" | "capsule") {
            self.island_style = "plate".into();
        }
        self.island_alpha = if self.island_alpha > 0.0 { self.island_alpha.clamp(0.3, 1.0) } else { 0.0 };
        self.island_radius = self.island_radius.clamp(-1, 30);
        self.island_shadow = self.island_shadow.clamp(-1, 100);
        self.island_blur = self.island_blur.clamp(-1, 1);
        self.island_speed = self.island_speed.clamp(0.25, 3.0);
        // до переименования эти значения назывались yami
        for v in [&mut self.preset, &mut self.cursor] {
            if v == "yami" {
                *v = "neri".into();
            }
        }
        // the look and the preset agree: an unknown look is read from the preset; a known one decides it
        let l = neri_px::look::LookId::resolve(&self.look, &self.preset);
        self.look = l.id().into();
        self.preset = if l.smooth() { "plain" } else { "neri" }.into();
        let name = |s: &mut String| {
            s.retain(|c| !c.is_control() && !"\"\\'`$;,{}<>|&#=".contains(c));
            if s.chars().count() > 64 {
                *s = s.chars().take(64).collect();
            }
        };
        for f in [&mut self.font_shell, &mut self.font_files, &mut self.font_view, &mut self.font_ui, &mut self.font_mono, &mut self.icon_theme, &mut self.cursor] {
            name(f);
        }
        self.lang = neri_px::i18n::normalize(&self.lang).into();
        // плитки панели: только известные, без повторов, не больше ряда
        let mut seen = std::collections::HashSet::new();
        self.control_tiles.retain(|k| crate::control::TILES.iter().any(|t| t.0 == k) && seen.insert(k.clone()));
        self.control_tiles.truncate(crate::control::MAX);
        if !self.accent.is_empty() && crate::theme::parse_hex(&self.accent).is_none() {
            self.accent.clear();
        }
        // app-id: то, что бывает в app-id, и разделители списка
        let ids = |s: &mut String| s.retain(|c| c.is_alphanumeric() || "._-*!+, ".contains(c));
        ids(&mut self.float_apps);
        ids(&mut self.notif_muted);
        ids(&mut self.notif_always_drop);
        ids(&mut self.cast_hide);
        ids(&mut self.game_apps);
        self.kb_switch.retain(|c| c.is_ascii_alphanumeric() || "_:,()-".contains(c));
        for o in self.bar_outputs.iter_mut() {
            o.retain(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
            o.truncate(32);
        }
        self.bar_outputs.retain(|o| !o.is_empty());
        self.weather_city.retain(|c| !c.is_control());
        self.weather_city = self.weather_city.chars().take(64).collect::<String>().trim().to_string();
        if self.weather_units != "f" {
            self.weather_units = "c".into();
        }
        // виджет-скрипт: только имя файла в папке модулей (как модули бара `x:`)
        for w in self.widgets.iter_mut().filter(|w| w.kind == "script") {
            if !crate::plugins::name_ok(&w.source) {
                w.source.clear();
            }
        }
        self.bar_outputs.dedup();
        self.bar_outputs.truncate(16);
        self.cursor_size = self.cursor_size.clamp(16, 96);
        // как у ползунка: ниже 0.15 панели почти невидимы, а тень и размытие под ними — «битые рамки» (#8)
        self.glass = self.glass.clamp(0.15, 1.0);
        self.font_pt = self.font_pt.clamp(0, 48);
        self.dnd_from = self.dnd_from.clamp(0, 23);
        self.dnd_to = self.dnd_to.clamp(0, 23);
        self.binds.retain(|_, k| k.is_empty() || crate::keys::key_ok(k));
        self.custom_binds.retain(|c| (c.key.is_empty() || crate::keys::key_ok(&c.key)) && crate::keys::ident_ok(&c.app) && crate::keys::ident_ok(&c.action));
        // модули-скрипты: только имя файла в ~/.config/neri/scripts; «rec» (повтор) убран
        for l in [&mut self.bar_left, &mut self.bar_center, &mut self.bar_right, &mut self.bar_notch_mods] {
            l.retain(|m| m != "rec" && m.strip_prefix("x:").is_none_or(crate::plugins::name_ok));
        }
        if !matches!(self.bar_notch_plate.as_str(), "auto" | "always" | "never") {
            self.bar_notch_plate = "auto".into();
        }
        if !matches!(self.bar_notch_show.as_str(), "auto" | "clock" | "music") {
            self.bar_notch_show = "auto".into();
        }
        if !(self.bar_notch_color.is_empty() || self.bar_notch_color == "dark" || crate::widgets::COLORS.iter().any(|c| c.0 == self.bar_notch_color)) {
            self.bar_notch_color.clear();
        }
        if !(self.bar_notch_panel.is_empty() || crate::widgetpanel::valid_style(&self.bar_notch_panel)) {
            self.bar_notch_panel.clear();
        }
        if !crate::widgetkind::INK_VALUES.iter().any(|v| v.0 == self.bar_notch_ink) {
            self.bar_notch_ink.clear();
        }
        if !crate::bartab::BAR_ACCENTS.contains(&self.bar_notch_accent.as_str()) {
            self.bar_notch_accent.clear();
        }
        if !matches!(self.bar_notch_speed.as_str(), "off" | "fast" | "normal" | "slow") {
            self.bar_notch_speed = "normal".into();
        }
        self.popup_alpha = if self.popup_alpha < 0.03 { 0.0 } else { self.popup_alpha.clamp(0.2, 1.0) };
        self.window_alpha = if self.window_alpha < 0.03 { 0.0 } else { self.window_alpha.clamp(0.2, 1.0) };
        self.bar_notch_alpha = if self.bar_notch_alpha < 0.03 { 0.0 } else { self.bar_notch_alpha.clamp(0.2, 1.0) };
        if self.bar_center_align != "after-left" {
            self.bar_center_align = "center".into();
        }
        if !crate::desk::switcher::MODES.iter().any(|(k, _)| *k == self.desk_switcher_mode) {
            self.desk_switcher_mode = "windows".into();
        }
        self.desk_place.retain(|k, v| crate::desk::place::valid(k, v));
        if !crate::desk::icons::SIZES.iter().any(|(k, _)| *k == self.desk_icon_size) {
            self.desk_icon_size = "medium".into();
        }
        if !crate::desk::start::ORDERS.iter().any(|(k, _)| *k == self.desk_start_order) {
            self.desk_start_order = "alpha".into();
        }
        if !crate::desk::icons::SORTS.iter().any(|(k, _)| *k == self.desk_icon_sort) {
            self.desk_icon_sort = "name".into();
        }
        if !crate::desk::taskbar::GROUPS.iter().any(|(k, _)| *k == self.desk_group) {
            self.desk_group = "never".into();
        }
        if !crate::desk::taskbar::EDGES.iter().any(|(k, _)| *k == self.desk_taskbar_edge) {
            self.desk_taskbar_edge = "bottom".into();
        }
        if !crate::bar::EDGES.iter().any(|(k, _)| *k == self.bar_pos) {
            self.bar_pos = "top".into();
        }
        if self.temp_style != "compact" {
            self.temp_style = "full".into();
        }
        self.theme_apps.retain(|a| THEME_APPS.iter().any(|t| t.0 == a));
        self.theme_apps.sort_by_key(|a| THEME_APPS.iter().position(|t| t.0 == a));
        self.theme_apps.dedup();
        if self.tray_mode != "arrow" {
            self.tray_mode = "icons".into();
        }
        self.blur_strength = self.blur_strength.clamp(1, 8);
        if !crate::winanim::MODES.contains(&self.window_anim.as_str()) {
            self.window_anim = "look".into();
        }
        self.clip_width = self.clip_width.clamp(320, 640);
        self.clip_rows = self.clip_rows.clamp(4, 12);
        self.clip_max_items = self.clip_max_items.clamp(50, 2000);
        self.clip_alpha = self.clip_alpha.clamp(0, 100);
        self.clip_radius = self.clip_radius.clamp(-1, 32);
        self.clip_border = self.clip_border.clamp(-1, 6);
        self.clip_shadow = self.clip_shadow.clamp(-1, 100);
        self.clip_auto_clear_days = self.clip_auto_clear_days.clamp(0, 365);
        self.clip_exclude = self.clip_exclude.chars().filter(|c| !c.is_control()).take(400).collect();
        if !["", "12", "24"].contains(&self.greet_hour.as_str()) {
            self.greet_hour.clear();
        }
        // «auto» был значением по умолчанию (рыбка Neri): теперь по умолчанию значок дистрибутива
        if self.fetch_logo == "auto" {
            self.fetch_logo = "distro".into();
        }
        if !["distro", "pixel", "image", "blocks"].contains(&self.fetch_logo.as_str()) {
            self.fetch_logo = "distro".into();
        }
        if self.icon_style == "normal" {
            // the old name of the smooth vector icons: they are the line set now
            self.icon_style = "line".into();
        }
        if !["", "line", "pixel"].contains(&self.icon_style.as_str()) {
            self.icon_style.clear();
        }
        if !self.bar_icon_style.is_empty() && !crate::baricons::valid(&self.bar_icon_style) {
            self.bar_icon_style.clear();
        }
        if !crate::baricons::SHAPES.contains(&self.bar_icon_shape.as_str()) {
            self.bar_icon_shape.clear();
        }
        self.bar_icon_shapes.retain(|k, v| !k.is_empty() && crate::baricons::SHAPES.contains(&v.as_str()));
        self.bar_icon_fills.retain(|k, v| !k.is_empty() && crate::baricons::FILLS.contains(&v.as_str()));
        if !self.bar_icon_fill.is_empty() && !crate::baricons::FILLS.contains(&self.bar_icon_fill.as_str()) {
            self.bar_icon_fill.clear();
        }
        if !self.bar_module_style.is_empty() && !crate::modchip::valid(&self.bar_module_style) {
            self.bar_module_style.clear();
        }
        self.bar_module_styles.retain(|k, v| !k.is_empty() && crate::modchip::valid(v));
        if !crate::modchip::valid_density(&self.bar_density) {
            self.bar_density.clear();
        }
        self.bar_icon_styles.retain(|k, v| !k.is_empty() && crate::baricons::valid(v));
        for p in [&mut self.profile_battery, &mut self.profile_ac] {
            if !["", "power-saver", "balanced", "performance"].contains(&p.as_str()) {
                p.clear();
            }
        }
        if !["keep", "idle", "idle_battery"].contains(&self.kbd_light.as_str()) {
            self.kbd_light = "idle_battery".into();
        }
        self.kbd_idle_secs = self.kbd_idle_secs.clamp(5, 600);
        if !["screen", "window", "program"].contains(&self.kbd_adapt_mode.as_str()) {
            self.kbd_adapt_mode = "window".into();
        }
        if !["accurate", "natural", "vivid", "cinematic", "subtle"].contains(&self.kbd_adapt_profile.as_str()) {
            self.kbd_adapt_profile = "natural".into();
        }
        self.kbd_adapt_gamma = if self.kbd_adapt_gamma.is_finite() { self.kbd_adapt_gamma.clamp(1.0, 3.0) } else { 2.2 };
        self.kbd_adapt_saturation = if self.kbd_adapt_saturation.is_finite() { self.kbd_adapt_saturation.clamp(0.0, 2.0) } else { 1.0 };
        self.kbd_adapt_brightness = if self.kbd_adapt_brightness.is_finite() { self.kbd_adapt_brightness.clamp(0.3, 1.5) } else { 1.0 };
        if !["eco", "balanced", "fast"].contains(&self.kbd_adapt_rate.as_str()) {
            self.kbd_adapt_rate = "balanced".into();
        }
        if !["slower", "same", "off"].contains(&self.kbd_adapt_battery.as_str()) {
            self.kbd_adapt_battery = "slower".into();
        }
        self.wall_radius = self.wall_radius.clamp(-1, 24);
        self.wall_card_alpha = self.wall_card_alpha.clamp(0.5, 1.0);
        self.wall_shadow = self.wall_shadow.clamp(0, 100);
        self.notif_radius = self.notif_radius.clamp(-1, 24);
        self.notif_border = self.notif_border.clamp(-1, 4);
        self.notif_shadow = self.notif_shadow.clamp(-1, 100);
        self.notif_blur = self.notif_blur.clamp(-1, 1);
        if self.notif_alpha != 0.0 {
            self.notif_alpha = self.notif_alpha.clamp(0.2, 1.0);
        }
        if !["surface", "global"].contains(&self.notif_override.as_str()) {
            self.notif_override = "surface".into();
        }
        self.widget_radius = self.widget_radius.clamp(-1, 24);
        self.widget_border = self.widget_border.clamp(-1, 4);
        self.widget_shadow = self.widget_shadow.clamp(-1, 100);
        if !matches!(self.widget_override_mode.as_str(), "surface" | "global") {
            self.widget_override_mode = "surface".into();
        }
        for w in self.widgets.iter_mut() {
            w.radius = w.radius.clamp(-1, 24);
            w.border = w.border.clamp(-1, 4);
            w.shadow = w.shadow.clamp(-1, 100);
            w.blur = w.blur.clamp(-1, 1);
            w.refresh = w.refresh.clamp(0, 60);
            if w.alpha != 0.0 {
                w.alpha = w.alpha.clamp(0.2, 1.0);
            }
        }
        self.bar_radius = self.bar_radius.clamp(-1, 24);
        self.bar_shadow = self.bar_shadow.clamp(0, 150);
        self.popup_radius = self.popup_radius.clamp(-1, 24);
        self.popup_border = self.popup_border.clamp(-1, 5);
        self.popup_shadow = self.popup_shadow.clamp(0, 150);
        self.bar_shadow_size = self.bar_shadow_size.clamp(0, 24);
        self.bar_shadow_dy = self.bar_shadow_dy.clamp(0, 12);
        for (v, ok, d) in [
            (&mut self.bar_pill_unit, &["group", "module"][..], "group"),
            (&mut self.bar_ws_style, &["boxes", "dots", "orbs", "numbers", "circles"][..], "boxes"),
            (&mut self.bar_hover, &["module", "soft", "line", "none"][..], "module"),
            (&mut self.bar_bat_pct, &["always", "never", "unplugged", "low"][..], "always"),
        ] {
            if !ok.contains(&v.as_str()) {
                *v = d.into();
            }
        }
        self.bar_border = self.bar_border.clamp(-1, 4);
        self.bar_split_gap = self.bar_split_gap.clamp(2, 32);
        if !["hover", "click"].contains(&self.bar_notch_open.as_str()) {
            self.bar_notch_open = "hover".into();
        }
        if !["", "hug", "notch"].contains(&self.bar_shape.as_str()) {
            self.bar_shape.clear();
        }
        if !self.bar_panel.is_empty() && !crate::widgetpanel::valid_style(&self.bar_panel) {
            self.bar_panel.clear();
        }
        if !crate::widgetpanel::valid_style(&self.widget_panel) {
            self.widget_panel = "glass".into();
        }
        if self.widget_alpha != 0.0 {
            self.widget_alpha = self.widget_alpha.clamp(0.2, 1.0);
        }
        if !matches!(self.settings_look.as_str(), "orbit" | "auto" | "classic") {
            self.settings_look = "orbit".into();
        }
        if !crate::widgetpanel::valid_look(&self.widget_look) {
            self.widget_look = "plain".into();
        }
        if !["off", "quiet", "playful"].contains(&self.personality.as_str()) {
            self.personality = "quiet".into();
        }
        if !["dm", "md", "iso", "name", "jp"].contains(&self.date_style.as_str()) {
            self.date_style = "dm".into();
        }
        if !["satsun", "frisat"].contains(&self.weekend.as_str()) {
            self.weekend = "satsun".into();
        }
        if !["mon", "sun", "sat"].contains(&self.week_start.as_str()) {
            self.week_start = "mon".into();
        }
        if self.media_viz != "off" && !crate::widgets::STYLES.iter().any(|(k, _)| *k == self.media_viz) {
            self.media_viz = "bars".into();
        }
        if !MEDIA_VIEWS.iter().any(|(k, _)| *k == self.media_view) {
            self.media_view = "cover".into();
        }
        if !crate::notif::POS.iter().any(|(k, _)| *k == self.notif_pos) {
            self.notif_pos = "top-right".into();
        }
        if !crate::notif::OSD_POS.iter().any(|(k, _)| *k == self.osd_pos) {
            self.osd_pos = "bottom".into();
        }
        if !crate::wall::SCHEMES.iter().any(|x| x.0 == self.wall_scheme) {
            self.wall_scheme = "tonal".into();
        }
        // анимации: только известные группы и узоры, длительность в разумных пределах
        self.anims.retain(|k, _| ANIM_GROUPS.iter().any(|g| g.0 == k));
        for a in self.anims.values_mut() {
            for v in [&mut a.open, &mut a.close] {
                if !REVEALS.contains(&v.as_str()) {
                    v.clear();
                }
            }
            a.speed = if a.speed.is_finite() { a.speed.clamp(0.25, 3.0) } else { 1.0 };
        }
    }

    /// анимация группы (своя или та, что везде)
    pub fn anim_of(&self, g: &str) -> Anim {
        self.anims.get(g).cloned().unwrap_or_default()
    }

    /// узор группы при открытии или закрытии: свой, иначе общий `reveal`
    pub fn reveal_for(&self, g: &str, closing: bool) -> &str {
        let a = self.anims.get(g);
        let own = a.map(|a| if closing { &a.close } else { &a.open }).filter(|v| !v.is_empty());
        own.map(|v| v.as_str()).unwrap_or(&self.reveal)
    }

    /// открытие группы в мс: общая скорость × своя
    pub fn anim_ms(&self, g: &str) -> f32 {
        let base = ANIM_GROUPS.iter().find(|x| x.0 == g).map_or(230.0, |x| x.3);
        base * self.anim_speed.max(0.1) * self.anims.get(g).map_or(1.0, |a| a.speed)
    }

    /// разбор, прощающий ошибки: ключ с негодным значением берётся по умолчанию, а не весь
    /// файл (руками правят по одному ключу — одна опечатка не должна сбросить всё)
    pub fn lenient(text: &str) -> Settings {
        // всегда через Value: разбор Settings прямо из текста — ещё ~100 КБ кода в бинаре (второй
        // экземпляр serde-посетителя на ~200 полей) ради микросекунд на файл в несколько КБ
        let Some(user) = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| if let serde_json::Value::Object(m) = v { Some(m) } else { None }) else {
            eprintln!("neri-shell: {} is not JSON, defaults used", settings_path().display());
            return Settings::default();
        };
        if let Ok(s) = serde_json::from_value::<Settings>(serde_json::Value::Object(user.clone())) {
            return s;
        }
        let (bad, _) = Settings::problems(&user);
        let mut v = serde_json::Map::new();
        for (k, x) in user {
            if !bad.contains(&k) {
                v.insert(k, x);
            }
        }
        for k in &bad {
            eprintln!("neri-shell: bad value for {k} in the settings, default used");
        }
        serde_json::from_value(serde_json::Value::Object(v)).unwrap_or_default()
    }

    /// ключи файла с негодным значением и неизвестные ключи
    pub fn problems(user: &serde_json::Map<String, serde_json::Value>) -> (Vec<String>, Vec<String>) {
        let base = serde_json::to_value(Settings::default()).unwrap_or_default();
        let known = base.as_object().cloned().unwrap_or_default();
        let (mut bad, mut unknown) = (vec![], vec![]);
        for (k, x) in user {
            if !known.contains_key(k) {
                if !RETIRED.contains(&k.as_str()) {
                    unknown.push(k.clone());
                }
                continue;
            }
            let mut one = base.clone();
            one[k] = x.clone();
            if serde_json::from_value::<Settings>(one).is_err() {
                bad.push(k.clone());
            }
        }
        (bad, unknown)
    }

    /// число в своих пределах (NUMS): в JSON руками можно вписать что угодно
    pub fn num(&self, k: &str) -> i32 {
        let v = match k {
            "bar_pad_l" => self.bar_pad_l,
            "bar_pad_r" => self.bar_pad_r,
            "bar_gap" => self.bar_gap,
            "bar_sep_w" => self.bar_sep_w,
            "bar_mid" => self.bar_mid,
            "bar_task_gap" => self.bar_task_gap,
            "task_width" => self.task_width,
            "reveal_grain" => self.reveal_grain,
            "night_temp" => self.night_temp,
            "caffeine_minutes" => self.caffeine_minutes,
            "dock_zoom" => self.dock_zoom,
            "night_on_h" => self.night_on_h,
            "dnd_from" => self.dnd_from,
            "dnd_to" => self.dnd_to,
            "night_off_h" => self.night_off_h,
            "win_gap" => self.win_gap,
            "win_left" => self.win_left,
            "win_right" => self.win_right,
            "win_top" => self.win_top,
            "win_bottom" => self.win_bottom,
            "bar_width_pc" => self.bar_width_pc,
            "bar_notch_radius" => self.bar_notch_radius,
            "bar_notch_width" => self.bar_notch_width,
            "bar_notch_pad" => self.bar_notch_pad,
            "bar_margin" => self.bar_margin,
            "bar_height" => self.bar_height,
            "win_radius" => self.win_radius,
            "win_border" => self.win_border,
            "notif_offset" => self.notif_offset,
            "osd_offset" => self.osd_offset,
            _ => 0,
        };
        NUMS.iter().find(|n| n.0 == k).map(|n| v.clamp(n.1, n.2)).unwrap_or(v)
    }

    /// шаг числа стрелкой или колесом: d = ±1 шаг
    pub fn step_num(&mut self, k: &str, d: i32) {
        let Some(&(_, lo, hi, step)) = NUMS.iter().find(|n| n.0 == k) else { return };
        let v = (self.num(k) + d * step).clamp(lo, hi);
        match k {
            "bar_pad_l" => self.bar_pad_l = v,
            "bar_pad_r" => self.bar_pad_r = v,
            "bar_gap" => self.bar_gap = v,
            "bar_sep_w" => self.bar_sep_w = v,
            "bar_mid" => self.bar_mid = v,
            "bar_task_gap" => self.bar_task_gap = v,
            "task_width" => self.task_width = v,
            "reveal_grain" => self.reveal_grain = v,
            "night_temp" => self.night_temp = v,
            "caffeine_minutes" => self.caffeine_minutes = v,
            "dock_zoom" => self.dock_zoom = v,
            "night_on_h" => self.night_on_h = v,
            "dnd_from" => self.dnd_from = v,
            "dnd_to" => self.dnd_to = v,
            "night_off_h" => self.night_off_h = v,
            "win_gap" => self.win_gap = v,
            "win_left" => self.win_left = v,
            "win_right" => self.win_right = v,
            "win_top" => self.win_top = v,
            "win_bottom" => self.win_bottom = v,
            "bar_width_pc" => self.bar_width_pc = v,
            "bar_notch_radius" => self.bar_notch_radius = v,
            "bar_notch_width" => self.bar_notch_width = v,
            "bar_notch_pad" => self.bar_notch_pad = v,
            "bar_margin" => self.bar_margin = v,
            "bar_height" => self.bar_height = v,
            "win_radius" => self.win_radius = v,
            "win_border" => self.win_border = v,
            "notif_offset" => self.notif_offset = v,
            "osd_offset" => self.osd_offset = v,
            _ => {}
        }
    }

    /// модуль m есть в баре (с любой стороны)
    /// the CRT effect for a surface (`bar`: the bar, else windows/menus/popups/dock/widgets): None when it is off or not wanted there.
    /// The defaults are the classic look: 22% dark lines, 6% on a light theme
    pub fn crt(&self, light: bool, bar: bool) -> Option<neri_px::gfx::Crt> {
        if !self.scanlines || (bar && !self.crt_bar) || (!bar && !self.crt_panels) {
            return None;
        }
        let pitch = self.crt_pitch.clamp(1, 4);
        let mut k = self.crt_strength.clamp(5, 60) as f32 / 100.0;
        let mut grille = self.crt_grille.clamp(0, 40) as f32 / 100.0;
        if self.crt_auto {
            // text must stay readable: thick lines are weaker (a line crossing a letter hides more of it), the colour mask is capped, and a light theme gets the old 6 percent
            k = k.min(0.30 / pitch as f32);
            grille = grille.min(0.25);
            if light {
                k *= 6.0 / 22.0;
            }
        }
        Some(neri_px::gfx::Crt { k, pitch, vertical: self.crt_vertical, grille, vignette: self.crt_vignette.clamp(0, 60) as f32 / 100.0 })
    }

    pub fn on_bar(&self, m: &str) -> bool {
        self.bar_left.iter().chain(&self.bar_center).chain(&self.bar_right).any(|x| x == m)
    }

    /// плеер виден и без всплывашки звука: модуль `media` в баре или виджет музыки
    pub fn media_placed(&self) -> bool {
        self.on_bar("media") || self.notch_media() || crate::widgetkind::any_needs(&self.widgets, crate::widgetkind::Need::Media)
    }

    /// эквалайзер рисуется вне всплывашек: в модуле `media` (если не выключен) или в виджете музыки
    pub fn viz_placed(&self) -> bool {
        ((self.on_bar("media") || self.notch_media()) && self.media_viz != "off") || crate::widgetkind::any_needs(&self.widgets, crate::widgetkind::Need::Media)
    }

    /// the notch (or its card) can show the player: the equaliser and the progress need audio levels and redraws like the `media` module does.
    /// Before this the notch was not counted, so no audio was captured for it and its bars never moved
    pub fn notch_media(&self) -> bool {
        // the notch is either the "notch" module on a bar side, or the hug notch of its own (`barNotch`) whose modules are `barNotchMods`
        let hosts = self.on_bar("notch") || (self.bar_notch && self.bar_notch_mods.iter().any(|m| m == "notchdyn" || m == "media"));
        hosts && self.bar_notch_show != "clock"
    }

    /// модули стороны бара: 0 — слева, 1 — по центру, 2 — справа, 3 — выемки
    pub fn side_mut(&mut self, i: usize) -> &mut Vec<String> {
        match i {
            0 => &mut self.bar_left,
            1 => &mut self.bar_center,
            3 => &mut self.bar_notch_mods,
            _ => &mut self.bar_right,
        }
    }

    /// the look of this file: the `look` key; a file from before the key (no `look`, no `lookV`) is checked once. It moves to the shipped default
    /// look only when its owner never customised the look (none of `LOOK_CUSTOM_KEYS` in the file); otherwise it keeps what they see
    /// (hybrid, or plain for `preset` plain) and the control "go back to the previous look" stays in settings. `target` is `DEFAULT_LOOK`
    fn migrate_look(&mut self, raw: &str, target: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        let Some(o) = v.as_object() else { return };
        if o.contains_key("look") || o.contains_key("lookV") {
            self.look_v = 1;
            return;
        }
        let custom = LOOK_CUSTOM_KEYS.iter().any(|k| o.contains_key(*k));
        // the old file's own preset decides: a file without the key had the old default "neri", not today's
        let keep = if o.get("preset").and_then(|p| p.as_str()) == Some("plain") { "plain" } else { "hybrid" };
        if custom {
            self.look = keep.into();
            if !o.contains_key("preset") {
                self.preset = if keep == "plain" { "plain" } else { "neri" }.into();
            }
            // Neri's icon theme belongs to the Orbit default: a file that never chose one keeps the system's
            if !o.contains_key("iconTheme") && self.icon_theme == "Neri" {
                self.icon_theme.clear();
            }
            // the old default drew smooth vector icons (`iconStyle` "normal"): a file that never chose keeps seeing line icons
            if !o.contains_key("iconStyle") {
                self.icon_style = "line".into();
            }
        } else {
            self.set_look(target);
        }
        self.look_v = 1;
    }

    /// the look of the settings as an id
    pub fn look_id(&self) -> neri_px::look::LookId {
        neri_px::look::LookId::resolve(&self.look, &self.preset)
    }

    /// choose a look and bring along what it needs to look right: `preset` (so the old tests of "plain" still read it), the reveal, the icon
    /// kind and the glass. The person's own colours, corners, radius and shadow stay
    pub fn set_look(&mut self, id: &str) {
        let Some(l) = neri_px::look::LookId::from_id(id) else { return };
        let d = Settings::default();
        self.look = l.id().into();
        self.preset = if l.smooth() { "plain" } else { "neri" }.into();
        match l {
            neri_px::look::LookId::Orbit => {
                self.reveal = "fade".into();
                self.icon_pixel = false;
                self.glass = neri_px::tokens::ORBIT_OPACITY;
                if self.icon_theme.is_empty() {
                    self.icon_theme = "Neri".into();
                }
            }
            neri_px::look::LookId::Plain => {
                self.reveal = "fade".into();
                self.icon_pixel = false;
                self.glass = 1.0;
            }
            _ => {
                self.reveal = d.reveal;
                self.icon_pixel = d.icon_pixel;
                self.glass = d.glass;
                // Neri's own icons belong to Orbit; hybrid and pixel keep the system's (or what the person picked)
                if self.icon_theme == "Neri" {
                    self.icon_theme = d.icon_theme;
                }
            }
        }
    }

    /// раньше бар сам ставил разделитель между группами модулей; теперь это модуль "sep"
    fn migrate_seps(&mut self) {
        if self.bar_v >= 1 {
            return;
        }
        self.bar_v = 1;
        if self.bar_left.iter().chain(&self.bar_right).any(|m| m == "sep") {
            return;
        }
        for l in [&mut self.bar_left, &mut self.bar_right] {
            let mut out: Vec<String> = vec![];
            for m in l.drain(..) {
                if out.last().map(|p| crate::barmods::group(p) != crate::barmods::group(&m)).unwrap_or(false) {
                    out.push("sep".into());
                }
                out.push(m);
            }
            *l = out;
        }
    }

    /// старый формат настроек: clockOn/clockX… → список виджетов. Только когда старые ключи есть:
    /// файл установщика (палитра, язык) и написанный руками тоже без `widgets`, но они новые —
    /// иначе barRight заменялся старым набором (без батареи, профиля и разделителей)
    /// appThemes (≤ 2.6: foot, cava, starship сверх постоянных) → themeApps (все, кого красить)
    fn migrate_theme_apps(&mut self, raw: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        if v.get("themeApps").is_some() {
            return;
        }
        let Some(old) = v.get("appThemes").and_then(|x| x.as_array()) else { return };
        let had = |id: &str| old.iter().any(|x| x.as_str() == Some(id));
        self.theme_apps = THEME_APPS.iter().map(|a| a.0).filter(|id| !matches!(*id, "foot" | "cava" | "starship") || had(id)).map(String::from).collect();
    }

    fn migrate(&mut self, raw: &str) {
        const MODS: &[(&str, &str)] = &[("tray", "barTray"), ("net", "barNet"), ("kb", "barKb"), ("cpu", "barCpu"), ("ram", "barRam"), ("vol", "barVol"), ("clock", "barClock")];
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        let old = ["clockOn", "clockX", "clockY", "barTasks"].iter().chain(MODS.iter().map(|(_, k)| k)).any(|k| v.get(*k).is_some());
        if v.get("widgets").is_some() || !old {
            return;
        }
        let num = |k: &str| v.get(k).and_then(|x| x.as_f64()).map(|x| x as i32);
        let flag = |k: &str| v.get(k).and_then(|x| x.as_bool());
        let mut ws = vec![];
        let mut c = Widget::new(1, "clock");
        c.on = flag("clockOn").unwrap_or(true);
        c.x = num("clockX").unwrap_or(48);
        c.y = num("clockY").unwrap_or(72);
        ws.push(c);
        self.widgets = ws;
        let mut right = vec![];
        for &(m, k) in MODS {
            if flag(k).unwrap_or(true) {
                right.push(m.to_string());
            }
        }
        right.push("settings".into());
        right.push("power".into());
        self.bar_right = right;
        if flag("barTasks") == Some(false) {
            self.bar_center.clear();
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default() + "\n"
    }

    /// то, что шелл отдаёт всем модулям (~/.config/neri/style.json); те же ключи читает neri_px::look.
    /// Необязательное выкладывается, только когда задано: иначе решает пресет
    pub fn style_value(&self) -> serde_json::Value {
        const KEYS: [&str; 29] = [
            "preset", "look", "palette", "accent", "tint", "glass", "lift", "inner", "light", "lang", "reveal", "revealGrain", "animations", "animSpeed", "lite", "iconTheme", "blurShell", "iconPixel", "iconTint", "iconFrames", "iconFrameApps", "iconFrameKinds",
            "fontShell", "fontFiles", "fontView", "highContrast", "reduceMotion", "readabilityGuard", "motionSpring",
        ];
        let all = serde_json::to_value(self).unwrap_or_default();
        let mut o = serde_json::Map::new();
        for k in KEYS {
            if let Some(v) = all.get(k) {
                o.insert(k.to_string(), v.clone());
            }
        }
        if !self.corners.is_empty() {
            o.insert("corners".into(), self.corners.clone().into());
        }
        if !self.shadow.is_empty() {
            o.insert("shadow".into(), self.shadow.clone().into());
        }
        if self.radius >= 0 {
            o.insert("radius".into(), self.radius.into());
        }
        let mut colors = self.colors.clone();
        // the wallpaper's second colour becomes the theme's `bright` role, unless the person set that role by hand
        if self.wall_accent && neri_px::theme::parse_hex(&self.accent2).is_some() {
            colors.entry("bright".to_string()).or_insert_with(|| self.accent2.clone());
        }
        // the wallpaper's second colour is also the Orbit look's second accent
        if self.wall_accent && neri_px::theme::parse_hex(&self.accent2).is_some() {
            colors.entry("accent2".to_string()).or_insert_with(|| self.accent2.clone());
        }
        if !colors.is_empty() {
            o.insert("colors".into(), serde_json::to_value(&colors).unwrap_or_default());
        }
        // the motion module: the six groups' multipliers, from the per-group animation settings (windows, popups, menus, widgets)
        let mut mult = serde_json::Map::new();
        // two old groups per new one (popups + notifs, widgets + dock): the first listed wins
        for (id, a) in ANIM_GROUPS.iter().filter_map(|g| self.anims.get(g.0).map(|a| (g.0, a))) {
            let g = neri_px::motion::Group::of_anim_id(id);
            mult.entry(g.id().to_string()).or_insert_with(|| (a.speed as f64).into());
        }
        if !mult.is_empty() {
            o.insert("motionMult".into(), serde_json::Value::Object(mult));
        }
        serde_json::Value::Object(o)
    }

    /// шрифт шелла: свой; у нейтрального вида пустой — системный, а не Tiny5
    pub fn font_family(&self) -> String {
        if self.font_shell.is_empty() && self.preset == "plain" {
            "sans".into()
        } else {
            self.font_shell.clone()
        }
    }

    pub fn accent_rgb(&self) -> u32 {
        if let Some(h) = crate::theme::parse_hex(&self.accent) {
            return h;
        }
        crate::theme::PRESETS.iter().find(|p| p.id == self.palette).unwrap_or(&crate::theme::PRESETS[0]).accent
    }

    pub fn next_widget_id(&self) -> u32 {
        self.widgets.iter().map(|w| w.id).max().unwrap_or(0) + 1
    }

    pub fn widget_mut(&mut self, id: u32) -> Option<&mut Widget> {
        self.widgets.iter_mut().find(|w| w.id == id)
    }

    /// плавающие окна для просмотра фото и видео (settings → окна)
    fn float_kdl(&self, l: &mut Vec<String>) {
        let size = |l: &mut Vec<String>, w: f32, h: f32| {
            l.push(format!("    default-column-width {{ proportion {:.2}; }}", w));
            l.push(format!("    default-window-height {{ proportion {:.2}; }}", h));
        };
        if self.float_media {
            l.push("// photo and video viewers open as a floating window, not as a new column".into());
            l.push("window-rule {".into());
            l.push("    match app-id=r#\"(?i)(telegram|ayugram|64gram|kotatogram)\"# title=r#\"^(Media viewer|Просмотр медиа|Медиапросмотрщик)$\"#".into()); // i18n-ok
            for id in ["neri-view", "neri-play", "imv", "feh", "nsxiv", "sxiv", "org\\.gnome\\.Loupe", "org\\.gnome\\.eog", "org\\.kde\\.gwenview", "qimgv", "swayimg", "mpv", "vlc", "org\\.gnome\\.Showtime"] {
                l.push(format!("    match app-id=r#\"^{id}$\"#"));
            }
            l.push("    open-floating true".into());
            l.push("    open-fullscreen false".into());
            l.push("    open-focused true".into());
            size(l, self.float_w, self.float_h);
            l.push("}".into());
            l.push(String::new());
        }
        if self.float_pip {
            l.push("window-rule {".into());
            l.push("    match title=r#\"^(Picture-in-Picture|Картинка в картинке)$\"#".into()); // i18n-ok
            l.push("    open-floating true".into());
            l.push("    default-floating-position x=24 y=56 relative-to=\"bottom-right\"".into());
            l.push("    default-column-width { fixed 480; }".into());
            l.push("    default-window-height { fixed 270; }".into());
            l.push("}".into());
            l.push(String::new());
        }
        let extra = crate::games::id_regexes(&self.float_apps);
        if !extra.is_empty() {
            l.push("// your own floating apps (settings → windows)".into());
            l.push("window-rule {".into());
            for re in extra {
                l.push(format!("    match app-id=r#\"{re}\"#"));
            }
            l.push("    open-floating true".into());
            size(l, self.float_w, self.float_h);
            l.push("}".into());
            l.push(String::new());
        }
    }

    /// отступы и рамка окон: gaps — между окнами и у краёв; struts добирают край до заданного
    /// (бывают и отрицательными, если край уже промежутка). struts в niri не сливаются между
    /// файлами: свои в user.kdl заменят эти целиком. Рамка — толщина (цвета — neri-colors.kdl)
    fn layout_kdl(&self, l: &mut Vec<String>) {
        let g = self.num("win_gap");
        l.push("// window gaps and border (settings → windows): between windows, from the screen edges".into());
        l.push("layout {".into());
        l.push(format!("    gaps {g}"));
        l.push("    struts {".into());
        for (side, k) in [("left", "win_left"), ("right", "win_right"), ("top", "win_top"), ("bottom", "win_bottom")] {
            l.push(format!("        {side} {}", self.num(k) - g));
        }
        l.push("    }".into());
        match self.num("win_border") {
            0 => l.push("    border { off; }".into()),
            b => l.push(format!("    border {{ on; width {b}; }}")),
        }
        l.push("}".into());
        l.push(String::new());
    }

    /// углы окон: скругление по геометрии окна (рамка niri идёт по нему же). Окна на весь экран и
    /// развёрнутые niri и так рисует прямыми, игры — прямые правилом games::kdl. В режиме «стол»
    /// над плавающим окном — пиксельный заголовок шелла: у таких окон скруглены только нижние углы,
    /// и заголовок прилегает без щели
    fn corners_kdl(&self, l: &mut Vec<String>) {
        let r = self.num("win_radius");
        if r == 0 {
            return;
        }
        l.push("// window corners (settings → windows)".into());
        l.push("window-rule {".into());
        l.push(format!("    geometry-corner-radius {r}"));
        l.push("    clip-to-geometry true".into());
        l.push("}".into());
        if self.stacking && self.titlebars {
            l.push("window-rule {".into());
            l.push("    match is-floating=true".into());
            l.push(format!("    geometry-corner-radius 0 0 {r} {r}"));
            l.push("}".into());
        }
        l.push(String::new());
    }

    /// «не беспокоить» сейчас: ручной переключатель или расписание в этот час (0–23)
    pub fn dnd_at(&self, hour: u32) -> bool {
        self.dnd || (self.dnd_schedule && dnd_window(hour, self.dnd_from.clamp(0, 23) as u32, self.dnd_to.clamp(0, 23) as u32))
    }

    /// тема так, как её видят все программы Neri (тот же разбор style.json, что и у модулей): с высокой контрастностью, если она включена
    pub fn theme(&self) -> crate::theme::Theme {
        neri_px::look::Look::from_json(&self.style_value(), Some(self.light)).theme
    }

    /// анимации на деле: выключены и сами, и в лёгком режиме
    pub fn anim(&self) -> bool {
        self.animations && !self.lite && !self.reduce_motion && !(self.saver_calm && crate::profile::saver())
    }
    /// размытие под панелями шелла и под терминалами на деле (лёгкий режим их снимает)
    /// рисовать обычные (векторные) значки: выбрано прямо или стиль нейтральный
    pub fn vector_icons(&self) -> bool {
        match self.icon_style.as_str() {
            "line" | "normal" => true,
            "pixel" => false,
            _ => self.preset == "plain",
        }
    }
    pub fn blur_on(&self) -> bool {
        self.blur_shell && !self.lite
    }
    pub fn blur_term(&self) -> bool {
        self.blur_term && !self.lite
    }

    /// программы из castHide (настройки → окна): зрители трансляций видят на их месте чёрное, у тебя на
    /// экране всё как обычно; снимки экрана их видят — это не трансляция
    fn cast_hide_kdl(&self, l: &mut Vec<String>) {
        // как в правилах игр: «steam*» — все app-id с этим началом, остальное — буквально; одна «*»
        // спрятала бы все окна — пропускается (и правило без match тоже: оно легло бы на все окна)
        let res = crate::games::id_regexes(&self.cast_hide);
        if res.is_empty() {
            return;
        }
        l.push("// hidden from screen sharing (settings → windows): black for viewers, as usual on your screen".into());
        l.push("window-rule {".into());
        for re in res {
            l.push(format!("    match app-id=r#\"{re}\"#"));
        }
        l.push("    block-out-from \"screencast\"".into());
        l.push("}".into());
        l.push(String::new());
    }

    /// rules.kdl для niri уровня `lvl` (0 — сток, иначе наш форк: allow-tearing; ≥ 4 —
    /// `show-only-in`; ≥ 5 — `hide-from`); curtain — шторка опущена (без `show-only-in` тогда
    /// прячутся окна). Матовость — размытие под терминалами (панели шелла — своим регионом)
    pub fn fx_kdl(&self, lvl: u32, curtain: bool) -> String {
        let mut l: Vec<String> = vec!["// neri: written by the shell (settings → look, windows, games, services). Do not edit by hand: it is rewritten.".into(), String::new()];
        if self.desk_switcher {
            l.push("recent-windows { off; }".into());
            l.push(String::new());
        }
        self.float_kdl(&mut l);
        self.layout_kdl(&mut l);
        self.corners_kdl(&mut l);
        crate::winanim::kdl(crate::winanim::effective(&self.window_anim, self.look_id(), self.animations && !self.lite && !self.reduce_motion), &mut l);
        crate::games::kdl(self, lvl > 0, &mut l);
        crate::skwd::kdl(self, &mut l);
        crate::keepopaque::kdl(self.keep_playing_opaque, &mut l);
        crate::curtain::kdl(lvl, curtain, self.notif_cast, &mut l);
        self.cast_hide_kdl(&mut l);
        if self.lite {
            crate::lite::kdl(&mut l);
        }
        if !self.blur_term() && !self.blur_on() {
            l.push("blur { off; }".into());
            return l.join("\n") + "\n";
        }
        let (passes, offset) = blur_params(self.blur_strength);
        for s in ["blur {".to_string(), format!("    passes {passes}"), format!("    offset {offset}"), "    noise 0.03".into(), "    saturation 1.2".into(), "}".into(), String::new()] {
            l.push(s);
        }
        let xray = if self.blur_xray { "" } else { " xray false;" };
        if self.blur_term() {
            for s in ["window-rule {".to_string(), "    match app-id=r#\"^(kitty|foot|Alacritty|org\\.wezfurlong\\.wezterm|com\\.mitchellh\\.ghostty)$\"#".into(), format!("    background-effect {{ blur true;{xray} }}"), "}".into(), String::new()] {
                l.push(s);
            }
        }
        if self.blur_on() {
            // окно Neri Monitor рисуется полупрозрачным (стекло из стиля), а блюр ему даёт это правило: свой регион он не отдаёт
            for s in ["window-rule {".to_string(), "    match app-id=r#\"^neri-monitor$\"#".into(), format!("    background-effect {{ blur true;{xray} }}"), "}".into(), String::new()] {
                l.push(s);
            }
        }
        if !self.blur_xray && self.blur_on() {
            // панели и окна шелла (настройки, шпаргалка, лаунчер, меню питания…): без xray размытие берёт и окна за ними, а не только
            // обои. Раньше окна шелла в список не входили и размывали только обои, хоть пользователь и выбрал «окна тоже»
            for s in ["layer-rule {", "    match namespace=\"^neri-(bar|popup|menu|notif|dock|osd|settings|cheat|launcher|power|reply|walls|gallery)$\"", "    background-effect { xray false; }", "}", ""] {
                l.push(s.into());
            }
        }
        // панели шелла niri размывает по региону, который шелл отдаёт через ext-background-effect:
        // правило на всю поверхность захватило бы и прозрачные поля под тенью
        l.join("\n") + "\n"
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_hug_notch_with_a_live_part_wants_the_equaliser_and_the_weather() {
        // the owner's real shape: barNotch on, the live part in the notch's own list, no "notch" module on any bar side
        let j = serde_json::json!({"barNotch": true, "barNotchMods": ["launcher", "workspaces", "sep", "notchdyn", "sep", "net", "vol", "bat", "control"], "barLeft": ["clock"], "barCenter": [], "barRight": ["tray"]});
        let mut s = super::Settings::lenient(&j.to_string());
        s.sanitize();
        assert!(s.notch_media(), "the notch shows the player, so it needs the audio levels");
        assert!(s.viz_placed() && s.media_placed());
        s.bar_notch_show = "clock".into();
        assert!(!s.notch_media(), "a notch that only shows the clock does not");
        s.bar_notch_show = "auto".into();
        s.bar_notch = false;
        assert!(!s.notch_media(), "and no notch, no demand");
    }

    #[test]
    fn a_custom_bind_with_a_bad_app_or_action_is_dropped_on_load() {
        let ok = |app: &str, action: &str| {
            let j = serde_json::json!({"customBinds": [{"key": "Mod+F1", "cmd": "x", "app": app, "action": action}]});
            let mut s = super::Settings::lenient(&j.to_string());
            s.sanitize();
            s.custom_binds.len() == 1
        };
        assert!(ok("org.mozilla.firefox.desktop", "new-private-window"));
        assert!(ok("", ""));
        assert!(!ok("a\" b", ""), "a quote is dropped");
        assert!(!ok("app", "x; rm -rf ~"));
        assert!(!ok(&"a".repeat(201), ""));
    }

    #[test]
    fn safe_mode_never_writes_over_the_settings_file() {
        let s = std::path::Path::new("/x/shell.json");
        let other = std::path::Path::new("/x/palette.json");
        assert!(!super::may_write(s, s, true), "defaults must not replace the person's file");
        assert!(super::may_write(other, s, true), "other files are still written");
        assert!(super::may_write(s, s, false), "normally the settings are saved");
    }


    /// у каждого ключа страницы есть ключ в настройках: опечатка не должна молча оставить ключ несброшенным
    #[test]
    fn every_page_key_exists() {
        let d = serde_json::to_value(Settings::default()).unwrap();
        let keys: Vec<&String> = d.as_object().unwrap().keys().collect();
        for tab in ["color", "look", "fonts", "anim", "wall", "bar", "widgets", "dock", "windows", "notif", "comfort", "region", "system", "games", "clipboard", "login"] {
            let list = super::page_keys(tab);
            assert!(!list.is_empty(), "{tab}");
            for p in list {
                let found = match p.strip_suffix('*') {
                    Some(pre) => keys.iter().any(|k| k.starts_with(pre)),
                    None => keys.iter().any(|k| *k == p),
                };
                assert!(found, "page {tab}: no setting called {p}");
            }
        }
        assert!(super::page_keys("keys").is_empty() && super::page_keys("updates").is_empty());
    }

    /// сброс страницы возвращает только её ключи
    #[test]
    fn the_changed_list_names_what_differs_and_each_can_be_reset() {
        let mut s = Settings::default();
        assert!(s.changed_pairs().is_empty());
        s.bar_pills = !s.bar_pills;
        let l = s.changed_pairs();
        assert!(l.iter().any(|(k, _)| k == "barPills"), "{l:?}");
        assert!(s.reset_json_key("barPills"));
        assert!(s.changed_pairs().is_empty());
        assert!(!s.reset_json_key("barPills"), "already the factory value");
        assert!(!s.reset_json_key("noSuchKey"));
    }

    #[test]
    fn reset_page_touches_only_its_own_keys() {
        let mut s = Settings { clock12: true, dock_size: 64, night_temp: 3000, palette: "ash".into(), ..Settings::default() };
        let n = s.reset_page("dock");
        assert!(n >= 1);
        assert_eq!(s.dock_size, Settings::default().dock_size);
        // чужие страницы не тронуты
        assert!(s.clock12 && s.night_temp == 3000 && s.palette == "ash");
        assert_eq!(s.reset_page("dock"), 0);
        assert_eq!(s.reset_page("region") >= 1, true);
        assert!(!s.clock12);
        // страница без ключей — ничего
        assert_eq!(s.reset_page("keys"), 0);
        assert_eq!(s.night_temp, 3000);
    }
    /// the readability guard does not limit the opacity: the panel is as see-through as it was set, and the guard keeps the TEXT readable (a backing)
    #[test]
    fn the_readability_guard_keeps_text_readable_at_any_opacity() {
        for guard in [true, false] {
            let mut s = Settings { readability_guard: guard, glass: 0.3, popup_alpha: 0.3, window_alpha: 0.3, ..Settings::default() };
            s.sanitize();
            assert_eq!((s.glass, s.popup_alpha, s.window_alpha), (0.3, 0.3, 0.3), "guard {guard}: the opacity is the owner's");
        }
        let mut s = Settings { glass: 0.01, ..Settings::default() };
        s.sanitize();
        assert_eq!(s.glass, 0.15, "never below 0.15 (panels would be almost invisible)");
        let theme = |guard: bool| neri_px::look::Look::from_json(&Settings { glass: 0.3, readability_guard: guard, ..Settings::default() }.style_value(), Some(false)).theme;
        // the panel itself keeps its opacity either way
        assert!((theme(true).glass_bg().a() as f32 / 255.0 - 0.3).abs() < 0.01);
        // guard on: a backing behind the text brings the density up to the floor; off: none
        assert!(theme(true).scrim_for(0.3).is_some());
        assert!(theme(false).scrim_for(0.3).is_none());
        // a dense panel (the default) gets none: the default look is untouched
        assert!(theme(true).scrim_for(0.86).is_none());
    }

    /// K-09 (B-01): «reset» on the night-light page used to turn off do-not-disturb, the caffeine timer and the fish's character too
    #[test]
    fn resetting_the_night_light_page_leaves_caffeine_dnd_and_the_character_alone() {
        let mut s = Settings { night_temp: 3000, night_always: true, dnd: true, caffeine_minutes: 45, caffeine_auto: true, personality: "playful".into(), ..Settings::default() };
        assert!(s.reset_page("comfort") >= 2);
        assert_eq!(s.night_temp, Settings::default().night_temp, "its own keys go back");
        assert!(s.dnd && s.caffeine_minutes == 45 && s.caffeine_auto && s.personality == "playful", "the others stay");
        // each lives on the page that draws it
        assert!(s.reset_page("notif") >= 2);
        assert!(!s.dnd && s.personality != "playful");
        assert_eq!(s.caffeine_minutes, 45, "caffeine is on Power, not Notifications");
        assert!(s.reset_page("power") >= 2);
        assert_eq!(s.caffeine_minutes, Settings::default().caffeine_minutes);
    }

    use super::Settings;

    #[test]
    fn blur_strength_maps_to_niri_blur() {
        // 3 — прежние значения: у тех, кто ничего не трогал, размытие не меняется
        assert_eq!(super::blur_params(3), (3, 3));
        assert_eq!(super::blur_params(1), (1, 2));
        assert_eq!(super::blur_params(8), (5, 12));
        // вне шкалы — край шкалы, как после sanitize
        assert_eq!((super::blur_params(0), super::blur_params(99)), (super::blur_params(1), super::blur_params(8)));
        let mut s = Settings { blur_strength: 99, ..Settings::default() };
        s.sanitize();
        assert_eq!(s.blur_strength, 8);
    }

    fn load(raw: &str) -> Settings {
        let mut s = Settings::lenient(raw);
        s.migrate(raw);
        s.migrate_seps();
        s
    }

    #[test]
    fn cast_hide_is_one_rule_of_clean_ids() {
        let mut s = load(r#"{"castHide": "org.telegram.desktop, \"x\"; spawn \"sh\", discord"}"#);
        s.sanitize();
        let k = s.fx_kdl(0, false);
        let rule = k.split("// hidden from screen sharing").nth(1).and_then(|r| r.split("\n}\n").next()).unwrap_or("");
        assert!(rule.contains(r##"match app-id=r#"^org\.telegram\.desktop$"#"##), "{rule}");
        assert!(rule.contains(r##"match app-id=r#"^discord$"#"##), "{rule}");
        assert!(rule.contains("block-out-from \"screencast\""), "{rule}");
        // кавычки и точка с запятой из чужого файла не доходят до конфига niri
        assert!(!k.contains("spawn \"sh\"") && !rule.contains(';'), "{k}");
        assert!(!load("{}").fx_kdl(0, false).contains("hidden from screen sharing"));
        // «*» в конце — начало app-id, одиночная «*» и прочие знаки регулярок — буквально (иначе niri отверг бы весь rules.kdl)
        let mut s = load(r#"{"castHide": "steam*, *, a+b"}"#);
        s.sanitize();
        let k = s.fx_kdl(0, false);
        assert!(k.contains(r##"match app-id=r#"^steam"#"##), "{k}");
        assert!(k.contains(r##"match app-id=r#"^a\+b$"#"##), "{k}");
        assert!(!k.contains(r##"r#"^"#"##) && !k.contains(r##"^*$"##), "{k}");
    }

    #[test]
    fn a_bare_widget_gets_no_plate_by_itself_unless_the_owner_opts_in() {
        assert!(!Settings::default().widget_auto_plate, "off by default");
        // a file written by an older build carried widgetAutoBack: true; it loads, and nobody keeps a plate they never chose
        let s = load(r#"{"widgetAutoBack": true, "widgetContrast": true}"#);
        assert!(!s.widget_auto_plate);
        assert!(load(r#"{"widgetAutoPlate": true}"#).widget_auto_plate, "the owner's own choice is kept");
    }

    #[test]
    fn migrate_only_old_files() {
        // файл установщика: бар по умолчанию, со всеми модулями и разделителями
        let s = load(r#"{"palette": "ash", "lang": "en", "fontUi": ""}"#);
        assert_eq!(s.bar_right, Settings::default().bar_right);
        // свой barRight без widgets — как написан
        assert_eq!(load(r#"{"barV": 1, "barRight": ["vol", "settings"]}"#).bar_right, ["vol", "settings"]);
        // настоящий старый формат: флаги модулей и часы → список
        let s = load(r#"{"barKb": false, "barCpu": false, "clockX": 10}"#);
        assert_eq!(s.widgets.len(), 1);
        assert_eq!(s.widgets[0].x, 10);
        assert!(!s.bar_right.iter().any(|m| m == "kb" || m == "cpu"));
    }

    #[test]
    fn brazilian_portuguese_survives_sanitizing_and_saving() {
        for tag in ["pt-BR", "pt_BR", "pt_BR.UTF-8", "pt"] {
            let mut s = Settings { lang: tag.into(), ..Settings::default() };
            s.sanitize();
            assert_eq!(s.lang, "pt-BR");
            let saved = serde_json::to_string(&s).unwrap();
            let mut restored = Settings::lenient(&saved);
            restored.sanitize();
            assert_eq!(restored.lang, "pt-BR");
        }
    }
}

#[cfg(test)]
mod look_tests {
    use super::*;

    fn load(raw: &str, target: &str) -> Settings {
        let mut s = Settings::lenient(raw);
        s.migrate_look(raw, target);
        s.sanitize();
        s
    }

    #[test]
    fn an_old_file_that_never_customised_the_look_moves_to_the_new_default() {
        for raw in ["{}", r#"{"lang":"ru","dock":true}"#, r#"{"barFloat":true,"widgets":[]}"#] {
            let s = load(raw, "orbit");
            assert_eq!((s.look.as_str(), s.preset.as_str(), s.look_v), ("orbit", "plain", 1), "{raw}");
            assert!(!s.icon_pixel && s.reveal == "fade");
        }
    }

    #[test]
    fn an_old_file_that_customised_the_look_keeps_what_the_person_sees() {
        for raw in [r##"{"accent":"#d9577c"}"##, r#"{"palette":"ash"}"#, r#"{"corners":"notch"}"#, r#"{"glass":0.7}"#, r#"{"preset":"neri"}"#, r##"{"colors":{"bg":"#101010"}}"##] {
            let s = load(raw, "orbit");
            assert_eq!(s.look, "hybrid", "{raw}");
            assert_eq!(s.preset, "neri", "{raw}");
        }
        let plain = load(r#"{"preset":"plain"}"#, "orbit");
        assert_eq!((plain.look.as_str(), plain.preset.as_str()), ("plain", "plain"), "the neutral look stays neutral");
        // the owner's own colour is untouched
        assert_eq!(load(r##"{"accent":"#6184ce","glass":0.7}"##, "orbit").glass, 0.7);
    }

    /// the icon style follows the look (Orbit: line, the others: pixel); an old file keeps the smooth icons it had, "normal" is "line"
    #[test]
    fn the_icon_style_follows_the_look_and_old_files_keep_theirs() {
        assert!(load("{}", "orbit").vector_icons(), "orbit draws line icons");
        assert!(!load(r#"{"look":"hybrid"}"#, "orbit").vector_icons(), "hybrid keeps the pixel icons");
        assert!(load(r#"{"look":"plain","preset":"plain"}"#, "orbit").vector_icons());
        let kept = load(r##"{"accent":"#d9577c"}"##, "orbit");
        assert_eq!((kept.look.as_str(), kept.icon_style.as_str()), ("hybrid", "line"), "the person saw smooth icons and still does");
        assert!(kept.vector_icons());
        let chose = load(r#"{"look":"orbit","iconStyle":"pixel"}"#, "orbit");
        assert!(!chose.vector_icons(), "an explicit choice wins");
        let mut old = load(r#"{"look":"hybrid","iconStyle":"normal"}"#, "orbit");
        old.sanitize();
        assert_eq!(old.icon_style, "line");
        let mut bad = load(r#"{"look":"hybrid","iconStyle":"fancy"}"#, "orbit");
        bad.sanitize();
        assert_eq!(bad.icon_style, "");
    }

    #[test]
    fn a_file_that_already_has_a_look_is_never_moved_and_a_wrong_name_is_read_from_the_preset() {
        let s = load(r#"{"look":"hybrid","lookV":1}"#, "orbit");
        assert_eq!(s.look, "hybrid");
        let s = load(r#"{"look":"pixel"}"#, "orbit");
        assert_eq!((s.look.as_str(), s.preset.as_str()), ("pixel", "neri"));
        let s = load(r#"{"look":"nonsense","preset":"plain"}"#, "orbit");
        assert_eq!(s.look, "plain");
        // the migration runs once: the second start sees lookV
        let again = serde_json::to_string(&load("{}", "orbit")).unwrap();
        assert_eq!(load(&again, "hybrid").look, "orbit", "a saved file keeps the look it was given");
    }

    #[test]
    fn the_shipped_default_is_consistent_and_one_word_flips_it() {
        let d = Settings::default();
        assert_eq!(d.look, DEFAULT_LOOK);
        assert_eq!(d.look_id().id(), DEFAULT_LOOK);
        assert!(neri_px::look::LookId::from_id(DEFAULT_LOOK).is_some());
        let mut s = Settings::default();
        s.set_look("orbit");
        assert_eq!((s.look.as_str(), s.preset.as_str(), s.glass), ("orbit", "plain", neri_px::tokens::ORBIT_OPACITY));
        s.set_look("hybrid");
        assert_eq!((s.look.as_str(), s.preset.as_str(), s.glass), ("hybrid", "neri", Settings::default().glass), "going back restores the old look's companions");
        s.set_look("nonsense");
        assert_eq!(s.look, "hybrid");
    }

    #[test]
    fn orbit_brings_the_neri_icon_theme_and_the_old_looks_give_it_back() {
        let mut s = Settings::default();
        s.set_look("orbit");
        assert_eq!(s.icon_theme, "Neri");
        s.set_look("hybrid");
        assert_eq!(s.icon_theme, Settings::default().icon_theme, "hybrid and pixel keep the system's icons");
        s.icon_theme = "Papirus".into();
        s.set_look("orbit");
        assert_eq!(s.icon_theme, "Papirus", "a set the person chose stays");
    }

    #[test]
    fn the_style_file_carries_the_look_the_spring_and_the_group_multipliers() {
        let mut s = Settings::default();
        s.set_look("orbit");
        s.motion_spring = true;
        s.anims.insert("popups".into(), Anim { speed: 1.5, ..Anim::default() });
        s.anims.insert("notifs".into(), Anim { speed: 2.0, ..Anim::default() });
        let v = s.style_value();
        assert_eq!(v["look"], "orbit");
        assert_eq!(v["motionSpring"], true);
        assert_eq!(v["motionMult"]["popup"], 1.5, "popups and notifications share the popup group: the first listed wins");
        let l = neri_px::look::Look::from_json(&v, Some(false));
        assert_eq!(l.id, neri_px::look::LookId::Orbit);
        assert!(l.motion.spring);
    }
}

#[cfg(test)]
mod schema_tests {
    use super::*;

    /// ключи, которые пишет шелл сам и которые не настройки пользователя (служебные)
    const INTERNAL: &[&str] = &["widgets", "version"];

    fn keys() -> Vec<String> {
        let v: serde_json::Value = serde_json::from_str(&Settings::default().to_json()).unwrap();
        v.as_object().unwrap().keys().filter(|k| !INTERNAL.contains(&k.as_str())).cloned().collect()
    }

    #[test]
    fn the_defaults_survive_validation_unchanged() {
        let d = Settings::default();
        let mut s = d.clone();
        s.sanitize();
        assert_eq!(d.to_json(), s.to_json(), "sanitize() must not change a default");
    }

    #[test]
    fn every_saved_setting_is_documented_in_both_languages() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs");
        let (en, ru) = (std::fs::read_to_string(root.join("CONFIG.md")).unwrap(), std::fs::read_to_string(root.join("CONFIG.ru.md")).unwrap());
        // ключ можно описать вместе с семейством (`barLeft`/`barCenter`/`barRight`, `anim*`): достаточно его имени или общего начала в тексте
        let known = |doc: &str, k: &str| doc.contains(&format!("`{k}`")) || doc.contains(k);
        let missing: Vec<String> = keys().into_iter().filter(|k| !known(&en, k) || !known(&ru, k)).collect();
        assert!(missing.len() <= ALLOWED_UNDOCUMENTED, "settings with no mention in docs/CONFIG.md and CONFIG.ru.md ({}): {missing:?}", missing.len());
    }

    #[test]
    fn one_setting_can_be_marked_and_reset_without_touching_the_rest() {
        let mut s = Settings::default();
        assert!(!s.modified("widget_radius"));
        s.widget_radius = 7;
        s.widget_border = 2;
        assert!(s.modified("widget_radius"));
        assert!(s.reset_key("widget_radius"));
        assert_eq!(s.widget_radius, -1);
        assert_eq!(s.widget_border, 2, "the other setting stays");
        assert!(!s.reset_key("widget_radius"), "already the default: nothing to do");
        assert!(!s.reset_key("no_such_setting"));
        assert_eq!(s.json_key("bar_split_gap").as_deref(), Some("barSplitGap"));
    }

    #[test]
    fn the_dnd_window_handles_day_overnight_and_empty_ranges() {
        assert!(dnd_window(13, 9, 17) && !dnd_window(17, 9, 17) && !dnd_window(8, 9, 17));
        assert!(dnd_window(23, 22, 7) && dnd_window(3, 22, 7) && dnd_window(22, 22, 7), "overnight, start included");
        assert!(!dnd_window(7, 22, 7) && !dnd_window(12, 22, 7), "end excluded, daytime free");
        assert!(!(0..24).any(|h| dnd_window(h, 5, 5)), "from == to is an empty window, not the whole day");
        let mut s = Settings::default();
        s.dnd_schedule = true;
        assert!(s.dnd_at(23) && !s.dnd_at(12));
        s.dnd_schedule = false;
        assert!(!s.dnd_at(23), "the schedule does nothing while it is off");
        s.dnd = true;
        assert!(s.dnd_at(12), "the manual switch always wins");
    }

    /// сколько ключей пока без описания; число можно только уменьшать (новая настройка без документации ломает тест)
    const ALLOWED_UNDOCUMENTED: usize = 0;

    #[test]
    fn write_state_says_what_why_and_where() {
        let d = neri_px::paths::private_tmp("write-state-test").unwrap();
        let ok = d.join("ok.json");
        assert!(write_state(&ok, "{}", "settings").is_ok());
        assert_eq!(std::fs::read_to_string(&ok).unwrap(), "{}");
        // SE-3: only the owner may read it; a wider file that already exists is tightened even when the text is the same
        let mode = |p: &std::path::Path| std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(p).unwrap().permissions()) & 0o777;
        assert_eq!(mode(&ok), 0o600);
        std::fs::set_permissions(&ok, std::os::unix::fs::PermissionsExt::from_mode(0o644)).unwrap();
        assert!(write_state(&ok, "{}", "settings").is_ok());
        assert_eq!(mode(&ok), 0o600);
        // the parent "folder" is a file: the write cannot happen, and the message names the thing, the cause and the place
        let blocker = d.join("blocker");
        std::fs::write(&blocker, "x").unwrap();
        let bad = blocker.join("state.json");
        let e = write_state(&bad, "{}", "settings").unwrap_err();
        assert!(e.starts_with("settings: "), "{e}");
        assert!(e.contains(&bad.display().to_string()), "{e}");
        // a read-only folder reads as such, not as a number
        let ro = d.join("ro");
        std::fs::create_dir(&ro).unwrap();
        let mut perm = std::fs::metadata(&ro).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perm, 0o555);
        std::fs::set_permissions(&ro, perm).unwrap();
        if let Err(e) = write_state(&ro.join("s.json"), "{}", "settings") {
            assert!(e.contains("no permission"), "{e}");
        } // running as root: the write works and there is nothing to check
        let mut perm = std::fs::metadata(&ro).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perm, 0o755);
        let _ = std::fs::set_permissions(&ro, perm); // ignore-ok: a test restoring a folder it made read-only
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup of its own temp folder
    }
}

#[cfg(test)]
mod guard_route_tests {
    /// SECURITY-REVIEW 2026-12-23: every write to a part of neri's niri config goes through the safety net, whoever writes it and in whatever mode
    #[test]
    fn a_private_write_to_a_niri_part_is_still_guarded() {
        let part = crate::dirs::niri_dir().join("binds.kdl");
        assert!(super::guarded(&part));
        assert!(!super::guarded(&crate::dirs::niri_dir().join("../shell.json")), "settings are not niri parts");
        assert!(!super::guarded(std::path::Path::new("/tmp/binds.kdl")));
    }
}

#[cfg(test)]
mod crt_tests {
    use super::Settings;

    #[test]
    fn the_defaults_are_the_classic_scanlines_and_off_means_nothing() {
        let mut s = Settings::default();
        assert!(s.crt(false, true).is_none(), "off by default");
        s.scanlines = true;
        let c = s.crt(false, false).expect("on");
        assert!((c.k - 0.22).abs() < 1e-6 && c.pitch == 1 && !c.vertical && c.grille == 0.0 && c.vignette == 0.0);
        let l = s.crt(true, false).expect("on");
        assert!((l.k - 0.06).abs() < 0.002, "a light theme is the old 6 percent: {}", l.k);
        s.crt_auto = false;
        assert!((s.crt(true, false).unwrap().k - 0.22).abs() < 1e-6, "auto off keeps the full strength");
        s.crt_auto = true;
        s.crt_pitch = 2;
        s.crt_strength = 40;
        assert!((s.crt(false, false).unwrap().k - 0.15).abs() < 1e-6, "thick lines are capped at 0.30 / pitch while auto is on");
    }

    #[test]
    fn the_places_and_the_limits_are_respected() {
        let mut s = Settings::default();
        s.scanlines = true;
        s.crt_bar = false;
        assert!(s.crt(false, true).is_none() && s.crt(false, false).is_some());
        s.crt_bar = true;
        s.crt_panels = false;
        assert!(s.crt(false, true).is_some() && s.crt(false, false).is_none());
        s.crt_strength = 999;
        s.crt_pitch = 99;
        s.crt_grille = -4;
        s.crt_vignette = 900;
        let c = s.crt(false, true).unwrap();
        assert!(c.k <= 0.075 + 1e-6 && c.pitch == 4 && c.grille == 0.0 && c.vignette <= 0.6, "auto keeps thick lines weak: {c:?}");
        s.crt_auto = false;
        assert!(s.crt(false, true).unwrap().k <= 0.6 + 1e-6 && s.crt(false, true).unwrap().k > 0.5, "without auto the strength is the person's own");
    }
}
