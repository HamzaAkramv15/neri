// Line icons: our own set, drawn from compact vector data (lineicons.txt) on a 16-unit grid with a 1.5-unit stroke, round caps and joins.
// One line of the data is `name,alias,alias op;op;...` where an op is a letter and numbers:
//   l x y x y ...       open polyline (a stroke)          g x y x y ...      closed polygon outline (a stroke)
//   c cx cy r           ring                              d cx cy r          filled dot
//   a cx cy r a0 a1     arc, degrees clockwise from 3 o'clock (0 right, 90 down)
//   r x y w h rad       rounded-rectangle outline         f x y w h rad      filled rounded rectangle
// Strokes are centred on x.5 so that at 16 px a line is one pixel plus a soft quarter on each side; a coordinate that is a multiple of
// 0.5 is snapped at other sizes (to the nearest pixel centre, or to the nearest edge from 19 px on, when the stroke is two pixels), any
// other coordinate stays exactly where it is. The raster is the distance to the shapes (SDF), so edges are smooth at any size and any
// scale. A name that is not in the data is drawn by the caller as the pixel glyph (gfx::icon).

/// the glyphs: one per line
static DATA: &str = include_str!("lineicons.txt");

/// stroke width in grid units (1.5 of 16: 1.5 px at 16 px) and the least width in pixels, so that 12 px icons keep a line
const STROKE: f32 = 1.5;
const MIN_PX: f32 = 1.2;
/// from this stroke width in pixels (about 19 px icons) strokes sit on pixel edges, not centres
const EDGE_FROM: f32 = 1.75;

/// one shape of a glyph, in grid units
#[derive(Clone, Debug, PartialEq)]
pub enum P {
    Line(Vec<(f32, f32)>),
    Poly(Vec<(f32, f32)>),
    Ring(f32, f32, f32),
    Dot(f32, f32, f32),
    Arc(f32, f32, f32, f32, f32),
    Rect(f32, f32, f32, f32, f32),
    Fill(f32, f32, f32, f32, f32),
}

/// the data line of a glyph, by name or alias
fn line(name: &str) -> Option<&'static str> {
    DATA.lines().find(|l| l.split_once(' ').is_some_and(|(n, _)| n.split(',').any(|a| a == name)))
}

/// true when the line set has a glyph of this name
pub fn has(name: &str) -> bool {
    line(name).is_some()
}

/// every name (and alias) the line set draws
pub fn names() -> impl Iterator<Item = &'static str> {
    DATA.lines().filter_map(|l| l.split_once(' ')).flat_map(|(n, _)| n.split(','))
}

/// the first name of every glyph, one per glyph (the gallery draws these)
pub fn primary() -> impl Iterator<Item = &'static str> {
    DATA.lines().filter_map(|l| l.split_once(' ')).filter_map(|(n, _)| n.split(',').next())
}

/// shapes of a glyph by name
pub fn shapes(name: &str) -> Option<Vec<P>> {
    let (_, ops) = line(name)?.split_once(' ')?;
    let mut v = Vec::new();
    for op in ops.split(';') {
        let mut it = op.split_whitespace();
        let Some(k) = it.next() else { continue };
        let a: Vec<f32> = it.filter_map(|x| x.parse().ok()).collect();
        let pts = || a.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0], c[1])).collect::<Vec<_>>();
        match (k, a.len()) {
            ("l", n) if n >= 4 => v.push(P::Line(pts())),
            ("g", n) if n >= 6 => v.push(P::Poly(pts())),
            ("c", 3) => v.push(P::Ring(a[0], a[1], a[2])),
            ("d", 3) => v.push(P::Dot(a[0], a[1], a[2])),
            ("a", 5) => v.push(P::Arc(a[0], a[1], a[2], a[3], a[4])),
            ("r", 5) => v.push(P::Rect(a[0], a[1], a[2], a[3], a[4])),
            ("f", 5) => v.push(P::Fill(a[0], a[1], a[2], a[3], a[4])),
            _ => return None,
        }
    }
    Some(v)
}

fn seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let l2 = dx * dx + dy * dy;
    let t = if l2 == 0.0 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0) };
    ((px - ax - t * dx).powi(2) + (py - ay - t * dy).powi(2)).sqrt()
}

fn rrect(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (qx, qy) = ((px - cx).abs() - (w / 2.0 - r), (py - cy).abs() - (h / 2.0 - r));
    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
}

/// the snapping of a coordinate for a raster of `k` pixels per unit: a multiple of 0.5 goes to a pixel centre (half) or an edge (flip),
/// a whole one to an edge (fills), anything else stays
fn snap(v: f32, k: f32, flip: bool, edge_only: bool) -> f32 {
    let f = v - v.floor();
    let d = v * k;
    if !edge_only && (f - 0.5).abs() < 1e-3 {
        return if flip { d.round() } else { (d - 0.5).round() + 0.5 } / k;
    }
    if f < 1e-3 || f > 1.0 - 1e-3 {
        return d.round() / k;
    }
    v
}

/// where an icon of `inner` px starts inside a cell of `outer` px: the one centring of every icon (an odd leftover pixel goes right/down)
pub fn centre(outer: i32, inner: i32) -> i32 {
    (outer - inner).div_euclid(2)
}

/// glyphs whose visual mass is not where their ink box is: the offset (in 16-grid units) of the ink box centre that reads as centred.
/// A play triangle, a folded document and a speech bubble look centred by their weight, not by their box; the icon audit
/// (examples/icon_audit.rs) accepts exactly this offset for them and flags every other glyph that is more than half a pixel off
pub fn optical(name: &str) -> Option<(f32, f32)> {
    OPTICAL.iter().find(|(n, _, _)| *n == name).map(|(_, x, y)| (*x, *y))
}

const OPTICAL: &[(&str, f32, f32)] = &[
    // a play triangle sits on its base: its weight is a third of the way from the flat side, so the box leans right
    ("play", 1.1, 0.0),
    // the window-shade control is a bar at the top of its box on purpose
    ("shade", 0.0, -3.5),
    // a memory stick: the body is centred, the pins hang below it
    ("ram", 0.0, 1.0),
    // a speaker with fewer waves is lighter on the right: it keeps the speaker where the full one has it
    ("volume-low", -1.1, 0.0),
    ("volume-mid", -1.0, 0.0),
    // a pointer arrow leans to its tip
    ("cursor", -0.9, 0.3),
    ("mouse-pointer", -0.9, 0.3),
];

