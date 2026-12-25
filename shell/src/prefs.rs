// Применение настроек: любое изменение (панель, правка shell.json руками, CLI) пересобирает
// тему и шрифты, переписывает то, что читают niri и другие программы, перезапускает процессы шелла.

use crate::app::*;
use crate::config::{self, Settings};
use crate::font::Fonts;


/// пустая папка шаблонов получает пример (выключенный: без строки neri-output он не пишется)
pub fn templates_example(d: &std::path::Path) {
    crate::config::mkdirs(d);
    let empty = std::fs::read_dir(d).map(|mut r| r.next().is_none()).unwrap_or(false);
    if empty {
        let ex = "# neri template example: copy this file, put your app's colour config below and add the line\n# «neri-output: ~/.config/APP/colors» (where to write) and, if the app can reload,\n# «neri-reload: USR1 APP». Colours: {{accent}} {{deep}} {{bright}} {{bg}} {{panel}} {{surface}}\n# {{border}} {{text}} {{textDim}} {{textFaint}} {{foreground}} {{background}} {{cursor}} {{color0}}…{{color15}};\n# {{accent.strip}} — without «#», {{accent.rgb}} — «r, g, b». Files ending in .md are skipped.\n";
        let _ = config::write_state(&d.join("example.md"), ex, "the example colour template");
    }
}

/// общий вид для модулей. Тот же текст не перезаписывается: модули не перечитывают его зря
pub fn write_style(s: &Settings) {
    let mut v = s.style_value();
    if let Some(o) = v.as_object_mut() {
        o.insert("_".into(), "written by neri-shell (settings → look); what one module does differently goes to style.<module>.json".into());
    }
    let t = serde_json::to_string_pretty(&v).unwrap_or_default() + "\n";
    let _ = config::write_state(&config::config_dir().join("neri/style.json"), &t, "the style file");
}

impl App {
    // ── настройки ───────────────────────────────────────────────────────────
    pub fn settings_changed(&mut self) {
        crate::i18n::set(&self.st.set.lang);
        // "modules alphabetically": the zones are sorted again after every change, so a drop anywhere ends in order
        if self.st.set.bar_sort_alpha {
            crate::barmods::sort_bar(&mut self.st.set);
        }
        let s = &self.st.set;
        crate::i18n::set(&s.lang);
        neri_px::time::set_hour12(s.clock12);
        neri_px::rtl::set_digits(s.arabic_digits);
    neri_px::gfx::set_vector_icons(s.vector_icons());
        if s.font_family() != self.res.font {
            self.res.font = s.font_family();
            self.res.fonts = Fonts::with(&self.res.font);
        }
        // тот же разбор, что у модулей: шелл и модули не могут разойтись во внешности
        self.st.t = neri_px::look::Look::from_json(&s.style_value(), Some(s.light)).theme;
        crate::prefs::write_style(s);
        // уход карточек уведомлений (настройки → анимации)
        self.st.notifs.leave_s = crate::notif::leave_s(s);
        // набор значков сменился (или «авто» и в системе теперь другой) — собрать заново
        let iset = crate::app::icon_set(&s.icon_theme);
        if iset != self.res.iset {
            self.res.icons = crate::icons::Icons::new(&iset);
            self.res.iset = iset;
        }
        self.res.icons.set_style(self.st.t.icon_ramp(), s.icon_pixel, s.icon_tint);
        self.write_palette();
        self.write_fx();
        self.side_sync();
        crate::agents::write_portals(&self.st.set);
        self.sync_wall();
        crate::keys::write(&self.st.set);
        crate::login::publish(&self.st.set);
        self.setup_idle();
        self.sync_bar_outputs();
        self.sync_widgets();
        self.sync_dock();
        self.sync_bar();
        self.dirty_all();
    }

    /// настройки записаны: запомнить их как «на диске», а прежнее состояние — в историю отмены (кроме самой отмены); одинаковые подряд не копим
    pub(crate) fn remember_saved(&mut self, j: String) {
        if j == self.set_saved {
            return;
        }
        if !self.set_undoing && self.st.set_history.last() != Some(&self.set_saved) {
            self.st.set_history.push(self.set_saved.clone());
            if self.st.set_history.len() > 40 {
                self.st.set_history.remove(0);
            }
        }
        // the journal (ADR 0012): the change that just reached the disk, with the values before and after, so the history outlives the session
        if !self.set_undoing {
            if let Some((what, undo)) = settings_entry(&self.set_saved, &j) {
                if let Err(e) = crate::txlog::default().record("settings", &what, crate::txlog::Class::Reversible, undo) {
                    eprintln!("neri: could not write the journal: {e}");
                }
            }
        }
        self.set_undoing = false;
        self.set_saved = j;
    }

