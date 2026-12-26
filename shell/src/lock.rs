// Экран блокировки (ext-session-lock): лицо экрана входа (neri_px::face: обои под вуалью, часы,
// дата), поле пароля. Ошибка — поле вздрагивает ступенями. Остальные
// мониторы — только часы.

use crate::app::{App, State};
use crate::font::PX;
use crate::gfx::BoxStyle;
use std::time::Instant;
use crate::app::*;
use crate::gfx::{Canvas, R};
use crate::ui::{Act, Cur, Ui};

use smithay_client_toolkit::{
    seat::keyboard::{KeyEvent, Keysym},
    shm::slot::SlotPool,
};
use wayland_client::protocol::wl_shm;


thread_local! {
    /// Caps Lock, Num Lock and Shift as the keyboard reports them (wayland.rs): shown beside the field
    static KEYS: std::cell::Cell<(bool, bool, bool)> = const { std::cell::Cell::new((false, false, false)) };
}

/// the modifier state from the keyboard; true when it changed (the lock screen is drawn again)
pub fn set_mods(caps: bool, num: bool, shift: bool) -> bool {
    KEYS.with(|k| k.replace((caps, num, shift))) != (caps, num, shift)
}

/// (opacity, dy) of the clock and of the card at this moment of the lock screen's life: the reveal after locking and the fade-out after a right
/// password; `ui.anim` is set while either runs. Other looks, or motion off: (1.0, 0) for both
fn lock_fx(ui: &mut Ui, st: &State) -> ((f32, i32), (f32, i32), f32) {
    use neri_px::motion::{ease_out_cubic, progress, Group, Reveal};
    const STILL: ((f32, i32), (f32, i32), f32) = ((1.0, 0), (1.0, 0), 1.0);
    if !crate::orbitkit::on(st) || !st.set.anim() {
        return STILL;
    }
    let g = Group::Window;
    let m = crate::orbitkit::motion(st, "windows", g);
    let age = st
        .locked_at
        .map_or(f32::MAX, |t| t.elapsed().as_secs_f32() * 1000.0);
    let part = |step: usize| -> (f32, i32) {
        let el = (age - m.stagger(step, g)).max(0.0);
        let f = m.reveal(Reveal::Pop, el, m.normal(g), true, 0.0);
        // the card is set down from a little below, as a widget is
        (f.alpha, (-f.dy).round() as i32)
    };
    let (mut a, mut b) = (part(0), part(3));
    if age < m.normal(g) + m.stagger(3, g) {
        ui.anim = true;
    }
    // the veil and the scan lines go with them, so that the last frame is the bare wallpaper the desktop shows under it
    let mut veil = 1.0;
    if let Some(t) = st.lock_leave {
        let out = 1.0 - ease_out_cubic(progress(t.elapsed().as_secs_f32() * 1000.0, m.normal(g)));
        a.0 *= out;
        b.0 *= out;
        veil = out;
        ui.anim = true;
    }
    (a, b, veil)
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32, main: bool) {
    let t = ui.t;
    // то же лицо, что у экрана входа (neri-greet): обои под вуалью, часы, дата, 闇
    // the Orbit look: the clock comes up first and the card a little after (the list stagger of the motion module); the right password fades
    // them out and the veil with them over the normal token: the last frame is the bare wallpaper, which is what the desktop shows the moment
    // the screen opens (the compositor shows only the lock surface until then), and the bar, dock and widgets then fade in over it
    let (clock_fx, card_fx, veil_k) = lock_fx(ui, st);
    let v = neri_px::face::veil(&ui.t, None);
    neri_px::face::backdrop_k(ui, st.wall.as_deref(), w, h, v, false, veil_k);
    ui.cv.opacity = clock_fx.0;
    ui.cv.oy = clock_fx.1;
    let dy = neri_px::face::clock(ui, w, h) - 30;
    neri_px::face::kanji_frame(ui, w, h, st.set.anim().then_some(st.jelly));
    if !main {
        return;
    }
    ui.cv.opacity = card_fx.0;
    ui.cv.oy = card_fx.1;
    // поле пароля
    let fw = 380;
    let mut fx = (w - fw) / 2;
    if let Some(s) = st.lock_shake {
        // the shared wrong-password shake of the motion module (304 ms); the old looks keep their own steps
        let ms = s.elapsed().as_secs_f32() * 1000.0;
        if crate::orbitkit::on(st) {
            if ms < neri_px::motion::shake_total_ms() {
                fx += neri_px::motion::shake_dx(ms).round() as i32;
                ui.anim = true;
            }
        } else {
            let e = ms as i32;
            if e < 420 {
                fx += [8, -8, 6, -6, 4, -4, 0][(e / 60) as usize % 7];
                ui.anim = true;
            }
        }
    }
    // the Orbit card has a header row: the field stands lower so the card starts below the date
    let orb = crate::orbitkit::on(st);
    let fy = dy + if orb { 100 } else { 70 };
    let user = std::env::var("USER").unwrap_or_default();
    let fr = R::new(fx, fy, fw, 36);
    if orb {
        // the Orbit lock is the login screen's design: avatar disc, round glass field, send arrow, key chips (orbit_lock_field)
    } else {
        ui.cv.icon("lock", fx, fy - 26, 2, t.red);
        ui.text_in(PX, R::new(fx + 22, fy - 30, fw - 22, 20), &user, t.text);
        // what a person needs to know before typing: Caps Lock, Shift held, Num Lock, the layout; right end of the name row
        // the keyboard layout, quiet, at the right end of the name row
        if st.niri.kb_names.len() > 1 {
            let l = st.niri.kb_short();
            let lw = ui.w(PX, &l);
            ui.text(PX, fx + fw - lw, fy - 30, &l, t.text_dim);
        }
        ui.cv.pxbox(R::new(fr.x - 6, fr.y - 6, fr.w + 12, fr.h + 12), &BoxStyle::new(t.glass_panel(), t.border).shadow(4));
    }
    let (caps, num, shift) = KEYS.with(|k| k.get());
    if orb {
        orbit_lock_field(ui, st, fx, fy, fw + 40, &user, (caps, num, shift));
    } else {
    ui.field(fr, &st.lock_field, "пароль", true, true, Act::LockField);
    // key states inside the field, at its right end (as on a phone or a Mac): Caps Lock arrow, outlined Shift arrow only while held, "123" for Num Lock;
    // a plate in the field's colour keeps a long password from running under them
    {
        let cell = 2;
        let gw = 7 * cell;
        let mut items: Vec<(i32, Option<bool>, &str, crate::gfx::C)> = vec![];
        if num {
            items.push((ui.w(PX, "123"), None, "123", t.text_faint));
        }
        if shift {
            items.push((gw, Some(false), "", t.text));
        }
        if caps {
            items.push((gw, Some(true), "", t.warn));
        }
        let total: i32 = items.iter().map(|i| i.0 + 10).sum();
        if total > 0 {
            ui.cv.fill(R::new(fr.right() - total - 8, fr.y + 3, total + 5, fr.h - 6), t.code_bg);
            let mut x = fr.right() - 8;
            for (w0, glyph, text, col) in items {
                x -= w0;
                match glyph {
                    Some(c) => key_glyph(&mut ui.cv, c, x, fr.y + (fr.h - 8 * cell) / 2, cell, col),
                    None => {
                        ui.text(PX, x, fr.y + (fr.h - 18) / 2, text, col);
                    }
                }
                x -= 10;
            }
        }
    }
    }
    let waiting = st.lock_wait.and_then(|t| t.checked_duration_since(std::time::Instant::now()));
    let status = if !st.lock_status.is_empty() {
        st.lock_status.clone()
    } else if let Some(left) = waiting {
        ui.anim = true;
        crate::tf!("неверно ×{}: подождите {} с", "wrong ×{}: wait {} s", "incorreta ×{}: aguarde {} s", st.lock_fails, left.as_secs() + 1)
    } else if st.lock_fails > 0 {
        crate::tf!("неверно ×{}", "wrong ×{}", "incorreta ×{}", st.lock_fails)
    } else if caps {
        // Caps Lock is the usual reason for a wrong password: say it in words before the first try
        crate::tf!("включён Caps Lock", "Caps Lock is on", "Caps Lock ativado")
    } else {
        "enter — войти".to_string()
    };
    let sc = if caps && st.lock_status.is_empty() && st.lock_fails == 0 && waiting.is_none() { t.warn } else if (st.lock_fails > 0 && st.lock_status.is_empty()) || (!st.lock_status.is_empty() && st.lock_status != "проверяю…") { t.ember } else { t.text_faint };
    // a message of two lines (the reason, then what to do: pam.rs) takes two rows
    for (i, line) in status.lines().enumerate() {
        ui.text_center(PX, R::new(fx - 40, fy + if orb { 62 } else { 48 } + 20 * i as i32, fw + 80, 20), line, sc);
    }
    // a low battery: a person who walks away should know the laptop may die under the lock
    if let Some(b) = st.sys.bat.filter(|b| b.pct <= 15 && !b.charging && !b.plugged) {
        let s = crate::tf!("батарея {}%: подключите питание", "battery {}%: plug in the charger", "bateria {}%: conecte o carregador", b.pct);
        ui.text_center(PX, R::new(0, h - 40, w, 20), &s, t.ember);
    }
    ui.zone(R::new(0, 0, w, h), Act::Block, Cur::Default);
    if !orb {
        ui.zone(fr, Act::LockField, Cur::Text);
    }
}

