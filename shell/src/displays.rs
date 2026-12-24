// Экраны (настройки → экраны): расположение мышкой, разрешение, частота, масштаб, поворот, VRR.
// Состояние берём у niri (IPC Outputs), применяем записью ~/.config/neri/niri/outputs.kdl —
// niri перечитывает конфиг сам. После применения 15 с на «оставить», иначе откат.

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use serde_json::Value;
use std::cell::Cell;
use std::time::{Duration, Instant};

const REVERT_S: u64 = 15;
const SCALES: &[f64] = &[1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
const TRANSFORMS: &[&str] = &["normal", "90", "180", "270"];

#[derive(Clone, Default, PartialEq)]
pub struct Mode {
    pub w: i32,
    pub h: i32,
    pub mhz: i32,
    pub pref: bool,
}

#[derive(Clone, Default)]
pub struct Out {
    pub name: String,
    pub desc: String,
    /// серийный номер монитора (по нему профиль узнаёт его на другом порту), пусто — не сообщил
    pub serial: String,
    pub mm: (i64, i64),
    pub modes: Vec<Mode>,
    pub mode: usize,
    pub on: bool,
    /// включён в niri сейчас (on — с правками до «применить»): бар есть только на таких
    pub live: bool,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub transform: String,
    pub vrr_ok: bool,
    /// 0 выкл, 1 всегда, 2 в играх (on-demand: только когда на экране окно с правилом VRR)
    pub vrr: u8,
}

impl Out {
    fn cur(&self) -> Mode {
        self.modes.get(self.mode).cloned().unwrap_or_default()
    }
    /// логический размер: режим с поворотом, делённый на масштаб
    pub fn size(&self) -> (i32, i32) {
        let m = self.cur();
        let (w, h) = if matches!(self.transform.as_str(), "90" | "270" | "flipped-90" | "flipped-270") { (m.h, m.w) } else { (m.w, m.h) };
        ((w as f64 / self.scale).round() as i32, (h as f64 / self.scale).round() as i32)
    }
}

#[derive(Default)]
pub struct Disp {
    pub outs: Vec<Out>,
    pub sel: usize,
    /// есть правки, ещё не применённые
    pub edited: bool,
    /// откуда начали тащить экран
    pub drag: Option<(i32, i32)>,
    /// прежний outputs.kdl (None — его не было) и когда откатить
    pub revert: Option<(Option<String>, Instant)>,
    pub reload_at: Option<Instant>,
    /// расклад применён транзакцией композитора и ещё не записан в outputs.kdl: этот текст пишется на «оставить»
    pub tx_kdl: Option<String>,
    /// набор мониторов, виденный в прошлый раз (подключили или отключили — набор другой); None — событий ещё не было
    pub seen_set: Option<String>,
    /// wl-mirror повторяет экран (проверяется при открытии страницы, не в каждом кадре)
    pub mirror: bool,
    /// wl-mirror установлен (тоже при открытии: картинки shot не зависят от машины)
    pub mirror_ok: bool,
    /// масштаб схемы и её начало (замирают, пока тащим)
    view: Cell<(f64, f64, f64)>,
}

fn path() -> std::path::PathBuf {
    crate::dirs::niri_dir().join("outputs.kdl")
}

// ── откат, переживающий падение шелла (K-03) ───────────────────────────────
// До применения новой раскладки в папку состояния пишется «ожидающий откат»: что лежало в outputs.kdl и когда истекают
// REVERT_S секунд. «Оставить» и «вернуть» его стирают. Остался он — значит, раскладку не подтвердили (шелл упал,
// перезапустили, вышли): при следующем запуске шелла, или раньше — сторожем `neri-shell display-recover`, который
// применяющий запускает отдельным процессом, раскладка возвращается сама. Откат по умолчанию, а не «как повезёт».

fn pending_path() -> std::path::PathBuf {
    crate::config::state_dir().join("pending-display-revert.json")
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// записать «ожидающий откат»: файл раскладки, его прежний текст (None — файла не было), крайний срок (unix-секунды)
pub fn pending_write_at(pending: &std::path::Path, file: &std::path::Path, prev: &Option<String>, deadline: u64) -> Result<(), String> {
    let v = serde_json::json!({ "file": file.to_string_lossy(), "prev": prev, "deadline": deadline });
    crate::config::write_state(pending, &v.to_string(), "the pending display revert")
}

fn pending_clear_at(pending: &std::path::Path) {
    if let Err(e) = std::fs::remove_file(pending) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("neri: the pending display revert could not be removed: {e}");
        }
    }
}

/// вернуть раскладку, если откат ждёт. `now`: None — безусловно (запуск шелла: прошлый запуск не подтвердил), Some — только когда срок
/// вышел (сторож). Ответ: Ok(Some(файл)) вернули, Ok(None) нечего или рано, Err — не вышло (откат остаётся: следующая попытка при запуске)
pub fn recover_at(pending: &std::path::Path, now: Option<u64>) -> Result<Option<String>, String> {
    let Ok(text) = std::fs::read_to_string(pending) else { return Ok(None) };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        // повреждён: вернуть нечего; оставлять его нельзя — он вечно мешал бы
        eprintln!("neri: the pending display revert is unreadable and was dropped");
        pending_clear_at(pending);
        return Ok(None);
    };
    if let Some(now) = now {
        if now < v["deadline"].as_u64().unwrap_or(0) {
            return Ok(None);
        }
    }
    let Some(file) = v["file"].as_str().map(std::path::PathBuf::from) else {
        pending_clear_at(pending);
        return Ok(None);
    };
    match v["prev"].as_str() {
        Some(t) => crate::config::write_state(&file, t, "the display layout could not be put back")?,
        None => match std::fs::remove_file(&file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("the display layout could not be put back: {e} ({})", file.display())),
        },
    }
    pending_clear_at(pending);
    Ok(Some(file.to_string_lossy().into_owned()))
}

/// `neri-shell display-recover`: сторож после применения (и вручную): откат, если срок вышел и «оставить» не нажали
pub fn recover_cli() -> i32 {
    match recover_at(&pending_path(), Some(unix_now())) {
        Ok(Some(f)) => {
            println!("the display layout was not confirmed in time and was put back: {f}");
            0
        }
        Ok(None) => 0,
        Err(e) => {
            eprintln!("neri: {e}");
            1
        }
    }
}

