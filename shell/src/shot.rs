// Снимки панелей без Wayland: рисует в память и пишет PNG. Чтобы проверить вид и перевод,
// не трогая экран пользователя (и не открывая ничего поверх его игры).
//
//   neri-shell shot [ЦЕЛЬ…] [--lang ru|en] [--theme dark|light] [--defaults] [--transparent] [-o ПАПКА]
//
// Без цели — все панели. При --lang en печатает надписи, оставшиеся русскими, и выходит с 1.
// Окна, программы и уведомление — мок-овые (снимок не зависит от машины), датчики — настоящие.

use crate::app::{Modal, Popup, Res, State, BAR_H};
use crate::config::{Settings, Widget};
use crate::font::Fonts;
use crate::gfx::Canvas;
use crate::icons::Icons;
use crate::niri::{Niri, Win, Ws};
use crate::gfx::C;
use crate::ui::Ui;
use std::path::{Path, PathBuf};
use std::time::Instant;

const TARGETS: &[&str] = &[
    "bar",
    "bar:pill",
    "bar:float",
    "bar:split",
    "bar:pills",
    "bar:hug",
    "bar:notch",
    "bar:notch-wide",
    "bar:notch-music",
    "bar:notch-music-long",
    "bar:notch-event",
    "bar:notch-note",
    "bar:emb-float-note",
    "bar:emb-pills-note",
    "bar:emb-hug-note",
    "bar:emb-panel-note",
    "bar:notch-open0",
    "bar:notch-open1",
    "bar:notch-open2",
    "bar:notch-open2-hijri",
    "bar:notch-open3",
    "bar:notch-open4",
    "bar:notch-open4-detail",
    "bar:notch-frame20",
    "bar:notch-frame50",
    "bar:emb-hug",
    "bar:emb-hug-music",
    "bar:emb-hug-open0",
    "bar:emb-hug-open1",
    "bar:emb-pills",
    "bar:emb-pills-open0",
    "bar:emb-float",
    "bar:emb-panel",
    "bar:emb-panel-open2",
    "bar:emb-pills-teal-open0",
    "bar:emb-hug-warm-open1",
    "bar:emb-squeezed",
    "bar:hug-solid",
    "popup:net-bar",
    "bar:emb-hug-pixel-open0",
    "bar:emb-float-solid-open2",
    "bar:emb-float-clk-open0",
    "bar:emb-float-clk-open1",
    "bar:emb-float-clk-open2",
    "bar:emb-float-clk-open3",
    "bar:emb-float-clk-open4",
    "bar:emb-float-clk",
    "bar:emb-float-clk-music",
    "bar:emb-float-open0",
    "bar:emb-float-open1",
    "bar:emb-float-open2",
    "bar:emb-float-open3",
    "bar:emb-float-open4",
    "bar:emb-pills-dark-open1",
    "bar:emb-hug-a60-open0",
    "bar:styled",
    "bar:d-flat-strip",
    "bar:d-island-plate",
    "bar:d-capsules",
    "bar:d-glass-strip",
    "bar:d-three-islands",
    "bar:d-thin-strip",
    "bar:d-bottom-bar",
    "bar:d-skin-cosmos",
    "bar:d-skin-zen",
    "bar:d-skin-xianxia",
    "bar:d-skin-wabisabi",
    "bar:d-skin-wasteland",
    "bar:d-skin-terminal",
    "bar:d-skin-hud",
    "bar:d-ml4w",
    "bar:d-macos-like",
    "bar:d-windows-like",
    "bar:d-default",
    "bar:d-classic",
    "bar:d-halcyon-pills",
    "bar:d-ricing-pastel",
    "bar:d-dock-bar",
    "bar:d-quickshell-hud",
    "bar:d-halo-strip",
    "bar:d-vertical-rail",
    "bar:d-ornate-pills",
    "bar:d-tri-capsule",
    "bar:d-bare-text",
    "bar:d-tags-bar",
    "bar:d-city-chips",
    "bar:d-task-tabs",
    "bar:compact",
    "bar:updates",
    "bar:sys",
    "bar:sys-graph",
    "bar:sys-number",
    "bar:tasks-left",
    "bar:tasks-mid",
    "bar:tasks-right",
    "bar:tasks-crowd",
    "bar:privacy",
    "bar:island-note",
    "bar:island-note-notch",
    "bar:island-hover",
    "bar:island-thin",
    "bar:island-media",
    "bar:island-style-notch",
    "bar:island-style-capsule",
    "bar:island-progress",
    "bar:island-crowd",
    "bar:island-count",
    "bar:island-vol",
    "bar:island-bright",
    "bar:left",
    "bar:right",
    "bar:left-float",
    "bar:right-full",
    "bar:left-shapes",
    "bar:right-shapes",
    "settings:color",
    "settings:bar",
    "settings:bar-look",
    "settings:bar-mods",
    "settings:bar-icons",
    "settings:bar-notch",
    "settings:bar-designs",
    "settings:bar-designs-hover",
    "settings:bar-designs-s1",
    "settings:bar-designs-s2",
    "settings:bar-designs-s3",
    "settings:bar-designs-s4",
    "settings:bar-designs-s5",
    "settings:bar-clock",
    "settings:color-themes",
    "settings:color-studio",
    "settings:color-scheme",
    "settings:color-apps",
    "settings:color-apps-scroll",
    "settings:color-catalog",
    "settings:wall-skwd",
    "settings:widgets",
    "settings:widgets-scripts",
    "settings:widgets-layouts",
    "settings:widgets-panels",
    "settings:widgets-gallery",
    "settings:widgets-gallery-end",
    "settings:widgets-surface",
    "settings:widgets-cats",
    "settings:startup",
    "settings:launcher",
    "settings:search-long",
    "settings:comfort",
    "settings:power",
    "settings:updates-software",
    "settings:updates-prepared",
    "settings:updates-scheduled",
    "settings:updates-installing",
    "settings:region",
    "settings:look",
    "settings:anim",
    "settings:access",
    "settings:access-hc",
    "settings:look-sets",
    "settings:look-frames",
    "settings:wall",
    "settings:system",
    "settings:bt",
    "settings:network",
    "settings:network-known",
    "settings:network-vpn",
    "settings:network-hotspot",
    "settings:network-wired",
    "settings:network-noadapter",
    "settings:network-nosaved",
    "settings:network-novpn",
    "settings:privacy",
    "settings:history",
    "settings:sound",
    "settings:bar-designs",
    "settings:mouse",
    "settings:phone",
    "settings:about",
    "launcher",
    "launcher:calc",
    "launcher:emoji",
    "launcher:setting",
    "launcher:find",
    "launcher:groups",
    "launcher:r0",
    "launcher:r1",
    "launcher:r5",
    "launcher:r10",
    "launcher:win",
    "launcher:cmd",
    "launcher:all",
    "reply",
    "clip",
    "clip:search",
    "clip:select",
    "clip:preview",
    "clip:zoom",
    "clip:empty",
    "clip:paused",
    "clip:compact",
    "power",
    "displays",
    "power-armed",
    "popup:cal",
    "popup:cal-groups",
    "cheat",
    "colour",
    "colour:oklch",
    "colour:low",
    "colour:orbit",
    "colour:orbit-oklch",
    "colour:orbit-low",
    "settings:orbit-color-pick",
    "eyedrop",
    "settings:color-pick",
    "settings:bar-look-pick",
    "cheat:none",
    "gallery-window",
    "tip:caffeine",
    "tip:night",
    "tip:battery",
    "tip:profile",
    "tip:net",
    "tip:bt",
    "tip:vol",
    "tip:kb",
    "tip:clock",
    "tip:privacy",
    "popup:sound",
    "popup:media",
    "popup:media-flat",
    "popup:media-both",
    "popup:media-lyrics",
    "popup:media-plain",
    "popup:media-minimal",
    "popup:media-none",
    "popup:net",
    "popup:wifi",
    "popup:bt",
    "popup:privacy",
    "popup:control",
    "popup:control-media",
    "popup:control-failed",
    "tip:net-orbit",
    "popup:bt-orbits-orbit",
    "popup:wifi-orbits-orbit",
    "tip:battery-orbit",
    "tip:profile-orbit",
    "menu:widget-orbit",
    "menu:snooze",
    "menu:snooze-orbit",
    "popup:control-orbit",
    "popup:control-media-orbit",
    "popup:control-failed-orbit",
    "popup:sound-orbit",
    "popup:media-orbit",
    "popup:net-orbit",
    "popup:wifi-orbit",
    "popup:bt-orbit",
    "popup:cal-orbit",
    "popup:cal-groups-orbit",
    "popup:notifs-orbit",
    "popup:profile-orbit",
    "popup:tray-orbit",
    "popup:privacy-orbit",
    "popup:sys-orbit",
    "popup:weather-orbit",
    "popup:sys",
    "popup:profile",
    "popup:tray",
    "walls",
    "wall-transition",
    "walls-accent",
    "walls-skipped",
    "walls-1080",
    "menu:widget",
    "widget:clock",
    "widget:graph",
    "widget:net",
    "widget:media",
    "widget:cal",
    "widget:weather",
    "widget:weather-s",
    "widget:weather-l",
    "widget:weather-none",
    "widget:bt",
    "widget:bt-l",
    "widget:script",
    "widget:script-none",
    "widget:clock-reef",
    "widget:clock-reefbare",
    "widget:clock-washi",
    "widget:clock-custom",
    "widget:clock-custom-360x90",
    "widget:clock-custom-520x300",
    "widget:vitals-custom-360x90",
    "widget:sky-custom-150x64",
    "widget:weather-custom-160x230",
    "widget:media-custom-520x300",
    "widget:media-play-custom-360x96",
    "widget:media-play-custom-520x300",
    "widget:weather-custom-200x300",
    "widget:sky-custom-300x130",
    "widget:vitals-lines-custom-360x90",
    "widget:vitals-custom-200x300",
    "widget:clock-serif",
    "widget:graph-custom",
    "widget:quote-custom",
    "widget:clock-koku",
    "widget:clock-koku-wide",
    "widget:clock-koku-sq",
    "widget:clock-koku-framed",
    "widget:year",
    "widget:year-s",
    "widget:year-l",
    "widget:year-washi",
    "widget:year-washi-s",
    "widget:year-washi-l",
    "widget:note",
    "widget:note-s",
    "widget:note-l",
    "widget:note-empty",
    "widget:note-long",
    "widget:note-sticky",
    "widget:note-sticky-l",
    "widget:note-sticky-long",
    "widget:note-sticky-empty",
    "widget:countdown",
    "widget:countdown-s",
    "widget:countdown-l",
    "widget:countdown-today",
    "widget:countdown-empty",
    "widget:countdown-washi",
    "widget:countdown-washi-s",
    "widget:countdown-washi-l",
    "widget:countdown-washi-today",
    "widget:moon",
    "widget:moon-s",
    "widget:moon-l",
    "widget:moon-full",
    "widget:moon-wane",
    "widget:moon-washi",
    "widget:moon-washi-s",
    "widget:moon-washi-l",
    "widget:moon-washi-wane",
    "widget:quote",
    "widget:quote-long",
    "widget:quote-long-s",
    "widget:quote-long-l",
    "widget:quote-long-washi",
    "widget:quote-long-washi-s",
    "widget:quote-long-washi-l",
    "widget:quote-long-editorial",
    "widget:quote-long-editorial-s",
    "widget:quote-long-editorial-l",
    "widget:quote-s",
    "widget:quote-l",
    "widget:quote-washi",
    "widget:quote-washi-s",
    "widget:quote-washi-l",
    "widget:quote-editorial",
    "widget:quote-editorial-s",
    "widget:quote-editorial-l",
    "widget:media-idle",
    "widget:media-play",
    "widget:media-play-s",
    "widget:media-play-l",
    "widget:cal-washi",
    "widget:cal-washi-s",
    "widget:cal-washi-l",
    "widget:clock-washi-s",
    "widget:clock-washi-l",
    "widget:clock-editorial",
    "widget:clock-editorial-s",
    "widget:clock-editorial-l",
    "widget:cal-reef",
    "widget:graph-reef",
    "widget:clock-tide",
    "widget:cal-tide",
    "widget:graph-tide",
    "widget:sky",
    "widget:vitals",
    "widget:week",
    // каждый вид в малом и большом размере: сетка проверки перед переделкой ядра виджетов (рабочие картинки не должны сдвинуться ни на пиксель)
    "widget:clock-s",
    "widget:clock-l",
    "widget:graph-s",
    "widget:graph-l",
    "widget:net-s",
    "widget:net-l",
    "widget:media-s",
    "widget:media-l",
    "widget:cal-s",
    "widget:cal-l",
    "widget:sky-s",
    "widget:sky-l",
    "widget:vitals-s",
    "widget:vitals-l",
    "widget:week-s",
    "widget:week-l",
    "widget:clock-slab",
    "widget:clock-bigdate",
    "widget:clock-hud",
    "widget:clock-ring",
    "widget:clock-ring-s",
    "widget:clock-ring-l",
    "widget:clock-terminal",
    "widget:clock-wasteland",
    "widget:vitals-rings",
    "widget:vitals-lines",
    "widget:vitals-lines-l",
    "widget:weather-big",
    "widget:cal-boxed",
    "widget:agenda",
    "widget:fetch",
    "widget:heatmap",
    "widget:world",
    "widget:todo",
    "widget:lyrics",
    "widget:uptime",
    "popup:weather",
    "popup:weather-none",
    "notif",
    "notif:shot",
    "notif:island",
    "notif:island-mix",
    "notif:actions",
    "notif:progress",
    "grid",
    "osd",
    "lock",
    "lock:broken",
    "lock:caps",
    "lock:shift",
    "lock:num",
    "lock:layout",
    "lock:battery",
    "lock:all",
    "curtain",
    "curtain:badge",
    "osd:curtain",
    "osd:bright",
    "settings:shots",
    "settings:shots-scroll",
    "settings:windows-desk",
    "settings:windows-desk-place",
    "settings:windows",
    "settings:dock",
    "settings:launcher",
    "settings:screens",
    "settings:bar-drag",
    "settings:keys",
    "settings:clipboard",
    "games:orbit-library",
    "games:orbit-detail",
    "games:orbit-detail-custom",
    "games:orbit-detail-options",
    "games:orbit-detail-steam",
    "games:orbit-detail-unlisted",
    "games:orbit-perf",
    "games:orbit-perf-rec-replay",
    "games:orbit-perf-wf",
    "games:orbit-perf-rec-fps",
    "games:orbit-couch",
    "games:orbit-keys-rail",
    "games:orbit-keys-drawer",
    "games:orbit-keys-search",
    "games:orbit-empty",
    "games:library",
    "settings:games",
    "settings:games-eco",
    "settings:games-eco-ok",
    "settings:games-open",
    "settings:fonts",
    "settings:fonts-pick",
    "settings:keys-rec",
    "settings:keys-custom",
    "settings:keys-tree",
    "settings:keys-layout",
    "settings:agents",
    "settings:login",
    "settings:login-fail",
    "settings:login-none",
    "settings:notif",
    "settings:changed",
    "settings:changed-some",
    "settings:system-scroll",
    "settings:updates",
    "settings:diag",
    "settings:updates-new",
    "settings:updates-main-busy",
    "settings:updates-main-unsigned",
    "settings:updates-report",
    "settings:updates-unsigned",
    "settings:updates-busy",
    "settings:updates-pick",
    "settings:updates-need",
    "settings:updates-failed",
    "settings:updates-never",
    "settings:updates-stale",
    "welcome:hello",
    "welcome:hello-leave",
    "welcome:style",
    "welcome:color",
    "welcome:color-more",
    "welcome:wall",
    "welcome:look",
    "welcome:anim",
    "welcome:bar",
    "welcome:dock",
    "welcome:windows",
    "welcome:widgets",
    "welcome:niri",
    "welcome:niri-others",
    "welcome:modules",
    "welcome:modules-pass",
    "welcome:modules-busy",
    "welcome:modules-failed",
    "welcome:keys",
    "welcome:services",
    "welcome:done",
    "dock",
    "dock:badges",
    "icons",
    "barsheet:modules",
    "barsheet:icons",
    "barsheet:shapes",
    "barsheet:heights",
    "states:empty",
    "states:error",
    "states:offline",
    "states:unavailable",
    "states:success",
    "states:hint",
    "states:loading",
    "states:danger",
    "states:sheet",
    "gallery",
    "gallery:light",
    "gallery:sakura",
    "gallery:rtl",
    "tokens",
    "tokens:light",
    "icons:line",
    "icons:line-light",
    "icons:scales",
    "icons:scales-light",
    "settings:keys-app",
    "settings:keys-applied",
    "launcher:pick",
    "launcher:list",
    "launcher:list-search",
    "launcher:pick-actions",
    "launcher:pick-none",
    "notif:orbit",
    "dock:orbit",
    "dock:orbit-badges",
    "dock:orbit-hover",
    "desk:titles",
    "desk:orbit-titles",
    "desk:orbit-titles-left",
    "desk:orbit-titles-hover",
    "desk:orbit-titles-hover-left",
    "desk:orbit-titles-compact",
    "desk:orbit-snap",
    "desk:orbit-taskbar",
    "desk:orbit-taskbar-many",
    "desk:orbit-taskbar-tray",
    "desk:orbit-taskbar-pins",
    "desk:orbit-taskbar-left-pins",
    "desk:orbit-taskbar-bare",
    "desk:orbit-flyout",
    "desk:orbit-taskbar-group",
    "desk:orbit-tbhover",
    "desk:orbit-switcher",
    "desk:orbit-switcher-apps",
    "desk:orbit-switcher-hover",
    "desk:orbit-switcher-many",
    "desk:orbit-taskbar-left",
    "desk:orbit-taskbar-right",
    "desk:orbit-taskbar-top",
    "desk:taskbar",
    "desk:orbit-icons",
    "desk:orbit-icons-sel",
    "desk:orbit-icons-trash",
    "desk:orbit-icons-widgets",
    "desk:orbit-icons-widgets-drag",
    "desk:orbit-icons-drag",
    "desk:orbit-icons-rename",
    "desk:orbit-icons-large",
    "desk:orbit-icons-small",
    "desk:orbit-icons-empty",
    "desk:orbit-icons-missing",
    "desk:orbit-start",
    "desk:orbit-start-all",
    "desk:orbit-start-all-cats",
    "desk:orbit-start-search",
    "desk:orbit-start-empty",
    "desk:orbit-start-nav",
    "launcher:orbit",
    "launcher:orbit-list",
    "launcher:orbit-list-search",
    "launcher:orbit-groups",
    "launcher:orbit-grow",
    "launcher:orbit-calc",
    "launcher:orbit-r0",
    "launcher:orbit-pick",
    "clip:orbit",
    "clip:orbit-search",
    "clip:orbit-select",
    "clip:orbit-empty",
    "walls:orbit",
    "walls-accent:orbit",
    "walls-roles",
    "walls-roles:orbit",
    "walls:orbit-loading",
    "walls:orbit-reading",
    "walls:orbit-unreadable",
    "walls:orbit-empty",
    "walls:orbit-search",
    "walls:orbit-favs",
    "wall-transition:orbit",
    "cheat:orbit",
    "displays:orbit",
    "displays:orbit-single",
    "displays:orbit-ready",
    "reply:orbit",
    "welcome:orbit-hello",
    "welcome:orbit-wall",
    "welcome:orbit-done",
    "welcome:orbit-hello-leave",
    "welcome:orbit-style",
    "welcome:orbit-color",
    "welcome:orbit-look",
    "welcome:orbit-bar",
    "welcome:orbit-dock",
    "welcome:orbit-widgets",
    "welcome:orbit-niri",
    "welcome:orbit-modules",
    "welcome:orbit-keys",
    "welcome:orbit-services",
    "cheat:orbit-none",
    "notif:orbit-actions",
    "notif:orbit-progress",
    "notif:orbit-island-mix",
    "notif:orbit-reply",
    "notif:orbit-reply-typed",
    "notif:orbit-island-h28",
    "notif:orbit-island-h56",
    "notif:orbit-stack",
    "notif:orbit-stack-more",
    "notif:orbit-enter",
    "notif:orbit-exit",
    "notif:orbit-shot",
    "osd:orbit",
    "osd:orbit-bright",
    "osd:orbit-curtain",
    "power:orbit",
    "power:orbit-armed",
    "lock:orbit",
    "lock:orbit-all",
    "lock:orbit-broken",
    "popup:orbit-cal-groups",
    "clip:orbit",
    "clip:orbit-select",
    "clip:orbit-search",
    "bar:orbit-island-vol",
    "bar:orbit-island-note",
    "bar:orbit-hang-split",
    "bar:orbit-hang-strip",
    "bar:orbit-hang-hug",
    "bar:orbit-hang-notch",
    "bar:orbit-hang-pills",
    "bar:orbit-hang-float",
    "bar:orbit-side-note",
    "bar:orbit-side-drop",
    "bar:orbit-side-card",
    "bar:orbit-side-stack",
    "bar:orbit-side-vol",
    "bar:orbit-side-media",
];

