// Panel looks taken from the reference designs in ~/CLAUDE/designs (panel/ and the full desktops), as built-in bar designs: each one is only a
// set of the ordinary bar settings, so after applying it every part stays a setting (the notes with the picture of each are in
// ~/CLAUDE/designs-frames/panel/DESIGN-NOTES.md). The designs list in settings → bar → designs shows them next to the older ones.

use crate::barlib::{mk, strs, BarDesign};
use serde_json::json;

pub fn all() -> Vec<BarDesign> {
    let capsules = |panel: &str, radius: i32| -> Vec<(&'static str, serde_json::Value)> {
        vec![("barFloat", json!(true)), ("barSplit", json!(true)), ("barPills", json!(true)), ("barPillUnit", json!("module")), ("barPanel", json!(panel)), ("barRadius", json!(radius)), ("barSep", json!("gap")), ("barHover", json!("soft"))]
    };
    let with = |mut base: Vec<(&'static str, serde_json::Value)>, extra: &[(&'static str, serde_json::Value)]| {
        for (k, v) in extra {
            base.retain(|(b, _)| b != k);
            base.push((*k, v.clone()));
        }
        base
    };
    let capsule_mods: Vec<(&str, serde_json::Value)> = vec![
        ("barLeft", strs(&["launcher", "cpu", "clock", "bat"])),
        ("barCenter", strs(&["media"])),
        ("barRight", strs(&["vol", "net", "temp", "ram", "control"])),
    ];
    vec![
        // 7zbls8: GNOME-like flat full-width strip, no shadow, no blur, status icons right
        mk("flat-strip", "плоская полоса", &[
            ("barFloat", json!(false)), ("barSplit", json!(false)), ("barPanel", json!("solid")), ("barBorder", json!(0)), ("barHighlight", json!(false)),
            ("barShadow", json!(0)), ("barBlur", json!(false)), ("barSep", json!("gap")), ("barHover", json!("soft")),
            ("barLeft", strs(&["media"])), ("barCenter", strs(&["clock", "weather", "notif"])), ("barRight", strs(&["tray", "bt", "net", "vol", "bat", "power"])),
        ]),
        // jcimitt: one floating island in the middle of the edge, workspaces as dots with a long active one
        mk("island-plate", "островная плашка", &[
            ("barFloat", json!(true)), ("barSplit", json!(false)), ("barWidthPc", json!(55)), ("barMargin", json!(8)), ("barPanel", json!("glass")), ("barRadius", json!(18)),
            ("barWsStyle", json!("dots")), ("barSep", json!("gap")), ("barHover", json!("soft")),
            ("barLeft", strs(&["launcher", "workspaces", "temp"])), ("barCenter", strs(&["clock"])), ("barRight", strs(&["tray", "bat"])),
        ]),
        // mpce3q: every module its own pill, dots for workspaces in the middle
        mk("capsules", "капсулы по модулям", &with(capsules("glass", 14), &[
            ("barWsStyle", json!("dots")), ("barLeft", strs(&["launcher", "clock", "cpu", "ram"])), ("barCenter", strs(&["workspaces"])), ("barRight", strs(&["vol", "bt", "net", "bat", "power"])),
        ])),
        // screenshots 1, 3, 4: translucent full-width strip, numbered workspaces with a filled active one, thin dividers
        mk("glass-strip", "стеклянная полоса", &[
            ("barFloat", json!(false)), ("barSplit", json!(false)), ("barAlpha", json!(0.7)), ("barHighlight", json!(false)), ("barShadow", json!(0)), ("barWsStyle", json!("numbers")),
            ("barSep", json!("line")), ("barHover", json!("soft")),
            ("barLeft", strs(&["workspaces", "sep", "cpu", "temp", "ram"])), ("barCenter", strs(&["media", "clock", "weather"])), ("barRight", strs(&["tray", "notif", "vol", "bt", "net", "bat"])),
        ]),
        // screenshot 2: three floating glass groups, round workspace chips
        mk("three-islands", "три острова", &[
            ("barFloat", json!(true)), ("barSplit", json!(true)), ("barPills", json!(false)), ("barPanel", json!("glass")), ("barRadius", json!(14)), ("barWsStyle", json!("circles")),
            ("barSep", json!("line")), ("barHover", json!("soft")),
            ("barLeft", strs(&["workspaces", "sep", "cpu", "temp", "ram"])), ("barCenter", strs(&["clock", "weather"])), ("barRight", strs(&["tray", "sep", "vol", "bt", "net", "bat"])),
        ]),
        // the two videos: a thin dark strip, small text, numbers for workspaces, nothing else competes with the cards that hang from it
        mk("thin-strip", "тонкая полоса", &[
            ("barFloat", json!(false)), ("barSplit", json!(false)), ("barPanel", json!("solid")), ("barAlpha", json!(0.9)), ("barBorder", json!(0)), ("barHighlight", json!(false)), ("barShadow", json!(0)),
            ("barWsStyle", json!("numbers")), ("barSep", json!("gap")), ("barGap", json!(6)), ("barHover", json!("line")),
            ("barLeft", strs(&["workspaces"])), ("barCenter", strs(&["clock"])), ("barRight", strs(&["tray", "net", "vol", "bat"])),
        ]),
        // SIGV: dark full-width bar at the bottom, the track in the middle, the clock right
        mk("bottom-bar", "нижняя панель", &[
            ("barPos", json!("bottom")), ("barFloat", json!(false)), ("barSplit", json!(false)), ("barPanel", json!("solid")), ("barAlpha", json!(0.92)), ("barHighlight", json!(false)),
            ("barWsStyle", json!("dots")), ("barSep", json!("line")), ("barHover", json!("line")),
            ("barLeft", strs(&["launcher", "workspaces", "tasks"])), ("barCenter", strs(&["media"])), ("barRight", strs(&["tray", "net", "vol", "bat", "clock"])),
        ]),
        // theme-cosmos / theme-zen / theme-xianxia / theme-wabisabi / theme-wasteland / theme-terminal / theme-hud: the same capsule bar in seven skins
        mk("skin-cosmos", "космос", &with(capsules("glass", 12), &[("barWsStyle", json!("circles"))]).into_iter().chain(capsule_mods.clone()).collect::<Vec<_>>()),
        mk("skin-zen", "дзен", &with(capsules("solid", 10), &[("barBorder", json!(0)), ("barShadow", json!(0)), ("barHighlight", json!(false)), ("barAlpha", json!(0.85)), ("barWsStyle", json!("dots"))]).into_iter().chain(capsule_mods.clone()).collect::<Vec<_>>()),
        mk("skin-xianxia", "сянься", &with(capsules("solid", 3), &[("barBorder", json!(1)), ("barWsStyle", json!("numbers"))]).into_iter().chain(capsule_mods.clone()).collect::<Vec<_>>()),
        mk("skin-wabisabi", "ваби-саби", &with(capsules("solid", 14), &[("barBorder", json!(0)), ("barHighlight", json!(false)), ("barShadow", json!(120)), ("barShadowSize", json!(6)), ("barWsStyle", json!("circles"))]).into_iter().chain(capsule_mods.clone()).collect::<Vec<_>>()),
        mk("skin-wasteland", "пустошь", &with(capsules("pixel", 0), &[("barBorder", json!(2)), ("barWsStyle", json!("boxes"))]).into_iter().chain(capsule_mods.clone()).collect::<Vec<_>>()),
        mk("skin-terminal", "терминальный бар", &with(capsules("solid", 0), &[("barBorder", json!(1)), ("barShadow", json!(0)), ("barHighlight", json!(false)), ("barWsStyle", json!("numbers"))]).into_iter().chain(capsule_mods.clone()).collect::<Vec<_>>()),
        mk("skin-hud", "прицельные уголки", &with(capsules("outline", 0), &[("barWsStyle", json!("numbers")), ("barAlpha", json!(0.7))]).into_iter().chain(capsule_mods).collect::<Vec<_>>()),
        // the ML4W desktop: floating groups, workspaces as a pill in the middle
        mk("ml4w", "как ML4W", &[
            ("barFloat", json!(true)), ("barSplit", json!(true)), ("barPills", json!(false)), ("barPanel", json!("solid")), ("barRadius", json!(12)), ("barWsStyle", json!("numbers")),
            ("barSep", json!("gap")), ("barHover", json!("soft")),
            ("barLeft", strs(&["launcher", "tasks"])), ("barCenter", strs(&["workspaces"])), ("barRight", strs(&["bt", "vol", "net", "tray", "power", "clock"])),
        ]),
        // a macOS-like menu bar: thin translucent strip, status icons and the clock right, no frame
        mk("macos-like", "как в macOS", &[
            ("barFloat", json!(false)), ("barSplit", json!(false)), ("barAlpha", json!(0.7)), ("barHighlight", json!(false)), ("barShadow", json!(0)), ("barSep", json!("gap")), ("barHover", json!("soft")),
            ("barLeft", strs(&["launcher", "tasks"])), ("barCenter", strs(&[])), ("barRight", strs(&["tray", "bt", "net", "vol", "bat", "clock", "control"])),
        ]),
        // a Windows-like taskbar: along the bottom, the launcher and the windows in the middle, the tray and the clock right
        mk("windows-like", "как в Windows", &[
            ("barPos", json!("bottom")), ("barFloat", json!(false)), ("barSplit", json!(false)), ("barAlpha", json!(0.85)), ("barHighlight", json!(false)), ("barSep", json!("gap")), ("barHover", json!("soft")),
            ("barLeft", strs(&["weather"])), ("barCenter", strs(&["launcher", "tasks"])), ("barRight", strs(&["tray", "kb", "net", "vol", "bat", "clock", "notif"])),
        ]),
    ]
}
