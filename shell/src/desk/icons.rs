// Значки рабочего стола в режиме «стол»: файлы и папки из ~/Desktop (папку заказывает XDG: user-dirs.dirs) сеткой на отдельной поверхности
// между обоями и окнами. Выбор щелчком, двойной щелчок открывает, F2 и меню переименовывают, значок можно перетащить на другое место сетки,
// порядок: имя, тип, дата или свой (места хранятся в состоянии, не в настройках). Файлы никто не запускает сам: открытие всегда по двойному
// щелчку человека; ссылки не раскрываются (смотрим symlink_metadata), папки не создаются без просьбы. Переносить файлы в окно и из него
// (Wayland DnD) пока нельзя: тащить можно только внутри сетки.

use crate::app::{App, SKind, State};
use crate::gfx::R;
use crate::orbitkit;
use crate::ui::{Act, Cur, Field, Ui};
use crate::popkit::{fill as round_fill, ring};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// поле вокруг сетки и самый большой стол, который мы читаем (дальше значки не нужны, а чтение дорого)
const PAD: i32 = 12;
const MAX_ENTRIES: usize = 400;

/// размеры значков: (ключ, название, значок, ширина клетки, высота клетки)
pub const SIZES: &[(&str, &str)] = &[("small", "мелкие"), ("medium", "средние"), ("large", "крупные")];
/// порядок: ключ и название; «свой» — места, которые человек выбрал перетаскиванием
pub const SORTS: &[(&str, &str)] = &[("name", "по имени"), ("type", "по типу"), ("date", "по дате"), ("manual", "свой")];

/// (значок, клетка по ширине, клетка по высоте)
pub fn metrics(size: &str) -> (i32, i32, i32) {
    match size {
        "small" => (32, 80, 88),
        "large" => (64, 120, 132),
        _ => (48, 96, 108),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dir,
    App,
    File,
    /// корзина: не файл папки, а значок, который добавляет шелл (настройка deskIconsTrash); открывает trash:///
    Trash,
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// имя файла в папке (ключ места) и то, что показано под значком
    pub name: String,
    pub label: String,
    pub path: PathBuf,
    pub kind: Kind,
    /// имя значка из темы
    pub icon: String,
    pub mtime: u64,
    pub ext: String,
}

/// точка на поверхности
pub type Pt = (i32, i32);

#[derive(Default)]
pub struct IconsState {
    pub entries: Vec<Entry>,
    /// когда папку читали и какой у неё был mtime: изменилась — читаем заново
    pub stamp: Option<std::time::SystemTime>,
    pub missing: bool,
    pub sel: Option<String>,
    /// места «своего» порядка: имя файла → (столбец, строка)
    pub pos: BTreeMap<String, (i32, i32)>,
    /// перетаскивание: имя, откуда взяли (поверхность), где указатель сейчас
    pub drag: Option<(String, Pt, Pt)>,
    /// занятое виджетами на каждом мониторе (прямоугольники на поверхности): сетка значков обтекает их
    pub holes: BTreeMap<String, Vec<R>>,
    /// the output the last click, drag or key came from
    pub act: String,
    /// the icons hold the keyboard (on demand) right now
    pub kb: bool,
    /// переименование: имя файла и поле
    pub rename: Option<(String, Field)>,
}

/// папка стола человека: XDG_DESKTOP_DIR из user-dirs.dirs, иначе ~/Desktop
pub fn desktop_dir(home: &Path) -> PathBuf {
    let cfg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config")).join("user-dirs.dirs");
    desktop_dir_in(home, std::fs::read_to_string(cfg).ok().as_deref())
}

/// то же по тексту user-dirs.dirs (None — файла нет)
pub fn desktop_dir_in(home: &Path, dirs: Option<&str>) -> PathBuf {
    if let Some(t) = dirs {
        for l in t.lines() {
            if let Some(v) = l.trim().strip_prefix("XDG_DESKTOP_DIR=") {
                let v = v.trim().trim_matches('"');
                let p = v.replace("$HOME", &home.to_string_lossy());
                if !p.is_empty() && Path::new(&p).is_absolute() {
                    return PathBuf::from(p);
                }
            }
        }
    }
    home.join("Desktop")
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// имя значка файла по виду
fn icon_of(kind: Kind, ext: &str) -> &'static str {
    match kind {
        Kind::Dir => "folder",
        _ => match ext {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "avif" | "tiff" => "image-x-generic",
            "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" => "audio-x-generic",
            "mp4" | "mkv" | "webm" | "avi" | "mov" => "video-x-generic",
            "pdf" => "application-pdf",
            "zip" | "tar" | "gz" | "xz" | "zst" | "7z" | "rar" => "package-x-generic",
            "sh" | "py" | "rs" | "js" => "text-x-script",
            _ => "text-x-generic",
        },
    }
}

/// Name, Icon, Type из [Desktop Entry]: (название, значок); None — это не программа
fn read_desktop(p: &Path) -> Option<(String, String)> {
    let t = std::fs::read_to_string(p).ok()?;
    let (mut in_entry, mut name, mut icon, mut app) = (false, String::new(), String::new(), false);
    for l in t.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            in_entry = l == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = l.strip_prefix("Name=") {
            name = v.to_string();
        } else if let Some(v) = l.strip_prefix("Icon=") {
            icon = v.to_string();
        } else if l == "Type=Application" {
            app = true;
        }
    }
    app.then_some((name, icon))
}

/// читает папку: без точечных файлов, без перехода по ссылкам (вид по symlink_metadata), не больше MAX_ENTRIES
pub fn scan(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    let mut v = vec![];
    for e in rd.flatten().take(MAX_ENTRIES * 2) {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let Ok(md) = std::fs::symlink_metadata(e.path()) else { continue };
        let ext = Path::new(&name).extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
        let mtime = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let mut en = Entry { label: name.clone(), name, path: e.path(), kind: if md.is_dir() { Kind::Dir } else { Kind::File }, icon: String::new(), mtime, ext };
        if en.kind == Kind::File && en.ext == "desktop" {
            if let Some((n, i)) = read_desktop(&en.path) {
                en.kind = Kind::App;
                if !n.is_empty() {
                    en.label = n;
                }
                en.icon = i;
            }
        }
        if en.icon.is_empty() {
            en.icon = icon_of(en.kind, &en.ext).to_string();
        }
        v.push(en);
        if v.len() >= MAX_ENTRIES {
            break;
        }
    }
    v
}

/// имя значка корзины в таблице мест: точка в начале — в папке такого файла не бывает (скрытые не читаются)
pub const TRASH_NAME: &str = ".trash";