/// снимки тесноты: обрезка многоточием там задумана (--fit её не считает)
const CROWD: &[&str] = &["bar:pill", "bar:tasks-crowd", "bar:island-crowd"];

/// надписи, которые и в английском интерфейсе пишутся по-русски
const NATIVE: &[&str] = &["Русский"]; // i18n-ok

/// --transparent: без подложки, с честной альфой (картинки для README кладутся на обои)
static CLEAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `--scale`: снимок так, как его увидит экран с дробным масштабом (1.25): текст в родном
/// разрешении, остальное — клетками. 1.0 — обычный снимок
static SHOT_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);

/// true while `shot` makes pictures: samples built on the side (design tiles) use the same fixed readings as the pictures
pub static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn run(args: &[String]) -> i32 {
    ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
    crate::panel_look::EAGER.store(std::env::var_os("NERI_SHOT_BENCH").is_none(), std::sync::atomic::Ordering::Relaxed);
    let mut lang = String::new();
    let mut out = PathBuf::from("shots");
    let mut defaults = false;
    let mut fit = false;
    let mut text_json = false;
    let mut mode: Option<bool> = None;
    let mut targets: Vec<String> = vec![];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--lang" => lang = it.next().cloned().unwrap_or_default(),
            "-o" | "--out" => out = it.next().map(PathBuf::from).unwrap_or(out),
            "--defaults" => defaults = true,
            "--fit" => fit = true,
            "--theme" => mode = it.next().map(|m| m == "light"),
            "--scale" => {
                let v = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0).clamp(1.0, 4.0);
                SHOT_SCALE.store((v * 1000.0).round() as u32, std::sync::atomic::Ordering::Relaxed);
            }
            "--transparent" => CLEAR.store(true, std::sync::atomic::Ordering::Relaxed),
            "--no-text" => neri_px::gfx::NO_TEXT.store(true, std::sync::atomic::Ordering::Relaxed),
            // next to each picture: <name>.text.json, where every text lies (the readability lab names what it measures)
            "--text-json" => text_json = true,
            "-h" | "--help" | "list" => {
                println!("neri-shell shot [TARGET…] [--lang CODE] [--defaults] [--fit] [--transparent] [--no-text] [--text-json] [--scale N] [-o DIR]\ntargets: {}", TARGETS.join(" "));
                return 0;
            }
            // widget:КИНД-СУФФИКС — любой вид любого размера (s, m, l) с подложкой (f): `widget:graph-lf`; для проверки всех видов подряд
            // games:orbit-live: the real library of this machine (for looking at it; never in the recorded pictures)
            t if TARGETS.contains(&t) || t == "games:orbit-live" || t.strip_prefix("bar:d-").is_some_and(|r| r.split_once('@').is_some_and(|(id, st)| crate::barlib::builtin().iter().any(|d| d.id == id) && (st == "note" || st == "closed" || st.strip_prefix("open").is_some_and(|n| n.len() == 1)))) || t.strip_prefix("widget:").is_some_and(|r| crate::widgetkind::get(r.strip_prefix("orbit-").unwrap_or(r).split('-').next().unwrap_or("")).is_some()) || t.strip_prefix("bar:orbit-hang-").is_some_and(|r| matches!(r, "split" | "strip" | "hug" | "notch" | "pills" | "float")) || t.strip_prefix("bar:orbit-side-").is_some_and(|r| side_kind(r.split_once('@').map_or(r, |x| x.0)).is_some()) => targets.push(t.to_string()),
            t if TARGETS.contains(&t) || t.strip_prefix("bar:d-").is_some_and(|r| r.split_once('@').is_some_and(|(id, st)| crate::barlib::builtin().iter().any(|d| d.id == id) && (st == "note" || st == "closed" || st.strip_prefix("open").is_some_and(|n| n.len() == 1)))) || t.strip_prefix("widget:").is_some_and(|r| crate::widgetkind::get(r.strip_prefix("orbit-").unwrap_or(r).split('-').next().unwrap_or("")).is_some()) || t.strip_prefix("bar:orbit-side-").is_some_and(|r| side_kind(r.split_once('@').map_or(r, |x| x.0)).is_some()) => targets.push(t.to_string()),
            t => {
                eprintln!("shot: unknown target {t}; `neri-shell shot list`");
                return 2;
            }
        }
    }
    if targets.is_empty() {
        targets = TARGETS.iter().map(|s| s.to_string()).collect();
    }
    let mut set = if defaults { Settings::default() } else { Settings::load() };
    // NERI_SHOT_SET='{"glass":0.3}': settings laid over the ones above, for pictures and the readability lab (tools/readability.py --low)
    if let Some(over) = std::env::var("NERI_SHOT_SET").ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) {
        if let (Ok(serde_json::Value::Object(mut base)), Some(o)) = (serde_json::to_value(&set), over.as_object()) {
            base.extend(o.iter().map(|(k, v)| (k.clone(), v.clone())));
            if let Ok(s) = serde_json::from_value::<Settings>(serde_json::Value::Object(base)) {
                set = s;
                set.sanitize();
            }
        }
    }
    if !lang.is_empty() {
        set.lang = lang;
    }
    if let Some(l) = mode {
        set.light = l;
    }
    crate::fonttab::use_fixture_families();
    crate::i18n::set(&set.lang);
    neri_px::rtl::set_digits(set.arabic_digits);
    neri_px::time::set_hour12(set.clock12);
    neri_px::gfx::set_vector_icons(set.vector_icons());
    let mut res = Res { icons: Icons::new(&set.icon_theme), fonts: Fonts::with(&set.font_family()), font: set.font_family(), iset: crate::app::icon_set(&set.icon_theme) };
    res.icons.set_style(crate::theme::Theme::new(set.accent_rgb(), set.tint, set.glass, set.lift, set.inner, set.light).icon_ramp(), set.icon_pixel, set.icon_tint);
    let mut st = State::new(set, mock_niri());
    st.apps = mock_apps();
    mock_tray(&mut st);
    st.sys.sample();
    mock_sys(&mut st.sys);
    if std::fs::create_dir_all(&out).is_err() {
        eprintln!("shot: cannot create {}", out.display());
        return 2;
    }
    crate::i18n::audit(crate::i18n::translated());
    neri_px::gfx::watch_text(fit || text_json);
    let (mut bad, mut loose) = (0, 0);
    for t in &targets {
        let path = out.join(format!("{}.png", t.replace(':', "-")));
        // свой снимок может поменять настройку (walls-accent включает акцент из обоев): следующие снимки — с прежней
        // the bar-icon picture sets icon choices of its own: the pictures after it must not inherit them
        let icons_before = (st.set.bar_icon_style.clone(), st.set.bar_icon_styles.clone(), st.set.bar_icon_shape.clone(), st.set.bar_icon_shapes.clone(), st.set.bar_icon_fill.clone());
        let accent_before = st.set.wall_accent;
        let (wall_before, kanji_before) = (st.wall.clone(), st.set.wall_kanji);
        let orbit_pic = t.starts_with("popup:") || t.starts_with("tip:") || t.starts_with("menu:");
        let orbit_pic = orbit_pic && t.ends_with("-orbit");
        // the games window draws in the Orbit look with its icons and style: whatever it set is put back for the next picture
        let orbit_pic = orbit_pic || ["games:", "cheat:orbit", "displays:orbit", "reply:orbit", "welcome:orbit", "states:", "colour:orbit", "settings:orbit", "walls-accent:orbit", "walls-roles:orbit"].iter().any(|p| t.starts_with(p));
        let (style_before, theme_before) = (neri_px::style::current(), st.t);
        let look_before = (st.set.look.clone(), st.set.preset.clone(), st.set.reveal.clone(), st.set.glass, st.set.icon_pixel, st.set.icon_theme.clone());
        // NERI_SHOT_REPEAT=N draws the target N times and reports the time of each frame (how heavy a page is when it is redrawn)
        let repeat = std::env::var("NERI_SHOT_REPEAT").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).max(1);
        for k in 0..repeat {
            let t0 = std::time::Instant::now();
            shoot(&mut st, &mut res, t, &path);
            if repeat > 1 {
                eprintln!("shot-repeat {t} frame {k}: {:.1} ms", t0.elapsed().as_secs_f64() * 1000.0);
            }
        }
        (st.set.bar_icon_style, st.set.bar_icon_styles, st.set.bar_icon_shape, st.set.bar_icon_shapes, st.set.bar_icon_fill) = icons_before;
        if orbit_pic {
            (st.set.look, st.set.preset, st.set.reveal, st.set.glass, st.set.icon_pixel, st.set.icon_theme) = look_before;
            neri_px::gfx::set_vector_icons(st.set.vector_icons());
            neri_px::style::set(style_before);
            st.t = theme_before;
        }
        st.set.wall_accent = accent_before;
        if t.starts_with("wall-transition") {
            st.wall = wall_before;
            st.wall_prev = None;
            st.set.wall_kanji = kanji_before;
        }
        if text_json && !fit {
            let runs: Vec<serde_json::Value> = neri_px::gfx::take_text().into_iter().map(|l| serde_json::json!({ "r": [l.r.x, l.r.y, l.r.w, l.r.h], "s": l.s })).collect();
            let _ = std::fs::write(path.with_extension("text.json"), serde_json::Value::Array(runs).to_string()); // ignore-ok: test output of the picture tool
        }
        if fit {
            // эти снимки и проверяют тесноту: там многоточие — задуманное
            let p: Vec<String> = neri_px::gfx::fit_report().into_iter().filter(|p| !(CROWD.contains(&t.as_str()) && p.starts_with("cut "))).collect();
            loose += p.len();
            for s in p {
                println!("{}  layout: {s}", path.display());
            }
        }
        let missed: Vec<String> = crate::i18n::take_missed().into_iter().filter(|s| !NATIVE.contains(&s.as_str())).collect();
        if missed.is_empty() {
            println!("{}", path.display());
        } else {
            bad += missed.len();
            println!("{}  untranslated: {}", path.display(), missed.iter().map(|s| format!("«{s}»")).collect::<Vec<_>>().join(" "));
        }
    }
    if bad > 0 {
        eprintln!("shot: {bad} untranslated string(s): add them to PAIRS in i18n.rs or use tf!/tr()");
        return 1;
    }
    if loose > 0 {
        eprintln!("shot: {loose} text(s) do not fit: cut, past the edge or over another text");
        return 1;
    }
    0
}

/// the kinds of the island beside a vertical rail the pictures know: a short note, a card with image and buttons, a short note whose card is
/// dropped, the volume capsule, the brightness capsule, the track capsule, a stack of a pill, a card and a pill
fn side_kind(r: &str) -> Option<&'static str> {
    ["note", "card", "drop", "vol", "bright", "media", "stack", "crit"].into_iter().find(|k| *k == r)
}

/// the state of one picture of the island beside a rail: the island on, a left rail unless the settings say otherwise, the messages or the capsule
fn set_side(st: &mut State, kind: &str) {
    // the Orbit icons and corners, as the shell has them in this look (restored by the caller)
    neri_px::gfx::set_vector_icons(true);
    neri_px::style::set(neri_px::style::Style::ORBIT);
    st.set.island = true;
    if !crate::bar::vert(&st.set) {
        st.set.bar_pos = "left".into();
    }
    st.set.island_osd = true;
    st.notifs.history.clear();
    st.notifs.popups.clear();
    (st.notifs.leaving, st.notifs.more, st.notifs.leave_s, st.notifs.expanded) = (Vec::new(), false, 0.0, kind == "drop");
    st.bright = Some(0.65);
    (st.audio.volume, st.audio.muted) = (0.65, false);
    let mut add = |app: &str, sum: &str, body: &str, f: &dyn Fn(&mut crate::notif::Note)| {
        let mut n = mock_note();
        n.id = st.notifs.history.len() as u32 + 1;
        (n.app, n.summary, n.body) = (app.into(), sum.into(), body.into());
        f(&mut n);
        st.notifs.popups.push(n.id);
        st.notifs.history.push(n);
    };
    let card = |n: &mut crate::notif::Note| {
        n.actions = vec![("open".into(), "open".into()), ("later".into(), "later".into())];
        let img = image::RgbaImage::from_fn(160, 90, |x, y| image::Rgba([(x * 255 / 160) as u8, 90, (y * 255 / 90) as u8, 255]));
        n.image = Some(std::rc::Rc::new(crate::icons::fit_in(img, crate::notif::IMG_W, crate::notif::IMG_H)));
    };
    match kind {
        "note" | "drop" => add("mail", "New mail", "From Sam", &|_| {}),
        "crit" => add("system", "Battery is low", "", &|n| n.critical = true),
        "card" => add("mail", "Weekly report is ready", "The numbers for the last seven days are in the shared folder.", &card),
        "stack" => {
            add("mail", "Weekly report is ready", "The numbers for the last seven days are in the shared folder.", &card);
            add("neri", "Plugged in", "", &|n| n.count = 3);
            add("files", "Copying 128 files", "", &|n| n.progress = Some(64));
        }
        "vol" => st.osd = Some(("volume", Instant::now())),
        "bright" => st.osd = Some(("bright", Instant::now())),
        _ => {
            st.media.title = "Midnight City".into();
            st.media.artist = "M83".into();
            st.media.status = "Playing".into();
            st.media.length = 243.0;
            st.media.pos = 96.0;
            st.osd = Some(("media", Instant::now()));
        }
    }
}

/// the picture of a card hanging on a horizontal island bar: the bar and the card in one picture (width, height, card surface size); None when
/// no card hangs (the bar alone is drawn, as before)
fn hang_pic(st: &State, f: &mut crate::font::Fonts) -> Option<(i32, i32, (i32, i32))> {
    if crate::bar::vert(&st.set) || !crate::island::on(st) || st.osd.is_some() {
        return None;
    }
    if !st.notifs.popups.iter().filter_map(|id| st.notifs.get(*id)).any(|n| crate::notif::card_visible(st, n)) {
        return None;
    }
    let sz = crate::toast::size(st, f);
    let (top, _, sh) = crate::bar::geo(&st.set, HANG_W);
    Some((HANG_W, top + sh + sz.1 + 30, sz))
}

/// the width of a hanging-card picture: a small screen
const HANG_W: i32 = 760;

/// the picture of the island beside a vertical rail: the width and height of the whole picture and the size of the surface that hangs on the
/// rail; None when nothing hangs on it (then the bar column alone is drawn, as before)
fn side_pic(st: &State, f: &mut crate::font::Fonts) -> Option<(i32, i32, (i32, i32), bool)> {
    if !crate::island::side(st) {
        return None;
    }
    let osd = st.osd.is_some_and(|(k, _)| k == "media" || st.set.island_osd);
    if !osd && st.notifs.popups.is_empty() {
        return None;
    }
    let sz = if osd { crate::osd::side_size(st) } else { crate::toast::size(st, f) };
    let h = if osd { 240 } else { (crate::island::SIDE_TOP + sz.1 + 60).max(240) };
    let m = crate::bar::geo(&st.set, h).0;
    Some((m + crate::bar::bar_h() + sz.0 + 24, h, sz, osd))
}

