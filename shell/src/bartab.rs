// Настройки → бар: модули фишками в три ряда (слева, по центру, справа), перетаскивание между
// рядами и из списка «добавить» (встроенные модули и скрипты бара), отступы и вид разделителей.

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::settings::*;
use crate::ui::{Act, Cur, Tone, Ui};

/// имя группы модулей: у бокового бара левая — сверху, правая — снизу
pub(crate) fn side_name(i: usize, vert: bool) -> &'static str {
    if i == 3 {
        return "выемка";
    }
    if vert {
        ["сверху", "по центру", "снизу"][i]
    } else {
        ["слева", "по центру", "справа"][i]
    }
}

/// перетаскивание модулей бара во вкладке «бар»
#[derive(Default)]
pub struct BarEd {
    pub drag: Option<BDrag>,
    /// места фишек без перетаскиваемой: (сторона, индекс, прямоугольник) — для попадания
    pub rects: std::cell::RefCell<Vec<(usize, usize, R)>>,
    /// ряды сторон (куда можно бросить)
    pub areas: std::cell::Cell<[R; 4]>,
    /// раздел вкладки: false — модули, true — вид (форма, отступы, разделители)
    pub look: bool,
    pub notch: bool,
    /// раздел «дизайны»: готовые и свои виды бара, режим «по умолчанию» / «свободно»
    pub designs: bool,
    /// настройки бара до последнего применённого дизайна: кнопка «вернуть»
    pub prev: Option<serde_json::Map<String, serde_json::Value>>,
    /// какой свой дизайн сейчас переименовывается (id): поле имени тогда не «сохранить как новый», а «переименовать»
    pub rename: Option<String>,
}

pub struct BDrag {
    /// откуда: сторона и индекс, или новый модуль из «добавить»
    pub from: Option<(usize, usize)>,
    pub name: String,
    pub x: i32,
    pub y: i32,
    /// где схватили фишку
    pub off: (i32, i32),
    pub target: Option<(usize, usize)>,
    /// когда сменилось место — раскрываем щель
    pub at: std::time::Instant,
}

pub(crate) fn mod_name(m: &str) -> String {
    crate::barmods::shown(m)
}

pub(crate) fn chip_w(ui: &mut Ui, m: &str) -> i32 {
    // ручка 16 + содержимое + крестик 20
    if m == "sep" {
        16 + 12 + 20
    } else {
        16 + ui.w(PX, &mod_name(m)) + 4 + 20
    }
}

/// фишки строками в area (перенос по ширине); высота ряда 24, шаг 28
pub(crate) fn flow(ws: &[i32], area: R) -> Vec<R> {
    let (mut x, mut y) = (area.x + 4, area.y + 4);
    ws.iter()
        .map(|&w| {
            if x + w > area.right() - 4 && x > area.x + 4 {
                x = area.x + 4;
                y += 28;
            }
            let r = R::new(x, y, w, 24);
            x += w + 6;
            r
        })
        .collect()
}

pub(crate) fn chip(ui: &mut Ui, r: R, m: &str, lifted: bool) {
    let t = ui.t;
    let hov = ui.hover(r) && !lifted;
    let st = BoxStyle::new(if lifted || hov { t.surface_hi } else { t.surface }, if lifted { t.ember } else if hov { t.red } else { t.border }).bevel(true);
    ui.cv.pxbox(r, &if lifted { st.shadow(4) } else { st });
    // ручка: 2×3 точки
    let gc = if hov || lifted { t.red } else { t.text_faint };
    for i in 0..3 {
        for j in 0..2 {
            ui.cv.fill(R::new(r.x + 5 + j * 4, r.cy() - 5 + i * 4, 2, 2), gc);
        }
    }
    if m == "sep" {
        ui.cv.sep(r.x + 20, r.cy(), t.text_dim);
    } else {
        ui.text_in(PX, R::new(r.x + 16, r.y, r.w - 36, r.h), &mod_name(m), t.text);
    }
}

/// цвета акцента бара по кругу: тема, затем те же шесть своих, что у виджетов
pub(crate) const BAR_ACCENTS: [&str; 7] = ["", "#ef5350", "#ff9f43", "#4dd0c8", "#5aa9ff", "#a78bfa", "#ff7eb6"];

pub(crate) fn tab_bar(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let ed = &st.bar_ed;
    let drag = ed.drag.as_ref();
    HOVER_DESIGN.with(|h| h.set(None));
    crate::panel_look::frame_budget(2);
    // два раздела: модули (перетаскивание) и вид (форма бара, отступы, разделители)
    // ширина кнопок по надписи (в немецком «Aussehen» не влезало в одинаковые 70 px); ряд — справа налево
    let pages = [("модули", "menu", !ed.look && !ed.designs && !ed.notch, "bar_page_mods"), ("вид", "eye", ed.look, "bar_page_look"), ("выемка", "up", ed.notch, "bar_page_notch"), ("дизайны", "grid", ed.designs, "bar_page_designs")];
    let widths: Vec<i32> = pages.iter().map(|p| ui.w(PX, crate::i18n::tr(p.0)) + 36).collect();
    if crate::settings::flat() {
        // Orbit: the four sub-pages are a row of pills, like the other pages with sub-pages (Color)
        let mut px = b.x;
        for (i, p) in pages.iter().enumerate() {
            let bw = widths[i] - 8;
            let r = R::new(px, b.y, bw, 28);
            crate::setchrome::pill(ui, r, &crate::setchrome::cap((ui.tr)(p.0)), p.2);
            if !p.2 {
                ui.zone(r, Act::SCycle(p.3), Cur::Pointer);
            }
            px += bw + 6;
        }
    } else {
        let mut px = b.right();
        for (i, p) in pages.iter().enumerate().rev() {
            px -= widths[i];
            ui.button(R::new(px, b.y - 3, widths[i], 22), p.0, p.1, Tone::Ghost, p.2, true, Act::SCycle(p.3));
            px -= 6;
        }
    }
    // the sub-pages below start under the pills of the Orbit look (the rest of the pages look for `b.y + 24`)
    let b = if crate::settings::flat() { R::new(b.x, b.y + 16, b.w, b.h) } else { b };
    // the live bar is pinned on top of all four sub-pages, same size and place on each (the page below it never jumps)
    let (band_top, band_h) = (b.y + 24, band_height(s));
    let vp = b.y - if crate::settings::flat() { 16 } else { 0 } + crate::settings::scroll_of(st);
    let below = R::new(b.x, b.y + band_h + 16, b.w, b.h);
    if ed.designs {
        tab_bar_designs(ui, st, below);
        preview_band(ui, st, b, band_top, vp, band_h);
        return;
    }
    if ed.notch {
        tab_bar_notch(ui, st, below);
        preview_band(ui, st, b, band_top, vp, band_h);
        return;
    }
    if ed.look {
        tab_bar_look(ui, st, below);
        preview_band(ui, st, b, band_top, vp, band_h);
        return;
    }
    let (b0, b) = (b, below);
    let mut y = title(ui, b.x, b.y + 24, b.w, "модули бара — тащи мышкой, × убрать");
    crate::schema::toggle(ui, st, R::new(b.x, y, b.w, 40), "bar_sort_alpha", None);
    y += 46;
    // четвёртая строка — свои модули выемки; показывается, когда выемка нужна (внутри бара или как форма бара)
    let notch_on = s.bar_notch || s.bar_shape == "notch";
    let sides = [&s.bar_left, &s.bar_center, &s.bar_right, &s.bar_notch_mods];
    let mut areas = [R::new(-9999, -9999, 0, 0); 4];
    let mut hit = vec![];
    for (si, list) in sides.iter().enumerate() {
        if si == 3 && !notch_on {
            continue;
        }
        ui.text_in(PX, R::new(b.x, y + 4, 76, 20), side_name(si, crate::bar::vert(&st.set)), t.red);
        // без перетаскиваемой фишки
        let items: Vec<(usize, &String)> = list.iter().enumerate().filter(|(i, _)| drag.and_then(|d| d.from) != Some((si, *i))).collect();
        let ws: Vec<i32> = items.iter().map(|(_, m)| chip_w(ui, m)).collect();
        let mut area = R::new(b.x + 80, y, b.w - 80, 32);
        let base = flow(&ws, area);
        // щель под фишку там, куда её несут: раскрывается ступенями по 2 px
        let mut shown_ws = ws.clone();
        let mut gap_at = None;
        if let Some(d) = drag {
            if let Some((ts, ti)) = d.target {
                if ts == si {
                    let full = chip_w(ui, &d.name);
                    let dur = if s.anim() { 110.0 * s.anim_speed.max(0.1) } else { 0.0 };
                    let k = if dur <= 0.0 { 1.0 } else { (d.at.elapsed().as_millis() as f32 / dur).min(1.0) };
                    if k < 1.0 {
                        ui.anim = true;
                    }
                    let w = (((full as f32 * (1.0 - (1.0 - k) * (1.0 - k))) / 2.0).round() as i32 * 2).max(2);
                    let ti = ti.min(shown_ws.len());
                    shown_ws.insert(ti, w);
                    gap_at = Some(ti);
                }
            }
        }
        let shown = flow(&shown_ws, area);
        let rows_h = shown.iter().chain(base.iter()).map(|r| r.bottom()).max().unwrap_or(area.y + 28) - area.y + 4;
        area.h = rows_h.max(32);
        let target_here = drag.and_then(|d| d.target).map(|t| t.0 == si).unwrap_or(false);
        ui.cv.pxbox(area, &BoxStyle::new(t.code_bg, if target_here { t.red } else { t.border }));
        let mut k = 0;
        for (j, r) in shown.iter().enumerate() {
            if Some(j) == gap_at {
                ui.cv.ants(*r, t.ember, 2, 0);
                continue;
            }
            let (i, m) = items[k];
            k += 1;
            chip(ui, *r, m, false);
            ui.zone(*r, Act::SModDrag(si, i), Cur::Grab);
            if drag.is_none() {
                ui.ghost(R::new(r.right() - 20, r.y + 2, 18, 20), "close", Act::SModDel(si, i));
            }
        }
        for (j, r) in base.iter().enumerate() {
            hit.push((si, j, *r));
        }
        areas[si] = area;
        y += area.h + 6;
    }
    *ed.rects.borrow_mut() = hit;
    ed.areas.set(areas);
    // добавить: всё, чего нет в баре, и разделитель (их можно сколько угодно)
    y += 4;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "добавить — тащи в бар или кликни:", t.text_dim);
    y += 22;
    let all: Vec<&String> = s.bar_left.iter().chain(&s.bar_center).chain(&s.bar_right).chain(&s.bar_notch_mods).collect();
    // и модули-скрипты из ~/.config/neri/scripts
    let plugs = crate::plugins::available();
    let mut free: Vec<&str> = crate::barmods::ids().collect();
    free.extend(plugs.iter().map(|p| p.as_str()));
    let mut free: Vec<&str> = free.into_iter().filter(|id| *id == "sep" || !all.iter().any(|m| m == id)).collect();
    // the list of what can be added is always alphabetical by the shown name, whatever was dropped where
    crate::barmods::sort_by_name(&mut free);
    let ws: Vec<i32> = free.iter().map(|m| chip_w(ui, m)).collect();
    let rs = flow(&ws, R::new(b.x - 4, y - 4, b.w + 8, 0));
    for (r, id) in rs.iter().zip(&free) {
        chip(ui, *r, id, false);
        ui.cv.icon("plus", r.right() - 17, r.cy() - 7, 2, t.text_faint);
        ui.zone(*r, Act::SModNew(id.to_string()), Cur::Grab);
    }
    // фишка в руке — поверх всего
    if let Some(d) = drag {
        neri_px::gfx::text_layer();
        let w = chip_w(ui, &d.name);
        chip(ui, R::new(d.x - d.off.0, d.y - d.off.1 - 2, w, 24), &d.name, true);
    }
    preview_band(ui, st, b0, band_top, vp, band_h);
}

