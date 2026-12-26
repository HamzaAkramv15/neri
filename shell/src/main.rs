// NERI // шелл для niri на Rust: бар, лаунчер, буфер, питание, настройки, уведомления,
// трей, всплывашки (календарь, звук, сеть, bluetooth, система), виджеты рабочего стола,
// заголовки окон в режиме «стол», блокировка. Рисует сам, пикселями, в shm — без тулкитов.
//
//   neri-shell                запустить (так зовёт niri)
//   neri <команда>            то же, что neri-shell <команда>: справка — `neri help` (cmd.rs)

pub use neri_px::{font, gfx, icons, theme};

mod a11y;
mod prof;
mod clipkind;
mod clipset;
mod clipui;
mod clipwatch;
mod agents;
mod baricons;
mod barmods;
mod iconpack;
mod modchip;
mod namecheck;
mod why;
mod setchanged;
mod displaymode;
mod hw;
mod integrations;
mod recording;
mod animtab;
mod app;
mod profile;
mod iconsets;
mod restyle;
mod displays;
mod dispprof;
mod audio;
mod bar;
mod bartab;
mod bright;
mod bttab;
mod sleep;
mod camera;
mod privacy;
mod caffeine;
mod catalog;
mod startup;
mod searchtab;
mod overrides;
mod locate;
mod scriptlib;
mod bundle;
mod calc;
mod cli;
mod clean;
mod click;
mod barlib;
mod caldesign;
mod note;
mod yearbar;
mod countdown;
mod moon;
mod mousetab;
mod quotes;
mod clock;
mod clockdesign;
mod cmd;
mod dbus;
mod dirs;
mod doctor;
mod dock;
mod fonttab;
mod gameboost;
mod flock;
mod cfgguard;
mod cfgsnap;
mod nettab;
mod privtab;
mod histtab;
mod keepopaque;
mod winanim;
mod soundtab;
mod sandbox;
mod txlog;
mod resilience;
mod crashlog;
mod schema;
mod sdnotify;
mod svcunits;
mod ask;
mod statesheet;
mod gallery;
mod tokgallery;
mod icongallery;
mod iconmotion;
mod gpu;
mod health;
mod gamehub;
mod gamekeys;
mod games;
mod i18n;
mod config;
mod control;
mod curtain;
mod ipc;
mod keys;
mod keysanim;
mod launcher;
mod lite;
mod lyrics;
mod lock;
mod login;
mod media;
mod menu;
mod msgs;
mod net;
mod netx;
mod niri;
mod niricfg;
mod notif;
mod notifcentre;
mod listfx;
mod orbitkit;
mod osd;
mod toast;
mod need;
mod night;
mod pam;
mod panel_designs;
mod panel_look;
mod panels;
mod input;
mod prefs;
mod proc;
mod render;
mod wayland;
mod plugins;
mod recolor;
mod recolor_apps;
mod diagtab;
mod widgetdesign;
mod widgetmore;
mod widgetfit;
mod widgetchrome;
mod widgetkind;
mod widgetlib;
mod layouts;
mod widgetpanel;
mod kbdcap;
mod kbdcolor;
mod kbdgeo;
mod kbdlab;
mod colourset;
mod colourwin;
mod eyedrop;
mod wallcolour;
mod wallpal;
mod wallroles;
mod schemeprev;
#[cfg(test)]
mod wallstudy;
#[cfg(test)]
mod kbdlab_v1;
#[cfg(test)]
mod wallpicker_old;
#[cfg(test)]
mod abstudy;
mod kbdlight;
mod testdrive;
mod distro_logo;
mod cursor_sage;
mod recolor_art;
mod recolor_data;
mod recolor_math;
mod recolor_tpl;
mod toolkit;
mod reply;
mod report;
mod personality;
mod hijri;
mod emoji;
mod anchor;
mod island;
mod launcher_entry;
mod cheat;
mod popkit;
mod popups;
mod searchfold;
// поиск v2 (провайдеры, ранг, память выбора, группы): лаунчер строит ответ через него
mod search;
mod updpage;
mod setindex;
mod units;
mod sysupd;
mod phone;
mod tips;
mod power;
mod session;
mod setclick;
mod settabs;
mod skwd;
mod screenmap;
mod setcard;
mod setchrome;
mod setwidgets;
mod settings;
mod shot;
mod shotcfg;
mod sys;
mod tick;
mod desk;
mod titles;
mod ui;
mod stability;
mod update;
mod updtab;
mod upinstall;
mod wall;
mod walls;
mod studio;
mod themetab;
mod weather;
mod welcome;
mod widgets;
mod wizinst;
mod wizpages;

