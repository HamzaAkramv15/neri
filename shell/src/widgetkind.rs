// Реестр видов виджетов: одна таблица вместо списков, разбросанных по десятку файлов. Вид — это имя (русская строка, как везде в шелле),
// размеры трёх классов, то, что ему нужно от шелла (`needs`: тик раз в секунду, погода, плеер), умолчания нового виджета и функция
// рисования одной и той же сигнатуры. Всё, что раньше перечисляло виды вручную (список «добавить», размеры, тик, нужна ли погода, нужен ли
// плеер, мастер первой настройки, подпись в режиме расстановки), теперь спрашивает эту таблицу. Новый вид — строка здесь и функция рисования.

use crate::app::State;
use crate::config::Widget;
use crate::gfx::{C, R};
use crate::ui::Ui;
use crate::widgets as w;

/// что виджету нужно от шелла: по этому тик, опрос погоды и плеера включаются только когда такой виджет включён
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Need {
    /// перерисовка раз в секунду (часы с секундами, живые графики)
    Seconds,
    /// опрос погоды
    Weather,
    /// данные плеера
    Media,
}

/// рисует виджет в прямоугольнике r (весь холст без поля под тень) цветом c; подложку рисует сам вид
pub type DrawFn = fn(&mut Ui, &State, &Widget, R, C);

/// список значений выбора: (значение, имя — русская строка)
pub type Values = &'static [(&'static str, &'static str)];

