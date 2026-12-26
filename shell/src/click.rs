// Клики и колесо: зона под курсором → действие. ЛКМ — основное, ПКМ — меню / второе,
// СКМ — третье (закрыть окно, свернуть). Колесо — громкость, столы, месяцы.

use crate::app::{App, Modal, SKind};
use crate::gfx::R;
use crate::ui::Act;
use crate::{audio, net};

const LMB: u32 = 0x110;
pub(crate) const RMB: u32 = 0x111;
const MMB: u32 = 0x112;

impl App {
    /// откуда открывать всплывашку: центр зоны в координатах монитора
    fn anchor(&self, sid: u32, zone: R) -> (String, i32, i32) {
        let s = self.surfs.get(&sid);
        let out = s.map(|s| s.output.clone()).unwrap_or_else(|| self.focus_out());
        let (mx, my) = s.map(|s| s.margin).unwrap_or((0, 0));
        (out, mx + zone.x + zone.w / 2, my + zone.bottom())
    }

    /// куда ставить меню у элемента бара (окно стола, значок трея): под ним у верхнего, над нижним
    /// (open_menu прижмёт), сбоку — у бокового; ax, ay — из anchor
    fn bar_menu_at(&self, out: &str, zone: R, ax: i32, ay: i32) -> (i32, i32) {
        let (_, br, _, bl) = self.bar_reserve(out);
        if bl > 0 {
            (bl + 4, ay - zone.h)
        } else if br > 0 {
            (i32::MAX / 2, ay - zone.h)
        } else if crate::bar::low(&self.st.set) {
            (ax - 20, ay)
        } else {
            (ax - 20, self.bar_bottom(out) + 2)
        }
    }

