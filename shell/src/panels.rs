// Открытие и закрытие панелей шелла: модальные (лаунчер, питание, настройки, пароль, выбор
// экрана, ответ), всплывашки бара и пиксельное меню.

use crate::app::*;
use crate::gfx::R;
use crate::icons::{self};
use crate::{launcher, menu, net, popups};

use smithay_client_toolkit::shell::{
    wlr_layer::{Anchor, KeyboardInteractivity, Layer},
    WaylandSurface,
};

impl App {
    // ── модальные панели: лаунчер, питание, настройки ───────────────────────
    /// лаунчер с уже набранным запросом (`msg launcher ТЕКСТ`: `?тема`, `/отчёт`, `>htop`); открытый
    /// не закрывается, запрос в нём заменяется
    pub fn launcher_with(&mut self, q: &str) {
        if self.st.modal != Some(Modal::Launcher) {
            self.toggle_modal(Modal::Launcher, false);
        }
        if self.st.modal != Some(Modal::Launcher) {
            return;
        }
        self.st.launcher.field.set(q);
        self.launcher_typed();
        self.dirty(&SKind::Modal);
    }

    /// Super+V: closed -> opens at the pointer. Already open and the pointer is OUTSIDE the window -> it comes to the pointer again at once
    /// (it is never "killed" by the second press); the pointer inside the window -> the press closes it, as a toggle should
    pub fn clip_summon(&mut self) {
        if self.st.modal == Some(Modal::Clipboard) && !self.st.locked {
            if let (Some(p), Some((_, (x, y)))) = (crate::clipui::pointer_now(&self.st.set), self.modal_at) {
                let (w, h) = crate::clipui::size(&self.st.set);
                let inside = p.1 >= x as f64 && p.1 < (x + w) as f64 && p.2 >= y as f64 && p.2 < (y + h) as f64;
                if !inside {
                    self.close_all();
                    self.st.modal = None;
                    self.toggle_modal(Modal::Clipboard, false);
                    return;
                }
            }
        }
        self.toggle_modal(Modal::Clipboard, false);
    }

    /// "the list": the button on the bar and on the dock opens every application A-Z with the search on top. Super+Space stays the
    /// search launcher (`toggle_modal`); a right click is still the clipboard
    pub fn toggle_list(&mut self, clip: bool) {
        if clip {
            self.toggle_modal(Modal::Launcher, true);
            return;
        }
        if self.st.locked {
            return;
        }
        let list_open = self.st.modal == Some(Modal::Launcher) && self.st.launcher.list;
        if !list_open {
            // the search launcher open: close it first, so the next call opens the window again, as the list
            self.close_all();
        }
        self.toggle_modal(Modal::Launcher, false);
        if self.st.modal == Some(Modal::Launcher) {
            self.st.keys.pick_app = false;
            self.st.launcher.pick = true;
            self.st.launcher.list = true;
            self.launcher_resize(true);
            self.st.launcher.refresh(&self.st.apps, &self.st.niri.wins);
            self.dirty(&SKind::Modal);
        }
    }

