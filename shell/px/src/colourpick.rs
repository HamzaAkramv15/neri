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
use crate::font;
use crate::gfx::{Img, C, R};
use crate::tokens::{self, Tokens};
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
    fn square_img(&mut self, w: i32, h: i32, off: C, rad: i32) -> &Img {
        let (model, key) = match self.model {
            Model::Hsv => (0u8, (self.hsv.h * 4.0) as u32),
            Model::Oklch => (1u8, (self.lch.h * 4.0) as u32),
        };
        let want = (w, h, model, key | (rad as u32) << 24);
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
                    let c = if ok { [c[0], c[1], c[2], 255] } else { [(off.0 >> 16) as u8, (off.0 >> 8) as u8, off.0 as u8, 255] };
                    img.px[(y * w + x) as usize] = premul(c, coverage(x, y, w, h, rad.min(w / 2).min(h / 2)));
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

// ---------------------------------------------------------------- geometry
// Everything is laid out once, in whole pixels, by `Layout::new`: `draw` only paints the rectangles and `height` is its total, so the window
// that holds the picker can never be too small for it (a test checks every rectangle lies inside the total and none overlaps another).

/// the thickness of a strip's track and the diameter of its knob
const TRACK: i32 = 12;
const KNOB: i32 = 18;
/// the row a strip sits in (the knob's room and a comfortable target)
const STRIP_ROW: i32 = 24;
const SQUARE_H: i32 = 168;
const GAP: i32 = 16;
/// a swatch (round) and the step to the next
const SW: i32 = 24;
const SW_STEP: i32 = 30;
/// the width from which the picker uses two columns (editing left, colours and checks right)
pub const WIDE: i32 = 620;
const LABEL_W: i32 = 88;
const CHIP_H: i32 = 26;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub square: R,
    pub hue: R,
    pub alpha: Option<R>,
    pub model: R,
    pub hex: R,
    pub chans: [R; 3],
    pub copy: R,
    pub sight: R,
    // the second column (or the stack under the first)
    pub captions: R,
    pub pipette: R,
    pub before: R,
    pub after: R,
    pub name: R,
    pub contrast: [R; 2],
    pub rows: [R; 3],
    pub harmony: R,
    pub ramp: R,
    pub total: i32,
}

impl Layout {
    pub fn new(r: R, alpha_on: bool) -> Layout {
        let wide = r.w >= WIDE;
        let lw = if wide { (r.w - GAP) * 11 / 20 } else { r.w };
        let (rx, rw) = if wide { (r.x + lw + GAP, r.w - lw - GAP) } else { (r.x, r.w) };
        let mut l = Layout::default();
        // ── editing column
        let mut y = r.y;
        l.square = R::new(r.x, y, lw, SQUARE_H);
        y += SQUARE_H + 14;
        l.hue = R::new(r.x, y, lw, STRIP_ROW);
        y += STRIP_ROW + 4;
        if alpha_on {
            l.alpha = Some(R::new(r.x, y, lw, STRIP_ROW));
            y += STRIP_ROW + 4;
        }
        y += 10;
        l.model = R::new(r.x, y, 150, 30);
        l.hex = R::new(r.x + lw - 128, y, 128, 30);
        y += 30 + 14;
        for i in 0..3 {
            l.chans[i] = R::new(r.x, y, lw, STRIP_ROW + 4);
            y += STRIP_ROW + 4;
        }
        y += 10;
        let left_end = y;
        // ── colours column
        let mut y2 = if wide { r.y } else { left_end + 6 };
        l.captions = R::new(rx, y2, rw, 28);
        l.pipette = R::new(rx + rw - 28, y2, 28, 28);
        y2 += 32;
        let bw = (rw * 3 / 10).clamp(56, 92);
        l.before = R::new(rx, y2, bw, 52);
        l.after = R::new(rx + bw + 8, y2, rw - bw - 8, 52);
        y2 += 52 + 8;
        l.name = R::new(rx, y2, rw, 20);
        y2 += 20 + 10;
        for i in 0..2 {
            l.contrast[i] = R::new(rx, y2, rw, 40);
            y2 += 40;
        }
        y2 += 12;
        for i in 0..3 {
            l.rows[i] = R::new(rx, y2, rw, SW_STEP);
            y2 += SW_STEP;
        }
        y2 += 8;
        l.harmony = R::new(rx, y2, rw, CHIP_H);
        y2 += CHIP_H + 4;
        l.ramp = R::new(rx, y2, rw, SW_STEP);
        y2 += SW_STEP;
        // copy-as and the colour-blind preview: under both columns when the picker is wide, else at the end of the stack
        let mut y3 = if wide { left_end.max(y2) } else { y2 + 6 };
        l.copy = R::new(r.x, y3, r.w, CHIP_H);
        y3 += CHIP_H + 8;
        l.sight = R::new(r.x, y3, r.w, CHIP_H);
        y3 += CHIP_H;
        l.total = y3 - r.y;
        l
    }