    /// K-05: настройки на диск, с ответом. Не записались (диск полон, нет прав) — человек узнаёт сразу (раз в минуту, не каждый кадр),
    /// а шелл не считает их сохранёнными: они останутся «ненаписанными» и уйдут при следующей записи или перед перезапуском
    pub(crate) fn persist_settings(&mut self, j: &str) -> bool {
        match config::write_state(&config::settings_path(), j, "settings") {
            Ok(()) => {
                self.save_alert_at = None;
                true
            }
            Err(m) => {
                if self.save_alert_at.is_none_or(|t| t.elapsed().as_secs() >= 60) {
                    self.save_alert_at = Some(std::time::Instant::now());
                    let body = crate::tf!("{}. Изменения пропадут при перезапуске: освободите место или проверьте права на папку", "{}. Changes will be lost on restart: free some space or check the folder's permissions", "{}. As alterações serão perdidas ao reiniciar: libere espaço ou verifique as permissões da pasta", m);
                    self.toast_alert("настройки не сохранены", &body);
                }
                false
            }
        }
    }

    /// записать настройки сейчас (перед перезапуском), даже посреди перетаскивания
    pub fn save_now(&mut self) {
        let j = self.st.set.to_json();
        if j != self.set_saved && self.persist_settings(&j) {
            self.remember_saved(j);
        }
    }

