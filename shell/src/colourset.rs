// The colour picker in Settings: a colour field is a row (name, chip, hex, "pick", "default") and the picker opens under it; the colour follows the
// pointer live and is written when the pointer lets go. One picker is open at a time (`st.cpick`). The picker itself is neri_px::colourpick (the same widget
// the modules use); this file is its glue: the words, the palettes kept in the state folder, the settings keys it can write, and the keys.
// i18n: tf!

use crate::app::{App, State};
use crate::gfx::{BoxStyle, C, R};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use crate::ui::{Act, Ui};
use neri_px::colour::{self, Rgb};
use neri_px::colourpick::{self, Part, Picker, Texts};
use neri_px::font::PX;

/// the open picker: which setting it edits, the widget, and whether it was drawn since the last key (so a picker on another page does not eat keys)
pub struct ColourEdit {
    pub key: &'static str,
    pub p: Picker,
    pub shown: bool,
}

fn get(s: &crate::config::Settings, key: &str) -> String {
    match key {
        "accent" => s.accent.clone(),
        "bar_ink" => s.bar_ink.clone(),
        "bar_accent" => s.bar_accent.clone(),
        _ => String::new(),
    }
}

fn put(s: &mut crate::config::Settings, key: &str, v: String) {
    match key {
        "accent" => {
            s.accent = v;
            s.wall_accent = false;
        }
        "bar_ink" => s.bar_ink = v,
        "bar_accent" => s.bar_accent = v,
        _ => {}
    }
}

pub fn palette_file() -> std::path::PathBuf {
    neri_px::paths::state_dir().join("neri/colour-palettes.txt")
}

/// `recent=#aabbcc,#112233` and `saved=...`, one line each (the state folder, not the cache: a saved colour is the person's)
pub fn parse_palettes(text: &str) -> (Vec<Rgb>, Vec<Rgb>) {
    let list = |v: &str| v.split(',').filter_map(colour::parse_hex).map(|c| [c[0], c[1], c[2]]).take(10).collect::<Vec<_>>();
    let (mut recent, mut saved) = (vec![], vec![]);
    for l in text.lines() {
        match l.split_once('=') {
            Some(("recent", v)) => recent = list(v),
            Some(("saved", v)) => saved = list(v),
            _ => {}
        }
    }
    (recent, saved)
}

pub fn write_palettes(recent: &[Rgb], saved: &[Rgb]) -> String {
    let j = |l: &[Rgb]| l.iter().map(|c| colour::hex([c[0], c[1], c[2], 255])).collect::<Vec<_>>().join(",");
    format!("recent={}\nsaved={}\n", j(recent), j(saved))
}

fn save_palettes(p: &Picker) {
    let f = palette_file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d); // ignore-ok: a palette of recent colours; losing it costs nothing
    }
    let _ = neri_px::paths::write_atomic(&f, &write_palettes(&p.recent, &p.saved)); // ignore-ok: same
}

