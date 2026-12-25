// D-Bus: сервер уведомлений (org.freedesktop.Notifications) и трей (StatusNotifierWatcher +
// хост, меню через com.canonical.dbusmenu). Всё в своей нити; в шелл уходят готовые данные.

use crate::app::Msg;
use crate::gfx::Img;
use crate::menu::{MAct, MItem};
use calloop::channel::Sender;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use zbus::blocking::{Connection, MessageIterator, Proxy};
use zbus::zvariant::{OwnedValue, Value};

static CONN: OnceLock<Connection> = OnceLock::new();
/// set by `shutdown`: the shell is leaving, so it does not take over the tray watcher any more
static SHUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const WATCHER: &str = "org.kde.StatusNotifierWatcher";

/// a Registered/Unregistered signal is believed only when we are a host of a foreign watcher and it came from that watcher
fn watcher_signal_ok(own: bool, watcher_owner: &str, sender: &str) -> bool {
    !own && !watcher_owner.is_empty() && sender == watcher_owner
}

/// Clean exit: give the bus names back at once, so the next notification server or tray watcher (the shell after a restart,
/// mako, a waybar) takes over without waiting for the bus to notice that this process is gone. Safe to call twice or without a bus.
pub fn shutdown() {
    SHUT.store(true, Ordering::Relaxed);
    let Some(c) = CONN.get() else { return };
    for n in ["org.freedesktop.Notifications", WATCHER] {
        let _ = c.release_name(n); // ignore-ok: a name we never held is not an error on the way out
    }
    let _ = c.release_name(format!("org.kde.StatusNotifierHost-{}", std::process::id())); // ignore-ok: same
}
/// кто прислал уведомление (уникальное имя на шине): ответы, действия и закрытие уходят только
/// ему, а не всем на шине — набранный в уведомлении ответ не читает чужая программа
static SENDERS: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());
/// потолки для текста от чужого процесса: история (до 500 карточек) не раздуется
const MAX_SUMMARY: usize = 512;
const MAX_BODY: usize = 8192;
const MAX_ACTIONS: usize = 8;

/// не длиннее max байт, по границе символа
fn cap(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut n = max;
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        s.truncate(n);
        s.push('…');
    }
    s
}

/// начало строки не длиннее max байт (до разбора разметки: мегабайты тегов не перебираем)
fn head(s: &str, max: usize) -> &str {
    let mut n = s.len().min(max);
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    &s[..n]
}

fn sender_of(id: u32) -> Option<String> {
    SENDERS.lock().ok()?.iter().find(|(i, _)| *i == id).map(|(_, s)| s.clone())
}

/// сигнал программе, приславшей уведомление id; уведомления самого шелла (тосты, скриншоты) — никому
fn emit_to<B: serde::Serialize + zbus::zvariant::DynamicType>(id: u32, name: &str, body: &B) {
    let (Some(c), Some(dst)) = (CONN.get(), sender_of(id)) else { return };
    let _ = c.emit_signal(Some(dst.as_str()), "/org/freedesktop/Notifications", "org.freedesktop.Notifications", name, body);
}

// ── уведомления ─────────────────────────────────────────────────────────────
pub struct Incoming {
    pub id: u32,
    pub app: String,
    pub icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<(String, String)>,
    pub urgency: u8,
    pub image: Option<Img>,
    pub timeout: i32,
    /// подсказка «value» (0–100): полоса хода на карточке; замена по тому же id двигает её на месте
    pub progress: Option<u8>,
    /// the `desktop-entry` hint: which application sent it (finds its window when the card is clicked)
    pub entry: String,
    /// the `x-neri-open` hint: what a click on the card opens (checked again when it is clicked)
    pub open: String,
}

struct Notif {
    tx: Sender<Msg>,
    next: Arc<AtomicU32>,
}

fn strip_markup(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'")
}

