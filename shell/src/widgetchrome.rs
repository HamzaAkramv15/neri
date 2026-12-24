// The universal widget designs: every kind of widget offers the same ten designs (the classic one and nine more), so a clock is not richer than a
// note. A kind that draws a design itself (the clocks, the washi calendar, the vitals rings...) keeps its own drawing; for every other
// kind and design this module adds the chrome around the ordinary drawing: a typeface suited to the design and a frame (corner brackets, rules,
// a seal, a title tab...) in the widget's own colour. The content, the plate and the options stay the kind's own, so a widget with a
// design is still configured like any other (size, colour, text colour, font, plate, radius, border, shadow, opacity, blur, refresh).

use crate::config::Widget;
use crate::gfx::{BoxStyle, C, R};
use crate::theme::CLEAR;
use crate::ui::Ui;
use neri_px::font;

/// the designs every kind can wear (after the classic one); ids shared with the clock
pub const UNIVERSAL: &[(&str, &str)] = &[
    ("washi", "японский"),
    ("editorial", "газетный"),
    ("koku", "двойной час"),
    ("bigdate", "большая дата"),
    ("slab", "плита"),
    ("hud", "табло"),
    ("terminal", "терминал"),
    ("wasteland", "пустошь"),
    ("boxed", "в рамке"),
];

const CLASSIC: (&str, &str) = ("", "классический");

/// all designs of a kind: its own first (classic first), then the universal ones it does not have yet
pub fn designs_of(k: &crate::widgetkind::Kind) -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<(&'static str, &'static str)> = if k.designs.is_empty() { vec![CLASSIC] } else { k.designs.to_vec() };
    for d in UNIVERSAL {
        if !v.iter().any(|x| x.0 == d.0) {
            v.push(*d);
        }
    }
    v
}

/// does the kind draw this design itself (then the chrome stays out)
pub fn native(kind: &str, design: &str) -> bool {
    kind == "clock" && design != "boxed" || crate::widgetkind::get(kind).is_some_and(|k| k.designs.iter().any(|d| d.0 == design))
}

/// the typeface of a design for kinds that do not draw it themselves ("" = the widget's own / the shell's)
pub fn family(kind: &str, design: &str) -> &'static str {
    if native(kind, design) {
        return "";
    }
    match design {
        "washi" => "Noto Sans CJK JP",
        "editorial" => "Noto Serif",
        "slab" => "Neri Slab",
        "hud" | "terminal" => "Neri Mono",
        "wasteland" => "Neri Condensed",
        _ => "",
    }
}

/// one kanji for the seal of the washi design
fn seal(kind: &str) -> &'static str {
    match kind {
        "graph" | "net" | "vitals" | "fetch" | "uptime" | "battery" => "息",
        "media" | "lyrics" => "音",
        "weather" | "sky" => "空",
        "note" | "todo" | "agenda" | "quote" => "記",
        "bt" | "quick" | "script" => "技",
        "heatmap" => "草",
        "week" | "cal" | "year" | "world" | "countdown" | "clock" => "時",
        _ => "月",
    }
}

