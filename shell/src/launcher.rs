// Меню программ и буфер обмена: шапка, поиск, список, строка подсказок.
// Tab переключает режим. Частые программы — выше. В поиске ещё и действия системы
// («сон», «заблокировать», «настройки»…), открытые окна, места в настройках («vrr» → экраны)
// и калькулятор («2+2»). Префиксы: «=» считать, «>» команда в терминале, «/» файлы в домашней
// папке, «?» только настройки. В буфере: закреплённое сверху (хранится копией, переживает
// очистку и ротацию cliphist), Ctrl+P — закрепить, Del — удалить. Ctrl+A выделяет поиск,
// Ctrl+C копирует выделенное (или ответ калькулятора).

use crate::app::{App, Modal, Msg, SKind, State};
use crate::config;
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::icons::{exec_argv, App as DApp};
use crate::niri::Win;
use crate::ui::{Act, Cur, Field, Tone, Ui};
use calloop::channel::Sender;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// окно выбора программы для сочетания и старый список буфера: свой размер
pub const SIZE: (i32, i32) = (720, 478);

/// размер поверхности лаунчера: окно поиска (растёт вниз до `searchRows` строк) или, при выборе программы для сочетания, `SIZE`
pub fn size(set: &config::Settings, pick: bool) -> (i32, i32) {
    if pick {
        SIZE
    } else {
        crate::search::geom::Geo::of(set).surface()
    }
}
const ROW: i32 = 30;
/// ширина колонки с названием группы слева от значков (поиск v2)
const LABEL_W: i32 = 128;
pub const ROWS: usize = 11;
#[derive(Clone, Debug)]
pub enum Kind {
    App(usize),
    Sys(&'static str),
    /// ответ калькулятора (текст, который копируется)
    Calc(String),
    /// открытое окно niri
    Win(u64),
    /// вкладка настроек
    Setting(&'static str),
    /// эмодзи (его знак копируется)
    Emoji(String),
    /// команда в терминале
    Cmd(String),
    File(PathBuf),
    /// действие из манифеста интеграции (integrations.rs): номер в LState::acts
    Act(usize),
    /// действие из .desktop программы: (номер программы, номер действия)
    DAct(usize, usize),
    /// «почему?» (why.rs): куда вести — «popup X» или вкладка настроек
    Why(&'static str),
    /// команда шелла как в `neri-shell msg …` (ночной свет, скриншот): строка поиска v2 из группы «действия»
    Msg(&'static str),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    pub sub: String,
    pub icon: String,
}

/// настройки поиска v2, которые нужны, когда State недоступен (refresh)
#[derive(Clone, Copy)]
pub struct SearchOpts {
    pub per_group: usize,
    pub total: usize,
    pub learn: bool,
    pub labels: bool,
    pub icon: i32,
    /// строк видно до прокрутки
    pub rows: usize,
}

impl Default for SearchOpts {
    fn default() -> Self {
        SearchOpts { per_group: crate::search::PER_GROUP, total: crate::search::MAX_TOTAL, learn: true, labels: true, icon: 16, rows: crate::search::geom::ROWS_MAX as usize }
    }
}

impl SearchOpts {
    pub fn of(s: &config::Settings) -> SearchOpts {
        SearchOpts { per_group: s.search_per_group.max(1) as usize, total: s.search_total.max(1) as usize, learn: s.search_learn, labels: s.search_labels, icon: s.search_icon, rows: s.search_rows.max(1) as usize }
    }
}

#[derive(Default)]
pub struct LState {
    /// «почему?»: необычное сейчас (why.rs), собирается при открытии
    pub why: Vec<crate::why::Reason>,
    pub field: Field,
    pub cur: usize,
    pub scroll: usize,
    pub items: Vec<Item>,
    pub counts: HashMap<String, u32>,
    /// когда приложение запускали в последний раз (секунды Unix): недавнее выше давнего при равном числе запусков
    pub last: HashMap<String, u64>,
    /// найденные файлы для «/»: запрос, на который они найдены, и сами пути
    pub files: (String, Vec<PathBuf>),
    /// номер поиска файлов: старые нити видят, что их запрос устарел, и бросают обход
    pub fgen: Arc<AtomicU64>,
    /// действия из манифестов интеграций; читаются при открытии лаунчера
    pub acts: Vec<crate::integrations::Action>,
    /// Alt+Enter показал действия этой строки (её название): Esc возвращает к обычному списку, набор текста — тоже
    pub actions_of: Option<String>,
    /// the list is open to pick an application for a shortcut: only applications (and their actions) are listed, no clipboard, no modes
    pub pick: bool,
    /// "the list" (bar and dock button): every application A-Z with the search on top; it is the pick window, but Enter starts the app
    pub list: bool,
    /// рабочие столы niri (id, номер) на момент набора: для «workspace 2»
    pub ws_idx: Vec<(u64, u32)>,
    /// поиск v2: перед какой строкой стоит название группы (номер строки, название); пусто — обычный плоский список
    pub heads: Vec<(usize, String)>,
    /// настройки поиска (searchPerGroup, searchTotal, searchLearn, searchLabels, searchIcon), копия на момент набора
    pub opts: SearchOpts,
    /// высота окна, которую показываем сейчас, и когда её считали: плавно догоняет нужную (draw_new)
    pub h_anim: std::cell::Cell<(f32, Option<Instant>)>,
    /// the Orbit height tween: from, to, when it began
    pub h_tw: std::cell::Cell<(f32, f32, Option<Instant>)>,
    /// поиск файлов по папкам из настроек (searchFolders); None — выключен. Папки и обход — search/files.rs
    pub files2: Option<(Vec<String>, Arc<crate::search::files::Files>)>,
}

const SYS: &[(&str, &str, &str)] = &[
    ("lock", "заблокировать", "lock"),
    ("sleep", "сон", "moon"),
    ("logout", "выйти из сеанса", "exit"),
    ("reboot", "перезагрузка", "reboot"),
    ("poweroff", "выключить", "power"),
    ("settings", "настройки шелла", "gear"),
    ("clipboard", "буфер обмена", "copy"),
    ("stacking", "режим стол / лента", "float"),
    ("edit", "расставить виджеты", "grid"),
    ("keys", "все сочетания клавиш", "keys"),
];

/// «help», «клавиши»… — сразу строка «все сочетания клавиш» (WH4), даже если слово не похоже на её название
const HELP_WORDS: &[&str] = &["help", "keys", "shortcuts", "hotkeys", "помощь", "клавиши", "справка", "مساعدة", "اختصارات"]; // i18n-ok

/// «workspace 2», «ws 2», «стол 2»: номер рабочего стола из запроса (WH5)
pub(crate) fn ws_query(q: &str) -> Option<u32> {
    let mut w = q.split_whitespace();
    let (a, b) = (w.next()?, w.next()?);
    if w.next().is_some() || !matches!(a, "workspace" | "ws" | "стол" | "مساحة") { // i18n-ok
        return None;
    }
    b.parse().ok()
}

/// совпадение с прощением (Y1): сначала как набрано; если ничего — буквы без значков, потом запрос в другой раскладке
/// (чуть ниже, ×0.9), потом одна опечатка в начале слова (30: выше «буквы по порядку», ниже подстроки)
pub(crate) fn score(hay: &str, q: &str) -> i32 {
    let s = score_exact(hay, q);
    if s > 0 || q.is_empty() {
        return s;
    }
    let (fh, fq) = (crate::searchfold::fold(hay), crate::searchfold::fold(q));
    let s = score_exact(&fh, &fq);
    if s > 0 {
        return s;
    }
    for alt in crate::searchfold::layout_alts(q) {
        let s = score_exact(&fh, &crate::searchfold::fold(&alt));
        if s > 0 {
            return s * 9 / 10;
        }
    }
    if crate::searchfold::typo_prefix(&fh, &fq) {
        30
    } else {
        0
    }
}

fn score_exact(hay: &str, q: &str) -> i32 {
    let hay = hay.to_lowercase();
    if q.is_empty() {
        return 1;
    }
    if hay.starts_with(q) {
        return 100;
    }
    // совпадение в начале любого слова весит больше, чем где-то внутри: смотрим все вхождения,
    // а не первое («s» в «Visual Studio Code» — это «Studio», а не середина «Visual»)
    if hay.contains(q) {
        let at_word_start = hay.match_indices(q).any(|(i, _)| matches!(hay[..i].chars().last(), Some(' ') | Some('-') | Some('_') | Some('.')));
        return if at_word_start { 80 } else { 60 };
    }
    // инициалы слов: «vsc» → Visual Studio Code, «gc» → Google Chrome (от двух букв: одна буква — не сокращение)
    if q.chars().count() >= 2 {
        let initials: String = hay.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect();
        if initials.starts_with(q) {
            return 70;
        }
    }
    let qc: Vec<char> = q.chars().collect();
    let mut j = 0;
    for ch in hay.chars() {
        if j < qc.len() && ch == qc[j] {
            j += 1;
        }
    }
    if j == qc.len() {
        20
    } else {
        0
    }
}

impl LState {
    pub fn open(&mut self, apps: &[DApp], wins: &[Win]) {
        self.field.clear();
        self.cur = 0;
        self.scroll = 0;
        self.pick = false;
        self.list = false;
        self.h_anim.set((0.0, None));
        self.h_tw.set((0.0, 0.0, None));
        self.counts = std::fs::read_to_string(config::state_dir().join("launch.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        self.last = std::fs::read_to_string(config::state_dir().join("launch-last.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        self.files = (String::new(), vec![]);
        self.acts = crate::integrations::load().actions;
        self.refresh(apps, wins);
    }
    /// выбранная строка всегда в видимой части списка
    pub fn keep_visible(&mut self) {
        if self.cur < self.scroll {
            self.scroll = self.cur;
        }
        let rows = if self.pick { ROWS } else { self.opts.rows };
        if self.cur >= self.scroll + rows {
            self.scroll = self.cur + 1 - rows;
        }
    }
    /// вес выбора строки (WH7): как у программ — сколько раз и как недавно
    fn picked(&self, k: &Kind) -> f32 {
        pick_key(k, &self.acts).map(|key| frecency(*self.counts.get(&key).unwrap_or(&0), self.last.get(&key).copied(), now_secs())).unwrap_or(0.0)
    }

    /// список действий строки `i`: у программы — её действия из .desktop, у файла — открыть папку и скопировать путь.
    /// Нечего показать — пустой список со словами «у этого нет своих действий», Esc назад
    pub fn show_actions(&mut self, i: usize, apps: &[DApp]) {
        let Some(it) = self.items.get(i).cloned() else { return };
        self.items = action_items(&it, apps);
        self.actions_of = Some(it.name);
        self.cur = 0;
        self.scroll = 0;
    }

    /// the second step of the pick: "Launch NAME" first, then the application's own desktop actions
    pub fn show_pick_actions(&mut self, i: usize, apps: &[DApp]) {
        let Some(Kind::App(ai)) = self.items.get(i).map(|x| x.kind.clone()) else { return };
        let Some(a) = apps.get(ai) else { return };
        self.show_actions(i, apps);
        let all = Item { kind: Kind::App(ai), name: crate::tf!("Запустить {}", "Launch {}", "Abrir {}", a.name), sub: crate::tf!("программа целиком", "the application itself", "o aplicativo em si"), icon: a.icon.clone() };
        self.items.insert(0, all);
    }

    pub fn refresh(&mut self, apps: &[DApp], wins: &[Win]) {
        let q = self.field.text.trim().to_lowercase();
        let mut out: Vec<Item> = vec![];
        self.heads.clear();
        if !self.pick {
            if let Some(items) = self.prefixed(&q) {
                self.items = items;
                self.cur = self.cur.min(self.items.len().saturating_sub(1));
                return;
            }
        }
            let mut scored: Vec<(f32, usize)> = vec![];
            for (i, a) in apps.iter().enumerate() {
                let s = (score(&a.name, &q) as f32)
                    .max(score(&a.generic, &q) as f32 * 0.8)
                    .max(score(&a.keywords, &q) as f32 * 0.6)
                    .max(score(&a.comment, &q) as f32 * 0.3)
                    .max(score(&a.id, &q) as f32 * 0.5);
                if s > 0.0 {
                    let used = frecency(*self.counts.get(&a.id).unwrap_or(&0), self.last.get(&a.id).copied(), now_secs());
                    scored.push((s + used * if q.is_empty() { 1.0 } else { 0.25 }, i));
                }
            }
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(apps[a.1].name.cmp(&apps[b.1].name)));
            if self.list && q.is_empty() {
                scored.sort_by_key(|x| apps[x.1].name.to_lowercase());
            }
            // «workspace 2»: окна этого рабочего стола, и только они
            if let Some(n) = ws_query(&q).filter(|_| !self.pick) {
                let ids: Vec<u64> = self.ws_idx.iter().filter(|w| w.1 == n).map(|w| w.0).collect();
                self.items = wins
                    .iter()
                    .filter(|w| w.ws.is_some_and(|id| ids.contains(&id)))
                    .map(|w| Item { kind: Kind::Win(w.id), name: w.title.clone(), sub: crate::tf!("окно · {}", "window · {}", "janela · {}", w.app_id), icon: w.app_id.clone() })
                    .collect();
                self.cur = self.cur.min(self.items.len().saturating_sub(1));
                return;
            }
            // «почему?»: всё необычное сейчас — что и почему, строка ведёт туда, где это меняют (Y7)
            if crate::why::WORDS.contains(&q.as_str()) {
                if self.why.is_empty() {
                    out.push(Item { kind: Kind::Why("diag"), name: "всё как обычно".into(), sub: crate::tf!("ничего необычного: звук, сеть, уведомления и здоровье в порядке", "nothing unusual: sound, network, notifications and health are fine", "nada incomum: som, rede, notificações e saúde estão bem"), icon: "check".into() });
                }
                for w in &self.why {
                    out.push(Item { kind: Kind::Why(w.go), name: w.what.clone(), sub: format!("{} · {}", w.why, w.fix), icon: w.icon.into() });
                }
            }
            if q.is_empty() && !self.pick {
                // как в KRunner: пока ничего не набрано — только строка поиска
                self.items = vec![];
                self.cur = 0;
                return;
            }
            if HELP_WORDS.contains(&q.as_str()) {
                out.push(Item { kind: Kind::Sys("keys"), name: "все сочетания клавиш".into(), sub: "система".into(), icon: "keys".into() });
            }
            // поиск v2: группы, как в KRunner; пока набрано хоть что-то и это не выбор программы для сочетания
            if !q.is_empty() && !self.pick {
                let (items, heads) = self.grouped(&q, apps, wins);
                let base = out.len();
                self.heads = heads.into_iter().map(|(i, t)| (i + base, t)).collect();
                out.extend(items);
                self.items = out;
                self.cur = self.cur.min(self.items.len().saturating_sub(1));
                return;
            }
            if !q.is_empty() {
                if crate::calc::looks_like(&q) || crate::units::convert(&q).is_some() {
                    out.extend(calc_item(&q));
                }
                let mut sys: Vec<Item> = vec![];
                for (id, name, icon) in SYS {
                    if (score(name, &q) >= 60 || score(crate::i18n::tr(name), &q) >= 60) && !(*id == "keys" && HELP_WORDS.contains(&q.as_str())) {
                        sys.push(Item { kind: Kind::Sys(id), name: name.to_string(), sub: "система".into(), icon: icon.to_string() });
                    }
                }
                sys.sort_by(|a, b| self.picked(&b.kind).total_cmp(&self.picked(&a.kind)));
                out.extend(sys);
            }
            // действия внутри программ и интеграций: только по запросу от двух букв, после системных и перед самими программами
            if q.chars().count() >= 2 {
                let mut acts: Vec<(i32, Item)> = vec![];
                for (i, a) in self.acts.iter().enumerate() {
                    let shown = if a.builtin { crate::i18n::tr(&a.title).to_string() } else { a.title.clone() };
                    let s = score(&shown, &q).max(score(&a.title, &q)).max((score(&a.keywords, &q) as f32 * 0.85) as i32);
                    if s >= 60 {
                        acts.push((s, Item { kind: Kind::Act(i), name: shown, sub: crate::tf!("действие · {}", "action · {}", "ação · {}", a.from), icon: a.icon.clone() }));
                    }
                }
                for (i, app) in apps.iter().enumerate() {
                    for (j, (name, _)) in app.actions.iter().enumerate() {
                        let full = format!("{}: {}", app.name, name);
                        let s = score(&full, &q).max(score(name, &q));
                        if s >= 60 {
                            acts.push((s - 5, Item { kind: Kind::DAct(i, j), name: full, sub: crate::tf!("действие программы", "app action", "ação do app"), icon: app.icon.clone() }));
                        }
                    }
                }
                // чаще и недавнее выбранное — выше (WH7): вес выбора поверх совпадения
                acts.sort_by(|a, b| (b.0 as f32 + self.picked(&b.1.kind) * 2.0).total_cmp(&(a.0 as f32 + self.picked(&a.1.kind) * 2.0)).then(a.1.name.cmp(&b.1.name)));
                out.extend(acts.into_iter().take(6).map(|x| x.1));
            }
            for (_, i) in scored.into_iter().take(80) {
                let a = &apps[i];
                out.push(Item { kind: Kind::App(i), name: a.name.clone(), sub: if a.generic.is_empty() { a.comment.clone() } else { a.generic.clone() }, icon: a.icon.clone() });
            }
            if !q.is_empty() {
                // открытые окна — по заголовку и программе; после программ: запуск чаще
                for w in wins.iter().filter(|w| score(&w.title, &q) >= 60 || score(&w.app_id, &q) >= 60).take(8) {
                    out.push(Item { kind: Kind::Win(w.id), name: w.title.clone(), sub: crate::tf!("окно · {}", "window · {}", "janela · {}", w.app_id), icon: w.app_id.clone() });
                }
                let mut sets = settings_items(&q, 60);
                // вкладки, которые открывают часто, — первыми среди равных (стабильная сортировка сохраняет порядок совпадений)
                sets.sort_by(|a, b| self.picked(&b.kind).total_cmp(&self.picked(&a.kind)));
                out.extend(sets.into_iter().take(3));
                // файлы по имени: после программ и настроек, подпись — где лежит
                if q.chars().count() >= 2 && self.files.0 == q {
                    for f in self.files.1.iter().take(8) {
                        let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        out.push(Item { kind: Kind::File(f.clone()), name, sub: crate::tf!("файл · {}", "file · {}", "arquivo · {}", neri_px::paths::pretty(f.parent().unwrap_or(f))), icon: file_icon(f).into() });
                    }
                }
            }
        if self.pick {
            out.retain(|it| matches!(it.kind, Kind::App(_) | Kind::DAct(..)));
        }
        self.items = out;
        self.cur = self.cur.min(self.items.len().saturating_sub(1));
    }
}

impl LState {
    /// поиск v2 (search/): строки по группам и номера строк, перед которыми пишется название группы
    fn grouped(&self, q: &str, apps: &[DApp], wins: &[Win]) -> (Vec<Item>, Vec<(usize, String)>) {
        use crate::search::{self, Act as SAct, Group};
        let recs = apps.iter().map(|a| search::apps::AppRec { id: a.id.clone(), name: a.name.clone(), generic: a.generic.clone(), keywords: a.keywords.clone(), comment: a.comment.clone(), icon: a.icon.clone() }).collect();
        let winrecs = wins.iter().map(|w| search::windows::WinRec { id: w.id, title: w.title.clone(), app_id: w.app_id.clone() }).collect();
        let mut providers: Vec<Box<dyn search::SearchProvider>> = vec![
            Box::new(search::calc::Calc),
            Box::new(search::apps::Apps { apps: recs }),
            Box::new(search::windows::Windows { wins: winrecs }),
            Box::new(search::actions::Actions::standard()),
            Box::new(search::settings::Settings::from_shell()),
        ];
        if let Some((_, f)) = &self.files2 {
            providers.push(Box::new(f.clone()));
        }
        // память выбора уже есть (launch.json): ключи программ без приставки, остальные — «sys:», «set:», «act:»
        let counts = if self.opts.learn { self.counts.clone() } else { HashMap::new() };
        let usage = search::Usage::from_counts(counts.iter().map(|(k, n)| {
            let key = if k.contains(':') { k.clone() } else { format!("app:{k}") };
            (key, *n, self.last.get(k).copied().unwrap_or(0))
        }));
        let res = search::Engine::new(providers).limits(self.opts.per_group, self.opts.total).search(q, &usage, now_secs());
        let mut items: Vec<Item> = vec![];
        let mut heads: Vec<(usize, String)> = vec![];
        let mut extras = Some(self.extra_actions(apps, q));
        let push_group = |items: &mut Vec<Item>, heads: &mut Vec<(usize, String)>, g: Group, mut v: Vec<Item>| {
            if v.is_empty() {
                return;
            }
            heads.push((items.len(), g.title()));
            items.append(&mut v);
        };
        for (g, hits) in &res.groups {
            let mut v: Vec<Item> = vec![];
            for h in hits {
                let kind = match &h.act {
                    SAct::App(id) => match apps.iter().position(|a| &a.id == id) {
                        Some(i) => Kind::App(i),
                        None => continue,
                    },
                    SAct::Focus(id) => Kind::Win(*id),
                    SAct::Sys(s) => Kind::Sys(s),
                    SAct::Msg("lock") => Kind::Sys("lock"),
                    SAct::Msg(m) => Kind::Msg(m),
                    SAct::Setting(t) => Kind::Setting(t),
                    SAct::File(p) => Kind::File(p.clone()),
                    SAct::Copy(s) => Kind::Calc(s.clone()),
                    #[cfg(test)]
                    SAct::Clip(_) => continue, // the clipboard has its own window (clipui.rs)
                    SAct::Close(_) => continue,
                };
                let icon = match &kind {
                    Kind::File(p) => file_icon(p).to_string(),
                    _ => h.icon.clone(),
                };
                v.push(Item { kind, name: h.title.clone(), sub: h.sub.clone(), icon });
            }
            if *g == Group::Actions {
                v.extend(extras.take().unwrap_or_default());
            }
            push_group(&mut items, &mut heads, *g, v);
        }
        if let Some(e) = extras.take() {
            push_group(&mut items, &mut heads, Group::Actions, e);
        }
        (items, heads)
    }

    /// действия интеграций и действия из .desktop программ (как раньше: от двух букв, не больше шести)
    fn extra_actions(&self, apps: &[DApp], q: &str) -> Vec<Item> {
        if q.chars().count() < 2 {
            return vec![];
        }
        let mut acts: Vec<(i32, Item)> = vec![];
        for (i, a) in self.acts.iter().enumerate() {
            let shown = if a.builtin { crate::i18n::tr(&a.title).to_string() } else { a.title.clone() };
            let s = score(&shown, q).max(score(&a.title, q)).max((score(&a.keywords, q) as f32 * 0.85) as i32);
            if s >= 60 {
                acts.push((s, Item { kind: Kind::Act(i), name: shown, sub: crate::tf!("действие · {}", "action · {}", "ação · {}", a.from), icon: a.icon.clone() }));
            }
        }
        for (i, app) in apps.iter().enumerate() {
            for (j, (name, _)) in app.actions.iter().enumerate() {
                let full = format!("{}: {}", app.name, name);
                let s = score(&full, q).max(score(name, q));
                if s >= 60 {
                    acts.push((s - 5, Item { kind: Kind::DAct(i, j), name: full, sub: crate::tf!("действие программы", "app action", "ação do app"), icon: app.icon.clone() }));
                }
            }
        }
        acts.sort_by(|a, b| (b.0 as f32 + self.picked(&b.1.kind) * 2.0).total_cmp(&(a.0 as f32 + self.picked(&a.1.kind) * 2.0)).then(a.1.name.cmp(&b.1.name)));
        acts.into_iter().take(6).map(|x| x.1).collect()
    }

    /// строки для запроса с префиксом (= > / ?); None — префикса нет, обычный поиск
    fn prefixed(&self, q: &str) -> Option<Vec<Item>> {
        let mut c = q.chars();
        let p = c.next()?;
        let rest = c.as_str().trim();
        Some(match p {
            '=' => calc_item(q).into_iter().collect(),
            '>' if !rest.is_empty() => {
                // команду показываем как набрана (без нижнего регистра)
                let cmd = self.field.text.trim().trim_start_matches('>').trim().to_string();
                vec![Item { kind: Kind::Cmd(cmd.clone()), name: cmd, sub: "выполнить в терминале".into(), icon: "term".into() }]
            }
            '>' => vec![],
            '?' => settings_items(rest, 20),
            ':' => crate::emoji::search(rest, 40).into_iter().map(|e| Item { kind: Kind::Emoji(e.ch.to_string()), name: format!("{}  {}", e.ch, crate::emoji::name(&e)), sub: "Enter — скопировать".into(), icon: "copy".into() }).collect(),
            '/' => {
                if self.files.0 != rest {
                    return Some(vec![]);
                }
                self.files.1.iter().map(|f| {
                    let shown = neri_px::paths::pretty(f);
                    let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    Item { kind: Kind::File(f.clone()), name, sub: shown, icon: file_icon(f).into() }
                }).collect()
            }
            _ => return None,
        })
    }
}

fn calc_item(q: &str) -> Option<Item> {
    // «5 km in miles»: перевод единиц, а не выражение
    if let Some(s) = crate::units::convert(q.trim_start_matches('=')) {
        return Some(Item { kind: Kind::Calc(s.clone()), name: format!("= {s}"), sub: "Enter — скопировать".into(), icon: "calc".into() });
    }
    let v = crate::calc::eval(q)?;
    let s = crate::calc::format(v);
    Some(Item { kind: Kind::Calc(s.clone()), name: format!("= {s}"), sub: "Enter — скопировать".into(), icon: "calc".into() })
}

/// вкладки настроек, подходящие к запросу: по названию (на обоих языках) и словам вкладки
fn settings_items(q: &str, min: i32) -> Vec<Item> {
    let mut hits: Vec<(i32, Item)> = vec![];
    for tb in crate::settings::tabs() {
        let (id, name, icon, words) = (&tb.id, tb.name, tb.icon, tb.find);
        let s = if q.is_empty() {
            1
        } else {
            score(name, q).max(score(crate::i18n::tr(name), q)).max(words.split(' ').map(|w| score(w, q)).max().unwrap_or(0))
        };
        if s >= min {
            hits.push((s, Item { kind: Kind::Setting(id), name: crate::tf!("настройки → {}", "settings → {}", "configurações → {}", crate::i18n::tr(name)), sub: String::new(), icon: icon.to_string() }));
        }
    }
    // отдельные настройки (поиск настроек): «кофе», «12 часов», «выходные» — вкладка и название настройки
    if !q.is_empty() {
        for (n, e) in crate::setindex::search(q).into_iter().take(8).enumerate() {
            let Some(tb) = crate::settings::find(e.tab) else { continue };
            let name = format!("{} · {}", crate::i18n::tr(e.label), crate::i18n::tr(tb.name));
            hits.push((90 - n as i32, Item { kind: Kind::Setting(e.tab), name, sub: crate::tf!("настройки → {}", "settings → {}", "configurações → {}", crate::i18n::tr(tb.name)), icon: tb.icon.to_string() }));
        }
    }
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    hits.into_iter().map(|h| h.1).collect()
}

/// поиск файлов по имени в домашней папке: обход без скрытых папок, не глубже 8 уровней и не
/// больше 60 тысяч записей; результат — Msg::LFiles. Новый запрос гасит старый обход.
pub fn find_files(tx: Sender<Msg>, gen: Arc<AtomicU64>, q: String) {
    let my = gen.fetch_add(1, Ordering::Relaxed) + 1;
    if q.is_empty() {
        let _ = tx.send(Msg::LFiles(q, vec![]));
        return;
    }
    std::thread::spawn(move || {
        // чуть подождать: пока набирают слово, искать незачем
        std::thread::sleep(std::time::Duration::from_millis(120));
        if gen.load(Ordering::Relaxed) != my {
            return;
        }
        let ql = q.to_lowercase();
        let home = config::home();
        let mut found: Vec<(i32, PathBuf)> = vec![];
        // индекс системы (plocate): мгновенно и по всему домашнему каталогу; свежих файлов в нём ещё нет
        let indexed = locate_files(&ql, &home);
        let have_index = indexed.is_some();
        found.extend(indexed.unwrap_or_default());
        // без индекса — обход домашней папки; с индексом — только места, где файлы появляются сегодня
        let roots: Vec<PathBuf> = if have_index { ["Downloads", "Desktop", "Documents", "Pictures", "Videos", "Music"].iter().map(|d| home.join(d)).filter(|d| d.is_dir()).collect() } else { vec![home.clone()] };
        let (depth, budget) = if have_index { (3, 20_000u32) } else { (8, 60_000u32) };
        walk_files(&roots, &ql, depth, budget, &gen, my, &mut found);
        if gen.load(Ordering::Relaxed) != my {
            return;
        }
        let _ = tx.send(Msg::LFiles(q, rank_files(found, 60)));
    });
}

/// plocate по имени файла: только своя домашняя папка и подключённые носители; скрытое и мусор сборки не берём
fn locate_files(ql: &str, home: &Path) -> Option<Vec<(i32, PathBuf)>> {
    if !crate::proc::have("plocate") {
        return None;
    }
    let out = std::process::Command::new("plocate").args(["-i", "-b", "-l", "600", "--"]).arg(ql).output().ok()?;
    if !out.status.success() && out.stdout.is_empty() {
        // 1 — «ничего не нашлось»; остальное (нет базы) — как будто индекса нет
        return if out.status.code() == Some(1) { Some(vec![]) } else { None };
    }
    let media = |p: &Path| ["/run/media", "/media", "/mnt"].iter().any(|m| p.starts_with(m));
    let mut v = vec![];
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let p = PathBuf::from(line);
        if !(p.starts_with(home) || media(&p)) || !path_ok(&p, home) {
            continue;
        }
        let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let s = score(&name, ql);
        if s >= 60 && p.exists() {
            v.push((s, p));
        }
    }
    Some(v)
}

/// путь без скрытых папок и мусора сборки (кэши, node_modules, target): в поиске их никто не ждёт
fn path_ok(p: &Path, home: &Path) -> bool {
    let rel = p.strip_prefix(home).unwrap_or(p);
    !rel.components().any(|c| {
        let n = c.as_os_str().to_string_lossy();
        n.starts_with('.') || matches!(n.as_ref(), "node_modules" | "target" | "__pycache__" | "venv" | "site-packages")
    })
}

fn walk_files(roots: &[PathBuf], ql: &str, max_depth: u32, budget: u32, gen: &Arc<AtomicU64>, my: u64, found: &mut Vec<(i32, PathBuf)>) {
    let mut stack: Vec<(PathBuf, u32)> = roots.iter().map(|r| (r.clone(), 0)).collect();
    let mut seen = 0u32;
    while let Some((dir, depth)) = stack.pop() {
        if gen.load(Ordering::Relaxed) != my {
            return;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            seen += 1;
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "target" | "__pycache__") {
                continue;
            }
            let s = score(&name, ql);
            if s >= 60 {
                found.push((s, e.path()));
            }
            // ссылки на папки не обходим: петли и чужие диски
            if depth < max_depth && e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                stack.push((e.path(), depth + 1));
            }
        }
        if seen > budget || found.len() > 1500 {
            break;
        }
    }
}

/// без повторов, сначала лучшее совпадение, при равенстве — короче путь (ближе к корню)
fn rank_files(mut found: Vec<(i32, PathBuf)>, take: usize) -> Vec<PathBuf> {
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.components().count().cmp(&b.1.components().count())).then(a.1.cmp(&b.1)));
    found.dedup_by(|a, b| a.1 == b.1);
    found.into_iter().take(take).map(|f| f.1).collect()
}