/// --fit: надписи, которым не хватило места (длинные языки): обрезаны многоточием или по
/// строкам, вылезли за свою обрезку, легли на другую надпись того же холста
fn shoot(st: &mut State, res: &mut Res, target: &str, path: &Path) {
    // `KIND:orbit` / `KIND:orbit-ARG`: the same picture in the Orbit look, whatever the settings are (the pictures of the notification family)
    if let Some((k, a)) = target.split_once(':') {
        if let Some(rest) = a.strip_prefix("orbit") {
            let saved = (st.set.clone(), st.t);
            st.set.set_look("orbit");
            st.t = neri_px::look::Look::from_json(&st.set.style_value(), Some(st.set.light)).theme;
            if matches!(k, "games" | "cheat" | "displays" | "reply" | "welcome" | "colour" | "settings") || k.starts_with("walls-") {
                neri_px::gfx::set_vector_icons(true);
                neri_px::style::set(neri_px::style::Style::ORBIT);
            }
            let inner = if rest.is_empty() { k.to_string() } else { format!("{k}:{}", rest.trim_start_matches('-')) };
            shoot(st, res, &inner, path);
            (st.set, st.t) = saved;
            return;
        }
    }
    // the playing-track mock of `widget:media-play` must not leak into the pictures after it
    static MEDIA_SAVED: std::sync::Mutex<Option<crate::media::MediaState>> = std::sync::Mutex::new(None);
    if let Some(m) = MEDIA_SAVED.lock().ok().and_then(|mut g| g.take()) {
        st.media = m;
    }
    if target.starts_with("widget:media-play") {
        if let Ok(mut g) = MEDIA_SAVED.lock() {
            *g = Some(st.media.clone());
        }
    }
    neri_px::motion::reset_follow();
    // NERI_SHOT_MOTION=MS[:DIR]: every clock of the list and page motion (listfx) reads MS ms and the page changed in direction DIR (+1 / -1),
    // for the animation strips (tools/motion-strip.py); NERI_SHOT_GONE=ID draws the picture, then removes notification ID and draws the closing of its place
    // NERI_SHOT_GONE draws the picture twice: once as it is (the rows are seen), once after the row left (its place closes, its picture fades)
    static GONE_PHASE2: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let gone = std::env::var("NERI_SHOT_GONE").ok().and_then(|v| {
        let (a, _) = v.split_once(':').unwrap_or((v.as_str(), ""));
        a.parse::<u32>().ok()
    });
    if gone.is_some() && !GONE_PHASE2.load(std::sync::atomic::Ordering::Relaxed) {
        let (saved_ms, saved_gone) = (
            std::env::var("NERI_SHOT_MOTION").ok(),
            std::env::var("NERI_SHOT_GONE").ok(),
        );
        std::env::remove_var("NERI_SHOT_MOTION");
        std::env::remove_var("NERI_SHOT_GONE");
        shoot(
            st,
            res,
            target,
            &std::env::temp_dir().join("neri-shot-gone-first.png"),
        );
        for (k, v) in [
            ("NERI_SHOT_MOTION", saved_ms),
            ("NERI_SHOT_GONE", saved_gone),
        ] {
            if let Some(v) = v {
                std::env::set_var(k, v);
            }
        }
        GONE_PHASE2.store(true, std::sync::atomic::Ordering::Relaxed);
    } else if gone.is_none() {
        crate::listfx::reset();
    }
    let motion_ms = std::env::var("NERI_SHOT_MOTION").ok().and_then(|v| {
        let (a, b) = v.split_once(':').unwrap_or((v.as_str(), "1"));
        Some((a.parse::<f32>().ok()?, b.parse::<i32>().ok()?))
    });
    // a picture is a settled moment unless a strip asks for another: every clock reads a long time
    crate::listfx::force(Some(motion_ms.map_or(1.0e6, |m| m.0)), motion_ms.map_or(1, |m| m.1));
    if let Some((ms, dir)) = motion_ms {
        if target.contains("cal") {
            st.cal_month = dir;
        }
        if target.starts_with("lock") {
            let now = std::time::Instant::now();
            st.locked_at = Some(now - std::time::Duration::from_millis(ms as u64));
            // NERI_SHOT_LEAVE=1: the same ms is the fade-out after the right password
            if std::env::var_os("NERI_SHOT_LEAVE").is_some() {
                st.locked_at = Some(now - std::time::Duration::from_secs(60));
                st.lock_leave = Some(now - std::time::Duration::from_millis(ms as u64));
            }
        }
    }
    crate::bar::reset_event_widen();
    st.ask = None;
    let (kind, arg) = target.split_once(':').unwrap_or((target, ""));
    // `popup:NAME-orbit`: the same picture in the Orbit look (the default look is still hybrid); the loop restores the look afterwards
    let orbit_pic = (matches!(kind, "popup" | "tip" | "menu") && arg.ends_with("-orbit")) || kind == "states";
    let arg = arg.strip_suffix("-orbit").unwrap_or(arg);
    if orbit_pic {
        st.set.set_look("orbit");
        neri_px::gfx::set_vector_icons(true);
        neri_px::style::set(neri_px::style::Style::ORBIT);
        st.t = st.set.theme();
    }
    // the bar pictures call this function again with the bare kind: the pointer choice is made by the first call
    static HOVER_PTR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if target.contains(':') {
        HOVER_PTR.store(target == "bar:island-hover", std::sync::atomic::Ordering::Relaxed);
    }
    let hover_ptr = HOVER_PTR.load(std::sync::atomic::Ordering::Relaxed);
    // lock screen indicators: their own keyboard and battery state for one picture only
    static IN_LOCK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if kind == "lock" && !IN_LOCK.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let (bat, kb) = (st.sys.bat, (st.niri.kb_names.clone(), st.niri.kb_idx));
        let all = arg == "all";
        crate::lock::set_mods(all || arg == "caps", all || arg == "num", all || arg == "shift");
        st.niri.kb_names = if all || arg == "layout" { vec!["English (US)".into(), "Russian".into()] } else { vec![] };
        st.niri.kb_idx = 0;
        st.sys.bat = (all || arg == "battery").then(|| crate::sys::Bat { pct: 9, ..Default::default() });
        shoot(st, res, if arg == "broken" { "lock:broken" } else { "lock" }, path);
        IN_LOCK.store(false, std::sync::atomic::Ordering::Relaxed);
        crate::lock::set_mods(false, false, false);
        (st.sys.bat, st.niri.kb_names, st.niri.kb_idx) = (bat, kb.0, kb.1);
        return;
    }
    // образцы формы бара: свои настройки — только на этот снимок
    if kind == "bar" && !arg.is_empty() {
        let (vec_icons, style0) = (crate::gfx::vector_icons(), neri_px::style::current());
        // the side pictures change what the volume, the brightness and the player say: the next picture gets them back
        let others = (st.audio.volume, st.audio.muted, st.bright, st.media.artist.clone(), st.media.status.clone(), st.media.length, st.media.pos, st.notifs.expanded);
        let (set, media, wins) = (st.set.clone(), st.media.title.clone(), st.niri.wins.clone());
        let (unread0, snoozed0) = (st.notifs.unread, std::mem::take(&mut st.notifs.snoozed));
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // NERI_SHOT_SET with a bar option keeps the owner's float/split/pills choice (matrix pictures of one style)
        // `d-<id>@<state>`: the same design with the notch in the bar and one state forced (closed, open0..4, note), for the matrix over the whole library
        let side_design = arg.strip_prefix("side-").and_then(|r| r.split_once('@')).map(|x| x.1);
        let (design, notch_state) = match arg.strip_prefix("d-") {
            _ if side_design.is_some() => (side_design, None),
            Some(r) => match r.split_once('@') {
                Some((id, s)) => (Some(id), Some(s)),
                None => (Some(r), None),
            },
            None => (None, None),
        };
        let keep = design.is_some() || std::env::var("NERI_SHOT_SET").is_ok_and(|t| t.contains("barSplit") || t.contains("barFloat") || t.contains("barPills"));
        // a built-in bar design (panel_designs.rs and the older ones) applied to the settings, as the designs list does
        if let Some(d) = design.and_then(|id| crate::barlib::builtin().into_iter().find(|d| d.id == id)) {
            crate::barlib::apply(&mut st.set, &d);
            st.media.title = "Midnight City".into();
            mock_weather(st, true);
        }
        // `side-KIND[@DESIGN]`: the island beside a vertical rail (the bar column and what hangs on it), KIND from `side_kind`
        if let Some(r) = arg.strip_prefix("side-") {
            if let Some(kind) = side_kind(r.split_once('@').map_or(r, |x| x.0)) {
                set_side(st, kind);
            }
        }
        if let Some(state) = notch_state {
            st.set.bar_notch = true;
            st.set.bar_notch_mods = v(&["notchdyn"]);
            st.set.island = true;
            st.media.artist = "M83".into();
            if state == "note" {
                let mut n = mock_note();
                (n.id, n.app, n.summary) = (1, "mail".into(), "New mail".into());
                st.notifs.history = vec![n];
                st.notifs.popups = vec![1];
            }
            if state.starts_with("open4") {
                mock_notes(st);
                notes_detail(st, state.contains("detail"));
            }
            if state.starts_with("open") {
                st.media.status = "Playing".into();
                st.viz = vec![0.3, 0.6, 0.4, 0.8, 0.5, 0.9, 0.35, 0.7, 0.45, 0.6, 0.3, 0.5, 0.8, 0.4, 0.6];
            }
            crate::bar::set_notch_frame(None);
            match state.strip_prefix("open").and_then(|t| t.parse::<usize>().ok()) {
                Some(tab) => crate::bar::set_notch_state(true, tab),
                None => crate::bar::set_notch_state(false, 0),
            }
        }
        if !keep {
            st.set.bar_float = true;
            st.set.bar_split = arg == "split" || arg == "pills";
            st.set.bar_pills = arg == "pills";
        }
        st.set.bar_center_align = "center".into();
        // свой вид бара: шрифт, цвет текста, акцент и прозрачность плашки (настройки → бар → плашка)
        if arg == "styled" {
            (st.set.bar_font, st.set.bar_ink, st.set.bar_accent, st.set.bar_alpha) = ("Liberation Serif".into(), "#f3e9d2".into(), "#4dd0c8".into(), 0.6);
        }
        // формы бара: hug и notch (по содержимому) и notch шириной в долю экрана (остаётся место острову)
        // выемка: самостоятельная (notch, notch-music, notch-event, notch-openN, notch-frameNN) и внутри бара другой формы (emb-<форма>[-musicб-openN])
        let notch_mods = v(&["launcher", "workspaces", "sep", "notchdyn", "sep", "net", "vol", "bat", "control"]);
        if arg.starts_with("notch-music") || arg.starts_with("notch-note") || arg.starts_with("notch-event") || arg.starts_with("notch-open") || arg.starts_with("notch-frame") || arg.starts_with("emb-") {
            st.set.bar_split = keep && st.set.bar_split;
            st.set.bar_left = v(&["launcher", "workspaces"]);
            st.set.bar_center = v(&["clock"]);
            st.set.bar_right = v(&["net", "vol", "bat", "control"]);
            if let Some(rest) = arg.strip_prefix("emb-") {
                // emb-hug, emb-pills, emb-float, emb-panel, дальше по желанию -music / -openN / -event
                let shape = rest.split('-').next().unwrap_or("");
                st.set.bar_notch = true;
                st.set.bar_notch_mods = v(&["notchdyn"]);
                st.set.bar_float = matches!(shape, "pills" | "float");
                st.set.bar_split = shape == "pills";
                st.set.bar_pills = shape == "pills";
                st.set.bar_shape = if shape == "hug" { "hug".into() } else { String::new() };
                // варианты вида: -pixel, -solid, -dark, -a60 (прозрачность выемки 60 %)
                for part in rest.split('-').skip(1) {
                    match part {
                        "pixel" | "solid" | "frost" | "outline" | "glow" => st.set.bar_panel = part.into(),
                        "clk" => st.set.bar_right.push("clock".into()),
                        "dark" => st.set.bar_notch_color = "dark".into(),
                        "a60" => st.set.bar_notch_alpha = 0.6,
                        "teal" => st.set.bar_notch_color = "#4dd0c8".into(),
                        "warm" => {
                            st.set.bar_notch_ink = "#f3e9d2".into();
                            st.set.bar_notch_accent = "#ff9f43".into();
                        }
                        _ => {}
                    }
                }
            } else {
                st.set.bar_float = false;
                st.set.bar_shape = "notch".into();
                st.set.bar_notch_mods = notch_mods.clone();
            }
            st.set.hijri = arg.ends_with("-hijri");
            if arg.contains("music") || arg.contains("open") || arg.contains("frame") {
                st.media.title = "Midnight City".into();
                st.media.artist = "M83".into();
                st.media.status = "Playing".into();
                st.viz = vec![0.3, 0.6, 0.4, 0.8, 0.5, 0.9, 0.35, 0.7, 0.45, 0.6, 0.3, 0.5, 0.8, 0.4, 0.6];
                // a 120-character title: it must end with an ellipsis, not push the notch or the modules
                if arg.contains("long") {
                    st.media.title = "Doja Cat - Woman (Official Video) with a very long extra part that nobody needs to read in a one line bar title".into();
                }
            }
            if arg.contains("event") {
                st.set.island = true;
                st.osd = Some(("vol", std::time::Instant::now()));
            }
            // K-08: a message while the island is on and the notch sits inside the bar (it used to take the clock away and show nothing)
            if arg.ends_with("-note") {
                st.set.island = true;
                let mut n = mock_note();
                n.id = 1;
                n.app = "mail".into();
                n.summary = "New mail".into();
                n.body = "From Sam".into();
                st.notifs.history = vec![n];
                st.notifs.popups = vec![1];
            }
            if arg.contains("open4") {
                mock_notes(st);
                notes_detail(st, arg.contains("detail"));
            }
            crate::bar::set_notch_frame(None);
            if let Some(i) = arg.find("open") {
                let tab: usize = arg[i + 4..].chars().take(1).collect::<String>().parse().unwrap_or(0);
                crate::bar::set_notch_state(true, tab);
            } else if let Some(i) = arg.find("frame") {
                // кадр анимации: notch-frame25 — на четверти раскрытия
                let pct: f32 = arg[i + 5..].parse().unwrap_or(50.0);
                crate::bar::set_notch_state(true, 1);
                // the percent is how far the shape has opened (not the time): undo the OutCubic of the notch
                crate::bar::set_notch_frame(Some(1.0 - (1.0 - (pct / 100.0).clamp(0.0, 1.0)).cbrt()));
            } else {
                crate::bar::set_notch_state(false, 0);
            }
        }
        // `hang-SHAPE`: a card hanging on an island bar of one shape (the bar and the card in one picture), for the shape matrix
        if let Some(shape) = arg.strip_prefix("hang-") {
            st.set.island = true;
            st.set.bar_width_pc = 100;
            (st.set.bar_float, st.set.bar_split, st.set.bar_pills) = (matches!(shape, "float" | "split" | "pills"), matches!(shape, "split" | "pills"), shape == "pills");
            st.set.bar_shape = if matches!(shape, "hug" | "notch") { shape.into() } else { String::new() };
            st.set.bar_notch_fit = false;
            st.set.bar_left = v(&["launcher", "workspaces"]);
            st.set.bar_center = v(&["clock"]);
            st.set.bar_right = v(&["net", "vol", "bat", "control"]);
            st.notifs.expanded = true;
            st.notifs.history.clear();
            st.notifs.popups.clear();
            let mut n = mock_note();
            (n.id, n.app, n.summary, n.body) = (1, "mail".into(), "Weekly report is ready".into(), "The numbers for the last seven days are in the shared folder.".into());
            n.actions = vec![("open".into(), "open".into()), ("later".into(), "later".into())];
            st.notifs.history.push(n);
            st.notifs.popups.push(1);
        }
        if matches!(arg, "hug" | "notch" | "notch-wide") {
            st.set.bar_float = false;
            st.set.bar_split = false;
            st.set.bar_shape = if arg == "hug" { "hug".into() } else { "notch".into() };
            st.set.bar_notch_fit = arg == "notch";
            if arg == "notch-wide" {
                st.set.bar_width_pc = 60;
            }
            st.set.bar_notch_mods = notch_mods.clone();
            st.set.bar_left = v(&["launcher", "workspaces"]);
            st.set.bar_center = v(&["clock"]);
            st.set.bar_right = v(&["net", "vol", "bat", "control"]);
        }
        if arg == "hug-solid" {
            st.set.bar_float = false;
            st.set.bar_split = false;
            st.set.bar_shape = "hug".into();
            st.set.bar_alpha = 1.0;
            st.set.bar_left = v(&["launcher", "workspaces"]);
            st.set.bar_center = v(&["clock"]);
            st.set.bar_right = v(&["net", "vol", "bat", "control"]);
        }
        if arg == "emb-squeezed" {
            // тесный бар: длинная левая группа прижимает середину — часы должны остаться внутри своей плашки
            st.set.bar_float = true;
            st.set.bar_split = true;
            st.set.bar_split_gap = 17;
            st.set.bar_notch = true;
            st.set.bar_notch_mods = v(&["notchdyn"]);
            st.set.bar_left = v(&["launcher", "workspaces", "sep", "cpu", "temp", "ram", "disk", "gpu", "media", "sep", "mode", "weather"]);
            st.set.bar_right = v(&["net", "vol", "bat", "control"]);
            st.media.title = "Midnight City".into();
            st.media.status = "Paused".into();
            st.set.bar_notch_show = "clock".into();
        }
        if arg == "pills" {
            // таблетки (BN1): у каждой группы своя плашка, как в раскладке bnsplits
            st.set.bar_width_pc = 100;
            st.set.bar_left = v(&["workspaces", "sep", "cpu", "temp", "ram"]);
            st.set.bar_center = v(&["clock", "sep", "weather"]);
            st.set.bar_right = v(&["caffeine", "night", "notif", "vol", "bt", "net", "sep", "bat"]);
        } else if arg == "pill" {
            // как в issue: плашка 60 %, столы и длинный трек слева, часы ровно по центру
            st.set.bar_width_pc = 60;
            st.set.bar_left = v(&["workspaces", "sep", "media"]);
            st.set.bar_center = v(&["clock"]);
            st.set.bar_right = v(&["settings", "net", "vol", "temp"]);
            st.media.title = "a very long track title that pushes the clock".into();
        } else if arg.starts_with("island") {
            // остров в баре: таблетка по середине поверх часов
            st.set.island = true;
            st.set.bar_width_pc = 100;
            // the owner's report: a message in the notch of a split, pill, pixel bar (the clock touched the island and it sat off centre)
            if arg == "island-style-notch" {
                st.set.island_style = "notch".into();
            }
            if arg == "island-style-capsule" {
                st.set.island_style = "capsule".into();
            }
            if arg == "island-thin" {
                st.set.bar_alpha = 0.25;
            }
            if arg == "island-note-notch" {
                (st.set.bar_notch, st.set.bar_split, st.set.bar_pills, st.set.bar_panel) = (true, true, true, "pixel".into());
                crate::bar::set_notch_frame(None);
                crate::bar::set_notch_state(false, 0);
            }
            st.set.bar_left = v(&["workspaces", "sep", "media"]);
            st.set.bar_center = v(&["clock"]);
            st.set.bar_right = v(&["tray", "net", "vol", "sep", "settings", "power"]);
            st.bright = Some(0.65);
            if arg == "island-crowd" {
                st.set.bar_left = v(&["launcher", "sep", "workspaces", "sep", "tasks"]);
                st.set.bar_right = v(&["tray", "net", "vol", "sep", "settings", "power"]);
                st.media.title = "Midnight City".into();
                for i in 3..=14u64 {
                    st.niri.wins.push(Win { id: i, app_id: "kitty".into(), title: format!("~/src/project-{i}"), ws: Some(1), ..Default::default() });
                }
            }
            match arg {
                "island-vol" => st.osd = Some(("volume", Instant::now())),
                "island-bright" => st.osd = Some(("bright", Instant::now())),
                "island-media" => {
                    st.media.title = "Midnight City".into();
                    st.media.artist = "M83".into();
                    st.media.status = "Playing".into();
                    st.media.length = 243.0;
                    st.media.pos = 96.0;
                    st.osd = Some(("media", Instant::now()));
                }
                _ => {
                    let mut n = mock_note();
                    n.id = 1;
                    n.app = "mail".into();
                    n.summary = "New mail".into();
                    n.body = "From Sam".into();
                    n.count = if arg == "island-count" { 3 } else { 1 };
                    if arg == "island-progress" {
                        n.summary = "Downloading".into();
                        n.body = "iso.img".into();
                        n.progress = Some(60);
                    }
                    st.notifs.history = vec![n];
                    st.notifs.popups = vec![1];
                }
            }
        } else if arg == "updates" {
            // UPD шаг 7: обновления ждут — точка на шестерёнке
            st.set.bar_width_pc = 100;
            st.set.bar_right = v(&["net", "vol", "sep", "clock", "sep", "settings", "power"]);
            let sm = neri_updates::model::Summary { total: 5, ..Default::default() };
            st.ups.state = Some(neri_updates::model::UpdState { summary: sm, ..Default::default() });
        } else if arg == "compact" {
            // #11: трей стрелкой и короткая температура
            st.set.bar_width_pc = 100;
            st.set.tray_mode = "arrow".into();
            st.set.temp_style = "compact".into();
            st.set.bar_right = v(&["tray", "sep", "net", "cpu", "temp", "sep", "vol", "sep", "clock", "sep", "settings", "power"]);
        } else if arg.starts_with("tasks") {
            // #28: окна стола в любой группе, своей ширины; в тесноте сжимаются только они
            st.set.bar_width_pc = 100;
            st.media.title = "Midnight City".into();
            let (l, c, r): (&[&str], &[&str], &[&str]) = match arg {
                "tasks-left" => (&["launcher", "sep", "workspaces", "sep", "tasks"], &["clock"], &["tray", "net", "vol", "sep", "settings", "power"]),
                "tasks-right" => (&["launcher", "sep", "workspaces"], &["clock"], &["tasks", "sep", "net", "vol", "sep", "settings", "power"]),
                _ => (&["launcher", "sep", "workspaces"], &["tasks", "sep", "clock", "media"], &["tray", "net", "vol", "sep", "settings", "power"]),
            };
            (st.set.bar_left, st.set.bar_center, st.set.bar_right) = (v(l), v(c), v(r));
            if arg == "tasks-crowd" {
                for i in 3..=14u64 {
                    st.niri.wins.push(Win { id: i, app_id: "kitty".into(), title: format!("~/src/project-{i}"), ws: Some(1), ..Default::default() });
                }
            }
        } else if arg.starts_with("left") || arg.starts_with("right") {
            // боковой бар: столбец модулей; -float — плашка 70 % высоты, -full — все узкие виды разом
            st.set.bar_pos = if arg.starts_with("left") { "left" } else { "right" }.into();
            st.set.bar_float = arg.ends_with("float");
            st.set.bar_width_pc = if arg.ends_with("float") { 70 } else { 100 };
            st.media.title = "Midnight City".into();
            if arg.ends_with("full") || arg.ends_with("shapes") {
                if arg.ends_with("shapes") {
                    st.set.bar_icon_style = "line".into();
                    st.set.bar_icon_shape = "circle".into();
                    st.set.bar_icon_fill = "soft".into();
                }
                st.set.clock_seconds = true;
                st.set.cpu_style = "graph".into();
                st.set.bar_left = v(&["launcher", "sep", "workspaces", "sep", "tasks"]);
                st.set.bar_center = v(&["clock", "sep", "media"]);
                st.set.bar_right = v(&["privacy", "tray", "sep", "kb", "cpu", "ram", "temp", "netspeed", "sep", "weather", "night", "notif", "vol", "net", "sep", "settings", "power"]);
                mock_privacy(st);
                mock_weather(st, true);
            } else if arg.ends_with("float") {
                st.set.bar_left = v(&["launcher", "sep", "workspaces"]);
                st.set.bar_center = v(&["tasks"]);
                st.set.bar_right = v(&["tray", "sep", "cpu", "vol", "net", "sep", "clock", "sep", "power"]);
            }
        } else if arg == "privacy" {
            // индикатор приватности: микрофон, камера и показ экрана заняты разом
            st.set.bar_width_pc = 100;
            st.set.bar_right = v(&["privacy", "sep", "net", "vol", "sep", "clock", "sep", "settings", "power"]);
            mock_privacy(st);
        } else if arg.starts_with("sys") {
            // #8: видеокарта и диск рядом с цп, озу и температурой; sys-graph — стилем «график»
            st.set.bar_width_pc = 100;
            st.set.cpu_style = if arg == "sys-graph" { "graph" } else if arg == "sys-number" { "number" } else { "gauge" }.into();
            st.set.bar_right = v(&["cpu", "ram", "gpu", "temp", "disk", "sep", "weather", "sep", "clock"]);
            mock_weather(st, true);
            let sy = &mut st.sys;
            (sy.has_gpu, sy.gpu_sleep, sy.gpu_load, sy.gpu_temp, sy.disk) = (true, false, 0.42, 61.0, 0.73);
            for i in 0..40 {
                sy.h_gpu_load.push(((i * 5 % 13) as f32 / 13.0) * 0.9);
            }
        } else if design.is_none() {
            st.set.bar_width_pc = 100;
        }
        shoot(st, res, "bar", path);
        if arg.starts_with("side-") || arg.starts_with("hang-") {
            neri_px::gfx::set_vector_icons(vec_icons);
            neri_px::style::set(style0);
            (st.audio.volume, st.audio.muted, st.bright, st.media.artist, st.media.status, st.media.length, st.media.pos, st.notifs.expanded) = others;
        }
        st.set = set;
        st.ups.state = None;
        st.osd = None;
        st.notifs.history.clear();
        st.notifs.popups.clear();
        (st.notifs.leaving, st.notifs.more, st.notifs.leave_s) = (Vec::new(), false, 0.0);
        st.media.title = media;
        st.niri.wins = wins;
        (st.notifs.unread, st.notifs.snoozed) = (unread0, snoozed0);
        (st.mic, st.camera, st.niri.casts) = (vec![], vec![], vec![]);
        return;
    }
    st.modal = None;
    st.welcome = None;
    st.mods_here = crate::welcome::Here::all();
    st.popup = None;
    st.menu = None;
    if !(kind == "bar" && st.set.island) {
        st.osd = None;
    }
    st.curtain = None;
    st.locked = false;
    if st.wall.is_none() && (matches!(kind, "bar" | "lock") || target == "settings:wall") {
        // обои — как у шелла, только без нити
        st.wall = crate::wall::prepare(&crate::wall::Job::new(&st.set, &st.t, 1920, 1080, crate::wall::source(st))).0.map(std::rc::Rc::new);
    }
    // `dock:hover`: the pointer over the third icon, hovered for NERI_SHOT_REVEAL=open:MS ms (the strip of the magnification)
    let mut dock_ptr: Option<(f64, f64)> = None;
    let (w, h) = match kind {
        // бар как на мониторе 1920: с отступом и тенью, если он плашкой
        "bar" if hang_pic(st, &mut res.fonts).is_some() => hang_pic(st, &mut res.fonts).map_or((1, 1), |p| (p.0, p.1)),
        "bar" if side_pic(st, &mut res.fonts).is_some() => side_pic(st, &mut res.fonts).map_or((1, 1), |p| (p.0, p.1)),
        "bar" if crate::bar::vert(&st.set) => {
            // боковой — столбец монитора 1080 в высоту и полоска стола рядом
            let (m, _, th) = crate::bar::geo(&st.set, 1080);
            (m + th + 6, 1080)
        }
        "bar" => {
            let (top, _, sh) = crate::bar::geo(&st.set, 1920);
            (1920, (top + sh + 6).max(BAR_H))
        }
        "settings" => {
            st.modal = Some(Modal::Settings);
            *st.cpick.borrow_mut() = None;
            st.stab = crate::settings::find(if arg.starts_with("access") { "access" } else if arg.starts_with("windows-desk") { "windows" } else if arg.starts_with("network") { "network" } else { arg }).map(|t| t.id).unwrap_or("color");
            // страница выбора шрифта (список всех семейств системы) — как её видно из вкладки «шрифты»
            if arg.starts_with("fonts-pick") {
                st.stab = "fonts";
                st.font_pick = Some(crate::fonttab::FontPick { key: "font_shell", find: crate::ui::Field::default() });
            }
            // высокая контрастность: тема считается заново, как после переключателя
            if arg == "access-hc" {
                st.set.high_contrast = true;
                st.t = st.set.theme();
            }
            if arg == "diag" {
                // образец: не процессы этой машины
                st.diag = Some(crate::diagtab::Diag {
                    procs: vec![("neri-shell".into(), 10.4, 20), ("neri-agents".into(), 2.6, 5), ("neri-files --portal".into(), 0.8, 3)],
                    present: 22,
                    missing: vec![("wlsunset", "ночной свет", false), ("tesseract", "текст со скриншота", false)], // i18n-ok
                    niri: "niri 26.04-neri.6".into(),
                    overrides: 1,
                    last_override: "2026-11-20 14:02 · 3.2.1 · unsigned".into(),
                    // a sample of the health section: a few findings of different weight
                    findings: crate::health::evaluate(&crate::health::Probe {
                        disk_free: Some(8),
                        mismatched: vec![("neri-files".into(), "3.2.0".into())],
                        failed_units: vec!["app-picom@autostart.service".into()],
                        battery_health: Some(52),
                        ..Default::default()
                    }),
                });
            }
            // как на ноутбуке ASUS в режиме Eco: только встроенная карта, прошивка выключила дискретную (F6)
            st.set.game_gpu_eco_ok = arg == "games-eco-ok";
            st.game_probe.gpu = if arg.starts_with("games-eco") {
                crate::gpu::Report { gpus: vec![crate::gpu::Gpu { vendor: "intel", pci: "0000:00:02.0".into(), driver: Some("i915".into()) }], asus_dgpu_disabled: Some(true) }
            } else {
                Default::default()
            };
            st.game_probe.asusctl = arg.starts_with("games-eco");
            // the list: one game that can start, one that stops at a step (the page shows the step under the name)
            if arg == "games" || arg == "games-open" || arg.starts_with("games-eco") {
                st.game_list = vec![
                    crate::games::GameRow { id: "being-a-dik".into(), name: "Being a DIK".into(), preset: "balanced".into(), gpu: String::new(), problem: None },
                    crate::games::GameRow { id: "win-game".into(), name: "Windows game".into(), preset: "performance".into(), gpu: "discrete".into(), problem: Some("«runner»: no Proton runner: neri-game prepare".into()) },
                ];
                // the settings of the first game open (the values of the balanced preset)
                if arg == "games-open" {
                    let v = [("gpu", "auto"), ("window", "default"), ("scale", "0"), ("upscale", "off"), ("fps", "0"), ("sync", "auto"), ("shader_cache", "game"), ("overlay", "off"), ("gamemode", "on"), ("backup_saves", "off")];
                    st.game_open = Some(("being-a-dik".into(), v.iter().map(|(k, x)| (k.to_string(), x.to_string())).collect()));
                }
            }
            // the desk-mode block at the end of the windows page
            if arg.starts_with("windows-desk") {
                st.sscroll = (if arg.ends_with("place") { 900 } else { 330 }, "windows");
                st.sscroll_h.set(1000);
            }
            if arg.starts_with("games-eco") || arg == "games-open" {
                st.stab = "games";
            }
            // the page is longer than the window: show its end, where the list of games is
            if arg == "games-open" {
                st.sscroll = (400, "games");
            }
            if arg == "phone" {
                st.phone.found = Some(crate::phone::Found {
                    tool: true,
                    devs: vec![
                        crate::phone::Dev { id: "0123abcd".into(), name: "Pixel 8".into(), paired: true, reachable: true },
                        crate::phone::Dev { id: "4455cc".into(), name: "tablet".into(), paired: true, reachable: false },
                        crate::phone::Dev { id: "77ee".into(), name: "new phone".into(), paired: false, reachable: true },
                    ],
                });
            }
            if arg == "bt" {
                // образец, а не адаптер этой машины: подключённые с зарядом, сопряжённое, новое рядом
                mock_bt(st);
                st.bt.discovering = true;
            }
            if arg == "sound" && matches!(kind, "settings") {
                mock_audio(st);
            }
            if arg.starts_with("network") {
                // a sample, not this machine's networks: the connected one, a saved one, a new one that needs a password, an open one
                let net = |ssid: &str, signal: u8, secure: bool, active: bool, known: bool| crate::net::WifiNet { ssid: ssid.into(), signal, secure, active, known, ..Default::default() };
                st.net = crate::net::NetState {
                    loaded: true,
                    wifi_present: true,
                    wifi_on: true,
                    nets: vec![net("Home 5G", 92, true, true, true), net("Home 2.4", 74, true, false, true), net("Cafe Guest", 55, false, false, false), net("Neighbour", 38, true, false, false)],
                    active: vec![("Home 5G".into(), "wifi".into(), "wlan0".into())],
                    // the other pages: saved networks, VPN, the cable, a running hotspot
                    saved: vec![
                        crate::netx::SavedWifi { uuid: "u1".into(), name: "Home 5G".into(), auto: true, active: true },
                        crate::netx::SavedWifi { uuid: "u2".into(), name: "Home 2.4".into(), auto: true, active: false },
                        crate::netx::SavedWifi { uuid: "u3".into(), name: "Office guest".into(), auto: false, active: false },
                    ],
                    vpns: vec![
                        crate::netx::VpnConn { uuid: "v1".into(), name: "Work".into(), kind: "vpn".into(), active: false },
                        crate::netx::VpnConn { uuid: "v2".into(), name: "wg-home".into(), kind: "wireguard".into(), active: true },
                    ],
                    links: vec![
                        crate::netx::Link { dev: "enp3s0".into(), kind: "ethernet".into(), state: "connected".into(), conn: "Wired connection 1".into(), uuid: "w1".into(), ip: "192.168.1.20".into(), speed: "1000 Mb/s".into(), metered: false },
                        crate::netx::Link { dev: "wlan0".into(), kind: "wifi".into(), state: "connected".into(), conn: "Home 5G".into(), uuid: "u1".into(), ip: "192.168.1.31".into(), speed: String::new(), metered: true },
                    ],
                    wifi_dev: "wlan0".into(),
                    hotspot: (arg == "network-hotspot").then(|| crate::netx::Hotspot { ssid: "Neri-4821".into(), pass: "kd83hf0q".into() }),
                    ..Default::default()
                };
                // the empty states: no Wi-Fi adapter, no saved networks, no VPN connections
                match arg {
                    "network-noadapter" => (st.net.wifi_present, st.net.wifi_on, st.net.nets, st.net.active) = (false, false, vec![], vec![]),
                    "network-nosaved" => st.net.saved.clear(),
                    "network-novpn" => st.net.vpns.clear(),
                    _ => {}
                }
                st.net_page = match arg {
                    "network-known" | "network-nosaved" => 1,
                    "network-hotspot" => 2,
                    "network-vpn" | "network-novpn" => 3,
                    "network-wired" => 4,
                    _ => 0,
                };
                if arg == "network-known" {
                    let name = st.net.saved.iter().find(|k| k.uuid == "u3").map(|k| k.name.clone()).unwrap_or_default();
                    st.ask = Some(crate::ask::AskReq::new("wifi", crate::tf!("забыть сеть «{}»?", "forget the network “{}”?", "esquecer a rede “{}”?", name), "пароль сети будет удалён с этого компьютера: чтобы подключиться снова, его придётся ввести заново", "забыть", "оставить", crate::ui::Act::Net(crate::netx::NetOp::Forget("u3".into()))));
                }
            }
            if st.sel_widget == 0 {
                st.sel_widget = st.set.widgets.first().map(|w| w.id).unwrap_or(0);
            }
            // вкладка «бар», раздел «вид»: форма бара, отступы
            st.bar_ed.look = arg == "bar-look" || arg == "bar-clock" || arg == "bar-icons" || arg == "bar-mods";
            st.bar_ed.notch = arg == "bar-notch";
            st.bar_ed.designs = arg.starts_with("bar-designs");
            crate::bartab::shot_hover(if arg == "bar-designs-hover" { Some(8) } else { None });
            // вкладка «цвет», раздел «темы» (#8): свои темы карточками
            st.color_page = match arg {
                "color-themes" => 1,
                "color-apps" | "color-apps-scroll" | "color-catalog" => 2,
                "color-studio" => 3,
                _ => 0,
            };
            // the five palette kinds as tiles with swatches (schemeprev.rs): fixed swatches, the real ones come from the wallpaper in use
            if arg == "color-scheme" {
                st.set.wall_accent = true;
                st.scheme_prev = vec![
                    vec![[22, 28, 46], [52, 70, 120], [96, 126, 196], [150, 176, 232], [220, 226, 244]],
                    vec![[20, 24, 52], [40, 66, 170], [96, 150, 255], [255, 120, 150], [255, 214, 120]],
                    vec![[34, 24, 22], [92, 64, 48], [168, 118, 84], [214, 176, 132], [238, 224, 204]],
                    vec![[30, 32, 38], [66, 74, 92], [108, 120, 142], [150, 160, 178], [200, 206, 216]],
                    vec![[18, 18, 22], [52, 52, 60], [100, 100, 112], [160, 160, 172], [226, 226, 234]],
                ];
            }
            // #27: итог перекраски — свой fastfetch, своя палитра starship, шаблоны с разным итогом
            if st.color_page == 2 {
                let tpl = |file: &str, output: &str, state: &str, keys: &[&str]| crate::restyle::Tpl { file: file.into(), output: output.into(), state: state.into(), keys: keys.iter().map(|k| k.to_string()).collect() };
                st.set.templates_off = vec!["dunst".into()];
                st.restyle = crate::restyle::Status {
                    fetch: Some("~/.config/fastfetch/neri.jsonc".into()),
                    starship: Some("catppuccin_mocha".into()),
                    tpls: vec![
                        tpl("equibop.css", "~/.config/equibop/themes/neri.css", "ok", &[]),
                        tpl("waybar.css", "~/.config/waybar/colors.css", "hand", &[]),
                        tpl("rofi.rasi", "~/.config/rofi/neri.rasi", "unknown", &["acccent"]),
                        tpl("vesktop-a-very-long-template-name.css", "~/.config/vesktop/themes/a/very/deep/folder/with/a/long/name/neri.theme.css", "ok", &[]),
                        tpl("dunst", "~/.config/dunst/dunstrc.d/neri.conf", "off", &[]),
                        tpl("helix", "~/.config/helix/themes/neri.toml", "ok", &[]),
                    ],
                };
            }
            if st.color_page == 1 {
                let card = |name: &str, accent: u32, light: bool, wall: bool| crate::bundle::Card { name: name.into(), accent, light, wall };
                // the shipped looks and presets (as the app lists them), then two of the person's own
                st.themes = crate::bundle::cards();
                st.themes.extend([card("ash-dark", 0xa8a29c, false, false), card("sakura dusk", 0xd9577c, false, true)]);
                st.theme_note = crate::tf!("сохранена: {}", "saved: {}", "salvo: {}", "ash-dark");
            }
            // обои с skwd-wall: он стоит и включён, выбрано видео (здесь — его кадр)
            st.skwd_here = arg == "wall-skwd";
            if arg == "wall-skwd" {
                st.stab = "wall";
                st.set.wall_skwd = true;
                st.skwd.pick = Some(("/home/you/Videos/wallpapers/neon-rain.jpg".into(), "video".into()));
            } else if st.set.wall_skwd && st.skwd.pick.as_ref().is_some_and(|p| p.0.starts_with("/home/you")) {
                st.set.wall_skwd = false;
                st.skwd.pick = None;
            }
            if arg == "bar-look" {
                st.stab = "bar";
            }
            if arg.starts_with("bar-designs") {
                st.stab = "bar";
            }
            if arg == "bar-notch" {
                st.stab = "bar";
                st.set.bar_notch = true;
            }
            if arg == "bar-clock" {
                // раздел «вид», пролистанный до часов и календаря: 12-часовой формат, дата по-американски
                st.stab = "bar";
                st.set.clock12 = true;
                st.set.date_style = "md".into();
                st.set.week_start = "sun".into();
                st.sscroll = (0, "bar");
                st.sscroll_h.set(1200);
            }
            if arg == "bar-mods" {
                // the bar page scrolled to the module options: battery number, switches
                st.stab = "bar";
                st.sscroll = (1500, "bar");
                st.sscroll_h.set(4000);
            }
            if arg == "bar-icons" {
                // раздел «вид», пролистанный до значков модулей: у бара вид «на круге», у звука свой
                st.stab = "bar";
                st.set.bar_icon_style = "line".into();
                st.set.bar_icon_shape = "circle".into();
                st.set.bar_icon_fill = "soft".into();
                st.set.bar_icon_shapes.insert("power".into(), "squircle".into());
                st.set.bar_icon_shapes.insert("bat".into(), "capsule".into());
                st.set.bar_icon_styles.insert("vol".into(), "bold".into());
                st.sscroll = (330, "bar");
                st.sscroll_h.set(3000);
            }
            if arg == "bar-drag" {
                // фишка «часы» в руке над правым рядом, щель раскрыта
                st.stab = "bar";
                st.bar_ed.drag = Some(crate::settings::BDrag { from: None, name: "clock".into(), x: 430, y: 196, off: (20, 12), target: Some((2, 3)), at: Instant::now() - std::time::Duration::from_secs(1) });
            }
            if arg == "screens" {
                st.disp.outs = crate::displays::mock();
            }
            if arg == "updates-software" {
                st.sys_upd.fam = Some((crate::sysupd::Family::Fedora, "Fedora Linux 45".to_string()));
                st.sys_upd.found = Some(crate::sysupd::Found { total: 383, safe: Some(357), held: vec![("the base of the system".into(), 9), ("graphics drivers".into(), 8), ("boot and kernel".into(), 7), ("our own session".into(), 1), ("major version 0 -> 1".into(), 1)], err: String::new(), fw: Some(2) });
            }
            // поиск виден только на своей картинке: иначе он тянется в каждую следующую (state общий на весь прогон) и вместо вкладки рисуются результаты
            st.search_scroll = 0;
            if arg == "search" || arg == "search-long" {
                // search-long: many results, the list scrolled down and the 9th row selected (the page behind keeps its own place)
                st.search_field.set(if arg == "search" { "caff" } else { "s" });
                st.field_focus = Some("set_search");
                if arg == "search-long" {
                    st.search_scroll = 260;
                    st.search_sel = ("s".to_string(), 8);
                    st.sscroll_h.set(1200);
                }
            } else {
                st.search_field.set("");
                if st.field_focus == Some("set_search") {
                    st.field_focus = None;
                }
            }
            if arg == "startup" {
                crate::startup::mock();
            }
            if let Some(n) = arg.strip_prefix("bar-designs-s").and_then(|n| n.parse::<i32>().ok()) {
                // the library scrolled to its n-th screen
                st.stab = "bar";
                st.sscroll = (n * 280 + 120, "bar");
                st.sscroll_h.set(2600);
            }
            if arg == "bar-designs" {
                st.stab = "bar";
                st.bar_ed.designs = true;
                // свой дизайн для картинки: не читается с диска
                crate::barlib::set_mock(Some(vec![crate::barlib::BarDesign { id: "mine".into(), name: "Evening notch".into(), settings: crate::barlib::snapshot(&st.set), ..Default::default() }]));
                st.bar_name.set("Desk bar");
            }
            // the lower part of a widget's own page: shape and glass, size and position
            if arg == "widgets-surface" {
                st.stab = "widgets";
                st.sscroll = (330, "widgets");
                st.widget_gallery = false;
                st.widget_desk = true;
            }
            if arg == "widgets-cats" {
                st.stab = "widgets";
                st.wcat_open = true;
                st.wcat = 2;
            }
            if arg == "widgets-gallery" || arg == "widgets-gallery-end" {
                st.stab = "widgets";
                st.widget_gallery = true;
                // -end: прокручена вниз, к «мои дизайны»
                if arg == "widgets-gallery-end" {
                    st.sscroll = (2700, "widgets");
                }
                // библиотека для картинки: пустая, а у -end один свой дизайн (не читается с диска)
                let mut mine = vec![];
                if arg == "widgets-gallery-end" {
                    let mut w = crate::config::Widget::new(0, "clock");
                    w.design = "washi".into();
                    w.seconds = false;
                    mine.push(crate::widgetlib::Design { id: "japanese-clock-my-version".into(), name: "Japanese clock — my version".into(), parent: "clock:washi".into(), widget: w, ..Default::default() }); // i18n-ok
                }
                crate::widgetlib::set_mock(Some(mine));
            }
            if arg == "widgets-panels" {
                st.stab = "widgets";
                st.widget_panels = true;
            }
            if arg == "widgets-layouts" {
                st.stab = "widgets";
                st.widget_layouts = true;
                st.layout_note = Some("aurora".into());
            }
            if arg == "widgets-scripts" {
                st.stab = "widgets";
                st.widget_scripts = true;
            }
            if arg == "widgets" {
                // все виды и источники в списке, чтобы --lang en видел каждую подпись
                let mut ws = vec![];
                for (i, (k, _)) in crate::widgetkind::kinds().enumerate() {
                    ws.push(crate::config::Widget::new(i as u32 + 1, k));
                }
                for (i, (src, _)) in crate::widgets::SOURCES.iter().enumerate() {
                    ws.push(crate::config::Widget { source: src.to_string(), ..crate::config::Widget::new(20 + i as u32, "graph") });
                }
                st.set.widgets = ws;
                st.sel_widget = 1;
            }
            if arg == "shots-scroll" {
                // the very bottom of the capture page: the key list must be reachable
                st.stab = "shots";
                st.sscroll = (540, "shots");
                st.sscroll_h.set(1300);
            }
            if arg == "color-pick" || arg == "bar-look-pick" {
                st.stab = if arg == "color-pick" { "color" } else { "bar" };
                st.sscroll = (if arg == "color-pick" { 330 } else { 150 }, st.stab);
                st.sscroll_h.set(1800);
                *st.cpick.borrow_mut() = Some(crate::colourset::mock_edit(if arg == "color-pick" { "accent" } else { "bar_accent" }, [0xe5, 0x39, 0x35], false));
            }
            if arg == "color-apps-scroll" {
                // низ страницы «программы»: итог своих шаблонов (#27)
                st.stab = "color";
                st.sscroll = (400, "color");
                st.sscroll_h.set(1200);
            }
            if arg == "color-catalog" {
                // самый низ: готовые шаблоны (#31), helix уже добавлен
                st.stab = "color";
                st.sscroll = (960, "color");
                st.sscroll_h.set(1800);
            }
            if arg.starts_with("look") {
                // наборы значков и курсоров этой машины (как их соберёт нить), на образце — с прокруткой к ним
                let (ramp, pixel, tint) = (st.t.icon_ramp(), st.set.icon_pixel, st.set.icon_tint);
                st.sets = Some(crate::iconsets::build(ramp, pixel, tint));
                st.sets_note = crate::tf!("поставлено: {}", "installed: {}", "instalado: {}", "Bibata-Modern-Ice");
            }
            if arg == "look-frames" {
                // the icon-frames section at the end of the look page: the global button and the two grids
                st.stab = "look";
                st.set.icon_frame_apps.insert("files".into(), "off".into());
                st.set.icon_frame_apps.insert("bar".into(), "on".into());
                st.set.icon_frame_kinds.insert("error".into(), "on".into());
                st.sscroll = (780, "look");
                st.sscroll_h.set(2400);
            }
            if arg == "look-sets" {
                st.stab = "look";
                st.sscroll = (330, "look");
                st.sscroll_h.set(1000);
            }
            if arg == "system-scroll" {
                // вкладка пролистана: шапка и полоса прокрутки на месте, зоны под шапкой обрезаны
                st.stab = "system";
                st.sscroll = (90, "system");
                st.sscroll_h.set(900);
            }
            if let Some(k) = arg.strip_prefix("login") {
                // образец: стоит и вошли / не поднялся / не установлен
                st.stab = "login";
                st.login_probe = crate::login::Probe {
                    installed: k != "-none",
                    look: k != "-none",
                    dm: Some(k != "-none"),
                    last: match k {
                        "-fail" => "2026-11-07 10:58:27 text it did not come up 2 times in a row".into(),
                        "-none" => String::new(),
                        _ => "2026-11-07 10:59:43 ok 412".into(),
                    },
                };
            }
            // страница «изменённое»: несколько отличий от заводского
            if arg == "changed-some" {
                st.stab = "changed";
                st.set.bar_pills = true;
                st.set.accent = "#c82828".into();
                st.set.dnd = true;
                st.set.notif_max = 5;
            }
            if arg.starts_with("updates") {
                // образец, а не то, что стоит на этой машине
                st.stab = "updates";
                st.upd = crate::update::Upd::mock(if matches!(arg, "updates-failed" | "updates-never" | "updates-stale") { "updates" } else { arg });
                // новая страница (updpage.rs): «updates» — всё свежее; «updates-software» — система, приложения, защита;
                // остальные образцы — про выпуски самого Neri: «дополнительно» раскрыто и страница прокручена к нему
                use neri_updates::model::{summarize, Group, Item, Kind, UpdState};
                let it = |g: Group, n: &str, v: &str, k: Kind| Item { group: g, name: n.into(), version: v.into(), kind: k, from: "updates".into(), id: String::new() };
                let items = if arg == "updates-software" {
                    vec![it(Group::System, "kernel-core", "7.9.0", Kind::Normal), it(Group::System, "firefox", "151.0", Kind::Security), it(Group::System, "mesa-dri-drivers", "26.1", Kind::Bugfix), it(Group::System, "libtsm", "4.8.1", Kind::Normal), it(Group::Apps, "Discord", "0.0.90", Kind::Normal), it(Group::Apps, "Android Studio", "2026.2", Kind::Normal)]
                } else {
                    vec![]
                };
                let summary = summarize(&items);
                st.ups = crate::updpage::Ups { state: Some(UpdState { checked: neri_px::time::unix_now() - 600, summary, items, ..Default::default() }), ..Default::default() };
                // the earlier targets left a scrolled page behind: these three show the top
                if matches!(arg, "updates-failed" | "updates-never" | "updates-stale") {
                    st.sscroll = (0, "updates");
                }
                if arg == "updates-software" {
                    st.ups.open = Some(Group::System);
                } else if arg == "updates-failed" {
                    // K-10: the check failed and nothing is known to wait: never «всё обновлено»
                    st.ups.state = Some(UpdState { checked: neri_px::time::unix_now() - 2 * 86400, error: Some("no network: the update servers could not be reached".into()), ..Default::default() });
                } else if arg == "updates-never" {
                    st.ups.state = None;
                } else if arg == "updates-stale" {
                    st.ups.state = Some(UpdState { checked: neri_px::time::unix_now() - 9 * 86400, ..Default::default() });
                } else if arg == "updates-installing" {
                    // an update is running: the three buttons are off and the bar shows how far it is
                    st.ups.applying = true;
                    st.ups.progress = Some((42, "apps".to_string()));
                } else if arg == "updates-prepared" || arg == "updates-scheduled" {
                    // UPD шаг 4: скачано и ждёт перезапуска / уже поставлено на перезапуск
                    let items = vec![it(Group::System, "kernel-core", "7.9.0", Kind::Normal), it(Group::System, "firefox", "151.0", Kind::Security)];
                    st.ups.state = Some(UpdState { checked: neri_px::time::unix_now() - 60, summary: summarize(&items), items, prepared: true, scheduled: arg == "updates-scheduled", ..Default::default() });
                } else if arg != "updates" && !arg.starts_with("updates-main") {
                    st.ups.advanced = true;
                    st.sscroll = (230, "updates");
                }
            }
            if let Some(k) = arg.strip_prefix("keys-") {
                // запись сочетания в разгаре; свои команды с одной записью
                st.stab = "keys";
                // targets share one process: nothing from the previous picture stays
                st.keys.capture = None;
                st.keys.note.clear();
                // every picture starts from settled chips (the easing state is per process)
                crate::keysanim::reset();
                crate::keysanim::still();
                if k == "app" || k == "applied" {
                    // a new shortcut for an application: the recorder is open on it, or the key was just given
                    st.keys.cat = "custom";
                    st.set.custom_binds = vec![
                        crate::keys::Custom { key: "Mod+Shift+B".into(), cmd: "kitty -e btop".into(), ..Default::default() },
                        crate::keys::Custom { key: if k == "app" { String::new() } else { "Mod+E".into() }, cmd: "Dolphin".into(), app: "org.kde.dolphin".into(), ..Default::default() },
                    ];
                    if k == "app" {
                        st.keys.capture = Some("custom:1".into());
                    } else {
                        st.keys.note = crate::tf!("{} теперь запускает: {}", "{} now opens: {}", "{} agora abre: {}", "Super+E", "Dolphin");
                    }
                } else if k == "rec" {
                    st.keys.capture = Some("launcher".into());
                } else if k == "layout" {
                    st.keys.cat = "layout";
                } else if k == "tree" {
                    // the grouped view: most groups folded, a custom command and an application that is not installed
                    st.keys.cat = "tree";
                    st.keys.folded = vec!["shell", "windows", "focus", "move", "ws", "dock", "shots", "media"];
                    st.set.custom_binds = vec![
                        crate::keys::Custom { key: "Mod+Shift+B".into(), name: "System monitor".into(), cmd: "kitty -e btop".into(), ..Default::default() },
                        crate::keys::Custom { key: "Mod+Alt+G".into(), cmd: "Gone App".into(), app: "gone.app.desktop".into(), ..Default::default() },
                    ];
                } else {
                    st.keys.cat = "custom";
                    st.set.custom_binds = vec![crate::keys::Custom { key: "Mod+Shift+B".into(), cmd: "kitty -e btop".into(), ..Default::default() }];
                    st.keys.new_key = "Mod+Alt+M".into();
                }
            }
            crate::settings::SIZE
        }
        "welcome" => {
            st.modal = Some(Modal::Settings);
            crate::welcome::mock(st, arg);
            crate::settings::SIZE
        }
        "clip" => {
            st.modal = Some(Modal::Clipboard);
            crate::clipui::mock(st, arg);
            crate::clipui::size(&st.set)
        }
        "games" => {
            st.modal = Some(Modal::Games);
            crate::gamehub::mock(st, arg);
            crate::gamehub::SIZE
        }
        "launcher" => {
            st.modal = Some(Modal::Launcher);
            st.keys.pick_app = false;
            st.launcher.pick = false;
            st.launcher.actions_of = None;
            st.launcher.open(&st.apps, &st.niri.wins);
            if arg == "list" || arg == "list-search" {
                // "the list": the button on the bar and the dock, every application A-Z (and a search typed into it)
                st.launcher.pick = true;
                st.launcher.list = true;
                st.launcher.field.clear();
                if arg == "list-search" {
                    st.launcher.field.set("fi");
                }
                st.launcher.refresh(&st.apps, &st.niri.wins);
            }
            if let Some(step) = arg.strip_prefix("pick") {
                // "add an application" in the shortcuts page: the list of applications, its second step and an empty search
                st.keys.pick_app = true;
                st.launcher.pick = true;
                st.launcher.actions_of = None;
                st.launcher.field.clear();
                if step == "-actions" {
                    st.apps[1].actions = vec![("New window".into(), "firefox --new-window".into()), ("New private window".into(), "firefox --private-window".into())];
                } else if step == "-none" {
                    st.launcher.field.set("zzzq");
                }
                st.launcher.refresh(&st.apps, &st.niri.wins);
                if step == "-actions" {
                    let i = st.launcher.items.iter().position(|x| matches!(x.kind, crate::launcher::Kind::App(1))).unwrap_or(0);
                    st.launcher.show_pick_actions(i, &st.apps);
                }
            }
            // launcher:calc, :find (окна и настройки), :cmd, :all (Ctrl+A)
            let q = match arg {
                "calc" => "2+2*3",
                "find" => "vrr",
                "win" => "wiki",
                "cmd" => "> btop",
                "emoji" => ":fish",
                "setting" => "?caffeine",
                "all" => "firefox",
                "search" => "cargo rel",
                "groups" | "grow" => "fi",
                "r0" => "",
                "r1" | "r5" | "r10" => "fi",
                _ => "",
            };
            if !q.is_empty() {
                st.launcher.field.set(q);
                if arg == "all" {
                    st.launcher.field.select_all();
                }
                st.launcher.refresh(&st.apps, &st.niri.wins);
                // картинки «сколько результатов — такое окно»: первые N строк того же ответа
                if let Some(n) = arg.strip_prefix('r').and_then(|n| n.parse::<usize>().ok()) {
                    st.launcher.items.truncate(n);
                    st.launcher.heads.retain(|h| h.0 < n);
                }
            }
            // `launcher:orbit-grow`: typed "fi" a moment ago, the window on its way from the bar alone to the ten results (NERI_SHOT_REVEAL=open:MS)
            if arg == "grow" {
                let ms = std::env::var("NERI_SHOT_REVEAL").ok().and_then(|v| v.split_once(':').and_then(|x| x.1.parse::<u64>().ok())).unwrap_or(100);
                let g = crate::search::geom::Geo::of(&st.set);
                st.launcher.h_tw.set((g.box_h(0) as f32, g.box_h(st.launcher.items.len()) as f32, Some(Instant::now() - std::time::Duration::from_millis(ms))));
            }
            crate::launcher::size(&st.set, st.launcher.pick)
        }
        "reply" => {
            st.modal = Some(Modal::Reply);
            st.reply = crate::reply::Reply { id: 1, app: "Telegram".into(), summary: "Ann: are we still on for tonight?".into(), field: Default::default() };
            st.reply.field.set("yes, at 8");
            crate::reply::size(&st.set)
        }
        "power" | "power-armed" => {
            // DH13: «выключить» нажато один раз — кнопка просит нажать ещё раз
            st.power_arm = (kind == "power-armed").then(|| ("poweroff".to_string(), Instant::now()));
            st.modal = Some(Modal::Power);
            crate::power::size(&st.set)
        }
        "displays" => {
            st.modal = Some(Modal::Displays);
            st.dm = crate::displaymode::mock();
            // one screen only: the second-screen state; mirror ready: the plain key hint
            if arg == "single" {
                st.dm.outs.truncate(1);
                st.dm.now = Some(crate::displays::DMode::Pc);
                st.dm.cur = 0;
            }
            if arg == "ready" {
                st.dm.mirror_ok = true;
            }
            crate::displaymode::size(&st.set)
        }
        "gallery-window" => {
            st.modal = Some(Modal::Gallery);
            crate::gallery::SIZE
        }
        "colour" => {
            st.modal = Some(Modal::Colour);
            *st.cpick.borrow_mut() = Some(crate::colourset::mock_edit(crate::colourwin::KEY, if arg == "low" { [0x3a, 0x3d, 0x48] } else { [0x4a, 0x9e, 0xff] }, arg == "oklch"));
            crate::colourwin::SIZE
        }
        "eyedrop" => {
            // a synthetic screen: a colour ramp with a window on it; the loupe is drawn over it at a fixed point
            let (w, h) = (1280, 720);
            let px = (0..w * h).map(|i| {
                let (x, y) = (i % w, i / w);
                let (r, g, b) = if (300..900).contains(&x) && (200..500).contains(&y) { (36, 40, 52) } else { ((x * 255 / w) as u32, (y * 255 / h) as u32, 120) };
                0xff00_0000 | r << 16 | g << 8 | b
            }).collect();
            st.eye = Some(crate::eyedrop::Eye { img: crate::gfx::Img { w, h, px }, scale: 1.0, keyed: Some((894, 496)), seen: None });
            (w, h)
        }
        "cheat" => {
            st.modal = Some(Modal::Cheat);
            // nothing matches: the shared empty state
            if arg == "none" {
                st.cheat.field.set("zzzzqq");
            } else {
                st.cheat.field.clear();
            }
            crate::cheat::size(&st.set)
        }
        "wall-transition" => {
            // DH2: на середине перехода — клетки прежних обоев (тёмные полосы) ещё не растаяли поверх новых (полосы акцента)
            let (w, h) = (960, 540);
            let img = |a: u32, b: u32| crate::gfx::Img { w, h, px: (0..w * h).map(|i| if (i / w / 60) % 2 == 0 { 0xff000000 | a } else { 0xff000000 | b }).collect() };
            let t = st.t;
            st.wall = Some(std::rc::Rc::new(img(t.red.0 & 0xffffff, t.ember.0 & 0xffffff)));
            st.wall_prev = Some(std::rc::Rc::new(img(t.bg.0 & 0xffffff, t.panel.0 & 0xffffff)));
            st.wall_changed = Instant::now() - std::time::Duration::from_millis(if crate::orbitkit::on(st) { 140 } else { 350 });
            st.set.wall_kanji = false;
            (w, h)
        }
        "walls" | "walls-accent" | "walls-1080" | "walls-skipped" | "walls-roles" => {
            st.modal = Some(Modal::Walls);
            if kind == "walls-accent" || kind == "walls-1080" || kind == "walls-roles" {
                st.set.wall_accent = true;
            }
            crate::walls::mock(st);
            if kind == "walls-roles" {
                crate::wallroles::mock(st);
            }
            // the pictures of the cards after the third are still being made: the Orbit skeletons
            if arg == "loading" {
                st.walls.thumbs.retain(|i, _| *i <= 3);
            }
            // the card of a picture the shell cannot read, in front
            if arg == "unreadable" {
                st.walls.cur = 7;
                st.walls.top = 4;
            }
            // the deck states of the kit: the folder is being read, nothing in it, no match for the search, no favourites yet
            if matches!(arg, "reading" | "empty" | "search" | "favs") {
                let first: Vec<std::path::PathBuf> = if arg == "reading" { vec![] } else { st.walls.tiles.iter().take(1).cloned().collect() };
                st.walls.tiles = first.into();
                st.walls.thumbs.retain(|i, _| *i == 0);
                st.walls.pals.retain(|i, _| *i == 0);
                st.walls.cur = 0;
                st.walls.top = 0;
                if arg == "search" {
                    st.walls.query = "zzzqq".into();
                }
                st.walls.favs_only = arg == "favs";
            }
            // K-11: a folder of 620 pictures with 7 in formats the shell does not read: the header says what is not in the deck and why
            if kind == "walls-skipped" {
                st.walls.more = 120;
                st.walls.skipped = 7;
            }
            if kind == "walls-1080" {
                (1920, 1080)
            } else {
                crate::walls::SIZE
            }
        }
        "popup" => {
            // как у бара: бар с пиксельным стилем — панель сети рисуется тем же стилем
            if arg == "net-bar" {
                st.set.bar_panel = "pixel".into();
                st.set.bar_alpha = 0.7;
            }
            // история по программам: у Mail три уведомления (группа раскрыта), у Chat два (свёрнута), у Steam одно
            if arg == "cal-groups" || arg.starts_with("notifs") {
                st.notifs.history.clear();
                for (i, (app, sum)) in [("Mail", "Weekly report"), ("Chat", "Anna: see you at 7"), ("Mail", "Invoice 1042"), ("Steam", "Download complete"), ("Chat", "Omar: ok"), ("Mail", "Meeting moved")].into_iter().enumerate() {
                    let mut n = mock_note();
                    n.id = i as u32 + 1;
                    n.app = app.into();
                    n.summary = sum.into();
                    n.body = String::new();
                    st.notifs.history.push(n);
                }
                st.notif_open = Some("mail".into());
                if let Some(id) = gone {
                    st.notifs.history.retain(|n| n.id != id);
                    crate::listfx::vanish_now(id as u64);
                }
            }
            if arg == "profile" {
                st.prof = crate::profile::Prof { present: true, active: "performance".into(), list: vec!["power-saver".into(), "balanced".into(), "performance".into()], degraded: String::new() };
            }
            if arg == "net" || arg == "wifi" || arg == "net-bar" || arg == "wifi-orbits" {
                mock_net(st, arg == "wifi" || arg == "wifi-orbits");
            }
            st.pop_orbits = arg == "bt-orbits" || arg == "wifi-orbits";
            if arg == "bt" || arg == "bt-orbits" {
                mock_bt(st);
            }
            if arg == "privacy" {
                mock_privacy(st);
            }
            if arg.starts_with("control") {
                mock_net(st, true);
                mock_bt(st);
                st.audio.volume = 0.62;
                st.audio.ready = true;
                st.bright = Some(0.4);
                st.set.dnd = true;
                if arg == "control-failed" {
                    // Y4: Bluetooth нажали 6 с назад, а он так и не включился
                    st.tile_pending = Some(("bt", !st.bt.powered, Instant::now() - std::time::Duration::from_secs(6)));
                }
            }
            if arg == "sound" {
                mock_audio(st);
            }
            if arg.starts_with("media") || arg == "sound" || arg == "control-media" {
                // играет: эквалайзер виден; за миг снимка позиция не сдвинется (во всплывашке звука
                // плеер виден, только когда модуля media в баре нет: --defaults)
                let at = std::time::Instant::now();
                st.media = crate::media::MediaState { inst: "mpv".into(), player: "mpv".into(), status: "Playing".into(), artist: "Ash Field".into(), title: "Pixel Rain".into(), art: String::new(), length: 245.0, pos: 83.0, at, played: Some(at), shuffle: Some(false), looping: "Playlist".into() };
                // второй плеер на паузе: в шапке всплывашки — переключатель «mpv 1/2» (#24)
                let other = crate::media::MediaState { inst: "spotify".into(), player: "spotify".into(), status: "Paused".into(), title: "Dust".into(), ..Default::default() };
                st.players = vec![st.media.clone(), other];
                st.viz = (0..32).map(|i| ((i * 7 % 11) as f32 / 11.0) * 0.8 + 0.1).collect();
            }
            // виды всплывашки музыки (#13): без эквалайзера, с текстом (с метками, простым), коротко, текста нет
            if arg.starts_with("weather") {
                mock_weather(st, arg != "weather-none");
            }
            let arg = if arg.starts_with("weather") { "weather" } else if arg == "cal-groups" { "cal" } else { arg };
            if let Some(v) = arg.strip_prefix("media-") {
                st.set.media_viz = if v == "flat" { "off" } else { "bars" }.into();
                st.set.media_view = match v {
                    "plain" => "lyrics",
                    "none" => "both",
                    "flat" => "cover",
                    v => v,
                }
                .into();
                let text = if v == "plain" { MOCK_LYRICS.lines().map(|l| l.get(10..).unwrap_or("")).collect::<Vec<_>>().join("\n") } else { MOCK_LYRICS.to_string() };
                let (lines, synced) = crate::lyrics::parse(if v == "none" { "" } else { &text });
                st.lyrics = crate::lyrics::Lyrics { key: crate::lyrics::key(&st.media), lines, synced, done: true, shown: None };
            }
            let arg = if arg.starts_with("media") { "media" } else if arg.starts_with("control") { "control" } else { arg };
            let k = crate::popups::KINDS.iter().copied().find(|k| *k == arg).unwrap_or(if arg.starts_with("notifs") { "notifs" } else if arg == "wifi" || arg == "net-bar" || arg == "wifi-orbits" { "net" } else if arg == "bt-orbits" { "bt" } else { "cal" });
            st.popup = Some(Popup { kind: k, at: (String::new(), 0, 0), tb: false });
            crate::popups::size(k, st)
        }
        "tip" => {
            let key: &'static str = match arg {
                "night" => {
                    st.set.night = true;
                    "night"
                }
                "battery" => {
                    st.sys.bat = Some(crate::sys::Bat { watts: Some(11.8), health: Some(84), pct: 64, charging: false, plugged: false, mins: Some(215) });
                    "battery"
                }
                "profile" => {
                    st.prof = crate::profile::Prof { present: true, active: "balanced".into(), list: vec!["power-saver".into(), "balanced".into(), "performance".into()], degraded: String::new() };
                    "profile"
                }
                "net" => {
                    st.sys.online = true;
                    st.sys.wifi = true;
                    st.sys.ip = "192.168.1.24".into();
                    st.sys.rx = 1_250_000.0;
                    st.sys.tx = 84_000.0;
                    st.net.active = vec![("Home 5G".into(), "wifi".into(), "wlan0".into())];
                    "net"
                }
                "bt" => {
                    mock_bt(st);
                    "bt"
                }
                "vol" => {
                    st.audio.ready = true;
                    st.audio.volume = 0.62;
                    st.audio.sink = "speakers".into();
                    st.audio.sinks = vec![crate::audio::Dev { name: "speakers".into(), desc: "Built-in Audio Analog Stereo".into(), ..Default::default() }];
                    "vol"
                }
                "kb" => {
                    st.niri.kb_names = vec!["English (US)".into(), "Arabic".into()];
                    st.niri.kb_idx = 1;
                    "kb"
                }
                "clock" => {
                    st.set.hijri = true;
                    "clock"
                }
                "privacy" => {
                    st.mic = vec!["Firefox".into()];
                    st.camera = vec!["Zoom".into()];
                    "privacy"
                }
                _ => {
                    st.caffeine.on = true;
                    st.caffeine.until = Some(std::time::Instant::now() + std::time::Duration::from_secs(80 * 60 - 5));
                    "caffeine"
                }
            };
            let lines = crate::tips::text(st, key).unwrap_or_default();
            let size = crate::tips::measure(&mut res.fonts, &lines);
            st.tip = Some(crate::tips::Tip { key, lines, out: String::new(), at: (0, 0), since: std::time::Instant::now(), shown: true });
            size
        }
        "menu" if arg == "snooze" => {
            use crate::menu::{MAct, MItem};
            let items = vec![
                MItem::new(crate::i18n::tr("на 10 минут"), "clock", MAct::Snooze(1, 600)),
                MItem::new(crate::i18n::tr("на 30 минут"), "clock", MAct::Snooze(1, 1800)),
                MItem::new(crate::i18n::tr("на час"), "clock", MAct::Snooze(1, 3600)),
                MItem::new(crate::i18n::tr("на 3 часа"), "clock", MAct::Snooze(1, 10800)),
                MItem::new(crate::i18n::tr("до завтра, 9:00"), "cal", MAct::Snooze(1, 7200)),
            ];
            st.menu = Some(crate::menu::MenuState::new("", 0, 0, crate::i18n::tr("отложить"), items));
            crate::menu::size(st.menu.as_ref().unwrap(), &mut res.fonts, crate::popkit::on(st))
        }
        "menu" => {
            let w = Widget::new(900, "graph");
            st.menu = Some(crate::menu::MenuState::new("", 0, 0, &crate::tf!("виджет: {}", "widget: {}", "widget: {}", crate::i18n::tr("график")), crate::widgets::widget_menu(&w)));
            crate::menu::size(st.menu.as_ref().unwrap(), &mut res.fonts, crate::popkit::on(st))
        }
        "widget" => {
            st.set.widgets.retain(|w| w.id != 900);
            // погода и скрипт (#6): размер и «нет данных» — суффиксом (weather-s, script-none)
            let (k, var) = arg.split_once('-').unwrap_or((arg, ""));
            mock_weather(st, var != "none");
            if k == "bt" {
                mock_bt(st);
            }
            if k == "battery" {
                st.sys.bat = Some(crate::sys::Bat { pct: 64, charging: false, plugged: false, mins: Some(205), watts: Some(11.8), health: Some(84) });
            }
            if matches!(k, "vitals" | "sky") {
                st.sys.cpu = 0.34;
                st.sys.mem = 0.68;
                st.sys.temp = 82.0;
                st.sys.disk = 0.41;
            }
            let mut w = Widget { on: true, ..Widget::new(900, k) };
            if matches!(var, "s" | "m" | "l" | "sf" | "mf" | "lf" | "f") {
                if let Some(z) = var.get(..1).filter(|z| matches!(*z, "s" | "m" | "l")) {
                    w.size = z.into();
                }
                if var.ends_with('f') {
                    w.frame = true;
                }
            }
            // рифовый вид (#14): подложка с линией воды и пузырьками
            if var == "reef" || var == "reefbare" || var == "tide" {
                st.set.widget_look = if var == "tide" { "tide" } else { "reef" }.into();
                // reefbare: без подложки пузырьки остаются
                w.frame = var != "reefbare";
                w.size = if k == "clock" { "m".into() } else { "s".into() };
                w.date = true;
                if k == "graph" {
                    w.style = "wave".into();
                }
            }
            // дизайны часов (clockdesign.rs): clock-washi, clock-washi-s, clock-editorial-l …
            if k == "clock" {
                let (dv, zv) = var.split_once('-').unwrap_or((var, ""));
                if matches!(dv, "washi" | "editorial" | "koku") {
                    w.design = dv.into();
                    // у «двойного часа» подложки нет, как на образце; clock-koku-framed — с подложкой
                    if dv == "koku" {
                        w.frame = zv == "framed";
                        // высокая карточка, как при добавлении из галереи; -wide — широкая низкая, -sq — квадрат
                        (w.cw, w.ch) = match zv { "wide" => (360, 120), "sq" => (200, 200), _ => (168, 250) };
                    }
                    w.size = if matches!(zv, "s" | "l") { zv.into() } else { "m".into() };
                    w.date = true;
                    w.seconds = true;
                }
            }
            // музыка: ничего не играет (раньше этого состояния в эталонах не было)
            if k == "media" && var == "idle" {
                st.media.title.clear();
                st.media.artist.clear();
            }
            // music: a track is playing (the card with art, buttons and the position bar)
            if k == "media" && var.contains("play") {
                st.media.title = "Midnight City".into();
                st.media.artist = "M83".into();
                st.media.status = "Playing".into();
                st.media.length = 243.0;
                st.media.pos = 96.0;
            }
            if k == "year" {
                crate::yearbar::set_mock(Some((2026, 12, 9)));
                if var.contains("washi") {
                    w.design = "washi".into();
                }
                if var.ends_with("-s") {
                    w.size = "s".into();
                } else if var.ends_with("-l") {
                    w.size = "l".into();
                }
            }
            if k == "note" {
                let text = if var.contains("empty") { "" } else if var.contains("long") { "Buy milk and bread\n\nCall the bank about the card before Friday, then send the signed forms to the office and ask about the room for the second week of January.\nBook the dentist\nWater the plants\nWrite the report summary and send it\nBack up the photos" } else { "Buy milk and bread\nCall the bank before Friday\nBook the dentist" };
                crate::note::set_mock(Some(text.to_string()));
                if var.contains("sticky") {
                    w.design = "sticky".into();
                }
                if var.ends_with("-s") {
                    w.size = "s".into();
                } else if var.ends_with("-l") {
                    w.size = "l".into();
                }
            }
            // any design of the kind by its id in the suffix: widget:vitals-rings-l, widget:clock-hud-s
            if let Some(d) = crate::widgetkind::get(k).and_then(|kd| var.split('-').find(|p| !p.is_empty() && crate::widgetchrome::designs_of(kd).iter().any(|x| x.0 == *p))) {
                w.design = d.into();
                if let Some(z) = var.split('-').find(|p| matches!(*p, "s" | "m" | "l")) {
                    w.size = z.into();
                }
            }
            // -bare: the widget with its plate off (the forced-plate test, shell/tests/bare_widgets.rs)
            if var.ends_with("bare") && var != "reefbare" {
                w.frame = false;
            }
            if var == "serif" {
                w.font = "Liberation Serif".into();
            }
            if var == "custom" {
                // свой размер карточки: широкий и низкий
                (w.cw, w.ch) = (320, 96);
            }
            // custom-ШИРИНАxВЫСОТА: любой прямоугольник (проверка, как виджеты подстраиваются под ручки размера)
            if let Some(dim) = var.find("custom-").map(|i| &var[i + 7..]) {
                if let Some((a, b)) = dim.split_once('x') {
                    if let (Ok(a), Ok(b)) = (a.parse::<i32>(), b.parse::<i32>()) {
                        (w.cw, w.ch) = (a, b);
                    }
                }
            }
            if k == "countdown" {
                // сегодня 2026-12-09; события: Новый год (23 дня), 14 марта, 4 июля; -today — событие сегодня; -empty — без своих дат
                let d = |y, m, dd| crate::widgets::days_from_civil(y, m, dd);
                let today = d(2026, 12, 9);
                let mut ev = vec![
                    crate::countdown::Event { day: d(2027, 1, 1), label: "2027-01-01".into() },
                    crate::countdown::Event { day: d(2027, 3, 14), label: "Pi day".into() },
                    crate::countdown::Event { day: d(2027, 7, 4), label: "Trip".into() },
                ];
                if var.contains("today") {
                    ev.insert(0, crate::countdown::Event { day: today, label: "Release".into() });
                }
                if var.contains("empty") {
                    ev.clear();
                }
                crate::countdown::set_mock(Some((today, 2026, ev)));
                if var.contains("washi") {
                    w.design = "washi".into();
                }
                if var.ends_with("-s") {
                    w.size = "s".into();
                } else if var.ends_with("-l") {
                    w.size = "l".into();
                }
            }
            if k == "moon" {
                // возраст задан: 9.2 — растущая, full — полная, wane — убывающая
                crate::moon::set_mock_age(Some(if var.contains("full") { 14.77 } else if var.contains("wane") { 21.0 } else { 9.2 }));
                if var.contains("washi") {
                    w.design = "washi".into();
                }
                if var.ends_with("-s") {
                    w.size = "s".into();
                } else if var.ends_with("-l") {
                    w.size = "l".into();
                }
            }
            if k == "quote" {
                // день фиксирован: 0 — самая короткая цитата, 9 — самая длинная (-long)
                crate::quotes::set_mock_day(Some(if var.contains("long") { 9 } else { 0 }));
                let var = var.replace("long-", "").replace("-long", "").replace("long", "");
                let var = var.as_str();
                let (dv, zv) = var.split_once('-').unwrap_or((var, ""));
                if matches!(dv, "washi" | "editorial") {
                    w.design = dv.into();
                }
                if matches!(zv, "s" | "l") {
                    w.size = zv.into();
                } else if matches!(dv, "s" | "l") {
                    w.size = dv.into();
                }
            }
            if k == "cal" && var.starts_with("washi") {
                w.design = "washi".into();
                w.size = match var { "washi-s" => "s", "washi-l" => "l", _ => "m" }.into();
            }
            if k == "script" {
                w.source = if var == "none" { String::new() } else { "btc".into() };
                st.plugins.shown.insert("x:btc".into(), crate::plugins::Plug { text: "BTC 68 420 $\n+2.4 % today\nhigh 69 010 $".into(), icon: "chart".into(), color: "ok".into(), click: String::new() });
            }
            let s = crate::widgets::size_of(&w);
            st.set.widgets.push(w);
            s
        }
        "notif" if arg != "shot" => {
            (st.notifs.leaving, st.notifs.more, st.notifs.leave_s) = (Vec::new(), false, 0.0);
            (st.notifs.replying, st.notifs.reply_focus) = (None, false);
            st.reply.field.wipe();
            st.set.island = arg.starts_with("island");
            // `island-hNN`: the hanging card of a bar NN px high (the card width and the fillets follow the bar)
            if let Some(h) = arg.strip_prefix("island-h").and_then(|v| v.parse::<i32>().ok()) {
                st.set.bar_height = h;
                st.set.notif_style = "card".into();
                st.notifs.history.clear();
                st.notifs.popups.clear();
                let mut n = mock_note();
                n.app = "mail".into();
                n.summary = "Weekly report is ready".into();
                n.body = "Seven days of numbers are in the shared folder.".into();
                n.actions = vec![("open".into(), "open".into()), ("later".into(), "later".into())];
                st.notifs.history.push(n);
                st.notifs.popups.push(1);
            }
            if st.notifs.history.is_empty() {
                st.notifs.history.push(mock_note());
                st.notifs.popups.push(1);
            }
            // the reply field open inside a toast card: empty with the keyboard on it, and with text typed
            if arg.starts_with("reply") {
                st.notifs.history.clear();
                st.notifs.popups.clear();
                let mut n = mock_note();
                (n.app, n.summary, n.body) = ("Chat".into(), "Rina: are you coming tonight?".into(), "We keep a table by the window.".into());
                n.actions = vec![("inline-reply".into(), "reply".into()), ("mute".into(), "mute".into())];
                st.notifs.history.push(n);
                st.notifs.popups.push(1);
                st.notifs.replying = Some(1);
                st.notifs.reply_focus = true;
                st.reply.field.set(if arg == "reply-typed" { "Yes, see you at eight" } else { "" });
            }
            // много длинных кнопок: переносятся в несколько строк и не выходят за карточку
            if arg == "actions" {
                st.notifs.history.clear();
                st.notifs.popups.clear();
                let mut n = mock_note();
                n.app = "Mail".into();
                n.summary = "Invitation: quarterly planning".into();
                n.body = "Thursday 14:00, room 4".into();
                n.actions = vec![("a".into(), "accept invitation".into()), ("b".into(), "decline invitation".into()), ("c".into(), "propose another time".into()), ("d".into(), "open the calendar".into()), ("e".into(), "an extremely long label that is wider than the whole card for sure".into())];
                st.notifs.history.push(n);
                st.notifs.popups.push(1);
            }
            // ход дела: «value» в подсказке — полоса и число на карточке
            if arg == "progress" {
                st.notifs.history.clear();
                st.notifs.popups.clear();
                let mut n = mock_note();
                n.app = "Files".into();
                n.summary = "Copying 128 files".into();
                n.body = "to /run/media/usb".into();
                n.progress = Some(64);
                st.notifs.history.push(n);
                st.notifs.popups.push(1);
            }
            // остров: рядом короткая, длинная с кнопками и картинкой — как ведут себя разные размеры
            if arg == "island-mix" {
                let mut short = mock_note();
                short.id = 2;
                short.app = "neri".into();
                short.summary = "Plugged in".into();
                short.body = String::new();
                short.count = 3;
                let mut big = mock_note();
                big.id = 3;
                big.app = "mail".into();
                big.summary = "Weekly report is ready for review".into();
                big.body = "The numbers for the last seven days are in the shared folder, please look at them before the meeting on Thursday.".into();
                big.actions = vec![("open".into(), "open".into()), ("later".into(), "later".into())];
                let img = image::RgbaImage::from_fn(160, 90, |x, y| image::Rgba([(x * 255 / 160) as u8, 90, (y * 255 / 90) as u8, 255]));
                big.image = Some(std::rc::Rc::new(crate::icons::fit_in(img, crate::notif::IMG_W, crate::notif::IMG_H)));
                st.notifs.history.extend([short, big]);
                st.notifs.popups.extend([2, 3]);
            }
            // a long stack: five cards, the newest three in full and the rest folded under a chip ("stack-more": unfolded)
            if arg.starts_with("stack") {
                st.notifs.history.clear();
                st.notifs.popups.clear();
                for (i, (app, sum, body)) in [("Mail", "Weekly report is ready", "Seven days of numbers are in the shared folder."), ("Chat", "Rina: are you coming tonight?", ""), ("Files", "Copying finished", "128 files to /run/media/usb"), ("Steam", "Download complete", "Cyberpunk 2077 is ready to play"), ("neri", "Plugged in", "")].into_iter().enumerate() {
                    let mut n = mock_note();
                    n.id = i as u32 + 1;
                    (n.app, n.summary, n.body) = (app.into(), sum.into(), body.into());
                    st.notifs.history.push(n);
                    st.notifs.popups.push(i as u32 + 1);
                }
                st.notifs.more = arg == "stack-more";
            }
            // the motion of a card caught in the middle, in a stack of three: the top one coming in (50 ms old), the middle one going out (30 ms in)
            if arg == "enter" || arg == "exit" {
                st.notifs.history.clear();
                st.notifs.popups.clear();
                for (i, (app, sum, body)) in [("Mail", "Weekly report is ready", "Seven days of numbers are in the shared folder."), ("Chat", "Rina: are you coming tonight?", ""), ("Files", "Copying finished", "128 files to /run/media/usb")].into_iter().enumerate() {
                    let mut n = mock_note();
                    n.id = i as u32 + 1;
                    (n.app, n.summary, n.body) = (app.into(), sum.into(), body.into());
                    st.notifs.history.push(n);
                    st.notifs.popups.push(i as u32 + 1);
                }
                let at = std::time::Instant::now();
                if arg == "enter" {
                    st.notifs.history[0].born = at - std::time::Duration::from_millis(50);
                } else {
                    st.notifs.leave_s = 0.11;
                    st.notifs.leaving.push((2, at - std::time::Duration::from_millis(30)));
                }
            }
            crate::notif::size(st, &mut res.fonts)
        }
        "notif" => {
            // превью скриншота: широкая, высокая и крошечная области
            (st.notifs.leaving, st.notifs.more, st.notifs.leave_s) = (Vec::new(), false, 0.0);
            st.notifs.history.clear();
            st.notifs.popups.clear();
            for (i, (w, h)) in [(1600u32, 300u32), (300, 1000), (40, 30)].into_iter().enumerate() {
                let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x * 255 / w) as u8, 40, (y * 255 / h) as u8, 255]));
                let mut n = mock_note();
                n.id = i as u32 + 1;
                n.app = "neri-screenshot".into();
                n.summary = "скриншот сохранён и скопирован".into();
                n.body = "~/Pictures/Screenshots/shot-1200.png".into();
                n.actions = vec![("default".into(), "открыть".into()), ("folder".into(), "в папке".into())];
                n.image = Some(std::rc::Rc::new(crate::icons::fit_in(img, crate::notif::IMG_W, crate::notif::IMG_H)));
                st.notifs.history.push(n);
                st.notifs.popups.push(i as u32 + 1);
            }
            crate::notif::size(st, &mut res.fonts)
        }
        "grid" => {
            // расстановка виджетов: сетка, горит вертикаль креста, панель сверху
            st.editing = true;
            st.snap_cross = (true, false);
            (1280, 720)
        }
        "osd" => {
            let kind_arg = arg;
            st.osd = Some((match kind_arg { "curtain" => "curtain", "bright" => "bright", "layout" => "layout", _ => "volume" }, Instant::now()));
            st.bright = Some(0.65);
            if arg == "curtain" {
                st.curtain = Some(Default::default());
            }
            (308, 64)
        }
        "curtain" if arg == "badge" => (crate::curtain::badge_w(&mut res.fonts), 34),
        "curtain" => {
            // то, что увидят зрители: кадр — обои, в стиле шторки (как с настоящим экраном)
            let mut c = crate::curtain::Curtain::default();
            if let Some(i) = crate::wall::prepare(&crate::wall::Job::new(&st.set, &st.t, 1280, 720, crate::wall::source(st))).0 {
                c.imgs.insert("shot".into(), std::rc::Rc::new(crate::curtain::cover_of(&i, &st.set.curtain_style, st.set.curtain_cell / 2).unwrap_or(i)));
            }
            st.curtain = Some(c);
            (1280, 720)
        }
        "lock" => {
            st.locked = true;
            // the password check itself could not run (pam.rs): the screen says why, in the colour of a warning
            if arg == "broken" {
                st.lock_status = match crate::pam::Verdict::Broken(crate::tf!("PAM не запустился", "PAM could not start", "o PAM não pôde iniciar")) {
                    crate::pam::Verdict::Broken(m) => format!("{m}\n{}", crate::pam::console_hint()),
                    _ => String::new(),
                };
            }
            (1280, 720)
        }
        // значки программ во всех видах и размерах: как есть, пиксельные, в тонах палитры
        "icons" if arg.starts_with("scales") => (crate::icongallery::SC_W, crate::icongallery::scales_height()),
        "icons" if arg.starts_with("line") => (crate::icongallery::W, crate::icongallery::height()),
        "icons" => (16 + 96 + ICON_APPS.len() as i32 * 56, 16 + 9 * 56),
        // every component in every state (gallery.rs)
        "barsheet" => crate::modchip::sheet_size(arg),
        "gallery" => (crate::gallery::W, crate::gallery::H),
        "states" => crate::statesheet::size(arg),
        "tokens" => (crate::tokgallery::W, crate::tokgallery::H),
        "desk" => {
            st.set.stacking = true;
            st.niri.stacking = true;
            st.set.title_left = arg.contains("left");
            st.set.desk_title_compact = arg.contains("compact");
            if arg.starts_with("taskbar") {
                st.set.desk_taskbar_edge = ["left", "right", "top"].iter().find(|e| arg.starts_with(&format!("taskbar-{e}"))).unwrap_or(&"bottom").to_string();
                st.set.desk_group = if arg.contains("group") { "always" } else { "never" }.into();
                crate::desk::preview::taskbar_setup(st, arg);
            }
            if arg.starts_with("tbhover") {
                crate::desk::tbhover::demo(st);
                dock_ptr = Some((crate::desk::tbhover::W as f64 / 2.0 + 28.0, 28.0 + 8.0 + 32.0 + 16.0));
            } else if arg.starts_with("switcher") {
                dock_ptr = crate::desk::preview::switcher_setup(st, arg);
            } else if arg.starts_with("flyout") {
                st.flyout = Some((1, false));
                dock_ptr = Some(crate::desk::flyout::zone_centre(1, 1, false));
            } else if arg.contains("hover") {
                dock_ptr = Some(crate::desk::preview::close_centre(arg));
            }
            if arg.starts_with("icons") {
                crate::desk::preview::icons_setup(st, arg);
                crate::desk::preview::size(arg)
            } else if arg.starts_with("start") {
                crate::desk::preview::start_setup(st, arg)
            } else {
                crate::desk::preview::size(arg)
            }
        }
        "dock" => {
            st.set.dock_pins = vec!["org.kde.dolphin".into(), "kitty".into(), "firefox".into(), "steam".into()];
            if arg == "badges" {
                // числа и прогресс от программ, увеличенный рост значка
                st.set.dock_badges = true;
                st.set.dock_zoom = 16;
                let e = |count: i64, progress: Option<f64>| crate::launcher_entry::Entry { count, count_visible: count > 0, progress: progress.unwrap_or(0.0), progress_visible: progress.is_some(), urgent: false };
                st.launcher_entries.insert("kitty".into(), e(5, None));
                st.launcher_entries.insert("firefox".into(), e(142, Some(0.6)));
                st.launcher_entries.insert("steam".into(), e(0, Some(0.25)));
            }
            let (w, h) = crate::dock::size(st);
            if arg == "hover" {
                let ms = std::env::var("NERI_SHOT_REVEAL").ok().and_then(|v| v.split_once(':').and_then(|x| x.1.parse::<u64>().ok())).unwrap_or(400);
                st.dock_hov.set((Some(2), None, std::time::Instant::now() - std::time::Duration::from_millis(ms)));
                let p = crate::dock::panel(st, w, h);
                let x = p.x + crate::dock::ROOM + 8 + if st.set.dock_launcher { st.set.dock_size + 12 + 9 } else { 0 } + 2 * (st.set.dock_size + 12) + (st.set.dock_size + 12) / 2;
                dock_ptr = Some((x as f64, p.cy() as f64));
            }
            (w, h)
        }
        _ => (300, 200),
    };
    let sc = SHOT_SCALE.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0;
    let (pw, ph) = crate::gfx::phys(w, h, sc as f64);
    let mut buf = vec![0u32; (pw * ph) as usize];
    // NERI_SHOT_REVEAL=open:120 / close:60 (ms): the OSD or the power menu part-way through its Orbit reveal, for the animation strips
    let reveal = std::env::var("NERI_SHOT_REVEAL").ok().and_then(|v| {
        let (m, ms) = v.split_once(':')?;
        let ms: f32 = ms.parse().ok()?;
        use crate::orbitkit::Rv;
        let rv = match kind {
            "osd" => Rv::Osd,
            "power" | "settings" | "games" => Rv::Power,
            "dock" if arg != "hover" => Rv::Dock,
            "launcher" if arg != "grow" => Rv::Pop,
            "clip" => Rv::Pop,
            "walls" => Rv::Fade,
            _ => return None,
        };
        crate::orbitkit::on(st).then(|| crate::orbitkit::reveal_frame(st, rv, m == "close", ms).0)
    });
    {
        let mut ui = Ui {
            cv: Canvas::scaled(&mut buf, w, h, sc),
            f: &mut res.fonts,
            ic: &mut res.icons,
            t: st.t,
            zones: vec![],
            ptr: if hover_ptr { Some((w as f64 / 2.0, 20.0)) } else { dock_ptr },
            down: false,
            anim: false,
            blink: true,
            tr: crate::i18n::tr,
        };
        // подложка — «рабочий стол»: стекло панелей видно, но снимок непрозрачный
        if !CLEAR.load(std::sync::atomic::Ordering::Relaxed) {
            ui.cv.clear(if st.t.light { C::hex(0xc4bdb8) } else { C::hex(0x2a2626) });
        }
        let st = &*st;
        // как в render.rs: интерфейс зеркалится в языках с письмом справа налево
        ui.cv.mirror = neri_px::i18n::rtl() && !matches!(kind, "widget" | "wall" | "curtain" | "curtain-badge");
        let card;
        {
            use crate::bar::PlateClass::{Glass, Panel, Window};
            let class = match kind {
                "launcher" | "clip" if crate::orbitkit::on(st) => Some(Panel),
                "launcher" | "clip" | "power" | "power-armed" | "cheat" => Some(Window),
                "popup" | "tip" | "menu" | "notif" | "osd" => Some(Panel),
                "settings" | "welcome" | "reply" | "displays" => Some(Glass),
                _ => None,
            };
            card = class.and_then(|c| crate::bar::scrim_for_class(st, &st.t, c));
            if let Some(c) = card {
                crate::bar::lift_ink(&mut ui.t, c);
            }
        }
        // the readability guard: two passes (find the text, then draw one soft card behind each block of it), as render.rs does
        for pass in 0..if card.is_some() { 2 } else { 1 } {
            if let Some(c) = card {
                if pass == 0 {
                    ui.cv.collect = Some(vec![]);
                } else {
                    ui.cv.clear(if CLEAR.load(std::sync::atomic::Ordering::Relaxed) { C(0) } else if st.t.light { C::hex(0xc4bdb8) } else { C::hex(0x2a2626) });
                    ui.cv.paint_cards(c);
                    ui.zones.clear();
                    let _ = Ui::take_tips();
                }
            }
        if let Some(f) = reveal {
            ui.cv.opacity = f.alpha;
            ui.cv.oy = f.dy.round() as i32;
        }
        match kind {
            "bar" => {
                // боковой — столбец уже обоев: под ним просто стол, без кандзи обоев
                if !crate::bar::vert(&st.set) {
                    crate::wall::draw(&mut ui, st, w, h);
                    // the wallpaper's own lettering is not part of the bar: the checks should not read it
                    let _ = neri_px::gfx::take_text();
                }
                neri_px::gfx::text_layer();
                if let Some((_, _, sz)) = hang_pic(st, ui.f) {
                    // the card where the shell puts its surface: centred under (over) the bar, flush on it
                    let (top, side, sh) = crate::bar::geo(&st.set, w);
                    let low = crate::bar::low(&st.set);
                    ui.cv.ox = side;
                    ui.cv.oy = if low { (h - top - sh).max(0) } else { top };
                    crate::bar::draw(&mut ui, st, "", w - 2 * side, sh);
                    let (m, _, th) = (top, side, sh);
                    let _ = th;
                    let br = crate::gfx::R::new(side, m, w - 2 * side - if crate::bar::shape(&st.set).is_empty() { sh - crate::bar::bar_h() } else { 0 }, crate::bar::bar_h());
                    let br = if low { crate::gfx::R::new(br.x, h - top - sh, br.w, br.h) } else { br };
                    let left = crate::anchor::resolve(crate::anchor::Anchor { rect: br, edge: crate::anchor::Edge::of(&st.set.bar_pos), out: (w, h) }, sz.0, 1, 14, false).rect.x;
                    ui.cv.ox = left;
                    ui.cv.oy = if low { br.y - sz.1 } else { br.bottom() };
                    ui.cv.push_clip(crate::gfx::R::new(0, 0, sz.0, sz.1));
                    bench_draws(target, || crate::toast::draw(&mut ui, st, sz.0));
                    crate::toast::draw(&mut ui, st, sz.0);
                    ui.cv.pop_clip();
                } else if let Some((_, _, sz, osd)) = side_pic(st, ui.f) {
                    // the island beside a rail: the rail column, then the stack or the capsule where the shell puts its surface (a mirrored canvas
                    // keeps the rail and the surface on their own sides: each is mirrored inside its own rectangle, as two surfaces are)
                    let (m, side, th) = crate::bar::geo(&st.set, h);
                    let left = st.set.bar_pos != "right";
                    let mir = ui.cv.mirror;
                    let rail_x = if left { m } else { w - m - th };
                    ui.cv.ox = if mir { w - rail_x - th } else { rail_x };
                    ui.cv.oy = side;
                    crate::bar::draw(&mut ui, st, "", th, h - 2 * side);
                    let br = crate::gfx::R::new(rail_x, side, crate::bar::bar_h(), h - 2 * side - (th - crate::bar::bar_h()));
                    let (top, _) = crate::island::side_place(br, left, (w, h), sz, osd);
                    let x0 = if left { br.right() } else { br.x - sz.0 };
                    ui.cv.ox = if mir { w - x0 - sz.0 } else { x0 };
                    ui.cv.oy = top;
                    ui.cv.push_clip(crate::gfx::R::new(0, 0, sz.0, sz.1));
                    if osd {
                        bench_draws(target, || crate::osd::draw(&mut ui, st, sz.0, sz.1));
                        crate::osd::draw(&mut ui, st, sz.0, sz.1);
                    } else {
                        bench_draws(target, || crate::toast::draw(&mut ui, st, sz.0));
                        crate::toast::draw(&mut ui, st, sz.0);
                    }
                    ui.cv.pop_clip();
                } else if crate::bar::vert(&st.set) {
                    let (m, side, th) = crate::bar::geo(&st.set, h);
                    ui.cv.ox = if st.set.bar_pos == "right" { w - m - th } else { m };
                    ui.cv.oy = side;
                    crate::bar::draw(&mut ui, st, "", th, h - 2 * side);
                } else {
                    let (top, side, sh) = crate::bar::geo(&st.set, w);
                    ui.cv.ox = side;
                    // barPos bottom: the bar sits at the bottom edge of the picture, as on the screen
                    ui.cv.oy = if crate::bar::low(&st.set) { (h - top - sh).max(0) } else { top };
                    crate::bar::draw(&mut ui, st, "", w - 2 * side, sh);
                }
                ui.cv.ox = 0;
                ui.cv.oy = 0;
            }
            "settings" | "welcome" => {
                // a single frame shows the finished state: no glide or page fade left over from the previous target
                st.side_fx.set((0, 0, None));
                st.page_fx.set(None);
                crate::setchrome::sect_forget();
                // NERI_SHOT_BENCH=N: the page is drawn N times while it scrolls from the top to the end and back (what a wheel does) and
                // the p50/p95 of one draw is printed: the smoothness figure of NERI_PROFILE without a compositor. The first 3 draws (cold caches) are not counted
                if let Some(n) = std::env::var("NERI_SHOT_BENCH").ok().and_then(|v| v.parse::<usize>().ok()).filter(|n| *n > 0 && kind == "settings") {
                    crate::settings::draw(&mut ui, st, w, h);
                    let mut ms = vec![];
                    for k in 0..n + 3 {
                        let max = (st.sscroll_h.get() - (h - 120)).max(0);
                        let ph = (k % 60) as i32;
                        let at = if ph < 30 { max * ph / 30 } else { max * (60 - ph) / 30 };
                        crate::settings::BENCH_SCROLL.store(at, std::sync::atomic::Ordering::Relaxed);
                        let t0 = Instant::now();
                        crate::settings::draw(&mut ui, st, w, h);
                        if k >= 3 {
                            ms.push(t0.elapsed().as_secs_f32() * 1000.0);
                        }
                    }
                    ms.sort_by(|a, b| a.total_cmp(b));
                    eprintln!("bench {arg}: {} draws, p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms", ms.len(), crate::prof::pct(&ms, 0.5), crate::prof::pct(&ms, 0.95), ms.last().copied().unwrap_or(0.0));
                    crate::settings::BENCH_SCROLL.store(-1, std::sync::atomic::Ordering::Relaxed);
                }
                // NERI_SHOT_SCROLL=PX: the page scrolled by that much (pictures of the lower sections of a long page)
                if let Some(v) = std::env::var("NERI_SHOT_SCROLL").ok().and_then(|v| v.parse::<i32>().ok()) {
                    crate::settings::BENCH_SCROLL.store(v, std::sync::atomic::Ordering::Relaxed);
                }
                crate::settings::draw(&mut ui, st, w, h)
            }
            "launcher" => {
                bench_draws(target, || crate::launcher::draw(&mut ui, st, w, h));
                crate::launcher::draw(&mut ui, st, w, h)
            }
            "clip" => crate::clipui::draw(&mut ui, st, w, h),
            "games" => {
                crate::gamehub::draw(&mut ui, st, w, h);
                // NERI_SHOT_BENCH=N: the window drawn N more times (the covers' pictures are cached by then, as in the live window)
                bench_draws(target, || {
                    ui.zones.clear();
                    crate::gamehub::draw(&mut ui, st, w, h)
                });
            }
            "reply" => crate::reply::draw(&mut ui, st, w, h),
            "power" | "power-armed" => crate::power::draw(&mut ui, st, w, h),
            "displays" => crate::displaymode::draw(&mut ui, st, w, h),
            "walls" | "walls-accent" | "walls-1080" | "walls-skipped" | "walls-roles" => {
                // показ на своих обоях: сначала слой обоев (передняя карта), потом колода поверх
                if std::env::var_os("NERI_SHOT_WALLDIR").is_some() {
                    crate::wall::draw(&mut ui, st, w, h);
                }
                crate::walls::draw(&mut ui, st, w, h)
            }
            "wall-transition" => crate::wall::draw(&mut ui, st, w, h),
            "cheat" => crate::cheat::draw(&mut ui, st, w, h),
            "colour" => crate::colourwin::draw(&mut ui, st, w, h),
            "eyedrop" => {
                if let Some(e) = st.eye.as_ref() {
                    ui.cv.blit(&e.img, 0, 0);
                }
                crate::eyedrop::draw(&mut ui, st, w, h)
            }
            "gallery-window" => crate::gallery::window(&mut ui, st, w, h),
            "states" => crate::statesheet::draw(&mut ui, st, arg, w, h),
            "popup" => {
                // NERI_SHOT_REVEAL=MS[:close]: the picture at that moment of the open (or close) reveal, from the shared motion module; the dy
                // (rise) is printed, the strip tool applies it (the picture has no band above the plate)
                let rv = std::env::var("NERI_SHOT_REVEAL").ok().map(|v| (v.trim_end_matches(":close").parse::<f32>().unwrap_or(0.0), v.ends_with(":close")));
                let frame = rv.map(|(ms, closing)| {
                    use neri_px::motion::{Group, Motion, Reveal};
                    let m = Motion::new(true, 1.0, false);
                    let kind = if arg.starts_with("control") { Reveal::Drop } else { Reveal::Fade };
                    m.reveal(kind, ms, m.reveal_ms(kind, !closing, Group::Popup), !closing, h as f32)
                });
                if let Some(f) = &frame {
                    ui.cv.opacity = f.alpha;
                }
                crate::popups::draw(&mut ui, st, w, h);
                if let Some(f) = frame {
                    ui.cv.zoom_about(w as f32 / 2.0, 0.0, f.scale);
                    eprintln!("reveal alpha {:.3} scale {:.3} dy {:.2}", f.alpha, f.scale, f.dy);
                }
            }
            "tip" => crate::tips::draw(&mut ui, st, w, h),
            "menu" => crate::menu::draw(&mut ui, st, w, h),
            "widget" => {
                // как в живом окне: сверху запас под всплытие, карточка ниже
                ui.cv.oy = crate::widgets::RISE;
                crate::widgets::draw(&mut ui, st, 900, w, h - crate::widgets::RISE)
            }
            "grid" => {
                crate::wall::draw(&mut ui, st, w, h);
                neri_px::gfx::text_layer();
                crate::widgets::draw_grid(&mut ui, st, w, h);
                ui.cv.ox = (w - crate::widgets::EDITBAR_W) / 2;
                ui.cv.oy = 40;
                crate::widgets::draw_editbar(&mut ui, st, crate::widgets::EDITBAR_W, 52);
                ui.cv.ox = 0;
                ui.cv.oy = 0;
            }
            "notif" => {
                bench_draws(target, || crate::notif::draw(&mut ui, st, w, h));
                crate::notif::draw(&mut ui, st, w, h)
            }
            "osd" => {
                bench_draws(target, || crate::notif::draw_osd(&mut ui, st, w, h));
                crate::notif::draw_osd(&mut ui, st, w, h)
            }
            "lock" => crate::lock::draw(&mut ui, st, w, h, true),
            "curtain" if arg == "badge" => crate::curtain::draw_badge(&mut ui, w, h),
            "curtain" => crate::curtain::draw(&mut ui, st, "shot", w, h),
            "desk" => {
                bench_draws(target, || crate::desk::preview::draw(&mut ui, st, arg, w, h));
                crate::desk::preview::draw(&mut ui, st, arg, w, h)
            }
            "dock" => {
                bench_draws(target, || crate::dock::draw(&mut ui, st, w, h));
                crate::dock::draw(&mut ui, st, w, h)
            }
            "icons" if arg.starts_with("scales") => crate::icongallery::draw_scales(&mut ui, st, arg.strip_prefix("scales-").unwrap_or("")),
            "icons" if arg.starts_with("line") => crate::icongallery::draw(&mut ui, st, arg.strip_prefix("line-").unwrap_or(""), w, h),
            "icons" => icons_grid(&mut ui, st),
            "barsheet" => crate::modchip::sheet(&mut ui, st, arg),
            "gallery" => crate::gallery::draw(&mut ui, st, arg, w, h),
            "tokens" => crate::tokgallery::draw(&mut ui, st, arg, w, h),
            _ => {}
        }
        // the CRT effect, as render.rs puts it on a surface (off unless the settings turn `scanlines` on, so the pictures of the defaults do not change)
        if matches!(kind, "clip" | "launcher" | "popup" | "power" | "power-armed" | "notif" | "settings" | "cheat" | "colour" | "bar" | "osd") {
            if let Some(crt) = st.set.crt(st.t.light, kind == "bar") {
                ui.cv.crt_in(crate::gfx::R::new(0, 0, w, h), &crt);
            }
        }
        }
    }
    if let Some(f) = reveal.filter(|f| (f.scale - 1.0).abs() > 0.002) {
        let c = if kind == "osd" { crate::osd::place(st, w, h) } else { crate::gfx::R::new(0, 0, w, h) };
        let py = crate::orbitkit::pivot_y(st, kind == "dock", kind == "launcher", c);
        crate::render::zoom_about(&mut buf, pw, ph, f.scale, (c.x + c.w / 2) * pw / w, py * ph / h);
    }
    save_png(&buf, pw, ph, path);
}

