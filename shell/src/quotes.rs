// Виджет «цитата»: одна фраза в день (меняется в полночь, ничего не опрашивает), три дизайна — классический, японский (настоящие ことわざ, пословицы,
// вертикально, с переводом) и газетный. Свои цитаты — в ~/.config/neri/quotes.txt, по одной в строке: «текст — автор»; они идут в тот же круг
// и заменяют встроенные английские, пока файл не пуст. Тексты цитат — данные, а не надписи интерфейса: на язык оболочки они не переводятся.

use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{C, R};
use crate::ui::Ui;

pub const DESIGNS: &[(&str, &str)] = &[("", "классический"), ("washi", "японский"), ("editorial", "газетный")];

pub struct Quote {
    pub text: String,
    pub who: String,
}

/// проверяемые по источнику; народные — подписаны «Proverb». Порядок: первые двенадцать — прежние (картинки в эталонах берут их по номеру)
const BUILTIN: &[(&str, &str)] = &[
    ("I think, therefore I am.", "René Descartes"),
    ("The unexamined life is not worth living.", "Socrates, in Plato's Apology"),
    ("A journey of a thousand miles begins with a single step.", "Lao Tzu"),
    ("The map is not the territory.", "Alfred Korzybski"),
    ("Premature optimization is the root of all evil.", "Donald Knuth"),
    ("Talk is cheap. Show me the code.", "Linus Torvalds"),
    ("The best way to predict the future is to invent it.", "Alan Kay"),
    ("Simple things should be simple, complex things should be possible.", "Alan Kay"),
    ("Programs must be written for people to read, and only incidentally for machines to execute.", "Abelson and Sussman"),
    ("Perfection is achieved not when there is nothing more to add, but when there is nothing left to take away.", "Antoine de Saint-Exupéry"),
    ("Make it work, make it right, make it fast.", "Kent Beck"),
    ("Stay hungry, stay foolish.", "Whole Earth Catalog"),
    ("The only thing we have to fear is fear itself.", "Franklin D. Roosevelt"),
    ("Well begun is half done.", "Proverb"),
    ("Know thyself.", "Inscription at Delphi"),
    ("Fortune favors the bold.", "Latin proverb"),
    ("Knowledge is power.", "Francis Bacon"),
    ("We are what we repeatedly do. Excellence, then, is not an act, but a habit.", "Will Durant"),
    ("Imagination is more important than knowledge.", "Albert Einstein"),
    ("Nothing in life is to be feared, it is only to be understood.", "Marie Curie"),
    ("If I have seen further, it is by standing on the shoulders of giants.", "Isaac Newton"),
    ("The important thing is not to stop questioning.", "Albert Einstein"),
    ("What I cannot create, I do not understand.", "Richard Feynman"),
    ("The first principle is that you must not fool yourself, and you are the easiest person to fool.", "Richard Feynman"),
    ("Not all those who wander are lost.", "J. R. R. Tolkien"),
    ("It is a far, far better thing that I do, than I have ever done.", "Charles Dickens"),
    ("All happy families are alike; each unhappy family is unhappy in its own way.", "Leo Tolstoy"),
    ("So we beat on, boats against the current, borne back ceaselessly into the past.", "F. Scott Fitzgerald"),
    ("The only way to do great work is to love what you do.", "Steve Jobs"),
    ("Genius is one per cent inspiration, ninety-nine per cent perspiration.", "Thomas Edison"),
    ("Simplicity is prerequisite for reliability.", "Edsger W. Dijkstra"),
    ("Testing shows the presence, not the absence of bugs.", "Edsger W. Dijkstra"),
    ("Debugging is twice as hard as writing the code in the first place.", "Brian Kernighan"),
    ("Controlling complexity is the essence of computer programming.", "Brian Kernighan"),
    ("There are only two hard things in Computer Science: cache invalidation and naming things.", "Phil Karlton"),
    ("Any sufficiently advanced technology is indistinguishable from magic.", "Arthur C. Clarke"),
    ("The future is already here; it's just not evenly distributed.", "William Gibson"),
    ("Software is eating the world.", "Marc Andreessen"),
    ("Unix was not designed to stop its users from doing stupid things, as that would also stop them from doing clever things.", "Doug Gwyn"),
    ("The most dangerous phrase in the language is: we've always done it this way.", "Grace Hopper"),
    ("It is easier to ask forgiveness than it is to get permission.", "Grace Hopper"),
    ("A ship in harbor is safe, but that is not what ships are built for.", "John A. Shedd"),
    ("The best time to plant a tree was twenty years ago. The second best time is now.", "Proverb"),
    ("Rome was not built in a day.", "Proverb"),
    ("A rolling stone gathers no moss.", "Proverb"),
    ("Where there is a will, there is a way.", "Proverb"),
    ("Actions speak louder than words.", "Proverb"),
    ("The pen is mightier than the sword.", "Edward Bulwer-Lytton"),
    ("Slow and steady wins the race.", "Aesop"),
    ("Look before you leap.", "Proverb"),
    ("Practice makes perfect.", "Proverb"),
    ("Little strokes fell great oaks.", "Proverb"),
    ("Well done is better than well said.", "Benjamin Franklin"),
    ("Lost time is never found again.", "Benjamin Franklin"),
    ("Courage is grace under pressure.", "Ernest Hemingway"),
    ("The only limit to our realization of tomorrow will be our doubts of today.", "Franklin D. Roosevelt"),
    ("He who knows that enough is enough will always have enough.", "Lao Tzu"),
    ("Nature does not hurry, yet everything is accomplished.", "Lao Tzu"),
    ("Knowing others is intelligence; knowing yourself is true wisdom.", "Lao Tzu"),
    ("He who has a why to live can bear almost any how.", "Friedrich Nietzsche"),
    ("That which does not kill us makes us stronger.", "Friedrich Nietzsche"),
    ("Without music, life would be a mistake.", "Friedrich Nietzsche"),
    ("Hell is other people.", "Jean-Paul Sartre"),
    ("One must imagine Sisyphus happy.", "Albert Camus"),
    ("Man is condemned to be free.", "Jean-Paul Sartre"),
    ("The limits of my language mean the limits of my world.", "Ludwig Wittgenstein"),
    ("Whereof one cannot speak, thereof one must be silent.", "Ludwig Wittgenstein"),
    ("Happiness depends upon ourselves.", "Aristotle"),
    ("The beginning is the most important part of the work.", "Plato"),
    ("Do what you can, with what you have, where you are.", "Theodore Roosevelt"),
    ("The good thing about science is that it's true whether or not you believe in it.", "Neil deGrasse Tyson"),
    ("Look up at the stars and not down at your feet.", "Stephen Hawking"),
    ("I am among those who think that science has great beauty.", "Marie Curie"),
    ("Life is like riding a bicycle. To keep your balance, you must keep moving.", "Albert Einstein"),
    ("The purpose of our lives is to be happy.", "Dalai Lama"),
    ("I have always imagined that Paradise will be a kind of library.", "Jorge Luis Borges"),
    ("A reader lives a thousand lives before he dies.", "George R. R. Martin"),
    ("Not everything that is faced can be changed, but nothing can be changed until it is faced.", "James Baldwin"),
    ("I am not afraid of storms, for I am learning how to sail my ship.", "Louisa May Alcott"),
    ("Don't count the days, make the days count.", "Muhammad Ali"),
    ("All models are wrong, but some are useful.", "George Box"),
    ("The purpose of abstraction is not to be vague, but to create a new semantic level in which one can be absolutely precise.", "Edsger W. Dijkstra"),
    ("Beware of bugs in the above code; I have only proved it correct, not tried it.", "Donald Knuth"),
    ("The art of programming is the art of organizing complexity.", "Edsger W. Dijkstra"),
    ("Simplicity is the soul of efficiency.", "Austin Freeman"),
    ("Less is more.", "Ludwig Mies van der Rohe"),
    ("Form follows function.", "Louis Sullivan"),
    ("Art is the lie that enables us to realize the truth.", "Pablo Picasso"),
    ("I must not fear. Fear is the mind-killer.", "Frank Herbert"),
    ("Space is big. You just won't believe how vastly, hugely, mind-bogglingly big it is.", "Douglas Adams"),
    ("Don't Panic.", "Douglas Adams"),
    ("The sky above the port was the color of television, tuned to a dead channel.", "William Gibson"),
    ("Knowing is not enough; we must apply.", "Johann Wolfgang von Goethe"),
    ("Great things are done by a series of small things brought together.", "Vincent van Gogh"),
    ("I dream my painting and I paint my dream.", "Vincent van Gogh"),
    ("A man who dares to waste one hour of time has not discovered the value of life.", "Charles Darwin"),
    ("Ancora imparo: I am still learning.", "Michelangelo"),
    ("Never put off to tomorrow what you can do today.", "Thomas Jefferson"),
    ("In the end, we will remember not the words of our enemies, but the silence of our friends.", "Martin Luther King Jr."),
    ("Injustice anywhere is a threat to justice everywhere.", "Martin Luther King Jr."),
    ("The arc of the moral universe is long, but it bends toward justice.", "Martin Luther King Jr."),
    ("It always takes longer than you expect, even when you take into account Hofstadter's Law.", "Douglas Hofstadter"),
    ("The best code is no code at all.", "Jeff Atwood"),
    ("Adding manpower to a late software project makes it later.", "Fred Brooks"),
];