/// the height of the pinned band of the real bar: the bar, its margin and some desktop under it (a side bar's tall sample scrolls with the page)
fn band_height(s: &crate::config::Settings) -> i32 {
    if crate::bar::vert(s) {
        crate::panel_look::preview_height(s).max(240)
    } else {
        let (m, _, _) = crate::bar::geo(s, 600);
        (m + crate::bar::bar_h() + 30).max(92)
    }
}

/// вкладка «бар» → вид: форма бара, отступы, разделители, вид часов и процессора
/// раздел «дизайны»: режим бара («по умолчанию» — как задумано Neri; «свободно» — модули тянутся мышью куда угодно и запоминают место) и список
/// дизайнов: встроенные только читаются, свои можно изменить, из любого можно сделать копию, прежний вид возвращается кнопкой
fn tab_bar_designs(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let mut y = title(ui, b.x, b.y + 24, b.w, "режим бара");
    let half = (b.w - 12) / 2;
    ui.button(R::new(b.x, y, half, 30), "по умолчанию", "bar", if !s.bar_free { Tone::Primary } else { Tone::Plain }, !s.bar_free, true, Act::SCycle("bar_free_off"));
    ui.button(R::new(b.x + half + 12, y, half, 30), "свободно", "drag", if s.bar_free { Tone::Primary } else { Tone::Plain }, s.bar_free, true, Act::SCycle("bar_free_on"));
    y += 38;
    if s.bar_free {
        ui.button(R::new(b.x, y, half, 28), "расставить на баре", "drag", Tone::Primary, false, true, Act::SCycle("bar_free_edit"));
        ui.button(R::new(b.x + half + 12, y, half, 28), "сбросить положения", "reboot", Tone::Plain, false, !s.bar_dx.is_empty() || !s.bar_dy.is_empty(), Act::SCycle("bar_free_reset"));
        y += 36;
        y += ui.wrap(PX, R::new(b.x, y, b.w, 40), "у каждого модуля рамка: тяни за неё, где хочешь; Shift — без привязки к сетке. «По умолчанию» вернёт обычное место, положения запомнятся", t.text_faint, 2) + 6;
    } else {
        y += ui.wrap(PX, R::new(b.x, y, b.w, 40), "по умолчанию: бар Neri как задуман. «Свободно»: модули можно перетаскивать куда угодно прямо на баре", t.text_faint, 2) + 6;
    }
    y = title(ui, b.x, y, b.w, "дизайны");
    // имя дизайна: напиши и нажми Enter или кнопку; у своего дизайна «имя» кладёт его название сюда, и кнопка переименовывает
    let renaming = st.bar_ed.rename.is_some();
    let label = if renaming { "переименовать" } else { "сохранить этот бар как новый дизайн" };
    // ширина кнопки — по надписи (немецкая и французская длиннее русской), но не больше двух третей строки
    let btn_w = (ui.w(PX, crate::i18n::tr(label)) + 44).clamp(150, b.w * 2 / 3);
    ui.field(R::new(b.x, y, b.w - btn_w - 8, 28), &st.bar_name, "название дизайна", st.field_focus == Some("bar_name"), false, Act::SField("bar_name"));
    ui.button(R::new(b.right() - btn_w, y, btn_w, 28), label, if renaming { "gear" } else { "plus" }, Tone::Plain, false, true, Act::SBarSave);
    y += 36;
    if st.bar_ed.prev.is_some() {
        ui.button(R::new(b.x, y, b.w, 28), "вернуть прежний вид", "reboot", Tone::Plain, false, true, Act::SBarBack);
        y += 34;
    }
    // the library: a tile per design with the bar drawn by the real code, its name and a line about it; the one in use is lit, the pointer
    // lays a design on the live bar above for a moment, a click keeps it
    let all = crate::barlib::all_kept();
    let now = crate::barlib::snapshot(s);
    let cols = if b.w >= 520 { 3 } else { 2 };
    let (gap, th) = (12, 118);
    let base = crate::panel_look::set_hash(s);
    let tiles = all.len() + 1;
    for k in 0..tiles {
        let r = grid_tile(b, y, k, cols, th, gap);
        // tile 0 keeps the current bar as a new design; tile i + 1 is design i
        let Some(i) = k.checked_sub(1) else {
            let hov = tile_plate(ui, r, false);
            let pic = R::new(r.x + 8, r.y + 8, r.w - 16, 60);
            // an empty slot with a plus: the bar to keep is the one on the strip above
            ui.cv.pxbox(pic, &BoxStyle { notch: 2, ..BoxStyle::new(t.bg.alpha(0.35), crate::theme::CLEAR) });
            ui.cv.ants(pic, if hov { t.red } else { t.border.alpha(0.8) }, 2, 0);
            let c = if hov { t.text_hi } else { t.text };
            let ring = R::new(pic.x + pic.w / 2 - 15, pic.cy() - 15, 30, 30);
            ui.cv.pxbox(ring, &BoxStyle { notch: 32, ..BoxStyle::new(if hov { t.red.alpha(0.25) } else { t.surface_hi.alpha(0.5) }, if hov { t.red } else { t.border.alpha(0.8) }) });
            ui.cv.icon("plus", ring.x + 8, ring.y + 8, 2, c);
            let (l1, l2) = (ui.f.elide(crate::font::PXB, crate::i18n::tr("сохранить мой дизайн"), r.w - 20), ui.f.elide(PX, crate::i18n::tr("сохранить этот бар как новый дизайн"), r.w - 20));
            ui.cv.text_in(ui.f, crate::font::PXB, R::new(r.x + 10, r.y + 72, r.w - 20, 20), &l1, c);
            ui.text_in(PX, R::new(r.x + 10, r.y + 94, r.w - 20, 16), &l2, t.text_faint);
            ui.zone(r, Act::SBarSave, Cur::Pointer);
            continue;
        };
        let d = &all[i];
        let on = d.settings.iter().all(|(key, v)| now.get(key).is_none_or(|c| c == v));
        let hov = tile_plate(ui, r, on);
        let pic = R::new(r.x + 8, r.y + 8, r.w - 16, 60);
        if !offscreen(ui, r) {
            let salt = if d.builtin { design_salt(&d.id, None) } else { design_salt(&d.id, Some(&d.settings)) };
            if !crate::panel_look::preview_derived(ui, base, salt, pic, true, &|| tile_set(s, d)) {
                // not made yet (a few a frame, so scrolling stays smooth): the backdrop, and the next frame goes on
                ui.cv.fill(pic, t.surface_hi.alpha(0.4));
                ui.anim = true;
            }
        }
        ui.cv.pxbox(pic, &BoxStyle { notch: 2, ..BoxStyle::new(crate::theme::CLEAR, t.border.alpha(if on { 0.9 } else { 0.5 })) });
        let name = if d.builtin { crate::i18n::tr(&d.name).to_string() } else { d.name.clone() };
        let nm = ui.f.elide(crate::font::PXB, &name, r.w - 20);
        ui.cv.text_in(ui.f, crate::font::PXB, R::new(r.x + 10, r.y + 72, r.w - 20, 20), &nm, if on { t.red } else { t.text_hi });
        let tag = if d.builtin { String::new() } else { format!("{} · ", crate::i18n::tr("свой")) };
        let line = ui.f.elide(PX, &format!("{tag}{}", blurb(d)), r.w - 20);
        ui.text_in(PX, R::new(r.x + 10, r.y + 94, r.w - 20, 16), &line, if hov { t.text_dim } else { t.text_faint });
        ui.zone(r, Act::SBarDesign(i), Cur::Pointer);
        if hov {
            HOVER_DESIGN.with(|h| h.set(Some(i)));
            // small actions in the corner of the picture, over the tile's own zone: copy; for your own designs also update, rename, delete
            let mut bx = pic.right() - 4;
            let mut btn = |ui: &mut Ui, icon: &str, act: Act| {
                bx -= 22;
                let br = R::new(bx, pic.y + 4, 22, 22);
                ui.cv.pxbox(br, &BoxStyle { notch: 2, ..BoxStyle::new(t.bg.alpha(0.82), t.border.alpha(0.6)) });
                ui.ghost(br, icon, act);
                bx -= 3;
            };
            btn(ui, "plus", Act::SBarDup(i));
            if !d.builtin {
                btn(ui, "gear", Act::SBarUpdate(i));
                btn(ui, "menu", Act::SBarRename(i));
                btn(ui, "close", Act::SBarDel(i));
            }
        }
    }
    let _ = y + grid_h(tiles, cols, th, gap);
}

