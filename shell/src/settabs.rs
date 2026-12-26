// Настройки: рисование простых вкладок (цвет, виджеты, вид, система, док, окна, скриншоты,
// о программе). Вкладки побольше — в своих файлах (bartab, fonttab, games, keys, displays,
// agents, updtab, wall); клики всех вкладок — setclick.rs.

use crate::app::State;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, C, R};
use crate::settings::{num_btn, opt_btn, title};
use crate::theme::{PRESETS, WHITE};
use crate::ui::{Act, Cur, Tone, Ui};
use crate::widgetpanel;
use crate::widgets::{self, name_of, SOURCES};

pub(crate) fn tab_color(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    // три раздела: палитра, свои темы (#8), программы в цветах палитры (#17)
    // кнопки разделов справа налево, каждая по своей надписи (по-английски она короче)
    let mut x = b.right();
    let mut b = b;
    let flat = crate::settings::flat();
    if flat {
        // Orbit: the four sub-pages are a row of pills of their own over the cards
        let mut px = b.x;
        for (i, (name, act)) in [("палитра", "color_page_pal"), ("темы", "color_page_themes"), ("программы", "color_page_apps"), ("студия", "color_page_studio")].into_iter().enumerate() {
            let label = crate::setchrome::cap((ui.tr)(name));
            let bw = ui.w(PX, name) + 28;
            let r = R::new(px, b.y, bw, 28);
            crate::setchrome::pill(ui, r, &label, st.color_page == i as u8);
            if st.color_page != i as u8 {
                ui.zone(r, Act::SCycle(act), Cur::Pointer);
            }
            px += bw + 6;
        }
        b = R::new(b.x, b.y + 40, b.w, b.h - 40);
        x = b.x - 6;
    }
    // the studio (page 3) is first from the left, the others keep their numbers
    if !flat {
        for (i, (name, icon, act)) in [("палитра", "", "color_page_pal"), ("темы", "", "color_page_themes"), ("программы", "", "color_page_apps"), ("студия", "", "color_page_studio")].into_iter().enumerate().rev() {
            let bw = ui.w(PX, name) + 14;
            x -= bw;
            ui.button(R::new(x, b.y - 3, bw, 22), name, icon, Tone::Ghost, st.color_page == i as u8, true, Act::SCycle(act));
            x -= 2;
        }
    }
    let tw = if flat { b.w } else { x - b.x - 6 };
    match st.color_page {
        1 => return crate::themetab::tab(ui, st, b, tw),
        2 => return app_themes(ui, st, b, tw),
        3 => return crate::studio::tab(ui, st, b, tw),
        _ => {}
    }
    let mut y = title(ui, b.x, b.y, tw, "палитра — красит весь райс");
    if crate::settings::flat() {
        // preview tiles: every palette as a small window in its own colours, four to a row
        let (cols, gap) = (4, 12);
        let cw = (b.w - (cols - 1) * gap) / cols;
        for (i, p) in PRESETS.iter().enumerate() {
            let r = R::new(b.x + (i as i32 % cols) * (cw + gap), y + (i as i32 / cols) * (crate::setcard::TILE_H + gap), cw, crate::setcard::TILE_H);
            let sel = s.accent.is_empty() && s.palette == p.id;
            let name = crate::setchrome::cap((ui.tr)(p.name));
            crate::setcard::theme_tile(ui, r, p.accent, false, &name, sel);
            ui.zone(r, Act::SPreset(i), Cur::Pointer);
        }
        y += ((PRESETS.len() as i32 + cols - 1) / cols) * (crate::setcard::TILE_H + gap) + 4;
    } else {
        let cw = (b.w - 6 * 8) / 7;
        for (i, p) in PRESETS.iter().enumerate() {
            let r = R::new(b.x + i as i32 * (cw + 8), y, cw, 64);
            let sel = s.accent.is_empty() && s.palette == p.id;
            let hov = ui.hover(r);
            ui.cv.pxbox(r, &BoxStyle::new(if sel { t.selection } else { t.surface }, if sel { t.ember } else if hov { t.red } else { t.border }).bevel(true).shadow(2));
            let sw = R::new(r.x + 8, r.y + 8, r.w - 16, 26);
            let c = C(0xff000000 | p.accent);
            ui.cv.pxbox(sw, &BoxStyle::new(c, c.lerp(WHITE, 0.3)).bevel(true));
            ui.text_center(PX, R::new(r.x, r.y + 38, r.w, 22), p.name, if sel { t.text_hi } else { t.text_dim });
            ui.zone(r, Act::SPreset(i), Cur::Pointer);
        }
        y += 76;

    }
    // палитра из обоев (#26): акцент из картинки, от него фон, панели, рамки и 16 цветов терминала;
    // та же галочка, что во вкладке «обои», пресет её снимает
    let ph = if s.wall_skwd && s.wall_skwd_colors { "палитру ведёт skwd-wall" } else { "акцент из картинки, с новыми обоями — заново" };
    ui.toggle(R::new(b.x, y, b.w, 40), "палитра из обоев", ph, s.wall_accent, Act::SWall("accent"));
    y += 50;
    // схема (#31): какой тон картинки брать и насколько его довести
    if s.wall_accent && !(s.wall_skwd && s.wall_skwd_colors) {
        let used = crate::schemeprev::tiles(ui, st, R::new(b.x, y, b.w, 0), y);
        if used > 0 {
            y += used;
        } else {
            let name = crate::wall::SCHEMES.iter().find(|x| x.0 == s.wall_scheme).map_or("тональная", |x| x.1);
            opt_btn(ui, R::new(b.x, y, b.w, 26), "схема палитры из обоев", name, Act::SWall("scheme"));
            y += 34;
        }
    }
    y = title(ui, b.x, y, b.w, "свой цвет");
    // the colour picker opens under this row (colourset.rs); the old hex field lives inside it
    y += crate::colourset::row(ui, st, R::new(b.x, y, b.w, 32), "акцент", "accent", false);
    ui.text_in(PX, R::new(b.x, y, b.w, 18), if s.wall_accent { "сейчас: из обоев" } else if s.accent.is_empty() { "сейчас: пресет" } else { "сейчас: свой" }, t.text_faint);
    y += 26;
    // #33: при палитре из обоев свой цвет без этой строки казался бы пропавшим
    if s.wall_accent {
        ui.text_in(PX, R::new(b.x, y, b.w, 18), "свой цвет или пресет снимут палитру из обоев", t.text_faint);
        y += 22;
    }
    y += 10;
    y = title(ui, b.x, y, b.w, "оттенки");
    // по два ползунка в ряд: цвет фона слева, прозрачность справа
    let hw = (b.w - 24) / 2;
    let (lx, rx) = (b.x, b.x + hw + 24);
    let pct = |v: f32| format!("{:.0}%", v * 100.0);
    ui.slider(R::new(lx, y, hw, 40), "насыщенность фона", s.tint / 2.0, &format!("{:.1}", s.tint), 12, Act::SSlider("tint", 0.0, 2.0, 20));
    ui.slider(R::new(rx, y, hw, 40), "плотность панелей", (s.glass - 0.15) / 0.85, &pct(s.glass), 12, Act::SSlider("glass", 0.15, 1.0, 17));
    y += 50;
    ui.slider(R::new(lx, y, hw, 40), "яркость панелей", s.lift, &pct(s.lift), 12, Act::SSlider("lift", 0.0, 1.0, 20));
    ui.slider(R::new(rx, y, hw, 40), "карточки и графики", (s.inner - 0.2) / 0.8, &pct(s.inner), 12, Act::SSlider("inner", 0.2, 1.0, 16));
    y += 50;
    ui.slider(R::new(lx, y, hw, 40), "затемнение под меню", s.dim / 0.8, &pct(s.dim), 12, Act::SSlider("dim", 0.0, 0.8, 16));
    // тема: тёмная или светлая — та же палитра, весь райс вместе с шеллом
    ui.text_in(PX, R::new(rx, y, hw, 20), "тема", t.text);
    let bw = (hw - 8) / 2;
    ui.button(R::new(rx, y + 20, bw, 24), "тёмная", "moon", Tone::Plain, !s.light, true, Act::SCycle("theme_dark"));
    ui.button(R::new(rx + bw + 8, y + 20, bw, 24), "светлая", "sun", Tone::Plain, s.light, true, Act::SCycle("theme_light"));
    y += 54;
    let wa = if s.window_alpha == 0.0 { crate::i18n::tr("как у панелей").to_string() } else { pct(s.window_alpha) };
    let wf = if s.window_alpha == 0.0 { 0.0 } else { (s.window_alpha - 0.2) / 0.8 };
    ui.slider(R::new(lx, y, hw, 40), "прозрачность лаунчера", wf, &wa, 16, Act::SSlider("window_alpha", 0.0, 1.0, 16));
    ui.text_in(PX, R::new(rx, y + 12, hw, 18), "и шпаргалки, и меню питания", t.text_faint);
    y += 50;
    // K-12: the guard is the owner's to switch: on, text on a see-through panel gets a backing and quiet text keeps its contrast, at any opacity; off, neither
    ui.toggle(R::new(lx, y, b.w, 40), "защита читаемости", "текст читаем при любой прозрачности; выкл — без подложки", s.readability_guard, Act::SBool("readability_guard"));
    y += 50;
    // образец
    let r = R::new(b.x, y, b.w, (b.bottom() - y).min(70));
    if r.h > 30 {
        ui.cv.pxbox(r, &BoxStyle::new(t.glass_panel(), t.border));
        let mut x = r.x + 10;
        for c in [t.bg, t.panel, t.surface, t.surface_hi, t.border, t.dim, t.blood, t.red, t.glow, t.ember, t.text_dim, t.text] {
            ui.cv.pxbox(R::new(x, r.y + 10, 26, r.h - 20), &BoxStyle::new(c, t.border));
            x += 32;
        }
    }
}

