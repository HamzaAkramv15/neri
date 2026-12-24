use super::apps::{AppRec, Apps};
use super::windows::{WinRec, Windows};
use super::*;

fn engine() -> Engine {
    let apps = Apps {
        apps: ["Firefox", "Files", "Calendar", "Terminal", "Settings Manager", "Lockdown Tool"]
            .iter()
            .map(|n| AppRec { id: n.to_lowercase().replace(' ', "-"), name: n.to_string(), ..Default::default() })
            .collect(),
    };
    let wins = Windows { wins: vec![WinRec { id: 7, title: "Firefox Nightly".into(), app_id: "firefox".into() }, WinRec { id: 8, title: "notes".into(), app_id: "kitty".into() }] };
    Engine::new(vec![Box::new(calc::Calc), Box::new(apps), Box::new(wins), Box::new(actions::Actions::standard())])
}

fn apps_many() -> Apps {
    Apps { apps: (0..30).map(|i| AppRec { id: format!("a{i}"), name: format!("Tool {i}"), ..Default::default() }).collect() }
}

fn groups(r: &Results) -> Vec<Group> {
    r.groups.iter().map(|g| g.0).collect()
}

#[test]
fn an_empty_box_shows_recent_apps_and_actions_only() {
    let e = engine();
    let mut u = Usage::default();
    assert_eq!(e.search("", &u, 10).total(), 0, "a fresh install has nothing to suggest");
    u.record("app:terminal", 5);
    u.record("sys:night", 6);
    u.record("win:kitty", 6);
    let r = e.search("  ", &u, 10);
    assert_eq!(groups(&r), [Group::Recent]);
    let t: Vec<_> = r.flat().iter().map(|h| h.title.clone()).collect();
    assert_eq!(t.len(), 2, "{t:?}");
    assert!(r.flat().iter().all(|h| h.group == Group::Recent));
}

#[test]
fn the_best_group_is_first_and_every_group_has_a_header() {
    let e = engine();
    let r = e.search("fire", &Usage::default(), 0);
    assert_eq!(groups(&r)[0], Group::Apps, "a name that starts with the query beats a window that contains it");
    assert!(groups(&r).contains(&Group::Windows));
    let mut g = groups(&r);
    g.dedup();
    assert_eq!(g.len(), r.groups.len(), "one block per group");
}

#[test]
fn the_calculator_answer_is_above_everything() {
    let r = engine().search("2+2", &Usage::default(), 0);
    assert_eq!(groups(&r)[0], Group::Calc);
    assert_eq!(r.flat()[0].act, Act::Copy("4".into()));
}

#[test]
fn a_group_never_shows_more_than_its_limit() {
    let r = Engine::new(vec![Box::new(apps_many())]).search("tool", &Usage::default(), 0);
    assert_eq!(r.total(), PER_GROUP);
    let r = Engine::new(vec![Box::new(apps_many())]).limits(2, 20).search("tool", &Usage::default(), 0);
    assert_eq!(r.total(), 2);
}

#[test]
fn a_used_app_rises_inside_its_tier_but_not_over_a_better_tier() {
    let e = engine();
    let mut u = Usage::default();
    for _ in 0..50 {
        u.record("app:settings-manager", 100);
    }
    // «s»: «Settings Manager» (давний любимец) выше «Files», но «Settings Manager» всё равно не обогнал бы точное начало
    let r = e.search("se", &u, 100);
    let apps = &r.groups.iter().find(|g| g.0 == Group::Apps).unwrap().1;
    assert_eq!(apps[0].title, "Settings Manager");
    for _ in 0..50 {
        u.record("app:lockdown-tool", 100);
    }
    let r = e.search("cal", &u, 100);
    assert_eq!(r.groups.iter().find(|g| g.0 == Group::Apps).unwrap().1[0].title, "Calendar");
    // «lock»: «Lockdown Tool» по префиксу выше, и любимец ниже лишь по очкам, не по ступени
    let r = e.search("lock", &u, 100);
    assert_eq!(r.flat()[0].title.to_lowercase().contains("lock"), true);
}

#[test]
fn picking_remembers_apps_but_never_calculator_or_private_rows() {
    let e = engine();
    let mut u = Usage::default();
    let r = e.search("2+2", &u, 1);
    e.picked(r.flat()[0], &mut u, 1);
    assert!(u.is_empty());
    let r = e.search("firefox", &u, 1);
    let app = r.flat().into_iter().find(|h| h.group == Group::Apps).unwrap().clone();
    e.picked(&app, &mut u, 1);
    assert_eq!(u.top("app:", 5, 1), vec!["app:firefox"]);
    // и теперь он в «недавнем» до набора
    assert_eq!(e.search("", &u, 2).flat()[0].title, "Firefox");
}