    /// `clip`: the clipboard flavour of the launcher button (right click, old shortcut): it opens the clipboard window
    pub fn toggle_modal(&mut self, m: Modal, clip: bool) {
        if self.st.locked {
            return;
        }
        let m = if m == Modal::Launcher && clip { Modal::Clipboard } else { m };
        let same = self.st.modal == Some(m);
        // та же клавиша при открытом мастере: спросить, а не закрыть молча
        if same && m == Modal::Settings && self.st.welcome.is_some() {
            self.welcome_ask();
            return;
        }
        self.close_all();
        if same {
            return;
        }
        // the clipboard window follows the mouse: the output under the pointer, not the one the keyboard focus is on
        let ptr = if m == Modal::Clipboard { crate::clipui::pointer_now(&self.st.set) } else { None };
        // the button of the desk taskbar asks for the window at itself: its output and place win over the pointer
        let tb_at = if m == Modal::Clipboard { self.tb_clip_at.take() } else { None };
        let out = tb_at.as_ref().map(|t| t.0.clone()).or_else(|| ptr.as_ref().map(|p| p.0.clone()).filter(|n| self.output_names().contains(n))).unwrap_or_else(|| self.focus_out());
        let (w, h) = match m {
            Modal::Launcher => launcher::size(&self.st.set, false),
            Modal::Clipboard => crate::clipui::size(&self.st.set),
            Modal::Power => crate::power::size(&self.st.set),
            Modal::Displays => crate::displaymode::size(&self.st.set),
            Modal::Settings => crate::settings::SIZE,
            Modal::Reply => crate::reply::size(&self.st.set),
            Modal::Walls => crate::walls::SIZE,
            Modal::Cheat => crate::cheat::size(&self.st.set),
            Modal::Gallery => crate::gallery::SIZE,
            Modal::Colour => crate::colourwin::SIZE,
            Modal::Games => crate::gamehub::SIZE,
        };
        self.st.modal = Some(m);
        match m {
            Modal::Launcher => {
                // список программ читается заново, только если папки программ менялись: разбор сотен .desktop на каждое открытие
                // лаунчера был десятками миллисекунд процессора прямо в начале анимации
                let stamp = icons::apps_stamp();
                if self.st.apps.is_empty() || stamp != self.st.apps_stamp {
                    self.st.apps = icons::load_apps();
                    self.st.apps_stamp = stamp;
                }
                self.st.launcher.why = crate::why::reasons(&self.st);
                self.st.launcher.opts = launcher::SearchOpts::of(&self.st.set);
                self.st.launcher.open(&self.st.apps, &self.st.niri.wins);
            }
            Modal::Clipboard => self.clip_open(),
            Modal::Power => self.st.power_cur = 0,
            Modal::Displays => self.dm_open(),
            Modal::Reply | Modal::Walls => {}
            Modal::Gallery => crate::gallery::scroll_cell().store(0, std::sync::atomic::Ordering::Relaxed),
            Modal::Cheat => self.cheat_open(),
            Modal::Colour => self.colour_win_open(),
            Modal::Games => self.hub_open(),
            Modal::Settings => {
                self.st.mods_here = crate::welcome::Here::probe();
                self.tab_probe();
                self.st.hex.set(&self.st.set.accent.clone());
                if self.st.sel_widget == 0 {
                    self.st.sel_widget = self.st.set.widgets.first().map(|w| w.id).unwrap_or(0);
                }
            }
        }
        // колода обоев — во весь экран и без затемнения: за ней на самом столе примеряется передняя карта
        let deck = m == Modal::Walls;
        if !deck && !(self.keep_dim && !self.find(&SKind::Dim).is_empty()) {
            self.mk(SKind::Dim, &out, Layer::Overlay, "neri-dim", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
        }
        // поиск стоит у верха (на трети высоты экрана, как KRunner) и растёт вниз; остальные окна — по центру
        let top_anchored = m == Modal::Launcher;
        let left_pct = self.st.set.search_left;
        // the clipboard window is born where the pointer is: anchor and margin go into the very first commit, so it never shows centred and jumps
        let clip_at = if m == Modal::Clipboard { tb_at.map(|t| t.1).or_else(|| ptr.as_ref().and_then(|p| crate::clipui::place_at_pointer(p, &out, self.output_size(&out), (w, h)))) } else { None };
        let (anchor, size) = if deck { (Anchor::all(), (0, 0)) } else if top_anchored { (if left_pct == 50 { Anchor::TOP } else { Anchor::TOP | Anchor::LEFT }, (w, h + 12)) } else { (Anchor::empty(), (w, h + 12)) };
        let margin = if top_anchored { (crate::search::geom::Geo::of(&self.st.set).top_margin(self.output_size(&out).1, h + 12), 0, 0, if left_pct == 50 { 0 } else { ((self.output_size(&out).0 - w).max(0) * left_pct / 100).max(0) }) } else { (0, 0, 0, 0) };
        let (anchor, margin) = match clip_at {
            Some((x, y)) => (Anchor::TOP | Anchor::LEFT, (y, 0, 0, x)),
            None => (anchor, margin),
        };
        self.mk(SKind::Modal, &out, Layer::Overlay, match m {
            Modal::Launcher => "neri-launcher",
            Modal::Clipboard => "neri-clipboard",
            Modal::Power => "neri-power",
            Modal::Displays => "neri-displays",
            Modal::Settings => "neri-settings",
            Modal::Reply => "neri-reply",
            Modal::Walls => "neri-walls",
            Modal::Cheat => "neri-cheat",
            Modal::Gallery => "neri-gallery",
            Modal::Colour => "neri-colour",
            Modal::Games => "neri-games",
        }, anchor, size, margin, -1, KeyboardInteractivity::Exclusive);
        // the clipboard window opens where place_at_pointer says (None: the usual centred place)
        if m == Modal::Clipboard {
            let out_size = self.output_size(&out);
            let _ = out_size;
            if let Some((x, y)) = clip_at {
                if let Some(sid) = self.find(&SKind::Modal).first().copied() {
                    self.modal_at = Some((sid, (x, y)));
                    if let Some(s) = self.surfs.get_mut(&sid) {
                        s.margin = (x, y);
                    }
                }
            }
        }
        // a window that takes over from another one (settings <-> the app picker for a shortcut) starts part-way into its reveal:
        // the old window is gone at once, so starting from nothing would leave a hole in the picture for a fifth of a second
        if self.keep_dim && !deck {
            let ms = self.st.set.anim_ms(crate::render::anim_group(&SKind::Modal)) * crate::render::HANDOFF_SKIP;
            let id = self.find(&SKind::Modal).first().copied();
            if let Some(s) = id.and_then(|id| self.surfs.get_mut(&id)) {
                s.born = std::time::Instant::now().checked_sub(std::time::Duration::from_millis(ms as u64)).unwrap_or(s.born);
            }
        }
        // мастер, который закрыли не пройдя: настройки возвращают в него
        if m == Modal::Settings {
            self.welcome_unpark();
        }
    }

    /// тащим настройки за заголовок: окно открывается по центру (без якоря), при первом сдвиге
    /// получает якорь сверху слева и дальше едет полями. Заголовок не уходит за край экрана
    pub fn modal_drag(&mut self, sid: u32, dx: f64, dy: f64) {
        let Some((w, h, out)) = self.surfs.get(&sid).map(|s| (s.w, s.h, s.output.clone())) else { return };
        let (ow, oh) = self.output_size(&out);
        let at = self.modal_at.filter(|m| m.0 == sid).map(|m| m.1);
        let start = *self.mdrag.get_or_insert(at.unwrap_or(((ow - w) / 2, (oh - h) / 2)));
        let nx = (start.0 + dx.round() as i32).clamp(80 - w, ow - 80);
        let ny = (start.1 + dy.round() as i32).clamp(0, (oh - 40).max(0));
        if at.is_none() {
            if let Some(s) = self.surfs.get(&sid) {
                s.layer.set_anchor(Anchor::TOP | Anchor::LEFT);
            }
        }
        self.modal_at = Some((sid, (nx, ny)));
        self.move_surface(sid, nx, ny);
    }

    /// все клавиши — шеллу (запись сочетания): niri не ловит свои бинды, пока фокус у настроек
    pub fn inhibit_shortcuts(&mut self, on: bool) {
        if let Some(i) = self.ksi.take() {
            i.destroy();
        }
        if !on {
            return;
        }
        let surf = self.surfs.values().find(|s| s.kind == SKind::Modal).map(|s| s.layer.wl_surface().clone());
        let seat = self.seat.seats().next();
        if let (Some(mgr), Some(surf), Some(seat)) = (&self.ksi_mgr, surf, seat) {
            self.ksi = Some(mgr.inhibit_shortcuts(&surf, &seat, &self.qh, ()));
        }
    }

    pub fn close_modal(&mut self) {
        if self.st.modal.is_none() {
            return;
        }
        // следующее окно снова откроется по центру
        self.modal_at = None;
        self.st.ask = None;
        if self.st.modal == Some(Modal::Games) {
            self.hub_close();
        }
        self.st.keys.pick_app = false;
        self.st.launcher.pick = false;
        self.st.keys.pending = None;
        self.keys_capture(None);
        // an open colour picker (Settings row or the window) goes with its window
        if self.st.cpick.borrow().is_some() {
            self.colour_close();
        }
        if self.st.modal == Some(Modal::Walls) {
            self.walls_free();
        }
        if self.st.modal == Some(Modal::Settings) {
            self.sets_free();
            self.welcome_park();
            // открытая страница выбора шрифта не переживает окно
            self.st.font_pick = None;
        }
        if self.st.modal == Some(Modal::Clipboard) {
            self.clip_free();
        }
        // код настроек и выбора обоев велик, а нужен изредка: через полминуты — из памяти. После
        // лаунчера и прочих частых окон — нет: выгрузка задевает и горячий код (бар, тик), а он
        // тут же читается с диска обратно
        if matches!(self.st.modal, Some(Modal::Settings | Modal::Walls)) {
            self.shed_at = Some(std::time::Instant::now() + std::time::Duration::from_secs(30));
        }
        self.st.modal = None;
        self.st.field_focus = None;
        self.close_kind(&SKind::Modal);
        if !self.keep_dim {
            self.close_kind(&SKind::Dim);
        }
    }

    // ── всплывашки бара ─────────────────────────────────────────────────────
    /// всплывашка бара; at — точка на мониторе у модуля, который её открыл (x — середина у
    /// верхнего и нижнего бара, y — у бокового)
    pub fn open_popup(&mut self, kind: &'static str, out: &str, at: (i32, i32)) {
        self.open_popup_from(kind, out, at, false);
    }

    /// то же, но `tb`: открыта кнопкой панели задач «стола», и встаёт у её края (меню «пуск», трей, часы)
    pub fn open_popup_from(&mut self, kind: &'static str, out: &str, at: (i32, i32), tb: bool) {
        let same = self.st.popup_is(kind);
        self.close_popup();
        self.close_menu();
        if same {
            return;
        }
        self.close_modal();
        self.st.popup = Some(Popup { kind, at: (out.to_string(), at.0, at.1), tb });
        self.lyrics_want();
        // модули бара рисуют, открыта ли их всплывашка (стрелка трея, календарь)
        self.dirty(&SKind::Bar);
        match kind {
            "net" => net::refresh_wifi(self.tx.clone()),
            "bt" => net::refresh_bt(self.tx.clone()),
            "profile" => crate::profile::refresh(None, self.tx.clone()),
            "cal" => self.st.cal_month = 0,
            "start" => self.start_open(),
            _ => {}
        }
        self.viz_sync();
        let (w, h) = popups::size(kind, &self.st);
        self.mk_catcher(out);
        let (x, top) = self.popup_place(out, at, w, h, tb);
        let id = self.mk(SKind::Popup, out, Layer::Top, "neri-popup", Anchor::TOP | Anchor::LEFT, (w, h + 12), (top, 0, 0, x), -1, KeyboardInteractivity::OnDemand);
        if let Some(s) = self.surfs.get_mut(&id) {
            s.margin = (x, top);
            s.applied = s.margin;
        }
    }

    /// левый верхний угол поверхности всплывашки w×h. Видимый край — в 6 px от бара (где бы он ни
    /// был); содержимое внутри поверхности опущено на высоту подъёма (12), поэтому сама поверхность
    /// выше на неё. Прибита к левому верхнему углу: от него меню трея ищет свою строку, а выросшая
    /// всплывашка (список сетей) встаёт заново, не уходя под нижний бар
    fn popup_place(&self, out: &str, at: (i32, i32), w: i32, h: i32, tb: bool) -> (i32, i32) {
        let (ow, oh) = self.output_size(out);
        let (bt, br, bb, bl) = self.bar_reserve(out);
        if tb && self.find_on(&SKind::Taskbar, out).is_some() {
            return crate::desk::tray::place((ow, oh), (bt, br, bb, bl), crate::desk::taskbar::Edge::parse(&self.st.set.desk_taskbar_edge), at, (w, h));
        }
        let (x, y) = if bl > 0 || br > 0 {
            // боковой бар: рядом с ним, по высоте — напротив модуля
            let x = if bl > 0 { bl + 6 } else { ow - br - 6 - w };
            (x.max(0), (at.1 - h / 2).clamp(6, (oh - h - 6).max(6)))
        } else if bb > 0 {
            ((at.0 - w / 2).clamp(6, (ow - w - 6).max(6)), (oh - bb - 6 - h).max(0))
        } else {
            ((at.0 - w / 2).clamp(6, (ow - w - 6).max(6)), bt + 6)
        };
        (x, (y - 12).max(0))
    }

    /// выбор программы для сочетания открывается поверх уже открытого поиска: окно становится окном выбора (по центру, своего размера)
    pub fn launcher_resize(&mut self, pick: bool) {
        let (w, h) = launcher::size(&self.st.set, pick);
        for s in self.surfs.values_mut() {
            if s.kind == SKind::Modal && !s.closing {
                if pick {
                    s.layer.set_anchor(Anchor::empty());
                    s.layer.set_margin(0, 0, 0, 0);
                }
                s.layer.set_size(w as u32, (h + 12) as u32);
                s.layer.commit();
                s.dirty = true;
            }
        }
    }

    pub fn resize_popup(&mut self) {
        let Some(p) = &self.st.popup else { return };
        let (w, h) = popups::size(p.kind, &self.st);
        let (out, ax, ay) = p.at.clone();
        let tb = p.tb;
        let (x, top) = self.popup_place(&out, (ax, ay), w, h, tb);
        for s in self.surfs.values_mut() {
            if s.kind == SKind::Popup && !s.closing && (s.w != w || s.h != h + 12 || s.margin != (x, top)) {
                s.layer.set_size(w as u32, (h + 12) as u32);
                s.layer.set_margin(top, 0, 0, x);
                s.layer.commit();
                s.margin = (x, top);
                s.applied = s.margin;
            }
        }
    }

    pub fn close_popup(&mut self) {
        if self.st.popup.take().is_some() {
            self.dirty(&SKind::Bar);
            self.st.field_focus = None;
            self.st.notif_q.clear();
            self.close_kind(&SKind::Popup);
            if self.st.menu.is_none() {
                self.close_kind(&SKind::Catcher);
            }
            self.viz_sync();
        }
    }

    /// прозрачный ловец кликов мимо всплывашки (бар остаётся живым)
    pub fn mk_catcher(&mut self, out: &str) {
        if self.find(&SKind::Catcher).is_empty() {
            let id = self.mk(SKind::Catcher, out, Layer::Top, "neri-catch", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
            // ловит всё, кроме самого бара: бар живой, а поля вокруг плавающего — нет
            let (w, h) = self.output_size(out);
            let mut rs = vec![R::new(0, 0, w, h)];
            if let Some(b) = self.bar_rect(out) {
                rs = vec![R::new(0, 0, w, b.y), R::new(0, b.y, b.x, b.h), R::new(b.right(), b.y, w - b.right(), b.h), R::new(0, b.bottom(), w, h - b.bottom())];
                rs.retain(|r| r.w > 0 && r.h > 0);
            }
            if let Some(s) = self.surfs.get_mut(&id) {
                s.input = Some(rs);
            }
        }
    }

    // ── меню ────────────────────────────────────────────────────────────────
    pub fn open_menu(&mut self, m: menu::MenuState) {
        self.close_menu();
        let out = m.output.clone();
        let (w, h) = menu::size(&m, &mut self.res.fonts, crate::popkit::on(&self.st));
        let (ow, oh) = self.output_size(&out);
        // бар не закрываем, у какого бы края он ни был: меню из него встаёт рядом
        let (bt, br, bb, bl) = self.bar_reserve(&out);
        let x = m.x.clamp(4 + bl, (ow - w - 8 - br).max(4 + bl));
        let y = m.y.clamp(4.max(bt - 4), (oh - h - 8 - bb).max(4));
        self.st.menu = Some(m);
        self.mk_catcher(&out);
        self.mk(SKind::Menu, &out, Layer::Overlay, "neri-menu", Anchor::TOP | Anchor::LEFT, (w, h + 4), (y, 0, 0, x), -1, KeyboardInteractivity::OnDemand);
    }
    pub fn close_menu(&mut self) {
        if self.st.menu.take().is_some() {
            self.close_kind(&SKind::Menu);
            if self.st.popup.is_none() {
                self.close_kind(&SKind::Catcher);
            }
        }
    }
}