/// the Orbit lock: the login screen's design (neri-greet) on the lock's own data. Who is locked in above (avatar disc with the initial, the
/// name, the layout chip), a round glass field with a lock inside, round dots for the password, key chips (CAPS, SHIFT, 123) and the round arrow
/// that sends it. `fx` is the left edge of the 380 px column; the field is 420 wide, 20 px wider on each side
fn orbit_lock_field(ui: &mut Ui, st: &State, fx: i32, fy: i32, fw: i32, user: &str, keys: (bool, bool, bool)) {
    use neri_px::orbit;
    let t = ui.t;
    let (caps, num, shift) = keys;
    let fx = fx - 20;
    let accent = t.red;
    let bad = st.lock_fails > 0 || !st.lock_status.is_empty() && st.lock_status != "проверяю…";
    let row = R::new(fx, fy - 50, fw, 36);
    let av = R::new(row.x + 2, row.y + 2, 32, 32);
    orbit::pill(ui, av, accent.alpha(0.20), accent.alpha(0.55));
    let initial: String = user.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "?".into());
    ui.text_center(neri_px::font::px(15), av, &initial, orbit::tok_of(&t, 0).accent_ink);
    let chip = if st.niri.kb_names.len() > 1 { Some(st.niri.kb_short()) } else { None };
    let cw = chip.as_ref().map_or(0, |c| ui.w(neri_px::font::px(11), c) + 18);
    ui.text_in(neri_px::font::px(15), R::new(av.right() + 10, row.y, fw - 60 - cw, row.h), user, t.text_hi);
    if let Some(c) = chip {
        let cr = R::new(row.right() - cw, row.y + 7, cw, 22);
        orbit::pill(ui, cr, t.text_faint.alpha(0.12), t.border);
        ui.text_center(neri_px::font::px(11), cr, &c, t.text_dim);
    }
    let fr = R::new(fx, fy, fw, 50);
    let ring = if bad { t.ember } else { accent };
    ui.cv.rounded(R::new(fr.x - 4, fr.y - 4, fr.w + 8, fr.h + 8), fr.h / 2 + 4, ring.alpha(0.18));
    orbit::pill(ui, fr, t.code_bg.alpha(0.82), ring);
    orbit::glyph(ui, "lock", R::new(fr.x + 12, fr.y + 9, 32, 32), 20, ring);
    let send = R::new(fr.right() - 44, fr.y + 7, 36, 36);
    let mut right = send.x - 8;
    let mut chips: Vec<(String, neri_px::gfx::C)> = vec![];
    if caps {
        chips.push(("CAPS".into(), t.warn));
    }
    if shift {
        chips.push(("SHIFT".into(), t.text));
    }
    if num {
        chips.push(("123".into(), t.text_dim));
    }
    for (label, c) in chips {
        let bw = ui.w(neri_px::font::px(11), &label) + 14;
        let b = R::new(right - bw, fr.y + (fr.h - 20) / 2, bw, 20);
        orbit::pill(ui, b, c.alpha(0.20), c.alpha(0.7));
        ui.text_center(neri_px::font::px(11), b, &label, c);
        right -= bw + 6;
    }
    let n = st.lock_field.text.chars().count() as i32;
    // the eye: look at what is typed (a mistake in a long password is found by looking, not by trying)
    if n > 0 {
        let eye = R::new(right - 28, fr.y + (fr.h - 28) / 2, 28, 28);
        if ui.hover(eye) || st.lock_peek {
            orbit::pill(ui, eye, t.text_faint.alpha(0.16), t.border);
        }
        orbit::glyph(ui, "eye", eye, 16, if st.lock_peek { accent } else { t.text_dim });
        ui.zone(eye, Act::LockPeek, Cur::Pointer);
        right -= 34;
    }
    let inner = R::new(fr.x + 50, fr.y, (right - fr.x - 56).max(40), fr.h);
    if n > 0 && !st.lock_peek {
        let step = 15;
        let visible = (inner.w / step).max(1);
        let from = (n - visible).max(0);
        ui.cv.push_clip(inner);
        for i in from..n {
            ui.cv.rounded(R::new(inner.x + (i - from) * step + 2, fr.y + fr.h / 2 - 4, 9, 9), 4, t.text_hi);
        }
        if ui.blink {
            ui.cv.fill(R::new(inner.x + (n - from) * step + 2, fr.y + fr.h / 2 - 9, 2, 18), ring);
        }
        ui.cv.pop_clip();
    } else {
        ui.field_text(inner, &st.lock_field, "пароль", true, !st.lock_peek, Some((t.text_faint, ring)));
    }
    ui.zone(R::new(fr.x, fr.y, send.x - fr.x, fr.h), Act::LockField, Cur::Text);
    let ready = n > 0 && st.lock_status != "проверяю…";
    orbit::pill(ui, send, if ready { accent } else { t.text_faint.alpha(0.18) }, if ready { accent } else { t.border });
    orbit::glyph(ui, "right", send, 16, if ready { t.bg } else { t.text_faint });
    if ready {
        ui.zone(send, Act::LockSubmit, Cur::Pointer);
    }
}


