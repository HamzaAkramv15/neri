// Бар: тёмная матовая панель у любого края экрана (bar_pos: верх, низ, слева, справа), тонкая линия
// со стороны стола. Модули и их порядок — в настройках (bar_left / bar_center / bar_right); у бокового
// бара это верх, середина и низ столбца, а каждый модуль рисуется в узком виде (vmodule).

use crate::app::{App, SKind, State, BAR_H};
use crate::clock::{local_now, RU_DAY};
use crate::config::Settings;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, R};
use crate::icons;
use crate::theme::CLEAR;
use crate::ui::{Act, Cur, Tone, Ui};

static BAR_HEIGHT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(BAR_H);

/// the bar's thickness, px (the `barHeight` setting): set from the settings wherever the geometry is asked for or the bar is drawn
pub fn bar_h() -> i32 {
    BAR_HEIGHT.load(std::sync::atomic::Ordering::Relaxed)
}

/// width of a vertical bar's column (one less than its thickness: the line towards the desktop)
fn bar_w() -> i32 {
    bar_h() - 1
}

/// take the height from the settings (idempotent, cheap)
pub fn set_height(s: &Settings) {
    BAR_HEIGHT.store(s.num("bar_height"), std::sync::atomic::Ordering::Relaxed);
}

/// тень плашки бара (плавает или уже экрана), px: место под неё — настройки (panel_look::shade)
fn shade(s: &Settings) -> i32 {
    crate::panel_look::shade(s)
}

/// где бар на мониторе длиной ow вдоль своего края (ширина у верхнего и нижнего, высота у бокового):
/// (отступ от своего края, отступ по бокам, толщина поверхности).
/// Якорь — свой край (bar_pos) и оба соседних, длина — отступами по бокам: так бар остаётся первым у niri и не
/// сужается чужими исключёнными зонами. Полоса во всю ширину — вплотную к краю, как раньше;
/// плашка (плавает или уже экрана) — с тенью, поверхность выше на её размер
pub fn geo(s: &Settings, ow: i32) -> (i32, i32, i32) {
    set_height(s);
    let (m, side, th) = geo_base(s, ow);
    // выемка внутри бара: поверхность выше на карточку, она прозрачна и пропускает мышь (input region)
    if embedded(s) { (m, side, th + EXP) } else { (m, side, th) }
}

fn geo_base(s: &Settings, ow: i32) -> (i32, i32, i32) {
    // «hug» и «notch»: у самого края, на всю ширину поверхности; под полосой место для «ушей»
    match shape(s) {
        "hug" => return (0, 0, bar_h() + EAR),
        // выемка: поверхность выше видимой части на всю карточку, она прозрачна и пропускает мышь (input region)
        "notch" => return (0, 0, bar_h() + EXP),
        _ => {}
    }
    let m = if s.bar_float || s.bar_split { s.num("bar_margin") } else { 0 };
    let pc = s.num("bar_width_pc");
    if strip(s) {
        return (0, 0, bar_h());
    }
    let side = if pc >= 100 {
        m
    } else {
        // ширина плашки — доля монитора, не уже 240 px и не шире места между отступами
        // (на узком мониторе с большим отступом нижняя граница уступает верхней)
        let hi = (ow - 2 * m).max(1);
        let w = (ow * pc / 100).clamp(240.min(hi), hi);
        ((ow - w - shade(s)) / 2).max(m)
    };
    (m, side, bar_h() + shade(s))
}

#[cfg(test)]
mod tests {
    use super::{event_widen, notch_content, reset_event_widen, NotchContent::*};

    #[test]
    fn the_equaliser_bar_is_redrawn_only_when_a_bar_height_changes() {
        let mut v = vec![0.0f32; 24];
        let a = super::eq_heights(&v, true);
        v[0] = 0.9; // a band the small equaliser does not show
        assert_eq!(super::eq_heights(&v, true), a, "an unseen band changes nothing on the bar");
        v[2] += 0.01; // less than a pixel
        assert_eq!(super::eq_heights(&v, true), a);
        v[2] = 1.0;
        assert_ne!(super::eq_heights(&v, true), a);
        assert_eq!(super::eq_heights(&v, false), [2; 5], "paused: flat bars whatever the levels");
    }

    #[test]
    fn the_open_card_follows_the_bar_unless_the_user_overrides_it() {
        let mut s = crate::config::Settings::default();
        s.bar_float = true;
        s.bar_notch = true;
        assert!(super::drop_follows_bar(&s), "by default the card is the bar's plate");
        let mut o = s.clone();
        o.bar_notch_color = "#ff0000".into();
        assert!(!super::drop_follows_bar(&o), "an own colour is the user's choice");
        let mut o = s.clone();
        o.bar_notch_panel = "solid".into();
        assert!(!super::drop_follows_bar(&o));
        let mut o = s.clone();
        o.bar_notch_alpha = 0.5;
        assert!(!super::drop_follows_bar(&o));
        for look in ["orbit", "hybrid", "pixel", "plain"] {
            let mut l = s.clone();
            l.look = look.into();
            assert!(super::drop_follows_bar(&l), "{look}");
        }
    }

    #[test]
    fn with_no_override_the_notch_plate_is_the_bar_plate_in_every_look() {
        for look in ["orbit", "hybrid", "pixel", "plain"] {
            let mut s = crate::config::Settings::default();
            s.look = look.into();
            s.bar_float = true;
            s.bar_notch = true;
            let t = neri_px::theme::Theme::new(0xa78bfa, 0.5, 0.8, 0.1, 0.1, false);
            let bp = crate::panel_look::bar_plate(&s, &t);
            assert_eq!(bp.style, if crate::widgetpanel::valid_style(&s.bar_panel) { s.bar_panel.clone() } else { String::new() }, "{look}");
            assert_eq!(bp.alpha, s.bar_alpha, "{look}");
            assert!(super::drop_follows_bar(&s), "{look}: the card is drawn from that plate");
            s.bar_notch_color = "dark".into();
            assert!(!super::drop_follows_bar(&s), "{look}: an own colour is the user's choice");
        }
    }

    #[test]
    fn the_notch_shows_one_thing_by_priority() {
        // idle, then music starts, a notification arrives, the volume changes, the pointer opens the card, everything closes
        assert_eq!(notch_content(false, false, false, "auto"), Idle);
        assert_eq!(notch_content(false, false, true, "auto"), Media);
        assert_eq!(notch_content(false, true, true, "auto"), Event);
        assert_eq!(notch_content(false, true, true, "music"), Event);
        assert_eq!(notch_content(true, true, true, "auto"), Expanded, "an open card is never drawn over by a pill");
        assert_eq!(notch_content(false, false, true, "auto"), Media, "back to the player when the event is gone");
        assert_eq!(notch_content(false, false, false, "auto"), Idle);
        assert_eq!(notch_content(false, false, true, "clock"), Idle, "show = clock keeps the clock even while playing");
    }

    #[test]
    fn the_notch_plate_widens_gradually_and_back() {
        use std::time::{Duration, Instant};
        let ms = |n| Duration::from_millis(n);
        reset_event_widen();
        let t0 = Instant::now();
        assert_eq!(event_widen(false, 160.0, 100.0, t0), 0.0);
        assert_eq!(event_widen(true, 160.0, 100.0, t0 + ms(10)), 0.0, "the change is noticed on its first frame");
        let mid = event_widen(true, 160.0, 100.0, t0 + ms(90));
        assert!(mid > 0.7 && mid < 1.0, "OutCubic is front-loaded: most of the way after half the time: {mid}");
        assert_eq!(event_widen(true, 160.0, 100.0, t0 + ms(400)), 1.0);
        assert_eq!(event_widen(false, 160.0, 100.0, t0 + ms(500)), 1.0, "shrinking starts from full");
        assert_eq!(event_widen(false, 160.0, 100.0, t0 + ms(900)), 0.0);
        assert_eq!(event_widen(true, 0.0, 0.0, t0 + ms(901)), 1.0, "animations off: at once");
        reset_event_widen();
        assert_eq!(event_widen(true, 160.0, 100.0, t0), 1.0, "an event that is already there is settled");
    }

    #[test]
    fn shapes() {
        let mut s = crate::config::Settings::default();
        s.bar_float = false;
        s.bar_width_pc = 100;
        assert_eq!(super::geo(&s, 1920), (0, 0, super::bar_h()));
        s.bar_float = true;
        assert_eq!(super::geo(&s, 1920), (6, 6, super::bar_h() + super::shade(&s)));
        s.bar_width_pc = 60;
        let (top, side, _) = super::geo(&s, 1920);
        // 60 % монитора; поля по бокам одинаковые, поэтому ±1 px
        assert_eq!(top, 6);
        assert!((1920 - 2 * side - super::shade(&s) - 1152).abs() <= 1);
        // узкий монитор и большой отступ — без паники, плашка в пределах экрана
        s.bar_margin = 32;
        s.bar_width_pc = 30;
        for ow in [0, 1, 100, 250, 300] {
            assert!(super::geo(&s, ow).1 >= 0);
        }
        for ow in [640, 1280, 3840] {
            let (_, side, _) = super::geo(&s, ow);
            assert!(side >= 32 && 2 * side + 240 <= ow, "{ow}");
        }
    }

    #[test]
    fn rate_fits_three_signs() {
        use super::rate3;
        assert_eq!(rate3(0.0), "0K");
        assert_eq!(rate3(9.0 * 1024.0), "9K");
        assert_eq!(rate3(596.0 * 1024.0), ".6M");
        assert_eq!(rate3(12.0 * 1048576.0), "12M");
        assert_eq!(rate3(1.5 * 1073741824.0), "2G");
        for b in [0.0, 1e3, 1e5, 101_900.0, 1e6, 1e7, 1.04e8, 1e8, 1e9, 1e10, 1e11] {
            assert!(rate3(b).chars().count() <= 3, "{b} → {}", rate3(b));
        }
    }
}

/// бар у нижнего края экрана
pub fn low(s: &Settings) -> bool {
    s.bar_pos == "bottom"
}

/// бар у левого или правого края: столбец модулей
pub fn vert(s: &Settings) -> bool {
    matches!(s.bar_pos.as_str(), "left" | "right")
}

/// края экрана для бара по кругу в настройках: значение, подпись
pub const EDGES: &[(&str, &str)] = &[("top", "сверху"), ("bottom", "снизу"), ("left", "слева"), ("right", "справа")];

/// бар — полоса во всю ширину вплотную к краю (не плашка)
pub fn strip(s: &Settings) -> bool {
    match shape(s) {
        "hug" => true,
        "notch" => false,
        _ => !s.bar_float && !s.bar_split && s.num("bar_width_pc") >= 100,
    }
}

/// высота «ушей» формы hug и notch (px)
pub const EAR: i32 = 22;

/// выемка внутри бара: у середины верхнего бара любой формы, кроме самой формы «выемка»
pub fn embedded(s: &Settings) -> bool {
    s.bar_notch && s.bar_pos == "top" && shape(s) != "notch"
}

/// таблетка острова закрывает середину бара, только если там нет выемки: динамическая выемка внутри бара показывает события сама (K-08:
/// раньше ряд середины пропускался ради острова, а остров — ради выемки, и сообщение не рисовалось нигде)
pub fn island_covers(st: &State) -> bool {
    crate::island::shows(st) && !(embedded(&st.set) && st.set.bar_notch_dynamic)
}

/// высота открытой карточки выемки и запас под неё в поверхности
const CARD: i32 = 240;
/// rows at the bottom of the bar that the drop of the open notch takes over (the bar's bottom border and the row above it)
const DROP_JOIN: i32 = 3;
/// the radius of the concave corners where the drop meets the bar
const DROP_FILLET: i32 = 10;
pub const EXP: i32 = CARD + 26;

thread_local! {
    /// выемка раскрыта и какая вкладка открыта (0 обзор, 1 музыка, 2 календарь, 3 система, 4 уведомления)
    static NOTCH_OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static NOTCH_TAB: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// для картинок: считать мышь над выемкой
    static NOTCH_FORCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn notch_toggle() {
    NOTCH_OPEN.with(|o| o.set(!o.get()));
}

pub fn notch_tab(i: usize) {
    let i = i.min(4);
    let cur = NOTCH_TAB.with(|t| t.get());
    if i != cur {
        NOTCH_TABCHG.with(|c| c.set((cur, Some(std::time::Instant::now()))));
    }
    NOTCH_TAB.with(|t| t.set(i));
}

/// для картинок: остановить анимацию выемки на кадре p (0..1); None — как обычно
pub fn set_notch_frame(p: Option<f32>) {
    NOTCH_FREEZE.with(|x| x.set(p));
}

/// для картинок (`shot`): выемка открыта на вкладке
pub fn set_notch_state(open: bool, tab: usize) {
    NOTCH_OPEN.with(|o| o.set(open));
    NOTCH_FORCE.with(|f| f.set(open));
    NOTCH_ANIM.with(|a| a.set((if open { 1.0 } else { 0.0 }, None)));
    NOTCH_TAB.with(|t| t.set(tab.min(4)));
}

/// форма бара: «hug», «notch» или пусто (обычный); формы работают у бара сверху, у остальных краёв бар обычный
pub fn shape(s: &Settings) -> &'static str {
    if s.bar_pos != "top" {
        return "";
    }
    match s.bar_shape.as_str() {
        "hug" => "hug",
        "notch" => "notch",
        _ => "",
    }
}

thread_local! {
    /// ширина поверхности бара (draw) — модулям, которые рисуют карточку шире себя
    static BAR_W: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    /// дополнительные места приёма щелчков (карточка выемки внутри бара)
    static INPUT_EXTRA: std::cell::RefCell<Vec<R>> = const { std::cell::RefCell::new(vec![]) };
    /// раскрытость выемки 0..1 (анимация) и когда она последний раз двигалась
    static NOTCH_ANIM: std::cell::Cell<(f32, Option<std::time::Instant>)> = const { std::cell::Cell::new((0.0, None)) };
    /// смена вкладки: прежняя и когда сменилась (скольжение содержимого)
    /// для картинок: раскрытость выемки, зафиксированная кадром анимации
    static NOTCH_FREEZE: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
    static NOTCH_TABCHG: std::cell::Cell<(usize, Option<std::time::Instant>)> = const { std::cell::Cell::new((0, None)) };
}

thread_local! {
    /// куда бар принимает щелчки по итогам последней отрисовки (None — вся поверхность): у форм с прозрачными местами остальное пропускает мышь
    static INPUT: std::cell::RefCell<Option<Vec<R>>> = const { std::cell::RefCell::new(None) };
}

pub fn take_input() -> Option<Vec<R>> {
    INPUT.with(|i| i.borrow_mut().take())
}

/// «обнимающий» бар: полоса и два вогнутых угла под ней одной заливкой, без линии между ними — будто бар это рамка экрана, обнимающая стол.
/// Скругление — настройка бара (не задано — 22 px), углы сглажены; контур, непрерывный по всей кромке, только если у бара задана рамка.
/// Мышь принимают полоса и углы, остальное пропускается
fn hug_plate(ui: &mut Ui, s: &Settings, w: i32) {
    let t = ui.t;
    let fill = if s.bar_alpha > 0.0 { t.panel.alpha(s.bar_alpha) } else { t.glass_panel() };
    let r = if s.bar_radius > 0 { s.bar_radius.min(EAR) } else { EAR };
    let a = fill.a() as f32 / 255.0;
    ui.cv.fill(R::new(0, 0, w, bar_h()), fill);
    let edge = s.bar_border > 0;
    for i in 0..r {
        // ширина угла в этой строке по окружности; дробный пиксель — частичной прозрачностью
        let d = r as f32 - i as f32 - 0.5;
        let x = r as f32 - ((r * r) as f32 - d * d).max(0.0).sqrt();
        let (n, part) = (x.floor() as i32, x.fract());
        for left in [true, false] {
            let at = |k: i32| if left { k } else { w - 1 - k };
            if n > 0 {
                ui.cv.fill(R::new(if left { 0 } else { w - n }, bar_h() + i, n, 1), fill);
                crate::panel_look::blur(ui, s, R::new(if left { 0 } else { w - n }, bar_h() + i, n, 1), 0);
            }
            ui.cv.fill(R::new(at(n), bar_h() + i, 1, 1), fill.alpha(a * part));
            if edge {
                ui.cv.fill(R::new(at(n), bar_h() + i, 1, 1), t.border);
            }
        }
    }
    if edge {
        ui.cv.fill(R::new(r, bar_h() - 1, w - 2 * r, 1), t.border);
    }
    INPUT.with(|i| *i.borrow_mut() = Some(vec![R::new(0, 0, w, bar_h() + r)]));
}

/// раздельный бар: три плашки; только у горизонтального бара (боковой остаётся столбцом)
pub fn split(s: &Settings) -> bool {
    s.bar_split && !vert(s) && shape(s).is_empty()
}

/// раздельный бар таблетками: плашка у каждой группы между разделителями
pub fn pills(s: &Settings) -> bool {
    split(s) && s.bar_pills
}

/// отступ модулей от края плашки раздельного бара
const PAD_IN: i32 = 8;

/// room a module plate needs between the bar's rounded end and the first module: the plate stands 4 px outside its module and the bar's corner curves
/// in, so with a plate that reaches out the end padding is at least 12 px (the same on both ends)
pub(crate) fn plate_edge(set: &Settings, key: &str) -> i32 {
    if crate::modchip::reaches_out(set) { (12 - set.num(key)).max(0) } else { 0 }
}

/// место разделителя в ряду: черта; у таблеток — просвет между плашками (и их поля), без черты
fn sep_room(st: &State) -> i32 {
    let (gap, sw) = (crate::panel_look::gap_of(&st.set, PAD_IN), st.set.num("bar_sep_w"));
    if pills(&st.set) {
        (2 * PAD_IN + st.set.bar_split_gap - 2 * gap).max(0)
    } else {
        sw
    }
}

/// плашка бара (плавающего, раздельного, уже экрана): выбранный стиль подложки или классический вид темы
pub(crate) fn plate(ui: &mut Ui, st: &State, r: R) {
    crate::panel_look::plate_fill(ui, st, r);
}

/// свои цвета и шрифт бара: действуют на то, что рисуется внутри (сам бар, всплывающие панели от него), и только на это время
pub(crate) fn with_look(ui: &mut Ui, s: &Settings, f: impl FnOnce(&mut Ui)) {
    let saved = ui.t;
    if let Some(v) = neri_px::theme::parse_hex(&s.bar_ink).filter(|_| !s.bar_ink.is_empty()) {
        let ink = crate::gfx::C::hex(v);
        ui.t.text = ink;
        ui.t.text_hi = ink;
        ui.t.text_dim = ink.lerp(saved.bg, 0.35);
        ui.t.text_faint = ink.lerp(saved.bg, 0.55);
    }
    if let Some(v) = neri_px::theme::parse_hex(&s.bar_accent).filter(|_| !s.bar_accent.is_empty()) {
        let a = crate::gfx::C::hex(v);
        ui.t.red = a;
        ui.t.ember = a;
    }
    if s.bar_font.is_empty() {
        f(ui);
    } else {
        crate::widgets::with_family(ui, &s.bar_font, f);
    }
    ui.t = saved;
}

/// нарисовать то, что открывается от бара: с его цветами и шрифтом, если так настроено
pub(crate) fn as_panel(ui: &mut Ui, st: &State, f: impl FnOnce(&mut Ui)) {
    if st.set.popup_follow_bar {
        with_look(ui, &st.set, f);
    } else {
        f(ui);
    }
}

/// окно посреди экрана: цвета и шрифт — как у всего от бара, плотность — своя («прозрачность лаунчера»)
pub(crate) fn as_window(ui: &mut Ui, st: &State, f: impl FnOnce(&mut Ui)) {
    as_panel(ui, st, |ui| with_window_alpha(ui, &st.set, f));
}

/// the same with an opacity of the window's own (percent; 0 = the shared window density). Never below 35 %: a plate thinner than that
/// cannot keep its text readable on a busy wallpaper
pub(crate) fn as_window_own(ui: &mut Ui, st: &State, own_pct: i32, f: impl FnOnce(&mut Ui)) {
    if own_pct <= 0 {
        return as_window(ui, st, f);
    }
    let own = (own_pct as f32 / 100.0).max(0.35);
    as_panel(ui, st, |ui| {
        let saved = ui.t.glass;
        ui.t.glass = own;
        f(ui);
        ui.t.glass = saved;
    });
}

pub(crate) fn with_window_alpha(ui: &mut Ui, s: &Settings, f: impl FnOnce(&mut Ui)) {
    let saved = ui.t.glass;
    ui.t.glass = window_density(s.window_alpha, saved);
    f(ui);
    ui.t.glass = saved;
}

/// 0 — как «плотность панелей»
fn window_density(own: f32, panels: f32) -> f32 {
    if own > 0.0 {
        own
    } else {
        panels
    }
}

/// подложка всплывающей панели и дока «как у бара»: тот же стиль, скругление, рамка и прозрачность. false — у бара ничего своего
/// (или так выбрано в настройках): пусть рисуется обычная рамка темы, как раньше
pub(crate) fn follow_plate(ui: &mut Ui, st: &State, r: R) -> bool {
    plate_for(ui, st, r, false)
}

/// то же для окна посреди экрана (лаунчер, меню питания): стиль бара, но плотность — «плотность панелей» из цветов, а не
/// прозрачность того, что выпадает из бара
pub(crate) fn window_plate(ui: &mut Ui, st: &State, r: R) -> bool {
    plate_for(ui, st, r, true)
}

/// прозрачность подложки; 0 — как задаёт сама тема
fn plate_alpha(window: bool, popup: f32, bar: f32, glass: f32, guard: bool) -> f32 {
    if window {
        glass
    } else if popup > 0.0 {
        popup
    } else if bar > 0.0 {
        // на панели текст и списки: без своей прозрачности она не прозрачнее порога читаемости, даже если сам бар прозрачнее
        // a plate the owner gave no opacity of its own: the guard keeps it dense (90 %); an opacity the owner sets (popupAlpha) is theirs, and the text gets a backing instead
        bar.max(if guard { 0.9 } else { 0.6 })
    } else {
        0.0
    }
}

/// which kind of plate lies under the text of a surface, for the readability guard's backing
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PlateClass {
    /// launcher, power menu, cheat sheet: the window opacity
    Window,
    /// pop-ups, menus, notifications, tips: the pop-up opacity (or the bar's)
    Panel,
    /// settings and the like: the density of the panels
    Glass,
}

pub(crate) fn scrim_for_surface(st: &State, kind: &crate::app::SKind, t: &crate::theme::Theme) -> Option<crate::gfx::C> {
    use crate::app::{Modal, SKind};
    let class = match kind {
        SKind::Modal => match st.modal {
            // the Orbit look draws the search window and the clipboard on the popup glass token, like a drop-down
            Some(Modal::Launcher | Modal::Clipboard | Modal::Games) if st.set.look_id() == neri_px::look::LookId::Orbit => PlateClass::Panel,
            Some(Modal::Launcher | Modal::Clipboard | Modal::Power | Modal::Cheat | Modal::Games | Modal::Colour) => PlateClass::Window,
            Some(Modal::Walls) | None => return None,
            _ => PlateClass::Glass,
        },
        SKind::Popup | SKind::Menu | SKind::Notifs | SKind::Tip | SKind::Osd => PlateClass::Panel,
        _ => return None,
    };
    scrim_for_class(st, t, class)
}

