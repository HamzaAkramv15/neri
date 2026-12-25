// Прилипание окон: куда попадёт окно, если отпустить заголовок у края экрана. Чистая геометрия, без Wayland:
// тесты считают 16:9, 21:9, 16:10 и портрет, с баром и без. Края: влево/вправо — половина, вверх по
// середине — во весь экран, углы — четверть; на портретном экране «половины» идут сверху и снизу.

use crate::gfx::R;

/// насколько близко к краю рабочей области должен быть указатель (px)
pub const EDGE: i32 = 6;
/// длина угловой зоны вдоль края (px): в ней вместо половины — четверть
pub const CORNER: i32 = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Left,
    Right,
    Top,
    Bottom,
    Max,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// трети (только из выбора раскладки при наведении на «развернуть», не от края)
    LeftThird,
    MidThird,
    RightThird,
    LeftTwoThirds,
    RightTwoThirds,
}

/// какая зона под указателем: `area` — рабочая область (без бара), (px, py) — указатель в тех же координатах;
/// указатель над баром у верхнего края считается краем
pub fn zone_at(area: R, px: f64, py: f64) -> Option<Zone> {
    if area.empty() {
        return None;
    }
    let (x, y) = (px.round() as i32, py.round() as i32);
    let l = x <= area.x + EDGE;
    let r = x >= area.right() - 1 - EDGE;
    let t = y <= area.y + EDGE;
    let b = y >= area.bottom() - 1 - EDGE;
    let in_x = |c: bool, from_left: bool| c && if from_left { x <= area.x + CORNER } else { x >= area.right() - 1 - CORNER };
    let in_y = |c: bool, from_top: bool| c && if from_top { y <= area.y + CORNER } else { y >= area.bottom() - 1 - CORNER };
    // углы: у одного края и в угловой полосе другого
    let tl = (t && in_x(true, true)) || (l && in_y(true, true));
    let tr = (t && in_x(true, false)) || (r && in_y(true, true));
    let bl = (b && in_x(true, true)) || (l && in_y(true, false));
    let br = (b && in_x(true, false)) || (r && in_y(true, false));
    if tl {
        return Some(Zone::TopLeft);
    }
    if tr {
        return Some(Zone::TopRight);
    }
    if bl {
        return Some(Zone::BottomLeft);
    }
    if br {
        return Some(Zone::BottomRight);
    }
    let portrait = area.h > area.w * 6 / 5;
    if t {
        return Some(Zone::Max);
    }
    if l || r {
        return Some(if portrait {
            if y < area.cy() { Zone::Top } else { Zone::Bottom }
        } else if l {
            Zone::Left
        } else {
            Zone::Right
        });
    }
    None
}

/// прямоугольник зоны (вместе с заголовком окна); `gap` — отступ от краёв и между соседними зонами
pub fn zone_rect(area: R, z: Zone, gap: i32) -> R {
    let a = area.inset(gap.max(0));
    let g = gap.max(0);
    let hw = (a.w - g) / 2;
    let hh = (a.h - g) / 2;
    let third = (a.w - 2 * g) / 3;
    let (rx, ry) = (a.x + hw + g, a.y + hh + g);
    let (rw, rh) = (a.w - hw - g, a.h - hh - g);
    match z {
        Zone::Max => a,
        Zone::Left => R::new(a.x, a.y, hw, a.h),
        Zone::Right => R::new(rx, a.y, rw, a.h),
        Zone::Top => R::new(a.x, a.y, a.w, hh),
        Zone::Bottom => R::new(a.x, ry, a.w, rh),
        Zone::TopLeft => R::new(a.x, a.y, hw, hh),
        Zone::TopRight => R::new(rx, a.y, rw, hh),
        Zone::BottomLeft => R::new(a.x, ry, hw, rh),
        Zone::BottomRight => R::new(rx, ry, rw, rh),
        Zone::LeftThird => R::new(a.x, a.y, third, a.h),
        Zone::MidThird => R::new(a.x + third + g, a.y, third, a.h),
        Zone::RightThird => R::new(a.x + 2 * (third + g), a.y, a.w - 2 * (third + g), a.h),
        Zone::LeftTwoThirds => R::new(a.x, a.y, 2 * third + g, a.h),
        Zone::RightTwoThirds => R::new(a.x + third + g, a.y, a.w - third - g, a.h),
    }
}