/// сторож: через REVERT_S + 5 с отдельный процесс (переживёт падение шелла) вернёт раскладку, если её так и не подтвердили
fn spawn_watchdog() {
    let Ok(exe) = std::env::current_exe() else { return };
    let _ = std::process::Command::new("setsid")
        .args(["-f", "sh", "-c", &format!("sleep {}; exec \"$0\" display-recover", REVERT_S + 5)])
        .arg(exe)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

fn transform_of(v: &str) -> String {
    let s = v.to_lowercase().replace('_', "");
    match s.strip_prefix("flipped") {
        Some(r) if !r.is_empty() => format!("flipped-{}", r.trim_start_matches('-')),
        _ => s,
    }
}

/// VRR «по запросу» по нашему файлу: niri в IPC его не показывает
fn on_demand() -> Vec<String> {
    let t = std::fs::read_to_string(path()).unwrap_or_default();
    let mut v = vec![];
    let mut cur = "";
    for l in t.lines().map(str::trim) {
        if let Some(n) = l.strip_prefix("output \"") {
            cur = n.split('"').next().unwrap_or("");
        } else if l.starts_with("variable-refresh-rate") && l.contains("on-demand=true") {
            v.push(cur.to_string());
        }
    }
    v
}

pub fn load() -> Vec<Out> {
    let Some(r) = crate::niri::request(&Value::String("Outputs".into())) else { return vec![] };
    let Some(m) = r.pointer("/Ok/Outputs").and_then(|v| v.as_object()) else { return vec![] };
    from_values(m.values())
}

/// экраны из ответа `Outputs` или события `OutputsChanged` (те же объекты)
pub fn from_values<'a>(vals: impl Iterator<Item = &'a Value>) -> Vec<Out> {
    let od = on_demand();
    let mut outs: Vec<Out> = vals
        .map(|o| {
            let s = |k: &str| o.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let modes: Vec<Mode> = o
                .get("modes")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .map(|m| Mode {
                            w: m["width"].as_i64().unwrap_or(0) as i32,
                            h: m["height"].as_i64().unwrap_or(0) as i32,
                            mhz: m["refresh_rate"].as_i64().unwrap_or(0) as i32,
                            pref: m["is_preferred"].as_bool().unwrap_or(false),
                        })
                        .collect()
                })
                .unwrap_or_default();
            let cur = o.get("current_mode").and_then(|v| v.as_u64()).map(|v| v as usize);
            let lg = o.get("logical").filter(|v| !v.is_null());
            let n = |k: &str| lg.and_then(|l| l.get(k)).and_then(|v| v.as_f64());
            Out {
                name: s("name"),
                desc: format!("{} {}", s("make"), s("model")).trim().to_string(),
                serial: s("serial"),
                mm: (o["physical_size"][0].as_i64().unwrap_or(0), o["physical_size"][1].as_i64().unwrap_or(0)),
                mode: cur.or_else(|| modes.iter().position(|m| m.pref)).unwrap_or(0),
                modes,
                on: cur.is_some() && lg.is_some(),
                live: cur.is_some() && lg.is_some(),
                x: n("x").unwrap_or(0.0) as i32,
                y: n("y").unwrap_or(0.0) as i32,
                scale: n("scale").unwrap_or(1.0),
                transform: transform_of(lg.and_then(|l| l["transform"].as_str()).unwrap_or("normal")),
                vrr_ok: o["vrr_supported"].as_bool().unwrap_or(false),
                vrr: if od.contains(&s("name")) { 2 } else { o["vrr_enabled"].as_bool().unwrap_or(false) as u8 },
            }
        })
        .collect();
    outs.sort_by(|a, b| (a.x, a.y, &a.name).cmp(&(b.x, b.y, &b.name)));
    outs
}

/// kdl для niri: включённые сдвинуты так, чтобы схема начиналась в 0,0
pub fn kdl(outs: &[Out]) -> String {
    let on: Vec<&Out> = outs.iter().filter(|o| o.on).collect();
    let mx = on.iter().map(|o| o.x).min().unwrap_or(0);
    let my = on.iter().map(|o| o.y).min().unwrap_or(0);
    let mut s = String::from("// neri: written by the shell (settings → screens). Changes there overwrite this file;\n// your own output tweaks go into user.kdl.\n");
    for o in outs {
        s += &format!("\noutput \"{}\" {{\n", o.name);
        if !o.on {
            s += "    off\n}\n";
            continue;
        }
        let m = o.cur();
        s += &format!("    mode \"{}x{}@{:.3}\"\n", m.w, m.h, m.mhz as f64 / 1000.0);
        s += &format!("    scale {}\n", o.scale);
        s += &format!("    transform \"{}\"\n", o.transform);
        s += &format!("    position x={} y={}\n", o.x - mx, o.y - my);
        match o.vrr {
            1 => s += "    variable-refresh-rate\n",
            2 => s += "    variable-refresh-rate on-demand=true\n",
            _ => {}
        }
        s += "}\n";
    }
    s
}

fn hz(mhz: i32) -> String {
    let v = mhz as f64 / 1000.0;
    if (v - v.round()).abs() < 0.05 {
        crate::tf!("{} Гц", "{} Hz", "{} Hz", v.round())
    } else {
        crate::tf!("{:.2} Гц", "{:.2} Hz", "{:.2} Hz", v)
    }
}