/// значок корзины (полная или пустая)
pub fn trash_entry(full: bool) -> Entry {
    Entry { name: TRASH_NAME.into(), label: crate::i18n::tr("Корзина").to_string(), path: PathBuf::new(), kind: Kind::Trash, icon: if full { "user-trash-full" } else { "user-trash" }.into(), mtime: 0, ext: String::new() }
}

/// есть ли что-то в корзине
fn trash_full() -> bool {
    std::fs::read_dir(crate::config::data_dir().join("Trash/files")).map(|mut r| r.next().is_some()).unwrap_or(false)
}

/// порядок показа: индексы `entries` по выбранному порядку (папки первыми, дальше по имени без учёта регистра)
pub fn order(entries: &[Entry], sort: &str) -> Vec<usize> {
    let mut ix: Vec<usize> = (0..entries.len()).collect();
    let key = |i: &usize| entries[*i].label.to_lowercase();
    match sort {
        "type" => ix.sort_by(|a, b| (entries[*a].kind != Kind::Dir, &entries[*a].ext, key(a)).cmp(&(entries[*b].kind != Kind::Dir, &entries[*b].ext, key(b)))),
        "date" => ix.sort_by(|a, b| entries[*b].mtime.cmp(&entries[*a].mtime).then(key(a).cmp(&key(b)))),
        _ => ix.sort_by(|a, b| (entries[*a].kind != Kind::Dir).cmp(&(entries[*b].kind != Kind::Dir)).then(key(a).cmp(&key(b)))),
    }
    // the trash icon is always the last one, whatever the order
    ix.sort_by_key(|i| entries[*i].kind == Kind::Trash);
    ix
}

/// сетка на поверхности `w`×`h`: (столбцов, строк); столбцы идут слева, значки в столбце — сверху вниз
pub fn grid(w: i32, h: i32, size: &str) -> (i32, i32) {
    let (_, cw, ch) = metrics(size);
    (((w - 2 * PAD) / cw).max(1), ((h - 2 * PAD) / ch).max(1))
}

/// клетка сетки на поверхности
pub fn cell_rect(size: &str, col: i32, row: i32) -> R {
    let (_, cw, ch) = metrics(size);
    R::new(PAD + col * cw, PAD + row * ch, cw, ch)
}

/// место каждого значка (в порядке `ord`): сперва свои места, потом остальные в первые свободные клетки по порядку; None — клеток не хватило
pub fn slots(names: &[&str], manual: &BTreeMap<String, (i32, i32)>, cols: i32, rows: i32, use_manual: bool, blocked: &[(i32, i32)]) -> Vec<Option<(i32, i32)>> {
    let mut taken: std::collections::BTreeSet<(i32, i32)> = blocked.iter().copied().collect();
    let mut out: Vec<Option<(i32, i32)>> = vec![None; names.len()];
    if use_manual {
        for (i, n) in names.iter().enumerate() {
            if let Some(&(c, r)) = manual.get(*n) {
                if c >= 0 && r >= 0 && c < cols && r < rows && taken.insert((c, r)) {
                    out[i] = Some((c, r));
                }
            }
        }
    }
    let mut free = (0..cols).flat_map(|c| (0..rows).map(move |r| (c, r))).filter(|s| !taken.contains(s));
    for o in out.iter_mut().filter(|o| o.is_none()) {
        *o = free.next();
    }
    out
}

/// клетки сетки, которых касается хоть один виджет: значки их обходят
pub fn blocked_cells(size: &str, holes: &[R], cols: i32, rows: i32) -> Vec<(i32, i32)> {
    (0..cols).flat_map(|c| (0..rows).map(move |r| (c, r))).filter(|(c, r)| {
        let cell = cell_rect(size, *c, *r);
        holes.iter().any(|h| {
            let i = cell.inter(h);
            i.w > 0 && i.h > 0
        })
    }).collect()
}

/// ближайшая к точке `(x, y)` свободная клетка (для брошенного значка): координаты в клетках, дробные
pub fn nearest_free(at: (f32, f32), taken: &[(i32, i32)], cols: i32, rows: i32) -> Option<(i32, i32)> {
    (0..cols).flat_map(|c| (0..rows).map(move |r| (c, r))).filter(|s| !taken.contains(s)).min_by(|a, b| {
        let d = |s: &(i32, i32)| (s.0 as f32 - at.0).powi(2) + (s.1 as f32 - at.1).powi(2);
        d(a).partial_cmp(&d(b)).unwrap_or(std::cmp::Ordering::Equal)
    })
}

/// можно ли дать файлу это имя: не пустое, не «.»/«..», без «/», такого файла ещё нет (кроме самого себя)
pub fn name_ok(new: &str, old: &str, existing: &[&str]) -> Result<(), &'static str> {
    if new.is_empty() || new.trim().is_empty() {
        return Err("имя пустое");
    }
    if new == "." || new == ".." || new.contains('/') || new.contains('\0') {
        return Err("в имени нельзя «/»");
    }
    if new != old && existing.contains(&new) {
        return Err("такое имя уже есть");
    }
    Ok(())
}

/// rename(2) без замены: если новое имя уже занято (в том числе скрытым файлом, которого нет в списке значков), это ошибка, не потеря файла
pub fn rename_noreplace(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput));
    let (a, b) = (c(from)?, c(to)?);
    // SAFETY: both pointers are live NUL-terminated strings for the whole call; renameat2 only reads them
    let r = unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) };
    if r == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    // файловая система без RENAME_NOREPLACE: запасной путь с проверкой имени
    if matches!(e.raw_os_error(), Some(libc::EINVAL) | Some(libc::ENOSYS)) {
        if std::fs::symlink_metadata(to).is_ok() {
            return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
        }
        return std::fs::rename(from, to);
    }
    Err(e)
}

/// читать ли папку стола заново: по требованию или когда её mtime сменился
pub fn rescan_needed<T: PartialEq>(force: bool, now: T, last: T) -> bool {
    force || now != last
}

/// первое свободное «New folder», «New folder 2»…
pub fn free_name(base: &str, existing: &[&str]) -> String {
    if !existing.contains(&base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base} {n}")).find(|n| !existing.iter().any(|e| e == n)).unwrap_or_default()
}

/// поверхность без дыр: что остаётся от `r` после вычитания прямоугольников `holes` (виджеты на столе остаются живыми)
pub fn subtract(r: R, holes: &[R]) -> Vec<R> {
    let mut out = vec![r];
    for h in holes {
        let mut next = vec![];
        for p in out {
            let (ix0, iy0, ix1, iy1) = (p.x.max(h.x), p.y.max(h.y), p.right().min(h.right()), p.bottom().min(h.bottom()));
            if ix0 >= ix1 || iy0 >= iy1 {
                next.push(p);
                continue;
            }
            for q in [R::new(p.x, p.y, p.w, iy0 - p.y), R::new(p.x, iy1, p.w, p.bottom() - iy1), R::new(p.x, iy0, ix0 - p.x, iy1 - iy0), R::new(ix1, iy0, p.right() - ix1, iy1 - iy0)] {
                if q.w > 0 && q.h > 0 {
                    next.push(q);
                }
            }
        }
        out = next;
    }
    out
}