/// чужие программы в цветах палитры (themeApps, #17): каждую можно выключить — тогда neri её не трогает
/// (у kitty уходит наша строка include); шелл, экран входа, рамки niri и свои шаблоны — всегда
fn app_themes(ui: &mut Ui, st: &State, b: R, tw: i32) {
    let t = ui.t;
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, tw, "программы в цветах палитры");
    for (i, (id, name, hint)) in crate::config::THEME_APPS.iter().enumerate() {
        let on = s.theme_apps.iter().any(|a| a == id);
        let x = if i % 2 == 0 { b.x } else { b.x + half + 20 };
        ui.toggle(R::new(x, y, half, 40), name, hint, on, Act::SThemeApp(id));
        if i % 2 == 1 {
            y += 46;
        }
    }
    if crate::config::THEME_APPS.len() % 2 == 1 {
        y += 46;
    }
    // #31: Nautilus и другие приложения libadwaita — в своём виде, остальной GTK — в палитре
    if s.theme_apps.iter().any(|a| a == "gtk") {
        ui.toggle(R::new(b.x, y, b.w, 40), "GTK 4 тоже", "libadwaita: Nautilus, приложения GNOME; выкл — их собственный вид", s.theme_gtk4, Act::SBool("theme_gtk4"));
        y += 46;
    }
    ui.wrap(PX, R::new(b.x, y, b.w, 40), "выключенную программу Neri не трогает; всегда в палитре: шелл, экран входа, рамки niri, свои шаблоны. Курсор — окна → курсор", t.text_faint, 2);
    y += 48;
    y = title(ui, b.x, y, b.w, "GTK и Qt — записать сейчас");
    // GTK, libadwaita, Qt 5/6, KDE: only on this button, with the old files kept
    ui.button(R::new(b.x, y, 220, 28), "записать в GTK и Qt", "check", Tone::Plain, false, true, Act::SCycle("toolkit_apply"));
    ui.button(R::new(b.x + 230, y, 220, 28), "вернуть как было", "reboot", Tone::Plain, false, true, Act::SCycle("toolkit_restore"));
    y += 34;
    let tk = if st.toolkit_note.is_empty() { "по кнопке: цвета палитры (светлая или тёмная, акцент) в GTK 3/4, libadwaita, Qt 5/6 и KDE; прежние файлы сохраняются, «вернуть как было» их возвращает" } else { st.toolkit_note.as_str() };
    ui.wrap(PX, R::new(b.x, y, b.w, 40), tk, t.text_faint, 2);
    y += 56;
    // свой конфиг fastfetch, своя палитра starship (#27): neri их не перезаписывает и говорит об этом
    for n in crate::restyle::app_notes(&st.restyle) {
        ui.wrap(PX, R::new(b.x, y, b.w, 40), &n, t.text_dim, 2);
        y += 40;
    }
    y += 6;
    y = title(ui, b.x, y, b.w, "свои шаблоны");
    let help = "файл в ~/.config/neri/templates — конфиг программы, где цвета записаны как {{accent}}, {{bg}}, {{text}}, {{color1}}… (.strip — без #, .rgb — r, g, b). Строка «neri-output: ~/путь» — куда писать, «neri-reload: USR1 программа» — кому сказать перечитать. Изменённый руками файл не перезаписывается, шаблон с неизвестным цветом не пишется; правка в папке шаблонов применяется сама.";
    ui.wrap(PX, R::new(b.x, y, b.w, 120), help, t.text_dim, 6);
    y += 124;
    ui.button(R::new(b.x, y, 220, 28), "папка шаблонов", "folder", Tone::Plain, false, true, Act::SCycle("templates_open"));
    ui.button(R::new(b.x + 230, y, 220, 28), "перекрасить сейчас", "reboot", Tone::Plain, false, true, Act::SCycle("theme_rerun"));
    y += 40;
    // что вышло у каждого шаблона в последний раз (restyle.json)
    y = crate::restyle::draw(ui, st, b, y);
    // готовые шаблоны (#31): вшиты в шелл, «добавить» кладёт копию к своим
    y = title(ui, b.x, y + 6, b.w, "готовые шаблоны");
    ui.wrap(PX, R::new(b.x, y, b.w, 40), "для программ, которых Neri не знает: копия ляжет к твоим шаблонам, а программе нужна одна строка справа", t.text_dim, 2);
    y += 44;
    for (i, (file, name, hint, _)) in crate::catalog::ALL.iter().enumerate() {
        let have = st.restyle.tpls.iter().any(|tp| tp.file == *file);
        ui.cv.text_in(ui.f, PX, R::new(b.x, y, 110, 30), name, if have { t.text_dim } else { t.text });
        ui.cv.text_in(ui.f, PX, R::new(b.x + 116, y, b.w - 116 - 140, 30), hint, t.text_faint);
        ui.button(R::new(b.right() - 130, y + 2, 130, 26), if have { "добавлен" } else { "добавить" }, if have { "check" } else { "plus" }, Tone::Plain, have, !have, Act::STplAdd(i));
        y += 32;
    }
}