/// the chrome of design `w.design` over the finished drawing of a widget in the card `r`, colour `c` (the widget's own accent)
pub fn decorate(ui: &mut Ui, w: &Widget, r: R, c: C) {
    if w.design.is_empty() || native(&w.kind, &w.design) {
        return;
    }
    let t = ui.t;
    let name = (ui.tr)(crate::widgetkind::name(&w.kind)).to_string();
    let ink = c.alpha(0.9);
    let dim = c.alpha(0.45);
    match w.design.as_str() {
        "hud" => {
            // corner brackets and two ticks on the top edge
            let l = 14.min(r.w / 4);
            for (x, y, dx, dy) in [(r.x + 2, r.y + 2, 1, 1), (r.right() - 3, r.y + 2, -1, 1), (r.x + 2, r.bottom() - 3, 1, -1), (r.right() - 3, r.bottom() - 3, -1, -1)] {
                let hx = if dx > 0 { x } else { x - l + 1 };
                let vy = if dy > 0 { y } else { y - l + 1 };
                ui.cv.fill(R::new(hx, y, l, 2), ink);
                ui.cv.fill(R::new(x, vy, 2, l), ink);
            }
            for i in 0..3 {
                ui.cv.fill(R::new((r.x + r.w / 2) - 10 + i * 10, r.y + 2, 4, 2), dim);
            }
        }
        "terminal" => {
            // the title strip of a terminal window: three dots and the name as a prompt
            for (i, col) in [t.err, t.warn, t.ok].into_iter().enumerate() {
                ui.cv.pxbox(R::new(r.x + 8 + i as i32 * 9, r.y + 6, 6, 6), &BoxStyle { notch: 32, ..BoxStyle::new(col, CLEAR) });
            }
            let tag = format!("~/{}", name.to_lowercase());
            let tw = ui.f.width(font::px(12), &tag);
            ui.cv.text(ui.f, font::px(12), r.right() - tw - 10, r.y + 3, &tag, dim);
        }
        "editorial" => {
            // a thick and a thin rule on top, a thin rule at the bottom, the kind as small caps
            ui.cv.fill(R::new(r.x + 8, r.y + 3, r.w - 16, 2), ink);
            ui.cv.fill(R::new(r.x + 8, r.y + 7, r.w - 16, 1), dim);
            ui.cv.fill(R::new(r.x + 8, r.bottom() - 4, r.w - 16, 1), dim);
            let tag = name.to_uppercase();
            let tw = ui.f.width(font::px(11), &tag) + 10;
            ui.cv.fill(R::new((r.x + r.w / 2) - tw / 2, r.y + 1, tw, 8), t.bg.alpha(0.85));
            ui.cv.text_center(ui.f, font::px(11), R::new((r.x + r.w / 2) - tw / 2, r.y, tw, 10), &tag, ink);
        }
        "washi" => {
            // a thin vertical rule at the left and a red seal with one kanji at the top right
            ui.cv.fill(R::new(r.x + 5, r.y + 12, 1, r.h - 24), dim);
            let s = R::new(r.right() - 17, r.y + 3, 14, 14);
            ui.cv.pxbox(s, &BoxStyle { notch: 2, ..BoxStyle::new(t.err.alpha(0.85), CLEAR) });
            ui.cv.text_center(ui.f, font::jp(11), s, seal(&w.kind), t.on_accent);
        }
        "slab" => {
            // a heavy bar on the left edge and a solid tab with the name at the bottom right
            ui.cv.pxbox(R::new(r.x, r.y + 6, 6, r.h - 12), &BoxStyle { notch: 2, ..BoxStyle::new(ink, CLEAR) });
            let tag = name.to_uppercase();
            let tw = ui.f.width(font::px(11), &tag) + 12;
            let tr = R::new(r.right() - tw - 6, r.bottom() - 17, tw, 14);
            ui.cv.pxbox(tr, &BoxStyle { notch: 2, ..BoxStyle::new(ink, CLEAR) });
            ui.cv.text_center(ui.f, font::px(11), tr, &tag, t.on_accent);
        }
        "koku" => {
            // a ruler of ticks along the top and the bottom: twelve double hours
            for i in 0..13 {
                let x = r.x + 10 + (r.w - 21) * i / 12;
                let h = if i % 3 == 0 { 6 } else { 3 };
                ui.cv.fill(R::new(x, r.y + 2, 1, h), ink);
                ui.cv.fill(R::new(x, r.bottom() - 2 - h, 1, h), dim);
            }
        }
        "bigdate" => {
            // the day of the month, huge and faint, behind the lower right corner
            let d = format!("{}", crate::clock::local_now().day);
            let face = font::bold((r.h * 3 / 4).clamp(40, 160) as u16);
            let dw = ui.f.width(face, &d);
            ui.cv.text(ui.f, face, r.right() - dw - 8, r.bottom() - ui.f.line(face) + 6, &d, c.alpha(0.10));
        }
        "wasteland" => {
            // a worn double border with a rivet in each corner
            ui.cv.outline(R::new(r.x + 2, r.y + 2, r.w - 4, r.h - 4), dim, 1);
            ui.cv.outline(R::new(r.x + 5, r.y + 5, r.w - 10, r.h - 10), ink, 1);
            for (x, y) in [(r.x + 8, r.y + 8), (r.right() - 11, r.y + 8), (r.x + 8, r.bottom() - 11), (r.right() - 11, r.bottom() - 11)] {
                ui.cv.pxbox(R::new(x, y, 3, 3), &BoxStyle { notch: 32, ..BoxStyle::new(ink, CLEAR) });
            }
        }
        "boxed" => {
            // an inset frame with notched corners
            let f = R::new(r.x + 4, r.y + 4, r.w - 8, r.h - 8);
            ui.cv.pxbox(f, &BoxStyle { notch: 3, ..BoxStyle::new(CLEAR, ink) });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_offers_at_least_the_same_designs() {
        let most = crate::widgetkind::REGISTRY.iter().map(|k| designs_of(k).len()).max().unwrap();
        for k in crate::widgetkind::REGISTRY {
            let n = designs_of(k).len();
            assert!(n >= 10, "{} has {n} designs", k.id);
            assert!(n <= most);
            let v = designs_of(k);
            assert!(v.iter().enumerate().all(|(i, d)| v[i + 1..].iter().all(|o| o.0 != d.0)), "{} lists a design twice", k.id);
        }
    }

    #[test]
    fn the_chrome_stays_out_of_what_a_kind_draws_itself() {
        assert!(native("clock", "hud") && native("cal", "boxed") && native("quote", "editorial"));
        assert!(!native("graph", "hud") && !native("clock", "boxed"));
        assert_eq!(family("graph", "terminal"), "Neri Mono");
        assert_eq!(family("clock", "terminal"), "");
    }
}
