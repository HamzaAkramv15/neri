// Settings → widgets in the flat looks: pills (catalogue, on the desktop, backgrounds, layouts, scripts) and the catalogue of cards.

use crate::app::State;
use crate::gfx::{BoxStyle, R};
use crate::setcard::{self, Spec};
use crate::setchrome::{cap, pill};
use crate::ui::{Act, Cur, Ui};
use neri_px::font::PX;

/// which page of the widgets tab is open
#[derive(PartialEq, Clone, Copy)]
pub enum Page {
    Catalog,
    Desk,
    Designs,
    Panels,
    Layouts,
    Scripts,
}

pub fn page(st: &State) -> Page {
    if st.widget_gallery {
        Page::Designs
    } else if st.widget_panels {
        Page::Panels
    } else if st.widget_layouts {
        Page::Layouts
    } else if st.widget_scripts {
        Page::Scripts
    } else if st.widget_desk {
        Page::Desk
    } else {
        Page::Catalog
    }
}

/// the one-line description of a widget kind (the catalogue card)
fn about(id: &str) -> String {
    use crate::tf;
    match id {
        "clock" => tf!("Цифровое время, дата и день недели", "Digital time, date and day of the week", "Hora digital, data e dia da semana"),
        "graph" => tf!("Живой график: процессор, память, диск или температура", "A live graph of the processor, memory, disk or temperature", "Gráfico ao vivo de processador, memória, disco ou temperatura"),
        "net" => tf!("Скорость сети: приём и отдача", "Network speed: download and upload", "Velocidade da rede: download e upload"),
        "media" => tf!("Что играет: обложка, название и кнопки", "What is playing: cover, title and buttons", "O que toca: capa, título e botões"),
        "cal" => tf!("Календарь на месяц с листанием", "Monthly calendar with navigation", "Calendário mensal com navegação"),
        "weather" => tf!("Погода сейчас, без ключа API", "Current weather, no API key needed", "Clima agora, sem chave de API"),
        "bt" => tf!("Устройства Bluetooth и их заряд", "Bluetooth devices and their charge", "Dispositivos Bluetooth e a carga deles"),
        "script" => tf!("Вывод твоего скрипта на рабочем столе", "The output of your own script on the desktop", "A saída do seu script na área de trabalho"),
        "sky" => tf!("Небо: солнце, луна, погода и время", "The sky: sun, moon, weather and time", "O céu: sol, lua, clima e hora"),
        "vitals" => tf!("Процессор, память, диск и время работы", "Processor, memory, disk and uptime", "Processador, memória, disco e tempo ligado"),
        "battery" => tf!("Заряд, мощность и сколько осталось", "Charge, power draw and time left", "Carga, consumo e tempo restante"),
        "quick" => tf!("Быстрые переключатели: сеть, Bluetooth, ночной свет", "Quick switches: network, Bluetooth, night light", "Atalhos: rede, Bluetooth, luz noturna"),
        "year" => tf!("Год полосой: сколько уже прошло", "The year as a bar: how much has passed", "O ano em barra: quanto já passou"),
        "note" => tf!("Заметка, которая висит на столе", "A note that stays on the desktop", "Uma nota que fica na área de trabalho"),
        "countdown" => tf!("Сколько дней до события", "How many days until an event", "Quantos dias faltam para um evento"),
        "moon" => tf!("Фаза луны сегодня", "Today's moon phase", "A fase da lua de hoje"),
        "quote" => tf!("Короткая цитата, меняется каждый день", "A short quote that changes every day", "Uma citação curta que muda todo dia"),
        "week" => tf!("Неделя целиком: семь дней перед глазами", "The whole week: seven days at a glance", "A semana toda: sete dias à vista"),
        _ => String::new(),
    }
}

fn icon_of(id: &str) -> &'static str {
    match id {
        "clock" => "clock",
        "graph" => "chart",
        "net" => "net",
        "media" => "music",
        "cal" | "year" | "week" => "cal",
        "weather" => "cloudsun",
        "bt" => "bt",
        "script" => "term",
        "sky" => "sun",
        "vitals" => "cpu",
        "battery" => "bolt",
        "quick" => "grid",
        "note" => "pen",
        "countdown" => "timer",
        "moon" => "moon",
        _ => "text",
    }
}

/// the pills over the page; returns the y below them
pub fn pills(ui: &mut Ui, st: &State, b: R) -> i32 {
    let cur = page(st);
    let items: [(Page, &str, &str); 6] = [
        (Page::Catalog, "каталог", "widget_catalog"),
        (Page::Desk, "на столе", "widget_desk"),
        (Page::Designs, "дизайны", "widget_gallery"),
        (Page::Panels, "подложки", "widget_panels"),
        (Page::Layouts, "раскладки", "widget_layouts"),
        (Page::Scripts, "скрипты", "widget_scripts"),
    ];
    let mut x = b.x;
    for (p, name, key) in items {
        let label = cap((ui.tr)(name));
        let w = (ui.f.width(PX, &label) + 28).min(b.right() - x);
        let r = R::new(x, b.y, w, 28);
        let on = p == cur;
        pill(ui, r, &label, on);
        ui.note(neri_px::a11y::Role::Button, name, "", r, false, on, true, 0.0);
        if !on {
            ui.zone(r, Act::SCycle(key), Cur::Pointer);
        }
        x += w + 6;
    }
    b.y + 40
}