fn image_data(v: &Value) -> Option<Img> {
    let v = match v {
        Value::Value(b) => b.as_ref(),
        x => x,
    };
    let Value::Structure(s) = v else { return None };
    let f = s.fields();
    let num = |i: usize| -> i32 {
        match f.get(i) {
            Some(Value::I32(x)) => *x,
            _ => 0,
        }
    };
    let (w, h, stride) = (num(0) as i64, num(1) as i64, num(2) as i64);
    let alpha = matches!(f.get(3), Some(Value::Bool(true)));
    let ch = num(5) as i64;
    // размеры от чужого процесса: без переполнений, строка не короче пикселей, не больше 1024²
    // (иначе «картинка» 10⁵×10⁵ при stride 0 потребовала бы десятки гигабайт)
    if !(3..=4).contains(&ch) || !(1..=1024).contains(&w) || !(1..=1024).contains(&h) || stride < w * ch {
        return None;
    }
    let Some(Value::Array(a)) = f.get(6) else { return None };
    // the size is bounded BEFORE anything is copied: a sender's array can be as large as a D-Bus message (128 MiB); a 1024 x 1024 x 4 picture with
    // a row padding of a few bytes never needs more than this (K-18, F-47)
    if a.len() as i64 > 1024 * 1024 * 4 + 1024 * 8 || (a.len() as i64) < stride * (h - 1) + w * ch {
        return None;
    }
    let bytes: Vec<u8> = a.inner().iter().filter_map(|x| if let Value::U8(b) = x { Some(*b) } else { None }).collect();
    if (bytes.len() as i64) < stride * (h - 1) + w * ch {
        return None;
    }
    let mut img = image::RgbaImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let o = (y * stride + x * ch) as usize;
            let a = if alpha && ch == 4 { bytes[o + 3] } else { 255 };
            img.put_pixel(x as u32, y as u32, image::Rgba([bytes[o], bytes[o + 1], bytes[o + 2], a]));
        }
    }
    Some(crate::icons::fit(img, 48))
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Notif {
    #[allow(clippy::too_many_arguments)]
    fn notify(&self, #[zbus(header)] hdr: zbus::message::Header<'_>, app_name: &str, replaces_id: u32, app_icon: &str, summary: &str, body: &str, actions: Vec<String>, hints: HashMap<String, OwnedValue>, expire_timeout: i32) -> u32 {
        let from = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
        // заменить можно только своё уведомление: чужой номер (другой программы или шелла) — новое
        let mine = replaces_id > 0 && sender_of(replaces_id).is_some_and(|s| s == from);
        let id = if mine { replaces_id } else { self.next.fetch_add(1, Ordering::SeqCst) };
        if let Ok(mut v) = SENDERS.lock() {
            v.retain(|(i, _)| *i != id);
            v.push((id, from));
            // история не длиннее 500: старше — не нужны
            if v.len() > 600 {
                v.drain(..100);
            }
        }
        let urgency = match hints.get("urgency").map(|v| &**v) {
            Some(Value::U8(u)) => *u,
            _ => 1,
        };
        let progress = match hints.get("value").map(|v| &**v) {
            Some(Value::I32(v)) => Some((*v).clamp(0, 100) as u8),
            Some(Value::U32(v)) => Some((*v).min(100) as u8),
            Some(Value::U8(v)) => Some((*v).min(100)),
            Some(Value::I64(v)) => Some((*v).clamp(0, 100) as u8),
            _ => None,
        };
        let mut image = None;
        for k in ["image-data", "image_data", "icon_data"] {
            if let Some(v) = hints.get(k) {
                image = image_data(v);
                if image.is_some() {
                    break;
                }
            }
        }
        if image.is_none() {
            for k in ["image-path", "image_path"] {
                if let Some(Value::Str(p)) = hints.get(k).map(|v| &**v) {
                    let p = p.as_str().trim_start_matches("file://");
                    image = crate::icons::load_file(std::path::Path::new(p), 48);
                }
            }
        }
        let acts: Vec<(String, String)> = actions.chunks(2).filter(|c| c.len() == 2).take(MAX_ACTIONS).map(|c| (cap(c[0].clone(), 256), cap(c[1].clone(), 128))).collect();
        let _ = self.tx.send(Msg::Notif(Incoming {
            id,
            app: cap(app_name.to_string(), 128),
            icon: cap(app_icon.trim_start_matches("file://").to_string(), 1024),
            summary: cap(strip_markup(head(summary, MAX_SUMMARY * 4)), MAX_SUMMARY),
            body: cap(strip_markup(head(body, MAX_BODY * 4)), MAX_BODY),
            actions: acts,
            urgency,
            image,
            timeout: expire_timeout,
            progress,
            open: cap(match hints.get("x-neri-open").map(|v| &**v) { Some(Value::Str(s)) => s.as_str().to_string(), _ => String::new() }, 1024),
            entry: cap(match hints.get("desktop-entry").map(|v| &**v) { Some(Value::Str(s)) => s.as_str().to_string(), _ => String::new() }, 128),
        }));
        id
    }
    /// закрыть можно только своё уведомление
    fn close_notification(&self, #[zbus(header)] hdr: zbus::message::Header<'_>, id: u32) {
        if hdr.sender().is_some_and(|s| sender_of(id).is_some_and(|o| o == s.as_str())) {
            let _ = self.tx.send(Msg::NotifClose(id));
        }
    }
    fn get_capabilities(&self) -> Vec<String> {
        ["actions", "body", "body-markup", "icon-static", "persistence", "inline-reply"].iter().map(|s| s.to_string()).collect()
    }
    fn get_server_information(&self) -> (String, String, String, String) {
        ("neri-shell".into(), "NERI".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into())
    }
}

/// уведомление закрыто (reason: 1 истекло, 2 закрыл человек, 3 закрыли через D-Bus)
pub fn notif_closed(id: u32, reason: u32) {
    emit_to(id, "NotificationClosed", &(id, reason));
    // истекло — карточка ушла в историю, её действия ещё нажимают; закрыта — забыть отправителя
    if reason != 1 {
        if let Ok(mut v) = SENDERS.lock() {
            v.retain(|(i, _)| *i != id);
        }
    }
}
/// ответ из окна ответа (inline-reply)
pub fn notif_replied(id: u32, text: &str) {
    emit_to(id, "NotificationReplied", &(id, text));
}
/// the xdg-activation token the shell asked the compositor for on the person's click: the program that sent the notification gets it before
/// ActionInvoked (org.freedesktop.Notifications, ActivationToken), so it can raise its own window
pub fn notif_token(id: u32, token: &str) {
    emit_to(id, "ActivationToken", &(id, token));
}
pub fn notif_action(id: u32, key: &str) {
    emit_to(id, "ActionInvoked", &(id, key));
}

// ── трей ────────────────────────────────────────────────────────────────────
pub struct TrayItem {
    pub service: String,
    pub bus: String,
    pub path: String,
    /// Id программы (nm-applet, steam…) и подпись для людей
    pub id: String,
    pub title: String,
    pub status: String,
    pub icon: String,
    /// файл значка программы: IconName путём или из её IconThemePath (найден в нити D-Bus)
    pub file: Option<String>,
    pub pixmap: Option<std::rc::Rc<Img>>,
    pub menu: String,
    pub is_menu: bool,
}

impl TrayItem {
    /// апплет сети (nm-applet и подобные): когда в баре есть модуль `net`, в трее он второй
    /// значок сети (#16)
    pub fn net_applet(&self) -> bool {
        const IDS: &[&str] = &["nm-applet", "nm-tray", "network-manager-applet", "iwgtk", "connman-gtk", "cmst"];
        IDS.contains(&self.id.to_ascii_lowercase().as_str()) || self.icon.starts_with("nm-")
    }
}

/// what a tray item reports (boxed in `TrayEv`: it is much bigger than a removal)
pub struct TrayNew {
    pub service: String,
    pub bus: String,
    pub path: String,
    pub id: String,
    pub title: String,
    pub status: String,
    pub icon: String,
    pub file: Option<String>,
    pub pixmap: Option<Img>,
    pub menu: String,
    pub is_menu: bool,
}

pub enum TrayEv {
    Upsert(Box<TrayNew>),
    Remove(String),
}