/// масштаб и начало схемы для области b
fn fit(d: &Disp, b: R) -> (f64, f64, f64) {
    let on: Vec<&Out> = d.outs.iter().filter(|o| o.on).collect();
    if on.is_empty() {
        return (0.1, 0.0, 0.0);
    }
    let x0 = on.iter().map(|o| o.x).min().unwrap() as f64;
    let y0 = on.iter().map(|o| o.y).min().unwrap() as f64;
    let x1 = on.iter().map(|o| o.x + o.size().0).max().unwrap() as f64;
    let y1 = on.iter().map(|o| o.y + o.size().1).max().unwrap() as f64;
    // запас по краям — чтобы было куда тащить
    let k = ((b.w as f64 - 40.0) / (x1 - x0)).min((b.h as f64 - 24.0) / (y1 - y0)) * 0.7;
    let ox = x0 - ((b.w as f64 / k) - (x1 - x0)) / 2.0;
    let oy = y0 - ((b.h as f64 / k) - (y1 - y0)) / 2.0;
    (k, ox, oy)
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let d = &st.disp;
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, "экраны — тащи мышкой, чтобы расставить");
    if d.outs.is_empty() {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "niri не ответил (NIRI_SOCKET?)", t.text_faint);
        return;
    }
    // режим экранов (как Super+P): только когда подключён второй экран
    if let Some(now) = mode_now(&d.outs, d.mirror) {
        let modes = [(DMode::Pc, "только этот", "screen"), (DMode::Extend, "расширить", "grid"), (DMode::Second, "только второй", "full"), (DMode::Duplicate, "повторить", "window")];
        let bw = (b.w - 3 * 6) / 4;
        for (i, (m, label, icon)) in modes.into_iter().enumerate() {
            let can = with_mode(&d.outs, m).is_some() && (m != DMode::Duplicate || d.mirror_ok);
            ui.button(R::new(b.x + i as i32 * (bw + 6), y, bw, 26), label, icon, Tone::Ghost, now == m, can && d.revert.is_none(), Act::Disp(m.act()));
        }
        y += 34;
    }
    // схема
    let mapr = R::new(b.x, y, b.w, 150);
    ui.cv.pxbox(mapr, &BoxStyle::new(t.code_bg, t.border));
    if d.drag.is_none() {
        d.view.set(fit(d, mapr));
    }
    let (k, ox, oy) = d.view.get();
    ui.cv.push_clip(R::new(mapr.x + 2, mapr.y + 2, mapr.w - 4, mapr.h - 4));
    for (i, o) in d.outs.iter().enumerate().filter(|(_, o)| o.on) {
        let (w, h) = o.size();
        let r = R::new(mapr.x + ((o.x as f64 - ox) * k) as i32, mapr.y + ((o.y as f64 - oy) * k) as i32, (w as f64 * k) as i32, (h as f64 * k) as i32);
        let sel = d.sel == i;
        let hov = ui.hover(r);
        ui.cv.pxbox(r, &BoxStyle::new(if sel { t.selection } else { t.surface }, if sel { t.ember } else if hov { t.red } else { t.border }).bevel(true).shadow(2));
        ui.cv.text_center(ui.f, PX, R::new(r.x, r.cy() - 18, r.w, 18), &o.name, if sel { t.text } else { t.text_dim });
        ui.cv.text_center(ui.f, PX, R::new(r.x, r.cy(), r.w, 18), &format!("{}×{}", o.cur().w, o.cur().h), if sel { t.text_dim } else { t.text_faint });
        ui.zone(r, Act::DispDrag(i), Cur::Grab);
    }
    ui.cv.pop_clip();
    y += 158;
    // выбор экрана кнопками (выключенные на схеме не видны)
    let n = d.outs.len() as i32;
    let bw = ((b.w - (n - 1) * 6) / n).min(180);
    for (i, o) in d.outs.iter().enumerate() {
        ui.button(R::new(b.x + i as i32 * (bw + 6), y, bw, 24), &o.name, if o.on { "screen" } else { "close" }, Tone::Ghost, d.sel == i, true, Act::DispSel(i));
    }
    y += 32;
    let Some(o) = d.outs.get(d.sel) else { return };
    let size = if o.mm.0 > 0 { format!(" · {}″", (((o.mm.0 * o.mm.0 + o.mm.1 * o.mm.1) as f64).sqrt() / 25.4).round()) } else { String::new() };
    ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 20), &format!("{}{}", o.desc, size), t.text_dim);
    y += 26;
    let half = (b.w - 12) / 2;
    let m = o.cur();
    crate::settings::opt_btn(ui, R::new(b.x, y, half, 26), "разрешение", &format!("{}×{}", m.w, m.h), Act::Disp("res"));
    crate::settings::opt_btn(ui, R::new(b.x + half + 12, y, half, 26), "частота", &hz(m.mhz), Act::Disp("hz"));
    y += 32;
    let crisp = (o.scale - o.scale.round()).abs() < 0.01;
    crate::settings::opt_btn(ui, R::new(b.x, y, half, 26), "масштаб", &format!("{}{}", o.scale, if crisp { "" } else { " ~" }), Act::Disp("scale"));
    let tr = if o.transform == "normal" { "нет".to_string() } else { format!("{}°", o.transform.trim_start_matches("flipped-")) };
    crate::settings::opt_btn(ui, R::new(b.x + half + 12, y, half, 26), "поворот", &tr, Act::Disp("transform"));
    y += 34;
    ui.toggle(R::new(b.x, y, half, 26), "включён", "", o.on, Act::Disp("on"));
    // бар — сразу, без «применить»: это настройка шелла, а не niri (#8)
    // по экранам, что включены в niri сейчас (выключенный бар не держит)
    let live = live_names(&d.outs);
    let bar = crate::bar::shown_on(&st.set.bar_outputs, &live, &o.name);
    if o.vrr_ok {
        let v = ["выкл", "всегда", "в играх"][o.vrr.min(2) as usize];
        crate::settings::opt_btn(ui, R::new(b.x + half + 12, y, half, 26), "VRR", v, Act::Disp("vrr"));
    } else {
        ui.text_in(PX, R::new(b.x + half + 38, y + 2, half - 26, 20), "VRR не поддерживается", t.text_faint);
    }
    y += 30;
    if o.live && live.len() > 1 {
        ui.toggle(R::new(b.x, y, half, 26), "бар на этом экране", "", bar, Act::Disp("bar"));
        y += 30;
    }
    // один монитор на двух кабелях: niri видит два экрана рядом
    let twin = o.on && d.outs.iter().any(|x| x.name != o.name && x.on && x.mm == o.mm && o.mm.0 > 0 && x.modes == o.modes);
    if twin {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "похоже, это тот же монитор на втором кабеле — выключи один", t.ember);
        y += 22;
    }
    ui.text_in(PX, R::new(b.x, y, b.w, 20), if crisp { "масштаб целый — пиксели чёткие" } else { "дробный масштаб размывает пиксельный шрифт" }, if crisp { t.text_faint } else { t.ember });
    // применить / откат
    let by = b.bottom() - 28;
    if let Some((_, at)) = &d.revert {
        let left = at.saturating_duration_since(Instant::now()).as_secs();
        ui.text_in(PX, R::new(b.x, by, b.w - 260, 28), &crate::tf!("оставить? откат через {} с", "keep it? reverting in {} s", "manter? revertendo em {} s", left), t.ember);
        ui.button(R::new(b.right() - 250, by, 120, 28), "вернуть", "reboot", Tone::Plain, false, true, Act::Disp("revert"));
        ui.button(R::new(b.right() - 120, by, 120, 28), "оставить", "check", Tone::Primary, false, true, Act::Disp("keep"));
    } else {
        ui.button(R::new(b.right() - 250, by, 120, 28), "сбросить", "reboot", Tone::Plain, false, d.edited, Act::Disp("reset"));
        ui.button(R::new(b.right() - 120, by, 120, 28), "применить", "check", Tone::Primary, false, d.edited, Act::Disp("apply"));
    }
}

