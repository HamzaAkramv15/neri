// Рисование поверхностей шелла: каждая грязная поверхность рисуется заново в логическом холсте,
// при дробном масштабе увеличивается без сглаживания в буфер, размытие и ввод — регионами.
// Кадр, совпавший с уже отданным, композитору не отдаётся (frame_hash).

use crate::app::*;
use crate::gfx::{Canvas, R};
use crate::theme::CLEAR;
use crate::ui::Ui;
use smithay_client_toolkit::{compositor::Region, shell::WaylandSurface, shm::slot::SlotPool};
use std::time::Instant;
use wayland_client::protocol::wl_shm;

impl App {
    // ── рисование ───────────────────────────────────────────────────────────
    pub fn flush(&mut self) {
        // окно на весь экран (игра): что под ним, не рисуем — останется грязным до выхода из него
        let covered = if self.st.game.fullscreen { Some(self.focus_out()) } else { None };
        let under = |s: &Surf| covered.as_deref() == Some(s.output.as_str()) && matches!(s.kind, SKind::Bar | SKind::Widget(_) | SKind::Dock | SKind::Wall | SKind::Title(_) | SKind::Grip(_) | SKind::Taskbar | SKind::DeskIcons);
        // всплывашка перерисовывается — значит, её данные поменялись, и размер (строки сетей, устройств,
        // программ трея, время трека) мог тоже; resize_popup ничего не делает, если он тот же
        if self.surfs.values().any(|s| s.kind == SKind::Popup && s.dirty && !s.closing) {
            self.resize_popup();
        }
        // значки стола принимают указатель везде, кроме виджетов: границы знает только App, а размер поверхности приходит после configure
        // (и когда виджет добавили, сдвинули, изменили или убрали: сетка значков обтекает их заново)
        if self.surfs.values().any(|s| s.kind == SKind::DeskIcons && s.configured) && self.surfs.values().any(|s| s.dirty && matches!(s.kind, SKind::DeskIcons | SKind::Widget(_))) {
            self.dico_input();
        }
        let mut ids: Vec<u32> = self.surfs.iter().filter(|(_, s)| s.dirty && s.configured && !s.frame_pending && !under(s)).map(|(i, _)| *i).collect();
        // обои отложены в копии (wall_park): поверхность обоев ждёт полную картинку, шторка
        // рисуется сразу (её видят зрители) и станет чёткой, когда та придёт
        if self.st.wall_parked && ids.iter().any(|i| matches!(self.surfs[i].kind, SKind::Wall | SKind::Curtain)) {
            self.wall_need();
            ids.retain(|i| self.surfs[i].kind != SKind::Wall);
        }
        for id in ids {
            let t = crate::prof::start();
            let (kind, px) = self.surfs.get(&id).map_or((String::new(), 0), |s| (format!("{:?}", s.kind).chars().take_while(|c| c.is_alphanumeric()).collect(), (s.w as u64 * s.h as u64 * (s.scale.max(1.0) * s.scale.max(1.0)) as u64)));
            self.draw(id);
            crate::prof::record(&kind, t, px);
        }
        for i in 0..self.lock_surfs.len() {
            if self.lock_surfs[i].dirty {
                self.draw_lock(i);
            }
        }
        self.save_settings_if_changed();
        self.a11y_sync();
        let _ = self.conn.flush();
    }