/// RG-2: under the guard the plate is only `SCRIM_FLOOR` dense, so the worst backdrop (white behind a dark theme, black behind a light one)
/// still shows through it. The text roles are lifted until each reaches 4.5:1 against that worst case, so grey secondary text, hints and
/// faint labels stay readable on a see-through panel without a patch behind them. Accent colours and fills are not touched
/// the nominal contrast the lift aims at: the lab measures small text from its antialiased strokes, which land near 0.8 of the nominal ratio, so 6.0 shows as about 4.8
const INK_TARGET: f32 = 6.0;
/// the roles keep their order: the main text a little above the target, hints at it, so a see-through panel is still a hierarchy
const INK_TARGETS: [f32; 3] = [8.0, 7.0, INK_TARGET];

/// the backdrop that is hardest on this theme's text: the lightest one behind a dark theme, the darkest behind a light one (both from the theme)
pub(crate) fn worst_backdrop(t: &crate::theme::Theme) -> crate::gfx::C {
    if t.light {
        t.text_hi
    } else {
        crate::theme::WHITE
    }
}

pub(crate) fn lift_ink(t: &mut crate::theme::Theme, backing: crate::gfx::C) {
    let bg = crate::gfx::C(0xff00_0000 | (backing.0 & 0x00ff_ffff)).lerp(worst_backdrop(t), 1.0 - crate::theme::SCRIM_FLOOR);
    for (role, target) in [&mut t.text, &mut t.text_dim, &mut t.text_faint].into_iter().zip(INK_TARGETS) {
        *role = crate::widgets::readable(*role, bg, target);
    }
}

/// the backing colour for text on a plate of this class (None: guard off, or the plate is dense enough). Used by the live renderer and by `shot`
pub(crate) fn scrim_for_class(st: &State, t: &crate::theme::Theme, class: PlateClass) -> Option<crate::gfx::C> {
    let s = &st.set;
    if !s.readability_guard {
        return None;
    }
    let plate = match class {
        PlateClass::Window => window_density(s.window_alpha, t.glass),
        PlateClass::Glass => t.glass,
        // the Orbit look's popups are drawn on the popup glass token (`POPUP_DENSITY` of the glass), not on the bare glass
        PlateClass::Panel if s.look_id() == neri_px::look::LookId::Orbit && !s.popup_follow_bar => {
            if s.popup_alpha > 0.0 { s.popup_alpha } else { t.glass * neri_px::tokens::POPUP_DENSITY }
        }
        PlateClass::Panel => {
            let own = !s.bar_panel.is_empty() || s.bar_alpha > 0.0 || s.bar_radius >= 0 || s.bar_border >= 0;
            if s.popup_follow_bar && (own || s.popup_alpha > 0.0) {
                let a = plate_alpha(false, s.popup_alpha, s.bar_alpha, t.glass, s.readability_guard);
                if a > 0.0 { a } else { t.glass }
            } else {
                t.glass
            }
        }
    };
    t.scrim_for(plate)
}

fn plate_for(ui: &mut Ui, st: &State, r: R, window: bool) -> bool {
    let s = &st.set;
    let own = !s.bar_panel.is_empty() || s.bar_alpha > 0.0 || s.bar_radius >= 0 || s.bar_border >= 0;
    if !s.popup_follow_bar || (!own && (window || s.popup_alpha == 0.0)) {
        return false;
    }
    let alpha = plate_alpha(window, s.popup_alpha, s.bar_alpha, ui.t.glass, s.readability_guard);
    crate::panel_look::popup_fill(ui, st, r, alpha, window);
    true
}

/// the bar's own tiles (power, settings, control, layout, mode) keep their classic framed look only while nothing is chosen for the module:
/// a container shape, a fill, a plate or an icon design of its own turns the frame off, so the choice shows
pub(crate) fn legacy_frame(st: &State, m: &str) -> bool {
    let s = &st.set;
    crate::baricons::shape_of(s, m) == "none"
        && crate::baricons::fill_of(s, m) == "none"
        && crate::modchip::pick(s, m) == "none"
        && s.bar_icon_style.is_empty()
        && !s.bar_icon_styles.contains_key(m)
}

/// a button of the bar: the classic framed tile, or (once the module has a look of its own) its glyph or text alone, drawn in the module's
/// container and plate
#[allow(clippy::too_many_arguments)]
fn bar_button(ui: &mut Ui, st: &State, m: &str, r: R, label: &str, icon: &str, tone: Tone, active: bool, act: Act) {
    if legacy_frame(st, m) {
        ui.button(r, label, icon, tone, active, true, act);
        return;
    }
    let t = ui.t;
    let hov = ui.hover(r);
    let col = match tone {
        Tone::Danger => if hov || active { t.text_hi } else { t.red },
        _ => if hov || active { t.text_hi } else { t.text },
    };
    let cy = r.y + r.h / 2;
    let mut x = r.x;
    if !icon.is_empty() {
        x = if label.is_empty() { r.x + (r.w - 14) / 2 } else { r.x + 7 };
        crate::iconmotion::draw(ui, icon, R::new(x, crate::panel_look::icon_y(cy), 14, 14), col, neri_px::vicon::St::FULL);
        x += 14 + 5;
    }
    if !label.is_empty() {
        if icon.is_empty() {
            ui.text_center(PX, r, label, col);
        } else {
            ui.text_in(PX, R::new(x, r.y, r.right() - x, r.h), label, col);
        }
    }
    ui.zone(r, act, Cur::Pointer);
}

/// modules that are text (no glyph of their own to put in a container): the container goes round the whole module
pub(crate) fn text_module(m: &str) -> bool {
    matches!(m, "kb" | "cpu" | "ram" | "temp" | "gpu" | "disk" | "netspeed" | "mode" | "bat")
}

/// бар для образца в настройках (panel_look::preview): тот же рисунок, но без следов на настоящем баре (места щелчков, ширина, остров)
pub(crate) fn draw_preview(ui: &mut Ui, st: &State, out: &str, w: i32, h: i32) {
    set_height(&st.set);
    let saved = (INPUT.with(|i| i.borrow().clone()), INPUT_EXTRA.with(|x| x.borrow().clone()), BAR_W.with(|b| b.get()));
    with_look(ui, &st.set, |ui| draw_bar(ui, st, out, w, h));
    INPUT.with(|i| *i.borrow_mut() = saved.0);
    INPUT_EXTRA.with(|x| *x.borrow_mut() = saved.1);
    BAR_W.with(|b| b.set(saved.2));
}