    /// every rectangle, for the tests
    #[cfg(test)]
    fn all(&self) -> Vec<R> {
        let mut v = vec![self.square, self.hue, self.model, self.hex, self.copy, self.sight, self.captions, self.before, self.after, self.name, self.harmony, self.ramp];
        v.extend(self.alpha);
        v.extend(self.chans);
        v.extend(self.contrast);
        v.extend(self.rows);
        v
    }
}

/// the height of the picker in a column `w` wide: what `draw` returns and the window or the Settings page must leave for it
pub fn height(w: i32, alpha_on: bool) -> i32 {
    Layout::new(R::new(0, 0, w, 0), alpha_on).total
}

/// the widest and the least wide this picker is made for (a window of its own takes the wide one)
pub const WIDE_W: i32 = 780;
pub const HEIGHT: i32 = 446;

// ---------------------------------------------------------------- shapes
// Round things are drawn by the canvas's per-pixel rounded fill (never by the pixel look's notched box, which is square in Orbit): a disc is a
// rounded rectangle whose radius is half its side, a ring is a bigger disc with a smaller one cut by colour

fn disc<A: Action>(ui: &mut Ui<A>, r: R, c: C) {
    crate::pickshape::disc(ui, r, c);
}

fn plate<A: Action>(ui: &mut Ui<A>, r: R, rad: i32, fill: C, line: C) {
    crate::pickshape::fill(ui, r, rad, line);
    let i = R::new(r.x + 1, r.y + 1, r.w - 2, r.h - 2);
    if i.w > 0 && i.h > 0 {
        crate::pickshape::fill(ui, i, (rad - 1).max(0), fill);
    }
}

/// the radius of corners of the look: the token radii in a round look, none in the pixel looks
fn radius<A: Action>(ui: &Ui<A>, k: i32) -> i32 {
    if ui.flat() {
        k
    } else {
        2
    }
}

/// the premultiplied pixel of colour `c` with coverage `k`
fn premul(c: Rgba, k: f32) -> u32 {
    let a = (c[3] as f32 * k).round();
    let m = |v: u8| (v as f32 * a / 255.0).round() as u32;
    (a as u32) << 24 | m(c[0]) << 16 | m(c[1]) << 8 | m(c[2])
}

/// coverage of the pixel (x, y) by a rounded rectangle w x h with radius rad
fn coverage(x: i32, y: i32, w: i32, h: i32, rad: i32) -> f32 {
    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let rf = rad as f32;
    let (qx, qy) = ((px - hw).abs() - (hw - rf), (py - hh).abs() - (hh - rf));
    let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rf;
    (0.5 - d).clamp(0.0, 1.0)
}

/// a picture of `w` x `h` with rounded corners, painted by `at(x, y)`
fn shaped<A: Action>(ui: &mut Ui<A>, r: R, rad: i32, at: &dyn Fn(i32, i32) -> Rgba) {
    let rad = rad.min(r.w / 2).min(r.h / 2).max(0);
    let mut px = Vec::with_capacity((r.w * r.h).max(0) as usize);
    for y in 0..r.h {
        for x in 0..r.w {
            px.push(premul(at(x, y), coverage(x, y, r.w, r.h, rad)));
        }
    }
    crate::pickshape::picture(ui, &px, r);
}