/// the state of a glyph: `level` 0..1 is how many waves, bars or how much battery shows, `swing` turns it about its top (a ringing bell)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct St {
    pub level: f32,
    pub swing: f32,
}

impl St {
    pub const FULL: St = St { level: 1.0, swing: 0.0 };

    /// a short key of the state for caches: whole 1/16 steps of the level, half degrees of the swing
    pub fn key(self) -> (i32, i32) {
        ((self.level.clamp(0.0, 1.0) * 16.0).round() as i32, (self.swing * 2.0).round() as i32)
    }
}

/// how much of shape `k` of a glyph shows at `level`: Wi-Fi bars (the dot stays), volume waves (the speaker stays)
fn weight(name: &str, k: usize, level: f32) -> f32 {
    if name == "battery" && k == 2 {
        return (level * 8.0).clamp(0.0, 1.0);
    }
    let (first, n) = match name {
        "wifi" => (0, 3),
        "speaker" | "volume-high" => (1, 2),
        "volume-mid" => (1, 1),
        _ => return 1.0,
    };
    if k < first || k >= first + n {
        return 1.0;
    }
    (level * n as f32 - (k - first) as f32).clamp(0.0, 1.0)
}

/// coverage 0..255 of a glyph in a size x size square (size is in device pixels)
pub fn coverage(name: &str, size: i32) -> Option<Vec<u8>> {
    coverage_st(name, size, St::FULL)
}

/// the same in a state; the battery fill grows with the level, a swing turns every shape about (8, 2), and while it turns nothing snaps
pub fn coverage_st(name: &str, size: i32, st: St) -> Option<Vec<u8>> {
    glyph(name, size, st, Sty::LINE)
}

/// how a glyph is drawn: the stroke (grid units, and the least in pixels), and what closed shapes do (`fill` 0 hollow, up to 1 solid; with
/// `knock` the open strokes cut through the solid shapes so a clock keeps its hands)
#[derive(Clone, Copy, Debug)]
struct Sty {
    stroke: f32,
    min_px: f32,
    fill: f32,
    knock: bool,
}

impl Sty {
    const LINE: Sty = Sty { stroke: STROKE, min_px: MIN_PX, fill: 0.0, knock: false };
}

/// the icon designs of the bar (Settings -> bar): one glyph set, eight drawings
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Design {
    /// the 1.5 px stroke of the line set
    Line,
    /// a 2 px stroke
    Bold,
    /// solid shapes, open strokes cut through them
    Filled,
    /// a small line glyph inside a ring
    Capsule,
    /// the glyph cut out of a solid disc
    Badge,
    /// the glyph cut out of a solid rounded square
    Tile,
    /// a medium stroke in a colour of its own for every kind of glyph (blue Wi-Fi, green battery, amber bell...)
    Tinted,
    /// a smaller line glyph with a solid status dot at its top right
    Dot,
}

/// every design in the order the picker shows them
pub const DESIGNS: [Design; 8] = [Design::Line, Design::Bold, Design::Filled, Design::Capsule, Design::Badge, Design::Tile, Design::Tinted, Design::Dot];

impl Design {
    /// the id in shell.json
    pub fn id(self) -> &'static str {
        match self {
            Design::Line => "line",
            Design::Bold => "bold",
            Design::Filled => "filled",
            Design::Capsule => "capsule",
            Design::Badge => "badge",
            Design::Tile => "tile",
            Design::Tinted => "tinted",
            Design::Dot => "dot",
        }
    }

    pub fn from_id(id: &str) -> Option<Design> {
        DESIGNS.iter().copied().find(|d| d.id() == id)
    }

    /// a design that draws its glyph inside a disc or ring a little larger than the cell (1 px each side)
    pub fn grows(self) -> bool {
        matches!(self, Design::Capsule | Design::Badge | Design::Tile)
    }
}

/// coverage of a glyph in a design: the same glyph data, drawn by the design's rules; the square is `size` (a design that grows draws the
/// disc or ring in the whole square and the glyph in an even smaller one in its middle, so `size` should be the cell plus 2)
pub fn coverage_design(name: &str, size: i32, st: St, d: Design) -> Option<Vec<u8>> {
    let sty = match d {
        Design::Line => return coverage_st(name, size, st),
        Design::Bold => Sty { stroke: 2.0, min_px: 2.0, ..Sty::LINE },
        Design::Filled => Sty { stroke: 2.0, min_px: 1.75, fill: 1.0, knock: true },
        Design::Tinted => Sty { stroke: 1.75, min_px: 1.5, ..Sty::LINE },
        Design::Capsule | Design::Badge | Design::Tile | Design::Dot => Sty::LINE,
    };
    match d {
        Design::Dot => {
            // the glyph a little smaller, low and to the left; the dot sits in the corner it leaves
            let inner = (((size as f32 * 0.82).round() as i32).max(8) & !1) | (size & 1);
            let g = glyph(name, inner, st, sty)?;
            let mut out = vec![0u8; (size * size) as usize];
            let off = size - inner;
            let r = (size as f32 * 0.17).max(1.6);
            let (cx, cy) = (size as f32 - r - 0.2, r + 0.2);
            for j in 0..size {
                for i in 0..size {
                    let (gx, gy) = (i, j - off);
                    let gv = if gx >= 0 && gy >= 0 && gx < inner && gy < inner { g[(gy * inner + gx) as usize] as f32 / 255.0 } else { 0.0 };
                    let d = ((i as f32 + 0.5 - cx).powi(2) + (j as f32 + 0.5 - cy).powi(2)).sqrt() - r;
                    // a clear ring of air around the dot so it never merges with the glyph
                    let dot = (0.5 - d).clamp(0.0, 1.0);
                    let air = if d < 1.3 { 0.0 } else { 1.0 };
                    out[(j * size + i) as usize] = ((gv * air).max(dot) * 255.0).round() as u8;
                }
            }
            Some(out)
        }
        Design::Capsule | Design::Badge | Design::Tile => {
            let inner = (((size as f32 * 0.64).round() as i32).max(8) & !1) | (size & 1);
            let g = glyph(name, inner, st, sty)?;
            let mut out = vec![0u8; (size * size) as usize];
            let off = centre(size, inner);
            let (c, k) = (size as f32 / 2.0, size as f32 / 14.0);
            let sw = (1.2 * k).max(1.0);
            let r = c - 0.5 - sw / 2.0 + 0.5;
            for j in 0..size {
                for i in 0..size {
                    let dist = (((i as f32 + 0.5 - c).powi(2) + (j as f32 + 0.5 - c).powi(2)).sqrt()).max(0.0);
                    let gi = (i - off, j - off);
                    let gv = if gi.0 >= 0 && gi.1 >= 0 && gi.0 < inner && gi.1 < inner { g[(gi.1 * inner + gi.0) as usize] as f32 / 255.0 } else { 0.0 };
                    let v = if d == Design::Capsule {
                        let ring = (0.5 - ((dist - r).abs() - sw / 2.0)).clamp(0.0, 1.0);
                        ring.max(gv)
                    } else {
                        let body = if d == Design::Tile {
                            let sd = rrect(i as f32 + 0.5, j as f32 + 0.5, 0.0, 0.0, size as f32, size as f32, size as f32 * 0.26);
                            (0.5 - sd).clamp(0.0, 1.0)
                        } else {
                            (0.5 - (dist - c)).clamp(0.0, 1.0)
                        };
                        body * (1.0 - gv)
                    };
                    out[(j * size + i) as usize] = (v * 255.0).round() as u8;
                }
            }
            Some(out)
        }
        _ => glyph(name, size, st, sty),
    }
}