/// значок файла в списке: по виду
pub fn file_icon(p: &Path) -> &'static str {
    if p.is_dir() {
        return "folder";
    }
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "avif" | "tiff") => "image",
        Some("mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac") => "music",
        _ => "copy",
    }
}

/// команда в терминале (Terminal=true в .desktop и «>» в поиске)
pub fn in_term(argv: Vec<String>) -> Vec<String> {
    let t = term();
    let mut pre = vec![t.clone()];
    match t.as_str() {
        "kitty" => {}
        "wezterm" => pre.extend(["start".into(), "--".into()]),
        _ => pre.push("-e".into()),
    }
    pre.extend(argv);
    pre
}

fn wl_copy(data: Vec<u8>, mime: &str) {
    use std::io::Write;
    if let Ok(mut c) = std::process::Command::new("setsid").args(["-f", "wl-copy", "--type", mime]).stdin(std::process::Stdio::piped()).spawn() {
        if let Some(mut i) = c.stdin.take() {
            let _ = i.write_all(&data);
        }
        let _ = c.wait();
    }
}

impl App {
    /// `msg launch ID [ACTION]` (what an application shortcut runs): the same launch as a click in the launcher, found by desktop id; the action is
    /// the name of one of the entry's own desktop actions. An entry that is gone says so in a card instead of failing silently
    pub fn launch_by_id(&mut self, id: &str, action: Option<&str>) {
        let Some(ai) = self.st.apps.iter().position(|a| a.id == id || a.id.trim_end_matches(".desktop") == id.trim_end_matches(".desktop")) else {
            self.toast_alert(&crate::tf!("программа не найдена", "application not found", "aplicativo não encontrado"), &crate::tf!("сочетание ведёт на {}, а её больше нет: удали сочетание или поставь программу", "the shortcut points to {}, which is gone: remove the shortcut or install the app", "o atalho aponta para {}, que não existe mais: remova o atalho ou instale o aplicativo", id));
            return;
        };
        let j = match action {
            Some(name) => match self.st.apps[ai].actions.iter().position(|(n, _)| n == name) {
                Some(j) => Some(j),
                None => {
                    self.toast_alert(&crate::tf!("действие не найдено", "action not found", "ação não encontrada"), name);
                    return;
                }
            },
            None => None,
        };
        let app = self.st.apps[ai].clone();
        *self.st.launcher.counts.entry(app.id.clone()).or_insert(0) += 1;
        self.st.launcher.last.insert(app.id.clone(), now_secs());
        let exec = match j {
            Some(j) => app.actions[j].1.clone(),
            None => app.exec.clone(),
        };
        let mut argv = exec_argv(&exec);
        if app.terminal {
            argv = in_term(argv);
        }
        App::spawn(&argv);
    }

