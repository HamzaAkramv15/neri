// niri по IPC-сокету: поток событий в отдельной нити, действия — короткими запросами.
//
// Сворачивание и «стол» делает шелл: свёрнутое окно уезжает на последний (пустой) стол и
// прячется из бара, «стол» — все окна плавают, заголовки рисует шелл. neri-niri (наш форк)
// узнаётся по версии: ему можно писать правила, которых нет у стокового (allow-tearing).

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc;

#[derive(Clone, Debug, Default)]
pub struct Layout {
    /// положение плитки (плавающей) в координатах стола
    pub pos: Option<(f64, f64)>,
    pub size: (f64, f64),
    /// колонка и место в ней (лента)
    pub col: Option<(u32, u32)>,
}

#[derive(Clone, Debug, Default)]
pub struct Win {
    pub id: u64,
    pub title: String,
    pub app_id: String,
    pub ws: Option<u64>,
    pub floating: bool,
    pub focused: bool,
    pub urgent: bool,
    pub ts: f64,
    pub layout: Layout,
    pub pid: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Ws {
    pub id: u64,
    pub idx: u32,
    pub name: Option<String>,
    pub output: String,
    pub active: bool,
    pub focused: bool,
    pub urgent: bool,
}

/// трансляция экрана (события niri Cast*, niri ≥ 25.11): что показывается и кому. Свои снимки
/// (grim шелла и neri-shot) сюда не попадают — см. `ours`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cast {
    pub stream: u64,
    pub session: u64,
    /// PipeWire (порталы: OBS, браузер, Discord) — такую niri умеет остановить; иначе wlr-screencopy
    pub pipewire: bool,
    pub active: bool,
    /// монитор или окно; оба пусты — цель ещё не выбрана
    pub output: String,
    pub window: Option<u64>,
    pub pw_node: Option<u32>,
    /// кто смотрит: имя процесса (wlr-screencopy) или программы из PipeWire (privacy.rs); пусто — не знаем
    pub who: String,
}

#[derive(Default)]
pub struct Niri {
    pub ws: Vec<Ws>,
    pub wins: Vec<Win>,
    pub casts: Vec<Cast>,
    pub kb_names: Vec<String>,
    pub kb_idx: usize,
    pub overview: bool,
    /// neri-niri: понимает наши правила (allow-tearing)
    pub neri: bool,
    /// форк умеет `show-only-in` (шторка для трансляций): уровень ≥ 4
    pub cast_only: bool,
    /// уровень форка (0 — сток): от него зависит, какие правила niri поймёт
    pub level: u32,
    pub stacking: bool,
    /// режим «стол» по столам (desk/modes.rs): общий режим — `stacking`, здесь исключения по имени стола
    pub desk_modes: crate::desk::modes::Modes,
    /// колонка, из которой окно ушло в плавающие: на обратном пути оно встаёт на своё место в ленте
    pub col_memo: Vec<(u64, u32)>,
    /// сток: окна, которые сделали плавающими мы, и спрятанные «свёрнутые»
    pub floated_by_us: Vec<u64>,
    pub hidden: Vec<u64>,
    pub min_order: Vec<u64>,
    /// окна, которые свернула кнопка «показать стол» (desk/tray.rs): вторым нажатием возвращаются
    pub show_back: Vec<u64>,
    /// откуда окно свернули: (окно, стол, где стояло плавающее). Возврат — на тот же стол и в то же место
    pub min_origin: Vec<Origin>,
    /// окна, которые мы уже послали на «свёрнутый» стол, но niri ещё не подтвердил
    parking: Vec<u64>,
    /// имена «свёрнутых» столов, которые мы уже просили дать (ответ ещё не пришёл)
    park_named: Vec<String>,
    /// последний обычный активный стол каждого монитора: сюда возвращаем, если на «свёрнутый» стол зашли
    last_ws: Vec<(String, u64)>,
    tx: Option<mpsc::Sender<Value>>,
}

/// откуда свернули: (окно, стол, место плавающего окна)
pub type Origin = (u64, u64, Option<(f64, f64)>);

/// имя стола, на котором лежат свёрнутые окна монитора `out`: у каждого монитора свой, начинается с «~»; в баре его нет
pub const PARK: &str = "~min-";
pub fn park_name(out: &str) -> String {
    format!("{PARK}{out}")
}

pub enum Ev {
    /// окно открылось впервые
    NewWindow(u64),
    KbSwitched,
    /// трансляции экрана поменялись
    Casts,
    /// экраны: подключили, отключили, поменялся режим (список объектов Output)
    Outputs(Value),
    Changed,
}