pub(crate) fn tab_widgets(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    // flat looks: pills over the page; the catalogue of cards is the first page, the rest keep their own drawing under the pills
    let nav = crate::settings::flat();
    let desk = !nav || st.widget_desk;
    let y0 = if nav {
        let y = crate::setwidgets::pills(ui, st, b);
        if crate::setwidgets::page(st) == crate::setwidgets::Page::Catalog {
            return crate::setwidgets::catalog(ui, st, b, y);
        }
        y
    } else {
        title(ui, b.x, b.y, b.w, "виджеты рабочего стола")
    };
    // список слева
    let lw = 200;
    let mut y = y0;
    for w in s.widgets.iter().filter(|_| desk) {
        let r = R::new(b.x, y, lw, 28);
        let sel = st.sel_widget == w.id;
        ui.button(r, "", "", Tone::Ghost, sel, true, Act::SWidgetSel(w.id));
        let c = if w.on { t.ok } else { t.text_faint };
        ui.cv.fill(R::new(r.x + 8, r.cy() - 3, 6, 6), c);
        let extra = if w.kind == "graph" {
            format!(" · {}", crate::i18n::tr(name_of(SOURCES, &w.source)))
        } else if w.kind == "script" && !w.source.is_empty() {
            format!(" · {}", w.source)
        } else {
            String::new()
        };
        ui.text_in(PX, R::new(r.x + 22, r.y, r.w - 26, r.h), &format!("{}{}", crate::i18n::tr(crate::widgetkind::name(&w.kind)), extra), if sel { t.text_hi } else if w.on { t.text } else { t.text_faint });
        y += 30;
    }
    y += 8;
    ui.text_in(PX, R::new(b.x, y, lw, 20), if desk { "добавить:" } else { "" }, t.text_dim);
    y += 22;
    for (i, (k, n)) in crate::widgetkind::kinds().filter(|_| desk).enumerate() {
        let r = R::new(b.x + (i as i32 % 2) * (lw / 2 + 2), y + (i as i32 / 2) * 28, lw / 2 - 2, 24);
        ui.button(r, n, "", Tone::Plain, false, true, Act::SWidgetAdd(k));
    }
    // параметры справа
    let px = if desk { b.x + lw + 20 } else { b.x };
    let pw = b.right() - px;
    // правая часть: четыре страницы кнопками в ряд (обзор, подложки, раскладки, скрипты); нажатие ещё раз — назад к параметрам виджета
    let pages: [(&str, &str, bool, &str); 4] = [
        ("каталог", "grid", st.widget_gallery, "widget_gallery"),
        ("подложки", "image", st.widget_panels, "widget_panels"),
        ("раскладки", "leaf", st.widget_layouts, "widget_layouts"),
        ("скрипты", "plus", st.widget_scripts, "widget_scripts"),
    ];
    // два на два: в узкой правой части четыре кнопки в ряд обрезали подписи («Anordnungen», «disposiciones»)
    let bw2 = (pw - 6) / 2;
    for (i, (name, icon, on, key)) in pages.into_iter().enumerate().filter(|_| !nav) {
        ui.button(R::new(px + (i as i32 % 2) * (bw2 + 6), y0 + (i as i32 / 2) * 30, bw2, 24), name, icon, if on { Tone::Primary } else { Tone::Plain }, on, true, Act::SCycle(key));
    }
    let y0 = if nav { y0 } else { y0 + 64 };
    if st.widget_gallery {
        // каталог: поиск, категории; каждый вид настоящим кодом рисования, в малом размере, на двухцветном фоне; кнопка или щелчок добавляет
        let mut y = y0;
        ui.field(R::new(px, y, pw, 28), &st.wcat_field, "найти виджет…", st.field_focus == Some("wcat_q"), false, Act::SField("wcat_q"));
        y += 34;
        // three to a row: the longest names (German, Ukrainian) fit
        let cw = (pw - 2 * 4) / 3;
        for (i, c) in crate::widgetkind::CATS.iter().enumerate() {
            let on = st.wcat == i;
            ui.button(R::new(px + (i as i32 % 3) * (cw + 4), y + (i as i32 / 3) * 28, cw, 24), c, "", if on { Tone::Primary } else { Tone::Plain }, on, true, Act::SCycle(["wcat_0", "wcat_1", "wcat_2", "wcat_3", "wcat_4"][i]));
        }
        y += 60;
        ui.button(R::new(px, y, 200, 26), "расставить", "drag", Tone::Plain, false, true, Act::SEdit);
        y += 34;
        let q = neri_px::matchx::words(&st.wcat_field.text);
        widgetpanel::set_preview(true);
        // каждый вид во всех своих дизайнах: у видов с одним дизайном — одна плитка
        for k in crate::widgetkind::REGISTRY.iter() {
            if (st.wcat != 0 && crate::widgetkind::category(k.id) != st.wcat) || (!q.is_empty() && !neri_px::matchx::all_words_in(&crate::i18n::tr(k.name).to_lowercase(), &q)) {
                continue;
            }
            let designs: Vec<(&'static str, &'static str)> = crate::widgetchrome::designs_of(k);
            for (did, dname) in designs {
                // a new widget is bare unless its kind is a card: the preview shows what the add button will put on the desktop
                let mut wv = crate::config::Widget::fresh(0, k.id);
                wv.size = "s".into();
                wv.panel = s.widget_panel.clone();
                wv.design = did.to_string();
                let label = if did.is_empty() { crate::i18n::tr(k.name).to_string() } else { format!("{} · {}", crate::i18n::tr(k.name), crate::i18n::tr(dname)) };
                // у вида с одним дизайном — прежнее «добавить» (у сети, музыки и скрипта есть свои значения по умолчанию)
                let add = if !did.is_empty() { Act::SWidgetAddD(k.id, did) } else { Act::SWidgetAdd(k.id) };
                y += gallery_tile(ui, st, (px, pw), y, &wv, &label, (add, None));
            }
        }
        // свои дизайны: сохранённые из меню виджета («сохранить как новый дизайн»); встроенные не трогаются
        y = title(ui, px, y, pw, "мои дизайны");
        let mine = crate::widgetlib::all();
        if mine.is_empty() {
            y += ui.wrap(PX, R::new(px, y, pw, 40), "своих дизайнов пока нет: в меню виджета — «сохранить как новый дизайн»", t.text_faint, 2) + 4;
        }
        for (i, d) in mine.iter().enumerate() {
            let mut wv = d.widget.clone();
            wv.size = "s".into();
            y += gallery_tile(ui, st, (px, pw), y, &wv, &d.name, (Act::SDesignAdd(i), Some(Act::SDesignDel(i))));
        }
        widgetpanel::set_preview(false);
        return;
    }
    if st.widget_panels {
        // подложки: стили образцами (каждый нарисован тем же кодом, что и подложка на столе), непрозрачность, отделка и живой пример
        let mut y = y0;
        y += ui.wrap(PX, R::new(px, y, pw, 56), "подложка у каждого виджета своя по желанию: общий стиль здесь, свой — в параметрах виджета", t.text_dim, 3) + 4;
        let cols = 3;
        let gap = 8;
        let sw = (pw - (cols - 1) * gap) / cols;
        let sh = 72;
        for (i, (id, name)) in widgetpanel::STYLES.iter().enumerate() {
            let r = R::new(px + (i as i32 % cols) * (sw + gap), y + (i as i32 / cols) * (sh + 22), sw, sh);
            widgetpanel::swatch(ui, st, id, s.widget_alpha, &s.widget_look, r);
            let on = s.widget_panel == *id;
            if on {
                ui.cv.outline(r.inset(-2), t.red, 2);
            }
            ui.zone(r, Act::SPanelStyle(id), Cur::Pointer);
            ui.text_center(PX, R::new(r.x, r.bottom() + 3, r.w, 16), name, if on { t.text_hi } else { t.text_dim });
        }
        y += ((widgetpanel::STYLES.len() as i32 + cols - 1) / cols) * (sh + 22) + 6;
        let alpha = if s.widget_alpha == 0.0 { crate::i18n::tr("по стилю").to_string() } else { format!("{:.0}%", s.widget_alpha * 100.0) };
        let frac = if s.widget_alpha == 0.0 { 0.0 } else { (s.widget_alpha - 0.2) / 0.8 };
        ui.slider(R::new(px, y, pw, 40), "прозрачность подложки", frac, &alpha, 20, Act::SSlider("widget_alpha", 0.0, 1.0, 20));
        y += 50;
        // форма: скругление, рамка и тень — общие для всех стилей; крайнее левое значение — «как задумано стилем»
        let by_style = |v: i32, unit: &str| if v < 0 { crate::i18n::tr("по стилю").to_string() } else { format!("{v}{unit}") };
        let hw = (pw - 12) / 2;
        ui.slider(R::new(px, y, hw, 40), "скругление", (s.widget_radius + 1) as f32 / 25.0, &by_style(s.widget_radius, " px"), 25, Act::SSlider("widget_radius", 0.0, 1.0, 25));
        ui.slider(R::new(px + hw + 12, y, hw, 40), "рамка", (s.widget_border + 1) as f32 / 5.0, &by_style(s.widget_border, " px"), 5, Act::SSlider("widget_border", 0.0, 1.0, 5));
        y += 50;
        let shadow_frac = if s.widget_shadow < 0 { 0.0 } else { (s.widget_shadow / 10 + 1) as f32 / 11.0 };
        ui.slider(R::new(px, y, hw, 40), "тень", shadow_frac, &by_style(s.widget_shadow, "%"), 11, Act::SSlider("widget_shadow", 0.0, 1.0, 11));
        y += 50;
        y = title(ui, px, y, pw, "отделка");
        // отделок пять: по три в ряд (в один ряд длинные названия — «рифовый», «przypływ» — обрезались)
        let cols = 3;
        let lw = (pw - (cols - 1) * 6) / cols;
        let nl = widgetpanel::LOOKS.len() as i32;
        for (i, (id, name)) in widgetpanel::LOOKS.iter().enumerate() {
            let on = s.widget_look == *id;
            ui.button(R::new(px + (i as i32 % cols) * (lw + 6), y + (i as i32 / cols) * 32, lw, 26), name, "", if on { Tone::Primary } else { Tone::Plain }, on, true, Act::SPanelLook(id));
        }
        y += ((nl + cols - 1) / cols) * 32 + 6;
        // живой пример: крупно, со словами, чтобы читаемость видна сразу
        let ex = R::new(px, y, pw, 96);
        ui.cv.fill(ex, t.surface_hi);
        ui.cv.fill(R::new(ex.x + ex.w / 2, ex.y, ex.w - ex.w / 2, ex.h), t.red.lerp(t.bg, 0.55));
        let card = R::new(ex.x + 16, ex.y + 14, ex.w - 32, ex.h - 28);
        widgetpanel::paint_preview(ui, st, &s.widget_panel, s.widget_alpha, &s.widget_look, card);
        ui.text_in(crate::font::px(32), R::new(card.x + 16, card.y + 6, card.w - 32, 40), "10:09", t.text);
        ui.text_in(PX, R::new(card.x + 16, card.y + 46, card.w - 32, 18), "Sunday, 22 November", t.text_dim); // i18n-ok
        return;
    }
    if st.widget_layouts {
        // раскладки: готовые и свои; нажатие применяет (прежнее запоминается), подсказка — про ту, над которой мышь
        let layouts = crate::layouts::all();
        let mut y = y0;
        y += ui.wrap(PX, R::new(px, y, pw, 40), "раскладка расставляет несколько виджетов сразу; прежние выключаются, их можно вернуть", t.text_dim, 2) + 6;
        let cw = (pw - 6) / 2;
        let mut hint = String::new();
        for (i, l) in layouts.iter().enumerate() {
            let r = R::new(px + (i as i32 % 2) * (cw + 6), y + (i as i32 / 2) * 30, cw, 26);
            let on = st.layout_note.as_deref() == Some(l.id.as_str());
            ui.button(r, &l.name, if l.user { "plus" } else { "leaf" }, if on { Tone::Primary } else { Tone::Plain }, on, true, Act::SLayout(i));
            if ui.hover(r) || (on && hint.is_empty()) {
                hint = l.about_text().to_string();
            }
        }
        y += (layouts.len() as i32 + 1) / 2 * 30 + 4;
        if !hint.is_empty() {
            ui.wrap(PX, R::new(px, y, pw, 54), &hint, t.text_faint, 3);
        }
        y += 60;
        let hw = (pw - 6) / 2;
        ui.button(R::new(px, y, hw, 26), "сохранить текущую", "plus", Tone::Plain, false, true, Act::SLayoutSave);
        ui.button(R::new(px + hw + 6, y, hw, 26), "вернуть как было", "reboot", Tone::Plain, false, widgets::layout_backup_exists(), Act::SLayoutRestore);
        return;
    }
    if st.widget_scripts {
        let have = crate::plugins::scripts();
        let mut y = y0;
        y += ui.wrap(PX, R::new(px, y, pw, 40), "нажми скрипт: он станет виджетом на столе", t.text_dim, 2) + 6;
        let cw = (pw - 6) / 2;
        for (i, (n, body)) in crate::scriptlib::ALL.iter().enumerate() {
            let r = R::new(px + (i as i32 % 2) * (cw + 6), y + (i as i32 / 2) * 30, cw, 26);
            ui.button(r, n, "", Tone::Plain, false, true, Act::SWidgetAddScript(n));
            if ui.hover(r) {
                ui.text_in(PX, R::new(px, y + 10 * 30 + 6, pw, 22), crate::i18n::tr(crate::scriptlib::about(body)), t.text_faint);
            }
        }
        y += 10 * 30 + 34;
        if crate::scriptlib::ALL.iter().any(|(n, _)| !have.iter().any(|h| h == n)) {
            ui.button(R::new(px, y, pw, 26), "готовые скрипты: добавить все", "plus", Tone::Plain, false, true, Act::SCycle("scripts_add"));
        }
        return;
    }
    let Some(w) = s.widgets.iter().find(|w| w.id == st.sel_widget) else {
        ui.text_in(PX, R::new(px, y0, pw, 20), "выбери виджет слева", t.text_faint);
        return;
    };
    let id = w.id;
    let mut y = y0;
    // the widget as it is now, drawn by the desktop's own code (the plate, the glass and the form follow the choices below at once)
    if let Some(k) = crate::widgetkind::get(&w.kind) {
        widgetpanel::set_preview(true);
        let mut wv = w.clone();
        (wv.cw, wv.ch) = (0, 0);
        let cell = R::new(px, y, pw, k.sizes[match wv.size.as_str() { "l" => 2, "m" => 1, _ => 0 }].1 + 40);
        tile_art(ui, st, cell, &wv);
        widgetpanel::set_preview(false);
        y += cell.h + 8;
    }
    ui.toggle(R::new(px, y, pw, 26), "показывать", "", w.on, Act::SWidgetOpt(id, "on"));
    y += 34;
    let row = |ui: &mut Ui, y: &mut i32, label: &str, val: &str, key: &'static str| {
        opt_btn(ui, R::new(px, *y, pw, 26), label, val, Act::SWidgetOpt(id, key));
        *y += 30;
    };
    // настройки вида — из схемы (widgetkind.rs): выборы, затем размер и цвет, затем переключатели в одну строку (подложка первой)
    let (choices, toggles) = crate::widgetkind::options(&w.kind);
    let mut surface_head = false;
    for o in &choices {
        match *o {
            crate::widgetkind::Opt::Choice { key, label, values, .. } => {
                if !surface_head && key == crate::widgetkind::SURFACE_KEYS[0] {
                    surface_head = true;
                    y = title(ui, px, y + 4, pw, "форма и стекло");
                    // who wins: the widget's own value or the shared one (widgetOverrideMode)
                    ui.toggle(R::new(px, y, pw, 40), "общее главнее своего", "вкл: свои значения виджета не действуют", s.widget_override_mode == "global", Act::SCycle("widget_override"));
                    y += 46;
                }
                row(ui, &mut y, label, name_of(values, crate::widgetkind::value(w, key)), key)
            }
            crate::widgetkind::Opt::Script => {
                // имя файла — как есть, не переводится
                opt_btn(ui, R::new(px, y, pw, 26), "скрипт", if w.source.is_empty() { "—" } else { &w.source }, Act::SWidgetOpt(id, "source"));
                y += 30;
                if crate::plugins::scripts().is_empty() {
                    ui.wrap(crate::font::PX, R::new(px, y, pw, 40), "положи исполняемый скрипт в ~/.config/neri/scripts (как модуль бара)", t.text_faint, 2);
                    y += 40;
                }
            }
            crate::widgetkind::Opt::Toggle { .. } => {}
        }
    }
    y += 4;
    let tw = pw / toggles.len().max(2) as i32;
    for (i, o) in toggles.iter().enumerate() {
        if let crate::widgetkind::Opt::Toggle { key, label } = *o {
            ui.toggle(R::new(px + i as i32 * tw, y, tw, 26), label, "", crate::widgetkind::flag(w, key), Act::SWidgetOpt(id, key));
        }
    }
    y += 40;
    // size and place: the card, where it stands, nudges by one grid cell, the edit mode with the handles
    y = title(ui, px, y, pw, "размер и положение");
    let (cw, ch) = widgets::size_of(w);
    let card = (cw - 2 * widgets::MARGIN, ch - widgets::RISE - widgets::MARGIN);
    let at = if w.x >= 0 { format!("{}, {}", w.x, w.y) } else { "—".to_string() };
    ui.text_in(PX, R::new(px, y, pw, 20), &crate::tf!("карточка {} × {} · положение {}", "card {} × {} · position {}", "cartão {} × {} · posição {}", card.0, card.1, at), t.text_dim);
    y += 24;
    let nb = (pw - 3 * 6) / 4;
    for (i, (sym, dx, dy)) in [("←", -8, 0), ("→", 8, 0), ("↑", 0, -8), ("↓", 0, 8)].into_iter().enumerate() {
        ui.button(R::new(px + i as i32 * (nb + 6), y, nb, 26), sym, "", Tone::Plain, false, w.x >= 0, Act::SWidgetNudge(id, dx, dy));
    }
    y += 34;
    let bw = (pw - 12) / 3;
    ui.button(R::new(px, y, bw, 28), "расставить", "drag", Tone::Primary, false, true, Act::SEdit);
    ui.button(R::new(px + bw + 6, y, bw, 28), "на место", "reboot", Tone::Plain, false, true, Act::SResetPos);
    ui.button(R::new(px + 2 * (bw + 6), y, bw, 28), "убрать", "trash", Tone::Danger, false, true, Act::SWidgetDel(id));
    y += 44;
    // для всех виджетов без подложки: читаемы на любых обоях
    y = title(ui, px, y, pw, "без подложки");
    ui.toggle(R::new(px, y, pw, 40), "в тон обоям", "на светлом — тёмный текст с тенью", s.widget_contrast, Act::SBool("widget_contrast"));
    y += 46;
    ui.toggle(R::new(px, y, pw, 40), "подложка там, где нужно", "выкл: виджет без подложки остаётся без неё. Вкл: на пёстрых обоях шелл сам добавит подложку", s.widget_auto_plate, Act::SBool("widget_auto_plate"));
}