/// the words of the picker in the shell's language
pub fn with_texts<R2>(name: &str, f: impl FnOnce(&Texts) -> R2) -> R2 {
    let before = crate::tf!("было", "before", "antes");
    let after = crate::tf!("стало", "after", "depois");
    let text_on = crate::tf!("как текст", "as text", "como texto");
    let on_text = crate::tf!("текст на нём", "text on it", "texto nele");
    let ok = crate::tf!("читается", "readable", "legível");
    let icons_only = crate::tf!("только значки", "icons only", "só ícones");
    let low = crate::tf!("плохо видно", "too low", "muito baixo");
    let fix = crate::tf!("исправить", "fix", "corrigir");
    let recent = crate::tf!("недавние", "recent", "recentes");
    let saved = crate::tf!("свои", "saved", "salvas");
    let wall = crate::tf!("обои", "wallpaper", "papel de parede");
    let save = crate::tf!("в свои", "save", "salvar");
    let copy = crate::tf!("копировать", "copy as", "copiar como");
    let harmony = crate::tf!("сочетания", "harmony", "harmonia");
    let ramp = crate::tf!("оттенки", "shades", "tons");
    let sight = crate::tf!("зрение", "vision", "visão");
    let hsv = crate::tf!("HSV", "HSV", "HSV");
    let oklch = crate::tf!("OKLCH", "OKLCH", "OKLCH");
    let alpha = crate::tf!("прозрачность", "opacity", "opacidade");
    let ch = [
        crate::tf!("тон", "hue", "matiz"),
        crate::tf!("насыщ.", "sat.", "sat."),
        crate::tf!("яркость", "value", "valor"),
        crate::tf!("светлота", "lightness", "luz"),
        crate::tf!("хрома", "chroma", "croma"),
        crate::tf!("тон", "hue", "matiz"),
    ];
    let hm = [
        crate::tf!("контраст", "opposite", "oposta"),
        crate::tf!("соседние", "neighbours", "vizinhas"),
        crate::tf!("триада", "triad", "tríade"),
        crate::tf!("сплит", "split", "split"),
        crate::tf!("квадрат", "square", "quadrada"),
    ];
    let sg = [
        crate::tf!("обычное", "normal", "normal"),
        crate::tf!("протан", "protan", "protan"),
        crate::tf!("дейтан", "deutan", "deutan"),
        crate::tf!("тритан", "tritan", "tritan"),
    ];
    let x = Texts {
        before: &before,
        after: &after,
        text_on: &text_on,
        on_text: &on_text,
        ok: &ok,
        icons_only: &icons_only,
        low: &low,
        fix: &fix,
        recent: &recent,
        saved: &saved,
        wall: &wall,
        save: &save,
        copy: &copy,
        harmony: &harmony,
        ramp: &ramp,
        sight: &sight,
        model_hsv: &hsv,
        model_oklch: &oklch,
        chans_hsv: [&ch[0], &ch[1], &ch[2]],
        chans_oklch: [&ch[3], &ch[4], &ch[5]],
        alpha: &alpha,
        harmonies: [&hm[0], &hm[1], &hm[2], &hm[3], &hm[4]],
        sights: [&sg[0], &sg[1], &sg[2], &sg[3]],
        name,
    };
    f(&x)
}

/// the colour name in the shell's language
pub fn name_of(c: Rgb) -> String {
    match colour::name_key(c) {
        "black" => crate::tf!("чёрный", "black", "preto"),
        "white" => crate::tf!("белый", "white", "branco"),
        "grey" => crate::tf!("серый", "grey", "cinza"),
        "silver" => crate::tf!("серебристый", "silver", "prateado"),
        "red" => crate::tf!("красный", "red", "vermelho"),
        "maroon" => crate::tf!("бордовый", "maroon", "bordô"),
        "orange" => crate::tf!("оранжевый", "orange", "laranja"),
        "brown" => crate::tf!("коричневый", "brown", "marrom"),
        "yellow" => crate::tf!("жёлтый", "yellow", "amarelo"),
        "olive" => crate::tf!("оливковый", "olive", "oliva"),
        "lime" => crate::tf!("лаймовый", "lime", "lima"),
        "green" => crate::tf!("зелёный", "green", "verde"),
        "forest" => crate::tf!("тёмно-зелёный", "forest green", "verde-escuro"),
        "teal" => crate::tf!("бирюзовый", "teal", "azul-petróleo"),
        "cyan" => crate::tf!("циан", "cyan", "ciano"),
        "sky" => crate::tf!("небесный", "sky blue", "azul-céu"),
        "blue" => crate::tf!("синий", "blue", "azul"),
        "navy" => crate::tf!("тёмно-синий", "navy", "azul-marinho"),
        "indigo" => crate::tf!("индиго", "indigo", "índigo"),
        "purple" => crate::tf!("фиолетовый", "purple", "roxo"),
        "violet" => crate::tf!("сиреневый", "violet", "violeta"),
        "magenta" => crate::tf!("пурпурный", "magenta", "magenta"),
        "pink" => crate::tf!("розовый", "pink", "rosa"),
        _ => crate::tf!("бежевый", "beige", "bege"),
    }
}

fn cc(c: Rgb) -> C {
    C(0xff00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)
}

fn rgb_of(c: neri_px::gfx::C) -> Rgb {
    [(c.0 >> 16) as u8, (c.0 >> 8) as u8, c.0 as u8]
}

