// Открытые окна: по заголовку и по программе. Enter — показать окно, Alt+Enter — закрыть.

use super::{rank, Act, Group, Hit, Query, SearchProvider};

#[derive(Clone, Debug)]
pub struct WinRec {
    pub id: u64,
    pub title: String,
    pub app_id: String,
}

pub struct Windows {
    pub wins: Vec<WinRec>,
}

impl SearchProvider for Windows {
    fn group(&self) -> Group {
        Group::Windows
    }

    fn query(&self, q: &Query) -> Vec<Hit> {
        self.wins
            .iter()
            .filter_map(|w| {
                let s = rank::best(&[(&w.title, 100), (&w.app_id, 90)], q.raw);
                (s > 0).then(|| {
                    // окно живёт, пока открыто: память выбора ему не нужна, ключ — программа
                    let mut h = Hit::new(format!("win:{}", w.app_id), Group::Windows, w.title.clone(), Act::Focus(w.id));
                    h.sub = crate::tf!("окно · {}", "window · {}", "janela · {}", w.app_id);
                    h.icon = w.app_id.clone();
                    h.alt = Some(Act::Close(w.id));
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

    fn p() -> Windows {
        Windows {
            wins: vec![
                WinRec { id: 1, title: "Inbox - Mozilla Thunderbird".into(), app_id: "thunderbird".into() },
                WinRec { id: 2, title: "~/neri : zsh".into(), app_id: "kitty".into() },
                WinRec { id: 3, title: "Neri plan.md - Code".into(), app_id: "code".into() },
            ],
        }
    }

    #[test]
    fn a_window_is_found_by_title_or_program() {
        let w = p();
        assert_eq!(w.query(&Query::new("inbox"))[0].act, Act::Focus(1));
        assert_eq!(w.query(&Query::new("kitty"))[0].act, Act::Focus(2));
        assert!(w.query(&Query::new("zzzz")).is_empty());
    }

    #[test]
    fn alt_enter_closes_that_window() {
        let h = &p().query(&Query::new("thunder"))[0];
        assert_eq!(h.alt, Some(Act::Close(1)));
    }

    #[test]
    fn a_title_that_starts_with_the_query_comes_first() {
        let hits = p().query(&Query::new("neri"));
        assert_eq!(hits.len(), 2);
        let best = hits.iter().max_by_key(|h| h.score).unwrap();
        assert_eq!(best.act, Act::Focus(3));
    }
}