/// пиксельность одним ползунком: 0 — гладко, 1 — мягче, 2 — только neri, 3 — всё пиксельное (по умолчанию)
pub(crate) const PIXEL_LEVELS: [&str; 4] = ["гладко", "мягче", "только Neri", "всё пиксельное"];

/// где сейчас ползунок пиксельности: по шрифтам, значкам и курсору (свои сочетания — ближайшее)
pub(crate) fn pixel_level(s: &crate::config::Settings) -> usize {
    let smooth = |f: &str| !f.is_empty() && !font::is_pixel_family(f);
    if smooth(&s.font_shell) {
        0
    } else if !s.icon_pixel || smooth(&s.font_files) || smooth(&s.font_view) {
        1
    } else if smooth(&s.font_ui) {
        2
    } else {
        3
    }
}

pub(crate) fn tab_look(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    // стиль — общий для шелла и всех модулей (style.json); свой у модуля — style.<модуль>.json
    let mut y = title(ui, b.x, b.y, b.w, "стиль всех модулей");
    let (name, back) = match s.look_id() {
        neri_px::look::LookId::Orbit => ("орбита", true),
        neri_px::look::LookId::Plain => ("нейтральный", true),
        neri_px::look::LookId::Pixel => ("пиксельный", true),
        neri_px::look::LookId::Hybrid => ("гибрид", false),
    };
    opt_btn(ui, R::new(b.x, y, half, 26), "стиль", name, Act::SCycle("look"));
    opt_btn(ui, R::new(b.x + half + 20, y, half, 26), "углы", corners_name(&s.corners), Act::SCycle("corners"));
    y += 34;
    if back {
        ui.button(R::new(b.x, y, half, 26), "вернуть прежний вид", "", crate::ui::Tone::Plain, false, true, Act::SCycle("look_back"));
        y += 34;
    }
    opt_btn(ui, R::new(b.x, y, half, 26), "тень", shadow_name(&s.shadow), Act::SCycle("shadow"));
    let rad = if s.radius < 0 { "как у стиля".to_string() } else { format!("{} px", s.radius) };
    opt_btn(ui, R::new(b.x + half + 20, y, half, 26), "радиус углов", &rad, Act::SCycle("radius"));
    y += 34;
    let sl = match s.settings_look.as_str() {
        "auto" => "авто",
        "classic" => "классический",
        _ => "орбита",
    };
    opt_btn(ui, R::new(b.x, y, half, 26), "вид настроек", sl, Act::SCycle("settings_look"));
    y += 38;
    // пиксельность и лёгкий режим — первыми: их ищут, когда стиль надоел или стол тормозит
    y = title(ui, b.x, y, b.w, "пиксельность и нагрузка");
    let lvl = pixel_level(s);
    ui.slider(R::new(b.x, y, half, 40), "пиксельность", lvl as f32 / 3.0, PIXEL_LEVELS[lvl], 4, Act::SSlider("pixel_level", 0.0, 3.0, 3));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "лёгкий режим", "без размытия и анимаций", s.lite, Act::SBool("lite"));
    y += 48;
    let istyle = match s.icon_style.as_str() {
        "line" | "normal" => "линейные",
        "pixel" => "пиксельные",
        _ => "по стилю",
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "значки бара и панелей", istyle, Act::SCycle("icon_style"));
    y += 38;
    // размытие рисует niri (ext-background-effect), каждый кадр
    ui.toggle(R::new(b.x, y, half, 26), "размытие под панелями", "", s.blur_shell, Act::SBool("blur_shell"));
    ui.toggle(R::new(b.x + half + 20, y, half, 26), "размытие под терминалами", "", s.blur_term, Act::SBool("blur_term"));
    y += 38;
    ui.toggle(R::new(b.x, y, b.w, 40), "размытие и того, что за панелью: окна тоже", "обои одни — дешевле, но окно за панелью видно резко", !s.blur_xray, Act::SBool("blur_real"));
    y += 46;
    ui.slider(R::new(b.x, y, b.w, 40), "сила размытия (выше — тяжелее для видеокарты)", (s.blur_strength - 1) as f32 / 7.0, &format!("{}/8", s.blur_strength), 7, Act::SSlider("blur_strength", 1.0, 8.0, 7));
    y += 48;
    // анимации — своя вкладка (animtab.rs); развёртка — только шелл
    ui.toggle(R::new(b.x, y, b.w, 26), "строки развёртки на панелях шелла (как на старом мониторе)", "", s.scanlines, Act::SBool("scanlines"));
    y += 38;
    if s.scanlines {
        for f in ["crt_strength", "crt_pitch", "crt_grille", "crt_vignette"] {
            crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), f);
            y += 48;
        }
        for f in ["crt_vertical", "crt_bar", "crt_panels", "crt_auto"] {
            crate::schema::toggle(ui, st, R::new(b.x, y, b.w, 40), f, None);
            y += 46;
        }
    }
    y = title(ui, b.x, y, b.w, "значки программ");
    y = crate::iconsets::draw_icons(ui, st, b, y);
    y = title(ui, b.x, y, b.w, "рамки значков");
    y = crate::iconsets::draw_frames(ui, st, b, y);
    y = title(ui, b.x, y, b.w, "курсор");
    crate::iconsets::draw_cursors(ui, st, b, y);
}

fn corners_name(id: &str) -> &'static str {
    match id {
        "notch" => "срезанные",
        "round" => "скруглённые",
        "square" => "прямые",
        _ => "как у стиля",
    }
}

pub(crate) fn shadow_name(id: &str) -> &'static str {
    match id {
        "hard" => "жёсткая",
        "soft" => "мягкая",
        "none" => "нет",
        _ => "как у стиля",
    }
}

/// подпись узора проявления (gfx::Reveal)
pub(crate) fn reveal_name(id: &str) -> &'static str {
    match id {
        "fade" => "плавно",
        "none" => "сразу",
        "scan" => "развёртка",
        "noise" => "шум",
        "wipe" => "диагональ",
        "blocks" => "блоки",
        _ => "дизеринг",
    }
}

pub(crate) fn tab_power(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "простой");
    let mins = |m: u32| if m == 0 { "никогда".to_string() } else { crate::tf!("{m} мин", "{m} min", "{m} min") };
    ui.slider(R::new(lx, y, half, 40), "заблокировать через", s.lock_after as f32 / 60.0, &mins(s.lock_after), 12, Act::SSlider("lock_after", 0.0, 60.0, 20));
    ui.slider(R::new(rx, y, half, 40), "погасить экран через", s.screen_off_after as f32 / 60.0, &mins(s.screen_off_after), 12, Act::SSlider("screen_off_after", 0.0, 60.0, 20));
    y += 52;
    ui.toggle(R::new(lx, y, half, 40), "запирать перед сном", "крышка, suspend, таймер системы", s.lock_sleep, Act::SBool("lock_sleep"));
    y += 46;
    // кофе: не давать засыпать и гасить экран; правая кнопка на чашке в баре листает те же сроки
    y = title(ui, b.x, y, b.w, "кофе: не засыпать");
    ui.toggle(R::new(lx, y, half, 40), "кофе", if st.caffeine.on { "вкл" } else { "выкл" }, st.caffeine.on, Act::CaffeineToggle);
    num_btn(ui, R::new(rx, y + 6, half, 26), "выкл. через, мин (0=нет)", s.num("caffeine_minutes"), "caffeine_minutes");
    y += 46;
    let qw = (b.w - 4 * 6) / 5;
    for (k, (label, key)) in [("30 мин", "caffeine_30"), ("1 ч", "caffeine_60"), ("2 ч", "caffeine_120"), ("4 ч", "caffeine_240"), ("без срока", "caffeine_inf")].into_iter().enumerate() {
        ui.button(R::new(b.x + k as i32 * (qw + 6), y, qw, 28), label, "coffee", Tone::Plain, false, true, Act::SCycle(key));
    }
    y += 40;
    ui.toggle(R::new(lx, y, b.w, 26), "кофе само", "пока окно на весь экран (видео, доклад)", s.caffeine_auto, Act::SBool("caffeine_auto"));
    y += 38;
    // питание: профиль на батарее и от сети; предел заряда, если ноутбук его отдаёт
    y = title(ui, b.x, y, b.w, "питание");
    let prof_name = |p: &str| match p {
        "power-saver" => "экономия",
        "balanced" => "баланс",
        "performance" => "производительность",
        _ => "не менять",
    };
    opt_btn(ui, R::new(lx, y, half, 26), "от батареи", prof_name(&s.profile_battery), Act::SCycle("prof_battery"));
    opt_btn(ui, R::new(rx, y, half, 26), "от сети", prof_name(&s.profile_ac), Act::SCycle("prof_ac"));
    y += 34;
    crate::schema::toggle(ui, st, R::new(lx, y, b.w, 40), "saver_calm", None);
    y += 46;
    // подсветка клавиатуры (kbdlight.rs): гаснет при простое, с первой клавишей возвращается; есть только у ноутбуков, где её можно менять
    if crate::kbdlight::present() {
        let mode = match s.kbd_light.as_str() {
            "keep" => "не менять",
            "idle" => "при простое",
            _ => "только на батарее",
        };
        opt_btn(ui, R::new(lx, y, half, 26), "клавиатура", mode, Act::SCycle("kbd_light"));
        opt_btn(ui, R::new(rx, y, half, 26), "гаснет через, с", &s.kbd_idle_secs.to_string(), Act::SCycle("kbd_idle"));
        y += 34;
    }
    // цвет клавиатуры по программе (kbdcolor.rs): только там, где цветом можно управлять
    if crate::kbdcolor::present() {
        crate::schema::toggle(ui, st, R::new(lx, y, b.w, 40), "kbd_adaptive", None);
        y += 46;
        if s.kbd_adaptive {
            let follows = if s.kbd_adapt_mode == "program" || !crate::kbdcolor::screen_ok() { "программе" } else if s.kbd_adapt_mode == "window" { "окну" } else { "экрану" };
            opt_btn(ui, R::new(lx, y, half, 26), "клавиатура следует", follows, Act::SCycle("kbd_adapt_mode"));
            // how the colour becomes light: only for the screen modes (the fixed colours of "program" have no profile)
            if s.kbd_adapt_mode != "program" {
                let style = match s.kbd_adapt_profile.as_str() {
                    "accurate" => "точный",
                    "vivid" => "насыщенный",
                    "cinematic" => "кино",
                    "subtle" => "мягкий",
                    _ => "естественный",
                };
                opt_btn(ui, R::new(rx, y, half, 26), "стиль света", style, Act::SCycle("kbd_adapt_profile"));
            }
            y += 34;
            // what the mode means, in everyday words (the names alone say little: "window" and "screen" read the same to most people)
            let what = if s.kbd_adapt_mode == "program" || !crate::kbdcolor::screen_ok() {
                "один цвет на вид программы: терминал, браузер, игра"
            } else if s.kbd_adapt_mode == "window" {
                "цвет окна, в котором ты сейчас; остальные окна не считаются"
            } else {
                "цвета всех открытых окон сразу, каждого по его площади: два окна — оба в цвете клавиатуры"
            };
            ui.text_in(PX, R::new(lx, y, b.w, 20), what, ui.t.text_faint);
            y += 26;
            // how much it costs: how often the screen is looked at, and what to do on battery (screen modes only)
            if s.kbd_adapt_mode != "program" {
                let rate = match s.kbd_adapt_rate.as_str() {
                    "eco" => "экономно",
                    "fast" => "быстро",
                    _ => "обычно",
                };
                let bat = match s.kbd_adapt_battery.as_str() {
                    "same" => "так же",
                    "off" => "стоп",
                    _ => "реже",
                };
                opt_btn(ui, R::new(lx, y, half, 26), "частота обновления", rate, Act::SCycle("kbd_adapt_rate"));
                opt_btn(ui, R::new(rx, y, half, 26), "от батареи", bat, Act::SCycle("kbd_adapt_battery"));
                y += 34;
                let sat = format!("{}%", (s.kbd_adapt_saturation * 100.0).round());
                let bri = format!("{}%", (s.kbd_adapt_brightness * 100.0).round());
                opt_btn(ui, R::new(lx, y, half, 26), "насыщенность света", &sat, Act::SCycle("kbd_adapt_saturation"));
                opt_btn(ui, R::new(rx, y, half, 26), "яркость света", &bri, Act::SCycle("kbd_adapt_brightness"));
                y += 34;
            }
        }
    }
    if !st.prof.present {
        ui.text_in(PX, R::new(lx, y, b.w, 20), "нужен power-profiles-daemon (или tuned-ppd)", ui.t.text_faint);
        y += 26;
    }
    // регуляторы железа, которые есть у этой машины (hw.rs): сейчас — предел заряда батареи; после выбора pkexec спросит пароль
    for c in crate::hw::controls() {
        opt_btn(ui, R::new(lx, y, half, 26), c.label, &format!("{}%", c.value), Act::HwCycle(c.provider, c.id));
        ui.text_in(PX, R::new(rx, y + 4, half, 20), "для батареи: чаще всего 80%", ui.t.text_faint);
        y += 34;
    }
    y += 6;
    let _ = y;
}