fn state_path() -> PathBuf {
    crate::config::state_dir().join("desk-icons.json")
}

fn load_pos() -> BTreeMap<String, (i32, i32)> {
    let v: serde_json::Value = std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    v.get("pos").and_then(|p| p.as_object()).map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), (v.get(0)?.as_i64()? as i32, v.get(1)?.as_i64()? as i32)))).collect()).unwrap_or_default()
}

fn save_pos(pos: &BTreeMap<String, (i32, i32)>) {
    let o: serde_json::Map<String, serde_json::Value> = pos.iter().map(|(k, (c, r))| (k.clone(), serde_json::json!([c, r]))).collect();
    let _ = crate::config::write_state(&state_path(), &serde_json::json!({ "pos": o }).to_string(), "the desktop icon places");
}

/// положение каждого значка на поверхности: (индекс в entries, клетка). Общее для рисования, нажатий и клавиатуры
pub fn layout(st: &State, out: &str, w: i32, h: i32) -> Vec<(usize, (i32, i32))> {
    let holes = st.icons.holes.get(out).map(|v| v.as_slice()).unwrap_or(&[]);
    place(&st.icons.entries, &st.set.desk_icon_sort, &st.set.desk_icon_size, &st.icons.pos, holes, w, h)
}

/// чистая часть `layout`: место каждого значка при данных порядке, размере, своих местах и занятых виджетами прямоугольниках
pub fn place(entries: &[Entry], sort: &str, size: &str, pos: &BTreeMap<String, (i32, i32)>, holes: &[R], w: i32, h: i32) -> Vec<(usize, (i32, i32))> {
    let (cols, rows) = grid(w, h, size);
    let ord = order(entries, sort);
    let names: Vec<&str> = ord.iter().map(|i| entries[*i].name.as_str()).collect();
    let blocked = blocked_cells(size, holes, cols, rows);
    let sl = slots(&names, pos, cols, rows, sort == "manual", &blocked);
    ord.into_iter().zip(sl).filter_map(|(i, p)| p.map(|p| (i, p))).collect()
}

/// where the "nothing here" card stands: the first place of the grid (columns first, as the icons fill it) that no widget touches
pub fn empty_card(size: &str, holes: &[R], w: i32, h: i32) -> R {
    let (cols, rows) = grid(w, h, size);
    for c in 0..cols {
        for r in 0..rows {
            let cell = cell_rect(size, c, r);
            let card = R::new(cell.x, cell.y, 300, 120);
            if card.right() <= w && card.bottom() <= h && !holes.iter().any(|x| !x.inter(&card).empty()) {
                return card;
            }
        }
    }
    R::new(PAD, PAD, 300, 120)
}

pub fn draw(ui: &mut Ui, st: &State, out: &str, w: i32, h: i32) {
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let is = &st.icons;
    let size = st.set.desk_icon_size.as_str();
    let (icon, cw, ch) = metrics(size);
    ui.zone(R::new(0, 0, w, h), Act::DIcoBg, Cur::Default);
    let framed = neri_px::frames::app_icons("files");
    let lay = layout(st, out, w, h);
    let fxm = orbitkit::motion(st, "windows", neri_px::motion::Group::Panel);
    if is.entries.is_empty() {
        let holes = is.holes.get(out).map(|v| v.as_slice()).unwrap_or(&[]);
        let card = empty_card(size, holes, w, h);
        if is.missing {
            neri_px::states::empty_state(ui, card, "folder", "папки стола нет", "создать её в домашней папке?", Some(("создать папку", Act::DIcoMake)));
        } else {
            neri_px::states::empty_lines_i(ui, card, "folder", "на столе пусто", Some("положи файлы в папку Desktop"));
        }
    }
    for (i, (ei, (c, r))) in lay.iter().enumerate() {
        let e = &is.entries[*ei];
        let mut cell = cell_rect(size, *c, *r);
        // a widget came, went or moved: the icons glide to their new cells over the shared fast token
        // one follower per icon and monitor and axis: the whole 32-bit hash in the first slot, the axis in the second
        let hk = crate::listfx::key_of(&format!("{out}\u{1}{}", e.name)) as i32;
        let key = (hk, crate::listfx::ns::ICONS);
        let (gx, gy) = (crate::listfx::glide(key, cell.x as f32, &fxm, neri_px::motion::Group::Panel, &mut ui.anim), crate::listfx::glide((hk, crate::listfx::ns::ICONS + 1), cell.y as f32, &fxm, neri_px::motion::Group::Panel, &mut ui.anim));
        cell = R::new(gx.round() as i32, gy.round() as i32, cell.w, cell.h);
        let dragged = is.drag.as_ref().is_some_and(|d| d.0 == e.name);
        if dragged {
            // значок едет за указателем, на его месте остаётся пунктирная метка
            ring(ui, cell.inset(6), tk.radii.md, roles.accent.alpha(0.35));
            let d = is.drag.as_ref().unwrap();
            cell = R::new(cell.x + d.2 .0 - d.1 .0, cell.y + d.2 .1 - d.1 .1, cw, ch);
        }
        let sel = is.sel.as_deref() == Some(e.name.as_str());
        let hot = ui.hover(cell) && !dragged;
        let tile = cell.inset(4);
        let was = ui.cv.opacity;
        if dragged {
            ui.cv.opacity = was * 0.85;
        }
        if sel {
            round_fill(ui, tile, tk.radii.md, roles.accent.alpha(0.16));
            ring(ui, tile, tk.radii.md, roles.accent.alpha(0.5));
        } else if hot {
            round_fill(ui, tile, tk.radii.md, tk.surface_hover.alpha(0.55));
        }
        // значок: с плиткой под ним или без, как велит «рамки значков» для файлов
        let ir = R::new(cell.x + (cw - icon) / 2, cell.y + 10, icon, icon);
        if framed {
            let holder = ir.inset(-6);
            round_fill(ui, holder, tk.radii.md, roles.surface.alpha(0.55));
        }
        ui.app_icon(&e.icon, ir.x, ir.y, icon, 1.0);
        // название: до двух строк на тихой плашке, чтобы читалось на любых обоях
        let ty = ir.bottom() + if framed { 12 } else { 8 };
        if is.rename.as_ref().is_some_and(|(n, _)| *n == e.name) {
            let fw = (cw + 44).min(w - 2 * PAD);
            let fr = R::new((cell.x + (cw - fw) / 2).clamp(PAD / 2, (w - fw - PAD / 2).max(0)), ty - 2, fw, 24);
            round_fill(ui, fr, tk.radii.sm, roles.background.alpha(0.92));
            ring(ui, fr, tk.radii.sm, roles.accent);
            if let Some((_, f)) = &is.rename {
                ui.field_text(R::new(fr.x + 6, fr.y, fr.w - 12, fr.h), f, "", true, false, Some((roles.text_sub, roles.accent)));
            }
            ui.zone(fr, Act::Block, Cur::Text);
        } else {
            let tr = (ui.tr)(&e.label).to_string();
            let lines = ui.f.wrap(orbitkit::small(), &tr, cw - 14, 2);
            let lw = lines.iter().map(|l| ui.w(orbitkit::small(), l)).max().unwrap_or(0);
            let pill = R::new(cell.x + (cw - lw) / 2 - 6, ty, lw + 12, lines.len() as i32 * 16 + 4);
            round_fill(ui, pill, tk.radii.sm.min(10), if sel { roles.accent.alpha(0.92) } else { roles.background.alpha(0.55) });
            for (k, l) in lines.iter().enumerate() {
                ui.text_center(orbitkit::small(), R::new(cell.x, ty + 2 + k as i32 * 16, cw, 16), l, if sel { tk.on_accent } else { roles.text });
            }
        }
        ui.cv.opacity = was;
        ui.note(neri_px::a11y::Role::Button, &e.label, "", cell, false, sel, true, 0.0);
        ui.zone(cell, Act::DIco(i), if dragged { Cur::Grab } else { Cur::Pointer });
    }
}