const ICON_APPS: &[&str] = &["librewolf", "firefox", "kitty", "org.telegram.desktop", "steam", "discord", "chromium", "spotify", "obs", "code", "gimp", "vlc", "neri-files", "neri-view", "neri-play", "no-such-app"];

/// сетка `shot icons`: ряды — вид (как есть / пиксельные / в тонах палитры) × размер (48, 40, 24)
fn icons_grid(ui: &mut Ui, st: &State) {
    let t = ui.t;
    let mut y = 16;
    for (style, pixel, tint) in [("smooth", false, false), ("pixel", true, false), ("tint", true, true)] {
        let mut ic = crate::icons::Icons::new(&st.set.icon_theme);
        ic.set_style(t.icon_ramp(), pixel, tint);
        for size in [48, 40, 24] {
            ui.cv.text(ui.f, crate::font::PX, 16, y + 20, &format!("{style} {size}"), t.text_dim);
            for (i, a) in ICON_APPS.iter().enumerate() {
                if let Some(img) = ic.app(a, size) {
                    ui.cv.image(&img, 112 + i as i32 * 56 + (48 - size) / 2, y + (48 - size) / 2, 1.0);
                }
            }
            y += 56;
        }
    }
}


fn save_png(buf: &[u32], w: i32, h: i32, path: &Path) {
    let mut rgba = Vec::with_capacity(buf.len() * 4);
    for &p in buf {
        // холст — premultiplied ARGB; в PNG альфа прямая
        let a = p >> 24;
        let un = |c: u32| (c * 255).checked_div(a).map_or(0, |v| v.min(255) as u8);
        if CLEAR.load(std::sync::atomic::Ordering::Relaxed) {
            rgba.extend_from_slice(&[un((p >> 16) & 255), un((p >> 8) & 255), un(p & 255), a as u8]);
        } else {
            rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
        }
    }
    if let Err(e) = image::save_buffer(path, &rgba, w as u32, h as u32, image::ColorType::Rgba8) {
        eprintln!("shot: {}: {e}", path.display());
    }
}