pub(crate) fn tab_comfort(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = b.y;
    // ночной свет: wlsunset; по координатам — от заката до восхода, иначе по часам (своя вкладка рядом с экранами;
    // кофе ушёл к питанию и сну, «не беспокоить» и рыбка — к уведомлениям)
    y = title(ui, b.x, y, b.w, "ночной свет: по солнцу или по часам");
    let has = crate::doctor::which("wlsunset");
    ui.toggle(R::new(lx, y, half, 40), "ночной свет", if has { "wlsunset" } else { "нужен wlsunset" }, s.night, Act::SBool("night"));
    ui.toggle(R::new(rx, y, half, 40), "весь день, без расписания", "", s.night_always, Act::SBool("night_always"));
    y += 46;
    ui.slider(R::new(lx, y, b.w, 40), "температура (ниже — теплее)", (s.night_temp as f32 - 2500.0) / 3500.0, &format!("{} K", s.night_temp), 14, Act::SSlider("night_temp", 2500.0, 6000.0, 14));
    y += 46;
    if s.night_always {
        ui.text_in(PX, R::new(lx, y, b.w, 26), "расписание не нужно: тёплые цвета весь день", ui.t.text_faint);
    } else {
        // координаты есть — по закату и восходу, часы тогда не нужны
        let gf = st.field_focus == Some("night_geo");
        let by_sun = crate::night::geo(&s.night_geo).is_some() || crate::locate::is_auto(&s.night_geo);
        ui.field(R::new(lx, y, half, 26), &st.geo_field, if s.night_geo.is_empty() { "auto или координаты — по солнцу" } else { &s.night_geo }, gf, false, Act::SField("night_geo"));
        if by_sun {
            ui.text_in(PX, R::new(rx + 8, y, half - 8, 26), "по закату и восходу", ui.t.text_faint);
        } else {
            let qw = (half - 8) / 2;
            num_btn(ui, R::new(rx, y, qw, 26), "с", s.num("night_on_h"), "night_on_h");
            num_btn(ui, R::new(rx + qw + 8, y, qw, 26), "до", s.num("night_off_h"), "night_off_h");
        }
    }
    y += 40;
    let _ = y;
}

pub(crate) fn tab_region(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let hw = (b.w - 12) / 2;
    let half = (b.w - 20) / 2;
    let lx = b.x;
    let mut y = title(ui, b.x, b.y, b.w, "язык");
    // название языка — на нём самом (не переводится: opt_btn пропускает его через таблицу как есть)
    let lang = if s.lang.is_empty() { "авто" } else { neri_px::i18n::name(&s.lang) };
    opt_btn(ui, R::new(lx, y, half, 26), "язык", lang, Act::SCycle("lang"));
    y += 40;
    // часы и календарь: формат часов, вид даты, с какого дня неделя
    y = title(ui, b.x, y, b.w, "часы и календарь");
    let date_name = match s.date_style.as_str() {
        "md" => "мм/дд",
        "iso" => "2026-11-17",
        "name" => "Wed 9 Dec",
        "jp" => "12月9日(水)",
        _ => "дд.мм",
    };
    let week_name = match s.week_start.as_str() {
        "sun" => "воскресенье",
        "sat" => "суббота",
        _ => "понедельник",
    };
    opt_btn(ui, R::new(b.x, y, hw, 26), "формат часов", if s.clock12 { "12 ч, AM/PM" } else { "24 ч" }, Act::SBool("clock12"));
    opt_btn(ui, R::new(b.x + hw + 12, y, hw, 26), "дата в баре", date_name, Act::SCycle("date_style"));
    y += 32;
    opt_btn(ui, R::new(b.x, y, hw, 26), "неделя с", week_name, Act::SCycle("week_start"));
    let weekend_name = if s.weekend == "frisat" { "пт и сб" } else { "сб и вс" };
    opt_btn(ui, R::new(b.x + hw + 12, y, hw, 26), "выходные", weekend_name, Act::SCycle("weekend"));
    y += 32;
    ui.toggle(R::new(b.x, y, hw, 26), "часы с секундами", "", s.clock_seconds, Act::SBool("clock_seconds"));
    ui.toggle(R::new(b.x + hw + 12, y, hw, 26), "дата в часах", "", s.clock_date, Act::SBool("clock_date"));
    y += 32;
    ui.toggle(R::new(b.x, y, hw, 26), "дата по хиджре", "", s.hijri, Act::SBool("hijri"));
    ui.toggle(R::new(b.x + hw + 12, y, hw, 26), "арабские цифры", "", s.arabic_digits, Act::SBool("arabic_digits"));
    y += 32;
    ui.toggle(R::new(b.x, y, hw, 26), "номера недель", "", s.week_numbers, Act::SBool("week_numbers"));
    y += 38;
    let _ = y;
}

pub(crate) fn tab_system(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "сеанс");
    ui.toggle(R::new(lx, y, half, 26), "вернуть программы при входе", "", s.session_restore, Act::SBool("session_restore"));
    y += 40;
    // конфиг niri — человека: neri только строка include в его начале, части включаются здесь
    y = title(ui, b.x, y, b.w, "niri: что приносит Neri");
    let nl = &st.niri_link;
    let (state, c) = if nl.connected {
        (crate::tf!("подключён: {}", "connected: {}", "conectado: {}", neri_px::paths::pretty(&nl.path)), ui.t.ok)
    } else if nl.exists {
        (crate::tf!("не подключён к {}", "not in {}", "fora de {}", neri_px::paths::pretty(&nl.path)), ui.t.warn)
    } else {
        ("конфига niri пока нет".to_string(), ui.t.warn)
    };
    ui.text_in(PX, R::new(lx, y, half, 28), &state, c);
    if nl.connected {
        ui.button(R::new(rx, y, half, 28), "убрать строку Neri", "close", Tone::Plain, false, true, Act::SCycle("niri_disconnect"));
    } else {
        ui.button(R::new(rx, y, half, 28), "подключить одной строкой", "plus", Tone::Primary, false, true, Act::SCycle("niri_connect"));
    }
    y += 34;
    if !st.niri_note.is_empty() {
        y += ui.wrap(PX, R::new(lx, y, b.w, 40), &st.niri_note, ui.t.text_dim, 3) + 6;
    }
    y = niri_parts(ui, st, b, y);
    y = title(ui, b.x, y, b.w, "быстро");
    let bw = (b.w - 18) / 4;
    for (i, (label, icon, act)) in [("заблокировать", "lock", Act::SCycle("do_lock")), ("микшер", "speaker", Act::Pavu), ("процессы", "cpu", Act::SysMon("processes")), ("перечитать", "reboot", Act::SCycle("reload"))].into_iter().enumerate() {
        ui.button(R::new(b.x + i as i32 * (bw + 6), y, bw, 28), label, icon, Tone::Plain, false, true, act);
    }
    y += 34;
    // для тех, кто правит руками: файл открывается в редакторе, справка — neri-shell config
    ui.button(R::new(b.x, y, bw * 2 + 6, 28), "файл настроек", "pen", Tone::Plain, false, true, Act::SCycle("open_config"));
    ui.text_in(PX, R::new(b.x + bw * 2 + 18, y, b.w - bw * 2 - 18, 28), "или: neri-shell config list", ui.t.text_faint);
}

/// части neri в конфиге niri (вкладка «система» и шаг первой настройки): каждая — свой include
pub(crate) fn niri_parts(ui: &mut Ui, st: &State, b: R, mut y: i32) -> i32 {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    for (i, (k, name, hint, on)) in [
        ("niri_look", "вид niri от Neri", "ввод, окна, анимации", s.niri_look),
        ("niri_keys", "клавиши Neri", "настройки → клавиши", s.niri_keys),
        ("niri_rules", "правила окон", "размытие, игры, плавающие окна", s.niri_rules),
        ("niri_colors", "цвета и курсор", "рамки окон в палитре", s.niri_colors),
        ("niri_screens", "экраны", "настройки → экраны", s.niri_screens),
    ]
    .into_iter()
    .enumerate()
    {
        let x = if i % 2 == 0 { lx } else { rx };
        ui.toggle(R::new(x, y, half, 40), name, hint, on, Act::SBool(k));
        if i % 2 == 1 {
            y += 46;
        }
    }
    y += 46;
    y += ui.wrap(PX, R::new(lx, y, b.w, 40), "что написано в config.kdl ниже строки Neri — главнее любой части", ui.t.text_faint, 2) + 12;
    y
}