    /// отменить последнее изменение настроек: вернуть снимок, что лежит в истории; ответ — что вернулось (undo_what)
    pub fn settings_undo(&mut self) -> Option<Vec<&'static str>> {
        // сначала дописываем то, что ещё не сохранено, чтобы не потерять его из истории
        self.save_settings_if_changed();
        let j = self.st.set_history.pop()?;
        let Ok(mut s) = serde_json::from_str::<Settings>(&j) else { return None };
        s.sanitize();
        let before = self.st.set.to_json();
        let what = undo_what(&before, &j);
        self.st.set = s;
        self.set_undoing = true;
        self.settings_changed();
        // the journal agrees with what was just undone: the newest settings entry that this undo reverses is marked, so it is not offered again
        let journal = crate::txlog::default();
        if let Some(e) = journal.entries().into_iter().rev().find(|e| e.state == crate::txlog::State::Done && e.undo.get("kind").and_then(|k| k.as_str()) == Some("settings") && undo_json(&before, &e.undo, e.actor == "settings").is_ok_and(|after| after == self.st.set.to_json() || serde_json::from_str::<serde_json::Value>(&after).ok() == serde_json::from_str::<serde_json::Value>(&self.st.set.to_json()).ok())) {
            if let Err(err) = journal.mark_undone(e.id) {
                eprintln!("neri: could not mark the journal entry undone: {err}");
            }
        }
        Some(what)
    }

    /// Super+Z (Y6): отменить последнее изменение стола — виджеты, док, обои, бар, настройки — и сказать, что вернулось
    pub fn desktop_undo(&mut self) {
        // сначала убранное из уведомлений (если недавно): вернуть его
        let cap = self.st.set.notif_history.clamp(10, 500) as usize;
        let back = self.st.notifs.restore(cap);
        if back > 0 {
            self.sync_notifs();
            self.dirty(&SKind::Popup);
            self.dirty(&SKind::Bar);
            let body = crate::tf!("вернулось в историю: {}", "back in the history: {}", "de volta ao histórico: {}", back);
            self.toast_note("изменение отменено", &body);
            return;
        }
        match self.settings_undo() {
            Some(what) => {
                let words: Vec<&str> = what.iter().map(|w| crate::i18n::tr(w)).collect();
                let body = crate::tf!("вернулось: {}", "back as it was: {}", "voltou como era: {}", words.join(", "));
                self.toast_note("изменение отменено", &body);
            }
            None => self.toast_note("отменять нечего", "Super+Z возвращает изменения стола: виджеты, док, обои, настройки"),
        }
        self.dirty(&SKind::Modal);
    }

    pub(crate) fn save_settings_if_changed(&mut self) {
        if self.press.is_some() || self.st.set == self.set_seen {
            return;
        }
        self.set_seen = self.st.set.clone();
        let j = self.st.set.to_json();
        if j != self.set_saved && self.persist_settings(&j) {
            self.remember_saved(j);
            self.set_mtime = std::fs::metadata(config::settings_path()).and_then(|m| m.modified()).ok();
        }
    }

    pub(crate) fn check_settings_file(&mut self) {
        let m = std::fs::metadata(config::settings_path()).and_then(|m| m.modified()).ok();
        if m != self.set_mtime {
            self.set_mtime = m;
            // K-04: a file that cannot be read (a typo in the middle of a hand edit, a half-written import) is NOT adopted: loading it
            // would switch the running desktop to the defaults and the next save would write them over the file. The broken text is kept
            // aside, the settings in use stay, and the person is told
            if let Ok(t) = std::fs::read_to_string(config::settings_path()) {
                if !crate::cfgsnap::readable(&t) {
                    let kept = crate::cfgsnap::keep_broken();
                    let place = kept.map(|p| p.display().to_string()).unwrap_or_default();
                    let body = crate::tf!("Прежние настройки продолжают работать. Исправьте файл или верните копию: neri config restore last-good. {}", "The settings in use keep working. Fix the file or bring a copy back: neri config restore last-good. {}", "As configurações em uso continuam funcionando. Corrija o arquivo ou restaure uma cópia: neri config restore last-good. {}", place);
                    self.toast_alert("файл настроек не читается", &body);
                    return;
                }
            }
            let s = Settings::load();
            if s != self.st.set {
                // правка извне (своя тема, neri config set, руками): шрифты и курсор программ
                // recolor перекрашивает сам только со сменой палитры — их входы сверяем отдельно
                let fonts = |s: &Settings| (s.font_ui.clone(), s.font_mono.clone(), s.font_pt, s.font_size, s.browser_font, s.browser_menus);
                let cursor = |s: &Settings| (s.cursor.clone(), s.cursor_size);
                let (f0, c0, pal0) = (fonts(&self.st.set), cursor(&self.st.set), self.palette_written.clone());
                self.st.set = s;
                self.set_saved = self.st.set.to_json();
                self.settings_changed();
                // новая палитра — recolor уже идёт целиком (шрифты и курсор в нём)
                if self.palette_written == pal0 {
                    if fonts(&self.st.set) != f0 {
                        self.apply_fonts();
                    }
                    if cursor(&self.st.set) != c0 {
                        self.apply_cursor();
                    }
                }
            }
        }
    }

    /// палитра для остальных программ; neri-shell recolor перекрашивает их и рисует обои
    pub fn write_palette(&mut self) {
        let j = self.st.t.palette_json();
        if j == self.palette_written {
            return;
        }
        self.palette_written = j.clone();
        let p = config::state_dir().join("palette.json");
        let changed = std::fs::read_to_string(&p).map(|t| t != j).unwrap_or(true);
        let _ = config::write_state(&p, &j, "a settings file");
        if changed || !config::state_dir().join("wallpaper.png").exists() {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                crate::proc::recolor_run(&[p.as_os_str()]);
                let _ = tx.send(Msg::Theme);
            });
        }
    }

    /// перекрасить программы заново той же палитрой (включили foot или свой шаблон): recolor
    /// читает настройки с диска — сначала сохранить
    /// Settings > Colour > programs: write the palette into GTK, libadwaita, Qt and KDE (or put the old files back), by the same
    /// command a terminal runs; the answer is its first line
    pub fn toolkit_do(&mut self, op: &'static str) {
        self.save_now();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _q = crate::proc::RECOLOR.lock();
            let mut c = std::process::Command::new(neri_px::paths::self_exe());
            c.arg("toolkit").arg(op);
            crate::proc::gentle(&mut c);
            let note = match c.stdin(std::process::Stdio::null()).output() {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").to_string(),
                Ok(o) => String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("").to_string(),
                Err(e) => e.to_string(),
            };
            let _ = tx.send(Msg::Toolkit(note)); // ignore-ok: the window closed
        });
    }

    pub fn theme_rerun(&mut self) {
        self.save_now();
        let p = config::state_dir().join("palette.json");
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            crate::proc::recolor_run(&[p.as_os_str()]);
            let _ = tx.send(Msg::Theme);
        });
    }

    /// ползунок настроек: значение в настройки, всё зависящее — следом
    pub fn slider_set(&mut self, key: &str, v: f32) {
        if key == "pixel_level" {
            self.set_pixel_level(v.round().clamp(0.0, 3.0) as usize);
            return;
        }
        crate::prefs::settings_set_f32(&mut self.st.set, key, v);
        // подложка виджетов — только виджеты и окно настроек: полный разбор настроек на каждом шаге ползунка (палитра, шрифты, файлы стиля) лагал и мигал
        if matches!(key, "widget_alpha" | "widget_radius" | "widget_border" | "widget_shadow") {
            return self.widgets_changed();
        }
        self.settings_changed();
    }

    /// пиксельность одним ползунком (настройки → вид): шрифты шелла, файлов, просмотра и программ,
    /// пиксельные значки и курсор. 3 — всё пиксельное (как по умолчанию), 2 — только neri (GTK и Qt
    /// гладкие), 1 — мягче (пиксельные только панели шелла), 0 — гладко везде
    pub fn set_pixel_level(&mut self, lvl: usize) {
        if lvl == crate::settabs::pixel_level(&self.st.set) {
            return;
        }
        let (shell, apps, ui, icons, cursor) = match lvl {
            0 => ("sans", "sans", "sans", false, "system"),
            1 => ("", "sans", "sans", false, "neri"),
            2 => ("", "", "sans", true, "neri"),
            _ => ("", "", "", true, "neri"),
        };
        let s = &mut self.st.set;
        // свой набор курсоров (не neri и не system) ползунок не трогает: его выбрали руками
        let cursor = if matches!(s.cursor.as_str(), "neri" | "system" | "") { cursor } else { s.cursor.as_str() }.to_string();
        let (ui_new, cur_new) = (s.font_ui != ui, s.cursor != cursor);
        s.font_shell = shell.into();
        s.font_files = apps.into();
        s.font_view = apps.into();
        s.font_ui = ui.into();
        s.icon_pixel = icons;
        s.cursor = cursor;
        self.settings_changed();
        // программы (GTK, Qt) и курсор перекрашивает recolor — только если они правда сменились,
        // и не на каждое деление, пока ползунок тянут: один раз при отпускании (look_apply)
        self.look_pending.0 |= ui_new;
        self.look_pending.1 |= cur_new;
        if self.press.is_none() {
            self.look_apply();
        }
    }

    /// отложенное от ползунка пиксельности: шрифты программ и курсор
    pub fn look_apply(&mut self) {
        let (fonts, cursor) = std::mem::take(&mut self.look_pending);
        if fonts {
            self.apply_fonts();
        }
        if cursor {
            self.apply_cursor();
        }
    }

    /// курсор сменили в настройках: recolor --cursor (niri перечитает свой конфиг сам)
    pub fn apply_cursor(&mut self) {
        // настройки должны быть на диске до запуска скрипта
        let j = self.st.set.to_json();
        if self.persist_settings(&j) {
            self.remember_saved(j);
        }
        std::thread::spawn(|| {
            crate::proc::recolor_run(&["--cursor".as_ref()]);
        });
    }

    /// размер шрифта программ сменили (или экраны): recolor --fonts — GTK, Qt, kitty, браузер
    pub fn apply_fonts(&mut self) {
        let j = self.st.set.to_json();
        if self.persist_settings(&j) {
            self.remember_saved(j);
        }
        std::thread::spawn(|| {
            crate::proc::recolor_run(&["--fonts".as_ref()]);
        });
    }

    /// процессы при шелле: ночной свет, модули-скрипты — по настройкам
    pub fn side_sync(&mut self) {
        self.night_sync();
        self.privacy_sync();
        let s = &self.st.set;
        let mut on_bar: Vec<String> = s.bar_left.iter().chain(&s.bar_center).chain(&s.bar_right).cloned().collect();
        // виджет-скрипт на столе — тот же модуль, запущенный один раз
        on_bar.extend(s.widgets.iter().filter(|w| w.on && w.kind == "script" && !w.source.is_empty()).map(|w| format!("x:{}", w.source)));
        on_bar.dedup();
        self.st.plugins.sync(&on_bar, &self.tx);
    }

    /// rules.kdl и neri.kdl — только если другие: каждая запись — перечитывание конфига niri
    pub fn write_fx(&mut self) {
        crate::niricfg::write_neri(&self.st.set);
        let p = crate::dirs::niri_dir().join("rules.kdl");
        let text = self.st.set.fx_kdl(crate::niri::config_level(self.st.niri.level), self.st.curtain.is_some());
        if std::fs::read_to_string(&p).ok().as_deref() != Some(text.as_str()) {
            let _ = config::write_state(&p, &text, "the rules file");
        }
    }
}

