// The colour picker as a widget any program can use: a saturation/lightness square, a hue strip, an alpha strip, three channel strips in HSV
// or OKLCH, a hex field, a before/after chip, a contrast check against the surface it will sit on (with the readability floors and a one-click
// fix), and the palettes: recent, saved and the wallpaper's own colours. It draws with the shared Ui and registers its zones through a closure,
// so the caller maps `Part` onto its own action type; nothing here knows about settings or files. The caller keeps one `Picker` while the
// picker is open, forwards presses and drags (`click`, `drag`), arrow keys (`nudge`, `next_focus`) and hex typing (the `hex` field, then `commit_hex`),
// and reads the colour with `value()` after every call that returns true.
//
// How to use it (docs/COLOUR-PICKER.md has the same in full):
//   let mut p = Picker::new([r, g, b, 255]);            // `before` is what the colour was
//   p.bg = panel; p.fg = text;                           // what the contrast check compares with
//   let h = colourpick::draw(ui, rect, &mut p, &texts, true, &|part| MyAct::Pick(part));
//   // in the drag handler:  if p.drag(part, zone, x, y) { apply(p.value()) }
//   // in the click handler: if p.click(part) { apply(p.value()) }
// i18n: the caller translates `Texts`
// ui-ok: the picker is the one place that draws colour as colour

use crate::colour::{self, Format, Grade, Hsv, Oklch, Rgb, Rgba, Vision};
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, Img, C, R};
use crate::ui::{Action, Cur, Field, Ui};

/// what a zone of the picker means (the caller wraps it in its own action)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// the two-dimensional area: saturation x value (HSV) or chroma x lightness (OKLCH)
    Square,
    Hue,
    Alpha,
    /// channel strip 0..3 of the current model
    Chan(u8),
    /// switch the model: 0 HSV, 1 OKLCH
    Model(u8),
    /// the hex field
    Hex,
    /// a palette swatch: source (0 recent, 1 saved, 2 wallpaper, 3 harmony, 4 ramp), index
    Swatch(u8, u8),
    /// put the current colour into the saved palette
    Save,
    /// the before chip: go back to the colour it was
    Revert,
    /// move the colour to the nearest one that reaches the text floor on the surface
    Fix,
    /// copy as a format (index into `colour::FORMATS`)
    Copy(u8),
    /// the harmony kind (index into `colour::HARMONIES`)
    Harm(u8),
    /// the colour-blind preview kind (0 off, 1..3 protan, deutan, tritan)
    Vision(u8),
    /// the eyedropper: the caller freezes the screen and lets the person point at a pixel (loupe.rs)
    Pipette,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Hsv,
    Oklch,
}

