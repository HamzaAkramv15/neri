// Audit of every line icon (vicon.rs) at every size it is drawn at:
//   cargo run --release -p neri-px --example icon_audit [-- sheet OUT.png [SIZE [ZOOM]]]
// Per glyph and size it measures the ink box (pixels with coverage >= 25%), the offset of its centre from the box centre, its size against
// the family, the stroke (the common run length of ink across the glyph) and how many ink pixels are soft (a stroke straddling a pixel edge).
// Prints a table of the offenders and the totals. `sheet` writes the glyph grid, enlarged with nearest neighbour, for looking at.
use neri_px::vicon;

const SIZES: [i32; 9] = [14, 16, 18, 20, 22, 24, 28, 32, 48];

struct M {
    /// ink box centre minus box centre, grid units (16 per box)
    dx: f32,
    dy: f32,
    /// the longer side of the ink box over the box side
    span: f32,
    /// the commonest ink run length (px) over rows and columns
    stroke: f32,
    /// share of ink pixels that are neither solid nor faint
    soft: f32,
}

fn measure(cov: &[u8], n: i32) -> Option<M> {
    let ink = |x: i32, y: i32| cov[(y * n + x) as usize] >= 64;
    let (mut x0, mut y0, mut x1, mut y1) = (n, n, -1, -1);
    for y in 0..n {
        for x in 0..n {
            if ink(x, y) {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if x1 < 0 {
        return None;
    }
    // sub-pixel ink edges: the extreme row or column, with how much of it the stroke covers
    let fx = |x: i32| (0..n).map(|y| cov[(y * n + x) as usize]).max().unwrap_or(0) as f32 / 255.0;
    let fy = |y: i32| (0..n).map(|x| cov[(y * n + x) as usize]).max().unwrap_or(0) as f32 / 255.0;
    let (e_x0, e_x1) = (x0 as f32 + 1.0 - fx(x0), x1 as f32 + fx(x1));
    let (e_y0, e_y1) = (y0 as f32 + 1.0 - fy(y0), y1 as f32 + fy(y1));
    let mut runs = std::collections::BTreeMap::<i32, i32>::new();
    for y in 0..n {
        let mut run = 0;
        for x in 0..=n {
            if x < n && ink(x, y) {
                run += 1;
            } else if run > 0 {
                *runs.entry(run).or_default() += 1;
                run = 0;
            }
        }
    }
    for x in 0..n {
        let mut run = 0;
        for y in 0..=n {
            if y < n && ink(x, y) {
                run += 1;
            } else if run > 0 {
                *runs.entry(run).or_default() += 1;
                run = 0;
            }
        }
    }
    let stroke = runs.iter().take(4).max_by_key(|(_, c)| **c).map(|(r, _)| *r as f32).unwrap_or(0.0);
    let (mut solid, mut soft) = (0, 0);
    for &v in cov {
        if v >= 230 {
            solid += 1;
        } else if v >= 40 {
            soft += 1;
        }
    }
    // in grid units (16 per box), so the sizes can be compared
    let g = 16.0 / n as f32;
    Some(M { dx: (e_x0 + e_x1) / 2.0 * g - 8.0, dy: (e_y0 + e_y1) / 2.0 * g - 8.0, span: ((e_x1 - e_x0).max(e_y1 - e_y0)) / n as f32, stroke, soft: soft as f32 / (solid + soft).max(1) as f32 })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("sheet") {
        return sheet(&args);
    }
    let names: Vec<&str> = vicon::primary().collect();
    let mut bad: Vec<String> = vec![];
    let (mut off_n, mut span_n, mut stroke_n, mut soft_n) = (0, 0, 0, 0);
    let mut total = 0;
    // the family's commonest stroke per size
    for &n in &SIZES {
        let ms: Vec<(&str, Option<M>)> = names.iter().map(|&nm| (nm, vicon::coverage(nm, n).and_then(|c| measure(&c, n)))).collect();
        let mut st: Vec<f32> = ms.iter().filter_map(|(_, m)| m.as_ref().map(|m| m.stroke)).collect();
        st.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let fam = st.get(st.len() / 2).copied().unwrap_or(0.0);
        let mut sf: Vec<f32> = ms.iter().filter_map(|(_, m)| m.as_ref().map(|m| m.soft)).collect();
        sf.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let fam_soft = sf.get(sf.len() / 2).copied().unwrap_or(0.0);
        for (nm, m) in &ms {
            let Some(m) = m else { continue };
            total += 1;
            let mut why = vec![];
            // half a grid unit is the parity of a stroke on a pixel centre (an odd ink width in an even box): the least a glyph can be off
            let tol = 0.55 + 0.5 / n as f32 * 16.0 * 0.5;
            let (ox, oy) = vicon::optical(nm).unwrap_or((0.0, 0.0));
            if (m.dx - ox).abs() > tol || (m.dy - oy).abs() > tol {
                why.push(format!("off-centre ({:+.2},{:+.2}) grid units", m.dx, m.dy));
                off_n += 1;
            }
            if m.span > 0.97 || (m.span < 0.45 && !matches!(*nm, "dots" | "overflow" | "dot" | "minus" | "min" | "plus")) {
                why.push(format!("span {:.2}", m.span));
                span_n += 1;
            }
            let _ = (fam, &mut stroke_n);
            // soft: the share of ink pixels that are neither solid nor faint; the family's own is the 1 px core with two quarter edges (about
            // two thirds), a glyph far above it has strokes straddling pixel edges
            if m.soft > fam_soft + 0.12 && n >= 16 {
                why.push(format!("soft {:.0}% (family {:.0}%)", m.soft * 100.0, fam_soft * 100.0));
                soft_n += 1;
            }
            if !why.is_empty() {
                bad.push(format!("{nm:<18} {n:>3}px  {}", why.join(", ")));
            }
        }
    }
    for b in &bad {
        println!("{b}");
    }
    // straight strokes must sit on pixel centres (x.5): a stroke centred on a pixel edge is two soft pixels at 16 px
    let mut straddle: Vec<String> = vec![];
    let off = |v: f32| (v - v.floor() - 0.5).abs() > 0.01;
    for nm in &names {
        let mut bad = vec![];
        for p in vicon::shapes(nm).unwrap_or_default() {
            match p {
                vicon::P::Line(v) | vicon::P::Poly(v) => {
                    for w in v.windows(2).filter(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs() >= 1.5) {
                        if w[0].0 == w[1].0 && off(w[0].0) {
                            bad.push(format!("x={}", w[0].0));
                        }
                        if w[0].1 == w[1].1 && off(w[0].1) {
                            bad.push(format!("y={}", w[0].1));
                        }
                    }
                }
                vicon::P::Rect(x, y, w, h, _) => {
                    for (k, v) in [("x", x), ("y", y), ("x2", x + w), ("y2", y + h)] {
                        if off(v) {
                            bad.push(format!("{k}={v}"));
                        }
                    }
                }
                _ => {}
            }
        }
        if !bad.is_empty() {
            straddle.push(format!("{nm} ({})", bad.join(" ")));
        }
    }
    println!("straight strokes off a pixel centre: {}\n  {}", straddle.len(), straddle.join("\n  "));
    // one stroke width per family is the renderer's constant; what can differ glyph to glyph is the cap: the radius of a dot
    let mut radii = std::collections::BTreeMap::<String, Vec<&str>>::new();
    for nm in &names {
        for p in vicon::shapes(nm).unwrap_or_default() {
            if let vicon::P::Dot(_, _, r) = p {
                radii.entry(format!("{r:.2}")).or_default().push(nm);
            }
        }
    }
    println!("dot radii (grid units): {}", radii.iter().map(|(r, v)| format!("{r} x{}", v.len())).collect::<Vec<_>>().join(", "));
    let dots_bad: usize = radii.iter().filter(|(r, _)| !matches!(r.as_str(), "0.90" | "1.20" | "2.60")).map(|(_, v)| v.len()).sum();
    println!("dots off the two family radii: {dots_bad}");
    println!("---\n{} glyph-sizes, {} flagged: off-centre {off_n}, span {span_n}, soft {soft_n} (curves and diagonals are soft by nature), straddling strokes {}, odd dots {dots_bad}", total, bad.len(), straddle.len());
}

fn sheet(args: &[String]) {
    let out = args.get(1).cloned().unwrap_or_else(|| "icons.png".into());
    let n: i32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(16);
    let k: i32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
    let only: Vec<String> = args.iter().skip(4).cloned().collect();
    let names: Vec<&str> = vicon::primary().filter(|n| only.is_empty() || only.iter().any(|o| o == n)).collect();
    let cols = 14.min(names.len() as i32).max(1);
    let cell = n + 4;
    let rows = (names.len() as i32 + cols - 1) / cols;
    let (w, h) = (cols * cell * k, rows * cell * k);
    let mut im = image::RgbaImage::from_pixel(w as u32, h as u32, image::Rgba([0x16, 0x18, 0x20, 255]));
    for (i, nm) in names.iter().enumerate() {
        let (cx, cy) = ((i as i32 % cols) * cell, (i as i32 / cols) * cell);
        // the box and its centre cross, so an off-centre glyph is seen at once
        for t in 0..n * k {
            for (x, y) in [(2 * k + t, 2 * k + (n * k) / 2), (2 * k + (n * k) / 2, 2 * k + t)] {
                let (px, py) = ((cx * k + x) as u32, (cy * k + y) as u32);
                im.put_pixel(px, py, image::Rgba([0x3a, 0x1c, 0x28, 255]));
            }
        }
        let Some(cov) = vicon::coverage(nm, n) else { continue };
        for y in 0..n {
            for x in 0..n {
                let v = cov[(y * n + x) as usize] as u32;
                for dy in 0..k {
                    for dx in 0..k {
                        let (px, py) = (((cx + 2 + x) * k + dx) as u32, ((cy + 2 + y) * k + dy) as u32);
                        let b = im.get_pixel(px, py).0;
                        let mix = |bg: u8| (bg as u32 + (0xe8u32.saturating_sub(bg as u32)) * v / 255) as u8;
                        im.put_pixel(px, py, image::Rgba([mix(b[0]), mix(b[1]), mix(b[2]), 255]));
                    }
                }
            }
        }
    }
    im.save(&out).expect("save");
    println!("{} glyphs at {n}px, {k}x -> {out}", names.len());
}