    pub(crate) fn draw(&mut self, id: u32) {
        let Some(mut s) = self.surfs.remove(&id) else { return };
        s.dirty = false;
        s.last_draw = Instant::now();
        if s.fresh {
            s.fresh = false;
            s.born = Instant::now();
        }
        // обои: пиксели нужны один раз
        let scaled = matches!(s.kind, SKind::Dim | SKind::Catcher);
        let (bw, bh) = if scaled { (1, 1) } else { (s.w, s.h) };
        if bw <= 0 || bh <= 0 {
            self.surfs.insert(id, s);
            return;
        }
        // HiDPI: буфер в физических пикселях, а холст сам раскладывает в логических координатах
        // (Canvas::scaled): текст рисуется в родном разрешении экрана, остальное — теми же клетками
        let dev = if scaled || s.viewport.is_none() || s.scale < 1.0 { 1.0 } else { s.scale as f32 };
        let (pw, ph) = if dev == 1.0 { (bw, bh) } else { crate::gfx::phys(bw, bh, dev as f64) };
        let need = (pw * ph * 4) as usize;
        if s.pool.as_ref().map(|p| !pool_fits(p.len(), need)).unwrap_or(true) {
            s.pool = SlotPool::new(need * 2, &self.shm).ok();
            crate::prof::note(&format!("POOL new {:?} {}x{} need={} kB", s.kind, pw, ph, need / 1024));
        }
        let Some(pool) = s.pool.as_mut() else {
            self.surfs.insert(id, s);
            return;
        };
        let Ok((buffer, bytes)) = pool.create_buffer(pw, ph, pw * 4, wl_shm::Format::Argb8888) else {
            self.surfs.insert(id, s);
            return;
        };
        // a u32 view of the byte buffer needs 4-byte alignment (the pool gives it; a buffer that is not aligned is skipped, not read wrongly)
        if !(bytes.as_ptr() as usize).is_multiple_of(std::mem::align_of::<u32>()) {
            return;
        }
        let (out_ptr, out_len) = (bytes.as_mut_ptr() as *mut u32, bytes.len() / 4);
        // SAFETY: `bytes` is the shm buffer of this frame, only used through `buf` from here on (its last use is the line above); the alignment and length are checked just before, and the buffer outlives `buf` (both end with this function).
        let buf: &mut [u32] = unsafe { std::slice::from_raw_parts_mut(out_ptr, out_len) };
        let ptr = self.ptr.filter(|p| p.0 == id).map(|p| (p.1, p.2));
        let down = self.press.as_ref().map(|p| p.sid == id && p.button == 0x110).unwrap_or(false);
        let mut done_closing = false;
        let blur: Vec<R>;
        // a zoom that the reveal asks for: scale and the logical point it is about (applied to the finished picture)
        let mut post: Option<(f32, i32, i32)> = None;
        {
            let mut ui = Ui {
                cv: {
                    let mut cv = Canvas::scaled(buf, bw, bh, dev);
                    // языки с письмом справа налево: панели и меню зеркалятся; обои, виджеты на столе, шторка и затемнение — нет
                    cv.mirror = neri_px::i18n::rtl() && mirrors(&s.kind);
                    cv
                },
                f: &mut self.res.fonts,
                ic: &mut self.res.icons,
                t: self.st.t,
                zones: vec![],
                ptr,
                down,
                anim: false,
                blink: self.st.blink,
                tr: crate::i18n::tr,
            };
            ui.cv.clear(CLEAR);
            let st = &self.st;
            // появление: проявление узором группы (настройки → анимации) + всплытие
            let group = anim_group(&s.kind);
            let style = neri_px::gfx::Reveal::from_id(st.set.reveal_for(group, s.closing));
            let (k, finished) = match s.kind {
                SKind::Modal | SKind::Popup | SKind::Menu | SKind::Dim | SKind::Catcher | SKind::Osd | SKind::EditBar | SKind::Widget(_) | SKind::Dock | SKind::CurtainBadge => reveal_of(st, &s, group),
                _ => (1.0, true),
            };
            // the Orbit look: the OSD, the power menu and the Settings window open and close through the shared motion module (Pop and Window reveals)
            let orbit = orbit_frame(st, &s);
            let (k, finished) = match &orbit {
                Some((_, fin)) => (1.0, *fin),
                None => (k, finished),
            };
            let kb = orbit.map_or(k, |(f, _)| f.alpha);
            if let Some((f, _)) = orbit {
                if (f.scale - 1.0).abs() > 0.002 {
                    let c = if s.kind == SKind::Osd { crate::osd::place(st, s.w, s.h) } else { R::new(0, 0, s.w, s.h) };
                    let py = crate::orbitkit::pivot_y(st, s.kind == SKind::Dock, s.kind == SKind::Modal && st.modal == Some(Modal::Launcher), c);
                    post = Some((f.scale, c.x + c.w / 2, py));
                }
            }
            if !finished {
                ui.anim = true;
            }
            if s.closing && finished {
                done_closing = true;
            }
            let rise = match s.kind {
                // колода обоев — во весь экран, край в край: без всплытия (иначе сверху оставалась полоса в 12 точек)
                SKind::Modal if st.modal == Some(crate::app::Modal::Walls) => 0,
                SKind::Modal if clip_light(st, &s) => 0,
                SKind::Modal | SKind::Popup => 12,
                SKind::Widget(_) => crate::widgets::RISE,
                SKind::Osd | SKind::EditBar | SKind::Dock | SKind::CurtainBadge => 8,
                SKind::Menu => 4,
                _ => 0,
            };
            ui.cv.opacity = orbit.map_or((0.35 + 0.65 * k).min(1.0), |(f, _)| f.alpha);
            // без движения — сразу на своём месте, только проявление
            let moves = st.set.anims.get(group).is_none_or(|a| a.motion);
            ui.cv.oy = if let Some((f, _)) = orbit { rise + f.dy.round() as i32 } else if moves { rise - ((1.0 - k) * rise as f32).round() as i32 } else { rise };
            // the Orbit look, popups: the shared motion module's reveal (pop / slide) in place of the dissolve (the OSD and the power menu have their own frame above)
            let popup_orbit = if orbit.is_none() { orbit_reveal(st, &s, group) } else { None };
            let (k, finished) = match &popup_orbit {
                Some((f, done)) => {
                    if *done && !finished {
                        ui.anim = false;
                    }
                    ui.cv.opacity = f.alpha;
                    // a popup of a bottom taskbar comes up from the edge it stands on, the others come down from the bar
                    let up = st.popup.as_ref().is_some_and(|p| p.tb) && crate::desk::taskbar::Edge::parse(&st.set.desk_taskbar_edge) == crate::desk::taskbar::Edge::Bottom;
                    let dy = if up { -f.dy.round() as i32 } else { f.dy.round() as i32 };
                    ui.cv.oy = if moves { rise + dy } else { rise };
                    (if f.alpha >= 1.0 { 1.0 } else { f.alpha }, *done)
                }
                None => (k, finished),
            };
            let _ = k;
            if popup_orbit.is_some() && !finished {
                ui.anim = true;
            }
            if s.closing && finished {
                done_closing = true;
            }
            // the first frames after the shell starts (the login hands over a black screen) and after an unlock: the desktop surfaces fade in
            // over the window token instead of cutting in
            if matches!(s.kind, SKind::Wall | SKind::Bar | SKind::Dock | SKind::DockEdge | SKind::Widget(_) | SKind::Taskbar | SKind::DeskIcons) {
                let (a, running) = crate::orbitkit::intro(st);
                // after an unlock the wallpaper is the picture the lock already showed: it stays whole, the rest fades in over it
                let still = matches!(s.kind, SKind::Wall) && st.intro_wall;
                if !still {
                    ui.cv.opacity *= a;
                }
                ui.anim |= running;
            }
            let (w, h) = (s.w, s.h - rise);
            // the readability guard (K-12): text on a see-through panel gets a backing, so the density behind it is what the guard promises
            // two passes when the guard has something to do: the first finds the text, the second draws one soft card behind each block of it
            let card = crate::bar::scrim_for_surface(st, &s.kind, &ui.t);
            if let Some(c) = card {
                crate::bar::lift_ink(&mut ui.t, c);
            }
            for pass in 0..if card.is_some() { 2 } else { 1 } {
                if let Some(c) = card {
                    if pass == 0 {
                        ui.cv.collect = Some(vec![]);
                    } else {
                        ui.cv.clear(CLEAR);
                        ui.cv.paint_cards(c);
                        ui.zones.clear();
                        ui.cv.blur.clear();
                        let _ = Ui::take_tips();
                    }
                }
            match &s.kind {
                SKind::Wall => {
                    s.wall_step = if st.wall_prev.is_some() { crate::wall::phase(st).0 } else { crate::wall::STEPS };
                    crate::wall::draw(&mut ui, st, w, h)
                }
                SKind::Bar => crate::bar::draw(&mut ui, st, &s.output, w, h),
                SKind::Dim => {
                    // затемнение цветом фона темы, а не чёрным: стол остаётся виден
                    let a = if matches!(st.modal, Some(crate::app::Modal::Settings | crate::app::Modal::Walls)) { st.set.dim * 0.7 } else if st.modal == Some(crate::app::Modal::Clipboard) && !st.set.clip_dim { 0.0 } else { st.set.dim };
                    ui.cv.opacity = 1.0;
                    ui.cv.oy = 0;
                    ui.cv.clear(st.t.bg.alpha(a * kb));
                }
                SKind::Catcher => {}
                SKind::Modal => match st.modal {
                    Some(Modal::Launcher) => crate::bar::as_window(&mut ui, st, |ui| crate::launcher::draw(ui, st, w, h)),
                    Some(Modal::Clipboard) => crate::bar::as_window_own(&mut ui, st, st.set.clip_alpha, |ui| crate::clipui::draw(ui, st, w, h)),
                    Some(Modal::Power) => crate::bar::as_window(&mut ui, st, |ui| crate::power::draw(ui, st, w, h)),
                    Some(Modal::Displays) => crate::displaymode::draw(&mut ui, st, w, h),
                    Some(Modal::Settings) => {
                        // окно настроек записывает своё дерево доступности: для Tab, кольца фокуса и экранного диктора
                        neri_px::a11y::enable(true);
                        crate::settings::draw(&mut ui, st, w, h);
                        neri_px::a11y::enable(false);
                        *st.a11y_nodes.borrow_mut() = neri_px::a11y::take();
                        // кольцо нарисовано по рамке прошлого кадра: рамка сдвинулась (прокрутка) — ещё кадр
                        let now = st.a11y_focus.and_then(|i| st.a11y_nodes.borrow().get(i).map(|n| n.rect));
                        if now != st.a11y_ring.get() {
                            ui.anim = true;
                        }
                    }
                    Some(Modal::Reply) => crate::reply::draw(&mut ui, st, w, h),
                    Some(Modal::Walls) => crate::walls::draw(&mut ui, st, w, h),
                    Some(Modal::Cheat) => crate::bar::with_window_alpha(&mut ui, &st.set, |ui| crate::cheat::draw(ui, st, w, h)),
                    Some(Modal::Gallery) => crate::gallery::window(&mut ui, st, w, h),
                    Some(Modal::Colour) => crate::bar::as_window(&mut ui, st, |ui| crate::colourwin::draw(ui, st, w, h)),
                    Some(Modal::Games) => crate::bar::as_window(&mut ui, st, |ui| crate::gamehub::draw(ui, st, w, h)),
                    None => {}
                },
                SKind::Popup => crate::popups::draw(&mut ui, st, w, h),
                // меню, уведомления, громкость и подсказки — тоже от бара: его цвета и шрифт, пока «как у бара» включено
                SKind::Menu => crate::bar::as_panel(&mut ui, st, |ui| crate::menu::draw(ui, st, w, h)),
                SKind::Notifs => crate::bar::as_panel(&mut ui, st, |ui| crate::notif::draw(ui, st, w, h)),
                SKind::Osd => crate::bar::as_panel(&mut ui, st, |ui| crate::notif::draw_osd(ui, st, w, h)),
                SKind::Tip => crate::bar::as_panel(&mut ui, st, |ui| crate::tips::draw(ui, st, w, h)),
                SKind::Widget(wid) => crate::widgets::draw(&mut ui, st, *wid, w, h),
                SKind::Title(win) => crate::titles::draw(&mut ui, st, *win, w, h),
                SKind::Grip(win) => crate::titles::draw_grip(&mut ui, st, *win, w, h),
                SKind::Snap => crate::desk::hint::draw(&mut ui, st, w, h),
                SKind::Flyout => crate::desk::flyout::draw(&mut ui, st, w, h),
                SKind::Switcher => crate::desk::switcher::draw(&mut ui, st, w, h),
                SKind::TbHover => crate::desk::tbhover::draw(&mut ui, st, w, h),
                SKind::Taskbar => crate::desk::taskbar::draw(&mut ui, st, &s.output, w, h),
                SKind::DeskIcons => crate::desk::icons::draw(&mut ui, st, &s.output, w, h),
                SKind::EditBar => crate::widgets::draw_editbar(&mut ui, st, w, h),
                SKind::EditGrid => crate::widgets::draw_grid(&mut ui, st, w, h),
                SKind::Dock => crate::dock::draw(&mut ui, st, w, h),
                SKind::DockEdge => {}
                SKind::Curtain => crate::curtain::draw(&mut ui, st, &s.output, w, h),
                SKind::CurtainBadge => crate::curtain::draw_badge(&mut ui, w, h),
                SKind::Pick => crate::eyedrop::draw(&mut ui, st, w, h),
            }
            }
            // развёртка — только панели: не обои, не оверлей скриншота, не шторка; виджеты кладут её сами на подложку (widgets::panel_box), чтобы строки не резали цифры
            if !matches!(s.kind, SKind::Dim | SKind::Catcher | SKind::Wall | SKind::EditGrid | SKind::Curtain | SKind::CurtainBadge | SKind::DockEdge | SKind::Dock | SKind::Title(_) | SKind::Grip(_) | SKind::Widget(_)) {
                if let Some(crt) = st.set.crt(st.t.light, s.kind == SKind::Bar) {
                    ui.cv.crt_in(R::new(0, 0, w, h), &crt);
                }
            }
            if let Some((f, _)) = &orbit {
                // grows out of the bar: about the top edge of the plate, in the middle
                if moves {
                    ui.cv.zoom_about(w as f32 / 2.0, 0.0, f.scale);
                }
            } else if k < 1.0 && !matches!(s.kind, SKind::Dim | SKind::Catcher) && !clip_light(st, &s) {
                ui.cv.dissolve_as(k, 2, style, st.set.reveal_grain);
            }
            // размытие — с первой трети проявления (#18: раньше ждало конца анимации и появлялось
            // рывком): под почти пустыми клетками ещё не нужно, дальше идёт вместе с панелью
            // (прямоугольники размытия сдвигаются с её всплытием); при закрытии гаснет так же
            blur = if !(if s.kind == SKind::Notifs { crate::notifcentre::blur_on(&st.set) } else { st.set.blur_on() }) || kb < 0.35 || (matches!(s.kind, SKind::Modal) && st.modal == Some(crate::app::Modal::Clipboard) && !st.set.clip_blur) {
                vec![]
            } else if let SKind::Title(_) = s.kind {
                s.input.clone().unwrap_or_else(|| vec![R::new(0, 0, s.w, s.h)])
            } else {
                std::mem::take(&mut ui.cv.blur)
            };
            s.zones = std::mem::take(&mut ui.zones);
            // у бара с прозрачными местами (hug, notch) щелчки принимает только сама фигура
            if matches!(s.kind, SKind::Bar) {
                s.input = crate::bar::take_input();
            }
            s.tips = Ui::take_tips();
            // окно поиска ниже своего края прозрачное: щелчок там проходит насквозь (закрывает, как щелчок мимо окна)
            if s.kind == SKind::Modal && st.modal == Some(Modal::Launcher) && !st.launcher.pick {
                s.input = Some(vec![R::new(0, 0, s.w, (st.launcher.h_anim.get().0.round() as i32 + 8).min(s.h))]);
            }
            s.anim = ui.anim;
        }
        if let Some((scale, px, py)) = post {
            zoom_about(buf, pw, ph, scale, px * pw / s.w.max(1), py * ph / s.h.max(1));
        }
        // тот же кадр, что уже у композитора (часы без секунд, датчики не сдвинулись): не отдавать —
        // композитору нечего пересобирать. Обои, скриншот и шторка рисуются один раз и так
        let hash = if s.anim || done_closing || matches!(s.kind, SKind::Wall | SKind::Curtain) { 0 } else { frame_hash(buf, [s.w, s.h, pw, ph]) };
        if hash != 0 && hash == s.drawn && s.input == s.input_set && blur == s.blur_set {
            drop(buffer);
            self.surfs.insert(id, s);
            return;
        }
        s.drawn = hash;
        let surf = s.layer.wl_surface().clone();
        if let Some(vp) = &s.viewport {
            vp.set_destination(s.w.max(1), s.h.max(1));
        }
        // only what changed since the last commit is damaged (bars: an equaliser frame is a few pixels of a wide, blurred surface); the first
        // frame, a new size, and any change of the blur or input region damage everything
        let partial = matches!(s.kind, SKind::Bar) && s.prev_dims == (pw, ph) && s.prev_px.len() == buf.len() && blur == s.blur_set && s.input == s.input_set;
        if partial {
            if let Some((x0, y0, x1, y1)) = changed_box(&s.prev_px, buf, pw as usize) {
                surf.damage_buffer(x0 as i32, y0 as i32, (x1 - x0 + 1) as i32, (y1 - y0 + 1) as i32);
            }
        } else {
            surf.damage_buffer(0, 0, pw, ph);
        }
        if matches!(s.kind, SKind::Bar) {
            s.prev_px.clear();
            s.prev_px.extend_from_slice(buf);
            s.prev_dims = (pw, ph);
        }
        // поверхность ввода (заголовки окон: только видимые куски)
        if s.input != s.input_set {
            if let Ok(r) = Region::new(&self.compositor) {
                if let Some(rects) = &s.input {
                    for q in rects {
                        r.add(q.x, q.y, q.w, q.h);
                    }
                    surf.set_input_region(Some(r.wl_region()));
                } else {
                    surf.set_input_region(None);
                }
            }
            s.input_set = s.input.clone();
        }
        if blur != s.blur_set {
            if let Some(mgr) = &self.fx_mgr {
                let fx = s.fx.get_or_insert_with(|| mgr.get_background_effect(&surf, &self.qh, ()));
                if blur.is_empty() {
                    fx.set_blur_region(None);
                } else if let Ok(r) = Region::new(&self.compositor) {
                    for q in &blur {
                        r.add(q.x, q.y, q.w, q.h);
                    }
                    fx.set_blur_region(Some(r.wl_region()));
                }
            }
            s.blur_set = blur;
        }
        let wants_frame = s.anim || s.kind == SKind::Wall;
        if wants_frame {
            surf.frame(&self.qh, surf.clone());
            s.frame_pending = true;
        }
        let _ = buffer.attach_to(&surf);
        s.layer.commit();
        // обои и шторка рисуются один раз: буфер у композитора, свой не держим. Пока идёт переход обоев (s.anim), буфер
        // остаётся: иначе обратный вызов кадра отпускал его и выходил, и переход замирал на первом кадре
        if matches!(s.kind, SKind::Wall | SKind::Curtain) && !s.anim {
            s.release_pool = true;
        }
        if done_closing {
            return;
        }
        let curtain = (s.kind == SKind::Curtain).then(|| s.output.clone());
        self.surfs.insert(id, s);
        if let Some(out) = curtain {
            self.curtain_drawn(id, &out);
        }
    }
}