/// наш ли это форк и какой: уровень из версии «26.04-neri.N (rev)», N — сколько патчей в серии,
/// 0 — сток. Это запущенный niri (после сборки до перезахода работает ещё старый бинарь)
pub fn fork_level() -> u32 {
    let v = request(&json!("Version")).and_then(|v| v["Ok"]["Version"].as_str().map(str::to_string)).unwrap_or_default();
    // до переименования форк называл себя «26.04-yami.N»: уже собранный niri узнаём по обоим именам
    let Some(i) = v.find("neri").or_else(|| v.find("yami")) else { return 0 };
    // до уровней в версии: allow-tearing и realtime, три патча
    v[i + 4..].strip_prefix('.').and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(3)
}

/// уровень для rules.kdl: конфиг должен понять и запущенный niri, и тот, что будет после входа.
/// Форк выключен до следующего входа (`neri-niri.sh off` убирает ссылку ~/.local/bin/niri) — его
/// ключи сломали бы конфиг пакетному niri (тот стартовал бы со своим, без шелла): тогда 0.
/// Спрашивается при каждой записи, а не раз при старте: off мог случиться при живом шелле
pub fn config_level(running: u32) -> u32 {
    if next_login_fork() {
        running
    } else {
        0
    }
}

/// следующий вход — тоже neri-niri: `neri-niri.sh on` ставит ссылку niri в ~/.local/bin на сборку
fn next_login_fork() -> bool {
    std::fs::read_link(crate::config::home().join(".local/bin/niri")).map(|t| t.to_string_lossy().contains("/neri-niri/")).unwrap_or(false)
}

fn socket() -> Option<String> {
    std::env::var("NIRI_SOCKET").ok()
}

pub fn request(req: &Value) -> Option<Value> {
    let mut s = UnixStream::connect(socket()?).ok()?;
    let mut line = req.to_string();
    line.push('\n');
    s.write_all(line.as_bytes()).ok()?;
    let mut r = BufReader::new(s);
    let mut out = String::new();
    r.read_line(&mut out).ok()?;
    serde_json::from_str(&out).ok()
}

/// в фокусе игра или окно на весь экран: перезапуск шелла и панели подождут (для CLI и
/// обновлений — у шелла есть свой GameMode)
pub fn game_focused() -> bool {
    let Some(v) = request(&json!("FocusedWindow")) else { return false };
    let w = &v["Ok"]["FocusedWindow"];
    let id = w["app_id"].as_str().unwrap_or("");
    id.starts_with("steam_app_") || id == "gamescope" || id.ends_with(".exe") || w["is_fullscreen"].as_bool().unwrap_or(false)
}