    /// from the list of actions back to the list of applications (Esc, or the "back" button)
    pub fn launcher_back(&mut self) {
        let l = &mut self.st.launcher;
        if l.actions_of.is_some() {
            l.actions_of = None;
            l.cur = 0;
            l.scroll = 0;
            l.refresh(&self.st.apps, &self.st.niri.wins);
        } else {
            self.modal_back();
        }
        self.dirty(&SKind::Modal);
    }

    pub fn launcher_run(&mut self, i: usize) {
        let Some(it) = self.st.launcher.items.get(i).cloned() else { return };
        // "Add application" in the shortcuts page: the chosen entry becomes a shortcut named "Launch NAME" and the recorder opens on it
        if self.st.keys.pick_app {
            match it.kind {
                Kind::App(ai) => {
                    if let Some(a) = self.st.apps.get(ai).cloned() {
                        // an application with desktop actions: the next list offers "Launch NAME" and each action, one of them is the shortcut
                        if !a.actions.is_empty() && self.st.launcher.actions_of.is_none() {
                            self.st.launcher.show_pick_actions(i, &self.st.apps);
                            self.dirty(&SKind::Modal);
                            return;
                        }
                        self.keys_app_picked(&a.id, &a.name, "");
                        return;
                    }
                }
                Kind::DAct(ai, j) => {
                    if let Some((a, act)) = self.st.apps.get(ai).and_then(|a| a.actions.get(j).map(|x| (a.clone(), x.0.clone()))) {
                        self.keys_app_picked(&a.id, &a.name, &act);
                        return;
                    }
                }
                _ => return,
            }
        }
        // выбор строки (не программы) запоминается тем же счётчиком, что и запуски программ (WH7)
        if let Some(key) = pick_key(&it.kind, &self.st.launcher.acts) {
            let l = &mut self.st.launcher;
            *l.counts.entry(key.clone()).or_insert(0) += 1;
            l.last.insert(key, now_secs());
            let _ = config::write_state(&config::state_dir().join("launch.json"), &serde_json::to_string(&l.counts).unwrap_or_default(), "the launcher usage counts");
            let _ = config::write_state(&config::state_dir().join("launch-last.json"), &serde_json::to_string(&l.last).unwrap_or_default(), "the last launched app");
        }
        match it.kind {
            Kind::App(ai) => {
                if let Some(a) = self.st.apps.get(ai).cloned() {
                    *self.st.launcher.counts.entry(a.id.clone()).or_insert(0) += 1;
                    self.st.launcher.last.insert(a.id.clone(), now_secs());
                    let _ = config::write_state(&config::state_dir().join("launch.json"), &serde_json::to_string(&self.st.launcher.counts).unwrap_or_default(), "the launcher usage counts");
                    let _ = config::write_state(&config::state_dir().join("launch-last.json"), &serde_json::to_string(&self.st.launcher.last).unwrap_or_default(), "the last launched app");
                    let mut argv = exec_argv(&a.exec);
                    if a.terminal {
                        argv = in_term(argv);
                    }
                    App::spawn(&argv);
                }
            }
            Kind::Sys(a) => {
                // взведено, а не сделано (выключение и т.п.): лаунчер остаётся открытым для второго Enter
                if crate::power::confirm_needed(a) && !crate::power::armed(&self.st, a) {
                    self.sys_action(a);
                    return;
                }
                self.close_modal();
                self.sys_action(a);
                return;
            }
            Kind::Calc(s) | Kind::Emoji(s) => {
                self.copied_note(&s);
                std::thread::spawn(move || wl_copy(s.into_bytes(), "text/plain;charset=utf-8"));
            }
            Kind::Win(id) => self.st.niri.act(serde_json::json!({"FocusWindow": {"id": id}})),
            Kind::Msg(cmd) => {
                self.close_modal();
                self.ipc(cmd);
                return;
            }
            Kind::Setting(tab) => {
                self.close_modal();
                self.toggle_modal(Modal::Settings, false);
                self.settings_click(&Act::STab(tab));
                self.dirty(&SKind::Modal);
                return;
            }
            Kind::Cmd(cmd) => {
                // окно не закрывается само: ответ команды виден, Enter закрывает
                let line = format!("{cmd}; printf '\\n[Enter]'; read _");
                App::spawn(&in_term(vec!["sh".into(), "-c".into(), line]));
            }
            Kind::File(p) => {
                App::spawn(&["xdg-open".into(), p.to_string_lossy().to_string()]);
            }
            Kind::Act(i) => {
                // команда — список аргументов без оболочки
                if let Some(a) = self.st.launcher.acts.get(i) {
                    App::spawn(&a.command.clone());
                }
            }
            Kind::Why(go) => {
                self.close_modal();
                if go.starts_with("popup ") {
                    self.ipc(go);
                } else {
                    self.open_settings_tab(go);
                }
                return;
            }
            Kind::DAct(ai, j) => {
                if let Some((app, exec)) = self.st.apps.get(ai).and_then(|a| a.actions.get(j).map(|x| (a.clone(), x.1.clone()))) {
                    *self.st.launcher.counts.entry(app.id.clone()).or_insert(0) += 1;
                    self.st.launcher.last.insert(app.id.clone(), now_secs());
                    let _ = config::write_state(&config::state_dir().join("launch-last.json"), &serde_json::to_string(&self.st.launcher.last).unwrap_or_default(), "the last launched app");
                    let mut argv = exec_argv(&exec);
                    if app.terminal {
                        argv = in_term(argv);
                    }
                    App::spawn(&argv);
                }
            }
        }
        self.close_modal();
    }