/// ползунки настроек (SSlider): число в поле Settings по ключу и обратно
pub fn settings_set_f32(s: &mut Settings, key: &str, v: f32) {
    match key {
        "tint" => s.tint = (v * 10.0).round() / 10.0,
        "glass" => s.glass = (v * 100.0).round() / 100.0,
        // три ползунка формы подложек: крайнее левое — «как задумано стилем» (-1), дальше значения подряд
        "widget_radius" => s.widget_radius = (v * 25.0).round() as i32 - 1,
        "notif_radius" => s.notif_radius = (v * 25.0).round() as i32 - 1,
        "notif_border" => s.notif_border = (v * 5.0).round() as i32 - 1,
        "notif_shadow" => s.notif_shadow = { let n = (v * 11.0).round() as i32 - 1; if n < 0 { -1 } else { n * 10 } },
        "notif_alpha" => s.notif_alpha = if v < 0.03 { 0.0 } else { (((0.2 + 0.8 * v) * 20.0).round() / 20.0).clamp(0.2, 1.0) },
        "widget_border" => s.widget_border = (v * 5.0).round() as i32 - 1,
        "widget_shadow" => s.widget_shadow = { let n = (v * 11.0).round() as i32 - 1; if n < 0 { -1 } else { n * 10 } },
        "bar_radius" => s.bar_radius = (v * 25.0).round() as i32 - 1,
        "popup_radius" => s.popup_radius = (v * 25.0).round() as i32 - 1,
        "popup_border" => s.popup_border = (v * 5.0).round() as i32 - 1,
        "bar_split_gap" => s.bar_split_gap = 2 + (v * 30.0).round() as i32,
        "bar_border" => s.bar_border = (v * 5.0).round() as i32 - 1,
        // ползунок 0..1: крайнее левое — «как задумано стилем», дальше от 20% до 100% шагом 5%
        "bar_notch_alpha" => s.bar_notch_alpha = if v < 0.03 { 0.0 } else { (((0.2 + 0.8 * v) * 20.0).round() / 20.0).clamp(0.2, 1.0) },
        "window_alpha" => s.window_alpha = if v < 0.03 { 0.0 } else { (((0.2 + 0.8 * v) * 20.0).round() / 20.0).clamp(0.2, 1.0) },
        "popup_alpha" => s.popup_alpha = if v < 0.03 { 0.0 } else { (((0.2 + 0.8 * v) * 20.0).round() / 20.0).clamp(0.2, 1.0) },
        "bar_alpha" => s.bar_alpha = if v < 0.03 { 0.0 } else { (((0.2 + 0.8 * v) * 20.0).round() / 20.0).clamp(0.2, 1.0) },
        "widget_alpha" => s.widget_alpha = if v < 0.03 { 0.0 } else { (((0.2 + 0.8 * v) * 20.0).round() / 20.0).clamp(0.2, 1.0) },
        // скорость указателя: ползунок 0..1 → -1..1 шагом 0.1
        "mouse_speed" => s.mouse_speed = (((v * 2.0 - 1.0) * 10.0).round() / 10.0).clamp(-1.0, 1.0),
        "touchpad_speed" => s.touchpad_speed = (((v * 2.0 - 1.0) * 10.0).round() / 10.0).clamp(-1.0, 1.0),
        "lift" => s.lift = (v * 100.0).round() / 100.0,
        "inner" => s.inner = (v * 100.0).round() / 100.0,
        "dim" => s.dim = (v * 100.0).round() / 100.0,
        "anim_speed" => s.anim_speed = (v * 10.0).round() / 10.0,
        "float_w" => s.float_w = (v * 20.0).round() / 20.0,
        "float_h" => s.float_h = (v * 20.0).round() / 20.0,
        "lock_after" => s.lock_after = v.round() as u32,
        "blur_strength" => s.blur_strength = v.round().clamp(1.0, 8.0) as i32,
        "night_temp" => s.night_temp = ((v / 250.0).round() * 250.0) as i32,
        "screen_off_after" => s.screen_off_after = v.round() as u32,
        "notif_timeout" => s.notif_timeout = v.round().max(2.0) as u32,
        "island_alpha" => s.island_alpha = if v < 0.3 { 0.0 } else { (v * 20.0).round() / 20.0 },
        "island_radius" => s.island_radius = v.round() as i32,
        "island_shadow" => s.island_shadow = v.round() as i32,
        "island_speed" => s.island_speed = (v * 20.0).round() / 20.0,
        "task_width" => s.task_width = (v / 10.0).round() as i32 * 10,
        "wall_pixel" => s.wall_pixel = v.round().max(1.0) as i32,
        "wall_dim" => s.wall_dim = (v * 20.0).round() / 20.0,
        "wall_hand" => s.wall_hand = v.round().clamp(2.0, 6.0) as i32,
        "wall_card" => s.wall_card = ((v * 20.0).round() / 20.0).clamp(0.6, 1.4),
        "wall_deck_dim" => s.wall_deck_dim = ((v * 20.0).round() / 20.0).clamp(0.0, 0.8),
        "wall_radius" => s.wall_radius = (v * 25.0).round() as i32 - 1,
        "wall_card_alpha" => s.wall_card_alpha = (((0.5 + 0.5 * v) * 20.0).round() / 20.0).clamp(0.5, 1.0),
        "wall_shadow" => s.wall_shadow = ((v * 10.0).round() * 10.0) as i32,
        "wall_slide" => s.wall_slide = ((v / 20.0).round() * 20.0).clamp(0.0, 600.0) as i32,
        "greet_dim" => s.greet_dim = ((v * 20.0).round() / 20.0).clamp(0.2, 0.9),
        "greet_off" => s.greet_off = v.round() as u32,
        "curtain_cell" => s.curtain_cell = ((v / 4.0).round() * 4.0) as i32,
        // a whole-number setting that is a schema row (schema.rs)
        other => {
            crate::schema::set_int(s, other, v);
        }
    }
}