/// the colour a setting shows now: its own, else what the theme gives it
fn current(st: &State, key: &str) -> Rgb {
    let own = get(&st.set, key);
    match colour::parse_hex(&own).filter(|_| !own.is_empty()) {
        Some(c) => [c[0], c[1], c[2]],
        None => rgb_of(if key == "bar_ink" { st.t.text } else { st.t.red }),
    }
}

/// a colour field of Settings: label, chip, hex, a button that opens the picker under the row, and one that puts the colour back to "as the theme".
/// Returns the height used (the picker included when it is open for this key)
pub fn row(ui: &mut Ui, st: &State, r: R, label: &str, key: &'static str, default_ok: bool) -> i32 {
    let t = ui.t;
    let own = get(&st.set, key);
    let shown = current(st, key);
    let open = st.cpick.borrow().as_ref().is_some_and(|c| c.key == key);
    let lw = (r.w / 3).clamp(120, 220);
    ui.text_in(PX, R::new(r.x, r.y, lw, 28), label, t.text);
    let chip = R::new(r.x + lw, r.y + 2, 40, 24);
    ui.cv.pxbox(chip, &BoxStyle { notch: 4, ..BoxStyle::new(cc(shown), t.border) });
    let hexs = if own.is_empty() && default_ok { crate::tf!("как в теме", "as the theme", "como o tema") } else { colour::hex([shown[0], shown[1], shown[2], 255]) };
    ui.text_in(PX, R::new(chip.right() + 10, r.y, 150, 28), &hexs, t.text_dim);
    let pick_label = if open { crate::tf!("закрыть", "close", "fechar") } else { crate::tf!("выбрать…", "pick…", "escolher…") };
    let bw = ui.w(PX, &pick_label) + 28;
    let b = R::new(r.right() - bw, r.y + 1, bw, 26);
    ui.button(b, &pick_label, "", crate::ui::Tone::Plain, open, true, Act::CPickOpen(key));
    if default_ok && !own.is_empty() {
        let dl = crate::tf!("как в теме", "as the theme", "como o tema");
        let dw = ui.w(PX, &dl) + 28;
        ui.button(R::new(b.x - dw - 6, r.y + 1, dw, 26), &dl, "", crate::ui::Tone::Ghost, false, true, Act::CPickReset(key));
    }
    let mut used = 32;
    if open {
        let mut g = st.cpick.borrow_mut();
        if let Some(ce) = g.as_mut() {
            ce.shown = true;
            ce.p.bg = rgb_of(st.t.panel);
            ce.p.fg = rgb_of(st.t.text);
            ce.p.alpha_on = false;
            let c = ce.p.rgb();
            let nm = name_of(c);
            let area = R::new(r.x, r.y + 38, r.w, colourpick::height(r.w, ce.p.alpha_on));
            let h = with_texts(&nm, |x| colourpick::draw(ui, area, &mut ce.p, x, st.field_focus == Some("cp_hex") || true, &|p| Act::CPick(p)));
            used = 38 + h + 8;
        }
    }
    used
}

/// a picker with palettes filled in, for pictures and tests
pub fn mock_edit(key: &'static str, c: Rgb, oklch: bool) -> ColourEdit {
    let mut p = Picker::new([c[0], c[1], c[2], 255]);
    p.recent = vec![[0xe5, 0x39, 0x35], [0x4a, 0x9e, 0xff], [0xf2, 0xc1, 0x4e], [0x2e, 0xb8, 0x7a], [0x8e, 0x6b, 0xd9]];
    p.saved = vec![[0xff, 0xf1, 0xe0], [0x1b, 0x1d, 0x26]];
    p.wall = vec![[0x2b, 0x3a, 0x67], [0xe8, 0xa3, 0x7e], [0x1c, 0x1f, 0x2e], [0x9b, 0x7e, 0xc8], [0x5a, 0xa9, 0xa4], [0xd7, 0xd1, 0xc4]];
    p.alpha_on = key == crate::colourwin::KEY;
    if oklch {
        p.model = colourpick::Model::Oklch;
    }
    ColourEdit { key, p, shown: true }
}

impl App {
    /// open the picker on a setting (a second press on the same row closes it)
    pub fn colour_open(&mut self, key: &'static str) {
        if self.st.cpick.borrow().as_ref().is_some_and(|c| c.key == key) {
            return self.colour_close();
        }
        self.colour_close();
        let now = current(&self.st, key);
        self.colour_open_with(key, now, true);
    }