    /// true — сделано; false — взведено и ждёт второго нажатия (выход, перезагрузка, выключение: случайный Enter
    /// в лаунчере или буква в меню питания не должны выключать компьютер)
    pub fn sys_action(&mut self, a: &str) -> bool {
        if matches!(a, "logout" | "reboot" | "poweroff") && !crate::power::armed(&self.st, a) {
            self.st.power_arm = Some((a.to_string(), std::time::Instant::now()));
            let what = match a {
                "logout" => "выйти из сеанса",
                "reboot" => "перезагрузить",
                _ => "выключить",
            };
            self.toast_note(&crate::tf!("ещё раз — {}", "again to {}", "de novo para {}", crate::i18n::tr(what)), "в течение четырёх секунд; иначе ничего не случится");
            self.dirty(&SKind::Modal);
            return false;
        }
        self.st.power_arm = None;
        crate::power::log_action(a);
        match a {
            "lock" => self.lock_now(),
            "sleep" => {
                self.lock_now();
                App::sh("sleep 0.6; systemctl suspend");
            }
            "logout" => self.st.niri.act(serde_json::json!({"Quit": {"skip_confirmation": true}})),
            "reboot" => App::spawn(&["systemctl".into(), "reboot".into()]),
            "poweroff" => App::spawn(&["systemctl".into(), "poweroff".into()]),
            "settings" => self.toggle_modal(Modal::Settings, false),
            "clipboard" => self.toggle_modal(Modal::Clipboard, false),
            "stacking" => self.ipc("stacking"),
            "edit" => self.set_editing(true),
            "keys" => self.toggle_modal(Modal::Cheat, false),
            _ => {}
        }
        true
    }

