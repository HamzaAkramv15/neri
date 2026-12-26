// Настройки: группы вкладок слева, содержимое справа. Всё применяется сразу и пишется в
// ~/.config/neri/shell.json (его можно править и руками — шелл подхватит).
//
// Вкладка — строка в GROUPS: ключ, имя, значок, слова для поиска и функция рисования (каждая в
// своём модуле). Содержимое листается колесом: сколько его, узнаём по зонам, которые вкладка
// нарисовала (Canvas::reach), так что новая строка настроек сама удлиняет прокрутку.

use crate::app::{App, Modal, SKind, State};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
pub use crate::bartab::{BDrag, BarEd};
use crate::settabs::{tab_about, tab_color, tab_comfort, tab_region, tab_dock, tab_look, tab_notif, tab_shots, tab_system, tab_widgets, tab_windows};
use std::time::{Duration, Instant};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub const SIZE: (i32, i32) = (1060, 660);
/// the size the first-run wizard is laid out for (frame included)
const WELCOME: (i32, i32) = (806, 606);
pub(crate) const SIDE_W: i32 = 168;
const ROW_H: i32 = 26;
const HEAD_H: i32 = 22;
/// шаг колеса, пикселей
const WHEEL: i32 = 48;

pub struct Tab {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    /// слова для поиска из лаунчера («?vrr» → экраны), по-русски и по-английски
    pub find: &'static str,
    pub draw: fn(&mut Ui, &State, R),
    /// у вкладки свой список с прокруткой (клавиши): общую не включать
    pub own_scroll: bool,
}

const fn tab(id: &'static str, name: &'static str, icon: &'static str, find: &'static str, draw: fn(&mut Ui, &State, R)) -> Tab {
    Tab { id, name, icon, find, draw, own_scroll: false }
}

/// группы называются тем, что в них лежит (2026-12-08: «каждый день» и «диагностика» убраны: никто не искал там
/// ни скриншоты, ни доступность); ключи вкладок прежние — ссылки, поиск и лаунчер работают как раньше
pub const GROUPS: &[(&str, &[Tab])] = &[
    (
        "внешний вид",
        &[
            tab("color", "цвет", "drop", "палитра акцент цвет тема темы шаблон светлая тёмная стекло прозрачность плотность palette accent colour color theme themes template light dark glass opacity paleta destaque cor cores tema temas modelo claro escuro vidro transparência", tab_color), // i18n-ok
            tab("wall", "обои", "image", "обои картинка фон папка миниатюры skwd skwd-wall видео wallpaper background image folder thumbnails picker video papel parede imagem fundo pasta miniaturas seletor vídeo", crate::wall::tab), // i18n-ok
            tab("fonts", "шрифты", "text", "шрифт размер терминал fastfetch браузер fonts size terminal browser fonte fontes tamanho terminal navegador", crate::fonttab::tab), // i18n-ok
            tab("look", "эффекты", "eye", "пиксельность пиксели лёгкий режим слабый тормозит виртуалка эффекты развёртка размытие значки иконки курсор pixel pixelation lite slow lag vm animation effects reveal scanlines blur icons cursor visual aparência pixels pixelização leve lento animação efeitos desfoque ícones cursor", tab_look), // i18n-ok
            tab("anim", "анимации", "slides", "анимации появление закрытие скорость длительность узор дизеринг развёртка шум диагональ блоки плавно сразу движение animations reveal open close speed duration pattern dither fade motion animações abrir fechar velocidade duração padrão movimento", crate::animtab::tab), // i18n-ok
        ],
    ),
    (
        "рабочий стол",
        &[
            tab("bar", "бар", "menu", "бар модули часы разделитель плавающий плашка ширина центр трей стрелка температура bar modules clock separator floating pill width center tray arrow temperature barra módulos relógio separador flutuante largura centro bandeja temperatura", crate::bartab::tab_bar), // i18n-ok
            tab("dock", "док", "tile", "док закреплённые dock pinned dock fixados", tab_dock), // i18n-ok
            tab("widgets", "виджеты", "grid", "виджеты график часы заметка widgets graph clock note widgets gráfico relógio nota", tab_widgets), // i18n-ok
            tab("windows", "окна", "float", "окна отступы плавающие стол заголовки углы скругление рамка gaps floating stacking windows titlebars corners rounded radius border janelas espaço flutuantes títulos cantos arredondados borda mosaico", tab_windows), // i18n-ok
        ],
    ),
    (
        "связь",
        &[
            tab("network", "сеть", "net", "сеть интернет wi-fi wifi вайфай беспроводная подключение пароль точка доступа vpn кабель ethernet network internet wireless connect password hotspot cable rede internet sem fio conectar senha", crate::nettab::tab), // i18n-ok
            tab("sound", "звук", "speaker", "звук громкость динамики колонки наушники микрофон выход вход устройство разъём программы mute тишина sound volume speakers headphones microphone output input device port apps som volume alto-falantes fones microfone saída entrada dispositivo", crate::soundtab::tab), // i18n-ok
            tab("bt", "bluetooth", "bt", "bluetooth блютуз наушники колонки мышь клавиатура сопряжение подключить забыть заряд bluetooth headphones speaker mouse keyboard pair connect forget battery fones caixa de som mouse teclado parear conectar esquecer bateria", crate::bttab::tab), // i18n-ok
            tab("phone", "телефон", "bt", "телефон смартфон kdeconnect kde connect уведомления буфер файлы найти позвонить phone smartphone notifications clipboard files find ring celular telefone", crate::phone::tab), // i18n-ok
            tab("notif", "уведомления", "bell", "уведомления не беспокоить рыбка характер fish character personality peixe место история osd громкость яркость notifications do not disturb position history osd volume brightness notificações notificação perturbe posição histórico volume brilho", tab_notif), // i18n-ok
        ],
    ),
    (
        "оборудование",
        &[
            tab("screens", "экраны", "screen", "экраны монитор разрешение частота масштаб vrr hz герц поворот display monitor resolution refresh scale rotation telas tela monitor resolução frequência escala rotação", crate::displays::tab), // i18n-ok
            tab("comfort", "ночной свет", "moon", "комфорт ночной свет тёплый цвета вечером по солнцу comfort night light warm blue light conforto luz noturna", tab_comfort), // i18n-ok
            tab("power", "питание и сон", "power", "питание батарея кофе не засыпать бодрствование caffeine coffee keep awake café não dormir профиль производительность экономия предел заряда блокировка простой сон крышка подсветка клавиатуры экран гаснет power battery profile performance saver charge limit lock idle sleep lid keyboard backlight screen off energia bateria perfil", crate::settabs::tab_power), // i18n-ok
            tab("mouse", "указатель", "gauge", "мышь тачпад трекпад указатель курсор скорость чувствительность ускорение касание прокрутка natural scroll mouse touchpad trackpad pointer cursor speed sensitivity acceleration tap click scrolling mouse touchpad ponteiro velocidade", crate::mousetab::tab), // i18n-ok
            Tab { own_scroll: true, ..tab("keys", "клавиши", "keys", "клавиши сочетания хоткеи раскладка keys shortcuts hotkeys layout keyboard teclas atalhos teclado layout disposição", crate::keys::tab) }, // i18n-ok
        ],
    ),
    (
        "программы",
        &[
            tab("shots", "захват экрана", "camera", "скриншоты снимок лупа запись экрана видео звук микрофон screenshot loupe recording screen record video audio microphone captura capturas tela imagem lupa gravação", tab_shots), // i18n-ok
            tab("launcher", "поиск", "gear", "поиск лаунчер результаты группы файлы значки search launcher results groups files icons busca iniciador resultados grupos arquivos ícones", crate::searchtab::tab), // i18n-ok
            tab("games", "игры", "play", "игры steam proton разрывы gamemode ntsync tearing games shader jogos jogo cortes shader", crate::games::tab), // i18n-ok
            tab("clipboard", "буфер", "copy", "буфер обмена история копирования вставка закрепить пароли clipboard history copy paste pin passwords área de transferência histórico copiar colar fixar senhas", crate::clipset::tab), // i18n-ok
            tab("startup", "автозапуск", "play", "автозапуск запуск при входе программы сеанс startup autostart login apps session inicialização iniciar programas sessão", crate::startup::tab), // i18n-ok
        ],
    ),
    (
        "доступность",
        &[
            tab("access", "доступность", "eye", "доступность контраст высокая контрастность движение анимации экранный диктор клавиатура фокус размер текста accessibility contrast high contrast motion reduce motion screen reader keyboard focus text size acessibilidade contraste movimento teclado foco", crate::settabs::tab_access), // i18n-ok
        ],
    ),
    (
        "система",
        &[
            tab("region", "язык и время", "clock", "язык и время часы 12 24 формат дата неделя выходные пятница суббота хиджра арабские цифры календарь language time clock 12 24 hour format date week start weekend friday saturday hijri arabic digits calendar idioma horário relógio formato data semana fim de semana", tab_region), // i18n-ok
            tab("system", "сеанс", "gear", "система язык сон блокировка ожидание ночной свет system language idle sleep lock night light sistema idioma língua português brasileiro brasil suspender bloqueio inatividade luz noturna", tab_system), // i18n-ok
            tab("login", "экран входа", "lock", "экран входа вход логин greetd пользователи пароль numlock вуаль менеджер входа login screen greeter display manager users password numlock veil tela de login entrada greetd usuários senha numlock véu gerenciador de login", crate::login::tab), // i18n-ok
            tab("history", "журнал", "clock", "журнал история изменения отмена вернуть что менял что было сделано history changes undo journal what changed what was done histórico diário desfazer mudanças", crate::histtab::tab), // i18n-ok
            tab("privacy", "приватность", "lock", "приватность конфиденциальность что уходит в сеть интернет обновления тексты песен обложки погода скрипты песочница разрешения доступ privacy network lyrics covers weather scripts sandbox permissions access privacidade rede letras capas scripts permissões", crate::privtab::tab), // i18n-ok
            tab("agents", "службы", "bolt", "службы трей polkit порталы флешки телефоны автоподключение обложки тексты погода services tray portals automount drives phones covers lyrics weather serviços serviço bandeja portais discos telefones montagem capas letras clima", crate::agents::tab), // i18n-ok
            tab("updates", "обновления", "down", "обновления версия откат updates version rollback atualizações atualizar versão reverter система софт дистрибутив пакеты fedora dnf arch pacman debian ubuntu apt opensuse zypper безопасные удержано ядро system software distribution packages upgrade held back kernel safe sistema atualizações do sistema pacotes flatpak apps firmware прошивки приложения", crate::updpage::tab), // i18n-ok
            tab("diag", "состояние", "gauge", "состояние диагностика здоровье память процессы версии журнал отчёт проверка зависимости diagnostics health status memory processes versions log report doctor dependencies", crate::diagtab::tab_diag), // i18n-ok
            tab("changed", "изменённое", "redo", "изменённое отличается заводского сброс вернуть настройки changed differs factory default reset settings alterado diferente padrão redefinir configurações", crate::setchanged::tab), // i18n-ok
            tab("about", "о шелле", "about", "о шелле версия память about version memory sobre versão memória", tab_about), // i18n-ok
        ],
    ),
];