/// NERI_SHOT_BENCH=N: the surface is drawn N times and the p50/p95 of one draw is printed (the smoothness figure of NERI_PROFILE without a compositor)
fn bench_draws(target: &str, mut draw: impl FnMut()) {
    let Some(n) = std::env::var("NERI_SHOT_BENCH").ok().and_then(|v| v.parse::<usize>().ok()).filter(|n| *n > 0) else { return };
    let mut ms = vec![];
    for k in 0..n + 3 {
        let t0 = Instant::now();
        draw();
        if k >= 3 {
            ms.push(t0.elapsed().as_secs_f32() * 1000.0);
        }
    }
    ms.sort_by(|a, b| a.total_cmp(b));
    eprintln!("bench {target}: {} draws, p50 {:.2} ms, p95 {:.2} ms, max {:.2} ms", ms.len(), crate::prof::pct(&ms, 0.5), crate::prof::pct(&ms, 0.95), ms.last().copied().unwrap_or(0.0));
}

fn mock_niri() -> Niri {
    let mut n = Niri::default();
    for i in 1..=3u64 {
        n.ws.push(Ws { id: i, idx: i as u32, output: String::new(), active: i == 1, focused: i == 1, ..Default::default() });
    }
    for (id, app, title) in [(1u64, "kitty", "~/projects/neri"), (2, "firefox", "niri wiki — Firefox")] {
        n.wins.push(Win { id, app_id: app.into(), title: title.into(), ws: Some(1), focused: id == 1, ..Default::default() });
    }
    n.kb_names = vec!["English (US)".into()];
    n
}