pub fn apply(list: &mut Vec<TrayItem>, e: TrayEv) {
    match e {
        TrayEv::Remove(s) => list.retain(|i| i.service != s),
        TrayEv::Upsert(u) => {
            let TrayNew { service, bus, path, id, title, status, icon, file, pixmap, menu, is_menu } = *u;
            let it = TrayItem { service: service.clone(), bus, path, id, title, status, icon, file, pixmap: pixmap.map(std::rc::Rc::new), menu, is_menu };
            if let Some(x) = list.iter_mut().find(|i| i.service == service) {
                *x = it;
            } else {
                list.push(it);
            }
        }
    }
}

/// зарегистрированный значок: key = «шина+путь» (так его зовут хосты), owner — уникальное имя
/// процесса. Сигналы значка (NewIcon, NewStatus…) приходят от уникального имени, а регистрируются
/// программы часто общеизвестным (org.kde.StatusNotifierItem-PID-N): без owner их смена значка
/// терялась, а у чужого наблюдателя — давала второй, дублирующий значок
#[derive(Clone)]
struct Reg {
    bus: String,
    path: String,
    owner: String,
}

impl Reg {
    /// ключ значка и в баре, и в RegisteredStatusNotifierItems: шина и путь
    fn key(&self) -> String {
        format!("{}{}", self.bus, self.path)
    }
}

type Regs = Arc<Mutex<Vec<Reg>>>;

/// добавить или обновить запись; false — потолок (64), значок не берём
fn reg_put(regs: &Regs, r: Reg) -> bool {
    let mut it = regs.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(x) = it.iter_mut().find(|x| x.bus == r.bus && x.path == r.path) {
        *x = r;
        return true;
    }
    // потолок: процесс, регистрирующий значки в цикле, не забьёт бар и память
    if it.len() >= 64 {
        return false;
    }
    it.push(r);
    true
}

/// значок, о котором сказал чужой наблюдатель: записать и спросить его картинку
fn adopt(c: &Connection, items: &Regs, refresh: &RefreshQueue, service: &str) {
    let (b, pa) = split_service(service);
    if reg_put(items, Reg { owner: name_owner(c, &b), bus: b.clone(), path: pa.clone() }) {
        refresh.push(b, pa);
    }
}

/// icons to re-read: a worker thread with its own bus connection (2 s call timeout) drains this queue, so one hung icon
/// never blocks the signal loop or the other icons; the same icon queued twice is read once, and the queue stops at 64
#[derive(Clone)]
struct RefreshQueue(Arc<(Mutex<RefreshList>, Condvar)>);
type RefreshList = VecDeque<(String, String)>;

impl RefreshQueue {
    const MAX: usize = 64;
    fn new() -> Self {
        RefreshQueue(Arc::new((Mutex::new(VecDeque::new()), Condvar::new())))
    }
    fn push(&self, bus: String, path: String) {
        let mut q = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() < Self::MAX && !q.iter().any(|(b, p)| *b == bus && *p == path) {
            q.push_back((bus, path));
            self.0 .1.notify_one();
        }
    }
    fn pop(&self) -> (String, String) {
        let mut q = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(x) = q.pop_front() {
                return x;
            }
            q = self.0 .1.wait(q).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// уникальное имя владельца шины (у уникального имени — оно само)
fn name_owner(c: &Connection, bus: &str) -> String {
    if bus.starts_with(':') {
        return bus.to_string();
    }
    c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetNameOwner", &(bus,))
        .ok()
        .and_then(|m| m.body().deserialize::<String>().ok())
        .unwrap_or_default()
}

struct Watcher {
    items: Regs,
    refresh: RefreshQueue,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: &str, #[zbus(header)] hdr: zbus::message::Header<'_>) {
        let sender = hdr.sender().map(|s| s.to_string()).unwrap_or_default();
        let (bus, path) = if service.starts_with('/') { (sender.clone(), service.to_string()) } else { (service.to_string(), "/StatusNotifierItem".to_string()) };
        if !reg_put(&self.items, Reg { bus: bus.clone(), path: path.clone(), owner: sender }) {
            return;
        }
        self.refresh.push(bus, path);
    }
    fn register_status_notifier_host(&self, _service: &str) {}
    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.items.lock().unwrap_or_else(|e| e.into_inner()).iter().map(Reg::key).collect()
    }
    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

fn split_service(s: &str) -> (String, String) {
    match s.find('/') {
        Some(i) => (s[..i].to_string(), s[i..].to_string()),
        None => (s.to_string(), "/StatusNotifierItem".to_string()),
    }
}

fn unwrap_val<'a>(mut v: &'a Value<'a>) -> &'a Value<'a> {
    while let Value::Value(inner) = v {
        v = inner.as_ref();
    }
    v
}

fn pixmap(v: Option<OwnedValue>) -> Option<Img> {
    let v = v?;
    let Value::Array(a) = &*v else { return None };
    // берём картинку ближе всего к 16 (но не меньше, если есть)
    let mut best: Option<(i32, i32, Vec<u8>)> = None;
    for e in a.inner() {
        let Value::Structure(s) = e else { continue };
        let f = s.fields();
        let (Some(Value::I32(w)), Some(Value::I32(h)), Some(Value::Array(d))) = (f.first(), f.get(1), f.get(2)) else { continue };
        let better = match &best {
            None => true,
            Some((bw, _, _)) => (*bw < 16 && *w > *bw) || (*w >= 16 && *w < *bw),
        };
        if better {
            best = Some((*w, *h, d.inner().iter().filter_map(|x| if let Value::U8(b) = x { Some(*b) } else { None }).collect()));
        }
    }
    let (w, h, d) = best?;
    // размеры от чужого процесса: не больше 1024² и без переполнения
    if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) || d.len() < (w * h * 4) as usize {
        return None;
    }
    let mut img = image::RgbaImage::new(w as u32, h as u32);
    for (i, px) in d.as_chunks::<4>().0.iter().take((w * h) as usize).enumerate() {
        // ARGB32 в сетевом порядке
        img.put_pixel(i as u32 % w as u32, i as u32 / w as u32, image::Rgba([px[1], px[2], px[3], px[0]]));
    }
    Some(crate::icons::fit(img, 16))
}