/// уведомления: как ведут себя карточки, где они и где громкость с яркостью
pub(crate) fn tab_notif(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "тихие программы");
    let mf = st.field_focus == Some("notif_muted");
    ui.field(R::new(b.x, y, b.w - 130, 30), &st.muted_field, "программы через запятую: steam, discord", mf, false, Act::SField("notif_muted"));
    ui.button(R::new(b.right() - 120, y + 2, 120, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("muted_apply"));
    y += 38;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "их уведомления сразу идут в историю (средняя кнопка по карточке — заглушить)", ui.t.text_faint);
    y += 34;
    y = title(ui, b.x, y, b.w, "всегда падают сразу");
    let df = st.field_focus == Some("notif_always_drop");
    ui.field(R::new(b.x, y, b.w - 130, 30), &st.drop_field, "программы через запятую: calendar, alarm", df, false, Act::SField("notif_always_drop"));
    ui.button(R::new(b.right() - 120, y + 2, 120, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("drop_apply"));
    y += 38;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "их карточка не ждёт таблетку (кроме тихих минут)", ui.t.text_faint);
    y += 34;
    y = title(ui, b.x, y, b.w, "остров");
    ui.toggle(R::new(b.x, y, b.w, 40), "остров", "уведомления и громкость вверху по центру, пилюлей под баром", s.island, Act::SBool("island"));
    y += 50;
    ui.toggle(R::new(lx, y, half, 40), "новый трек на острове", "артист и название на миг", s.island_media, Act::SBool("island_media"));
    ui.toggle(R::new(rx, y, half, 40), "тихие сообщения молча", "срочность 0 — сразу в историю", s.island_calm, Act::SBool("island_calm"));
    y += 50;
    ui.toggle(R::new(lx, y, half, 40), "кнопки острова", "позже и закрыть под курсором", s.island_hover, Act::SBool("island_hover"));
    y += 50;
    ui.toggle(R::new(lx, y, half, 40), "громкость на острове", "и яркость, раскладка", s.island_osd, Act::SBool("island_osd"));
    opt_btn(ui, R::new(rx, y + 7, half, 26), "что главнее", if s.override_mode == "global" { "общая настройка" } else { "своя настройка" }, Act::SCycle("override_mode"));
    y += 50;
    opt_btn(ui, R::new(lx, y, half, 26), "вид острова", match s.island_style.as_str() { "notch" => "выемка", "capsule" => "капсула", _ => "плашка" }, Act::SCycle("island_style"));
    opt_btn(ui, R::new(rx, y, half, 26), "размытие острова", match s.island_blur { 1 => "вкл", 0 => "выкл", _ => "как у бара" }, Act::SCycle("island_blur"));
    y += 36;
    opt_btn(ui, R::new(lx, y, half, 26), "уведомление", match s.notif_style.as_str() { "card" => "карточка", "both" => "оба", _ => "таблетка" }, Act::SCycle("notif_style"));
    opt_btn(ui, R::new(rx, y, half, 26), "карточка падает", match s.notif_drop_on.as_str() { "click" => "по щелчку", "never" => "никогда", _ => "по наведению" }, Act::SCycle("notif_drop_on"));
    y += 36;
    ui.toggle(R::new(lx, y, half, 40), "тишина без падений", "срочные ждут таблеткой", s.notif_quiet, Act::SBool("notif_quiet"));
    y += 50;
    let like = |on: bool, v: String| if on { v } else { crate::i18n::tr("как у бара").to_string() };
    ui.slider(R::new(lx, y, half, 40), "непрозрачность острова", (s.island_alpha - 0.25).max(0.0) / 0.75, &like(s.island_alpha > 0.0, format!("{}%", (s.island_alpha * 100.0).round())), 12, Act::SSlider("island_alpha", 0.25, 1.0, 15));
    ui.slider(R::new(rx, y, half, 40), "радиус острова", (s.island_radius + 1) as f32 / 31.0, &like(s.island_radius >= 0, format!("{} px", s.island_radius)), 12, Act::SSlider("island_radius", -1.0, 30.0, 31));
    y += 50;
    ui.slider(R::new(lx, y, half, 40), "тень острова", (s.island_shadow + 1) as f32 / 101.0, &like(s.island_shadow >= 0, format!("{}%", s.island_shadow)), 12, Act::SSlider("island_shadow", -1.0, 100.0, 21));
    ui.slider(R::new(rx, y, half, 40), "скорость острова", (s.island_speed - 0.25) / 2.75, &format!("×{:.2}", s.island_speed), 12, Act::SSlider("island_speed", 0.25, 3.0, 11));
    y += 50;
    y = title(ui, b.x, y, b.w, "карточки");
    ui.toggle(R::new(lx, y, half, 40), "не беспокоить", "только срочные", s.dnd, Act::SBool("dnd"));
    ui.slider(R::new(rx, y, half, 40), "сколько висит", (s.notif_timeout as f32 - 2.0) / 28.0, &crate::tf!("{} с", "{} s", "{} s", s.notif_timeout), 12, Act::SSlider("notif_timeout", 2.0, 30.0, 14));
    y += 48;
    // не беспокоить по расписанию: тихие часы, в том числе через полночь
    ui.toggle(R::new(lx, y, half, 40), "не беспокоить по расписанию", "тихие часы", s.dnd_schedule, Act::SBool("dnd_schedule"));
    if s.dnd_schedule {
        let qw = (half - 8) / 2;
        num_btn(ui, R::new(rx, y + 6, qw, 26), "с", s.num("dnd_from"), "dnd_from");
        num_btn(ui, R::new(rx + qw + 8, y + 6, qw, 26), "до", s.num("dnd_to"), "dnd_to");
    }
    y += 46;
    ui.toggle(R::new(lx, y, half, 40), "картинки в карточках", "значки и превью от программ", s.notif_images, Act::SBool("notif_images"));
    ui.toggle(R::new(rx, y, half, 40), "в записи и трансляциях", "выкл — зрители их не видят", s.notif_cast, Act::SBool("notif_cast"));
    y += 46;
    opt_btn(ui, R::new(lx, y, half, 26), "на экране сразу", &s.notif_max.to_string(), Act::SCycle("notif_max"));
    opt_btn(ui, R::new(rx, y, half, 26), "в истории", &s.notif_history.to_string(), Act::SCycle("notif_history"));
    y += 40;
    ui.toggle(R::new(lx, y, half, 40), "история после перезапуска", "частный файл, не в журнале", s.notif_persist, Act::SBool("notif_persist"));
    ui.toggle(R::new(rx, y, half, 40), "число непрочитанных", "на колокольчике бара", s.notif_badge, Act::SBool("notif_badge"));
    y += 50;
    y = title(ui, b.x, y, b.w, "вид карточек и центра");
    let by_style = |v: i32, unit: &str| if v < 0 { crate::i18n::tr("по теме").to_string() } else { format!("{v}{unit}") };
    opt_btn(ui, R::new(lx, y, half, 26), "кто главнее", crate::i18n::tr(if s.notif_override == "global" { "общие настройки" } else { "свои значения" }), Act::SCycle("notif_override"));
    let blur = match s.notif_blur {
        0 => "выкл",
        1 => "вкл",
        _ => "как общее",
    };
    opt_btn(ui, R::new(rx, y, half, 26), "размытие фона", crate::i18n::tr(blur), Act::SCycle("notif_blur"));
    y += 36;
    ui.slider(R::new(lx, y, half, 40), "скругление", (s.notif_radius + 1) as f32 / 25.0, &by_style(s.notif_radius, " px"), 25, Act::SSlider("notif_radius", 0.0, 1.0, 25));
    ui.slider(R::new(rx, y, half, 40), "рамка", (s.notif_border + 1) as f32 / 5.0, &by_style(s.notif_border, " px"), 5, Act::SSlider("notif_border", 0.0, 1.0, 5));
    y += 48;
    let shadow_frac = if s.notif_shadow < 0 { 0.0 } else { (s.notif_shadow / 10 + 1) as f32 / 11.0 };
    ui.slider(R::new(lx, y, half, 40), "тень", shadow_frac, &by_style(s.notif_shadow, "%"), 11, Act::SSlider("notif_shadow", 0.0, 1.0, 11));
    let alpha = if s.notif_alpha == 0.0 { crate::i18n::tr("по теме").to_string() } else { format!("{:.0}%", s.notif_alpha * 100.0) };
    ui.slider(R::new(rx, y, half, 40), "прозрачность карточек", if s.notif_alpha == 0.0 { 0.0 } else { (s.notif_alpha - 0.2) / 0.8 }, &alpha, 20, Act::SSlider("notif_alpha", 0.0, 1.0, 20));
    y += 50;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "«общие настройки» — карточки следуют общим скруглению и размытию; свои значения хранятся, но не действуют", ui.t.text_faint);
    y += 30;
    y = title(ui, b.x, y, b.w, "где на экране — щёлкни место на схеме");
    // две схемы экрана: углы карточек и места OSD; бар — у своего края, туда не встают
    let mh = crate::screenmap::draw(ui, st, R::new(lx + 6, y + 4, half - 12, 160), crate::screenmap::Pick::Notif);
    crate::screenmap::draw(ui, st, R::new(rx + 6, y + 4, half - 12, 160), crate::screenmap::Pick::Osd);
    y += mh + 8;
    opt_btn(ui, R::new(lx, y, half, 26), "карточки", crate::widgets::name_of(crate::notif::POS, &s.notif_pos), Act::SCycle("notif_pos"));
    opt_btn(ui, R::new(rx, y, half, 26), "громкость и яркость", crate::widgets::name_of(crate::notif::OSD_POS, &s.osd_pos), Act::SCycle("osd_pos"));
    y += 32;
    num_btn(ui, R::new(lx, y, half, 26), "от края", s.num("notif_offset"), "notif_offset");
    if s.osd_pos != "center" {
        num_btn(ui, R::new(rx, y, half, 26), "от края", s.num("osd_offset"), "osd_offset");
    }
    y += 36;
    // яркость: подсветка ноутбука (bright.rs), у настольного монитора её нет
    ui.toggle(R::new(rx, y, half, 40), "яркость на экране", "при смене подсветки ноутбука", s.osd_bright, Act::SBool("osd_bright"));
    y += 50;
    let who = match s.personality.as_str() {
        "off" => "молчит",
        "playful" => "игривая",
        _ => "тихая",
    };
    y = title(ui, b.x, y, b.w, "рыбка Neri");
    opt_btn(ui, R::new(lx, y, half, 26), "характер рыбки", who, Act::SCycle("personality"));
    y += 30;
    ui.text_in(PX, R::new(lx, y, b.w, 20), "одна короткая фраза о зарядке, кофе и обновлениях", ui.t.text_faint);
    y += 30;
    y = title(ui, b.x, y, b.w, "сервер");
    ui.toggle(R::new(lx, y, b.w, 40), "сервер уведомлений Neri", "выкл — mako, dunst и т.п. (после перезапуска шелла)", s.agent_notif, Act::SBool("agent_notif"));
}