#[cfg(test)]
thread_local! {
    /// the modules the sample in settings drew, in drawing order (the test that the sample shows the whole bar)
    static DRAWN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn take_drawn() -> Vec<String> {
    DRAWN.with(|d| std::mem::take(&mut *d.borrow_mut()))
}

/// how long the bar wants to be along its edge to show every module at its own size (the sample in settings fits it to its room by scaling,
/// it never drops a module): the width of a top or bottom bar, the height of a side bar
pub(crate) fn natural_len(ui: &mut Ui, st: &State, out: &str, notch_clear: bool) -> i32 {
    let set = &st.set;
    set_height(set);
    if vert(set) {
        let mid = set.num("bar_mid");
        let nat = vtasks_h(st, out, i32::MAX);
        let mut g = [0; 3];
        for (i, l) in [&set.bar_left, &set.bar_center, &set.bar_right].into_iter().enumerate() {
            let room = if l.iter().any(|m| m == "tasks") { nat } else { 0 };
            g[i] = col(ui, st, out, &mut l.iter(), Flow { from: 0, dir: 1, draw: false, room });
        }
        let mids = mid * ((g[0] > 0 && (g[1] > 0 || g[2] > 0)) as i32 + (g[1] > 0 && g[2] > 0) as i32);
        return g.iter().sum::<i32>() + mids + set.num("bar_pad_l") + set.num("bar_pad_r");
    }
    let mid = if split(set) { set.num("bar_mid").max(2 * PAD_IN + set.bar_split_gap) } else { set.num("bar_mid") };
    let ins = if shape(set) == "hug" { EAR / 2 } else { 0 };
    let nat = tasks_width(st, out, i32::MAX);
    let mut g = [0; 3];
    for (i, l) in [&set.bar_left, &set.bar_center, &set.bar_right].into_iter().enumerate() {
        let room = if l.iter().any(|m| m == "tasks") { nat } else { 0 };
        g[i] = row(ui, st, out, &mut l.iter(), Flow { from: 0, dir: 1, draw: false, room });
    }
    // an embedded notch replaces the centre group when the bar is drawn (draw_bar): the bar must be as long as the notch needs, measured with
    // all the room it could want. Measured as the clock it replaces, the sample came out too short, the notch was squeezed to the room left
    // between the side groups and its modules were laid over their neighbours (the orbs over the clock glyph, the control icon over Wi-Fi)
    if embedded(set) {
        let was = BAR_W.with(|b| b.replace(1 << 20));
        g[1] = module(ui, st, out, "notch", 0, true);
        BAR_W.with(|b| b.set(was));
    }
    let mids = mid * ((g[0] > 0 && (g[1] > 0 || g[2] > 0)) as i32 + (g[1] > 0 && g[2] > 0) as i32);
    let sum = g.iter().sum::<i32>() + mids + set.num("bar_pad_l") + set.num("bar_pad_r") + 2 * ins + plate_edge(set, "bar_pad_l") + plate_edge(set, "bar_pad_r") + shade(set);
    if !notch_clear || !embedded(set) {
        return sum;
    }
    // a design tile: an embedded notch sits in the middle of the bar, so the sample is long enough for it to clear the longer side group on both sides
    let cw = row(ui, st, out, &mut set.bar_notch_mods.iter(), Flow { from: 0, dir: 1, draw: false, room: 0 });
    let pw = (cw + 2 * set.num("bar_notch_pad")).max(set.num("bar_notch_width"));
    let side = g[0].max(g[2]) + mid;
    sum.max(2 * side + pw + set.num("bar_pad_l") + set.num("bar_pad_r") + 2 * ins + shade(set))
}

/// свои цвета и шрифт бара (настройки → бар → вид): на всё, что бар рисует
pub fn draw(ui: &mut Ui, st: &State, out: &str, w: i32, h: i32) {
    let s = &st.set;
    with_look(ui, s, |ui| draw_bar(ui, st, out, w, h));
    // выемка внутри бара: щелчки принимают сам бар (у hug — с ушами) и открытая выемка; остальная высокая поверхность прозрачна и пропускает мышь
    if embedded(s) {
        let mut v = vec![R::new(0, 0, w, bar_h() + if shape(s) == "hug" { EAR } else { 0 })];
        v.extend(INPUT_EXTRA.with(|x| x.borrow().clone()));
        INPUT.with(|i| *i.borrow_mut() = Some(v));
    }
}

/// силуэт выемки одной фигурой: (flare) от края экрана расширяется «ушами» к плашке, внизу закруглённые углы; одна заливка и одна кромка.
/// how a notch is painted: the flared shoulders, the corner radius, the fill and the outline
#[derive(Clone, Copy)]
struct NotchPaint {
    flare: bool,
    br: i32,
    fill: crate::gfx::C,
    border: Option<crate::gfx::C>,
}

/// the four numbers `row` and `col` share: where the run starts, which way it goes, whether it draws (false: only measures) and the room
/// the desktop windows take in it
#[derive(Clone, Copy)]
struct Flow {
    from: i32,
    dir: i32,
    draw: bool,
    room: i32,
}

/// y0 — верх силуэта (у выемки внутри бара не от края экрана), hh — высота
fn notch_silhouette(ui: &mut Ui, x0: i32, pw: i32, y0: i32, hh: i32, paint: NotchPaint) {
    let NotchPaint { flare, br, fill, border } = paint;
    let br = br.min(hh / 2);
    for y in 0..hh {
        let d = (EAR - y) as f32 - 0.5;
        let fl = if flare && y < EAR { (((EAR as f32) - ((EAR * EAR) as f32 - d * d).max(0.0).sqrt()).round() as i32 + 1).clamp(1, EAR) } else { 0 };
        let rows_in = y - (hh - br);
        let inset = if rows_in >= 0 { (br as f32 - ((br * br) as f32 - ((rows_in as f32) + 0.5).powi(2)).max(0.0).sqrt()).round() as i32 } else { 0 };
        let (l, r) = (x0 - fl + inset, x0 + pw + fl - 1 - inset);
        ui.cv.fill(R::new(l, y0 + y, r - l + 1, 1), fill);
        if let Some(border) = border {
            if y == hh - 1 {
                ui.cv.fill(R::new(l, y0 + y, r - l + 1, 1), border);
            } else {
                // боковая кромка во всю ступеньку закругления, чтобы контур был сплошным
                let nl = if y + 1 < hh { x0 - fl + inset } else { l };
                let sw = (l - nl).abs().max(1);
                ui.cv.fill(R::new(l.min(nl), y0 + y, sw, 1), border);
                ui.cv.fill(R::new(r - sw + 1, y0 + y, sw, 1), border);
            }
        }
    }
}

/// the Orbit body of the notch and of the island: ONE shape for pill, banner and panel, flat top flush with the screen edge (its top corners
/// and ring are drawn above the edge and clipped away), round lower corners, one glass fill, a soft ring only on the sides and the bottom.
/// `rad` is the notch's own radius setting (9 = untouched: the Orbit token), `alpha` the plate opacity, `e` how open it is (the shadow grows)
pub fn orbit_body(ui: &mut Ui, st: &State, r: R, rad: i32, alpha: f32, e: f32) {
    let s = &st.set;
    let tk = crate::orbitkit::tok(ui, st);
    // no colour, style or opacity of its own: the body is the bar's plate (its fill, outline and corner radius), in every bar shape
    let own = !s.bar_notch_color.is_empty() || !s.bar_notch_panel.is_empty() || s.bar_notch_alpha > 0.0;
    let plate = crate::panel_look::bar_plate(s, &ui.t);
    let bp = if own { None } else { crate::widgetpanel::plate_colours(ui, st, &plate.style, plate.alpha, plate.opts) };
    let rad = match (&bp, rad) {
        (Some((brad, ..)), 9) => *brad,
        (None, 9) => neri_px::tokens::ORBIT_RADIUS,
        _ => rad,
    }
    .clamp(0, (r.h).min(r.w / 2));
    let full = R::new(r.x, r.y - rad - 2, r.w, r.h + rad + 2);
    ui.cv.push_clip(R::new(r.x - 24, r.y, r.w + 48, r.h + 24));
    if s.bar_notch_shadow && e > 0.02 {
        crate::widgetpanel::soft_shadow(ui, full, rad, ui.t.shade.alpha(1.0), tk.shadow_bar.alpha * e, tk.shadow_bar.blur, tk.shadow_bar.dy);
    }
    ui.cv.pop_clip();
    ui.cv.push_clip(r);
    let tp = crate::prof::start();
    if s.bar_notch_blur {
        ui.cv.blur_round(full, rad);
    }
    crate::prof::record("part:blur_round", tp, 0);
    let tp = crate::prof::start();
    match bp {
        Some((_, fill, border, bw)) => {
            // the open card is denser than the closed plate: it carries text and graphs
            let a = (fill.a() as f32 / 255.0).max(0.92 * e);
            crate::widgetpanel::round_fill(ui, full, rad, fill.alpha(a));
            if s.bar_notch_border && bw > 0 {
                crate::widgetpanel::round_ring(ui, full, rad, bw, border);
            }
        }
        None => {
            crate::widgetpanel::round_fill(ui, full, rad, tk.glass.card.alpha(alpha.clamp(0.0, 1.0)));
            if s.bar_notch_border {
                crate::widgetpanel::round_ring(ui, full, rad, 1, tk.border.soft.alpha(0.55));
            }
        }
    }
    crate::prof::record("part:round_fill", tp, 0);
    ui.cv.pop_clip();
}

/// the open card of a notch in the bar is the bar's own plate (a drop of it) unless the user gave the notch a colour, a style or an opacity of
/// its own, or the bar is not a plate (a split bar, a strip, a hugging bar)
pub fn drop_follows_bar(set: &Settings) -> bool {
    !split(set) && !strip(set) && shape(set) != "hug" && set.bar_notch_color.is_empty() && set.bar_notch_panel.is_empty() && set.bar_notch_alpha == 0.0 && crate::widgetpanel::valid_style(&set.bar_panel)
}

/// the open card as a drop of the bar: the bar's plate (the same recipe: fill, border, radius, blur, shadow) continues below the bar's bottom edge
/// over `r`'s x range down to its bottom, its top rows taken over from the bar, and two concave fillets join it to the bar's bottom edge, so
/// bar and card are one silhouette with one outline
fn bar_drop(ui: &mut Ui, st: &State, r: R, bar_bottom: i32, e: f32) {
    let set = &st.set;
    // THE plate of the bar: the notch takes everything from it
    let bp = crate::panel_look::bar_plate(set, &ui.t);
    let Some((brad, fill, border, bw)) = crate::widgetpanel::plate_colours(ui, st, &bp.style, bp.alpha, bp.opts) else { return };
    let rad = if set.bar_notch_radius == 9 { brad } else { set.bar_notch_radius }.clamp(0, 24);
    let top = bar_bottom - DROP_JOIN;
    let body = R::new(r.x, top - rad - 2, r.w, r.bottom() - (top - rad - 2));
    // the soft shadow of the bar's plate, only below the bar
    if set.bar_notch_shadow && set.bar_shadow > 0 && set.bar_shadow_size > 0 {
        let tk = crate::orbitkit::tok(ui, st);
        ui.cv.push_clip(R::new(r.x - 24, bar_bottom, r.w + 48, r.h + 24));
        crate::widgetpanel::soft_shadow(ui, body, rad, ui.t.shade.alpha(1.0), tk.shadow_bar.alpha * e, tk.shadow_bar.blur, tk.shadow_bar.dy);
        ui.cv.pop_clip();
    }
    let f = ((DROP_FILLET as f32) * (e * 2.0).min(1.0)).round() as i32;
    ui.cv.push_clip(R::new(r.x, top, r.w, r.bottom() - top + 1));
    if set.bar_blur && set.bar_notch_blur && fill.a() < 255 {
        ui.cv.blur_round(body, rad);
    }
    crate::widgetpanel::round_fill(ui, body, rad, fill);
    ui.cv.pop_clip();
    // the outline of the drop starts where the fillets end: above that the sides are inside the silhouette
    let ring_top = bar_bottom + f.max(1);
    ui.cv.push_clip(R::new(r.x, ring_top, r.w, r.bottom() - ring_top + 1));
    crate::widgetpanel::round_ring(ui, body, rad, bw, border);
    ui.cv.pop_clip();
    if f < 2 {
        return;
    }
    // the rows the bar left, beside the drop: plain fill (no border there, the outline turns down into the fillet)
    let yb = bar_bottom - 1;
    for (x0, dir) in [(r.x - f, 1), (r.right(), -1)] {
        ui.cv.fill(R::new(x0, top, f, DROP_JOIN), fill);
        // the concave corner: the material outside a circle of radius f whose centre lies below the bar's bottom edge, beside the drop
        let cx = if dir == 1 { x0 as f32 } else { (x0 + f) as f32 };
        let cy = (yb + 1 + f) as f32;
        for py in (yb + 1)..(yb + 1 + f) {
            for px in x0..x0 + f {
                let d = ((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt() - f as f32;
                let cov = (d + 0.5).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                ui.cv.fill(R::new(px, py, 1, 1), fill.alpha(fill.a() as f32 / 255.0 * cov));
                let ring = cov * (bw as f32 + 0.5 - d).clamp(0.0, 1.0);
                if ring > 0.0 {
                    ui.cv.fill(R::new(px, py, 1, 1), border.alpha(border.a() as f32 / 255.0 * ring));
                }
            }
        }
    }
}

/// раскрытость выемки 0..1: к цели (1 — открыта) за ~0,18 с; без анимаций в настройках — сразу. Пока идёт, просит новые кадры
fn notch_progress(ui: &mut Ui, st: &State, open: bool) -> f32 {
    if let Some(f) = NOTCH_FREEZE.with(|x| x.get()) {
        return f;
    }
    let target = if open { 1.0 } else { 0.0 };
    let (p, last) = NOTCH_ANIM.with(|a| a.get());
    if !st.set.anim() || st.set.bar_notch_speed == "off" {
        NOTCH_ANIM.with(|a| a.set((target, None)));
        return target;
    }
    if (p - target).abs() < 0.001 {
        NOTCH_ANIM.with(|a| a.set((target, None)));
        return target;
    }
    let now = std::time::Instant::now();
    let dt = last.map(|t| now.duration_since(t).as_secs_f32()).unwrap_or(0.0).min(0.05);
    // the motion tokens (140 / 240 / 350 ms) scaled by the animation speed; closing is quicker than opening
    let m = neri_px::motion::Motion::new(true, st.set.anim_speed, false);
    let token = match st.set.bar_notch_speed.as_str() {
        "fast" => neri_px::motion::FAST,
        "slow" => neri_px::motion::SLOW,
        _ => neri_px::motion::NORMAL,
    };
    let dur = (m.ms(token, neri_px::motion::Group::Panel) / 1000.0 * if open { 1.0 } else { 0.7 }).max(0.02);
    let np = if p < target { (p + dt / dur).min(target) } else { (p - dt / dur).max(target) };
    NOTCH_ANIM.with(|a| a.set((np, Some(now))));
    ui.anim = true;
    np
}

/// the one easing of the notch: OutCubic (the motion spec: big layout moves are OutCubic with no bounce)
fn ease(p: f32) -> f32 {
    neri_px::motion::ease_out_cubic(p.clamp(0.0, 1.0))
}

thread_local! {
    /// true only during the notch's look-ahead before the bar's plate is drawn (the other measuring calls must not set the drop)
    static PRE_DROP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    /// the open notch card hangs under the bar as a drop of the same plate: the x range [x0, x1) in which the bar leaves its bottom two rows
    /// to the drop (set by the notch while it is open and a plate bar carries it, None otherwise)
    static NOTCH_DROP: std::cell::Cell<Option<(i32, i32)>> = const { std::cell::Cell::new(None) };
}

thread_local! {
    /// событие в выемке: было ли оно в прошлый кадр и с какого момента (плашка расширяется и сужается плавно, а не прыжком)
    static NOTCH_EVT: std::cell::Cell<(bool, Option<std::time::Instant>)> = const { std::cell::Cell::new((false, None)) };
}

/// pictures: each starts from a fresh state
pub fn reset_event_widen() {
    NOTCH_EVT.with(|e| e.set((false, None)));
}

/// how far the notch plate has widened for an event (0..1); `open_ms` / `close_ms` 0 or animations off: at once
fn event_widen(event: bool, open_ms: f32, close_ms: f32, now: std::time::Instant) -> f32 {
    let ms = if event { open_ms } else { close_ms };
    let (was, since) = NOTCH_EVT.with(|e| e.get());
    let since = match since {
        Some(s) if was == event => s,
        // nothing seen yet: an event that is already there counts as settled
        None => {
            let settled = now.checked_sub(std::time::Duration::from_secs(5)).unwrap_or(now);
            NOTCH_EVT.with(|e| e.set((event, Some(settled))));
            settled
        }
        _ => {
            NOTCH_EVT.with(|e| e.set((event, Some(now))));
            now
        }
    };
    if ms <= 0.0 {
        return event as u8 as f32;
    }
    let e = ease((now.saturating_duration_since(since).as_secs_f32() * 1000.0 / ms).min(1.0));
    if event { e } else { 1.0 - e }
}

/// the tab of the open notch card (1 is the music page, the only one that draws the equaliser bands)
pub fn notch_tab_now() -> usize {
    NOTCH_TAB.with(|t| t.get())
}

/// the notch card is open (its music page draws every band, the closed notch only the five of the small equaliser)
pub fn notch_is_open() -> bool {
    NOTCH_OPEN.with(|o| o.get())
}

/// the heights, in pixels, of the five bars of the small equaliser for these levels; what is drawn depends on nothing else, so a new frame whose
/// heights equal the last one would be the same picture and is not drawn
pub fn eq_heights(viz: &[f32], playing: bool) -> [i32; 5] {
    let mut h = [2; 5];
    if playing {
        for (i, x) in h.iter_mut().enumerate() {
            *x = (2.0 + viz.get(i * 4 + 2).copied().unwrap_or(0.0) * 12.0).round() as i32;
        }
    }
    h
}

/// «выемка» (динамический остров, как у crest, latto и Ripple — своя реализация) и для самостоятельной формы «notch», и внутри любого верхнего бара
/// (at = Some(x): вместо группы «по центру»; возвращает ширину закрытой). Содержимое — свой список модулей выемки (bar_notch_mods): живая часть
/// «notchdyn» (музыка, таблетка острова для события, время), индикаторы и что угодно ещё. Раскрывается при наведении или по щелчку карточкой с
/// вкладками (сводка, музыка, календарь, система, уведомления) с анимацией: плашка растёт, содержимое проявляется, вкладки скользят.
/// Закрытая и открытая — одна фигура; прозрачное вокруг пропускает мышь
/// выемка со своими цветами: текст, акцент и контраст на цветной заливке — только на время её рисования
fn notch_core(ui: &mut Ui, st: &State, out: &str, w: i32, at: Option<i32>, measure: bool) -> i32 {
    let saved = ui.t;
    let set = &st.set;
    let mut ink = neri_px::theme::parse_hex(&set.bar_notch_ink).filter(|_| !set.bar_notch_ink.is_empty()).map(crate::gfx::C::hex);
    // на светлой цветной заливке текст по умолчанию тёмный, иначе его не прочесть
    if ink.is_none() && !set.bar_notch_color.is_empty() && set.bar_notch_color != "dark" {
        let (r, g, b) = crate::widgets::color(&saved, &set.bar_notch_color).rgbf();
        if 0.299 * r + 0.587 * g + 0.114 * b > 0.55 {
            ink = Some(saved.bg);
        }
    }
    if let Some(ink) = ink {
        ui.t.text = ink;
        ui.t.text_hi = ink;
        ui.t.text_dim = ink.lerp(saved.bg, 0.25);
        ui.t.text_faint = ink.lerp(saved.bg, 0.45);
    }
    if let Some(a) = neri_px::theme::parse_hex(&set.bar_notch_accent).filter(|_| !set.bar_notch_accent.is_empty()) {
        ui.t.red = crate::gfx::C::hex(a);
        ui.t.ember = crate::gfx::C::hex(a);
    }
    let pw = notch_draw(ui, st, out, w, at, measure, saved);
    ui.t = saved;
    pw
}

/// what the notch shows right now; exactly one, by priority: the open card, then an event (notification, volume or brightness pill), then
/// the player, then the idle clock
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotchContent {
    Idle,
    Media,
    Event,
    Expanded,
}

pub fn notch_content(open: bool, event: bool, playing: bool, show: &str) -> NotchContent {
    if open {
        NotchContent::Expanded
    } else if event {
        NotchContent::Event
    } else if playing && show != "clock" {
        NotchContent::Media
    } else {
        NotchContent::Idle
    }
}

fn notch_style(s: &Settings) -> &str {
    if s.bar_notch_panel.is_empty() { &s.bar_panel } else { &s.bar_notch_panel }
}

fn notch_draw(ui: &mut Ui, st: &State, out: &str, w: i32, at: Option<i32>, measure: bool, theme: neri_px::theme::Theme) -> i32 {
    let t = ui.t;
    let set = &st.set;
    let dynamic = set.bar_notch_dynamic;
    let click_mode = set.bar_notch_open == "click";
    let embedded = at.is_some() || PRE_DROP.with(|d| d.get());
    let mut list: Vec<String> = if set.bar_notch_mods.is_empty() { vec!["notchdyn".to_string()] } else { set.bar_notch_mods.clone() };
    if embedded {
        // что уже стоит на самом баре, в выемке внутри него не повторяется (иначе два запуска и двое столов рядом)
        list.retain(|m| m == "notchdyn" || m == "sep" || !st.set.bar_left.iter().chain(&st.set.bar_right).any(|x| x == m));
        while list.first().is_some_and(|m| m == "sep") {
            list.remove(0);
        }
        while list.last().is_some_and(|m| m == "sep") {
            list.pop();
        }
    }
    // Orbit: one body, flat top flush with the screen edge, round lower corners, no flared ears (standalone and embedded alike)
    let orbit = crate::orbitkit::on(st);
    let ear = if embedded || orbit { 0 } else { EAR };
    let pad = if embedded { set.num("bar_notch_pad") } else { 14 };
    let has_tasks = list.iter().any(|m| m == "tasks");
    let room = (w - 2 * ear - 2 * pad).max(120);
    let tw = if has_tasks { tasks_width(st, out, room * 6 / 10) } else { 0 };
    let chev = if dynamic && click_mode { 22 } else { 0 };
    let cw = row(ui, st, out, &mut list.iter(), Flow { from: 0, dir: 1, draw: false, room: tw }).min(room) + chev;
    // событие (уведомление, громкость…): плашка шире, чтобы таблетке острова было где раскрыться
    // one thing at a time: an event (notification, volume pill) never draws over an open card, the card never over an event
    let was_open = dynamic && NOTCH_OPEN.with(|o| o.get());
    let content = notch_content(was_open, dynamic && set.island && !matches!(crate::island::pick(st), crate::island::Pick::Nothing), st.media.playing() && !st.media.title.is_empty(), &set.bar_notch_show);
    let event = content == NotchContent::Event;
    let mut want_w = if embedded || set.bar_notch_fit { cw + 2 * pad } else { (w * set.num("bar_width_pc") / 100).max(cw + 2 * pad) };
    let motion = crate::island::motion(st);
    let widen = event_widen(event, motion.normal(neri_px::motion::Group::Panel), motion.close(neri_px::motion::Group::Panel), std::time::Instant::now());
    if widen > 0.0 {
        want_w = want_w.max(cw + 2 * pad + ((crate::island::metrics(bar_h()).pill_max + crate::island::NOTCH_GAP) as f32 * widen).round() as i32);
        if widen < 1.0 && !measure {
            ui.anim = true;
        }
    }
    // inside a bar the notch never grows into its neighbours: at most the room between the left and the right group (and their gaps)
    let free_w = if embedded {
        let mut side = |l: &[String]| row(ui, st, out, &mut l.iter(), Flow { from: 0, dir: 1, draw: false, room: 0 });
        let (lw, rw) = (side(&set.bar_left), side(&set.bar_right));
        let mid = set.num("bar_mid");
        let gaps = mid * ((lw > 0) as i32 + (rw > 0) as i32);
        (w - set.num("bar_pad_l") - set.num("bar_pad_r") - lw - rw - gaps).max(160)
    } else {
        i32::MAX
    };
    let pw = if embedded { want_w.max(set.num("bar_notch_width")).min(free_w) } else { want_w.clamp(160, w - 2 * ear) };
    let x0 = match at {
        Some(x) => x,
        None => (w - pw) / 2,
    };
    let cx = x0 + pw / 2;
    // the open card hangs under the bar as a drop of the bar's own plate (same fill, border, radius, blur; no colour or style of the notch's own set)
    let drop = embedded && drop_follows_bar(set);
    let bar_w_plate = w - shade(set);
    // the drop stays on the straight bottom edge of the bar, clear of its corners and of the concave fillets
    let edge = if drop { set.bar_radius.max(9) + DROP_FILLET + 4 } else { 4 };
    let ew = ((w * 45 / 100).clamp(540, 780)).min(if drop { (bar_w_plate - 2 * edge).max(pw) } else { i32::MAX }).max(pw);
    let ex_at = |e: f32| -> (i32, i32) {
        let full_x = (cx - ew / 2).clamp(edge, (if drop { bar_w_plate } else { w } - ew - edge).max(edge));
        let cur_w = pw + ((ew - pw) as f32 * e).round() as i32;
        let cur_x = x0 + ((full_x - x0) as f32 * e).round() as i32;
        (cur_x, cur_w)
    };
    let (y0, base_h) = (0, bar_h());
    // где выемка сейчас (по прошлой раскрытости): по этому прямоугольнику решаем, над ней ли мышь
    let (p_prev, _) = NOTCH_ANIM.with(|a| a.get());
    let (px_prev, pw_prev) = ex_at(ease(p_prev));
    let hh_prev = base_h + (CARD as f32 * ease(p_prev)).round() as i32;
    if measure {
        // before the bar's plate is drawn (nothing of this frame is known yet): where the drop will be, so the plate leaves it its bottom rows
        // (only when the last frame left no answer: a running notch keeps the exact one it stored itself)
        if drop && PRE_DROP.with(|d| d.get()) && NOTCH_DROP.with(|d| d.get()).is_none() {
            let still = NOTCH_FORCE.with(|f| f.get()) && (!st.set.anim() || st.set.bar_notch_speed == "off");
            let e0 = NOTCH_FREEZE.with(|x| x.get()).unwrap_or(if still { 1.0 } else { ease(p_prev) });
            if e0 > 0.02 {
                let (cx0, cw0) = ex_at(e0);
                NOTCH_DROP.with(|d| d.set(Some((cx0 - DROP_FILLET, cx0 + cw0 + DROP_FILLET))));
            }
        }
        return pw;
    }
    let hover = ui.hover(R::new(px_prev - if embedded { 4 } else { ear }, y0, pw_prev + if embedded { 8 } else { 2 * ear }, hh_prev)) || NOTCH_FORCE.with(|f| f.get());
    // одна всплывающая вещь за раз: карточка не открывается поверх панели от бара или меню и во время расстановки модулей рукой
    // a notification on the pill: the pointer on it drops the notification's card (`App::pill_tick`), it does not open the bar's own card over it
    let note_on_pill = set.island && !was_open && matches!(crate::island::pick(st), crate::island::Pick::Note(..));
    // a menu that the open card itself raised (snooze, a row's choices) must not close the card under it: the card stays while its menu shows
    let own_menu = was_open && st.menu.is_some();
    let busy = st.popup.is_some() || (st.menu.is_some() && !was_open) || st.bar_editing || note_on_pill;
    let open = dynamic && (hover || own_menu) && !busy && (!click_mode || was_open);
    if open != was_open {
        NOTCH_OPEN.with(|o| o.set(open));
        ui.anim = true;
    }
    let p = notch_progress(ui, st, open);
    let e = ease(p);
    let (cur_x, cur_w) = ex_at(e);
    let hh = base_h + (CARD as f32 * e).round() as i32;
    // заливка: как у бара (его прозрачность и стиль), тёмная или цвета акцента; прозрачность выемки — своя, если задана
    // цвета заливки берутся из темы, а не из своего цвета текста выемки
    let base = match set.bar_notch_color.as_str() {
        "" => theme.panel,
        "dark" => theme.bg.alpha(1.0),
        "accent" => crate::widgets::color(&theme, if !set.bar_notch_accent.is_empty() { &set.bar_notch_accent } else if !set.bar_accent.is_empty() { &set.bar_accent } else { "accent" }),
        c => crate::widgets::color(&theme, c),
    };
    let a = if set.bar_notch_alpha > 0.0 {
        set.bar_notch_alpha
    } else if set.bar_alpha > 0.0 {
        set.bar_alpha
    } else {
        (t.glass + 0.08).min(1.0)
    };
    // открытая карточка плотнее закрытой плашки: на ней текст и графики; свою прозрачность пользователь задаёт сам
    let a_now = if set.bar_notch_alpha > 0.0 { a } else { a + (a.max(0.9) - a) * e };
    let body_fill = base.alpha(a_now);
    let rad = set.num("bar_notch_radius");
    let sil = R::new(cur_x - ear, y0, cur_w + 2 * ear, hh);
    // закрытая выемка в баре невидима: бар выглядит как без неё, меняется только поведение; плашка появляется при открытии
    // в раздельном баре закрытую плашку рисует сам бар (как остальные группы); в сплошном — по настройке «плашка выемки»
    let draw_plate = !embedded || e > 0.02 || (set.bar_notch_plate == "always" && !split(set));
    if draw_plate && e > 0.02 && set.bar_notch_shadow {
        // мягкая тень под раскрытой выемкой: полосы по низу всё прозрачнее
        for k in 0..6 {
            ui.cv.fill(R::new(sil.x + 4 + k, sil.bottom() + k, sil.w - 8 - 2 * k, 1), crate::gfx::C::hex(0).alpha(0.16 * e * (1.0 - k as f32 / 6.0)));
        }
    }
    if draw_plate && set.bar_notch_blur {
        ui.cv.blur_rect(sil, rad);
    }
    if !drop {
        NOTCH_DROP.with(|d| d.set(None));
    }
    if drop {
        let f = ((DROP_FILLET as f32) * (e * 2.0).min(1.0)).round() as i32;
        NOTCH_DROP.with(|d| d.set(if e > 0.02 { Some((cur_x - f, cur_x + cur_w + f)) } else { None }));
        if e > 0.02 {
            bar_drop(ui, st, R::new(cur_x, y0, cur_w, hh), base_h, e);
        }
    } else if !draw_plate {
    } else if orbit && set.bar_notch_color.is_empty() {
        let tp = crate::prof::start();
        orbit_body(ui, st, sil, rad, if embedded { set.bar_alpha + (set.bar_alpha.max(0.9) - set.bar_alpha) * e } else { a_now }, e);
        crate::prof::record("part:notch-body", tp, 0);
    } else if embedded && set.bar_notch_color.is_empty() && crate::widgetpanel::valid_style(notch_style(set)) {
        // выемка в баре одного стиля с баром: тот же «стиль плашки», рамка и скругление из настроек; верхняя кромка уходит за край поверхности
        let mut o = crate::widgetpanel::Opts::bar(set);
        o.radius = rad;
        o.shadow = 0;
        if !set.bar_notch_border {
            o.border = 0;
        }
        let al = if set.bar_notch_alpha > 0.0 { set.bar_notch_alpha } else { set.bar_alpha + (set.bar_alpha.max(0.9) - set.bar_alpha) * e };
        let up = rad + 6;
        crate::widgetpanel::paint_opts(ui, st, notch_style(set), if set.bar_notch_alpha == 0.0 && e < 0.02 { set.bar_alpha } else { al }, o, R::new(cur_x, y0 - up, cur_w, hh + up));
    } else {
        notch_silhouette(ui, cur_x, cur_w, y0, hh, NotchPaint { flare: !embedded, br: rad, fill: body_fill, border: if set.bar_notch_border { Some(t.border) } else { None } });
    }
    if !embedded {
        ui.zone(R::new(cur_x, 0, cur_w, bar_h()), Act::BarBg, Cur::Default);
    }
    // модули — по центру верхней строки плашки (у закрытой она по содержимому)
    // при событии: содержимое прижато к левому полю, а таблетка острова занимает остаток плашки (с просветом), без съехавшего центра
    let centred = cur_x + (cur_w - (cw - chev)) / 2 - chev / 2;
    let rx = centred;
    let right = cur_x + cur_w - pad - chev;
    // the event takes the whole plate: its left edge glides from the end of the live row to the left padding while the row fades out under it
    let after_row = rx + cw - chev + crate::island::NOTCH_GAP;
    let free_l = if event { after_row + (((cur_x + pad) - after_row) as f32 * widen).round() as i32 } else { rx + cw - chev };
    let free = (free_l, right);
    crate::island::set_span(free.0.min(free.1), free.1);
    if event {
        crate::island::draw(ui, st, w, bar_h(), free, embedded);
    }
    if !event || widen < 0.98 {
        let old = ui.cv.opacity;
        if event {
            ui.cv.opacity = old * (1.0 - widen);
        }
        row(ui, st, out, &mut list.iter(), Flow { from: rx, dir: 1, draw: true, room: tw });
        ui.cv.opacity = old;
    }
    if chev > 0 {
        // по щелчку: стрелка у правого края плашки открывает и закрывает карточку
        let c = R::new(cur_x + cur_w - pad - 18, y0 + 4, 18, base_h - 8);
        ui.cv.icon(if open { "up" } else { "down" }, c.x + 3, c.y + 2, 1, if ui.hover(c) { t.text_hi } else { t.text_dim });
        ui.zone(c, Act::NotchToggle, Cur::Pointer);
    }
    // карточка проявляется со второй половины раскрытия (и гаснет первой при закрытии)
    let fade = ((e - 0.55) / 0.45).clamp(0.0, 1.0);
    if fade > 0.0 {
        let old = ui.cv.opacity;
        ui.cv.opacity = old * fade;
        let drop_pad = if drop { 6 } else { 0 };
        let card = R::new(cur_x + 14, y0 + base_h + 2 + drop_pad, cur_w - 28, CARD - 12);
        ui.cv.push_clip(R::new(card.x - 2, card.y - 2, card.w + 4, card.h + 4));
        notch_card(ui, st, out, card);
        ui.cv.pop_clip();
        ui.cv.opacity = old;
    }
    let shape_rect = R::new(cur_x - if embedded { 4 } else { ear }, y0, cur_w + if embedded { 8 } else { 2 * ear }, hh + 2);
    if embedded {
        INPUT_EXTRA.with(|x| x.borrow_mut().push(shape_rect));
    } else {
        INPUT.with(|i| *i.borrow_mut() = Some(vec![shape_rect]));
    }
    pw
}

/// карточка открытой выемки: вкладки и содержимое — те же карточки, что у виджетов и всплывашек Neri; при смене вкладки содержимое скользит
fn notch_card(ui: &mut Ui, st: &State, out: &str, r: R) {
    let t = ui.t;
    let tab = NOTCH_TAB.with(|x| x.get()).min(4);
    const TABS: [(&str, &str); 5] = [("сводка", "clock"), ("музыка", "music"), ("календарь", "cal"), ("система", "cpu"), ("уведомления", "bell")];
    let tw = r.w / 5;
    if crate::orbitkit::on(st) {
        orbit_tabs(ui, st, R::new(r.x, r.y, r.w, 28), &TABS, tab);
    }
    for (i, (name, icon)) in TABS.iter().enumerate().filter(|_| !crate::orbitkit::on(st)) {
        ui.button(R::new(r.x + i as i32 * tw, r.y, tw - 4, 24), name, icon, Tone::Ghost, i == tab, true, Act::NotchTab(i));
    }
    // the content comes in from the side of the new tab: the shared page motion (tab group: the fast token, a fade from 0.55, a 12 px slide)
    let (prev, at) = NOTCH_TABCHG.with(|c| c.get());
    let m = crate::orbitkit::motion(st, "popups", neri_px::motion::Group::Tab);
    let dur = m.fast(neri_px::motion::Group::Tab);
    let el = at.map_or(f32::MAX, |a| a.elapsed().as_secs_f32() * 1000.0);
    let old_op = ui.cv.opacity;
    let (dx, k) = if dur > 0.0 && el < dur {
        ui.anim = true;
        let f = m.page_dir(el, dur, if tab > prev { 1 } else { -1 });
        (f.dx.round() as i32, f.alpha)
    } else {
        (0, 1.0)
    };
    ui.cv.opacity = old_op * k;
    ui.cv.ox += dx;
    let top = if crate::orbitkit::on(st) { 36 } else { 32 };
    let body = R::new(r.x, r.y + top, r.w, r.h - top);
    ui.cv.push_clip(R::new(body.x - dx.abs() - 2, body.y - 2, body.w + 2 * dx.abs() + 4, body.h + 4));
    let tp = crate::prof::start();
    notch_tab_body(ui, st, out, body, tab);
    crate::prof::record("part:notch-tab-body", tp, 0);
    ui.cv.pop_clip();
    ui.cv.ox -= dx;
    ui.cv.opacity = old_op;
    let _ = t;
}

/// the tab row of the Orbit panel: one glass pill, the active page an accent capsule, icon and name centred in each cell
fn orbit_tabs(ui: &mut Ui, st: &State, r: R, tabs: &[(&str, &str)], active: usize) {
    use crate::popkit as pk;
    let t = pk::tokens(ui, &st.set);
    pk::fill(ui, r, r.h / 2, t.glass.card);
    pk::ring(ui, r, r.h / 2, t.border.soft);
    let n = tabs.len() as i32;
    let all = pk::cells(r.x + 2, r.y + 2, r.w - 4, r.h - 4, n, 0);
    let cover = pk::capsule(ui, st, &all, active);
    for (i, cell) in all.into_iter().enumerate() {
        let on_ = i == active;
        let hv = pk::hot(ui, st, cell, !on_);
        if !on_ && hv.0 > 0.0 {
            pk::fill(ui, cell, cell.h / 2, t.glass.card_hover.alpha(t.glass.card_hover.a() as f32 / 255.0 * hv.0));
        }
        let ink = t.roles.text.lerp(t.on_accent, cover[i]);
        let badge = if i == 4 && st.notifs.unread > 0 { (cell.h * 7 / 10).clamp(12, 18) + 4 } else { 0 };
        let label = crate::i18n::tr(tabs[i].0);
        let mut lw = ui.w(PX, label);
        // icon + gap + name, centred as one group; a narrow card drops the icon first, then cuts the name
        let with_icon = 14 + 6 + lw + badge + 12 <= cell.w;
        let ic = if with_icon { 20 } else { 0 };
        let label = if lw + badge + 12 > cell.w && !with_icon { ui.f.elide(PX, label, (cell.w - badge - 12).max(20)) } else { label.to_string() };
        lw = ui.w(PX, &label);
        let gx = cell.x + (cell.w - ic - lw - badge) / 2;
        if with_icon {
            pk::icon_in(ui, tabs[i].1, R::new(gx, cell.y, 14, cell.h), 14, ink);
        }
        ui.text_in(PX, R::new(gx + ic, cell.y, lw + 4, cell.h), &label, ink);
        // unread count: a small accent dot with the number on the notifications tab
        if i == 4 && st.notifs.unread > 0 {
            let d = (cell.h * 7 / 10).clamp(12, 18);
            let dot = R::new(cell.right() - d - 4, cell.y + (cell.h - d) / 2, d, d);
            pk::fill(ui, dot, d / 2, if on_ { t.on_accent } else { t.roles.accent });
            let num = st.notifs.unread.min(9).to_string();
            let nw = ui.w(font::px(10), &num);
            ui.text_in(font::px(10), R::new(dot.x + (d - nw) / 2, dot.y, nw + 2, d), &num, if on_ { t.roles.accent } else { t.on_accent });
        }
        if !on_ {
            ui.zone(cell, Act::NotchTab(i), Cur::Pointer);
        }
    }
}

/// the dashboard page of the Orbit panel (video): what plays on the left, volume and brightness over the quick tiles in the middle, the
/// notifications grouped by app on the right. Columns share one gap; everything sits on the shared popup kit
fn orbit_dash(ui: &mut Ui, st: &State, body: R) {
    use crate::popkit as pk;
    let t = pk::tokens(ui, &st.set);
    let c = t.roles;
    let gap = neri_px::tokens::GAP_ROW + 4;
    let lw = body.w * 28 / 100;
    let mw = body.w * 40 / 100;
    let (l, m, rr) = (R::new(body.x, body.y, lw, body.h), R::new(body.x + lw + gap, body.y, mw, body.h), R::new(body.x + lw + mw + 2 * gap, body.y, body.w - lw - mw - 2 * gap, body.h));
    // left: round cover, title, artist, seek line, transport
    let me = &st.media;
    let d = 76;
    let cover = R::new(l.x + (l.w - d) / 2, l.y, d, d);
    match st.art.get(&me.art).cloned().flatten() {
        Some(img) => {
            ui.cv.style.radius = (d / 2) as u8;
            ui.cv.image_scaled(&img, cover, 1.0);
        }
        None => {
            pk::fill(ui, cover, d / 2, t.glass.card_active);
            pk::icon_in(ui, "music", cover, 24, c.text_sub);
        }
    }
    let (title, artist) = if me.title.is_empty() { (crate::i18n::tr("тишина — ничего не играет").to_string(), String::new()) } else { (me.title.clone(), me.artist.clone()) };
    let lh = ui.f.line(PX);
    let ty = cover.bottom() + 6;
    let (title, artist) = (ui.f.elide(PX, &title, l.w), ui.f.elide(font::px(13), &artist, l.w));
    ui.text_center(PX, R::new(l.x, ty, l.w, lh), &title, c.text);
    ui.text_center(font::px(13), R::new(l.x, ty + lh, l.w, lh), &artist, c.text_sub);
    let sy = ty + 2 * lh + 6;
    let seek = R::new(l.x + 4, sy, l.w - 8, 4);
    pk::fill(ui, seek, 2, t.glass.card_active);
    if me.length > 0.0 {
        let fw = (seek.w as f64 * (me.now_pos() / me.length).clamp(0.0, 1.0)) as i32;
        pk::fill(ui, R::new(seek.x, seek.y, fw.max(4), 4), 2, c.accent);
    }
    ui.zone(R::new(seek.x, seek.y - 5, seek.w, 14), Act::MediaSeek, Cur::Pointer);
    let by = sy + 10;
    let bh = (body.bottom() - by).clamp(20, 32);
    for (k, (icon, act)) in [("prev", Act::MediaPrev), (if me.playing() { "pause" } else { "play" }, Act::MediaPlay), ("next", Act::MediaNext)].into_iter().enumerate() {
        let cell = R::new(l.x + (l.w - 3 * bh) / 2 + k as i32 * bh, by, bh, bh);
        if k == 1 {
            pk::fill(ui, cell, bh / 2, t.glass.card_active);
        }
        pk::icon_in(ui, icon, cell, 14, c.text);
        ui.zone(cell, act, Cur::Pointer);
    }
    // middle: two sliders, then the first four quick tiles in a 2 x 2 grid
    let a = &st.audio;
    let row = 28;
    crate::control::hslider(ui, st, R::new(m.x, m.y, m.w, row), if a.muted { "mute" } else { "speaker" }, (a.volume.min(1.0) as f32, a.muted), Act::VolMute, Act::VolSlider);
    crate::control::hslider(ui, st, R::new(m.x, m.y + row + 6, m.w, row), "sun", (st.bright.unwrap_or(0.0), st.bright.is_none()), Act::Block, if st.bright.is_some() { Act::CtlBrightH } else { Act::Block });
    let tiles = crate::control::tiles_of(st);
    let th = neri_px::tokens::size::TILE_H;
    let ty0 = m.y + 2 * row + 6 + gap;
    let th = th.min(((m.bottom() - ty0) - 6) / 2).max(36);
    for (i, (k, name, icon)) in tiles.iter().take(4).enumerate() {
        let cells = pk::cells(m.x, ty0 + (i as i32 / 2) * (th + 6), m.w, th, 2, 6);
        let cell = cells[i % 2];
        let on_ = crate::control::lit(st, k);
        pk::tile(ui, st, cell, crate::control::icon_of(st, k, icon), crate::i18n::tr(name), &crate::control::tile_sub(st, k, on_), on_, None, Act::Tile(k));
    }
    // right: the notifications, grouped by app (the newest app first), with a count
    // the clock and the weather first: they must never go missing while music plays
    let tm = local_now();
    let time = crate::clock::clock_text(&tm, false);
    let big = font::px(22);
    let tw = ui.w(big, &time);
    ui.text(big, rr.x + 2, rr.y, &time, c.text);
    let date = neri_px::i18n::long_date(crate::i18n::tr(crate::clock::RU_DAY_FULL[tm.wday as usize]), tm.day as u32, (tm.mon - 1) as usize, crate::i18n::tr(crate::clock::RU_MON[(tm.mon - 1) as usize]));
    let bl = ui.f.line(big);
    ui.text_in(font::px(12), R::new(rr.x + 2, rr.y + bl, rr.w, 16), &date, c.text_sub);
    match crate::weather::ready(st) {
        Some(wt) => {
            let ws = crate::weather::deg(wt.temp);
            let ww = ui.w(PX, &ws);
            if rr.w > tw + ww + 40 {
                pk::icon_in(ui, crate::weather::icon(wt.code, wt.day), R::new(rr.right() - ww - 26, rr.y + 2, 20, 20), 16, c.accent);
                ui.text_right(PX, R::new(rr.x, rr.y + 2, rr.w, 20), &ws, c.text);
            }
        }
        None => {
            let msg = crate::weather::status(st, "города ещё нет");
            let msg = ui.f.elide(font::px(12), &msg, rr.w - tw - 8);
            ui.text_right(font::px(12), R::new(rr.x + tw + 8, rr.y + 4, rr.w - tw - 8, 16), &msg, c.text_sub);
        }
    }
    let hist: Vec<&crate::notif::Note> = st.notifs.history.iter().rev().collect();
    let head = format!("{} {}", crate::i18n::tr("уведомления"), if hist.is_empty() { String::new() } else { format!("({})", hist.len()) });
    let hy = rr.y + bl + 20;
    ui.text_in(PX, R::new(rr.x, hy, rr.w, lh), head.trim_end(), c.text);
    let mut y = hy + lh + 4;
    if hist.is_empty() {
        neri_px::states::show(ui, R::new(rr.x, y, rr.w, 64), neri_px::states::State::<Act>::empty("bell", "тихо. ничего нового", "").size(neri_px::states::Size::Compact));
    }
    let mut apps: Vec<&str> = vec![];
    for n in &hist {
        if !apps.contains(&n.app.as_str()) {
            apps.push(&n.app);
        }
    }
    for app in apps {
        if y + 22 > rr.bottom() {
            break;
        }
        ui.text_in(font::px(12), R::new(rr.x + 2, y, rr.w, 16), &app.to_lowercase(), c.text_sub);
        y += 18;
        for n in hist.iter().filter(|n| n.app == app).take(2) {
            if y + 30 > rr.bottom() {
                break;
            }
            let row = R::new(rr.x, y, rr.w, 30);
            pk::row(ui, st, row, "bell", &n.summary, "", false, true, Act::NotifClick(n.id));
            // a close button on the row: dismisses it from the history without leaving the card
            let x = R::new(row.right() - 26, y + 3, 24, 24);
            let hv = ui.hover(x);
            if hv {
                pk::fill(ui, x, 12, t.glass.card_active);
            }
            pk::icon_in(ui, "close", x, 12, if hv { c.text } else { c.text_sub });
            ui.zone(x, Act::NotifDel(n.id), Cur::Pointer);
            y += 34;
        }
    }
}

/// the notifications page of the Orbit notch card: a header with the unread count and "clear", then one row per message (kind glyph, title,
/// app and time) with snooze and close on the row; a line at the foot counts what is snoozed. Every size comes from the bar through
/// `island::metrics`, so a thin bar gets compact rows and a tall one roomy rows
fn orbit_notifs(ui: &mut Ui, st: &State, body: R) {
    use crate::popkit as pk;
    let t = pk::tokens(ui, &st.set);
    let c = t.roles;
    let m = crate::island::metrics(bar_h());
    let lh = ui.f.line(PX);
    let hist: Vec<&crate::notif::Note> = st.notifs.history.iter().rev().collect();
    let head = if st.notifs.unread > 0 { crate::tf!("уведомления · {} новых", "notifications · {} new", "notificações · {} novas", st.notifs.unread) } else { crate::i18n::tr("уведомления").to_string() };
    ui.text_in(PX, R::new(body.x + 2, body.y, body.w - 110, lh + 4), &head, c.text);
    let snoozed = st.notifs.snoozed.len();
    let clear = R::new(body.right() - 96, body.y - 2, 96, lh + 8);
    if !hist.is_empty() {
        let hv = ui.hover(clear);
        pk::fill(ui, clear, clear.h / 2, if hv { t.glass.card_active } else { t.glass.card });
        pk::ring(ui, clear, clear.h / 2, t.border.soft);
        let cl = crate::i18n::tr("очистить");
        let cw = ui.w(PX, cl);
        ui.text_in(PX, R::new(clear.x + (clear.w - cw) / 2, clear.y, cw + 2, clear.h), cl, c.text_sub);
        ui.zone(clear, Act::NotifClear, Cur::Pointer);
    }
    let foot = if snoozed > 0 { lh + 6 } else { 0 };
    let top = body.y + lh + 10;
    if hist.is_empty() {
        neri_px::states::show(ui, R::new(body.x, top, body.w, 64), neri_px::states::State::<Act>::empty("bell", "тихо. ничего нового", "").size(neri_px::states::Size::Compact));
    }
    let rh = (m.tile + 16).clamp(36, 52);
    let gap = 4;
    // rows come in and go out through the shared list motion: a new one opens its room and fades up, a removed one leaves its room that closes
    let fxm = crate::orbitkit::motion(st, "notifs", neri_px::motion::Group::Element);
    let ge = neri_px::motion::Group::Element;
    let slot = crate::listfx::SLOT_NOTCH;
    crate::listfx::begin(slot);
    let mut ry = top + crate::listfx::ghosts(ui, slot, None, top, &fxm, ge);
    for n in hist.iter() {
        // the row whose arrow is open grows by the message: up to four wrapped lines of the body, then the sender and the time in full
        let open = st.notifs.detail == Some(n.id);
        let body_lines = if open && !n.body.trim().is_empty() {
            let avail = (body.w - (m.tile + 14) - 12).max(40);
            (ui.w(font::px(13), n.body.trim()) / avail + 1).clamp(1, 4)
        } else {
            0
        };
        let extra = if open { body_lines * (lh + 1) + if body_lines > 0 { 8 } else { 0 } } else { 0 };
        let rhx = rh + extra;
        if ry + rhx > body.bottom() - foot && ry > top {
            break;
        }
        let f = crate::listfx::row(slot, n.id as u64, rhx + gap, &fxm, ge);
        let row = R::new(body.x, ry, body.w, rhx);
        let (was_op, z0) = (ui.cv.opacity, ui.zones.len());
        let moving = f.grow < 1.0 || f.alpha < 1.0;
        if moving {
            ui.anim = true;
            ui.cv.opacity = was_op * f.alpha;
            ui.cv.push_clip(R::new(body.x - 2, ry, body.w + 4, (((rhx + gap) as f32 * f.grow).round() as i32).min(rhx + 2)));
        }
        let hv = pk::hot(ui, st, R::new(row.x, row.y, row.w, rh), true);
        pk::fill(ui, row, rh / 3, pk::card_fill(&t, t.glass.card, hv));
        pk::ring(ui, row, rh / 3, t.border.soft);
        ui.zone(row, Act::NotifClick(n.id), Cur::Pointer);
        let tile = R::new(row.x + 6, row.y + (rh - m.tile) / 2, m.tile, m.tile);
        pk::fill(ui, tile, m.tile / 3, if n.critical { c.accent.alpha(0.30) } else { c.accent.alpha(0.16) });
        pk::icon_in(ui, "bell", tile, tile.w * 6 / 10, c.accent);
        // the arrow sits left of snooze and close: a small round target, the chevron turns down when the details are open
        let abw = m.tile - 6;
        let bw = (m.tile + 2) * 2 + 10 + abw + 4;
        let tx = tile.right() + 8;
        let tw = row.right() - bw - tx;
        let title = ui.f.elide(PX, &n.summary, tw);
        ui.text_in(PX, R::new(tx, row.y + rh / 2 - lh - 1, tw, lh), &title, c.text);
        let sub = ui.f.elide(font::px(12), &format!("{} · {}", n.app, n.time), tw);
        ui.text_in(font::px(12), R::new(tx, row.y + rh / 2 + 1, tw, lh), &sub, c.text_sub);
        let ar = R::new(row.right() - 6 - 2 * (m.tile + 2) - abw - 2, row.y + (rh - abw) / 2, abw, abw);
        if ui.hover(ar) || open {
            pk::fill(ui, ar, ar.h / 2, t.glass.card_active);
        }
        pk::icon_in(ui, if open { "up" } else { "down" }, ar, ar.w * 7 / 10, if open { c.accent } else { c.text_sub });
        ui.zone(ar, Act::NotifDetail(n.id), Cur::Pointer);
        if open && body_lines > 0 {
            ui.cv.fill(R::new(tx, row.y + rh + 1, row.w - (tx - row.x) - 12, 1), t.border.soft);
            ui.wrap(font::px(13), R::new(tx, row.y + rh + 6, row.right() - tx - 12, body_lines * (lh + 1)), &n.body, c.text, body_lines as usize);
        }
        for (k, (icon, act)) in [("clock", Act::NotifSnooze(n.id)), ("close", Act::NotifDel(n.id))].into_iter().enumerate() {
            let b = R::new(row.right() - 6 - (2 - k as i32) * (m.tile + 2), row.y + (rh - m.tile) / 2, m.tile, m.tile);
            if ui.hover(b) {
                pk::fill(ui, b, b.h / 2, t.glass.card_active);
            }
            pk::icon_in(ui, icon, b, b.w * 6 / 10, c.text_sub);
            ui.zone(b, act, Cur::Pointer);
        }
        if moving {
            ui.cv.pop_clip();
            ui.cv.opacity = was_op;
            ui.zones.truncate(z0);
        }
        if !moving && fxm.fast(ge) > 0.0 && row.bottom() <= body.bottom() {
            crate::listfx::remember(ui, slot, n.id as u64, row);
        }
        let shown = ((rhx + gap) as f32 * f.grow).round() as i32;
        ry += shown + crate::listfx::ghosts(ui, slot, Some(n.id as u64), ry + shown, &fxm, ge);
    }
    crate::listfx::end(slot, &fxm, ge, &mut ui.anim);
    if snoozed > 0 {
        let s = crate::tf!("отложено: {}", "snoozed: {}", "adiadas: {}", snoozed);
        ui.text_in(font::px(12), R::new(body.x + 2, body.bottom() - lh, body.w, lh), &s, c.text_sub);
    }
}

/// the system page of the Orbit panel (video: "Your computer"): processor and memory each on a card with a live line graph, temperature and
/// storage beside them
fn orbit_system(ui: &mut Ui, st: &State, body: R) {
    use crate::popkit as pk;
    let t = pk::tokens(ui, &st.set);
    let c = t.roles;
    let s = &st.sys;
    let gap = 8;
    let cw = (body.w - 2 * gap) * 36 / 100;
    let side = body.w - 2 * cw - 2 * gap;
    let lh = ui.f.line(PX);
    for (i, (name, src, val, sub)) in [("процессор", "cpu", format!("{:.0}%", s.cpu * 100.0), String::new()), ("память", "ram", format!("{:.0}%", s.mem * 100.0), crate::tf!("{:.1} / {:.0} ГБ", "{:.1} / {:.0} GB", "{:.1} / {:.0} GB", s.mem_used, s.mem_total))].into_iter().enumerate() {
        let r = R::new(body.x + i as i32 * (cw + gap), body.y, cw, body.h);
        pk::card(ui, st, r, false);
        ui.text_in(PX, R::new(r.x + 12, r.y + 8, r.w - 24, lh), crate::i18n::tr(name), c.text_sub);
        ui.text_right(font::px(22), R::new(r.x, r.y + 6, r.w - 12, lh + 6), &val, c.text);
        if !sub.is_empty() {
            ui.text_in(font::px(12), R::new(r.x + 12, r.y + 8 + lh, r.w - 24, 16), &sub, c.text_sub);
        }
        let (ser, full) = s.series(src);
        let data: Vec<f32> = ser.tail(140).iter().map(|v| v / full).collect();
        crate::widgets::graph(ui, R::new(r.x + 12, r.y + 8 + lh + 22, r.w - 24, r.h - lh - 42), &data, "line", "scroll", st.sys_phase(), c.accent, None);
    }
    let sx = body.x + 2 * (cw + gap);
    let half = (body.h - gap) / 2;
    let tr = R::new(sx, body.y, side, half);
    pk::card(ui, st, tr, false);
    ui.text_in(PX, R::new(tr.x + 12, tr.y + 8, tr.w - 24, lh), crate::i18n::tr("температура"), c.text_sub);
    ui.text_in(font::px(22), R::new(tr.x + 12, tr.y + 8 + lh, tr.w - 24, lh + 6), &format!("{:.0}°C", s.temp), c.text);
    let dr = R::new(sx, body.y + half + gap, side, body.h - half - gap);
    pk::card(ui, st, dr, false);
    ui.text_in(PX, R::new(dr.x + 12, dr.y + 8, dr.w - 24, lh), crate::i18n::tr("диск"), c.text_sub);
    ui.text_right(PX, R::new(dr.x, dr.y + 8, dr.w - 12, lh), &format!("{:.0}%", s.disk * 100.0), c.text);
    let bar = R::new(dr.x + 12, dr.y + 8 + lh + 10, dr.w - 24, 6);
    pk::fill(ui, bar, 3, t.glass.card_active);
    pk::fill(ui, R::new(bar.x, bar.y, ((bar.w as f32 * s.disk.clamp(0.0, 1.0)) as i32).max(6), 6), 3, c.accent);
}

fn notch_tab_body(ui: &mut Ui, st: &State, out: &str, body: R, tab: usize) {
    let t = ui.t;
    let c = crate::widgets::color(&t, "accent");
    match tab {
        0 if crate::orbitkit::on(st) => orbit_dash(ui, st, body),
        0 => {
            // сводка: время и дата, погода справа, снизу — сеть, звук, батарея
            let tm = local_now();
            let time = crate::clock::clock_text(&tm, false);
            let big = font::px(48);
            ui.text(big, body.x + 4, body.y + 2, &time, t.text_hi);
            let date = neri_px::i18n::long_date(crate::i18n::tr(crate::clock::RU_DAY_FULL[tm.wday as usize]), tm.day as u32, (tm.mon - 1) as usize, crate::i18n::tr(crate::clock::RU_MON[(tm.mon - 1) as usize]));
            ui.text(PX, body.x + 6, body.y + 2 + ui.f.line(big), &date, t.text_dim);
            let mut wv = crate::config::Widget::new(0, "weather");
            wv.size = "m".into();
            crate::widgets::weather(ui, st, &wv, R::new(body.x + body.w / 2, body.y, body.w / 2, body.h - 40), c);
            // модули рисуются в строке бара: холст сдвигается, чтобы середина строки легла внизу карточки
            let dy = body.bottom() - 14 - bar_h() / 2;
            ui.cv.oy += dy;
            let mut x = body.x + 6;
            for m in ["net", "vol", "bat"] {
                let mw = module(ui, st, out, m, x, false);
                x += mw + 18;
            }
            ui.cv.oy -= dy;
        }
        1 => crate::widgets::media_card(ui, st, body.inset(2), "bars", c, true, true),
        2 => crate::widgets::calendar(ui, st, body.inset(2), 0, c, true),
        3 if crate::orbitkit::on(st) => orbit_system(ui, st, body),
        3 => {
            let mut wv = crate::config::Widget::new(0, "vitals");
            wv.size = "m".into();
            crate::widgets::vitals_body(ui, st, &wv, body.inset(6), c);
        }
        _ if crate::orbitkit::on(st) => orbit_notifs(ui, st, body),
        _ => {
            let list: Vec<&crate::notif::Note> = st.notifs.history.iter().rev().take(4).collect();
            if list.is_empty() {
                neri_px::states::show(ui, R::new(body.x, body.y + 4, body.w, 40), neri_px::states::State::<Act>::empty("bell", "тихо. ничего нового", "").size(neri_px::states::Size::Compact));
            }
            for (i, n) in list.iter().enumerate() {
                let row_r = R::new(body.x, body.y + i as i32 * 42, body.w, 38);
                ui.cv.fill(row_r, t.surface.alpha(0.5));
                ui.zone(row_r, Act::NotifClick(n.id), Cur::Pointer);
                ui.text_in(PX, R::new(row_r.x + 8, row_r.y + 2, row_r.w - 60, 18), &n.summary, t.text);
                let line = ui.f.elide(PX, &format!("{}  ·  {}", n.app, n.time), row_r.w - 60);
                ui.text_in(PX, R::new(row_r.x + 8, row_r.y + 19, row_r.w - 60, 18), &line, t.text_faint);
                ui.button(R::new(row_r.right() - 30, row_r.y + 7, 24, 24), "", "close", Tone::Ghost, false, true, Act::NotifDel(n.id));
            }
        }
    }
}

/// самостоятельная выемка: вся поверхность бара — выемка у середины верхнего края
fn draw_notch(ui: &mut Ui, st: &State, out: &str, w: i32) {
    notch_core(ui, st, out, w, None, false);
}

fn draw_bar(ui: &mut Ui, st: &State, out: &str, w: i32, h: i32) {
    set_height(&st.set);
    if vert(&st.set) {
        return draw_v(ui, st, out, h);
    }
    INPUT.with(|i| *i.borrow_mut() = None);
    INPUT_EXTRA.with(|x| x.borrow_mut().clear());
    BAR_W.with(|b| b.set(w));
    if shape(&st.set) == "notch" {
        return draw_notch(ui, st, out, w);
    }
    // идёт запись экрана, а модуля «privacy» в баре нет: красная точка всё равно нужна (она там же, где значки приватности)
    let eff;
    let rec_dot = st.recording && ![&st.set.bar_left, &st.set.bar_center, &st.set.bar_right].iter().any(|l| l.iter().any(|m| m == "privacy"));
    let set = if rec_dot || embedded(&st.set) || crate::panel_look::previewing() {
        eff = {
            let mut c = st.set.clone();
            if rec_dot {
                c.bar_right.insert(0, "privacy".into());
            }
            // выемка внутри бара: вместо группы «по центру» — один модуль «notch» со своими модулями
            if embedded(&st.set) {
                c.bar_center = vec!["notch".into()];
            }
            c
        };
        &eff
    } else {
        &st.set
    };
    // пустое место бара (модули — поверх): ПКМ — панель управления. У раздельного бара зоны — у самих плашек: между ними мышь проходит насквозь
    if !split(set) {
        ui.zone(R::new(0, 0, w, bar_h()), Act::BarBg, Cur::Default);
    }
    let w = if split(set) {
        // плашки рисуются ниже, когда известны ширины групп; место под жёсткую тень — справа
        w - shade(set)
    } else if strip(set) {
        if shape(set) == "hug" {
            crate::panel_look::blur(ui, set, R::new(0, 0, w, bar_h()), 0);
            hug_plate(ui, set, w);
        } else {
            // полоса тоже слушает «стиль плашки», прозрачность и рамку; линия — со стороны стола: снизу у верхнего бара, сверху у нижнего
            crate::panel_look::strip_fill(ui, st, R::new(0, 0, w, bar_h()), if low(set) { 0 } else { bar_h() - 1 });
        }
        w
    } else {
        // плашка: рамка со всех сторон, фаска на углах, жёсткая тень (место под неё — справа и снизу)
        let pw = w - shade(set);
        let r = R::new(0, 0, pw, bar_h());
        if embedded(set) {
            PRE_DROP.with(|d| d.set(true));
            notch_core(ui, st, out, w, None, true);
            PRE_DROP.with(|d| d.set(false));
        }
        match NOTCH_DROP.with(|d| d.get()) {
            // the drop of the open notch continues the plate: the plate is drawn around the part it takes over (the two bottom rows), in pieces
            // that do not overlap, so no row is blended twice
            Some((x0, x1)) if x1 > x0 => {
                let full = bar_h() + shade(set);
                for clip in [R::new(0, 0, x0.max(0), full), R::new(x1, 0, (pw + shade(set) - x1).max(0), full), R::new(x0, 0, x1 - x0, bar_h() - DROP_JOIN)] {
                    ui.cv.push_clip(clip);
                    plate(ui, st, r);
                    ui.cv.pop_clip();
                }
            }
            _ => plate(ui, st, r),
        }
        pw
    };

    // у раздельного бара между группами должны поместиться поля двух плашек и просвет: иначе плашка середины отодвигается от соседней,
    // а модули остаются на месте и вылезают за плашку
    let mid = if split(set) { set.num("bar_mid").max(2 * PAD_IN + set.bar_split_gap) } else { set.num("bar_mid") };
    // «обнимающий» бар: модули не лезут в изгиб углов — отступ от края экрана больше на половину уха
    let ins = if shape(set) == "hug" { EAR / 2 } else { 0 };
    let (pad_l, pad_r) = (set.num("bar_pad_l") + ins + plate_edge(set, "bar_pad_l"), set.num("bar_pad_r") + ins + plate_edge(set, "bar_pad_r"));
    // окна стола (#28) — модуль как все, в любой группе: своя ширина по числу окон, а когда места
    // не хватает, сжимается он один (кнопки уже, заголовки короче). Достаётся первой группе с ним
    let has = |l: &[String]| l.iter().any(|m| m == "tasks");
    let at = if has(&set.bar_left) { 0 } else if has(&set.bar_center) { 1 } else if has(&set.bar_right) { 2 } else { 3 };
    let nat = tasks_width(st, out, i32::MAX);
    let tw = |g: usize, full: i32| if g == at { full } else { 0 };
    let mut grow = |full: i32| {
        let lw = row(ui, st, out, &mut set.bar_left.iter(), Flow { from: 0, dir: 1, draw: false, room: tw(0, full) });
        let cw = row(ui, st, out, &mut set.bar_center.iter(), Flow { from: 0, dir: 1, draw: false, room: tw(1, full) });
        let rw = row(ui, st, out, &mut set.bar_right.iter(), Flow { from: 0, dir: 1, draw: false, room: tw(2, full) });
        let mids = mid * ((lw > 0 && (cw > 0 || rw > 0)) as i32 + (cw > 0 && rw > 0) as i32);
        lw + cw + rw + mids
    };
    let over = if at < 3 && nat > 0 { grow(nat) - (w - pad_l - pad_r) } else { 0 };
    let tw_now = if over > 0 { tasks_width(st, out, nat - over) } else { nat };
    if split(set) {
        // раздельный бар: сначала меряем группы (draw = false), рисуем под ними плашки, потом сами модули
        let pad_in = PAD_IN;
        let le = row(ui, st, out, &mut set.bar_left.iter(), Flow { from: pad_l, dir: 1, draw: false, room: tw(0, tw_now) });
        let rs = row(ui, st, out, &mut set.bar_right.iter().rev(), Flow { from: w - pad_r, dir: -1, draw: false, room: tw(2, tw_now) });
        let (sx0, sx1) = (if le > pad_l { le + mid } else { le }, if rs < w - pad_r { rs - mid } else { rs });
        let gw = row(ui, st, out, &mut set.bar_center.iter(), Flow { from: 0, dir: 1, draw: false, room: tw(1, tw_now) });
        let scx = if set.bar_center_align == "after-left" { sx0 } else { (w / 2 - gw / 2).clamp(sx0, (sx1 - gw).max(sx0)) };
        let mut plates: Vec<R> = vec![];
        if le > pad_l {
            plates.push(R::new(0, 0, le + pad_in, bar_h()));
        }
        if rs < w - pad_r {
            plates.push(R::new(rs - pad_in, 0, w - rs + pad_in, bar_h()));
        }
        // середину не рисуем плашкой, пока над ней остров: таблетка сама плашка
        if gw > 0 && !island_covers(st) && !(embedded(set) && (set.bar_notch_plate == "never" || notch_is_open())) {
            let c = R::new(scx - pad_in, 0, gw + 2 * pad_in, bar_h());
            // не залезать на соседей: между плашками просвет не меньше выбранного (bar_split_gap)
            let gap = set.bar_split_gap;
            let lo = plates.first().filter(|p| p.x == 0).map_or(c.x, |p| c.x.max(p.right() + gap));
            let hi = plates.iter().find(|p| p.x > 0).map_or(c.right(), |p| c.right().min(p.x - gap));
            if hi > lo {
                plates.push(R::new(lo, 0, hi - lo, bar_h()));
            }
        }
        if pills(set) {
            // таблетки: вместо трёх плашек — по одной на каждую группу между разделителями
            plates.clear();
            for (a, b) in spans(ui, st, out, &mut set.bar_left.iter(), pad_l, 1, tw(0, tw_now)).into_iter().chain(spans(ui, st, out, &mut set.bar_right.iter().rev(), w - pad_r, -1, tw(2, tw_now))) {
                plates.push(R::new(a - pad_in, 0, b - a + 2 * pad_in, bar_h()));
            }
            if gw > 0 && !island_covers(st) && !(embedded(set) && (set.bar_notch_plate == "never" || notch_is_open())) {
                let (lo, hi) = (sx0 - mid + set.bar_split_gap, sx1 + mid - set.bar_split_gap);
                for (a, b) in spans(ui, st, out, &mut set.bar_center.iter(), scx, 1, tw(1, tw_now)) {
                    let (x0, x1) = ((a - pad_in).max(lo), (b + pad_in).min(hi));
                    if x1 > x0 {
                        plates.push(R::new(x0, 0, x1 - x0, bar_h()));
                    }
                }
            }
        }
        for p in plates {
            plate(ui, st, p);
            ui.zone(p, Act::BarBg, Cur::Default);
        }
    }
    let left_end = row(ui, st, out, &mut set.bar_left.iter(), Flow { from: pad_l, dir: 1, draw: true, room: tw(0, tw_now) });
    let right_start = row(ui, st, out, &mut set.bar_right.iter().rev(), Flow { from: w - pad_r, dir: -1, draw: true, room: tw(2, tw_now) });

    // середина: между левыми и правыми модулями
    let x0 = if left_end > pad_l { left_end + mid } else { left_end };
    let x1 = if right_start < w - pad_r { right_start - mid } else { right_start };
    let ctw = tw(1, tw_now);
    let gw = row(ui, st, out, &mut set.bar_center.iter(), Flow { from: 0, dir: 1, draw: false, room: ctw });
    // по центру бара, как часы в большинстве шеллов; длинная левая группа (трек в «музыке»)
    // сдвигает середину ровно настолько, чтобы не наехать; after-left — сразу за левыми
    let cx = if set.bar_center_align == "after-left" { x0 } else { (w / 2 - gw / 2).clamp(x0, (x1 - gw).max(x0)) };
    if !crate::panel_look::previewing() {
        crate::island::set_span(x0, x1);
    }
    // пока на баре остров, середина (часы) под ним не рисуется: таблетка занимает её место
    if !island_covers(st) {
        // выемке внутри бара клип по высоте бара не нужен: её карточка раскрывается вниз
        let tall = if embedded(set) { bar_h() + EXP + 8 } else { bar_h() };
        ui.cv.push_clip(R::new(if embedded(set) { 0 } else { x0 }, 0, if embedded(set) { w } else { (x1 - x0).max(0) }, tall));
        row(ui, st, out, &mut set.bar_center.iter(), Flow { from: cx, dir: 1, draw: true, room: ctw });
        ui.cv.pop_clip();
    }
    // остров (island.rs): таблетка поверх середины бара, пока есть что показать
    // выемка внутри бара показывает события сама: вторую таблетку острова поверх неё не рисуем
    if !(embedded(set) && set.bar_notch_dynamic) && !crate::panel_look::previewing() {
        crate::island::draw(ui, st, w, bar_h(), (x0, x1), false);
    }
}

/// ряд модулей от x0 в сторону dir (1 — вправо, -1 — влево). Разделитель — только между двумя
/// видимыми модулями: без пар и висячих по краям. Возвращает внешний край последнего модуля (x0,
/// если модулей нет); draw = false — только меряет; tw — ширина окон стола в этом ряду (0 — их нет)
fn row(ui: &mut Ui, st: &State, out: &str, list: &mut dyn Iterator<Item = &String>, flow: Flow) -> i32 {
    let Flow { from: x0, dir, draw, room: tw } = flow;
    let (gap, sw) = (crate::panel_look::gap_of(&st.set, PAD_IN), sep_room(st));
    let drawn_sep = !pills(&st.set);
    let mut x = x0;
    let (mut pending, mut any) = (false, false);
    for m in list {
        if m == "sep" {
            pending = any;
            continue;
        }
        let mw = if m == "tasks" { tw } else { module(ui, st, out, m, 0, true) };
        if mw == 0 {
            continue;
        }
        if any {
            x += dir * gap;
        }
        if pending {
            if draw && drawn_sep {
                sep(ui, st, if dir > 0 { x } else { x - sw }, sw);
            }
            x += dir * (sw + gap);
            pending = false;
        }
        if draw {
            let mx = if dir > 0 { x } else { x - mw };
            // «свободно»: модуль сдвинут на столько, сколько его утащили (и вверх-вниз в пределах бара); зоны едут вместе с ним
            let (fdx, fdy) = if st.set.bar_free { (st.set.bar_dx.get(m.as_str()).copied().unwrap_or(0), st.set.bar_dy.get(m.as_str()).copied().unwrap_or(0)) } else { (0, 0) };
            ui.cv.ox += fdx;
            ui.cv.oy += fdy;
            #[cfg(test)]
            if crate::panel_look::previewing() {
                DRAWN.with(|d| d.borrow_mut().push(m.clone()));
            }
            if m == "tasks" {
                tasks(ui, st, out, R::new(mx, 0, mw, bar_h() - 1));
            } else {
                crate::modchip::under(ui, st, m, R::new(mx - 4, 4, mw + 8, bar_h() - 8 - 1));
                if text_module(m) || (m == "clock" && !st.set.bar_clock_glyph) {
                    let _g = crate::baricons::scope(&st.set, m, ui.t.red);
                    let cy = bar_h() / 2;
                    ui.cv.text_container(R::new(mx - 2, cy - 12, mw + 4, 24), ui.t.text);
                }
                module(ui, st, out, m, mx, false);
            }
            // режим расстановки: рамка и ручка поверх модуля — тянуть можно за любое место
            if st.set.bar_free && st.bar_editing {
                if let Some(id) = crate::barmods::MODULES.iter().find(|x| x.id == m.as_str()).map(|x| x.id) {
                    let r = R::new(mx, 1, mw, bar_h() - 3);
                    ui.cv.outline(r, ui.t.red, 1);
                    ui.zone(r, Act::BarFree(id), Cur::Grab);
                }
            }
            ui.cv.ox -= fdx;
            ui.cv.oy -= fdy;
        }
        x += dir * mw;
        any = true;
    }
    x
}

/// группы ряда между разделителями: края (меньший, больший) каждой, как их расставит row(); для таблеток
fn spans(ui: &mut Ui, st: &State, out: &str, list: &mut dyn Iterator<Item = &String>, x0: i32, dir: i32, tw: i32) -> Vec<(i32, i32)> {
    let (gap, sw) = (crate::panel_look::gap_of(&st.set, PAD_IN), sep_room(st));
    let mut x = x0;
    let (mut pending, mut any) = (false, false);
    let mut v: Vec<(i32, i32)> = vec![];
    let each = crate::panel_look::each(&st.set);
    let mut start = x0;
    for m in list {
        if m == "sep" {
            pending = any;
            continue;
        }
        let mw = if m == "tasks" { tw } else { module(ui, st, out, m, 0, true) };
        if mw == 0 {
            continue;
        }
        if any {
            x += dir * gap;
            // a capsule per module: every module closes the one before it
            if each && !pending {
                v.push((start.min(x - dir * gap), start.max(x - dir * gap)));
                start = x;
            }
        }
        if pending {
            v.push((start.min(x - dir * gap), start.max(x - dir * gap)));
            x += dir * (sw + gap);
            pending = false;
            start = x;
        } else if !any {
            start = x;
        }
        x += dir * mw;
        any = true;
    }
    if any {
        v.push((start.min(x), start.max(x)));
    }
    v
}

/// разделитель шириной w от x: точки, черта, клетки или просто место
fn sep(ui: &mut Ui, st: &State, x: i32, w: i32) {
    let t = ui.t;
    let c = match st.set.bar_sep_color.as_str() {
        "accent" => t.red,
        "dim" => t.text_faint,
        // рамка плашки того же цвета, что и разделитель: на плашке он пропадал; тусклый текст виден на любой подложке
        _ => t.text_faint,
    };
    let cx = x + w / 2 - 1;
    match st.set.bar_sep.as_str() {
        "line" => ui.cv.fill(R::new(cx, 7, 1, bar_h() - 14), c),
        "blocks" => {
            for i in 0..3 {
                ui.cv.fill(R::new(cx, bar_h() / 2 - 7 + i * 5, 3, 3), c);
            }
        }
        "gap" => {}
        _ => ui.cv.sep(cx, bar_h() / 2, c),
    }
}

/// значок программы трея 16×16 с левым верхним углом в x, y (бар и всплывашка `tray`)
/// значок программы трея; `pixel` (trayPixel, #19) — клетками в тонах палитры, как в доке и
/// лаунчере со «значками пиксельными»
pub fn tray_icon(ui: &mut Ui, it: &crate::dbus::TrayItem, x: i32, y: i32, pixel: bool) {
    let t = ui.t;
    // свой файл программы, потом имя в теме значков, потом её картинка (IconPixmap)
    let name = &it.icon;
    // пиксельному — исходник крупнее: сетка усредняется по площади
    let src = if pixel { 64 } else { 16 };
    let img = it.file.as_ref().and_then(|f| ui.ic.file(std::path::Path::new(f), src)).or_else(|| if name.is_empty() { None } else { ui.ic.get(name, src) }).or_else(|| it.pixmap.clone());
    match img {
        Some(img) if pixel => {
            let p = ui.ic.pixeled(&img, 16);
            ui.cv.image(&p, x, y, 1.0);
        }
        Some(img) => ui.cv.image(&img, x, y, 1.0),
        None => ui.cv.icon("dots", x + 1, y + 1, 2, t.text_dim),
    }
}

/// модуль бара: рисует (или только меряет) с левого края x, возвращает ширину
fn module(ui: &mut Ui, st: &State, out: &str, m: &str, x: i32, measure: bool) -> i32 {
    // the icon design of this module (Settings → bar → icons) holds until the function ends
    let _icons = crate::baricons::scope(&st.set, m, st.t.red);
    let t = ui.t;
    let cy = bar_h() / 2;
    // every clickable item answers the pointer: one wash under it, hover and press through the shared motion (Orbit; the ring style has its own)
    if !measure && crate::orbitkit::on(st) && !(st.set.bar_ring && crate::baricons::framed()) && !matches!(m, "sep" | "spacer" | "workspaces" | "tasks" | "notch" | "notchdyn") {
        let w = module(ui, st, out, m, x, true);
        if w > 0 {
            crate::panel_look::touch(ui, st, R::new(x - 6, cy - 13, w + 12, 26), t.text);
        }
    }
    match m {
        "launcher" => {
            if !measure {
                let r = R::new(x, 0, 26, bar_h() - 1);
                let hov = ui.hover(r) || st.modal == Some(crate::app::Modal::Launcher);
                // the four squares are as big as the bar's other icons (14 px, 16 px on a bar from 36 px), centred in the 26 px slot
                let k = crate::baricons::px_for_bar(bar_h());
                if crate::orbitkit::on(st) {
                    // Orbit: the same four rounded squares as the dock's launcher, on a soft round tile when the pointer is on it
                    let tile = R::new(x, cy - 13, 26, 26);
                    if hov {
                        ui.cv.rounded(tile, 9, t.red.alpha(0.18));
                    }
                    crate::orbitkit::glyph(ui, "grid", tile, k + 2, if hov { t.red } else { t.text });
                } else {
                let (cell, tot) = ((k - 2) / 2, k);
                for i in 0..4 {
                    let c = if i == 0 || hov { t.red } else { t.text_faint };
                    ui.cv.fill(R::new(x + (26 - tot) / 2 + (i % 2) * (cell + 2), cy - tot / 2 + (i / 2) * (cell + 2), cell, cell), c);
                }
                }
                ui.zone(r, Act::Launcher, Cur::Pointer);
            }
            26
        }
        "workspaces" if st.set.bar_ws_style != "boxes" => crate::panel_look::workspaces(ui, st, out, x, cy, measure),
        "workspaces" => {
            let list = st.niri.bar_ws(out);
            let w = list.len() as i32 * 26 - 4;
            if measure {
                return w.max(0);
            }
            let mut wx = x;
            for ws in list {
                let r = R::new(wx, cy - 11, 22, 22);
                let busy = st.niri.has_windows(ws.id);
                let hov = ui.hover(r);
                let fill = if ws.active { t.red } else if hov { t.surface_hi } else if busy { t.surface } else { CLEAR };
                let outline = if ws.urgent || ws.active { t.ember } else if busy { t.border } else { t.border.fade(0.5) };
                // срочный стол мигает
                let blink = ws.urgent && !ws.active && (st.started.elapsed().as_millis() / 400) % 2 == 1;
                if !blink {
                    ui.cv.pxbox(r, &BoxStyle::new(fill, outline).bevel(ws.active || busy).shadow(if ws.active { 2 } else { 0 }));
                    let label = ws.name.as_ref().and_then(|n| n.chars().next()).map(|c| c.to_string()).unwrap_or_else(|| ws.idx.to_string());
                    let c = if ws.active { t.on_accent } else if busy { t.text } else { t.text_faint };
                    ui.text_center(PX, r, &label, c);
                }
                if ws.urgent && !ws.active {
                    ui.anim = true;
                }
                ui.zone(r, Act::Ws(ws.id), Cur::Pointer);
                wx += 26;
            }
            w
        }
        "mode" => {
            let label = if st.niri.stacking { "стол" } else { "лента" };
            let w = ui.w(PX, label) + 14 + 7 + 14;
            if !measure {
                let r = R::new(x, cy - 11, w, 22);
                bar_button(ui, st, m, r, label, if st.niri.stacking { "float" } else { "tile" }, Tone::Plain, st.niri.stacking, Act::Mode);
            }
            w
        }
        // трей стрелкой: одна кнопка, значки — во всплывашке (popups.rs `tray`); точка — кто-то зовёт
        "tray" if st.set.tray_mode == "arrow" => {
            if crate::popups::tray_items(st).next().is_none() {
                return 0;
            }
            if !measure {
                let r = R::new(x, cy - 11, 22, 22);
                let open = st.popup_is("tray");
                let hov = ui.hover(r);
                if hov || open {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, if open { t.red } else { t.border }));
                }
                ui.cv.icon(if open { "up" } else { "down" }, x + 4, cy - 7, 2, if hov || open { t.text_hi } else { t.text_dim });
                if crate::popups::tray_items(st).any(|i| i.status == "NeedsAttention") {
                    ui.cv.fill(R::new(x + 17, cy - 9, 4, 4), t.ember);
                }
                ui.zone(r, Act::Popup("tray"), Cur::Pointer);
            }
            22
        }
        "tray" => {
            let w = crate::popups::tray_items(st).count() as i32 * 24 - 2;
            if measure || w <= 0 {
                return w.max(0);
            }
            let mut ix = x;
            for it in crate::popups::tray_items(st) {
                let r = R::new(ix, cy - 11, 22, 22);
                if ui.hover(r) {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, t.red));
                }
                tray_icon(ui, it, ix + 3, cy - 8, st.set.tray_pixel);
                ui.zone(r, Act::Tray(it.service.clone()), Cur::Pointer);
                ix += 24;
            }
            w
        }
        "net" => {
            // значок wi-fi или кабеля: точка рядом с треем читалась как ещё один его значок (#8)
            let off = !st.sys.online;
            // по маршруту по умолчанию (sys.rs), а не по списку nmcli: тот есть, только пока открыта всплывашка
            let wifi = st.sys.wifi;
            let ring = st.set.bar_ring && crate::baricons::framed();
            let w = if off { 14 + 6 + ui.w(PX, "нет сети") } else { 14 };
            let w = if ring { crate::panel_look::RING + if off { 6 + ui.w(PX, "нет сети") } else { 0 } } else { w };
            if !measure {
                let r = R::new(x - 2, 0, w + 4, bar_h() - 1);
                let hov = ui.hover(r);
                let c = if off { t.ember } else if hov { t.text_hi } else { t.text };
                let ix = if ring { crate::panel_look::ring_icon_x(x) } else { x };
                if ring {
                    crate::panel_look::ring(ui, st, x, cy, if off { t.ember } else if st.sys.online { t.ok } else { t.text_faint }, !off, hov);
                }
                ui.cv.icon(if wifi { "wifi" } else { "lan" }, ix, crate::panel_look::icon_y(cy), 2, c);
                if off {
                    ui.text_in(PX, R::new(x + if ring { crate::panel_look::RING + 6 } else { 20 }, 0, w, bar_h() - 1), "нет сети", t.ember);
                }
                ui.zone(r, Act::Popup("net"), Cur::Pointer);
                ui.tip(r, "net");
            }
            w
        }
        "netspeed" => {
            let s = format!("↓{} ↑{}", crate::sys::rate(st.sys.rx), crate::sys::rate(st.sys.tx));
            let w = ui.w(PX, "↓8888K ↑8888K");
            if !measure {
                let r = R::new(x, 0, w, bar_h() - 1);
                ui.text_in(PX, r, &s, if ui.hover(r) { t.text } else { t.text_dim });
                ui.zone(r, Act::Popup("net"), Cur::Pointer);
            }
            w
        }
        "privacy" => crate::privacy::bar(ui, st, x, bar_h(), measure),
        "bt" => {
            if !st.bt.present {
                return 0;
            }
            let n = st.bt.devices.iter().filter(|d| d.connected).count();
            let label = if n > 0 { n.to_string() } else { String::new() };
            let ring = st.set.bar_ring && crate::baricons::framed();
            let w = if ring { crate::panel_look::RING } else { 14 + if n > 0 { 4 + ui.w(PX, &label) } else { 0 } };
            if !measure {
                let r = R::new(x - 2, 0, w + 4, bar_h() - 1);
                let hov = ui.hover(r);
                let c = if !st.bt.powered { t.text_faint } else if hov { t.text_hi } else if n > 0 { t.red } else { t.text_dim };
                if ring {
                    crate::panel_look::ring(ui, st, x, cy, if !st.bt.powered { t.text_faint } else if n > 0 { t.ok } else { t.red }, st.bt.powered, hov);
                }
                ui.cv.icon("bt", if ring { crate::panel_look::ring_icon_x(x) } else { x }, crate::panel_look::icon_y(cy), 2, c);
                if n > 0 && !ring {
                    ui.text_in(PX, R::new(x + 18, 0, 40, bar_h() - 1), &label, t.text);
                }
                ui.zone(r, Act::Popup("bt"), Cur::Pointer);
                ui.tip(r, "bt");
            }
            w
        }
        "profile" => {
            if !measure {
                let r = R::new(x - 2, 0, 18, bar_h() - 1);
                let hov = ui.hover(r);
                let c = if hov { t.text_hi } else if !st.prof.present { t.text_faint } else if st.prof.active == "performance" { t.red } else if st.prof.active == "power-saver" { t.ok } else { t.text_dim };
                ui.cv.icon(st.prof.icon(), x, cy - 7, 2, c);
                ui.zone(r, Act::Popup("profile"), Cur::Pointer);
                ui.tip(r, "profile");
            }
            14
        }
        "bat" => {
            // батарея ноутбука: нет батареи — модуля нет. Значок — клетками по 2 px, как все значки бара
            let Some(bat) = st.sys.bat else { return 0 };
            // от сети и не заряжается (полная или держит порог): по желанию модуля нет (#21)
            if st.set.bat_hide_full && bat.plugged && !bat.charging {
                return 0;
            }
            let txt = bat_pct_text(&st.set, bat.pct, bat.plugged, bat.charging);
            let bw = if bat.charging { 16 } else { 0 };
            let w = bw + 22 + if txt.is_empty() { 0 } else { 6 + ui.w(PX, &txt) };
            if measure {
                return w;
            }
            let r = R::new(x - 2, 0, w + 4, bar_h() - 1);
            let hov = ui.hover(r);
            let low = bat.pct <= 15 && !bat.charging && !bat.plugged;
            let col = if low { t.ember } else if bat.charging || bat.plugged { t.ok } else { t.red };
            if bat.charging {
                // the plate of the module is the container: the bolt has none of its own (it would stick out of the plate)
                let c = if hov { t.text_hi } else { t.ok };
                neri_px::gfx::without_icon_container(|| ui.cv.icon("bolt", x, cy - 7, 2, c));
            }
            let body = if low { t.ember } else if hov { t.text_hi } else { t.text_dim };
            ui.cv.battery(x + bw, cy - 7, 2, bat.pct as f32 / 100.0, crate::gfx::BatteryColors { body, fill: col, empty: t.surface_hi.lerp(t.border, 0.45) });
            if !txt.is_empty() {
                let tc = if low { t.ember } else if st.set.bar_bat_pct_color && (bat.charging || bat.plugged) { t.ok } else if hov { t.text } else { t.text_dim };
                ui.text_in(PX, R::new(x + bw + 28, 0, w, bar_h() - 1), &txt, tc);
            }
            ui.zone(r, Act::Popup("profile"), Cur::Pointer);
            ui.tip(r, "battery");
            w
        }
        "kb" => {
            let s = st.niri.kb_short();
            let s = if s.is_empty() { "—".to_string() } else { s };
            let w = ui.w(PX, &s) + 12;
            if !measure {
                bar_button(ui, st, m, R::new(x, cy - 11, w, 22), &s, "", Tone::Plain, false, Act::Kb);
                ui.tip(R::new(x, cy - 11, w, 22), "kb");
            }
            w
        }
        // температура коротко: столбик-градусник и число, без подписи и шкалы
        "temp" if st.set.temp_style == "compact" => {
            let txt = format!("{}°", st.sys.temp.round());
            let hot = st.sys.temp > 80.0;
            let tw = ui.w(PX, "88°").max(ui.w(PX, &txt));
            let w = 4 + 5 + tw;
            if measure {
                return w;
            }
            let r = R::new(x, 0, w, bar_h() - 1);
            let hov = ui.hover(r);
            // 7 клеток по 2 px: целые пиксели, без полутонов
            let cells = ((st.sys.temp / 100.0).clamp(0.0, 1.0) * 7.0).round() as i32;
            ui.cv.fill(R::new(x, cy - 7, 4, 14), t.surface_hi.lerp(t.border, 0.45));
            ui.cv.fill(R::new(x, cy + 7 - cells * 2, 4, cells * 2), if hot { t.ember } else { t.red });
            ui.text_in(PX, R::new(x + 9, 0, tw, bar_h() - 1), &txt, if hot { t.ember } else if hov { t.text } else { t.text_dim });
            ui.zone(r, Act::Popup("sys"), Cur::Pointer);
            w
        }
        "cpu" | "ram" | "temp" | "gpu" | "disk" => {
            // видеокарту нечем спросить (нет amdgpu и nvidia-smi) — модуля нет
            if m == "gpu" && !st.sys.has_gpu {
                return 0;
            }
            let s = &st.sys;
            let (label, v, txt, hot) = match m {
                "cpu" => ("цп", s.cpu, format!("{}%", (s.cpu * 100.0).round()), s.cpu > 0.85),
                "ram" => ("озу", s.mem, format!("{}%", (s.mem * 100.0).round()), s.mem > 0.85),
                // спящую дискретку ноутбука не будим (sys.rs): «сон» вместо цифр
                "gpu" if s.gpu_sleep => ("гп", 0.0, crate::i18n::tr("сон").to_string(), false),
                "gpu" => ("гп", s.gpu_load, format!("{}%", (s.gpu_load * 100.0).round()), s.gpu_load > 0.95 || s.gpu_temp > 85.0),
                "disk" => ("диск", s.disk, format!("{}%", (s.disk * 100.0).round()), s.disk > 0.9),
                _ => ("t°", (s.temp / 100.0).min(1.0), format!("{}°", s.temp.round()), s.temp > 80.0),
            };
            let lw = ui.w(PX, label);
            // у диска истории нет: «график» — шкалой
            let style = if m == "disk" && st.set.cpu_style == "graph" { "gauge" } else { st.set.cpu_style.as_str() };
            let gw = if style == "number" { 0 } else { 48 };
            let w = lw + 6 + gw + if gw > 0 { 6 } else { 0 } + 34;
            if measure {
                return w;
            }
            let r = R::new(x, 0, w, bar_h() - 1);
            let hov = ui.hover(r);
            ui.text_in(PX, R::new(x, 0, lw, bar_h() - 1), label, if hov { t.text_dim } else { t.text_faint });
            let gx = x + lw + 6;
            let col = if hot { t.ember } else { t.red };
            if style == "graph" {
                let src = match m {
                    "cpu" => "cpu",
                    "ram" => "ram",
                    "gpu" => "gpu_load",
                    _ => "temp",
                };
                let (ser, full) = st.sys.series(src);
                let pts = ser.tail(24);
                for (i, p) in pts.iter().enumerate() {
                    let hh = ((p / full).clamp(0.0, 1.0) * 14.0).round() as i32;
                    ui.cv.fill(R::new(gx + i as i32 * 2, cy + 7 - hh.max(1), 2, hh.max(1)), if i == pts.len() - 1 { t.ember } else { col.fade(0.8) });
                }
                ui.cv.fill(R::new(gx, cy + 8, 48, 1), t.border);
            } else if style == "gauge" {
                ui.cv.gauge(R::new(gx, cy - 5, 48, 10), 6, v, col, t.surface_hi.lerp(t.border, 0.45), 2);
            }
            let tx = gx + gw + if gw > 0 { 6 } else { 0 };
            ui.text_in(PX, R::new(tx, 0, 34, bar_h() - 1), &txt, if hot { t.ember } else { t.text_dim });
            ui.zone(r, Act::Popup("sys"), Cur::Pointer);
            w
        }
        "vol" => {
            let a = &st.audio;
            let s = if a.muted { "—".to_string() } else { format!("{}", (a.volume * 100.0).round()) };
            let ring = st.set.bar_ring && crate::baricons::framed();
            // a fixed slot for the number ("00"; "000" only from 100 %), so a volume step or a mute never moves the modules after it: a width
            // that followed the text re-laid the whole bar on every step
            let slot = ui.w(PX, if (a.volume * 100.0).round() >= 100.0 && !a.muted { "000" } else { "00" });
            let pct = st.set.bar_vol_pct;
            let w = if ring { crate::panel_look::RING } else if pct { 14 + 5 + slot } else { 14 };
            if !measure {
                let r = R::new(x, 0, w, bar_h() - 1);
                let hov = ui.hover(r);
                if ring {
                    crate::panel_look::ring(ui, st, x, cy, if a.muted { t.text_faint } else { t.red }, !a.muted, hov);
                }
                let lv = crate::iconmotion::level(ui, st, "bar-vol", a.volume.min(1.0) as f32);
                let ix = if ring { crate::panel_look::ring_icon_x(x) } else { x };
                crate::iconmotion::draw(ui, if a.muted { "mute" } else { "speaker" }, R::new(ix, crate::panel_look::icon_y(cy), 14, 14), if a.muted { t.text_faint } else if hov { t.text_hi } else { t.text }, neri_px::vicon::St { level: lv, swing: 0.0 });
                if !ring && pct {
                    ui.text_in(PX, R::new(x + 19, 0, w - 19, bar_h() - 1), &s, if a.muted { t.text_faint } else { t.text });
                }
                ui.zone(r, Act::Popup("sound"), Cur::Pointer);
                ui.tip(r, "vol");
            }
            w
        }
        "media" => {
            let me = &st.media;
            if me.title.is_empty() {
                return 0;
            }
            // hugs the title up to 200 px (artist — title, one line, an ellipsis beyond that)
            let label = if me.artist.is_empty() { me.title.clone() } else { format!("{} — {}", me.artist, me.title) };
            let label = ui.f.elide(PX, &label, 200 - 26);
            let w = (26 + ui.w(PX, &label)).clamp(60, 200);
            if !measure {
                let r = R::new(x, 0, w, bar_h() - 1);
                let hov = ui.hover(r);
                // маленький эквалайзер: 5 столбиков (mediaViz = off — без него, #13)
                let eq = st.set.media_viz != "off";
                if eq {
                    // five bars, 3 px wide and 1 px apart, resting on one line: centred on the text's own line, 14 px tall at most
                    for (i, hh) in eq_heights(&st.viz, me.playing()).into_iter().enumerate() {
                        ui.cv.fill(R::new(x + i as i32 * 4, cy + 7 - hh, 3, hh), t.red);
                    }
                } else {
                    ui.cv.icon("music", x, cy - 6, 2, if me.playing() { t.red } else { t.text_faint });
                }
                ui.text_in(PX, R::new(x + 26, 0, w - 26, bar_h() - 1), &label, if hov { t.text_hi } else { t.text_dim });
                ui.zone(r, Act::Popup("media"), Cur::Pointer);
            }
            w
        }
        "notch" => notch_core(ui, st, out, BAR_W.with(|b| b.get()), Some(x), measure),
        "notchdyn" => {
            // живая часть выемки выглядит как обычные модули бара: музыка — модуль «media», иначе часы (дата — по настройке и только у закрытой)
            let me = &st.media;
            let playing = me.playing() && !me.title.is_empty();
            let show = st.set.bar_notch_show.as_str();
            // the bar has its own clock: the notch never shows a second one (the time stays once, in the bar)
            let bar_clock = embedded(&st.set) && st.set.bar_left.iter().chain(&st.set.bar_right).any(|m| m == "clock");
            if playing && show != "clock" && bar_clock {
                return module(ui, st, out, "media", x, measure);
            }
            if bar_clock && !playing {
                // nothing live to show: the grip of the drop, the handle that says "pull down" (the clock is in the bar)
                if !measure {
                    crate::widgetpanel::round_fill(ui, R::new(x, cy - 2, 28, 4), 2, t.text_faint.alpha(0.55));
                }
                return 28;
            }
            if playing && show != "clock" {
                // the clock stays: the player on the left, the time compact beside it
                let wm = module(ui, st, out, "media", x, measure);
                let time = crate::clock::clock_text(&local_now(), false);
                let tw = ui.w(PX, &time);
                if !measure {
                    // a hairline between the player and the clock, the same room on both sides of it
                    ui.cv.fill(R::new(x + wm + 10, cy - 6, 1, 12), t.text_faint.alpha(0.5));
                    ui.text_in(PX, R::new(x + wm + 21, 0, tw, bar_h() - 1), &time, t.text_hi);
                }
                return wm + 21 + tw;
            }
            if show == "music" {
                return 0;
            }
            // закрытая — ровно обычные часы бара (те же дата, секунды и вид); открытая — только время: дату уже показывает карточка
            let w = module(ui, st, out, "clock", x, true);
            if !measure {
                if NOTCH_OPEN.with(|o| o.get()) {
                    let tm = local_now();
                    let time = crate::clock::clock_text(&tm, st.set.clock_seconds);
                    let tw = ui.w(PX, &time);
                    ui.text_in(PX, R::new(x, 0, tw, bar_h() - 1), &time, t.text_hi);
                } else {
                    module(ui, st, out, "clock", x, false);
                }
            }
            w
        }
        "clock" => {
            let tm = local_now();
            let time = crate::clock::clock_text(&tm, st.set.clock_seconds);
            let date = bar_date(&tm, &st.set.date_style, crate::i18n::tr(RU_DAY[tm.wday as usize]));
            let tw = ui.w(PX, &time);
            let glyph = if st.set.bar_clock_glyph { 20 } else { 0 };
            let div = if st.set.bar_clock_glyph && st.set.clock_date { 10 } else { 0 };
            let dw = if st.set.clock_date { ui.w(PX, &date) + 6 + div } else { 0 };
            let w = glyph + tw + dw;
            if !measure {
                let r = R::new(x - 4, 0, w + 8, bar_h() - 1);
                let hov = ui.hover(r) || st.popup_is("cal");
                if hov {
                    ui.cv.fill(R::new(x - 4, bar_h() - 3, w + 8, 2), t.red);
                }
                if glyph > 0 {
                    ui.cv.icon("clock", x, cy - 7, 2, if hov { t.text_hi } else { t.text });
                }
                ui.text_in(PX, R::new(x + glyph, 0, tw, bar_h() - 1), &time, if hov { t.text_hi } else { t.text });
                if st.set.clock_date {
                    if div > 0 {
                        ui.cv.fill(R::new(x + glyph + tw + 8, cy - 6, 1, 12), t.text_faint);
                    }
                    ui.text_in(PX, R::new(x + glyph + tw + 6 + div, 0, dw, bar_h() - 1), &date, t.text_dim);
                }
                ui.zone(r, Act::Popup("cal"), Cur::Pointer);
                ui.tip(r, "clock");
            }
            w
        }
        "night" => {
            if !measure {
                let r = R::new(x - 2, 0, 18, bar_h() - 1);
                let hov = ui.hover(r);
                let c = if hov { t.text_hi } else if st.night.on { t.warn } else { t.text_faint };
                ui.cv.icon("moon", x, cy - 7, 2, c);
                ui.zone(r, Act::NightToggle, Cur::Pointer);
                ui.tip(r, "night");
            }
            14
        }
        "health" => {
            // the health service (health.rs): nothing while all is well; a gauge and the number of warnings when it is not
            let bad: Vec<&crate::health::Finding> = st.health.iter().filter(|f| f.sev >= crate::health::Sev::Warning).collect();
            if bad.is_empty() {
                return 0;
            }
            let n = bad.len().to_string();
            let tw = ui.w(PX, &n) + 4;
            let w = 14 + tw;
            if !measure {
                let r = R::new(x - 2, 0, w + 4, bar_h() - 1);
                let hov = ui.hover(r);
                let c = if hov { t.text_hi } else if bad.iter().any(|f| f.sev == crate::health::Sev::Error) { t.red } else { t.warn };
                ui.cv.icon("gauge", x, cy - 7, 2, c);
                ui.text_in(PX, R::new(x + 18, 0, tw, bar_h() - 1), &n, c);
                ui.zone(r, Act::OpenTab("diag"), Cur::Pointer);
                ui.tip(r, "health");
            }
            w
        }
        "caffeine" => {
            // кофе (caffeine.rs): значок чашки; горит янтарным, пока включён; срок — цифрой рядом
            let left = st.caffeine.left_min().map(|m| if m >= 60 { format!("{}h", m.div_ceil(60)) } else { format!("{m}m") });
            let tw = left.as_deref().map(|s| ui.w(PX, s) + 4).unwrap_or(0);
            let w = 14 + tw;
            if !measure {
                let r = R::new(x - 2, 0, w + 4, bar_h() - 1);
                let hov = ui.hover(r);
                let c = if hov { t.text_hi } else if st.caffeine.on { t.warn } else { t.text_faint };
                if crate::orbitkit::on(st) {
                    crate::popkit::icon_in(ui, "coffee", R::new(x, crate::panel_look::icon_y(cy), 14, 14), neri_px::gfx::icon_px(), c);
                } else {
                    ui.cv.icon("coffee", x, cy - 7, 2, c);
                }
                if let Some(s) = &left {
                    ui.text_in(PX, R::new(x + 18, 0, tw, bar_h() - 1), s, t.warn);
                }
                ui.zone(r, Act::CaffeineToggle, Cur::Pointer);
                ui.tip(r, "caffeine");
            }
            w
        }
        "weather" => {
            // погода (weather.rs): значок и температура; города нет или ответа ещё нет — тусклое тире
            let wt = crate::weather::ready(st);
            // no city or no answer yet: a dim dash, like a muted volume (never a "?" or a made-up 0); a fixed slot so the answer arriving does not move the bar
            let txt = wt.map(|w| crate::weather::deg(w.temp)).unwrap_or_else(|| "—".into());
            let w = 14 + 5 + ui.w(PX, &txt).max(ui.w(PX, "00°"));
            if !measure {
                let r = R::new(x - 2, 0, w + 4, bar_h() - 1);
                let hov = ui.hover(r);
                let c = if hov { t.text_hi } else if wt.is_some() { t.text } else { t.text_faint };
                crate::iconmotion::draw(ui, wt.map(|w| crate::weather::icon(w.code, w.day)).unwrap_or("cloud"), R::new(x, crate::panel_look::icon_y(cy), 14, 14), c, neri_px::vicon::St { level: 1.0, swing: 0.0 });
                ui.cv.text_in(ui.f, PX, R::new(x + 19, 0, w - 19, bar_h() - 1), &txt, c);
                ui.zone(r, Act::Popup("weather"), Cur::Pointer);
            }
            w
        }
        m if m.starts_with("x:") => {
            // модуль-скрипт: значок 7×7 и текст его цветом роли
            let Some(p) = st.plugins.shown.get(m) else { return 0 };
            if p.text.is_empty() && p.icon.is_empty() {
                return 0;
            }
            let icon = !p.icon.is_empty() && crate::gfx::icon7(&p.icon).is_some();
            // в баре — первая строка, не длиннее 48 знаков (многострочное — для виджета)
            let text: String = p.text.lines().next().unwrap_or("").chars().take(48).collect();
            let tw = ui.f.width(PX, &text);
            let w = if icon { 16 } else { 0 } + tw;
            if !measure {
                let r = R::new(x - 2, 0, w + 4, bar_h() - 1);
                let hov = !p.click.is_empty() && ui.hover(r);
                let c = if hov { t.text_hi } else { crate::plugins::color(&t, &p.color) };
                if icon {
                    ui.cv.icon(&p.icon, x, cy - 7, 2, c);
                }
                ui.cv.text_in(ui.f, PX, R::new(x + if icon { 16 } else { 0 }, 0, tw + 2, bar_h() - 1), &text, c);
                if !p.click.is_empty() {
                    ui.zone(r, Act::Plug(p.click.clone()), Cur::Pointer);
                }
            }
            w
        }
        "notif" => {
            let n = if st.set.notif_badge { st.notifs.unread as usize } else { st.notifs.history.len() };
            let w = 14 + if n > 0 { 4 + ui.w(PX, &crate::notifcentre::unread_label(n as u32)) } else { 0 };
            if !measure {
                let r = R::new(x - 2, 0, w + 4, bar_h() - 1);
                let hov = ui.hover(r);
                let c = if crate::notif::dnd_on(&st.set) { t.text_faint } else if hov { t.text_hi } else if n > 0 { t.red } else { t.text_dim };
                let sw = crate::iconmotion::swing(ui, st, "bar-bell", n as u32);
                crate::iconmotion::draw(ui, if crate::notif::dnd_on(&st.set) { "bellx" } else { "bell" }, R::new(x, crate::panel_look::icon_y(cy), 14, 14), c, neri_px::vicon::St { level: 1.0, swing: sw });
                if n > 0 {
                    ui.text_in(PX, R::new(x + 18, 0, 30, bar_h() - 1), &crate::notifcentre::unread_label(n as u32), t.text);
                }
                ui.zone(r, Act::Popup("cal"), Cur::Pointer);
            }
            w
        }
        "control" => {
            if !measure {
                bar_button(ui, st, m, R::new(x, cy - 11, 26, 22), "", "slides", Tone::Ghost, st.popup_is("control"), Act::Popup("control"));
            }
            26
        }
        "settings" => {
            if !measure {
                bar_button(ui, st, m, R::new(x, cy - 11, 26, 22), "", "gear", Tone::Ghost, st.modal == Some(crate::app::Modal::Settings), Act::Settings);
                // обновления ждут: точка в углу шестерёнки (подробности — настройки → обновления)
                if crate::updpage::waiting(st) > 0 {
                    ui.cv.fill(R::new(x + 19, cy - 10, 5, 5), t.bg);
                    ui.cv.fill(R::new(x + 20, cy - 9, 3, 3), t.ember);
                }
            }
            26
        }
        "power" => {
            if !measure {
                bar_button(ui, st, m, R::new(x, cy - 11, 26, 22), "", "power", Tone::Danger, st.modal == Some(crate::app::Modal::Power), Act::Power);
            }
            26
        }
        _ => 0,
    }
}