/// одна строка про вкладку: что на ней и зачем; показывается под заголовком окна. Ключ — id вкладки
pub fn desc(id: &str) -> &'static str {
    match id {
        "color" => "палитра, акцент и прозрачность: цвета всего рабочего стола и программ",
        "wall" => "обои: своя картинка, папка с картинками или рисунок палитры",
        "fonts" => "шрифты шелла, терминала и браузера",
        "look" => "вид деталей: пиксельность, углы, размытие, значки, лёгкий режим",
        "anim" => "как окна и панели появляются и исчезают",
        "power" => "когда блокировать и гасить экран, кофе, профили питания, подсветка клавиатуры",
        "access" => "контраст, меньше движения, работа с клавиатуры и экранным диктором",
        "bar" => "что показывает полоса сверху: модули, форма, часы",
        "dock" => "док с программами: край, размер, прятать, числа на значках",
        "widgets" => "виджеты на рабочем столе: добавить, переставить, настроить",
        "windows" => "как окна расставляются и выглядят: отступы, углы, заголовки",
        "screens" => "мониторы: разрешение, частота, масштаб, поворот",
        "comfort" => "ночной свет: тёплые цвета вечером, по солнцу или по часам",
        "region" => "язык, формат времени и даты, календарь",
        "notif" => "уведомления: где показываются, сколько, не беспокоить",
        "keys" => "клавиши: что делает каждое сочетание, свои сочетания",
        "shots" => "скриншоты и запись экрана: куда сохраняются, звук, частота кадров",
        "games" => "игры: что включается на время игры",
        "clipboard" => "история буфера: вид окна, вкладки, клавиши, что не сохранять",
        "system" => "сеанс: вернуть программы при входе, части Neri в конфиге niri, быстрые действия",
        "startup" => "что запускается при входе: включить или выключить",
        "login" => "экран входа: вид, пользователи, numlock, менеджер входа",
        "mouse" => "скорость и ускорение указателя, тачпад: касание и прокрутка",
        "network" => "сеть: wi-fi, сети рядом, пароль, подключения",
        "privacy" => "приватность: что уходит в сеть, что можно скриптам",
        "history" => "журнал: что менялось и что делали, с отменой там, где она возможна",
        "sound" => "звук: громкость, выход и микрофон, громкость каждой программы",
        "bt" => "bluetooth: устройства, сопряжение, заряд",
        "agents" => "службы: окна паролей, трей, порталы, диски, погода",
        "updates" => "обновления Neri и системы, проверка подписей, откат",
        "diag" => "здоровье рабочего стола: память, версии, нехватка программ, журнал решений",
        "about" => "о Neri: версия, авторы, модули",
        _ => "",
    }
}