/// search, category and the grid of cards
pub fn catalog(ui: &mut Ui, st: &State, b: R, y0: i32) {
    let t = ui.t;
    let mut y = y0;
    let cat_w = 150;
    ui.field(R::new(b.x, y, b.w - cat_w - 10, 32), &st.wcat_field, "найти виджет…", st.field_focus == Some("wcat_q"), false, Act::SField("wcat_q"));
    // the category: a combo that opens a list under it
    let cr = R::new(b.right() - cat_w, y, cat_w, 32);
    let hov = ui.hover(cr);
    ui.cv.pxbox(cr, &BoxStyle { notch: 1, ..BoxStyle::new(if hov { t.surface_hi } else { t.surface.alpha(0.7) }, if hov { t.red.alpha(0.6) } else { t.border.alpha(0.6) }) });
    let cname = cap((ui.tr)(crate::widgetkind::CATS[st.wcat.min(4)]));
    ui.cv.text_in(ui.f, PX, R::new(cr.x + 12, cr.y, cr.w - 40, cr.h), &cname, t.text);
    ui.cv.icon_in("down", R::new(cr.right() - 28, cr.y, 22, cr.h), 2, t.text_dim);
    ui.zone(cr, Act::SCycle("wcat_open"), Cur::Pointer);
    y += 48;
    let cap_s = (ui.tr)("каталог").to_uppercase();
    ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 16), &cap_s, t.text_faint);
    y += 26;
    let q = neri_px::matchx::words(&st.wcat_field.text);
    let mut n = 0;
    for k in crate::widgetkind::REGISTRY.iter() {
        let name = (ui.tr)(k.name).to_string();
        if (st.wcat != 0 && crate::widgetkind::category(k.id) != st.wcat) || (!q.is_empty() && !neri_px::matchx::all_words_in(&name.to_lowercase(), &q)) {
            continue;
        }
        let cat = crate::widgetkind::category(k.id);
        let ink = [t.text_dim, t.red, t.ok, t.ember, t.warn][cat.min(4)];
        let tag = cap((ui.tr)(crate::widgetkind::CATS[cat]));
        let (w, h) = k.sizes[1];
        let have = st.set.widgets.iter().filter(|x| x.kind == k.id).count();
        let spec = Spec {
            icon: icon_of(k.id),
            name: &cap(&name),
            tag: &tag,
            tag_ink: ink,
            text: &about(k.id),
            meta: &format!("{w}×{h}"),
            button: &crate::tf!("Добавить на стол", "Add to desktop", "Adicionar à área"),
            act: Act::SWidgetAdd(k.id),
            badge: (have > 0).then(|| format!("×{have}")),
        };
        setcard::card(ui, setcard::slot(b.x, y, b.w, n), &spec);
        n += 1;
    }
    if n == 0 {
        neri_px::states::empty_state(ui, R::new(b.x, y, b.w, 150), "search", "ничего не нашлось", "", None);
        category_list(ui, st, cr);
        return;
    }
    // reserve the scroll length
    ui.cv.reach = ui.cv.reach.max(y + setcard::grid_h(n, b.w));
    category_list(ui, st, cr);
}

/// the open category list under the combo: a glass plate over the cards, the chosen row marked; a click anywhere else closes it
fn category_list(ui: &mut Ui, st: &State, cr: R) {
    if !st.wcat_open {
        return;
    }
    let t = ui.t;
    let page = R::new(0, 0, 4000, ui.cv.reach.max(2000));
    ui.zone(page, Act::SCycle("wcat_close"), Cur::Default);
    const ROW: i32 = 32;
    let n = crate::widgetkind::CATS.len().min(5) as i32;
    let pl = R::new(cr.x, cr.bottom() + 4, cr.w, n * ROW + 8);
    ui.cv.pxbox(pl, &BoxStyle { notch: 2, ..BoxStyle::new(t.panel, t.border).shadow(2) });
    for i in 0..n {
        let r = R::new(pl.x + 4, pl.y + 4 + i * ROW, pl.w - 8, ROW);
        let on = st.wcat == i as usize;
        let hov = ui.hover(r);
        if on || hov {
            ui.cv.pxbox(r, &BoxStyle { notch: 1, ..BoxStyle::new(if on { t.selection } else { t.surface_hi.alpha(0.6) }, crate::theme::CLEAR) });
        }
        let name = cap((ui.tr)(crate::widgetkind::CATS[i as usize]));
        ui.cv.text_in(ui.f, PX, R::new(r.x + 10, r.y, r.w - 20, r.h), &name, if on { t.text_hi } else { t.text });
        ui.zone(r, Act::SCycle(["wcat_0", "wcat_1", "wcat_2", "wcat_3", "wcat_4"][i as usize]), Cur::Pointer);
    }
}
