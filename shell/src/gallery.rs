// The component gallery: every component in every state on one sheet, drawn by the same code the shell uses. It is a golden picture
// (shot target `gallery`), so a change to a button, a toggle or a field shows up as one picture changing, and a component that is
// restyled by accident is seen before it ships. Drawn in both themes by `shot --theme`.
// i18n: none (labels of the sheet are English on purpose: they name states, they are not interface text)

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Field, Tone, Ui};

pub const W: i32 = 760;
pub const H: i32 = 1440;

fn heading(ui: &mut Ui, x: i32, y: i32, text: &str) -> i32 {
    let t = ui.t;
    ui.cv.fill(R::new(x, y + 7, 6, 6), t.red);
    ui.text_in(PX, R::new(x + 14, y, W - 2 * x - 14, 20), text, t.text);
    ui.cv.fill(R::new(x, y + 22, W - 2 * x, 1), t.border);
    y + 32
}

fn label(ui: &mut Ui, x: i32, y: i32, text: &str) {
    let t = ui.t;
    ui.cv.text(ui.f, PX, x, y + 12, text, t.text_faint);
}

/// `variant`: "" the shell's own look, "light" the light theme, "sakura" another accent: a component that only looks right in one of them shows here
pub fn draw(ui: &mut Ui, st: &State, variant: &str, w: i32, h: i32) {
    let s = &st.set;
    match variant {
        "light" => ui.t = neri_px::theme::Theme::new(s.accent_rgb(), s.tint, s.glass, s.lift, s.inner, true),
        "sakura" => ui.t = neri_px::theme::Theme::new(0xd9577c, s.tint, s.glass, s.lift, s.inner, false),
        // right-to-left: the whole sheet mirrored, as the shell draws every window in an RTL language
        "rtl" => ui.cv.mirror = true,
        _ => {}
    }
    let t = ui.t;
    ui.cv.clear(t.bg.alpha(t.glass.max(0.9)));
    sheet(ui, st, w, h);
}

