// A widget whose plate is off draws no plate: not by its kind, not by its design. Renders every kind and design bare and transparent
// with `neri-shell shot` and looks at the card: the four corners (inset 6 px, where a plate or a paper sheet would be) and the middle of
// the four sides (inset 1 px) must be empty: one of four corners and two of four sides (a graph or a bar may touch some, a plate covers all).

use std::process::Command;

const TARGETS: &[&str] = &[
    "clock-bare", "clock-washi-bare", "clock-editorial-bare", "clock-koku-bare", "graph-bare", "net-bare", "media-bare", "cal-bare", "cal-washi-bare", "weather-bare", "bt-bare",
    "script-bare", "sky-bare", "vitals-bare", "battery-bare", "quick-bare", "year-bare", "year-washi-bare", "note-bare", "note-sticky-bare", "note-sticky-empty-bare",
    "countdown-bare", "countdown-washi-bare", "moon-bare", "moon-washi-bare", "quote-bare", "quote-washi-bare", "quote-editorial-bare", "week-bare",
];

#[test]
fn a_bare_widget_leaves_the_card_empty() {
    let dir = std::env::temp_dir().join(format!("neri-bare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_neri-shell"));
    cmd.args(["shot", "--defaults", "--transparent", "--no-text", "--lang", "en", "-o"]).arg(&dir);
    for t in TARGETS {
        cmd.arg(format!("widget:{t}"));
    }
    let out = cmd.env("HOME", &home).env("XDG_CONFIG_HOME", home.join("c")).env("XDG_STATE_HOME", home.join("s")).env("XDG_CACHE_HOME", home.join("k")).env("XDG_DATA_HOME", home.join("d")).output().expect("neri-shell runs");
    assert!(out.status.success(), "shot failed: {}", String::from_utf8_lossy(&out.stderr));
    let mut bad = vec![];
    for t in TARGETS {
        let img = image::open(dir.join(format!("widget-{t}.png"))).unwrap_or_else(|e| panic!("{t}: {e}")).to_rgba8();
        let (w, h) = (img.width() as i32, img.height() as i32);
        // the card: 12 px of shadow room on the sides and below, 16 px of rise above (widgets.rs MARGIN, RISE)
        let (x0, y0, x1, y1) = (12, 16, w - 12, h - 12);
        let empty = |pts: [(i32, i32); 4], need: usize| pts.iter().filter(|(x, y)| img.get_pixel(*x as u32, *y as u32)[3] == 0).count() >= need;
        let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
        let corners = empty([(x0 + 6, y0 + 6), (x1 - 7, y0 + 6), (x0 + 6, y1 - 7), (x1 - 7, y1 - 7)], 1);
        let sides = empty([(x0 + 1, cy), (x1 - 2, cy), (cx, y0 + 1), (cx, y1 - 2)], 2);
        if !(corners && sides) {
            bad.push(*t);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(bad.is_empty(), "these widgets draw a plate although it is off: {bad:?}");
}
