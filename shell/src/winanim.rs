// How windows open and close in niri (the compositor draws it, not the shell). base.kdl keeps the pixel look's 4 px Bayer-grid dissolve; this
// part is written into the generated rules part (after base.kdl, so it wins) and only when the person's choice needs something else:
//   look      the look decides: orbit gets the Orbit fade-and-grow, hybrid and pixel keep the dissolve, plain gets a quiet fade
//   dissolve  the Bayer dissolve, whatever the look
//   fade      a plain fade
//   off       windows appear and vanish at once (also when animations are off, lite mode or reduce-motion is on)
// The Orbit numbers are measured from the design video (compare/motion in the notes): open 270 ms, out-cubic opacity, scale 0.93 -> 1;
// close 165 ms linear opacity, no movement. The shaders were run in a nested niri (tools/e2e.sh winanim), frame by frame.
// i18n: the labels are Russian keys (animtab.rs)

use neri_px::look::LookId;

pub const MODES: [&str; 4] = ["look", "dissolve", "fade", "off"];

/// what is drawn at last: "orbit", "dissolve", "fade" or "off"
pub fn effective(mode: &str, look: LookId, animate: bool) -> &'static str {
    if !animate || mode == "off" {
        return "off";
    }
    match mode {
        "dissolve" => "dissolve",
        "fade" => "fade",
        _ => match look {
            LookId::Orbit => "orbit",
            LookId::Plain => "fade",
            _ => "dissolve",
        },
    }
}

const OPEN_ORBIT: &str = r##"    window-open {
        duration-ms 270
        curve "cubic-bezier" 0.215 0.61 0.355 1.0
        custom-shader r#"
            vec4 open_color(vec3 coords_geo, vec3 size_geo) {
                float p = niri_clamped_progress;
                float s = 0.93 + 0.07 * p;
                vec2 c = (coords_geo.xy - 0.5) / s + 0.5;
                if (c.x < 0.0 || c.x > 1.0 || c.y < 0.0 || c.y > 1.0)
                    return vec4(0.0);
                return texture2D(niri_tex, (niri_geo_to_tex * vec3(c, 1.0)).st) * p;
            }
        "#
    }"##;

const OPEN_FADE: &str = r##"    window-open {
        duration-ms 180
        curve "ease-out-cubic"
        custom-shader r#"
            vec4 open_color(vec3 coords_geo, vec3 size_geo) {
                if (coords_geo.x < 0.0 || coords_geo.x > 1.0 || coords_geo.y < 0.0 || coords_geo.y > 1.0)
                    return vec4(0.0);
                return texture2D(niri_tex, (niri_geo_to_tex * coords_geo).st) * niri_clamped_progress;
            }
        "#
    }"##;

const CLOSE_FADE: &str = r##"    window-close {
        duration-ms DUR
        curve "linear"
        custom-shader r#"
            vec4 close_color(vec3 coords_geo, vec3 size_geo) {
                if (coords_geo.x < 0.0 || coords_geo.x > 1.0 || coords_geo.y < 0.0 || coords_geo.y > 1.0)
                    return vec4(0.0);
                return texture2D(niri_tex, (niri_geo_to_tex * coords_geo).st) * (1.0 - niri_clamped_progress);
            }
        "#
    }"##;

/// the lines for rules.kdl; nothing when the look's own dissolve in base.kdl is what is wanted
pub fn kdl(kind: &str, l: &mut Vec<String>) {
    let body = match kind {
        "orbit" => format!("{OPEN_ORBIT}\n{}", CLOSE_FADE.replace("DUR", "165")),
        "fade" => format!("{OPEN_FADE}\n{}", CLOSE_FADE.replace("DUR", "150")),
        "off" => "    window-open { off; }\n    window-close { off; }".to_string(),
        _ => return,
    };
    l.push("// how windows open and close (settings → animations → windows)".into());
    l.push("animations {".into());
    l.push(body);
    l.push("}".into());
    l.push(String::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(kind: &str) -> String {
        let mut l = vec![];
        kdl(kind, &mut l);
        l.join("\n")
    }

    #[test]
    fn the_look_picks_the_animation() {
        assert_eq!(effective("look", LookId::Orbit, true), "orbit");
        assert_eq!(effective("look", LookId::Hybrid, true), "dissolve");
        assert_eq!(effective("look", LookId::Pixel, true), "dissolve");
        assert_eq!(effective("look", LookId::Plain, true), "fade");
        assert_eq!(effective("dissolve", LookId::Orbit, true), "dissolve");
        assert_eq!(effective("fade", LookId::Hybrid, true), "fade");
    }

    #[test]
    fn off_and_reduced_motion_mean_no_animation() {
        assert_eq!(effective("off", LookId::Orbit, true), "off");
        assert_eq!(effective("look", LookId::Orbit, false), "off", "animations off, lite or reduce-motion");
        assert_eq!(effective("dissolve", LookId::Hybrid, false), "off");
    }

    #[test]
    fn the_orbit_numbers_are_the_measured_ones() {
        let t = text("orbit");
        assert!(t.contains("duration-ms 270") && t.contains("cubic-bezier\" 0.215 0.61 0.355 1.0"), "{t}");
        assert!(t.contains("0.93 + 0.07 * p"));
        assert!(t.contains("duration-ms 165") && t.contains("window-close"));
        assert!(t.starts_with("// how windows") && t.contains("animations {"));
    }

    #[test]
    fn the_dissolve_writes_nothing_and_off_writes_both() {
        assert_eq!(text("dissolve"), "");
        let o = text("off");
        assert!(o.contains("window-open { off; }") && o.contains("window-close { off; }"));
        let f = text("fade");
        assert!(f.contains("duration-ms 180") && f.contains("duration-ms 150") && !f.contains("0.93"));
    }

    #[test]
    fn every_block_is_balanced() {
        for k in ["orbit", "fade", "off"] {
            let t = text(k);
            assert_eq!(t.matches('{').count(), t.matches('}').count(), "{k}");
        }
    }
}