    pub fn on_click(&mut self, a: Act, button: u32, sid: u32, zone: R, double: bool) {
        let kind = self.surf_kind(sid);
        if matches!(a, Act::EyePick) {
            return self.eyedrop_take();
        }
        // клик мимо всплывашки/меню
        if kind == Some(SKind::Catcher) {
            self.close_popup();
            self.close_menu();
            return;
        }
        // правый щелчок по строке настроек, которая не заводская, возвращает её (в окне остаётся точка у строк, что отличаются)
        if button == 0x111 && kind == Some(SKind::Modal) && self.st.modal == Some(Modal::Settings) {
            if let Some(k) = a.setting_key() {
                if self.st.set.reset_key(k) {
                    self.settings_changed();
                    self.toast_note("настройка возвращена", "правый щелчок по строке возвращает её заводское значение");
                    return;
                }
            }
        }
        if self.settings_click(&a) {
            return;
        }
        // плитка панели управления (Y4): правый щелчок — её настройки, левый — её действие, и ждём, станет ли она какой надо
        if let Act::Tile(k) = a {
            if button == RMB {
                let target = match crate::control::settings_of(k) {
                    Some(tab) => Act::OpenTab(tab),
                    None if k == "wifi" => Act::Popup("net"),
                    None if k == "mic" || k == "mute" => Act::Pavu,
                    None => return,
                };
                return self.on_click(target, 0x110, sid, zone, double);
            }
            if crate::control::stateful(k) {
                let want = !crate::control::lit(&self.st, k);
                self.st.tile_pending = Some((k, want, std::time::Instant::now()));
            }
            let act = crate::control::act_of(&self.st, k);
            return self.on_click(act, button, sid, zone, double);
        }
        let (out, ax, ay) = self.anchor(sid, zone);
        match a {
            Act::Block => {
                if self.st.field_focus.is_some() && kind != Some(SKind::Modal) {
                    self.st.field_focus = None;
                }
            }
            Act::CloseModal => {
                // крестик мастера не закрывает его сразу: нечаянный щелчок не должен стоить настройки
                if self.st.welcome.is_some() {
                    self.welcome_ask();
                } else {
                    self.close_modal();
                }
            }
            // ── выбор обоев ─────────────────────────────────────────────────
            Act::WallPick(i) => self.walls_choose(i),
            Act::WallRole(a) => self.wallrole_act(a),
            Act::WallMode => self.walls_mode(),
            Act::WallFront(i) => self.walls_front(i),
            Act::WallsBack => self.walls_back(),
            Act::WallsDir => self.walls_ask(true),
            Act::WallsFile => self.walls_ask(false),
            // ── бар ─────────────────────────────────────────────────────────
            Act::Launcher => self.toggle_list(button == RMB),
            Act::Plug(cmd) => App::sh(&cmd),
            Act::NightToggle if button == RMB => self.night_preset(),
            Act::NightToggle => self.night_toggle(),
            Act::CaffeineToggle if button == RMB => self.caffeine_preset(),
            Act::CaffeineToggle => self.caffeine_toggle(),
            Act::ReplySend => self.reply_send(),
            Act::Power => self.toggle_modal(Modal::Power, false),
            Act::Settings => self.toggle_modal(Modal::Settings, false),
            Act::Curtain => self.curtain_cmd(""),
            Act::Ws(id) => {
                if let Some(ws) = self.st.niri.ws.iter().find(|w| w.id == id).cloned() {
                    self.st.niri.focus_ws(&ws);
                }
            }
            Act::Task(id) => match button {
                RMB => {
                    let (x, y) = if kind == Some(SKind::Bar) { self.bar_menu_at(&out, zone, ax, ay) } else { (ax - 20, ay + 2) };
                    self.open_window_menu(id, &out, x, y)
                }
                MMB => self.st.niri.close_window(id),
                _ => self.st.niri.toggle_minimize(id),
            },
            Act::Tray(svc) => {
                let Some(it) = self.st.tray.iter().find(|t| t.service == svc) else { return };
                let (bus, path, menu, is_menu) = (it.bus.clone(), it.path.clone(), it.menu.clone(), it.is_menu);
                // меню программы: под значком в баре или под её строкой во всплывашке трея
                let in_popup = kind == Some(SKind::Popup);
                self.tray_anchor = Some(if in_popup {
                    (out.clone(), ax - zone.w / 2 + 8, ay + 2)
                } else {
                    let (x, y) = self.bar_menu_at(&out, zone, ax, ay);
                    (out.clone(), x, y)
                });
                if button == RMB || (button == LMB && is_menu) {
                    if !menu.is_empty() {
                        crate::dbus::tray_menu(&svc, &bus, &menu, self.tx.clone());
                    } else {
                        crate::dbus::tray_call(&bus, &path, "ContextMenu", ax, ay);
                    }
                } else {
                    crate::dbus::tray_call(&bus, &path, if button == MMB { "SecondaryActivate" } else { "Activate" }, ax, ay);
                    // программа открыла окно: всплывашка трея своё сделала
                    if in_popup {
                        self.close_popup();
                    }
                }
            }
            Act::Mode => self.ipc("stacking"),
            Act::Kb => self.st.niri.act(serde_json::json!({"SwitchLayout": {"layout": "Next"}})),
            Act::Popup(k) => match (k, button) {
                ("sound", RMB) => audio::toggle_mute(),
                ("sound", MMB) => App::spawn(&["pavucontrol".into()]),
                // музыка: ПКМ — пауза/играть, СКМ — следующий трек
                ("media", RMB) => self.media_ctl("play-pause"),
                ("media", MMB) => self.media_ctl("next"),
                ("net", RMB) | ("bt", RMB) => App::spawn(&[if k == "net" { "nm-connection-editor" } else { "blueman-manager" }.into()]),
                ("cal", RMB) => {
                    self.st.set.dnd = !self.st.set.dnd;
                    self.settings_changed();
                }
                ("sys", RMB) => self.open_sysmon("overview"),
                ("profile", RMB) => self.prof_step(1),
                _ => self.open_popup(k, &out, (ax, ay - zone.h / 2)),
            },
            // ── лаунчер и питание ───────────────────────────────────────────
            Act::LRun(i) => self.launcher_run(i),
            Act::LBack => self.launcher_back(),
            Act::Clip(op, i) => self.clip_click(op, i, button),
            Act::Hub(op, i) => self.hub_click(op, i),
            Act::PowerDo(i) => self.power_do(i),
            // ── меню ────────────────────────────────────────────────────────
            Act::Menu(i) => self.menu_pick(i),
            Act::MenuBack => self.menu_pick(0),
            // ── всплывашки ──────────────────────────────────────────────────
            Act::CalMonth(d) => {
                self.st.cal_month = if d == 0 { 0 } else { self.st.cal_month + d };
            }
            Act::VolSlider | Act::MicSlider | Act::AppVol(_) | Act::CtlVol | Act::CtlBright | Act::CtlBrightH => {}
            Act::BarBg => match button {
                RMB => {
                    // у бокового бара панель встаёт напротив щелчка, а не у начала бара
                    let at = match self.ptr {
                        // зона фона — весь бар: точка щелчка = её угол + место мыши в ней
                        Some((p, x, y)) if p == sid => (ax - zone.w / 2 - zone.x + x as i32, ay - zone.bottom() + y as i32),
                        _ => (ax, ay - zone.h / 2),
                    };
                    self.toggle_control(&out, at)
                }
                _ => self.close_popup(),
            },
            Act::LockNow => {
                self.close_popup();
                self.lock_now();
            }
            Act::VolMute => audio::toggle_mute(),
            Act::MicMute => audio::toggle_mic(),
            Act::AppMute(i) => audio::mute_stream(i),
            Act::Sink(name) => audio::set_sink(&name),
            Act::SinkPort(sink, port) => audio::set_port(&sink, &port),
            Act::Source(name) => audio::set_source(&name),
            Act::MediaPlay => self.media_ctl("play-pause"),
            Act::MediaShuffle => self.media_shuffle(),
            Act::MediaLoop => self.media_loop(),
            Act::MediaNext => self.media_ctl("next"),
            Act::MediaPrev => self.media_ctl("previous"),
            // шапка всплывашки музыки: ЛКМ — следующий плеер, ПКМ — прошлый
            Act::MediaPlayer => self.media_step(if button == RMB { -1 } else { 1 }),
            Act::MediaView => self.media_view_next(),
            Act::Wifi(on) => net::wifi_cmd(vec!["radio".into(), "wifi".into(), if on { "on" } else { "off" }.into()], self.tx.clone(), self.st.net.clone()),
            Act::Net(op) => {
                if !self.st.net.busy {
                    crate::netx::start(op, self.tx.clone(), self.st.net.clone());
                }
            }
            Act::NetForgetAsk(u) => {
                let name = self.st.net.saved.iter().find(|k| k.uuid == u).map(|k| k.name.clone()).unwrap_or_default();
                self.ask_open(crate::ask::AskReq::new(
                    "wifi",
                    crate::tf!("забыть сеть «{}»?", "forget the network “{}”?", "esquecer a rede “{}”?", name),
                    "пароль сети будет удалён с этого компьютера: чтобы подключиться снова, его придётся ввести заново",
                    "забыть",
                    "оставить",
                    Act::Net(crate::netx::NetOp::Forget(u)),
                ));
            }
            Act::WifiNet(ssid) => self.wifi_connect(&ssid),
            Act::WifiRescan => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    // the known list first, the fresh scan when it is done
                    // the first picture says «searching…» (scanning) until the fresh scan comes back
                    let mut known = net::query_wifi(false);
                    known.scanning = true;
                    let _ = tx.send(crate::app::Msg::Net(known));
                    let _ = tx.send(crate::app::Msg::Net(net::query_wifi(true)));
                });
                // the button answers at once, not when the first read is back
                self.st.net.scanning = true;
                self.dirty(&SKind::Modal);
            }
            Act::JournalUndo(id) => {
                self.journal_undo(Some(id));
                self.dirty(&SKind::Modal);
            }
            Act::ScriptGrant(name, what) => {
                crate::sandbox::toggle_grant(&name, &what);
                self.dirty(&SKind::Modal);
            }
            Act::NetEditor => {
                self.close_popup();
                App::open_tool(&["nm-connection-editor"], &["nmtui"]);
            }
            Act::BtManager => {
                self.close_popup();
                App::open_tool(&["blueman-manager", "overskride"], &["bluetoothctl"]);
            }
            Act::BtPower(on) => net::bt_power(&self.st.bt.adapter.clone(), on, self.tx.clone()),
            Act::PhoneRing(id) => crate::phone::command(&id, "ring"),
            Act::PhonePair(id) => {
                crate::phone::command(&id, "pair");
                let tx = self.tx.clone();
                self.st.phone.checking = false;
                crate::phone::start(&mut self.st, tx);
            }
            Act::BtDev(path) => {
                let Some(d) = self.st.bt.devices.iter().find(|d| d.path == path).cloned() else { return };
                net::bt_toggle_dev(d, self.tx.clone(), self.st.bt.clone());
            }
            Act::PopView(o) => self.st.pop_orbits = o,
            Act::BtScan => net::bt_scan(&self.st.bt.adapter.clone(), self.tx.clone()),
            Act::BtForget(path) => net::bt_forget(&self.st.bt.adapter.clone(), &path, self.tx.clone(), self.st.bt.clone()),
            Act::CastStop(id) => self.st.niri.act(serde_json::json!({"StopCast": {"session_id": id}})),
            Act::CastPick => self.cast_pick(),
            Act::OpenTab(tab) => {
                self.close_popup();
                if tab == "bar" {
                    self.st.bar_ed.look = true;
                }
                self.open_settings_tab(tab);
            }
            Act::BtSettings => {
                self.close_popup();
                self.open_settings_tab("bt");
            }
            Act::RecordStop => crate::recording::stop(),
            Act::SettingsUndo => {
                self.desktop_undo();
            }
            Act::HwCycle(provider, id) => {
                if let Some(c) = crate::hw::controls().into_iter().find(|c| c.provider == provider && c.id == id) {
                    let next = crate::hw::next_choice(&c);
                    let tx = self.tx.clone();
                    // pkexec ждёт пароль: не в потоке интерфейса
                    std::thread::spawn(move || {
                        let r = crate::hw::set_charge_limit(std::path::Path::new("/sys/class/power_supply"), next);
                        let _ = tx.send(crate::app::Msg::Hw(r));
                    });
                }
            }
            Act::Dnd => {
                self.st.set.dnd = !self.st.set.dnd;
                self.settings_changed();
            }
            Act::NotifClear => self.notif_clear_all(),
            Act::NotifGroup(k) => {
                self.st.notif_open = if self.st.notif_open.as_deref() == Some(k.as_str()) { None } else { Some(k) };
                self.dirty(&SKind::Popup);
            }
            Act::NotifGroupDel(k) => {
                let ids: Vec<u32> = self.st.notifs.history.iter().filter(|n| crate::notif::group_key(&n.app) == k).map(|n| n.id).collect();
                self.st.notifs.take_for_undo(|n| ids.contains(&n.id));
                crate::listfx::vanish(crate::listfx::key_of(&k));
                for id in ids {
                    crate::dbus::notif_closed(id, 2);
                }
                if self.st.notif_open.as_deref() == Some(k.as_str()) {
                    self.st.notif_open = None;
                }
                self.sync_notifs();
                self.dirty(&SKind::Popup);
            }
            Act::NotifDel(id) => {
                // from the history too, wherever the cross was pressed (the bar panel, a popup, the centre): the row goes, and one undo brings it back
                self.st.notifs.take_for_undo(|n| n.id == id);
                self.st.notifs.remove(id, false);
                crate::dbus::notif_closed(id, 2);
                self.sync_notifs();
                // the panel in the bar lists the history: it is drawn again at once
                self.dirty(&SKind::Bar);
            }
            // on a toast card the reply is typed in the card itself; elsewhere (the notification centre) it is the small window
            Act::NotifAction(id, key) if key == "inline-reply" && kind == Some(SKind::Notifs) && crate::orbitkit::on(&self.st) => self.reply_inline_open(id),
            Act::NotifAction(id, key) if key == "inline-reply" => self.reply_open(id),
            Act::NotifReplyField(_) => {}
            Act::NotifReplySend(_) => self.reply_inline_send(),
            Act::NotifAction(id, key) => {
                let deferred = !self.update_note_action(id) && self.notif_invoke(id, &key, Some(sid));
                self.st.notifs.remove(id, false);
                if !deferred {
                    crate::dbus::notif_closed(id, 2);
                }
                self.sync_notifs();
            }
            Act::NotifMute(id) => self.notif_mute_app(id),
            Act::NotifCopy(id) => {
                if let Some(n) = self.st.notifs.get(id) {
                    let text = crate::notif::copy_text(n);
                    crate::clipui::wl_copy(text.into_bytes(), "text/plain");
                    self.toast_note(crate::i18n::tr("текст скопирован"), "");
                }
            }
            Act::NotifSnooze(id) => {
                // a click opens a small menu of choices; the mouse buttons stay as shortcuts (right: 1 hour, middle: tomorrow at 9:00)
                let tm = neri_px::time::local_now();
                if button == RMB || button == MMB {
                    let secs = crate::notif::snooze_secs(button, tm.hour, tm.min, tm.sec);
                    self.notif_snooze(id, secs);
                } else {
                    use crate::menu::{MAct, MItem};
                    let tomorrow = crate::notif::snooze_secs(MMB, tm.hour, tm.min, tm.sec);
                    let items = vec![
                        MItem::new(crate::i18n::tr("на 10 минут"), "clock", MAct::Snooze(id, 600)),
                        MItem::new(crate::i18n::tr("на 30 минут"), "clock", MAct::Snooze(id, 1800)),
                        MItem::new(crate::i18n::tr("на час"), "clock", MAct::Snooze(id, 3600)),
                        MItem::new(crate::i18n::tr("на 3 часа"), "clock", MAct::Snooze(id, 10800)),
                        MItem::new(crate::i18n::tr("до завтра, 9:00"), "cal", MAct::Snooze(id, tomorrow)),
                    ];
                    self.open_menu(crate::menu::MenuState::new(&out, ax, ay, crate::i18n::tr("отложить"), items));
                }
            }
            Act::NotifDetail(id) => {
                let n = &mut self.st.notifs;
                n.detail = if n.detail == Some(id) { None } else { Some(id) };
                self.sync_notifs();
                self.dirty(&SKind::Bar);
            }
            Act::NotifMore => {
                self.st.notifs.more = !self.st.notifs.more;
                self.sync_notifs();
            }
            Act::NotifDismiss(id) => self.notif_click(id, false),
            Act::PillExpand => self.pill_expand_toggle(),
            Act::NotifClick(id) => {
                if button == MMB {
                    // middle button: close it without opening anything
                    self.notif_click(id, false);
                } else if button == RMB {
                    self.st.notifs.remove(id, false);
                    crate::dbus::notif_closed(id, 2);
                    self.sync_notifs();
                } else {
                    self.notif_click(id, true);
                    if kind == Some(SKind::Popup) {
                        self.close_popup();
                    }
                }
            }
            Act::DockItem(i) => self.dock_click(i, button, sid, zone),
            Act::DockLauncher => self.toggle_list(button == RMB),
            // правый щелчок по доку между значками: настроить это (вкладка «док»), правка стола
            Act::DockBg => {
                if button == RMB {
                    let items = vec![crate::menu::MItem::new("настроить док", "gear", crate::menu::MAct::Tab("dock")), crate::menu::MItem::new("правка стола", "drag", crate::menu::MAct::Edit)];
                    self.open_menu(crate::menu::MenuState::new(&out, ax, ay, "док", items));
                }
            }
            Act::DockTrash => App::open_dir("trash:///".into()),
            Act::Pavu => {
                self.close_all();
                App::spawn(&["pavucontrol".into()]);
            }
            Act::SysMon(page) => {
                self.close_all();
                self.open_sysmon(page);
            }
            // ── заголовки окон ──────────────────────────────────────────────
            Act::TDrag(id) => match button {
                RMB => self.open_window_menu(id, &out, ax - zone.w / 2 + 40, ay + 2),
                MMB => self.st.niri.close_window(id),
                _ => {
                    if double {
                        self.window_op(id, "maximize");
                    } else {
                        self.st.niri.act(serde_json::json!({"FocusWindow": {"id": id}}));
                    }
                }
            },
            Act::TbPin(i) => self.dock_click(i, button, sid, zone),
            Act::TbPick(id) => self.tbhover_pick(id),
            Act::TbCloseWin(id) => self.tbhover_close_win(id),
            Act::SwPick(i) if button == 0x112 => self.switcher_close_card(i),
            Act::SwPick(i) => self.switcher_commit(Some(i)),
            Act::SwMode(a) => self.switcher_mode(a),
            Act::TbStart if button == RMB => self.toggle_modal(Modal::Launcher, false),
            Act::TbStart if self.st.popup_is("start") => self.close_popup(),
            Act::TbStart => self.start_toggle(&out),
            Act::StartApp(id) if button == RMB => self.start_pin(&id),
            Act::StartApp(id) => self.start_launch(&id),
            Act::StartAll(on) => self.start_all(on),
            Act::StartOrder => {
                let s = &mut self.st.set;
                s.desk_start_order = if s.desk_start_order == "category" { "alpha" } else { "category" }.into();
                self.start_order_changed();
            }
            Act::StartPow(what) => self.start_power(what),
            Act::StartScroll => {}
            Act::TbPop(kind) => self.tb_pop(kind, &out, ax, ay),
            Act::TbShow => self.tb_show_desktop(&out),
            Act::DIco(i) => {
                self.dico_active(sid);
                self.dico_click(i, button, double, ax, ay)
            }
            Act::DIcoBg => {
                self.dico_active(sid);
                self.dico_bg_click(button, ax, ay)
            }
            Act::DIcoMake => self.dico_make_dir(),
            Act::TbWin(id) => self.taskbar_click(id, button, &out, ax, ay),
            Act::TSize(id) => self.st.niri.act(serde_json::json!({"FocusWindow": {"id": id}})),
            Act::TMin(id) => self.st.niri.minimize(id),
            Act::TMax(id) => {
                self.flyout_close();
                self.window_op(id, "maximize")
            }
            Act::FlyPick(w, l, z) => self.flyout_pick(w, l, z),
            Act::TClose(id) => self.st.niri.close_window(id),
            // ── виджеты ─────────────────────────────────────────────────────
            Act::WDrag(id) | Act::WMenu(id) => {
                if button == RMB || matches!(a, Act::WMenu(_)) {
                    self.open_widget_menu(id);
                }
            }
            Act::EditDone => {
                self.set_bar_editing(false);
                self.set_editing(false);
            }
            Act::EditStart => {
                self.close_popup();
                self.set_editing(!self.st.editing);
            }
            Act::LockField => {}
            Act::LockSubmit => self.lock_submit(),
            Act::LockPeek => {
                self.st.lock_peek = !self.st.lock_peek;
                for l in self.lock_surfs.iter_mut() {
                    l.dirty = true;
                }
            }
            Act::Prof(p) => self.prof_set(p),
            Act::Disp(_) | Act::DispSel(_) | Act::DispDrag(_) => self.disp_click(&a),
            _ => {}
        }
        self.dirty_all();
    }

    pub fn on_wheel(&mut self, a: Act, d: i32) {
        let up = d < 0;
        match a {
            Act::Popup("sound" | "media") | Act::VolSlider | Act::VolMute => audio::step_volume(if up { 1 } else { -1 }),
            Act::WallPick(_) | Act::WallFront(_) => self.walls_scroll(if up { -1 } else { 1 }),
            Act::CheatScroll => self.cheat_scroll(if up { -2 } else { 2 }),
            Act::GalleryScroll => self.gallery_scroll(if up { -60 } else { 60 }),
            // ползунки панели управления: шаг 5 %
            Act::CtlVol => audio::step_volume(if up { 1 } else { -1 }),
            Act::CtlBright | Act::CtlBrightH => {
                if let Some(v) = self.st.bright {
                    self.control_drag(&Act::CtlBright, (v + if up { 0.05 } else { -0.05 }).clamp(0.0, 1.0));
                }
            }
            Act::MicSlider | Act::MicMute => {
                let v = (self.st.audio.mic + if up { 0.05 } else { -0.05 }).clamp(0.0, 1.0);
                audio::set_mic(v);
            }
            Act::AppVol(i) | Act::AppMute(i) => {
                if let Some(s) = self.st.audio.streams.iter().find(|s| s.idx == i) {
                    audio::set_stream(i, (s.vol + if up { 0.05 } else { -0.05 }).clamp(0.0, 1.0));
                }
            }
            Act::KeyScroll | Act::KeyRec(_) | Act::KeyReset(_) | Act::KeyDel(_) | Act::KeyFold(_) => self.keys_wheel(d),
            Act::Ws(_) => {
                self.st.niri.act(if up { serde_json::json!({"FocusWorkspaceUp": {}}) } else { serde_json::json!({"FocusWorkspaceDown": {}}) });
            }
            Act::DockItem(i) => self.dock_wheel(i, up),
            Act::Popup("profile") | Act::Prof(_) => self.prof_step(if up { -1 } else { 1 }),
            Act::Kb => self.st.niri.act(serde_json::json!({"SwitchLayout": {"layout": if up { "Prev" } else { "Next" }}})),
            Act::CalMonth(_) | Act::Popup("cal") => {
                self.st.cal_month += if up { -1 } else { 1 };
                self.dirty(&SKind::Popup);
            }
            Act::Clip(..) => self.clip_scroll(up),
            Act::Hub(op, _) => self.hub_scroll(op, up),
            Act::StartApp(_) | Act::StartScroll => self.start_scroll(if up { -1 } else { 1 }),
            Act::LRun(_) => {
                let n = self.st.launcher.items.len();
                if n > 0 {
                    let c = self.st.launcher.cur as i32 + if up { -1 } else { 1 };
                    self.st.launcher.cur = c.clamp(0, n as i32 - 1) as usize;
                    self.st.launcher.keep_visible();
                    self.dirty(&SKind::Modal);
                }
            }
            Act::Tray(svc) => {
                if let Some(it) = self.st.tray.iter().find(|t| t.service == svc) {
                    crate::dbus::tray_call(&it.bus, &it.path, "Scroll", if up { -120 } else { 120 }, 0);
                }
            }
            Act::SSlider(key, from, to, seg) => {
                let cur = crate::prefs::settings_get_f32(&self.st.set, key);
                let step = (to - from) / seg as f32;
                self.slider_set(key, (cur + if up { step } else { -step }).clamp(from, to));
            }
            Act::SNum(k, _) => {
                self.st.set.step_num(k, if up { 1 } else { -1 });
                self.settings_changed();
            }
            _ => {}
        }
    }

    /// первая найденная графическая программа, иначе текстовая в терминале: на чистой системе
    /// nm-connection-editor и blueman часто не стоят, а nmtui и bluetoothctl идут с сервисами
    fn open_tool(gui: &[&str], tui: &[&str]) -> bool {
        if let Some(g) = gui.iter().find(|b| crate::doctor::which(b)) {
            App::spawn(&[g.to_string()]);
            return true;
        }
        let Some(bin) = tui.iter().find(|b| crate::doctor::which(b)) else { return false };
        let term = crate::launcher::term();
        let mut v = vec![term.clone()];
        if !term.ends_with("kitty") {
            v.push("-e".into());
        }
        v.push(bin.to_string());
        App::spawn(&v);
        true
    }

    fn open_sysmon(&self, page: &str) {
        // Neri Monitor on the page of the module that was clicked when it is installed, else btop / htop in a terminal, else the KDE monitor
        if crate::doctor::which("neri-monitor") {
            App::spawn(&["neri-monitor".into(), "--page".into(), page.into()]);
        } else if !App::open_tool(&[], &["btop", "htop"]) {
            App::spawn(&["plasma-systemmonitor".into()]);
        }
    }
}