fn refresh_item(c: &Connection, bus: &str, path: &str, tx: &Sender<Msg>) {
    let Ok(p) = Proxy::new(c, bus.to_string(), path.to_string(), "org.kde.StatusNotifierItem") else { return };
    let s = |k: &str| p.get_property::<String>(k).unwrap_or_default();
    let menu = p.get_property::<zbus::zvariant::OwnedObjectPath>("Menu").map(|m| m.to_string()).unwrap_or_default();
    let status = s("Status");
    // программа зовёт: свой значок «внимания», если он есть (Discord — непрочитанные)
    let att = status == "NeedsAttention";
    let mut icon = if att { s("AttentionIconName") } else { String::new() };
    let mut pm = if att && icon.is_empty() { pixmap(p.get_property::<OwnedValue>("AttentionIconPixmap").ok()) } else { None };
    if icon.is_empty() && pm.is_none() {
        icon = s("IconName");
    }
    // файл из папки программы рисуется первым; без него — картинка: имени может не быть в теме
    // значков (Steam, Electron). Картинку (все размеры, побайтно) спрашиваем, только если файла нет
    let file = icon_file(&icon, &s("IconThemePath"));
    if pm.is_none() && file.is_none() {
        pm = pixmap(p.get_property::<OwnedValue>("IconPixmap").ok());
    }
    let id = s("Id");
    let _ = tx.send(Msg::Tray(TrayEv::Upsert(Box::new(TrayNew {
        service: format!("{bus}{path}"),
        bus: bus.into(),
        path: path.into(),
        title: { let t = s("Title"); if t.is_empty() { id.clone() } else { t } },
        id,
        status,
        icon,
        file,
        pixmap: pm,
        menu,
        is_menu: p.get_property::<bool>("ItemIsMenu").unwrap_or(false),
    }))));
}

/// файл значка трея: IconName — путь к файлу, или имя в IconThemePath программы (прямо в
/// папке или в её теме: hicolor/22x22/apps/…). Из размеров — ближайший сверху к 16, потом svg
fn icon_file(name: &str, dir: &str) -> Option<String> {
    let ok = |p: &std::path::Path| std::fs::metadata(p).map(|m| m.is_file()).unwrap_or(false);
    if name.starts_with('/') {
        return ok(std::path::Path::new(name)).then(|| name.to_string());
    }
    if name.is_empty() || dir.is_empty() || name.contains('/') {
        return None;
    }
    let (mut best, mut seen): (Option<(i32, std::path::PathBuf)>, usize) = (None, 0);
    let mut stack = vec![(std::path::PathBuf::from(dir), 0)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            // чужая папка: глубина и число записей ограничены
            seen += 1;
            if seen > 4000 {
                break;
            }
            let p = e.path();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                if depth < 4 {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            let (Some(stem), Some(ext)) = (p.file_stem().and_then(|x| x.to_str()), p.extension().and_then(|x| x.to_str())) else { continue };
            if stem != name || !matches!(ext, "png" | "svg") {
                continue;
            }
            // размер из пути: …/22x22/… ; без него — как средний
            let n = p.iter().find_map(|c| c.to_str()?.split_once('x')?.0.parse::<i32>().ok());
            let score = match (ext, n) {
                ("svg", _) => 70,
                (_, Some(n)) if n >= 16 => n,
                (_, Some(n)) => 1000 - n,
                _ => 80,
            };
            if best.as_ref().map(|b| score < b.0).unwrap_or(true) {
                best = Some((score, p));
            }
        }
    }
    best.and_then(|b| b.1.to_str().map(String::from))
}

/// ЛКМ / СКМ / колесо по значку трея
pub fn tray_call(bus: &str, path: &str, method: &'static str, x: i32, y: i32) {
    let (bus, path) = (bus.to_string(), path.to_string());
    std::thread::spawn(move || {
        let Some(c) = CONN.get() else { return };
        if let Ok(p) = Proxy::new(c, bus, path, "org.kde.StatusNotifierItem") {
            let _ = match method {
                "Scroll" => p.call_method("Scroll", &(x, "vertical")),
                m => p.call_method(m, &(x, y)),
            };
        }
    });
}

fn menu_item(v: &Value, svc: &str, mpath: &str) -> Option<MItem> {
    let v = match v {
        Value::Value(b) => b.as_ref(),
        x => x,
    };
    let Value::Structure(s) = v else { return None };
    let f = s.fields();
    let Some(Value::I32(id)) = f.first() else { return None };
    let mut props: HashMap<String, Value> = HashMap::new();
    if let Some(Value::Dict(d)) = f.get(1) {
        for (k, val) in d.iter() {
            if let Value::Str(k) = k {
                let val = match val {
                    Value::Value(b) => b.as_ref().try_clone().ok()?,
                    x => x.try_clone().ok()?,
                };
                props.insert(k.to_string(), val);
            }
        }
    }
    let st = |k: &str| match props.get(k) {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    };
    let bl = |k: &str, d: bool| match props.get(k) {
        Some(Value::Bool(b)) => *b,
        _ => d,
    };
    if !bl("visible", true) {
        return None;
    }
    if st("type") == "separator" {
        return Some(MItem::sep());
    }
    let mut children = vec![];
    if let Some(Value::Array(a)) = f.get(2) {
        for c in a.inner() {
            if let Some(m) = menu_item(c, svc, mpath) {
                children.push(m);
            }
        }
    }
    let check = if st("toggle-type").is_empty() {
        None
    } else {
        Some(matches!(props.get("toggle-state"), Some(Value::I32(1))))
    };
    // «_Файл» → «Файл»
    let label = st("label").replace("__", "\u{1}").replace('_', "").replace('\u{1}', "_");
    Some(MItem {
        label,
        icon: st("icon-name"),
        check,
        enabled: bl("enabled", true),
        sep: false,
        danger: false,
        act: Some(MAct::Tray(svc.to_string(), mpath.to_string(), *id)),
        children,
    })
}