/// ことわざ: японский текст и его смысл (первые двенадцать — прежние)
pub const PROVERBS: &[(&str, &str)] = &[
    ("七転び八起き", "Fall seven times, get up eight."),
    ("一期一会", "One time, one meeting: treasure every encounter."),
    ("初心忘るべからず", "Never forget your beginner's spirit."),
    ("石の上にも三年", "Three years on a stone: perseverance wins."),
    ("猿も木から落ちる", "Even monkeys fall from trees."),
    ("花より団子", "Dumplings over flowers: substance over show."),
    ("急がば回れ", "In a hurry, take the long way round."),
    ("継続は力なり", "Continuing is power."),
    ("塵も積もれば山となる", "Even dust, piled up, becomes a mountain."),
    ("百聞は一見に如かず", "Seeing once beats hearing a hundred times."),
    ("知らぬが仏", "Not knowing is bliss."),
    ("雨降って地固まる", "After the rain, the ground hardens."),
    ("案ずるより産むが易し", "Giving birth is easier than worrying about it."),
    ("笑う門には福来る", "Fortune comes to a merry house."),
    ("千里の道も一歩から", "A journey of a thousand ri starts with a single step."),
    ("袖振り合うも多生の縁", "Even a brush of sleeves is fate from past lives."),
    ("灯台下暗し", "It is dark at the foot of the lighthouse."),
    ("犬も歩けば棒に当たる", "A dog that walks about may meet a stick: luck comes to the active."),
    ("木を見て森を見ず", "Seeing the trees, not the forest."),
    ("郷に入っては郷に従え", "When in a village, follow the village."),
    ("論より証拠", "Proof over argument."),
    ("失敗は成功のもと", "Failure is the root of success."),
    ("好きこそものの上手なれ", "What one loves, one gets good at."),
    ("温故知新", "Learn the new by studying the old."),
    ("十人十色", "Ten people, ten colours: everyone is different."),
    ("以心伝心", "Understanding from heart to heart, without words."),
    ("一石二鳥", "Two birds with one stone."),
    ("光陰矢の如し", "Time flies like an arrow."),
    ("能ある鷹は爪を隠す", "A skilled hawk hides its claws."),
    ("井の中の蛙大海を知らず", "A frog in a well does not know the ocean."),
    ("備えあれば憂いなし", "If you are prepared, you have nothing to fear."),
    ("早起きは三文の徳", "Rising early is worth a little extra."),
    ("終わり良ければ全て良し", "All is well that ends well."),
    ("可愛い子には旅をさせよ", "Send a dear child on a journey."),
    ("虎穴に入らずんば虎子を得ず", "Without entering the tiger's den, you will not get the cub."),
    ("二兎を追う者は一兎をも得ず", "Chase two hares and you catch neither."),
];