/// раскладки выбора при наведении на «развернуть»: каждая — набор зон, которые вместе заполняют рабочую область. На портретном экране
/// половины идут сверху и снизу, трети не предлагаются (узко)
pub fn layouts(portrait: bool) -> Vec<Vec<Zone>> {
    use Zone::*;
    if portrait {
        vec![vec![Top, Bottom], vec![TopLeft, TopRight, BottomLeft, BottomRight]]
    } else {
        vec![vec![Left, Right], vec![LeftThird, MidThird, RightThird], vec![LeftTwoThirds, RightThird], vec![LeftThird, RightTwoThirds], vec![TopLeft, TopRight, BottomLeft, BottomRight]]
    }
}

/// место самого окна внутри зоны: сверху остаётся полоса заголовка
pub fn client_rect(zone: R, title_h: i32) -> R {
    R::new(zone.x, zone.y + title_h, zone.w, (zone.h - title_h).max(1))
}

/// следующая зона по стрелке при Super+стрелка: из свободного положения — половина, из половины — четверть/край
pub fn step(cur: Option<Zone>, dir: char) -> Option<Zone> {
    use Zone::*;
    Some(match (cur, dir) {
        (None, 'l') => Left,
        (None, 'r') => Right,
        (None, 'u') => Max,
        (Some(Max), 'l') => Left,
        (Some(Max), 'r') => Right,
        (Some(Max), 'd') => return None,
        (Some(Left), 'u') => TopLeft,
        (Some(Left), 'd') => BottomLeft,
        (Some(Left), 'r') => return None,
        (Some(Right), 'u') => TopRight,
        (Some(Right), 'd') => BottomRight,
        (Some(Right), 'l') => return None,
        (Some(TopLeft), 'd') => BottomLeft,
        (Some(TopLeft), 'r') => TopRight,
        (Some(TopRight), 'd') => BottomRight,
        (Some(TopRight), 'l') => TopLeft,
        (Some(BottomLeft), 'u') => TopLeft,
        (Some(BottomLeft), 'r') => BottomRight,
        (Some(BottomRight), 'u') => TopRight,
        (Some(BottomRight), 'l') => BottomLeft,
        (Some(z), _) => z,
        (None, _) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shapes() -> Vec<(&'static str, R)> {
        vec![
            ("16:9", R::new(0, 0, 1920, 1080)),
            ("21:9", R::new(0, 0, 2560, 1080)),
            ("16:10", R::new(0, 0, 1920, 1200)),
            ("portrait", R::new(0, 0, 1080, 1920)),
            ("16:9 with a 44 px bar on top", R::new(0, 44, 1920, 1036)),
            ("16:9 with a bar on the left", R::new(60, 0, 1860, 1080)),
        ]
    }

    #[test]
    fn every_flyout_layout_tiles_the_area_without_overlap_on_every_shape() {
        for (name, area) in shapes() {
            for gap in [0, 8] {
                for portrait in [area.h > area.w * 6 / 5, false] {
                    for lay in layouts(portrait) {
                        let rs: Vec<R> = lay.iter().map(|z| zone_rect(area, *z, gap)).collect();
                        for (i, a) in rs.iter().enumerate() {
                            assert!(a.w > 0 && a.h > 0 && a.x >= area.x && a.right() <= area.right() && a.y >= area.y && a.bottom() <= area.bottom(), "{name} {lay:?}: inside");
                            for b in &rs[i + 1..] {
                                assert!(a.inter(b).empty(), "{name} {lay:?} gap {gap}: zones overlap");
                            }
                        }
                        // together they cover the area minus the gaps: the biggest hole is the gap
                        let covered: i64 = rs.iter().map(|r| r.w as i64 * r.h as i64).sum();
                        let inner = area.inset(gap);
                        assert!(covered <= inner.w as i64 * inner.h as i64);
                        assert!(covered * 100 >= inner.w as i64 * inner.h as i64 * 90, "{name} {lay:?}: fills the area");
                    }
                }
            }
        }
    }

    #[test]
    fn halves_tile_the_area_without_overlap_or_holes() {
        for (name, a) in shapes() {
            for gap in [0, 8] {
                let l = zone_rect(a, Zone::Left, gap);
                let r = zone_rect(a, Zone::Right, gap);
                assert!(l.inter(&r).empty(), "{name}: halves overlap");
                assert_eq!(r.x - l.right(), gap, "{name}: the gap between halves");
                assert_eq!(l.x - a.x, gap, "{name}: outer gap left");
                assert_eq!(a.right() - r.right(), gap, "{name}: outer gap right");
                assert_eq!(l.h, r.h);
                let t = zone_rect(a, Zone::Top, gap);
                let b = zone_rect(a, Zone::Bottom, gap);
                assert_eq!(b.y - t.bottom(), gap, "{name}: gap between top and bottom");
                assert_eq!(a.bottom() - b.bottom(), gap);
            }
        }
    }

    #[test]
    fn quarters_are_the_halves_crossed() {
        for (name, a) in shapes() {
            let g = 6;
            let (tl, tr, bl, br) = (zone_rect(a, Zone::TopLeft, g), zone_rect(a, Zone::TopRight, g), zone_rect(a, Zone::BottomLeft, g), zone_rect(a, Zone::BottomRight, g));
            assert_eq!(tl.w, bl.w, "{name}");
            assert_eq!(tr.w, br.w, "{name}");
            assert_eq!(tl.h, tr.h, "{name}");
            assert_eq!(bl.h, br.h, "{name}");
            assert_eq!(tr.x - tl.right(), g, "{name}");
            assert_eq!(bl.y - tl.bottom(), g, "{name}");
            let m = zone_rect(a, Zone::Max, g);
            assert_eq!((tl.x, tl.y, br.right(), br.bottom()), (m.x, m.y, m.right(), m.bottom()), "{name}: the quarters fill the maximised rectangle");
        }
    }

    #[test]
    fn edges_and_corners() {
        for (name, a) in shapes() {
            let (cx, cy) = (a.x as f64 + a.w as f64 / 2.0, a.y as f64 + a.h as f64 / 2.0);
            assert_eq!(zone_at(a, cx, cy), None, "{name}: the middle is free");
            assert_eq!(zone_at(a, cx, a.y as f64 + 2.0), Some(Zone::Max), "{name}: top edge maximises");
            assert_eq!(zone_at(a, cx, a.bottom() as f64 - 1.0), None, "{name}: the bottom edge alone does nothing");
            assert_eq!(zone_at(a, a.x as f64, a.y as f64), Some(Zone::TopLeft), "{name}");
            assert_eq!(zone_at(a, a.right() as f64 - 1.0, a.y as f64), Some(Zone::TopRight), "{name}");
            assert_eq!(zone_at(a, a.x as f64, a.bottom() as f64 - 1.0), Some(Zone::BottomLeft), "{name}");
            assert_eq!(zone_at(a, a.right() as f64 - 1.0, a.bottom() as f64 - 1.0), Some(Zone::BottomRight), "{name}");
            let want_l = if a.h > a.w * 6 / 5 { Zone::Top } else { Zone::Left };
            assert_eq!(zone_at(a, a.x as f64 + 1.0, cy - 1.0), Some(want_l), "{name}: left edge");
        }
        // the pointer over the bar counts as the top edge
        let a = R::new(0, 44, 1920, 1036);
        assert_eq!(zone_at(a, 900.0, 10.0), Some(Zone::Max));
    }

    #[test]
    fn client_leaves_room_for_the_title() {
        let z = zone_rect(R::new(0, 44, 1920, 1036), Zone::Left, 8);
        let c = client_rect(z, 26);
        assert_eq!((c.x, c.w, c.bottom()), (z.x, z.w, z.bottom()));
        assert_eq!(c.y - z.y, 26);
    }

    #[test]
    fn arrows_walk_the_zones() {
        assert_eq!(step(None, 'l'), Some(Zone::Left));
        assert_eq!(step(Some(Zone::Left), 'u'), Some(Zone::TopLeft));
        assert_eq!(step(Some(Zone::TopLeft), 'r'), Some(Zone::TopRight));
        assert_eq!(step(Some(Zone::Left), 'r'), None);
        assert_eq!(step(Some(Zone::Max), 'd'), None);
    }
}
