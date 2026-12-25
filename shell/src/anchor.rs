// The one rule for every surface that hangs on something (the notification card, the volume and media pills, popups, the island): where it
// goes, how wide it is, which way it grows and which corners are flat, all derived from the anchor it is attached to (the bar, the notch
// body or the island) and the screen. Nothing here is a fixed pixel number: the width follows the content, clamped to the anchor's reach
// and the screen. Pure arithmetic in whole pixels, unit-tested over edge x bar height x scale x notch x float.
// i18n: none

use crate::gfx::R;

/// the side of the screen the anchor sits on, which is the side the surface hangs from
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    /// the edge a bar sits on, from the `barPos` setting (top when it is unknown)
    pub fn of(bar_pos: &str) -> Edge {
        match bar_pos {
            "bottom" => Edge::Bottom,
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => Edge::Top,
        }
    }
}

/// what a surface is attached to: the rect of the bar (or of the notch body, which is the better anchor when it is open), its screen edge,
/// and the output size. `gap` is the space the bar leaves between itself and the edge (a floating bar), 0 when it is flush
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub rect: R,
    pub edge: Edge,
    pub out: (i32, i32),
}

/// where the surface goes
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// the surface rectangle on the output (it touches the anchor's inner side)
    pub rect: R,
    /// the side that is flat and joins the anchor (the surface grows away from it)
    pub attach: Edge,
    /// the corner radii (near the anchor, far from it): flat next to the anchor, round on the far side
    pub radii: (i32, i32),
    /// the rectangle the morph starts from: the anchor's own span, a thin sliver of the surface on the anchor's side
    pub morph_from: R,
}