/// the frame of an Orbit reveal for the surfaces that use the shared motion module (None: this surface keeps its own reveal)
fn orbit_frame(st: &State, s: &Surf) -> Option<(neri_px::motion::Frame, bool)> {
    if !crate::orbitkit::on(st) {
        return None;
    }
    use crate::orbitkit::Rv;
    let rv = match s.kind {
        SKind::Osd => Rv::Osd,
        SKind::Dock => Rv::Dock,
        SKind::Snap | SKind::Flyout | SKind::Switcher | SKind::TbHover => Rv::Fade,
        // one language of motion for every surface: a tooltip fades quickly, the broadcast curtain and its badge fade, the edit bar pops like a
        // drop-down, the taskbar fades in when the desk mode starts
        SKind::Tip => Rv::Tip,
        SKind::Curtain | SKind::CurtainBadge | SKind::Taskbar | SKind::DeskIcons => Rv::Fade,
        // the dimming behind a window and the grid under the widgets fade over the same token as the window that comes with them; a widget pops
        SKind::Dim | SKind::EditGrid => Rv::Fade,
        SKind::Widget(_) => Rv::Widget,
        SKind::EditBar => Rv::Pop,
        SKind::Modal => match st.modal {
            // the power menu, settings and the games hub are centred windows: the shared window reveal
            Some(Modal::Power | Modal::Settings | Modal::Games) => Rv::Power,
            Some(Modal::Launcher | Modal::Clipboard) => Rv::Pop,
            Some(Modal::Walls) => Rv::Fade,
            // the reply box, the key cheat sheet, the gallery and the display modes are centred windows too
            Some(Modal::Reply | Modal::Cheat | Modal::Gallery | Modal::Displays) => Rv::Power,
            _ => return None,
        },
        _ => return None,
    };
    // a pixel pattern chosen for the group keeps its dissolve
    if matches!(rv, Rv::Dock | Rv::Pop | Rv::Tip | Rv::Widget) && st.set.reveal_for(anim_group(&s.kind), s.closing) != "fade" {
        return None;
    }
    let (mut f, fin) = crate::orbitkit::reveal_frame(st, rv, s.closing, s.born.elapsed().as_secs_f32() * 1000.0);
    // a capsule that hangs on a rail fades but does not zoom: it would come loose from the rail
    if rv == Rv::Osd && crate::island::side(st) {
        (f.scale, f.dy) = (1.0, 0.0);
    }
    Some((f, fin))
}