/// the 1 px hairline round the picture (an inside ring in the border colour)
fn hair<A: Action>(ui: &mut Ui<A>, r: R, rad: i32, c: C) {
    crate::pickshape::ring(ui, r, rad, 1, c);
}

/// the two greys of the transparency checker, drawn from the theme (a light and a dark step of its own surface), not fixed colours
fn checker_at(t: &crate::theme::Theme, x: i32, y: i32) -> Rgb {
    let on = ((x / 6) + (y / 6)) & 1 == 0;
    let c = if on { t.text_faint } else { t.surface_hi };
    [(c.0 >> 16) as u8, (c.0 >> 8) as u8, c.0 as u8]
}

fn over_checker(t: &crate::theme::Theme, x: i32, y: i32, c: Rgba) -> Rgba {
    if c[3] == 255 {
        return c;
    }
    let b = checker_at(t, x, y);
    let a = c[3] as f32 / 255.0;
    let m = |f: u8, g: u8| (f as f32 * a + g as f32 * (1.0 - a)).round() as u8;
    [m(c[0], b[0]), m(c[1], b[1]), m(c[2], b[2]), 255]
}

/// a chip of a colour (the alpha shown over a checker)
fn chip<A: Action>(ui: &mut Ui<A>, r: R, rad: i32, c: Rgba) {
    let t = ui.t;
    shaped(ui, r, rad, &|x, y| over_checker(&t, x, y, c));
    hair(ui, r, rad, t.border);
}

/// the handle of a strip or of the square: a ring in the ink of the look over a soft shadow, the colour it picks inside
fn knob<A: Action>(ui: &mut Ui<A>, cx: i32, cy: i32, fill: C, focused: bool) {
    let t = ui.t;
    let k = KNOB;
    let r = R::new(cx - k / 2, cy - k / 2, k, k);
    if focused {
        disc(ui, R::new(r.x - 3, r.y - 3, k + 6, k + 6), t.red);
    }
    disc(ui, R::new(r.x - 1, r.y, k + 2, k + 2), t.shade.alpha(0.35));
    disc(ui, r, t.text_hi);
    disc(ui, R::new(r.x + 3, r.y + 3, k - 6, k - 6), fill);
}

/// a horizontal strip: a rounded track painted by `colour_at`, a knob at `v`. The knob's centre runs over the track less half a knob each side,
/// so it never hangs over an end; the zone returned is that run (the caller registers it, and `Picker::drag` maps the pointer on it)
fn strip<A: Action>(ui: &mut Ui<A>, row: R, v: f32, colour_at: &dyn Fn(f32) -> Rgba, focused: bool, alpha_strip: bool) -> R {
    let t = ui.t;
    let track = R::new(row.x, row.cy() - TRACK / 2, row.w, TRACK);
    let run = R::new(row.x + KNOB / 2, row.y, row.w - KNOB, row.h);
    let span = (run.w - 1).max(1) as f32;
    shaped(ui, track, TRACK / 2, &|x, y| {
        let f = ((x - KNOB / 2) as f32 / span).clamp(0.0, 1.0);
        let c = colour_at(f);
        if alpha_strip { over_checker(&t, x, y, c) } else { c }
    });
    hair(ui, track, TRACK / 2, t.border);
    let cx = run.x + (v.clamp(0.0, 1.0) * (run.w - 1) as f32).round() as i32;
    let at = colour_at(v);
    let shown = over_checker(&t, 0, 0, at);
    knob(ui, cx, row.cy(), cc([shown[0], shown[1], shown[2]]), focused);
    run
}