fn live_names(outs: &[Out]) -> Vec<String> {
    outs.iter().filter(|o| o.live).map(|o| o.name.clone()).collect()
}

/// новый barOutputs после щелчка по экрану name (all — экраны сейчас); None — не меняется
fn bar_toggle(all: &[String], list: &[String], name: &str) -> Option<Vec<String>> {
    let mut on: Vec<String> = all.iter().filter(|n| crate::bar::shown_on(list, all, n)).cloned().collect();
    if on.iter().any(|n| n == name) {
        if on.len() == 1 {
            return None;
        }
        on.retain(|n| n != name);
    } else {
        on.push(name.to_string());
    }
    Some(if all.iter().all(|n| on.contains(n)) { vec![] } else { on })
}

impl App {
    /// бар на экране i: вкл/выкл. Список хранит экраны с баром; все — пустой список.
    /// Последний бар не убирается: без экранов из списка он и так вернулся бы на все
    fn disp_bar(&mut self, i: usize) {
        let all = live_names(&self.st.disp.outs);
        let Some(name) = self.st.disp.outs.get(i).map(|o| o.name.clone()).filter(|n| all.contains(n)) else { return };
        if let Some(l) = bar_toggle(&all, &self.st.set.bar_outputs, &name) {
            self.st.set.bar_outputs = l;
            self.settings_changed();
        }
    }

    pub fn disp_open(&mut self) {
        self.st.disp.mirror = mirroring();
        self.st.disp.mirror_ok = has_mirror();
        if self.st.disp.revert.is_none() {
            self.st.disp.outs = load();
            self.st.disp.edited = false;
            self.st.disp.sel = self.st.disp.sel.min(self.st.disp.outs.len().saturating_sub(1));
        }
    }

    pub fn disp_click(&mut self, a: &Act) {
        if let Act::Disp(op) = a {
            if let Some(k) = op.strip_prefix("mode-") {
                self.display_mode(k);
                return;
            }
            // в панели режимов: «оставить» закрывает её
            if *op == "keep" && self.st.modal == Some(crate::app::Modal::Displays) {
                self.disp_confirm();
                self.close_modal();
                return;
            }
        }
        let d = &mut self.st.disp;
        let n_on = d.outs.iter().filter(|x| x.on).count();
        match a {
            Act::DispSel(i) | Act::DispDrag(i) => d.sel = *i,
            Act::Disp(op) => {
                let i = d.sel;
                if let Some(o) = d.outs.get_mut(i) {
                    let m = o.cur();
                    match *op {
                        "res" => {
                            let mut rs: Vec<(i32, i32)> = vec![];
                            for x in &o.modes {
                                if !rs.contains(&(x.w, x.h)) {
                                    rs.push((x.w, x.h));
                                }
                            }
                            rs.sort_by_key(|r| -(r.0 * r.1));
                            let j = rs.iter().position(|r| *r == (m.w, m.h)).map(|j| (j + 1) % rs.len()).unwrap_or(0);
                            let (w, h) = rs[j];
                            // та же частота, если есть, иначе самая высокая
                            let same = o.modes.iter().position(|x| x.w == w && x.h == h && (x.mhz - m.mhz).abs() < 500);
                            let best = o.modes.iter().enumerate().filter(|(_, x)| x.w == w && x.h == h).max_by_key(|(_, x)| x.mhz).map(|(j, _)| j);
                            o.mode = same.or(best).unwrap_or(o.mode);
                        }
                        "hz" => {
                            let mut hs: Vec<(usize, i32)> = o.modes.iter().enumerate().filter(|(_, x)| x.w == m.w && x.h == m.h).map(|(j, x)| (j, x.mhz)).collect();
                            hs.sort_by_key(|h| -h.1);
                            let j = hs.iter().position(|h| h.0 == o.mode).map(|j| (j + 1) % hs.len()).unwrap_or(0);
                            o.mode = hs.get(j).map(|h| h.0).unwrap_or(o.mode);
                        }
                        "scale" => {
                            let j = SCALES.iter().position(|s| (s - o.scale).abs() < 0.01).map(|j| (j + 1) % SCALES.len()).unwrap_or(0);
                            o.scale = SCALES[j];
                        }
                        "transform" => {
                            let j = TRANSFORMS.iter().position(|s| *s == o.transform).map(|j| (j + 1) % TRANSFORMS.len()).unwrap_or(0);
                            o.transform = TRANSFORMS[j].into();
                        }
                        "vrr" if o.vrr_ok => o.vrr = (o.vrr + 1) % 3,
                        // последний экран не выключаем
                        "on" if !o.on || n_on > 1 => o.on = !o.on,
                        _ => {}
                    }
                }
                match *op {
                    "res" | "hz" | "scale" | "transform" | "vrr" | "on" => {
                        d.edited = true;
                        self.disp_unoverlap();
                    }
                    "apply" => self.disp_apply(),
                    "keep" => {
                        self.disp_confirm();
                        // «авто»-шрифт подстраивается под новый экран
                        if self.st.set.font_size == 0 {
                            self.apply_fonts();
                        }
                        let d = &mut self.st.disp;
                        d.reload_at = Some(Instant::now() + Duration::from_millis(600));
                    }
                    "revert" => self.disp_revert(),
                    "reset" => self.disp_open(),
                    "bar" => self.disp_bar(i),
                    _ => {}
                }
            }
            _ => {}
        }
        self.dirty(&SKind::Modal);
    }

    /// тащим экран по схеме: шаг экрана — dx/k, края липнут к соседям
    pub fn disp_drag(&mut self, i: usize, dx: f64, dy: f64) {
        let d = &mut self.st.disp;
        let Some(o) = d.outs.get(i) else { return };
        let (sx, sy) = *d.drag.get_or_insert((o.x, o.y));
        let (k, _, _) = d.view.get();
        let (w, h) = o.size();
        let mut nx = sx + (dx / k) as i32;
        let mut ny = sy + (dy / k) as i32;
        let near = (10.0 / k) as i32;
        for (j, b) in d.outs.iter().enumerate() {
            if j == i || !b.on {
                continue;
            }
            let (bw, bh) = b.size();
            for c in [b.x - w, b.x + bw, b.x, b.x + bw - w] {
                if (nx - c).abs() < near {
                    nx = c;
                }
            }
            for c in [b.y - h, b.y + bh, b.y, b.y + bh - h] {
                if (ny - c).abs() < near {
                    ny = c;
                }
            }
        }
        d.sel = i;
        d.outs[i].x = nx;
        d.outs[i].y = ny;
        d.edited = true;
        self.dirty(&SKind::Modal);
    }