/// the finished picture scaled by `scale` about the physical point (px, py): the zoom of a Pop or Window reveal
pub(crate) fn zoom_about(buf: &mut [u32], pw: i32, ph: i32, scale: f32, px: i32, py: i32) {
    let src = buf.to_vec();
    buf.fill(0);
    let (cx, cy) = (px + ((pw / 2 - px) as f32 * scale).round() as i32, py + ((ph / 2 - py) as f32 * scale).round() as i32);
    Canvas::new(buf, pw, ph).image_xform(&src, pw, ph, cx, cy, 0.0, scale, 1.0);
}

/// the smallest box (x0, y0, x1, y1, inclusive) holding every pixel that differs between two frames of the same width; None when they are equal
fn changed_box(old: &[u32], new: &[u32], w: usize) -> Option<(usize, usize, usize, usize)> {
    if w == 0 || old.len() != new.len() {
        return Some((0, 0, w.saturating_sub(1), (new.len() / w.max(1)).saturating_sub(1)));
    }
    let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0, usize::MAX, 0);
    for (y, (a, b)) in old.chunks_exact(w).zip(new.chunks_exact(w)).enumerate() {
        if a == b {
            continue;
        }
        let first = a.iter().zip(b).position(|(p, q)| p != q).unwrap_or(0);
        let last = a.iter().zip(b).rposition(|(p, q)| p != q).unwrap_or(0);
        x0 = x0.min(first);
        x1 = x1.max(last);
        y0 = y0.min(y);
        y1 = y;
    }
    (y0 != usize::MAX).then_some((x0, y0, x1, y1))
}