#[test]
fn the_total_is_capped_and_the_best_group_survives() {
    fn many(g: Group, n: usize) -> Box<dyn SearchProvider> {
        struct M(Group, usize);
        impl SearchProvider for M {
            fn group(&self) -> Group {
                self.0
            }
            fn query(&self, _: &Query) -> Vec<Hit> {
                (0..self.1).map(|i| Hit { score: 500 - i as i32, ..Hit::new(format!("{:?}{i}", self.0), self.0, format!("{:?} {i}", self.0), Act::Sys("lock")) }).collect()
            }
        }
        Box::new(M(g, n))
    }
    let e = Engine::new(vec![many(Group::Apps, 9), many(Group::Windows, 9), many(Group::Actions, 9), many(Group::Settings, 9), many(Group::Files, 9), many(Group::Clipboard, 9)]);
    let r = e.search("x", &Usage::default(), 0);
    assert!(r.total() <= MAX_TOTAL);
    let r = e.limits(9, 8).search("x", &Usage::default(), 0);
    assert!(r.total() <= 8);
    assert!(r.groups.iter().all(|g| !g.1.is_empty()));
}

#[test]
fn a_hit_with_no_score_is_dropped() {
    struct Z;
    impl SearchProvider for Z {
        fn group(&self) -> Group {
            Group::Apps
        }
        fn query(&self, _: &Query) -> Vec<Hit> {
            vec![Hit::new("app:z", Group::Apps, "Z", Act::App("z".into()))]
        }
    }
    assert_eq!(Engine::new(vec![Box::new(Z)]).search("z", &Usage::default(), 0).total(), 0);
}

#[test]
fn every_group_has_a_title_and_a_limit() {
    for g in [Group::Calc, Group::Recent, Group::Apps, Group::Windows, Group::Actions, Group::Settings, Group::Files, Group::Clipboard] {
        assert!(!g.title().is_empty() && g.limit(3) >= 1);
    }
}

mod keyboard {
    use super::*;

    fn r() -> Results {
        let h = |g, n: &str| Hit { score: 1, ..Hit::new(n, g, n, Act::Sys("lock")) };
        Results { groups: vec![(Group::Apps, vec![h(Group::Apps, "a1"), h(Group::Apps, "a2")]), (Group::Windows, vec![h(Group::Windows, "w1")]), (Group::Actions, vec![h(Group::Actions, "x1"), h(Group::Actions, "x2")])] }
    }

    #[test]
    fn arrows_wrap_around() {
        let r = r();
        let mut n = Nav::default();
        n.up(&r);
        assert_eq!(n.current(&r).unwrap().title, "x2");
        n.down(&r);
        assert_eq!(n.cur, 0);
    }

    #[test]
    fn tab_jumps_to_the_first_row_of_the_next_group_and_wraps() {
        let r = r();
        let mut n = Nav::default();
        n.next_group(&r);
        assert_eq!(n.current(&r).unwrap().title, "w1");
        n.next_group(&r);
        assert_eq!(n.current(&r).unwrap().title, "x1");
        n.next_group(&r);
        assert_eq!(n.current(&r).unwrap().title, "a1");
        n.cur = 1;
        n.next_group(&r);
        assert_eq!(n.current(&r).unwrap().title, "w1");
    }

    #[test]
    fn shift_tab_goes_back_to_the_start_of_the_group_then_the_previous_one() {
        let r = r();
        let mut n = Nav { cur: 4 };
        n.prev_group(&r);
        assert_eq!(n.current(&r).unwrap().title, "x1");
        n.prev_group(&r);
        assert_eq!(n.current(&r).unwrap().title, "w1");
        n.prev_group(&r);
        assert_eq!(n.current(&r).unwrap().title, "a1");
        n.prev_group(&r);
        assert_eq!(n.current(&r).unwrap().title, "x1", "wraps to the last group");
    }

    #[test]
    fn alt_digits_pick_the_row_by_number_and_ignore_what_is_not_there() {
        let r = r();
        let mut n = Nav::default();
        assert_eq!(n.alt_digit(&r, 3), Some(2));
        assert_eq!(n.current(&r).unwrap().title, "w1");
        assert_eq!(n.alt_digit(&r, 9), None);
        assert_eq!(n.alt_digit(&r, 0), None);
        assert_eq!(n.cur, 2);
    }

    #[test]
    fn rows_have_headers_and_numbers_for_drawing() {
        let r = r();
        let rows = Nav::default().rows(&r);
        assert_eq!(rows.len(), 3 + 5);
        assert!(matches!(rows[0], Row::Header(Group::Apps)));
        assert!(matches!(rows[3], Row::Header(Group::Windows)));
        assert!(matches!(rows[4], Row::Hit { index: 2, alt: Some(3), .. }));
    }

    #[test]
    fn an_empty_result_has_no_cursor_and_no_panic() {
        let r = Results::default();
        let mut n = Nav { cur: 5 };
        n.down(&r);
        n.up(&r);
        n.next_group(&r);
        n.prev_group(&r);
        n.clamp(&r);
        assert!(n.current(&r).is_none());
        assert_eq!(n.alt_digit(&r, 1), None);
    }

    #[test]
    fn the_cursor_is_pulled_back_when_the_list_shrinks() {
        let r = r();
        let mut n = Nav { cur: 40 };
        n.clamp(&r);
        assert_eq!(n.cur, 4);
    }
}
