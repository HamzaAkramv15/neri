// Ранг совпадения для поиска v2: целое слово > начало строки > начало слова > инициалы > внутри > опечатка > по буквам.
// Ступени разнесены не меньше чем на 100 очков, а надбавка за частоту и недавность не больше 50 (usage.rs), поэтому частая
// программа с совпадением «внутри» никогда не обгонит редкую с совпадением «в начале». Чистые функции.

use crate::searchfold::{fold, layout_alts, typo_prefix};

pub const EXACT: i32 = 1000;
pub const PREFIX: i32 = 900;
pub const WORD_START: i32 = 780;
pub const INITIALS: i32 = 680;
pub const SUBSTRING: i32 = 560;
pub const TYPO: i32 = 420;
pub const FUZZY: i32 = 300;
/// самая большая надбавка за частоту: меньше расстояния между ступенями
pub const MAX_BOOST: i32 = 50;

/// слова запроса в нижнем регистре и без значков; пусто — нечего искать
pub fn query_words(q: &str) -> Vec<String> {
    q.split_whitespace().map(fold).filter(|w| !w.is_empty()).collect()
}

fn is_sep(c: char) -> bool {
    !c.is_alphanumeric()
}

/// буквы запроса идут по порядку от начала слова, внутри одного слова, в окне не шире удвоенной длины запроса
fn compact_subsequence(hay: &str, w: &str) -> bool {
    let h: Vec<char> = hay.chars().collect();
    let wc: Vec<char> = w.chars().collect();
    let span = wc.len() * 2;
    (0..h.len()).filter(|&i| h[i] == wc[0] && (i == 0 || is_sep(h[i - 1]))).any(|i| {
        let mut j = 0;
        for (k, c) in h[i..].iter().enumerate() {
            if k >= span || is_sep(*c) {
                return false;
            }
            if *c == wc[j] {
                j += 1;
                if j == wc.len() {
                    return true;
                }
            }
        }
        false
    })
}

/// ступень одного слова запроса относительно уже «сглаженной» строки; 0 — не нашлось
fn word_tier(hay: &str, w: &str) -> i32 {
    if hay == w {
        return EXACT;
    }
    if hay.starts_with(w) {
        return PREFIX;
    }
    let mut anywhere = false;
    for (i, _) in hay.match_indices(w) {
        anywhere = true;
        if hay[..i].chars().last().is_some_and(is_sep) {
            return WORD_START;
        }
    }
    if w.chars().count() >= 2 {
        let initials: String = hay.split(is_sep).filter_map(|p| p.chars().next()).collect();
        if initials.starts_with(w) {
            return INITIALS;
        }
    }
    if anywhere {
        return SUBSTRING;
    }
    if w.chars().count() >= 3 && typo_prefix(hay, w) {
        return TYPO;
    }
    // буквы по порядку и недалеко друг от друга: только от трёх букв, иначе «ab» и «neri» находят всё подряд
    if w.chars().count() >= 3 && compact_subsequence(hay, w) {
        return FUZZY;
    }
    0
}

/// совпадение запроса с одной строкой: 0 — нет; иначе ступень минус малая поправка на длину строки
/// (короткое название выше длинного при равной ступени). Все слова запроса должны найтись.
pub fn score(hay: &str, q: &str) -> i32 {
    let words = query_words(q);
    if words.is_empty() {
        return 0;
    }
    let h = fold(hay);
    let s = score_folded(&h, &words);
    if s > 0 {
        return s;
    }
    // запрос не в той раскладке: «ашкуащч» → firefox; чуть ниже прямого совпадения
    let alt = layout_alts(q.trim()).into_iter().map(|a| score_folded(&h, &query_words(&a))).max().unwrap_or(0);
    alt * 9 / 10
}

