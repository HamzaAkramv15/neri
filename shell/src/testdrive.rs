// Тестовый вход для сквозных проверок (tools/e2e.sh): живой шелл во вложенном niri получает «нажатия» и значения ползунков по IPC и
// пишет в файл, что видно на экране. Только при NERI_TEST_IPC=1 (его выставляет вложенная сессия tools/nested-session.sh): на настоящем
// столе этой лазейки нет. Команды (после `t:`):
//   zones KIND            — записать зоны поверхности (x y w h Act) в $XDG_RUNTIME_DIR/neri-test-out.txt
//   click KIND ТЕКСТ [r]  — нажать (r — правой кнопкой) первую сверху зону, чей Act содержит ТЕКСТ
//   slider КЛЮЧ ЗНАЧЕНИЕ  — выставить ползунок настроек так, как это делает перетаскивание
//   clearnotifs           — очистить историю и карточки уведомлений (чистое начало случая)
//   lq ТЕКСТ              — набрать запрос в открытом лаунчере; пишет строки результата «название | подпись»
//   wins | titledrag ID X Y | titledrop ID | snaphint — режим «стол» (см. ниже в коде)
//   sscroll PX            — страница настроек прокручена на PX вниз (зоны строк вне видимой части не рисуются)
//   close                 — закрыть все окна, панели и меню (чистое начало случая)
//   bardrag SIDE:INDEX|new:ID TOSIDE TOINDEX — перетащить фишку модуля бара (вкладка бар → модули)
//   nav next|prev|activate|left|right — обход с клавиатуры в окне настроек; пишет выбранный узел
//   tree                  — дерево доступности окна настроек
//   type ТЕКСТ            — набрать ТЕКСТ по буквам тем же путём, что клавиатура (on_key); «\n» в конце — Enter
//   lockinfo              — заперт ли экран и сколько букв в поле пароля (сам текст не пишется), подряд неверных и сколько секунд ждать: «locked 1 len 3 fails 0 wait 0»
//   notifs                — сколько в истории уведомлений и заголовки (по одному на строку): «count N», потом строки (проверка того, что шелл сказал сам)
//   island                — id уведомления на таблетке, начальная и текущая ширина, мс с последней отрисовки, показана ли таблетка сейчас (1/0)
// KIND: modal | bar | popup | dock | menu | widget:ID. Нажатие идёт тем же путём, что и мышь (`on_click`), с центром зоны.

use crate::app::{App, SKind};
use crate::gfx::R;
use crate::ui::Act;

fn kind_of(k: &str) -> Option<SKind> {
    Some(match k {
        "modal" => SKind::Modal,
        "bar" => SKind::Bar,
        "popup" => SKind::Popup,
        "notifs" => SKind::Notifs,
        "dock" => SKind::Dock,
        "menu" => SKind::Menu,
        "editbar" => SKind::EditBar,
        "taskbar" => SKind::Taskbar,
        "switcher" => SKind::Switcher,
        "tbhover" => SKind::TbHover,
        "icons" => SKind::DeskIcons,
        w if w.starts_with("title:") => SKind::Title(w.strip_prefix("title:")?.parse().ok()?),
        w => SKind::Widget(w.strip_prefix("widget:")?.parse().ok()?),
    })
}

