// The eyedropper: freeze the screen, let the person point at a pixel with a loupe, hand the colour to the open colour picker (colourset.rs).
// Wayland has no "read the pixel under the pointer", so the picture is taken once with wlr-screencopy in this process (the same capture the keyboard
// uses, kbdcap.rs; `grim` when the compositor has none), kept in memory for the length of the pick and dropped at once. A transparent layer over
// the screen shows the loupe and takes the click; Esc cancels, the arrow keys move the loupe a pixel (Shift: ten) and Enter picks, so it works
// without a pointer. Nothing is stored or sent. The picture is in device pixels, the pointer in logical ones: `scale` joins them (neri_px::loupe).
// i18n: tf!

use crate::app::{App, Msg, SKind, State};
use crate::gfx::{Img, R};
use crate::ui::{Act, Cur, Ui};
use neri_px::loupe;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};

/// a pick in progress
pub struct Eye {
    pub img: Img,
    /// device pixels per logical pixel
    pub scale: f32,
    /// the loupe follows the keys instead of the pointer after an arrow key, until the pointer moves again
    pub keyed: Option<(i32, i32)>,
    /// the pointer as last seen (to tell a new motion from the same place)
    pub seen: Option<(i32, i32)>,
}

/// a pick is really running only while its layer exists: when the output went away the surface is gone and a stale `eye` must not block the next pick
fn pick_running(has_eye: bool, surfaces: usize) -> bool {
    has_eye && surfaces > 0
}

/// the colour at the loupe: where the keys put it, else the pointer
fn at(e: &Eye, ptr: Option<(f64, f64)>) -> (i32, i32) {
    e.keyed.or_else(|| ptr.map(|(x, y)| (x as i32, y as i32))).unwrap_or((0, 0))
}

/// the frame of an output as an `Img` in device pixels, and the scale; the wlr-screencopy capture first, `grim` after it
fn capture(output: &str, logical: (i32, i32), scale: f64) -> Option<(Img, f32)> {
    let cols = ((logical.0 as f64 * scale).round() as usize).max(1);
    let mut cap = crate::kbdcap::Capturer::new().ok();
    if let Some(c) = cap.as_mut() {
        if let Ok(crate::kbdcap::Got::Frame(f)) = c.grab(&crate::kbdcap::Look { output, cols, damage: false, wait_ms: 1500, region: None }, &|| false) {
            let rows = f.rgb.len() / 3 / f.cols.max(1);
            let px = f.rgb.as_chunks::<3>().0.iter().map(|p| 0xff00_0000 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
            return Some((Img { w: f.cols as i32, h: rows as i32, px }, (f.cols as f32 / logical.0.max(1) as f32).max(1.0)));
        }
    }
    let img = crate::gfx::grab_output(output)?;
    let s = (img.w as f32 / logical.0.max(1) as f32).max(1.0);
    Some((img, s))
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let Some(e) = st.eye.as_ref() else { return };
    // the layer is clear over the live screen; the picture of the screen under it is drawn by the shot tool only
    if !crate::shot::ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        ui.cv.clear(crate::theme::CLEAR);
    }
    ui.zone(R::new(0, 0, w, h), Act::EyePick, Cur::Pointer);
    let (px, py) = at(e, ui.ptr);
    let cells = loupe::block(&e.img, e.scale, px, py);
    let cur = loupe::pick(&e.img, e.scale, px, py).unwrap_or([0, 0, 0]);
    let name = crate::colourset::name_of(cur);
    let (lw, lh) = loupe::size();
    let (x, y) = loupe::place(px, py, w, h, lw, lh, 24);
    loupe::draw(ui, x, y, &cells, &name);
    let hint = crate::tf!("щелчок — взять цвет · стрелки — по пикселю · Esc — отмена", "click to pick · arrows move a pixel · Esc cancels", "clique para pegar · setas movem um pixel · Esc cancela");
    // the hint sits on a plate at the bottom of the screen: it reads on any picture under it
    let tw = ui.w(neri_px::font::PX, &hint);
    let pr = R::new((w - tw - 40) / 2, h - 64, tw + 40, 34);
    let (sh, pn, bd) = (ui.t.shade.alpha(0.30), ui.t.panel, ui.t.border);
    neri_px::pickshape::shadow(ui, pr, pr.h / 2, sh);
    neri_px::pickshape::fill(ui, pr, pr.h / 2, pn);
    neri_px::pickshape::ring(ui, pr, pr.h / 2, 1, bd);
    ui.text_center(neri_px::font::PX, pr, &hint, ui.t.text);
}