// ── боковой бар ──────────────────────────────────────────────────────────────
// Столбец толщиной H: левая группа сверху, правая снизу, середина по центру. Ширина модулей одна
// (W), высота своя; числа без подписей единиц, где они не влезают, часы — часами над минутами.

/// x содержимого: у левого бара линия справа, у правого слева
fn vx(st: &State) -> i32 {
    (st.set.bar_pos == "right") as i32
}

/// боковой бар высотой h: фон, три группы модулей сверху вниз
fn draw_v(ui: &mut Ui, st: &State, out: &str, h: i32) {
    set_height(&st.set);
    let t = ui.t;
    // идёт запись экрана, а модуля «privacy» в баре нет: красная точка всё равно нужна (она там же, где значки приватности)
    let eff;
    let set = if st.recording && ![&st.set.bar_left, &st.set.bar_center, &st.set.bar_right].iter().any(|l| l.iter().any(|m| m == "privacy")) {
        eff = {
            let mut c = st.set.clone();
            c.bar_right.insert(0, "privacy".into());
            c
        };
        &eff
    } else {
        &st.set
    };
    ui.zone(R::new(0, 0, bar_h(), h), Act::BarBg, Cur::Default);
    let h = if strip(set) {
        crate::panel_look::blur(ui, set, R::new(0, 0, bar_h(), h), 0);
        ui.cv.fill(R::new(0, 0, bar_h(), h), t.glass_panel());
        ui.cv.fill(R::new(if set.bar_pos == "right" { 0 } else { bar_h() - 1 }, 0, 1, h), t.border);
        h
    } else {
        let ph = h - shade(set);
        ui.cv.pxbox(R::new(0, 0, bar_h(), ph), &BoxStyle::new(t.glass_panel(), t.border).shadow(shade(set)));
        ph
    };
    let mid = set.num("bar_mid");
    let (pad_t, pad_b) = (set.num("bar_pad_l"), set.num("bar_pad_r"));
    // окна стола сжимаются, как у верхнего бара: сначала все группы без них, остаток — им
    let has = |l: &[String]| l.iter().any(|m| m == "tasks");
    let at = if has(&set.bar_left) { 0 } else if has(&set.bar_center) { 1 } else if has(&set.bar_right) { 2 } else { 3 };
    let th = |g: usize, full: i32| if g == at { full } else { 0 };
    let nat = vtasks_h(st, out, i32::MAX);
    let mut need = |full: i32| {
        let a = col(ui, st, out, &mut set.bar_left.iter(), Flow { from: 0, dir: 1, draw: false, room: th(0, full) });
        let b = col(ui, st, out, &mut set.bar_center.iter(), Flow { from: 0, dir: 1, draw: false, room: th(1, full) });
        let c = col(ui, st, out, &mut set.bar_right.iter(), Flow { from: 0, dir: 1, draw: false, room: th(2, full) });
        a + b + c + mid * ((a > 0 && (b > 0 || c > 0)) as i32 + (b > 0 && c > 0) as i32)
    };
    let over = if at < 3 && nat > 0 { need(nat) - (h - pad_t - pad_b) } else { 0 };
    let th_now = if over > 0 { vtasks_h(st, out, nat - over) } else { nat };
    let top_end = col(ui, st, out, &mut set.bar_left.iter(), Flow { from: pad_t, dir: 1, draw: true, room: th(0, th_now) });
    let bot_start = col(ui, st, out, &mut set.bar_right.iter().rev(), Flow { from: h - pad_b, dir: -1, draw: true, room: th(2, th_now) });
    let y0 = if top_end > pad_t { top_end + mid } else { top_end };
    let y1 = if bot_start < h - pad_b { bot_start - mid } else { bot_start };
    let cth = th(1, th_now);
    let gh = col(ui, st, out, &mut set.bar_center.iter(), Flow { from: 0, dir: 1, draw: false, room: cth });
    let cy = if set.bar_center_align == "after-left" { y0 } else { (h / 2 - gh / 2).clamp(y0, (y1 - gh).max(y0)) };
    ui.cv.push_clip(R::new(0, y0, bar_h(), (y1 - y0).max(0)));
    col(ui, st, out, &mut set.bar_center.iter(), Flow { from: cy, dir: 1, draw: true, room: cth });
    ui.cv.pop_clip();
}