/// a key-state glyph in cells of `c` px (7 wide, 8 tall): the Caps Lock arrow over its bar, the outlined Shift arrow
fn key_glyph(cv: &mut crate::gfx::Canvas, caps: bool, x: i32, y: i32, c: i32, col: crate::gfx::C) {
    const CAPS: [&str; 8] = ["...#...", "..###..", ".#####.", "..###..", "..###..", "..###..", ".......", "..###.."];
    const SHIFT: [&str; 8] = ["...#...", "..#.#..", ".#...#.", "##...##", ".#...#.", ".#...#.", ".#####.", "......."];
    for (j, row) in (if caps { CAPS } else { SHIFT }).iter().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                cv.fill(R::new(x + i as i32 * c, y + j as i32 * c, c, c), col);
            }
        }
    }
}

/// K-18 (C-06): seconds the lock refuses a new attempt after `fails` wrong passwords in a row: none for the first two (a typo), then 1, 2, 4, 8
/// and at most 10, so guessing at the keyboard is slow while a person who fumbles waits a moment
pub fn lock_delay(fails: u32) -> u64 {
    match fails {
        0..=2 => 0,
        n => (1u64 << (n - 3).min(4)).min(10),
    }
}

/// метка «экран заперт» для других программ сеанса: neri-agents не подключает под ней чужие флешки.
/// Внутри — сокет niri (в нём pid niri): по нему шелл после перезапуска узнаёт свой же замок
pub fn flag(on: bool) {
    let Some(d) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
    let p = std::path::PathBuf::from(d).join("neri-locked");
    if on {
        // K-05: без метки перезапуск шелла под замком не запрёт снова, а niri держит сеанс запертым: отпереть нечем. Тихо терять её нельзя
        if let Err(e) = std::fs::write(&p, std::env::var("NIRI_SOCKET").unwrap_or_default()) {
            eprintln!("neri: the lock marker could not be written ({}): if the shell restarts while the screen is locked it cannot lock again: {e}", p.display());
        }
    } else if let Err(e) = std::fs::remove_file(&p) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("neri: the lock marker could not be removed ({}): the next start may lock the screen again: {e}", p.display());
        }
    }
}

