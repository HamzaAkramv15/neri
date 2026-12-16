// Вкладка «шрифты»: свой шрифт шеллу и отдельно файлам и просмотрщику, программам (GTK, Qt),
// терминалу; браузеру — только меню ПКМ в палитре и, по желанию, пиксельный шрифт.
// Список — все семейства, которые знает fontconfig (fc-list): известные первыми, дальше вся система;
// нашёлся и применён может быть любой, а если имени нет — шрифт остаётся прежним.

use crate::app::{App, State};
use crate::gfx::R;
use crate::gfx::BoxStyle;
use crate::settings::{opt_btn, title};
use crate::ui::{Act, Cur, Field, Tone, Ui};
use std::sync::LazyLock;

const SANS: &[&str] = &["Inter", "Noto Sans", "DejaVu Sans", "Cantarell", "Roboto", "Ubuntu", "IBM Plex Sans", "Fira Sans", "Source Sans 3", "Liberation Sans", "Open Sans", "Lato"];
const PIXEL: &[&str] = &["Monocraft", "Terminess Nerd Font Mono", "DotGothic16", "Silkscreen", "Cozette"];
const MONO: &[&str] = &["JetBrains Mono", "Fira Code", "DejaVu Sans Mono", "Noto Sans Mono", "Hack", "Iosevka", "Cascadia Code", "Source Code Pro", "Liberation Mono"];

/// открытый список шрифтов: какое поле меняем и по чему ищем
pub struct FontPick {
    pub key: &'static str,
    pub find: Field,
}

/// the offscreen renderer (`neri-shell shot`) lists the same families on every machine: the pictures, the golden check and `--fit` must not
/// depend on which fonts this PC has installed (a font with a name nobody can draw failed the layout check on one machine)
static FIXTURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn use_fixture_families() {
    FIXTURE.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// установленные семейства (один раз за жизнь шелла)
fn installed() -> &'static Vec<String> {
    static L: LazyLock<Vec<String>> = LazyLock::new(|| {
        if FIXTURE.load(std::sync::atomic::Ordering::Relaxed) {
            return ["DotGothic16", "Noto Emoji", "Noto Sans", "Noto Sans Arabic", "Terminess Nerd Font Mono", "Tiny5", "ドットゴシック16"].iter().map(|s| s.to_string()).collect();
        }
        let out = std::process::Command::new("fc-list").args([":", "family"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        let mut v: Vec<String> = out.lines().flat_map(|l| l.split(',')).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        v.sort();
        v.dedup();
        v
    });
    &L
}

/// известные семейства для поля, которые стоят в системе: их видно первыми в списке
fn known(key: &str) -> Vec<String> {
    let have = installed();
    let pick = |xs: &[&str]| xs.iter().filter(|x| have.iter().any(|h| h.eq_ignore_ascii_case(x))).map(|x| x.to_string()).collect::<Vec<_>>();
    match key {
        "font_ui" => pick(SANS).into_iter().chain(pick(PIXEL)).collect(),
        "font_mono" => pick(PIXEL).into_iter().filter(|x| x != "DotGothic16").chain(pick(MONO)).collect(),
        _ => pick(PIXEL).into_iter().chain(pick(SANS)).collect(),
    }
}

/// сколько семейств знает система: строка подсказки под списком
pub fn system_count() -> usize {
    installed().len()
}

/// знает ли система такое семейство: пусто и общие имена fontconfig — да, иначе ищем среди установленных.
/// Так `config set fontShell "Имя"` с опечаткой не подменит шрифт молча
pub fn family_known(name: &str) -> bool {
    let n = name.trim();
    n.is_empty() || matches!(n.to_lowercase().as_str(), "sans" | "sans-serif" | "serif" | "monospace") || installed().iter().any(|f| f.eq_ignore_ascii_case(n))
}

/// строки списка выбора: (значение настройки, что видно). Сначала «по умолчанию», у программ —
/// «системный», затем известные, затем все остальные семейства системы, которые подходят под поиск
pub fn choices(key: &str, q: &str) -> Vec<(String, String)> {
    // поиск общий для всего шелла (neri_px::matchx): все слова запроса, в любом порядке и регистре
    let words = neri_px::matchx::words(q);
    let hit = |f: &str| words.is_empty() || neri_px::matchx::all_words_in(&f.to_lowercase(), &words);
    let mut v: Vec<(String, String)> = vec![(String::new(), shown(key, ""))];
    // семейства не повторяются: известные идут первыми, остальные — по алфавиту из системы
    let mut seen: std::collections::HashSet<String> = ["".to_string(), "sans".into()].into_iter().collect();
    if key != "font_mono" {
        v.push(("sans".into(), crate::i18n::tr("системный").to_string()));
    }
    for o in known(key) {
        if !hit(&o) || !seen.insert(o.to_lowercase()) {
            continue;
        }
        v.push((o.clone(), o));
    }
    for f in installed() {
        if f.is_empty() || !hit(f) || !seen.insert(f.to_lowercase()) {
            continue;
        }
        v.push((f.clone(), f.clone()));
    }
    v
}

/// подпись значения
fn shown(key: &str, v: &str) -> String {
    if !v.is_empty() {
        return if v == "sans" { crate::i18n::tr("системный").to_string() } else { v.to_string() };
    }
    crate::i18n::tr(match key {
        "font_files" | "font_view" => "как у шелла",
        "font_mono" => "Monocraft (пиксельный)",
        _ => "Tiny5 (пиксельный)",
    })
    .to_string()
}

/// как поле называется в окне и на странице списка
fn label(key: &str) -> &'static str {
    match key {
        "font_files" => "файлы",
        "font_view" => "просмотр картинок",
        "font_ui" => "интерфейс (GTK, Qt)",
        "font_mono" => "терминал",
        _ => "шелл",
    }
}

fn field<'a>(set: &'a mut crate::config::Settings, key: &str) -> Option<&'a mut String> {
    Some(match key {
        "font_shell" => &mut set.font_shell,
        "font_files" => &mut set.font_files,
        "font_view" => &mut set.font_view,
        "font_ui" => &mut set.font_ui,
        "font_mono" => &mut set.font_mono,
        _ => return None,
    })
}