/// нить: читает поток событий, при обрыве переподключается
pub fn spawn_stream(send: impl Fn(Value) + Send + 'static) {
    std::thread::Builder::new()
        .name("niri-events".into())
        .spawn(move || loop {
            if let Some(path) = socket() {
                if let Ok(mut s) = UnixStream::connect(path) {
                    if s.write_all(b"\"EventStream\"\n").is_ok() {
                        let r = BufReader::new(s);
                        for line in r.lines() {
                            let Ok(line) = line else { break };
                            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                                if v.get("Ok").is_none() {
                                    send(v);
                                }
                            }
                        }
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        })
        .ok();
}

fn parse_win(v: &Value) -> Win {
    let l = &v["layout"];
    let pair = |x: &Value| -> Option<(f64, f64)> { Some((x.get(0)?.as_f64()?, x.get(1)?.as_f64()?)) };
    Win {
        id: v["id"].as_u64().unwrap_or(0),
        title: v["title"].as_str().unwrap_or("").to_string(),
        app_id: v["app_id"].as_str().unwrap_or("").to_string(),
        ws: v["workspace_id"].as_u64(),
        floating: v["is_floating"].as_bool().unwrap_or(false),
        focused: v["is_focused"].as_bool().unwrap_or(false),
        urgent: v["is_urgent"].as_bool().unwrap_or(false),
        ts: ts_of(&v["focus_timestamp"]),
        pid: v["pid"].as_u64().map(|p| p as u32),
        layout: Layout {
            pos: pair(&l["tile_pos_in_workspace_view"]),
            size: pair(&l["tile_size"]).unwrap_or((0.0, 0.0)),
            col: l["pos_in_scrolling_layout"].get(0).and_then(|c| Some((c.as_u64()? as u32, l["pos_in_scrolling_layout"][1].as_u64()? as u32))),
        },
    }
}

fn ts_of(v: &Value) -> f64 {
    v["secs"].as_f64().unwrap_or(0.0) + v["nanos"].as_f64().unwrap_or(0.0) / 1e9
}

fn parse_ws(v: &Value) -> Ws {
    Ws {
        id: v["id"].as_u64().unwrap_or(0),
        idx: v["idx"].as_u64().unwrap_or(0) as u32,
        name: v["name"].as_str().map(|s| s.to_string()),
        output: v["output"].as_str().unwrap_or("").to_string(),
        active: v["is_active"].as_bool().unwrap_or(false),
        focused: v["is_focused"].as_bool().unwrap_or(false),
        urgent: v["is_urgent"].as_bool().unwrap_or(false),
    }
}

impl Niri {
    pub fn new() -> Niri {
        let (tx, rx) = mpsc::channel::<Value>();
        std::thread::Builder::new()
            .name("niri-act".into())
            .spawn(move || {
                while let Ok(mut a) = rx.recv() {
                    // перетаскивание окна: сдвиги, набежавшие за время запроса, — одним запросом
                    let mut later = None;
                    while let Ok(b) = rx.try_recv() {
                        match (a.get("MoveFloatingWindow"), b.get("MoveFloatingWindow")) {
                            (Some(x), Some(y)) if x["id"] == y["id"] && x["x"].get("AdjustFixed").is_some() && y["x"].get("AdjustFixed").is_some() => {
                                let f = |v: &Value, k: &str| v[k]["AdjustFixed"].as_f64().unwrap_or(0.0);
                                let id = x["id"].clone();
                                let (nx, ny) = (f(x, "x") + f(y, "x"), f(x, "y") + f(y, "y"));
                                a = json!({"MoveFloatingWindow": {"id": id, "x": {"AdjustFixed": nx}, "y": {"AdjustFixed": ny}}});
                            }
                            _ => {
                                later = Some(b);
                                break;
                            }
                        }
                    }
                    let r = request(&json!({ "Action": a }));
                    if let Some(Value::Object(m)) = r {
                        if let Some(e) = m.get("Err") {
                            eprintln!("niri: {a} → {e}");
                        }
                    }
                    if let Some(b) = later {
                        let _ = request(&json!({ "Action": b }));
                    }
                }
            })
            .ok();
        let mut n = Niri { tx: Some(tx), ..Default::default() };
        n.desk_modes = crate::desk::modes::Modes::load();
        n.stacking = std::fs::read_to_string(crate::config::state_dir().join("stacking")).map(|s| s.trim() == "1").unwrap_or(false);
        let lvl = fork_level();
        n.neri = lvl > 0;
        n.cast_only = lvl >= 4;
        n.level = lvl;
        n
    }

    pub fn act(&self, a: Value) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(a);
        }
    }

    // ── запросы ─────────────────────────────────────────────────────────────
    pub fn focused_output(&self) -> String {
        self.ws.iter().find(|w| w.focused).or(self.ws.first()).map(|w| w.output.clone()).unwrap_or_default()
    }
    pub fn active_ws(&self, output: &str) -> Option<&Ws> {
        self.ws.iter().find(|w| w.output == output && w.active)
    }
    pub fn focused_win(&self) -> Option<&Win> {
        self.wins.iter().find(|w| w.focused)
    }
    pub fn win(&self, id: u64) -> Option<&Win> {
        self.wins.iter().find(|w| w.id == id)
    }
    /// «стол» ли на этом рабочем столе: имя из таблицы режимов, иначе общий режим
    pub fn desk_on_ws(&self, ws: Option<u64>) -> bool {
        let name = ws.and_then(|i| self.ws.iter().find(|x| x.id == i)).and_then(|x| x.name.as_deref());
        self.desk_modes.effective(name, self.stacking) == crate::desk::modes::Mode::Desk
    }
    pub fn desk_on_win(&self, w: &Win) -> bool {
        self.desk_on_ws(w.ws)
    }
    /// хоть где-то «стол»: от этого зависит, нужны ли шеллу его поверхности и клавиши
    pub fn desk_any(&self) -> bool {
        self.stacking || self.desk_modes.any_desk()
    }
    /// задать режим рабочему столу (None — как общий). Безымянному стол сперва получает имя: режим хранится по имени
    pub fn set_ws_mode(&mut self, ws_id: u64, m: Option<crate::desk::modes::Mode>) {
        let Some(ws) = self.ws.iter().find(|x| x.id == ws_id).cloned() else { return };
        let name = match ws.name.clone() {
            Some(n) => n,
            None if m.is_some() => {
                let taken: Vec<&str> = self.ws.iter().filter_map(|x| x.name.as_deref()).collect();
                let n = crate::desk::modes::Modes::fresh_name(&taken);
                self.act(json!({"SetWorkspaceName": {"name": n, "workspace": {"Id": ws_id}}}));
                if let Some(x) = self.ws.iter_mut().find(|x| x.id == ws_id) {
                    x.name = Some(n.clone());
                }
                n
            }
            None => return,
        };
        let was = self.desk_on_ws(Some(ws_id));
        self.desk_modes.set(&name, m);
        self.desk_modes.save();
        let now = self.desk_on_ws(Some(ws_id));
        if now && !was {
            self.float_ws(ws_id);
        } else if was && !now {
            self.tile_ws(ws_id);
        }
    }
    /// окна стола становятся плавающими (запоминая колонку)
    fn float_ws(&mut self, ws_id: u64) {
        let ids: Vec<(u64, Option<u32>)> = self.wins.iter().filter(|w| w.ws == Some(ws_id) && !w.floating && !self.is_min(w)).map(|w| (w.id, w.layout.col.filter(|c| c.1 == 1).map(|c| c.0))).collect();
        for (id, col) in ids {
            self.floated_by_us.push(id);
            if let Some(c) = col {
                self.col_memo.retain(|x| x.0 != id);
                self.col_memo.push((id, c));
            }
            self.act(json!({"ToggleWindowFloating": {"id": id}}));
        }
    }
    /// обратно в ленту: окна, которые плавающими сделали мы, встают в свои колонки (по возрастанию номера, чтобы сдвиги не мешали)
    fn tile_ws(&mut self, ws_id: u64) {
        let mut ids: Vec<u64> = self.wins.iter().filter(|w| w.ws == Some(ws_id) && w.floating && self.floated_by_us.contains(&w.id)).map(|w| w.id).collect();
        ids.sort_by_key(|id| self.col_memo.iter().find(|x| x.0 == *id).map(|x| x.1).unwrap_or(u32::MAX));
        for id in ids {
            self.act(json!({"ToggleWindowFloating": {"id": id}}));
            if let Some(c) = self.col_memo.iter().find(|x| x.0 == id).map(|x| x.1) {
                self.act(json!({"FocusWindow": {"id": id}}));
                self.act(json!({"MoveColumnToIndex": {"index": c as usize}}));
            }
            self.floated_by_us.retain(|x| *x != id);
            self.col_memo.retain(|x| x.0 != id);
        }
    }
    /// стол, на котором niri держит свёрнутые окна
    pub fn is_parked_ws(&self, ws: u64) -> bool {
        self.ws.iter().find(|x| x.id == ws).and_then(|x| x.name.as_deref()).is_some_and(|n| n.starts_with(PARK))
    }
    /// список свёрнутых — по правде niri: окно на «свёрнутом» столе свёрнуто (так оно остаётся свёрнутым и после перезапуска шелла),
    /// окно, которое оттуда ушло другим путём (обзор, мышь), уже нет
    fn sync_parked(&mut self) {
        let parked: Vec<(u64, bool)> = self.wins.iter().filter_map(|w| w.ws.map(|s| (w.id, self.is_parked_ws(s)))).collect();
        for (id, p) in parked {
            if p {
                self.parking.retain(|x| *x != id);
                if !self.hidden.contains(&id) {
                    self.hidden.push(id);
                    self.min_order.push(id);
                }
            } else if !self.parking.contains(&id) && self.hidden.contains(&id) {
                self.hidden.retain(|x| *x != id);
                self.min_order.retain(|x| *x != id);
                self.min_origin.retain(|x| x.0 != id);
            }
        }
    }
    pub fn is_min(&self, w: &Win) -> bool {
        self.hidden.contains(&w.id)
    }
    pub fn kb_short(&self) -> String {
        let n = self.kb_names.get(self.kb_idx).map(|s| s.to_lowercase()).unwrap_or_default();
        if n.starts_with("rus") {
            "RU".into()
        } else if n.starts_with("eng") {
            "EN".into()
        } else {
            n.chars().take(2).collect::<String>().to_uppercase()
        }
    }
    /// столы монитора для бара: занятые и активный; спрятанные (только свёрнутые) — нет
    pub fn bar_ws(&self, output: &str) -> Vec<Ws> {
        let mut v: Vec<Ws> = self
            .ws
            .iter()
            .filter(|ws| {
                if ws.output != output {
                    return false;
                }
                if ws.name.as_deref().is_some_and(|n| n.starts_with(PARK)) {
                    return false;
                }
                let live = self.wins.iter().any(|w| w.ws == Some(ws.id) && !self.is_min(w));
                let hidden = self.wins.iter().any(|w| w.ws == Some(ws.id) && self.hidden.contains(&w.id));
                ws.active || live || (!hidden && ws.name.is_some())
            })
            .cloned()
            .collect();
        v.sort_by_key(|w| w.idx);
        v
    }
    pub fn has_windows(&self, ws: u64) -> bool {
        self.wins.iter().any(|w| w.ws == Some(ws) && !self.is_min(w))
    }
    /// окна стола в порядке колонок, плавающие — после
    pub fn windows_on(&self, ws: u64) -> Vec<Win> {
        let mut v: Vec<Win> = self.wins.iter().filter(|w| w.ws == Some(ws) && !self.is_min(w)).cloned().collect();
        v.sort_by_key(|w| match w.layout.col {
            Some((c, t)) => c as u64 * 1000 + t as u64,
            None => 1_000_000 + w.id,
        });
        v
    }
    pub fn minimized(&self) -> Vec<Win> {
        let mut v: Vec<Win> = self.wins.iter().filter(|w| self.is_min(w)).cloned().collect();
        v.sort_by_key(|w| self.min_order.iter().position(|x| *x == w.id).unwrap_or(0));
        v
    }

    // ── действия ────────────────────────────────────────────────────────────
    pub fn close_window(&self, id: u64) {
        self.act(json!({"CloseWindow": {"id": id}}));
    }
    pub fn focus_ws(&self, ws: &Ws) {
        if ws.output != self.focused_output() {
            self.act(json!({"FocusMonitor": {"output": ws.output}}));
        }
        self.act(json!({"FocusWorkspace": {"reference": {"Id": ws.id}}}));
    }

    pub fn minimize(&mut self, id: u64) {
        let Some(w) = self.win(id).cloned() else { return };
        if self.is_min(&w) {
            return;
        }
        self.min_order.retain(|x| *x != id);
        self.min_order.push(id);
        let ws = w.ws.and_then(|i| self.ws.iter().find(|x| x.id == i));
        let out = ws.map(|x| x.output.clone()).unwrap_or_else(|| self.focused_output());
        // откуда: стол и место плавающего окна; стол без имени-«свёрнутого» (окно уже было где-то на свёрнутом столе — не запоминаем)
        self.min_origin.retain(|x| x.0 != id);
        if let Some(s) = w.ws.filter(|s| !self.is_parked_ws(*s)) {
            self.min_origin.push((id, s, if w.floating { w.layout.pos } else { None }));
        }
        // один именованный стол на монитор: niri держит его пустым, пока имя есть; если его ещё нет, имя получает последний (пустой) стол монитора
        let name = park_name(&out);
        if !self.ws.iter().any(|x| x.name.as_deref() == Some(name.as_str())) && !self.park_named.contains(&name) {
            let last = self.ws.iter().filter(|x| x.output == out).map(|x| x.idx).max().unwrap_or(1);
            self.park_named.push(name.clone());
            self.act(json!({"SetWorkspaceName": {"name": name, "workspace": {"Index": last}}}));
        }
        self.hidden.push(id);
        self.parking.push(id);
        self.act(json!({"MoveWindowToWorkspace": {"window_id": id, "reference": {"Name": name}, "focus": false}}));
    }
    pub fn restore(&mut self, id: u64) {
        let origin = self.min_origin.iter().find(|x| x.0 == id).cloned();
        self.min_order.retain(|x| *x != id);
        self.hidden.retain(|x| *x != id);
        self.min_origin.retain(|x| x.0 != id);
        self.parking.retain(|x| *x != id);
        // на свой стол, если он ещё есть, иначе на активный стол монитора в фокусе
        let target = match origin.as_ref().filter(|o| self.ws.iter().any(|x| x.id == o.1)) {
            Some(o) => json!({"Id": o.1}),
            None => {
                let out = self.focused_output();
                json!({"Index": self.active_ws(&out).map(|w| w.idx).unwrap_or(1)})
            }
        };
        self.act(json!({"MoveWindowToWorkspace": {"window_id": id, "reference": target, "focus": false}}));
        if let Some((x, y)) = origin.and_then(|o| o.2) {
            self.act(json!({"MoveFloatingWindow": {"id": id, "x": {"Fixed": x}, "y": {"Fixed": y}}}));
        }
        self.act(json!({"FocusWindow": {"id": id}}));
    }
    pub fn restore_last(&mut self) {
        if let Some(w) = self.minimized().last() {
            let id = w.id;
            self.restore(id);
        }
    }
    /// окно группы вперёд: свёрнутое возвращается, остальное получает фокус
    pub fn toggle_minimize_or_focus(&mut self, id: u64) {
        let Some(w) = self.win(id).cloned() else { return };
        if self.is_min(&w) {
            self.restore(id);
        } else {
            self.act(json!({"FocusWindow": {"id": id}}));
        }
    }
    pub fn toggle_minimize(&mut self, id: u64) {
        let Some(w) = self.win(id).cloned() else { return };
        if self.is_min(&w) {
            self.restore(id);
        } else if w.focused {
            self.minimize(id);
        } else {
            self.act(json!({"FocusWindow": {"id": id}}));
        }
    }

    /// режим «стол» ↔ «лента»
    pub fn set_stacking(&mut self, on: bool) {
        self.stacking = on;
        let _ = crate::config::write_state(&crate::config::state_dir().join("stacking"), if on { "1\n" } else { "0\n" }, "the stacking-mode mark");
        if on {
            let ids: Vec<u64> = self.wins.iter().filter(|w| !w.floating && !self.is_min(w) && self.desk_on_win(w)).map(|w| w.id).collect();
            for id in ids {
                self.floated_by_us.push(id);
                self.act(json!({"ToggleWindowFloating": {"id": id}}));
            }
        } else {
            let ids: Vec<u64> = self.wins.iter().filter(|w| w.floating && self.floated_by_us.contains(&w.id)).map(|w| w.id).collect();
            for id in ids {
                self.act(json!({"ToggleWindowFloating": {"id": id}}));
            }
            self.floated_by_us.clear();
        }
    }

    // ── поток событий ───────────────────────────────────────────────────────
    pub fn handle(&mut self, ev: Value) -> Vec<Ev> {
        let mut out = vec![Ev::Changed];
        let Value::Object(m) = ev else { return out };
        let Some((k, d)) = m.into_iter().next() else { return out };
        match k.as_str() {
            "WorkspacesChanged" => {
                let fresh: Vec<Ws> = d["workspaces"].as_array().map(|a| a.iter().map(parse_ws).collect()).unwrap_or_default();
                // стол переименовали (тот же id, другое имя): режим едет за ним
                let mut moved = false;
                for n in &fresh {
                    if let (Some(old), Some(new)) = (self.ws.iter().find(|o| o.id == n.id).and_then(|o| o.name.clone()), n.name.as_deref()) {
                        if old != new {
                            self.desk_modes.rename(&old, new);
                            moved = true;
                        }
                    }
                }
                if moved {
                    self.desk_modes.save();
                }
                self.ws = fresh;
                self.ws.sort_by(|a, b| a.output.cmp(&b.output).then(a.idx.cmp(&b.idx)));
                let names: Vec<String> = self.ws.iter().filter_map(|w| w.name.clone()).collect();
                self.park_named.retain(|n| !names.contains(n));
                self.sync_parked();
            }
            "WorkspaceActivated" => {
                let id = d["id"].as_u64().unwrap_or(0);
                let focused = d["focused"].as_bool().unwrap_or(false);
                if let Some(out) = self.ws.iter().find(|w| w.id == id).map(|w| w.output.clone()) {
                    // на «свёрнутый» стол не пускаем: назад на прошлый обычный стол монитора (по событию, без таймеров)
                    if self.is_parked_ws(id) {
                        if focused {
                            let back = self.last_ws.iter().find(|x| x.0 == out).map(|x| json!({"Id": x.1})).unwrap_or(json!({"Index": 1}));
                            self.act(json!({"FocusWorkspace": {"reference": back}}));
                        }
                    } else {
                        self.last_ws.retain(|x| x.0 != out);
                        self.last_ws.push((out.clone(), id));
                    }
                    for w in self.ws.iter_mut() {
                        if w.output == out {
                            w.active = w.id == id;
                        }
                        if focused {
                            w.focused = w.id == id;
                        }
                    }
                }
            }
            "WorkspaceUrgencyChanged" => {
                let id = d["id"].as_u64().unwrap_or(0);
                if let Some(w) = self.ws.iter_mut().find(|w| w.id == id) {
                    w.urgent = d["urgent"].as_bool().unwrap_or(false);
                }
            }
            "WindowsChanged" => {
                self.wins = d["windows"].as_array().map(|a| a.iter().map(parse_win).collect()).unwrap_or_default();
                self.sync_parked();
            }
            "WindowOpenedOrChanged" => {
                let w = parse_win(&d["window"]);
                let known = self.wins.iter().any(|x| x.id == w.id);
                if w.focused {
                    for x in self.wins.iter_mut() {
                        x.focused = false;
                    }
                }
                if !known {
                    out.push(Ev::NewWindow(w.id));
                    // сток в режиме «стол»: новые окна тоже плавающие
                    if self.desk_on_ws(w.ws) && !w.floating {
                        self.floated_by_us.push(w.id);
                        self.act(json!({"ToggleWindowFloating": {"id": w.id}}));
                    }
                }
                if let Some(x) = self.wins.iter_mut().find(|x| x.id == w.id) {
                    *x = w;
                } else {
                    self.wins.push(w);
                }
                self.sync_parked();
            }
            "WindowClosed" => {
                let id = d["id"].as_u64().unwrap_or(0);
                self.wins.retain(|x| x.id != id);
                self.hidden.retain(|x| *x != id);
                self.parking.retain(|x| *x != id);
                self.min_origin.retain(|x| x.0 != id);
                self.floated_by_us.retain(|x| *x != id);
                self.min_order.retain(|x| *x != id);
                self.col_memo.retain(|x| x.0 != id);
            }
            "WindowFocusChanged" => {
                let id = d["id"].as_u64();
                for x in self.wins.iter_mut() {
                    x.focused = Some(x.id) == id;
                }
                // чужой запрос на фокус свёрнутому окну (уведомление, `niri msg`): окно возвращается, а не остаётся на «свёрнутом» столе
                if let Some(id) = id.filter(|i| self.hidden.contains(i) && !self.parking.contains(i)) {
                    self.restore(id);
                }
            }
            "WindowFocusTimestampChanged" => {
                let id = d["id"].as_u64().unwrap_or(0);
                if let Some(x) = self.wins.iter_mut().find(|x| x.id == id) {
                    x.ts = ts_of(&d["focus_timestamp"]);
                }
            }
            "WindowUrgencyChanged" => {
                let id = d["id"].as_u64().unwrap_or(0);
                if let Some(x) = self.wins.iter_mut().find(|x| x.id == id) {
                    x.urgent = d["urgent"].as_bool().unwrap_or(false);
                }
            }
            "WindowLayoutsChanged" => {
                if let Some(ch) = d["changes"].as_array() {
                    for c in ch {
                        let id = c[0].as_u64().unwrap_or(0);
                        let tmp = parse_win(&json!({"layout": c[1]}));
                        if let Some(x) = self.wins.iter_mut().find(|x| x.id == id) {
                            x.layout = tmp.layout;
                        }
                    }
                }
            }
            "KeyboardLayoutsChanged" => {
                let k = &d["keyboard_layouts"];
                self.kb_names = k["names"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
                self.kb_idx = k["current_idx"].as_u64().unwrap_or(0) as usize;
            }
            "KeyboardLayoutSwitched" => {
                self.kb_idx = d["idx"].as_u64().unwrap_or(0) as usize;
                out.push(Ev::KbSwitched);
            }
            "OverviewOpenedOrClosed" => {
                self.overview = d["is_open"].as_bool().unwrap_or(false);
            }
            // весь список — в начале потока, дальше по одной: началась (или сменилась) и кончилась
            "OutputsChanged" => out.push(Ev::Outputs(d["outputs"].clone())),
            "CastsChanged" => {
                let old = std::mem::take(&mut self.casts);
                self.casts = d["casts"].as_array().into_iter().flatten().filter_map(|c| cast_of(c, &old)).collect();
                out.push(Ev::Casts);
            }
            "CastStartedOrChanged" => {
                if let Some(c) = cast_of(&d["cast"], &self.casts) {
                    match self.casts.iter_mut().find(|x| x.stream == c.stream) {
                        Some(x) => *x = c,
                        None => self.casts.push(c),
                    }
                    out.push(Ev::Casts);
                }
            }
            "CastStopped" => {
                let id = d["stream_id"].as_u64();
                self.casts.retain(|x| Some(x.stream) != id);
                out.push(Ev::Casts);
            }
            _ => {}
        }
        out
    }
}

/// трансляция из события; свои (снимки шелла и neri-shot) — None. Имя смотрящего сохраняется из
/// прошлого состояния того же потока: PipeWire его не повторяет
fn cast_of(v: &Value, old: &[Cast]) -> Option<Cast> {
    let stream = v["stream_id"].as_u64()?;
    let pid = v["pid"].as_u64().map(|p| p as u32);
    if pid.is_some_and(ours) {
        return None;
    }
    let t = &v["target"];
    let mut c = Cast {
        stream,
        session: v["session_id"].as_u64().unwrap_or(0),
        pipewire: v["kind"].as_str() == Some("PipeWire"),
        active: v["is_active"].as_bool().unwrap_or(true),
        output: t["Output"]["name"].as_str().unwrap_or("").into(),
        window: t["Window"]["id"].as_u64(),
        pw_node: v["pw_node_id"].as_u64().map(|n| n as u32),
        who: pid.and_then(|p| std::fs::read_to_string(format!("/proc/{p}/comm")).ok()).map(|s| s.trim().to_string()).unwrap_or_default(),
    };
    if c.who.is_empty() {
        c.who = old.iter().find(|o| o.stream == stream && o.pw_node == c.pw_node).map(|o| o.who.clone()).unwrap_or_default();
    }
    Some(c)
}

/// снимок экрана от нас самих: процесс — шелл, neri-shot или их ребёнок (grim) — до трёх колен вверх
fn ours(pid: u32) -> bool {
    let me = std::process::id();
    let mut p = pid;
    for _ in 0..4 {
        if p == me || p <= 1 {
            return p == me;
        }
        let comm = std::fs::read_to_string(format!("/proc/{p}/comm")).unwrap_or_default();
        if matches!(comm.trim(), "neri-shell" | "neri-shot") {
            return true;
        }
        let stat = std::fs::read_to_string(format!("/proc/{p}/stat")).unwrap_or_default();
        // поле 4 — родитель; имя (поле 2) в скобках может содержать пробелы
        let Some(pp) = stat.rsplit_once(')').and_then(|(_, r)| r.split_whitespace().nth(1)?.parse().ok()) else { return false };
        p = pp;
    }
    false
}

#[cfg(test)]
mod park_tests {
    use super::*;

    fn world() -> Niri {
        let mut n = Niri::default();
        n.handle(json!({"WorkspacesChanged": {"workspaces": [
            {"id": 1, "idx": 1, "output": "DP-1", "is_active": true, "is_focused": true},
            {"id": 2, "idx": 2, "name": "~min-DP-1", "output": "DP-1"},
            {"id": 3, "idx": 3, "output": "DP-1"}]}}));
        n.handle(json!({"WindowsChanged": {"windows": [
            {"id": 10, "workspace_id": 1, "app_id": "a"}, {"id": 11, "workspace_id": 2, "app_id": "b"}]}}));
        n
    }

    #[test]
    fn a_window_on_the_parked_workspace_is_minimized_even_after_a_shell_restart() {
        let n = world();
        assert!(n.is_min(n.win(11).unwrap()), "found parked at start: minimized");
        assert!(!n.is_min(n.win(10).unwrap()));
        assert!(n.bar_ws("DP-1").iter().all(|w| w.id != 2), "the parked workspace is not in the bar");
    }

    #[test]
    fn a_window_moved_off_the_parked_workspace_by_hand_is_no_longer_minimized() {
        let mut n = world();
        n.handle(json!({"WindowOpenedOrChanged": {"window": {"id": 11, "workspace_id": 1, "app_id": "b"}}}));
        assert!(!n.is_min(n.win(11).unwrap()));
        assert!(n.minimized().is_empty());
    }

    #[test]
    fn minimize_is_pending_until_niri_confirms_and_remembers_the_origin() {
        let mut n = world();
        n.minimize(10);
        assert!(n.is_min(n.win(10).unwrap()), "minimized at once, before niri answers");
        n.handle(json!({"WindowOpenedOrChanged": {"window": {"id": 10, "workspace_id": 1, "app_id": "a"}}}));
        assert!(n.is_min(n.win(10).unwrap()), "an event from before the move must not undo it");
        assert_eq!(n.min_origin.iter().find(|x| x.0 == 10).map(|x| x.1), Some(1));
        n.handle(json!({"WindowOpenedOrChanged": {"window": {"id": 10, "workspace_id": 2, "app_id": "a"}}}));
        assert!(n.is_min(n.win(10).unwrap()));
        n.restore(10);
        assert!(!n.is_min(n.win(10).unwrap()) && n.min_origin.is_empty());
    }

    #[test]
    fn every_monitor_parks_on_its_own_workspace() {
        let mut n = Niri::default();
        n.handle(json!({"WorkspacesChanged": {"workspaces": [
            {"id": 1, "idx": 1, "output": "DP-1", "is_active": true, "is_focused": true},
            {"id": 5, "idx": 1, "output": "HDMI-A-1", "is_active": true}]}}));
        n.handle(json!({"WindowsChanged": {"windows": [{"id": 10, "workspace_id": 1}, {"id": 20, "workspace_id": 5}]}}));
        n.minimize(10);
        n.minimize(20);
        assert_eq!(n.park_named, [park_name("DP-1"), park_name("HDMI-A-1")], "one name per output, asked for once each");
        n.minimize(10);
        assert_eq!(n.park_named.len(), 2, "a second minimize does not ask again");
        assert_eq!(n.min_origin.iter().find(|x| x.0 == 20).map(|x| x.1), Some(5), "each window remembers its own monitor's workspace");
    }

    #[test]
    fn focus_on_a_parked_window_brings_it_back() {
        let mut n = world();
        n.handle(json!({"WindowFocusChanged": {"id": 11}}));
        assert!(!n.is_min(n.win(11).unwrap()), "someone asked niri to focus it: it is restored");
    }
}