/// шелл перезапустился (обновление, msg restart) или упал, пока экран был заперт: niri держит сеанс
/// запертым, но поверхностей замка больше нет, и отпереть нечем. Метка того же niri — запереть снова
pub fn was_locked() -> bool {
    let Some(d) = std::env::var_os("XDG_RUNTIME_DIR") else { return false };
    let Ok(s) = std::fs::read_to_string(std::path::PathBuf::from(d).join("neri-locked")) else { return false };
    // пустая — от шелла до 3.0: тогда верим ей (обновление под замком тоже должно запереть снова)
    s.is_empty() || s == std::env::var("NIRI_SOCKET").unwrap_or_default()
}

impl App {
    /// send the typed password to PAM (Enter, or the round arrow of the Orbit field)
    pub fn lock_submit(&mut self) {
        if self.st.lock_status == "проверяю…" {
            return;
        }
        let mut pass = self.st.lock_field.text.clone();
        if pass.is_empty() {
            return;
        }
        // too many wrong passwords in a row: not yet (the field keeps what was typed; the line below the field counts down)
        if self.st.lock_wait.is_some_and(|t| Instant::now() < t) {
            for l in self.lock_surfs.iter_mut() {
                l.dirty = true;
            }
            return;
        }
        self.st.lock_peek = false;
        self.st.lock_status = "проверяю…".into();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let v = crate::pam::check(&pass);
            neri_px::ui::wipe(&mut pass);
            let _ = tx.send(crate::app::Msg::Pam(v));
        });
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
    }

    pub fn lock_key(&mut self, e: &KeyEvent) {
        if self.st.lock_status == "проверяю…" || self.st.lock_leave.is_some() {
            return;
        }
        // a message about a broken check (pam.rs) stays until the next key
        self.st.lock_status.clear();
        match e.keysym {
            Keysym::Return | Keysym::KP_Enter => self.lock_submit(),
            Keysym::Escape => self.st.lock_field.clear(),
            // the eye from the keyboard: Ctrl+Space shows or hides what is typed (the same as clicking it)
            Keysym::space if self.mods.ctrl => {
                self.st.lock_peek = peek_next(self.st.lock_peek, self.st.lock_field.text.is_empty());
            }
            _ => {
                let mods = self.mods;
                self.st.lock_field.secret = true;
                App::edit_field(&mut self.st.lock_field, e, &mods);
            }
        }
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
    }

    pub fn on_pam(&mut self, v: crate::pam::Verdict) {
        self.st.lock_status.clear();
        if let crate::pam::Verdict::Broken(why) = &v {
            // the check could not run: the screen stays locked, says why, and the attempt is not counted as a wrong password (no delay, no shake);
            // the text stays until the next key
            self.st.lock_status = why.clone();
            for l in self.lock_surfs.iter_mut() {
                l.dirty = true;
            }
            return;
        }
        if v == crate::pam::Verdict::Ok {
            self.st.lock_fails = 0;
            self.st.lock_wait = None;
            // the Orbit look: the clock, the card and the veil fade out over the normal token, then the screen opens (a screen that cannot
            // fade, or motion off, opens at once)
            if self.lock_leave_ms() > 0.0 && self.st.locked {
                self.st.lock_leave = Some(Instant::now());
                for l in self.lock_surfs.iter_mut() {
                    l.dirty = true;
                }
                return;
            }
            self.finish_unlock();
        } else {
            self.st.lock_fails += 1;
            let d = lock_delay(self.st.lock_fails);
            self.st.lock_wait = (d > 0).then(|| Instant::now() + std::time::Duration::from_secs(d));
            self.st.lock_field.wipe();
            self.st.lock_peek = false;
            self.st.lock_shake = Some(Instant::now());
            for l in self.lock_surfs.iter_mut() {
                l.dirty = true;
            }
        }
    }
}

