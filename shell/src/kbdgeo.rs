// Where the focused window is on the screen, worked out from niri's layout data (kbdcolor.rs uses it to let the window you work in lead).
//
// niri's IPC gives a tiled window its column and row and its tile size, but NOT its position on the screen (`tile_pos_in_workspace_view` is null for
// tiled windows: measured on this machine). The position follows from the scrolling layout: columns side by side with a gap, the focused column
// kept in view by the least scrolling (niri's `center-focused-column "never"`: a column that is already fully visible does not move the view), a
// lone column centred (`always-center-single-column`). The scroll offset is the one thing niri does not tell, so it is carried from call to call.

use crate::kbdlab::Region;

/// one tiled window of a workspace
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub col: u32,
    pub row: u32,
    pub w: f32,
    pub h: f32,
}

/// the gap between tiles and to the screen's edge (niri's `gaps`, 8 in Neri's configuration)
pub const GAP: f32 = 8.0;

/// the focused tile's place on a screen of `screen` logical pixels, as fractions of it, and the scroll offset to carry to the next call.
/// `focused` is its (column, row); `prev_off` the offset last time on this workspace (None: first time)
pub fn focused_region(tiles: &[Tile], focused: (u32, u32), screen: (f32, f32), prev_off: Option<f32>) -> Option<(Region, f32)> {
    let (sw, sh) = screen;
    if sw <= 0.0 || sh <= 0.0 || !tiles.iter().any(|t| (t.col, t.row) == focused) {
        return None;
    }
    let mut cols: Vec<u32> = tiles.iter().map(|t| t.col).collect();
    cols.sort_unstable();
    cols.dedup();
    // width of each column is its widest tile; x of a column from the left edge of the workspace
    let width_of = |c: u32| tiles.iter().filter(|t| t.col == c).map(|t| t.w).fold(0.0, f32::max);
    let mut x = GAP;
    let mut xs = vec![];
    for c in &cols {
        xs.push((*c, x, width_of(*c)));
        x += width_of(*c) + GAP;
    }
    let total = x;
    let (_, xf, wf) = *xs.iter().find(|(c, _, _)| *c == focused.0)?;
    let off = if cols.len() == 1 && wf < sw - 2.0 * GAP {
        // a lone column is centred
        xf - (sw - wf) / 2.0
    } else if total <= sw + 0.5 {
        // everything fits: no scrolling
        0.0
    } else {
        // the least scrolling that shows the focused column whole (with its gap)
        let mut o = prev_off.unwrap_or(0.0);
        if xf - GAP < o {
            o = xf - GAP;
        } else if xf + wf + GAP > o + sw {
            o = xf + wf + GAP - sw;
        }
        o.clamp(0.0, (total - sw).max(0.0))
    };
    // rows of the focused column stack from the top of the working area; the column fills it down to the bottom gap
    let mut rows: Vec<&Tile> = tiles.iter().filter(|t| t.col == focused.0).collect();
    rows.sort_by_key(|t| t.row);
    let stack: f32 = rows.iter().map(|t| t.h).sum::<f32>() + GAP * (rows.len() as f32 - 1.0);
    let top = sh - GAP - stack;
    let above: f32 = rows.iter().take_while(|t| t.row < focused.1).map(|t| t.h + GAP).sum();
    let ft = rows.iter().find(|t| t.row == focused.1)?;
    let (rx, ry) = (xf - off, top + above);
    let r = Region { x: (rx / sw).clamp(0.0, 1.0), y: (ry / sh).clamp(0.0, 1.0), w: (ft.w / sw).min(1.0), h: (ft.h / sh).min(1.0) };
    Some((r, off))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn half(col: u32) -> Tile {
        Tile { col, row: 1, w: 948.0, h: 1026.0 }
    }

    const SCREEN: (f32, f32) = (1920.0, 1080.0);

    #[test]
    fn a_full_width_column_is_the_whole_screen() {
        let t = [Tile { col: 1, row: 1, w: 1904.0, h: 1026.0 }];
        let (r, _) = focused_region(&t, (1, 1), SCREEN, None).unwrap();
        assert!((r.x - 8.0 / 1920.0).abs() < 0.002 && r.w > 0.98, "{r:?}");
    }

    #[test]
    fn a_lone_half_column_is_centred() {
        let (r, _) = focused_region(&[half(1)], (1, 1), SCREEN, None).unwrap();
        assert!((r.x + r.w / 2.0 - 0.5).abs() < 0.001, "centred: {r:?}");
    }

    #[test]
    fn two_columns_side_by_side_are_left_and_right() {
        let t = [half(1), half(2)];
        let (left, _) = focused_region(&t, (1, 1), SCREEN, None).unwrap();
        let (right, _) = focused_region(&t, (2, 1), SCREEN, None).unwrap();
        assert!(left.x < 0.01 && (left.x + left.w) < 0.51, "{left:?}");
        assert!(right.x > 0.49 && (right.x + right.w) > 0.98, "{right:?}");
    }

    #[test]
    fn the_view_scrolls_the_least_that_shows_the_focused_column() {
        let t = [half(1), half(2), half(3)];
        // focus moves right to column 3: it is off the screen, so the view scrolls until it sits at the right edge
        let (_, off0) = focused_region(&t, (1, 1), SCREEN, None).unwrap();
        let (r3, off3) = focused_region(&t, (3, 1), SCREEN, Some(off0)).unwrap();
        assert!(r3.x > 0.49 && r3.x + r3.w > 0.98, "column 3 at the right: {r3:?}");
        // back to column 2: fully visible already, the view does not move (column 2 stays on the left)
        let (r2, off2) = focused_region(&t, (2, 1), SCREEN, Some(off3)).unwrap();
        assert_eq!(off2, off3, "an already visible column does not scroll the view");
        assert!(r2.x < 0.01, "column 2 on the left: {r2:?}");
        // back to column 1: it is off to the left, the view scrolls back until it sits at the left edge
        let (r1, _) = focused_region(&t, (1, 1), SCREEN, Some(off2)).unwrap();
        assert!(r1.x < 0.01, "{r1:?}");
    }

    #[test]
    fn stacked_tiles_in_a_column_share_its_height() {
        let t = [Tile { col: 1, row: 1, w: 948.0, h: 509.0 }, Tile { col: 1, row: 2, w: 948.0, h: 509.0 }];
        let (top, _) = focused_region(&t, (1, 1), SCREEN, None).unwrap();
        let (bottom, _) = focused_region(&t, (1, 2), SCREEN, None).unwrap();
        assert!(top.y < bottom.y && (top.y + top.h) <= bottom.y + 0.001, "{top:?} {bottom:?}");
        assert!(bottom.y + bottom.h > 0.98, "the lower tile reaches the bottom: {bottom:?}");
    }

    #[test]
    fn an_unknown_focus_gives_nothing() {
        assert!(focused_region(&[half(1)], (5, 1), SCREEN, None).is_none());
        assert!(focused_region(&[], (1, 1), SCREEN, None).is_none());
    }
}
