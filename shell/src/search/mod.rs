// Поиск v2: одно поле находит программы, окна, действия, настройки, файлы, ответ калькулятора и записи буфера.
// Каждый источник — SearchProvider: чистая функция запроса, ничего не помнит и не запускает. Движок собирает
// ответы, добавляет надбавку за частоту (usage.rs), режет по группам, как KRunner (заголовок на группу, не
// больше N строк, лучшая группа первой), и ведёт курсор только с клавиатуры (стрелки, Tab — следующая группа,
// Alt+1..9). До набора показывает «недавнее»: последние программы и действия. Лаунчер подключает это позже.

pub mod actions;
pub mod apps;
pub mod calc;
#[cfg(test)]
pub mod clip;
pub mod files;
pub mod geom;
#[cfg(test)]
pub mod nav;
pub mod rank;
pub mod settings;
pub mod usage;
pub mod windows;

#[cfg(test)]
pub use nav::{Nav, Row};
pub use usage::Usage;

/// Группы результатов. Порядок в перечислении — порядок при равных очках.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    Calc,
    Recent,
    Apps,
    Windows,
    Actions,
    Settings,
    Files,
    /// появится вместе с clipboard v2 (search/clip.rs)
    #[cfg(test)]
    Clipboard,
}

impl Group {
    pub fn title(self) -> String {
        match self {
            Group::Calc => crate::tf!("калькулятор", "calculator", "calculadora"),
            Group::Recent => crate::tf!("недавнее", "recent", "recentes"),
            Group::Apps => crate::tf!("программы", "apps", "aplicativos"),
            Group::Windows => crate::tf!("окна", "windows", "janelas"),
            Group::Actions => crate::tf!("действия", "actions", "ações"),
            Group::Settings => crate::tf!("настройки", "settings", "configurações"),
            Group::Files => crate::tf!("файлы", "files", "arquivos"),
            #[cfg(test)]
            Group::Clipboard => crate::tf!("буфер обмена", "clipboard", "área de transferência"),
        }
    }

    /// небольшой перевес группы в очках: при равном совпадении программа выше окна, окно выше настройки.
    /// Меньше расстояния между ступенями ранга: сильное совпадение в «слабой» группе не теряется
    pub fn bias(self) -> i32 {
        match self {
            Group::Calc => 0,
            Group::Recent | Group::Apps => 40,
            Group::Windows => 25,
            Group::Actions => 15,
            Group::Settings | Group::Files => 0,
            #[cfg(test)]
            Group::Clipboard => 0,
        }
    }

    /// сколько строк группы показываем сразу при `per_group` из настроек (ответ калькулятора — один)
    pub fn limit(self, per_group: usize) -> usize {
        match self {
            Group::Calc => 1,
            _ => per_group,
        }
    }
}