impl App {
    // ── блокировка ──────────────────────────────────────────────────────────
    pub fn lock_now(&mut self) {
        if self.lock.is_some() || self.st.locked {
            return;
        }
        self.close_all();
        // экран заблокирован — запись на нём не должна идти дальше (пароль, письма поверх блокировки)
        crate::recording::stop();
        self.st.locked = true;
        self.st.locked_at = Some(std::time::Instant::now());
        flag(true);
        // первый кадр — на копии обоев, полная догонит
        self.wall_need();
        self.st.lock_field.wipe();
        self.st.lock_peek = false;
        self.st.lock_status.clear();
        self.st.lock_leave = None;
        match self.lock_state.lock(&self.qh) {
            Ok(l) => {
                self.lock = Some(l);
                self.sync_lock_surfs();
            }
            Err(e) => {
                self.st.locked = false;
                flag(false);
                // K-02: нельзя молча остаться открытым — человек уходит, думая, что экран заперт
                eprintln!("neri: the screen could not be locked: {e}");
                self.toast_alert("не удалось запереть экран", "компоситор не умеет запирать сеанс. Экран остаётся открытым: не оставляйте компьютер без присмотра");
            }
        }
    }

    /// экран блокировки на каждом мониторе, и на подключённом уже под блокировкой. Номера
    /// поверхностей — индексы в lock_surfs, поэтому ушедшие мониторы не вынимаются до разблокировки
    pub(crate) fn sync_lock_surfs(&mut self) {
        let Some(l) = self.lock.as_ref() else { return };
        for o in self.outputs.outputs().collect::<Vec<_>>() {
            if self.lock_surfs.iter().any(|ls| ls.wl == o) || self.lock_surfs.len() >= 64 {
                continue;
            }
            let name = self.outputs.info(&o).and_then(|i| i.name.clone()).unwrap_or_default();
            let surface = self.compositor.create_surface(&self.qh);
            let sid = LOCK_BASE + self.lock_surfs.len() as u32;
            let frac = self.frac_mgr.as_ref().map(|m| m.get_fractional_scale(&surface, &self.qh, sid));
            let vp = self.viewporter.as_ref().map(|v| v.get_viewport(&surface, &self.qh, ()));
            let ls = l.create_lock_surface(surface, &o, &self.qh);
            self.lock_surfs.push(LockSurf { s: ls, wl: o, output: name, w: 0, h: 0, pool: None, zones: vec![], dirty: false, scale: 1.0, frac, vp });
        }
    }
    /// how long the lock screen fades out (clock, card, veil) when the right password is typed (0: it does not)
    pub(crate) fn lock_leave_ms(&self) -> f32 {
        if crate::orbitkit::on(&self.st) {
            crate::orbitkit::motion(&self.st, "windows", neri_px::motion::Group::Window)
                .normal(neri_px::motion::Group::Window)
        } else {
            0.0
        }
    }