/// the container shapes of an icon, in the order the settings list them (0 is none)
pub const SHAPES: [&str; 8] = ["none", "circle", "ring", "squircle", "rounded", "capsule", "square", "hexagon"];

/// the size of the box a container needs around an icon of `size` px: (width, height); the glyph stays centred in it. A capsule is wider
pub fn container_box(shape: usize, size: i32) -> (i32, i32) {
    let m = (size / 4).max(2);
    match shape {
        5 => (size + 2 * m + 8, size + 2 * m - 2),
        _ => (size + 2 * m, size + 2 * m),
    }
}

/// the masks of a container of `shape` (index into SHAPES, not 0) in a w x h box: (fill, edge). The edge is a one pixel line inside the shape
pub fn container_masks(shape: usize, w: i32, h: i32) -> (Vec<u8>, Vec<u8>) {
    let (wf, hf) = (w as f32, h as f32);
    let m = wf.min(hf);
    let r = match shape {
        1 | 2 => m / 2.0,
        3 => m * 0.36,
        4 => m * 0.22,
        5 => hf / 2.0,
        _ => (m * 0.08).max(1.0),
    };
    let k = (w.min(h) as f32 / 20.0).max(1.0);
    let mut fill = vec![0u8; (w * h) as usize];
    let mut edge = vec![0u8; (w * h) as usize];
    for j in 0..h {
        for i in 0..w {
            let d = if shape == 7 {
                // a regular hexagon with vertical sides (pointed top and bottom), inscribed in the box
                let (px, py) = (i as f32 + 0.5 - wf / 2.0, j as f32 + 0.5 - hf / 2.0);
                let a = m / 2.0 * 0.97;
                let (c, sn) = (0.866_025_4_f32, 0.5_f32);
                (px.abs()).max((px * sn + py * c).abs()).max((px * sn - py * c).abs()) - a
            } else {
                rrect(i as f32 + 0.5, j as f32 + 0.5, 0.0, 0.0, wf, hf, r)
            };
            fill[(j * w + i) as usize] = ((0.5 - d).clamp(0.0, 1.0) * 255.0).round() as u8;
            // a line of `k` px just inside the outline
            let e = (d + k / 2.0).abs() - k / 2.0;
            edge[(j * w + i) as usize] = ((0.5 - e).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    (fill, edge)
}

/// a point is inside a closed outline (even-odd)
fn inside(v: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut c = false;
    let n = v.len();
    for i in 0..n {
        let (a, b) = (v[i], v[(i + 1) % n]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
    }
    c
}

/// the ink box of a glyph in grid units: every shape's extent, strokes `w` wide
fn extent(shapes: &[P], w: f32) -> (f32, f32, f32, f32) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let mut add = |x: f32, y: f32, grow: f32| {
        x0 = x0.min(x - grow);
        y0 = y0.min(y - grow);
        x1 = x1.max(x + grow);
        y1 = y1.max(y + grow);
    };
    for p in shapes {
        match p {
            P::Line(v) | P::Poly(v) => v.iter().for_each(|&(x, y)| add(x, y, w / 2.0)),
            P::Ring(x, y, r) => {
                add(x - r, y - r, w / 2.0);
                add(x + r, y + r, w / 2.0);
            }
            P::Dot(x, y, r) => add(*x, *y, *r),
            P::Arc(x, y, r, a0, a1) => {
                let span = (a1 - a0).rem_euclid(360.0);
                let n = (span / 5.0).ceil().max(1.0) as i32;
                for i in 0..=n {
                    let a = (a0 + span * i as f32 / n as f32).to_radians();
                    add(x + r * a.cos(), y + r * a.sin(), w / 2.0);
                }
            }
            P::Rect(x, y, rw, rh, _) => {
                add(*x, *y, w / 2.0);
                add(x + rw, y + rh, w / 2.0);
            }
            P::Fill(x, y, fw, fh, _) => {
                add(*x, *y, 0.0);
                add(x + fw, y + fh, 0.0);
            }
        }
    }
    if x1 < x0 { (8.0, 8.0, 8.0, 8.0) } else { (x0, y0, x1, y1) }
}

fn moved(p: P, dx: f32, dy: f32) -> P {
    let mv = |v: Vec<(f32, f32)>| v.into_iter().map(|(x, y)| (x + dx, y + dy)).collect();
    match p {
        P::Line(v) => P::Line(mv(v)),
        P::Poly(v) => P::Poly(mv(v)),
        P::Ring(x, y, r) => P::Ring(x + dx, y + dy, r),
        P::Dot(x, y, r) => P::Dot(x + dx, y + dy, r),
        P::Arc(x, y, r, a, b) => P::Arc(x + dx, y + dy, r, a, b),
        P::Rect(x, y, w, h, r) => P::Rect(x + dx, y + dy, w, h, r),
        P::Fill(x, y, w, h, r) => P::Fill(x + dx, y + dy, w, h, r),
    }
}

fn glyph(name: &str, size: i32, st: St, sty: Sty) -> Option<Vec<u8>> {
    let shapes = shapes(name)?;
    let k = size as f32 / 16.0;
    let sw = (sty.stroke * k).max(sty.min_px);
    let w = sw / k;
    let turning = st.swing != 0.0;
    let flip = sw >= EDGE_FROM;
    let s = |v: f32| if turning { v } else { snap(v, k, flip, false) };
    let e = |v: f32| if turning { v } else { snap(v, k, flip, true) };
    let (sn, cs) = st.swing.to_radians().sin_cos();
    let turn = |x: f32, y: f32| if turning { (8.0 + (x - 8.0) * cs - (y - 2.0) * sn, 2.0 + (x - 8.0) * sn + (y - 2.0) * cs) } else { (x, y) };
    let level = st.level.clamp(0.0, 1.0);
    let battery = name == "battery";
    let wt: Vec<f32> = (0..shapes.len()).map(|i| weight(name, i, level)).collect();
    // snap once per glyph and size, not per pixel
    let shapes: Vec<P> = shapes
        .into_iter()
        .enumerate()
        .map(|(i, p)| match p {
            P::Line(v) => P::Line(v.into_iter().map(|(x, y)| turn(s(x), s(y))).collect()),
            P::Poly(v) => P::Poly(v.into_iter().map(|(x, y)| turn(s(x), s(y))).collect()),
            P::Ring(x, y, r) => {
                let (x, y) = turn(s(x), s(y));
                P::Ring(x, y, r)
            }
            P::Dot(x, y, r) => {
                let (x, y) = turn(x, y);
                P::Dot(x, y, r)
            }
            P::Arc(x, y, r, a, b) => {
                // the Wi-Fi fan is three thin diagonal arcs: snapped to pixel centres they were crisp one-pixel stair lines, left on their own
                // centre they are antialiased like every other curve
                let (x, y) = if name.starts_with("wifi") { turn(x, y) } else { turn(s(x), s(y)) };
                P::Arc(x, y, r, a + st.swing, b + st.swing)
            }
            P::Rect(x, y, rw, rh, r) => {
                let (x2, y2) = (s(x + rw), s(y + rh));
                let (x, y) = (s(x), s(y));
                P::Rect(x, y, x2 - x, y2 - y, r)
            }
            P::Fill(x, y, fw, fh, r) => {
                let fw = if battery && i == 2 { fw * level } else { fw };
                let (x2, y2) = (e(x + fw), e(y + fh));
                let (x, y) = (e(x), e(y));
                P::Fill(x, y, x2 - x, y2 - y, r.min((x2 - x) / 2.0))
            }
        })
        .collect();
    // bring the glyph's ink to the middle of its box: strokes are snapped glyph by glyph and size by size, and at 18 or 20 px that moves a whole
    // glyph a pixel off (the audit saw the menu, the arrows and the clock 0.9 units low or right). Only a whole-pixel move, so the strokes keep
    // their snapped alignment, and only for more than half a pixel, since an odd ink width in an even box is that far off at best
    let shapes = if turning {
        shapes
    } else {
        let (ox, oy) = optical(name).unwrap_or((0.0, 0.0));
        let (x0, y0, x1, y1) = extent(&shapes, w);
        let pick = |c: f32, o: f32| {
            let d = (8.0 + o - c) * k;
            if d.abs() > 0.55 { d.round() / k } else { 0.0 }
        };
        let (dx, dy) = (pick((x0 + x1) / 2.0, ox), pick((y0 + y1) / 2.0, oy));
        if dx == 0.0 && dy == 0.0 { shapes } else { shapes.into_iter().map(|p| moved(p, dx, dy)).collect() }
    };
    // a polyline that ends where it starts is a closed shape too
    let closed_line = |v: &[(f32, f32)]| v.len() > 3 && (v[0].0 - v[v.len() - 1].0).abs() < 1e-3 && (v[0].1 - v[v.len() - 1].1).abs() < 1e-3;
    let fillable = sty.fill > 0.0 && !battery;
    let mut out = vec![0u8; (size * size) as usize];
    for j in 0..size {
        for i in 0..size {
            let (x, y) = ((i as f32 + 0.5) / k, (j as f32 + 0.5) / k);
            // strokes of closed shapes, strokes of open ones (and dots, solid fills), and the fill inside closed shapes
            let (mut shut, mut open, mut solid, mut fill) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for (n, p) in shapes.iter().enumerate() {
                let (dp, is_closed, sd) = match p {
                    P::Line(v) => {
                        let d = v.windows(2).map(|c| seg(x, y, c[0].0, c[0].1, c[1].0, c[1].1)).fold(f32::MAX, f32::min);
                        let cl = closed_line(v);
                        (d - w / 2.0, cl, if cl && fillable { Some(if inside(v, x, y) { -d } else { d }) } else { None })
                    }
                    P::Poly(v) => {
                        let d = (0..v.len()).map(|n| seg(x, y, v[n].0, v[n].1, v[(n + 1) % v.len()].0, v[(n + 1) % v.len()].1)).fold(f32::MAX, f32::min);
                        (d - w / 2.0, true, if fillable { Some(if inside(v, x, y) { -d } else { d }) } else { None })
                    }
                    P::Ring(cx, cy, r) => {
                        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r;
                        (d.abs() - w / 2.0, true, if fillable { Some(d) } else { None })
                    }
                    P::Dot(cx, cy, r) => (((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r, false, None),
                    P::Arc(cx, cy, r, a0, a1) => {
                        let (dx, dy) = (x - cx, y - cy);
                        let span = (a1 - a0).rem_euclid(360.0);
                        let ang = dy.atan2(dx).to_degrees();
                        let d = if (ang - a0).rem_euclid(360.0) <= span {
                            ((dx * dx + dy * dy).sqrt() - r).abs()
                        } else {
                            let end = |a: f32| ((x - (cx + r * a.to_radians().cos())).powi(2) + (y - (cy + r * a.to_radians().sin())).powi(2)).sqrt();
                            end(*a0).min(end(*a1))
                        };
                        // the Wi-Fi fan below 16 px (the bar) is three thin diagonals: a 1 px line there is a row of hard single pixels, so its
                        // arcs are a third thicker (at 16 px and up they are antialiased as they are)
                        (d - if name.starts_with("wifi") && k < 1.0 { w * 1.35 } else { w } / 2.0, false, None)
                    }
                    P::Rect(rx, ry, rw, rh, r) => {
                        let d = rrect(x, y, *rx, *ry, *rw, *rh, *r);
                        (d.abs() - w / 2.0, true, if fillable { Some(d) } else { None })
                    }
                    P::Fill(rx, ry, rw, rh, r) => (rrect(x, y, *rx, *ry, *rw, *rh, *r), false, None),
                };
                let v = (0.5 - dp * k).clamp(0.0, 1.0) * wt[n];
                if is_closed {
                    shut = shut.max(v);
                } else if matches!(p, P::Fill(..) | P::Dot(..)) {
                    solid = solid.max(v);
                } else {
                    open = open.max(v);
                }
                if let Some(sd) = sd {
                    fill = fill.max((0.5 - sd * k).clamp(0.0, 1.0) * wt[n]);
                }
            }
            let cov = if sty.fill <= 0.0 {
                shut.max(open).max(solid)
            } else if !sty.knock {
                shut.max(open).max(solid).max(fill * sty.fill)
            } else {
                let base = shut.max(fill);
                (base * (1.0 - open)).max(open * (1.0 - fill)).max(solid)
            };
            out[(j * size + i) as usize] = (cov * 255.0).round() as u8;
        }
    }
    Some(out)
}

/// покрытие произвольной фигуры в пикселях (батарейка и подобное): сглаживание по краю в пиксель
/// a rounded rectangle for `rect_cov`: position, size, corner radius and outline width (0: filled)
#[derive(Clone, Copy)]
pub struct RRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub stroke: f32,
}

pub fn rect_cov(rr: RRect, px: f32, py: f32) -> f32 {
    let RRect { x, y, w, h, r, stroke } = rr;
    let d = rrect(px, py, x, y, w, h, r);
    let d = if stroke > 0.0 { d.abs() - stroke / 2.0 } else { d };
    (0.5 - d).clamp(0.0, 1.0)
}


#[cfg(test)]
mod tests {
    use super::*;

    /// every line of the data parses, names are unique, every glyph has something to draw at every size and stays in its square
    #[test]
    fn every_glyph_parses_draws_and_stays_inside() {
        let mut seen = std::collections::HashSet::new();
        for n in names() {
            assert!(seen.insert(n), "{n}: the name is given twice");
            assert!(shapes(n).is_some_and(|s| !s.is_empty()), "{n}: the data does not parse");
        }
        assert!(seen.len() >= 120, "the set has {} names, at least 120 are promised", seen.len());
        // 12, 14, 16, 22 are the sizes of the shell; 15, 17, 21, 27, 33, 44 are what fractional scales make of them
        for size in [12, 14, 15, 16, 17, 21, 22, 27, 33, 44] {
            for n in names() {
                let c = coverage(n, size).unwrap();
                assert_eq!(c.len(), (size * size) as usize);
                let lit = c.iter().filter(|v| **v > 0).count();
                assert!(lit as i32 > size / 2, "{n} at {size}: only {lit} pixels");
                // the outermost pixel ring holds at most a faint rim: nothing is cut at the square's border
                let s = size as usize;
                let edge: u32 = (0..s).map(|i| c[i] as u32 + c[(s - 1) * s + i] as u32 + c[i * s] as u32 + c[i * s + s - 1] as u32).sum();
                assert!(edge < 255 * (size as u32) / 2, "{n} at {size}: touches the border ({edge})");
            }
        }
        assert!(coverage("no-such-icon", 14).is_none());
        assert!(!has("no-such-icon"));
    }

    /// geometry bounds: every stroke and fill of every glyph stays inside the 16 grid with half a unit to spare, so nothing is ever clipped
    #[test]
    fn coordinates_stay_in_the_live_area() {
        let ok = |v: f32, r: f32| v - r >= 0.49 && v + r <= 15.51;
        for n in names() {
            for p in shapes(n).unwrap() {
                match p {
                    P::Line(v) | P::Poly(v) => assert!(v.iter().all(|&(x, y)| ok(x, 0.75) && ok(y, 0.75)), "{n}: a point is outside"),
                    P::Ring(x, y, r) => assert!(ok(x - r, 0.75) && ok(x + r, 0.75) && ok(y - r, 0.75) && ok(y + r, 0.75), "{n}: a ring is outside"),
                    P::Arc(x, y, r, a0, a1) => {
                        let span = (a1 - a0).rem_euclid(360.0);
                        for i in 0..=36 {
                            let a = (a0 + span * i as f32 / 36.0).to_radians();
                            assert!(ok(x + r * a.cos(), 0.75) && ok(y + r * a.sin(), 0.75), "{n}: an arc is outside");
                        }
                    }
                    P::Dot(x, y, r) => assert!(ok(x, r) && ok(y, r), "{n}: a dot is outside"),
                    P::Rect(x, y, w, h, _) => assert!(ok(x, 0.75) && ok(y, 0.75) && ok(x + w, 0.75) && ok(y + h, 0.75), "{n}: a rectangle is outside"),
                    P::Fill(x, y, w, h, _) => assert!(ok(x, 0.0) && ok(y, 0.0) && ok(x + w, 0.0) && ok(y + h, 0.0), "{n}: a fill is outside"),
                }
            }
        }
    }

    /// strokes are about 1.5 px at 16 px: the middle of a straight line is solid, one pixel to each side is faint, and a plus keeps both arms
    #[test]
    fn the_stroke_is_one_and_a_half_pixels_at_16() {
        let c = coverage("min", 16).unwrap();
        let row: Vec<u8> = (0..16).map(|j| c[j * 16 + 8]).collect();
        let ink: f32 = row.iter().map(|v| *v as f32 / 255.0).sum();
        assert!((1.3..=1.7).contains(&ink), "the line is {ink} px thick");
        assert_eq!(row.iter().filter(|v| **v == 255).count(), 1, "one solid pixel row: crisp: {row:?}");
        // at 22 px the stroke is about 2 px and sits on pixel edges, so it is solid
        let c = coverage("min", 22).unwrap();
        let col: Vec<u8> = (0..22).map(|j| c[j * 22 + 11]).collect();
        assert!(col.iter().filter(|v| **v == 255).count() >= 2, "{col:?}");
        let c = coverage("plus", 16).unwrap();
        assert!(c[8 * 16 + 4] > 200 && c[4 * 16 + 8] > 200, "both arms are drawn");
    }

    /// edges are smoothed: there are both full and partial pixels
    #[test]
    fn edges_are_antialiased() {
        let c = coverage("clock", 28).unwrap();
        assert!(c.iter().any(|v| *v == 255));
        assert!(c.iter().any(|v| *v > 0 && *v < 255));
    }

    /// the crescent really has its inner part empty and the filled shapes are solid
    #[test]
    fn solid_and_hollow() {
        let c = coverage("stop", 16).unwrap();
        assert_eq!(c[8 * 16 + 8], 255);
        let c = coverage("close", 16).unwrap();
        assert!(c[8 * 16 + 8] > 150 && c[8 * 16 + 3] < 40);
    }

    /// the glyphs the bar draws, in every design: something solid to see at 14 px (the bar's size) and at 16, the level shows (a wifi at one
    /// bar differs from the full one), a design that grows fills its square, and the stroke of every line design stays a whole pixel or more
    #[test]
    fn every_bar_glyph_reads_in_every_design() {
        const BAR: &[&str] = &["wifi", "lan", "bt", "speaker", "mute", "bolt", "music", "clock", "moon", "gauge", "coffee", "bell", "bellx", "sun", "cloud", "cloudsun", "rain", "snow", "storm", "fog", "gear", "power", "menu", "grid"];
        for d in DESIGNS {
            for size in [14, 16, 18] {
                // a design that grows is drawn in the cell plus two
                let sz = if d.grows() { size + 2 } else { size };
                for n in BAR {
                    let Some(c) = coverage_design(n, sz, St::FULL, d) else { continue };
                    assert_eq!(c.len(), (sz * sz) as usize);
                    let solid = c.iter().filter(|v| **v >= 200).count();
                    assert!(solid >= 6, "{n} in {d:?} at {sz}: only {solid} solid pixels");
                    // nothing is cut by the square: the outer rim holds at most a faint line (the ring of a capsule sits on it by design)
                    if !d.grows() && d != Design::Dot {
                        let s = sz as usize;
                        let edge: u32 = (0..s).map(|i| c[i] as u32 + c[(s - 1) * s + i] as u32 + c[i * s] as u32 + c[i * s + s - 1] as u32).sum();
                        // a heavier stroke may rest on the rim, but never a whole side of it
                        assert!(edge < 255 * (sz as u32) * if d == Design::Line { 1 } else { 2 } / 2 + 255 * (sz as u32) / 4, "{n} in {d:?} at {sz}: touches the border ({edge})");
                    }
                }
                let one = coverage_design("wifi", sz, St { level: 0.34, swing: 0.0 }, d).unwrap();
                let all = coverage_design("wifi", sz, St::FULL, d).unwrap();
                assert!(one != all, "{d:?} at {sz}: the Wi-Fi level shows");
                let low = coverage_design("speaker", sz, St { level: 0.0, swing: 0.0 }, d).unwrap();
                let high = coverage_design("speaker", sz, St::FULL, d).unwrap();
                assert!(low != high, "{d:?} at {sz}: the volume level shows");
            }
        }
    }

    /// the designs really differ: every pair draws the clock differently, bold has more ink than line and minimal less, filled has the most
    #[test]
    fn the_designs_differ_and_weigh_what_their_names_say() {
        let ink = |d: Design| coverage_design("clock", 14, St::FULL, d).unwrap().iter().map(|v| *v as u32).sum::<u32>();
        for (i, a) in DESIGNS.iter().enumerate() {
            for b in &DESIGNS[i + 1..] {
                let (sa, sb) = (if a.grows() { 16 } else { 14 }, if b.grows() { 16 } else { 14 });
                assert!(sa != sb || coverage_design("clock", sa, St::FULL, *a) != coverage_design("clock", sb, St::FULL, *b), "{a:?} and {b:?} draw the same clock");
            }
        }
        assert!(ink(Design::Bold) > ink(Design::Line), "bold is heavier than line");
        assert!(ink(Design::Filled) > ink(Design::Bold), "filled is the most solid");
        // filled keeps the hands of the clock: the strokes cut through the solid face
        let c = coverage_design("clock", 16, St::FULL, Design::Filled).unwrap();
        let (face, hand) = (c[3 * 16 + 5], c[8 * 16 + 8]);
        assert!(face > 200 && hand < 120, "face {face}, hand {hand}");
    }

    /// the ids round trip and the line design is exactly the old line set (old pictures and files keep their look)
    /// a container leaves an equal, whole-pixel margin on every side of the glyph at every size, so the glyph sits in the middle
    #[test]
    fn containers_centre_their_glyph_with_equal_whole_pixel_padding() {
        for shape in 1..SHAPES.len() {
            for size in 12..=40 {
                let (w, h) = container_box(shape, size);
                assert_eq!((w - size) % 2, 0, "shape {shape} size {size}: odd horizontal margin");
                assert_eq!((h - size) % 2, 0, "shape {shape} size {size}: odd vertical margin");
                assert!(w >= size + 4 && h >= size + 4, "shape {shape} size {size}: margin under 2 px");
                let (fill, _) = container_masks(shape, w, h);
                // the fill is symmetric left-right and top-bottom: the glyph in the middle has the same room on both sides
                for j in 0..h {
                    for i in 0..w / 2 {
                        let (a, b) = (fill[(j * w + i) as usize] as i32, fill[(j * w + (w - 1 - i)) as usize] as i32);
                        assert!((a - b).abs() <= 2, "shape {shape} {w}x{h}: not symmetric at {i},{j}");
                    }
                }
                for i in 0..w {
                    for j in 0..h / 2 {
                        let (a, b) = (fill[(j * w + i) as usize] as i32, fill[((h - 1 - j) * w + i) as usize] as i32);
                        assert!((a - b).abs() <= 2, "shape {shape} {w}x{h}: not symmetric (rows) at {i},{j}");
                    }
                }
            }
        }
    }

    /// the container shapes differ: a circle covers less than a square, a capsule is wider than tall
    #[test]
    fn container_shapes_are_distinct() {
        let area = |sh: usize| {
            let (w, h) = container_box(sh, 16);
            container_masks(sh, w, h).0.iter().map(|v| *v as u32).sum::<u32>() as f32 / (w * h) as f32
        };
        assert!(area(7) < area(6) && area(1) < area(3) && area(3) < area(4) && area(4) < area(6), "circle < squircle < rounded < square, hexagon under square");
        let (w, h) = container_box(5, 16);
        assert!(w > h);
    }

    #[test]
    fn design_ids_round_trip_and_line_is_the_old_set() {
        for d in DESIGNS {
            assert_eq!(Design::from_id(d.id()), Some(d));
        }
        assert_eq!(Design::from_id("normal"), None);
        for n in ["wifi", "battery", "clock", "bell"] {
            assert_eq!(coverage_design(n, 14, St::FULL, Design::Line), coverage(n, 14));
        }
    }

    /// aliases give the same picture as their first name
    #[test]
    fn aliases_draw_the_same() {
        assert_eq!(coverage("close", 16), coverage("x", 16));
        assert_eq!(coverage("speaker", 16), coverage("volume-high", 16));
    }

    /// every icon name that the shell source asks for with a string literal resolves: to a line glyph, or to the pixel glyph that stays the
    /// fallback (the names in FALLBACK are listed in docs/ICONS.md)
    #[test]
    fn every_icon_name_in_use_resolves() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = vec![];
        for d in ["src", "px/src"] {
            let mut stack = vec![root.join(d)];
            while let Some(p) = stack.pop() {
                for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                    let q = e.path();
                    if q.is_dir() {
                        stack.push(q);
                    } else if q.extension().is_some_and(|x| x == "rs") {
                        files.push(q);
                    }
                }
            }
        }
        let mut used = std::collections::BTreeSet::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap_or_default();
            for pat in [".icon(\"", "icon_px(\""] {
                for part in text.split(pat).skip(1) {
                    if let Some(name) = part.split('"').next() {
                        if !name.is_empty() && name.len() < 24 && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-' || b.is_ascii_digit()) {
                            used.insert(name.to_string());
                        }
                    }
                }
            }
        }
        assert!(used.len() > 10, "found only {} names", used.len());
        for n in &used {
            assert!(has(n) || crate::gfx::icon7(n).is_some(), "{n}: no line glyph and no pixel glyph");
        }
        // the pixel glyphs without a line glyph are exactly the documented list
        let src = include_str!("gfx.rs");
        let table = &src[src.find("pub fn icon7").unwrap()..];
        let table = &table[..table.find("\n}\n").unwrap()];
        let mut missing = vec![];
        for l in table.lines() {
            let Some((names, _)) = l.trim().split_once(" => &[") else { continue };
            missing.extend(names.split(" | ").map(|n| n.trim_matches('"')).filter(|n| !has(n)));
        }
        assert!(table.matches(" => &[").count() > 90);
        assert_eq!(missing, PIXEL_ONLY, "update PIXEL_ONLY and docs/ICONS.md");
    }

    /// the pixel glyphs that have no line glyph yet (docs/ICONS.md lists them): they stay pixel in the line style
    const PIXEL_ONLY: &[&str] = &[];

    /// the ink box of a glyph at `size` (x0, y0, x1, y1 in px; solid enough to count)
    fn ink(name: &str, size: i32) -> (f32, f32, f32, f32) {
        let c = coverage(name, size).unwrap();
        let (mut x0, mut y0, mut x1, mut y1) = (size, size, 0, 0);
        for j in 0..size {
            for i in 0..size {
                if c[(j * size + i) as usize] >= 96 {
                    (x0, y0, x1, y1) = (x0.min(i), y0.min(j), x1.max(i + 1), y1.max(j + 1));
                }
            }
        }
        (x0 as f32, y0 as f32, x1 as f32, y1 as f32)
    }

    /// every glyph sits in the middle of its square at every scale of 16 (16, 20, 24, 32 px): the ink box centre is within 1.5 px of the
    /// middle, glyphs that are meant to hang to one side are listed with their reason
    #[test]
    fn the_ink_is_centred_in_the_square() {
        // by design: the shade is a bar at the top; volume-low keeps the speaker where its sibling glyphs have it (no jump when the volume changes)
        const LEANS: &[&str] = &["shade", "volume-low"];
        let mut bad = Vec::new();
        for n in primary() {
            if LEANS.contains(&n) {
                continue;
            }
            for size in [16, 20, 24, 32] {
                let (x0, y0, x1, y1) = ink(n, size);
                let (dx, dy) = ((x0 + x1) / 2.0 - size as f32 / 2.0, (y0 + y1) / 2.0 - size as f32 / 2.0);
                if dx.abs() > 0.05 * size as f32 + 0.75 || dy.abs() > 0.05 * size as f32 + 0.75 {
                    bad.push(format!("{n}@{size}: {dx:+.1},{dy:+.1}"));
                }
            }
        }
        assert!(bad.is_empty(), "off centre: {bad:?}");
    }

    /// one stroke weight: the thickness of a straight line across a ring or a rectangle is the same in every glyph at 32 px (3 px)
    #[test]
    fn the_stroke_is_equal_in_every_glyph() {
        let mut runs = Vec::new();
        for n in primary() {
            let c = coverage(n, 32).unwrap();
            let mut lens = Vec::new();
            for j in 0..32usize {
                let mut run = 0.0f32;
                for i in 0..33usize {
                    let v = if i < 32 { c[j * 32 + i] as f32 / 255.0 } else { 0.0 };
                    if v > 0.0 {
                        run += v;
                    } else if run > 0.0 {
                        lens.push(run);
                        run = 0.0;
                    }
                }
            }
            lens.retain(|l| *l >= 2.0);
            if lens.is_empty() {
                continue;
            }
            lens.sort_by(|a, b| a.total_cmp(b));
            // the lower quartile of the runs across rows: where a glyph is only strokes, it is the stroke (3 px at 32); filled glyphs are wider and are skipped
            let m = lens[lens.len() / 4];
            if m < 4.6 {
                runs.push((n, m));
            }
        }
        for (n, m) in &runs {
            assert!((2.2..=4.5).contains(m), "{n}: the lower-quartile stroke is {m} px at 32");
        }
        assert!(runs.len() > 90, "{}", runs.len());
    }

    /// the state of a glyph: no waves, one wave, all waves; the battery fill grows; a swing moves the bell and a swing of 0 changes nothing
    #[test]
    fn states_morph_the_glyph() {
        let lit = |n: &str, st: St| coverage_st(n, 32, st).unwrap().iter().map(|v| *v as u32).sum::<u32>();
        let at = |l: f32| St { level: l, swing: 0.0 };
        for n in ["wifi", "speaker", "battery"] {
            let (a, b, c) = (lit(n, at(0.0)), lit(n, at(0.5)), lit(n, at(1.0)));
            assert!(a < b && b < c, "{n}: {a} {b} {c}");
        }
        assert_eq!(coverage_st("bell", 32, St::FULL), coverage("bell", 32));
        assert_ne!(coverage_st("bell", 32, St { level: 1.0, swing: 12.0 }), coverage("bell", 32));
        // the swing keeps the bell inside its square
        let c = coverage_st("bell", 32, St { level: 1.0, swing: 14.0 }).unwrap();
        assert!(c[..32].iter().all(|v| *v < 90) && c[31 * 32..].iter().all(|v| *v < 90));
        assert_eq!((centre(32, 16), centre(33, 16), centre(30, 16), centre(15, 16)), (8, 8, 7, -1));
    }

    /// the glyphs each surface of the new look needs (the table in docs/ICONS.md): every one is in the line set, so no surface falls back to pixels
    #[test]
    fn every_surface_has_its_glyphs() {
        let surfaces: &[(&str, &[&str])] = &[
            ("bar", &["clock", "cal", "wifi", "wifi-off", "lan", "bt", "speaker", "volume-mid", "volume-low", "mute", "mic", "mic-off", "bell", "bell-off", "battery", "battery-charging", "chevron-right", "overflow", "keys", "brightness"]),
            ("control center", &["wifi", "bt", "mic", "bell-off", "brightness", "speaker", "mute", "moon", "coffee", "gear", "chevron-right", "home", "cal", "activity", "power", "sleep", "reboot", "timer", "lock", "logout"]),
            ("settings", &["grid", "activity", "palette", "layout", "play-disc", "bell", "keys", "screen", "mouse-pointer", "wallpaper", "braces", "zap", "translate", "about", "gear"]),
            ("notifications", &["bell", "bell-off", "close", "check", "image", "chat", "mail", "download", "warning", "error", "success", "info"]),
            ("launcher", &["search", "calc", "term", "folder", "file", "clipboard", "window", "gear", "power", "link", "star", "history"]),
            ("clipboard", &["clipboard", "image", "text", "trash", "search", "copy", "pin", "eye", "close", "filter"]),
            ("power menu", &["lock", "sleep", "reboot", "power", "logout", "user"]),
            ("widgets", &["cpu", "gpu", "ram", "temp", "disk", "network", "timer", "notes", "tasks", "sun", "cloud", "rain", "cal", "music", "bars", "download", "upload", "battery", "clock"]),
            ("dock and windows", &["close", "min", "max", "restore", "float", "tile", "pin", "plus", "menu", "dots", "term", "folder"]),
            ("media", &["prev", "play", "pause", "next", "shuffle", "repeat", "lyrics", "equaliser", "cover", "speaker", "music"]),
            ("controls", &["search", "close", "plus", "minus", "check", "edit", "copy", "trash", "refresh", "eye", "gear", "folder", "file", "image", "clipboard", "link", "code", "drag-handle", "arrow-left", "arrow-right", "chevron-down", "external", "pin", "star"]),
        ];
        let missing: Vec<String> = surfaces.iter().flat_map(|(s, v)| v.iter().filter(|n| !has(n)).map(move |n| format!("{s}: {n}"))).collect();
        assert!(missing.is_empty(), "missing: {missing:?}");
    }

    /// crisp at 16 px: a straight horizontal or vertical stroke sits on x.5 (a pixel centre), never on a whole number, where it would
    /// smear over two pixel rows; fills (which have edges, not centres) are exempt
    #[test]
    fn straight_strokes_sit_on_pixel_centres() {
        let whole = |v: f32| (v - v.round()).abs() < 1e-4;
        let mut bad = Vec::new();
        for n in primary() {
            for p in shapes(n).unwrap() {
                let closed = matches!(p, P::Poly(_));
                match p {
                    P::Line(mut v) | P::Poly(mut v) => {
                        if closed {
                            v.push(v[0]);
                        }
                        for w in v.windows(2) {
                            if (w[0].0 == w[1].0 && whole(w[0].0)) || (w[0].1 == w[1].1 && whole(w[0].1)) {
                                bad.push(n);
                            }
                        }
                    }
                    P::Rect(x, y, w, h, _) if [x, y, x + w, y + h].iter().any(|e| whole(*e)) => bad.push(n),
                    _ => {}
                }
            }
        }
        bad.dedup();
        assert!(bad.is_empty(), "strokes on whole numbers: {bad:?}");
    }
}