/// столбец модулей от y0 вниз (dir 1) или вверх (-1); как `row`, только по вертикали
fn col(ui: &mut Ui, st: &State, out: &str, list: &mut dyn Iterator<Item = &String>, flow: Flow) -> i32 {
    let Flow { from: y0, dir, draw, room: th } = flow;
    let (gap, sw) = (st.set.num("bar_gap"), st.set.num("bar_sep_w"));
    let mut y = y0;
    let (mut pending, mut any) = (false, false);
    for m in list {
        if m == "sep" {
            pending = any;
            continue;
        }
        let mh = if m == "tasks" { th } else { vmodule(ui, st, out, m, 0, true) };
        if mh == 0 {
            continue;
        }
        if any {
            y += dir * gap;
        }
        if pending {
            if draw {
                vsep(ui, st, if dir > 0 { y } else { y - sw }, sw);
            }
            y += dir * (sw + gap);
            pending = false;
        }
        if draw {
            let my = if dir > 0 { y } else { y - mh };
            if m == "tasks" {
                vtasks(ui, st, out, R::new(vx(st), my, bar_w(), mh));
            } else {
                vmodule(ui, st, out, m, my, false);
            }
        }
        y += dir * mh;
        any = true;
    }
    y
}

/// разделитель бокового бара: те же точки, черта и клетки, только поперёк
fn vsep(ui: &mut Ui, st: &State, y: i32, h: i32) {
    let t = ui.t;
    let c = match st.set.bar_sep_color.as_str() {
        "accent" => t.red,
        "dim" => t.text_faint,
        _ => t.border,
    };
    let (x, cy) = (vx(st), y + h / 2 - 1);
    match st.set.bar_sep.as_str() {
        "line" => ui.cv.fill(R::new(x + 7, cy, bar_w() - 14, 1), c),
        "blocks" => {
            for i in 0..3 {
                ui.cv.fill(R::new(x + bar_w() / 2 - 7 + i * 5, cy, 3, 3), c);
            }
        }
        "gap" => {}
        _ => {
            for i in 0..4 {
                ui.cv.fill(R::new(x + bar_w() / 2 - 8 + i * 4, cy, 2, 2), c);
            }
        }
    }
}