/// ПКМ по значку: dbusmenu → пиксельное меню
pub fn tray_menu(service: &str, bus: &str, menu: &str, tx: Sender<Msg>) {
    let (svc, bus, menu) = (service.to_string(), bus.to_string(), menu.to_string());
    std::thread::spawn(move || {
        let Some(c) = CONN.get() else { return };
        let Ok(p) = Proxy::new(c, bus.clone(), menu.clone(), "com.canonical.dbusmenu") else { return };
        let _ = p.call_method("AboutToShow", &(0i32,));
        let Ok(m) = p.call_method("GetLayout", &(0i32, -1i32, Vec::<String>::new())) else { return };
        type Layout = (u32, (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>));
        let Ok((_rev, (_, _, kids))): Result<Layout, _> = m.body().deserialize() else { return };
        let key = format!("{bus}|{menu}");
        let items: Vec<MItem> = kids.iter().filter_map(|k| menu_item(k, &key, &menu)).collect();
        let _ = tx.send(Msg::TrayMenu(svc, items));
    });
}

pub fn tray_menu_click(svc: &str, path: &str, id: i32) {
    let bus = svc.split('|').next().unwrap_or("").to_string();
    let path = path.to_string();
    std::thread::spawn(move || {
        let Some(c) = CONN.get() else { return };
        if let Ok(p) = Proxy::new(c, bus, path, "com.canonical.dbusmenu") {
            let ts = 0u32;
            let _ = p.call_method("Event", &(id, "clicked", Value::from(0i32), ts));
        }
    });
}