pub fn settings_get_f32(s: &Settings, key: &str) -> f32 {
    match key {
        "pixel_level" => crate::settabs::pixel_level(s) as f32,
        "tint" => s.tint,
        "glass" => s.glass,
        "widget_radius" => (s.widget_radius + 1) as f32 / 25.0,
        "notif_radius" => (s.notif_radius + 1) as f32 / 25.0,
        "notif_border" => (s.notif_border + 1) as f32 / 5.0,
        "notif_shadow" => if s.notif_shadow < 0 { 0.0 } else { (s.notif_shadow / 10 + 1) as f32 / 11.0 },
        "notif_alpha" => if s.notif_alpha == 0.0 { 0.0 } else { (s.notif_alpha - 0.2) / 0.8 },
        "widget_border" => (s.widget_border + 1) as f32 / 5.0,
        "widget_shadow" => if s.widget_shadow < 0 { 0.0 } else { (s.widget_shadow / 10 + 1) as f32 / 11.0 },
        "bar_radius" => (s.bar_radius + 1) as f32 / 25.0,
        "popup_radius" => (s.popup_radius + 1) as f32 / 25.0,
        "popup_border" => (s.popup_border + 1) as f32 / 5.0,
        "bar_split_gap" => (s.bar_split_gap - 2) as f32 / 30.0,
        "bar_border" => (s.bar_border + 1) as f32 / 5.0,
        "bar_notch_alpha" => if s.bar_notch_alpha == 0.0 { 0.0 } else { (s.bar_notch_alpha - 0.2) / 0.8 },
        "window_alpha" => if s.window_alpha == 0.0 { 0.0 } else { (s.window_alpha - 0.2) / 0.8 },
        "popup_alpha" => if s.popup_alpha == 0.0 { 0.0 } else { (s.popup_alpha - 0.2) / 0.8 },
        "bar_alpha" => if s.bar_alpha == 0.0 { 0.0 } else { (s.bar_alpha - 0.2) / 0.8 },
        "widget_alpha" => if s.widget_alpha == 0.0 { 0.0 } else { (s.widget_alpha - 0.2) / 0.8 },
        "mouse_speed" => (s.mouse_speed + 1.0) / 2.0,
        "touchpad_speed" => (s.touchpad_speed + 1.0) / 2.0,
        "lift" => s.lift,
        "inner" => s.inner,
        "dim" => s.dim,
        "anim_speed" => s.anim_speed,
        "float_w" => s.float_w,
        "float_h" => s.float_h,
        "lock_after" => s.lock_after as f32,
        "blur_strength" => s.blur_strength as f32,
        "night_temp" => s.night_temp as f32,
        "screen_off_after" => s.screen_off_after as f32,
        "notif_timeout" => s.notif_timeout as f32,
        "island_alpha" => s.island_alpha,
        "island_radius" => s.island_radius as f32,
        "island_shadow" => s.island_shadow as f32,
        "island_speed" => s.island_speed,
        "task_width" => s.task_width as f32,
        "wall_pixel" => s.wall_pixel as f32,
        "wall_dim" => s.wall_dim,
        "wall_hand" => s.wall_hand as f32,
        "wall_card" => s.wall_card,
        "wall_deck_dim" => s.wall_deck_dim,
        "wall_slide" => s.wall_slide as f32,
        "wall_radius" => (s.wall_radius + 1) as f32 / 25.0,
        "wall_card_alpha" => (s.wall_card_alpha - 0.5) / 0.5,
        "wall_shadow" => s.wall_shadow as f32 / 100.0,
        "greet_dim" => s.greet_dim,
        "greet_off" => s.greet_off as f32,
        "curtain_cell" => s.curtain_cell as f32,
        // a whole-number setting that is a schema row (schema.rs)
        other => crate::schema::get_int(s, other).map(|n| n as f32).unwrap_or(0.0),
    }
}