    pub fn disp_drag_end(&mut self) {
        self.st.disp.drag = None;
        self.disp_unoverlap();
        self.dirty(&SKind::Modal);
    }

    /// сменился размер — соседи справа/снизу не должны наезжать
    fn disp_unoverlap(&mut self) {
        let outs = &mut self.st.disp.outs;
        for _ in 0..outs.len() {
            let mut moved = false;
            for a in 0..outs.len() {
                for b in 0..outs.len() {
                    if a == b || !outs[a].on || !outs[b].on {
                        continue;
                    }
                    let (aw, ah) = outs[a].size();
                    let (bw, bh) = outs[b].size();
                    let (ax, ay, bx, by) = (outs[a].x, outs[a].y, outs[b].x, outs[b].y);
                    if ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah && (bx, by) >= (ax, ay) {
                        // сдвигаем b в ту сторону, где перекрытие меньше
                        if ax + aw - bx <= ay + ah - by {
                            outs[b].x = ax + aw;
                        } else {
                            outs[b].y = ay + ah;
                        }
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
        }
    }

    fn disp_apply(&mut self) {
        let p = path();
        let prev = std::fs::read_to_string(&p).ok();
        let present: Vec<String> = self.st.disp.outs.iter().map(|o| o.name.clone()).collect();
        // отключённые сейчас мониторы не забываются: их блоки остаются в файле
        let text = crate::dispprof::kdl_keep(&kdl(&self.st.disp.outs), prev.as_deref(), &present);
        // композитор-форк: одним запросом, откат по таймеру внутри него (переживёт падение шелла), в файл — только на «оставить»
        if crate::dispprof::tx_supported() {
            match crate::dispprof::tx_apply(&text, (REVERT_S * 1000) as u32) {
                Ok(got) => {
                    let bad = crate::dispprof::mismatches(&self.st.disp.outs, &got);
                    if !bad.is_empty() {
                        self.toast_alert(&crate::tf!("экран включился не так, как просили", "a screen did not come up as asked", "uma tela não ficou como pedido"), &bad.join("; "));
                    }
                    self.st.disp.edited = false;
                    self.st.disp.tx_kdl = Some(text);
                    crate::txlog::note("screens", &format!("changed the screen layout (it goes back by itself in {REVERT_S} s unless kept)"), crate::txlog::Class::Partly, serde_json::json!({"kind": "displays", "previous": prev.clone()}));
                    self.st.disp.revert = Some((prev, Instant::now() + Duration::from_secs(REVERT_S)));
                }
                Err(m) => self.toast_alert("экраны не изменены", &crate::tf!("{}. Прежняя раскладка осталась", "{}. The previous layout stays", "{}. O layout anterior continua", m)),
            }
            return;
        }
        // сначала запись «как вернуть», потом сама раскладка: не получилось записать откат — раскладку не применяем
        // (без отката упавший шелл оставил бы нерабочий экран), и человек узнаёт, почему ничего не произошло
        if let Err(m) = pending_write_at(&pending_path(), &p, &prev, unix_now() + REVERT_S) {
            self.toast_alert("экраны не изменены", &crate::tf!("{}. Без записи об откате менять раскладку небезопасно", "{}. Changing the layout without a way back is not safe", "{}. Mudar o layout sem um caminho de volta não é seguro", m));
            return;
        }
        if let Err(m) = crate::config::write_state(&p, &text, "the display layout") {
            pending_clear_at(&pending_path());
            self.toast_alert("экраны не изменены", &crate::tf!("{}. Прежняя раскладка осталась", "{}. The previous layout stays", "{}. O layout anterior continua", m));
            return;
        }
        spawn_watchdog();
        crate::login::publish(&self.st.set);
        self.st.disp.edited = false;
        crate::txlog::note("screens", &format!("changed the screen layout (it goes back by itself in {REVERT_S} s unless kept)"), crate::txlog::Class::Partly, serde_json::json!({"kind": "displays", "previous": prev.clone()}));
        self.st.disp.revert = Some((prev, Instant::now() + Duration::from_secs(REVERT_S)));
    }

    /// «оставить»: раскладка принята, откат не нужен
    fn disp_confirm(&mut self) {
        crate::txlog::note("screens", "kept the new screen layout", crate::txlog::Class::Partly, serde_json::json!({"kind": "displays-kept"}));
        self.st.disp.revert = None;
        pending_clear_at(&pending_path());
        if let Some(text) = self.st.disp.tx_kdl.take() {
            crate::dispprof::tx_confirm();
            if let Err(m) = crate::config::write_state(&path(), &text, "the display layout") {
                self.toast_alert("экраны не сохранены", &crate::tf!("{}. Раскладка работает, но после перезапуска вернётся прежняя", "{}. The layout works now but the old one comes back after a restart", "{}. O layout funciona agora, mas o anterior volta após reiniciar", m));
            }
        }
        // набор мониторов запомнен: при следующем подключении этого же набора расклад вернётся сам
        let key = crate::dispprof::set_key(&self.st.disp.outs);
        if let Err(m) = crate::dispprof::profile_save_at(&crate::dispprof::profiles_path(), &key, crate::dispprof::snapshot(&self.st.disp.outs)) {
            eprintln!("neri: {m}");
        }
    }

    /// запуск шелла: откат, оставшийся от прошлого запуска, значит, раскладку не подтвердили (падение, перезапуск, выход)
    pub fn disp_recover_at_start(&mut self) {
        match recover_at(&pending_path(), None) {
            Ok(Some(_)) => self.notice_later("экраны вернулись как были", crate::i18n::tr("новую раскладку не подтвердили, и она отменена")),
            Ok(None) => {}
            Err(m) => self.notice_later("экраны не удалось вернуть", &crate::tf!("{}. Проверьте настройки экранов", "{}. Check the display settings", "{}. Verifique as configurações de tela", m)),
        }
    }

    fn disp_revert(&mut self) {
        let Some((prev, _)) = self.st.disp.revert.take() else { return };
        // повтор держался на wl-mirror: откат его останавливает; панель режимов показывает то, что вернулось
        if self.st.disp.mirror {
            mirror_stop();
            self.st.disp.mirror = false;
        }
        if self.st.modal == Some(crate::app::Modal::Displays) {
            self.close_modal();
        }
        let p = path();
        // транзакция композитора: файл не трогали, достаточно вернуть то, что было в памяти niri
        if self.st.disp.tx_kdl.take().is_some() {
            crate::dispprof::tx_revert();
            crate::txlog::note("screens", "the screen layout went back (it was not kept)", crate::txlog::Class::Partly, serde_json::json!({"kind": "displays-reverted"}));
            crate::login::publish(&self.st.set);
            self.st.disp.reload_at = Some(Instant::now() + Duration::from_millis(800));
            return;
        }
        let r = match &prev {
            Some(t) => crate::config::write_state(&p, t, "the display layout could not be put back"),
            None => match std::fs::remove_file(&p) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("the display layout could not be put back: {e} ({})", p.display())),
                _ => Ok(()),
            },
        };
        match r {
            // вернули: записи об откате больше нет; не вышло — она остаётся, следующий запуск или сторож попробуют снова
            Ok(()) => {
                pending_clear_at(&pending_path());
                crate::txlog::note("screens", "the screen layout went back (it was not kept)", crate::txlog::Class::Partly, serde_json::json!({"kind": "displays-reverted"}));
            }
            Err(m) => self.toast_alert("экраны не удалось вернуть", &crate::tf!("{}. Проверьте настройки экранов", "{}. Check the display settings", "{}. Verifique as configurações de tela", m)),
        }
        crate::login::publish(&self.st.set);
        self.st.disp.reload_at = Some(Instant::now() + Duration::from_millis(800));
    }

    /// niri сообщил экраны (при подключении потока, при подключении или отключении монитора, при смене режима).
    /// Набор изменился и такой набор уже настраивали (профиль) — расклад возвращается сам, без отсчёта: его когда-то оставили.
    pub fn outputs_changed(&mut self, list: &Value) {
        let Some(arr) = list.as_array() else { return };
        let live = from_values(arr.iter());
        let key = crate::dispprof::set_key(&live);
        let first = self.st.disp.seen_set.is_none();
        let changed = self.st.disp.seen_set.as_deref() != Some(key.as_str());
        self.st.disp.seen_set = Some(key.clone());
        // отсчёт «оставить?» идёт: это наше же изменение
        if self.st.disp.revert.is_some() {
            return;
        }
        if !self.st.disp.edited && matches!(self.st.modal, Some(crate::app::Modal::Settings) | Some(crate::app::Modal::Displays)) {
            self.st.disp.sel = self.st.disp.sel.min(live.len().saturating_sub(1));
            self.st.disp.outs = live.clone();
            self.dirty(&SKind::Modal);
        }
        if first || !changed {
            return;
        }
        let known = crate::dispprof::profiles_at(&crate::dispprof::profiles_path()).get(&key).cloned();
        let msg = match known {
            Some(p) => {
                let mut v = live.clone();
                if crate::dispprof::apply_profile(&mut v, &p) && self.disp_write_quiet(&v) {
                    Some((crate::i18n::tr("экраны вернулись как были"), crate::i18n::tr("этот набор мониторов уже настраивали: расклад применён")))
                } else {
                    None
                }
            }
            None if live.len() >= 2 => Some((crate::i18n::tr("новый экран"), crate::i18n::tr("настройте его: Super+P или настройки, экраны"))),
            None => None,
        };
        if let Some((a, b)) = msg {
            self.notice_later(a, b);
        }
    }

    /// записать расклад без отсчёта (знакомый набор): сначала в композитор, потом в файл; true — вышло
    fn disp_write_quiet(&mut self, v: &[Out]) -> bool {
        let prev = std::fs::read_to_string(path()).ok();
        let present: Vec<String> = v.iter().map(|o| o.name.clone()).collect();
        let text = crate::dispprof::kdl_keep(&kdl(v), prev.as_deref(), &present);
        if crate::dispprof::tx_supported() {
            if let Err(m) = crate::dispprof::tx_apply(&text, 0) {
                eprintln!("neri: the saved screen layout was refused: {m}");
                return false;
            }
        }
        match crate::config::write_state(&path(), &text, "the display layout") {
            Ok(()) => {
                crate::txlog::note("screens", "a known set of screens was plugged in: its saved layout was applied", crate::txlog::Class::Partly, serde_json::json!({"kind": "displays", "previous": prev}));
                self.st.disp.outs = v.to_vec();
                true
            }
            Err(m) => {
                eprintln!("neri: {m}");
                false
            }
        }
    }

    /// раз в тик: отсчёт отката и перечитывание после применения
    pub fn disp_tick(&mut self) {
        if let Some((_, at)) = &self.st.disp.revert {
            if Instant::now() >= *at {
                self.disp_revert();
            }
            self.dirty(&SKind::Modal);
        }
        if self.st.disp.reload_at.map(|t| Instant::now() >= t).unwrap_or(false) {
            self.st.disp.reload_at = None;
            self.disp_open();
            self.dirty(&SKind::Modal);
        }
    }
}

/// два экрана для `neri-shell shot settings:screens`
pub fn mock() -> Vec<Out> {
    let m = |w, h, mhz, pref| Mode { w, h, mhz, pref };
    vec![
        Out { name: "eDP-1".into(), desc: "Built-in 16\" QHD".into(), serial: String::new(), mm: (345, 215), modes: vec![m(2560, 1440, 165000, true), m(2560, 1440, 60000, false), m(1920, 1080, 144001, false)], mode: 0, on: true, live: true, x: 0, y: 0, scale: 1.0, transform: "normal".into(), vrr_ok: true, vrr: 2 },
        Out { name: "HDMI-A-1".into(), desc: "Dell P2419H".into(), serial: String::new(), mm: (527, 296), modes: vec![m(1920, 1080, 60000, true)], mode: 0, on: true, live: true, x: 2560, y: 180, scale: 1.25, transform: "normal".into(), vrr_ok: false, vrr: 0 },
    ]
}

#[cfg(test)]
mod tests {
    use super::bar_toggle;