/// the components without clearing the canvas: the picture clears first, the window draws it inside a scrolling frame
pub fn sheet(ui: &mut Ui, _st: &State, w: i32, h: i32) {
    let t = ui.t;
    let m = 20;
    let mut y = 14;
    let a = Act::SCycle("gallery");

    y = heading(ui, m, y, "buttons: plain · primary · danger · ghost; normal, selected, disabled");
    for (row, (name, tone)) in [("plain", Tone::Plain), ("primary", Tone::Primary), ("danger", Tone::Danger), ("ghost", Tone::Ghost)].into_iter().enumerate() {
        let ry = y + row as i32 * 34;
        label(ui, m, ry + 4, name);
        for (i, (text, selected, enabled)) in [("normal", false, true), ("selected", true, true), ("disabled", false, false)].into_iter().enumerate() {
            ui.button(R::new(m + 100 + i as i32 * 150, ry, 140, 28), text, "", tone, selected, enabled, a.clone());
        }
        ui.button(R::new(m + 100 + 3 * 150, ry, 140, 28), "with icon", "folder", tone, false, true, a.clone());
    }
    y += 4 * 34 + 8;

    y = heading(ui, m, y, "toggles and sliders");
    let half = (w - 2 * m - 20) / 2;
    ui.toggle(R::new(m, y, half, 40), "a toggle that is off", "and what it does, in a line", false, a.clone());
    ui.toggle(R::new(m + half + 20, y, half, 40), "a toggle that is on", "and what it does, in a line", true, a.clone());
    y += 46;
    ui.slider(R::new(m, y, half, 40), "a slider", 0.3, "30 %", 20, a.clone());
    ui.slider(R::new(m + half + 20, y, half, 40), "a full slider", 1.0, "100 %", 20, a.clone());
    y += 50;

    y = heading(ui, m, y, "fields: empty, filled, focused, masked");
    let empty = Field::default();
    let mut filled = Field::default();
    filled.set("a value");
    let mut secret = Field::default();
    secret.set("hunter2");
    let fw = (w - 2 * m - 3 * 12) / 4;
    ui.field(R::new(m, y, fw, 30), &empty, "placeholder", false, false, a.clone());
    ui.field(R::new(m + (fw + 12), y, fw, 30), &filled, "", false, false, a.clone());
    ui.field(R::new(m + 2 * (fw + 12), y, fw, 30), &filled, "", true, false, a.clone());
    ui.field(R::new(m + 3 * (fw + 12), y, fw, 30), &secret, "", true, true, a.clone());
    y += 44;

    y = heading(ui, m, y, "header, frame, text roles");
    ui.header(R::new(m, y, 300, 34), "", "a header", "with a subtitle");
    ui.frame(R::new(m + 320, y, 180, 60), false);
    ui.text_in(PX, R::new(m + 332, y + 8, 160, 20), "a frame", t.text);
    ui.text_in(PX, R::new(m + 332, y + 32, 160, 20), "its second line", t.text_dim);
    ui.frame(R::new(m + 520, y, 200, 60), true);
    ui.text_in(PX, R::new(m + 532, y + 8, 180, 20), "an accent frame", t.text);
    ui.text_in(PX, R::new(m + 532, y + 32, 180, 20), "the focused one", t.text_dim);
    y += 46;
    for (i, (name, c)) in [("text", t.text), ("text_dim", t.text_dim), ("text_faint", t.text_faint), ("ok", t.ok), ("warn", t.warn), ("accent", t.red)].into_iter().enumerate() {
        ui.text_in(PX, R::new(m + i as i32 * 120, y + 28, 118, 20), name, c);
    }
    y += 60;

    y = heading(ui, m, y, "palette swatches");
    for (i, (name, c)) in [("bg", t.bg), ("panel", t.panel), ("surface", t.surface), ("surface_hi", t.surface_hi), ("code_bg", t.code_bg), ("border", t.border), ("red", t.red), ("blood", t.blood), ("glow", t.glow), ("ember", t.ember)].into_iter().enumerate() {
        let x = m + i as i32 * 72;
        ui.cv.fill(R::new(x, y, 64, 28), c);
        ui.cv.fill(R::new(x, y + 28, 64, 1), t.border);
        ui.cv.text(ui.f, PX, x, y + 42, name, t.text_faint); // raw: the sheet names tokens, it is not translated and not clipped
    }
    y += 70;

    y = heading(ui, m, y, "states: empty, loading, error, offline, success, danger (neri_px::states; the full sheet is `shot states:sheet`)");
    let bw = (w - 2 * m - 2 * 16) / 3;
    for (i, name) in ["empty", "loading", "error", "offline", "success", "danger"].into_iter().enumerate() {
        let r = R::new(m + (i as i32 % 3) * (bw + 16), y + (i as i32 / 3) * 276, bw, 260);
        if neri_px::orbit::on() {
            let f = neri_px::orbit::card_fill(ui);
            neri_px::orbit::card(ui, r, f);
        } else {
            ui.cv.pxbox(r, &crate::gfx::BoxStyle::new(t.surface, t.border));
        }
        match name {
            "empty" => neri_px::states::empty_state(ui, r, "search", "nothing found", "try another word", Some(("clear the search", a.clone()))),
            "loading" => neri_px::states::loading_state(ui, r, "looking around"),
            "error" => neri_px::states::error_state(ui, r, "could not connect", "the server did not answer in time", "check the network", Some(("try again", a.clone()))),
            "offline" => neri_px::states::offline_state(ui, r, "no network", "connect to Wi-Fi or plug in a cable", Some(("open networks", a.clone()))),
            "success" => neri_px::states::success_state(ui, r, "saved", "the settings are written"),
            _ => {
                ui.cv.push_clip(r);
                neri_px::states::skeleton(ui, R::new(r.x + 12, r.y + 12, r.w - 24, r.h - 24), 4);
                let q = neri_px::states::Ask { icon: "trash", title: "delete 12 items?", consequence: "they will be gone for good: there is no way back", danger: "delete", safe: "keep" };
                neri_px::states::confirm_overlay(ui, r, &q, neri_px::states::Focus::Safe, a.clone(), a.clone());
                ui.cv.pop_clip();
            }
        }
    }
    y += 2 * 276 + 4;

    y = heading(ui, m, y, "key hints (neri_px::keyhint)");
    neri_px::keyhint::hints(ui, m, y, w - m, &[("Enter", "open"), ("Esc", "close"), ("Ctrl+P", "pin"), ("Del", "delete"), ("Tab", "next")]);
    y += 34;

    y = heading(ui, m, y, "alerts: the scale (neri_px::alert)");
    use neri_px::alert::{Alert, Severity};
    for (i, (sev, what, why, fix)) in [
        (Severity::Info, "Update checked", "nothing new", ""),
        (Severity::Success, "Saved", "", ""),
        (Severity::Warning, "The disk is getting full", "8% is free", "free some space"),
        (Severity::Error, "Could not write the file", "the folder is read-only", "choose another folder"),
        (Severity::Critical, "The battery is about to die", "3% left", "plug in the charger"),
    ]
    .into_iter()
    .enumerate()
    {
        let al = Alert { severity: sev, what: what.into(), why: why.into(), fix: fix.into() };
        let ry = y + i as i32 * 26;
        ui.cv.icon(sev.icon(), m, ry + 3, 2, sev.color(&t));
        ui.cv.text(ui.f, PX, m + 24, ry + 15, &al.plain(), t.text);
    }
    ui.cv.reach = ui.cv.reach.max(h);
}

