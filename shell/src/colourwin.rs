// The colour picker as a window of its own (`neri-shell msg colour`, the launcher's "colour picker", Super+Shift+C): pick or sample a colour, read it in
// hex, rgb, hsl and oklch, and copy it. The widget is neri_px::colourpick, the same one Settings uses; this file is the frame around it and the keys.
// Nothing is written to the settings: the colour lives in the picker and in the clipboard, and the last ones go to the recent palette.
// i18n: tf!

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Ui};
use neri_px::colour;
use neri_px::colourpick::{self, Part};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

/// the key of the picker that belongs to this window (it writes no setting)
pub const KEY: &str = "tool";
pub const SIZE: (i32, i32) = (560, colourpick::HEIGHT + 118);

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let fr = R::new(0, 0, w - 6, h - 6);
    ui.frame(fr, false);
    ui.header(R::new(1, 1, fr.w - 2, 30), "pipette", &crate::tf!("выбор цвета", "colour picker", "seletor de cor"), "");
    ui.ghost(R::new(fr.right() - 28, 5, 24, 22), "close", Act::CloseModal);
    let area = R::new(18, 46, fr.w - 36, colourpick::HEIGHT);
    let mut g = st.cpick.borrow_mut();
    if let Some(ce) = g.as_mut() {
        ce.shown = true;
        ce.p.bg = [(st.t.panel.0 >> 16) as u8, (st.t.panel.0 >> 8) as u8, st.t.panel.0 as u8];
        ce.p.fg = [(st.t.text.0 >> 16) as u8, (st.t.text.0 >> 8) as u8, st.t.text.0 as u8];
        let nm = crate::colourset::name_of(ce.p.rgb());
        crate::colourset::with_texts(&nm, |x| colourpick::draw(ui, area, &mut ce.p, x, true, &|p| Act::CPick(p)));
    }
    let hint = crate::tf!("P — пипетка · C — копировать hex · Tab — по частям · стрелки — менять · Esc — закрыть", "P eyedropper · C copy hex · Tab walks the parts · arrows change · Esc closes", "P conta-gotas · C copiar hex · Tab percorre as partes · setas mudam · Esc fecha");
    ui.text_in(PX, R::new(18, fr.h - 30, fr.w - 36, 22), &hint, t.text_faint);
}

impl App {
    pub fn colour_win_open(&mut self) {
        let (recent, _) = crate::colourset::parse_palettes(&std::fs::read_to_string(crate::colourset::palette_file()).unwrap_or_default());
        let start = recent.first().copied().unwrap_or_else(|| {
            let a = &self.st.set.accent;
            colour::parse_hex(a).filter(|_| !a.is_empty()).map(|c| [c[0], c[1], c[2]]).unwrap_or([0x4a, 0x9e, 0xff])
        });
        self.colour_open_with(KEY, start, false);
    }

    pub fn colour_win_key(&mut self, e: &KeyEvent) {
        if self.st.field_focus == Some("cp_hex") {
            match e.keysym {
                Keysym::Return | Keysym::KP_Enter => self.colour_hex_key(e, true),
                Keysym::Escape => self.st.field_focus = None,
                Keysym::Tab | Keysym::ISO_Left_Tab => {
                    self.st.field_focus = None;
                    self.colour_key(e);
                }
                _ => self.colour_hex_key(e, false),
            }
            self.dirty(&SKind::Modal);
            return;
        }
        match e.keysym {
            Keysym::Escape => self.close_modal(),
            Keysym::p | Keysym::P => self.eyedrop_start(),
            Keysym::c | Keysym::C => self.colour_part(Part::Copy(0), false, None),
            Keysym::Return | Keysym::KP_Enter => self.colour_part(Part::Copy(0), false, None),
            _ => {
                self.colour_key(e);
            }
        }
    }
}