thread_local! {
    /// the design under the pointer on the designs page: the live bar above shows it for a moment
    static HOVER_DESIGN: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// a pointer for the pictures: the design `Some(i)` is shown as if the pointer were on its tile
pub fn shot_hover(i: Option<usize>) {
    FORCE_HOVER.store(i.unwrap_or(usize::MAX), std::sync::atomic::Ordering::Relaxed);
}

static FORCE_HOVER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

fn design_salt(id: &str, own: Option<&serde_json::Map<String, serde_json::Value>>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    if let Some(m) = own {
        format!("{m:?}").hash(&mut h);
    }
    h.finish()
}

/// the settings of a design tile: the design laid over the current settings (the bar's icon design and containers stay yours). The notch
/// shape is a surface of its own, so its tile shows the bar with the island inside instead
fn tile_set(s: &crate::config::Settings, d: &crate::barlib::BarDesign) -> crate::config::Settings {
    let mut n = s.clone();
    crate::barlib::apply(&mut n, d);
    tile_modules(&mut n, &d.id);
    n
}

/// the modules a design's tile shows: a handful at a readable size instead of all of them squeezed into a few pixels (the plate, the shape
/// and the gaps are what tell the designs apart on a 250 px tile). Designs of one family get their own set, so the tiles differ
fn tile_modules(n: &mut crate::config::Settings, id: &str) {
    let v = |a: &[&str]| a.iter().map(|m| m.to_string()).collect::<Vec<_>>();
    let set = match id {
        "skin-cosmos" => Some((v(&["launcher"]), v(&["clock"]), v(&["net", "vol", "bat"]))),
        "skin-zen" => Some((v(&["workspaces"]), v(&["clock"]), v(&["bat"]))),
        "skin-xianxia" => Some((v(&["launcher", "workspaces"]), v(&["clock"]), v(&["vol", "bat"]))),
        "skin-wabisabi" => Some((v(&[]), v(&["clock"]), v(&["net", "bat"]))),
        "skin-wasteland" => Some((v(&["launcher", "ram"]), v(&[]), v(&["bat"]))),
        "skin-terminal" => Some((v(&["cpu"]), v(&["clock"]), v(&["bat"]))),
        "skin-hud" => Some((v(&["launcher"]), v(&["clock"]), v(&["bat"]))),
        "panel" => Some((v(&["launcher", "workspaces"]), v(&["clock"]), v(&["net", "vol", "bat"]))),
        "float" => Some((v(&["launcher", "workspaces"]), v(&["clock"]), v(&["vol", "bat", "control"]))),
        "split" => Some((v(&["launcher", "workspaces"]), v(&["clock"]), v(&["net", "bat", "power"]))),
        "pills" => Some((v(&["launcher", "workspaces"]), v(&["clock"]), v(&["net", "vol", "bat"]))),
        "hug" => Some((v(&["launcher", "workspaces"]), v(&["clock"]), v(&["vol", "bat"]))),
        _ => None,
    };
    // a notch: the slab in the middle carries the modules, with one small group at each side when the bar has one
    if crate::bar::shape(n) == "notch" {
        n.bar_left.clear();
        n.bar_center.clear();
        n.bar_right.clear();
        n.bar_notch_mods = v(&["launcher", "notchdyn", "vol", "bat"]);
        return;
    }
    if n.bar_notch {
        n.bar_left = v(&["launcher"]);
        n.bar_center.clear();
        n.bar_right = v(&["vol", "bat"]);
        return;
    }
    if let Some((l, c, r)) = set {
        n.bar_left = l;
        n.bar_center = c;
        n.bar_right = r;
        return;
    }
    // any other design: what it has, thinned: no separators, no window list or mode label; at most 2 on the left (a system reading
    // instead of the second one when the design is about readings), 1 in the middle (the clock first), 3 on the right (battery, volume, net first)
    let plain = |l: &[String]| l.iter().filter(|m| !matches!(m.as_str(), "sep" | "spacer" | "tasks" | "mode" | "notchdyn" | "notch")).cloned().collect::<Vec<_>>();
    let sys = |m: &String| matches!(m.as_str(), "cpu" | "ram" | "temp" | "gpu" | "disk");
    let left = plain(&n.bar_left);
    let mut l: Vec<String> = left.iter().filter(|m| !sys(m)).take(1).cloned().collect();
    if let Some(m) = left.iter().find(|m| sys(m)) {
        l.push(m.clone());
    } else {
        let more: Vec<String> = left.iter().filter(|m| !l.contains(m)).take(1).cloned().collect();
        l.extend(more);
    }
    let center = plain(&n.bar_center);
    let c: Vec<String> = center.iter().find(|m| m.as_str() == "clock").or(center.first()).cloned().into_iter().collect();
    let right = plain(&n.bar_right);
    let rank = |m: &str| ["bat", "vol", "net", "control", "notif", "power"].iter().position(|x| *x == m).unwrap_or(9);
    let mut keep: Vec<&String> = right.iter().collect();
    keep.sort_by_key(|m| rank(m));
    keep.truncate(3);
    let r: Vec<String> = right.iter().filter(|m| keep.contains(m)).cloned().collect();
    n.bar_left = l;
    n.bar_center = c;
    n.bar_right = r;
}

/// one line about a design, made from what it sets: where the bar sits, how it is built, how many modules it carries
fn blurb(d: &crate::barlib::BarDesign) -> String {
    let get = |k: &str| d.settings.get(k);
    let flag = |k: &str| get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    let edge = get("barPos").and_then(|v| v.as_str()).unwrap_or("top");
    let edge = crate::widgets::name_of(crate::bar::EDGES, edge);
    let style = if flag("barPills") {
        "таблетки"
    } else if flag("barSplit") {
        "раздельный"
    } else if flag("barFloat") {
        "плавающий"
    } else {
        "панель"
    };
    let n: usize = ["barLeft", "barCenter", "barRight", "barNotchMods"].iter().map(|k| get(k).and_then(|v| v.as_array()).map_or(0, |a| a.iter().filter(|m| m.as_str() != Some("sep")).count())).sum();
    format!("{} · {} · {}: {n}", crate::i18n::tr(edge), crate::i18n::tr(style), crate::i18n::tr("модули"))
}

/// всё про выемку на своей странице: включить, что показывает и как себя ведёт, закрытый вид, цвета и плашка
fn tab_bar_notch(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let faint = ui.t.text_faint;
    let half = b.w;
    let right = b.x;
    let mut y = title(ui, b.x, b.y + 24, b.w, "выемка");
    let own = s.bar_shape == "notch";
    if own {
        ui.toggle(R::new(b.x, y - 7, half, 40), "по содержимому", "плашка по ширине модулей; выкл — шириной из «ширина, %»", s.bar_notch_fit, Act::SCycle("bar_notch_fit"));
    } else {
        ui.toggle(R::new(b.x, y - 7, half, 40), "выемка в баре", "свои модули по центру", s.bar_notch, Act::SCycle("bar_notch"));
    }
    y += 44;
    ui.toggle(R::new(right, y - 7, half, 40), "динамический остров", "музыка, события и карточка с вкладками", s.bar_notch_dynamic, Act::SCycle("bar_notch_dynamic"));
    y += 50;
    if !own && !s.bar_notch {
        ui.wrap(PX, R::new(b.x, y, b.w, 40), "выемка выключена: включи её здесь или выбери форму «выемка» на странице «вид»", faint, 2);
        return;
    }
    if s.bar_pos != "top" {
        ui.wrap(PX, R::new(b.x, y, b.w, 40), "выемка работает у бара сверху", faint, 2);
        y += 30;
    }
    y = title(ui, b.x, y, b.w, "поведение");
    let live = match s.bar_notch_show.as_str() {
        "clock" => "только часы",
        "music" => "только музыка",
        _ => "музыка или часы",
    };
    let open_name = if s.bar_notch_open == "click" { "по щелчку" } else { "при наведении" };
    let speed = match s.bar_notch_speed.as_str() {
        "off" => "без анимации",
        "fast" => "быстро",
        "slow" => "медленно",
        _ => "обычная",
    };
    opt_btn(ui, R::new(b.x, y, half, 26), "в выемке", live, Act::SCycle("bar_notch_show"));
    y += 34;
    opt_btn(ui, R::new(right, y, half, 26), "открывается", open_name, Act::SCycle("bar_notch_open"));
    y += 34;
    opt_btn(ui, R::new(b.x, y, half, 26), "анимация", speed, Act::SCycle("bar_notch_speed"));
    y += 40;
    if !own {
        y = title(ui, b.x, y, b.w, "закрытая выемка");
        let plate = match s.bar_notch_plate.as_str() {
            "always" => "всегда",
            "never" => "никогда",
            _ => "как у бара",
        };
        opt_btn(ui, R::new(b.x, y, half, 26), "плашка закрытой выемки", plate, Act::SCycle("bar_notch_plate"));
        y += 34;
        num_btn(ui, R::new(right, y, half, 26), "наименьшая ширина выемки", s.num("bar_notch_width"), "bar_notch_width");
        y += 34;
        num_btn(ui, R::new(b.x, y, half, 26), "поля выемки", s.num("bar_notch_pad"), "bar_notch_pad");
        y += 40;
    }
    y = title(ui, b.x, y, b.w, "плашка и цвета выемки");
    let color = match s.bar_notch_color.as_str() {
        "" => "как у бара",
        "dark" => "тёмная",
        c => crate::widgets::name_of(crate::widgets::COLORS, c),
    };
    let panel = if s.bar_notch_panel.is_empty() { "как у бара" } else { crate::widgets::name_of(crate::widgetpanel::STYLES, &s.bar_notch_panel) };
    let ink = if s.bar_notch_ink.is_empty() { "как у бара" } else { crate::widgets::name_of(crate::widgetkind::INK_VALUES, &s.bar_notch_ink) };
    let accent = if s.bar_notch_accent.is_empty() { "как у бара" } else { crate::widgets::name_of(crate::widgets::COLORS, &s.bar_notch_accent) };
    opt_btn(ui, R::new(b.x, y, half, 26), "стиль выемки", panel, Act::SCycle("bar_notch_panel"));
    y += 34;
    opt_btn(ui, R::new(right, y, half, 26), "заливка выемки", color, Act::SCycle("bar_notch_color"));
    y += 34;
    opt_btn(ui, R::new(b.x, y, half, 26), "текст выемки", ink, Act::SCycle("bar_notch_ink"));
    y += 34;
    opt_btn(ui, R::new(right, y, half, 26), "акцент выемки", accent, Act::SCycle("bar_notch_accent"));
    y += 34;
    let alpha = if s.bar_notch_alpha == 0.0 { crate::i18n::tr("как у бара").to_string() } else { format!("{:.0}%", s.bar_notch_alpha * 100.0) };
    let frac = if s.bar_notch_alpha == 0.0 { 0.0 } else { (s.bar_notch_alpha - 0.2) / 0.8 };
    ui.slider(R::new(b.x, y - 7, half, 40), "прозрачность выемки", frac, &alpha, 20, Act::SSlider("bar_notch_alpha", 0.0, 1.0, 20));
    y += 34;
    num_btn(ui, R::new(right, y, half, 26), "скругление выемки", s.num("bar_notch_radius"), "bar_notch_radius");
    y += 34;
    // one way back: every override of the notch's own look is dropped and the notch follows the bar again
    let own = !(s.bar_notch_color.is_empty() && s.bar_notch_panel.is_empty() && s.bar_notch_ink.is_empty() && s.bar_notch_accent.is_empty() && s.bar_notch_alpha == 0.0 && s.num("bar_notch_radius") == 9);
    ui.button(R::new(b.x, y, half, 26), "сбросить выемку к бару", "reset", Tone::Ghost, false, own, Act::SCycle("bar_notch_reset"));
    y += 44;
    ui.toggle(R::new(b.x, y - 7, half, 40), "размытие под выемкой", "если композитор его даёт", s.bar_notch_blur, Act::SCycle("bar_notch_blur"));
    y += 44;
    ui.toggle(R::new(right, y - 7, half, 40), "рамка выемки", "контур по краю", s.bar_notch_border, Act::SCycle("bar_notch_border"));
    y += 44;
    ui.toggle(R::new(b.x, y - 7, half, 40), "тень выемки", "мягкая тень под открытой карточкой", s.bar_notch_shadow, Act::SCycle("bar_notch_shadow"));
}

// ── the "look" page of the bar (Orbit anatomy): a pinned preview of the real bar on top, then cards: shape and size, icon design,
// containers and plates, modules, panels, control panel, advanced. Pickers are tiles (a drawing of the choice), numbers are rows ──

/// the plate of a picker tile: accent rim and tint when chosen, a lighter plate and rim under the pointer. True when hovered
fn tile_plate(ui: &mut Ui, r: R, on: bool) -> bool {
    let t = ui.t;
    let hov = ui.hover(r);
    let (fill, line) = if on {
        (t.red.alpha(0.16), t.red)
    } else if hov {
        (t.surface.alpha(0.85), t.red.alpha(0.6))
    } else {
        (t.surface.alpha(0.55), t.border.alpha(0.5))
    };
    ui.cv.pxbox(r, &BoxStyle { notch: 2, stroke: if on { 2 } else { 1 }, ..BoxStyle::new(fill, line) });
    hov
}

/// the caption under the picture of a tile
fn tile_label(ui: &mut Ui, r: R, text: &str, on: bool, hov: bool) {
    let t = ui.t;
    ui.text_center(PX, R::new(r.x + 2, r.bottom() - 22, r.w - 4, 18), text, if on { t.text_hi } else if hov { t.text } else { t.text_dim });
}

/// tile `i` of a grid of `cols` columns starting at (b.x, y)
fn grid_tile(b: R, y: i32, i: usize, cols: i32, th: i32, gap: i32) -> R {
    let tw = (b.w - (cols - 1) * gap) / cols;
    R::new(b.x + (i as i32 % cols) * (tw + gap), y + (i as i32 / cols) * (th + gap), tw, th)
}

fn grid_h(n: usize, cols: i32, th: i32, gap: i32) -> i32 {
    let rows = (n as i32 + cols - 1) / cols;
    rows * (th + gap) - gap
}

/// a small dim caption above a row of tiles; returns the y below it
fn sub_caption(ui: &mut Ui, b: R, y: i32, text: &str) -> i32 {
    let c = ui.t.text_dim;
    ui.text_in(PX, R::new(b.x, y, b.w, 18), text, c);
    y + 24
}

/// the band of the real bar: the bar drawn by the real code on a two-tone desktop, at least 104 px tall. In a horizontal bar it stays at the top of
/// the window while the page scrolls (the plate hides what passes under it); a side bar's tall sample scrolls with the page
fn preview_band(ui: &mut Ui, st: &State, b: R, flow_y: i32, vp: i32, ph: i32) {
    let t = ui.t;
    let pinned = !crate::bar::vert(&st.set);
    let top = if pinned { flow_y.max(vp + 4) } else { flow_y };
    let r = R::new(b.x, top, b.w, ph);
    if top > flow_y {
        // scrolled: an opaque strip of the window colour behind and around the band, a hairline below
        ui.cv.fill(R::new(b.x - 16, top - 16, b.w + 32, ph + 26), t.bg);
        ui.cv.fill(R::new(b.x - 16, top + ph + 10, b.w + 32, 1), t.border.alpha(0.6));
    }
    ui.cv.pxbox(R::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2), &BoxStyle { notch: 2, ..BoxStyle::new(t.surface, t.border.alpha(0.7)) });
    // a design under the pointer on the designs page is laid on the live bar while it is there
    let forced = FORCE_HOVER.load(std::sync::atomic::Ordering::Relaxed);
    let hovered = if st.bar_ed.designs { HOVER_DESIGN.with(|h| h.get()).or((forced != usize::MAX).then_some(forced)) } else { None };
    match hovered.and_then(|i| crate::barlib::all_kept().get(i).cloned()) {
        Some(d) => {
            let (base, salt) = (crate::panel_look::set_hash(&st.set), design_salt(&d.id, Some(&d.settings)));
            let _ = crate::panel_look::preview_derived(ui, base, salt ^ 1, r, false, &|| {
                let mut n = st.set.clone();
                crate::barlib::apply(&mut n, &d);
                n
            });
        }
        None => crate::panel_look::preview(ui, st, r),
    }
    if pinned && top > flow_y {
        ui.zone(R::new(b.x - 16, top - 16, b.w + 32, ph + 27), Act::Block, Cur::Default);
    }
}

