English · [Русский](DESIGN-TOKENS.ru.md)

# Design tokens and motion of the Orbit look

Orbit is the look Neri is moving to as its default (decision of 2026-12-24); `hybrid` (what Neri was before), `pixel` and `plain` stay selectable in settings → look. This page is the contract that every surface of the look builds on. Nothing here is drawn by hand in a surface: a surface asks the tokens. The specification (our own words, nothing copied from any repository) is in the design folder; the code is `shell/px/src/tokens.rs` (colours, scales), `shell/px/src/motion.rs` (time and easing), `shell/px/src/look.rs` (the switch) and `shell/src/config.rs` (the setting and its migration).

## The look switch

The setting `look` is `orbit`, `hybrid`, `pixel` or `plain`. `Look::id` tells a surface which one is on; `Look::style` is `Style::ORBIT` (round corners, soft shadow, smooth icons, no bevel, no cells) for Orbit. Changing the look also sets `preset`, `reveal`, `iconPixel` and `glass` to what that look needs (`Settings::set_look`); the person's own colours, corners, radius and shadow stay.

A changed default never reaches an existing settings file by itself. At the first start with this version a file that has no `look` is checked once (`Settings::migrate_look`): if it contains none of the look keys (`preset`, `palette`, `accent`, `colors`, `tint`, `glass`, `lift`, `inner`, `light`, `corners`, `radius`, `shadow`, `iconPixel`, `iconTint`, `iconStyle`, `fontShell`, `fontFiles`, `fontView`, `font`, `blurShell`, `reveal`, `revealGrain`, `highContrast`, `wallAccent`) the person never chose a look and moves to the shipped default; otherwise they keep what they see (`hybrid`, or `plain` when their `preset` was `plain`). The version is saved as `lookV`. Settings → look → «go back to the previous look» returns to `hybrid` at any time.

The shipped default is one constant, `DEFAULT_LOOK` in `config.rs`. It stays `hybrid` until the bar, popups, widgets, settings and the other surfaces have been restyled; then it is changed to `orbit` and the golden pictures are updated (see "Switching the default").

## Colour roles

