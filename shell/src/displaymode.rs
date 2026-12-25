// Режимы экранов (DM1a), Super+P: своя панель по центру, как питание. Четыре плитки — пиксельная картинка расстановки,
// подпись, цифра; выбор применяется сразу, и тут же, в панели, «оставить? откат через N с» (Enter — оставить, Esc — вернуть).
// Логика режимов — displays.rs (with_mode, mode_now); здесь только панель и клавиши.

use crate::app::{App, Modal, SKind, State};
use crate::displays::{mode_now, with_mode, DMode, Out};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub const SIZE: (i32, i32) = (820, 292);

/// the size of the window for the look in use
pub fn size(set: &crate::config::Settings) -> (i32, i32) {
    crate::orbitkit::win_size(set, SIZE)
}

/// порядок, как у Win+P: только этот, повторить, расширить, только второй
pub const MODES: [(DMode, &str); 4] = [(DMode::Pc, "только этот экран"), (DMode::Duplicate, "повторить"), (DMode::Extend, "расширить"), (DMode::Second, "только второй экран")];

#[derive(Default)]
pub struct Dm {
    pub outs: Vec<Out>,
    pub now: Option<DMode>,
    pub mirror_ok: bool,
    pub cur: usize,
}

impl Dm {
    /// можно ли выбрать режим; нет — почему (короткой строкой под плиткой)
    pub fn can(&self, m: DMode) -> Result<(), &'static str> {
        if with_mode(&self.outs, m).is_none() {
            return Err("");
        }
        if m == DMode::Duplicate && !self.mirror_ok {
            return Err("нужен wl-mirror");
        }
        Ok(())
    }
}

/// картинка режима: экран ноутбука слева (с подставкой), второй справа; включённый — залит и с номером
fn diagram(ui: &mut Ui, d: R, m: DMode, can: bool) {
    let t = ui.t;
    let gap = if m == DMode::Extend { 4 } else { 12 };
    let sw = (d.w - gap) / 2;
    let a = R::new(d.x, d.y + 4, sw, d.h - 14);
    let b = R::new(d.x + sw + gap, d.y + 4, sw, d.h - 14);
    let (a_on, b_on, a_n, b_n) = match m {
        DMode::Pc => (true, false, "1", ""),
        DMode::Duplicate => (true, true, "1", "1"),
        DMode::Extend => (true, true, "1", "2"),
        DMode::Second => (false, true, "", "2"),
    };
    for (r, on, n) in [(a, a_on, a_n), (b, b_on, b_n)] {
        let st = match (on, can) {
            (true, true) => BoxStyle::new(t.selection, t.ember).bevel(true),
            (true, false) => BoxStyle::new(t.surface, t.text_faint),
            _ => BoxStyle::new(t.code_bg, t.border),
        };
        ui.cv.pxbox(r, &st);
        if !n.is_empty() {
            ui.cv.text_center(ui.f, PX, r, n, if can { t.text } else { t.text_faint });
        }
    }
    // подставка ноутбука под левым, ножка монитора под правым
    let base = if a_on && can { t.ember } else { t.border };
    ui.cv.fill(R::new(a.x - 4, a.bottom() + 3, a.w + 8, 3), base);
    let foot = if b_on && can { t.ember } else { t.border };
    ui.cv.fill(R::new((b.x + b.w / 2) - 2, b.bottom(), 4, 5), foot);
    ui.cv.fill(R::new((b.x + b.w / 2) - 10, b.bottom() + 5, 20, 2), foot);
}