    /// open the picker on `now` for `key` (a setting, or colourwin::KEY for the window that writes none)
    pub fn colour_open_with(&mut self, key: &'static str, now: Rgb, _under_row: bool) {
        let mut p = Picker::new([now[0], now[1], now[2], 255]);
        let (recent, saved) = parse_palettes(&std::fs::read_to_string(palette_file()).unwrap_or_default());
        p.recent = recent;
        p.saved = saved;
        p.alpha_on = false;
        let scheme = self.st.set.wall_scheme.clone();
        p.wall = match self.st.wall.as_ref() {
            Some(img) => {
                let mut v = crate::wallpal::palette_of_img(img, &scheme).swatches;
                v.truncate(10);
                v
            }
            None => vec![],
        };
        *self.st.cpick.borrow_mut() = Some(ColourEdit { key, p, shown: true });
        self.dirty(&crate::app::SKind::Modal);
    }

    pub fn colour_close(&mut self) {
        let was = self.st.cpick.borrow_mut().take();
        if was.is_some() {
            self.st.field_focus = None;
            self.dirty(&crate::app::SKind::Modal);
        }
    }

    pub fn colour_reset(&mut self, key: &'static str) {
        put(&mut self.st.set, key, String::new());
        self.colour_close();
        self.settings_changed();
    }

    /// a part of the picker was pressed (or dragged: `live` true, the colour is shown but not written until the pointer lets go)
    pub fn colour_part(&mut self, part: Part, live: bool, zone: Option<(R, f64, f64)>) {
        let (key, val, changed) = {
            let mut g = self.st.cpick.borrow_mut();
            let Some(ce) = g.as_mut() else { return };
            let changed = match zone {
                Some((z, x, y)) => ce.p.drag(part, z, x, y),
                None => ce.p.click(part),
            };
            if matches!(part, Part::Hex) {
                self.st.field_focus = Some("cp_hex");
            }
            if matches!(part, Part::Save) {
                save_palettes(&ce.p);
            }
            if matches!(part, Part::Copy(_)) {
                // a colour that was copied is one worth finding again
                ce.p.remember();
                save_palettes(&ce.p);
            }
            (ce.key, ce.p.value(), changed)
        };
        if changed {
            self.colour_apply(key, val, live);
        }
        if let Part::Copy(i) = part {
            let f = colour::FORMATS.get(i as usize).copied().unwrap_or(colour::Format::Hex);
            self.copied_note(&colour::format(val, f));
        }
        self.dirty(&crate::app::SKind::Modal);
    }

    /// the colour to the setting: while dragging only the shell's look follows (no file is written); at rest everything is written
    fn colour_apply(&mut self, key: &'static str, c: [u8; 4], live: bool) {
        if key == crate::colourwin::KEY {
            return;
        }
        let hex = colour::hex([c[0], c[1], c[2], 255]);
        put(&mut self.st.set, key, hex.clone());
        if key == "accent" {
            self.st.hex.set(&hex);
        }
        if live {
            let s = self.st.set.clone();
            self.st.t = neri_px::look::Look::from_json(&s.style_value(), Some(s.light)).theme;
            self.dirty_all();
        } else {
            self.settings_changed();
        }
    }

    /// the pointer let go over a strip or the square: write what is shown and remember the colour
    pub fn colour_release(&mut self) {
        let (key, val) = {
            let mut g = self.st.cpick.borrow_mut();
            let Some(ce) = g.as_mut() else { return };
            ce.p.remember();
            save_palettes(&ce.p);
            (ce.key, ce.p.value())
        };
        self.colour_apply(key, val, false);
        self.dirty(&crate::app::SKind::Modal);
    }