/// a chip button (a pill): the choice that is on has the accent tile, the others a quiet plate that lights under the pointer
fn pill<A: Action>(ui: &mut Ui<A>, r: R, label: &str, on: bool, act: A) {
    let t = ui.t;
    let hov = ui.hover(r);
    let tk = Tokens::of_theme(&t, tokens::ORBIT_RADIUS);
    let rad = radius(ui, r.h / 2);
    let (fill, line) = if on { (tk.tile_on_fill, tk.tile_on_border) } else if hov { (t.surface_hi, t.border) } else { (t.surface, t.border.alpha(0.55)) };
    plate(ui, r, rad, fill, line);
    ui.cv.text_center(ui.f, SMALL, r, label, if on { t.text_hi } else if hov { t.text_hi } else { t.text });
    ui.note(crate::a11y::Role::Button, label, "", r, on, on, true, 0.0);
    ui.zone(r, act, Cur::Pointer);
}

/// round swatches in a row: the one that is the current colour wears a ring, the one under the pointer a lighter one
fn swatches<A: Action>(ui: &mut Ui<A>, x: i32, y: i32, src: u8, list: &[Rgb], cur: Rgb, mk: &dyn Fn(Part) -> A) {
    let t = ui.t;
    for (i, c) in list.iter().take(MAX_SWATCHES).enumerate() {
        let r = R::new(x + i as i32 * SW_STEP, y + (SW_STEP - SW) / 2, SW, SW);
        let hov = ui.hover(r);
        let on = *c == cur;
        if on || hov {
            disc(ui, R::new(r.x - 3, r.y - 3, SW + 6, SW + 6), if on { t.red } else { t.border });
            disc(ui, R::new(r.x - 1, r.y - 1, SW + 2, SW + 2), t.panel);
        }
        disc(ui, r, cc(*c));
        hair(ui, R::new(r.x, r.y, SW, SW), SW / 2, t.border.alpha(0.6));
        ui.note(crate::a11y::Role::Button, &colour::hex([c[0], c[1], c[2], 255]), "", r, false, on, true, 0.0);
        ui.zone(R::new(r.x - 2, r.y - 2, SW + 4, SW + 4), mk(Part::Swatch(src, i as u8)), Cur::Pointer);
    }
}

fn grade_ink(t: &crate::theme::Theme, g: Grade) -> C {
    match g {
        Grade::Text => t.ok,
        Grade::Icon => t.warn,
        Grade::Fail => t.err,
    }
}

/// a 16 px line glyph (14 px pixel glyph in the pixel looks) centred in `cell`
fn glyph<A: Action>(ui: &mut Ui<A>, name: &str, cell: R, c: C) {
    if ui.flat() {
        ui.cv.icon_px(name, cell.x + (cell.w - 16) / 2, cell.y + (cell.h - 16) / 2, 16, c);
    } else {
        ui.cv.icon(name, cell.x + (cell.w - 14) / 2, cell.y + (cell.h - 14) / 2, 2, c);
    }
}

/// a quiet caption in the label column
fn caption<A: Action>(ui: &mut Ui<A>, x: i32, row: R, text: &str) {
    let c = ui.t.text_dim;
    ui.text_in(SMALL, R::new(x, row.y, LABEL_W, row.h), text, c);
}

const SMALL: crate::font::Face = font::PX;