    pub fn launcher_key(&mut self, e: &KeyEvent) {
        let l = &mut self.st.launcher;
        let n = l.items.len();
        match e.keysym {
            Keysym::Escape if l.actions_of.is_some() => self.launcher_back(),
            Keysym::Escape => self.modal_back(),
            // Alt+Enter: действия выбранной строки вместо запуска (Y1)
            Keysym::Return | Keysym::KP_Enter if self.mods.alt && !l.pick && l.actions_of.is_none() => {
                let c = l.cur;
                l.show_actions(c, &self.st.apps);
            }
            Keysym::Return | Keysym::KP_Enter => {
                let c = l.cur;
                // Ctrl+Enter на файле — открыть папку, где он лежит
                if self.mods.ctrl {
                    if let Some(Kind::File(p)) = l.items.get(c).map(|i| i.kind.clone()) {
                        App::spawn(&["xdg-open".into(), p.parent().unwrap_or(&p).to_string_lossy().to_string()]);
                        self.close_modal();
                        return;
                    }
                }
                self.launcher_run(c);
            }
            // Alt+1..9: строка сгруппированного поиска по номеру
            _ if self.mods.alt && !l.pick && !l.heads.is_empty() && (0x31..=0x39).contains(&e.keysym.raw()) && ((e.keysym.raw() - 0x31) as usize) < n => {
                let c = (e.keysym.raw() - 0x31) as usize;
                l.cur = c;
                self.launcher_run(c);
                return;
            }
            Keysym::Down => l.cur = (l.cur + 1).min(n.saturating_sub(1)),
            Keysym::Up => l.cur = l.cur.saturating_sub(1),
            Keysym::Page_Down => l.cur = (l.cur + 10).min(n.saturating_sub(1)),
            Keysym::Page_Up => l.cur = l.cur.saturating_sub(10),
            // Ctrl+C: выделенный поиск или ответ калькулятора
            _ if self.mods.ctrl && crate::keys::latin_letter(e) == Some('C') => {
                let text = l.field.selected().map(String::from).or_else(|| match l.items.get(l.cur).map(|i| &i.kind) {
                    Some(Kind::Calc(s)) => Some(s.clone()),
                    _ => None,
                });
                if let Some(t) = text {
                    self.copied_note(&t);
                    std::thread::spawn(move || wl_copy(t.into_bytes(), "text/plain;charset=utf-8"));
                }
            }
            _ => {
                let mods = self.mods;
                if App::edit_field(&mut self.st.launcher.field, e, &mods) {
                    self.launcher_typed();
                }
            }
        }
        self.st.launcher.keep_visible();
        self.dirty(&SKind::Modal);
    }

    /// запрос поменялся (набрали или пришёл `msg launcher ТЕКСТ`): список с начала, `/` ищет файлы
    pub fn launcher_typed(&mut self) {
        self.st.launcher.opts = SearchOpts::of(&self.st.set);
        self.st.launcher.ws_idx = self.st.niri.ws.iter().map(|w| (w.id, w.idx)).collect();
        let l = &mut self.st.launcher;
        l.actions_of = None;
        l.cur = 0;
        l.scroll = 0;
        let q = l.field.text.trim();
        if let Some(r) = q.strip_prefix('/') {
            let rest = r.trim().to_lowercase();
            if rest != l.files.0 {
                find_files(self.tx.clone(), l.fgen.clone(), rest);
            }
        }
        // файлы по имени в обычном поиске — только из папок, которые выбрал человек (searchFolders), и не по сети
        let mut folders = self.st.set.search_folders.clone();
        if self.st.set.search_files {
            folders.extend(["~/Documents", "~/Downloads", "~/Desktop"].map(String::from));
        }
        if folders.is_empty() {
            l.files2 = None;
        } else {
            if l.files2.as_ref().is_none_or(|(f, _)| *f != folders) {
                let roots = crate::search::files::sanitize_roots(&folders, &crate::search::files::home_dir());
                l.files2 = Some((folders, Arc::new(crate::search::files::Files::new(roots))));
            }
            if let Some((_, f)) = &l.files2 {
                if f.stale(Instant::now()) {
                    let f = f.clone();
                    std::thread::spawn(move || f.rescan_if_stale());
                }
            }
        }
        l.refresh(&self.st.apps, &self.st.niri.wins);
    }
}

pub fn term() -> String {
    for t in ["kitty", "foot", "alacritty", "wezterm", "ghostty", "konsole", "xterm"] {
        if std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join(t).exists())).unwrap_or(false) {
            return t.into();
        }
    }
    "xterm".into()
}


/// скругление окна поиска: своё, если задано, иначе -1 — стиль плашки берёт общее `radius` темы
pub fn launcher_radius(s: &config::Settings) -> i32 {
    use crate::overrides::{effective, mode_of, Group};
    effective(s.launcher_radius, s.radius, mode_of(s, Group::Radius))
}

/// плашка окна поиска. Всё, что про вид окна (скругление, рамка, тень, непрозрачность, размытие), — здесь, в одном месте:
/// общий «материал» подключается сюда. false — своих настроек нет, рисует общая плашка окон
fn launcher_plate(ui: &mut Ui, st: &State, fr: R) -> bool {
    let s = &st.set;
    use crate::overrides::{effective, effective_bool, effective_pct, mode_of, Group};
    let global_alpha = (s.window_alpha * 100.0).round() as i32;
    let pct = effective_pct(s.launcher_alpha, global_alpha, mode_of(s, Group::Opacity));
    let blur = effective_bool(s.launcher_blur, s.blur_shell, mode_of(s, Group::Blur));
    let shadow = effective(s.launcher_shadow, -1, mode_of(s, Group::Shadow));
    let own = launcher_radius(s) >= 0 || s.launcher_border >= 0 || shadow >= 0 || pct > 0 || !blur;
    if !own {
        return crate::bar::window_plate(ui, st, fr);
    }
    let floor = if s.readability_guard { 0.9 } else { 0.6 };
    let alpha = if pct > 0 { (pct as f32 / 100.0).max(floor) } else { ui.t.glass };
    let style = if crate::widgetpanel::valid_style(&s.bar_panel) { s.bar_panel.clone() } else { "glass".to_string() };
    let o = crate::widgetpanel::Opts { radius: launcher_radius(s), border: s.launcher_border, shadow, spread_cap: 0, dy: -1, highlight: true, blur: true };
    crate::widgetpanel::paint_opts_blur(ui, st, &style, alpha, o, fr, blur);
    true
}

/// высота окна на этом кадре: плавно догоняет нужную (без анимаций — сразу); пока не догнала, просит следующий кадр
fn window_h(ui: &mut Ui, l: &LState, set: &config::Settings, target: i32) -> i32 {
    let (cur, at) = l.h_anim.get();
    let now = Instant::now();
    let t = target as f32;
    if !set.anim() || at.is_none() && cur == 0.0 {
        l.h_anim.set((t, Some(now)));
        return target;
    }
    let dt = at.map(|a| now.duration_since(a).as_secs_f32()).unwrap_or(0.0).min(0.1);
    // экспонента с постоянной времени ~60 мс: за ~150 мс почти на месте
    let next = cur + (t - cur) * (1.0 - (-dt / 0.06).exp());
    let next = if (next - t).abs() < 1.0 { t } else { next };
    l.h_anim.set((next, Some(now)));
    if next != t {
        ui.anim = true;
    }
    next.round() as i32
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if crate::orbitkit::on(st) {
        draw_orbit(ui, st, w, h);
    } else {
        draw_pixel(ui, st, w, h);
    }
}

/// the Orbit height of the window: a tween from the height it had to the one it needs over the popup duration (shared motion: out-cubic, the
/// group's speed, instant when motion is off). The first frame is already at its height
fn window_h_orbit(ui: &mut Ui, st: &State, target: i32) -> i32 {
    use neri_px::motion::{progress, Group};
    let l = &st.launcher;
    let m = crate::orbitkit::motion(st, "windows", Group::Popup);
    let dur = m.normal(Group::Popup);
    let (from, to, at) = l.h_tw.get();
    let t = target as f32;
    let Some(at) = at.filter(|_| dur > 0.0) else {
        l.h_tw.set((t, t, Some(Instant::now())));
        l.h_anim.set((t, None));
        return target;
    };
    let cur = from + (to - from) * m.ease(progress(at.elapsed().as_secs_f32() * 1000.0, dur));
    // a new height starts a new tween from where the window is now
    l.h_tw.set(if (to - t).abs() > 0.5 { (cur, t, Some(Instant::now())) } else { (from, to, Some(at)) });
    l.h_anim.set((cur, None));
    if (cur - t).abs() >= 0.5 {
        ui.anim = true;
    }
    cur.round() as i32
}