pub(crate) fn tab_dock(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "док");
    ui.toggle(R::new(b.x, y, half, 40), "показывать док", "закреплённое и открытые окна", s.dock, Act::SBool("dock"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "прыжок при запуске", "значок подскакивает ступенями", s.dock_bounce, Act::SBool("dock_bounce"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "открытые программы", "не только закреплённые", s.dock_running, Act::SBool("dock_running"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "подписи", "имя или заголовок окна", s.dock_labels, Act::SBool("dock_labels"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "кнопка программ", "в начале дока", s.dock_launcher, Act::SBool("dock_launcher"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "корзина", "в конце дока", s.dock_trash, Act::SBool("dock_trash"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "числа и прогресс на значках", "письма, загрузки", s.dock_badges, Act::SBool("dock_badges"));
    num_btn(ui, R::new(b.x + half + 20, y + 6, half, 26), "зум значка, px", s.num("dock_zoom"), "dock_zoom");
    y += 48;
    let side = match s.dock_side.as_str() {
        "top" => "сверху",
        "left" => "слева",
        "right" => "справа",
        _ => "снизу",
    };
    let hide = match s.dock_hide.as_str() {
        "never" => "никогда (занимает место)",
        "always" => "всегда — выезжает у края",
        _ => "умно — виден на пустом столе",
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "край экрана", side, Act::SCycle("dock_side"));
    y += 32;
    opt_btn(ui, R::new(b.x, y, b.w, 26), "прятать", hide, Act::SCycle("dock_hide"));
    y += 32;
    let anim = match s.dock_anim.as_str() {
        "wave" => "волна — соседи тоже растут",
        "lift" => "подъём без роста",
        "none" => "нет",
        _ => "рост и подъём",
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "при наведении", anim, Act::SCycle("dock_anim"));
    y += 34;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "dock_size");
    y += 50;
    crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), "dock_margin");
    y += 50;
    for f in ["dock_radius", "dock_border", "dock_shadow", "dock_alpha"] {
        crate::schema::slider(ui, st, R::new(b.x, y, b.w, 40), f);
        y += 50;
    }
    crate::schema::toggle(ui, st, R::new(b.x, y, half, 40), "dock_blur", None);
    y += 50;
    y = title(ui, b.x, y, b.w, "закреплённые");
    let mut x = b.x;
    for id in s.dock_pins.iter() {
        let Some(a) = st.apps.iter().find(|a| &a.id == id) else { continue };
        let r = R::new(x, y, 30, 30);
        if x + 30 > b.right() {
            break;
        }
        let hov = ui.hover(r);
        ui.cv.pxbox(r, &BoxStyle::new(if hov { t.surface_hi } else { t.surface }, if hov { t.red } else { t.border }));
        ui.app_icon(&a.icon, r.x + 3, r.y + 3, 24, 1.0);
        ui.zone(r, Act::DockPin(id.clone(), 0), Cur::Pointer);
        x += 36;
    }
    ui.text_in(PX, R::new(b.x, y + 36, b.w, 18), "щелчок — убрать · порядок и закрепление — ПКМ по значку в доке", t.text_faint);
}

pub(crate) fn tab_windows(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    // отступы, углы и рамка окон: niri gaps/struts и правила в rules.kdl (применяются сразу)
    let mut y = title(ui, b.x, b.y, b.w, "окна: отступы от краёв и между, углы, рамка");
    let cw = (b.w - 24) / 3;
    let col = |i: i32| b.x + i * (cw + 12);
    let nums = [("win_left", "слева"), ("win_right", "справа"), ("win_gap", "между"), ("win_top", "сверху"), ("win_bottom", "снизу"), ("win_radius", "углы"), ("win_border", "рамка окна")];
    for (i, (k, label)) in nums.into_iter().enumerate() {
        let i = i as i32;
        num_btn(ui, R::new(col(i % 3), y + i / 3 * 32, cw, 26), label, s.num(k), k);
    }
    let t = ui.t;
    let corners = if s.num("win_radius") == 0 { "углы прямые, как пиксели" } else { "игры и окна на весь экран — с прямыми углами" };
    ui.text_in(PX, R::new(col(1) + 4, y + 64, cw * 2 + 8, 26), corners, t.text_faint);
    y += 100;
    // a window that is making sound (a video in a browser, a game) does not fade when you look elsewhere
    ui.toggle(R::new(b.x, y, b.w, 40), "играющее не тускнеет", "окно со звуком остаётся ярким, когда смотришь в другое", s.keep_playing_opaque, Act::SBool("keep_playing_opaque"));
    y += 52;
    y = title(ui, b.x, y, b.w, "плавающие окна");
    ui.toggle(R::new(b.x, y, half, 40), "фото и видео", "Telegram, neri-view, mpv…", s.float_media, Act::SBool("float_media"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "картинка в картинке", "в правом нижнем углу", s.float_pip, Act::SBool("float_pip"));
    y += 46;
    ui.slider(R::new(b.x, y, half, 40), "ширина", (s.float_w - 0.3) / 0.65, &format!("{:.0}%", s.float_w * 100.0), 13, Act::SSlider("float_w", 0.3, 0.95, 13));
    ui.slider(R::new(b.x + half + 20, y, half, 40), "высота", (s.float_h - 0.3) / 0.65, &format!("{:.0}%", s.float_h * 100.0), 13, Act::SSlider("float_h", 0.3, 0.95, 13));
    y += 50;
    y = title(ui, b.x, y, b.w, "свои программы");
    let focused = st.field_focus == Some("float_apps");
    ui.field(R::new(b.x, y, b.w - 130, 30), &st.float_field, "app-id через запятую: org.telegram.desktop, imv", focused, false, Act::SField("float_apps"));
    ui.button(R::new(b.right() - 120, y + 2, 120, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("float_apply"));
    y += 40;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "app-id окна: niri msg windows · правила пишутся в ~/.config/neri/niri/rules.kdl", t.text_faint);
    y += 28;
    // castHide: зрители трансляций видят на месте этих программ чёрное (правило niri block-out-from)
    y = title(ui, b.x, y, b.w, "не показывать в трансляциях");
    let focused = st.field_focus == Some("cast_hide");
    ui.field(R::new(b.x, y, b.w - 300, 30), &st.cast_field, if s.cast_hide.is_empty() { "app-id через запятую" } else { &s.cast_hide }, focused, false, Act::SField("cast_hide"));
    ui.button(R::new(b.right() - 290, y + 2, 120, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("cast_apply"));
    ui.button(R::new(b.right() - 160, y + 2, 160, 26), "выбрать окно", "window", Tone::Plain, false, true, Act::CastPick);
    y += 40;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "зрители видят на их месте чёрное, у тебя на экране всё как обычно", t.text_faint);
    y += 28;
    y = title(ui, b.x, y, b.w, "режим «стол»");
    ui.toggle(R::new(b.x, y, half, 40), "окна плавают, как в DE", "Super+Shift+Space — назад к ленте", s.stacking, Act::SBool("stacking"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "заголовки окон", "полоса с кнопками над окном", s.titlebars, Act::SBool("titlebars"));
    y += 52;
    crate::schema::toggle(ui, st, R::new(b.x, y, half, 40), "desk_snap", None);
    crate::schema::toggle(ui, st, R::new(b.x + half + 20, y, half, 40), "title_left", None);
    y += 52;
    // режим этого рабочего стола: хранится по имени стола (безымянный получает имя при первом переключении)
    let here = st.niri.ws.iter().find(|w| w.focused).map(|w| w.id);
    ui.toggle(R::new(b.x, y, half, 40), "этот рабочий стол — «стол»", "помнится по имени стола; Super+Shift+D", st.niri.desk_on_ws(here), Act::SBool("desk_ws"));
    crate::schema::toggle(ui, st, R::new(b.x + half + 20, y, half, 40), "desk_title_compact", None);
    y += 52;
    crate::settings::opt_btn(ui, R::new(b.x, y + 6, half, 26), "окна одной программы вместе", crate::widgets::name_of(crate::desk::taskbar::GROUPS, &s.desk_group), Act::SCycle("desk_group"));
    crate::schema::toggle(ui, st, R::new(b.x + half + 20, y, half, 40), "desk_taskbar_list", None);
    y += 52;
    crate::schema::toggle(ui, st, R::new(b.x, y, half, 40), "desk_task_labels", None);
    y += 52;
    crate::schema::toggle(ui, st, R::new(b.x, y, half, 40), "desk_switcher", None);
    crate::settings::opt_btn(ui, R::new(b.x + half + 20, y + 6, half, 26), "Alt+Tab показывает", crate::widgets::name_of(crate::desk::switcher::MODES, &s.desk_switcher_mode), Act::SCycle("desk_switcher_mode"));
    y += 52;
    // где что живёт: набор целиком одной кнопкой, потом каждый модуль отдельно (desk/place.rs)
    y = title(ui, b.x, y, b.w, "«стол»: где что живёт");
    let styles = crate::desk::style::names();
    let n = styles.len().max(1) as i32;
    let bw = (b.w - (n - 1) * 8) / n;
    for (i, (id, name)) in styles.iter().enumerate() {
        let on = crate::desk::style::find(id).is_some_and(|x| x.matches(s));
        ui.button(R::new(b.x + i as i32 * (bw + 8), y, bw, 30), name, "", if on { Tone::Primary } else { Tone::Plain }, on, true, Act::SCycle(crate::desk::style::ACTS[i.min(crate::desk::style::ACTS.len() - 1)]));
    }
    y += 38;
    let hint = if !styles.iter().any(|(id, _)| crate::desk::style::find(id).is_some_and(|x| x.matches(s))) { "свой набор: ниже каждый модуль отдельно" } else { "набор записал значения ниже; каждое можно поменять" };
    ui.text_in(PX, R::new(b.x, y, b.w, 20), hint, ui.t.text_faint);
    y += 26;
    for (i, (id, name, _)) in crate::desk::place::MODULES.iter().enumerate() {
        let (col, row) = (i as i32 % 2, i as i32 / 2);
        let x = b.x + col * (half + 20);
        crate::settings::opt_btn(ui, R::new(x, y + row * 34 + 4, half, 26), name, crate::desk::place::label(id, &crate::desk::place::get(s, id)), Act::SCycle(crate::desk::place::ACTS[i]));
    }
    y += (crate::desk::place::MODULES.len() as i32 + 1) / 2 * 34 + 8;
    crate::schema::toggle(ui, st, R::new(b.x + half + 20, y + 34, half, 40), "desk_icons_trash", None);
    crate::settings::opt_btn(ui, R::new(b.x, y + 6 + 34, half, 26), "все программы в «пуске»", crate::widgets::name_of(crate::desk::start::ORDERS, &s.desk_start_order), Act::SCycle("desk_start_order"));
    crate::settings::opt_btn(ui, R::new(b.x, y + 6, half, 26), "размер значков стола", crate::widgets::name_of(crate::desk::icons::SIZES, &s.desk_icon_size), Act::SCycle("desk_icon_size"));
    crate::settings::opt_btn(ui, R::new(b.x + half + 20, y + 6, half, 26), "порядок значков стола", crate::widgets::name_of(crate::desk::icons::SORTS, &s.desk_icon_sort), Act::SCycle("desk_icon_sort"));
}

pub(crate) fn tab_shots(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let c = &st.shot_cfg;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "куда");
    ui.toggle(R::new(b.x, y, half, 40), "в буфер обмена", "сразу вставляй куда угодно", c.copy, Act::SBool("shot_copy"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "в папку", "файл png с датой в имени", c.save, Act::SBool("shot_save"));
    y += 50;
    let focused = st.field_focus == Some("shot_dir");
    let shown = c.folder().display().to_string().replace(&crate::config::home().to_string_lossy().to_string(), "~");
    ui.field(R::new(b.x, y, b.w - 130, 30), &st.shot_field, &shown, focused, false, Act::SField("shot_dir"));
    ui.button(R::new(b.right() - 120, y + 2, 120, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("shot_dir_apply"));
    y += 46;
    y = title(ui, b.x, y, b.w, "оверлей");
    ui.toggle(R::new(b.x, y, half, 40), "лупа", "пиксели у мыши, ctrl+c — цвет", c.loupe, Act::SBool("shot_loupe"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "уведомление", "с миниатюрой и кнопками", c.notify, Act::SBool("shot_notify"));
    y += 50;
    let d = crate::tf!("{} с", "{} s", "{} s", c.delay);
    opt_btn(ui, R::new(b.x, y, b.w, 26), "таймер (кнопка с часами в оверлее)", &d, Act::SCycle("shot_delay"));
    y += 32;
    let conf = if c.confirm == "instant" { "сразу, как отпустил мышь" } else { "пробелом или enter" };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "снимок", conf, Act::SCycle("shot_confirm"));
    y += 40;
    // запись экрана (neri-shot record, Shift+Print): звук
    y = title(ui, b.x, y, b.w, "запись экрана");
    let audio = match c.record_audio.as_str() {
        "mic" => "микрофон",
        "system" => "звук системы",
        _ => "без звука",
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "звук записи", audio, Act::SCycle("record_audio"));
    y += 32;
    let fps = if c.record_fps == 0 { crate::i18n::tr("как у экрана").to_string() } else { format!("{}", c.record_fps) };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "частота кадров записи", &fps, Act::SCycle("record_fps"));
    y += 34;
    // папка видео: отдельно от снимков
    let rfocused = st.field_focus == Some("rec_dir");
    let rshown = c.record_folder().display().to_string().replace(&crate::config::home().to_string_lossy().to_string(), "~");
    ui.field(R::new(b.x, y, b.w - 130, 30), &st.rec_field, &rshown, rfocused, false, Act::SField("rec_dir"));
    ui.button(R::new(b.right() - 120, y + 2, 120, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("rec_dir_apply"));
    y += 38;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "красная точка в баре, пока идёт запись; щелчок останавливает", ui.t.text_faint);
    y += 34;
    // шторка: зрители трансляции видят её, ты — экран (curtain.rs)
    y = title(ui, b.x, y, b.w, "скрыть экран в трансляции");
    opt_btn(ui, R::new(b.x, y, b.w, 26), "шторка", crate::curtain::style_name(&s.curtain_style), Act::SCycle("curtain_style"));
    y += 34;
    ui.slider(R::new(b.x, y, b.w, 40), "размер пикселей шторки", (s.curtain_cell as f32 - 8.0) / 56.0, &format!("{} px", s.curtain_cell), 14, Act::SSlider("curtain_cell", 8.0, 64.0, 14));
    y += 46;
    let t = ui.t;
    if !st.niri.cast_only {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "этот niri не умеет шторку: окна в трансляции станут чёрными", t.warn);
        y += 24;
    }
    y = title(ui, b.x, y, b.w, "клавиши");
    for (k, v) in [("print", "область · окно · экран"), ("shift+print", "начать и остановить запись"), ("super+shift+h", "скрыть экран в трансляции"), ("в оверлее", "1–7 инструменты · tab режим · enter готово · ctrl+s файл")] {
        ui.text_in(PX, R::new(b.x, y, 130, 20), k, t.red);
        ui.text_in(PX, R::new(b.x + 140, y, b.w - 140, 20), v, t.text_dim);
        y += 22;
    }
    // the key list is plain text (no click zones), so the scroll length would stop at the slider above it and hide it
    ui.cv.reach = ui.cv.reach.max(y);
}

pub(crate) fn tab_about(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let mut y = b.y;
    let face = font::px(32);
    ui.text(face, b.x, y, "NERI", t.red);
    // версия Neri; версия шелла ниже — neri, на котором он стоит
    let nw = ui.w(face, "NERI");
    ui.text(PX, b.x + nw + 12, y + ui.f.line(face) - 22, neri_px::brand::VERSION, t.text_dim);
    y += ui.f.line(face) + 8;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("neri-shell {} — лёгкий Wayland-шелл для niri на Rust", "neri-shell {} — a lightweight Wayland shell for niri, written in Rust", "neri-shell {} — um shell Wayland leve para niri, escrito em Rust", crate::version_for_pictures()), t.text_dim);
    y += 26;
    // форк: честно говорим, чей он; ссылка — на оригинал
    ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("Neri — форк Yami, автор Trendorin, лицензия MIT", "Neri is a fork of Yami by Trendorin, MIT license", "Neri é um fork do Yami, de Trendorin, licença MIT"), t.text_dim);
    y += 22;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "github.com/Trendorin/yami", t.text_faint);
    y += 34;
    let up = st.started.elapsed().as_secs();
    let rows = [
        ("память шелла", crate::tf!("{:.1} МБ", "{:.1} MB", "{:.1} MB", st.rss)),
        ("работает", crate::tf!("{} ч {} мин", "{} h {} min", "{} h {} min", up / 3600, up / 60 % 60)),
        ("niri", if st.niri.neri { "neri-niri (форк)".to_string() } else { "стоковый".to_string() }),
        ("окон", st.niri.wins.len().to_string()),
        ("уведомлений в истории", st.notifs.history.len().to_string()),
        ("настройки", "~/.config/neri/shell.json".to_string()),
        ("команды", "neri-shell msg launcher|power|settings|lock|…".to_string()),
    ];
    for (k, v) in rows {
        ui.text_in(PX, R::new(b.x, y, 200, 22), k, t.text_faint);
        ui.text_in(PX, R::new(b.x + 210, y, b.w - 210, 22), &v, t.text);
        y += 26;
    }
    y += 10;
    // шкала памяти: шелл против бюджета 64 МБ
    ui.cv.gauge(R::new(b.x, y, b.w, 12), 32, (st.rss / 64.0).min(1.0), t.red, t.surface.lerp(t.border, 0.3), 2);
    y += 30;
    let bw = (b.w - 12) / 2;
    ui.button(R::new(b.x, y, bw, 30), "первая настройка заново", "about", Tone::Plain, false, true, Act::SCycle("open_welcome"));
    ui.button(R::new(b.x + bw + 12, y, bw, 30), "модули: поставить или убрать", "gear", Tone::Primary, false, true, Act::SCycle("open_setup"));
}

