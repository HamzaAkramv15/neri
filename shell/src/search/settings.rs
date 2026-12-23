// Страницы и отдельные настройки: вкладки целиком («экраны») и записи указателя настроек (setindex_data.rs:
// «кофе», «предел заряда»). Провайдер получает готовые записи, поэтому в тестах не нужен ни язык, ни окно.

use super::{rank, Act, Group, Hit, Query, SearchProvider};

#[derive(Clone, Debug)]
pub struct SettingRec {
    pub tab: &'static str,
    /// название настройки как показано; пусто — это страница целиком
    pub label: String,
    /// название вкладки как показано
    pub tab_name: String,
    /// синонимы и слова вкладки через пробел
    pub kw: String,
    pub icon: String,
}

pub struct Settings {
    pub recs: Vec<SettingRec>,
}

impl Settings {
    /// записи шелла: каждая вкладка и каждая настройка из указателя
    pub fn from_shell() -> Settings {
        let mut recs = vec![];
        for tb in crate::settings::tabs() {
            recs.push(SettingRec { tab: tb.id, label: String::new(), tab_name: crate::i18n::tr(tb.name).to_string(), kw: format!("{} {}", tb.name, tb.find), icon: tb.icon.to_string() });
        }
        for e in crate::setindex::INDEX.iter().chain(crate::schema::entries().iter()) {
            let Some(tb) = crate::settings::find(e.tab) else { continue };
            recs.push(SettingRec {
                tab: e.tab,
                label: crate::i18n::tr(e.label).to_string(),
                tab_name: crate::i18n::tr(tb.name).to_string(),
                kw: format!("{} {}", e.label, e.kw),
                icon: tb.icon.to_string(),
            });
        }
        Settings { recs }
    }
}

impl SearchProvider for Settings {
    fn group(&self) -> Group {
        Group::Settings
    }

    fn query(&self, q: &Query) -> Vec<Hit> {
        if q.len < 2 {
            return vec![];
        }
        self.recs
            .iter()
            .filter_map(|r| {
                let page = r.label.is_empty();
                let main = if page { &r.tab_name } else { &r.label };
                // страница чуть выше настройки с тем же словом: «экраны» → сначала вкладка
                let s0 = rank::best(&[(main, 100), (&r.kw, 60), (if page { "" } else { &r.tab_name }, 40)], q.raw);
                let s = s0 + if page { 5 } else { 0 };
                (s0 > 0).then(|| {
                    let id = format!("set:{}:{}", r.tab, r.label);
                    let (title, sub) = if page {
                        (crate::tf!("настройки → {}", "settings → {}", "configurações → {}", r.tab_name), String::new())
                    } else {
                        (r.label.clone(), crate::tf!("настройки → {}", "settings → {}", "configurações → {}", r.tab_name))
                    };
                    let mut h = Hit::new(id, Group::Settings, title, Act::Setting(r.tab));
                    h.sub = sub;
                    h.icon = r.icon.clone();
                    h.score = s;
                    h
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(tab: &'static str, label: &str, tab_name: &str, kw: &str) -> SettingRec {
        SettingRec { tab, label: label.into(), tab_name: tab_name.into(), kw: kw.into(), icon: tab.into() }
    }

    fn sample() -> Settings {
        Settings {
            recs: vec![
                rec("displays", "", "Displays", "monitor screen resolution"),
                rec("power", "", "Power", "battery"),
                rec("power", "Charge limit", "Power", "battery 80 percent"),
                rec("power", "Caffeine", "Power", "keep awake"),
                rec("comfort", "Night light", "Comfort", "blue light warm"),
            ],
        }
    }

    fn top(q: &str) -> Vec<(String, Act)> {
        let mut v = sample().query(&Query::new(q));
        v.sort_by_key(|h| std::cmp::Reverse(h.score));
        v.into_iter().map(|h| (h.title, h.act)).collect()
    }

    #[test]
    fn a_page_is_found_by_its_name_and_its_words() {
        assert_eq!(top("displays")[0].1, Act::Setting("displays"));
        assert_eq!(top("resolution")[0].1, Act::Setting("displays"));
    }

    #[test]
    fn one_setting_opens_its_tab() {
        let t = top("charge");
        assert_eq!(t[0].0, "Charge limit");
        assert_eq!(t[0].1, Act::Setting("power"));
    }

    #[test]
    fn the_page_comes_before_its_settings_for_the_tab_name() {
        let t = top("power");
        assert!(t[0].0.contains("Power"), "{t:?}");
    }

    #[test]
    fn a_synonym_finds_a_setting() {
        assert_eq!(top("awake")[0].0, "Caffeine");
        assert_eq!(top("warm")[0].0, "Night light");
    }

    #[test]
    fn one_letter_finds_nothing() {
        assert!(top("p").is_empty());
    }

    #[test]
    fn the_shell_records_cover_every_tab() {
        let s = Settings::from_shell();
        for tb in crate::settings::tabs() {
            assert!(s.recs.iter().any(|r| r.tab == tb.id && r.label.is_empty()), "{}", tb.id);
        }
        assert!(s.recs.len() > 100);
    }

    #[test]
    fn the_real_index_finds_caffeine() {
        let hits = Settings::from_shell().query(&Query::new("caffeine"));
        assert!(!hits.is_empty());
    }
}