/// the search window in the Orbit look: the shared plate (its own radius, opacity, border, shadow and blur), the search field of the kit, rows
/// with a lifted chosen one, muted group labels at the left, the letters of the query in the accent, keycaps for Alt+1..9
fn draw_orbit(ui: &mut Ui, st: &State, w: i32, h: i32) {
    use crate::orbitkit as ok;
    use crate::popkit as pk;
    use neri_px::tokens::Plate;
    let tk = ok::tok(ui, st);
    let c_ = tk.roles;
    let l = &st.launcher;
    let compact = !l.pick;
    let g = crate::search::geom::Geo::of(&st.set);
    let (rowh, rows_max) = if compact { (g.row, g.rows_max as usize) } else { (ROW, 0) };
    let want_rows = if !compact {
        0
    } else if l.items.is_empty() {
        usize::from(!l.field.text.trim().is_empty())
    } else {
        l.items.len()
    };
    let fh = if compact { window_h_orbit(ui, st, g.box_h(want_rows)).min(h - 8) } else { h - 8 };
    let fr = R::new(0, 0, w - 8, fh);
    let floor = if st.set.readability_guard { 0.9 } else { 0.6 };
    let s = &st.set;
    let own = crate::overrides::plate_own(s, s.launcher_radius, s.launcher_alpha, s.launcher_border, s.launcher_shadow, s.launcher_blur, floor, -1, crate::search::geom::FRAME);
    ok::plate(ui, st, fr, Plate::Popup, &own);
    ui.zone(fr, Act::Block, Cur::Default);
    let fx = crate::search::geom::PAD;
    // the pick window has a header: title, the count, back and close
    let mut top = crate::search::geom::PAD;
    if l.pick {
        let title = if let Some(n) = &l.actions_of {
            crate::tf!("Что запускать: {}", "What to start: {}", "O que abrir: {}", n)
        } else {
            if l.list { crate::tf!("Все программы", "All apps", "Todos os apps") } else { crate::tf!("Выбери программу для сочетания", "Pick an app for the shortcut", "Escolha um app para o atalho") }
        };
        top = pk::head(ui, st, R::new(fx, top, fr.w - 2 * fx, pk::TILE), "search", &title, &l.items.len().to_string());
        let close = R::new(fr.right() - fx - ok::HOLDER, fx, ok::HOLDER, pk::TILE);
        ok::icon_button(ui, st, close, "close", Act::CloseModal, c_.text_sub, c_.text);
        // the list has nothing to go back to: only the close button
        if !l.list || l.actions_of.is_some() {
            let bw = ok::action_w(ui.f, "назад");
            ok::text_button(ui, st, R::new(close.x - 4 - bw, fx + (pk::TILE - ok::ACTION_H) / 2, bw, ok::ACTION_H), "назад", Act::LBack, c_.text_sub);
        }
    }
    let field = R::new(fx, top, fr.w - 2 * fx, crate::search::geom::FIELD_H);
    let placeholder = list_placeholder(l);
    pk::search(ui, st, field, &l.field, &placeholder, "", Act::Block);
    let typed = l.field.text.trim();
    let mark_q = match typed.chars().next() {
        Some('=') | Some('>') => String::new(),
        Some('?') | Some('/') | Some(':') => typed[1..].trim().to_string(),
        _ => typed.to_string(),
    };
    let list = if compact {
        R::new(fx, field.bottom() + crate::search::geom::GAP, fr.w - 2 * fx, (fr.h - field.bottom() - crate::search::geom::GAP - crate::search::geom::PAD_BOTTOM).max(0))
    } else {
        R::new(fx, field.bottom() + 8, fr.w - 2 * fx, fr.h - field.bottom() - 8 - 34)
    };
    let rows = if compact { rows_max } else { (list.h / ROW).max(1) as usize };
    let scroll = l.scroll.min(l.items.len().saturating_sub(rows));
    let labw = if l.heads.is_empty() || !l.opts.labels { 0 } else { LABEL_W };
    let isz = l.opts.icon;
    ui.cv.push_clip(list);
    // the chosen row's plate glides between rows; the results come in one after another when the window opens, and a new result fades up
    let ge = neri_px::motion::Group::Element;
    let fxm = ok::motion(st, "windows", ge);
    if l.cur >= scroll && l.cur <= scroll + rows && l.cur < l.items.len() {
        let r = R::new(list.x, list.y + (l.cur - scroll) as i32 * rowh, list.w, rowh);
        crate::listfx::begin(crate::listfx::SLOT_LAUNCH);
        let was_op = ui.cv.opacity;
        let it = &l.items[l.cur];
        ui.cv.opacity = was_op
            * crate::listfx::fade_peek(
                crate::listfx::SLOT_LAUNCH,
                crate::listfx::key_of(&format!("{}\u{1f}{}", it.name, it.sub)),
                l.cur - scroll,
                &fxm,
                ge,
            );
        pk::chosen_glide(ui, st, 1, Some(R::new(r.x, r.y + 1, r.w, r.h - 2)), false);
        ui.cv.opacity = was_op;
    } else {
        crate::listfx::begin(crate::listfx::SLOT_LAUNCH);
    }
    for (vi, it) in l.items.iter().enumerate().skip(scroll).take(rows + 1) {
        let r = R::new(list.x, list.y + (vi - scroll) as i32 * rowh, list.w, rowh);
        let sel = R::new(r.x, r.y + 1, r.w, r.h - 2);
        let cur = vi == l.cur;
        let was_op = ui.cv.opacity;
        ui.cv.opacity = was_op * crate::listfx::fade_row(crate::listfx::SLOT_LAUNCH, crate::listfx::key_of(&format!("{}\u{1f}{}", it.name, it.sub)), vi - scroll, &fxm, ge);
        pk::list_row(ui, st, sel, false, ui.hover(r) && !cur, false);
        ui.zone(r, Act::LRun(vi), Cur::Pointer);
        if let Some((_, title)) = l.heads.iter().find(|h| h.0 == vi).filter(|_| labw > 0) {
            let tw = ui.w(PX, title).min(LABEL_W - 16);
            ui.text_in(PX, R::new(r.x + LABEL_W - 12 - tw, r.y, tw + 2, r.h), title, c_.text_sub);
        }
        let mut x = r.x + 10 + labw;
        match &it.kind {
            Kind::Sys(_) | Kind::Calc(_) | Kind::Emoji(_) | Kind::Setting(_) | Kind::Cmd(_) | Kind::File(_) | Kind::Act(_) | Kind::Why(_) | Kind::Msg(_) => {
                pk::icon_in(ui, &it.icon, R::new(x, r.y, 20, r.h), 18, if cur { c_.accent } else { c_.text_sub });
                x += 30;
            }
            Kind::App(_) | Kind::Win(_) | Kind::DAct(..) => {
                ui.app_icon(&it.icon, x, r.y + vicon_centre(r.h, isz), isz, 1.0);
                x += isz + 10;
            }
        }
        let keys = if l.heads.is_empty() || vi >= 9 { 0 } else { 18 + 10 };
        let rest = list.w - (x - r.x) - 10 - keys;
        let maxw = (rest - ui.w(PX, &it.sub) - 12).max(rest / 3);
        let raw = !matches!(it.kind, Kind::Sys(_)) && !matches!(&it.kind, Kind::Act(i) if l.acts.get(*i).is_some_and(|a| a.builtin));
        let shown: String = if raw { it.name.to_string() } else { crate::i18n::tr(&it.name).to_string() };
        let face = PX;
        let nw = ui.f.width(face, &shown).min(maxw);
        let ink = c_.text;
        // the letters of the query in the accent: the name is drawn in pieces (whole pixels, the pieces end where the next begins)
        let spans = if nw < ui.f.width(face, &shown) { vec![] } else { neri_px::matchx::spans(&shown, &mark_q) };
        let hot = pk::safe(ui, st, c_.accent);
        let name_r = R::new(x, r.y, nw, r.h);
        if spans.is_empty() {
            ui.cv.text_in(ui.f, face, name_r, &shown, ink);
        } else {
            let (mut at, mut px) = (0, x);
            let y = r.y + (r.h - ui.f.line(face)) / 2;
            for (a, z) in spans.into_iter().chain(std::iter::once((shown.len(), shown.len()))) {
                for (piece, col) in [(&shown[at..a], ink), (&shown[a..z], hot)] {
                    if !piece.is_empty() {
                        px += ui.cv.text(ui.f, face, px, y, piece, col);
                    }
                }
                at = z;
            }
        }
        if !it.sub.is_empty() {
            let sx = x + nw + 10;
            let sr = R::new(sx, r.y, (r.right() - sx - 10 - keys).max(0), r.h);
            if matches!(it.kind, Kind::App(_) | Kind::File(_)) {
                ui.cv.text_in(ui.f, PX, sr, &it.sub, c_.text_sub);
            } else {
                ui.text_in(PX, sr, &it.sub, c_.text_sub);
            }
        }
        if keys > 0 {
            let kr = R::new(r.right() - 10 - 18, r.y + vicon_centre(r.h, pk::KEY_H), 18, pk::KEY_H);
            pk::keycap(ui, st, kr, &(vi + 1).to_string());
        }
        ui.cv.opacity = was_op;
    }
    crate::listfx::end(crate::listfx::SLOT_LAUNCH, &fxm, ge, &mut ui.anim);
    ui.cv.pop_clip();
    if l.items.is_empty() && (!compact || want_rows > 0) {
        let q = l.field.text.trim();
        let msg = if l.pick && l.actions_of.is_none() && !q.is_empty() {
            "такой программы нет"
        } else if l.actions_of.is_some() {
            "у этого нет своих действий"
        } else if q.starts_with('/') && q.len() > 1 && l.files.0 != q[1..].trim().to_lowercase() {
            "ищу файлы…"
        } else if q == "/" {
            "/имя — файлы в домашней папке"
        } else if q == ">" {
            ">команда — выполнить в терминале"
        } else {
            "ничего не нашлось"
        };
        if compact {
            ui.text_in(PX, R::new(list.x + 10, list.y, list.w - 20, g.row), msg, c_.text_sub);
        } else {
            neri_px::states::empty_lines_i(ui, list, msg_icon(msg), msg, None);
        }
    }
    if compact {
        return;
    }
    let hint = if l.pick && l.actions_of.is_some() {
        "Enter — выбрать · Esc — назад к программам"
    } else if l.list {
        "Enter — запуск · стрелки — выбор · Esc — закрыть"
    } else if l.pick {
        "Enter — выбрать · стрелки — выбор · Esc — назад к сочетаниям"
    } else {
        "Enter — запуск · Alt+Enter — действия · Alt+1..9 — строка · = > / ? : — режимы"
    };
    ui.text_in(ok::small(), R::new(fx, fr.h - 30, fr.w - 2 * fx, 20), hint, c_.text_sub);
}

/// the search box hint: the list, the pick for a shortcut, or the launcher
fn list_placeholder(l: &LState) -> String {
    if l.list {
        crate::tf!("найти программу…", "find an app…", "buscar um app…")
    } else if l.pick {
        "название программы… Enter — выбрать".into()
    } else {
        "напиши… Enter — запустить".into()
    }
}

fn vicon_centre(outer: i32, inner: i32) -> i32 {
    neri_px::vicon::centre(outer, inner)
}