impl App {
    /// the pipette was pressed: take the picture of the screen the person is working on, off the main thread
    pub fn eyedrop_start(&mut self) {
        if pick_running(self.st.eye.is_some(), self.find(&SKind::Pick).len()) {
            return;
        }
        self.st.eye = None;
        let out = self.focus_out();
        let logical = self.output_size(&out);
        let scale = self.surfs.values().find(|s| s.output == out).map(|s| s.scale).filter(|s| *s >= 1.0).unwrap_or(1.0);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let got = capture(&out, logical, scale);
            let _ = tx.send(Msg::Eyedrop(out, got));
        });
    }

    pub fn eyedrop_ready(&mut self, out: String, got: Option<(Img, f32)>) {
        let Some((img, scale)) = got else {
            self.toast_alert(&crate::tf!("экран не прочитался", "the screen could not be read", "a tela não pôde ser lida"), &crate::tf!("пипетке нужен wlr-screencopy или grim", "the eyedropper needs wlr-screencopy or grim", "o conta-gotas precisa de wlr-screencopy ou grim"));
            return;
        };
        // a second press while the first capture was still running: one pick at a time (one exclusive keyboard grab)
        if pick_running(self.st.eye.is_some(), self.find(&SKind::Pick).len()) {
            return;
        }
        self.st.eye = Some(Eye { img, scale, keyed: None, seen: None });
        self.mk(SKind::Pick, &out, Layer::Overlay, "neri-eyedrop", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::Exclusive);
    }

    /// leave the pick (the picture goes back to the system at once)
    pub fn eyedrop_end(&mut self) {
        self.st.eye = None;
        self.close_kind(&SKind::Pick);
        self.dirty(&SKind::Modal);
    }

    /// the click, or Enter: the colour under the loupe goes to the picker
    pub fn eyedrop_take(&mut self) {
        let sid = self.find(&SKind::Pick).first().copied();
        let p = self.ptr.filter(|p| Some(p.0) == sid).map(|p| (p.1, p.2));
        let Some(e) = self.st.eye.as_ref() else { return };
        let (x, y) = at(e, p);
        let c = loupe::pick(&e.img, e.scale, x, y);
        self.eyedrop_end();
        if let Some(c) = c {
            self.colour_set([c[0], c[1], c[2]]);
        }
    }

    pub fn eyedrop_key(&mut self, e: &KeyEvent) {
        let big = if self.mods.shift { 10 } else { 1 };
        let sid = self.find(&SKind::Pick).first().copied();
        let p = self.ptr.filter(|p| Some(p.0) == sid).map(|p| (p.1, p.2));
        let (dx, dy) = match e.keysym {
            Keysym::Escape => return self.eyedrop_end(),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => return self.eyedrop_take(),
            Keysym::Left => (-big, 0),
            Keysym::Right => (big, 0),
            Keysym::Up => (0, -big),
            Keysym::Down => (0, big),
            _ => return,
        };
        if let Some(ey) = self.st.eye.as_mut() {
            let (x, y) = at(ey, p);
            ey.keyed = Some((x + dx, y + dy));
        }
    }

    /// the pointer moved over the pick: the loupe goes back to following it
    pub fn eyedrop_moved(&mut self, x: f64, y: f64) {
        if let Some(e) = self.st.eye.as_mut() {
            let now = (x as i32, y as i32);
            if e.seen != Some(now) {
                e.seen = Some(now);
                e.keyed = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pick_without_its_layer_is_not_running() {
        assert!(pick_running(true, 1));
        assert!(!pick_running(true, 0), "the output went away: the next press must start a new pick");
        assert!(!pick_running(false, 0));
    }
}