/// значок 7×7 клетками по 2 px по центру столбца на y
fn vicon(ui: &mut Ui, st: &State, name: &str, y: i32, c: crate::gfx::C) {
    ui.cv.icon(name, vx(st) + bar_w() / 2 - 7, y, 2, c);
}

/// строка текста по центру столбца на y (14 px)
fn vtext(ui: &mut Ui, st: &State, y: i32, s: &str, c: crate::gfx::C) {
    ui.text_center(PX, R::new(vx(st), y, bar_w(), 14), s, c);
}

/// значок и под ним короткая подпись (громкость, погода, батарея…): высота 30 или 14 без подписи
fn vstack(ui: &mut Ui, st: &State, y: i32, (icon, ic): (&str, crate::gfx::C), (label, lc): (&str, crate::gfx::C), act: Act, measure: bool) -> i32 {
    let h = if label.is_empty() { 14 } else { 30 };
    if !measure {
        vicon(ui, st, icon, y, ic);
        if !label.is_empty() {
            vtext(ui, st, y + 16, label, lc);
        }
        if let Some(k) = crate::tips::key_of(&act) { ui.tip(R::new(vx(st), y - 2, bar_w(), h + 4), k); }
        ui.zone(R::new(vx(st), y - 2, bar_w(), h + 4), act, Cur::Pointer);
    }
    h
}