/// the Orbit picture of a mode: two round screens, the lit ones in the accent
fn diagram_orbit(ui: &mut Ui, tk: &neri_px::tokens::Tokens, d: R, m: DMode, can: bool) {
    use crate::widgetpanel::{round_fill, round_ring};
    let gap = if m == DMode::Extend { 4 } else { 12 };
    let sw = (d.w - gap) / 2;
    let a = R::new(d.x, d.y + 4, sw, d.h - 14);
    let b = R::new(d.x + sw + gap, d.y + 4, sw, d.h - 14);
    let (a_on, b_on, a_n, b_n) = match m {
        DMode::Pc => (true, false, "1", ""),
        DMode::Duplicate => (true, true, "1", "1"),
        DMode::Extend => (true, true, "1", "2"),
        DMode::Second => (false, true, "", "2"),
    };
    for (r, on, n) in [(a, a_on, a_n), (b, b_on, b_n)] {
        let lit = on && can;
        round_fill(ui, r, tk.radii.sm, if lit { tk.tile_on_fill } else { tk.glass.card });
        round_ring(ui, r, tk.radii.sm, 1, if lit { tk.tile_on_border } else { tk.border.soft });
        if !n.is_empty() {
            ui.text_center(crate::orbitkit::small(), r, n, if lit { tk.roles.accent } else { tk.roles.text_sub });
        }
    }
    // the laptop's base under the left screen, the monitor's foot under the right one
    let base = if a_on && can { tk.roles.accent } else { tk.border.soft };
    round_fill(ui, R::new(a.x - 4, a.bottom() + 3, a.w + 8, 3), 1, base);
    let foot = if b_on && can { tk.roles.accent } else { tk.border.soft };
    round_fill(ui, R::new(b.x + b.w / 2 - 2, b.bottom(), 4, 5), 1, foot);
    round_fill(ui, R::new(b.x + b.w / 2 - 10, b.bottom() + 5, 20, 2), 1, foot);
}