impl App {
    fn dico_on(&self) -> bool {
        self.st.niri.desk_any() && self.st.set.desk_icons && !self.st.locked
    }

    /// поверхности значков: по одной на монитор со столом «стол», пока настройка включена
    pub fn sync_dicons(&mut self) {
        let on = self.dico_on();
        let outs = self.output_names();
        for id in self.find(&SKind::DeskIcons) {
            let keep = on && self.surfs.get(&id).is_some_and(|s| outs.contains(&s.output) && self.out_is_desk(&s.output));
            if !keep {
                self.destroy(id);
            }
        }
        if !on {
            self.st.icons.rename = None;
            return;
        }
        for out in outs {
            if self.find_on(&SKind::DeskIcons, &out).is_none() && self.out_is_desk(&out) {
                self.mk(SKind::DeskIcons, &out, Layer::Bottom, "neri-desk-icons", Anchor::all(), (0, 0), (0, 0, 0, 0), 0, KeyboardInteractivity::None);
            }
        }
        // not forced: this runs on every window event, and a folder whose mtime did not change is not read (nor the icons redrawn) again
        self.dico_rescan(false);
    }

    /// читает папку, если её mtime поменялся (или `force`); значки только на первом мониторе с поверхностью читаются один раз
    pub fn dico_rescan(&mut self, force: bool) {
        if self.find(&SKind::DeskIcons).is_empty() {
            return;
        }
        let dir = desktop_dir(&home());
        let stamp = std::fs::metadata(&dir).ok().and_then(|m| m.modified().ok());
        if !rescan_needed(force, stamp, self.st.icons.stamp) {
            return;
        }
        let first = self.st.icons.stamp.is_none() && self.st.icons.entries.is_empty();
        self.st.icons.stamp = stamp;
        self.st.icons.missing = stamp.is_none();
        self.st.icons.entries = if stamp.is_some() { scan(&dir) } else { vec![] };
        if self.st.set.desk_icons_trash {
            self.st.icons.entries.push(trash_entry(trash_full()));
        }
        if first {
            self.st.icons.pos = load_pos();
        }
        if let Some(sel) = self.st.icons.sel.clone() {
            if !self.st.icons.entries.iter().any(|e| e.name == sel) {
                self.st.icons.sel = None;
            }
        }
        self.dirty(&SKind::DeskIcons);
    }

    /// куда поверхность принимает указатель: всё, кроме виджетов стола (они живые)
    pub fn dico_input(&mut self) {
        self.dico_kb();
        for id in self.find(&SKind::DeskIcons) {
            let Some((out, w, h)) = self.surfs.get(&id).map(|s| (s.output.clone(), s.w, s.h)) else { continue };
            let holes: Vec<R> = self.surfs.values().filter(|s| matches!(s.kind, SKind::Widget(_)) && s.output == out).map(|s| R::new(s.margin.0, s.margin.1, s.w, s.h)).collect();
            let rs = subtract(R::new(0, 0, w, h), &holes);
            if let Some(s) = self.surfs.get_mut(&id) {
                s.input = Some(rs);
            }
            // сетка значков обтекает виджеты: прямоугольники виджета сохраняем, и значки переложатся, если они сдвинулись
            if self.st.icons.holes.get(&out) != Some(&holes) {
                self.st.icons.holes.insert(out, holes);
                self.dirty(&SKind::DeskIcons);
            }
        }
    }

    /// the keyboard belongs to the icons only while one is selected or being renamed (a surface that always holds it would take it from the
    /// window in front); a window that gets the focus takes the selection away
    pub fn dico_kb(&mut self) {
        let want = self.st.icons.sel.is_some() || self.st.icons.rename.is_some();
        if want == self.st.icons.kb {
            return;
        }
        self.st.icons.kb = want;
        let mode = if want { KeyboardInteractivity::OnDemand } else { KeyboardInteractivity::None };
        for id in self.find(&SKind::DeskIcons) {
            if let Some(s) = self.surfs.get_mut(&id) {
                s.layer.set_keyboard_interactivity(mode);
                s.layer.commit();
            }
        }
    }

    /// сменили порядок, размер или включили: клетки считаются заново
    pub fn dico_changed(&mut self) {
        self.sync_dicons();
        self.dirty(&SKind::DeskIcons);
    }

    /// the monitor the pointer works on: clicks, drags and keys read the layout of this one
    pub fn dico_active(&mut self, sid: u32) {
        if let Some(o) = self.surfs.get(&sid).map(|s| s.output.clone()) {
            self.st.icons.act = o;
        }
    }

    /// the icon surface of the active monitor (the first one when none was touched yet)
    fn dico_surf(&self) -> Option<(u32, i32, i32, String)> {
        let ids = self.find(&SKind::DeskIcons);
        let id = ids.iter().find(|id| self.surfs.get(id).is_some_and(|s| s.output == self.st.icons.act)).or(ids.first())?;
        self.surfs.get(id).map(|s| (*id, s.w, s.h, s.output.clone()))
    }