/// отпечаток кадра: размер и пиксели (FNV по 64-битным словам — на бар ~30 мкс)
fn frame_hash(px: &[u32], dims: [i32; 4]) -> u64 {
    // FNV-1a по 8-байтным словам, а не по байтам: кадр — сотни килобайт, умножений в 8 раз меньше
    let mut h = neri_px::FNV0;
    let mut eat = |v: u64| h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3);
    for d in dims {
        eat(d as u32 as u64);
    }
    let (pairs, rest) = px.as_chunks::<2>();
    for c in pairs {
        eat(c[0] as u64 | (c[1] as u64) << 32);
    }
    for c in rest {
        eat(*c as u64);
    }
    h | 1
}

/// группа анимаций поверхности (config::ANIM_GROUPS); шторка — как окна
pub fn anim_group(k: &SKind) -> &'static str {
    match k {
        SKind::Popup | SKind::Catcher | SKind::Tip => "popups",
        SKind::Menu => "menus",
        SKind::Osd => "notifs",
        SKind::Widget(_) | SKind::EditBar => "widgets",
        SKind::Dock => "dock",
        _ => "windows",
    }
}

/// the Orbit look's reveal of a drop-down, menu or OSD: the shared motion module's frame (pop for dropdowns, slide for the Control Center,
/// a fade on the way out) and whether it has finished. None: another look, animations off, or a pixel pattern chosen for the group
pub fn orbit_reveal(st: &State, s: &Surf, group: &str) -> Option<(neri_px::motion::Frame, bool)> {
    use neri_px::motion::{Group, Motion, Reveal};
    if !matches!(s.kind, SKind::Popup | SKind::Menu | SKind::Osd) || st.set.look_id() != neri_px::look::LookId::Orbit || !st.set.anim() {
        return None;
    }
    if st.set.reveal_for(group, s.closing) != "fade" {
        return None;
    }
    let g = Group::of_anim_id(group);
    let m = Motion::new(true, st.set.anim_speed.max(0.1), st.set.motion_spring).with_mult(g, st.set.anims.get(group).map_or(1.0, |a| a.speed));
    // bar popups and the control center follow the measured tokens (MOTION-CATALOGUE.md); menus and the OSD keep the pop
    let kind = if s.kind != SKind::Popup { Reveal::Pop } else if st.popup_is("control") { Reveal::Drop } else if st.popup_is("start") { Reveal::Slide } else { Reveal::Fade };
    let dur = if s.kind == SKind::Popup { m.reveal_ms(kind, !s.closing, g) } else if s.closing { m.close(g) } else { m.normal(g) };
    let elapsed = s.born.elapsed().as_secs_f32() * 1000.0;
    Some((m.reveal(kind, elapsed, dur, !s.closing, s.h as f32), elapsed >= dur))
}