fn tab_bar_look(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let mut y = b.y + 24;
    let faint = t.text_faint;
    let half = (b.w - 20) / 2;
    let col2 = b.x + half + 20;

    let tp = crate::prof::start();
    // ── shape and size: the screen map and the rows beside it, the three shapes as pictures ──
    y = title(ui, b.x, y, b.w, "форма и размер");
    let gap = 16;
    let mw = (b.w - gap) * 11 / 20;
    let mh = crate::screenmap::draw(ui, st, R::new(b.x + 4, y + 4, mw - 8, 196), crate::screenmap::Pick::Bar);
    let map_bottom = y + mh + 4 + ui.wrap(PX, R::new(b.x + 4, y + mh + 4, mw - 8, 40), "щёлкни край на схеме — бар переедет туда", faint, 2);
    let rx = b.x + mw + gap;
    let rw = b.right() - rx;
    let mut ry = y;
    let edge = crate::widgets::name_of(crate::bar::EDGES, &s.bar_pos);
    opt_btn(ui, R::new(rx, ry, rw, 26), "край экрана", edge, Act::SCycle("bar_pos"));
    ry += 36;
    // a split bar always floats and a side bar has no split: no switch that cannot be pressed to any purpose
    if crate::bar::split(s) {
        ui.text_in(PX, R::new(rx, ry, rw, 20), "плавает", faint);
        ui.text_in(PX, R::new(rx, ry + 20, rw, 16), "раздельный бар плавает всегда", faint);
    } else {
        ui.toggle(R::new(rx, ry - 7, rw, 40), "плавает", "отступ от краёв, тень", s.bar_float, Act::SBool("bar_float"));
    }
    ry += 44;
    if crate::bar::vert(s) {
        ui.text_in(PX, R::new(rx, ry, rw, 20), "раздельный", faint);
        ui.text_in(PX, R::new(rx, ry + 20, rw, 16), "только у бара сверху или снизу", faint);
    } else {
        ui.toggle(R::new(rx, ry - 7, rw, 40), "раздельный", "три отдельные плашки", s.bar_split, Act::SBool("bar_split"));
    }
    ry += 44;
    let len = if crate::bar::vert(s) { "высота, %" } else { "ширина, %" };
    num_btn(ui, R::new(rx, ry, rw, 26), len, s.num("bar_width_pc"), "bar_width_pc");
    ry += 34;
    num_btn(ui, R::new(rx, ry, rw, 26), "отступ от краёв", s.num("bar_margin"), "bar_margin");
    ry += 34;
    num_btn(ui, R::new(rx, ry, rw, 26), "толщина бара, px", s.num("bar_height"), "bar_height");
    ry += 34;
    let align = if s.bar_center_align != "after-left" { "по центру" } else if crate::bar::vert(s) { "под верхними" } else { "за левыми" };
    opt_btn(ui, R::new(rx, ry, rw, 26), "модули середины", align, Act::SCycle("bar_center_align"));
    ry += 34;
    if crate::bar::vert(s) {
        ry += ui.wrap(PX, R::new(rx, ry, rw, 40), "сбоку: левые модули сверху, правые снизу", faint, 2) + 4;
    }
    y = map_bottom.max(ry) + 12;
    // the shape: a tile each (a drawing of the bar on a desktop), the fourth cell says where shapes work
    y = sub_caption(ui, b, y, "форма бара");
    let shapes = [("", "обычная"), ("hug", "обнимающая"), ("notch", "выемка")];
    for (i, (id, name)) in shapes.iter().enumerate() {
        let r = grid_tile(b, y, i, 4, 76, 12);
        if offscreen(ui, r) {
            continue;
        }
        let on = s.bar_shape == *id || (id.is_empty() && !matches!(s.bar_shape.as_str(), "hug" | "notch"));
        let hov = tile_plate(ui, r, on);
        let desk = R::new(r.x + 14, r.y + 9, r.w - 28, 36);
        ui.cv.pxbox(desk, &BoxStyle { notch: 1, ..BoxStyle::new(t.bg, t.border.alpha(0.6)) });
        let ink = if on { t.red } else { t.text_dim };
        match *id {
            "hug" => {
                ui.cv.fill(R::new(desk.x + 1, desk.y + 1, desk.w - 2, 9), ink);
                ui.cv.fill(R::new(desk.x + 1, desk.y + 10, 3, 3), ink);
                ui.cv.fill(R::new(desk.right() - 4, desk.y + 10, 3, 3), ink);
            }
            "notch" => ui.cv.pxbox(R::new(desk.x + (desk.w - 56) / 2, desk.y + 1, 56, 13), &BoxStyle { notch: 2, ..BoxStyle::new(ink, crate::theme::CLEAR) }),
            _ => ui.cv.pxbox(R::new(desk.x + 8, desk.y + 6, desk.w - 16, 9), &BoxStyle { notch: 32, ..BoxStyle::new(ink, crate::theme::CLEAR) }),
        }
        tile_label(ui, r, name, on, hov);
        ui.zone(r, Act::SCycle(crate::modchip::key("bar_shape_pick:", id)), Cur::Pointer);
    }
    if s.bar_pos != "top" {
        let r = grid_tile(b, y, 3, 4, 76, 12);
        ui.wrap(PX, R::new(r.x + 4, r.y + 8, r.w - 4, 40), "формы работают у бара сверху", faint, 3);
    }
    y += 76 + 14;

    crate::prof::record("part:bl-shape", tp, 0);
    let tp = crate::prof::start();
    // ── icon design: a design for the whole bar, then the container (shape and fill) every icon sits in ──
    y = title(ui, b.x, y, b.w, "дизайн значков");
    y = icon_pickers(ui, st, b, y);

    crate::prof::record("part:bl-icons", tp, 0);
    let tp = crate::prof::start();
    // ── containers and plates: the plate of the bar, then the plate of every module ──
    y = title(ui, b.x, y, b.w, "контейнеры и плашки");
    y = sub_caption(ui, b, y, "плашка бара");
    y = bar_plate_pickers(ui, st, b, y);
    let px_or_style = |v: i32| if v < 0 { crate::i18n::tr("по стилю").to_string() } else { format!("{v} px") };
    ui.slider(R::new(b.x, y - 7, half, 40), "скругление", (s.bar_radius + 1) as f32 / 25.0, &px_or_style(s.bar_radius), 25, Act::SSlider("bar_radius", 0.0, 1.0, 25));
    ui.slider(R::new(col2, y - 7, half, 40), "рамка", (s.bar_border + 1) as f32 / 5.0, &px_or_style(s.bar_border), 5, Act::SSlider("bar_border", 0.0, 1.0, 5));
    y += 44;
    let alpha = if s.bar_alpha == 0.0 { crate::i18n::tr("по стилю").to_string() } else { format!("{:.0}%", s.bar_alpha * 100.0) };
    let frac = if s.bar_alpha == 0.0 { 0.0 } else { (s.bar_alpha - 0.2) / 0.8 };
    ui.slider(R::new(b.x, y - 7, half, 40), "прозрачность плашки", frac, &alpha, 20, Act::SSlider("bar_alpha", 0.0, 1.0, 20));
    if s.bar_split {
        ui.slider(R::new(col2, y - 7, half, 40), "просвет между плашками", (s.bar_split_gap - 2) as f32 / 30.0, &format!("{} px", s.bar_split_gap), 30, Act::SSlider("bar_split_gap", 0.0, 1.0, 30));
    }
    y += 44;
    crate::schema::slider(ui, st, R::new(b.x, y - 7, half, 40), "bar_shadow");
    crate::schema::slider(ui, st, R::new(col2, y - 7, half, 40), "bar_shadow_size");
    y += 44;
    crate::schema::slider(ui, st, R::new(b.x, y - 7, half, 40), "bar_shadow_dy");
    y += 48;
    // blur and highlight: each its own switch (niri's blur is on or off, its strength is one for the whole desktop)
    crate::schema::toggle(ui, st, R::new(b.x, y - 7, half, 40), "bar_blur", None);
    crate::schema::toggle(ui, st, R::new(col2, y - 7, half, 40), "bar_highlight", None);
    y += 44;
    y += ui.wrap(PX, R::new(b.x, y, b.w, 40), "размытие делает niri: здесь оно включается или нет, а силу он задаёт для всего стола", faint, 2) + 8;
    // the capsules of a split bar (BN1)
    if crate::bar::split(s) {
        crate::schema::toggle(ui, st, R::new(b.x, y - 7, half, 40), "bar_pills", None);
        if s.bar_pills {
            let unit = if s.bar_pill_unit == "module" { "каждый модуль" } else { "каждая группа" };
            opt_btn(ui, R::new(col2, y, half, 26), "капсула на", unit, Act::SCycle("bar_pill_unit"));
        }
        y += 48;
    }
    crate::prof::record("part:bl-barplate", tp, 0);
    let tp = crate::prof::start();
    y = sub_caption(ui, b, y, "плашки модулей бара");
    y = module_plate_pickers(ui, st, b, y);

    crate::prof::record("part:bl-modplates", tp, 0);
    let tp = crate::prof::start();
    // ── modules: text, colours and the look of each kind of module ──
    y = title(ui, b.x, y, b.w, "модули");
    let font_name = crate::widgets::name_of(crate::widgetkind::FONT_VALUES, &s.bar_font);
    let ink_name = crate::widgets::name_of(crate::widgetkind::INK_VALUES, &s.bar_ink);
    let acc_name = if s.bar_accent.is_empty() { "как в теме" } else { crate::widgets::name_of(crate::widgets::COLORS, &s.bar_accent) };
    let hw = (b.w - 20) / 2;
    let i = std::cell::Cell::new(0);
    let cell = |y: &mut i32| {
        let r = R::new(b.x + (i.get() % 2) * (hw + 20), *y, hw, 26);
        i.set(i.get() + 1);
        if i.get() % 2 == 0 {
            *y += 34;
        }
        r
    };
    // a new group of rows starts on a fresh line under its caption
    let group = |ui: &mut Ui, y: &mut i32, caption: &str| {
        if i.get() % 2 == 1 {
            *y += 34;
        }
        i.set(0);
        *y += 8;
        *y = sub_caption(ui, b, *y, caption);
    };
    y = sub_caption(ui, b, y, "текст и цвет");
    opt_btn(ui, cell(&mut y), "шрифт", font_name, Act::SCycle("bar_font"));
    opt_btn(ui, cell(&mut y), "цвет текста", ink_name, Act::SCycle("bar_ink"));
    opt_btn(ui, cell(&mut y), "цвет акцента", acc_name, Act::SCycle("bar_accent"));
    let style = match s.bar_sep.as_str() {
        "line" => "черта",
        "blocks" => "клетки",
        "gap" => "пусто",
        _ => "точки",
    };
    let color = match s.bar_sep_color.as_str() {
        "accent" => "акцент",
        "dim" => "тусклый",
        _ => "рамка",
    };
    let cpu = match s.cpu_style.as_str() {
        "graph" => "график",
        "number" => "число",
        _ => "шкала",
    };
    group(ui, &mut y, "отступы и разделители");
    opt_btn(ui, cell(&mut y), "разделитель", style, Act::SCycle("bar_sep"));
    opt_btn(ui, cell(&mut y), "цвет", color, Act::SCycle("bar_sep_color"));
    num_btn(ui, cell(&mut y), "ширина", s.num("bar_sep_w"), "bar_sep_w");
    num_btn(ui, cell(&mut y), "промежуток", s.num("bar_gap"), "bar_gap");
    let (pl, pr) = if crate::bar::vert(s) { ("край сверху", "край снизу") } else { ("край слева", "край справа") };
    num_btn(ui, cell(&mut y), pl, s.num("bar_pad_l"), "bar_pad_l");
    num_btn(ui, cell(&mut y), pr, s.num("bar_pad_r"), "bar_pad_r");
    num_btn(ui, cell(&mut y), "до окон", s.num("bar_mid"), "bar_mid");
    num_btn(ui, cell(&mut y), "зазор окон", s.num("bar_task_gap"), "bar_task_gap");
    num_btn(ui, cell(&mut y), "кнопка окна", s.num("task_width"), "task_width");
    group(ui, &mut y, "вид модулей");
    opt_btn(ui, cell(&mut y), "цп/память", cpu, Act::SCycle("cpu_style"));
    let ws = match s.bar_ws_style.as_str() {
        "dots" => "точки",
        "orbs" => "шарики",
        "numbers" => "цифры",
        "circles" => "кружки",
        _ => "клетки",
    };
    let hover = match s.bar_hover.as_str() {
        "soft" => "подсветка",
        "line" => "линия",
        "none" => "нет",
        _ => "как у модуля",
    };
    opt_btn(ui, cell(&mut y), "столы", ws, Act::SCycle("bar_ws_style"));
    opt_btn(ui, cell(&mut y), "наведение", hover, Act::SCycle("bar_hover"));
    opt_btn(ui, cell(&mut y), "трей", if s.tray_mode == "arrow" { "стрелкой" } else { "значки" }, Act::SCycle("tray_mode"));
    let bp = match s.bar_bat_pct.as_str() {
        "never" => "скрыт",
        "unplugged" => "от батареи",
        "low" => "когда мало",
        _ => "всегда",
    };
    opt_btn(ui, cell(&mut y), "процент батареи", bp, Act::SCycle("bar_bat_pct"));
    opt_btn(ui, cell(&mut y), "температура", if s.temp_style == "compact" { "коротко" } else { "как цп" }, Act::SCycle("temp_style"));
    let eq = if s.media_viz == "off" { "выкл" } else { crate::widgets::name_of(crate::widgets::STYLES, &s.media_viz) };
    opt_btn(ui, cell(&mut y), "эквалайзер", eq, Act::SCycle("media_viz"));
    opt_btn(ui, cell(&mut y), "всплывашка музыки", crate::widgets::name_of(crate::config::MEDIA_VIEWS, &s.media_view), Act::SCycle("media_view"));
    if i.get() % 2 == 1 {
        y += 34;
    }
    y += 8;
    y = sub_caption(ui, b, y, "переключатели");
    let toggles: [(&str, bool, &'static str); 9] = [
        ("трей клетками", s.tray_pixel, "tray_pixel"),
        ("прятать полную батарею", s.bat_hide_full, "bat_hide_full"),
        ("знак % у батареи", s.bar_bat_sign, "bar_bat_sign"),
        ("число громкости", s.bar_vol_pct, "bar_vol_pct"),
        ("цвет состояния у цифр батареи", s.bar_bat_pct_color, "bar_bat_pct_color"),
        ("кольца у значков", s.bar_ring, "bar_ring"),
        ("приватность: микрофон", s.privacy_mic, "privacy_mic"),
        ("камера", s.privacy_cam, "privacy_cam"),
        ("показ экрана", s.privacy_screen, "privacy_screen"),
    ];
    for (j, (label, on, k)) in toggles.into_iter().enumerate() {
        ui.toggle(R::new(b.x + (j as i32 % 2) * (hw + 20), y + (j as i32 / 2) * 34, hw, 26), label, "", on, Act::SBool(k));
    }
    y += 5 * 34 + 14;

    crate::prof::record("part:bl-modules", tp, 0);
    let tp = crate::prof::start();
    // ── panels and the dock: follow the bar or not ──
    y = title(ui, b.x, y, b.w, "всплывающие панели и док");
    ui.toggle(R::new(b.x, y - 7, b.w, 40), "как у бара", "панели и док в стиле бара", s.popup_follow_bar, Act::SCycle("popup_follow_bar"));
    y += 44;
    if s.popup_follow_bar {
        let alpha = if s.popup_alpha == 0.0 { crate::i18n::tr("как у бара").to_string() } else { format!("{:.0}%", s.popup_alpha * 100.0) };
        let frac = if s.popup_alpha == 0.0 { 0.0 } else { (s.popup_alpha - 0.2) / 0.8 };
        ui.slider(R::new(b.x, y - 7, b.w, 40), "прозрачность всплывающих", frac, &alpha, 20, Act::SSlider("popup_alpha", 0.0, 1.0, 20));
        y += 44;
        let like_bar = |v: i32| if v < 0 { crate::i18n::tr("как у бара").to_string() } else { format!("{v} px") };
        ui.slider(R::new(b.x, y - 7, half, 40), "скругление всплывающих", (s.popup_radius + 1) as f32 / 25.0, &like_bar(s.popup_radius), 25, Act::SSlider("popup_radius", 0.0, 1.0, 25));
        ui.slider(R::new(col2, y - 7, half, 40), "рамка всплывающих", (s.popup_border + 1) as f32 / 5.0, &like_bar(s.popup_border), 5, Act::SSlider("popup_border", 0.0, 1.0, 5));
        y += 44;
        crate::schema::slider(ui, st, R::new(b.x, y - 7, half, 40), "popup_shadow");
        crate::schema::toggle(ui, st, R::new(col2, y - 7, half, 40), "popup_blur", None);
        y += 44;
    }
    y += 6;

    // ── the control panel: which tiles are in its row, in the order they were switched on ──
    y = title(ui, b.x, y, b.w, "панель управления — ПКМ по пустому месту бара");
    let n = s.control_tiles.len();
    let cw3 = (b.w - 24) / 3;
    for (i, (k, label, _)) in crate::control::TILES.iter().enumerate() {
        let on = s.control_tiles.iter().any(|x| x == k);
        // the row is full: new ones do not switch on
        let can = on || n < crate::control::MAX;
        let r = R::new(b.x + (i as i32 % 3) * (cw3 + 12), y + (i as i32 / 3) * 34, cw3, 26);
        if can {
            ui.toggle(r, label, "", on, Act::SCtlTile(k));
        } else {
            ui.toggle(r, label, "", false, Act::Block);
        }
    }
    y += crate::control::TILES.len().div_ceil(3) as i32 * 34;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("в ряду до {} плиток", "up to {} tiles in the row", "até {} blocos na fileira", crate::control::MAX), faint);
    y += 34;

    crate::prof::record("part:bl-rest", tp, 0);
    // ── advanced: icon by icon, packs, a plate for one module ──
    y = title(ui, b.x, y, b.w, "дополнительно");
    let adv = adv_open();
    opt_btn(ui, R::new(b.x, y, b.w, 26), "дополнительно: значок за значком, наборы", if adv { "скрыть" } else { "показать" }, Act::SCycle("bar_adv"));
    y += 36;
    if adv {
        advanced(ui, st, b, y);
    }

}