    /// the fade-out is over (or there was none): open the screen and bring the desktop back
    pub(crate) fn finish_unlock(&mut self) {
        // the wallpaper under the lock is already the desktop's: only the bar, dock and widgets fade in (render.rs)
        self.st.intro_wall = self.st.lock_leave.is_some();
        self.st.lock_leave = None;
        self.st.intro_at = Some(Instant::now());
        self.unlock();
        self.sync_widgets();
        self.sync_titles();
        self.sync_dock();
        if let Some(q) = self.quip_for(crate::personality::Event::Unlocked) {
            self.toast_note("Neri", &q);
        }
    }

    /// the tick's guard: a fade-out whose frames never came (a monitor that is off) must not keep the screen locked after a right password
    pub(crate) fn lock_leave_tick(&mut self) {
        if let Some(t) = self.st.lock_leave {
            if t.elapsed().as_secs_f32() * 1000.0 >= self.lock_leave_ms() + 150.0 {
                self.finish_unlock();
            }
        }
    }

    pub fn unlock(&mut self) {
        if let Some(l) = self.lock.take() {
            l.unlock();
        }
        self.drop_lock_surfs();
        self.st.locked = false;
        crate::lock::flag(false);
        self.st.lock_field.wipe();
        self.st.lock_peek = false;
        let _ = self.conn.roundtrip();
        self.dirty_all();
    }