/// kitty снова в цветах палитры: наш neri.conf рядом и одна строка include в конце kitty.conf (как у
/// установщика); остальной kitty.conf — человека
pub fn kitty_attach() {
    let dir = config::config_dir().join("kitty");
    crate::config::mkdirs(&dir);
    let _ = config::write_state(&dir.join("neri.conf"), include_str!("../../config/kitty/neri.conf"), "kitty's neri.conf");
    let conf = dir.join("kitty.conf");
    let t = std::fs::read_to_string(&conf).unwrap_or_default();
    if !t.lines().any(|l| l.trim() == "include neri.conf") {
        let sep = if t.is_empty() || t.ends_with('\n') { "" } else { "\n" };
        let text = format!("{t}{sep}\n# NERI: settings → color → apps → kitty off takes this line out\ninclude neri.conf\n");
        // ссылка (stow, Home Manager) остаётся ссылкой: пишем сквозь неё, а не подменяем файлом
        let r = if conf.is_symlink() { std::fs::write(&conf, text).map_err(|e| e.to_string()) } else { config::write_state(&conf, &text, "kitty.conf (the include line)") };
        if let Err(e) = r {
            eprintln!("neri: kitty.conf was not changed, so kitty keeps its own colours: {e}");
        }
    }
}

/// the settings JSON with the values a journal entry replaced put back. A key that a LATER change touched (its value is no longer the one the
/// entry set) is not overwritten: the undo refuses and names those keys, so an old undo never wipes out something newer
pub(crate) fn undo_json(current: &str, undo: &serde_json::Value, by_shell: bool) -> Result<String, Vec<String>> {
    let Ok(serde_json::Value::Object(mut cur)) = serde_json::from_str::<serde_json::Value>(current) else { return Err(vec!["settings".into()]) };
    let Some(changes) = undo.get("changes").and_then(|c| c.as_array()) else { return Err(vec!["entry".into()]) };
    let known: std::collections::HashSet<String> = match serde_json::to_value(Settings::default()) {
        Ok(serde_json::Value::Object(o)) => o.keys().cloned().collect(),
        _ => return Err(vec!["settings".into()]),
    };
    let mut clash: Vec<String> = vec![];
    for c in changes {
        let Some(key) = c.get("key").and_then(|k| k.as_str()) else { continue };
        // the journal is a file: an entry may only touch a real setting, and the ones that run commands or decide what is installed only when the
        // shell itself wrote the entry as a settings change
        let sensitive = key == "customBinds" || key == "binds" || key.starts_with("update");
        if !known.contains(key) || (sensitive && !by_shell) {
            clash.push(format!("{key} ({})", crate::tf!("не настройка или не из журнала шелла", "not a setting, or not written by the shell", "não é uma configuração, ou não foi escrita pelo shell")));
            continue;
        }
        let now = c.get("now").cloned().unwrap_or(serde_json::Value::Null);
        let have = cur.get(key).cloned().unwrap_or(serde_json::Value::Null);
        // a value that was cut for the journal (a long list) cannot be compared: such an entry is not undone from here
        if now.as_str().is_some_and(|s| s.ends_with('…')) || have != now {
            clash.push(key.to_string());
        }
    }
    if !clash.is_empty() {
        return Err(clash);
    }
    for c in changes {
        let Some(key) = c.get("key").and_then(|k| k.as_str()) else { continue };
        match c.get("was") {
            Some(serde_json::Value::Null) | None => {
                cur.remove(key);
            }
            Some(v) => {
                cur.insert(key.to_string(), v.clone());
            }
        }
    }
    Ok(serde_json::to_string(&serde_json::Value::Object(cur)).unwrap_or_default())
}