/// текущее значение поля
fn current<'a>(set: &'a crate::config::Settings, key: &str) -> &'a str {
    match key {
        "font_files" => &set.font_files,
        "font_view" => &set.font_view,
        "font_ui" => &set.font_ui,
        "font_mono" => &set.font_mono,
        _ => &set.font_shell,
    }
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    if let Some(p) = &st.font_pick {
        return picker(ui, st, b, p);
    }
    let s = &st.set;
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "шелл и приложения Neri");
    // строки модулей, которых нет, не показываются
    let here = st.mods_here;
    let rows = [("font_shell", "шелл", &s.font_shell, true), ("font_files", "файлы", &s.font_files, here.files), ("font_view", "просмотр картинок", &s.font_view, here.view)];
    for (key, label, cur, _) in rows.into_iter().filter(|r| r.3) {
        opt_btn(ui, R::new(b.x, y, b.w, 26), label, &shown(key, cur), Act::SFontOpen(key));
        y += 32;
    }
    ui.text_in(crate::font::PX, R::new(b.x, y, b.w, 18), "нажми на строку: любой шрифт из системы, поиск по названию", t.text_faint);
    y += 26;
    y = title(ui, b.x, y, b.w, "программы");
    opt_btn(ui, R::new(b.x, y, b.w, 26), "интерфейс (GTK, Qt)", &shown("font_ui", &s.font_ui), Act::SFontOpen("font_ui"));
    y += 32;
    let pixel_ui = s.font_ui.is_empty() || ["Monocraft", "Terminess", "DotGothic", "Silkscreen", "Cozette"].iter().any(|p| s.font_ui.contains(p));
    let size = if pixel_ui {
        if s.font_size == 0 { crate::i18n::tr("авто").to_string() } else { format!("{} px", s.font_size) }
    } else if s.font_pt == 0 {
        "11 pt".to_string()
    } else {
        format!("{} pt", s.font_pt)
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "размер", &size, Act::SCycle(if pixel_ui { "font_size" } else { "font_pt" }));
    y += 40;
    y = title(ui, b.x, y, b.w, "терминал");
    opt_btn(ui, R::new(b.x, y, b.w, 26), "шрифт", &shown("font_mono", &s.font_mono), Act::SFontOpen("font_mono"));
    y += 32;
    ui.toggle(R::new(b.x, y, b.w, 40), "подсказки команд как в fish", if crate::doctor::which("fish") { "kitty запускает fish: подсказки по истории, подсветка" } else { "нужен fish: поставь его из своего дистрибутива" }, s.terminal_fish, Act::SBool("terminal_fish"));
    y += 46;
    ui.toggle(R::new(b.x, y, b.w, 40), "расширенный fastfetch", "ещё ядро, пакеты, процессор, видеокарта, память, диск, экран", s.fetch_full, Act::SBool("fetch_full"));
    y += 48;
    y = title(ui, b.x, y, b.w, "браузер (Firefox, LibreWolf, Floorp, Zen)");
    ui.toggle(R::new(b.x, y, half, 40), "меню ПКМ в палитре", "тема браузера — твоя, не трогаем", s.browser_menus, Act::SBool("browser_menus"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "пиксельный шрифт", "в меню, не на сайтах", s.browser_font, Act::SBool("browser_font"));
    y += 48;
    ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 40), "браузер подхватит при следующем запуске", t.text_faint, 2);
}

