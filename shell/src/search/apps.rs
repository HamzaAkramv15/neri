// Программы: имя, общее название, ключевые слова, описание, id. Рядом с названием — подпись из общего названия
// или описания. «Недавнее» берёт самые частые и свежие по памяти выбора.

use super::{rank, Act, Group, Hit, Query, SearchProvider, Usage};

#[derive(Clone, Debug, Default)]
pub struct AppRec {
    pub id: String,
    pub name: String,
    pub generic: String,
    pub keywords: String,
    pub comment: String,
    pub icon: String,
}

pub struct Apps {
    pub apps: Vec<AppRec>,
}

fn hit(a: &AppRec, score: i32) -> Hit {
    let mut h = Hit::new(format!("app:{}", a.id), Group::Apps, a.name.clone(), Act::App(a.id.clone()));
    h.sub = if a.generic.is_empty() { a.comment.clone() } else { a.generic.clone() };
    h.icon = a.icon.clone();
    h.score = score;
    h
}

impl SearchProvider for Apps {
    fn group(&self) -> Group {
        Group::Apps
    }

    fn query(&self, q: &Query) -> Vec<Hit> {
        self.apps
            .iter()
            .filter_map(|a| {
                let s = rank::best(&[(&a.name, 100), (&a.generic, 80), (&a.keywords, 60), (&a.id, 50), (&a.comment, 30)], q.raw);
                (s > 0).then(|| hit(a, s))
            })
            .collect()
    }

    fn suggest(&self, usage: &Usage, now: u64) -> Vec<Hit> {
        usage
            .top("app:", 5, now)
            .into_iter()
            .filter_map(|k| self.apps.iter().find(|a| format!("app:{}", a.id) == k))
            .map(|a| hit(a, 1))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, generic: &str, kw: &str) -> AppRec {
        AppRec { id: id.into(), name: name.into(), generic: generic.into(), keywords: kw.into(), ..Default::default() }
    }

    fn sample() -> Apps {
        Apps {
            apps: vec![
                app("firefox", "Firefox", "Web Browser", "internet www"),
                app("org.gnome.Nautilus", "Files", "File Manager", "folder"),
                app("code", "Visual Studio Code", "Text Editor", "editor ide"),
                app("kitty", "kitty", "Terminal", ""),
            ],
        }
    }

    fn titles(h: &[Hit]) -> Vec<String> {
        let mut v = h.to_vec();
        v.sort_by_key(|h| std::cmp::Reverse(h.score));
        v.into_iter().map(|h| h.title).collect()
    }

    #[test]
    fn the_name_beats_the_generic_name_and_the_keywords() {
        let p = sample();
        assert_eq!(titles(&p.query(&Query::new("fire")))[0], "Firefox");
        assert_eq!(titles(&p.query(&Query::new("browser"))), ["Firefox"]);
        assert_eq!(titles(&p.query(&Query::new("internet"))), ["Firefox"]);
    }

    #[test]
    fn initials_and_typos_find_the_program() {
        let p = sample();
        assert_eq!(titles(&p.query(&Query::new("vsc"))), ["Visual Studio Code"]);
        assert_eq!(titles(&p.query(&Query::new("frefox"))), ["Firefox"]);
    }

    #[test]
    fn nothing_found_is_an_empty_list() {
        assert!(sample().query(&Query::new("qqqq")).is_empty());
    }

    #[test]
    fn the_hit_carries_what_the_launcher_needs() {
        let h = &sample().query(&Query::new("files"))[0];
        assert_eq!(h.id, "app:org.gnome.Nautilus");
        assert_eq!(h.act, Act::App("org.gnome.Nautilus".into()));
        assert_eq!(h.sub, "File Manager");
    }

    #[test]
    fn suggestions_are_the_programs_you_pick_most_and_latest() {
        let p = sample();
        let mut u = Usage::default();
        for _ in 0..3 {
            u.record("app:kitty", 100);
        }
        u.record("app:firefox", 100);
        u.record("app:gone", 100);
        u.record("sys:lock", 100);
        let s = p.suggest(&u, 100);
        assert_eq!(s.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), ["kitty", "Firefox"]);
        assert!(p.suggest(&Usage::default(), 0).is_empty());
    }
}