/// скорость не длиннее трёх знаков — столбец узкий: 9K, 596K → .6M, 12M, 1.5G → 2G
pub fn rate3(b: f64) -> String {
    let k = b / 1024.0;
    let m = k / 1024.0;
    let g = m / 1024.0;
    if k < 99.5 {
        format!("{}K", k.round() as i64)
    } else if m < 0.95 {
        format!(".{}M", ((m * 10.0).round() as i64).max(1))
    } else if m < 99.5 {
        format!("{}M", m.round() as i64)
    } else if g < 0.95 {
        format!(".{}G", ((g * 10.0).round() as i64).max(1))
    } else {
        format!("{}G", g.round() as i64)
    }
}

/// модуль бокового бара: рисует (или только меряет) с верхнего края y, возвращает высоту
fn vmodule(ui: &mut Ui, st: &State, out: &str, m: &str, y: i32, measure: bool) -> i32 {
    let _icons = crate::baricons::scope(&st.set, m, st.t.red);
    let t = ui.t;
    let (x0, cx) = (vx(st), vx(st) + bar_w() / 2);
    // полоса под мышью — со стороны стола, как подчёркивание часов у верхнего бара
    let mark = |ui: &mut Ui, r: R| {
        let plate = crate::modchip::pick(&st.set, m);
        if plate != "none" {
            crate::modchip::draw(ui, st, plate, R::new(r.x + 3, r.y + 1, (r.w - 6).max(8), (r.h - 2).max(8)), ui.hover(r), ui.hover(r) && ui.down, (6100 + r.y, r.x));
        } else if ui.hover(r) {
            let lx = if st.set.bar_pos == "right" { x0 } else { x0 + bar_w() - 2 };
            ui.cv.fill(R::new(lx, r.y, 2, r.h), t.red);
        }
    };
    match m {
        "launcher" => {
            if !measure {
                let r = R::new(x0, y, bar_w(), 26);
                let hov = ui.hover(r) || st.modal == Some(crate::app::Modal::Launcher);
                let k = crate::baricons::px_for_bar(bar_h());
                if crate::orbitkit::on(st) {
                    let tile = R::new(cx - 13, y, 26, 26);
                    if hov {
                        ui.cv.rounded(tile, 9, t.red.alpha(0.18));
                    }
                    crate::orbitkit::glyph(ui, "grid", tile, k + 2, if hov { t.red } else { t.text });
                } else {
                let (cell, tot) = ((k - 2) / 2, k);
                for i in 0..4 {
                    let c = if i == 0 || hov { t.red } else { t.text_faint };
                    ui.cv.fill(R::new(cx - tot / 2 + (i % 2) * (cell + 2), y + (26 - tot) / 2 + (i / 2) * (cell + 2), cell, cell), c);
                }
                }
                ui.zone(r, Act::Launcher, Cur::Pointer);
            }
            26
        }
        "workspaces" => {
            let list = st.niri.bar_ws(out);
            let h = (list.len() as i32 * 26 - 4).max(0);
            if measure {
                return h;
            }
            for (i, ws) in list.into_iter().enumerate() {
                let r = R::new(cx - 11, y + i as i32 * 26, 22, 22);
                let busy = st.niri.has_windows(ws.id);
                let hov = ui.hover(r);
                let fill = if ws.active { t.red } else if hov { t.surface_hi } else if busy { t.surface } else { CLEAR };
                let outline = if ws.urgent || ws.active { t.ember } else if busy { t.border } else { t.border.fade(0.5) };
                let blink = ws.urgent && !ws.active && (st.started.elapsed().as_millis() / 400) % 2 == 1;
                if !blink {
                    ui.cv.pxbox(r, &BoxStyle::new(fill, outline).bevel(ws.active || busy).shadow(if ws.active { 2 } else { 0 }));
                    let label = ws.name.as_ref().and_then(|n| n.chars().next()).map(|c| c.to_string()).unwrap_or_else(|| ws.idx.to_string());
                    let c = if ws.active { t.on_accent } else if busy { t.text } else { t.text_faint };
                    ui.text_center(PX, r, &label, c);
                }
                if ws.urgent && !ws.active {
                    ui.anim = true;
                }
                ui.zone(r, Act::Ws(ws.id), Cur::Pointer);
            }
            h
        }
        "mode" => {
            if !measure {
                bar_button(ui, st, m, R::new(cx - 11, y, 22, 22), "", if st.niri.stacking { "float" } else { "tile" }, Tone::Plain, st.niri.stacking, Act::Mode);
            }
            22
        }
        "tray" if st.set.tray_mode == "arrow" => {
            if crate::popups::tray_items(st).next().is_none() {
                return 0;
            }
            if !measure {
                let r = R::new(cx - 11, y, 22, 22);
                let open = st.popup_is("tray");
                let hov = ui.hover(r);
                if hov || open {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, if open { t.red } else { t.border }));
                }
                // стрелка — в сторону, где встанет всплывашка
                let away = if st.set.bar_pos == "right" { "left" } else { "right" };
                let back = if away == "left" { "right" } else { "left" };
                ui.cv.icon(if open { back } else { away }, cx - 7, y + 4, 2, if hov || open { t.text_hi } else { t.text_dim });
                if crate::popups::tray_items(st).any(|i| i.status == "NeedsAttention") {
                    ui.cv.fill(R::new(cx + 6, y + 2, 4, 4), t.ember);
                }
                ui.zone(r, Act::Popup("tray"), Cur::Pointer);
            }
            22
        }
        "tray" => {
            let h = crate::popups::tray_items(st).count() as i32 * 24 - 2;
            if measure || h <= 0 {
                return h.max(0);
            }
            for (i, it) in crate::popups::tray_items(st).enumerate() {
                let r = R::new(cx - 11, y + i as i32 * 24, 22, 22);
                if ui.hover(r) {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, t.red));
                }
                tray_icon(ui, it, r.x + 3, r.y + 3, st.set.tray_pixel);
                ui.zone(r, Act::Tray(it.service.clone()), Cur::Pointer);
            }
            h
        }
        "net" => {
            let off = !st.sys.online;
            let hov = !measure && ui.hover(R::new(x0, y - 2, bar_w(), 18));
            let c = if off { t.ember } else if hov { t.text_hi } else { t.text };
            vstack(ui, st, y, (if st.sys.wifi { "wifi" } else { "lan" }, c), ("", c), Act::Popup("net"), measure)
        }
        "netspeed" => {
            if !measure {
                let r = R::new(x0, y, bar_w(), 30);
                let hov = ui.hover(r);
                vtext(ui, st, y, &rate3(st.sys.rx), if hov { t.text_hi } else { t.text });
                vtext(ui, st, y + 16, &rate3(st.sys.tx), if hov { t.text } else { t.text_dim });
                ui.zone(r, Act::Popup("net"), Cur::Pointer);
            }
            30
        }
        "privacy" => crate::privacy::vbar(ui, st, x0, bar_w(), y, measure),
        "bt" => {
            if !st.bt.present {
                return 0;
            }
            let n = st.bt.devices.iter().filter(|d| d.connected).count();
            let hov = !measure && ui.hover(R::new(x0, y - 2, bar_w(), 34));
            let c = if !st.bt.powered { t.text_faint } else if hov { t.text_hi } else if n > 0 { t.red } else { t.text_dim };
            vstack(ui, st, y, ("bt", c), (&if n > 0 { n.to_string() } else { String::new() }, t.text), Act::Popup("bt"), measure)
        }
        "profile" => {
            let hov = !measure && ui.hover(R::new(x0, y - 2, bar_w(), 18));
            let c = if hov { t.text_hi } else if !st.prof.present { t.text_faint } else if st.prof.active == "performance" { t.red } else if st.prof.active == "power-saver" { t.ok } else { t.text_dim };
            vstack(ui, st, y, (st.prof.icon(), c), ("", c), Act::Popup("profile"), measure)
        }
        "bat" => {
            let Some(bat) = st.sys.bat else { return 0 };
            if st.set.bat_hide_full && bat.plugged && !bat.charging {
                return 0;
            }
            let bh = if bat.charging { 16 } else { 0 };
            let shown = !bat_pct_text(&st.set, bat.pct, bat.plugged, bat.charging).is_empty();
            let h = bh + 14 + if shown { 2 + 14 } else { 0 };
            if measure {
                return h;
            }
            let r = R::new(x0, y - 2, bar_w(), h + 4);
            let hov = ui.hover(r);
            let low = bat.pct <= 15 && !bat.charging && !bat.plugged;
            let col = if low { t.ember } else if bat.charging || bat.plugged { t.ok } else { t.red };
            if bat.charging {
                vicon(ui, st, "bolt", y, if hov { t.text_hi } else { t.ok });
            }
            let body = if low { t.ember } else if hov { t.text_hi } else { t.text_dim };
            ui.cv.battery(cx - 11, y + bh, 2, bat.pct as f32 / 100.0, crate::gfx::BatteryColors { body, fill: col, empty: t.surface_hi.lerp(t.border, 0.45) });
            if st.set.bar_bat_pct != "never" && !bat_pct_text(&st.set, bat.pct, bat.plugged, bat.charging).is_empty() {
                vtext(ui, st, y + bh + 16, &bat.pct.to_string(), if low { t.ember } else if st.set.bar_bat_pct_color && (bat.charging || bat.plugged) { t.ok } else if hov { t.text } else { t.text_dim });
            }
            ui.zone(r, Act::Popup("profile"), Cur::Pointer);
            ui.tip(r, "battery");
            h
        }
        "kb" => {
            if !measure {
                let s = st.niri.kb_short();
                let s = if s.is_empty() { "—".to_string() } else { s };
                let bw = (ui.w(PX, &s) + 8).min(bar_w() - 2);
                bar_button(ui, st, m, R::new(cx - bw / 2, y, bw, 22), &s, "", Tone::Plain, false, Act::Kb);
                ui.tip(R::new(cx - bw / 2, y, bw, 22), "kb");
            }
            22
        }
        "cpu" | "ram" | "temp" | "gpu" | "disk" => {
            if m == "gpu" && !st.sys.has_gpu {
                return 0;
            }
            let s = &st.sys;
            // подпись — значком: слово на любом языке в столбец шириной 31 px не влезает
            let (icon, v, txt, hot) = match m {
                "cpu" => ("cpu", s.cpu, format!("{}", (s.cpu * 100.0).round()), s.cpu > 0.85),
                "ram" => ("ram", s.mem, format!("{}", (s.mem * 100.0).round()), s.mem > 0.85),
                "gpu" if s.gpu_sleep => ("screen", 0.0, "z".to_string(), false),
                "gpu" => ("screen", s.gpu_load, format!("{}", (s.gpu_load * 100.0).round()), s.gpu_load > 0.95 || s.gpu_temp > 85.0),
                "disk" => ("save", s.disk, format!("{}", (s.disk * 100.0).round()), s.disk > 0.9),
                _ => ("temp", (s.temp / 100.0).min(1.0), format!("{}°", s.temp.round()), s.temp > 80.0),
            };
            // коротко (temp_style) — градусник вместо подписи и шкалы
            let compact = m == "temp" && st.set.temp_style == "compact";
            let style = if compact { "number" } else if m == "disk" && st.set.cpu_style == "graph" { "gauge" } else { st.set.cpu_style.as_str() };
            let gh = if style == "number" { 0 } else { 12 };
            let h = if compact { 14 + 2 + 14 } else { 16 + gh + 14 };
            if measure {
                return h;
            }
            let r = R::new(x0, y, bar_w(), h);
            let hov = ui.hover(r);
            let col = if hot { t.ember } else { t.red };
            let mut ty = y;
            if compact {
                let cells = ((st.sys.temp / 100.0).clamp(0.0, 1.0) * 7.0).round() as i32;
                ui.cv.fill(R::new(cx - 2, y, 4, 14), t.surface_hi.lerp(t.border, 0.45));
                ui.cv.fill(R::new(cx - 2, y + 14 - cells * 2, 4, cells * 2), col);
                ty += 16;
            } else {
                vicon(ui, st, icon, y, if hov { t.text_dim } else { t.text_faint });
                ty += 16;
                let gx = cx - 12;
                if style == "graph" {
                    let src = match m {
                        "cpu" => "cpu",
                        "ram" => "ram",
                        "gpu" => "gpu_load",
                        _ => "temp",
                    };
                    let (ser, full) = st.sys.series(src);
                    let pts = ser.tail(12);
                    for (i, p) in pts.iter().enumerate() {
                        let hh = ((p / full).clamp(0.0, 1.0) * 8.0).round() as i32;
                        ui.cv.fill(R::new(gx + i as i32 * 2, ty + 9 - hh.max(1), 2, hh.max(1)), if i == pts.len() - 1 { t.ember } else { col.fade(0.8) });
                    }
                } else if style == "gauge" {
                    ui.cv.gauge(R::new(gx, ty + 2, 24, 6), 4, v, col, t.surface_hi.lerp(t.border, 0.45), 2);
                }
                ty += gh;
            }
            vtext(ui, st, ty, &txt, if hot { t.ember } else if hov { t.text } else { t.text_dim });
            ui.zone(r, Act::Popup("sys"), Cur::Pointer);
            h
        }
        "vol" => {
            let a = &st.audio;
            let s = if a.muted { "—".to_string() } else { format!("{}", (a.volume * 100.0).round()) };
            let hov = !measure && ui.hover(R::new(x0, y - 2, bar_w(), 34));
            let ic = if a.muted { t.text_faint } else if hov { t.text_hi } else { t.text };
            let s = if st.set.bar_vol_pct { s } else { String::new() };
            vstack(ui, st, y, (if a.muted { "mute" } else { "speaker" }, ic), (&s, if a.muted { t.text_faint } else { t.text }), Act::Popup("sound"), measure)
        }
        "media" => {
            let me = &st.media;
            if me.title.is_empty() {
                return 0;
            }
            if !measure {
                let r = R::new(x0, y - 2, bar_w(), 18);
                mark(ui, r);
                if st.set.media_viz != "off" {
                    for i in 0..5 {
                        let v = st.viz.get(i * 4 + 2).copied().unwrap_or(0.0);
                        let hh = if me.playing() { (2.0 + v * 12.0).round() as i32 } else { 2 };
                        ui.cv.fill(R::new(cx - 7 + i as i32 * 3, y + 14 - hh, 2, hh), t.red);
                    }
                } else {
                    vicon(ui, st, "music", y, if me.playing() { t.red } else { t.text_faint });
                }
                ui.zone(r, Act::Popup("media"), Cur::Pointer);
            }
            14
        }
        // у бара сбоку живой части выемки нет: там обычные часы
        "notchdyn" => vmodule(ui, st, out, "clock", y, measure),
        "clock" => {
            let tm = local_now();
            // час и минуты столбиком с двоеточием между ними (раньше цифры шли подряд и читались как столбец чисел); секунды и AM/PM тусклее
            let mut items: Vec<(String, u8)> = vec![(crate::clock::hour_text(&tm), 0), (format!("{:02}", tm.min), 0)];
            if st.set.clock_seconds {
                items.push((format!("{:02}", tm.sec), 1));
            }
            if let Some(p) = crate::clock::ampm(&tm) {
                items.push((p.to_string(), 2));
            }
            let lines = items.len() as i32;
            let date = st.set.clock_date;
            let colon = 8;
            let h = lines * 16 - 2 + colon + if date { 6 + 2 * 16 } else { 0 };
            if !measure {
                let r = R::new(x0, y - 2, bar_w(), h + 4);
                let hov = ui.hover(r) || st.popup_is("cal");
                if hov {
                    let lx = if st.set.bar_pos == "right" { x0 } else { x0 + bar_w() - 2 };
                    ui.cv.fill(R::new(lx, r.y, 2, r.h), t.red);
                }
                let mut py = y;
                for (i, (txt, kind)) in items.iter().enumerate() {
                    if i == 1 {
                        // двоеточие: две точки между часом и минутами
                        ui.cv.fill(R::new(cx - 1, py + 1, 2, 2), t.text_dim);
                        ui.cv.fill(R::new(cx - 1, py + 5, 2, 2), t.text_dim);
                        py += colon;
                    }
                    let col = match kind {
                        1 => t.text_dim,
                        2 => t.text_faint,
                        _ if hov => t.text_hi,
                        _ => t.text,
                    };
                    vtext(ui, st, py, txt, col);
                    py += 16;
                }
                if date {
                    // число над месяцем, отделены чертой от времени
                    ui.cv.fill(R::new(cx - 5, py + 1, 10, 1), t.border);
                    vtext(ui, st, py + 6, &format!("{:02}", tm.day), t.text_dim);
                    vtext(ui, st, py + 22, &format!("{:02}", tm.mon), t.text_faint);
                }
                ui.zone(r, Act::Popup("cal"), Cur::Pointer);
                ui.tip(r, "clock");
            }
            h
        }
        "night" => {
            let hov = !measure && ui.hover(R::new(x0, y - 2, bar_w(), 18));
            let c = if hov { t.text_hi } else if st.night.on { t.warn } else { t.text_faint };
            vstack(ui, st, y, ("moon", c), ("", c), Act::NightToggle, measure)
        }
        "health" => {
            let bad: Vec<&crate::health::Finding> = st.health.iter().filter(|f| f.sev >= crate::health::Sev::Warning).collect();
            if bad.is_empty() {
                return y;
            }
            let c = if bad.iter().any(|f| f.sev == crate::health::Sev::Error) { t.red } else { t.warn };
            vstack(ui, st, y, ("gauge", c), ("", c), Act::OpenTab("diag"), measure)
        }
        "caffeine" => {
            let hov = !measure && ui.hover(R::new(x0, y - 2, bar_w(), 18));
            let c = if hov { t.text_hi } else if st.caffeine.on { t.warn } else { t.text_faint };
            vstack(ui, st, y, ("coffee", c), ("", c), Act::CaffeineToggle, measure)
        }
        "weather" => {
            let wt = crate::weather::ready(st);
            let txt = wt.map(|w| crate::weather::deg(w.temp)).unwrap_or_else(|| "—".into());
            let hov = !measure && ui.hover(R::new(x0, y - 2, bar_w(), 34));
            let c = if hov { t.text_hi } else if wt.is_some() { t.text } else { t.text_faint };
            vstack(ui, st, y, (wt.map(|w| crate::weather::icon(w.code, w.day)).unwrap_or("cloud"), c), (&txt, c), Act::Popup("weather"), measure)
        }
        m if m.starts_with("x:") => {
            let Some(p) = st.plugins.shown.get(m) else { return 0 };
            if p.text.is_empty() && p.icon.is_empty() {
                return 0;
            }
            let icon = !p.icon.is_empty() && crate::gfx::icon7(&p.icon).is_some();
            // столбец узкий: столько знаков первой строки, сколько влезает
            let mut text = String::new();
            for ch in p.text.lines().next().unwrap_or("").chars().take(8) {
                text.push(ch);
                if ui.f.width(PX, &text) > bar_w() - 2 {
                    text.pop();
                    break;
                }
            }
            let h = if icon { 14 } else { 0 } + if text.is_empty() { 0 } else if icon { 16 } else { 14 };
            if h == 0 || measure {
                return h;
            }
            let r = R::new(x0, y - 2, bar_w(), h + 4);
            let hov = !p.click.is_empty() && ui.hover(r);
            let c = if hov { t.text_hi } else { crate::plugins::color(&t, &p.color) };
            if icon {
                vicon(ui, st, &p.icon, y, c);
            }
            if !text.is_empty() {
                ui.cv.text_center(ui.f, PX, R::new(x0, y + if icon { 16 } else { 0 }, bar_w(), 14), &text, c);
            }
            if !p.click.is_empty() {
                ui.zone(r, Act::Plug(p.click.clone()), Cur::Pointer);
            }
            h
        }
        "notif" => {
            let n = if st.set.notif_badge { st.notifs.unread as usize } else { st.notifs.history.len() };
            let hov = !measure && ui.hover(R::new(x0, y - 2, bar_w(), 34));
            let c = if crate::notif::dnd_on(&st.set) { t.text_faint } else if hov { t.text_hi } else if n > 0 { t.red } else { t.text_dim };
            vstack(ui, st, y, (if crate::notif::dnd_on(&st.set) { "bellx" } else { "bell" }, c), (&if n > 0 { n.min(99).to_string() } else { String::new() }, t.text), Act::Popup("cal"), measure)
        }
        "control" => {
            if !measure {
                bar_button(ui, st, m, R::new(cx - 12, y, 24, 22), "", "slides", Tone::Ghost, st.popup_is("control"), Act::Popup("control"));
            }
            22
        }
        "settings" => {
            if !measure {
                bar_button(ui, st, m, R::new(cx - 12, y, 24, 22), "", "gear", Tone::Ghost, st.modal == Some(crate::app::Modal::Settings), Act::Settings);
            }
            22
        }
        "power" => {
            if !measure {
                bar_button(ui, st, m, R::new(cx - 12, y, 24, 22), "", "power", Tone::Danger, st.modal == Some(crate::app::Modal::Power), Act::Power);
            }
            22
        }
        _ => 0,
    }
}