fn draw_pixel(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let l = &st.launcher;
    // окно поиска (не выбор программы для сочетания): без шапки и подсказок, высота по числу результатов, как у KRunner
    let compact = !l.pick;
    let g = crate::search::geom::Geo::of(&st.set);
    let (rowh, rows_max) = if compact { (g.row, g.rows_max as usize) } else { (ROW, 0) };
    let want_rows = if !compact {
        0
    } else if l.items.is_empty() {
        usize::from(!l.field.text.trim().is_empty())
    } else {
        l.items.len()
    };
    let fr = if compact { R::new(0, 0, w - 8, window_h(ui, l, &st.set, g.box_h(want_rows)).min(h - 8)) } else { R::new(0, 0, w - 8, h - 8) };
    if launcher_plate(ui, st, fr) {
        ui.zone(fr, Act::Block, Cur::Default);
    } else {
        ui.frame(fr, true);
    }
    // шапка
    let head = if compact { R::new(1, 1, fr.w - 2, 0) } else { R::new(1, 1, fr.w - 2, 30) };
    let pick_title = if !l.pick {
        String::new()
    } else if let Some(n) = &l.actions_of {
        crate::tf!("Что запускать: {}", "What to start: {}", "O que abrir: {}", n)
    } else {
        if l.list { crate::tf!("Все программы", "All apps", "Todos os apps") } else { crate::tf!("Выбери программу для сочетания", "Pick an app for the shortcut", "Escolha um app para o atalho") }
    };
    let count = l.items.len().to_string();
    if l.pick {
        ui.header(head, "", &pick_title, &count);
    }
    let mut bx = head.right() - 6;
    let mut btn = |ui: &mut Ui, label: &str, icon: &str, tone: Tone, sel: bool, act: Act| {
        let bw = if label.is_empty() { 22 } else { ui.w(PX, label) + 12 + if icon.is_empty() { 0 } else { 18 } };
        bx -= bw;
        ui.button(R::new(bx, head.y + 5, bw, 20), label, icon, tone, sel, true, act);
        bx -= 6;
    };
    if l.pick {
        btn(ui, "", "close", Tone::Danger, false, Act::CloseModal);
        // the way back is a button, not a hidden key: from the actions to the list, from the list to the shortcuts page
        if !l.list || l.actions_of.is_some() {
            btn(ui, "назад", "", Tone::Plain, false, Act::LBack);
        }
    }

    // поиск
    let fx = if compact { crate::search::geom::PAD } else { 14 };
    let field = if compact { R::new(fx, crate::search::geom::PAD, fr.w - 2 * fx, crate::search::geom::FIELD_H) } else { R::new(fx, head.bottom() + 13, fr.w - 28, 32) };
    let placeholder = list_placeholder(l);
    ui.field(field, &l.field, &placeholder, true, false, Act::Block);

    // what to mark in the rows: the typed words without the mode letter; none for = and > (a sum or a command is not searched in the list)
    let typed = l.field.text.trim();
    let mark_q = match typed.chars().next() {
        Some('=') | Some('>') => String::new(),
        Some('?') | Some('/') | Some(':') => typed[1..].trim().to_string(),
        _ => typed.to_string(),
    };

    // список
    let list = if compact {
        R::new(fx, field.bottom() + crate::search::geom::GAP, fr.w - 2 * fx, (fr.h - field.bottom() - crate::search::geom::GAP - crate::search::geom::PAD_BOTTOM).max(0))
    } else {
        R::new(fx, field.bottom() + 8, fr.w - 28, fr.h - field.bottom() - 8 - 34)
    };
    let rows = if compact { rows_max } else { (list.h / ROW).max(1) as usize };
    let row_h = rowh;
    let scroll = l.scroll.min(l.items.len().saturating_sub(rows));
    let labw = if l.heads.is_empty() || !l.opts.labels { 0 } else { LABEL_W };
    let isz = l.opts.icon;
    ui.cv.push_clip(list);
    for (vi, it) in l.items.iter().enumerate().skip(scroll).take(rows + 1) {
        let r = R::new(list.x, list.y + (vi - scroll) as i32 * row_h, list.w, row_h);
        let cur = vi == l.cur;
        let hov = ui.hover(r);
        if cur || hov {
            ui.cv.pxbox(R::new(r.x, r.y, r.w, r.h - 2), &BoxStyle::new(if cur { t.selection } else { t.surface_hi }, if cur { t.red } else { t.border }).bevel(cur));
        }
        if cur {
            ui.cv.fill(R::new(r.x, r.y + 2, 2, r.h - 6), t.ember);
        }
        ui.zone(r, Act::LRun(vi), Cur::Pointer);
        // поиск v2: название группы слева у первой её строки, как в KRunner; у остальных строк группы место пустое
        if let Some((_, title)) = l.heads.iter().find(|h| h.0 == vi).filter(|_| labw > 0) {
            let tw = ui.w(PX, title).min(LABEL_W - 16);
            ui.text_in(PX, R::new(r.x + LABEL_W - 12 - tw, r.y, tw + 2, r.h - 2), title, t.text);
        }
        let mut x = r.x + 10 + labw;
        let cy = r.y + (r.h - 2) / 2;
        match &it.kind {
            Kind::Sys(_) | Kind::Calc(_) | Kind::Emoji(_) | Kind::Setting(_) | Kind::Cmd(_) | Kind::File(_) | Kind::Act(_) | Kind::Why(_) | Kind::Msg(_) => {
                ui.cv.icon(&it.icon, x, cy - 7, 2, t.red);
                x += 26;
            }
            Kind::App(_) | Kind::Win(_) | Kind::DAct(..) => {
                ui.app_icon(&it.icon, x, cy - isz / 2, isz, 1.0);
                x += isz + 10;
            }
        }
        let name = &it.name;
        let maxw = {
            // место делится с подписью: имени не меньше трети, остальное — тому, что осталось после подписи
            let rest = list.w - (x - r.x) - if l.heads.is_empty() { 16 } else { 44 };
            (rest - ui.w(PX, &it.sub) - 12).max(rest / 3)
        };
        // имена программ, окон, файлов и команды — как есть, без перевода интерфейса
        let raw = !matches!(it.kind, Kind::Sys(_)) && !matches!(&it.kind, Kind::Act(i) if l.acts.get(*i).is_some_and(|a| a.builtin));
        let nw = if raw { ui.f.width(PX, name) } else { ui.w(PX, name) }.min(maxw);
        let nc = if cur { t.text_hi } else { t.text };
        // the letters of the query are marked in the name (not for calculator and command lines)
        let shown: String = if raw { name.to_string() } else { crate::i18n::tr(name).to_string() };
        for (a, z) in neri_px::matchx::spans(&shown, &mark_q) {
            let x0 = x + if raw { ui.f.width(PX, &shown[..a]) } else { ui.w(PX, &shown[..a]) };
            let wd = if raw { ui.f.width(PX, &shown[a..z]) } else { ui.w(PX, &shown[a..z]) };
            if x0 + wd <= x + nw {
                ui.cv.fill(R::new(x0, r.y + 5, wd, r.h - 12), t.red.alpha(if cur { 0.45 } else { 0.30 }));
            }
        }
        if raw {
            ui.cv.text_in(ui.f, PX, R::new(x, r.y, nw, r.h - 2), name, nc);
        } else {
            ui.text_in(PX, R::new(x, r.y, nw, r.h - 2), name, nc);
        }
        if !it.sub.is_empty() {
            let sx = x + nw + 10;
            let sr = R::new(sx, r.y, r.right() - sx - 16 - if l.heads.is_empty() { 0 } else { 26 }, r.h - 2);
            let sc = if cur { t.text } else { t.text_faint };
            if matches!(it.kind, Kind::App(_) | Kind::File(_)) {
                ui.cv.text_in(ui.f, PX, sr, &it.sub, sc);
            } else {
                ui.text_in(PX, sr, &it.sub, sc);
            }
        }
        // Alt+1..9: номер у первых девяти строк сгруппированного поиска
        if !l.heads.is_empty() && vi < 9 {
            let nr = R::new(r.right() - 22, r.y + 5, 16, r.h - 12);
            ui.cv.pxbox(nr, &BoxStyle::new(t.surface, t.border));
            ui.text_in(PX, R::new(nr.x + 4, r.y, 12, r.h - 2), &(vi + 1).to_string(), t.text_hi);
        }
    }
    ui.cv.pop_clip();
    if l.items.is_empty() && (!compact || want_rows > 0) {
        let q = l.field.text.trim();
        let msg = if l.pick && l.actions_of.is_none() && !q.is_empty() {
            "такой программы нет"
        } else if l.actions_of.is_some() {
            "у этого нет своих действий"
        } else if q.starts_with('/') && q.len() > 1 && l.files.0 != q[1..].trim().to_lowercase() {
            "ищу файлы…"
        } else if q == "/" {
            "/имя — файлы в домашней папке"
        } else if q == ">" {
            ">команда — выполнить в терминале"
        } else {
            "ничего не нашлось"
        };
        let help: Option<&str> = None;
        if compact {
            ui.text_in(PX, R::new(list.x + 10, list.y, list.w - 20, g.row), crate::i18n::tr(msg), t.text_faint);
        } else {
            neri_px::states::empty_lines_i(ui, list, msg_icon(msg), msg, help);
        }
    }

    if compact {
        return;
    }
    // строка подсказок внизу
    let hint = if l.pick && l.actions_of.is_some() {
        "Enter — выбрать · Esc — назад к программам"
    } else if l.list {
        "Enter — запуск · стрелки — выбор · Esc — закрыть"
    } else if l.pick {
        "Enter — выбрать · стрелки — выбор · Esc — назад к сочетаниям"
    } else if l.actions_of.is_some() {
        "Enter — выполнить · Esc — назад"
    } else {
        "Enter — запуск · Alt+Enter — действия · Alt+1..9 — строка · = > / ? : — режимы"
    };
    ui.text_in(PX, R::new(fx, fr.h - 30, fr.w - 28, 20), hint, t.text_faint);
}