/// настройка вида: из этих описаний собраны панель в настройках, меню по правой кнопке и переключение щелчком; новая настройка — строка здесь
#[derive(Clone, Copy)]
pub enum Opt {
    /// выбор из списка; key — поле виджета (`source`, `style`, `anim`, `size`, `color`)
    Choice { key: &'static str, label: &'static str, icon: &'static str, values: Values },
    /// включено / выключено; key — `frame`, `label`, `seconds`, `date`
    Toggle { key: &'static str, label: &'static str },
    /// файл скрипта из ~/.config/neri/scripts (имя не переводится)
    Script,
}

const SOURCE: Opt = Opt::Choice { key: "source", label: "источник", icon: "chart", values: w::SOURCES };
const STYLE: Opt = Opt::Choice { key: "style", label: "вид графика", icon: "grid", values: w::STYLES };
const EQUALIZER: Opt = Opt::Choice { key: "style", label: "эквалайзер", icon: "music", values: w::STYLES };
const ANIM: Opt = Opt::Choice { key: "anim", label: "анимация", icon: "eye", values: w::ANIMS };
const LABEL: Opt = Opt::Toggle { key: "label", label: "подпись" };
const SECONDS: Opt = Opt::Toggle { key: "seconds", label: "секунды" };
const DATE: Opt = Opt::Toggle { key: "date", label: "дата" };
/// у всех видов
pub const SIZE: Opt = Opt::Choice { key: "size", label: "размер", icon: "max", values: w::SIZES };
pub const COLOR: Opt = Opt::Choice { key: "color", label: "цвет", icon: "image", values: w::COLORS };
/// стиль подложки виджета: пустое значение — общий из настроек
const PANEL_VALUES: Values = &[("", "как у всех"), ("flat", "плоская"), ("glass", "стекло"), ("frost", "иней"), ("solid", "плотная"), ("pixel", "пиксельный"), ("outline", "контур"), ("glow", "свечение")];
pub const PANEL: Opt = Opt::Choice { key: "panel", label: "стиль подложки", icon: "image", values: PANEL_VALUES };
/// цвет текста, шрифт и (у часов) формат часов: свои у каждого виджета; пусто — как у темы и шелла
pub(crate) const INK_VALUES: Values = &[("", "как в теме"), ("#ffffff", "белый"), ("#111111", "чёрный"), ("#f3e9d2", "тёплый"), ("#d6e4ff", "холодный")];
pub const INK: Opt = Opt::Choice { key: "ink", label: "цвет текста", icon: "image", values: INK_VALUES };
pub(crate) const FONT_VALUES: Values = &[("", "как у шелла"), ("sans", "sans"), ("Neri Slab", "Neri Slab"), ("Neri Medium", "Neri Medium"), ("Neri Thin", "Neri Thin"), ("Neri Condensed", "Neri Condensed"), ("Neri Serif Italic", "Neri Serif Italic"), ("Neri Space Mono", "Neri Space Mono"), ("Neri Mono", "Neri Mono"), ("Neri Mono Bold", "Neri Mono Bold"), ("Monocraft", "Monocraft"), ("DotGothic16", "DotGothic16"), ("JetBrains Mono", "JetBrains Mono"), ("Noto Serif", "Noto Serif")];
pub const FONT: Opt = Opt::Choice { key: "font", label: "шрифт", icon: "grid", values: FONT_VALUES };
const HOURS_VALUES: Values = &[("", "как в системе"), ("24", "24 часа"), ("12", "12 часов")];
const HOURS: Opt = Opt::Choice { key: "hours", label: "формат часов", icon: "clock", values: HOURS_VALUES };
/// own look of the plate: radius, border, shadow, opacity, blur; empty = as the shared one (`widgetOverrideMode` decides who wins)
const RADIUS: Opt = Opt::Choice { key: "radius", label: "скругление, px", icon: "grid", values: &[("", "как общее"), ("0", "0"), ("4", "4"), ("8", "8"), ("12", "12"), ("16", "16"), ("24", "24")] };
const BORDER: Opt = Opt::Choice { key: "border", label: "рамка, px", icon: "grid", values: &[("", "как общее"), ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4")] };
const SHADOW: Opt = Opt::Choice { key: "shadow", label: "тень, %", icon: "grid", values: &[("", "как общее"), ("0", "0"), ("30", "30"), ("60", "60"), ("100", "100")] };
const ALPHA: Opt = Opt::Choice { key: "alpha", label: "плотность подложки", icon: "eye", values: &[("", "как общее"), ("0.3", "30%"), ("0.5", "50%"), ("0.7", "70%"), ("0.85", "85%"), ("1", "100%")] };
const BLUR: Opt = Opt::Choice { key: "blur", label: "размытие под виджетом", icon: "eye", values: &[("", "как общее"), ("1", "вкл"), ("0", "выкл")] };
const REFRESH: Opt = Opt::Choice { key: "refresh", label: "обновление", icon: "clock", values: &[("", "каждую секунду"), ("2", "раз в 2 с"), ("5", "раз в 5 с"), ("10", "раз в 10 с"), ("30", "раз в 30 с"), ("60", "раз в минуту")] };
/// the keys of the plate group, in the order they are shown (the settings page puts a heading before the first)
pub const SURFACE_KEYS: [&str; 5] = ["radius", "border", "shadow", "alpha", "blur"];
pub const FRAME: Opt = Opt::Toggle { key: "frame", label: "подложка" };

pub struct Kind {
    pub id: &'static str,
    /// имя вида — русская строка, переводится при показе
    pub name: &'static str,
    /// размеры видимой карточки для классов s / m / l (поле под тень и всплытие добавляет `canvas`)
    pub sizes: [(i32, i32); 3],
    pub needs: &'static [Need],
    /// новый виджет этого вида с подложкой и датой (карточки «небо», «состояние», «неделя»)
    pub card: bool,
    /// в списке мастера первой настройки (скрипту там нечего показать)
    pub in_wizard: bool,
    /// настройки вида, кроме общих (размер, цвет, подложка)
    pub opts: &'static [Opt],
    /// дизайны вида: (id, имя); больше одного — в настройках виджета появляется выбор «дизайн». Первый — классический (в конфиге пусто)
    pub designs: &'static [(&'static str, &'static str)],
    pub draw: DrawFn,
}

/// у вида один вид («классический»): выбора дизайна нет
const NO_DESIGNS: &[(&str, &str)] = &[];

use Need::*;

pub const REGISTRY: &[Kind] = &[
    Kind { id: "clock", name: "часы", sizes: [(252, 130), (260, 152), (320, 196)], needs: &[Seconds], card: false, in_wizard: true, opts: &[HOURS, SECONDS, DATE], designs: crate::clockdesign::DESIGNS, draw: w::draw_clock },
    Kind { id: "graph", name: "график", sizes: [(220, 80), (300, 108), (440, 164)], needs: &[Seconds], card: false, in_wizard: true, opts: &[SOURCE, STYLE, ANIM, LABEL], designs: NO_DESIGNS, draw: w::draw_graph },
    Kind { id: "net", name: "сеть", sizes: [(220, 80), (300, 108), (440, 164)], needs: &[Seconds], card: false, in_wizard: true, opts: &[STYLE, ANIM, LABEL], designs: NO_DESIGNS, draw: w::draw_net },
    Kind { id: "media", name: "музыка", sizes: [(320, 96), (400, 120), (500, 154)], needs: &[Media], card: false, in_wizard: true, opts: &[EQUALIZER, LABEL], designs: NO_DESIGNS, draw: w::draw_media },
    Kind { id: "cal", name: "календарь", sizes: [(236, 204), (280, 236), (350, 300)], needs: &[], card: false, in_wizard: true, opts: &[], designs: crate::caldesign::DESIGNS, draw: w::draw_cal },
    Kind { id: "weather", name: "погода", sizes: [(230, 80), (300, 142), (390, 166)], needs: &[Weather], card: false, in_wizard: true, opts: &[], designs: crate::widgetdesign::WEATHER, draw: w::draw_weather },
    Kind { id: "bt", name: "bluetooth", sizes: [(230, 60), (300, 104), (380, 148)], needs: &[], card: false, in_wizard: true, opts: &[], designs: NO_DESIGNS, draw: w::draw_bt },
    Kind { id: "script", name: "скрипт", sizes: [(220, 48), (300, 94), (400, 144)], needs: &[], card: false, in_wizard: false, opts: &[Opt::Script], designs: NO_DESIGNS, draw: w::draw_script },
    Kind { id: "sky", name: "небо", sizes: [(300, 148), (380, 188), (480, 236)], needs: &[Seconds, Weather], card: true, in_wizard: true, opts: &[], designs: NO_DESIGNS, draw: w::draw_sky },
    Kind { id: "vitals", name: "состояние", sizes: [(284, 108), (324, 152), (380, 196)], needs: &[Seconds], card: true, in_wizard: true, opts: &[], designs: crate::widgetdesign::VITALS, draw: w::draw_vitals },
    Kind { id: "battery", name: "батарея", sizes: [(232, 106), (252, 134), (290, 176)], needs: &[Seconds], card: true, in_wizard: false, opts: &[], designs: NO_DESIGNS, draw: w::draw_battery },
    Kind { id: "quick", name: "быстрые", sizes: [(216, 80), (216, 136), (264, 160)], needs: &[], card: true, in_wizard: false, opts: &[], designs: NO_DESIGNS, draw: w::draw_quick },
    Kind { id: "year", name: "год", sizes: [(252, 112), (320, 140), (420, 172)], needs: &[], card: false, in_wizard: false, opts: &[], designs: crate::yearbar::DESIGNS, draw: crate::yearbar::draw },
    Kind { id: "note", name: "заметка", sizes: [(220, 120), (280, 160), (360, 220)], needs: &[], card: false, in_wizard: false, opts: &[], designs: crate::note::DESIGNS, draw: crate::note::draw },
    Kind { id: "countdown", name: "обратный отсчёт", sizes: [(220, 120), (280, 156), (340, 200)], needs: &[], card: false, in_wizard: false, opts: &[], designs: crate::countdown::DESIGNS, draw: crate::countdown::draw },
    Kind { id: "moon", name: "луна", sizes: [(220, 112), (260, 140), (320, 184)], needs: &[], card: false, in_wizard: false, opts: &[], designs: crate::moon::DESIGNS, draw: crate::moon::draw },
    Kind { id: "quote", name: "цитата", sizes: [(252, 112), (300, 150), (380, 190)], needs: &[], card: false, in_wizard: false, opts: &[], designs: crate::quotes::DESIGNS, draw: crate::quotes::draw },
    Kind { id: "week", name: "неделя", sizes: [(340, 108), (424, 120), (540, 144)], needs: &[], card: true, in_wizard: true, opts: &[], designs: NO_DESIGNS, draw: w::draw_week },
    Kind { id: "agenda", name: "повестка", sizes: [(280, 140), (320, 196), (380, 260)], needs: &[], card: true, in_wizard: false, opts: &[], designs: NO_DESIGNS, draw: crate::widgetmore::agenda },
    Kind { id: "fetch", name: "система", sizes: [(300, 150), (340, 170), (400, 190)], needs: &[], card: true, in_wizard: false, opts: &[], designs: NO_DESIGNS, draw: crate::widgetmore::fetch },
    Kind { id: "heatmap", name: "коммиты", sizes: [(360, 116), (480, 132), (640, 160)], needs: &[], card: true, in_wizard: false, opts: &[], designs: NO_DESIGNS, draw: crate::widgetmore::heatmap },
    Kind { id: "world", name: "мировые часы", sizes: [(250, 100), (280, 150), (320, 250)], needs: &[Seconds], card: true, in_wizard: false, opts: &[], designs: NO_DESIGNS, draw: crate::widgetmore::world },
    Kind { id: "todo", name: "дела", sizes: [(250, 140), (280, 200), (330, 260)], needs: &[], card: true, in_wizard: false, opts: &[], designs: NO_DESIGNS, draw: crate::widgetmore::todo },
    Kind { id: "lyrics", name: "текст песни", sizes: [(300, 190), (360, 220), (420, 260)], needs: &[Media], card: true, in_wizard: false, opts: &[], designs: NO_DESIGNS, draw: crate::widgetmore::lyrics },
    Kind { id: "uptime", name: "аптайм", sizes: [(200, 84), (260, 110), (340, 150)], needs: &[Seconds], card: true, in_wizard: false, opts: &[DATE], designs: NO_DESIGNS, draw: crate::widgetmore::uptime },
];

/// catalogue categories: (id, name); the first is "all"
pub const CATS: [&str; 5] = ["все", "время", "система", "медиа", "заметки"];

/// the category (index into CATS, never 0) of a kind
pub fn category(id: &str) -> usize {
    match id {
        "clock" | "cal" | "year" | "countdown" | "moon" | "weather" | "sky" | "world" | "agenda" | "uptime" => 1,
        "graph" | "net" | "bt" | "script" | "vitals" | "battery" | "quick" | "fetch" | "heatmap" => 2,
        "media" | "lyrics" => 3,
        _ => 4,
    }
}

/// размеры неизвестного вида (виджет из чужого конфига): как раньше
const UNKNOWN: [(i32, i32); 3] = [(200, 84), (300, 124), (400, 184)];

pub fn get(id: &str) -> Option<&'static Kind> {
    REGISTRY.iter().find(|k| k.id == id)
}

/// все виды: (id, имя)
pub fn kinds() -> impl Iterator<Item = (&'static str, &'static str)> + Clone {
    REGISTRY.iter().map(|k| (k.id, k.name))
}

/// имя вида; неизвестный вид — как раньше первый в списке
pub fn name(id: &str) -> &'static str {
    get(id).unwrap_or(&REGISTRY[0]).name
}

/// нужно ли виджету что-то из `need`
pub fn needs(id: &str, need: Need) -> bool {
    get(id).is_some_and(|k| k.needs.contains(&need))
}

/// включён ли хоть один виджет, которому нужно `need`
pub fn any_needs(widgets: &[Widget], need: Need) -> bool {
    widgets.iter().any(|w| w.on && needs(&w.kind, need))
}

/// размер окна виджета: карточка класса s / m (любой другой) / l, по бокам и снизу поле под тень (MARGIN: мягкая тень уходит на 12 px, раньше
/// окно давало ей 4 и обрезало), сверху запас под всплытие (RISE)
pub fn canvas(kind: &str, size: &str) -> (i32, i32) {
    let sizes = get(kind).map_or(UNKNOWN, |k| k.sizes);
    let (w, h) = sizes[match size {
        "s" => 0,
        "l" => 2,
        _ => 1,
    }];
    (w + 2 * w::MARGIN, h + w::RISE + w::MARGIN)
}

/// настройки виджета в порядке показа: выборы вида, затем размер и цвет, затем переключатели (подложка первой)
pub fn options(kind: &str) -> (Vec<Opt>, Vec<Opt>) {
    let own = get(kind).map_or(&[][..], |k| k.opts);
    let mut choices: Vec<Opt> = own.iter().copied().filter(|o| !matches!(o, Opt::Toggle { .. })).collect();
    // дизайн — первым выбором: он решает, как выглядит всё остальное
    // every kind offers the same designs: its own and the universal ones (widgetchrome.rs); the list lives as long as the program
    if let Some(k) = get(kind) {
        choices.insert(0, Opt::Choice { key: "design", label: "дизайн", icon: "eye", values: design_values(k) });
    }
    choices.extend([SIZE, COLOR, INK, FONT, PANEL, RADIUS, BORDER, SHADOW, ALPHA, BLUR]);
    if get(kind).is_some_and(|k| !k.needs.is_empty()) {
        choices.push(REFRESH);
    }
    let mut toggles = vec![FRAME];
    toggles.extend(own.iter().copied().filter(|o| matches!(o, Opt::Toggle { .. })));
    (choices, toggles)
}

/// the design list of a kind as a `Values`: built once per kind and kept (a few hundred bytes each)
fn design_values(k: &'static Kind) -> Values {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<std::collections::HashMap<&'static str, Values>>> = OnceLock::new();
    let m = CACHE.get_or_init(Default::default);
    let mut m = m.lock().unwrap_or_else(|e| e.into_inner());
    m.entry(k.id).or_insert_with(|| Box::leak(crate::widgetchrome::designs_of(k).into_boxed_slice()))
}

/// значение переключателя по ключу
pub fn flag(w: &Widget, key: &str) -> bool {
    match key {
        "frame" => w.frame,
        "label" => w.label,
        "seconds" => w.seconds,
        "date" => w.date,
        "on" => w.on,
        _ => false,
    }
}

/// the listed whole values as text (a value that is not in a list reads as "not set": the next click starts the list over)
fn num_str(v: i32) -> &'static str {
    match v {
        0 => "0",
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        8 => "8",
        10 => "10",
        12 => "12",
        16 => "16",
        24 => "24",
        30 => "30",
        60 => "60",
        100 => "100",
        _ => "",
    }
}

