// Panel looks taken from the reference designs in ~/CLAUDE/designs (panel/, widgets&panel/ and the full desktops), as built-in bar designs: each one is only a
// set of the ordinary bar settings, written as `key=value` text on top of the classic look (barlib::CLASSIC), so after applying it every part stays a
// setting (the notes with the picture of each are in ~/CLAUDE/designs-frames/panel/DESIGN-NOTES.md). The default look ("default") is the glass orbit.

use crate::barlib::{mk_spec, BarDesign};

/// (id, name, settings) of every design in this file
const DESIGNS: &[(&str, &str, &str)] = &[
    ("flat-strip", "плоская полоса", "barPanel=solid barBorder=0 barHighlight=false barShadow=0 barBlur=false barSep=gap barHover=soft barLeft=media barCenter=clock|weather|notif barRight=tray|bt|net|vol|bat|power"),
    ("island-plate", "островная плашка", "barFloat=true barWidthPc=55 barMargin=8 barPanel=glass barRadius=18 barWsStyle=dots barSep=gap barHover=soft barLeft=launcher|workspaces|temp barCenter=clock barRight=tray|bat"),
    ("capsules", "капсулы по модулям", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=glass barRadius=14 barSep=gap barHover=soft barWsStyle=dots barLeft=launcher|clock|cpu|ram barCenter=workspaces barRight=vol|bt|net|bat|power"),
    ("glass-strip", "стеклянная полоса", "barAlpha=0.7 barHighlight=false barShadow=0 barWsStyle=numbers barSep=line barHover=soft barLeft=workspaces|sep|cpu|temp|ram barCenter=media|clock|weather barRight=tray|notif|vol|bt|net|bat"),
    ("three-islands", "три острова", "barFloat=true barSplit=true barPanel=glass barRadius=14 barWsStyle=circles barSep=line barHover=soft barLeft=workspaces|sep|cpu|temp|ram barCenter=clock|weather barRight=tray|sep|vol|bt|net|bat"),
    ("thin-strip", "тонкая полоса", "barPanel=solid barAlpha=0.9 barBorder=0 barHighlight=false barShadow=0 barWsStyle=numbers barSep=gap barGap=6 barHover=line barLeft=workspaces barCenter=clock barRight=tray|net|vol|bat"),
    ("bottom-bar", "нижняя панель", "barPos=bottom barPanel=solid barAlpha=0.92 barHighlight=false barWsStyle=dots barSep=line barHover=line barLeft=launcher|workspaces|tasks barCenter=media barRight=tray|net|vol|bat|clock"),
    ("skin-cosmos", "космос", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=glass barRadius=12 barSep=gap barHover=soft barWsStyle=circles barLeft=launcher|cpu|clock|bat barCenter=media barRight=vol|net|temp|ram|control"),
    ("skin-zen", "дзен", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=solid barRadius=10 barSep=gap barHover=soft barBorder=0 barShadow=0 barHighlight=false barAlpha=0.85 barWsStyle=dots barLeft=launcher|cpu|clock|bat barCenter=media barRight=vol|net|temp|ram|control"),
    ("skin-xianxia", "сянься", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=solid barRadius=3 barSep=gap barHover=soft barBorder=1 barWsStyle=numbers barLeft=launcher|cpu|clock|bat barCenter=media barRight=vol|net|temp|ram|control"),
    ("skin-wabisabi", "ваби-саби", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=solid barRadius=14 barSep=gap barHover=soft barBorder=0 barHighlight=false barShadow=120 barShadowSize=6 barWsStyle=circles barLeft=launcher|cpu|clock|bat barCenter=media barRight=vol|net|temp|ram|control"),
    ("skin-wasteland", "пустошь", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=pixel barRadius=0 barSep=gap barHover=soft barBorder=2 barWsStyle=boxes barLeft=launcher|cpu|clock|bat barCenter=media barRight=vol|net|temp|ram|control"),
    ("skin-terminal", "терминальный бар", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=solid barRadius=0 barSep=gap barHover=soft barBorder=1 barShadow=0 barHighlight=false barWsStyle=numbers barLeft=launcher|cpu|clock|bat barCenter=media barRight=vol|net|temp|ram|control"),
    ("skin-hud", "прицельные уголки", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=outline barRadius=0 barSep=gap barHover=soft barWsStyle=numbers barAlpha=0.7 barLeft=launcher|cpu|clock|bat barCenter=media barRight=vol|net|temp|ram|control"),
    ("ml4w", "как ML4W", "barFloat=true barSplit=true barPanel=solid barRadius=12 barWsStyle=numbers barSep=gap barHover=soft barLeft=launcher|tasks barCenter=workspaces barRight=bt|vol|net|tray|power|clock"),
    ("macos-like", "как в macOS", "barAlpha=0.7 barHighlight=false barShadow=0 barSep=gap barHover=soft barLeft=launcher|tasks barCenter= barRight=tray|bt|net|vol|bat|clock|control"),
    ("windows-like", "как в Windows", "barPos=bottom barAlpha=0.85 barHighlight=false barSep=gap barHover=soft barLeft=weather barCenter=launcher|tasks barRight=tray|kb|net|vol|bat|clock|notif"),
    ("halcyon-pills", "три таблетки", "barFloat=true barSplit=true barPanel=glass barRadius=15 barWidthPc=40 barWsStyle=dots barSep=gap barHover=soft barLeft=workspaces|launcher barCenter=night barRight=vol|control|net|bt|power"),
    ("ricing-pastel", "пастельные капсулы", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=solid barRadius=12 barSep=gap barHover=soft barBorder=0 barShadow=40 barHighlight=false barWsStyle=circles barLeft=workspaces barCenter= barRight=ram|temp|bat|net|clock"),
    ("dock-bar", "нижняя таблетка", "barPos=bottom barFloat=true barPanel=glass barRadius=16 barWidthPc=70 barWsStyle=dots barSep=line barHover=soft barLeft=launcher|media|tasks barCenter=clock barRight=cpu|ram|vol|bt|net|notif|bat"),
    ("quickshell-hud", "тонкие рамки", "barFloat=true barSplit=true barPanel=outline barRadius=4 barSep=gap barHover=soft barAlpha=0.7 barWsStyle=numbers barBorder=1 barLeft=workspaces barCenter=clock barRight=cpu|ram|net|vol|bat"),
    ("halo-strip", "чёрная полоса", "barPanel=solid barAlpha=0.96 barBorder=0 barHighlight=false barShadow=0 barBlur=false barWsStyle=circles barSep=gap barHover=line barLeft=launcher|workspaces|media barCenter=clock barRight=vol|bat|kb"),
    ("vertical-rail", "боковая рейка", "barPos=left barFloat=true barPanel=glass barRadius=14 barHeight=36 barWsStyle=dots barSep=line barHover=soft barLeft=launcher|workspaces barCenter=clock barRight=vol|net|bat|power"),
    ("ornate-pills", "резные капсулы", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=solid barRadius=16 barSep=gap barHover=soft barBorder=1 barGap=14 barAlpha=0.8 barHighlight=false barWsStyle=numbers barLeft=workspaces|launcher barCenter=weather|clock barRight=tray|notif|net|bt"),
    ("tri-capsule", "цифры в капсуле", "barFloat=true barSplit=true barPanel=glass barRadius=16 barWsStyle=numbers barBorder=0 barSep=gap barHover=soft barLeft=workspaces barCenter=clock|media barRight=net|bt|vol|bat|power"),
    ("bare-text", "без плашки", "barPanel=outline barAlpha=0.05 barBorder=0 barHighlight=false barShadow=0 barBlur=false barSep=gap barHover=soft barLeft=workspaces|launcher barCenter= barRight=vol|bt|net|bat|power"),
    ("tags-bar", "полоса тегов", "barPanel=solid barAlpha=1.0 barBorder=0 barHighlight=false barShadow=0 barBlur=false barHeight=24 barWsStyle=numbers barSep=line barHover=line barLeft=workspaces barCenter= barRight=cpu|ram|vol|clock"),
    ("city-chips", "плашки-метки", "barFloat=true barSplit=true barPills=true barPillUnit=module barPanel=solid barRadius=8 barSep=gap barHover=soft barBorder=0 barHighlight=false barWsStyle=numbers barGap=4 barHeight=30 barLeft=workspaces|media barCenter=clock|weather barRight=tray|net|bt|vol|bat"),
    ("task-tabs", "вкладки окон", "barPanel=glass barAlpha=0.6 barHighlight=false barShadow=0 barHeight=26 barWsStyle=dots barSep=gap barHover=soft barLeft=launcher|tasks barCenter=clock barRight=tray|net|vol|bat"),
];

pub fn all() -> Vec<BarDesign> {
    DESIGNS.iter().map(|(id, name, spec)| mk_spec(id, name, spec)).collect()
}