pub fn file() -> std::path::PathBuf {
    neri_px::paths::config_dir().join("neri").join("quotes.txt")
}

/// строки «текст — автор» (автор необязателен); пустые и «#…» пропускаются
pub fn parse(text: &str) -> Vec<Quote> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.rsplit_once(" — ").or_else(|| l.rsplit_once(" - ")) {
            Some((t, a)) if !t.trim().is_empty() => Quote { text: t.trim().to_string(), who: a.trim().to_string() },
            _ => Quote { text: l.to_string(), who: String::new() },
        })
        .collect()
}

/// цитаты: свои из файла, а без них — встроенные
pub fn all() -> Vec<Quote> {
    if MOCK_DAY.lock().ok().is_some_and(|m| m.is_some()) {
        return BUILTIN.iter().map(|(t, a)| Quote { text: t.to_string(), who: a.to_string() }).collect();
    }
    // перерисовка раз в минуту и при наведении в галерее: файл читается только когда его изменили
    type QuoteCache = Option<(Option<std::time::SystemTime>, Vec<(String, String)>)>;
    thread_local! {
        static CACHE: std::cell::RefCell<QuoteCache> = const { std::cell::RefCell::new(None) };
    }
    let path = file();
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.as_ref().is_none_or(|(m, _)| *m != mtime) {
            let mut mine: Vec<(String, String)> = std::fs::read_to_string(&path).map(|t| parse(&t).into_iter().map(|q| (q.text, q.who)).collect()).unwrap_or_default();
            if mine.is_empty() {
                mine = BUILTIN.iter().map(|(t, a)| (t.to_string(), a.to_string())).collect();
            }
            *c = Some((mtime, mine));
        }
        c.as_ref().map(|(_, v)| v.iter().map(|(t, a)| Quote { text: t.clone(), who: a.clone() }).collect()).unwrap_or_default()
    })
}