/// окна стола в боковом баре — квадратами со значком; высота не больше max (0 — нет окон или места)
const VTASK: i32 = 26;
fn vtasks_h(st: &State, out: &str, max: i32) -> i32 {
    let n = task_list(st, out).len() as i32;
    let tg = st.set.num("bar_task_gap");
    let fit = (max.saturating_add(tg) / (VTASK + tg)).clamp(0, n);
    if fit == 0 {
        return 0;
    }
    fit * VTASK + (fit - 1) * tg
}

fn vtasks(ui: &mut Ui, st: &State, out: &str, area: R) {
    let t = ui.t;
    let tg = st.set.num("bar_task_gap");
    let list = task_list(st, out);
    let fit = ((area.h + tg) / (VTASK + tg)).max(0) as usize;
    let mut y = area.y;
    for w in list.into_iter().take(fit) {
        let r = R::new(area.x + (area.w - VTASK) / 2, y, VTASK, VTASK);
        let hidden = st.niri.is_min(&w);
        let hov = ui.hover(r);
        let fill = if w.focused { t.selection } else if hov { t.surface_hi } else if hidden { CLEAR } else { t.surface };
        let outline = if w.focused || hov { t.red } else if hidden { t.border.fade(0.6) } else { t.border };
        ui.cv.pxbox(r, &BoxStyle::new(fill, outline).bevel(!hidden).shadow(if w.focused { 2 } else { 0 }));
        if w.focused {
            ui.cv.fill(R::new(r.x + 4, r.bottom() - 3, r.w - 8, 1), t.ember);
        }
        if w.urgent && !w.focused {
            ui.cv.outline(r, t.ember, 1);
        }
        let icon = icons::icon_for(&st.apps, &w.app_id);
        ui.app_icon(&icon, r.x + 5, r.y + 5, 16, if hidden { 0.45 } else { 1.0 });
        ui.zone(r, Act::Task(w.id), Cur::Pointer);
        y += VTASK + tg;
    }
}

/// окна стола на мониторе: на его активном столе и свёрнутые
fn task_list(st: &State, out: &str) -> Vec<crate::niri::Win> {
    let Some(ws) = st.niri.active_ws(out) else { return Vec::new() };
    let mut list = st.niri.windows_on(ws.id);
    list.extend(st.niri.minimized());
    list
}

/// ширина окон стола не больше max: кнопки по taskWidth, теснее — уже, но не меньше MIN_TASK
/// (тогда влезают не все); 0 — окон нет или нет места даже под одну кнопку
const MIN_TASK: i32 = 24;
fn tasks_width(st: &State, out: &str, max: i32) -> i32 {
    let n = task_list(st, out).len() as i32;
    if n == 0 {
        return 0;
    }
    let tg = st.set.num("bar_task_gap");
    let iw = st.set.num("task_width").min((max.saturating_add(tg)) / n - tg).max(MIN_TASK);
    let fit = (max.saturating_add(tg) / (iw + tg)).clamp(0, n);
    if fit == 0 {
        return 0;
    }
    fit * iw + (fit - 1) * tg
}

/// дата в баре: к трём старым видам («дд.мм», «мм/дд», ISO) добавлены читаемые — «ср 9 дек» (месяц словом) и «12月9日(水)» по-японски
fn bar_date(tm: &neri_px::time::Tm, style: &str, wday: &str) -> String {
    match style {
        "name" => {
            // месяц: у латиницы три первые буквы, у остальных письменностей — целиком (обрезать арабский или кириллицу посередине нельзя)
            let mon = crate::i18n::tr(crate::clock::RU_MON[(tm.mon - 1) as usize]);
            let mon: String = if mon.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) { mon.chars().take(3).collect() } else { mon.to_string() };
            format!("{wday} {} {mon}", tm.day)
        }
        "jp" => format!("{}月 {}日 ({})", tm.mon, tm.day, crate::clockdesign::weekday(tm.wday).chars().next().unwrap_or(' ')),
        _ => crate::clock::date_short(tm, style, wday),
    }
}

/// заголовок окна по концу строки: «…/projects/neri» вместо «~/projects/n…» — у окон одной программы различается конец, а не начало
fn elide_left(ui: &mut Ui, s: &str, max: i32) -> String {
    if ui.w(PX, s) <= max {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut keep = chars.len();
    while keep > 1 {
        keep -= 1;
        let t: String = std::iter::once('…').chain(chars[chars.len() - keep..].iter().copied()).collect();
        if ui.w(PX, &t) <= max {
            return t;
        }
    }
    "…".to_string()
}

/// окна стола: активное — в акценте с яркой полоской, свёрнутое — блёклое, со значком
fn tasks(ui: &mut Ui, st: &State, out: &str, area: R) {
    let t = ui.t;
    let list = task_list(st, out);
    if list.is_empty() || area.w <= 0 {
        return;
    }
    let n = list.len() as i32;
    let tg = st.set.num("bar_task_gap");
    let iw = st.set.num("task_width").min((area.w + tg) / n - tg).max(MIN_TASK);
    ui.cv.push_clip(area);
    let mut x = area.x;
    let same_app: Vec<String> = list.iter().map(|w| w.app_id.clone()).collect();
    for w in list {
        let r = R::new(x, area.cy() - 12, iw, 24);
        let hidden = st.niri.is_min(&w);
        let hov = ui.hover(r);
        let fill = if w.focused { t.selection } else if hov { t.surface_hi } else if hidden { CLEAR } else { t.surface };
        let outline = if w.focused || hov { t.red } else if hidden { t.border.fade(0.6) } else { t.border };
        ui.cv.pxbox(r, &BoxStyle::new(fill, outline).bevel(!hidden).shadow(if w.focused { 2 } else { 0 }));
        if w.focused {
            ui.cv.fill(R::new(r.x + 4, r.bottom() - 3, r.w - 8, 1), t.ember);
        }
        if w.urgent && !w.focused {
            ui.cv.outline(r, t.ember, 1);
        }
        let mut cx = r.x + 6;
        let icon = icons::icon_for(&st.apps, &w.app_id);
        ui.app_icon(&icon, cx, r.cy() - 8, 16, if hidden { 0.45 } else { 1.0 });
        cx += 22;
        if hidden {
            ui.cv.icon("min", cx, r.cy() - 7, 2, t.text_faint);
            cx += 20;
        }
        let title = if w.title.is_empty() { &w.app_id } else { &w.title };
        let c = if w.focused { t.text_hi } else if hidden { t.text_faint } else { t.text };
        // несколько окон одной программы: показываем конец названия (путь, документ), а не одинаковое начало
        let room = r.right() - cx - 6;
        if same_app.iter().filter(|a| **a == w.app_id).count() > 1 {
            let shown = elide_left(ui, title, room);
            ui.text_in(font::PX, R::new(cx, r.y, room, r.h), &shown, c);
        } else {
            ui.text_in(font::PX, R::new(cx, r.y, room, r.h), title, c);
        }
        ui.zone(r, Act::Task(w.id), Cur::Pointer);
        x += iw + tg;
    }
    ui.cv.pop_clip();
}

impl App {
    /// поверхность бара на мониторе
    pub fn mk_bar(&mut self, out: &str) {
        use smithay_client_toolkit::shell::wlr_layer::{KeyboardInteractivity, Layer};
        let p = self.bar_place(out);
        let id = self.mk(SKind::Bar, out, Layer::Top, "neri-bar", p.anchor, p.size, p.margin, p.excl, KeyboardInteractivity::None);
        if let Some(s) = self.surfs.get_mut(&id) {
            s.anchor_side = p.key;
            // mk считает угол по отступам сверху и слева, а у нижнего и правого бара они с другой стороны
            s.margin = p.origin;
            s.applied = p.origin;
        }
    }

    /// якорь, отступы и левый верхний угол поверхности бара на мониторе
    fn bar_place(&self, out: &str) -> BarPlace {
        use smithay_client_toolkit::shell::wlr_layer::Anchor;
        let (ow, oh) = self.output_size(out);
        let v = vert(&self.st.set);
        let (m, side, th) = geo(&self.st.set, if v { oh } else { ow });
        let key = format!("{} {m} {side} {th} {ow} {oh}", self.st.set.bar_pos);
        let (anchor, margin, size, origin) = match self.st.set.bar_pos.as_str() {
            "bottom" => (Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT, (0, side, m, side), (0, th), (side, oh - m - th)),
            "left" => (Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM, (side, 0, side, m), (th, 0), (m, side)),
            "right" => (Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM, (side, m, side, 0), (th, 0), (ow - m - th, side)),
            _ => (Anchor::TOP | Anchor::LEFT | Anchor::RIGHT, (m, side, 0, side), (0, th), (side, m)),
        };
        // нижний и правый: тень лежит между плашкой и краем, окна встают до самой плашки
        let excl = if matches!(self.st.set.bar_pos.as_str(), "bottom" | "right") { th } else { bar_h() };
        BarPlace { anchor, margin, size, origin, key, excl }
    }

    /// форма бара сменилась (настройки, размер монитора): поверхность меняется на месте, не
    /// пересоздаётся — у niri бар остаётся первым и не уступает место доку сбоку
    pub fn sync_bar(&mut self) {
        use smithay_client_toolkit::shell::WaylandSurface;
        let mut moved = false;
        for id in self.find(&SKind::Bar) {
            let out = self.surfs.get(&id).map(|s| s.output.clone()).unwrap_or_default();
            let p = self.bar_place(&out);
            let Some(s) = self.surfs.get_mut(&id) else { continue };
            if s.anchor_side == p.key {
                continue;
            }
            s.anchor_side = p.key;
            s.layer.set_anchor(p.anchor);
            s.layer.set_size(p.size.0 as u32, p.size.1 as u32);
            s.layer.set_margin(p.margin.0, p.margin.1, p.margin.2, p.margin.3);
            s.layer.set_exclusive_zone(p.excl);
            s.layer.commit();
            s.margin = p.origin;
            s.applied = p.origin;
            s.dirty = true;
            moved = true;
        }
        if moved {
            // всё, что встаёт рядом с баром, — на новое место
            self.close_popup();
            self.close_menu();
            self.close_kind(&SKind::Catcher);
            self.sync_dock();
            self.sync_widgets();
            self.sync_titles();
        }
    }

    pub fn bar_on(&self, out: &str) -> bool {
        shown_on(&self.st.set.bar_outputs, &self.output_names(), out)
    }

    /// бары по barOutputs: лишние убрать, недостающие создать
    pub fn sync_bar_outputs(&mut self) {
        let names = self.output_names();
        for n in names {
            let have = self.find_on(&SKind::Bar, &n);
            let want = !self.st.bar_hidden && self.bar_on(&n);
            match (have, want) {
                (Some(id), false) => {
                    self.destroy(id);
                    self.close_popup();
                    self.close_menu();
                }
                (None, true) => self.mk_bar(&n),
                _ => {}
            }
        }
    }

    /// сколько бар занимает сверху (0 — бара нет или он у другого края): док сверху, виджеты,
    /// заголовки окон и всё, что встаёт под верхний край, — ниже этого
    pub fn bar_bottom(&self, out: &str) -> i32 {
        self.bar_reserve(out).0
    }

    /// место бара у каждого края монитора: (сверху, справа, снизу, слева), как у set_margin
    pub fn bar_reserve(&self, out: &str) -> (i32, i32, i32, i32) {
        if self.st.bar_hidden || !self.bar_on(out) {
            return (0, 0, 0, 0);
        }
        // от края экрана до дальней стороны плашки: у нижнего и правого бара между ними ещё её тень
        let Some(b) = self.bar_rect(out) else { return (0, 0, 0, 0) };
        let (ow, oh) = self.output_size(out);
        match self.st.set.bar_pos.as_str() {
            "bottom" => (0, 0, oh - b.y, 0),
            "left" => (0, 0, 0, b.right()),
            "right" => (0, ow - b.x, 0, 0),
            _ => (b.bottom(), 0, 0, 0),
        }
    }

    /// прямоугольник самого бара на мониторе (без тени); None — бара на нём нет
    pub fn bar_rect(&self, out: &str) -> Option<R> {
        if self.st.bar_hidden || !self.bar_on(out) {
            return None;
        }
        let (ow, oh) = self.output_size(out);
        let s = &self.st.set;
        let (m, side, th) = geo(s, if vert(s) { oh } else { ow });
        // плашка рисуется в начале поверхности, тень (th - H) — после неё: справа и снизу
        // у hug и notch лишняя высота — не тень и не отнимает ширину
        let sh = if !shape(s).is_empty() { 0 } else { th - bar_h() - if embedded(s) { EXP } else { 0 } };
        Some(match s.bar_pos.as_str() {
            "bottom" => R::new(side, oh - m - th, ow - 2 * side - sh, bar_h()),
            "left" => R::new(m, side, bar_h(), oh - 2 * side - sh),
            "right" => R::new(ow - m - th, side, bar_h(), oh - 2 * side - sh),
            _ => R::new(side, m, ow - 2 * side - sh, bar_h()),
        })
    }
}

struct BarPlace {
    anchor: smithay_client_toolkit::shell::wlr_layer::Anchor,
    /// сверху, справа, снизу, слева — как у set_margin
    margin: (i32, i32, i32, i32),
    /// размер для set_size: длина вдоль края — 0 (растянут якорями), толщина — своя
    size: (i32, i32),
    origin: (i32, i32),
    key: String,
    /// исключённая зона от своего края (без отступа: его niri прибавляет сам)
    excl: i32,
}

/// бар на экране out (barOutputs = list, present — экраны сейчас): список пуст — везде; ни одного
/// экрана из списка нет (ноутбук без своего монитора) — тоже везде, иначе бара не осталось бы нигде
pub fn shown_on(list: &[String], present: &[String], out: &str) -> bool {
    list.is_empty() || list.iter().any(|o| o == out) || !present.iter().any(|n| list.contains(n))
}

#[cfg(test)]
mod plate_tests {
    use super::{plate_alpha, window_density};

    #[test]
    fn a_window_takes_panel_density_not_the_dropdown_opacity() {
        assert_eq!(plate_alpha(true, 0.2, 0.25, 0.75, true), 0.75);
        assert_eq!(plate_alpha(false, 0.2, 0.25, 0.75, true), 0.2, "the owner's pop-up opacity as set, guard or not");
        assert_eq!(plate_alpha(false, 0.0, 0.25, 0.75, true), 0.9, "a plate that follows a see-through bar and has no opacity of its own stays dense with the guard");
        assert_eq!(plate_alpha(false, 0.0, 0.25, 0.75, false), 0.6);
        assert_eq!(plate_alpha(false, 0.0, 0.0, 0.75, true), 0.0);
        assert_eq!(window_density(0.0, 0.75), 0.75);
        assert_eq!(window_density(0.4, 0.75), 0.4);
    }
}

#[cfg(test)]
mod ink_tests {
    use super::{lift_ink, INK_TARGET, INK_TARGETS};
    use crate::gfx::C;
    use crate::theme::{contrast, Theme, SCRIM_FLOOR};

    // RG-2: on a see-through plate (only SCRIM_FLOOR dense) every text role reaches the target against the worst backdrop that can show through
    #[test]
    fn text_roles_reach_the_target_on_the_worst_backdrop_in_both_themes() {
        for light in [false, true] {
            let mut t = Theme::new(0xa78bfa, 0.5, 0.3, 0.5, 0.5, light);
            let backing = t.bg.alpha(0.5);
            lift_ink(&mut t, backing);
            let bg = C(0xff00_0000 | (backing.0 & 0x00ff_ffff)).lerp(super::worst_backdrop(&t), 1.0 - SCRIM_FLOOR);
            for ((name, c), want) in [("text", t.text), ("text_dim", t.text_dim), ("text_faint", t.text_faint)].into_iter().zip(INK_TARGETS) {
                assert!(contrast(c, bg) >= want - 0.15, "light={light} {name}: {:.2} < {want}", contrast(c, bg));
            }
            assert!(INK_TARGET == INK_TARGETS[2], "the faint role aims at the base target");
            assert!(contrast(t.text, bg) >= contrast(t.text_dim, bg) - 0.01 && contrast(t.text_dim, bg) >= contrast(t.text_faint, bg) - 0.01, "the order of the roles is kept");
        }
    }

    #[test]
    fn a_role_that_is_already_readable_is_not_changed() {
        let mut t = Theme::new(0xa78bfa, 0.5, 0.3, 0.5, 0.5, false);
        let before = t.text_hi;
        let backing = t.bg.alpha(0.5);
        lift_ink(&mut t, backing);
        assert_eq!(t.text_hi.0, before.0, "only text, text_dim and text_faint are touched");
    }
    /// the framed tiles of the bar (power, settings, control, layout, mode) give way as soon as the module has a look chosen
    #[test]
    fn a_chosen_look_turns_the_classic_frame_off_for_every_framed_module() {
        let base = crate::config::Settings::default();
        let st0 = crate::app::State::new(base.clone(), crate::niri::Niri::default());
        for m in ["power", "settings", "control", "kb", "mode"] {
            assert!(crate::bar::legacy_frame(&st0, m), "{m}: nothing chosen keeps the tile");
            for edit in [
                (|s: &mut crate::config::Settings, m: &str| { s.bar_icon_shape = "circle".into(); let _ = m; }) as fn(&mut crate::config::Settings, &str),
                |s, _| s.bar_icon_fill = "soft".into(),
                |s, _| s.bar_module_style = "pill".into(),
                |s, _| s.bar_icon_style = "line".into(),
                |s, m| { s.bar_icon_shapes.insert(m.into(), "hexagon".into()); },
                |s, m| { s.bar_module_styles.insert(m.into(), "tag".into()); },
                |s, m| { s.bar_icon_styles.insert(m.into(), "tinted".into()); },
            ] {
                let mut s = base.clone();
                edit(&mut s, m);
                let st = crate::app::State::new(s, crate::niri::Niri::default());
                assert!(!crate::bar::legacy_frame(&st, m), "{m}: a choice must switch the tile off");
            }
        }
        // text modules put the container round the whole module
        for m in ["kb", "cpu", "ram", "temp", "gpu", "disk", "netspeed", "mode", "bat"] {
            assert!(crate::bar::text_module(m), "{m}");
        }
        assert!(!crate::bar::text_module("power") && !crate::bar::text_module("vol"));
    }
}

/// the battery number of the bar as the settings ask: "" when it is hidden for now (never; or only on battery / only when low and the state is not that)
fn bat_pct_text(set: &crate::config::Settings, pct: u8, plugged: bool, charging: bool) -> String {
    let show = match set.bar_bat_pct.as_str() {
        "never" => false,
        "unplugged" => !plugged && !charging,
        "low" => pct <= 20 && !charging && !plugged,
        _ => true,
    };
    match (show, set.bar_bat_sign) {
        (false, _) => String::new(),
        (true, true) => format!("{pct}%"),
        (true, false) => pct.to_string(),
    }
}
