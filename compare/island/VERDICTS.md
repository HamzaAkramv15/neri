# Island / notch verdicts (branch island-orbit; Orbit look only, other looks keep their drawing)

Measured from the video (30 fps, crops in ~/CLAUDE/designs-frames/island/v30, per-frame bbox in bbox.csv): the pill grows 83 -> 234 px
wide in 11 frames (~370 ms), OutCubic-like with no visible overshoot; it shrinks 340 -> 206 px in 8 frames (~270 ms), so closing is ~0.75x of opening.

| Surface / state | Verdict |
|---|---|
| Body shape: flat top flush with the screen edge, round lower corners, one fill, ring on sides and bottom (standalone notch) | shown: match (Orbit: `bar::orbit_body`, no flared ears) |
| Same body inside the bar (embedded notch, `barNotch`) | shown: match (same painter; the old plate pushed above the edge is not used in Orbit) |
| Open panel tab row | not shown: derived from popkit segmented control (the video has no tab strip; pages are reached from the dashboard) |
| Dashboard page: cover, seek, transport, volume + brightness, quick tiles, notifications grouped by app | shown: match in structure (cover is round, tiles/sliders reuse the Control Centre kit); Pokemon "Team" card: not shown: no Neri equivalent, left out |
| System page: cpu and memory cards with live line graph, temperature, storage | shown: match in structure; graph is the shared pixel line graph (smooth curve not yet) |
| Calendar page | not shown: derived from the shared calendar widget |
| Tasks page, event pill with art (sparkles), banner with source label, chain morph | NOT DONE |
| Open / close timing | not matched yet: still OutCubic over the notch speed token (video: ~370 ms open, ~270 ms close) |
| Bar heights 28-56, scales 1.25/1.5/2.0 zoom checks, per-surface radius/alpha/blur/shadow via overrideMode on the new body | NOT DONE (existing bar_notch_* settings are honoured; radius 9 = untouched becomes the Orbit token 16) |