/// сети образца; ask — сеть попросила пароль (поле под ней, подсказка)
fn mock_net(st: &mut State, ask: bool) {
    use crate::net::WifiNet;
    let net = |ssid: &str, signal: u8, sec: &str, active: bool, known: bool| WifiNet { ssid: ssid.into(), signal, secure: !sec.is_empty(), active, known, sec: sec.into(), uuid: if known { "u".into() } else { String::new() }, mgmt: if known { "wpa-psk".into() } else { String::new() } };
    st.net = crate::net::NetState { loaded: true, wifi_present: true, wifi_on: true, active: vec![("home".into(), "wi-fi".into(), "wlan0".into())], ..Default::default() };
    st.net.nets = vec![net("home", 82, "WPA2", !ask, true), net("cafe-guest", 64, "", false, false), net("neighbour 5G", 41, "WPA2 WPA3", false, false), net("office", 27, "WPA2 802.1X", false, false)];
    if ask {
        st.net.active.clear();
        st.net.msg = "нужен пароль".into();
        st.wifi_target = "home".into();
        st.wifi_pass.text = "secret".into();
        st.wifi_pass.cur = 6;
        st.field_focus = Some("wifi");
    }
}

/// три программы в трее: значки — клетки в тонах темы, одна зовёт (NeedsAttention)
fn mock_tray(st: &mut State) {
    let t = st.t;
    for (i, (name, status)) in [("Telegram", "Active"), ("Steam", "NeedsAttention"), ("nm-applet", "Active")].into_iter().enumerate() {
        let c = [t.red, t.ok, t.text_dim][i];
        let px = (0..256).map(|k| { let (x, y) = (k % 16, k / 16); if (2..14).contains(&x) && (2..14).contains(&y) && (x + y + i) % 5 != 0 { c.0 | 0xff000000 } else { 0 } }).collect();
        let pixmap = Some(crate::gfx::Img { w: 16, h: 16, px });
        crate::dbus::apply(&mut st.tray, crate::dbus::TrayEv::Upsert(Box::new(crate::dbus::TrayNew { service: format!(":1.{i}"), bus: format!(":1.{i}"), path: "/StatusNotifierItem".into(), id: name.to_lowercase(), title: name.into(), status: status.into(), icon: String::new(), file: None, pixmap, menu: String::new(), is_menu: false })));
    }
}