    /// i-й значок на поверхности: (индекс в entries, клетка)
    fn dico_at(&self, i: usize) -> Option<(usize, (i32, i32))> {
        let (_, w, h, out) = self.dico_surf()?;
        layout(&self.st, &out, w, h).get(i).copied()
    }

    pub fn dico_click(&mut self, i: usize, button: u32, double: bool, x: i32, y: i32) {
        let Some((ei, _)) = self.dico_at(i) else { return };
        let e = self.st.icons.entries[ei].clone();
        if self.st.icons.rename.as_ref().is_some_and(|(n, _)| *n != e.name) {
            self.st.icons.rename = None;
        }
        self.st.icons.sel = Some(e.name.clone());
        const RMB: u32 = 0x111;
        if button == RMB {
            self.dico_menu(Some(&e), x, y);
        } else if double {
            self.dico_open(&e);
        }
        self.dirty(&SKind::DeskIcons);
    }

    pub fn dico_bg_click(&mut self, button: u32, x: i32, y: i32) {
        self.st.icons.sel = None;
        self.st.icons.rename = None;
        if button == 0x111 {
            self.dico_menu(None, x, y);
        }
        self.dirty(&SKind::DeskIcons);
    }

    fn dico_open(&mut self, e: &Entry) {
        match e.kind {
            Kind::Dir => App::open_dir(e.path.to_string_lossy().to_string()),
            Kind::App => App::spawn(&["gio".into(), "launch".into(), e.path.to_string_lossy().to_string()]),
            Kind::File => App::spawn(&["xdg-open".into(), e.path.to_string_lossy().to_string()]),
            Kind::Trash => App::spawn(&["gio".into(), "open".into(), "trash:///".into()]),
        }
    }

    fn dico_menu(&mut self, e: Option<&Entry>, x: i32, y: i32) {
        use crate::menu::{MAct, MItem, MenuState};
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        let mut items = vec![];
        let title;
        if let Some(e) = e.filter(|e| e.kind == Kind::Trash) {
            title = e.label.clone();
            items.push(MItem::new("открыть", "right", MAct::Icon("open", e.name.clone())));
            items.push(MItem::sep());
            items.push(MItem::new("очистить корзину", "trash", MAct::Icon("emptytrash", e.name.clone())).danger());
        } else if let Some(e) = e {
            title = e.label.clone();
            items.push(MItem::new("открыть", "right", MAct::Icon("open", e.name.clone())));
            items.push(MItem::new("переименовать", "edit", MAct::Icon("rename", e.name.clone())));
            items.push(MItem::sep());
            items.push(MItem::new("в корзину", "trash", MAct::Icon("trash", e.name.clone())).danger());
        } else {
            title = crate::tf!("рабочий стол", "desktop", "área de trabalho");
            items.push(MItem::new("новая папка", "plus", MAct::Icon("newdir", String::new())));
            let by = &self.st.set.desk_icon_sort;
            let sorts: Vec<MItem> = SORTS.iter().map(|(k, n)| MItem::new(n, "list", MAct::Icon(leak(format!("sort:{k}")), String::new())).check(by == k)).collect();
            items.push(MItem::sub("порядок", "list", sorts));
            let sz = &self.st.set.desk_icon_size;
            let sizes: Vec<MItem> = SIZES.iter().map(|(k, n)| MItem::new(n, "grid", MAct::Icon(leak(format!("size:{k}")), String::new())).check(sz == k)).collect();
            items.push(MItem::sub("размер значков", "grid", sizes));
            items.push(MItem::sep());
            items.push(MItem::new("открыть папку стола", "folder", MAct::Icon("folder", String::new())));
        }
        let out = self.focus_out();
        self.close_popup();
        self.open_menu(MenuState::new(&out, x, y, &title, items));
    }

    /// пункт меню значка
    pub fn dico_op(&mut self, op: &str, name: &str) {
        let dir = desktop_dir(&home());
        let entry = self.st.icons.entries.iter().find(|e| e.name == name).cloned();
        match op {
            "open" => {
                if let Some(e) = entry {
                    self.dico_open(&e);
                }
            }
            "rename" if name == TRASH_NAME => {}
            "emptytrash" => {
                App::spawn(&["gio".into(), "trash".into(), "--empty".into()]);
                self.dico_later();
            }
            "rename" => self.dico_rename_start(name),
            "trash" => {
                if let Some(e) = entry.filter(|e| e.kind != Kind::Trash) {
                    App::spawn(&["gio".into(), "trash".into(), e.path.to_string_lossy().to_string()]);
                    self.st.icons.sel = None;
                    self.dico_later();
                }
            }
            "newdir" => self.dico_new_dir(&dir),
            "folder" => App::open_dir(dir.to_string_lossy().to_string()),
            o if o.starts_with("sort:") => {
                self.st.set.desk_icon_sort = o["sort:".len()..].to_string();
                self.settings_changed();
                self.dico_changed();
            }
            o if o.starts_with("size:") => {
                self.st.set.desk_icon_size = o["size:".len()..].to_string();
                self.settings_changed();
                self.dico_changed();
            }
            _ => {}
        }
    }

    /// файловая операция идёт в другом процессе: через секунду читаем папку заново
    fn dico_later(&mut self) {
        use calloop::timer::{TimeoutAction, Timer};
        let _ = self.handle.insert_source(Timer::from_duration(std::time::Duration::from_millis(900)), |_, _, app: &mut App| {
            app.dico_rescan(true);
            TimeoutAction::Drop
        });
    }