/// the Orbit window: a glass plate, the header with the screens' names, four round mode cards (the current one marked, the keyboard's one ringed)
/// and the keep-or-revert line while a change waits for an answer
fn draw_orbit(ui: &mut Ui, st: &State, w: i32, h: i32) {
    use crate::orbitkit as ok;
    use crate::widgetpanel::{round_fill, round_ring};
    let tk = ok::tok(ui, st);
    let dm = &st.dm;
    let fr = ok::window(ui, st, w, h);
    let pad = 16;
    let names: Vec<&str> = dm.outs.iter().map(|o| o.name.as_str()).collect();
    let y = ok::window_head(ui, st, fr, "screen", "режим экранов", &names.join(" + "), true);
    let pending = st.disp.revert.as_ref().map(|(_, at)| at.saturating_duration_since(std::time::Instant::now()).as_secs() + 1);
    let area = R::new(fr.x + pad, y + 4, fr.w - 2 * pad, 168);
    let gap = 8;
    let cw = (area.w - 3 * gap) / 4;
    for (i, x) in ok::equal_cells(area, 4, cw, gap).into_iter().enumerate() {
        let (m, label) = MODES[i];
        let r = R::new(x, area.y, cw, area.h);
        let can = dm.can(m);
        let ok_ = can.is_ok();
        let now = dm.now == Some(m);
        let sel = dm.cur == i && ok_;
        let hov = ok_ && pending.is_none() && ui.hover(r);
        let fill = if now { tk.tile_on_fill } else if hov { tk.glass.card_hover } else { tk.glass.card };
        round_fill(ui, r, tk.radii.md, fill);
        round_ring(ui, r, tk.radii.md, if sel { 2 } else { 1 }, if sel { tk.border.focus } else if now { tk.tile_on_border } else { tk.border.soft });
        let num = (i + 1).to_string();
        let nw = crate::popkit::keycap_w(ui, &num).max(crate::popkit::KEY_H);
        crate::popkit::keycap(ui, st, R::new(r.x + 8, r.y + 8, nw, crate::popkit::KEY_H), &num);
        diagram_orbit(ui, &tk, R::new(r.x + (r.w - 130) / 2, r.y + 30, 130, 72), m, ok_);
        ui.note(neri_px::a11y::Role::Button, label, "", r, false, sel, ok_, 0.0);
        ui.text_center(ok::body(), R::new(r.x + 4, r.y + 114, r.w - 8, 20), label, if ok_ { tk.roles.text } else { tk.roles.text_sub });
        let note = match (&can, now) {
            (_, true) => "сейчас",
            (Err(why), _) => why,
            _ => "",
        };
        if !note.is_empty() {
            ui.text_center(ok::small(), R::new(r.x + 4, r.y + 138, r.w - 8, 18), note, if now { tk.roles.accent } else { tk.roles.text_sub });
        }
        if ok_ && pending.is_none() {
            ui.zone(r, Act::Disp(m.act()), Cur::Pointer);
        }
    }
    let by = area.bottom() + 14;
    if let Some(left) = pending {
        if left <= 15 {
            ui.anim = true;
        }
        ui.text_in(ok::body(), R::new(fr.x + pad, by, fr.w - 300, 28), &crate::tf!("оставить? откат через {} с", "keep it? reverting in {} s", "manter? revertendo em {} s", left), tk.roles.accent);
        ui.button(R::new(fr.right() - pad - 252, by, 120, 28), "вернуть", "reboot", Tone::Plain, false, true, Act::Disp("revert"));
        ui.button(R::new(fr.right() - pad - 124, by, 124, 28), "оставить", "check", Tone::Primary, false, true, Act::Disp("keep"));
    } else {
        // what is missing is a state of the shared kit (a quiet one for the second screen, a warning for the tool): never a bare grey line
        let room = R::new(fr.x + pad, by - 6, fr.w - 240, 40);
        if dm.outs.len() < 2 {
            neri_px::states::show(ui, room, neri_px::states::State::<Act>::unavailable("screen", "второй экран не подключён", "режимы со вторым экраном включатся, когда он появится").size(neri_px::states::Size::Compact));
        } else if !dm.mirror_ok {
            neri_px::states::show(ui, room, neri_px::states::State::<Act>::warn("screen", "повтор экрана: нужен wl-mirror", "поставьте пакет wl-mirror").size(neri_px::states::Size::Compact));
        } else {
            ui.text_in(ok::small(), R::new(fr.x + pad, by, fr.w - 240, 28), "1–4 или стрелки · Enter · Esc", tk.roles.text_sub);
        }
        ui.button(R::new(fr.right() - pad - 188, by, 188, 28), "настройки экранов", "screen", Tone::Ghost, false, true, Act::Disp("mode-settings"));
    }
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if crate::orbitkit::on(st) {
        return draw_orbit(ui, st, w, h);
    }
    let t = ui.t;
    let dm = &st.dm;
    let fr = R::new(0, 0, w - 6, h - 6);
    ui.frame(fr, false);
    let names: Vec<&str> = dm.outs.iter().map(|o| o.name.as_str()).collect();
    ui.header(R::new(1, 1, fr.w - 2, 30), "screen", "режим экранов", &names.join(" + "));
    let pending = st.disp.revert.as_ref().map(|(_, at)| at.saturating_duration_since(std::time::Instant::now()).as_secs() + 1);
    let (tw, th, y0) = ((fr.w - 32 - 3 * 10) / 4, 168, 46);
    for (i, (m, label)) in MODES.iter().enumerate() {
        let r = R::new(16 + i as i32 * (tw + 10), y0, tw, th);
        let can = dm.can(*m);
        let ok = can.is_ok();
        let now = dm.now == Some(*m);
        let sel = dm.cur == i && ok;
        let hov = ok && pending.is_none() && ui.hover(r);
        let style = BoxStyle::new(if now { t.selection } else { t.surface }, if sel { t.ember } else if hov { t.red } else { t.border }).bevel(true).shadow(2);
        ui.cv.pxbox(r, &style);
        ui.cv.text_in(ui.f, PX, R::new(r.x + 8, r.y + 4, 20, 18), &(i + 1).to_string(), if now { t.text_dim } else { t.text_faint });
        diagram(ui, R::new(r.x + (r.w - 130) / 2, r.y + 26, 130, 72), *m, ok);
        ui.text_center(PX, R::new(r.x + 4, r.y + 108, r.w - 8, 20), label, if ok { t.text } else { t.text_faint });
        let note = match (&can, now) {
            (_, true) => "сейчас",
            (Err(why), _) => why,
            _ => "",
        };
        if !note.is_empty() {
            ui.text_center(PX, R::new(r.x + 4, r.y + 132, r.w - 8, 18), note, if now { t.ember } else { t.text_faint });
        }
        if sel {
            ui.cv.outline(R::new(r.x - 3, r.y - 3, r.w + 6, r.h + 6), t.ember, 1);
        }
        if ok && pending.is_none() {
            ui.zone(r, Act::Disp(m.act()), Cur::Pointer);
        }
    }
    let by = y0 + th + 20;
    if let Some(left) = pending {
        if left <= 15 {
            ui.anim = true;
        }
        ui.text_in(PX, R::new(16, by, fr.w - 300, 28), &crate::tf!("оставить? откат через {} с", "keep it? reverting in {} s", "manter? revertendo em {} s", left), t.ember);
        ui.button(R::new(fr.w - 276, by, 124, 28), "вернуть", "reboot", Tone::Plain, false, true, Act::Disp("revert"));
        ui.button(R::new(fr.w - 140, by, 124, 28), "оставить", "check", Tone::Primary, false, true, Act::Disp("keep"));
    } else {
        let hint = if dm.outs.len() < 2 { "второй экран не подключён" } else { "1–4 или стрелки · Enter · Esc" };
        ui.text_in(PX, R::new(16, by, fr.w - 220, 28), hint, t.text_faint);
        ui.button(R::new(fr.w - 196, by, 180, 28), "настройки экранов", "screen", Tone::Ghost, false, true, Act::Disp("mode-settings"));
    }
}