    #[test]
    fn bar_screens() {
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let all = v(&["DP-1", "HDMI-A-1"]);
        // всё включено (пусто) → убрать с HDMI: только DP-1
        assert_eq!(bar_toggle(&all, &[], "HDMI-A-1"), Some(v(&["DP-1"])));
        // последний бар не убирается
        assert_eq!(bar_toggle(&all, &v(&["DP-1"]), "DP-1"), None);
        // вернуть на HDMI: снова все — пустой список
        assert_eq!(bar_toggle(&all, &v(&["DP-1"]), "HDMI-A-1"), Some(vec![]));
        // в списке только чужой экран (ноутбук без монитора): считается «все»
        assert_eq!(bar_toggle(&all, &v(&["eDP-1"]), "DP-1"), Some(v(&["HDMI-A-1"])));
    }
}

// ── режимы экранов, как Win+P (DM1a): только этот / расширить / только второй / повторить ──────────

/// встроенная панель ноутбука (по имени разъёма)
pub fn internal(name: &str) -> bool {
    ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DMode {
    /// только встроенный экран
    Pc,
    /// все экраны, выключенные встают справа
    Extend,
    /// только внешние (встроенный выключен)
    Second,
    /// повторить: как «расширить» плюс wl-mirror на внешнем показывает встроенный (DM1b, опыт)
    Duplicate,
}

impl DMode {
    pub fn key(self) -> &'static str {
        match self {
            DMode::Pc => "pc",
            DMode::Extend => "extend",
            DMode::Second => "second",
            DMode::Duplicate => "duplicate",
        }
    }
    /// действие кнопки на странице экранов
    pub fn act(self) -> &'static str {
        match self {
            DMode::Pc => "mode-pc",
            DMode::Extend => "mode-extend",
            DMode::Second => "mode-second",
            DMode::Duplicate => "mode-duplicate",
        }
    }
    pub fn of(k: &str) -> Option<DMode> {
        [DMode::Pc, DMode::Extend, DMode::Second, DMode::Duplicate].into_iter().find(|m| m.key() == k)
    }
}