/// все вкладки подряд
pub fn tabs() -> impl Iterator<Item = &'static Tab> {
    GROUPS.iter().flat_map(|g| g.1.iter())
}

/// вкладка по ключу (из IPC, лаунчера, `shot settings:<id>`)
pub fn find(id: &str) -> Option<&'static Tab> {
    tabs().find(|t| t.id == id)
}

/// the flat looks (Orbit, neutral): the window is a card sidebar, a big page title, tinted selection (same test as `Ui::flat`)
pub(crate) fn flat() -> bool {
    match MODE.load(std::sync::atomic::Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => look_flat(),
    }
}

/// the look itself is flat (the shell's style, not the Settings window's own)
fn look_flat() -> bool {
    let s = neri_px::style::current();
    !s.bevel && s.corners == neri_px::style::Corners::Round
}

/// 0 = follow the look, 1 = Orbit pages always, 2 = the old pages (the `settingsLook` setting, read at the start of every draw: clicks and the wheel
/// come after a draw, so they see the same answer)
static MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn sync_mode(s: &crate::config::Settings) {
    MODE.store(match s.settings_look.as_str() { "classic" => 2, "auto" => 0, _ => 1 }, std::sync::atomic::Ordering::Relaxed);
}

/// the visible part of the page: the strip of pages makes the flat looks start lower
pub(crate) fn body_of(st: &State, w: i32, h: i32) -> R {
    if flat() { crate::setchrome::body_of(st, w, h) } else { body_rect(w, h, SIDE_W) }
}

/// где рисовать содержимое (видимая часть) — общее для рисования и колеса
pub(crate) fn body_rect(w: i32, h: i32, sw: i32) -> R {
    let fr = R::new(0, 0, w - 6, h - 6);
    R::new(1 + sw + 20, 56, fr.right() - sw - 1 - 48, fr.h - 72)
}

fn side_rect(h: i32, sw: i32) -> R {
    R::new(1, 31, sw, h - 6 - 32)
}

/// ширина колонки вкладок: по самой длинной вкладке на языке интерфейса (немецкие длиннее
/// русских), не уже SIDE_W и не шире SIDE_W + 36; высоты от неё не зависят
fn side_w(ui: &mut Ui, st: &State) -> i32 {
    let longest = GROUPS.iter().flat_map(|g| g.1.iter()).filter(|tb| st.mods_here.shows(tb.id)).map(|tb| ui.w(PX, tb.name)).max().unwrap_or(0);
    // поля колонки 2×8, значок 14 + 7, по 8 у краёв кнопки
    (longest + 16 + 21 + 16).clamp(SIDE_W, SIDE_W + 36)
}

/// прокрутка открытой вкладки (сдвиг запомнен для неё; другая вкладка начинается сверху)
/// the scroll the shot bench (NERI_SHOT_BENCH) forces; -1 = the page's own
pub static BENCH_SCROLL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

pub fn scroll_of(st: &State) -> i32 {
    let b = BENCH_SCROLL.load(std::sync::atomic::Ordering::Relaxed);
    if b >= 0 {
        return b;
    }
    if st.sscroll.1 == st.stab {
        st.sscroll.0
    } else {
        0
    }
}

/// полоса прокрутки: клетки дорожки и бегунок
pub(crate) fn scrollbar(ui: &mut Ui, r: R, view: i32, full: i32, at: i32) {
    let t = ui.t;
    if full <= view {
        return;
    }
    ui.cv.fill(R::new(r.x + 1, r.y, 2, r.h), t.border.alpha(0.5));
    let th = (r.h * view / full).max(18);
    let ty = r.y + (r.h - th) * at / (full - view).max(1);
    ui.cv.fill(R::new(r.x, ty, 4, th), t.red);
}

/// вкладка подходит запросу: все слова запроса есть в её названии (как на экране и по-русски) или в
/// словах-подсказках (на всех языках сразу), без учёта регистра
/// высота поля поиска над списком вкладок
const SEARCH_H: i32 = 36;
/// вкладка в списке слева: модуль есть и она подходит запросу
fn listed(st: &State, tb: &Tab, query: &str) -> bool {
    st.mods_here.shows(tb.id) && tab_matches(tb, query)
}

pub fn tab_matches(tb: &Tab, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let hay = format!("{} {} {}", tb.name, crate::i18n::tr(tb.name), tb.find).to_lowercase();
    q.split_whitespace().all(|w| hay.contains(w)) || crate::setindex::tab_has_hit(tb.id, query)
}

/// вкладки, подходящие запросу, по порядку
pub fn matching(st: &State, query: &str) -> Vec<&'static Tab> {
    tabs().filter(|tb| st.mods_here.shows(tb.id) && tab_matches(tb, query)).collect()
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    sync_mode(&st.set);
    // the first-run wizard keeps its own layout and look
    let wizard = st.welcome.is_some();
    if wizard {
        // the wizard keeps the old pages' helpers too
        MODE.store(2, std::sync::atomic::Ordering::Relaxed);
    }
    neri_px::ui::SETTINGS_POLISH.store(flat() && !wizard, std::sync::atomic::Ordering::Relaxed);
    // the Orbit design in a pixel look: the style and the colour roles of the window are Orbit's for the time of the draw (the accent, the palette
    // and light/dark stay the person's), then everything is put back
    let saved = (neri_px::style::current(), ui.cv.style, ui.t, neri_px::gfx::vector_icons());
    let own = flat() && !look_flat() && !wizard;
    if own {
        neri_px::style::set(neri_px::style::Style::ORBIT);
        ui.cv.style = neri_px::style::Style::ORBIT;
        ui.t = orbit_theme(&ui.t);
        neri_px::gfx::set_vector_icons(true);
    }
    draw_window(ui, st, w, h);
    crate::ask::overlay(ui, st, w, h);
    if own {
        neri_px::style::set(saved.0);
        ui.cv.style = saved.1;
        ui.t = saved.2;
        neri_px::gfx::set_vector_icons(saved.3);
    }
    neri_px::ui::SETTINGS_POLISH.store(false, std::sync::atomic::Ordering::Relaxed);
}