/// the window `neri open gallery`: the same sheet in a frame that scrolls (the sheet is taller than most screens)
pub const SIZE: (i32, i32) = (W + 6, 680);

/// how far the sheet is scrolled, in px (kept in a cell: the sheet is static and the window is a viewer)
pub fn scroll_cell() -> &'static std::sync::atomic::AtomicI32 {
    static S: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    &S
}

pub fn max_scroll() -> i32 {
    (H - (SIZE.1 - 6 - 30)).max(0)
}

pub fn window(ui: &mut Ui, st: &State, w: i32, h: i32) {
    use std::sync::atomic::Ordering::Relaxed;
    let t = ui.t;
    let fr = R::new(0, 0, w - 6, h - 6);
    ui.frame(fr, false);
    let off = scroll_cell().load(Relaxed).clamp(0, max_scroll());
    let body = R::new(1, 31, fr.w - 2, fr.h - 32);
    ui.cv.push_clip(body);
    let oy = ui.cv.oy;
    ui.cv.oy = oy + 31 - off;
    sheet(ui, st, W, H);
    ui.cv.oy = oy;
    ui.cv.pop_clip();
    ui.header(R::new(1, 1, fr.w - 2, 30), "gallery", "галерея компонентов", "");
    ui.ghost(R::new(fr.right() - 28, 5, 24, 22), "close", Act::CloseModal);
    ui.zone(body, Act::GalleryScroll, crate::ui::Cur::Default);
    let _ = t;
}

impl crate::app::App {
    pub fn gallery_scroll(&mut self, d: i32) {
        use std::sync::atomic::Ordering::Relaxed;
        let c = scroll_cell();
        c.store((c.load(Relaxed) + d).clamp(0, max_scroll()), Relaxed);
        self.dirty(&crate::app::SKind::Modal);
    }

    pub fn gallery_key(&mut self, e: &smithay_client_toolkit::seat::keyboard::KeyEvent) {
        use smithay_client_toolkit::seat::keyboard::Keysym;
        match e.keysym {
            Keysym::Escape => self.close_modal(),
            Keysym::Down => self.gallery_scroll(60),
            Keysym::Up => self.gallery_scroll(-60),
            Keysym::Page_Down => self.gallery_scroll(400),
            Keysym::Page_Up => self.gallery_scroll(-400),
            _ => {}
        }
    }
}