/// номер дня (с 1970-01-01) по местному календарю: фраза меняется в полночь
/// образец для картинок (`shot`): день зафиксирован, свой файл цитат не читается, чтобы эталон не зависел от даты и от файла
static MOCK_DAY: std::sync::Mutex<Option<i64>> = std::sync::Mutex::new(None);

pub fn set_mock_day(d: Option<i64>) {
    if let Ok(mut m) = MOCK_DAY.lock() {
        *m = d;
    }
}

fn day_number() -> i64 {
    if let Some(d) = MOCK_DAY.lock().ok().and_then(|m| *m) {
        return d;
    }
    let tm = crate::clock::local_now();
    crate::widgets::days_from_civil(tm.year, tm.mon, tm.day)
}

/// номер фразы дня: шаг 37 по кругу (n и 37 взаимно просты — каждая фраза выйдет ровно раз за n дней), чтобы соседние дни не были соседями
/// в списке; у образцов для картинок (`shot`) — номер как есть
pub fn of_the_day(n: usize, day: i64) -> usize {
    if n == 0 {
        return 0;
    }
    let mock = MOCK_DAY.lock().ok().is_some_and(|m| m.is_some());
    let stride: i64 = if mock || n.is_multiple_of(37) { 1 } else { 37 };
    (day.rem_euclid(n as i64) * stride).rem_euclid(n as i64) as usize
}