/// the part of the reveal a window that takes over from another one has already done when it first shows
pub const HANDOFF_SKIP: f32 = 0.6;

/// the clipboard history is opened many times a day and must feel light: it appears exactly where it is (no 12 px rise, no pixel dissolve),
/// at once
/// this surface is the clipboard history window
pub fn clip_light(st: &State, s: &Surf) -> bool {
    matches!(s.kind, SKind::Modal) && st.modal == Some(crate::app::Modal::Clipboard)
}

pub fn reveal_of(st: &State, s: &Surf, group: &str) -> (f32, bool) {
    if !st.set.anim() || st.set.reveal_for(group, s.closing) == "none" {
        return (if s.closing { 0.0 } else { 1.0 }, true);
    }
    // закрытие быстрее открытия
    if clip_light(st, s) {
        // the clipboard history is on screen the very frame it is asked for, and gone the very frame it is dismissed
        return (if s.closing { 0.0 } else { 1.0 }, true);
    }
    let dur = st.set.anim_ms(group) * if s.closing { 0.7 } else { 1.0 };
    let t = (s.born.elapsed().as_secs_f32() * 1000.0 / dur).min(1.0);
    // открытие: быстро и мягко садится (ease-out cubic); закрытие: разгоняется (ease-in)
    let k = if s.closing { 1.0 - t * t } else { 1.0 - (1.0 - t).powi(3) };
    (k, t >= 1.0)
}