fn draw_window(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if st.welcome.is_some() {
        // the first-run wizard keeps its own 800x600 layout, centred in the larger settings window
        let (dx, dy) = ((w - WELCOME.0) / 2, (h - WELCOME.1) / 2);
        ui.cv.ox += dx;
        ui.cv.oy += dy;
        crate::welcome::draw(ui, st, WELCOME.0, WELCOME.1);
        ui.cv.ox -= dx;
        ui.cv.oy -= dy;
        return;
    }
    let t = ui.t;
    let fr = R::new(0, 0, w - 6, h - 6);
    ui.frame(fr, false);
    let sub = crate::tf!("Neri {} · {:.0} МБ", "Neri {} · {:.0} MB", "Neri {} · {:.0} MB", neri_px::brand::VERSION, st.rss);
    let flat = flat();
    if flat {
        // Orbit: the sidebar card and the big header are drawn by setchrome.rs
        crate::setchrome::side(ui, st, h, &sub);
        let searching = !st.search_field.text.trim().is_empty();
        let tb = find(st.stab).unwrap_or(&GROUPS[0].1[0]);
        let tx = crate::setchrome::head(ui, if searching { "поиск" } else { tb.name }, if searching { "" } else { desc(tb.id) }, w);
        // controls beside the title (the widgets page: edit the desktop)
        if tb.id == "widgets" && !searching {
            let label = crate::setchrome::cap((ui.tr)("расставить"));
            let bw = ui.w(PX, "расставить") + 40;
            ui.button(R::new(tx + 24, 16, bw, 28), &label, "drag", Tone::Plain, false, true, Act::SEdit);
        }
        crate::setchrome::strip(ui, st, w);
    } else {
        ui.header(R::new(1, 1, fr.w - 2, 30), "gear", "настройки", &sub);
    }
    // за заголовок окно двигается (крестик зарегистрирован позже — он сверху)
    let bar_y = if flat { 16 } else { 5 };
    let bar_h = if flat { 28 } else { 22 };
    ui.zone(R::new(1, 1, fr.w - 2, if flat { 74 } else { 30 }), Act::MDrag, Cur::Default);
    ui.ghost(R::new(fr.right() - 36, if flat { 14 } else { 5 }, if flat { 28 } else { 24 }, if flat { 28 } else { 22 }), "close", Act::CloseModal);
    // «отменить»: последнее изменение настроек (снимки в памяти, Ctrl+Z); слева от «сбросить страницу»
    let undo_w = if st.set_history.is_empty() { 0 } else { ui.w(PX, "отменить") + 40 };
    if undo_w > 0 {
        let page = if crate::config::page_keys(st.stab).is_empty() || !st.search_field.text.trim().is_empty() { 0 } else { 190 };
        ui.button(R::new(fr.right() - 42 - undo_w - page - 8, bar_y, undo_w, bar_h), "отменить", "reboot", Tone::Ghost, false, true, Act::SettingsUndo);
    }
    // «сбросить страницу»: у страниц с ключами настроек; первый щелчок спрашивает, второй (пять секунд) сбрасывает
    if !crate::config::page_keys(st.stab).is_empty() && st.search_field.text.trim().is_empty() {
        let label = "сбросить страницу";
        let bw = (ui.w(PX, label) + 40).min(fr.w - 330);
        ui.button(R::new(fr.right() - 42 - bw, bar_y, bw, bar_h), label, "reboot", Tone::Ghost, false, true, Act::SCycle("reset_page"));
    }
    // вкладки группами; список длиннее окна — листается колесом (flat looks: setchrome.rs)
    let sw = if flat { 0 } else { side_w(ui, st) };
    let side = side_rect(h, sw);
    if !flat {
        ui.cv.fill(side, t.panel.alpha(0.5));
        ui.cv.fill(R::new(side.right(), side.y, 1, side.h), t.border);
        ui.zone(side, Act::SSideScroll, Cur::Default);
        // поиск по вкладкам над списком: пишешь «ночь», «часы», «blur» — остаются подходящие вкладки
        let query = st.search_field.text.clone();
        let focused = st.field_focus == Some("set_search");
        ui.field(R::new(side.x + 8, side.y + 6, side.w - 16, 24), &st.search_field, "поиск", focused, false, Act::SField("set_search"));
        if !query.trim().is_empty() {
            // крестик в поле: очистить запрос одним щелчком
            ui.ghost(R::new(side.right() - 30, side.y + 8, 20, 20), "close", Act::SCycle("search_clear"));
        }
            ui.cv.push_clip(R::new(side.x, side.y + SEARCH_H, side.w, side.h - SEARCH_H));
        let mut y = side.y + SEARCH_H + 8 - st.stab_scroll;
        // раскрыта группа открытой вкладки (щелчок по другой группе открывает её первую вкладку); при поиске — все, где есть совпадения.
        // Так список всегда умещается в окно: пять заголовков и вкладки одной группы, а не тридцать строк с прокруткой
        let searching = !query.trim().is_empty();
        for (gname, tabs) in GROUPS {
            let Some(first) = tabs.iter().find(|tb| listed(st, tb, &query)) else { continue };
            let open = searching || tabs.iter().any(|tb| tb.id == st.stab);
            let hr = R::new(side.x + 6, y, side.w - 12, HEAD_H + 2);
            let hov = ui.hover(hr);
            if hov {
                ui.cv.pxbox(hr, &BoxStyle::new(t.surface_hi.alpha(0.4), crate::theme::CLEAR));
            }
            ui.cv.icon(if open { "down" } else { "right" }, side.x + 10, y + 5, 1, if open { t.red } else { t.text_faint });
            ui.text_in(PX, R::new(side.x + 26, y, side.w - 36, HEAD_H), gname, if open { t.text } else { t.text_dim });
            if !open {
                ui.zone(hr, Act::STab(first.id), Cur::Pointer);
            }
            y += HEAD_H + 2;
            if !open {
                y += 2;
                continue;
            }
            // вкладки модулей, которых нет (скриншоты без neri-shot, экран входа без neri-greet), прячутся
            for tb in tabs.iter().filter(|tb| listed(st, tb, &query)) {
                let r = R::new(side.x + 8, y, side.w - 16, ROW_H - 2);
                // подложка и нажатие — от кнопки; значок и имя — от левого края, чтобы значки стояли одним столбцом
                let on = st.stab == tb.id;
                ui.button(r, "", "", Tone::Ghost, on, true, Act::STab(tb.id));
                let c = if on { t.text_hi } else { t.text };
                ui.cv.icon(tb.icon, r.x + 8, r.y + (r.h - 14) / 2, 2, if on { t.text_hi } else { t.text_dim });
                ui.text_in(PX, R::new(r.x + 31, r.y, r.w - 35, r.h), tb.name, c);
                if st.stab == tb.id {
                    ui.cv.fill(R::new(r.x - 8, r.y, 3, r.h), t.red);
                }
                y += ROW_H;
            }
            y += 8;
        }
        let side_full = y + st.stab_scroll - side.y;
        st.stab_h.set(side_full);
        ui.cv.pop_clip();
        scrollbar(ui, R::new(side.right() - 5, side.y + 2, 4, side.h - 4), side.h, side_full, st.stab_scroll);
    }
    // содержимое: фон-зона для колеса, вкладка со сдвигом, полоса прокрутки справа
    let body = body_of(st, w, h);
    let tb = find(st.stab).unwrap_or(&GROUPS[0].1[0]);
    // the search results scroll on their own: the page behind them keeps its place, and a page scrolled by hand never moves the results
    let searching = !st.search_field.text.trim().is_empty();
    let own = tb.own_scroll && !searching;
    let off = if own { 0 } else if searching { st.search_scroll } else { scroll_of(st) };
    let wx = if flat { crate::setchrome::BODY_X - 10 } else { side.right() + 1 };
    ui.zone(R::new(wx, 31, fr.right() - wx - 2, fr.h - 32), Act::SScroll, Cur::Default);
    // что на этой вкладке и зачем: одна строка под заголовком окна
    if !flat && st.search_field.text.trim().is_empty() {
        let d = (ui.tr)(desc(tb.id)).to_string();
        let d = ui.f.elide(PX, &d, body.w);
        ui.text_in(PX, R::new(body.x, 32, body.w, 16), &d, t.text_faint);
    }
    if flat {
        ui.cv.push_clip(R::new(body.x - 16, body.y - 10, body.w + 32, body.h + 14));
    } else {
        ui.cv.push_clip(R::new(body.x - 4, body.y - 4, body.w + 8, body.h + 8));
    }
    ui.cv.reach = i32::MIN;
    // page switch (Orbit): the shared page motion of the tab group: the page fades in from 0.55 and slides 12 px from the side the person is going
    // to (down the sidebar: from the right), and its sections come in one after another (stagger, setchrome::section). The first draw and
    // the single frames of `shot` show the finished page
    let (fx_alpha, fx_dx) = if flat {
        let was = st.page_fx.get();
        let (at, from) = match was {
            Some((id, at)) if id == st.stab => (at, None),
            Some((old, _)) => (Instant::now(), Some(old)),
            None => (Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or_else(Instant::now), None),
        };
        // the page the person came from decides the side: the pages are ordered as the sidebar lists them
        let order = |id: &str| GROUPS.iter().flat_map(|g| g.1.iter()).position(|x| x.id == id).unwrap_or(0) as i32;
        let dir = from.map_or_else(|| st.page_dir.get(), |old| (order(tb.id) - order(old)).signum());
        st.page_dir.set(dir);
        st.page_fx.set(Some((tb.id, at)));
        // the same motion as every other page: the speed, the group's multiplier and the spring of the person's settings
        let m = crate::orbitkit::motion(st, "windows", neri_px::motion::Group::Tab);
        let dur = m.fast(neri_px::motion::Group::Tab);
        let el = at.elapsed().as_secs_f32() * 1000.0;
        let wait = m.stagger(neri_px::motion::STAGGER_ROWS, neri_px::motion::Group::Tab);
        if dur > 0.0 && el < dur + wait {
            ui.anim = true;
        }
        crate::setchrome::stagger_set(el, dur, m.stagger(1, neri_px::motion::Group::Tab));
        let f = m.page_dir(el, dur, dir);
        (f.alpha, f.dx.round() as i32)
    } else {
        (1.0, 0)
    };
    let was_opacity = ui.cv.opacity;
    ui.cv.opacity = was_opacity * fx_alpha;
    let z0 = ui.zones.len();
    if st.search_field.text.trim().is_empty() {
        let pg = R::new(body.x + fx_dx, body.y - off, body.w, body.h);
        if flat {
            if crate::setchrome::sect_begin(tb.id, pg.y, (pg.x, pg.w)) {
                // first draw of a page: once invisibly, to learn where its sections end (the cards behind them)
                ui.cv.push_clip(R::new(0, 0, 0, 0));
                (tb.draw)(ui, st, pg);
                ui.cv.pop_clip();
                crate::setchrome::sect_end(ui.cv.reach);
                ui.cv.reach = i32::MIN;
                ui.zones.truncate(z0);
                crate::setchrome::sect_begin(tb.id, pg.y, (pg.x, pg.w));
            }
            (tb.draw)(ui, st, pg);
            if crate::setchrome::sect_end(ui.cv.reach) {
                ui.anim = true;
            }
        } else {
            (tb.draw)(ui, st, pg);
        }
    } else {
        crate::setindex::draw_results(ui, st, R::new(body.x, body.y - off, body.w, body.h));
    }
    // отмеченные строки: настройка не заводская — точка слева; правый щелчок по строке возвращает её (setclick.rs)
    let changed = st.set.modified_set();
    let marks: Vec<R> = ui.zones[z0..].iter().filter(|z| z.act.setting_key().and_then(|k| st.set.json_key(k)).is_some_and(|k| changed.contains(&k))).map(|z| z.r).collect();
    for r in marks {
        ui.cv.fill(R::new(r.x - 4, r.y + 3, 3, r.h.min(16) - 6), t.red);
    }
    // кольцо фокуса обхода клавишей Tab (a11y.rs): рамка выбранного элемента, на обоих окнах — видно при любой палитре
    st.a11y_ring.set(None);
    if let Some(n) = st.a11y_focus.and_then(|i| st.a11y_nodes.borrow().get(i).cloned()) {
        let l = ui.cv.logical(n.rect);
        let r = R::new(l.x - 3, l.y - 3, l.w + 6, l.h + 6);
        ui.cv.outline(r, t.text_hi, 2);
        ui.cv.outline(r.inset(2), t.bg, 1);
        st.a11y_ring.set(Some(n.rect));
    }
    ui.cv.opacity = was_opacity;
    let full = if own { body.h } else { ui.cv.reach.saturating_add(off + 12 - body.y).max(body.h) };
    st.sscroll_h.set(full);
    ui.cv.pop_clip();
    scrollbar(ui, R::new(body.right() + 18, body.y, 4, body.h), body.h, full, off);
}