/// доступность: контраст, движение, клавиатура и экранный диктор
pub(crate) fn tab_access(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "зрение");
    ui.toggle(R::new(b.x, y, half, 40), "высокая контрастность", "контраст ≥ 7:1, без прозрачности", s.high_contrast, Act::SBool("high_contrast"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "меньше движения", "без анимаций", s.reduce_motion, Act::SBool("reduce_motion"));
    y += 52;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "шрифт программ — во вкладке «шрифты», масштаб экрана — в «экраны»", t.text_faint);
    y += 34;
    y = title(ui, b.x, y, b.w, "клавиатура");
    for (k, v) in [("tab / shift+tab", "по элементам окна"), ("enter · пробел", "нажать выбранное"), ("← →", "ползунок меньше · больше"), ("ctrl+z", "отменить последнее изменение настроек"), ("esc", "закрыть окно или выйти из поля")] {
        ui.text_in(PX, R::new(b.x, y, 170, 20), k, t.red);
        ui.text_in(PX, R::new(b.x + 180, y, b.w - 180, 20), v, t.text_dim);
        y += 22;
    }
    y += 12;
    y = title(ui, b.x, y, b.w, "экранный диктор");
    let (line, ok) = if crate::a11y::compiled() {
        ("включён: окна шелла видны экранному диктору (AT-SPI)", true)
    } else {
        ("этот шелл собран без поддержки экранного диктора", false)
    };
    ui.text_in(PX, R::new(b.x, y, b.w, 20), line, if ok { t.ok } else { t.warn });
    let _ = y;
}

/// плитка галереи виджетов: образец тем же кодом рисования, что и на столе, в малом размере, на двухцветном фоне; щелчок — добавить на стол
/// (свой дизайн — ещё кнопка «убрать» справа сверху). Возвращает занятую высоту
/// the picture of a widget on a two-tone ground, drawn by the code that draws it on the desktop (size class of the widget, clipped to the cell)
fn tile_art(ui: &mut Ui, st: &State, cell: R, wv: &crate::config::Widget) {
    let t = ui.t;
    let Some(k) = crate::widgetkind::get(&wv.kind) else { return };
    let (bw, bh) = k.sizes[match wv.size.as_str() { "l" => 2, "m" => 1, _ => 0 }];
    ui.cv.fill(cell, t.surface_hi);
    ui.cv.fill(R::new(cell.x + cell.w / 2, cell.y, cell.w - cell.w / 2, cell.h), t.red.lerp(t.bg, 0.55));
    let z0 = ui.zones.len();
    ui.cv.push_clip(cell);
    let (ox, oy) = (ui.cv.ox, ui.cv.oy);
    ui.cv.ox += cell.x + 12;
    ui.cv.oy += cell.y + 28;
    (k.draw)(ui, st, wv, R::new(0, 0, bw.min(cell.w - 24), bh), widgets::color(&t, &wv.color));
    ui.cv.ox = ox;
    ui.cv.oy = oy;
    ui.cv.pop_clip();
    // зоны самого виджета (стрелки календаря, щелчок скрипта) в образце не нужны
    ui.zones.truncate(z0);
}

fn gallery_tile(ui: &mut Ui, st: &State, (px, pw): (i32, i32), y: i32, wv: &crate::config::Widget, label: &str, (add, del): (Act, Option<Act>)) -> i32 {
    let t = ui.t;
    let Some(k) = crate::widgetkind::get(&wv.kind) else { return 0 };
    let (bw, bh) = k.sizes[0];
    let cell = R::new(px, y, pw, bh + 40);
    tile_art(ui, st, cell, wv);
    ui.zone(cell, add.clone(), Cur::Pointer);
    if ui.hover(cell) {
        ui.cv.outline(cell.inset(-1), t.red, 2);
    }
    let right = if del.is_some() { 24 + 30 } else { 24 };
    let lw = (cell.w - right - 112).max(0);
    // the default size of the card, as the catalogue of the design shows it
    let label = ui.f.elide(PX, &format!("{label} · {bw} × {bh}"), lw);
    ui.text_in(PX, R::new(cell.x + 12, cell.y + 4, lw, 18), &label, t.text);
    ui.button(R::new(cell.right() - right - 104, cell.y + 3, 100, 22), "добавить", "plus", Tone::Plain, false, true, add);
    if let Some(d) = del {
        let b = R::new(cell.right() - 28, cell.y + 4, 22, 22);
        ui.button(b, "", "close", Tone::Ghost, false, true, d);
    }
    bh + 40 + 8
}