/// icon designs (a tile each, with the bar's own glyphs drawn by the real code) and the container of an icon: shape and fill
fn icon_pickers(ui: &mut Ui, st: &State, b: R, mut y: i32) -> i32 {
    let t = ui.t;
    let s = &st.set;
    let ids: Vec<&str> = std::iter::once("").chain(crate::baricons::IDS).collect();
    let (cols, tgap, th) = (5, 8, 62);
    for (i, id) in ids.iter().enumerate() {
        let r = grid_tile(b, y, i, cols, th, tgap);
        if offscreen(ui, r) {
            continue;
        }
        let on = s.bar_icon_style == *id;
        let hov = tile_plate(ui, r, on);
        let pick = if id.is_empty() { crate::baricons::follow(s) } else { crate::baricons::Pick::from_id(id).unwrap_or(crate::baricons::Pick::Pixel) };
        {
            let _g = crate::baricons::enter(pick, s.light);
            let ink = if on || hov { t.text_hi } else { t.text };
            let step = 26;
            let x0 = r.x + neri_px::vicon::centre(r.w, step * 3 + 16);
            for (j, (n, lv)) in [("wifi", 0.66f32), ("speaker", 0.66), ("bt", 1.0), ("bell", 1.0)].iter().enumerate() {
                crate::iconmotion::draw(ui, n, R::new(x0 + j as i32 * step, r.y + 10, 14, 14), ink, neri_px::vicon::St { level: *lv, swing: 0.0 });
            }
        }
        tile_label(ui, r, if id.is_empty() { "как у панелей" } else { crate::baricons::label(id) }, on, hov);
        ui.zone(r, Act::SCycle(crate::baricons::pick_key(id)), Cur::Pointer);
    }
    y += grid_h(ids.len(), cols, th, tgap) + 16;
    // the container: one icon (the sound one) in each shape, then in each fill
    let shape_now = if crate::baricons::SHAPES.contains(&s.bar_icon_shape.as_str()) { s.bar_icon_shape.as_str() } else { "none" };
    let fill_now = if crate::baricons::FILLS.contains(&s.bar_icon_fill.as_str()) { s.bar_icon_fill.as_str() } else { "none" };
    let fill_i = crate::baricons::FILLS.iter().position(|f| *f == fill_now).unwrap_or(0);
    let shape_i = crate::baricons::SHAPES.iter().position(|f| *f == shape_now).unwrap_or(0).max(1);
    y = sub_caption(ui, b, y, "форма контейнера");
    for (i, id) in crate::baricons::SHAPES.iter().enumerate() {
        let r = grid_tile(b, y, i, 4, 58, 6);
        if offscreen(ui, r) {
            continue;
        }
        let on = shape_now == *id;
        let hov = tile_plate(ui, r, on);
        container_sample(ui, s, R::new(r.x, r.y + 4, r.w, 28), i, fill_i, "speaker", on || hov);
        tile_label(ui, r, crate::baricons::shape_label(id), on, hov);
        ui.zone(r, Act::SCycle(crate::modchip::key("bar_icon_shape:", id)), Cur::Pointer);
    }
    y += grid_h(crate::baricons::SHAPES.len(), 4, 58, 6) + 16;
    y = sub_caption(ui, b, y, "заливка контейнера");
    for (i, id) in crate::baricons::FILLS.iter().enumerate() {
        let r = grid_tile(b, y, i, crate::baricons::FILLS.len() as i32, 58, 8);
        if offscreen(ui, r) {
            continue;
        }
        let on = fill_now == *id;
        let hov = tile_plate(ui, r, on);
        container_sample(ui, s, R::new(r.x, r.y + 4, r.w, 28), shape_i, i, "speaker", on || hov);
        tile_label(ui, r, crate::baricons::fill_label(id), on, hov);
        ui.zone(r, Act::SCycle(crate::modchip::key("bar_icon_fill:", id)), Cur::Pointer);
    }
    y + 58 + 14
}