/// notif, tray: шелл — сервер уведомлений и хозяин трея (настройки → службы); выключенное
/// отдаётся другим (mako, dunst, waybar)
pub fn spawn(tx: Sender<Msg>, notif: bool, tray: bool) {
    std::thread::Builder::new()
        .name("dbus".into())
        .spawn(move || {
            let Ok(c) = Connection::session() else {
                eprintln!("{}", crate::tf!("dbus: нет сессионной шины", "dbus: no session bus", "dbus: sem barramento de sessão"));
                return;
            };
            let _ = CONN.set(c.clone());
            use zbus::fdo::RequestNameFlags;
            if notif {
                let next = Arc::new(AtomicU32::new(1));
                let _ = c.object_server().at("/org/freedesktop/Notifications", Notif { tx: tx.clone(), next });
                let flags = RequestNameFlags::ReplaceExisting | RequestNameFlags::AllowReplacement;
                if let Err(e) = c.request_name_with_flags("org.freedesktop.Notifications", flags) {
                    eprintln!("{}", crate::tf!("dbus: уведомления заняты другим сервером: {e}", "dbus: notifications are owned by another server: {e}", "dbus: outro servidor controla as notificações: {e}"));
                }
            }
            if !tray {
                // соединение живёт в CONN: меню трея и сигналы уведомлений ходят через него
                return;
            }
            // трей: свой наблюдатель, а если он уже есть — подключаемся к нему хостом
            let items: Regs = Arc::new(Mutex::new(Vec::new()));
            let refresh = RefreshQueue::new();
            // own connection with a hard 2 s timeout: one hung item does not block the other icons
            let rc = zbus::blocking::connection::Builder::session().ok().and_then(|b| b.method_timeout(std::time::Duration::from_secs(2)).build().ok()).unwrap_or_else(|| c.clone());
            let (r_q, r_tx) = (refresh.clone(), tx.clone());
            let _ = std::thread::Builder::new().name("tray-refresh".into()).spawn(move || loop {
                let (bus, path) = r_q.pop();
                refresh_item(&rc, &bus, &path, &r_tx);
            });
            let _ = c.object_server().at("/StatusNotifierWatcher", Watcher { items: items.clone(), refresh: refresh.clone() });
            let mut own = c.request_name_with_flags("org.kde.StatusNotifierWatcher", RequestNameFlags::DoNotQueue.into()).is_ok();
            let mut watcher_owner = if own { String::new() } else { name_owner(&c, WATCHER) };
            let host = format!("org.kde.StatusNotifierHost-{}", std::process::id());
            let _ = c.request_name(host.as_str());
            if !own {
                // plain calls, not a Proxy: a Proxy first reads every property, and a watcher that answers slowly would hold the whole tray back
                let _ = c.call_method(Some(WATCHER), "/StatusNotifierWatcher", Some(WATCHER), "RegisterStatusNotifierHost", &(host.as_str(),));
                if let Ok(m) = c.call_method(Some(WATCHER), "/StatusNotifierWatcher", Some("org.freedesktop.DBus.Properties"), "Get", &(WATCHER, "RegisteredStatusNotifierItems")) {
                    if let Ok(v) = m.body().deserialize::<OwnedValue>() {
                        if let Value::Array(a) = unwrap_val(&v) {
                            for e in a.inner() {
                                if let Value::Str(s) = e {
                                    adopt(&c, &items, &refresh, s.as_str());
                                }
                            }
                        }
                    }
                }
            }
            // only the interfaces we need, not every signal on the bus (fewer wake-ups)
            let rules = [
                zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).sender("org.freedesktop.DBus").and_then(|b| b.interface("org.freedesktop.DBus")).and_then(|b| b.member("NameOwnerChanged")).map(|b| b.build()),
                zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface("org.kde.StatusNotifierItem").map(|b| b.build()),
                zbus::MatchRule::builder().msg_type(zbus::message::Type::Signal).interface(WATCHER).map(|b| b.build()),
            ];
            if let Ok(dbus_proxy) = zbus::blocking::fdo::DBusProxy::new(&c) {
                for r in rules.into_iter().flatten() {
                    let _ = dbus_proxy.add_match_rule(r);
                }
            }
            let it = MessageIterator::from(&c);
            for m in it {
                let Ok(m) = m else { continue };
                if m.header().message_type() != zbus::message::Type::Signal {
                    continue;
                }
                let h = m.header();
                let iface = h.interface().map(|i| i.to_string()).unwrap_or_default();
                let member = h.member().map(|i| i.to_string()).unwrap_or_default();
                let sender = h.sender().map(|s| s.to_string()).unwrap_or_default();
                let path = h.path().map(|p| p.to_string()).unwrap_or_default();
                match (iface.as_str(), member.as_str()) {
                    // подсказку трей не показывает: NewToolTip (часто, у анимированных) — мимо
                    ("org.kde.StatusNotifierItem", sig) if sig != "NewToolTip" => {
                        // значок ищем по уникальному имени отправителя и пути, читаем в фоновой нити
                        let r = items.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|r| r.owner == sender && r.path == path).cloned();
                        if let Some(r) = r {
                            refresh.push(r.bus, r.path);
                        }
                    }
                    // Registered/Unregistered count only from the foreign watcher we joined: any program can send these signals
                    (WATCHER, "StatusNotifierItemRegistered") if watcher_signal_ok(own, &watcher_owner, &sender) => {
                        if let Ok(s) = m.body().deserialize::<String>() {
                            adopt(&c, &items, &refresh, &s);
                        }
                    }
                    (WATCHER, "StatusNotifierItemUnregistered") if watcher_signal_ok(own, &watcher_owner, &sender) => {
                        if let Ok(s) = m.body().deserialize::<String>() {
                            let (b, pa) = split_service(&s);
                            let key = format!("{b}{pa}");
                            items.lock().unwrap_or_else(|e| e.into_inner()).retain(|r| r.key() != key);
                            let _ = tx.send(Msg::Tray(TrayEv::Remove(key)));
                        }
                    }
                    ("org.freedesktop.DBus", "NameOwnerChanged") if sender == "org.freedesktop.DBus" => {
                        if let Ok((name, _old, new)) = m.body().deserialize::<(String, String, String)>() {
                            if name == WATCHER && !own {
                                watcher_owner = new.clone();
                            }
                            if new.is_empty() {
                                // the foreign watcher left: take the tray host role ourselves
                                if !own && name == WATCHER && !SHUT.load(Ordering::Relaxed) {
                                    own = c.request_name_with_flags(WATCHER, RequestNameFlags::DoNotQueue.into()).is_ok();
                                    if own {
                                        watcher_owner.clear();
                                    }
                                }
                                // ушёл процесс (уникальное имя) или его общеизвестное имя
                                let gone: Vec<String> = {
                                    let mut it = items.lock().unwrap_or_else(|e| e.into_inner());
                                    let g: Vec<String> = it.iter().filter(|r| r.owner == name || r.bus == name).map(Reg::key).collect();
                                    it.retain(|r| !g.contains(&r.key()));
                                    g
                                };
                                for k in gone {
                                    let _ = tx.send(Msg::Tray(TrayEv::Remove(k)));
                                }
                            } else {
                                // a well-known name changed hands: keep owner current so icon signals are not lost
                                let mut it = items.lock().unwrap_or_else(|e| e.into_inner());
                                for r in it.iter_mut().filter(|r| r.bus == name) {
                                    r.owner = new.clone();
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        })
        .ok();
}

/// The notification service against a private session bus: the spec's fixtures go in through D-Bus, and what the shell would show comes out.
/// `dbus-daemon` is started for the test and the test runs itself again in a child process with that bus (changing the bus of this process
/// would disturb the other tests), so the outer test needs `dbus-daemon` and skips with a note when there is none.
#[cfg(test)]
mod bus_tests {
    use super::*;
    use std::collections::HashMap;
    use std::process::{Command, Stdio};

    /// the outer test: a private bus, the inner test in a child with DBUS_SESSION_BUS_ADDRESS pointing at it
    #[test]
    fn notifications_over_a_private_bus() {
        let Ok(mut bus) = Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address=1"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            eprintln!("no dbus-daemon: the private-bus test is skipped");
            return;
        };
        use std::io::BufRead;
        let mut addr = String::new();
        std::io::BufReader::new(bus.stdout.take().unwrap()).read_line(&mut addr).unwrap();
        let st = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "dbus::bus_tests::inner_notifications_over_the_bus", "--ignored", "--nocapture", "--test-threads=1"])
            .env("DBUS_SESSION_BUS_ADDRESS", addr.trim())
            .status()
            .unwrap();
        let _ = bus.kill();
        let _ = bus.wait();
        assert!(st.success(), "the inner test failed (run it by hand: DBUS_SESSION_BUS_ADDRESS=<a private bus> cargo test inner_notifications -- --ignored)");
    }

    fn collect(rx: calloop::channel::Channel<Msg>, want: usize) -> Vec<Msg> {
        let mut ev: calloop::EventLoop<'static, Vec<Msg>> = calloop::EventLoop::try_new().unwrap();
        ev.handle()
            .insert_source(rx, |e, _, out: &mut Vec<Msg>| {
                if let calloop::channel::Event::Msg(m) = e {
                    out.push(m);
                }
            })
            .unwrap();
        let mut got = vec![];
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while got.len() < want && std::time::Instant::now() < end {
            ev.dispatch(Some(std::time::Duration::from_millis(100)), &mut got).unwrap();
        }
        got
    }

    #[test]
    #[ignore]
    fn inner_notifications_over_the_bus() {
        let (tx, rx) = calloop::channel::channel::<Msg>();
        spawn(tx, true, false);
        let c = {
            // the service takes its name a moment after the thread starts
            let mut c = None;
            for _ in 0..50 {
                if let Ok(conn) = zbus::blocking::Connection::session() {
                    let owned = conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &"org.freedesktop.Notifications").ok().and_then(|m| m.body().deserialize::<bool>().ok()).unwrap_or(false);
                    if owned {
                        c = Some(conn);
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            c.expect("the notification service did not appear on the private bus")
        };
        fn call<B: serde::Serialize + zbus::zvariant::DynamicType>(c: &zbus::blocking::Connection, m: &str, body: &B) -> zbus::Message {
            c.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), m, body).unwrap()
        }
        // the standard questions
        let caps: Vec<String> = call(&c, "GetCapabilities", &()).body().deserialize().unwrap();
        for need in ["actions", "body", "body-markup", "persistence"] {
            assert!(caps.iter().any(|x| x == need), "capability {need} missing in {caps:?}");
        }
        let (name, _vendor, _ver, spec): (String, String, String, String) = call(&c, "GetServerInformation", &()).body().deserialize().unwrap();
        assert_eq!((name.as_str(), spec.as_str()), ("neri-shell", "1.2"));
        let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
        let notify = |app: &str, replaces: u32, summary: &str, body: &str, actions: Vec<&str>, hints: &HashMap<&str, zbus::zvariant::Value>, timeout: i32| -> u32 {
            call(&c, "Notify", &(app, replaces, "", summary, body, actions, hints, timeout)).body().deserialize().unwrap()
        };
        // 1. a plain one: the id is new, urgency defaults to normal, the timeout is the sender's
        let id1 = notify("app", 0, "Hello", "plain body", vec![], &hints, -1);
        assert!(id1 > 0);
        // 2. replacing it keeps the id (only the sender's own can be replaced)
        let id2 = notify("app", id1, "Hello again", "", vec![], &hints, 3000);
        assert_eq!(id2, id1);
        // 3. actions come as key/label pairs, an odd tail is dropped, and more than the limit are cut
        let many: Vec<String> = (0..40).flat_map(|i| [format!("k{i}"), format!("label {i}")]).collect();
        let many_ref: Vec<&str> = many.iter().map(|s| s.as_str()).collect();
        let id3 = notify("app", 0, "Actions", "", many_ref, &hints, -1);
        // 4. urgency critical, markup stripped, a very long body capped
        let mut h = HashMap::new();
        h.insert("urgency", zbus::zvariant::Value::U8(2));
        let long = "x".repeat(MAX_BODY * 3);
        let id4 = notify("app", 0, "<b>Bold</b> summary", &format!("<i>body</i> {long}"), vec![], &h, 0);
        assert_ne!(id4, id3);
        let got = collect(rx, 4);
        assert_eq!(got.len(), 4, "four notifications must arrive");
        let n = |m: &Msg| match m {
            Msg::Notif(n) => n.id,
            _ => 0,
        };
        let get = |id: u32| -> &Incoming { got.iter().rev().find_map(|m| if let Msg::Notif(i) = m { (i.id == id).then_some(i) } else { None }).unwrap() };
        let _ = n;
        let one = got.iter().find_map(|m| if let Msg::Notif(i) = m { (i.summary == "Hello").then_some(i) } else { None }).unwrap();
        assert_eq!((one.body.as_str(), one.urgency, one.timeout, one.app.as_str()), ("plain body", 1, -1, "app"));
        assert_eq!(get(id1).summary, "Hello again", "the replacement shows under the same id");
        assert_eq!(get(id3).actions.len(), MAX_ACTIONS, "actions are capped");
        assert_eq!(get(id3).actions[0], ("k0".to_string(), "label 0".to_string()));
        let crit = get(id4);
        assert_eq!(crit.urgency, 2);
        assert_eq!(crit.summary, "Bold summary", "markup is text, never rendered");
        assert!(crit.body.starts_with("body ") && !crit.body.contains('<'), "markup stripped: {:?}", &crit.body[..20.min(crit.body.len())]);
        // capped to the limit, plus the ellipsis that says it was cut
        assert!(crit.body.chars().count() <= MAX_BODY + 1 && crit.body.ends_with('…'), "a long body is capped and marked ({} chars)", crit.body.chars().count());
    }
}

#[cfg(test)]
mod tray_tests {
    use super::*;

    #[test]
    fn the_tray_takes_a_known_item_again_and_stops_at_64() {
        let regs: Regs = Arc::new(Mutex::new(Vec::new()));
        let r = |i: usize| Reg { bus: format!(":1.{i}"), path: "/StatusNotifierItem".into(), owner: format!(":1.{i}") };
        assert!(reg_put(&regs, r(1)));
        assert!(reg_put(&regs, r(1)), "the same item again is an update, not a second entry");
        assert_eq!(regs.lock().unwrap().len(), 1);
        for i in 2..=64 {
            assert!(reg_put(&regs, r(i)));
        }
        assert!(!reg_put(&regs, r(65)), "a program that registers icons in a loop does not fill the bar");
        assert!(reg_put(&regs, r(5)), "an item that is already there can still be updated at the ceiling");
        assert_eq!(regs.lock().unwrap().len(), 64);
    }
}

/// The tray against a private bus: a program registers a StatusNotifierItem with the watcher the shell owns, the shell reads its properties and
/// the item arrives as a tray event; the watcher lists it. Same shape as `bus_tests` (outer test starts the bus, inner test runs against it).
#[cfg(test)]
mod tray_bus_tests {
    use super::*;
    use std::process::{Command, Stdio};

    struct Item;
    #[zbus::interface(name = "org.kde.StatusNotifierItem")]
    impl Item {
        #[zbus(property)]
        fn id(&self) -> String {
            "testapp".into()
        }
        #[zbus(property)]
        fn title(&self) -> String {
            "Test application".into()
        }
        #[zbus(property)]
        fn status(&self) -> String {
            "Active".into()
        }
        #[zbus(property)]
        fn icon_name(&self) -> String {
            "mail-unread".into()
        }
        #[zbus(property)]
        fn item_is_menu(&self) -> bool {
            false
        }
    }

    #[test]
    fn a_tray_item_registers_over_a_private_bus() {
        let Ok(mut bus) = Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address=1"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            eprintln!("no dbus-daemon: the private-bus tray test is skipped");
            return;
        };
        use std::io::BufRead;
        let mut addr = String::new();
        std::io::BufReader::new(bus.stdout.take().unwrap()).read_line(&mut addr).unwrap();
        let st = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "dbus::tray_bus_tests::inner_tray_over_the_bus", "--ignored", "--nocapture", "--test-threads=1"])
            .env("DBUS_SESSION_BUS_ADDRESS", addr.trim())
            .status()
            .unwrap();
        let _ = bus.kill();
        let _ = bus.wait();
        assert!(st.success(), "the inner tray test failed (run it by hand against a private bus: cargo test inner_tray -- --ignored)");
    }

    #[test]
    #[ignore]
    fn inner_tray_over_the_bus() {
        let (tx, rx) = calloop::channel::channel::<Msg>();
        spawn(tx, false, true);
        // the program: its own connection, an item object, registered with the watcher by its bus name
        let app = {
            let mut c = None;
            for _ in 0..50 {
                if let Ok(conn) = zbus::blocking::Connection::session() {
                    let up = conn.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &"org.kde.StatusNotifierWatcher").ok().and_then(|m| m.body().deserialize::<bool>().ok()).unwrap_or(false);
                    if up {
                        c = Some(conn);
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            c.expect("the tray watcher did not appear on the private bus")
        };
        app.object_server().at("/StatusNotifierItem", Item).unwrap();
        let me = app.unique_name().unwrap().to_string();
        app.call_method(Some("org.kde.StatusNotifierWatcher"), "/StatusNotifierWatcher", Some("org.kde.StatusNotifierWatcher"), "RegisterStatusNotifierItem", &(me.as_str(),)).unwrap();
        // the watcher lists it
        let items: Vec<String> = zbus::blocking::Proxy::new(&app, "org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", "org.kde.StatusNotifierWatcher").unwrap().get_property("RegisteredStatusNotifierItems").unwrap();
        assert_eq!(items, vec![format!("{me}/StatusNotifierItem")]);
        // and the shell got the event with what the program said
        let mut ev: calloop::EventLoop<'static, Vec<Msg>> = calloop::EventLoop::try_new().unwrap();
        ev.handle().insert_source(rx, |e, _, out: &mut Vec<Msg>| {
            if let calloop::channel::Event::Msg(m) = e {
                out.push(m);
            }
        }).unwrap();
        let mut got = vec![];
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !got.iter().any(|m| matches!(m, Msg::Tray(TrayEv::Upsert(_)))) && std::time::Instant::now() < end {
            ev.dispatch(Some(std::time::Duration::from_millis(100)), &mut got).unwrap();
        }
        let up = got.iter().find_map(|m| if let Msg::Tray(TrayEv::Upsert(u)) = m { Some((u.id.clone(), u.title.clone(), u.status.clone(), u.icon.clone(), u.bus.clone(), u.path.clone())) } else { None }).expect("no tray event arrived");
        assert_eq!((up.0.as_str(), up.1.as_str(), up.2.as_str(), up.3.as_str()), ("testapp", "Test application", "Active", "mail-unread"));
        assert_eq!((up.4.as_str(), up.5.as_str()), (me.as_str(), "/StatusNotifierItem"));
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn refresh_queue_dedups_and_caps() {
        let q = RefreshQueue::new();
        q.push(":1.1".into(), "/a".into());
        q.push(":1.1".into(), "/a".into());
        assert_eq!(q.0 .0.lock().unwrap().len(), 1, "the same icon queued twice is read once");
        for i in 0..200 {
            q.push(format!(":1.{i}"), "/b".into());
        }
        assert_eq!(q.0 .0.lock().unwrap().len(), RefreshQueue::MAX, "a flood of icons stops at the cap");
        assert_eq!(q.pop(), (":1.1".to_string(), "/a".to_string()), "first in, first out");
    }

    #[test]
    fn only_the_watcher_we_joined_may_register_icons() {
        assert!(watcher_signal_ok(false, ":1.7", ":1.7"));
        assert!(!watcher_signal_ok(false, ":1.7", ":1.99"), "another program cannot fake a registration");
        assert!(!watcher_signal_ok(false, "", ":1.99"), "no foreign watcher known: nothing is believed");
        assert!(!watcher_signal_ok(true, ":1.7", ":1.7"), "when we are the watcher we do not listen to the signal");
    }

    fn owner_of(c: &zbus::blocking::Connection, name: &str) -> Option<String> {
        c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetNameOwner", &(name,)).ok().and_then(|m| m.body().deserialize::<String>().ok())
    }

    fn wait_for(what: &str, mut f: impl FnMut() -> bool) {
        // 30 s: the gate runs next to builds of other work, and a loaded machine took more than the old 6 s (a flaky red, not a bug)
        for _ in 0..300 {
            if f() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("timed out: {what}");
    }

    /// outer: a private bus, the inner test in a child process with that bus (the bus of this process must not change)
    #[test]
    fn names_follow_the_shell_lifecycle_over_a_private_bus() {
        let Ok(mut bus) = Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address=1"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
            eprintln!("no dbus-daemon: the lifecycle test is skipped");
            return;
        };
        use std::io::BufRead;
        let mut addr = String::new();
        std::io::BufReader::new(bus.stdout.take().unwrap()).read_line(&mut addr).unwrap();
        let st = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "dbus::lifecycle_tests::inner_names_follow_the_lifecycle", "--ignored", "--nocapture", "--test-threads=1"])
            .env("DBUS_SESSION_BUS_ADDRESS", addr.trim())
            .status()
            .unwrap();
        let _ = bus.kill();
        let _ = bus.wait();
        assert!(st.success(), "the inner lifecycle test failed (run by hand against a private bus: cargo test inner_names_follow -- --ignored)");
    }

    #[test]
    #[ignore]
    fn inner_names_follow_the_lifecycle() {
        // a foreign tray watcher (another program) is on the bus first: the shell joins it as a host and does not own the name
        let other = zbus::blocking::Connection::session().unwrap();
        other.object_server().at("/StatusNotifierWatcher", Watcher { items: Arc::new(Mutex::new(Vec::new())), refresh: RefreshQueue::new() }).unwrap();
        other.request_name(WATCHER).unwrap();
        let (tx, _rx) = calloop::channel::channel::<Msg>();
        spawn(tx, true, true);
        let probe = zbus::blocking::Connection::session().unwrap();
        wait_for("the notification service", || owner_of(&probe, "org.freedesktop.Notifications").is_some());
        let other_name = other.unique_name().unwrap().to_string();
        assert_eq!(owner_of(&probe, WATCHER).as_deref(), Some(other_name.as_str()), "a running watcher is not taken over");
        wait_for("the host name", || owner_of(&probe, &format!("org.kde.StatusNotifierHost-{}", std::process::id())).is_some());
        // the foreign watcher leaves: the shell takes the role at once
        other.release_name(WATCHER).unwrap();
        wait_for("the shell takes the watcher", || owner_of(&probe, WATCHER).is_some_and(|o| o != other_name));
        let shell = owner_of(&probe, "org.freedesktop.Notifications").unwrap();
        assert_eq!(owner_of(&probe, WATCHER).unwrap(), shell, "one connection holds both names");
        // clean exit: every name is given back, and a second call is harmless
        shutdown();
        shutdown();
        wait_for("the names are released", || owner_of(&probe, "org.freedesktop.Notifications").is_none() && owner_of(&probe, WATCHER).is_none());
        assert!(owner_of(&probe, &format!("org.kde.StatusNotifierHost-{}", std::process::id())).is_none());
    }
}