impl App {
    pub fn test_cmd(&mut self, c: &str) {
        if std::env::var_os("NERI_TEST_IPC").is_none() {
            return;
        }
        let out = std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("neri-test-out.txt");
        let mut it = c.split_whitespace();
        match it.next() {
            Some("zones") => {
                let Some(kind) = it.next().and_then(kind_of) else { return };
                let mut s = String::new();
                for (sid, surf) in self.surfs.iter().filter(|(_, s)| s.kind == kind) {
                    for z in &surf.zones {
                        s.push_str(&format!("{sid} {} {} {} {} {:?}\n", z.r.x, z.r.y, z.r.w, z.r.h, z.act));
                    }
                }
                let _ = std::fs::write(out, s); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            Some("click") => {
                let Some(kind) = it.next().and_then(kind_of) else { return };
                let pat = it.next().unwrap_or("");
                let right = it.next() == Some("r");
                let hit = self.surfs.iter().filter(|(_, s)| s.kind == kind).find_map(|(sid, s)| s.zones.iter().rev().find(|z| format!("{:?}", z.act).contains(pat)).map(|z| (*sid, z.act.clone(), z.r)));
                match hit {
                    Some((sid, act, r)) => {
                        let _ = std::fs::write(&out, format!("clicked {sid} {act:?}\n")); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
                        // 0x110 — левая кнопка, 0x111 — правая (как в evdev)
                        self.on_click(act, if right { 0x111 } else { 0x110 }, sid, r, false);
                    }
                    None => {
                        let _ = std::fs::write(&out, format!("no zone matches {pat}\n")); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
                    }
                }
            }
            // режим «стол»: `wins` — окна niri (id приложение x y w h фокус свёрнуто плавает), `titledrag ID X Y` — потянуть заголовок так,
            // чтобы указатель оказался в (X, Y) монитора, `titledrop ID` — отпустить, `snaphint` — зона под подсказкой
            // Alt+Tab шелла: `swstate` — «open|closed выбор программы? id,id,…», `swalt` — отпустить Alt, `swnav left|right|up|down|esc|enter|g|tab`
            Some("swstate") => {
                let s = match &self.st.switcher {
                    Some(sw) => format!("open {} {} {}\n", sw.sel, sw.apps as u8, sw.items.iter().map(|i| i.id.to_string()).collect::<Vec<_>>().join(",")),
                    None => "closed\n".into(),
                };
                let _ = std::fs::write(out, s); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            // лаунчер: `lmode` — «list» (список всех программ), «search» или «closed»
            Some("lmode") => {
                let s = match (self.st.modal, self.st.launcher.list) {
                    (Some(crate::app::Modal::Launcher), true) => "list\n",
                    (Some(crate::app::Modal::Launcher), false) => "search\n",
                    _ => "closed\n",
                };
                let _ = std::fs::write(out, s); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            // список окон над записью панели задач: `tbopen ID` открывает его, как после наведения; `tbstate` — «open id,id» или «closed»
            Some("tbopen") => {
                if let Some(id) = it.next().and_then(|x| x.parse().ok()) {
                    let r = self.tbhover_open(id);
                    let _ = std::fs::write(&out, format!("{r:?}\n")); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
                }
            }
            Some("tbstate") => {
                let s = match &self.st.tbhover {
                    Some(ids) => format!("open {}\n", ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",")),
                    None => "closed\n".into(),
                };
                let _ = std::fs::write(out, s); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            // меню «пуск»: `startstate` — «open ВЫБОР ВКЛАДКА ЧИСЛО_КЛЕТОК ЗАПРОС» или «closed»; `startkey NAME` — клавиша меню; `starttype TEXT` — набор
            Some("startstate") => {
                let s = if self.st.popup_is("start") {
                    let v = crate::desk::start::view(&self.st);
                    let s = &self.st.start;
                    format!("open {} {} {} {}\n", s.cur, s.all as u8, v.total(), s.field.text)
                } else {
                    "closed\n".into()
                };
                let _ = std::fs::write(out, s); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            Some("startkey") => {
                use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
                let sym = match it.next() {
                    Some("Tab") => Keysym::Tab,
                    Some("Enter") => Keysym::Return,
                    Some("Esc") => Keysym::Escape,
                    Some("Up") => Keysym::Up,
                    Some("Down") => Keysym::Down,
                    Some("Left") => Keysym::Left,
                    Some("Right") => Keysym::Right,
                    Some("End") => Keysym::End,
                    _ => return,
                };
                self.popup_key(&KeyEvent { time: 0, raw_code: 0, keysym: sym, utf8: None });
            }
            Some("starttype") => {
                use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
                let text = c.trim_start().strip_prefix("starttype").unwrap_or("").strip_prefix(' ').unwrap_or("").to_string();
                for ch in text.chars() {
                    self.popup_key(&KeyEvent { time: 0, raw_code: 0, keysym: Keysym::from(ch as u32), utf8: Some(ch.to_string()) });
                }
            }
            // значки стола: `dicostate` — «open ВЫБОР|- РЕНЕЙМ|- имя@столбец,строка …» или «closed»; `dicokey NAME` — клавиша; `dicotype TEXT` — набор в поле
            // переименования; `dicodrag ИМЯ СТОЛБЕЦ СТРОКА` — перетащить значок в клетку и отпустить; `dicorescan` — прочитать папку сейчас
            Some("dicostate") => {
                let s = match self.find(&SKind::DeskIcons).first().and_then(|id| self.surfs.get(id)) {
                    Some(sf) => {
                        let lay = crate::desk::icons::layout(&self.st, &sf.output, sf.w, sf.h);
                        let is = &self.st.icons;
                        format!("open {} {} {} {}\n", is.sel.as_deref().unwrap_or("-").replace(' ', "_"), is.rename.as_ref().map_or("-", |r| r.1.text.as_str()).replace(' ', "_"), self.st.set.desk_icon_sort, lay.iter().map(|(i, p)| format!("{}@{},{}", is.entries[*i].name.replace(' ', "_"), p.0, p.1)).collect::<Vec<_>>().join(" "))
                    }
                    None => "closed\n".into(),
                };
                let _ = std::fs::write(out, s); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            Some("dicorescan") => self.dico_rescan(true),
            Some("dicokey") => {
                use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
                let sym = match it.next() {
                    Some("Enter") => Keysym::Return,
                    Some("Esc") => Keysym::Escape,
                    Some("F2") => Keysym::F2,
                    Some("Delete") => Keysym::Delete,
                    Some("Up") => Keysym::Up,
                    Some("Down") => Keysym::Down,
                    Some("Left") => Keysym::Left,
                    Some("Right") => Keysym::Right,
                    _ => return,
                };
                self.dico_key(&KeyEvent { time: 0, raw_code: 0, keysym: sym, utf8: None });
            }
            Some("dicotype") => {
                use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
                let text = c.trim_start().strip_prefix("dicotype").unwrap_or("").strip_prefix(' ').unwrap_or("").replace("\\b", "\u{8}");
                for ch in text.chars() {
                    let sym = if ch == '\u{8}' { Keysym::BackSpace } else { Keysym::from(ch as u32) };
                    self.dico_key(&KeyEvent { time: 0, raw_code: 0, keysym: sym, utf8: (ch != '\u{8}').then(|| ch.to_string()) });
                }
            }
            Some("dicodrag") => {
                let name = it.next().unwrap_or("").to_string();
                let (col, row): (i32, i32) = (it.next().and_then(|v| v.parse().ok()).unwrap_or(0), it.next().and_then(|v| v.parse().ok()).unwrap_or(0));
                let Some(sf) = self.find(&SKind::DeskIcons).first().and_then(|id| self.surfs.get(id)).map(|s| (s.w, s.h, s.output.clone())) else { return };
                let lay = crate::desk::icons::layout(&self.st, &sf.2, sf.0, sf.1);
                let size = self.st.set.desk_icon_size.clone();
                if let Some((i, (_, p))) = lay.iter().enumerate().find(|(_, (ei, _))| self.st.icons.entries[*ei].name == name) {
                    let (from, to) = (crate::desk::icons::cell_rect(&size, p.0, p.1), crate::desk::icons::cell_rect(&size, col, row));
                    self.dico_drag(i, (from.x + 10, from.y + 10), (to.x + 10, to.y + 10));
                    self.dico_drop();
                }
            }
            Some("swalt") => self.switcher_commit(None),
            Some("swnav") => {
                use smithay_client_toolkit::seat::keyboard::Keysym as K;
                let k = match it.next() {
                    Some("left") => K::Left,
                    Some("right") => K::Right,
                    Some("up") => K::Up,
                    Some("down") => K::Down,
                    Some("esc") => K::Escape,
                    Some("enter") => K::Return,
                    Some("g") => K::g,
                    Some("tab") => K::Tab,
                    _ => return,
                };
                self.switcher_sym(k, false);
            }
            Some("wins") => {
                let mut s = String::new();
                for w in &self.st.niri.wins {
                    let (x, y) = w.layout.pos.unwrap_or((-1.0, -1.0));
                    s.push_str(&format!("{} {} {} {} {} {} {} {} {}\n", w.id, w.app_id, x.round(), y.round(), w.layout.size.0.round(), w.layout.size.1.round(), w.focused as u8, self.st.niri.is_min(w) as u8, w.floating as u8));
                }
                let _ = std::fs::write(out, s); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            Some("titledrag") => {
                let v: Vec<f64> = it.filter_map(|x| x.parse().ok()).collect();
                if let [id, tx, ty] = v[..] {
                    let win = id as u64;
                    let Some((sid, m, sz, o)) = self.surfs.iter().find(|(_, s)| s.kind == SKind::Title(win)).map(|(i, s)| (*i, s.margin, (s.w, s.h), s.output.clone())) else { return };
                    let (px, py) = (m.0 as f64 + 40.0, m.1 as f64 + sz.1 as f64 / 2.0);
                    let shift = self.snap_drag_begin(win, sid, px);
                    self.title_drag(win, sid, (m.0 + shift, m.1), tx - px, ty - py);
                    self.snap_update(win, &o, tx, ty);
                }
            }
            Some("titledrop") => {
                if let Some(win) = it.next().and_then(|x| x.parse::<u64>().ok()) {
                    self.title_release(win, true);
                }
            }
            // a cell of the layout flyout picked, as a click would: `t:flypick WIN LAYOUT ZONE`
            Some("flypick") => {
                let n: Vec<u64> = it.filter_map(|x| x.parse().ok()).collect();
                if let [w, l, z] = n[..] {
                    self.flyout_pick(w, l as u8, z as u8);
                }
            }
            Some("snaphint") => {
                let _ = std::fs::write(out, format!("{:?}\n", self.snap.as_ref().map(|h| (h.zone, h.rect.x, h.rect.y, h.rect.w, h.rect.h)))); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            // the settings page scrolled to PX down (the zones of a row outside the view are not drawn): `t:sscroll 900`
            Some("sscroll") => {
                let at = it.next().and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
                self.st.sscroll = (at, self.st.stab);
                self.dirty(&SKind::Modal);
            }
            Some("close") => self.close_all(),
            // an application chosen for a shortcut (what the launcher's pick mode does): `t:keyapp ID NAME`
            Some("keyapp") => {
                let id = it.next().unwrap_or("").to_string();
                let name = it.collect::<Vec<_>>().join(" ");
                self.keys_app_picked(&id, &name, "");
            }
            // the recorder gets this combination, as if the keys were pressed: `t:keyrec Mod+Alt+F`
            Some("keyrec") => {
                let combo = it.next().unwrap_or("").to_string();
                if let Some(id) = self.st.keys.capture.clone() {
                    self.keys_got(id, Some(combo));
                }
            }
            Some("type") => {
                let text = c.trim_start().strip_prefix("type").unwrap_or("").strip_prefix(' ').unwrap_or("").replace("\\n", "\n").replace("\\x1b", "\u{1b}");
                for ch in text.chars() {
                    let (sym, utf8) = if ch == '\u{1b}' { (smithay_client_toolkit::seat::keyboard::Keysym::Escape, None) } else if ch == '\n' { (smithay_client_toolkit::seat::keyboard::Keysym::Return, None) } else { (smithay_client_toolkit::seat::keyboard::Keysym::from(ch as u32), Some(ch.to_string())) };
                    let e = smithay_client_toolkit::seat::keyboard::KeyEvent { time: 0, raw_code: 0, keysym: sym, utf8 };
                    self.on_key(&e);
                }
            }
            // `t:key NAME`: one named key as if it were pressed (Tab Enter Esc Space Up Down Left Right Home End PageUp PageDown); for the keyboard cases
            Some("key") => {
                use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
                let sym = match it.next() {
                    Some("Tab") => Keysym::Tab,
                    Some("Enter") => Keysym::Return,
                    Some("Esc") => Keysym::Escape,
                    Some("Space") => Keysym::space,
                    Some("Up") => Keysym::Up,
                    Some("Down") => Keysym::Down,
                    Some("Left") => Keysym::Left,
                    Some("Right") => Keysym::Right,
                    Some("Home") => Keysym::Home,
                    Some("End") => Keysym::End,
                    Some("PageUp") => Keysym::Page_Up,
                    Some("PageDown") => Keysym::Page_Down,
                    _ => return,
                };
                self.on_key(&KeyEvent { time: 0, raw_code: 0, keysym: sym, utf8: None });
            }
            Some("snooze") => {
                // snooze SECS — put the newest card away for SECS seconds (the menu's entries are minutes; a test cannot wait that long)
                let secs = it.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(5);
                if let Some(id) = self.st.notifs.popups.last().copied() {
                    self.notif_snooze(id, secs);
                }
            }
            Some("notifinfo") => {
                // notifinfo — what the notification state holds: shown cards, history, snoozed, and the titles of the shown ones
                let n = &self.st.notifs;
                let titles: Vec<String> = n.popups.iter().filter_map(|i| n.get(*i)).map(|x| x.summary.clone()).collect();
                let _ = std::fs::write(out, format!("popups {} history {} snoozed {} titles {}\n", n.popups.len(), n.history.len(), n.snoozed.len(), titles.join("|"))); // ignore-ok: answer file of the test driver
            }
            Some("vizinfo") => {
                // vizinfo — the equaliser the shell measured (bands, strongest band), the player it sees and what the island shows now
                let v = &self.st.viz;
                let max = v.iter().cloned().fold(0.0f32, f32::max);
                let osd = self.st.osd.map(|(k, _)| k).unwrap_or("none");
                let _ = std::fs::write(out, format!("bands {} max {:.3} status {} title {} osd {} pill {}\n", v.len(), max, self.st.media.status, self.st.media.title, osd, crate::island::shows(&self.st) as u8)); // ignore-ok: answer file of the test driver
            }
            Some("setjson") => {
                // setjson {"barCenter":["media"]} — settings laid over the current ones, as the settings file would carry them (the same path the shot tool uses)
                let text = c.trim_start().strip_prefix("setjson").unwrap_or("").trim();
                if let (Ok(serde_json::Value::Object(mut base)), Ok(serde_json::Value::Object(over))) = (serde_json::to_value(&self.st.set), serde_json::from_str::<serde_json::Value>(text)) {
                    base.extend(over);
                    if let Ok(mut s) = serde_json::from_value::<crate::config::Settings>(serde_json::Value::Object(base)) {
                        s.sanitize();
                        self.st.set = s;
                        self.settings_changed();
                    }
                }
            }
            Some("look") => {
                // look ID — the look as the settings window changes it (orbit, hybrid, plain): the same path, `Settings::set_look` and `settings_changed`
                let id = it.next().unwrap_or("hybrid").to_string();
                self.st.set.set_look(&id);
                self.settings_changed();
            }
            Some("replyinfo") => {
                // replyinfo — the inline reply field: which card, whether the keyboard is on it, the text, the surfaces and how they ask for the keyboard
                let n = &self.st.notifs;
                let kb = self.find(&SKind::Notifs).len();
                let _ = std::fs::write(out, format!("replying {} focus {} text {} surfs {} kb {:?}\n", n.replying.unwrap_or(0), n.reply_focus as u8, self.st.reply.field.text, kb, crate::reply::kb_mode(n.replying.is_some()))); // ignore-ok: answer file of the test driver
            }
            Some("replykey") => {
                // replykey TEXT — keys straight to the toast's reply field (a nested session has no real keyboard focus to give it): not the compositor's focus path
                let text = c.trim_start().strip_prefix("replykey").unwrap_or("").strip_prefix(' ').unwrap_or("").replace("\\n", "\n").replace("\\x1b", "\u{1b}");
                for ch in text.chars() {
                    let (sym, utf8) = if ch == '\u{1b}' { (smithay_client_toolkit::seat::keyboard::Keysym::Escape, None) } else if ch == '\n' { (smithay_client_toolkit::seat::keyboard::Keysym::Return, None) } else { (smithay_client_toolkit::seat::keyboard::Keysym::from(ch as u32), Some(ch.to_string())) };
                    self.notif_key(&smithay_client_toolkit::seat::keyboard::KeyEvent { time: 0, raw_code: 0, keysym: sym, utf8 });
                }
            }
            Some("lockinfo") => {
                let _ = std::fs::write(out, format!("locked {} surfs {} len {} fails {} wait {}\n", self.lock.is_some() as u8, self.lock_surfs.len(), self.st.lock_field.text.chars().count(), self.st.lock_fails, self.st.lock_wait.map_or(0, |t| { let d = t.saturating_duration_since(std::time::Instant::now()); if d.is_zero() { 0 } else { d.as_secs() + 1 } }))); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            Some("lq") => {
                // lq ТЕКСТ — набрать запрос в открытом лаунчере и записать строки результата: «название | подпись»
                let q = c.trim_start().strip_prefix("lq").unwrap_or("").trim().to_string();
                self.st.launcher.field.set(&q);
                self.launcher_typed();
                let rows: String = self.st.launcher.items.iter().map(|i| format!("{} | {}\n", i.name, i.sub)).collect();
                let _ = std::fs::write(out, rows); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            Some("notifs") => {
                let rows: String = self.st.notifs.history.iter().map(|n| format!("{}\n", n.summary)).collect();
                let _ = std::fs::write(out, format!("count {}\n{rows}", self.st.notifs.history.len())); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            // `t:fakemusic`: a playing player on the shell's own state and a synthetic equaliser stream every 30 ms (no sound device is touched);
            // `t:volsweep`: eight volume steps a second for three seconds. Both are for NERI_PROFILE measurements in a nested session
            Some("fakemusic") => {
                let me = &mut self.st.media;
                me.status = "Playing".into();
                me.title = "Midnight City".into();
                me.artist = "M83".into();
                me.length = 240.0;
                me.at = std::time::Instant::now();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    for k in 0..400u32 {
                        let v: Vec<f32> = (0..crate::audio::BANDS).map(|b| 0.5 + 0.5 * ((k as f32 * 0.35) + b as f32 * 0.9).sin()).collect();
                        if tx.send(crate::app::Msg::Viz(v)).is_err() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(30));
                    }
                });
                self.dirty_where(|k| matches!(k, SKind::Bar | SKind::Popup));
            }
            Some("volsweep") => {
                let (tx, mut a) = (self.tx.clone(), self.st.audio.clone());
                a.ready = true;
                std::thread::spawn(move || {
                    for k in 0..24u32 {
                        a.volume = 0.30 + 0.01 * (k % 24) as f64;
                        if tx.send(crate::app::Msg::Audio(a.clone())).is_err() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(125));
                    }
                });
            }
            Some("clearnotifs") => {
                self.st.notifs.history.clear();
                self.st.notifs.popups.clear();
                self.st.notifs.leaving.clear();
                self.sync_notifs();
                self.dirty(&SKind::Bar);
            }
            Some("bardrag") => {
                // bardrag SIDE INDEX|new:ID  TOSIDE TOINDEX — как перетаскивание фишки в окне настроек (bartab.rs): места берутся из рядов последнего кадра
                let (Some(from), Some(ts), Some(ti)) = (it.next(), it.next().and_then(|v| v.parse::<usize>().ok()), it.next().and_then(|v| v.parse::<usize>().ok())) else { return };
                let rects = self.st.bar_ed.rects.borrow().clone();
                let areas = self.st.bar_ed.areas.get();
                // точка назначения: правее середины i-й фишки ряда, а пустой ряд — левый край ряда
                let (x, y) = match rects.iter().filter(|r| r.0 == ts).nth(ti.saturating_sub(1)).filter(|_| ti > 0) {
                    Some((_, _, r)) => (r.right() + 4, r.cy()),
                    None => (areas[ts].x + 10, areas[ts].y + 12),
                };
                let act = match from.strip_prefix("new:") {
                    Some(id) => Act::SModNew(id.to_string()),
                    None => {
                        let Some((si, i)) = from.split_once(':').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))) else { return };
                        Act::SModDrag(si, i)
                    }
                };
                let zone = R::new(x - 20, y - 10, 40, 20);
                self.bar_drag(&act, zone, (x as f64, y as f64), x as f64, y as f64);
                self.bar_drag(&act, zone, (x as f64, y as f64), x as f64 + 1.0, y as f64);
                self.bar_drop();
            }
            Some("nav") => {
                use crate::a11y::Nav;
                let nav = match it.next() {
                    Some("next") => Nav::Next,
                    Some("prev") => Nav::Prev,
                    Some("activate") => Nav::Activate,
                    Some("left") => Nav::Left,
                    Some("right") => Nav::Right,
                    _ => return,
                };
                self.a11y_nav(nav);
                let _ = std::fs::write(out, format!("{}\n", self.a11y_focus_name().unwrap_or_else(|| "none".into()))); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            Some("tree") => {
                let nodes = self.st.a11y_nodes.borrow();
                let s: String = nodes.iter().map(|n| format!("{:?} | {} | {} | {},{} {}x{} | checked={} selected={}\n", n.role, n.name, n.value, n.rect.x, n.rect.y, n.rect.w, n.rect.h, n.checked, n.selected)).collect();
                let _ = std::fs::write(out, s); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            // `t:hover bar [x y]`: put the pointer on the bar surface (default: the middle, 20 px down); `t:hover none` takes it away
            Some("hover") => {
                let what = it.next().unwrap_or("none");
                if what == "none" {
                    self.ptr = None;
                } else if let Some(kind) = kind_of(what) {
                    let hit = self.surfs.iter().find(|(_, s)| s.kind == kind).map(|(sid, s)| (*sid, s.w));
                    if let Some((sid, w)) = hit {
                        let x = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(w as f64 / 2.0);
                        let y = it.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(20.0);
                        self.ptr = Some((sid, x, y));
                    }
                }
                self.dirty(&SKind::Bar);
            }
            Some("island") => {
                let _ = std::fs::write(out, format!("{}\n", crate::island::debug_state(&self.st))); // ignore-ok: answer file of the test driver: a failed write shows as a missing answer in the test
            }
            Some("slider") => {
                if let (Some(key), Some(v)) = (it.next(), it.next().and_then(|v| v.parse::<f32>().ok())) {
                    self.slider_set(key, v);
                }
            }
            _ => {}
        }
    }
}
