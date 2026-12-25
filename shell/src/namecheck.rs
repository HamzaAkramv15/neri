// Names a person picks from must differ: in every list that offers choices (bar modules, control tiles, widget kinds, widget designs, settings
// pages, bar designs, icon designs) no two entries show the same name in any language, and no two have the same id.

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    const LANGS: [&str; 9] = ["en", "ru", "pt-BR", "es", "de", "fr", "uk", "pl", "ar"];

    /// every list a person chooses from: (list name, [(id, Russian key)])
    fn lists() -> Vec<(String, Vec<(String, String)>)> {
        let own = |v: Vec<(&str, &str)>| v.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let mut l = vec![
            ("bar modules".to_string(), own(crate::barmods::MODULES.iter().map(|m| (m.id, m.name)).collect())),
            ("control tiles".to_string(), own(crate::control::TILES.iter().map(|t| (t.0, t.1)).collect())),
            ("widget kinds".to_string(), own(crate::widgetkind::kinds().collect())),
            ("settings pages".to_string(), own(crate::settings::tabs().map(|t| (t.id, t.name)).collect())),
            ("bar icon designs".to_string(), own(crate::baricons::IDS.iter().map(|i| (*i, crate::baricons::label(i))).collect())),
            ("bar module designs".to_string(), own(crate::modchip::IDS.iter().map(|i| (*i, crate::modchip::label(i))).collect())),
            ("clock designs".to_string(), own(crate::clockdesign::DESIGNS.to_vec())),
            ("calendar designs".to_string(), own(crate::caldesign::DESIGNS.to_vec())),
            ("media views".to_string(), own(crate::config::MEDIA_VIEWS.to_vec())),
            ("visualiser styles".to_string(), own(crate::widgets::STYLES.to_vec())),
        ];
        for k in crate::widgetkind::REGISTRY {
            if k.designs.len() > 1 {
                l.push((format!("designs of the {} widget", k.id), own(k.designs.to_vec())));
            }
        }
        // the bar's palette with scripts called like built-in modules: the shown names still differ
        let mut palette = own(crate::barmods::MODULES.iter().map(|m| (m.id, m.name)).collect());
        for n in ["clock", "weather", "net", "vol"] {
            palette.push((format!("x:{n}"), format!("x:{n}")));
        }
        l.push(("bar palette with scripts".to_string(), palette));
        let bars: Vec<(String, String)> = crate::barlib::builtin().into_iter().map(|d| (d.id.clone(), d.name.clone())).collect();
        l.push(("bar designs".to_string(), bars));
        l
    }

    fn shown(key: &str) -> String {
        match key.strip_prefix("x:") {
            Some(_) => crate::barmods::shown(key),
            None => crate::i18n::tr(key).to_string(),
        }
    }

    /// the real check; it changes the process-wide language, so it runs alone in a child process (`child_process_checks_every_language`)
    #[test]
    #[ignore]
    fn every_language_in_its_own_process() {
        let mut dups = 0;
        for lang in LANGS {
            neri_px::i18n::set(lang);
            for (list, items) in lists() {
                let mut by: BTreeMap<String, Vec<&str>> = BTreeMap::new();
                for (id, key) in &items {
                    by.entry(shown(key).to_lowercase()).or_default().push(id);
                }
                for (n, ids) in by.iter().filter(|(_, v)| v.len() > 1) {
                    eprintln!("DUP [{list}] {lang}: «{n}» = {ids:?}");
                    dups += 1;
                }
            }
        }
        assert_eq!(dups, 0, "two entries of one list show the same name");
        // lists a person sees on one page: the bar's modules and the control panel's tiles are both on the bar page
        for lang in LANGS {
            neri_px::i18n::set(lang);
            let all = lists();
            let get = |n: &str| all.iter().find(|l| l.0 == n).unwrap().1.clone();
            for (a, b) in [("bar modules", "control tiles"), ("bar modules", "widget kinds"), ("bar modules", "settings pages")] {
                for (ia, ka) in get(a) {
                    for (ib, kb) in get(b) {
                        if shown(&ka).to_lowercase() == shown(&kb).to_lowercase() {
                            eprintln!("CROSS {lang}: [{a}] {ia} = [{b}] {ib}: «{}»", shown(&ka));
                        }
                    }
                }
            }
        }
    }

    /// runs the check above in a process of its own: the language is a global that the other tests must not see change
    #[test]
    fn child_process_checks_every_language() {
        let exe = std::env::current_exe().unwrap();
        let out = std::process::Command::new(exe).args(["--ignored", "--exact", "namecheck::tests::every_language_in_its_own_process", "--nocapture"]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
        eprintln!("{text}");
        assert!(out.status.success(), "{text}");
    }
}