impl App {
    /// колесо над вкладкой: листать, если есть куда (true — пролистали)
    pub fn settings_scroll(&mut self, d: i32) -> bool {
        let (w, h) = SIZE;
        let (view, own) = match &self.st.welcome {
            Some(wz) => (crate::welcome::body_rect(wz, WELCOME.0, WELCOME.1).h, wz.own_scroll()),
            None => (body_of(&self.st, w, h).h, find(self.st.stab).is_some_and(|t| t.own_scroll) && self.st.search_field.text.trim().is_empty()),
        };
        let max = (self.st.sscroll_h.get() - view).max(0);
        if max == 0 || own {
            return false;
        }
        if !self.st.search_field.text.trim().is_empty() && self.st.welcome.is_none() {
            self.st.search_scroll = (self.st.search_scroll + d * WHEEL).clamp(0, max);
        } else {
            let at = (scroll_of(&self.st) + d * WHEEL).clamp(0, max);
            self.st.sscroll = (at, self.st.stab);
        }
        self.dirty(&SKind::Modal);
        true
    }

    /// колесо над списком вкладок
    pub fn settings_side_scroll(&mut self, d: i32) {
        let h = SIZE.1;
        let max = (self.st.stab_h.get() - side_rect(h, SIDE_W).h).max(0);
        self.st.stab_scroll = (self.st.stab_scroll + d * WHEEL).clamp(0, max);
        self.dirty(&SKind::Modal);
    }
}

pub fn title(ui: &mut Ui, x: i32, y: i32, w: i32, s: &str) -> i32 {
    let t = ui.t;
    if flat() {
        return crate::setchrome::section(ui, x, y, w, s);
    }
    ui.cv.fill(R::new(x, y + 7, 6, 6), t.red);
    ui.text_in(PX, R::new(x + 14, y, w - 14, 20), s, t.text);
    ui.cv.fill(R::new(x, y + 24, w, 1), t.border);
    y + 34
}