impl App {
    /// `neri undo N` (and `neri undo` for the newest): put back what a journal entry changed; says what happened
    pub fn journal_undo(&mut self, id: Option<u64>) {
        self.save_settings_if_changed();
        let j = crate::txlog::default();
        let Some(e) = id.map_or_else(|| j.newest_undoable(), |n| j.get(n)) else {
            self.toast_note("отменять нечего", "в журнале нет изменения, которое можно вернуть (neri history)");
            return;
        };
        if e.state != crate::txlog::State::Done || e.class == crate::txlog::Class::Never {
            self.toast_note("не отменить", &crate::tf!("«{}»: это уже отменено или не отменяется", "\"{}\": already undone, or it cannot be undone", "\"{}\": já desfeito ou não pode ser desfeito", e.what));
            return;
        }
        if e.undo.get("kind").and_then(|k| k.as_str()) != Some("settings") {
            self.toast_note("не отменить", &crate::tf!("«{}»: этот вид изменений пока не отменяется отсюда", "\"{}\": this kind of change cannot be undone from here yet", "\"{}\": esse tipo de mudança ainda não pode ser desfeito daqui", e.what));
            return;
        }
        match undo_json(&self.st.set.to_json(), &e.undo, e.actor == "settings") {
            Ok(text) => {
                let Ok(mut s) = serde_json::from_str::<Settings>(&text) else { return };
                s.sanitize();
                self.st.set = s;
                self.set_undoing = true;
                self.settings_changed();
                if let Err(err) = j.mark_undone(e.id) {
                    eprintln!("neri: could not mark the journal entry undone: {err}");
                }
                self.toast_note("изменение отменено", &crate::tf!("вернулось: {}", "back as it was: {}", "voltou como era: {}", e.what));
            }
            Err(keys) => {
                let body = crate::tf!("с тех пор менялось другое значение: {}", "something newer changed: {}", "algo mais novo mudou: {}", keys.join(", "));
                self.toast_note("не отменить", &body);
            }
        }
        self.dirty(&SKind::Modal);
    }
}

/// the journal entry for a settings change: the words (areas, then up to three setting names) and the values before and after of every key that
/// changed (at most twelve keys; a long value is cut), so the change can be read back and undone later. None when nothing differs
pub(crate) fn settings_entry(prev: &str, new: &str) -> Option<(String, serde_json::Value)> {
    let (Ok(serde_json::Value::Object(a)), Ok(serde_json::Value::Object(b))) = (serde_json::from_str::<serde_json::Value>(prev), serde_json::from_str::<serde_json::Value>(new)) else { return None };
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let cut = |v: Option<&serde_json::Value>| -> serde_json::Value {
        match v {
            Some(v) if v.to_string().len() > 200 => serde_json::Value::String(format!("{}…", v.to_string().chars().take(200).collect::<String>())),
            Some(v) => v.clone(),
            None => serde_json::Value::Null,
        }
    };
    let changes: Vec<serde_json::Value> = keys.iter().filter(|k| a.get(**k) != b.get(**k)).take(12).map(|k| serde_json::json!({"key": k, "was": cut(a.get(*k)), "now": cut(b.get(*k))})).collect();
    if changes.is_empty() {
        return None;
    }
    let names: Vec<&str> = changes.iter().filter_map(|c| c["key"].as_str()).take(3).collect();
    let areas: Vec<&str> = undo_what(new, prev).iter().map(|w| crate::i18n::tr(w)).collect();
    let generic = areas.iter().all(|a| *a == crate::i18n::tr("настройки"));
    let what = if generic { format!("changed {}", names.join(", ")) } else { format!("changed {} ({})", names.join(", "), areas.join(", ")) };
    Some((what, serde_json::json!({"kind": "settings", "changes": changes})))
}