    /// keys while the picker is on screen and no text field has the focus: arrows move the focused part, Tab walks the parts, Esc closes.
    /// True when the key was used
    pub fn colour_key(&mut self, e: &KeyEvent) -> bool {
        let shown = self.st.cpick.borrow().as_ref().is_some_and(|c| c.shown);
        if !shown {
            return false;
        }
        let big = self.mods.shift;
        let (dx, dy) = match e.keysym {
            Keysym::Left => (-1, 0),
            Keysym::Right => (1, 0),
            Keysym::Up => (0, -1),
            Keysym::Down => (0, 1),
            Keysym::Escape => {
                self.colour_close();
                return true;
            }
            Keysym::Tab | Keysym::ISO_Left_Tab => {
                let back = e.keysym == Keysym::ISO_Left_Tab || big;
                let hex = {
                    let mut g = self.st.cpick.borrow_mut();
                    let Some(ce) = g.as_mut() else { return false };
                    ce.shown = false;
                    ce.p.next_focus(back);
                    ce.p.focus == Part::Hex
                };
                self.st.field_focus = if hex { Some("cp_hex") } else { None };
                self.dirty(&crate::app::SKind::Modal);
                return true;
            }
            _ => return false,
        };
        let (key, val, changed) = {
            let mut g = self.st.cpick.borrow_mut();
            let Some(ce) = g.as_mut() else { return false };
            ce.shown = false;
            (ce.key, 0, ce.p.nudge(dx, dy, big))
        };
        let _ = val;
        if changed {
            self.colour_release_key(key);
        }
        self.dirty(&crate::app::SKind::Modal);
        true
    }

    fn colour_release_key(&mut self, _key: &'static str) {
        self.colour_release();
    }

    /// typing in the hex field: a complete colour is taken at once; Enter writes it
    pub fn colour_hex_key(&mut self, e: &KeyEvent, enter: bool) {
        let mods = self.mods;
        let (key, val, ok) = {
            let mut g = self.st.cpick.borrow_mut();
            let Some(ce) = g.as_mut() else { return };
            if !enter {
                App::edit_field(&mut ce.p.hex, e, &mods);
            }
            let ok = ce.p.hex_ok();
            if ok {
                let text = ce.p.hex.text.clone();
                let keep = ce.p.hex.cur;
                ce.p.commit_hex();
                // committing rewrites the field in the canonical form; typing must not jump the caret
                if colour::parse_hex(&text).is_some() && text != ce.p.hex.text {
                    ce.p.hex.set(&text);
                    ce.p.hex.cur = keep.min(text.chars().count());
                }
            }
            (ce.key, ce.p.value(), ok)
        };
        if ok {
            self.colour_apply(key, val, !enter);
            if enter {
                self.colour_release();
                self.st.field_focus = None;
            }
        }
        self.dirty(&crate::app::SKind::Modal);
    }

    /// a colour from the eyedropper (or any caller): the picker takes it as a decision
    pub fn colour_set(&mut self, c: Rgb) {
        {
            let mut g = self.st.cpick.borrow_mut();
            let Some(ce) = g.as_mut() else { return };
            let a = ce.p.alpha;
            ce.p.set([c[0], c[1], c[2], a]);
        }
        self.colour_release();
    }

    pub fn colour_click(&mut self, a: &Act) -> bool {
        match a {
            Act::CPickOpen(k) => self.colour_open(k),
            Act::CPickReset(k) => self.colour_reset(k),
            Act::CPick(Part::Pipette) => self.eyedrop_start(),
            Act::CPick(p) => {
                self.colour_part(*p, false, None);
                // a click on a swatch, the fix or the before chip is a decision: write and remember it
                if matches!(p, Part::Swatch(..) | Part::Fix | Part::Revert) {
                    self.colour_release();
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_round_trip_and_survive_junk() {
        let (r, s) = parse_palettes(&write_palettes(&[[1, 2, 3], [255, 0, 0]], &[[9, 9, 9]]));
        assert_eq!((r, s), (vec![[1, 2, 3], [255, 0, 0]], vec![[9, 9, 9]]));
        let (r, s) = parse_palettes("recent=zzz,#12,#abcdef\nsaved=\nnoise\n");
        assert_eq!((r, s.len()), (vec![[0xab, 0xcd, 0xef]], 0));
        let many = (0..30).map(|i| [i as u8, 0, 0]).collect::<Vec<_>>();
        assert_eq!(parse_palettes(&write_palettes(&many, &many)).0.len(), 10);
    }

    #[test]
    fn every_name_has_words() {
        for c in [[0, 0, 0], [255, 255, 255], [229, 57, 53], [30, 136, 229], [232, 220, 192], [128, 128, 128]] {
            assert!(!name_of(c).is_empty());
        }
    }
}