/// one glyph in a container (shape and fill indexes), in the bar's icon design, centred in `r`
fn container_sample(ui: &mut Ui, s: &crate::config::Settings, r: R, shape: usize, fill: usize, glyph: &str, hot: bool) {
    let t = ui.t;
    let pick = match crate::baricons::inherited(s) {
        crate::baricons::Pick::Design(d) if d.grows() => crate::baricons::Pick::Design(neri_px::vicon::Design::Line),
        p => p,
    };
    let _g = crate::baricons::enter_with(pick, s.light, (shape, fill), t.red);
    let ink = if hot { t.text_hi } else { t.text };
    crate::iconmotion::draw(ui, glyph, R::new(r.x + (r.w - 14) / 2, r.y + (r.h - 14) / 2, 14, 14), ink, neri_px::vicon::St { level: 0.66, swing: 0.0 });
}

/// the plate styles of the bar as tiles: a sample plate in each style (no blur, no shadow: a picker is a drawing, not a surface)
fn bar_plate_pickers(ui: &mut Ui, st: &State, b: R, mut y: i32) -> i32 {
    let t = ui.t;
    let s = &st.set;
    let ids: Vec<(&str, &str)> = std::iter::once(("", "классическая")).chain(crate::widgetpanel::STYLES.iter().copied()).collect();
    let cur = if crate::widgetpanel::valid_style(&s.bar_panel) { s.bar_panel.as_str() } else { "" };
    let (cols, th) = (ids.len() as i32, 64);
    for (i, (id, name)) in ids.iter().enumerate() {
        let r = grid_tile(b, y, i, cols, th, 6);
        if offscreen(ui, r) {
            continue;
        }
        let on = cur == *id;
        let hov = tile_plate(ui, r, on);
        // a wash behind the sample (like the preview's), so a clear or thin plate can be told from the tile
        ui.cv.fill(R::new(r.x + 3, r.y + 3, r.w - 6, 38), t.red.lerp(t.bg, 0.6));
        let sample = R::new(r.x + 10, r.y + 10, r.w - 20, 26);
        if id.is_empty() {
            ui.cv.pxbox(sample, &BoxStyle::new(t.glass_panel(), t.border));
        } else {
            let mut o = crate::widgetpanel::Opts::bar(s);
            o.shadow = 0;
            crate::widgetpanel::paint_opts_blur(ui, st, id, s.bar_alpha, o, sample, false);
        }
        tile_label(ui, r, name, on, hov);
        ui.zone(r, Act::SCycle(crate::modchip::key("bar_panel_pick:", id)), Cur::Pointer);
    }
    y += th + 16;
    y
}