/// что отличается между двумя снимками настроек — словами для карточки «отменено» (Y6); не больше трёх, без повторов
pub(crate) fn undo_what(a: &str, b: &str) -> Vec<&'static str> {
    let (Ok(serde_json::Value::Object(a)), Ok(serde_json::Value::Object(b))) = (serde_json::from_str::<serde_json::Value>(a), serde_json::from_str::<serde_json::Value>(b)) else { return vec!["настройки"] };
    let mut out: Vec<&'static str> = vec![];
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for k in keys {
        if a.get(k) == b.get(k) {
            continue;
        }
        let w = if k.starts_with("widget") {
            "виджеты"
        } else if k.starts_with("dock") {
            "док"
        } else if k.starts_with("wall") {
            "обои"
        } else if k.starts_with("bar") {
            "бар"
        } else if k.starts_with("notif") {
            "уведомления"
        } else if k.starts_with("night") {
            "ночной свет"
        } else if k.starts_with("accent") || k.starts_with("palette") || k.starts_with("theme") {
            "цвета"
        } else {
            "настройки"
        };
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out.sort_by_key(|w| *w == "настройки");
    out.truncate(3);
    if out.is_empty() {
        out.push("настройки");
    }
    out
}

#[cfg(test)]
mod undo_tests {

    #[test]
    fn an_old_undo_puts_values_back_but_never_over_something_newer() {
        let entry = serde_json::json!({"kind": "settings", "changes": [{"key": "glass", "was": 0.3, "now": 0.5}, {"key": "dock", "was": true, "now": false}]});
        let now = r#"{"glass":0.5,"dock":false,"clock12":true}"#;
        let back = super::undo_json(now, &entry, true).expect("both values are still the ones the entry set");
        let v: serde_json::Value = serde_json::from_str(&back).unwrap();
        assert_eq!(v["glass"], 0.3);
        assert_eq!(v["dock"], true);
        assert_eq!(v["clock12"], true, "what the entry did not touch stays");
        // a later change moved glass again: undoing the old entry would wipe it out, so it refuses and names the key
        let newer = r#"{"glass":0.8,"dock":false,"clock12":true}"#;
        assert_eq!(super::undo_json(newer, &entry, true).unwrap_err(), vec!["glass".to_string()]);
        assert!(super::undo_json("not json", &entry, true).is_err());
        let cut = serde_json::json!({"kind": "settings", "changes": [{"key": "widgets", "was": "[1…", "now": "[2…"}]});
        assert!(super::undo_json(r#"{"widgets":[2]}"#, &cut, true).is_err(), "a value cut for the journal cannot be compared, so it is not undone from here");
    }


    #[test]
    fn an_undo_entry_cannot_touch_what_is_not_a_setting_or_a_sensitive_key_it_did_not_write() {
        let bogus = serde_json::json!({"kind": "settings", "changes": [{"key": "evil", "was": 1, "now": null}]});
        assert!(super::undo_json("{}", &bogus, true).is_err(), "an unknown key is refused");
        let binds = serde_json::json!({"kind": "settings", "changes": [{"key": "customBinds", "was": [], "now": []}]});
        assert!(super::undo_json(r#"{"customBinds":[]}"#, &binds, false).is_err(), "a journal line from elsewhere cannot change binds");
        assert!(super::undo_json(r#"{"customBinds":[]}"#, &binds, true).is_ok());
        let upd = serde_json::json!({"kind": "settings", "changes": [{"key": "updateRepo", "was": "x", "now": "y"}]});
        assert!(super::undo_json(r#"{"updateRepo":"y"}"#, &upd, false).is_err());
    }

    #[test]
    fn a_settings_change_becomes_a_journal_entry_with_the_values_before_and_after() {
        let a = r#"{"glass":0.3,"clock12":true,"dock":true}"#;
        let b = r#"{"glass":0.5,"clock12":true,"dock":true}"#;
        let (what, undo) = super::settings_entry(a, b).expect("a change");
        assert!(what.contains("glass"), "{what}");
        assert_eq!(undo["kind"], "settings");
        assert_eq!(undo["changes"][0]["key"], "glass");
        assert_eq!(undo["changes"][0]["was"], 0.3);
        assert_eq!(undo["changes"][0]["now"], 0.5);
        assert_eq!(undo["changes"].as_array().unwrap().len(), 1, "only what changed");
        assert!(super::settings_entry(a, a).is_none(), "nothing differs: nothing is written");
        assert!(super::settings_entry("not json", a).is_none(), "an unreadable state is not an entry");
    }

    #[test]
    fn the_undo_card_names_what_came_back() {
        assert_eq!(super::undo_what(r#"{"widgets":[1],"dockPins":["a"],"x":1}"#, r#"{"widgets":[2],"dockPins":["a"],"x":2}"#), ["виджеты", "настройки"]);
        assert_eq!(super::undo_what(r#"{"wallpaper":"a"}"#, r#"{"wallpaper":"b"}"#), ["обои"]);
        assert_eq!(super::undo_what("{", "{}"), ["настройки"]);
    }
}