impl App {
    /// Super+P: открыть панель (или закрыть, если открыта)
    pub fn open_display_modes(&mut self) {
        self.toggle_modal(Modal::Displays, false);
    }

    /// при открытии: экраны как сейчас, выбор — на текущем режиме (или «расширить»)
    pub fn dm_open(&mut self) {
        let outs = crate::displays::load();
        let mirror = crate::displays::mirroring();
        let now = mode_now(&outs, mirror);
        let cur = MODES.iter().position(|(m, _)| Some(*m) == now).unwrap_or(2);
        self.st.dm = Dm { outs, now, mirror_ok: crate::displays::has_mirror(), cur };
    }

    /// выбор плитки: применить (с откатом), панель остаётся и спрашивает «оставить?»
    pub fn dm_pick(&mut self, m: DMode) {
        if self.st.dm.can(m).is_err() || self.st.disp.revert.is_some() {
            return;
        }
        let outs = self.st.dm.outs.clone();
        if self.apply_mode(&outs, m) {
            self.st.dm.now = Some(m);
            self.st.dm.cur = MODES.iter().position(|x| x.0 == m).unwrap_or(0);
        }
        self.dirty(&SKind::Modal);
    }

    pub fn dm_key(&mut self, e: &KeyEvent) {
        let pending = self.st.disp.revert.is_some();
        match e.keysym {
            Keysym::Escape if pending => {
                self.disp_click(&Act::Disp("revert"));
                self.close_modal();
            }
            Keysym::Escape => self.close_modal(),
            Keysym::Return | Keysym::KP_Enter | Keysym::space if pending => self.disp_click(&Act::Disp("keep")),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                let m = MODES[self.st.dm.cur.min(3)].0;
                self.dm_pick(m);
            }
            Keysym::Right | Keysym::Tab | Keysym::Left | Keysym::ISO_Left_Tab if !pending => {
                let back = matches!(e.keysym, Keysym::Left | Keysym::ISO_Left_Tab);
                let mut i = self.st.dm.cur;
                for _ in 0..4 {
                    i = if back { (i + 3) % 4 } else { (i + 1) % 4 };
                    if self.st.dm.can(MODES[i].0).is_ok() {
                        break;
                    }
                }
                self.st.dm.cur = i;
            }
            _ if !pending => {
                if let Some(d) = e.utf8.as_deref().and_then(|s| s.chars().next()).and_then(|c| c.to_digit(10)) {
                    if (1..=4).contains(&d) {
                        self.dm_pick(MODES[d as usize - 1].0);
                    }
                }
            }
            _ => {}
        }
        self.dirty(&SKind::Modal);
    }
}

/// для `neri-shell shot displays`: ноутбук и HDMI, сейчас «расширить»
pub fn mock() -> Dm {
    let outs = crate::displays::mock();
    Dm { now: Some(DMode::Extend), mirror_ok: false, cur: 2, outs }
}
