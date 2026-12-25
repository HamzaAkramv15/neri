// Звук через PulseAudio-совместимый слой PipeWire: `pactl subscribe` будит, `pactl -f json`
// отдаёт устройства, громкости и потоки программ. Эквалайзер — свой: parec снимает звук с
// монитора выхода, БПФ раскладывает на полосы. Пишет звук только пока его кто-то видит.

use crate::app::Msg;
use calloop::channel::Sender;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::OnceLock;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Dev {
    pub name: String,
    pub desc: String,
    pub vol: f64,
    pub muted: bool,
    /// разъёмы карты, куда сейчас можно переключиться (колонки, наушники), и выбранный
    pub ports: Vec<Port>,
    pub port: String,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Port {
    pub name: String,
    pub desc: String,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Stream {
    pub idx: u32,
    pub app: String,
    pub title: String,
    pub icon: String,
    pub vol: f64,
    pub muted: bool,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct AudioState {
    pub ready: bool,
    pub volume: f64,
    pub muted: bool,
    pub sink: String,
    pub sinks: Vec<Dev>,
    pub source: String,
    pub sources: Vec<Dev>,
    pub mic: f64,
    pub mic_muted: bool,
    pub streams: Vec<Stream>,
}

fn pactl_json(args: &[&str]) -> Value {
    // числа в JSON pactl пишет по локали (в ru_RU — «0,000000»): JSON ломается. Числа — по C,
    // названия устройств остаются на языке системы (LC_ALL перекрыл бы LC_NUMERIC — переносим в LANG)
    let mut c = Command::new("pactl");
    if let Ok(all) = std::env::var("LC_ALL") {
        c.env_remove("LC_ALL").env("LANG", all);
    }
    let o = c.env("LC_NUMERIC", "C").arg("-f").arg("json").args(args).output();
    o.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or(Value::Null)
}

fn vol_of(v: &Value) -> f64 {
    let Some(m) = v["volume"].as_object() else { return 0.0 };
    let vals: Vec<f64> = m.values().filter_map(|c| c["value"].as_f64()).collect();
    if vals.is_empty() {
        0.0
    } else {
        vals.iter().sum::<f64>() / vals.len() as f64 / 65536.0
    }
}

fn dev(v: &Value) -> Dev {
    Dev {
        name: v["name"].as_str().unwrap_or("").into(),
        desc: v["description"].as_str().unwrap_or("").into(),
        vol: vol_of(v),
        muted: v["mute"].as_bool().unwrap_or(false),
        ports: ports(v),
        port: v["active_port"].as_str().unwrap_or("").into(),
    }
}

/// разъёмы без «not available» (наушники не воткнуты — их нет): выбирать есть из чего, только когда
/// их два и больше. Выбранный остаётся, даже если пропал
fn ports(v: &Value) -> Vec<Port> {
    let on = v["active_port"].as_str().unwrap_or("");
    let Some(a) = v["ports"].as_array() else { return vec![] };
    a.iter()
        .filter_map(|p| {
            let name = p["name"].as_str().filter(|n| !n.is_empty())?;
            if name != on && p["availability"].as_str() == Some("not available") {
                return None;
            }
            let desc = p["description"].as_str().filter(|d| !d.is_empty() && *d != "(null)").unwrap_or(name);
            Some(Port { name: name.into(), desc: desc.into() })
        })
        .collect()
}

/// как показывать устройство: своё имя из настроек (audioNames) или описание PipeWire
pub fn label(set: &crate::config::Settings, d: &Dev) -> String {
    set.audio_names.get(&d.name).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| d.desc.clone())
}

fn defaults() -> (String, String) {
    defaults_of(&pactl_json(&["info"]))
}
fn defaults_of(info: &Value) -> (String, String) {
    (info["default_sink_name"].as_str().unwrap_or("").to_string(), info["default_source_name"].as_str().unwrap_or("").to_string())
}
fn sinks() -> Vec<Dev> {
    sinks_of(&pactl_json(&["list", "sinks"]))
}
fn sinks_of(v: &Value) -> Vec<Dev> {
    v.as_array().map(|a| a.iter().map(dev).collect()).unwrap_or_default()
}
fn sources() -> Vec<Dev> {
    sources_of(&pactl_json(&["list", "sources"]))
}
/// microphones: the «monitor of …» sources are the outputs listened to, not inputs
fn sources_of(v: &Value) -> Vec<Dev> {
    v.as_array().map(|a| a.iter().map(dev).filter(|d| !d.name.ends_with(".monitor")).collect()).unwrap_or_default()
}
fn streams() -> Vec<Stream> {
    streams_of(&pactl_json(&["list", "sink-inputs"]))
}
fn streams_of(v: &Value) -> Vec<Stream> {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    let p = &x["properties"];
                    Stream {
                        idx: x["index"].as_u64().unwrap_or(0) as u32,
                        app: p["application.name"].as_str().or(p["application.process.binary"].as_str()).unwrap_or("?").into(),
                        title: p["media.name"].as_str().unwrap_or("").into(),
                        icon: p["application.icon_name"].as_str().or(p["application.process.binary"].as_str()).unwrap_or("").into(),
                        vol: vol_of(x),
                        muted: x["mute"].as_bool().unwrap_or(false),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// что поменялось (по строкам `pactl subscribe`): переспрашивается только оно
const SINK: u8 = 1;
const SOURCE: u8 = 2;
const STREAM: u8 = 4;
const SERVER: u8 = 8;
const ALL: u8 = SINK | SOURCE | STREAM | SERVER;
/// записи программ (source-output): только для индикатора микрофона, и только пока он в баре
const REC: u8 = 16;

/// индикатор микрофона (privacy.rs) в баре: тогда поток звука следит и за записями программ
pub static WANT_REC: AtomicBool = AtomicBool::new(false);

/// «Event 'change' on sink-input #12» → что переспросить; клиенты и модули шеллу не нужны, записи
/// программ — только с индикатором микрофона: на остальное ни одного запуска pactl
fn facility(l: &str) -> u8 {
    match l.split(" on ").nth(1).and_then(|r| r.split_whitespace().next()) {
        Some("source-output") if WANT_REC.load(Ordering::Relaxed) => REC,
        Some("sink") => SINK,
        Some("source") => SOURCE,
        Some("sink-input") => STREAM,
        Some("server") | Some("card") => SERVER,
        _ => 0,
    }
}

/// строка `pactl subscribe`, которую мы не поняли: есть номер объекта («#58»), но нет английского « on » (pactl в другой локали:
/// «Ereignis »ändern« auf Ziel #58»). Тогда лучше переспросить всё, чем молчать: индикатор и OSD не должны застыть
fn unrecognised(l: &str) -> bool {
    l.contains('#') && !l.contains(" on ")
}

/// переспросить отмеченное, остальное взять из прошлого состояния
fn refresh(mut a: AudioState, what: u8) -> AudioState {
    if what & SERVER != 0 {
        (a.sink, a.source) = defaults();
    }
    if what & (SINK | SERVER) != 0 {
        a.sinks = sinks();
    }
    if what & (SOURCE | SERVER) != 0 {
        a.sources = sources();
    }
    if what & STREAM != 0 {
        a.streams = streams();
    }
    let d = a.sinks.iter().find(|s| s.name == a.sink).cloned().unwrap_or_default();
    let m = a.sources.iter().find(|s| s.name == a.source).cloned().unwrap_or_default();
    (a.volume, a.muted, a.mic, a.mic_muted, a.ready) = (d.vol, d.muted, m.vol, m.muted, true);
    a
}

pub fn query() -> AudioState {
    refresh(AudioState::default(), ALL)
}

/// кто сейчас пишет микрофон: записи программ не с мониторов звука (эквалайзер шелла, cava слушают
/// вывод, а не микрофон), не на паузе и не измерители уровня (pavucontrol); по имени программы
pub fn recorders() -> Vec<String> {
    let short = Command::new("pactl").args(["list", "short", "sources"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let monitors: Vec<u64> = short.lines().filter_map(|l| {
        let mut f = l.split('\t');
        let i = f.next()?.parse().ok()?;
        f.next()?.ends_with(".monitor").then_some(i)
    }).collect();
    let mut out: Vec<String> = vec![];
    for x in pactl_json(&["list", "source-outputs"]).as_array().into_iter().flatten() {
        let p = &x["properties"];
        if x["source"].as_u64().is_some_and(|s| monitors.contains(&s)) || x["corked"].as_bool() == Some(true) || p["media.name"].as_str() == Some("Peak detect") {
            continue;
        }
        let name: String = p["application.name"].as_str().or(p["application.process.binary"].as_str()).unwrap_or("?").into();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// индикатор микрофона только что появился в баре: спросить сразу, не дожидаясь событий
pub fn recorders_now(tx: Sender<Msg>) {
    let _ = std::thread::Builder::new().name("mic".into()).spawn(move || {
        let _ = tx.send(Msg::Mic(recorders()));
    });
}

static SET: OnceLock<mpsc::Sender<Vec<String>>> = OnceLock::new();

/// команды pactl по очереди, подряд идущие одинаковые — схлопываются (ползунок)
fn run_pactl(args: Vec<String>) {
    if let Some(tx) = SET.get() {
        let _ = tx.send(args);
    }
}

pub fn set_volume(v: f64) {
    run_pactl(vec!["set-sink-volume".into(), "@DEFAULT_SINK@".into(), format!("{}%", (v.clamp(0.0, 1.5) * 100.0).round())]);
}
pub fn step_volume(d: i32) {
    run_pactl(vec!["set-sink-volume".into(), "@DEFAULT_SINK@".into(), format!("{}5%", if d > 0 { "+" } else { "-" })]);
}
pub fn toggle_mute() {
    run_pactl(vec!["set-sink-mute".into(), "@DEFAULT_SINK@".into(), "toggle".into()]);
}
pub fn set_mic(v: f64) {
    run_pactl(vec!["set-source-volume".into(), "@DEFAULT_SOURCE@".into(), format!("{}%", (v.clamp(0.0, 1.5) * 100.0).round())]);
}
pub fn toggle_mic() {
    run_pactl(vec!["set-source-mute".into(), "@DEFAULT_SOURCE@".into(), "toggle".into()]);
}
pub fn set_stream(idx: u32, v: f64) {
    run_pactl(vec!["set-sink-input-volume".into(), idx.to_string(), format!("{}%", (v.clamp(0.0, 1.5) * 100.0).round())]);
}
pub fn mute_stream(idx: u32) {
    run_pactl(vec!["set-sink-input-mute".into(), idx.to_string(), "toggle".into()]);
}
pub fn set_port(sink: &str, port: &str) {
    run_pactl(vec!["set-sink-port".into(), sink.into(), port.into()]);
}
pub fn set_sink(name: &str) {
    run_pactl(vec!["set-default-sink".into(), name.into()]);
}
pub fn set_source(name: &str) {
    run_pactl(vec!["set-default-source".into(), name.into()]);
}

pub fn spawn(tx: Sender<Msg>) {
    let (stx, srx) = mpsc::channel::<Vec<String>>();
    let _ = SET.set(stx);
    std::thread::spawn(move || {
        while let Ok(mut a) = srx.recv() {
            // ползунок: берём только последнюю из накопившихся похожих
            while let Ok(b) = srx.try_recv() {
                if b.first() != a.first() || b.get(1) != a.get(1) {
                    let _ = Command::new("pactl").args(&a).status();
                }
                a = b;
            }
            let _ = Command::new("pactl").args(&a).status();
        }
    });
    let tx2 = tx.clone();
    std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || {
            // пауза перед новым pactl: 2 с, а если он раз за разом сразу выходит (звукового сервера
            // нет) — вдвое дольше, до 30 с. Сервер, поднявшийся чуть позже шелла, подхватится быстро
            let mut wait = 2u64;
            loop {
                let t0 = std::time::Instant::now();
                let mut last = query();
                let _ = tx2.send(Msg::Audio(last.clone()));
                // события — по-английски в любой локали: facility() разбирает именно такие строки (в немецкой было «auf Ziel», и всё молчало)
                let Ok(mut c) = crate::proc::owned(Command::new("pactl").arg("subscribe").env("LC_ALL", "C").env_remove("LANGUAGE").stdout(Stdio::piped()).stderr(Stdio::null())).spawn() else {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    continue;
                };
                // stdout у piped-ребёнка есть всегда; паники в потоке звука не будет в любом случае
                let Some(out) = c.stdout.take() else {
                    let _ = c.kill();
                    let _ = c.wait();
                    continue;
                };
                let (ltx, lrx) = mpsc::channel::<u8>();
                std::thread::spawn(move || {
                    let mut last_unknown: Option<std::time::Instant> = None;
                    for l in BufReader::new(out).lines() {
                        let Ok(l) = l else { break };
                        let f = facility(&l);
                        if f != 0 {
                            let _ = ltx.send(f);
                        } else if unrecognised(&l) && last_unknown.is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(1)) {
                            // не больше раза в секунду: страховка от лавины событий
                            last_unknown = Some(std::time::Instant::now());
                            let _ = ltx.send(ALL);
                        }
                    }
                });
                while let Ok(mut what) = lrx.recv() {
                    // пачка событий → один запрос того, что в ней задето
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    while let Ok(f) = lrx.try_recv() {
                        what |= f;
                    }
                    // записи программ: главная сама сравнит с прошлым (её могли спросить и мимо этой нити)
                    if what & REC != 0 {
                        let _ = tx2.send(Msg::Mic(recorders()));
                        what &= !REC;
                        if what == 0 {
                            continue;
                        }
                    }
                    let a = refresh(last.clone(), what);
                    if a != last {
                        last = a.clone();
                        let _ = tx2.send(Msg::Audio(a));
                    }
                }
                let _ = c.kill();
                let _ = c.wait();
                wait = if t0.elapsed().as_secs() < 10 { (wait * 2).min(30) } else { 2 };
                std::thread::sleep(std::time::Duration::from_secs(wait));
            }
        })
        .ok();
    viz_thread(tx);
}

// ── эквалайзер ──────────────────────────────────────────────────────────────
static VIZ_ON: AtomicBool = AtomicBool::new(false);
/// нить эквалайзера спит (park), пока его никто не видит: ни одного пробуждения без музыки
static VIZ_THREAD: OnceLock<std::thread::Thread> = OnceLock::new();

pub fn viz_wanted(on: bool) {
    VIZ_ON.store(on, Ordering::SeqCst);
    if on {
        if let Some(t) = VIZ_THREAD.get() {
            t.unpark();
        }
    }
}

pub const BANDS: usize = 24;
const N: usize = 1024;
const RATE: f32 = 44100.0;

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (ar, ai) = (re[i + k], im[i + k]);
                let (br, bi) = (re[i + k + len / 2] * cr - im[i + k + len / 2] * ci, re[i + k + len / 2] * ci + im[i + k + len / 2] * cr);
                re[i + k] = ar + br;
                im[i + k] = ai + bi;
                re[i + k + len / 2] = ar - br;
                im[i + k + len / 2] = ai - bi;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
        }
        len <<= 1;
    }
}

fn viz_thread(tx: Sender<Msg>) {
    std::thread::Builder::new()
        .name("viz".into())
        .spawn(move || {
            let _ = VIZ_THREAD.set(std::thread::current());
            // границы полос: логарифмически от 40 Гц до 14 кГц
            let edges: Vec<usize> = (0..=BANDS).map(|i| ((40.0f32 * (14000.0f32 / 40.0).powf(i as f32 / BANDS as f32)) / RATE * N as f32).round() as usize).collect();
            let win: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (N - 1) as f32).cos()).collect();
            // 1024 samples (23 ms) per read: half the wakeups of 512; the spectrum is taken every 40 ms, the pace the bar redraws at
            const CHUNK: usize = 1024;
            let (mut ring, mut re, mut im) = (vec![0f32; N], vec![0f32; N], vec![0f32; N]);
            let mut buf = vec![0u8; CHUNK * 2];
            loop {
                if !VIZ_ON.load(Ordering::SeqCst) {
                    std::thread::park();
                    continue;
                }
                let Ok(mut c) = crate::proc::owned(
                    Command::new("parec")
                        .args(["--raw", "--format=s16le", "--rate=44100", "--channels=1", "--latency-msec=40", "-d", "@DEFAULT_MONITOR@"])
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null()),
                )
                .spawn() else {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    continue;
                };
                let Some(mut out) = c.stdout.take() else {
                    let _ = c.kill();
                    let _ = c.wait();
                    continue;
                };
                ring.fill(0.0);
                let mut smooth = vec![0f32; BANDS];
                let mut bands = [0f32; BANDS];
                let mut peak = 1e-3f32;
                let mut last_send = std::time::Instant::now();
                while VIZ_ON.load(Ordering::SeqCst) {
                    if out.read_exact(&mut buf).is_err() {
                        break;
                    }
                    // кольцо: старое влево, новые отсчёты в хвост — без выделений на каждые 12 мс
                    ring.copy_within(CHUNK.., 0);
                    for (d, b) in ring[N - CHUNK..].iter_mut().zip(buf.as_chunks::<2>().0) {
                        *d = i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0;
                    }
                    // спектр — раз в кадр (~30 мс), а не на каждый кусок: втрое меньше работы
                    if last_send.elapsed().as_millis() < 38 {
                        continue;
                    }
                    last_send = std::time::Instant::now();
                    for i in 0..N {
                        re[i] = ring[i] * win[i];
                        im[i] = 0.0;
                    }
                    fft(&mut re, &mut im);
                    for b in 0..BANDS {
                        let (lo, hi) = (edges[b].max(1), edges[b + 1].max(edges[b].max(1) + 1).min(N / 2));
                        let mut m = 0f32;
                        for k in lo..hi {
                            m = m.max(re[k] * re[k] + im[k] * im[k]);
                        }
                        // верхние полосы тише — подтягиваем
                        bands[b] = m.sqrt() * (1.0 + b as f32 * 0.12);
                    }
                    let mx = bands.iter().copied().fold(0.0, f32::max);
                    peak = (peak * 0.987).max(mx).max(1e-3);
                    for b in 0..BANDS {
                        let v = (bands[b] / peak).sqrt().min(1.0);
                        // быстро вверх, медленно вниз — как стрелочные индикаторы
                        smooth[b] = if v > smooth[b] { v } else { smooth[b] * 0.6 + v * 0.4 };
                    }
                    let _ = tx.send(Msg::Viz(smooth.clone()));
                }
                let _ = c.kill();
                let _ = c.wait();
                let _ = tx.send(Msg::Viz(vec![]));
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    /// события pactl: английские разбираются, чужая локаль не молчит, а лишние строки не будят
    #[test]
    fn subscribe_lines_in_any_language() {
        use super::{facility, unrecognised, ALL, SERVER, SINK, SOURCE, STREAM};
        assert_eq!(facility("Event 'change' on sink #58"), SINK);
        assert_eq!(facility("Event 'new' on source #3"), SOURCE);
        assert_eq!(facility("Event 'change' on sink-input #12"), STREAM);
        assert_eq!(facility("Event 'change' on server #4294967295"), SERVER);
        assert_eq!(facility("Event 'remove' on client #9"), 0);
        // английская строка про ненужный объект не считается «непонятой»
        assert!(!unrecognised("Event 'remove' on client #9") && !unrecognised("Event 'change' on sink #58"));
        // другая локаль: facility молчит, но строка помечена непонятой, и поток переспросит всё
        for l in ["Ereignis »ändern« auf Ziel #58", "Événement « change » sur la sortie #58", "Evento «cambiar» en el destino #58", "Событие «изменение» для приёмника #58" /* i18n-ok */, "Zdarzenie „zmiana” na odbiorniku #58"] {
            assert_eq!(facility(l), 0, "{l}");
            assert!(unrecognised(l), "{l}");
        }
        assert!(!unrecognised("") && !unrecognised("pactl: connection terminated"));
        assert!(ALL & SINK != 0 && ALL & SOURCE != 0 && ALL & STREAM != 0 && ALL & SERVER != 0);
    }

    /// наушники не воткнуты — выбирать не из чего; воткнуты — оба разъёма; выбранный виден всегда
    #[test]
    fn ports_you_can_pick() {
        let sink = |head: &str, active: &str| serde_json::json!({"active_port": active, "ports": [
            {"name": "analog-output-speaker", "description": "Speakers", "availability": "availability unknown"},
            {"name": "analog-output-headphones", "description": "Headphones", "availability": head},
            {"name": "hdmi-output-0", "description": "(null)", "availability": "available"}]});
        let names = |v| super::ports(&v).into_iter().map(|p| p.desc).collect::<Vec<_>>();
        assert_eq!(names(sink("not available", "analog-output-speaker")), ["Speakers", "hdmi-output-0"]);
        assert_eq!(names(sink("available", "analog-output-speaker")), ["Speakers", "Headphones", "hdmi-output-0"]);
        assert_eq!(names(sink("not available", "analog-output-headphones")), ["Speakers", "Headphones", "hdmi-output-0"]);
        assert!(super::ports(&serde_json::json!({})).is_empty());
    }

    // fixtures: `fixtures/pa/{sinks,sources,info}.json` are this machine's real `pactl -f json` (properties trimmed); sink-inputs.json is
    // written by hand in the same shape (nothing was playing)
    fn fx(name: &str) -> serde_json::Value {
        let t = match name {
            "sinks" => include_str!("fixtures/pa/sinks.json"),
            "sources" => include_str!("fixtures/pa/sources.json"),
            "info" => include_str!("fixtures/pa/info.json"),
            _ => include_str!("fixtures/pa/sink-inputs.json"),
        };
        serde_json::from_str(t).unwrap()
    }

    #[test]
    fn real_pactl_json() {
        let (s, m) = super::defaults_of(&fx("info"));
        assert_eq!((s.as_str(), m.as_str()), ("alsa_output.pci-0000_00_1f.3.analog-stereo", "alsa_input.pci-0000_00_1f.3.analog-stereo"));
        let sinks = super::sinks_of(&fx("sinks"));
        assert_eq!(sinks.len(), 1);
        assert_eq!((sinks[0].desc.as_str(), sinks[0].vol, sinks[0].muted, sinks[0].port.as_str()), ("Built-in Audio Analog Stereo", 0.0, false, "analog-output-speaker"));
        // the headphones port is «not available»: only the speakers are offered
        assert_eq!(sinks[0].ports.iter().map(|p| p.desc.as_str()).collect::<Vec<_>>(), ["Speakers"]);
        let src = super::sources_of(&fx("sources"));
        assert_eq!(src.len(), 1, "the monitor is not a microphone");
        assert!(src[0].muted && src[0].name.starts_with("alsa_input"));
        assert_eq!(src[0].ports.len(), 1);
    }

    #[test]
    fn streams_with_and_without_app_name() {
        let s = super::streams_of(&fx("sink-inputs"));
        assert_eq!((s[0].idx, s[0].app.as_str(), s[0].vol, s[0].muted, s[0].icon.as_str()), (120, "Firefox", 0.5, false, "firefox"));
        assert_eq!((s[1].app.as_str(), s[1].muted, s[1].vol), ("mpv", true, 1.0));
        assert!(super::streams_of(&serde_json::Value::Null).is_empty(), "no sound server: an empty list, not a crash");
    }
}
