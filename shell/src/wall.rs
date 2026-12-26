// Обои: своя картинка или пиксельные из палитры (neri-shell recolor пишет wallpaper.png). Своя
// готовится в нити — декод, обрезка или вписывание под экран, клетки, окраска в палитру,
// затемнение — и приходит в Msg::Wall уже готовой: экран рисует её без пересчёта. Тот же
// результат идёт и экрану входа (login.rs → /var/lib/neri-greet/look/wall.png). Здесь же вкладка «обои».

use crate::app::{App, Msg, SKind, State};
use crate::config::{self, Settings};
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, Img, C, R};
use crate::settings::{opt_btn, title};
use crate::theme::Theme;
use crate::ui::{Act, Tone, Ui};
use image::RgbaImage;
use std::path::{Path, PathBuf};

pub const FITS: &[(&str, &str)] = &[("fill", "заполнить"), ("fit", "вписать")];
pub const TONES: &[(&str, &str)] = &[("", "как есть"), ("tint", "оттенок акцента"), ("palette", "тона палитры")];
const BAYER4: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// размер клетки в пикселях экрана для wallPixel 1..8
pub fn cell(p: i32) -> u32 {
    [1, 2, 3, 4, 6, 8, 12, 16][(p.clamp(1, 8) - 1) as usize]
}

/// картинки, которые шелл декодирует сам: обои, выбор обоев, кадры skwd-wall
pub const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp"];

pub fn decodable(p: &Path) -> bool {
    p.extension().is_some_and(|e| IMAGES.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
}

/// форматы, которые шелл не читает, но по которым видно «это картинка»: их считает выбор обоев, чтобы сказать, сколько пропущено
pub const OTHER_IMAGES: &[&str] = &["gif", "bmp", "tif", "tiff", "avif", "heic", "heif", "jxl", "svg", "ico"];

/// K-11 (W-1): годится ли файл в обои. Проверка до того, как путь попадёт в настройки: пустой, подделанный (текст под именем .png),
/// удалённый или в формате, который шелл не читает, не становятся обоями (раньше стол чернел без единого слова).
/// Ответ — размер картинки или причина, как её сказать человеку
pub fn probe(p: &Path) -> Result<(u32, u32), String> {
    let shown = p.display();
    let meta = std::fs::metadata(p).map_err(|e| crate::tf!("файл недоступен: {} ({})", "the file cannot be reached: {} ({})", "o arquivo não pode ser acessado: {} ({})", e, shown))?;
    if !meta.is_file() {
        return Err(crate::tf!("это не файл: {}", "this is not a file: {}", "isto não é um arquivo: {}", shown));
    }
    if meta.len() == 0 {
        return Err(crate::tf!("файл пустой: {}", "the file is empty: {}", "o arquivo está vazio: {}", shown));
    }
    if !decodable(p) {
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        return Err(crate::tf!("формат .{} не поддерживается (png, jpg, webp): {}", "the .{} format is not supported (png, jpg, webp): {}", "o formato .{} não é suportado (png, jpg, webp): {}", ext, shown));
    }
    let (w, h) = image::ImageReader::open(p)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())
        .and_then(|r| r.into_dimensions().map_err(|e| e.to_string()))
        .map_err(|e| crate::tf!("не читается как картинка: {} ({})", "it cannot be read as a picture: {} ({})", "não pode ser lido como imagem: {} ({})", shown, e))?;
    size_ok(w, h).map_err(|m| format!("{m}: {shown}"))?;
    Ok((w, h))
}

/// PW-1: opens a picture by what is inside the file, not by its name. A PNG saved as `.jpg` (common with browsers) used to pass the check
/// and then fail to decode, leaving no wallpaper and no message. One loader for the shell, the picker and the `wall-palette` tool
pub fn open_any(p: &Path) -> image::ImageResult<image::DynamicImage> {
    image::ImageReader::open(p)?.with_guessed_format()?.decode()
}

/// K-11 (W-3): the biggest wallpaper picture: 80 megapixels (8K is 33; a 16K panorama is 133) and 32768 px on a side. The decoder needs
/// 4 bytes a pixel, so a bigger one would take hundreds of megabytes of the shell's memory or fail halfway; saying so up front is kinder
pub const MAX_WALL_MPIX: u64 = 80;
pub const MAX_WALL_SIDE: u32 = 32768;

pub fn size_ok(w: u32, h: u32) -> Result<(), String> {
    if w.max(h) > MAX_WALL_SIDE || (w as u64) * (h as u64) > MAX_WALL_MPIX * 1_000_000 {
        let mp = (w as u64) * (h as u64) / 1_000_000;
        return Err(crate::tf!("картинка слишком большая: {}×{} ({} Мпикс; предел {} Мпикс): уменьшите её", "the picture is too big: {}×{} ({} megapixels; the limit is {}): shrink it first", "a imagem é grande demais: {}×{} ({} megapixels; o limite é {}): reduza-a primeiro", w, h, mp, MAX_WALL_MPIX));
    }
    Ok(())
}

/// K-11 (W-2): the EXIF orientation of a picture (phones write photos sideways and a tag says how to turn them); no tag or no support: none
pub fn orientation_of(p: &Path) -> image::metadata::Orientation {
    use image::ImageDecoder;
    image::ImageReader::open(p)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.into_decoder().ok())
        .and_then(|mut d| d.orientation().ok())
        .unwrap_or(image::metadata::Orientation::NoTransforms)
}

/// the picture turned the way the camera meant it
pub fn upright(mut img: image::DynamicImage, o: image::metadata::Orientation) -> image::DynamicImage {
    img.apply_orientation(o);
    img
}

/// does the turn swap width and height (a photo taken on its side)?
fn swaps_axes(o: image::metadata::Orientation) -> bool {
    use image::metadata::Orientation::*;
    matches!(o, Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH)
}

/// «как обложка»: наибольший кусок из середины картинки sw×sh с пропорциями tw×th — x, y, ширина, высота
pub fn cover_rect(sw: u32, sh: u32, tw: u32, th: u32) -> (u32, u32, u32, u32) {
    let (cw, ch) = if sw as u64 * th as u64 > sh as u64 * tw as u64 { ((sh as u64 * tw as u64 / th as u64) as u32, sh) } else { (sw, (sw as u64 * th as u64 / tw as u64) as u32) };
    let (cw, ch) = (cw.clamp(1, sw.max(1)), ch.clamp(1, sh.max(1)));
    ((sw - cw.min(sw)) / 2, (sh - ch.min(sh)) / 2, cw, ch)
}

/// обои по умолчанию: рифовые, с рыбкой-логотипом (config/wallpapers; установщик кладёт их сюда). Только у тех, у кого
/// в настройках нет своего выбора; пустая строка — по-прежнему «пиксельные из палитры»
pub const DEFAULT_WALL: &str = "~/.local/share/neri/wallpapers/neri-reef.png";

/// своя картинка (с раскрытым ~) или None — пиксельные из палитры; обои по умолчанию, которых нет на диске, — тоже None
pub fn own(s: &Settings) -> Option<PathBuf> {
    let p = s.wallpaper.trim();
    if p.is_empty() {
        return None;
    }
    let path = neri_px::paths::expand(p);
    (p != DEFAULT_WALL || path.exists()).then_some(path)
}

/// что рисовать: картинка, выбранная в skwd-wall (если он включён и что-то выбрал), иначе своя
pub fn source(st: &State) -> Option<PathBuf> {
    // примерка в выборе обоев главнее своих обоев (DH1): пока выбор открыт
    if let Some(p) = &st.wall_preview {
        return p.clone();
    }
    match (&st.skwd.pick, st.set.wall_skwd) {
        (Some((p, _)), true) => Some(p.clone()),
        _ => own(&st.set),
    }
}