/// значение выбора по ключу
pub fn value<'a>(w: &'a Widget, key: &str) -> &'a str {
    match key {
        "source" => &w.source,
        "style" => &w.style,
        "anim" => &w.anim,
        "size" => &w.size,
        "color" => &w.color,
        "panel" => &w.panel,
        "design" => &w.design,
        "hours" => &w.hours,
        "font" => &w.font,
        "ink" => &w.ink,
        "radius" => num_str(w.radius),
        "border" => num_str(w.border),
        "shadow" => num_str(w.shadow),
        "refresh" => if w.refresh > 0 { num_str(w.refresh) } else { "" },
        "alpha" => match (w.alpha * 100.0).round() as i32 {
            30 => "0.3",
            50 => "0.5",
            70 => "0.7",
            85 => "0.85",
            100 => "1",
            _ => "",
        },
        "blur" => match w.blur {
            0 => "0",
            1 => "1",
            _ => "",
        },
        _ => "",
    }
}

/// следующее значение по щелчку: для выбора — следующий в списке по кругу, для скрипта — следующий файл, для переключателя — пусто
/// (`widgets::set_opt` сама переворачивает флаг)
pub fn next_value(w: &Widget, key: &str) -> String {
    if key == "source" && w.kind == "script" {
        let v = crate::plugins::scripts();
        return v.iter().position(|n| *n == w.source).map(|i| v[(i + 1) % v.len()].clone()).or_else(|| v.first().cloned()).unwrap_or_default();
    }
    let (choices, _) = options(&w.kind);
    for o in choices {
        if let Opt::Choice { key: k, values, .. } = o {
            if k == key {
                let cur = value(w, key);
                let i = values.iter().position(|v| v.0 == cur).unwrap_or(values.len() - 1);
                return values[(i + 1) % values.len()].0.to_string();
            }
        }
    }
    String::new()
}

