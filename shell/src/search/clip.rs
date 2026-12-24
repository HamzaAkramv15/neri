// Буфер обмена: только чтение. Историю даёт clipboard v2 (другая ветка); здесь — договорённость о форме ответа
// и заглушка, пока её нет. Записи буфера не попадают в память выбора и не ищутся по одной букве:
// там бывают пароли.

use super::{rank, Act, Group, Hit, Query, SearchProvider};

#[derive(Clone, Debug, PartialEq)]
pub struct ClipItem {
    /// ключ записи, по которому лаунчер вставит её (строка cliphist)
    pub key: String,
    /// текст для поиска и показа; у картинок — подпись
    pub text: String,
    pub image: bool,
    /// запись закреплена
    pub pinned: bool,
}

/// То, что обязуется дать clipboard v2: недавние записи, самые новые первыми, не больше `limit`.
/// Вызывается при наборе, поэтому без ожидания диска и сети (читать из памяти).
pub trait ClipboardQuery {
    fn recent(&self, limit: usize) -> Vec<ClipItem>;
}

/// Пока clipboard v2 не подключён: пусто.
pub struct NoClipboard;

impl ClipboardQuery for NoClipboard {
    fn recent(&self, _limit: usize) -> Vec<ClipItem> {
        Vec::new()
    }
}

pub struct Clipboard<S: ClipboardQuery> {
    pub src: S,
}

/// сколько записей смотрим назад
const LOOK_BACK: usize = 200;

impl<S: ClipboardQuery> SearchProvider for Clipboard<S> {
    fn group(&self) -> Group {
        Group::Clipboard
    }

    fn query(&self, q: &Query) -> Vec<Hit> {
        if q.len < 2 {
            return vec![];
        }
        let items = self.src.recent(LOOK_BACK);
        let n = items.len() as i32;
        items
            .into_iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let one_line = c.text.split_whitespace().collect::<Vec<_>>().join(" ");
                let s = rank::score(&one_line, q.raw);
                (s > 0).then(|| {
                    let shown: String = one_line.chars().take(80).collect();
                    let mut h = Hit::new("", Group::Clipboard, shown, Act::Clip(c.key));
                    // новее — чуть выше при равном совпадении, закреплённое — ещё чуть
                    h.score = s + (n - i as i32).min(20) / 2 + if c.pinned { 10 } else { 0 };
                    h.sub = if c.image { crate::tf!("картинка", "image", "imagem") } else { String::new() };
                    h.icon = if c.pinned { "pin" } else { "copy" }.into();
                    h.private = true;
                    h
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake(Vec<ClipItem>);
    impl ClipboardQuery for Fake {
        fn recent(&self, limit: usize) -> Vec<ClipItem> {
            self.0.iter().take(limit).cloned().collect()
        }
    }

    fn item(key: &str, text: &str) -> ClipItem {
        ClipItem { key: key.into(), text: text.into(), image: false, pinned: false }
    }

    #[test]
    fn the_stub_gives_nothing() {
        let c = Clipboard { src: NoClipboard };
        assert!(c.query(&Query::new("hello")).is_empty());
    }

    #[test]
    fn items_are_found_by_text_and_never_remembered() {
        let c = Clipboard { src: Fake(vec![item("1", "ssh user@example.org"), item("2", "grocery list\n- milk")]) };
        let h = c.query(&Query::new("milk"));
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].act, Act::Clip("2".into()));
        assert!(h[0].private && h[0].id.is_empty());
        assert_eq!(h[0].title, "grocery list - milk");
    }

    #[test]
    fn one_letter_never_dumps_the_history() {
        let c = Clipboard { src: Fake(vec![item("1", "secret")]) };
        assert!(c.query(&Query::new("s")).is_empty());
    }

    #[test]
    fn a_long_entry_is_cut_for_the_row() {
        let c = Clipboard { src: Fake(vec![item("1", &format!("word {}", "x".repeat(500)))]) };
        assert_eq!(c.query(&Query::new("word"))[0].title.chars().count(), 80);
    }

    #[test]
    fn a_newer_item_is_above_an_older_one_with_the_same_match() {
        let c = Clipboard { src: Fake(vec![item("new", "note a"), item("old", "note b")]) };
        let mut h = c.query(&Query::new("note"));
        h.sort_by_key(|h| std::cmp::Reverse(h.score));
        assert_eq!(h[0].act, Act::Clip("new".into()));
    }
}