/// то же для строки, которую уже привели через fold, и разобранного запроса (кэш файлов: не сглаживать заново на каждую букву)
pub fn score_folded(h: &str, words: &[String]) -> i32 {
    if words.is_empty() || h.is_empty() {
        return 0;
    }
    let whole = words.join(" ");
    let tier = if words.len() > 1 && h.starts_with(&whole) {
        PREFIX
    } else {
        let mut worst = EXACT;
        for w in words {
            let t = word_tier(h, w);
            if t == 0 {
                return 0;
            }
            worst = worst.min(t);
        }
        // несколько слов, но не подряд с начала: не выше «начала слова»
        if words.len() > 1 { worst.min(WORD_START) } else { worst }
    };
    tier - (h.chars().count().min(60) as i32) / 4
}

/// лучший из нескольких полей с весами: (строка, вес в процентах); поле с малым весом не обгоняет главное
pub fn best(fields: &[(&str, i32)], q: &str) -> i32 {
    fields.iter().filter(|(t, _)| !t.is_empty()).map(|(t, w)| score(t, q) * w / 100).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiers_come_in_the_promised_order() {
        let exact = score("firefox", "firefox");
        let prefix = score("Firefox Web Browser", "fire");
        let word = score("Mozilla Firefox", "fire");
        let initials = score("Visual Studio Code", "vsc");
        let sub = score("Prefirefoxed", "fire");
        let typo = score("Firefox", "frefox");
        let fuzzy = score("Telegram Desktop", "tlgm");
        assert!(exact > prefix, "{exact} {prefix}");
        assert!(prefix > word && word > initials && initials > sub && sub > typo, "{prefix} {word} {initials} {sub} {typo}");
        assert!(typo > fuzzy && fuzzy > 0, "{typo} {fuzzy}");
    }

    #[test]
    fn nothing_matches_nothing() {
        assert_eq!(score("Firefox", ""), 0);
        assert_eq!(score("Firefox", "   "), 0);
        assert_eq!(score("", "fire"), 0);
        assert_eq!(score("Firefox", "zzz"), 0);
    }

    #[test]
    fn two_letters_do_not_match_by_scattered_letters() {
        assert_eq!(score("Calendar", "cr"), 0);
        assert!(score("Calendar", "cld") > 0);
        assert_eq!(score("Inbox - Mozilla Thunderbird", "neri"), 0);
    }

    #[test]
    fn every_word_of_the_query_must_be_found() {
        assert!(score("Visual Studio Code", "studio code") > 0);
        assert_eq!(score("Visual Studio Code", "studio gimp"), 0);
        // подряд с начала лучше, чем вразнобой
        assert!(score("Dark Mode Toggle", "dark mode") > score("Toggle dark mode", "mode dark"));
    }

    #[test]
    fn a_shorter_name_wins_a_tie_on_the_tier() {
        assert!(score("Files", "fi") > score("Files and Folders Manager", "fi"));
    }

    #[test]
    fn accents_cases_and_yo_are_forgiven() {
        assert_eq!(score("Café", "CAFE"), score("Cafe", "cafe"));
        assert!(score("Ёлка", "елка") >= PREFIX - 5);
    }

    #[test]
    fn a_query_in_the_wrong_layout_still_finds_it_but_lower() {
        let direct = score("Firefox", "firefox");
        let wrong = score("Firefox", "ашкуащч"); // i18n-ok
        assert!(wrong > 0 && wrong < direct, "{wrong} {direct}");
    }

    #[test]
    fn a_weak_field_never_beats_the_main_one() {
        let main = best(&[("Terminal", 100), ("a program to run commands", 30)], "term");
        let weak = best(&[("Konsole", 100), ("terminal emulator", 30)], "term");
        assert!(main > weak);
    }

    #[test]
    fn the_biggest_boost_stays_below_the_gap_between_tiers() {
        // самая длинная строка на высокой ступени против самой короткой на следующей
        let tiers = [EXACT, PREFIX, WORD_START, INITIALS, SUBSTRING, TYPO, FUZZY];
        for w in tiers.windows(2) {
            assert!(w[0] - 15 > w[1] + MAX_BOOST, "{} {}", w[0], w[1]);
        }
    }
}