    /// поверхности блокировки — со своими масштабом и viewport
    pub(crate) fn drop_lock_surfs(&mut self) {
        for l in self.lock_surfs.drain(..) {
            if let Some(f) = l.frac {
                f.destroy();
            }
            if let Some(v) = l.vp {
                v.destroy();
            }
        }
    }

    pub(crate) fn draw_lock(&mut self, i: usize) {
        // the password box goes on the focused output; when that output has no live lock surface (unplugged), on the first live one,
        // so exactly one surface takes the typing and the screen never shows none
        let focus = self.focus_out();
        let live: Vec<bool> = self.lock_surfs.iter().map(|l| self.outputs.outputs().any(|o| o == l.wl)).collect();
        let names: Vec<&str> = self.lock_surfs.iter().map(|l| l.output.as_str()).collect();
        let main = lock_main(&names, &live, &focus, i);
        let ls = &mut self.lock_surfs[i];
        ls.dirty = false;
        let (w, h) = (ls.w, ls.h);
        if w <= 0 || h <= 0 {
            return;
        }
        let dev = if ls.vp.is_none() || ls.scale < 1.0 { 1.0 } else { ls.scale as f32 };
        let (pw, ph) = if dev == 1.0 { (w, h) } else { crate::gfx::phys(w, h, dev as f64) };
        // sizes come from the compositor: no overflow on the way to the buffer
        let Some(need) = lock_buf_bytes(pw, ph) else { return };
        if ls.pool.as_ref().map(|p| p.len() < need).unwrap_or(true) {
            let Some(cap) = need.checked_mul(2) else { return };
            ls.pool = SlotPool::new(cap, &self.shm).ok();
        }
        let Some(pool) = ls.pool.as_mut() else { return };
        let Ok((buffer, bytes)) = pool.create_buffer(pw, ph, pw * 4, wl_shm::Format::Argb8888) else { return };
        // a u32 view of the byte buffer needs 4-byte alignment (the pool gives it; a buffer that is not aligned is skipped, not read wrongly)
        if !(bytes.as_ptr() as usize).is_multiple_of(std::mem::align_of::<u32>()) {
            return;
        }
        let (out_ptr, out_len) = (bytes.as_mut_ptr() as *mut u32, bytes.len() / 4);
        // SAFETY: `bytes` is the shm buffer of this frame, only used through `buf` from here on (its last use is the line above); the alignment and length are checked just before, and the buffer outlives `buf` (both end with this function).
        let buf: &mut [u32] = unsafe { std::slice::from_raw_parts_mut(out_ptr, out_len) };
        let sid = LOCK_BASE + i as u32;
        let ptr = self.ptr.filter(|p| p.0 == sid).map(|p| (p.1, p.2));
        let mut ui = Ui {
            cv: Canvas::scaled(buf, w, h, dev),
            f: &mut self.res.fonts,
            ic: &mut self.res.icons,
            t: self.st.t,
            zones: vec![],
            ptr,
            down: false,
            anim: false,
            blink: self.st.blink,
            tr: crate::i18n::tr,
        };
        crate::lock::draw(&mut ui, &self.st, w, h, main);
        let anim = ui.anim;
        ls.zones = std::mem::take(&mut ui.zones);
        drop(ui);
        let surf = ls.s.wl_surface().clone();
        if let Some(vp) = &ls.vp {
            vp.set_destination(w, h);
        }
        surf.damage_buffer(0, 0, pw, ph);
        if anim {
            surf.frame(&self.qh, surf.clone());
        }
        let _ = buffer.attach_to(&surf);
        surf.commit();
        if self
            .st
            .lock_leave
            .is_some_and(|t| t.elapsed().as_secs_f32() * 1000.0 >= self.lock_leave_ms())
        {
            self.finish_unlock();
        }
    }
}