/// a sample audio state (two outputs, two microphones, one program): the sound popup and the Settings sound page pictures share it
fn mock_audio(st: &mut State) {
        // два выхода и два микрофона: видны оба списка выбора (#10); у выхода два разъёма
        use crate::audio::{AudioState, Dev, Port, Stream};
        let dev = |n: &str, d: &str| Dev { name: n.into(), desc: d.into(), vol: 0.6, ..Default::default() };
        let port = |n: &str, d: &str| Port { name: n.into(), desc: d.into() };
        let card = Dev { ports: vec![port("analog-output-lineout", "Line Out"), port("analog-output-headphones", "Headphones")], port: "analog-output-lineout".into(), ..dev("speakers", "Built-in Audio Analog Stereo") };
        st.audio = AudioState {
            ready: true,
            volume: 0.62,
            sink: "speakers".into(),
            sinks: vec![card, dev("hdmi", "HDMI / DisplayPort")],
            source: "usb-mic".into(),
            sources: vec![dev("built-in", "Built-in Audio Analog Stereo"), dev("usb-mic", "USB Microphone")],
            mic: 0.8,
            streams: vec![Stream { idx: 1, app: "mpv".into(), title: "Pixel Rain".into(), icon: "mpv".into(), vol: 1.0, muted: false }],
            ..Default::default()
        };
}

