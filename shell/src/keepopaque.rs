// K-16: the unfocused-window fade (opacity 0.97) must not touch what is being watched. niri's rules cannot see what a window is doing, so
// the shell does: the programs that are making sound right now (the sound popup lists them) get an `opacity 1.0` rule while they play, written
// into the generated rules part through the config guard and removed when the sound stops. Fixed exemptions (players, games, picture in
// picture, screen-share targets) stay in base.kdl; this adds the browser tab and the game that nobody listed.
// i18n: none

use std::sync::Mutex;

static PLAYING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// the window app ids that match the programs making sound: a stream's program name is compared with each open window's app id, ignoring case and
/// the `.desktop` style prefix (`org.mozilla.firefox` matches the stream "Firefox")
pub fn matching(streams: &[String], windows: &[String]) -> Vec<String> {
    let norm = |s: &str| s.to_lowercase().replace(' ', "-");
    let mut out: Vec<String> = vec![];
    for w in windows {
        let wl = norm(w);
        let last = wl.rsplit('.').next().unwrap_or(&wl).to_string();
        if streams.iter().any(|s| {
            let sl = norm(s);
            !sl.is_empty() && (sl == wl || sl == last || wl.contains(&sl) && sl.len() >= 4)
        }) && !out.contains(w)
        {
            out.push(w.clone());
        }
    }
    out.sort();
    out
}

/// a niri match pattern for one app id: anchored, with every regex character escaped
pub fn pattern(id: &str) -> String {
    let mut p = String::from("^");
    for c in id.chars() {
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            p.push(c);
        } else {
            p.push('\\');
            p.push(c);
        }
    }
    p.push('$');
    p
}

/// the rule for the programs that are playing now; empty when none (so the rules part is byte-identical to before for a quiet desktop)
pub fn rule_kdl(ids: &[String]) -> String {
    if ids.is_empty() {
        return String::new();
    }
    let mut s = String::from("// K-16: these windows are making sound now: no fade while they are not focused\nwindow-rule {\n");
    for id in ids.iter().filter(|i| !i.is_empty() && i.len() <= 120 && !i.contains(['"', '\n'])) {
        s.push_str(&format!("    match is-active=false app-id=r#\"{}\"#\n", pattern(id)));
    }
    s.push_str("    opacity 1.0\n}\n");
    s
}

/// remember the set that is playing; true when it changed (the rules part must be written again)
pub fn set_playing(ids: Vec<String>) -> bool {
    let Ok(mut g) = PLAYING.lock() else { return false };
    if *g == ids {
        return false;
    }
    *g = ids;
    true
}

impl crate::app::App {
    /// the audio state changed: when the set of windows that are making sound changed, write the rules part again (the config guard checks it)
    pub fn keep_playing_opaque(&mut self) {
        if !self.st.set.keep_playing_opaque {
            if set_playing(vec![]) {
                crate::niricfg::write_rules();
            }
            return;
        }
        let streams: Vec<String> = self.st.audio.streams.iter().filter(|s| !s.muted).map(|s| s.app.clone()).collect();
        let windows: Vec<String> = self.st.niri.wins.iter().map(|w| w.app_id.clone()).filter(|a| !a.is_empty()).collect();
        if set_playing(matching(&streams, &windows)) {
            crate::niricfg::write_rules();
        }
    }
}

pub fn kdl(on: bool, l: &mut Vec<String>) {
    if !on {
        return;
    }
    let ids = PLAYING.lock().map(|g| g.clone()).unwrap_or_default();
    let r = rule_kdl(&ids);
    if !r.is_empty() {
        l.push(r.trim_end().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_finds_the_window_it_belongs_to() {
        let w = vec!["org.mozilla.firefox".to_string(), "kitty".to_string(), "steam_app_730".to_string()];
        assert_eq!(matching(&["Firefox".into()], &w), vec!["org.mozilla.firefox"]);
        assert_eq!(matching(&["kitty".into()], &w), vec!["kitty"]);
        assert!(matching(&["Spotify".into()], &w).is_empty(), "no window of that program: nothing");
        assert!(matching(&[], &w).is_empty());
        assert!(matching(&["".into()], &w).is_empty(), "an empty name matches nothing");
        assert!(matching(&["Fi".into()], &w).is_empty(), "a very short name does not match by containing");
    }

    #[test]
    fn the_rule_is_anchored_escaped_and_absent_when_nothing_plays() {
        assert_eq!(rule_kdl(&[]), "");
        let r = rule_kdl(&["org.mozilla.firefox".to_string(), "x\"y".to_string()]);
        assert!(r.contains(r##"app-id=r#"^org\.mozilla\.firefox$"#"##), "{r}");
        assert!(r.contains("opacity 1.0") && r.matches("window-rule").count() == 1);
        assert!(!r.contains("x\"y"), "an id with a quote is dropped, never written");
        assert_eq!(pattern("a.b+c"), r"^a\.b\+c$");
    }

    #[test]
    fn the_set_reports_only_a_real_change() {
        assert!(set_playing(vec!["a".into()]));
        assert!(!set_playing(vec!["a".into()]));
        assert!(set_playing(vec![]));
        assert!(!set_playing(vec![]));
    }
}