/// страница выбора: поиск, «назад» и список всех семейств; текущее отмечено
fn picker(ui: &mut Ui, st: &State, b: R, p: &FontPick) {
    let t = ui.t;
    let cur = current(&st.set, p.key);
    let mut y = title(ui, b.x, b.y, b.w, "все шрифты системы");
    ui.button(R::new(b.x, y, 96, 26), "назад", "left", Tone::Plain, false, true, Act::SFontClose);
    ui.text_in(crate::font::PX, R::new(b.x + 108, y, b.w - 108, 26), label(p.key), t.text_dim);
    y += 34;
    let focused = st.field_focus == Some("font_find");
    ui.field(R::new(b.x, y, b.w, 28), &p.find, "поиск по названию", focused, false, Act::SField("font_find"));
    y += 36;
    let list = choices(p.key, &p.find.text);
    for (i, (v, name)) in list.iter().enumerate() {
        let r = R::new(b.x, y + i as i32 * 26, b.w, 24);
        let sel = v.eq_ignore_ascii_case(cur) || (v.is_empty() && cur.is_empty());
        let hov = ui.hover(r);
        // строка списка: слева название, справа отметка текущего; подсветка — как у выбранной вкладки
        if sel || hov {
            ui.cv.pxbox(r, &BoxStyle::new(if sel { t.blood } else { t.surface_hi }, if hov && !sel { t.red } else { t.border }).bevel(true));
        }
        ui.text_in(crate::font::PX, R::new(r.x + 10, r.y, r.w - 34, r.h), name, if sel { t.text_hi } else { t.text });
        if sel {
            ui.cv.icon("check", r.right() - 22, r.cy() - 7, 2, t.text_hi);
        }
        ui.zone(r, Act::SFontPick(i), Cur::Pointer);
    }
    if list.is_empty() {
        neri_px::states::empty_lines(ui, R::new(b.x, y, b.w, 70), "ничего не нашлось", Some("очистить поиск"));
    }
    y += list.len() as i32 * 26 + 6;
    let n = format!("{} {}", system_count(), crate::i18n::tr("семейств в системе"));
    ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 34), &n, t.text_faint, 2);
}

impl App {

    /// выбран шрифт в списке: записать в настройки и показать сразу
    pub fn font_choose(&mut self, key: &'static str, value: &str) {
        let value = value.to_string();
        let Some(f) = field(&mut self.st.set, key) else { return };
        *f = value;
        self.settings_changed();
        if matches!(key, "font_ui" | "font_mono") {
            self.apply_fonts();
        }
    }

    /// нажатие в странице выбора шрифтов; true — обработано
    pub fn font_click(&mut self, a: &Act) -> bool {
        match a {
            Act::SFontOpen(key) => {
                self.st.font_pick = Some(FontPick { key, find: Field::default() });
                self.st.field_focus = None;
                self.st.search_field.set("");
                self.st.sscroll = (0, self.st.stab);
            }
            Act::SFontPick(i) => {
                let Some(p) = self.st.font_pick.as_ref() else { return false };
                let key = p.key;
                let list = choices(key, &p.find.text);
                if let Some((v, _)) = list.get(*i) {
                    self.font_choose(key, v);
                }
            }
            Act::SFontClose => {
                self.st.font_pick = None;
                self.st.field_focus = None;
                self.st.sscroll = (0, self.st.stab);
            }
            _ => return false,
        }
        self.dirty(&crate::app::SKind::Modal);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// «по умолчанию» и «системный» первыми, дальше все семейства системы — каждое ровно один раз
    #[test]
    fn the_picker_offers_every_system_family_once() {
        let all = choices("font_shell", "");
        assert_eq!(all[0].0, "", "the default is the first row");
        assert_eq!(all[1].0, "sans");
        let mut seen = std::collections::HashSet::new();
        for (v, _) in &all {
            assert!(seen.insert(v.to_lowercase()), "«{v}» is offered twice");
        }
        for f in installed() {
            assert!(all.iter().any(|(v, _)| v.eq_ignore_ascii_case(f)), "«{f}» is missing from the list");
        }
    }

    /// поиск свой: строки «по умолчанию»/«системный» остаются, семейства — только подходящие, регистр не важен
    #[test]
    fn the_search_filters_families_and_keeps_the_special_rows() {
        let Some(f) = installed().iter().find(|f| f.chars().count() > 4) else { return };
        let q = f.to_lowercase();
        let words = neri_px::matchx::words(&q);
        let hits = installed().iter().filter(|x| neri_px::matchx::all_words_in(&x.to_lowercase(), &words)).count();
        let v = choices("font_shell", &q);
        assert_eq!((v[0].0.as_str(), v[1].0.as_str()), ("", "sans"));
        assert_eq!(v.len() - 2, hits, "only matching families, each once");
        assert!(v[2..].iter().all(|(x, _)| neri_px::matchx::all_words_in(&x.to_lowercase(), &words)));
    }

    /// терминалу «системный» не предлагается: пусто — Monocraft, а «sans» там не значение
    #[test]
    fn the_terminal_list_has_no_system_row() {
        assert!(choices("font_mono", "").iter().all(|(v, _)| v != "sans"));
    }

    /// шрифт, которого нет, не считается известным: `config set fontShell` не подменит его молча
    #[test]
    fn an_unknown_family_is_not_known() {
        assert!(family_known(""));
        assert!(family_known("sans"));
        assert!(!family_known("definitely no such font family 42"));
        assert_eq!(family_known("DejaVu Sans"), installed().iter().any(|f| f.eq_ignore_ascii_case("DejaVu Sans")));
    }
}