/// Что сделать по Enter. Лаунчер сам знает, как это выполнить; провайдеры только называют.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// запустить программу по id .desktop
    App(String),
    /// показать окно niri
    Focus(u64),
    /// закрыть окно niri (Alt+Enter на строке окна)
    Close(u64),
    /// системное действие лаунчера (sys_action): lock, sleep, logout, reboot, poweroff, …
    Sys(&'static str),
    /// команда шелла как в `neri-shell msg …` («night», «screenshot area»)
    Msg(&'static str),
    /// открыть вкладку настроек
    Setting(&'static str),
    /// открыть файл
    File(std::path::PathBuf),
    /// скопировать текст (ответ калькулятора)
    Copy(String),
    /// вставить запись буфера (ключ строки cliphist)
    #[cfg(test)]
    Clip(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// ключ памяти выбора: «app:…», «sys:…», «set:…», «file:…»; у частных строк пусто
    pub id: String,
    pub group: Group,
    pub title: String,
    pub sub: String,
    pub icon: String,
    /// очки совпадения (rank.rs), без надбавки за частоту
    pub score: i32,
    pub act: Act,
    /// Alt+Enter: второе действие (закрыть окно)
    pub alt: Option<Act>,
    /// не запоминать выбор: буфер и ответ калькулятора
    pub private: bool,
}

impl Hit {
    pub fn new(id: impl Into<String>, group: Group, title: impl Into<String>, act: Act) -> Hit {
        Hit { id: id.into(), group, title: title.into(), sub: String::new(), icon: String::new(), score: 0, act, alt: None, private: false }
    }
}

/// Запрос, разобранный один раз для всех провайдеров.
pub struct Query<'a> {
    pub raw: &'a str,
    /// число символов без краёв
    pub len: usize,
}

impl<'a> Query<'a> {
    pub fn new(raw: &'a str) -> Query<'a> {
        let raw = raw.trim();
        Query { raw, len: raw.chars().count() }
    }
}

pub trait SearchProvider {
    fn group(&self) -> Group;
    /// строки по запросу (не пустому); очки — rank.rs. Провайдер не должен ждать диск или сеть: файлы
    /// отвечают из кэша, который заполняют отдельно.
    fn query(&self, q: &Query) -> Vec<Hit>;
    /// строки до набора: что показать в «недавнем»; usage — что выбирали
    fn suggest(&self, _usage: &Usage, _now: u64) -> Vec<Hit> {
        Vec::new()
    }
}

#[derive(Debug, Default)]
pub struct Results {
    pub groups: Vec<(Group, Vec<Hit>)>,
}

impl Results {
    #[cfg(test)]
    pub fn total(&self) -> usize {
        self.groups.iter().map(|g| g.1.len()).sum()
    }

    #[cfg(test)]
    pub fn flat(&self) -> Vec<&Hit> {
        self.groups.iter().flat_map(|g| g.1.iter()).collect()
    }
}

/// всего строк на экране, как бы много ни нашлось
pub const MAX_TOTAL: usize = 20;
/// строк в группе по умолчанию
pub const PER_GROUP: usize = 5;

pub struct Engine {
    providers: Vec<Box<dyn SearchProvider>>,
    per_group: usize,
    total: usize,
}

impl Engine {
    pub fn new(providers: Vec<Box<dyn SearchProvider>>) -> Engine {
        Engine { providers, per_group: PER_GROUP, total: MAX_TOTAL }
    }

    /// пределы из настроек: строк в группе и всего
    pub fn limits(mut self, per_group: usize, total: usize) -> Engine {
        self.per_group = per_group.max(1);
        self.total = total.max(1);
        self
    }

    /// ответ на набранное; пустое поле — подсказки «недавнее»
    pub fn search(&self, text: &str, usage: &Usage, now: u64) -> Results {
        let q = Query::new(text);
        if q.len == 0 {
            return self.suggestions(usage, now);
        }
        let mut by_group: Vec<(Group, Vec<(i32, Hit)>)> = Vec::new();
        for p in &self.providers {
            for mut h in p.query(&q) {
                h.group = p.group();
                if h.score <= 0 {
                    continue;
                }
                let total = h.score + h.group.bias() + if h.private { 0 } else { usage.boost(&h.id, now) };
                h.score = total;
                match by_group.iter_mut().find(|g| g.0 == h.group) {
                    Some(g) => g.1.push((total, h)),
                    None => by_group.push((h.group, vec![(total, h)])),
                }
            }
        }
        let mut groups: Vec<(Group, Vec<Hit>)> = by_group
            .into_iter()
            .map(|(g, mut v)| {
                v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
                (g, v.into_iter().take(g.limit(self.per_group)).map(|x| x.1).collect::<Vec<_>>())
            })
            .filter(|g| !g.1.is_empty())
            .collect();
        // лучшая группа первой; калькулятор не ждёт: его ответ — 2000 очков
        groups.sort_by(|a, b| b.1[0].score.cmp(&a.1[0].score).then(a.0.cmp(&b.0)));
        cap_total(&mut groups, self.total);
        Results { groups }
    }

    fn suggestions(&self, usage: &Usage, now: u64) -> Results {
        let mut hits: Vec<Hit> = self.providers.iter().flat_map(|p| p.suggest(usage, now)).collect();
        for h in &mut hits {
            h.group = Group::Recent;
        }
        hits.truncate(Group::Recent.limit(self.per_group));
        Results { groups: if hits.is_empty() { vec![] } else { vec![(Group::Recent, hits)] } }
    }

    #[cfg(test)]
    /// после выбора: запомнить (частные строки не запоминаем)
    pub fn picked(&self, hit: &Hit, usage: &mut Usage, now: u64) {
        if !hit.private {
            usage.record(&hit.id, now);
        }
    }
}

/// не больше MAX_TOTAL строк: с конца списка групп снимаем по строке, но первая группа не пустеет
fn cap_total(groups: &mut Vec<(Group, Vec<Hit>)>, total: usize) {
    while groups.iter().map(|g| g.1.len()).sum::<usize>() > total {
        let Some(g) = groups.iter_mut().rev().find(|g| g.1.len() > 1) else { break };
        g.1.pop();
    }
    groups.retain(|g| !g.1.is_empty());
}

#[cfg(test)]
mod tests;