/// зеркалятся поверхности с интерфейсом (бар, окна, меню, уведомления, док); картинка рабочего стола и его виджеты остаются как есть
pub fn mirrors(k: &SKind) -> bool {
    matches!(k, SKind::Bar | SKind::Modal | SKind::Popup | SKind::Menu | SKind::Notifs | SKind::Osd | SKind::Tip | SKind::Dock)
}

/// a pool is kept while it holds the picture twice (one buffer on screen, one being drawn) with some room: too small is replaced, and so is
/// one that has grown past three pictures (a compositor that is slow to release buffers makes SCTK's pool double again and again; the pages
/// stay resident) or that is left over from a much bigger surface
pub(crate) fn pool_fits(len: usize, need: usize) -> bool {
    len >= need && len <= need * 3 + (64 << 10)
}

#[cfg(test)]
mod pool_tests {
    use super::pool_fits;
    #[test]
    fn pool_is_replaced_when_too_small_or_grown() {
        assert!(pool_fits(2000, 1000));
        assert!(pool_fits(3000, 1000));
        assert!(!pool_fits(900, 1000));
        assert!(!pool_fits(8 << 20, 1 << 20));
        assert!(!pool_fits(40 << 20, 4 << 20));
    }
}

#[cfg(test)]
mod damage_tests {
    use super::changed_box;

    #[test]
    fn the_damage_is_the_box_of_the_pixels_that_changed() {
        let (w, h) = (10usize, 6usize);
        let a = vec![0u32; w * h];
        assert_eq!(changed_box(&a, &a, w), None, "equal frames damage nothing");
        let mut b = a.clone();
        b[2 * w + 3] = 1;
        b[4 * w + 7] = 1;
        assert_eq!(changed_box(&a, &b, w), Some((3, 2, 7, 4)));
        let mut c = a.clone();
        c[0] = 9;
        c[h * w - 1] = 9;
        assert_eq!(changed_box(&a, &c, w), Some((0, 0, w - 1, h - 1)), "the corners give the whole surface");
        assert_eq!(changed_box(&a, &a[..w], w), Some((0, 0, w - 1, 0)), "a different size is a full damage of the new frame");
    }
}