/// версия для надписи, которую видно на снимках: в прогонах со снимками (NERI_FROZEN_NOW — замороженные часы) постоянная, иначе каждый выпуск
/// менял бы картинку «о системе» и сравнение снимков падало бы на самом выпуске
pub fn version_for_pictures() -> &'static str {
    if std::env::var_os("NERI_FROZEN_NOW").is_some() { "x.y.z" } else { env!("CARGO_PKG_VERSION") }
}

/// переменные, которые прежний Neri положил в сеанс и которые ломают старые программы (SDL2 старых игр не понимает список
/// драйверов «wayland,x11»): только если значение ровно наше прежнее, чужое не трогаем
fn legacy_env_to_remove(get: impl Fn(&str) -> Option<String>) -> Vec<&'static str> {
    [("SDL_VIDEODRIVER", "wayland,x11")].into_iter().filter(|(k, v)| get(k).as_deref() == Some(*v)).map(|(k, _)| k).collect()
}

pub static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

fn main() {
    let _ = STARTED.set(std::time::Instant::now());
    // сеанс, начатый до исправления, ещё несёт эти переменные (niri кладёт их в окружение при входе, а перезапуск шелла на месте
    // окружение сохраняет): дети шелла (игры из лаунчера и файлов) не должны их получать
    for k in legacy_env_to_remove(|k| std::env::var(k).ok()) {
        // SAFETY: первая строка main, потоков ещё нет
        unsafe { std::env::remove_var(k) };
    }
    neri_px::paths::migrate_legacy();
    // sudo спрашивает пароль для установки модулей из первой настройки (wizinst.rs)
    if wizinst::askpass() {
        return;
    }
    // большие буферы (обои, скриншоты, обложки) — сразу через mmap и обратно системе при
    // освобождении: иначе glibc поднимает порог и держит их в куче нитей после каждого декода
    // (musl так не делает, и настроек этих у него нет)
    #[cfg(target_env = "gnu")]
    // SAFETY: mallopt only sets allocator parameters; it is called first thing in main, before other threads allocate.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 256 << 10);
        libc::mallopt(libc::M_ARENA_MAX, 2);
    }
    let args: Vec<String> = std::env::args().collect();
    // `neri` (ссылка на этот бинарь) без команды — справка; `neri-shell` без команды — шелл
    let me = args.first().map(|a| a.rsplit('/').next().unwrap_or(a).to_string()).unwrap_or_default();
    if args.len() == 1 && me != "neri" && me != "neri" {
        crashlog::start(); // only the running shell: a command line that panics is not the desktop crashing
        txlog::start(); // unfinished transactions of the last run are closed, the history is trimmed
        cfgsnap::heal_at_start(); // an unreadable settings file or a crash loop: the last good copy comes back before anything reads the settings
        app::run();
        return;
    }
    std::process::exit(cmd::run(&args[1..], &me))
}

#[cfg(test)]
mod legacy_env_tests {
    #[test]
    fn only_our_old_value_is_removed() {
        let with = |v: &'static str| move |k: &str| (k == "SDL_VIDEODRIVER").then(|| v.to_string());
        assert_eq!(super::legacy_env_to_remove(with("wayland,x11")), vec!["SDL_VIDEODRIVER"]);
        assert!(super::legacy_env_to_remove(with("x11")).is_empty(), "a value the user chose stays");
        assert!(super::legacy_env_to_remove(with("wayland")).is_empty());
        assert!(super::legacy_env_to_remove(|_| None).is_empty());
    }
}