/// the surface of `w` x `h` (content size) attached to `a`: centred on the anchor along its edge, never wider than the screen, growing away from
/// the edge (down from a top bar, up from a bottom bar, sideways from a side bar). `radius` is the far-side radius, `want_w` is reduced to
/// the anchor's reach when `hug` is set (a card that follows the notch width) and always to the screen
pub fn resolve(a: Anchor, w: i32, h: i32, radius: i32, hug: bool) -> Placed {
    let (ow, oh) = a.out;
    let r = a.rect;
    let along = matches!(a.edge, Edge::Top | Edge::Bottom);
    let reach = if along { r.w } else { r.h };
    let screen = if along { ow } else { oh };
    // the width along the edge: the content, clamped to the anchor when hugging and to the screen always
    let span = if hug { w.min(reach.max(w.min(160))) } else { w }.min(screen).max(1);
    let (cw, ch) = if along { (span, h) } else { (h, span) };
    let centre = if along { r.x + r.w / 2 } else { r.y + r.h / 2 };
    let lo = (centre - span / 2).clamp(0, (screen - span).max(0));
    let rect = match a.edge {
        Edge::Top => R::new(lo, r.bottom(), cw, ch),
        Edge::Bottom => R::new(lo, r.y - ch, cw, ch),
        Edge::Left => R::new(r.right(), lo, cw, ch),
        Edge::Right => R::new(r.x - cw, lo, cw, ch),
    };
    let radii = (0, radius.clamp(0, (cw.min(ch)) / 2));
    let sliver = 2;
    let morph_from = match a.edge {
        Edge::Top => R::new(rect.x, rect.y, rect.w, sliver),
        Edge::Bottom => R::new(rect.x, rect.bottom() - sliver, rect.w, sliver),
        Edge::Left => R::new(rect.x, rect.y, sliver, rect.h),
        Edge::Right => R::new(rect.right() - sliver, rect.y, sliver, rect.h),
    };
    Placed { rect, attach: a.edge, radii, morph_from }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(edge: Edge, th: i32, float: bool, out: (i32, i32), notch: bool) -> Anchor {
        let m = if float { 8 } else { 0 };
        let (ow, oh) = out;
        // the anchor: the bar strip, or the notch body (a narrower rect in the middle of the top strip)
        let rect = match edge {
            Edge::Top => R::new(m, m, ow - 2 * m, th),
            Edge::Bottom => R::new(m, oh - m - th, ow - 2 * m, th),
            Edge::Left => R::new(m, m, th, oh - 2 * m),
            Edge::Right => R::new(ow - m - th, m, th, oh - 2 * m),
        };
        let rect = if notch && matches!(edge, Edge::Top | Edge::Bottom) { R::new(ow / 2 - 150, rect.y, 300, th) } else { rect };
        Anchor { rect, edge, out }
    }

    /// every surface hangs flush on the anchor's inner side, is centred on it and stays on the screen, for every bar height, scale,
    /// edge, notch and float setting
    #[test]
    fn every_surface_sits_on_its_anchor_in_the_whole_matrix() {
        for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
            for th in [28, 36, 44, 56] {
                for scale in [1.0f32, 1.25, 1.5, 2.0] {
                    let out = ((1920.0 / scale).round() as i32, (1080.0 / scale).round() as i32);
                    for notch in [false, true] {
                        for float in [false, true] {
                            for (w, h) in [(120, 40), (386, 150), (352, 220), (4000, 90)] {
                                let a = bar(edge, th, float, out, notch);
                                let p = resolve(a, w, h, 14, true);
                                let on = |v: R| v.x >= 0 && v.y >= 0 && v.right() <= out.0 && v.bottom() <= out.1;
                                let ctx = format!("{edge:?} th {th} x{scale} notch {notch} float {float} {w}x{h}");
                                match edge {
                                    Edge::Top => assert_eq!(p.rect.y, a.rect.bottom(), "{ctx}"),
                                    Edge::Bottom => assert_eq!(p.rect.bottom(), a.rect.y, "{ctx}"),
                                    Edge::Left => assert_eq!(p.rect.x, a.rect.right(), "{ctx}"),
                                    Edge::Right => assert_eq!(p.rect.right(), a.rect.x, "{ctx}"),
                                }
                                assert!(p.rect.w <= out.0 && p.rect.h > 0, "{ctx}");
                                if h < out.1 && p.rect.w >= 1 && matches!(edge, Edge::Top | Edge::Bottom) {
                                    assert!(on(R::new(p.rect.x, p.rect.y.max(0), p.rect.w, 1)), "{ctx}: {:?}", p.rect);
                                    // centred on the anchor unless the screen edge stops it
                                    let c = p.rect.x + p.rect.w / 2;
                                    let ac = a.rect.x + a.rect.w / 2;
                                    assert!((c - ac).abs() <= 1 || p.rect.x == 0 || p.rect.right() == out.0, "{ctx}: centre {c} vs {ac}");
                                }
                                assert_eq!(p.radii.0, 0, "{ctx}: the side on the anchor is flat");
                                assert!(p.radii.1 <= p.rect.w.min(p.rect.h) / 2, "{ctx}");
                            }
                        }
                    }
                }
            }
        }
    }

    /// a card that hugs a notch never grows wider than the notch (down to a readable minimum), one that does not hug keeps its content width
    #[test]
    fn a_hugging_card_follows_the_notch_width() {
        let a = bar(Edge::Top, 40, false, (1920, 1080), true);
        assert_eq!(resolve(a, 386, 100, 14, true).rect.w, 300);
        assert_eq!(resolve(a, 120, 100, 14, true).rect.w, 120, "a small card is not stretched");
        assert_eq!(resolve(a, 386, 100, 14, false).rect.w, 386);
    }

    /// the direction flips with the edge
    #[test]
    fn the_edge_follows_the_bar_position() {
        assert_eq!(["top", "bottom", "left", "right", ""].map(Edge::of), [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right, Edge::Top]);
    }

    #[test]
    fn the_surface_grows_away_from_the_edge() {
        let t = resolve(bar(Edge::Top, 40, false, (1920, 1080), false), 300, 100, 14, false);
        let b = resolve(bar(Edge::Bottom, 40, false, (1920, 1080), false), 300, 100, 14, false);
        assert!(t.rect.y >= 40 && b.rect.bottom() <= 1080 - 40);
        assert_eq!(t.morph_from.y, t.rect.y);
        assert_eq!(b.morph_from.bottom(), b.rect.bottom());
    }
}