/// card anatomy of the Orbit pages (DESIGN-RULES.md): a glass plate with a 1 px soft border, 16 px padding, the caption (small, dim) on top.
/// Draw it first, then the rows inside at `y` (returned), x = r.x + CARD_PAD, width = r.w - 2 * CARD_PAD. Flat looks only; the others get the old caption
pub(crate) const CARD_PAD: i32 = 16;
pub fn card(ui: &mut Ui, r: R, caption: &str) -> i32 {
    let t = ui.t;
    if !flat() {
        return title(ui, r.x, r.y, r.w, caption);
    }
    ui.cv.pxbox(r, &BoxStyle::new(t.surface.alpha(0.55), t.border.alpha(0.45)));
    ui.text_in(PX, R::new(r.x + CARD_PAD, r.y + 10, r.w - 2 * CARD_PAD, 18), caption, t.text_dim);
    r.y + 36
}

/// число в пикселях: ‹ значение › — щелчок по стрелке или колесо меняют на шаг
pub fn num_btn(ui: &mut Ui, r: R, label: &str, v: i32, key: &'static str) {
    let t = ui.t;
    if flat() {
        // a row: the label on the left, a chip with ‹ value › on the right
        let cw = 124.min(r.w / 2);
        let chip = R::new(r.right() - cw, r.y, cw, r.h);
        let hov = ui.hover(r);
        if hov {
            ui.cv.pxbox(r, &BoxStyle { notch: 1, ..BoxStyle::new(t.surface_hi.alpha(0.3), crate::theme::CLEAR) });
        }
        ui.text_in(PX, R::new(r.x, r.y, r.w - cw - 14, r.h), label, t.text);
        ui.cv.pxbox(chip, &BoxStyle { notch: 1, ..BoxStyle::new(t.surface.alpha(0.6), if hov { t.red.alpha(0.6) } else { t.border.alpha(0.6) }) });
        ui.zone(r, Act::SNum(key, 1), Cur::Pointer);
        let (l, rr) = (R::new(chip.x + 2, chip.y, 24, chip.h), R::new(chip.right() - 26, chip.y, 24, chip.h));
        for (b, icon) in [(l, "left"), (rr, "right")] {
            ui.cv.icon_in(icon, b, 2, if ui.hover(b) { t.text_hi } else { t.red });
        }
        ui.zone(l, Act::SNum(key, -1), Cur::Pointer);
        ui.zone(rr, Act::SNum(key, 1), Cur::Pointer);
        ui.cv.text_center(ui.f, PX, R::new(l.right(), chip.y, rr.x - l.right(), chip.h), &format!("{v}"), t.text_hi);
        return;
    }
    let hov = ui.hover(r);
    ui.cv.pxbox(r, &BoxStyle::new(if hov { t.surface_hi } else { t.surface }, if hov { t.red } else { t.border }).bevel(true));
    ui.text_in(PX, R::new(r.x + 8, r.y, r.w - 84, r.h), label, t.text_dim);
    ui.zone(r, Act::SNum(key, 1), Cur::Pointer);
    let (l, rr) = (R::new(r.right() - 72, r.y + 2, 16, r.h - 4), R::new(r.right() - 18, r.y + 2, 16, r.h - 4));
    for (b, icon) in [(l, "left"), (rr, "right")] {
        ui.cv.icon(icon, b.x + 1, b.cy() - 7, 2, if ui.hover(b) { t.ember } else { t.red });
    }
    ui.zone(l, Act::SNum(key, -1), Cur::Pointer);
    ui.zone(rr, Act::SNum(key, 1), Cur::Pointer);
    ui.cv.text_center(ui.f, PX, R::new(l.right(), r.y, rr.x - l.right(), r.h), &format!("{v}"), t.text);
}

/// кнопка выбора: подпись слева, значение справа; подписи — всё место, что значение не заняло
pub fn opt_btn(ui: &mut Ui, r: R, label: &str, val: &str, act: Act) {
    let t = ui.t;
    if flat() {
        // a row: the label on the left, the value in a combo chip with a chevron on the right (the whole row is the click)
        let hov = ui.hover(r);
        if hov {
            ui.cv.pxbox(r, &BoxStyle { notch: 1, ..BoxStyle::new(t.surface_hi.alpha(0.3), crate::theme::CLEAR) });
        }
        let lw = ui.w(PX, label);
        let tv = (ui.tr)(val).to_string();
        let vw = ui.f.width(PX, &tv);
        let cw = (vw + 40).clamp(96, (r.w - lw - 24).max(96)).min(r.w * 3 / 5);
        let chip = R::new(r.right() - cw, r.y, cw, r.h);
        ui.text_in(PX, R::new(r.x, r.y, r.w - cw - 14, r.h), label, t.text);
        ui.cv.pxbox(chip, &BoxStyle { notch: 1, ..BoxStyle::new(t.surface.alpha(0.6), if hov { t.red.alpha(0.6) } else { t.border.alpha(0.6) }) });
        let v = ui.f.elide(PX, &tv, cw - 40);
        ui.cv.text_in(ui.f, PX, R::new(chip.x + 12, chip.y, cw - 36, chip.h), &v, t.text_hi);
        ui.cv.icon_in("down", R::new(chip.right() - 26, chip.y, 22, chip.h), 2, t.text_dim);
        ui.zone(r, act, Cur::Pointer);
        return;
    }
    let hov = ui.hover(r);
    ui.cv.pxbox(r, &BoxStyle::new(if hov { t.surface_hi } else { t.surface }, if hov { t.red } else { t.border }).bevel(true));
    // значение не наезжает на подпись: длинное — с многоточием, подписи — не меньше трети
    let lw = ui.f.width(PX, (ui.tr)(label)).min(r.w / 3);
    let room = r.w - 32 - lw - 12;
    let tv = (ui.tr)(val).to_string();
    let v = if ui.f.width(PX, &tv) > room { ui.f.elide(PX, &tv, room) } else { tv };
    let vw = ui.f.width(PX, &v);
    ui.text_in(PX, R::new(r.x + 8, r.y, r.w - 32 - vw - 12, r.h), label, t.text_dim);
    ui.cv.text_right(ui.f, PX, R::new(r.x, r.y, r.w - 24, r.h), &v, t.text);
    ui.cv.icon("right", r.right() - 18, r.cy() - 7, 2, t.red);
    ui.zone(r, act, Cur::Pointer);
}

/// следующее значение из ряда (после последнего — первое)
pub fn step_in(list: &[i32], cur: i32) -> i32 {
    list.iter().copied().find(|v| *v > cur).unwrap_or(list[0])
}

pub(crate) fn cycle<'a>(list: &[(&'a str, &'a str)], cur: &str) -> &'a str {
    let i = list.iter().position(|x| x.0 == cur).map(|i| (i + 1) % list.len()).unwrap_or(0);
    list[i].0
}