Ten roles, all editable: `background`, `surface`, `accent`, `accent2`, `text`, `text_sub`, `border`, `success`, `warning`, `error`. `Roles::from_seed(primary, secondary, light)` makes them from two hues (a wallpaper's two leading colours): the neutral ground takes the primary hue at a low saturation, lightness steps are fixed per mode, and every role that is drawn on the ground is lifted by `ensure_contrast` (steps of 0.025 in lightness) until it reaches its floor: text 10:1, `text_sub` 5:1, `accent` 4.6:1, `accent2` and the three status colours 4.5:1, measured against the worst of `background` and `surface`. All of them are above the project floor for icons (3:1). A second hue closer than 38 degrees to the first is replaced by the first plus 45 degrees. `Roles::from_accent` keeps the person's accent exactly and lifts it only if it cannot be read; `Roles::of_theme` reads the roles back from any finished `Theme` (any look, with the person's colour overrides and high contrast).

`wallpal::roles_of(palette, light)` is the bridge from the OKLab wallpaper engine: its accent and second colour become the two seeds. The engine is not duplicated.

`Theme::from_roles` fills every old slot of `Theme` from the roles, so the existing drawing code recolours at once; `Theme::accent2` is new, and `palette.json` now carries `accent2` and `error` for the GTK, Qt and terminal recolour.

## Derived tokens

`Tokens::derive(roles, opacity, radius)` (also `Look::tokens`, built from the active theme) gives:

- surfaces: `bg_crust`, `bg_mantle`, `bg_base`, `surface_hover`, `surface_active`, `accent_hover`, `on_accent` (the dark or the light ink, whichever reads better), `text_muted`;
- glass tiers, each alpha multiplied by the person's opacity (`glass`): bar 0.72 (hover 0.82, active 0.90), popup 0.82, solid popup 0.94, card 0.60 (hover 0.75, active 0.85);
- borders, all 1 px: glass 0.55, hover 0.95, focus (accent) 0.50, soft 0.25, and the top highlight line (0.07 on dark, 0.35 on light);
- `tile_on_fill` and `tile_on_border` for a switched-on tile (accent at 0.15 and 0.50);
- radii: `Radii::from_global(radius)`: the large radius is the person's global radius, small is half, medium three quarters, extra-large five quarters;
- shadows (`shadow_popup`: blur 16, alpha 0.35, 4 down; `shadow_bar`: 8, 0.25, 2 down);
- `Tokens::plate(Plate::Bar | Popup | PopupSolid | Card | Window | Toast)`: the default fill, border, radius, shadow and blur of each kind of plate, the starting point that a per-surface setting then changes.

The scales are constants: `tokens::SPACE` (2 to 24), the type scale `tokens::ty`, the control sizes `tokens::size`. Blur strength is global in the compositor; a surface only chooses on or off for its own rectangle, and the settings say so.

Readability: the tiers are the design density. Where a plate is more see-through than `SCRIM_FLOOR`, `Theme::scrim_for(plate)` still gives the backing that keeps text above its floor; a surface must ask it.

## Motion

Tokens in `motion.rs`: `FAST` 140 ms, `NORMAL` 240 ms, `SLOW` 350 ms; `CLOSE` 110 ms (a close is faster than an open). `Motion` (`Look::motion`) holds the switch, the global speed, the optional spring and six group multipliers (`Group::Window`, `Popup`, `Element`, `Tab`, `Hover`, `Panel`, 0.25 to 2); the old per-panel settings map onto them (windows, popups and notifications, menus, widgets and dock). `Motion::ms(token, group)` is 0 when animations are off, in reduce-motion and in lite mode, and with 0 every `progress` is 1 and every `Frame` is the final one: a surface needs no reduce-motion branch of its own.
Hover fills (buttons, toggle rows, slider knobs, settings cards, radio rows) glide over `FOLLOW_MS` 80 ms, out-cubic, measured on the reference video (a fill is complete within 2-3 frames at 30 fps); `motion::follow_hover` serves them and `follow` (FAST) keeps press, toggle knob and everything no video shows. Reduce motion makes them instant.

Easing: `ease_out_cubic` (everything big), `out_back(t, overshoot)` (small things: buttons 1.1, popups 1.15, the control panel 1.05, times the person's overshoot multiplier), `spring_unit` (stiffness 150, damping 18, the optional replacement), `ease_in_out_quad` and `ease_in_out_sine` for loops.

Reveals: `Motion::reveal(kind, elapsed, dur, opening, extent)` returns a `Frame { alpha, scale, dy, clip }`. `Reveal::Pop` grows 0.94 to 1 with a small overshoot, fades in and rises 10 px; `Slide` comes from under the bar by the surface's own height, clipped (`clip`), opacity 0.35 to 1; `Window` grows 0.92 to 1; `Fade` only fades. A close only fades. `Motion::page` is the page switch (opacity 0.55 to 1, 4 px up), `Motion::button_scale` the hover (1.08) and press (0.88) scale, `Motion::colour` the animated change of a colour, `shake_dx` the wrong-password shake (304 ms).

## API for other surfaces

```
let look = neri_px::look::Look::load("shell");          // or the Look the surface already holds
let t = &look.tokens;                                   // colours, glass, borders, radii
let p = t.plate(neri_px::tokens::Plate::Popup);         // fill, border, radius, shadow, blur
let m = &look.motion;                                   // durations, easing, reveals
let dur = m.normal(neri_px::motion::Group::Popup);      // 0 when motion is off
let f = m.reveal(neri_px::motion::Reveal::Pop, elapsed_ms, dur, true, 0.0);
```

## Picture and tests

`neri-shell shot tokens` and `neri-shell shot tokens --theme light` draw the token gallery (roles with their contrast, glass tiers over a colourful ground, radii, control sizes, the three curves and the durations) in every language. The unit tests are in `tokens.rs` (contrast floors for every hue, saturation and both modes, the glass tiers, radii, scales), `motion.rs` (curves, the spring, reveals, reduced motion, the shake), `look.rs` (the switch and the theme), `wallpal.rs` (the floors on a bright sky, a near-black picture, noise, grey fog, one colour and a sunset in every mode) and `config.rs` (the migration).

## Switching the default

When the surface jobs have landed: change `DEFAULT_LOOK` to `"orbit"` in `shell/src/config.rs` and `look` in `shell/data/defaults.json`, run `tools/golden.sh`, look at every changed picture, then `--update`.