/// the words the picker shows, translated by the caller
pub struct Texts<'a> {
    pub before: &'a str,
    pub after: &'a str,
    pub text_on: &'a str,
    pub on_text: &'a str,
    pub ok: &'a str,
    pub icons_only: &'a str,
    pub low: &'a str,
    pub fix: &'a str,
    pub recent: &'a str,
    pub saved: &'a str,
    pub wall: &'a str,
    pub save: &'a str,
    pub copy: &'a str,
    pub harmony: &'a str,
    pub ramp: &'a str,
    pub sight: &'a str,
    pub model_hsv: &'a str,
    pub model_oklch: &'a str,
    pub chans_hsv: [&'a str; 3],
    pub chans_oklch: [&'a str; 3],
    pub alpha: &'a str,
    pub harmonies: [&'a str; 5],
    pub sights: [&'a str; 4],
    /// the colour's name (already translated), shown under the chip
    pub name: &'a str,
}

const MAX_SWATCHES: usize = 10;

pub struct Picker {
    hsv: Hsv,
    lch: Oklch,
    pub alpha: u8,
    /// false: no alpha strip, the colour is always opaque (a setting that has no use for it)
    pub alpha_on: bool,
    pub before: Rgba,
    pub model: Model,
    pub hex: Field,
    /// the surface the colour will sit on and the text colour of that surface: the contrast check compares with them
    pub bg: Rgb,
    pub fg: Rgb,
    pub recent: Vec<Rgb>,
    pub saved: Vec<Rgb>,
    /// the colours of the current wallpaper (the caller fills it)
    pub wall: Vec<Rgb>,
    pub harmony: usize,
    pub vision: u8,
    /// the part the arrow keys move
    pub focus: Part,
    /// the colour came out of gamut when the OKLCH numbers were turned into sRGB
    pub mapped: bool,
    square: Option<((i32, i32, u8, u32), Img)>,
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

impl Picker {
    pub fn new(c: Rgba) -> Picker {
        let rgb = [c[0], c[1], c[2]];
        let mut p = Picker {
            hsv: colour::to_hsv(rgb),
            lch: colour::to_oklch(rgb),
            alpha: c[3],
            alpha_on: true,
            before: c,
            model: Model::Hsv,
            hex: Field::default(),
            bg: [24, 26, 32],
            fg: [240, 240, 240],
            recent: vec![],
            saved: vec![],
            wall: vec![],
            harmony: 0,
            vision: 0,
            focus: Part::Square,
            mapped: false,
            square: None,
        };
        p.sync_hex();
        p
    }

    pub fn rgb(&self) -> Rgb {
        colour::from_hsv(self.hsv)
    }

    pub fn value(&self) -> Rgba {
        let c = self.rgb();
        [c[0], c[1], c[2], if self.alpha_on { self.alpha } else { 255 }]
    }

    fn sync_hex(&mut self) {
        let t = colour::hex(self.value());
        self.hex.set(&t);
    }

    /// take a whole colour (a swatch, the hex field, the fix): both models follow
    pub fn set(&mut self, c: Rgba) {
        let rgb = [c[0], c[1], c[2]];
        let keep = self.hsv.h;
        self.hsv = colour::to_hsv(rgb);
        if self.hsv.s < 0.02 || self.hsv.v < 0.02 {
            self.hsv.h = keep;
        }
        let keep = self.lch.h;
        self.lch = colour::to_oklch(rgb);
        if self.lch.c < 0.005 {
            self.lch.h = keep;
        }
        self.alpha = c[3];
        self.mapped = false;
        self.sync_hex();
    }

    fn set_hsv(&mut self, h: Hsv) {
        self.hsv = Hsv { h: h.h.rem_euclid(360.0), s: clamp01(h.s), v: clamp01(h.v) };
        let rgb = self.rgb();
        let keep = self.lch.h;
        self.lch = colour::to_oklch(rgb);
        if self.lch.c < 0.005 {
            self.lch.h = keep;
        }
        self.mapped = false;
        self.sync_hex();
    }

    fn set_lch(&mut self, k: Oklch) {
        self.lch = Oklch { l: clamp01(k.l), c: k.c.clamp(0.0, colour::MAX_CHROMA), h: k.h.rem_euclid(360.0) };
        let (rgb, mapped) = colour::from_oklch(self.lch);
        let keep = self.hsv.h;
        self.hsv = colour::to_hsv(rgb);
        if self.hsv.s < 0.02 || self.hsv.v < 0.02 {
            self.hsv.h = keep;
        }
        self.mapped = mapped;
        self.sync_hex();
    }

    /// the hex field was confirmed: true when it held a colour
    pub fn commit_hex(&mut self) -> bool {
        match colour::parse_hex(&self.hex.text) {
            Some(c) => {
                self.set(c);
                true
            }
            None => false,
        }
    }

    pub fn hex_ok(&self) -> bool {
        colour::parse_hex(&self.hex.text).is_some()
    }

    /// the value of a part as 0..1 (for the strips) and its range in the current model
    fn chan(&self, i: u8) -> (f32, f32) {
        match (self.model, i) {
            (Model::Hsv, 0) => (self.hsv.h / 360.0, 360.0),
            (Model::Hsv, 1) => (self.hsv.s, 100.0),
            (Model::Hsv, _) => (self.hsv.v, 100.0),
            (Model::Oklch, 0) => (self.lch.l, 100.0),
            (Model::Oklch, 1) => (self.lch.c / colour::MAX_CHROMA, 40.0),
            (Model::Oklch, _) => (self.lch.h / 360.0, 360.0),
        }
    }

    fn set_chan(&mut self, i: u8, f: f32) {
        let f = clamp01(f);
        match (self.model, i) {
            (Model::Hsv, 0) => self.set_hsv(Hsv { h: f * 360.0, ..self.hsv }),
            (Model::Hsv, 1) => self.set_hsv(Hsv { s: f, ..self.hsv }),
            (Model::Hsv, _) => self.set_hsv(Hsv { v: f, ..self.hsv }),
            (Model::Oklch, 0) => self.set_lch(Oklch { l: f, ..self.lch }),
            (Model::Oklch, 1) => self.set_lch(Oklch { c: f * colour::MAX_CHROMA, ..self.lch }),
            (Model::Oklch, _) => self.set_lch(Oklch { h: f * 360.0, ..self.lch }),
        }
    }

    fn square_xy(&self) -> (f32, f32) {
        match self.model {
            Model::Hsv => (self.hsv.s, 1.0 - self.hsv.v),
            Model::Oklch => (self.lch.c / colour::MAX_CHROMA, 1.0 - self.lch.l),
        }
    }

    fn set_square(&mut self, fx: f32, fy: f32) {
        let (fx, fy) = (clamp01(fx), clamp01(fy));
        match self.model {
            Model::Hsv => self.set_hsv(Hsv { s: fx, v: 1.0 - fy, ..self.hsv }),
            Model::Oklch => self.set_lch(Oklch { c: fx * colour::MAX_CHROMA, l: 1.0 - fy, ..self.lch }),
        }
    }

    /// a drag over `part` whose zone is `z`, pointer at (x, y) in the same coordinates as the zone: true when the colour changed
    pub fn drag(&mut self, part: Part, z: R, x: f64, y: f64) -> bool {
        let fx = ((x - z.x as f64) / (z.w - 1).max(1) as f64).clamp(0.0, 1.0) as f32;
        let fy = ((y - z.y as f64) / (z.h - 1).max(1) as f64).clamp(0.0, 1.0) as f32;
        let before = (self.value(), self.lch.h.to_bits());
        match part {
            Part::Square => self.set_square(fx, fy),
            Part::Hue => match self.model {
                Model::Hsv => self.set_chan(0, fx),
                Model::Oklch => self.set_chan(2, fx),
            },
            Part::Alpha => {
                self.alpha = (fx * 255.0).round() as u8;
                self.sync_hex();
            }
            Part::Chan(i) => self.set_chan(i, fx),
            _ => return false,
        }
        self.focus = part;
        before != (self.value(), self.lch.h.to_bits())
    }

    /// a click on `part`: true when the colour changed (the caller then applies `value()`)
    pub fn click(&mut self, part: Part) -> bool {
        match part {
            Part::Model(m) => {
                self.model = if m == 0 { Model::Hsv } else { Model::Oklch };
                false
            }
            Part::Swatch(src, i) => {
                let list: Vec<Rgb> = match src {
                    0 => self.recent.clone(),
                    1 => self.saved.clone(),
                    2 => self.wall.clone(),
                    3 => colour::harmony(self.rgb(), colour::HARMONIES[self.harmony.min(4)]),
                    _ => colour::ramp(self.rgb(), 7),
                };
                match list.get(i as usize) {
                    Some(c) => {
                        let a = self.alpha;
                        self.set([c[0], c[1], c[2], a]);
                        true
                    }
                    None => false,
                }
            }
            Part::Save => {
                let c = self.rgb();
                if let Some(k) = self.saved.iter().position(|s| *s == c) {
                    self.saved.remove(k);
                } else {
                    self.saved.insert(0, c);
                    self.saved.truncate(MAX_SWATCHES);
                }
                false
            }
            Part::Revert => {
                self.set(self.before);
                true
            }
            Part::Fix => {
                let c = colour::lift(self.rgb(), self.bg, colour::FLOOR_TEXT);
                let a = self.alpha;
                self.set([c[0], c[1], c[2], a]);
                true
            }
            Part::Copy(i) => {
                if let Some(f) = colour::FORMATS.get(i as usize) {
                    crate::ui::copy(&colour::format(self.value(), *f));
                }
                false
            }
            Part::Harm(i) => {
                self.harmony = (i as usize).min(4);
                false
            }
            Part::Vision(i) => {
                self.vision = i.min(3);
                false
            }
            Part::Hex => {
                self.focus = Part::Hex;
                false
            }
            Part::Pipette => false,
            Part::Square | Part::Hue | Part::Alpha | Part::Chan(_) => {
                self.focus = part;
                false
            }
        }
    }

    /// arrow keys: `dx`, `dy` in -1, 0, 1; `big` (Shift) moves ten times as far. True when the colour changed
    pub fn nudge(&mut self, dx: i32, dy: i32, big: bool) -> bool {
        let step = if big { 0.1 } else { 0.01 };
        let before = (self.value(), self.lch.h.to_bits());
        match self.focus {
            Part::Square => {
                let (x, y) = self.square_xy();
                self.set_square(x + dx as f32 * step, y + dy as f32 * step);
            }
            Part::Hue => {
                let i = if self.model == Model::Hsv { 0 } else { 2 };
                let (v, _) = self.chan(i);
                self.set_chan(i, v + dx as f32 * step);
            }
            Part::Alpha => {
                self.alpha = (self.alpha as f32 + dx as f32 * step * 255.0).round().clamp(0.0, 255.0) as u8;
                self.sync_hex();
            }
            Part::Chan(i) => {
                let (v, _) = self.chan(i);
                self.set_chan(i, v + dx as f32 * step);
            }
            _ => return false,
        }
        before != (self.value(), self.lch.h.to_bits())
    }

    /// Tab / Shift+Tab over the parts the arrow keys can move
    pub fn next_focus(&mut self, back: bool) {
        const ORDER: [Part; 7] = [Part::Square, Part::Hue, Part::Alpha, Part::Chan(0), Part::Chan(1), Part::Chan(2), Part::Hex];
        let mut i = ORDER.iter().position(|p| *p == self.focus).unwrap_or(0);
        loop {
            i = (i + if back { ORDER.len() - 1 } else { 1 }) % ORDER.len();
            if ORDER[i] != Part::Alpha || self.alpha_on {
                break;
            }
        }
        self.focus = ORDER[i];
    }

    /// remember the colour that was applied: first in the recent palette, no duplicates
    pub fn remember(&mut self) {
        let c = self.rgb();
        self.recent.retain(|r| *r != c);
        self.recent.insert(0, c);
        self.recent.truncate(MAX_SWATCHES);
    }

    /// the square's picture for the current model, hue (HSV) or hue and lightness context (OKLCH); rebuilt only when what it shows changes
    fn square_img(&mut self, w: i32, h: i32, off: C) -> &Img {
        let (model, key) = match self.model {
            Model::Hsv => (0u8, (self.hsv.h * 4.0) as u32),
            Model::Oklch => (1u8, (self.lch.h * 4.0) as u32),
        };
        let want = (w, h, model, key);
        if self.square.as_ref().map(|s| s.0) != Some(want) {
            let mut img = Img { w, h, px: vec![0; (w * h).max(0) as usize] };
            for y in 0..h {
                for x in 0..w {
                    let (fx, fy) = (x as f32 / (w - 1).max(1) as f32, y as f32 / (h - 1).max(1) as f32);
                    let (c, ok) = match self.model {
                        Model::Hsv => (colour::from_hsv(Hsv { h: self.hsv.h, s: fx, v: 1.0 - fy }), true),
                        Model::Oklch => {
                            let (c, mapped) = colour::from_oklch(Oklch { l: 1.0 - fy, c: fx * colour::MAX_CHROMA, h: self.lch.h });
                            (c, !mapped)
                        }
                    };
                    img.px[(y * w + x) as usize] = if ok { 0xff00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32 } else { off.0 };
                }
            }
            self.square = Some((want, img));
        }
        &self.square.as_ref().map(|s| &s.1).unwrap_or_else(|| unreachable!("the square was just built"))
    }
}

fn cc(c: Rgb) -> C {
    C(0xff00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)
}

/// the colour of a strip at position f (0..1) for channel `i` of the picker's model, the rest of the colour held
fn strip_colour(p: &Picker, part: Part, f: f32) -> Rgb {
    match (part, p.model) {
        (Part::Hue, Model::Hsv) | (Part::Chan(0), Model::Hsv) => colour::from_hsv(Hsv { h: f * 360.0, s: p.hsv.s.max(0.0), v: p.hsv.v }),
        (Part::Chan(1), Model::Hsv) => colour::from_hsv(Hsv { s: f, ..p.hsv }),
        (Part::Chan(_), Model::Hsv) => colour::from_hsv(Hsv { v: f, ..p.hsv }),
        (Part::Hue, Model::Oklch) | (Part::Chan(2), Model::Oklch) => colour::from_oklch(Oklch { h: f * 360.0, ..p.lch }).0,
        (Part::Chan(0), Model::Oklch) => colour::from_oklch(Oklch { l: f, ..p.lch }).0,
        _ => colour::from_oklch(Oklch { c: f * colour::MAX_CHROMA, ..p.lch }).0,
    }
}

fn checker<A: Action>(ui: &mut Ui<A>, r: R) {
    let (a, b) = (C(0xffc8c8c8), C(0xff8c8c8c));
    ui.cv.fill(r, a);
    let mut y = 0;
    while y * 6 < r.h {
        let mut x = (y & 1) as i32;
        while x * 6 < r.w {
            ui.cv.fill(R::new(r.x + x * 6, r.y + y * 6, 6.min(r.w - x * 6), 6.min(r.h - y * 6)), b);
            x += 2;
        }
        y += 1;
    }
}

/// a chip of a colour (alpha shown over a checker)
fn chip<A: Action>(ui: &mut Ui<A>, r: R, c: Rgba) {
    let t = ui.t;
    if c[3] < 255 {
        checker(ui, r);
    }
    ui.cv.pxbox(r, &BoxStyle { notch: 3, ..BoxStyle::new(C(((c[3] as u32) << 24) | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32), t.border) });
}

fn knob<A: Action>(ui: &mut Ui<A>, cx: i32, cy: i32, fill: C, focused: bool) {
    let t = ui.t;
    let k = 16;
    let r = R::new(cx - k / 2, cy - k / 2, k, k);
    ui.cv.pxbox(R::new(r.x - 2, r.y - 2, k + 4, k + 4), &BoxStyle { notch: 32, ..BoxStyle::new(if focused { t.red } else { C(0xcc000000) }, crate::theme::CLEAR) });
    ui.cv.pxbox(r, &BoxStyle { notch: 32, stroke: 2, ..BoxStyle::new(fill, C(0xffffffff)) });
}

/// a horizontal strip painted column by column; a knob at `v`
fn strip<A: Action>(ui: &mut Ui<A>, r: R, v: f32, colour_at: &dyn Fn(f32) -> Rgba, focused: bool, alpha_strip: bool) {
    let t = ui.t;
    if alpha_strip {
        checker(ui, r);
    }
    for i in 0..r.w {
        let c = colour_at(i as f32 / (r.w - 1).max(1) as f32);
        ui.cv.fill(R::new(r.x + i, r.y, 1, r.h), C(((c[3] as u32) << 24) | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32));
    }
    ui.cv.outline(r, if focused { t.red } else { t.border }, 1);
    let cx = r.x + (v.clamp(0.0, 1.0) * (r.w - 1) as f32).round() as i32;
    let at = colour_at(v);
    knob(ui, cx, r.cy(), cc([at[0], at[1], at[2]]), focused);
}

fn pill<A: Action>(ui: &mut Ui<A>, r: R, label: &str, on: bool, act: A) {
    let t = ui.t;
    let hov = ui.hover(r);
    let fill = if on { t.red.alpha(0.22) } else if hov { t.surface_hi } else { t.surface };
    ui.cv.pxbox(r, &BoxStyle { notch: 32, ..BoxStyle::new(fill, if on { t.red } else { t.border }) });
    ui.cv.text_center(ui.f, PX, r, label, if on { t.text_hi } else { t.text });
    ui.zone(r, act, Cur::Pointer);
}

fn swatches<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, src: u8, list: &[Rgb], cur: Rgb, mk: &dyn Fn(Part) -> A) {
    let t = ui.t;
    for (i, c) in list.iter().take(MAX_SWATCHES).enumerate() {
        let r = R::new(x + i as i32 * 26, y, 22, 22);
        let hov = ui.hover(r);
        let on = *c == cur;
        ui.cv.pxbox(r, &BoxStyle { notch: 4, ..BoxStyle::new(cc(*c), if on { t.text_hi } else if hov { t.red } else { t.border }) });
        ui.zone(r, mk(Part::Swatch(src, i as u8)), Cur::Pointer);
    }
}

fn grade_ink(t: &crate::theme::Theme, g: Grade) -> C {
    match g {
        Grade::Text => t.ok,
        Grade::Icon => t.warn,
        Grade::Fail => t.err,
    }
}

/// draw the picker in `r` (its height is `HEIGHT`): returns the height used
pub const HEIGHT: i32 = 468;

pub fn draw<A: Action>(ui: &mut Ui<A>, r: R, p: &mut Picker, x: &Texts, focused: bool, mk: &dyn Fn(Part) -> A) -> i32 {
    let t = ui.t;
    let cur = p.rgb();
    let val = p.value();
    let pf = p.focus;
    let focus_on = move |part: Part| focused && pf == part;
    // row A: the square, and at its right the chips and the contrast check
    let side = 168;
    let sq = R::new(r.x, r.y, (r.w - side - 14).max(120), 148);
    let off = t.surface;
    let img = p.square_img(sq.w, sq.h, off).clone_view();
    ui.cv.blit(&img, sq.x, sq.y);
    ui.cv.outline(sq, if focus_on(Part::Square) { t.red } else { t.border }, 1);
    let (fx, fy) = p.square_xy();
    knob(ui, sq.x + (fx * (sq.w - 1) as f32).round() as i32, sq.y + (fy * (sq.h - 1) as f32).round() as i32, cc(cur), focus_on(Part::Square));
    ui.zone(sq, mk(Part::Square), Cur::Pointer);
    ui.note(crate::a11y::Role::Slider, "colour", &colour::hex(val), sq, false, false, true, fx);
    let sx = sq.right() + 14;
    // the chips: after (big), before (small, click to go back)
    ui.text_in(PX, R::new(sx, r.y - 2, side, 18), x.after, t.text_faint);
    ui.ghost(R::new(sx + side - 26, r.y - 3, 26, 20), "pipette", mk(Part::Pipette));
    let after = R::new(sx, r.y + 16, side, 40);
    chip(ui, after, val);
    ui.text_center_ink(after, &colour::hex(val), cur);
    ui.text_in(PX, R::new(sx, r.y + 62, side - 60, 18), x.before, t.text_faint);
    let bef = R::new(sx + side - 60, r.y + 62, 60, 22);
    chip(ui, bef, p.before);
    if ui.hover(bef) {
        ui.cv.outline(bef, t.red, 1);
    }
    ui.zone(bef, mk(Part::Revert), Cur::Pointer);
    ui.text_in(font::bold(14), R::new(sx, r.y + 88, side, 18), x.name, t.text_hi);
    // contrast: this colour as text on the surface, and the surface's text on this colour
    let shown = colour::over(val, p.bg);
    let r1 = colour::contrast(shown, p.bg);
    let r2 = colour::contrast(p.fg, shown);
    let row = |ui: &mut Ui<A>, y: i32, label: &str, ratio: f32| {
        let g = colour::grade(ratio);
        let verdict = match g {
            Grade::Text => x.ok,
            Grade::Icon => x.icons_only,
            Grade::Fail => x.low,
        };
        let dot = R::new(sx, y + 5, 8, 8);
        ui.cv.pxbox(dot, &BoxStyle { notch: 32, ..BoxStyle::new(grade_ink(&ui.t, g), crate::theme::CLEAR) });
        ui.text_in(PX, R::new(sx + 14, y, side - 14, 18), &format!("{label}  {ratio:.1}:1"), ui.t.text);
        ui.text_in(PX, R::new(sx + 14, y + 17, side - 14, 18), verdict, grade_ink(&ui.t, g));
    };
    row(ui, r.y + 112, x.text_on, r1);
    row(ui, r.y + 148 - 2 - 36 + 38, x.on_text, r2);
    if colour::grade(r1) != Grade::Text {
        let fix = R::new(sx + side - 56, r.y + 112 + 17, 56, 18);
        pill(ui, fix, x.fix, false, mk(Part::Fix));
    }
    // the hue and alpha strips
    let mut y = r.y + 148 + 14;
    let hue_chan = if p.model == Model::Hsv { 0 } else { 2 };
    let hs = R::new(r.x, y, r.w, 16);
    let hv = p.chan(hue_chan).0;
    let pp: &Picker = p;
    strip(ui, hs, hv, &|f| { let c = strip_colour(pp, Part::Hue, f); [c[0], c[1], c[2], 255] }, focus_on(Part::Hue), false);
    ui.zone(hs, mk(Part::Hue), Cur::Pointer);
    y += 24;
    if p.alpha_on {
        let als = R::new(r.x, y, r.w, 16);
        let cur_rgb = cur;
        strip(ui, als, p.alpha as f32 / 255.0, &|f| [cur_rgb[0], cur_rgb[1], cur_rgb[2], (f * 255.0).round() as u8], focus_on(Part::Alpha), true);
        ui.zone(als, mk(Part::Alpha), Cur::Pointer);
        y += 28;
    } else {
        y += 4;
    }
    // the model tabs and the hex field
    let (w1, w2) = (ui.w(PX, x.model_hsv) + 24, ui.w(PX, x.model_oklch) + 24);
    pill(ui, R::new(r.x, y, w1, 26), x.model_hsv, p.model == Model::Hsv, mk(Part::Model(0)));
    pill(ui, R::new(r.x + w1 + 6, y, w2, 26), x.model_oklch, p.model == Model::Oklch, mk(Part::Model(1)));
    let hf = R::new(r.right() - 130, y, 130, 26);
    ui.field(hf, &p.hex, "#rrggbb", focus_on(Part::Hex), false, mk(Part::Hex));
    if !p.hex_ok() {
        ui.cv.outline(hf, t.err, 1);
    }
    y += 36;
    // three channel strips
    let names = if p.model == Model::Hsv { x.chans_hsv } else { x.chans_oklch };
    for i in 0..3u8 {
        let (v, range) = p.chan(i);
        let lw = 64;
        ui.text_in(PX, R::new(r.x, y, lw, 20), names[i as usize], t.text_dim);
        let tr = R::new(r.x + lw, y + 2, r.w - lw - 52, 16);
        let pp: &Picker = p;
        strip(ui, tr, v, &|f| { let c = strip_colour(pp, Part::Chan(i), f); [c[0], c[1], c[2], 255] }, focus_on(Part::Chan(i)), false);
        ui.zone(tr, mk(Part::Chan(i)), Cur::Pointer);
        let txt = if range == 100.0 { format!("{:.0}", v * range) } else if p.model == Model::Oklch && i == 1 { format!("{:.2}", v * colour::MAX_CHROMA) } else { format!("{:.0}°", v * range) };
        ui.text_right(PX, R::new(tr.right() + 4, y, 48, 20), &txt, t.text);
        y += 24;
    }
    if p.mapped {
        ui.text_in(PX, R::new(r.x, y, r.w, 18), "!", t.warn);
    }
    y += 6;
    // palettes
    let lw = 74;
    let rows: [(&str, u8, Vec<Rgb>); 3] = [(x.recent, 0, p.recent.clone()), (x.saved, 1, p.saved.clone()), (x.wall, 2, p.wall.clone())];
    for (label, src, list) in rows.iter() {
        ui.text_in(PX, R::new(r.x, y + 1, lw, 20), label, t.text_dim);
        if list.is_empty() && *src != 1 {
            ui.text_in(PX, R::new(r.x + lw, y + 1, r.w - lw, 20), "—", t.text_faint);
        }
        swatches(ui, r.x + lw, y, *src, list, cur, mk);
        if *src == 1 {
            let at = r.x + lw + list.len().min(MAX_SWATCHES) as i32 * 26;
            let on = p.saved.contains(&cur);
            let sw = ui.w(PX, x.save) + 20;
            pill(ui, R::new(at, y, sw, 22), x.save, on, mk(Part::Save));
        }
        y += 28;
    }
    // harmony and the ramp
    y += 2;
    let hn = colour::HARMONIES.len();
    let mut hx = r.x + lw;
    ui.text_in(PX, R::new(r.x, y + 3, lw, 20), x.harmony, t.text_dim);
    for i in 0..hn {
        let w = ui.w(PX, x.harmonies[i]) + 16;
        pill(ui, R::new(hx, y, w, 22), x.harmonies[i], p.harmony == i, mk(Part::Harm(i as u8)));
        hx += w + 4;
    }
    y += 28;
    let hs: Vec<Rgb> = colour::harmony(cur, colour::HARMONIES[p.harmony.min(hn - 1)]);
    swatches(ui, r.x + lw, y, 3, &hs, cur, mk);
    y += 28;
    ui.text_in(PX, R::new(r.x, y + 1, lw, 20), x.ramp, t.text_dim);
    let ramp = colour::ramp(cur, 7);
    swatches(ui, r.x + lw, y, 4, &ramp, cur, mk);
    y += 28;
    // copy as, and the colour-blind preview
    ui.text_in(PX, R::new(r.x, y + 3, lw, 20), x.copy, t.text_dim);
    let mut cx = r.x + lw;
    for (i, f) in colour::FORMATS.iter().enumerate() {
        let name = match f {
            Format::Hex => "hex",
            Format::Rgb => "rgb",
            Format::Hsl => "hsl",
            Format::Oklch => "oklch",
        };
        let w = ui.w(PX, name) + 16;
        pill(ui, R::new(cx, y, w, 22), name, false, mk(Part::Copy(i as u8)));
        cx += w + 4;
    }
    y += 30;
    ui.text_in(PX, R::new(r.x, y + 3, lw, 20), x.sight, t.text_dim);
    let mut vx = r.x + lw;
    for i in 0..4u8 {
        let w = ui.w(PX, x.sights[i as usize]) + 16;
        pill(ui, R::new(vx, y, w, 22), x.sights[i as usize], p.vision == i, mk(Part::Vision(i)));
        vx += w + 4;
    }
    if p.vision > 0 {
        let v = [Vision::Protan, Vision::Deutan, Vision::Tritan][(p.vision - 1) as usize];
        let seen = colour::simulate(cur, v);
        chip(ui, R::new(vx + 6, y, 44, 22), [seen[0], seen[1], seen[2], 255]);
    }
    y += 26;
    y - r.y
}

impl Img {
    /// a cheap handle for drawing while the picker is borrowed again: the pixels are copied once per frame (the square is small)
    fn clone_view(&self) -> Img {
        Img { w: self.w, h: self.h, px: self.px.clone() }
    }
}

impl<'a, 'b, A: Action> Ui<'a, 'b, A> {
    /// text centred in `r` in black or white, whichever reads on `bg`
    fn text_center_ink(&mut self, r: R, s: &str, bg: Rgb) {
        let ink = if colour::contrast(bg, [0, 0, 0]) > colour::contrast(bg, [255, 255, 255]) { C(0xff000000) } else { C(0xffffffff) };
        self.cv.text_center(self.f, font::bold(14), r, s, ink);
    }
}