/// главный экран: встроенная панель ноутбука, а без неё первый по расположению (у стола с двумя мониторами — левый)
pub fn main_idx(outs: &[Out]) -> Option<usize> {
    outs.iter().position(|o| internal(&o.name)).or(if outs.is_empty() { None } else { Some(0) })
}

/// экраны в режиме `m`; None — с этими экранами так нельзя (меньше двух).
/// Работает с любыми экранами: «этот» — главный (встроенный или первый), «второй» — все остальные.
/// Никогда не выключает все экраны.
pub fn with_mode(outs: &[Out], m: DMode) -> Option<Vec<Out>> {
    let main = main_idx(outs)?;
    if outs.len() < 2 {
        return None;
    }
    let mut v = outs.to_vec();
    match m {
        DMode::Pc => v.iter_mut().enumerate().for_each(|(i, o)| o.on = i == main),
        DMode::Second => v.iter_mut().enumerate().for_each(|(i, o)| o.on = i != main),
        DMode::Extend | DMode::Duplicate => {
            let mut right = v.iter().filter(|o| o.on).map(|o| o.x + o.size().0).max().unwrap_or(0);
            for o in v.iter_mut().filter(|o| !o.on) {
                o.on = true;
                o.x = right;
                o.y = 0;
                right += o.size().0;
            }
        }
    }
    Some(v)
}

/// какой режим сейчас (для галочки); повтор виден только по запущенному wl-mirror
pub fn mode_now(outs: &[Out], mirror: bool) -> Option<DMode> {
    let main = main_idx(outs)?;
    if outs.len() < 2 {
        return None;
    }
    let main_on = outs[main].on;
    let other_on = outs.iter().enumerate().any(|(i, o)| i != main && o.on);
    Some(match (main_on, other_on) {
        (true, false) => DMode::Pc,
        (false, true) => DMode::Second,
        _ if mirror => DMode::Duplicate,
        _ => DMode::Extend,
    })
}

pub fn has_mirror() -> bool {
    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join("wl-mirror").is_file())).unwrap_or(false)
}

const MIRROR_TAG: &str = "--fullscreen-output";