impl App {
    /// что есть в системе для открытой вкладки: игры (gamemode, ntsync…), skwd-wall для обоев.
    /// При открытии вкладки и настроек — не в каждом кадре
    pub fn tab_probe(&mut self) {
        match self.st.stab {
            "games" => {
                self.st.game_probe = crate::gameboost::probe();
                crate::games::load_async(self.tx.clone());
            }
            "system" => self.st.niri_link = crate::niricfg::status(),
            // страница «сеть» сама просит данные при любом входе (клик, поиск, `neri open`, плашка Wi-Fi): без этого она вечно «читает»
            "network" => crate::net::refresh_wifi(self.tx.clone()),
            "wall" => self.st.skwd_here = crate::skwd::installed(),
            "updates" => {
                // новая страница: что ждёт (neri-updates) и, как раньше, выпуски самого Neri
                let tx = self.tx.clone();
                crate::updpage::start(&mut self.st, tx.clone(), false);
                crate::sysupd::start(&mut self.st, tx, false);
            }
            "phone" => {
                let tx = self.tx.clone();
                crate::phone::start(&mut self.st, tx);
            }
            "login" => self.st.login_probe = crate::login::probe(),
            "diag" => self.st.diag = Some(crate::diagtab::collect()),
            "look" if self.st.sets.is_none() => self.sets_load(),
            _ => {}
        }
    }

