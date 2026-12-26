use ab_glyph::{Font, FontRef};
fn main() {
    let d = std::fs::read("../../fonts/NotoSans-Regular.ttf").unwrap();
    let f = FontRef::try_from_slice(&d).unwrap();
    let u = f.units_per_em().unwrap();
    for c in ['+', '−', '=', 'x', '×', '÷', '±', 'I', 'H', 'π', '%', '>', '<', '→', '∞'] {
        let g = f.glyph_id(c);
        if g.0 == 0 { println!("{c} missing"); continue; }
        let o = f.outline(g).unwrap();
        println!("{c} x {:.3}..{:.3} y {:.3}..{:.3} adv {:.3}", o.bounds.min.x / u, o.bounds.max.x / u, o.bounds.min.y / u, o.bounds.max.y / u, { use ab_glyph::ScaleFont; f.as_scaled(ab_glyph::PxScale::from(u * f.height_unscaled() / u)).h_advance(g) / u });
    }
}