/// the plate every module stands on: a tile per design (a sample module on it), then the spacing between modules
fn module_plate_pickers(ui: &mut Ui, st: &State, b: R, mut y: i32) -> i32 {
    let t = ui.t;
    let s = &st.set;
    let (cols, gap, th) = (5, 8, 62);
    for (i, id) in crate::modchip::IDS.iter().enumerate() {
        let r = grid_tile(b, y, i, cols, th, gap);
        if offscreen(ui, r) {
            continue;
        }
        let on = (s.bar_module_style.is_empty() && *id == "none") || s.bar_module_style == *id;
        let hov = tile_plate(ui, r, on);
        // the sample module: the sound glyph and a value, on the design (the tile's hover shows the hover state)
        let w = ui.w(PX, "63%") + 14 + 6 + 8;
        let chip = R::new(r.x + neri_px::vicon::centre(r.w, w), r.y + 7, w, 24);
        crate::modchip::draw(ui, st, id, chip, hov, false, (6500 + i as i32, r.x));
        crate::iconmotion::draw(ui, "speaker", R::new(chip.x + 4, chip.y + 5, 14, 14), if on || hov { t.text_hi } else { t.text }, neri_px::vicon::St { level: 0.66, swing: 0.0 });
        ui.text_in(PX, R::new(chip.x + 4 + 14 + 6, chip.y, w, chip.h), "63%", t.text);
        tile_label(ui, r, crate::modchip::label(id), on, hov);
        ui.zone(r, Act::SCycle(crate::modchip::key("bar_mod:", id)), Cur::Pointer);
    }
    y += grid_h(crate::modchip::IDS.len(), cols, th, gap) + 14;
    opt_btn(ui, R::new(b.x, y, b.w, 26), "расстояние между модулями", crate::modchip::density_label(&s.bar_density), Act::SCycle("bar_density"));
    y + 34
}

/// the advanced fold: a plate for one module, a container for one icon, packs, and the mixer icon by icon
fn advanced(ui: &mut Ui, st: &State, b: R, mut y: i32) -> i32 {
    let s = &st.set;
    y = sub_caption(ui, b, y, "своя плашка у отдельного модуля (клик — следующая):");
    let mut mods: Vec<&str> = crate::barmods::ids().filter(|m| !matches!(*m, "sep" | "tasks")).collect();
    crate::barmods::sort_by_name(&mut mods);
    let hw = (b.w - 20) / 2;
    for (i, m) in mods.iter().enumerate() {
        let r = R::new(b.x + (i as i32 % 2) * (hw + 20), y + (i as i32 / 2) * 34, hw, 26);
        if offscreen(ui, r) {
            continue;
        }
        let val = match s.bar_module_styles.get(*m) {
            Some(id) => crate::modchip::label(id),
            None => "как у бара",
        };
        opt_btn(ui, r, crate::barmods::name(m), val, Act::SCycle(crate::modchip::key("bar_mod_of:", m)));
    }
    y += ((mods.len() as i32 + 1) / 2) * 34 + 14;
    y = icon_container_rows(ui, st, b, y);
    y = icon_packs(ui, st, b, y);
    y
}

/// the container of each icon: a row per icon with every shape, then every fill (the first cell follows the bar)
fn icon_container_rows(ui: &mut Ui, st: &State, b: R, mut y: i32) -> i32 {
    let t = ui.t;
    let s = &st.set;
    let shape_now = if crate::baricons::SHAPES.contains(&s.bar_icon_shape.as_str()) { s.bar_icon_shape.as_str() } else { "none" };
    let fill_now = if crate::baricons::FILLS.contains(&s.bar_icon_fill.as_str()) { s.bar_icon_fill.as_str() } else { "none" };
    let fill_i = crate::baricons::FILLS.iter().position(|f| *f == fill_now).unwrap_or(0);
    y = sub_caption(ui, b, y, "контейнер у каждого значка (первая клетка — как у бара)");
    let label_w = 170;
    let cells = crate::baricons::SHAPES.len() as i32 + 1;
    let cw = ((b.w - label_w) / cells).clamp(30, 52);
    for mod_id in crate::baricons::MODULES {
        if offscreen(ui, R::new(b.x, y, b.w, 34)) {
            y += 34;
            continue;
        }
        ui.text_in(PX, R::new(b.x, y, label_w - 6, 34), crate::barmods::name(mod_id), t.text);
        let own = s.bar_icon_shapes.get(mod_id).map(String::as_str).unwrap_or("");
        for (j, id) in std::iter::once("").chain(crate::baricons::SHAPES).enumerate() {
            let r = R::new(b.x + label_w + j as i32 * cw, y, cw - 2, 32);
            let on = own == id;
            let hov = tile_plate(ui, r, on);
            let shape = if id.is_empty() { crate::baricons::SHAPES.iter().position(|f| *f == shape_now).unwrap_or(0) } else { crate::baricons::SHAPES.iter().position(|f| *f == id).unwrap_or(0) };
            container_sample(ui, s, r, shape, fill_i, crate::baricons::glyph_of(mod_id), on || hov);
            ui.zone(r, Act::SCycle(crate::modchip::key("bar_icon_shapepick:", &format!("{mod_id}:{id}"))), Cur::Pointer);
        }
        y += 34;
    }
    y += 8;
    y = sub_caption(ui, b, y, "рамка у каждого значка (первая клетка — как у бара)");
    let fcells = crate::baricons::FILLS.len() as i32 + 1;
    let fcw = ((b.w - label_w) / fcells).clamp(30, 52);
    for mod_id in crate::baricons::MODULES {
        if offscreen(ui, R::new(b.x, y, b.w, 34)) {
            y += 34;
            continue;
        }
        ui.text_in(PX, R::new(b.x, y, label_w - 6, 34), crate::barmods::name(mod_id), t.text);
        let own = s.bar_icon_fills.get(mod_id).map(String::as_str).unwrap_or("");
        for (j, id) in std::iter::once("").chain(crate::baricons::FILLS).enumerate() {
            let r = R::new(b.x + label_w + j as i32 * fcw, y, fcw - 2, 32);
            let on = own == id;
            let hov = tile_plate(ui, r, on);
            let fi = if id.is_empty() { fill_i } else { crate::baricons::FILLS.iter().position(|f| *f == id).unwrap_or(0) };
            let sh = crate::baricons::SHAPES.iter().position(|f| *f == crate::baricons::shape_of(s, mod_id)).unwrap_or(0).max(1);
            container_sample(ui, s, r, sh, fi, crate::baricons::glyph_of(mod_id), on || hov);
            ui.zone(r, Act::SCycle(crate::modchip::key("bar_icon_fillpick:", &format!("{mod_id}:{id}"))), Cur::Pointer);
        }
        y += 34;
    }
    y + 14
}