/// умолчания нового виджета вида `kind`
pub fn apply_defaults(w: &mut Widget) {
    if w.kind == "clock" {
        w.frame = false;
    }
    if get(&w.kind).is_some_and(|k| k.card) {
        w.frame = true;
        w.date = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_unique_id_a_name_and_three_growing_sizes() {
        for (i, k) in REGISTRY.iter().enumerate() {
            assert!(!k.name.is_empty());
            assert!(REGISTRY[i + 1..].iter().all(|o| o.id != k.id), "{} twice", k.id);
            assert!(k.sizes[0].0 <= k.sizes[1].0 && k.sizes[1].0 <= k.sizes[2].0, "{} widths", k.id);
            assert!(k.sizes[0].1 <= k.sizes[1].1 && k.sizes[1].1 <= k.sizes[2].1, "{} heights", k.id);
        }
    }

    #[test]
    fn sizes_match_the_old_table() {
        // значения до реестра: s / m / l с полем 4 под тень
        // карточка как была (ширина и высота за вычетом всплытия), окно — карточка + поле под тень и всплытие
        assert_eq!(canvas("clock", "s"), (252 + 24, 130 + 16 + 12));
        assert_eq!(canvas("clock", "m"), (260 + 24, 152 + 16 + 12));
        assert_eq!(canvas("clock", "l"), (320 + 24, 196 + 16 + 12));
        assert_eq!(canvas("sky", "m"), (380 + 24, 188 + 16 + 12));
        assert_eq!(canvas("nope", "l"), (400 + 24, 184 + 16 + 12));
    }

    #[test]
    fn needs_come_from_the_table() {
        assert!(needs("clock", Need::Seconds) && needs("sky", Need::Seconds) && needs("vitals", Need::Seconds));
        assert!(!needs("cal", Need::Seconds) && !needs("week", Need::Seconds));
        assert!(needs("weather", Need::Weather) && needs("sky", Need::Weather) && !needs("clock", Need::Weather));
        assert!(needs("media", Need::Media) && !needs("sky", Need::Media));
    }

    #[test]
    fn options_come_from_the_schema_in_the_old_order() {
        let keys = |kind: &str| -> (Vec<&'static str>, Vec<&'static str>) {
            let (c, t) = options(kind);
            let name = |o: &Opt| match o {
                Opt::Choice { key, .. } | Opt::Toggle { key, .. } => *key,
                Opt::Script => "script",
            };
            (c.iter().map(name).collect(), t.iter().map(name).collect())
        };
        assert_eq!(keys("graph"), (vec!["design", "source", "style", "anim", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur", "refresh"], vec!["frame", "label"]));
        assert_eq!(keys("net"), (vec!["design", "style", "anim", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur", "refresh"], vec!["frame", "label"]));
        assert_eq!(keys("media"), (vec!["design", "style", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur", "refresh"], vec!["frame", "label"]));
        assert_eq!(keys("clock"), (vec!["design", "hours", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur", "refresh"], vec!["frame", "seconds", "date"]));
        assert_eq!(keys("script"), (vec!["design", "script", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur"], vec!["frame"]));
        assert_eq!(keys("cal"), (vec!["design", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur"], vec!["frame"]));
        assert_eq!(keys("quote"), (vec!["design", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur"], vec!["frame"]));
        assert_eq!(keys("year"), (vec!["design", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur"], vec!["frame"]));
        assert_eq!(keys("note"), (vec!["design", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur"], vec!["frame"]));
        assert_eq!(keys("countdown"), (vec!["design", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur"], vec!["frame"]));
        assert_eq!(keys("moon"), (vec!["design", "size", "color", "ink", "font", "panel", "radius", "border", "shadow", "alpha", "blur"], vec!["frame"]));
    }

    #[test]
    fn a_click_cycles_to_the_next_value_and_wraps() {
        let mut g = Widget::new(1, "graph");
        g.style = "bars".into();
        assert_eq!(next_value(&g, "style"), "line");
        g.style = "dots".into();
        assert_eq!(next_value(&g, "style"), "bars", "wraps around");
        g.size = "l".into();
        assert_eq!(next_value(&g, "size"), "s");
        assert_eq!(next_value(&g, "frame"), "", "a toggle has no value to pick");
    }

    #[test]
    fn cards_default_to_a_panel_and_the_clock_to_none() {
        let mut c = Widget::new(1, "clock");
        assert!(!c.frame);
        let mut s = Widget::new(2, "sky");
        assert!(s.frame && s.date);
        c.frame = true;
        apply_defaults(&mut s);
        assert!(s.frame);
    }

    #[test]
    fn a_widget_the_owner_adds_is_bare_unless_its_kind_is_a_card() {
        for k in REGISTRY {
            assert_eq!(Widget::fresh(1, k.id).frame, k.card, "{}: the plate is a choice, never a default", k.id);
        }
    }

    #[test]
    fn the_plate_choices_round_trip_through_the_schema() {
        let mut w = Widget::new(1, "graph");
        assert_eq!((w.radius, w.border, w.shadow, w.blur, w.refresh), (-1, -1, -1, -1, 0));
        for (key, v) in [("radius", "12"), ("border", "2"), ("shadow", "30"), ("alpha", "0.7"), ("blur", "0"), ("refresh", "10")] {
            w::set_opt(&mut w, key, v);
            assert_eq!(value(&w, key), v, "{key}");
        }
        // "" is "as the shared value" again
        w::set_opt(&mut w, "radius", "");
        w::set_opt(&mut w, "blur", "");
        assert_eq!((w.radius, w.blur, value(&w, "radius"), value(&w, "blur")), (-1, -1, "", ""));
        // every value in a list reads back as itself, so a click walks the list instead of sticking
        for key in SURFACE_KEYS.iter().chain(["refresh"].iter()) {
            let (c, _) = options("graph");
            let Some(Opt::Choice { values, .. }) = c.into_iter().find(|o| matches!(o, Opt::Choice { key: k, .. } if k == key)) else { panic!("{key} is not offered") };
            for (v, _) in values {
                let mut x = Widget::new(1, "graph");
                w::set_opt(&mut x, key, v);
                assert_eq!(value(&x, key), *v, "{key}={v}");
            }
        }
    }

    #[test]
    fn the_surface_decides_unless_the_shared_value_is_forced() {
        let mut s = crate::config::Settings { widget_radius: 10, widget_shadow: 50, ..Default::default() };
        let mut x = Widget::new(1, "clock");
        x.radius = 4;
        let o = crate::widgetpanel::Opts::of_widget(&s, &x);
        assert_eq!((o.radius, o.shadow), (4, 50), "own radius wins; no own shadow follows the shared one");
        s.widget_override_mode = "global".into();
        let o = crate::widgetpanel::Opts::of_widget(&s, &x);
        assert_eq!(o.radius, 10, "forced: the shared value rules");
    }
}