/// перенос по словам с бюджетом строк: не влезло — последняя строка кончается «…», а не обрывается на середине фразы
fn lines_of(ui: &mut Ui, face: font::Face, text: &str, width: i32, max_lines: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if cur.is_empty() || ui.f.width(face, &next) <= width {
            cur = next;
        } else {
            out.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    if out.len() > max_lines.max(1) {
        out.truncate(max_lines.max(1));
        let last = out.last().cloned().unwrap_or_default();
        let cut = ui.f.elide(face, &format!("{}…", last.trim_end_matches(['.', ',', ';', ':', ' '])), width);
        // elide режет справа и ставит «…» сам; если строка влезла целиком вместе с «…» — оставляем как есть
        *out.last_mut().unwrap() = if ui.f.width(face, &format!("{}…", last.trim_end_matches(['.', ',', ';', ':', ' ']))) <= width { format!("{}…", last.trim_end_matches(['.', ',', ';', ':', ' '])) } else { cut };
    }
    out
}

fn draw_lines(ui: &mut Ui, face: font::Face, x: i32, y: i32, width: i32, lines: &[String], c: C) -> i32 {
    let lh = ui.f.line(face);
    for (i, l) in lines.iter().enumerate() {
        ui.text_in(face, R::new(x, y + i as i32 * lh, width, lh), l, c);
    }
    lines.len() as i32 * lh
}

pub(crate) fn draw(ui: &mut Ui, st: &crate::app::State, w: &Widget, r: R, c: C) {
    crate::widgets::panel(ui, st, w, r);
    let t = ui.t;
    let pad = if w.frame { 14 } else { 4 };
    let lines: i32 = match w.size.as_str() {
        "s" => 3,
        "l" => 6,
        _ => 4,
    };
    match w.design.as_str() {
        "washi" => washi(ui, w, r, c, pad),
        "editorial" => {
            let qs = all();
            let q = &qs[of_the_day(qs.len(), day_number())];
            // шапка-линейка, цитата крупнее, автор в разрядку, нижняя линейка
            ui.cv.fill(R::new(pad, pad, r.w - 2 * pad, 2), t.text_dim);
            let y = pad + 8;
            let face = if w.size == "s" { PX } else { font::px(24) };
            let lh = ui.f.line(face);
            // строк — сколько влезает между верхней линейкой и подписью автора
            let free = (r.h - pad - 30) - y;
            let max_lines = ((free / lh).max(1) as usize).min(lines as usize);
            let ls = lines_of(ui, face, &q.text, r.w - 2 * pad, max_lines);
            let probe = ls.len() as i32 * lh;
            let y = y + ((free - probe) / 2).max(0);
            let h = draw_lines(ui, face, pad, y, r.w - 2 * pad, &ls, t.text_hi);
            if !q.who.is_empty() {
                let who = q.who.to_uppercase();
                crate::clockdesign::spaced(ui, PX, pad, r.h - pad - 16 - 8, &who, c, 1);
            }
            ui.cv.fill(R::new(pad, r.h - pad - 4, r.w - 2 * pad, 1), t.border);
            let _ = h;
        }
        _ => {
            let qs = all();
            let q = &qs[of_the_day(qs.len(), day_number())];
            // кавычки пиксельными блоками (шрифт рисует «“» косыми чёрточками), текст и автор по высоте посередине карточки
            let tx = pad + 30;
            let tw = r.w - tx - pad;
            // the quote one step larger than the author line (hierarchy), the author under it, left, quieter, with a short accent rule
            let face = if w.size == "s" { PX } else { font::px(18) };
            let lh = ui.f.line(face);
            let alh = ui.f.line(PX);
            let avail = r.h - 2 * pad;
            let who_h = if q.who.is_empty() { 0 } else { 8 + alh };
            let max_lines = (((avail - who_h) / lh).max(1) as usize).min(lines as usize);
            let ls = lines_of(ui, face, &q.text, tw, max_lines);
            let probe = ls.len() as i32 * lh;
            let block = probe + who_h;
            let top = (pad + 4).max((r.h - block) / 2).min(r.h - pad - block);
            for dx in [0, 11] {
                ui.cv.fill(R::new(pad + dx, top + 2, 7, 6), c);
                ui.cv.fill(R::new(pad + dx, top + 8, 3, 4), c);
            }
            let h = draw_lines(ui, face, tx, top, tw, &ls, t.text);
            if !q.who.is_empty() {
                let who = ui.f.elide(PX, &q.who, tw - 20);
                ui.cv.fill(R::new(tx, top + h + 8 + alh / 2, 12, 1), c);
                ui.text_in(PX, R::new(tx + 18, top + h + 8, tw - 18, alh), &who, t.text_dim);
            }
        }
    }
}

/// японский дизайн: ことわざ вертикально справа налево, слева — смысл по-английски мелко
fn washi(ui: &mut Ui, w: &Widget, r: R, c: C, pad: i32) {
    let t = ui.t;
    let (jp, meaning) = PROVERBS[of_the_day(PROVERBS.len(), day_number())];
    // длинные пословицы (больше девяти знаков) — мелким кеглем, чтобы столбцов не стало слишком много
    let big = w.size != "s" && jp.chars().count() <= 9;
    let face = if big { font::jp(32) } else { font::jp(16) };
    // клетка знака квадратная: высота строки шрифта с запасом дала бы по два знака в столбце
    let lh = if big { 34 } else { 18 };
    let per_col = ((r.h - 2 * pad) / lh).max(1) as usize;
    let chars: Vec<char> = jp.chars().collect();
    let cols = chars.len().div_ceil(per_col);
    // поровну по столбцам: «七転び八起き» — 3 + 3, а не 4 + 2
    let each = chars.len().div_ceil(cols);
    let mut x = r.w - pad - lh;
    for chunk in chars.chunks(each) {
        let mut y = pad;
        for ch in chunk {
            let g = ch.to_string();
            let gw = ui.f.width(face, &g);
            ui.text(face, x + (lh - gw) / 2, y, &g, t.text_hi);
            y += lh;
        }
        x -= lh + 8;
    }
    // слева: подпись «ことわざ» и смысл
    let lw = (x + lh + 8 - pad - 12).max(40);
    let jf = font::jp(16);
    ui.text(jf, pad, pad, "ことわざ", c);
    ui.cv.fill(R::new(pad, pad + 22, lw.min(60), 1), t.border);
    ui.wrap(PX, R::new(pad, pad + 30, lw, r.h - 2 * pad - 30), meaning, t.text_dim, 5);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_quotes_file_is_read_line_by_line() {
        let q = parse("# comment\n\nTo be — Shakespeare\nplain line\n- not a split\nA - B\n");
        assert_eq!(q.len(), 4);
        assert_eq!((q[0].text.as_str(), q[0].who.as_str()), ("To be", "Shakespeare"));
        assert_eq!((q[1].text.as_str(), q[1].who.as_str()), ("plain line", ""));
        assert_eq!(q[3].who, "B");
    }

    #[test]
    fn the_quote_changes_by_day_and_stays_in_range() {
        assert_eq!(of_the_day(12, 0), 0);
        assert_ne!(of_the_day(106, 100), of_the_day(106, 101));
        assert_eq!(of_the_day(0, 5), 0);
        assert!(of_the_day(12, -3) < 12);
        // каждая фраза выходит ровно раз за круг
        let n = BUILTIN.len();
        let mut seen = std::collections::BTreeSet::new();
        for d in 0..n as i64 {
            seen.insert(of_the_day(n, 20_000 + d));
        }
        assert_eq!(seen.len(), n);
    }

    #[test]
    fn there_are_a_hundred_quotes_and_dozens_of_proverbs() {
        assert!(BUILTIN.len() >= 100, "{}", BUILTIN.len());
        assert!(PROVERBS.len() >= 30);
        // без повторов
        let mut t: Vec<&str> = BUILTIN.iter().map(|q| q.0).collect();
        t.sort();
        t.dedup();
        assert_eq!(t.len(), BUILTIN.len());
        assert!(BUILTIN.iter().all(|(t, a)| !t.is_empty() && !a.is_empty()));
    }

    #[test]
    fn every_proverb_has_japanese_text_and_a_meaning() {
        for (jp, en) in PROVERBS.iter().copied() {
            assert!(!jp.is_ascii() && !en.is_empty() && jp.chars().count() <= 14, "{jp}");
        }
    }
}