/// акцент берётся из картинки: «палитра из обоев», если палитру не ведёт skwd-wall
fn accent_from_image(s: &Settings) -> bool {
    s.wall_accent && !(s.wall_skwd && s.wall_skwd_colors)
}

pub fn generated() -> PathBuf {
    config::state_dir().join("wallpaper.png")
}

fn name_of(list: &[(&str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(list[0].1)
}

/// the scheme after `id` in the order of the settings button
pub fn next_scheme(id: &str) -> &'static str {
    next_of(&SCHEMES, id)
}

fn next_of(list: &[(&'static str, &str)], id: &str) -> &'static str {
    let i = list.iter().position(|x| x.0 == id).unwrap_or(0);
    list[(i + 1) % list.len()].0
}

/// всё, от чего зависит готовая картинка; одинаковый ключ — пересчитывать нечего
pub struct Job {
    path: PathBuf,
    own: bool,
    w: u32,
    h: u32,
    cell: u32,
    fit: bool,
    tone: String,
    dim: f32,
    accent: bool,
    /// схема палитры из обоев (#31): tonal | vibrant | content | muted | mono
    scheme: String,
    /// тона палитры от фона к тексту
    ramp: [u32; 6],
}

impl Job {
    /// src — картинка (wall::source) или None: пиксельные из палитры
    pub fn new(s: &Settings, t: &Theme, w: i32, h: i32, src: Option<PathBuf>) -> Job {
        let own = src;
        Job {
            own: own.is_some(),
            path: own.unwrap_or_else(generated),
            w: w.max(1) as u32,
            h: h.max(1) as u32,
            cell: cell(s.wall_pixel),
            fit: s.wall_fit == "fit",
            tone: s.wall_tone.clone(),
            dim: s.wall_dim.clamp(0.0, 0.8),
            accent: accent_from_image(s),
            scheme: s.wall_scheme.clone(),
            ramp: [t.bg.0, t.dim.0, t.blood.0, t.red.0, t.ember.0, t.text.0],
        }
    }

    pub fn key(&self) -> String {
        let m = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        // и «палитра из обоев»: включили её на той же картинке — акцент надо вычислить заново
        format!("{:?}|{m:?}|{}|{}x{}|{}|{}|{}|{}|{:x?}|{}|{}", self.path, self.own, self.w, self.h, self.cell, self.fit, self.tone, self.dim, self.ramp, self.accent, self.scheme)
    }
}

/// the long side the last wallpaper job needed (the screen, in the picture's pixels): the deck warms copies of this size
pub static NEED_LONG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1920);

/// the size of the screen-sized copy for a wallpaper that needs `need_long` px on its long side: the next of 1920, 2560, 3840 (None: the screen is bigger)
fn copy_bucket(need_long: u32) -> Option<i32> {
    [1920, 2560, 3840].into_iter().find(|b| need_long <= *b as u32)
}

/// the picture's copy that is just big enough for the screen (from the thumbnail cache; made on the first read, about 250 ms), when the picture is bigger than
/// that: reading it takes a few tens of milliseconds where a 4K or 8K PNG takes much longer, and a 16:9 picture comes out exactly the size of a 1080p screen, so
/// the preparation does not scale it again. None for a picture that is not bigger (read it directly) or a screen too big for a copy
pub fn screen_copy(p: &Path, need_long: u32) -> Option<image::DynamicImage> {
    use std::os::unix::fs::MetadataExt;
    let bucket = copy_bucket(need_long)?;
    let (w, h) = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.into_dimensions().ok()?;
    if w.max(h) as i32 <= bucket {
        return None;
    }
    let mtime = std::fs::metadata(p).ok()?.mtime();
    crate::icons::thumb(p, mtime, bucket).map(image::DynamicImage::ImageRgba8)
}

/// the newest wallpaper job (`App::wall_job`): an older one that is still waiting to start gives up
static LATEST_JOB: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// this thread only: nicer than the shell's drawing thread, so a decode does not steal frames
pub(crate) fn lower_priority() {
    // SAFETY: setpriority on the calling thread (a thread id is a valid PRIO_PROCESS target on Linux); a failure only leaves the priority as it was
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, libc::syscall(libc::SYS_gettid) as libc::id_t, 10);
    }
}

/// this thread only: it runs when nothing else wants the CPU (the quiet colour pass over a whole folder of 4K pictures must never cost a frame)
pub(crate) fn idle_priority() {
    let param = libc::sched_param { sched_priority: 0 };
    // SAFETY: sched_setscheduler on the calling thread's id with a valid parameter block; a refusal leaves the scheduling as it was
    unsafe {
        libc::sched_setscheduler(libc::syscall(libc::SYS_gettid) as libc::pid_t, libc::SCHED_IDLE, &param);
    }
}

/// готовая картинка и (если просили) акцент из неё
pub fn prepare(j: &Job) -> (Option<Img>, Option<crate::wallpal::Colours>) {
    // свой JPEG — сразу не меньше экрана (4K-обои на экране 1080p декодируются вдвое меньшими: вчетверо дешевле)
    // K-11 (W-2): photos from a phone are stored sideways with a tag; the wallpaper is turned the way the camera meant. A turn that swaps
    // width and height skips the scaled JPEG shortcut (its target size assumes the stored orientation)
    let orient = if j.own { orientation_of(&j.path) } else { image::metadata::Orientation::NoTransforms };
    let scaled = if j.own && !swaps_axes(orient) { neri_px::icons::jpeg_scaled(&j.path, (j.w / j.cell).max(1), (j.h / j.cell).max(1)).map(image::DynamicImage::ImageRgba8) } else { None };
    // a big picture that is not a JPEG (a 4K or 8K PNG takes a second or more to decode) is read from its 2560 px copy in the thumbnail cache, made once
    // (the deck also makes it for the cards around the front one while nothing else is waiting): turning through the deck then shows each wallpaper at once
    let scaled = scaled.or_else(|| if j.own && !swaps_axes(orient) { screen_copy(&j.path, (j.w / j.cell).max(j.h / j.cell).max(1)) } else { None });
    let Some(src) = scaled.or_else(|| open_any(&j.path).ok()) else { return (None, None) };
    let src = upright(src, orient);
    let bg = C(j.ramp[0]);
    if !j.own {
        // сгенерированные уже в палитре и в четверть экрана: только затемнение
        let mut i = src.to_rgba8();
        drop(src);
        dim(&mut i, bg, j.dim);
        return (Some(crate::icons::from_rgba(&i)), None);
    }
    // the colours of the wallpaper itself (decoded here at full size, shrunk to 384 px by the engine), not of a thumbnail
    let accent = if j.accent { crate::wallpal::colours_of(&src, &j.scheme) } else { None };
    let src = src.to_rgba8();
    let (sw, sh) = src.dimensions();
    let (tw, th) = ((j.w / j.cell).max(1), (j.h / j.cell).max(1));
    let filt = image::imageops::FilterType::Triangle;
    let mut out = if j.fit {
        let k = (tw as f32 / sw as f32).min(th as f32 / sh as f32);
        let (rw, rh) = (((sw as f32 * k).round() as u32).clamp(1, tw), ((sh as f32 * k).round() as u32).clamp(1, th));
        let mut pic = image::imageops::resize(&src, rw, rh, filt);
        drop(src);
        tone(&mut pic, j);
        let (r, g, b) = bg.rgbf();
        let mut o = RgbaImage::from_pixel(tw, th, image::Rgba([(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255]));
        image::imageops::overlay(&mut o, &pic, ((tw - rw) / 2) as i64, ((th - rh) / 2) as i64);
        o
    } else {
        // «как обложка»: вырезать из середины кусок с пропорциями экрана
        let (cx, cy, cw, ch) = cover_rect(sw, sh, tw, th);
        let crop = image::imageops::crop_imm(&src, cx, cy, cw, ch);
        // картинка уже ровно размера экрана (частый случай: обои 1920×1080 на таком же экране): без пересчёта пикселей —
        // фильтр стоил десятки миллисекунд на каждую карту колоды и ничего не менял
        let mut o = if (cw, ch) == (tw, th) { crop.to_image() } else { image::imageops::resize(&*crop, tw, th, filt) };
        drop(src);
        tone(&mut o, j);
        o
    };
    dim(&mut out, bg, j.dim);
    // большой декод уже не нужен: вернуть память системе
    neri_px::trim_heap();
    (Some(crate::icons::from_rgba(&out)), accent)
}

fn lum(p: &image::Rgba<u8>) -> f32 {
    (0.299 * p.0[0] as f32 + 0.587 * p.0[1] as f32 + 0.114 * p.0[2] as f32) / 255.0
}

/// окраска: яркость картинки → тона палитры (растянутая между 2-м и 98-м процентилем)
fn tone(i: &mut RgbaImage, j: &Job) {
    if j.tone != "tint" && j.tone != "palette" {
        return;
    }
    let mut hist = [0u32; 256];
    for p in i.pixels() {
        hist[(lum(p) * 255.0) as usize] += 1;
    }
    let n = i.width() * i.height();
    let at = |q: f32| {
        let (mut acc, lim) = (0, (n as f32 * q) as u32);
        hist.iter().position(|c| {
            acc += c;
            acc > lim
        })
        .unwrap_or(0) as f32
            / 255.0
    };
    let (lo, hi) = (at(0.02), at(0.98));
    let span = (hi - lo).max(0.1);
    let r = j.ramp.map(C);
    let w = i.width();
    for (k, p) in i.pixels_mut().enumerate() {
        let l = ((lum(p) - lo) / span).clamp(0.0, 1.0);
        let c = if j.tone == "palette" {
            // клетка = пиксель картинки: байеровский дизеринг между соседними тонами
            let (x, y) = (k as u32 % w, k as u32 / w);
            let d = BAYER4[((y & 3) * 4 + (x & 3)) as usize] as f32 / 16.0 - 0.47;
            r[(l * 5.0 + d).round().clamp(0.0, 5.0) as usize]
        } else if l < 0.6 {
            r[0].lerp(r[3], l / 0.6)
        } else {
            r[3].lerp(r[5], (l - 0.6) / 0.4)
        };
        let (cr, cg, cb) = c.rgbf();
        p.0 = [(cr * 255.0) as u8, (cg * 255.0) as u8, (cb * 255.0) as u8, 255];
    }
}

fn dim(i: &mut RgbaImage, bg: C, k: f32) {
    if k <= 0.0 {
        return;
    }
    let (r, g, b) = bg.rgbf();
    let to = [r * 255.0, g * 255.0, b * 255.0];
    for p in i.pixels_mut() {
        for c in 0..3 {
            p.0[c] = (p.0[c] as f32 + (to[c] - p.0[c] as f32) * k).round() as u8;
        }
    }
}

/// схемы палитры из обоев (#31): id и имя
pub const SCHEMES: [(&str, &str); 5] = [("tonal", "тональная"), ("vibrant", "яркая"), ("content", "как на картинке"), ("muted", "приглушённая"), ("mono", "монохром")];

/// главный цвет картинки. Цвета картинки собираются в 16 групп (k-средних), и у каждой группы свой
/// вес: доля картинки в степени 0,65 (большая однотонная область не забивает маленькую яркую),
/// насыщенность и яркость; серые и почти чёрные группы почти ничего не весят. Берётся лучшая
/// группа вместе с соседями того же тона (±21°), и её цвет доводится до насыщенности и яркости, на
/// которых акцент читается на тёмных панелях: схема решает, насколько яркий и насыщенный он нужен.
/// Раньше весом был сумма «насыщенность² × яркость» по пикселям по 24 корзинам тона, и широкое тусклое
/// небо перевешивало малое яркое облако: на закате с розовым облаком получался синий.
/// Почти серая картинка цвета не даёт (None): акцент остаётся прежним
/// акцент, который дала бы эта картинка (выбор обоев показывает его на карточке до выбора, DH1): тот же расчёт, что при
/// смене обоев, по уже уменьшенной миниатюре; None — картинка почти серая (акцент тогда не меняется)
/// the accent a picture gives in a scheme, through the wallpaper palette engine (wallpal.rs): what the wallpaper tests below check
#[cfg(test)]
fn dominant(i: &RgbaImage, scheme: &str) -> Option<u32> {
    let rgb: Vec<u8> = i.pixels().flat_map(|p| [p.0[0], p.0[1], p.0[2]]).collect();
    let ex = crate::wallpal::extract(&rgb, i.width() as usize, i.height() as usize);
    crate::wallpal::palette(&ex, crate::wallpal::Mode::of(scheme)).accent.map(crate::wallpal::pack_rgb)
}

#[cfg(test)]
fn hue(r: f32, g: f32, b: f32, mx: f32, mn: f32) -> f32 {
    let d = (mx - mn).max(1e-6);
    let h = if mx == r { (g - b) / d } else if mx == g { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
    (h * 60.0).rem_euclid(360.0)
}

/// длинная сторона копии обоев, что остаётся в памяти (wall_park)
const PARK: i32 = 640;

/// уменьшение в целое число раз средним по квадрату k×k
fn shrink(img: &Img, max: i32) -> Img {
    if img.w <= 0 || img.h <= 0 || img.px.len() < (img.w * img.h) as usize {
        return Img { w: 1, h: 1, px: vec![0xff00_0000] };
    }
    let k = ((img.w.max(img.h) + max - 1) / max).max(1);
    // по узкой стороне квадрат не шире самой картинки (полоса 4000×3 не выйдет за буфер)
    let (kx, ky) = (k.min(img.w), k.min(img.h));
    let (w, h) = (img.w / kx, img.h / ky);
    let n = (kx * ky) as u32;
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let [mut a, mut r, mut g, mut b] = [0u32; 4];
            for j in 0..ky {
                let row = ((y * ky + j) * img.w + x * kx) as usize;
                for &p in &img.px[row..row + kx as usize] {
                    a += p >> 24;
                    r += (p >> 16) & 255;
                    g += (p >> 8) & 255;
                    b += p & 255;
                }
            }
            px.push((a / n) << 24 | (r / n) << 16 | (g / n) << 8 | (b / n));
        }
    }
    Img { w, h, px }
}

/// обои на весь экран «как обложка» (картинка уже в пропорциях экрана — без обрезки)
/// сколько тают прежние обои при смене (DH2)
pub const TRANSITION: std::time::Duration = std::time::Duration::from_millis(700);
/// ступеней матрицы Байера в переходе обоев
pub const STEPS: u32 = 16;

/// на какой ступени (0..=16) переход обоев спустя `since`: клетка со значением матрицы b показывает новые обои, когда b < ступени.
/// Раньше порог считался плавно (b/16 >= k), но клетки целые, так что картинка менялась только при смене этого числа
pub fn step(since: std::time::Duration) -> u32 {
    ((since.as_secs_f32() / TRANSITION.as_secs_f32()) * STEPS as f32).ceil().clamp(0.0, STEPS as f32) as u32
}

/// the wallpaper fade of the Orbit look: a smooth cross-fade over the shared window token (the dither above is the pixel look's), cut into one
/// picture per 60 Hz frame so a surface redraws only when the picture would differ. (step, steps)
pub fn phase(st: &State) -> (u32, u32) {
    if !crate::orbitkit::on(st) {
        return (step(st.wall_changed.elapsed()), STEPS);
    }
    let dur = crate::orbitkit::motion(st, "windows", neri_px::motion::Group::Window).slow(neri_px::motion::Group::Window);
    if dur <= 0.0 {
        return (1, 1);
    }
    let steps = (dur / FRAME_MS).ceil().max(1.0);
    let k = (st.wall_changed.elapsed().as_secs_f32() * 1000.0 / dur * steps).ceil().clamp(0.0, steps);
    (k as u32, steps as u32)
}
/// one frame of a 60 Hz screen, in ms: the grain of the Orbit cross-fade
const FRAME_MS: f32 = 1000.0 / 60.0;

/// картинка, заполняющая прямоугольник r (лишнее по краям обрезано): большая картинка колоды обоев
pub fn cover_in(ui: &mut Ui, img: &Img, r: R) {
    ui.cv.push_clip(r);
    let k = (r.w as f32 / img.w.max(1) as f32).max(r.h as f32 / img.h.max(1) as f32);
    let (dw, dh) = ((img.w as f32 * k).ceil() as i32, (img.h as f32 * k).ceil() as i32);
    ui.cv.image_fast(img, R::new(r.x + (r.w - dw) / 2, r.y + (r.h - dh) / 2, dw, dh));
    ui.cv.pop_clip();
}

pub fn cover(ui: &mut Ui, img: &Img, w: i32, h: i32) { // shape-ok: image cover-fit, not a shape
    neri_px::face::cover(ui, img, w, h);
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let (stp, total) = phase(st);
    let fading = st.wall_prev.is_some() && stp < total;
    if !fading {
        ui.cv.fill(R::new(0, 0, w, h), t.bg);
        if let Some(img) = &st.wall {
            cover(ui, img, w, h);
        }
    }
    // переход: клетки прежних обоев, ещё не растаявшие по матрице Байера (в духе пиксельного вида, без размытия и без GPU).
    // Картинка меняется только на шаге матрицы (16 ступеней): между шагами кадр тот же, и его не перерисовывают (wayland.rs).
    // Каждая точка пишется один раз: прежние обои целиком, поверх них — клетки, которые уже растаяли
    if let Some(old) = &st.wall_prev {
        if stp < total && crate::orbitkit::on(st) {
            // Orbit: the old picture under, the new one over it, fading in on the ease of the shared motion
            ui.anim = true;
            ui.cv.fill(R::new(0, 0, w, h), t.bg);
            cover(ui, old, w, h);
            if let Some(img) = &st.wall {
                let k = neri_px::motion::ease_out_cubic(stp as f32 / total as f32);
                let sc = (w as f32 / img.w.max(1) as f32).max(h as f32 / img.h.max(1) as f32);
                let (dw, dh) = ((img.w as f32 * sc).ceil() as i32, (img.h as f32 * sc).ceil() as i32);
                ui.cv.image_scaled(img, R::new((w - dw) / 2, (h - dh) / 2, dw, dh), k);
            }
        } else if stp < total {
            ui.anim = true;
            ui.cv.fill(R::new(0, 0, w, h), t.bg);
            cover(ui, old, w, h);
            let cell = 32;
            if let Some(img) = &st.wall {
                for cy in 0..(h + cell - 1) / cell {
                    for cx in 0..(w + cell - 1) / cell {
                        if (BAYER4[((cy % 4) * 4 + cx % 4) as usize] as u32) < stp {
                            ui.cv.push_clip(R::new(cx * cell, cy * cell, cell, cell));
                            cover(ui, img, w, h);
                            ui.cv.pop_clip();
                        }
                    }
                }
            }
        }
    }
    if st.set.wall_kanji {
        // знак Neri в правом нижнем углу: рыбка и слово (раньше здесь был иероглиф 闇); ключ
        // wallKanji остался как был, чтобы настройки не потерялись
        let face = font::px(32);
        let word = neri_px::brand::NAME.to_lowercase();
        let (tw, th) = (ui.w(face, &word), ui.f.line(face));
        let (fw, fh) = neri_px::brand::mark_size(4);
        let (x, y) = (w - 40 - tw - 14 - fw, h - 32 - th.max(fh));
        neri_px::brand::mark(ui, x, y + (th.max(fh) - fh) / 2, 4, 0.55);
        ui.text(face, x + fw + 14, y + (th.max(fh) - th) / 2, &word, t.red.fade(0.45));
    }
}

// ── вкладка «обои» ──────────────────────────────────────────────────────────
/// превью в пропорциях экрана: то, что сейчас на рабочем столе
pub(crate) fn preview(ui: &mut Ui, st: &State, pv: R) {
    let t = ui.t;
    ui.cv.pxbox(pv, &BoxStyle::new(t.code_bg, t.border));
    let inner = pv.inset(3);
    ui.cv.push_clip(inner);
    ui.cv.fill(inner, t.bg);
    if let Some(img) = &st.wall {
        let k = (inner.w as f32 / img.w as f32).max(inner.h as f32 / img.h as f32);
        let (dw, dh) = ((img.w as f32 * k).ceil() as i32, (img.h as f32 * k).ceil() as i32);
        ui.cv.image_scaled(img, R::new(inner.x + (inner.w - dw) / 2, inner.y + (inner.h - dh) / 2, dw, dh), 1.0);
    }
    ui.cv.pop_clip();
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "картинка");
    let pv = if crate::settings::flat() { R::new(b.x, y, 352, 198) } else { R::new(b.x, y, 256, 144) };
    preview(ui, st, pv);
    let (rx, rw) = (pv.right() + 16, b.right() - pv.right() - 16);
    let mut ry = y + 2;
    let skwd = s.wall_skwd.then_some(st.skwd.pick.as_ref()).flatten();
    match source(st) {
        Some(p) => {
            // имя файла — как есть, без перевода
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let f = &mut *ui.f;
            ui.cv.push_clip(R::new(rx, ry, rw, 20));
            ui.cv.text(f, PX, rx, ry, &name, t.text);
            ui.cv.pop_clip();
            ry += 20;
            let what = match skwd.map(|k| k.1.as_str()) {
                Some("video") => "skwd-wall: видео, здесь — кадр",
                Some("we") => "skwd-wall: сцена, здесь — кадр",
                Some(_) => "выбрано в skwd-wall",
                None if p.is_file() => "своя картинка",
                None => "файл не найден",
            };
            ui.text_in(PX, R::new(rx, ry, rw, 18), what, if p.is_file() { t.text_faint } else { t.warn });
        }
        None => {
            ui.text_in(PX, R::new(rx, ry, rw, 20), "пиксельные из палитры", t.text);
            ry += 20;
            ui.text_in(PX, R::new(rx, ry, rw, 18), "рисуются заново при смене цвета", t.text_faint);
        }
    }
    ry += 30;
    ui.button(R::new(rx, ry, rw, 28), "выбрать картинку…", "folder", Tone::Primary, false, true, Act::SWall("pick"));
    ry += 34;
    ui.button(R::new(rx, ry, rw, 28), "пиксельные из палитры", "image", Tone::Plain, false, own(s).is_some(), Act::SWall("reset"));
    // отдельная картинка экрана входа: та же сетка, выбор уходит ему
    ry += 34;
    ui.button(R::new(rx, ry, rw, 28), "обои экрана входа…", "lock", Tone::Plain, false, true, Act::SWall("pick_login"));
    y = pv.bottom() + 10;
    let focused = st.field_focus == Some("wall");
    ui.field(R::new(b.x, y, b.w - 130, 30), &st.wall_field, "или путь к файлу или папке", focused, false, Act::SField("wall"));
    ui.button(R::new(b.right() - 120, y + 2, 120, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("wall_apply"));
    y += 40;
    // папка обоев (wallDir): из неё сетка выбора; пусто — находится сама (walls.rs dir). Путь — как
    // есть, без перевода; выбрать — окно neri-files, без него папку вписывают в поле выше
    let auto = s.wall_dir.trim().is_empty();
    ui.cv.icon("folder", b.x + 2, y + 9, 2, t.text_faint);
    let lw = ui.text_in(PX, R::new(b.x + 22, y, 160, 30), "папка", t.text_faint);
    // кнопки — по ширине надписей (португальские длиннее)
    let (pw, aw) = (ui.w(PX, "выбрать папку…") + 44, ui.w(PX, "авто") + 44);
    let bw = if auto { pw } else { pw + 8 + aw };
    let px0 = b.x + 22 + lw + 12;
    let pr = R::new(px0, y, b.right() - bw - 12 - px0, 30);
    if auto {
        ui.text_in(PX, pr, "авто: Pictures/Wallpapers", t.text_dim);
    } else {
        ui.cv.push_clip(pr);
        ui.cv.text_in(ui.f, PX, pr, &neri_px::paths::pretty(&neri_px::paths::expand(&s.wall_dir)), t.text);
        ui.cv.pop_clip();
    }
    let mut bx = b.right() - bw;
    if !auto {
        ui.button(R::new(bx, y + 2, aw, 26), "авто", "reboot", Tone::Ghost, false, true, Act::SWall("dir_auto"));
        bx += aw + 8;
    }
    ui.button(R::new(bx, y + 2, pw, 26), "выбрать папку…", "folder", Tone::Plain, false, st.mods_here.files, Act::SWall("dir"));
    y += 44;
    y = title(ui, b.x, y, b.w, "как показывать");
    opt_btn(ui, R::new(b.x, y, half, 26), "подгонка", name_of(FITS, &s.wall_fit), Act::SWall("fit"));
    opt_btn(ui, R::new(b.x + half + 20, y, half, 26), "окраска", name_of(TONES, &s.wall_tone), Act::SWall("tone"));
    y += 38;
    let c = cell(s.wall_pixel);
    let ct = if c == 1 { crate::i18n::tr("как есть").to_string() } else { format!("{c} px") };
    ui.slider(R::new(b.x, y, half, 40), "пиксельные клетки", (s.wall_pixel as f32 - 1.0) / 7.0, &ct, 7, Act::SSlider("wall_pixel", 1.0, 8.0, 7));
    ui.slider(R::new(b.x + half + 20, y, half, 40), "затемнение", s.wall_dim / 0.8, &format!("{:.0}%", s.wall_dim * 100.0), 16, Act::SSlider("wall_dim", 0.0, 0.8, 16));
    y += 54;
    // the deck of cards that picks a wallpaper
    y = title(ui, b.x, y, b.w, "колода обоев");
    ui.slider(R::new(b.x, y, half, 40), "карт по сторонам", (s.wall_hand as f32 - 2.0) / 4.0, &s.wall_hand.to_string(), 4, Act::SSlider("wall_hand", 2.0, 6.0, 4));
    ui.slider(R::new(b.x + half + 20, y, half, 40), "размер карт", (s.wall_card - 0.6) / 0.8, &format!("{:.0}%", s.wall_card * 100.0), 16, Act::SSlider("wall_card", 0.6, 1.4, 16));
    y += 50;
    ui.slider(R::new(b.x, y, half, 40), "затемнение под колодой", s.wall_deck_dim / 0.8, &format!("{:.0}%", s.wall_deck_dim * 100.0), 16, Act::SSlider("wall_deck_dim", 0.0, 0.8, 16));
    let sl = if s.wall_slide == 0 { crate::i18n::tr("сразу").to_string() } else { format!("{} ms", s.wall_slide) };
    ui.slider(R::new(b.x + half + 20, y, half, 40), "время листания", s.wall_slide as f32 / 600.0, &sl, 30, Act::SSlider("wall_slide", 0.0, 600.0, 30));
    y += 50;
    let rad = if s.wall_radius < 0 { crate::i18n::tr("как у стиля").to_string() } else { format!("{} px", s.wall_radius) };
    ui.slider(R::new(b.x, y, half, 40), "скругление карт", (s.wall_radius + 1) as f32 / 25.0, &rad, 25, Act::SSlider("wall_radius", 0.0, 1.0, 25));
    ui.slider(R::new(b.x + half + 20, y, half, 40), "плотность карт", (s.wall_card_alpha - 0.5) / 0.5, &format!("{:.0}%", s.wall_card_alpha * 100.0), 10, Act::SSlider("wall_card_alpha", 0.0, 1.0, 10));
    y += 50;
    ui.slider(R::new(b.x, y, half, 40), "тень карт", s.wall_shadow as f32 / 100.0, &format!("{}%", s.wall_shadow), 10, Act::SSlider("wall_shadow", 0.0, 1.0, 10));
    y += 54;
    // skwd-wall: раздел виден, когда он стоит (или уже включён)
    let has_skwd = s.wall_skwd || st.skwd_here;
    y = title(ui, b.x, y, b.w, if has_skwd { "цвета и skwd-wall" } else { "цвета" });
    let (lx, rx2) = (b.x, b.x + half + 20);
    let ph = if s.wall_skwd && s.wall_skwd_colors { "палитру ведёт skwd-wall" } else { "акцент из картинки" };
    ui.toggle(R::new(lx, y, half, 40), "палитра из обоев", ph, s.wall_accent, Act::SWall("accent"));
    ui.toggle(R::new(rx2, y, half, 40), "знак Neri на обоях", "в правом нижнем углу", s.wall_kanji, Act::SBool("wall_kanji"));
    y += 46;
    if has_skwd {
        // кто рисует: skwd-paper (видео, сцены, переходы) или шелл (картинка в клетках и тонах)
        let hint = if !s.wall_skwd {
            "выбор и видео-обои — в skwd-wall"
        } else if st.skwd.pick.is_none() {
            "ждёт выбора в skwd-wall"
        } else if st.skwd.drawn.is_empty() {
            "картинку рисует шелл"
        } else {
            "рисует skwd-paper"
        };
        ui.toggle(R::new(lx, y, half, 40), "обои из skwd-wall", hint, s.wall_skwd, Act::SBool("wall_skwd"));
        if s.wall_skwd {
            ui.toggle(R::new(rx2, y, half, 40), "его палитра", "акцент и светлая / тёмная тема", s.wall_skwd_colors, Act::SBool("wall_skwd_colors"));
        }
    }
}

impl App {
    /// пересчитать обои, если изменилось то, от чего они зависят (настройки, палитра, файл,
    /// размер экрана). Пока тянут ползунок обоев — ждём, когда отпустят.
    pub fn sync_wall(&mut self) {
        if matches!(&self.press, Some(p) if matches!(p.act, Act::SSlider(k, ..) if k.starts_with("wall"))) {
            return;
        }
        if self.wall_kanji != self.st.set.wall_kanji {
            self.wall_kanji = self.st.set.wall_kanji;
            self.dirty(&SKind::Wall);
        }
        let (w, h) = self.output_size(&self.focus_out());
        let job = Job::new(&self.st.set, &self.st.t, w, h, source(&self.st));
        NEED_LONG.store((job.w / job.cell).max(job.h / job.cell).max(1), std::sync::atomic::Ordering::Relaxed);
        let key = job.key();
        // и обои экрана входа: сменили их вид — пересчитать, даже если стол прежний
        let lmode = crate::login::wall_mode(&self.st.set);
        let full = format!("{key}|{lmode}|{}", self.st.set.greet_wall_file);
        if full == self.wall_key {
            return;
        }
        self.wall_key = full;
        self.wall_job += 1;
        self.st.wall_busy = true;
        LATEST_JOB.store(self.wall_job, std::sync::atomic::Ordering::SeqCst);
        let (n, tx) = (self.wall_job, self.tx.clone());
        let ljob = match lmode {
            "pixel" => Some(Job::new(&self.st.set, &self.st.t, w, h, None)),
            "image" => Some(Job::new(&self.st.set, &self.st.t, w, h, crate::login::own_file(&self.st.set))),
            _ => None,
        };
        let fallback = Job::new(&self.st.set, &self.st.t, w, h, None);
        let failed_path = job.own.then(|| job.path.to_string_lossy().to_string());
        std::thread::spawn(move || {
            // a 4K picture takes a few hundred milliseconds of decode and scaling: that must never take the time of the frames the person is looking at
            // (the deck tries a card on the desktop while its hand slides), so this thread runs at a lower priority ...
            lower_priority();
            // ... and a picture that a newer choice has already replaced is not decoded at all (turning through the deck fast made one decode per card)
            std::thread::sleep(std::time::Duration::from_millis(60));
            if LATEST_JOB.load(std::sync::atomic::Ordering::SeqCst) != n {
                return;
            }
            let (mut img, mut accent) = prepare(&job);
            // K-11 (W-1, W-10): the chosen file did not load (damaged, deleted, too big): the desktop shows the palette wallpaper, not a black
            // screen, and the person is told which file and why (once per file)
            if img.is_none() {
                if let Some(path) = failed_path {
                    let why = probe(Path::new(&path)).err().unwrap_or_else(|| crate::tf!("картинка не открылась", "the picture could not be opened", "a imagem não pôde ser aberta"));
                    let _ = tx.send(Msg::WallFailed(path, why));
                    (img, accent) = prepare(&fallback);
                }
            }
            // экрану входа — та же картинка (или своя: greetWall); PNG пишется уже после отправки
            // картинки шеллу
            let login = if lmode == "desktop" && crate::login::wanted(&key) { img.clone() } else { None };
            let _ = tx.send(Msg::Wall(n, img, accent));
            if let Some(i) = login {
                crate::login::wall(&i, &key);
            } else if lmode != "desktop" {
                crate::login::wall_other(ljob, lmode);
            }
        });
    }

    pub fn wall_ready(&mut self, n: u64, img: Option<Img>, accent: Option<crate::wallpal::Colours>) {
        if n != self.wall_job {
            return;
        }
        // переход (DH2): прежние обои тают клетками поверх новых — только при включённых анимациях и если было что показывать
        let old = self.st.wall.take();
        let instant = std::mem::take(&mut self.st.wall_instant);
        self.st.wall_busy = false;
        self.st.wall_prev = if self.st.set.anim() && img.is_some() && !instant { old } else { None };
        self.st.wall_changed = std::time::Instant::now();
        self.st.wall = img.map(std::rc::Rc::new);
        self.st.wall_parked = false;
        self.wall_reload = false;
        self.wall_at = std::time::Instant::now();
        self.st.wall_stamp += 1;
        for s in self.surfs.values_mut() {
            if matches!(s.kind, SKind::Wall | SKind::Curtain) {
                s.dirty = true;
                s.frame_pending = false;
            }
        }
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
        self.dirty(&SKind::Modal);
        // новые обои: виджеты на них — в тон
        self.widget_contrast();
        // the person's own primary and secondary for this picture (wallroles.rs) hold whenever it is set, not only in the deck
        let accent = crate::wallroles::apply(&self.st, accent);
        // примерка не меняет сохранённый акцент: стол показывает его сразу (тема в памяти), записывается он при выборе
        let previewing = self.st.wall_preview.is_some();
        if previewing && accent_from_image(&self.st.set) {
            self.preview_accent(accent);
        }
        let s = &mut self.st.set;
        if let (Some((a, a2)), true, false) = (accent, accent_from_image(s), previewing) {
            let hex = format!("#{a:06x}");
            let hex2 = a2.map(|c| format!("#{c:06x}")).unwrap_or_default();
            if hex != s.accent || hex2 != s.accent2 {
                s.accent = hex.clone();
                s.accent2 = hex2;
                self.st.hex.set(&hex);
                self.settings_changed();
            }
        }
    }

    /// примерить акцент на весь стол (бар, виджеты, док) без записи куда-либо: тема в памяти и перерисовка. None — вернуть
    /// акцент из настроек. Палитры других программ (write_palette) не трогаются: они меняются только при выборе
    pub fn preview_accent(&mut self, a: Option<crate::wallpal::Colours>) {
        if self.st.accent_preview == a {
            return;
        }
        self.st.accent_preview = a;
        let mut s = self.st.set.clone();
        if let Some((a, a2)) = a {
            s.accent = format!("#{a:06x}");
            s.accent2 = a2.map(|c| format!("#{c:06x}")).unwrap_or_default();
        }
        self.st.t = neri_px::look::Look::from_json(&s.style_value(), Some(s.light)).theme;
        self.res.icons.set_style(self.st.t.icon_ramp(), s.icon_pixel, s.icon_tint);
        self.dirty_all();
    }

    /// обои уже у niri: держать полную картинку незачем (1080p — 8 МБ, 4K — 33 МБ). Остаётся копия
    /// не больше PARK точек по длинной стороне: превью во вкладке, замер под виджетами, первый кадр
    /// блокировки и шторки. Полную пересчитывает wall_need, когда она снова нужна
    pub fn wall_park(&mut self) {
        let Some(img) = self.st.wall.as_ref() else { return };
        if self.st.wall_parked || self.st.locked || self.st.curtain.is_some() || img.w.max(img.h) <= PARK {
            return;
        }
        // пока обои не показаны (буфер ещё свой) или их только что сменили — рано
        if self.wall_at.elapsed().as_secs() < 20 || self.surfs.values().any(|s| s.kind == SKind::Wall && (s.dirty || s.pool.is_some())) {
            return;
        }
        let small = shrink(img, PARK);
        self.st.wall = Some(std::rc::Rc::new(small));
        self.st.wall_parked = true;
        neri_px::trim_heap();
    }

    /// полная картинка снова нужна (обои перерисовать, блокировка, шторка): пересчитать её в нити.
    /// Экран входа не трогается — ключ тот же
    pub fn wall_need(&mut self) {
        if !self.st.wall_parked || self.wall_reload {
            return;
        }
        self.wall_reload = true;
        self.wall_key.clear();
        self.sync_wall();
    }

    /// новый путь (пусто — пиксельные из палитры): из настроек, IPC и диалога выбора
    pub fn set_wall(&mut self, p: &str) {
        let p = p.trim();
        let p = if p.is_empty() { String::new() } else { neri_px::paths::expand(p).to_string_lossy().to_string() };
        // K-11 (W-1): a file that cannot be a wallpaper is not accepted and the desktop keeps what it had; the person is told why
        if !p.is_empty() {
            if let Err(why) = probe(Path::new(&p)) {
                self.toast_alert("обои не изменены", &why);
                return;
            }
        }
        self.st.set.wallpaper = p.clone();
        self.st.wall_field.set(&p);
        self.st.field_focus = None;
        self.settings_changed();
    }

    pub fn wall_click(&mut self, a: &Act) -> bool {
        let Act::SWall(k) = a else { return false };
        let s = &mut self.st.set;
        match *k {
            // сетка картинок папки обоев (walls.rs); другой файл и папка — оттуда через neri-files
            "pick" => {
                self.walls_open(true);
                return true;
            }
            // обои экрана входа: та же сетка, но выбор уходит ему (walls.rs: «для: вход»)
            "pick_login" => {
                self.walls_open(true);
                self.st.walls.target = crate::walls::Target::Login;
                return true;
            }
            "target_desktop" | "target_login" | "target_both" => {
                self.st.walls.target = match *k {
                    "target_login" => crate::walls::Target::Login,
                    "target_both" => crate::walls::Target::Both,
                    _ => crate::walls::Target::Desktop,
                };
                self.dirty_all();
                return true;
            }
            // из панели управления: выбор обоев сам по себе, без возврата в настройки
            "browse" => {
                self.close_popup();
                self.walls_open(false);
                return true;
            }
            "reset" => {
                self.set_wall("");
                return true;
            }
            // папка обоев: выбрать в окне neri-files или вернуть «авто»; сохранится само (flush)
            "dir" => {
                self.wall_dir_ask();
                return true;
            }
            // из выбора обоев: фото без клеток
            "cells_off" => {
                s.wall_pixel = 1;
                self.settings_changed();
                self.dirty(&SKind::Modal);
                return true;
            }
            // колода обоев: по имени ↔ новые первыми
            "sort" => {
                self.walls_sort();
                return true;
            }
            "view_all" => {
                self.walls_view(false);
                return true;
            }
            "view_favs" => {
                self.walls_view(true);
                return true;
            }
            "search" => {
                self.st.walls.typing = !self.st.walls.typing;
                self.dirty(&SKind::Modal);
                return true;
            }
            "dir_auto" => {
                s.wall_dir.clear();
                self.dirty(&SKind::Modal);
                return true;
            }
            "fit" => s.wall_fit = next_of(FITS, &s.wall_fit).into(),
            "tone" => s.wall_tone = next_of(TONES, &s.wall_tone).into(),
            "accent" => s.wall_accent = !s.wall_accent,
            "scheme" => s.wall_scheme = next_of(&SCHEMES, &s.wall_scheme).into(),
            k if crate::schemeprev::kind_of(k).is_some() => s.wall_scheme = crate::schemeprev::kind_of(k).unwrap_or("tonal").into(),
            _ => return false,
        }
        self.settings_changed();
        true
    }
}

#[cfg(test)]
mod tests {
    use neri_px::gfx::Img;
    #[test]
    fn the_transition_steps_follow_the_old_smooth_threshold() {
        use crate::wall::{step, STEPS, TRANSITION};
        use std::time::Duration;
        assert_eq!(step(Duration::ZERO), 0);
        assert_eq!(step(TRANSITION), STEPS);
        assert_eq!(step(TRANSITION * 3), STEPS);
        for ms in (0..700).step_by(7) {
            let k = ms as f32 / 700.0;
            let stp = step(Duration::from_millis(ms));
            for b in 0..16u32 {
                // the old test: the old picture stays where b/16 >= k
                assert_eq!(b as f32 / 16.0 >= k, b >= stp, "ms {ms} b {b}");
            }
        }
    }

    #[test]
    fn shrink_odd_sizes() {
        for (w, h) in [(4000, 3), (3, 4000), (1, 1), (1920, 1080), (641, 2)] {
            let img = Img { w, h, px: vec![0xff10_2030; (w * h) as usize] };
            let s = super::shrink(&img, 640);
            assert!(s.w >= 1 && s.h >= 1 && s.w <= 640 && s.h <= 640 && s.px.len() == (s.w * s.h) as usize);
            assert_eq!(s.px[0], 0xff10_2030);
        }
    }

    /// картинка из долей: (доля, цвет); остальное — почти чёрное
    fn pic(parts: &[(f32, [u8; 3])]) -> image::RgbaImage {
        let n = 64usize;
        let mut img = image::RgbaImage::from_pixel(n as u32, n as u32, image::Rgba([8, 8, 10, 255]));
        let mut at = 0usize;
        for (share, c) in parts {
            let cells = (share * (n * n) as f32) as usize;
            for k in at..(at + cells).min(n * n) {
                img.put_pixel((k % n) as u32, (k / n) as u32, image::Rgba([c[0], c[1], c[2], 255]));
            }
            at += cells;
        }
        img
    }

    /// тон результата в градусах
    fn hue_of(c: u32) -> f32 {
        let (r, g, b) = (((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        super::hue(r, g, b, mx, mn)
    }

    /// закат с розовым облаком: широкое тусклое сине-серое небо не должно перевесить малое яркое облако
    /// (раньше акцентом получался синий)
    #[test]
    fn a_small_vivid_cloud_beats_a_wide_dull_sky() {
        let img = pic(&[(0.45, [88, 106, 140]), (0.14, [242, 112, 150]), (0.20, [120, 90, 150])]);
        for scheme in ["tonal", "content", "vibrant"] {
            let h = hue_of(super::dominant(&img, scheme).expect("a colour"));
            assert!(!(150.0..290.0).contains(&h), "{scheme}: hue {h} is the dull sky's blue, not the cloud");
        }
    }

    #[test]
    fn plain_colours_stay_themselves() {
        let red = hue_of(super::dominant(&pic(&[(0.9, [200, 20, 50])]), "tonal").unwrap());
        assert!(red < 12.0 || red > 340.0, "red came out as {red}");
        let green = hue_of(super::dominant(&pic(&[(0.9, [60, 180, 80])]), "tonal").unwrap());
        assert!((100.0..150.0).contains(&green), "green came out as {green}");
    }

    /// серое — цвета нет; бледное, но цветное (кожа, песок) — цвет есть
    #[test]
    fn grey_gives_nothing_and_soft_colours_still_give_something() {
        assert!(super::dominant(&pic(&[(0.5, [120, 120, 120]), (0.5, [200, 200, 200])]), "tonal").is_none());
        assert!(super::dominant(&pic(&[(0.0, [0, 0, 0])]), "tonal").is_none());
        let skin = super::dominant(&pic(&[(0.9, [190, 160, 140])]), "tonal").expect("soft colour");
        let h = hue_of(skin);
        assert!((10.0..45.0).contains(&h), "skin tone came out as hue {h}");
    }

    /// один ответ на одну картинку, и схема действительно меняет насыщенность
    #[test]
    fn the_answer_is_stable_and_the_scheme_matters() {
        let img = pic(&[(0.4, [60, 130, 200]), (0.2, [220, 90, 60])]);
        assert_eq!(super::dominant(&img, "tonal"), super::dominant(&img, "tonal"));
        let sat = |c: u32| {
            let (r, g, b) = (((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32);
            (r.max(g).max(b) - r.min(g).min(b)) / r.max(g).max(b)
        };
        assert!(sat(super::dominant(&img, "muted").unwrap()) < sat(super::dominant(&img, "vibrant").unwrap()));
        assert!(sat(super::dominant(&img, "mono").unwrap()) < 0.12);
    }

    /// `NERI_TEST_WALL=/a.png cargo test --release -p neri-shell prepare_speed -- --ignored --nocapture`: the whole preparation of one wallpaper for a 1080p screen, with the owner's settings (accent on)
    #[test]
    #[ignore]
    fn prepare_speed() {
        let Ok(path) = std::env::var("NERI_TEST_WALL") else { return };
        let mut set = crate::config::Settings::default();
        set.wall_accent = std::env::var("NERI_TEST_ACCENT").map_or(true, |v| v != "0");
        let th = crate::theme::Theme::new(0xa78bfa, 0.0, 0.5, 0.0, 0.0, false);
        for p in path.split(':') {
            let job = super::Job::new(&set, &th, 1920, 1080, Some(std::path::PathBuf::from(p)));
            let _ = super::prepare(&job);
            let t = std::time::Instant::now();
            let (img, acc) = super::prepare(&job);
            println!("{}: prepare {:.0} ms ({} {})", std::path::Path::new(p).file_name().unwrap().to_string_lossy(), t.elapsed().as_secs_f32() * 1000.0, img.is_some(), acc.is_some());
        }
    }

    /// `NERI_TEST_WALL=/a.png:/b.png cargo test --release -p neri-shell screen_copy_speed -- --ignored --nocapture`: a full decode against the screen-sized copy (first read, then cached)
    #[test]
    #[ignore]
    fn screen_copy_speed() {
        let Ok(path) = std::env::var("NERI_TEST_WALL") else { return };
        for p in path.split(':') {
            let p = std::path::Path::new(p);
            let t = std::time::Instant::now();
            let full = super::open_any(p).map(|i| (i.width(), i.height()));
            let t_full = t.elapsed().as_secs_f32() * 1000.0;
            let t = std::time::Instant::now();
            let first = super::screen_copy(p, 1920).map(|i| (i.width(), i.height()));
            let t_first = t.elapsed().as_secs_f32() * 1000.0;
            let t = std::time::Instant::now();
            let again = super::screen_copy(p, 1920).map(|i| (i.width(), i.height()));
            let t_again = t.elapsed().as_secs_f32() * 1000.0;
            println!("{}: full decode {:?} {t_full:.0} ms; screen copy first {first:?} {t_first:.0} ms, cached {again:?} {t_again:.0} ms", p.file_name().unwrap().to_string_lossy(), full.ok());
        }
    }

    /// `NERI_TEST_WALL=/path/a.png cargo test -p neri-shell live_wallpaper -- --ignored --nocapture`: что выбрано для настоящей картинки
    #[test]
    #[ignore]
    fn live_wallpaper() {
        let Ok(path) = std::env::var("NERI_TEST_WALL") else { return };
        for p in path.split(':') {
            let Ok(src) = super::open_any(std::path::Path::new(p)) else {
                println!("{p}: unreadable");
                continue;
            };
            let src = src.to_rgba8();
            let small = image::imageops::thumbnail(&src, 64, 64);
            let show = |s: &str| super::dominant(&small, s).map(|c| format!("#{c:06x}")).unwrap_or_else(|| "none".into());
            println!("{p}: tonal {} vibrant {} content {} muted {}", show("tonal"), show("vibrant"), show("content"), show("muted"));
        }
    }
}

#[cfg(test)]
mod probe_tests {
    use super::*;

    #[test]
    fn only_a_real_readable_picture_may_become_the_wallpaper() {
        let d = neri_px::paths::private_tmp("wall-probe").unwrap();
        image::RgbaImage::from_pixel(40, 30, image::Rgba([1, 2, 3, 255])).save(d.join("ok.png")).unwrap();
        assert_eq!(probe(&d.join("ok.png")), Ok((40, 30)));
        // the extension says png, the content is a text: it cannot be read
        // PW-1: the name says jpg, the content is a png: it is a good picture, and it must load (it used to pass the check and then fail to decode)
        let png = d.join("png-named.jpg");
        image::RgbaImage::from_pixel(40, 30, image::Rgba([9, 8, 7, 255])).save_with_format(&png, image::ImageFormat::Png).unwrap();
        assert_eq!(probe(&png), Ok((40, 30)));
        let got = open_any(&png).expect("a PNG saved as .jpg loads by its content");
        assert_eq!((got.width(), got.height()), (40, 30));
        std::fs::write(d.join("fake.png"), "this is not a picture").unwrap();
        assert!(probe(&d.join("fake.png")).is_err());
        // zero bytes
        std::fs::write(d.join("zero.jpg"), "").unwrap();
        assert!(probe(&d.join("zero.jpg")).is_err());
        // missing, a folder, a format the shell does not read
        assert!(probe(&d.join("gone.png")).is_err());
        assert!(probe(&d).is_err());
        std::fs::write(d.join("pic.avif"), "x").unwrap();
        assert!(probe(&d.join("pic.avif")).is_err());
        crate::config::rm_dir(&d);
    }
}

#[cfg(test)]
mod orientation_tests {
    #[test]
    fn a_picture_beyond_the_ceiling_is_refused_with_its_size() {
        assert!(size_ok(7680, 4320).is_ok(), "8K");
        assert!(size_ok(8192, 8192).is_ok(), "67 megapixels: inside");
        assert!(size_ok(11000, 4000).is_ok(), "an ultra-wide panorama of 44 megapixels");
        let e = size_ok(16384, 9216).unwrap_err();
        assert!(e.contains("16384") && e.contains("80"), "{e}");
        assert!(size_ok(40000, 100).is_err(), "a side beyond 32768");
    }

    use super::*;

    /// a JPEG that is 60 wide and 20 tall in storage, with an EXIF Orientation tag of 6 («turn 90° clockwise to see it»): upright it is 20 x 60
    fn sideways_jpeg(path: &Path, tag: u8) {
        let mut buf = vec![];
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(60, 20, image::Rgb([200, 30, 30]))).write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Jpeg).unwrap();
        // APP1 Exif segment, big-endian TIFF, one IFD entry: Orientation (0x0112), SHORT, 1 value
        let mut exif: Vec<u8> = b"Exif\0\0MM\0\x2a\0\0\0\x08".to_vec();
        exif.extend([0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, tag, 0, 0, 0, 0, 0, 0]);
        let len = (exif.len() + 2) as u16;
        let mut out = vec![0xff, 0xd8, 0xff, 0xe1];
        out.extend(len.to_be_bytes());
        out.extend(exif);
        out.extend(&buf[2..]);
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn a_photo_stored_sideways_is_turned_upright() {
        let d = neri_px::paths::private_tmp("wall-orient").unwrap();
        sideways_jpeg(&d.join("side.jpg"), 6);
        let o = orientation_of(&d.join("side.jpg"));
        assert_eq!(o, image::metadata::Orientation::Rotate90);
        let img = upright(image::open(d.join("side.jpg")).unwrap(), o);
        assert_eq!((img.width(), img.height()), (20, 60), "upright it is tall");
        // no tag: left as it is
        sideways_jpeg(&d.join("plain.jpg"), 1);
        assert_eq!(orientation_of(&d.join("plain.jpg")), image::metadata::Orientation::NoTransforms);
        crate::config::rm_dir(&d);
    }

    #[test]
    fn the_orbit_fade_is_smooth_and_the_pixel_one_keeps_its_steps() {
        let mut st = crate::app::State::new(crate::config::Settings::default(), Default::default());
        st.wall_changed = std::time::Instant::now();
        // not Orbit (the default look is Orbit now): the sixteen steps of the dither
        st.set.set_look("pixel");
        assert_eq!(crate::wall::phase(&st).1, crate::wall::STEPS);
        st.set.set_look("orbit");
        let (k, total) = crate::wall::phase(&st);
        assert!(total > crate::wall::STEPS, "one picture per frame: {total}");
        assert!(k <= 1, "just begun");
        // long after: finished, and with animations off the first picture is the finished one
        st.wall_changed = std::time::Instant::now() - std::time::Duration::from_secs(5);
        let (k, total) = crate::wall::phase(&st);
        assert_eq!(k, total);
        st.set.animations = false;
        assert_eq!(crate::wall::phase(&st), (1, 1));
    }
}