fn mock_bt(st: &mut State) {
    use crate::net::BtDev;
    let dev = |n: &str, icon: &str, c: bool, p: bool, b: Option<u8>| BtDev { path: format!("/org/bluez/hci0/{n}"), name: n.into(), icon: icon.into(), connected: c, paired: p, trusted: p, battery: b };
    st.bt = crate::net::BtState { present: true, powered: true, adapter: "/org/bluez/hci0".into(), devices: vec![dev("headphones", "audio-headset", true, true, Some(80)), dev("keyboard", "input-keyboard", true, true, Some(12)), dev("mouse", "input-mouse", false, true, None), dev("speaker", "audio-card", false, false, None)], msg: crate::net::bt_reason("AuthenticationFailed").unwrap_or_default().into(), busy: "/org/bluez/hci0/speaker".into(), ..Default::default() };
}

/// датчики образца, а не этой машины: снимки одинаковы везде и не выдают железо
pub(crate) fn mock_sys(s: &mut crate::sys::Sys) {
    let wave = |i: usize, k: f32, b: f32| (b + 0.18 * ((i as f32 * k).sin() + 0.5 * (i as f32 * k * 2.7).cos())).clamp(0.02, 0.98);
    // sample() above read the real machine: its one reading must not stay in the graphs
    for h in [&mut s.h_cpu, &mut s.h_mem, &mut s.h_temp, &mut s.h_gpu, &mut s.h_rx, &mut s.h_tx] {
        h.v.clear();
    }
    for i in 0..120 {
        s.h_cpu.push(wave(i, 0.21, 0.32));
        s.h_mem.push(wave(i, 0.05, 0.41));
        s.h_temp.push(wave(i, 0.08, 0.48) * 100.0);
        s.h_gpu.push(wave(i, 0.13, 0.41) * 100.0);
        s.h_rx.push(wave(i, 0.37, 0.3) * 2.0e6);
        s.h_tx.push(wave(i, 0.29, 0.15) * 4.0e5);
    }
    (s.cpu, s.mem, s.mem_used, s.mem_total, s.swap, s.temp, s.gpu_temp, s.disk) = (0.32, 0.41, 6.6, 16.0, 0.0, 48.0, 41.0, 0.37);
    s.iface = "wlan0".into();
    // the pictures must not depend on the machine they are made on: Wi-Fi, online and the rest are fixed here
    s.wifi = true;
    s.online = true;
    s.at = None; // the graphs scroll by the time since the last reading: pictures need a fixed phase
    s.bat = Some(crate::sys::Bat { pct: 73, charging: true, plugged: false, mins: Some(48), watts: Some(38.0), health: Some(84) });
    s.ip = "192.0.2.10".into();
    (s.rx, s.tx) = (6.1e5, 1.2e5);
}

fn mock_apps() -> Vec<crate::icons::App> {
    [("kitty", "kitty", "Terminal emulator", "kitty"), ("firefox", "Firefox", "Web browser", "firefox"), ("org.kde.dolphin", "Dolphin", "File manager", "system-file-manager"), ("steam", "Steam", "Game library", "steam")]
        .into_iter()
        .map(|(id, name, generic, icon)| crate::icons::App {
            id: id.into(),
            name: name.into(),
            generic: generic.into(),
            comment: String::new(),
            keywords: String::new(),
            icon: icon.into(),
            exec: id.into(),
            terminal: false,
            wm_class: id.into(),
            ..Default::default()
        })
        .collect()
}

/// the notifications page fixture: four messages (one urgent), two unread, one snoozed
/// `-detail` pictures: the first row of the notifications page has its arrow open, with a long message
fn notes_detail(st: &mut State, on: bool) {
    if !on {
        return;
    }
    st.notifs.detail = st.notifs.history.last().map(|n| n.id);
    if let Some(n) = st.notifs.history.last_mut() {
        n.body = "The battery is at 12 %. Plug in the charger or save your work: the laptop will go to sleep at 5 %.".into();
    }
}

fn mock_notes(st: &mut State) {
            // the notifications page with a few messages, one urgent, and one snoozed
            st.notifs.history = ["Sam|New mail|mail", "Rina|Are you coming tonight?|chat", "Downloads|report.pdf finished|files", "System|Battery is low|power"]
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let p: Vec<&str> = s.split('|').collect();
                    let mut n = mock_note();
                    n.id = i as u32 + 1;
                    (n.app, n.summary, n.time, n.critical) = (p[2].into(), p[1].into(), format!("12:{:02}", 10 + i), i == 3);
                    n
                })
                .collect();
            st.notifs.unread = 2;
            let mut s = mock_note();
            s.id = 9;
            st.notifs.snoozed = vec![(std::time::Instant::now() + std::time::Duration::from_secs(600), s)];
}

fn mock_note() -> crate::notif::Note {
    crate::notif::Note {
        id: 1,
        app: "Steam".into(),
        icon: String::new(),
        summary: "Download complete".into(),
        body: "Cyberpunk 2077 is ready to play".into(),
        actions: vec![],
        critical: false,
        image: None,
        // уже показано целиком (не в начале появления)
        born: Instant::now() - std::time::Duration::from_millis(std::env::var("NERI_SHOT_AGE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(2000)),
        time: "12:00".into(),
        life: 7.0,
        left: 7.0,
        count: 1,
        progress: None,
        entry: String::new(), open: String::new(),
    }
}

/// текст песни для снимков всплывашки музыки: метки вокруг позиции макета (83 с)
const MOCK_LYRICS: &str = "[01:02.00]grey morning on the glass
[01:08.00]the street below is quiet
[01:14.00]i count the drops in eights and fours
[01:20.00]and every one lands on a whole pixel, never between two of them
[01:24.00]
[01:27.00]the kettle hums along — it’s “café” time
[01:33.00]a single line of amber
[01:39.00]stays lit across the dark
[01:45.00]rain, rain, pixel rain
[01:51.00]fall in squares again";

/// погода для снимков: Берлин, дождь, пять дней; city = false — город не задан
fn mock_weather(st: &mut State, city: bool) {
    st.set.weather_city = if city { "Berlin".into() } else { String::new() };
    let at = crate::clock::unix_now() - 300;
    let day = |date: &str, code: i32, hi: f32, lo: f32| crate::weather::Day { date: date.into(), code, hi, lo };
    st.weather = crate::weather::Weather {
        key: crate::weather::key(&st.set),
        place: "Berlin".into(),
        temp: 7.4,
        feels: 4.1,
        hum: 81.0,
        wind: 14.0,
        code: 61,
        day: true,
        days: vec![day("2026-11-06", 61, 9.0, 4.0), day("2026-11-07", 3, 8.0, 3.0), day("2026-11-08", 2, 11.0, 2.0), day("2026-11-09", 0, 12.0, -1.0), day("2026-11-10", 73, 2.0, -3.0)],
        at,
        ..Default::default()
    };
}


/// образец индикатора приватности: браузер пишет микрофон, OBS держит камеру и показывает экран,
/// вторая трансляция (окно) на паузе
fn mock_privacy(st: &mut State) {
    use crate::niri::Cast;
    st.mic = vec!["Firefox".into()];
    st.camera = vec!["obs".into()];
    st.audio.ready = true;
    st.niri.cast_only = true;
    st.niri.wins.push(Win { id: 77, app_id: "kitty".into(), title: "~/src/neri".into(), ws: Some(1), ..Default::default() });
    st.niri.casts = vec![
        Cast { stream: 1, session: 1, pipewire: true, active: true, output: "DP-2".into(), pw_node: Some(90), who: "OBS Studio".into(), ..Default::default() },
        Cast { stream: 2, session: 2, pipewire: true, active: false, window: Some(77), ..Default::default() },
    ];
}

#[cfg(test)]
mod tests {
    /// the matrix over the whole bar-design library: every built-in design, with the notch in the bar, closed-with-a-message and open on the
    /// notifications page, renders and writes its picture (a new design from the library is covered the moment it is added)
    #[test]
    fn every_bar_design_renders_with_the_notch_in_every_state() {
        let dir = std::env::temp_dir().join(format!("neri-matrix-{}", std::process::id()));
        let mut args: Vec<String> = vec!["--defaults".into(), "-o".into(), dir.to_string_lossy().into()];
        let designs = crate::barlib::builtin();
        assert!(designs.len() >= 40, "the library lost designs: {}", designs.len());
        for d in &designs {
            for s in ["note", "open4"] {
                args.push(format!("bar:d-{}@{s}", d.id));
            }
        }
        assert_eq!(super::run(&args), 0);
        for d in &designs {
            for s in ["note", "open4"] {
                let f = dir.join(format!("bar-d-{}@{s}.png", d.id));
                assert!(f.metadata().is_ok_and(|m| m.len() > 2000), "{} is missing", f.display());
            }
        }
        let _ = std::fs::remove_dir_all(&dir); // ignore-ok: test cleanup
    }
}