impl App {
    /// тащим фишку модуля: место считаем по рядам последнего кадра
    pub fn bar_drag(&mut self, a: &Act, zone: R, press: (f64, f64), x: f64, y: f64) {
        let (x, y) = (x as i32, y as i32);
        if self.st.bar_ed.drag.is_none() {
            let (from, name) = match a {
                Act::SModDrag(si, i) => {
                    let l = [&self.st.set.bar_left, &self.st.set.bar_center, &self.st.set.bar_right, &self.st.set.bar_notch_mods][*si];
                    let Some(m) = l.get(*i) else { return };
                    (Some((*si, *i)), m.clone())
                }
                Act::SModNew(id) => (None, id.to_string()),
                _ => return,
            };
            let off = (press.0 as i32 - zone.x, press.1 as i32 - zone.y);
            self.st.bar_ed.drag = Some(BDrag { from, name, x, y, off, target: None, at: std::time::Instant::now() });
        }
        let areas = self.st.bar_ed.areas.get();
        let side = areas.iter().position(|r| R::new(r.x - 8, r.y - 8, r.w + 16, r.h + 16).contains(x as f64, y as f64));
        let target = side.map(|si| {
            let n = self.st.bar_ed.rects.borrow().iter().filter(|(s, _, r)| *s == si && (r.bottom() <= y || (r.y <= y + 2 && r.x + r.w / 2 < x))).count();
            (si, n)
        });
        let Some(d) = self.st.bar_ed.drag.as_mut() else { return };
        (d.x, d.y) = (x, y);
        if d.target != target {
            d.target = target;
            d.at = std::time::Instant::now();
        }
        self.dirty(&SKind::Modal);
    }

    /// отпустили: переставить (мимо рядов — фишка возвращается на место)
    pub fn bar_drop(&mut self) {
        let Some(d) = self.st.bar_ed.drag.take() else { return };
        if let Some((ts, ti)) = d.target {
            let s = &mut self.st.set;
            if let Some((fs, fi)) = d.from {
                let l = s.side_mut(fs);
                if fi < l.len() {
                    l.remove(fi);
                }
            }
            let l = s.side_mut(ts);
            let ti = ti.min(l.len());
            l.insert(ti, d.name);
            self.settings_changed();
        }
        self.dirty(&SKind::Modal);
    }
}

/// the packs (your bar drawn whole in each), the mixer icon by icon, your own packs and the icon style of everything else
fn icon_packs(ui: &mut Ui, st: &State, b: R, mut y: i32) -> i32 {
    let t = ui.t;
    let s = &st.set;
    // a row per pack: your own bar drawn whole in that pack (the same code as the real bar); click one to take it for the whole bar
    let ids: Vec<&str> = std::iter::once("").chain(crate::baricons::IDS).collect();
    let rh = 54;
    for id in ids.iter() {
        if offscreen(ui, R::new(b.x, y, b.w, rh)) {
            y += rh + 6;
            continue;
        }
        let r = R::new(b.x, y, b.w, rh);
        let on = s.bar_icon_style == *id;
        let hov = ui.hover(r);
        ui.cv.pxbox(r, &BoxStyle::new(if on { t.surface_hi } else { t.surface }, if on { t.red } else if hov { t.text_faint } else { t.border }));
        let name = if id.is_empty() { "как у панелей" } else { crate::baricons::label(id) };
        ui.text_in(PX, R::new(r.x + 10, r.y, 150, rh), name, if on { t.text_hi } else { t.text });
        let mut set = s.clone();
        set.bar_icon_style = id.to_string();
        set.bar_icon_styles.clear();
        set.bar_width_pc = 100;
        crate::panel_look::preview_set(ui, &set, R::new(r.x + 166, r.y + 3, r.w - 170, rh - 6));
        ui.zone(r, Act::SCycle(crate::baricons::pick_key(id)), Cur::Pointer);
        y += rh + 6;
    }
    y += 4;

    // icon by icon: every icon of the bar with a preview of it in every pack; click the one you want (the first cell follows the bar)
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "значок за значком", t.text_dim);
    y += 24;
    // the result of the mix on your own bar
    crate::panel_look::preview(ui, st, R::new(b.x, y, b.w, 50));
    y += 58;
    let label_w = 170;
    let cells = crate::baricons::IDS.len() as i32 + 1;
    let cw = ((b.w - label_w) / cells).clamp(26, 44);
    let row_h = 30;
    for m in crate::baricons::MODULES {
        if offscreen(ui, R::new(b.x, y, b.w, row_h)) {
            y += row_h;
            continue;
        }
        ui.text_in(PX, R::new(b.x, y, label_w - 6, row_h), crate::barmods::name(m), t.text);
        let own = s.bar_icon_styles.get(m).map(String::as_str).unwrap_or("");
        for (j, id) in std::iter::once("").chain(crate::baricons::IDS).enumerate() {
            let r = R::new(b.x + label_w + j as i32 * cw, y, cw - 2, row_h - 2);
            let on = own == id;
            let hov = ui.hover(r);
            ui.cv.pxbox(r, &BoxStyle::new(if on { t.surface_hi } else { t.surface }, if on { t.red } else if hov { t.text_faint } else { t.border }));
            let pick = if id.is_empty() { crate::baricons::inherited(s) } else { crate::baricons::Pick::from_id(id).unwrap_or(crate::baricons::Pick::Pixel) };
            {
                let _g = crate::baricons::enter(pick, s.light);
                let lv = if m == "vol" || m == "net" { 0.66 } else { 1.0 };
                crate::iconmotion::draw(ui, crate::baricons::glyph_of(m), R::new(r.x + (r.w - 14) / 2, r.y + (r.h - 14) / 2, 14, 14), if on || hov { t.text_hi } else { t.text }, neri_px::vicon::St { level: lv, swing: 0.0 });
            }
            ui.zone(r, Act::SCycle(crate::modchip::key("bar_icon_pick:", &format!("{m}:{id}"))), Cur::Pointer);
        }
        y += row_h;
    }
    y += 6;
    // my pack: the mix above, saved under a name, kept as a file that can be sent to a friend
    let half = (b.w - 12) / 2;
    ui.button(R::new(b.x, y, half, 28), "сохранить как мой набор", "plus", Tone::Primary, false, true, Act::SCycle("icon_pack_save"));
    ui.button(R::new(b.x + half + 12, y, half, 28), "сбросить все значки", "reboot", Tone::Plain, false, !s.bar_icon_styles.is_empty() || !s.bar_icon_style.is_empty(), Act::SCycle("bar_icon_reset"));
    y += 34;
    for p in crate::iconpack::list_in(&crate::iconpack::dir()) {
        let row = R::new(b.x, y, b.w, 28);
        ui.cv.fill(row, t.surface.alpha(0.5));
        let mut bx = row.right() - 4;
        bx -= 24;
        ui.button(R::new(bx, y + 2, 24, 24), "", "close", Tone::Ghost, false, true, Act::SCycle(crate::modchip::key("icon_pack_del:", &p.name)));
        bx -= 100;
        ui.button(R::new(bx, y + 2, 96, 24), "применить", "check", Tone::Plain, false, true, Act::SCycle(crate::modchip::key("icon_pack_apply:", &p.name)));
        ui.text_in(PX, R::new(row.x + 8, y, bx - row.x - 12, 28), &p.name, t.text);
        y += 30;
    }
    ui.wrap(PX, R::new(b.x, y, b.w, 40), "наборы — файлы в ~/.config/neri/iconpacks: отправь файл другу или положи чужой в эту папку, и он появится здесь", t.text_faint, 2);
    y += 46;
    let istyle = match s.icon_style.as_str() {
        "line" | "normal" => "линейные",
        "pixel" => "пиксельные",
        _ => "по стилю",
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "значки панелей и всего остального", istyle, Act::SCycle("icon_style"));
    y + 38
}

/// a row that is wholly outside what the window shows (a long page scrolled): its drawing is skipped, the layout goes on
fn offscreen(ui: &Ui, r: R) -> bool {
    let c = ui.cv.clip_rect();
    let k = ui.cv.s.max(1.0);
    let (top, bottom) = (((r.y + ui.cv.oy) as f32 * k) as i32, ((r.bottom() + ui.cv.oy) as f32 * k) as i32);
    bottom < c.y - 4 || top > c.bottom() + 4
}

static ADV: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// the "advanced" fold of the bar look page (icon by icon, packs, a plate for one module): closed on every start
pub fn adv_open() -> bool {
    ADV.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn toggle_adv() {
    ADV.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
}