/// the eye after Ctrl+Space: it flips, but with nothing typed there is nothing to show (the eye is not drawn then either)
fn peek_next(peek: bool, empty: bool) -> bool {
    if empty {
        false
    } else {
        !peek
    }
}

#[cfg(test)]
mod delay_tests {
    use super::{lock_delay, peek_next};

    #[test]
    fn ctrl_space_flips_the_eye_only_with_text() {
        assert!(peek_next(false, false));
        assert!(!peek_next(true, false));
        assert!(!peek_next(false, true), "nothing typed: stays hidden");
        assert!(!peek_next(true, true), "emptied while shown: hidden again");
    }

    #[test]
    fn wrong_passwords_slow_down_but_never_lock_a_person_out() {
        let d: Vec<u64> = (0..=9).map(lock_delay).collect();
        assert_eq!(d, [0, 0, 0, 1, 2, 4, 8, 10, 10, 10]);
        assert_eq!(lock_delay(u32::MAX), 10, "no overflow, never more than ten seconds");
    }
}

/// size in bytes of an ARGB buffer, None for an empty size or one that does not fit (overflow)
fn lock_buf_bytes(w: i32, h: i32) -> Option<usize> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let stride = (w as usize).checked_mul(4)?;
    let n = stride.checked_mul(h as usize)?;
    // create_buffer takes i32 stride and a pool offset: stay below i32::MAX
    (i32::try_from(n).is_ok()).then_some(n)
}

/// which lock surface carries the password box: the one on the focused output, or the first live one when the focused output has none
fn lock_main(names: &[&str], live: &[bool], focus: &str, i: usize) -> bool {
    if names.len() == 1 {
        return true;
    }
    match names.iter().zip(live).position(|(n, l)| *n == focus && *l) {
        Some(f) => f == i,
        None => live.iter().position(|l| *l).unwrap_or(0) == i,
    }
}

#[cfg(test)]
mod lock_guard_tests {
    use super::{lock_buf_bytes, lock_main};

    #[test]
    fn buffer_sizes_do_not_overflow() {
        assert_eq!(lock_buf_bytes(1920, 1080), Some(1920 * 1080 * 4));
        assert_eq!(lock_buf_bytes(0, 10), None);
        assert_eq!(lock_buf_bytes(-5, 10), None);
        assert_eq!(lock_buf_bytes(i32::MAX, i32::MAX), None);
        assert_eq!(lock_buf_bytes(40000, 40000), None, "over the i32 limit of the shm pool");
    }

    #[test]
    fn exactly_one_surface_takes_the_password_box() {
        let names = ["A", "B", "C"];
        let one = |live: &[bool], focus: &str| (0..3).filter(|&i| lock_main(&names, live, focus, i)).collect::<Vec<_>>();
        assert_eq!(one(&[true, true, true], "B"), vec![1], "the focused output");
        assert_eq!(one(&[true, false, true], "B"), vec![0], "focused output unplugged: the first live one");
        assert_eq!(one(&[true, true, true], "gone"), vec![0], "focus on an unknown output: the first");
        assert_eq!(one(&[false, true, true], "gone"), vec![1]);
        assert!(lock_main(&["only"], &[false], "x", 0), "a single surface is always the main one");
    }
}