    pub fn settings_key(&mut self, e: &KeyEvent) {
        // an open confirm card takes every key first
        if self.ask_key(e) {
            return;
        }
        if self.keys_key(e) {
            return;
        }
        // открыт список шрифтов: Esc — назад, к вкладке (поле поиска Esc просто снимает фокус),
        // стрелки — по списку, а не по вкладкам
        if self.st.font_pick.is_some() && self.st.stab == "fonts" && self.st.field_focus.is_none() && self.st.a11y_focus.is_none() {
            match e.keysym {
                Keysym::Escape => {
                    self.settings_click(&Act::SFontClose);
                    return;
                }
                Keysym::Down | Keysym::Up => {
                    self.settings_scroll(if e.keysym == Keysym::Down { WHEEL } else { -WHEEL });
                    return;
                }
                _ => {}
            }
        }
        // the colour picker under a colour field takes the arrows, Tab and Esc while it is on screen and no text field has the focus
        if self.st.field_focus.is_none() && self.colour_key(e) {
            return;
        }
        // type to search: a letter or digit typed with nothing focused goes into the search field (no click needed first)
        if self.st.field_focus.is_none()
            && self.st.welcome.is_none()
            && self.st.a11y_focus.is_none()
            && !self.mods.ctrl
            && !self.mods.alt
            && !self.mods.logo
            && e.utf8.as_deref().is_some_and(|u| u.chars().next().is_some_and(|c| !c.is_control() && !c.is_whitespace()))
        {
            // на странице выбора шрифтов буквы — в её поиск, а не в поиск по настройкам
            let target = if self.st.font_pick.is_some() && self.st.stab == "fonts" { "font_find" } else { "set_search" };
            self.st.field_focus = Some(target);
            let mods = self.mods;
            if target == "font_find" {
                if let Some(p) = self.st.font_pick.as_mut() {
                    App::edit_field(&mut p.find, e, &mods);
                }
            } else {
                App::edit_field(&mut self.st.search_field, e, &mods);
                self.st.search_scroll = 0;
            }
            self.dirty(&SKind::Modal);
            return;
        }
        // Tab, Enter, стрелки: обход окна с клавиатуры (a11y.rs); в поле ввода Tab не нужен — там своё
        if self.st.field_focus.is_none() && self.a11y_key(e) {
            return;
        }
        // Ctrl+Z вне полей ввода: отменить последнее изменение
        if self.st.field_focus.is_none() && self.mods.ctrl && matches!(e.keysym, Keysym::z | Keysym::Z) {
            self.settings_click(&Act::SettingsUndo);
            return;
        }
        if self.st.field_focus == Some("cp_hex") {
            match e.keysym {
                Keysym::Return | Keysym::KP_Enter => self.colour_hex_key(e, true),
                Keysym::Escape => self.st.field_focus = None,
                Keysym::Tab | Keysym::ISO_Left_Tab => {
                    self.st.field_focus = None;
                    self.colour_key(e);
                }
                _ => self.colour_hex_key(e, false),
            }
            self.dirty(&SKind::Modal);
            return;
        }
        if let Some(f) = self.st.field_focus {
            match e.keysym {
                Keysym::Up | Keysym::Down if f == "set_search" => {
                    let q = self.st.search_field.text.trim().to_string();
                    let n = crate::setindex::search(&q).len().min(40);
                    if n > 0 {
                        let cur = crate::setindex::selected(&self.st, &q, n);
                        let next = neri_px::list::step(cur, n, e.keysym == Keysym::Down);
                        self.st.search_sel = (q, next);
                        // the list follows the selection down and up
                        let view = body_of(&self.st, SIZE.0, SIZE.1).h;
                        let max = (self.st.sscroll_h.get() - view).max(0);
                        self.st.search_scroll = crate::setindex::scroll_to_show(next, self.st.search_scroll, view).clamp(0, max);
                        self.dirty(&SKind::Modal);
                    }
                }
                Keysym::Escape => {
                    if f == "set_search" {
                        self.st.search_field.set("");
                    }
                    self.st.field_focus = None;
                }
                Keysym::Return | Keysym::KP_Enter => {
                    if f == "set_search" {
                        // Enter открывает первую подходящую вкладку
                        let q = self.st.search_field.text.clone();
                        let hits = crate::setindex::search(&q);
                        let at = crate::setindex::selected(&self.st, q.trim(), hits.len().min(40));
                        let first = hits.get(at).map(|e| e.tab).or_else(|| matching(&self.st, &q).first().map(|t| t.id));
                        if let Some(id) = first {
                            self.st.stab = id;
                            self.st.sscroll = (0, id);
                            self.st.search_field.set("");
                            self.tab_probe();
                        }
                        self.st.field_focus = None;
                    } else if f == "font_find" {
                        let pick = self.st.font_pick.as_ref().and_then(|p| {
                            let q = p.find.text.trim().to_string();
                            let key = p.key;
                            (!q.is_empty()).then(|| crate::fonttab::choices(key, &q).into_iter().nth(2)).flatten().map(|(v, _)| (key, v))
                        });
                        if let Some((key, v)) = pick {
                            self.font_choose(key, &v);
                        }
                    } else if f == "hex" {
                        self.apply_hex();
                    } else if f == "bar_name" {
                        self.settings_click(&Act::SBarSave);
                    } else if f == "wcat_q" {
                        self.st.field_focus = None;
                    } else if f == "float_apps" {
                        self.settings_click(&Act::SCycle("float_apply"));
                    } else if f == "notif_always_drop" {
                        self.settings_click(&Act::SCycle("drop_apply"));
                    } else if f == "notif_muted" {
                        self.settings_click(&Act::SCycle("muted_apply"));
                    } else if f == "cast_hide" {
                        self.settings_click(&Act::SCycle("cast_apply"));
                    } else if f == "rec_dir" {
                        self.settings_click(&Act::SCycle("rec_dir_apply"));
                    } else if f == "shot_dir" {
                        self.settings_click(&Act::SCycle("shot_dir_apply"));
                    } else if f == "game_apps" {
                        self.settings_click(&Act::SCycle("game_apply"));
                    } else if f == "night_geo" {
                        self.settings_click(&Act::SCycle("geo_apply"));
                    } else if f == "weather_city" {
                        self.settings_click(&Act::SCycle("weather_apply"));
                    } else if f == "kb_layout" {
                        self.settings_click(&Act::SCycle("kb_apply"));
                    } else if f == "keys_q" {
                        self.st.field_focus = None;
                    } else if f == "key_name" {
                        self.st.field_focus = Some("key_cmd");
                    } else if f == "key_cmd" {
                        self.settings_click(&Act::KeyAdd);
                    } else if f == "w_pass" {
                        self.settings_click(&Act::WInstall);
                    } else {
                        self.settings_click(&Act::SCycle("wall_apply"));
                    }
                }
                _ => {
                    let mods = self.mods;
                    let before = if f == "set_search" { Some(self.st.search_field.text.clone()) } else { None };
                    let field = match f {
                        "hex" => &mut self.st.hex,
                        "shot_dir" => &mut self.st.shot_field,
                        "rec_dir" => &mut self.st.rec_field,
                        "float_apps" => &mut self.st.float_field,
                        "wcat_q" => &mut self.st.wcat_field,
                        "bar_name" => &mut self.st.bar_name,
                        "notif_muted" => &mut self.st.muted_field,
                        "notif_always_drop" => &mut self.st.drop_field,
                        "cast_hide" => &mut self.st.cast_field,
                        "key_cmd" => &mut self.st.keys.cmd,
                        "key_name" => &mut self.st.keys.name,
                        "game_apps" => &mut self.st.game_field,
                        "night_geo" => &mut self.st.geo_field,
                        "weather_city" => &mut self.st.weather_field,
                        "font_find" => match self.st.font_pick.as_mut() {
                            Some(p) => &mut p.find,
                            None => &mut self.st.search_field,
                        },
                        "set_search" => &mut self.st.search_field,
                        "kb_layout" => &mut self.st.keys.lay,
                        "keys_q" => &mut self.st.keys.q,
                        "w_pass" => match self.st.welcome.as_mut() {
                            Some(w) => &mut w.pass,
                            None => &mut self.st.wall_field,
                        },
                        _ => &mut self.st.wall_field,
                    };
                    App::edit_field(field, e, &mods);
                    // a new query starts at the top of its results, not wherever the last list was scrolled
                    if before.is_some_and(|b| b != self.st.search_field.text) {
                        self.st.search_scroll = 0;
                    }
                }
            }
            self.dirty(&SKind::Modal);
            return;
        }
        // первая настройка: Enter и Tab — по шагам, Esc закрывает
        if let Some(at) = self.st.welcome.as_ref().map(|w| w.step) {
            match e.keysym {
                // Esc спрашивает, а вопрос Esc и Enter просто убирают: случайно не закрыть
                Keysym::Escape => {
                    let asking = self.st.welcome.as_ref().is_some_and(|w| w.ask);
                    self.settings_click(&if asking { Act::WLeave(0) } else { Act::CloseModal });
                    return;
                }
                Keysym::Return | Keysym::KP_Enter => {
                    let asking = self.st.welcome.as_ref().is_some_and(|w| w.ask);
                    self.settings_click(&if asking { Act::WLeave(0) } else { Act::WNext });
                    return;
                }
                Keysym::Tab | Keysym::ISO_Left_Tab => {
                    let back = e.keysym == Keysym::ISO_Left_Tab || self.mods.shift;
                    self.settings_click(&if back { Act::WStep(at.saturating_sub(1)) } else { Act::WStep(at + 1) });
                    return;
                }
                _ => {}
            }
        }
        match e.keysym {
            Keysym::Escape => self.close_modal(),
            Keysym::Tab | Keysym::ISO_Left_Tab | Keysym::Down | Keysym::Up => {
                let back = e.keysym == Keysym::ISO_Left_Tab || e.keysym == Keysym::Up || self.mods.shift;
                let ids: Vec<&'static str> = tabs().filter(|t| self.st.mods_here.shows(t.id)).map(|t| t.id).collect();
                let n = ids.len();
                let i = ids.iter().position(|x| *x == self.st.stab).unwrap_or(0);
                self.st.stab = ids[if back { (i + n - 1) % n } else { (i + 1) % n }];
                self.tab_probe();
            }
            // листать вкладку: страница, начало, конец
            Keysym::Page_Down | Keysym::Page_Up => {
                let page = (body_of(&self.st, SIZE.0, SIZE.1).h - 40) / WHEEL;
                self.settings_scroll(if e.keysym == Keysym::Page_Down { page } else { -page });
            }
            Keysym::Home => {
                self.settings_scroll(-1000);
            }
            Keysym::End => {
                self.settings_scroll(1000);
            }
            _ => {}
        }
        if self.st.modal == Some(Modal::Settings) {
            self.dirty(&SKind::Modal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab_of(id: &str) -> &'static Tab {
        find(id).expect(id)
    }

    /// поиск по вкладкам: пустой запрос — все; слова — на любом языке из подсказок; все слова сразу; регистр не важен
    #[test]
    fn the_search_finds_tabs_by_their_words() {
        let system = tab_of("system");
        assert!(tab_matches(system, ""));
        assert!(tab_matches(system, "   "));
        assert!(tab_matches(system, "night"));
        assert!(tab_matches(system, "NIGHT Light"));
        assert!(tab_matches(system, "ночной")); // i18n-ok
        assert!(!tab_matches(system, "night zzz"));
        assert!(!tab_matches(system, "wallpaper"));
        // другая вкладка по своему слову
        assert!(tab_matches(tab_of("games"), "proton"));
        assert!(!tab_matches(tab_of("games"), "night"));
    }

    /// у каждого слова из подсказок есть хотя бы одна вкладка, а запрос «настрой» не пуст: поиск не тупик
    #[test]
    fn every_tab_can_be_found_by_its_own_name() {
        for tb in tabs() {
            assert!(tab_matches(tb, tb.name), "{} is not found by its own name", tb.id);
            assert!(tab_matches(tb, tb.id) || tab_matches(tb, tb.name), "{}", tb.id);
        }
    }
}

/// the colours of the Orbit design built from the person's own theme: their accent, their light or dark, their glass and readability guard
fn orbit_theme(t: &neri_px::theme::Theme) -> neri_px::theme::Theme {
    use neri_px::tokens::Roles;
    let roles = Roles::from_accent(t.red, None, t.light);
    let mut o = neri_px::theme::Theme::from_roles(&roles, t.glass.max(0.5), 1.0);
    o.plate_floor = t.plate_floor;
    o
}