/// draw the picker in `r` (its height is `height(r.w, alpha_on)`): returns the height used
pub fn draw<A: Action>(ui: &mut Ui<A>, r: R, p: &mut Picker, x: &Texts, focused: bool, mk: &dyn Fn(Part) -> A) -> i32 {
    let t = ui.t;
    let l = Layout::new(r, p.alpha_on);
    let cur = p.rgb();
    let val = p.value();
    let pf = p.focus;
    let focus_on = move |part: Part| focused && pf == part;
    let tk = Tokens::of_theme(&t, tokens::ORBIT_RADIUS);
    let rad_md = radius(ui, tk.radii.md);
    // ── the square
    let img = p.square_img(l.square.w, l.square.h, t.surface, rad_md).clone_view();
    crate::pickshape::picture(ui, &img.px, l.square);
    hair(ui, l.square, rad_md, if focus_on(Part::Square) { t.red } else { t.border });
    let (fx, fy) = p.square_xy();
    let (kx, ky) = (l.square.x + (fx * (l.square.w - 1) as f32).round() as i32, l.square.y + (fy * (l.square.h - 1) as f32).round() as i32);
    knob(ui, kx, ky, cc(cur), focus_on(Part::Square));
    ui.zone(l.square, mk(Part::Square), Cur::Pointer);
    ui.note(crate::a11y::Role::Slider, "colour", &colour::hex(val), l.square, false, false, true, fx);
    // ── hue and alpha
    let hue_chan = if p.model == Model::Hsv { 0 } else { 2 };
    let hv = p.chan(hue_chan).0;
    {
        let pp: &Picker = p;
        let z = strip(ui, l.hue, hv, &|f| { let c = strip_colour(pp, Part::Hue, f); [c[0], c[1], c[2], 255] }, focus_on(Part::Hue), false);
        ui.zone(z, mk(Part::Hue), Cur::Pointer);
    }
    if let Some(ar) = l.alpha {
        let cur_rgb = cur;
        let z = strip(ui, ar, p.alpha as f32 / 255.0, &|f| [cur_rgb[0], cur_rgb[1], cur_rgb[2], (f * 255.0).round() as u8], focus_on(Part::Alpha), true);
        ui.zone(z, mk(Part::Alpha), Cur::Pointer);
    }
    // ── model switch and the hex field
    {
        let m = l.model;
        let rad = radius(ui, m.h / 2);
        plate(ui, m, rad, t.surface, t.border.alpha(0.55));
        let half = m.w / 2;
        for (i, label) in [x.model_hsv, x.model_oklch].iter().enumerate() {
            let cell = R::new(m.x + 3 + i as i32 * (half - 3), m.y + 3, half - 3, m.h - 6);
            let on = (p.model == Model::Hsv) == (i == 0);
            let hov = ui.hover(cell);
            if on {
                crate::pickshape::fill(ui, cell, radius(ui, cell.h / 2), tk.tile_on_fill);
                hair(ui, cell, radius(ui, cell.h / 2), tk.tile_on_border);
            }
            ui.cv.text_center(ui.f, SMALL, cell, label, if on || hov { t.text_hi } else { t.text });
            ui.note(crate::a11y::Role::Button, label, "", cell, on, on, true, 0.0);
            ui.zone(cell, mk(Part::Model(i as u8)), Cur::Pointer);
        }
        let hf = l.hex;
        let fr = radius(ui, hf.h / 2);
        let bad = !p.hex_ok();
        let fo = focus_on(Part::Hex);
        plate(ui, hf, fr, t.code_bg, if bad { t.err } else if fo { t.red } else { t.border.alpha(0.55) });
        ui.note(crate::a11y::Role::TextInput, "hex", &p.hex.text, hf, false, fo, true, 0.0);
        ui.field_text(R::new(hf.x + 14, hf.y, hf.w - 28, hf.h), &p.hex, "#rrggbb", fo, false, Some((t.text_faint, t.red)));
        ui.zone(hf, mk(Part::Hex), Cur::Text);
    }
    // ── the three channel strips with their numbers
    let names = if p.model == Model::Hsv { x.chans_hsv } else { x.chans_oklch };
    for i in 0..3u8 {
        let row = l.chans[i as usize];
        let (v, range) = p.chan(i);
        let nw = 46;
        ui.text_in(SMALL, R::new(row.x, row.y, LABEL_W - 20, row.h), names[i as usize], t.text_dim);
        let tr = R::new(row.x + LABEL_W - 20, row.y, row.w - (LABEL_W - 20) - nw - 6, row.h);
        let pp: &Picker = p;
        let z = strip(ui, tr, v, &|f| { let c = strip_colour(pp, Part::Chan(i), f); [c[0], c[1], c[2], 255] }, focus_on(Part::Chan(i)), false);
        ui.zone(z, mk(Part::Chan(i)), Cur::Pointer);
        let txt = if range == 100.0 { format!("{:.0}", v * range) } else if p.model == Model::Oklch && i == 1 { format!("{:.2}", v * colour::MAX_CHROMA) } else { format!("{:.0}°", v * range) };
        ui.text_right(SMALL, R::new(row.right() - nw, row.y, nw, row.h), &txt, t.text);
    }
    if p.mapped {
        ui.text_right(SMALL, R::new(l.hex.x - 40, l.model.y, 36, l.model.h), "!", t.warn);
    }
    // ── the colours column: after and before, the name, the pipette
    ui.text_in(SMALL, R::new(l.before.x, l.captions.y, l.before.w, l.captions.h), x.before, t.text_dim);
    ui.text_in(SMALL, R::new(l.after.x, l.captions.y, l.after.w - 36, l.captions.h), x.after, t.text_dim);
    {
        let pr = l.pipette;
        let hov = ui.hover(pr);
        disc(ui, pr, if hov { t.surface_hi } else { t.surface });
        hair(ui, pr, pr.h / 2, if hov { t.red } else { t.border.alpha(0.55) });
        glyph(ui, "pipette", pr, if hov { t.text_hi } else { t.text });
        ui.note(crate::a11y::Role::Button, "pipette", "", pr, false, false, true, 0.0);
        ui.zone(pr, mk(Part::Pipette), Cur::Pointer);
    }
    let rad_chip = radius(ui, tk.radii.md);
    chip(ui, l.after, rad_chip, val);
    ui.text_center_ink(l.after, &colour::hex(val), colour::over(val, p.bg));
    chip(ui, l.before, rad_chip, p.before);
    if ui.hover(l.before) {
        hair(ui, l.before, rad_chip, t.red);
    }
    ui.zone(l.before, mk(Part::Revert), Cur::Pointer);
    ui.text_in(font::bold(14), l.name, x.name, t.text_hi);
    // ── the contrast check: the colour as text on the surface, and the surface's text on the colour; the fix sits on the first row, right
    let shown = colour::over(val, p.bg);
    let r1 = colour::contrast(shown, p.bg);
    let r2 = colour::contrast(p.fg, shown);
    for (i, (label, ratio)) in [(x.text_on, r1), (x.on_text, r2)].iter().enumerate() {
        let row = l.contrast[i];
        let g = colour::grade(*ratio);
        let verdict = match g {
            Grade::Text => x.ok,
            Grade::Icon => x.icons_only,
            Grade::Fail => x.low,
        };
        let ink = grade_ink(&t, g);
        disc(ui, R::new(row.x + 1, row.y + 6, 8, 8), ink);
        ui.text_in(SMALL, R::new(row.x + 18, row.y, row.w - 18, 20), &format!("{label}  {ratio:.1}:1"), t.text);
        ui.text_in(SMALL, R::new(row.x + 18, row.y + 19, row.w - 18, 20), verdict, ink);
    }
    if colour::grade(r1) != Grade::Text {
        let fw = ui.w(SMALL, x.fix) + 24;
        pill(ui, R::new(l.contrast[0].right() - fw, l.contrast[0].y + 17, fw, 22), x.fix, false, mk(Part::Fix));
    }
    // ── palettes
    let rows: [(&str, u8, &Vec<Rgb>); 3] = [(x.recent, 0, &p.recent), (x.saved, 1, &p.saved), (x.wall, 2, &p.wall)];
    for (k, (label, src, list)) in rows.iter().enumerate() {
        let row = l.rows[k];
        caption(ui, row.x, R::new(row.x, row.y, row.w, row.h), label);
        if list.is_empty() && *src != 1 {
            ui.text_in(SMALL, R::new(row.x + LABEL_W, row.y, row.w - LABEL_W, row.h), "—", t.text_faint);
        }
        swatches(ui, row.x + LABEL_W, row.y, *src, list, cur, mk);
        if *src == 1 {
            let at = row.x + LABEL_W + list.len().min(MAX_SWATCHES) as i32 * SW_STEP;
            let on = p.saved.contains(&cur);
            let sw = ui.w(SMALL, x.save) + 24;
            if at + sw <= row.right() {
                pill(ui, R::new(at, row.y + (row.h - 24) / 2, sw, 24), x.save, on, mk(Part::Save));
            }
        }
    }
    // ── harmony: one pill that names the kind (a click goes to the next) and the colours it gives; then the shades
    let hn = colour::HARMONIES.len();
    caption(ui, l.harmony.x, l.harmony, x.harmony);
    let kind = x.harmonies[p.harmony.min(hn - 1)];
    let kw = (0..hn).map(|i| ui.w(SMALL, x.harmonies[i])).max().unwrap_or(60) + 40;
    let kr = R::new(l.harmony.x + LABEL_W, l.harmony.y + (l.harmony.h - 26) / 2, kw, 26);
    pill(ui, kr, kind, false, mk(Part::Harm(((p.harmony + 1) % hn) as u8)));
    glyph(ui, "chevron-right", R::new(kr.right() - 26, kr.y, 22, kr.h), ui.t.text_dim);
    let hs: Vec<Rgb> = colour::harmony(cur, colour::HARMONIES[p.harmony.min(hn - 1)]);
    swatches(ui, kr.right() + 8, l.harmony.y + (l.harmony.h - SW_STEP) / 2, 3, &hs, cur, mk);
    caption(ui, l.ramp.x, l.ramp, x.ramp);
    let ramp = colour::ramp(cur, 7);
    swatches(ui, l.ramp.x + LABEL_W, l.ramp.y, 4, &ramp, cur, mk);
    // ── copy as, and the colour-blind preview
    caption(ui, l.copy.x, l.copy, x.copy);
    let mut cx = l.copy.x + LABEL_W;
    for (i, f) in colour::FORMATS.iter().enumerate() {
        let name = match f {
            Format::Hex => "hex",
            Format::Rgb => "rgb",
            Format::Hsl => "hsl",
            Format::Oklch => "oklch",
        };
        let w = ui.w(SMALL, name) + 22;
        pill(ui, R::new(cx, l.copy.y, w, l.copy.h), name, false, mk(Part::Copy(i as u8)));
        cx += w + 6;
    }
    caption(ui, l.sight.x, l.sight, x.sight);
    let mut vx = l.sight.x + LABEL_W;
    for i in 0..4u8 {
        let w = ui.w(SMALL, x.sights[i as usize]) + 22;
        pill(ui, R::new(vx, l.sight.y, w, l.sight.h), x.sights[i as usize], p.vision == i, mk(Part::Vision(i)));
        vx += w + 6;
    }
    if p.vision > 0 {
        let v = [Vision::Protan, Vision::Deutan, Vision::Tritan][(p.vision - 1) as usize];
        let seen = colour::simulate(cur, v);
        chip(ui, R::new(vx + 6, l.sight.y, 48, l.sight.h), l.sight.h / 2, [seen[0], seen[1], seen[2], 255]);
    }
    l.total
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    fn inside_and_apart(w: i32, alpha: bool) {
        let l = Layout::new(R::new(10, 20, w, 0), alpha);
        let all = l.all();
        for a in &all {
            assert!(a.x >= 10 && a.right() <= 10 + w && a.y >= 20 && a.bottom() <= 20 + l.total, "{a:?} is outside {w}x{}", l.total);
        }
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y, "{a:?} overlaps {b:?} at width {w}");
            }
        }
        assert_eq!(height(w, alpha), l.total);
    }

    #[test]
    fn every_rectangle_fits_and_none_overlaps() {
        for w in [420, 520, 619, 620, 700, 780, 840, 1000] {
            for alpha in [false, true] {
                inside_and_apart(w, alpha);
            }
        }
    }

    #[test]
    fn the_constant_is_the_wide_height() {
        assert_eq!(height(WIDE_W, true), HEIGHT);
        assert!(height(WIDE_W, false) < HEIGHT);
    }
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