    /// «создать папку стола» (кнопка пустого состояния): только по просьбе человека
    pub fn dico_make_dir(&mut self) {
        let dir = desktop_dir(&home());
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.toast_alert(&crate::tf!("папку стола не создать", "could not create the desktop folder", "não foi possível criar a pasta"), &e.to_string());
            return;
        }
        self.dico_rescan(true);
    }

    fn dico_new_dir(&mut self, dir: &Path) {
        let names: Vec<String> = self.st.icons.entries.iter().map(|e| e.name.clone()).collect();
        let ex: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let base = crate::tf!("Новая папка", "New folder", "Nova pasta");
        let n = free_name(&base, &ex);
        match std::fs::create_dir(dir.join(&n)) {
            Ok(()) => {
                self.dico_rescan(true);
                self.dico_rename_start(&n);
            }
            Err(e) => self.toast_alert(&crate::tf!("папку не создать", "could not create the folder", "não foi possível criar a pasta"), &e.to_string()),
        }
    }

    pub fn dico_rename_start(&mut self, name: &str) {
        if name == TRASH_NAME {
            return;
        }
        let Some(e) = self.st.icons.entries.iter().find(|e| e.name == name) else { return };
        let mut f = Field::default();
        f.set(&e.name);
        f.all = true;
        // имя без расширения выделяется целиком: набранное заменит его, расширение останется (как в файловых менеджерах)
        self.st.icons.sel = Some(e.name.clone());
        self.st.icons.rename = Some((e.name.clone(), f));
        self.dirty(&SKind::DeskIcons);
    }

    fn dico_rename_commit(&mut self) {
        let Some((old, f)) = self.st.icons.rename.take() else { return };
        let new = f.text.trim().to_string();
        if new == old {
            self.dirty(&SKind::DeskIcons);
            return;
        }
        let names: Vec<String> = self.st.icons.entries.iter().map(|e| e.name.clone()).collect();
        let ex: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        if let Err(why) = name_ok(&new, &old, &ex) {
            self.toast_alert(&crate::tf!("так не переименовать", "cannot rename like that", "não é possível renomear assim"), crate::i18n::tr(why));
            self.st.icons.rename = Some((old, f));
            self.dirty(&SKind::DeskIcons);
            return;
        }
        let dir = desktop_dir(&home());
        // rename_noreplace не перезаписывает чужое: скрытый файл или тот, что появился после проверки, даёт ошибку, не потерю
        if let Err(e) = rename_noreplace(&dir.join(&old), &dir.join(&new)) {
            self.toast_alert(&crate::tf!("не переименовалось", "could not rename", "não foi renomeado"), &e.to_string());
        } else if let Some(p) = self.st.icons.pos.remove(&old) {
            self.st.icons.pos.insert(new.clone(), p);
            save_pos(&self.st.icons.pos);
        }
        self.st.icons.sel = Some(new);
        self.dico_rescan(true);
    }

    /// указатель тащит значок `i`: от нажатия в (x0, y0) до (x, y)
    pub fn dico_drag(&mut self, i: usize, from: (i32, i32), to: (i32, i32)) {
        let Some((ei, _)) = self.dico_at(i) else { return };
        let name = self.st.icons.entries[ei].name.clone();
        self.st.icons.sel = Some(name.clone());
        self.st.icons.drag = Some((name, from, to));
        self.dirty(&SKind::DeskIcons);
    }

    /// отпустили: значок встаёт в ближайшую свободную клетку, порядок становится «свой»
    pub fn dico_drop(&mut self) {
        let Some((name, from, to)) = self.st.icons.drag.take() else { return };
        let Some((_, w, h, out)) = self.dico_surf() else { return };
        let size = self.st.set.desk_icon_size.clone();
        let (cols, rows) = grid(w, h, &size);
        let (_, cw, ch) = metrics(&size);
        let lay = layout(&self.st, &out, w, h);
        let holes = self.st.icons.holes.get(&out).cloned().unwrap_or_default();
        let Some(cur) = lay.iter().find(|(ei, _)| self.st.icons.entries[*ei].name == name).map(|l| l.1) else { return };
        // где окажется центр значка, в клетках
        let at = (cur.0 as f32 + (to.0 - from.0) as f32 / cw as f32, cur.1 as f32 + (to.1 - from.1) as f32 / ch as f32);
        // занятое другими значками и виджетами: брошенный на виджет значок ложится в ближайшую свободную клетку, не под него
        let mut taken: Vec<(i32, i32)> = lay.iter().filter(|(ei, _)| self.st.icons.entries[*ei].name != name).map(|l| l.1).collect();
        taken.extend(blocked_cells(&size, &holes, cols, rows));
        if let Some(slot) = nearest_free(at, &taken, cols, rows) {
            if slot != cur || self.st.set.desk_icon_sort != "manual" {
                // чтобы остальные не прыгнули, записываем все нынешние места, а потом место этого
                let all: Vec<(String, (i32, i32))> = lay.iter().map(|(ei, p)| (self.st.icons.entries[*ei].name.clone(), *p)).collect();
                for (n, p) in all {
                    self.st.icons.pos.insert(n, p);
                }
                self.st.icons.pos.insert(name, slot);
                save_pos(&self.st.icons.pos);
                if self.st.set.desk_icon_sort != "manual" {
                    self.st.set.desk_icon_sort = "manual".into();
                    self.settings_changed();
                }
            }
        }
        self.dirty(&SKind::DeskIcons);
    }

    /// клавиши на значках: стрелки ходят, Enter открывает, F2 переименовывает, Delete — в корзину, Esc снимает выбор
    pub fn dico_key(&mut self, e: &KeyEvent) {
        if self.st.icons.rename.is_some() {
            match e.keysym {
                Keysym::Escape => self.st.icons.rename = None,
                Keysym::Return | Keysym::KP_Enter => self.dico_rename_commit(),
                _ => {
                    let mods = self.mods;
                    if let Some((_, f)) = self.st.icons.rename.as_mut() {
                        App::edit_field(f, e, &mods);
                    }
                }
            }
            self.dirty(&SKind::DeskIcons);
            return;
        }
        self.dico_sym(e.keysym);
    }

    pub fn dico_sym(&mut self, sym: Keysym) {
        let Some((_, w, h, out)) = self.dico_surf() else { return };
        let lay = layout(&self.st, &out, w, h);
        let cur = self.st.icons.sel.as_ref().and_then(|n| lay.iter().position(|(ei, _)| self.st.icons.entries[*ei].name == *n));
        let go = |d: (i32, i32)| -> Option<usize> {
            let c = cur?;
            let p = lay[c].1;
            // ближайший значок в этой стороне: по направлению и по ряду
            lay.iter().enumerate().filter(|(_, (_, q))| (q.0 - p.0) * d.0 + (q.1 - p.1) * d.1 > 0).min_by_key(|(_, (_, q))| {
                let along = ((q.0 - p.0) * d.0 + (q.1 - p.1) * d.1).abs();
                let across = ((q.0 - p.0) * d.1 + (q.1 - p.1) * d.0).abs();
                along + 4 * across
            }).map(|(i, _)| i)
        };
        let pick = match sym {
            Keysym::Right => go((1, 0)),
            Keysym::Left => go((-1, 0)),
            Keysym::Down => go((0, 1)),
            Keysym::Up => go((0, -1)),
            Keysym::Home => (!lay.is_empty()).then_some(0),
            _ => None,
        };
        if let Some(i) = pick.or_else(|| (cur.is_none() && matches!(sym, Keysym::Right | Keysym::Left | Keysym::Down | Keysym::Up) && !lay.is_empty()).then_some(0)) {
            self.st.icons.sel = Some(self.st.icons.entries[lay[i].0].name.clone());
        }
        let sel = self.st.icons.sel.clone();
        match sym {
            Keysym::Escape => self.st.icons.sel = None,
            Keysym::Return | Keysym::KP_Enter => {
                if let Some(e) = sel.and_then(|n| self.st.icons.entries.iter().find(|e| e.name == n).cloned()) {
                    self.dico_open(&e);
                }
            }
            Keysym::F2 => {
                if let Some(n) = sel {
                    self.dico_rename_start(&n);
                }
            }
            Keysym::Delete => {
                if let Some(n) = sel {
                    self.dico_op("trash", &n);
                }
            }
            _ => {}
        }
        self.dirty(&SKind::DeskIcons);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(name: &str, kind: Kind, ext: &str, mtime: u64) -> Entry {
        Entry { name: name.into(), label: name.into(), path: PathBuf::from(name), kind, icon: String::new(), mtime, ext: ext.into() }
    }

    #[test]
    fn the_orders_put_folders_first_and_sort_the_way_they_say() {
        let v = vec![e("b.txt", Kind::File, "txt", 5), e("Zeta", Kind::Dir, "", 1), e("a.png", Kind::File, "png", 9), e("alpha", Kind::Dir, "", 3)];
        let names = |o: &[usize]| o.iter().map(|i| v[*i].name.as_str()).collect::<Vec<_>>();
        assert_eq!(names(&order(&v, "name")), ["alpha", "Zeta", "a.png", "b.txt"], "folders first, then by name without case");
        assert_eq!(names(&order(&v, "type")), ["alpha", "Zeta", "a.png", "b.txt"], "folders first, then by extension");
        assert_eq!(names(&order(&v, "date")), ["a.png", "b.txt", "alpha", "Zeta"], "newest first");
    }

    #[test]
    fn the_empty_card_keeps_clear_of_widgets() {
        let holes = [R::new(72, 50, 380, 214), R::new(72, 346, 216, 136)];
        let c = empty_card("medium", &holes, 1920, 1080);
        assert!(holes.iter().all(|h| h.inter(&c).empty()), "{c:?}");
        assert_eq!(empty_card("medium", &[], 1920, 1080), R::new(PAD, PAD, 300, 120), "no widget: the usual corner");
    }

    #[test]
    fn the_trash_icon_is_last_in_every_order() {
        let mut v = vec![e("a", Kind::File, "txt", 1), trash_entry(false), e("z", Kind::Dir, "", 2)];
        for sort in ["name", "type", "date"] {
            let o = order(&v, sort);
            assert_eq!(v[*o.last().unwrap()].kind, Kind::Trash, "{sort}");
        }
        v.pop();
        assert_eq!(order(&v, "name").len(), 2);
    }

    #[test]
    fn the_grid_fills_columns_top_down_and_keeps_manual_places() {
        let names = ["a", "b", "c", "d", "e"];
        let none = BTreeMap::new();
        let s = slots(&names, &none, 3, 2, false, &[]);
        assert_eq!(s, [Some((0, 0)), Some((0, 1)), Some((1, 0)), Some((1, 1)), Some((2, 0))], "down the first column, then the next");
        let mut m = BTreeMap::new();
        m.insert("c".to_string(), (0, 0));
        m.insert("d".to_string(), (9, 9));
        let s = slots(&names, &m, 3, 2, true, &[]);
        assert_eq!(s[2], Some((0, 0)), "c keeps its place");
        assert_eq!(s[0], Some((0, 1)), "the others take the first free cells in order");
        assert!(s.iter().filter(|p| p.is_some()).collect::<std::collections::HashSet<_>>().len() == 5, "no two icons share a cell");
        let s = slots(&names, &m, 3, 2, false, &[]);
        assert_eq!(s[2], Some((1, 0)), "manual places are ignored in the automatic orders");
        assert_eq!(slots(&names, &none, 1, 2, false, &[]).iter().filter(|p| p.is_none()).count(), 3, "a small screen shows what fits");
    }

    fn many(n: usize) -> Vec<Entry> {
        (0..n).map(|i| e(&format!("f{i:02}"), if i % 5 == 0 { Kind::Dir } else { Kind::File }, "txt", i as u64)).collect()
    }

    /// маленькая «случайность» без зависимостей: одно и то же при каждом запуске
    fn lcg(seed: &mut u64) -> i32 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*seed >> 33) as i32
    }

    #[test]
    fn icons_never_overlap_widgets_or_each_other_for_random_sets() {
        let mut seed = 7;
        for round in 0..200 {
            let (w, h) = (600 + lcg(&mut seed) % 1400, 400 + lcg(&mut seed) % 700);
            let size = ["small", "medium", "large"][round % 3];
            let holes: Vec<R> = (0..lcg(&mut seed) % 5).map(|_| R::new(lcg(&mut seed) % w, lcg(&mut seed) % h, 60 + lcg(&mut seed) % 400, 40 + lcg(&mut seed) % 300)).collect();
            let v = many((lcg(&mut seed) % 40) as usize);
            let got = place(&v, "name", size, &BTreeMap::new(), &holes, w, h);
            let rects: Vec<R> = got.iter().map(|(_, (c, r))| cell_rect(size, *c, *r)).collect();
            for (i, a) in rects.iter().enumerate() {
                for hole in &holes {
                    let x = a.inter(hole);
                    assert!(x.w == 0 || x.h == 0, "round {round}: icon {i} under a widget");
                }
                for b in rects.iter().skip(i + 1) {
                    let x = a.inter(b);
                    assert!(x.w == 0 || x.h == 0, "round {round}: two icons share a cell");
                }
            }
            // порядок устойчив: идёт по сетке сверху вниз, слева направо, как в списке
            let order_ix = order(&v, "name");
            let placed: Vec<usize> = got.iter().map(|g| g.0).collect();
            assert_eq!(placed, order_ix[..placed.len()], "round {round}: the icons keep their order");
            // а столько, сколько влезает, показано: нехватка клеток только когда сетка правда полна
            let (cols, rows) = grid(w, h, size);
            let free = cols * rows - blocked_cells(size, &holes, cols, rows).len() as i32;
            assert_eq!(placed.len() as i32, (v.len() as i32).min(free), "round {round}: everything that fits is shown");
        }
    }

    #[test]
    fn each_monitor_flows_around_its_own_widgets() {
        let v = many(12);
        let none = BTreeMap::new();
        let a = place(&v, "name", "medium", &none, &[R::new(0, 0, 400, 300)], 1280, 720);
        let b = place(&v, "name", "medium", &none, &[], 1920, 1080);
        assert_ne!(a.iter().map(|x| x.1).collect::<Vec<_>>(), b.iter().map(|x| x.1).collect::<Vec<_>>());
        assert_eq!(b[0].1, (0, 0), "the monitor without widgets starts in the corner");
        assert!(a[0].1 .0 >= 4 || a[0].1 .1 >= 3, "the monitor with a widget in the corner starts after it");
        // a widget removed: the icons are back where an empty desktop puts them
        assert_eq!(place(&v, "name", "medium", &none, &[], 1280, 720)[0].1, (0, 0));
    }

    #[test]
    fn a_manual_place_under_a_widget_is_ignored_until_the_widget_leaves() {
        let v = vec![e("a", Kind::File, "", 1), e("b", Kind::File, "", 2)];
        let mut pos = BTreeMap::new();
        pos.insert("b".to_string(), (0, 0));
        let hole = R::new(0, 0, 90, 100);
        let under = place(&v, "manual", "medium", &pos, &[hole], 1000, 600);
        assert!(under.iter().all(|(_, p)| *p != (0, 0)), "nobody sits under the widget");
        let free = place(&v, "manual", "medium", &pos, &[], 1000, 600);
        assert_eq!(free.iter().find(|(i, _)| *i == 1).unwrap().1, (0, 0), "and b is back in its own cell once it is free");
    }

    #[test]
    fn a_dropped_icon_takes_the_nearest_free_cell() {
        assert_eq!(nearest_free((1.4, 0.2), &[(0, 0)], 3, 2), Some((1, 0)));
        let n = nearest_free((1.0, 0.0), &[(1, 0)], 3, 2).unwrap();
        assert_ne!(n, (1, 0), "the taken cell is never chosen");
        assert_eq!(nearest_free((0.0, 0.0), &[(0, 0), (0, 1)], 1, 2), None, "a full grid has no free cell");
    }

    #[test]
    fn an_unchanged_folder_is_not_read_again_unless_forced() {
        assert!(!rescan_needed(false, Some(5), Some(5)));
        assert!(rescan_needed(false, Some(6), Some(5)));
        assert!(rescan_needed(true, Some(5), Some(5)));
    }

    #[test]
    fn a_rename_never_overwrites_an_existing_file() {
        let dir = std::env::temp_dir().join(format!("neri-rn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); // ignore-ok: test cleanup of a temp dir
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "mine").unwrap();
        std::fs::write(dir.join(".hidden"), "theirs").unwrap();
        assert!(rename_noreplace(&dir.join("a.txt"), &dir.join(".hidden")).is_err());
        assert_eq!(std::fs::read_to_string(dir.join(".hidden")).unwrap(), "theirs");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "mine");
        rename_noreplace(&dir.join("a.txt"), &dir.join("b.txt")).unwrap();
        assert!(dir.join("b.txt").exists());
        let _ = std::fs::remove_dir_all(&dir); // ignore-ok: test cleanup of a temp dir
    }

    #[test]
    fn names_are_checked_before_a_rename() {
        assert!(name_ok("report.pdf", "old.pdf", &["old.pdf"]).is_ok());
        assert!(name_ok("old.pdf", "old.pdf", &["old.pdf"]).is_ok(), "the same name is no change");
        assert!(name_ok("", "x", &[]).is_err() && name_ok("   ", "x", &[]).is_err(), "empty");
        assert!(name_ok(".", "x", &[]).is_err() && name_ok("..", "x", &[]).is_err(), "dots");
        assert!(name_ok("a/b", "x", &[]).is_err(), "no slash: no walk out of the folder");
        assert!(name_ok("taken", "x", &["taken", "x"]).is_err(), "an existing file is never overwritten");
        assert_eq!(free_name("New folder", &[]), "New folder");
        assert_eq!(free_name("New folder", &["New folder", "New folder 2"]), "New folder 3");
    }

    #[test]
    fn the_input_region_leaves_holes_for_widgets() {
        let full = R::new(0, 0, 100, 60);
        let parts = subtract(full, &[R::new(10, 10, 30, 20)]);
        let area: i32 = parts.iter().map(|p| p.w * p.h).sum();
        assert_eq!(area, 100 * 60 - 30 * 20, "everything but the hole");
        assert!(parts.iter().all(|p| p.x >= 0 && p.y >= 0 && p.right() <= 100 && p.bottom() <= 60));
        assert_eq!(subtract(full, &[R::new(-5, -5, 500, 500)]).len(), 0, "a hole over everything leaves nothing");
        assert_eq!(subtract(full, &[R::new(200, 200, 5, 5)]), vec![full], "a hole outside changes nothing");
        let two = subtract(full, &[R::new(0, 0, 50, 60), R::new(50, 0, 50, 60)]);
        assert!(two.is_empty());
    }

    #[test]
    fn a_scan_skips_hidden_files_and_reads_desktop_entries() {
        let dir = std::env::temp_dir().join(format!("neri-dico-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir); // ignore-ok: test cleanup of a temp dir
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        std::fs::write(dir.join(".hidden"), "x").unwrap();
        std::fs::write(dir.join("note.txt"), "x").unwrap();
        std::fs::write(dir.join("app.desktop"), "[Desktop Entry]\nType=Application\nName=My App\nIcon=kitty\nExec=true\n").unwrap();
        std::os::unix::fs::symlink("/etc", dir.join("link")).unwrap();
        let v = scan(&dir);
        let by = |n: &str| v.iter().find(|e| e.name == n).cloned();
        assert!(by(".hidden").is_none(), "dot files stay hidden");
        assert_eq!(by("Sub").unwrap().kind, Kind::Dir);
        let a = by("app.desktop").unwrap();
        assert_eq!((a.kind, a.label.as_str(), a.icon.as_str()), (Kind::App, "My App", "kitty"));
        assert_eq!(by("link").unwrap().kind, Kind::File, "a link to a folder is not followed: it is a plain entry");
        assert_eq!(by("note.txt").unwrap().icon, "text-x-generic");
        let _ = std::fs::remove_dir_all(&dir); // ignore-ok: test cleanup of a temp dir
    }

    #[test]
    fn the_desktop_folder_follows_user_dirs() {
        let h = Path::new("/home/x");
        assert_eq!(desktop_dir_in(h, None), PathBuf::from("/home/x/Desktop"));
        assert_eq!(desktop_dir_in(h, Some("XDG_DESKTOP_DIR=\"$HOME/Рабочий стол\"\n")), PathBuf::from("/home/x/Рабочий стол"));
        assert_eq!(desktop_dir_in(h, Some("XDG_DESKTOP_DIR=\"relative\"\n")), PathBuf::from("/home/x/Desktop"), "a relative path is not trusted");
        assert_eq!(desktop_dir_in(h, Some("XDG_DOCUMENTS_DIR=\"$HOME/Docs\"\n")), PathBuf::from("/home/x/Desktop"));
    }
}