/// действия одной строки для Alt+Enter (чистая функция: проверяется тестом)
fn action_items(it: &Item, apps: &[DApp]) -> Vec<Item> {
    match &it.kind {
        Kind::App(ai) => apps
            .get(*ai)
            .map(|a| a.actions.iter().enumerate().map(|(j, (name, _))| Item { kind: Kind::DAct(*ai, j), name: name.clone(), sub: crate::tf!("действие программы", "app action", "ação do app"), icon: a.icon.clone() }).collect())
            .unwrap_or_default(),
        Kind::File(p) => {
            let path = p.to_string_lossy().to_string();
            let mut v = vec![];
            if let Some(dir) = p.parent() {
                v.push(Item { kind: Kind::File(dir.to_path_buf()), name: crate::i18n::tr("открыть папку").to_string(), sub: dir.to_string_lossy().to_string(), icon: "folder".into() });
            }
            // строка калькулятора копирует свой текст — тот же путь для «скопировать путь»
            v.push(Item { kind: Kind::Calc(path.clone()), name: crate::i18n::tr("скопировать путь").to_string(), sub: path, icon: "copy".into() });
            v
        }
        _ => vec![],
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// ключ выбора для строк, которые не программы (WH7): по нему лаунчер помнит, что выбирают часто и недавно
pub(crate) fn pick_key(k: &Kind, acts: &[crate::integrations::Action]) -> Option<String> {
    Some(match k {
        Kind::Setting(tab) => format!("set:{tab}"),
        Kind::Sys(id) => format!("sys:{id}"),
        Kind::Act(i) => format!("act:{}", acts.get(*i)?.title),
        _ => return None,
    })
}

/// вес запусков: число запусков (не больше 40), умноженное на «свежесть»: запускали за последние трое суток — полностью,
/// за две недели — 0.7, за два месяца — 0.45, раньше (или время неизвестно) — 0.25
pub(crate) fn frecency(count: u32, last: Option<u64>, now: u64) -> f32 {
    let age_days = last.map(|l| now.saturating_sub(l) / 86400);
    let k = match age_days {
        Some(d) if d <= 3 => 1.0,
        Some(d) if d <= 14 => 0.7,
        Some(d) if d <= 60 => 0.45,
        _ => 0.25,
    };
    count.min(40) as f32 * k
}

#[cfg(test)]
mod tests {
    use super::{frecency, score};

    #[test]
    fn a_recent_app_beats_an_old_favourite_with_the_same_count() {
        let now = 1_795_000_000;
        let day = 86400;
        assert!(frecency(10, Some(now - day), now) > frecency(10, Some(now - 30 * day), now));
        assert!(frecency(10, Some(now - 30 * day), now) > frecency(10, None, now));
        assert_eq!(frecency(100, Some(now), now), 40.0, "the count is capped");
        assert_eq!(frecency(0, Some(now), now), 0.0);
    }

    /// порядок выдачи: начало названия, начало слова, сокращение, подстрока, буквы по порядку, ничего
    #[test]
    fn the_ranking_is_pinned() {
        let prefix = score("Firefox", "fire");
        let word = score("Mozilla Firefox", "fire");
        let acronym = score("Visual Studio Code", "vsc");
        let inner = score("Telegram Desktop", "gram");
        let fuzzy = score("Telegram Desktop", "tgd");
        assert_eq!((prefix, word, acronym, inner, fuzzy), (100, 80, 70, 60, 20));
        assert!(prefix > word && word > acronym && acronym > inner && inner > fuzzy && fuzzy > 0);
        assert_eq!(score("Firefox", "zzz"), 0);
    }

    #[test]
    fn acronyms_need_two_letters_and_follow_word_order() {
        assert_eq!(score("Google Chrome", "gc"), 70);
        assert_eq!(score("OBS Studio", "os"), 70);
        // одна буква — это начало названия или слова, не сокращение
        assert_eq!(score("Visual Studio Code", "s"), 80);
        // порядок слов важен: «cg» не Google Chrome
        assert!(score("Google Chrome", "cg") < 70);
    }

    #[test]
    fn case_and_empty_queries() {
        assert_eq!(score("FIREFOX", "fire"), 100);
        assert_eq!(score("anything", ""), 1);
    }

    /// Y1: значки, раскладка и опечатки находят, но не обгоняют точное совпадение
    #[test]
    fn forgiving_matches_rank_below_exact_ones() {
        assert_eq!(score("Café", "cafe"), 100, "marks do not matter");
        assert_eq!(score("Firefox", "ашкуащч"), 90, "Russian layout"); // i18n-ok
        assert_eq!(score("Firefox", "بهقثبخء"), 90, "Arabic layout");
        assert_eq!(score("Firefox", "fierfox"), 30, "one typo");
        assert!(score("Firefox", "fire") > score("Firefox", "ашкуащч")); // i18n-ok
        assert_eq!(score("Thunderbird", "fierfox"), 0);
    }
}

#[cfg(test)]
mod file_search_tests {
    use super::*;

    #[test]
    fn better_matches_come_first_then_the_shorter_path_and_no_repeats() {
        let v = vec![(60, PathBuf::from("/h/a/b/c/my report.txt")), (100, PathBuf::from("/h/report.pdf")), (60, PathBuf::from("/h/x report.txt")), (60, PathBuf::from("/h/x report.txt"))];
        let r = rank_files(v, 10);
        assert_eq!(r[0], PathBuf::from("/h/report.pdf"), "starts with the query");
        assert_eq!(r[1], PathBuf::from("/h/x report.txt"), "same score: closer to the root");
        assert_eq!(r.len(), 3, "the repeat is gone");
        assert_eq!(rank_files(vec![(60, PathBuf::from("/a")), (60, PathBuf::from("/b"))], 1).len(), 1);
    }

    #[test]
    fn hidden_and_build_folders_stay_out_of_the_results() {
        let h = Path::new("/home/u");
        assert!(path_ok(Path::new("/home/u/Documents/report.txt"), h));
        assert!(!path_ok(Path::new("/home/u/.cache/report.txt"), h));
        assert!(!path_ok(Path::new("/home/u/src/app/node_modules/report/index.js"), h));
        assert!(!path_ok(Path::new("/home/u/src/app/target/debug/report"), h));
        assert!(path_ok(Path::new("/run/media/u/stick/report.txt"), h), "outside the home folder only the media rule applies");
    }

    #[test]
    fn every_kind_of_row_has_its_own_pick_key() {
        assert_eq!(pick_key(&Kind::Setting("screens"), &[]), Some("set:screens".into()));
        assert_eq!(pick_key(&Kind::Sys("lock"), &[]), Some("sys:lock".into()));
        assert_eq!(pick_key(&Kind::Act(3), &[]), None, "an action that is not there has no key");
        assert_eq!(pick_key(&Kind::Calc("2".into()), &[]), None, "answers are not remembered");
    }

    #[test]
    fn a_workspace_number_is_read_from_the_query() {
        assert_eq!(ws_query("workspace 2"), Some(2));
        assert_eq!(ws_query("стол 3"), Some(3)); // i18n-ok
        assert_eq!(ws_query("workspace"), None);
        assert_eq!(ws_query("workspace two"), None);
        assert_eq!(ws_query("firefox 2"), None);
    }

    /// Alt+Enter на файле: открыть его папку и скопировать путь; у системной строки действий нет
    #[test]
    fn alt_enter_offers_the_folder_and_the_path_of_a_file() {
        let it = Item { kind: Kind::File(PathBuf::from("/h/docs/a.txt")), name: "a.txt".into(), sub: String::new(), icon: String::new() };
        let v = action_items(&it, &[]);
        assert!(matches!(&v[0].kind, Kind::File(d) if d == Path::new("/h/docs")));
        assert!(matches!(&v[1].kind, Kind::Calc(s) if s == "/h/docs/a.txt"));
        let sys = Item { kind: Kind::Sys("lock"), name: String::new(), sub: String::new(), icon: String::new() };
        assert!(action_items(&sys, &[]).is_empty());
    }

    #[test]
    fn the_icon_follows_the_kind_of_file() {
        assert_eq!(file_icon(Path::new("/h/a.PNG")), "image");
        assert_eq!(file_icon(Path::new("/h/a.flac")), "music");
        assert_eq!(file_icon(Path::new("/h/a.txt")), "copy");
        assert_eq!(file_icon(Path::new("/tmp")), "folder");
    }

    #[test]
    fn the_walk_finds_a_fresh_file_the_index_does_not_know_yet() {
        let d = neri_px::paths::private_tmp("filesearch").unwrap();
        std::fs::create_dir_all(d.join("sub/deeper")).unwrap();
        std::fs::write(d.join("sub/deeper/Quarterly Report.txt"), "x").unwrap();
        std::fs::write(d.join("sub/other.txt"), "x").unwrap();
        let gen = Arc::new(AtomicU64::new(1));
        let mut found = vec![];
        walk_files(std::slice::from_ref(&d), "report", 3, 1000, &gen, 1, &mut found);
        let names: Vec<String> = found.iter().map(|f| f.1.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(names, vec!["Quarterly Report.txt"]);
        // новый запрос (другой номер поколения) обрывает старый обход
        let mut none = vec![];
        walk_files(std::slice::from_ref(&d), "report", 3, 1000, &gen, 2, &mut none);
        assert!(none.is_empty());
        crate::config::rm_dir(d);
    }

    #[test]
    fn the_picker_for_a_shortcut_lists_only_applications() {
        let app = |id: &str, name: &str| DApp { id: id.into(), name: name.into(), ..Default::default() };
        let apps = vec![app("calc.desktop", "Calculator"), app("cal.desktop", "Calendar")];
        let mut l = LState { pick: true, ..Default::default() };
        // "lock", "sleep", a sum and a setting all match "cal" or "lock" in the normal list; the picker shows applications only
        for q in ["", "cal", "lock", "сон", "заблок", "2+2", "= 3", "> ls", "workspace 2", "?", "settings"] { // i18n-ok: Russian queries on purpose
            l.field.set(q);
            l.refresh(&apps, &[]);
            assert!(l.items.iter().all(|i| matches!(i.kind, Kind::App(_) | Kind::DAct(..))), "query {q:?} listed something that is not an application");
        }
        l.field.set("calc");
        l.refresh(&apps, &[]);
        assert_eq!(l.items.first().map(|i| i.name.as_str()), Some("Calculator"));
        // and the normal launcher still lists the rest
        let mut n = LState::default();
        n.field.set("сон");
        n.refresh(&apps, &[]);
        assert!(n.items.iter().any(|i| matches!(i.kind, Kind::Sys("sleep"))));
    }

    #[test]
    fn the_list_shows_every_application_a_to_z_and_the_launcher_stays_a_search_box() {
        let app = |id: &str, name: &str| DApp { id: id.into(), name: name.into(), ..Default::default() };
        let apps = vec![app("z.desktop", "Zed"), app("b.desktop", "Blender"), app("a.desktop", "alpha"), app("k.desktop", "Krita")];
        let mut l = LState { pick: true, list: true, ..Default::default() };
        l.refresh(&apps, &[]);
        let names: Vec<&str> = l.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["alpha", "Blender", "Krita", "Zed"], "nothing typed: all of them, A to Z, ignoring case");
        l.field.set("kr");
        l.refresh(&apps, &[]);
        assert_eq!(l.items.first().map(|i| i.name.as_str()), Some("Krita"));
        // the search launcher (Super+Space) shows nothing until something is typed, and `open` leaves the list mode
        let mut n = LState { list: true, pick: true, ..Default::default() };
        n.open(&apps, &[]);
        assert!(!n.list && !n.pick);
        assert!(n.items.is_empty());
    }
}


/// the icon of the line the launcher shows under a query that has no results (a search that found nothing, a search that is still going, a hint)
fn msg_icon(msg: &str) -> &'static str {
    match msg {
        "ищу файлы…" => "folder",
        "/имя — файлы в домашней папке" => "folder",
        ">команда — выполнить в терминале" => "term",
        "у этого нет своих действий" => "sparkle",
        _ => "search",
    }
}