pub fn mirroring() -> bool {
    std::process::Command::new("pgrep").args(["-f", &format!("wl-mirror.*{MIRROR_TAG}")]).stdout(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

fn mirror_stop() {
    let _ = std::process::Command::new("pkill").args(["-f", &format!("wl-mirror.*{MIRROR_TAG}")]).status();
}

impl App {
    /// экраны в режим `m` через обычное «применить» (откат ждёт «оставить»); повтор — wl-mirror на каждом внешнем
    pub fn apply_mode(&mut self, outs: &[Out], m: DMode) -> bool {
        let Some(v) = with_mode(outs, m) else { return false };
        mirror_stop();
        // a «keep?» countdown is still running: the state to go back to stays the ORIGINAL one (not the one just tried)
        let orig = self.st.disp.revert.take();
        self.st.disp.outs = v;
        self.disp_apply();
        if let Some((prev, at)) = orig {
            match self.st.disp.revert.as_mut() {
                Some((p, _)) => *p = prev,
                // the new layout could not be applied: the earlier countdown goes on, with its own way back
                None => self.st.disp.revert = Some((prev, at)),
            }
        }
        // the way back on disk is the ORIGINAL one as well (a compositor transaction keeps it in the compositor)
        if let (Some((p, at)), None) = (&self.st.disp.revert, &self.st.disp.tx_kdl) {
            let left = at.saturating_duration_since(Instant::now()).as_secs();
            let _ = pending_write_at(&pending_path(), &path(), p, unix_now() + left);
        }
        if m == DMode::Duplicate {
            // встроенный (источник) показывается во весь экран на каждом внешнем
            if let Some(src) = main_idx(outs).map(|i| outs[i].name.clone()) {
                for o in outs.iter().filter(|o| o.name != src) {
                    let _ = std::process::Command::new("setsid").args(["-f", "wl-mirror", "--fullscreen", MIRROR_TAG, &o.name, &src]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
                }
            }
        }
        self.st.disp.mirror = m == DMode::Duplicate;
        true
    }

    /// режим по имени (IPC `display X`, кнопки страницы экранов): со страницы — остаётся на ней (там «оставить?»),
    /// иначе открывается панель режимов и спрашивает там
    pub fn display_mode(&mut self, k: &str) {
        if k == "settings" {
            self.open_settings_tab("screens");
            return;
        }
        let Some(m) = DMode::of(k) else { return };
        if self.st.modal == Some(crate::app::Modal::Settings) {
            let outs = load();
            self.apply_mode(&outs, m);
            self.dirty(&SKind::Modal);
            return;
        }
        if self.st.modal != Some(crate::app::Modal::Displays) {
            self.open_display_modes();
        }
        self.dm_pick(m);
    }
}

#[cfg(test)]
mod mode_tests {
    use super::*;

    fn out(name: &str, on: bool, x: i32) -> Out {
        Out { name: name.into(), modes: vec![Mode { w: 1920, h: 1080, mhz: 60000, pref: true }], on, live: on, x, scale: 1.0, transform: "normal".into(), ..Default::default() }
    }

    #[test]
    fn the_four_modes_from_two_screens() {
        let two = vec![out("eDP-1", true, 0), out("HDMI-A-1", false, 0)];
        let on = |v: Vec<Out>| v.iter().filter(|o| o.on).map(|o| o.name.clone()).collect::<Vec<_>>();
        assert_eq!(on(with_mode(&two, DMode::Pc).unwrap()), ["eDP-1"]);
        assert_eq!(on(with_mode(&two, DMode::Second).unwrap()), ["HDMI-A-1"]);
        let ext = with_mode(&two, DMode::Extend).unwrap();
        assert_eq!(on(ext.clone()), ["eDP-1", "HDMI-A-1"]);
        assert_eq!(ext[1].x, 1920, "the screen that was off goes to the right");
        assert_eq!(mode_now(&two, false), Some(DMode::Pc));
        assert_eq!(mode_now(&vec![out("eDP-1", true, 0)], false), None, "one screen: no mode row");
        assert_eq!(mode_now(&vec![out("DP-1", true, 0)], false), None, "one desktop screen: no mode row");
    }

    #[test]
    fn never_zero_screens_and_nothing_to_choose_alone() {
        for one in [vec![out("eDP-1", true, 0)], vec![out("DP-1", true, 0)]] {
            for m in [DMode::Pc, DMode::Extend, DMode::Second, DMode::Duplicate] {
                assert!(with_mode(&one, m).is_none(), "{m:?} with one screen ({})", one[0].name);
            }
        }
        // a desktop with two monitors has the same four modes: the first one is the main screen
        let desktop = vec![out("DP-1", true, 0), out("DP-2", false, 0)];
        let on = |v: Vec<Out>| v.iter().filter(|o| o.on).map(|o| o.name.clone()).collect::<Vec<_>>();
        assert_eq!(on(with_mode(&desktop, DMode::Pc).unwrap()), ["DP-1"]);
        assert_eq!(on(with_mode(&desktop, DMode::Second).unwrap()), ["DP-2"]);
        assert_eq!(mode_now(&desktop, false), Some(DMode::Pc));
        for set in [vec![out("eDP-1", false, 0), out("DP-1", false, 0)], vec![out("eDP-1", true, 0), out("DP-1", true, 1920)]] {
            for m in [DMode::Pc, DMode::Extend, DMode::Second, DMode::Duplicate] {
                if let Some(v) = with_mode(&set, m) {
                    assert!(v.iter().any(|o| o.on), "{m:?} switched every screen off");
                }
            }
        }
    }
}

#[cfg(test)]
mod pending_tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        neri_px::paths::private_tmp(name).unwrap()
    }

    #[test]
    fn an_unconfirmed_layout_is_put_back_at_start() {
        let d = dir("disp-pending-1");
        let (pend, kdl_f) = (d.join("pending.json"), d.join("outputs.kdl"));
        std::fs::write(&kdl_f, "output \"DP-1\" { off }\n").unwrap(); // the layout that was tried
        pending_write_at(&pend, &kdl_f, &Some("output \"DP-1\" { scale 1 }\n".into()), 100).unwrap();
        assert_eq!(recover_at(&pend, None).unwrap(), Some(kdl_f.to_string_lossy().into_owned()));
        assert_eq!(std::fs::read_to_string(&kdl_f).unwrap(), "output \"DP-1\" { scale 1 }\n");
        assert!(!pend.exists(), "the record goes away once it is done");
        // nothing waiting: nothing happens
        assert_eq!(recover_at(&pend, None).unwrap(), None);
        crate::config::rm_dir(&d);
    }

    #[test]
    fn a_layout_that_had_no_file_before_loses_it_again() {
        let d = dir("disp-pending-2");
        let (pend, kdl_f) = (d.join("pending.json"), d.join("outputs.kdl"));
        std::fs::write(&kdl_f, "x").unwrap();
        pending_write_at(&pend, &kdl_f, &None, 100).unwrap();
        recover_at(&pend, None).unwrap();
        assert!(!kdl_f.exists());
        crate::config::rm_dir(&d);
    }

    #[test]
    fn the_watchdog_waits_for_the_deadline() {
        let d = dir("disp-pending-3");
        let (pend, kdl_f) = (d.join("pending.json"), d.join("outputs.kdl"));
        std::fs::write(&kdl_f, "new").unwrap();
        pending_write_at(&pend, &kdl_f, &Some("old".into()), 1000).unwrap();
        // 15 s window still open: the live shell is counting down, the watchdog does not touch it
        assert_eq!(recover_at(&pend, Some(999)).unwrap(), None);
        assert_eq!(std::fs::read_to_string(&kdl_f).unwrap(), "new");
        assert!(pend.exists());
        // the window is over and nobody pressed keep
        assert!(recover_at(&pend, Some(1000)).unwrap().is_some());
        assert_eq!(std::fs::read_to_string(&kdl_f).unwrap(), "old");
        crate::config::rm_dir(&d);
    }

    #[test]
    fn a_damaged_record_is_dropped_and_the_layout_left_alone() {
        let d = dir("disp-pending-4");
        let (pend, kdl_f) = (d.join("pending.json"), d.join("outputs.kdl"));
        std::fs::write(&kdl_f, "mine").unwrap();
        std::fs::write(&pend, "{ not json").unwrap();
        assert_eq!(recover_at(&pend, None).unwrap(), None);
        assert_eq!(std::fs::read_to_string(&kdl_f).unwrap(), "mine");
        assert!(!pend.exists());
        crate::config::rm_dir(&d);
    }

    #[test]
    fn a_failed_put_back_keeps_the_record_for_the_next_try() {
        let d = dir("disp-pending-5");
        let pend = d.join("pending.json");
        // the layout file sits under a plain file: it cannot be written
        std::fs::write(d.join("blocker"), "x").unwrap();
        let kdl_f = d.join("blocker/outputs.kdl");
        pending_write_at(&pend, &kdl_f, &Some("old".into()), 1).unwrap();
        assert!(recover_at(&pend, None).is_err());
        assert!(pend.exists(), "a record that could not be applied stays");
        crate::config::rm_dir(&d);
    }
}
