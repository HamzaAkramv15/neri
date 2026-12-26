// Выбор обоев (Modal::Walls, #11): сетка миниатюр папки обоев (wallDir; пусто — ~/Pictures/Wallpapers,
// папка текущих обоев или ~/Pictures), первая клетка — пиксельные из палитры. Папку читает одна
// нить, миниатюры — другая, через общий с neri-files кеш (neri-px icons::thumb): сперва видимые
// строки, потом по две соседних, в памяти — не больше нескольких десятков. Щелчок ставит обои и
// возвращает в настройки, если выбор открыли оттуда; закрылся — миниатюры отпущены.

use crate::app::{App, Modal, Msg, SKind, State};
use crate::config;
use crate::font::PX;
use crate::gfx::{Img, R};
use crate::ui::{Act, Cur, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};

/// размер для `shot walls` (на деле колода — во весь экран)
pub const SIZE: (i32, i32) = (1280, 720);
/// карт по бокам от передней; рука — 2·hand()+1
static HAND_N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(4);
/// cards each side of the front one (the setting `wallHand`, read when the deck opens)
fn hand() -> usize {
    HAND_N.load(std::sync::atomic::Ordering::Relaxed)
}
/// PgUp/PgDn листают на целую руку
fn page() -> usize {
    2 * hand() + 1
}
/// карта 16:9
const TW: i32 = 540;
const TH: i32 = 310;
/// больше картинок из одной папки не показываем
const MAX: usize = 500;
/// строк про запас сверху и снизу видимых
const SPARE: usize = 4;

/// очередь нити миниатюр: первая видимая строка, что уже сделано, пора ли выйти
struct Q {
    top: usize,
    have: Vec<bool>,
    stop: bool,
}

struct Worker(Arc<(Mutex<Q>, Condvar)>);

impl Drop for Worker {
    fn drop(&mut self) {
        if let Ok(mut q) = self.0 .0.lock() {
            q.stop = true;
        }
        self.0 .1.notify_all();
    }
}

/// кому достанется выбранная картинка
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    #[default]
    Desktop,
    Login,
    Both,
}

/// the colours shown and committed for card `i`: the swatch picked by hand among the picture's palette, else the palette's own accent; with the
/// palette's second colour
pub fn chosen(wl: &Walls, i: usize) -> Option<crate::wallpal::Colours> {
    let p = wl.pals.get(&i)?;
    let second = p.secondary.map(crate::wallpal::pack_rgb);
    match wl.swatch_pick.get(&i).and_then(|k| p.swatches.get(*k)) {
        Some(sw) => Some((crate::wallpal::accent_from_swatch(*sw), second)),
        None => p.accent.map(|a| (crate::wallpal::pack_rgb(a), second)),
    }
}

#[derive(Default)]
pub struct Walls {
    /// для: стол, вход или оба (переживает повторное открытие выбора)
    pub target: Target,
    /// номер открытия: ответы прошлого открытия выбрасываются
    pub gen: u64,
    pub dir: PathBuf,
    /// клетки: 0 — пиксельные из палитры (state/neri/wallpaper.png), дальше картинки папки; пусто,
    /// пока нить читает папку. Тот же список у нити миниатюр
    pub tiles: Arc<[PathBuf]>,
    pub thumbs: HashMap<usize, Option<Rc<Img>>>,
    /// акцент, который дала бы картинка (DH1): считается по миниатюре, пока выбор открыт; None — серая, акцент не сменится
    pub pals: HashMap<usize, crate::wallpal::Palette>,
    /// the swatch of the palette picked by hand for a card (its number in the row under «поставить обои»); none: the palette's own accent
    pub swatch_pick: HashMap<usize, usize>,
    /// какая карточка сейчас показана на столе
    pub previewing: Option<usize>,
    /// пробел: колода отходит в сторону, видны только обои (ещё пробел или Esc — назад)
    pub peek: bool,
    /// эта карта только что поставлена: на ней и в шапке — «✓ поставлено»
    pub set_now: Option<usize>,
    /// когда её поставили: короткое празднование на карте (кольца и полоса света, SET_FX)
    pub set_at: Option<std::time::Instant>,
    /// рука скользит: на сколько карт сдвинулась передняя и когда (рисование доводит до места за SLIDE)
    pub slide: Option<Slide>,
    /// the drawn cards (bitmap per card, with the signature of what it shows); redrawn only when that changes
    pub cards: std::cell::RefCell<HashMap<usize, (u64, Rc<Bmp>)>>,
    /// когда колода открылась (рука поднимается снизу пружиной, Motion::deck_rise)
    pub opened: Option<std::time::Instant>,
    /// когда начали закрывать: рука уходит вниз, верх — вверх, свои обои возвращаются (LEAVE), потом окно закрывается
    pub leaving: Option<std::time::Instant>,
    /// клетка под клавиатурой
    pub cur: usize,
    /// the accent every card would lead the desktop with, read ahead on a quiet thread (None inside: grey); feeds the ribbon
    pub accents: HashMap<usize, Option<u32>>,
    /// search by name (typed after `/`), whether the keys are going into it, and the favourites-only view
    pub query: String,
    pub typing: bool,
    pub favs_only: bool,
    /// the folder has been listed at least once in this opening (a new listing then does not raise the hand again)
    pub listed: bool,
    /// how long the hand takes to slide to the next card (the setting `wallSlide`, ms; copied when the deck opens)
    pub slide_ms: u64,
    /// первая видимая строка
    pub top: usize,
    /// открыт из настроек: туда и вернуться
    pub back: bool,
    /// сколько картинок не поместилось в MAX
    pub more: usize,
    /// сколько файлов в форматах, которые шелл не читает (avif, heic, gif…): их нет в колоде, и это сказано в шапке
    pub skipped: usize,
    /// есть neri-files: «папка…» и «другой файл…» спрашивают его окно выбора
    pub pick: bool,
    worker: Option<Worker>,
}

/// папка обоев: своя из настроек (wallDir), иначе Wallpapers в «Изображениях», папка текущих
/// обоев, сами «Изображения», дом. Трогает диск (сетевая папка может думать): только в нити
fn dir(wall_dir: &str, cur: Option<&Path>) -> PathBuf {
    let own = neri_px::paths::expand(wall_dir);
    if !wall_dir.trim().is_empty() && own.is_dir() {
        return own;
    }
    let pics = Some(neri_px::paths::pictures()).filter(|d| d.is_dir()).unwrap_or_else(|| config::home().join("Pictures"));
    if let Some(d) = ["Wallpapers", "wallpapers", "Wallpaper", "wallpaper"].iter().map(|n| pics.join(n)).find(|d| d.is_dir()) {
        return d;
    }
    if let Some(d) = cur.and_then(Path::parent).map(Path::to_path_buf).filter(|d| d.is_dir()) {
        return d;
    }
    if pics.is_dir() {
        pics
    } else {
        config::home()
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// картинки папки, которые шелл декодирует сам (без скрытых), по имени «естественно»; сколько
/// отброшено сверх MAX и сколько файлов в форматах, которые шелл не читает (K-11, W-3: раньше они молча не показывались)
fn list(dir: &Path, sort: &str, f: &Filter) -> (Vec<PathBuf>, usize, usize) {
    let skipped = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| !file_name(p).starts_with('.') && p.is_file() && p.extension().is_some_and(|e| crate::wall::OTHER_IMAGES.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))).count())
        .unwrap_or(0);
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| !file_name(p).starts_with('.') && crate::wall::decodable(p) && p.is_file()).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| neri_px::paths::natural(&file_name(a), &file_name(b)));
    if f.favs_only {
        v.retain(|p| f.favs.iter().any(|x| Path::new(x) == p.as_path()));
    }
    let q = neri_px::matchx::words(&f.query);
    if !q.is_empty() {
        v.retain(|p| neri_px::matchx::all_words_in(&file_name(p).to_lowercase(), &q));
    }
    if sort == "hue" {
        crate::wallcolour::sort_by_hue(&mut v, &f.scheme);
    }
    if sort == "new" {
        // новые первыми: время изменения файла
        let t = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        v.sort_by_key(|p| std::cmp::Reverse(t(p)));
    }
    let more = v.len().saturating_sub(MAX);
    v.truncate(MAX);
    (v, more, skipped)
}

/// what the deck shows of the folder: only the favourites, only names with the query, and the palette mode the colour sort reads
#[derive(Clone, Default)]
pub struct Filter {
    pub favs: Vec<String>,
    pub favs_only: bool,
    pub query: String,
    pub scheme: String,
}

/// клетки строк top.. (видимых) и по spare строк сверху и снизу
/// карты вокруг передней по кругу (за последней — первая): сначала сама передняя, потом по одной с каждой стороны.
/// Каждая — один раз, даже если в папке меньше карт, чем в руке
fn ring(center: usize, n: usize, reach: usize) -> Vec<usize> {
    if n == 0 {
        return vec![];
    }
    let mut v = vec![center % n];
    for d in 1..=reach.min(n) {
        for i in [(center + d) % n, (center + n - d % n) % n] {
            if !v.contains(&i) {
                v.push(i);
            }
        }
    }
    v
}

/// сколько карт рука показывает слева и справа от передней (по кругу, без повторов в маленькой папке)
fn reach_lr(n: usize) -> (usize, usize) {
    if n == 0 {
        return (0, 0);
    }
    let left = hand().min((n - 1) / 2);
    (left, hand().min(n - 1 - left))
}

/// миниатюра под клетку: обрезка по центру до 16:9 и уменьшение ровно до размера окна клетки
fn make(p: &Path) -> Option<Img> {
    let mtime = std::fs::metadata(p).ok()?.mtime();
    let t = crate::icons::thumb(p, mtime, 192)?;
    // K-11 (W-2): the card shows the photo the way the wallpaper will be (upright)
    let o = crate::wall::orientation_of(p);
    let t = if o == image::metadata::Orientation::NoTransforms { t } else { crate::wall::upright(image::DynamicImage::ImageRgba8(t), o).to_rgba8() };
    let (w, h) = ((TW - 6) as u32, (TH - 6) as u32);
    // наибольший кусок с пропорциями клетки, как обои «заполнить»
    let (x, y, cw, ch) = crate::wall::cover_rect(t.width(), t.height(), w, h);
    let crop = image::imageops::crop_imm(&t, x, y, cw, ch).to_image();
    let r = image::imageops::resize(&crop, w, h, image::imageops::FilterType::Triangle);
    Some(crate::icons::from_rgba(&r))
}

/// нить миниатюр: берёт несделанную клетку (видимые строки, потом запасные), ждёт, когда окно
/// сдвинут; send — отдать готовую (false — получателя нет, выйти)
/// the palette of a card is made here, next to the thumbnail (about 30 ms each): on the drawing thread it made the deck hitch once per arriving card
fn spawn(tiles: Arc<[PathBuf]>, q: Arc<(Mutex<Q>, Condvar)>, scheme: String, send: impl Fn(usize, Option<Img>, Option<crate::wallpal::Palette>) -> bool + Send + 'static) {
    let _ = std::thread::Builder::new().name("walls".into()).spawn(move || {
        crate::wall::lower_priority();
        let mut warmed: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut made = 0;
        loop {
            let i = {
                let (m, cv) = &*q;
                let Ok(mut g) = m.lock() else { return };
                loop {
                    if g.stop {
                        neri_px::trim_heap();
                        return;
                    }
                    let (front, n) = (g.top, tiles.len());
                    if let Some(i) = ring(front, n, hand() + SPARE).into_iter().find(|&i| !g.have[i]) {
                        g.have[i] = true;
                        break i;
                    }
                    // all thumbnails of the hand are made: warm the screen-sized copy of one more card around the front one (so that trying it on the
                    // desktop does not have to decode a 4K picture), then look again: a newly wanted thumbnail always comes first
                    if let Some(i) = ring(front, n, hand() + SPARE).into_iter().find(|&i| i > 0 && !warmed.contains(&i)) {
                        warmed.insert(i);
                        drop(g);
                        let _ = crate::wall::screen_copy(&tiles[i], crate::wall::NEED_LONG.load(std::sync::atomic::Ordering::Relaxed));
                        let Ok(again) = m.lock() else { return };
                        g = again;
                        continue;
                    }
                    // делать нечего: память больших декодов — системе, пока ждём
                    if made > 0 {
                        made = 0;
                        neri_px::trim_heap();
                    }
                    let Ok(n) = cv.wait(g) else { return };
                    g = n;
                }
            };
            let img = make(&tiles[i]);
            let pal = img.as_ref().map(|im| crate::wallpal::palette_of_img(im, &scheme));
            if !send(i, img, pal) {
                return;
            }
            made += 1;
            if made % 8 == 0 {
                neri_px::trim_heap();
            }
        }
    });
}

/// тема, которую дала бы картинка (её акцент), или нынешняя, если акцента нет
fn card_theme(st: &State, acc: Option<crate::wallpal::Colours>) -> neri_px::theme::Theme {
    match acc {
        Some((a, a2)) => {
            let mut t = neri_px::theme::Theme::new(a, st.set.tint, st.set.glass, st.set.lift, st.set.inner, st.set.light);
            // the palette's second colour is the theme's `bright` role (ember), as when the wallpaper is set
            if let Some(b) = a2 {
                t.ember = crate::gfx::C::hex(b & 0xff_ffff);
            }
            t
        }
        None => st.t,
    }
}

/// card bitmap (drawn once upright, then turned and scaled onto the arc): size at the front card's scale
const CARD_W: i32 = 236;
const CARD_PAD: i32 = 8;
const PIC_H: i32 = 124;
const ROW_H: i32 = 22;
const CARD_H: i32 = CARD_PAD + PIC_H + 8 + 5 * ROW_H + 6 + 20 + 18 + CARD_PAD;

/// a drawn card: premultiplied ARGB, CARD_W x CARD_H
pub struct Bmp {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
    /// the card's silhouette in the shadow colour (empty with the shadow off)
    pub sh: Vec<u32>,
}

/// where one card of the hand stands: centre, turn (radians, clockwise), scale of the bitmap, and how far in front it is (0..1)
struct Fan {
    cx: i32,
    cy: i32,
    angle: f32,
    scale: f32,
}

/// the hand: cards sit on a circle whose centre is far below the screen and are turned to face along it; the front one is
/// bigger and lifted. `df` is the card's place relative to the front (fractional while the hand slides)
fn fan(df: f32, w: i32, h: i32, card: f32) -> Fan {
    let u = (w as f32 / 1920.0).min(h as f32 / 1200.0).clamp(0.55, 1.3);
    let pivot_y = h as f32 + 1650.0 * u;
    let hand_r = 1846.0 * u;
    let ad = df.abs();
    let near = (1.0 - ad).max(0.0);
    let theta = df.signum() * (ad.min(1.0) * 204.0 * u + (ad - 1.0).max(0.0) * 132.0 * u) / hand_r;
    let r = hand_r + 66.0 * u * near;
    Fan {
        cx: (w as f32 / 2.0 + r * theta.sin()).round() as i32,
        cy: (pivot_y - r * theta.cos()).round() as i32,
        angle: theta,
        scale: 0.9 * u * card / (CARD_W as f32 / 212.0) * (1.0 + 0.22 * near),
    }
}

/// the value a surface uses: its own unless it is -1 (follow the global one), or the global one when the person forces it everywhere
/// (`global_wins`). Same signature as the shared resolver (overrides.rs) that is to replace this copy when it lands
/// one flat plate under a card's contents (the single place that decides how a card surface is drawn)
fn plate(cv: &mut crate::gfx::Canvas, r: R, th: &neri_px::theme::Theme) {
    cv.fill(r, crate::gfx::C(0xff00_0000 | th.surface.0 & 0xff_ffff));
    cv.outline(r, th.border, 1);
}

/// clear the corners of a card outside a quarter circle of `r` px (premultiplied, so clear is 0)
fn round_corners(px: &mut [u32], w: i32, h: i32, r: i32) {
    let r = r.min(w / 2).min(h / 2);
    for j in 0..r {
        for i in 0..r {
            // distance of the pixel centre from the corner circle's centre
            let (dx, dy) = ((r - i) as f32 - 0.5, (r - j) as f32 - 0.5);
            if dx * dx + dy * dy > (r * r) as f32 {
                for (x, y) in [(i, j), (w - 1 - i, j), (i, h - 1 - j), (w - 1 - i, h - 1 - j)] {
                    px[(y * w + x) as usize] = 0;
                }
            }
        }
    }
}

/// Orbit card: picture, name, five colour dots (no table of codes: the colours are read from the dots and the desktop behind the deck)
const O_PIC_H: i32 = 124;
const O_DOT: i32 = 10;
const O_CARD_H: i32 = CARD_PAD + O_PIC_H + 10 + 18 + 8 + O_DOT + 12;

/// round the corners of `r` inside a premultiplied bitmap of width `w`, anti-aliased: the pixels outside the arc fade out by their coverage
fn round_mask(px: &mut [u32], w: i32, r: R, rad: i32) {
    let rad = rad.min(r.w / 2).min(r.h / 2).max(0);
    for j in 0..rad {
        for i in 0..rad {
            let (dx, dy) = ((rad - i) as f32 - 0.5, (rad - j) as f32 - 0.5);
            let cov = (rad as f32 - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if cov >= 1.0 {
                continue;
            }
            for (x, y) in [(r.x + i, r.y + j), (r.right() - 1 - i, r.y + j), (r.x + i, r.bottom() - 1 - j), (r.right() - 1 - i, r.bottom() - 1 - j)] {
                let q = &mut px[(y * w + x) as usize];
                *q = crate::gfx::scale_premul(*q, cov);
            }
        }
    }
}

/// the Orbit card of the deck: a glass-toned plate with round corners, the picture with round corners, the name, the extension and the five
/// colours the picture would give the desktop; a card whose picture is still being made is a quiet skeleton
#[allow(clippy::too_many_arguments)]
fn card_bmp_orbit(wl: &Walls, i: usize, f: &mut crate::font::Fonts, tr: fn(&str) -> &str, th: &neri_px::theme::Theme, name: &str, thumb: Option<Option<&Img>>, on: bool, fav: bool, radius: i32) -> Rc<Bmp> {
    use std::hash::{Hash, Hasher};
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    (radius, 1u8).hash(&mut hs);
    (name, thumb.is_some(), thumb.flatten().is_some(), on, fav, tr("сейчас"), th.bg.0, th.surface.0, th.red.0, th.ember.0, th.text.0, th.border.0).hash(&mut hs);
    let sig = hs.finish();
    if let Some((s, b)) = wl.cards.borrow().get(&i) {
        if *s == sig {
            return b.clone();
        }
    }
    let mut px = vec![0u32; (CARD_W * O_CARD_H) as usize];
    let pic = R::new(CARD_PAD, CARD_PAD, CARD_W - 2 * CARD_PAD, O_PIC_H);
    let inner = (radius - CARD_PAD / 2).max(3);
    // the picture is drawn on its own, rounded, then laid on the plate (rounding it in place would cut holes in the plate)
    let mut ppx = vec![0u32; (pic.w * pic.h) as usize];
    {
        let mut cv = crate::gfx::Canvas::new(&mut ppx, pic.w, pic.h);
        let all = R::new(0, 0, pic.w, pic.h);
        match thumb {
            Some(Some(img)) => cv.image_scaled(img, all, 1.0),
            Some(None) => {
                // the states kit's anatomy in small: a tinted round tile with a line glyph, the sentence under it
                cv.fill(all, th.bg);
                let side = 40;
                let tile = R::new((pic.w - side) / 2, (pic.h - side - 26) / 2, side, side);
                cv.rounded(tile, side / 3, th.warn.alpha(0.15));
                cv.round_outline(tile, side / 3, th.warn.alpha(0.5));
                if !cv.icon_st("warning", tile, 22, th.warn, neri_px::vicon::St::FULL) {
                    cv.icon_in("warning", tile, 2, th.warn);
                }
                cv.text_center(f, PX, R::new(4, tile.bottom() + 8, pic.w - 8, 20), tr("не читается"), th.text_dim);
            }
            None => cv.fill(all, th.bg),
        }
    }
    round_mask(&mut ppx, pic.w, R::new(0, 0, pic.w, pic.h), inner);
    {
        let mut cv = crate::gfx::Canvas::new(&mut px, CARD_W, O_CARD_H);
        cv.fill(R::new(0, 0, CARD_W, O_CARD_H), crate::gfx::C(0xff00_0000 | th.surface.0 & 0xff_ffff));
        cv.outline(R::new(0, 0, CARD_W, O_CARD_H), th.border, 1);
        cv.image(&Img { w: pic.w, h: pic.h, px: ppx }, pic.x, pic.y, 1.0);
        if thumb.is_none() {
            // skeleton: two bars where the name and the colours will be
            cv.fill(R::new(CARD_PAD, pic.bottom() + 12, pic.w * 3 / 5, 10), th.border.alpha(0.6));
            cv.fill(R::new(CARD_PAD, pic.bottom() + 34, pic.w / 4, 8), th.border.alpha(0.4));
        }
    }
    {
        let mut cv = crate::gfx::Canvas::new(&mut px, CARD_W, O_CARD_H);
        if on {
            let label = tr("сейчас").to_string();
            let lw = f.width(PX, &label) + 18;
            let br = R::new(pic.x + 8, pic.bottom() - 26, lw, 20);
            cv.fill(br, th.red);
            cv.text_in(f, PX, R::new(br.x + 9, br.y + 1, lw, 18), &label, th.on_accent);
        }
        if fav {
            const H: [&str; 6] = [" ## ## ", "#######", "#######", " ##### ", "  ###  ", "   #   "];
            for (j, row) in H.iter().enumerate() {
                for (k, ch) in row.chars().enumerate() {
                    if ch == '#' {
                        cv.fill(R::new(pic.right() - 24 + k as i32 * 2, pic.y + 8 + j as i32 * 2, 2, 2), th.red);
                    }
                }
            }
        }
        if thumb.is_some() {
            let y = pic.bottom() + 10;
            let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
            let ew = f.width(PX, &ext);
            let el = f.elide(PX, name, pic.w - ew - 10);
            cv.text_in(f, PX, R::new(pic.x, y, pic.w - ew - 8, 18), &el, th.text_hi);
            cv.text_in(f, PX, R::new(pic.right() - ew, y, ew + 2, 18), &ext, th.text_dim);
            for (k, c) in [th.bg, th.surface, th.red, th.ember, th.text].into_iter().enumerate() {
                let d = R::new(pic.x + k as i32 * (O_DOT + 6), y + 18 + 8, O_DOT, O_DOT);
                cv.rounded(d, O_DOT / 2, crate::gfx::C(0xff00_0000 | c.0 & 0xff_ffff));
                cv.round_outline(d, O_DOT / 2, th.border);
            }
        }
    }
    // the dots and the badge are square: round the dots and the whole card last
    round_mask(&mut px, CARD_W, R::new(0, 0, CARD_W, O_CARD_H), radius);
    let b = Rc::new(Bmp { w: CARD_W, h: O_CARD_H, px, sh: vec![] });
    wl.cards.borrow_mut().insert(i, (sig, b.clone()));
    b
}

/// how far below its place the `k`-th card from the front still is while the deck opens (px), and how visible it is already: every card follows the
/// deck's spring `STAGGER_MS` later than the one before it (the shared stagger), the front card first
fn stagger_rise(st: &State, wl: &Walls, k: usize, ui: &mut Ui) -> (i32, f32) {
    let Some(at) = wl.opened.filter(|_| st.set.anim()) else { return (0, 1.0) };
    let m = crate::orbitkit::motion(st, "windows", neri_px::motion::Group::Window);
    let el = (at.elapsed().as_secs_f32() - m.stagger(k, neri_px::motion::Group::Window) / 1000.0).max(0.0);
    let e = m.deck_rise(el);
    if e < 0.997 {
        ui.anim = true;
    }
    (((1.0 - e) * RISE_PX) as i32, e.clamp(0.0, 1.0))
}
/// how far below its place a card starts when the deck opens
const RISE_PX: f32 = 320.0;

/// the Orbit hand: cards stand in one straight row on the bottom edge, the front one larger and lifted, the others smaller and fainter the
/// further they are; `df` is the place relative to the front (fractional while the hand slides). Returns the place and the card's alpha
fn flat(df: f32, w: i32, h: i32, card: f32, bh: i32) -> (Fan, f32) {
    let u = (w as f32 / 1920.0).min(h as f32 / 1080.0).clamp(0.55, 1.3);
    let ad = df.abs();
    let near = (1.0 - ad).max(0.0);
    let base = 1.35 * u * card / (CARD_W as f32 / 212.0);
    let side = base * (1.0 - 0.1 * ad.min(2.0) / 2.0) * 0.9;
    let scale = side + (base * 1.16 - side) * near;
    let (cw_f, cw_s) = (CARD_W as f32 * base * 1.16, CARD_W as f32 * base * 0.9);
    let gap = 18.0 * u;
    let d1 = (cw_f + cw_s) / 2.0 + gap;
    let d2 = cw_s * 0.95 + gap;
    let x = df.signum() * (ad.min(1.0) * d1 + (ad - 1.0).max(0.0) * d2);
    let bottom = h as f32 - 36.0 * u - 12.0 * u * near;
    (Fan { cx: (w as f32 / 2.0 + x).round() as i32, cy: (bottom - bh as f32 * scale / 2.0).round() as i32, angle: 0.0, scale }, 1.0 - 0.42 * (ad.min(2.5) / 2.5))
}

/// the card's bitmap, from the cache while nothing it shows has changed
#[allow(clippy::too_many_arguments)]
fn card_bmp(wl: &Walls, i: usize, f: &mut crate::font::Fonts, tr: fn(&str) -> &str, th: &neri_px::theme::Theme, name: &str, thumb: Option<Option<&Img>>, on: bool, fav: bool, radius: i32, shadow: bool) -> Rc<Bmp> {
    use std::hash::{Hash, Hasher};
    let mut hs = std::collections::hash_map::DefaultHasher::new();
    (radius, shadow).hash(&mut hs);
    (name, thumb.is_some(), thumb.flatten().is_some(), on, fav, tr("фон"), th.bg.0, th.surface.0, th.red.0, th.ember.0, th.text.0, th.border.0).hash(&mut hs);
    let sig = hs.finish();
    if let Some((s, b)) = wl.cards.borrow().get(&i) {
        if *s == sig {
            return b.clone();
        }
    }
    let mut px = vec![0u32; (CARD_W * CARD_H) as usize];
    {
        let mut cv = crate::gfx::Canvas::new(&mut px, CARD_W, CARD_H);
        let face = PX;
        plate(&mut cv, R::new(0, 0, CARD_W, CARD_H), th);
        let pic = R::new(CARD_PAD, CARD_PAD, CARD_W - 2 * CARD_PAD, PIC_H);
        match thumb {
            Some(Some(img)) => cv.image_scaled(img, pic, 1.0),
            Some(None) => {
                // the picture could not be read: said on the card, not left as a blank
                cv.fill(pic, th.bg);
                cv.icon_in("image", R::new(pic.x, pic.y, pic.w, pic.h - 20), 2, th.text_faint);
                cv.text_in(f, face, R::new(pic.x + 4, pic.bottom() - 22, pic.w - 8, 20), tr("не читается"), th.warn);
            }
            None => cv.fill(pic, th.bg),
        }
        if on {
            let label = tr("сейчас").to_string();
            let lw = f.width(face, &label) + 14;
            let br = R::new(pic.x + 6, pic.bottom() - 24, lw, 18);
            cv.fill(br, th.red);
            cv.text_in(f, face, R::new(br.x + 7, br.y, lw, 18), &label, th.on_accent);
        }
        if fav {
            const H: [&str; 6] = [" ## ## ", "#######", "#######", " ##### ", "  ###  ", "   #   "];
            for (j, row) in H.iter().enumerate() {
                for (k, ch) in row.chars().enumerate() {
                    if ch == '#' {
                        cv.fill(R::new(pic.right() - 22 + k as i32 * 2, pic.y + 6 + j as i32 * 2, 2, 2), th.red);
                    }
                }
            }
        }
        // the colours this wallpaper gives the desktop, named, with the code on each
        let rows = [("фон", th.bg), ("панель", th.surface), ("акцент", th.red), ("второй", th.ember), ("буквы", th.text)];
        let mut y = pic.bottom() + 8;
        for (label, c) in rows {
            let c = crate::gfx::C(0xff00_0000 | c.0 & 0xff_ffff);
            let rr = R::new(pic.x, y, pic.w, ROW_H - 2);
            cv.fill(rr, c);
            let (r, g, b) = c.rgbf();
            let lum = |c: crate::gfx::C| {
                let (r, g, b) = c.rgbf();
                0.299 * r + 0.587 * g + 0.114 * b
            };
            // the darker and the lighter of the theme's two ends, whichever way the theme goes (light themes too)
            let (dark, light) = if lum(th.bg) < lum(th.text_hi) { (th.bg.alpha(1.0), th.text_hi) } else { (th.text_hi, th.bg.alpha(1.0)) };
            let ink = if 0.299 * r + 0.587 * g + 0.114 * b > 0.55 { dark } else { light };
            let hex = format!("#{:06x}", c.0 & 0xff_ffff);
            let hw = f.width(face, &hex);
            cv.text_in(f, face, R::new(rr.x + 6, rr.y, rr.w - hw - 12, rr.h), tr(label), ink);
            cv.text_in(f, face, R::new(rr.right() - hw - 6, rr.y, hw + 2, rr.h), &hex, ink);
            y += ROW_H;
        }
        y += 6;
        let el = f.elide(face, name, pic.w);
        cv.text_in(f, face, R::new(pic.x, y, pic.w, 20), &el, th.text_hi);
        let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
        cv.text_in(f, face, R::new(pic.x, y + 20, pic.w, 18), &ext, th.text_dim);
    }
    round_corners(&mut px, CARD_W, CARD_H, radius);
    let sh = if shadow { px.iter().map(|p| if p >> 24 == 0 { 0 } else { crate::gfx::scale_premul(th.shade.alpha(1.0).premul(), (p >> 24) as f32 / 255.0) }).collect() } else { vec![] };
    let b = Rc::new(Bmp { w: CARD_W, h: CARD_H, px, sh });
    wl.cards.borrow_mut().insert(i, (sig, b.clone()));
    b
}

/// one card (or its shadow) waiting to be turned and laid over the picture
struct Turned {
    bmp: Rc<Bmp>,
    shadow: bool,
    cx: i32,
    cy: i32,
    angle: f32,
    scale: f32,
    k: f32,
}

/// all the waiting cards, in order, in one threaded pass (a hand is a million blended pixels at 1080p: on a 144 Hz screen one core is not enough)
fn lay_hand(ui: &mut Ui, pending: &mut Vec<Turned>) {
    if pending.is_empty() {
        return;
    }
    let items: Vec<crate::gfx::Xform> = pending
        .iter()
        .map(|t| crate::gfx::Xform { src: if t.shadow { &t.bmp.sh } else { &t.bmp.px }, sw: t.bmp.w, sh: t.bmp.h, cx: t.cx, cy: t.cy, angle: t.angle, scale: t.scale, k: t.k })
        .collect();
    ui.cv.image_xform_batch(&items);
    pending.clear();
}

fn slide_secs(wl: &Walls) -> f32 {
    wl.slide_ms.clamp(60, 800) as f32 / 1000.0
}

/// the hand's slide: a critically damped spring toward "resting on the front card" (offset 0), started with the position `x0` (cards) and speed
/// `v0` (cards per second) the hand had when the front card changed. A step taken while the hand is still moving carries both on, so holding an
/// arrow key flows on in one motion instead of restarting a fresh ease at full speed for every card
#[derive(Clone, Copy, Debug)]
pub struct Slide {
    x0: f32,
    v0: f32,
    at: std::time::Instant,
}

/// position and speed of a critically damped spring after `t` seconds: x(t) = (x0 + (v0 + w x0) t) e^(-w t)
fn spring(x0: f32, v0: f32, t: f32, w: f32) -> (f32, f32) {
    let e = (-w * t).exp();
    let b = v0 + w * x0;
    ((x0 + b * t) * e, (v0 - w * b * t) * e)
}

/// the spring's rate: the hand has come to rest (under 1 percent of the way left) at about 8 / ω seconds, so ω follows the person's slide time
fn spring_rate(wl: &Walls) -> f32 {
    8.0 / slide_secs(wl)
}

/// the hand's position and speed at this moment (for a slide that starts before the last one ended)
fn hand_state_now(wl: &Walls) -> (f32, f32) {
    match wl.slide {
        Some(s) => spring(s.x0, s.v0, s.at.elapsed().as_secs_f32(), spring_rate(wl)),
        None => (0.0, 0.0),
    }
}

/// how far the hand still is from resting on the front card, in cards; keeps the frame loop going until it has come to rest
fn hand_offset(wl: &Walls, live: bool, ui: &mut Ui) -> f32 {
    match wl.slide {
        Some(_) if live => {
            let (x, v) = hand_state_now(wl);
            if x.abs() > 0.003 || v.abs() > 0.03 {
                ui.anim = true;
                x
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

/// скольжение руки к новой передней карте и подъём руки при открытии
/// празднование поставленной карты
pub const SET_FX: std::time::Duration = std::time::Duration::from_millis(neri_px::motion::SET_FX_MS as u64);
/// уход колоды: рука опускается, шапка и примерка уезжают вверх
pub const LEAVE: std::time::Duration = std::time::Duration::from_millis(neri_px::motion::DECK_LEAVE_MS as u64);

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

/// фон колоды: картинка крупными клетками (cell px) — пиксельная замена размытию, на всю поверхность w×h
fn mosaic(ui: &mut Ui, img: &Img, w: i32, h: i32, cell: i32) {
    if img.w <= 0 || img.h <= 0 {
        return;
    }
    let cell = cell.max(4);
    // как cover: картинка заполняет экран, лишнее по краям обрезано
    let k = (w as f32 / img.w as f32).max(h as f32 / img.h as f32);
    let (ox, oy) = ((img.w as f32 * k - w as f32) / 2.0, (img.h as f32 * k - h as f32) / 2.0);
    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let sx = (((x + cell / 2) as f32 + ox) / k) as i32;
            let sy = (((y + cell / 2) as f32 + oy) / k) as i32;
            let p = img.px[(sy.clamp(0, img.h - 1) * img.w + sx.clamp(0, img.w - 1)) as usize];
            ui.cv.fill(R::new(x, y, cell, cell), crate::gfx::C(0xff00_0000 | (p & 0x00ff_ffff)));
            x += cell;
        }
        y += cell;
    }
}

/// живые обои (анимация, видео): им колода показывает мозаику и большую картинку в середине
fn is_live(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("gif" | "mp4" | "webm" | "mkv"))
}

/// схема стола поверх уменьшенных обоев: бар (его край и толщина), виджеты на своих местах и док — в цветах темы th,
/// чтобы было видно, как стол будет выглядеть с этими обоями. r — уменьшенный экран w×h
fn desk_preview(ui: &mut Ui, st: &State, th: &neri_px::theme::Theme, r: R, w: i32, h: i32) {
    let k = r.w as f32 / w.max(1) as f32;
    let sc = |v: i32| ((v as f32) * k).round() as i32;
    // бар
    let bh = sc(crate::app::BAR_H).max(3);
    let bar = if crate::bar::low(&st.set) { R::new(r.x, r.bottom() - bh, r.w, bh) } else { R::new(r.x, r.y, r.w, bh) };
    if !crate::bar::vert(&st.set) {
        ui.cv.fill(bar, th.bg.alpha(0.85));
        // рабочие столы, часы, значки справа — пятнами
        for i in 0..3 {
            ui.cv.fill(R::new(bar.x + 3 + i * (bh + 1), bar.y + 1, bh - 2, bh - 2), if i == 0 { th.red } else { th.border });
        }
        ui.cv.fill(R::new(bar.x + bar.w / 2 - bh * 2, bar.y + bh / 3, bh * 4, (bh / 3).max(1)), th.text);
        for i in 0..4 {
            ui.cv.fill(R::new(bar.right() - 4 - (i + 1) * (bh + 1), bar.y + bh / 3, bh - 2, (bh / 3).max(1)), th.text_dim);
        }
    }
    // виджеты: на своих местах и своего размера, рамка и заголовок в цветах карты
    for wd in st.set.widgets.iter().filter(|wd| wd.on) {
        let (ww, wh) = crate::widgets::size_of(wd);
        let wr = R::new(r.x + sc(wd.x), r.y + sc(wd.y), sc(ww).max(4), sc(wh).max(4));
        let wr = wr.inter(&r);
        if wr.w < 3 || wr.h < 3 {
            continue;
        }
        ui.cv.fill(wr, th.panel.alpha(0.9));
        ui.cv.outline(wr, th.border, 1);
        ui.cv.fill(R::new(wr.x + 2, wr.y + 2, (wr.w / 2).max(2), 2), th.red);
        ui.cv.fill(R::new(wr.x + 2, wr.y + 6, wr.w - 4, (wr.h / 5).max(1)), th.text_dim.alpha(0.6));
    }
    // док
    if st.set.dock {
        let n = 6;
        let ds = sc(st.set.num("dock_size") + 8).max(3);
        let dw = n * ds + 6;
        let dr = R::new(r.x + (r.w - dw) / 2, r.bottom() - ds - 4 - if crate::bar::low(&st.set) { bh } else { 0 }, dw, ds + 2);
        ui.cv.fill(dr, th.bg.alpha(0.8));
        for i in 0..n {
            ui.cv.fill(R::new(dr.x + 3 + i * ds, dr.y + 1, ds - 1, ds - 1), if i == 0 { th.red } else { th.surface_hi });
        }
    }
    let _ = h;
}

/// колода (DH1, по мотивам swatch deck из оболочки dhrruvsharma, нарисовано по-своему): во весь экран; сверху — шапка и лента
/// цветов всей папки, внизу — рука карт веером; передняя карта — на самом столе (примерка), каждая карта — в цветах,
/// которые её картинка дала бы рабочему столу
pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let wl = &st.walls;
    let n = wl.tiles.len();
    let own = crate::wall::own(&st.set);
    let is_on = |i: usize| if i == 0 { own.is_none() } else { own.as_deref() == Some(wl.tiles[i].as_path()) };
    let fav = |i: usize| i > 0 && st.set.wall_favs.iter().any(|f| Path::new(f) == wl.tiles[i].as_path());
    // колода прозрачна: под ней — настоящий стол с виджетами, баром и доком, уже в примеряемых обоях и цветах
    // во весь экран, как отдельный режим (DH1, по кадру из видео автора): фон — выбранные обои крупной пиксельной мозаикой
    // (вместо размытия: свой вид и без GPU), притемнённые; сверху — шапка и лента цветов, в середине — большая картинка и
    // «поставить», внизу — рука. Пока не нажато «поставить», ничего не сохраняется
    let front_img: Option<&Img> = match (&st.wall, wl.previewing == Some(wl.cur)) {
        (Some(full), true) => Some(full.as_ref()),
        _ => wl.thumbs.get(&wl.cur).and_then(|t| t.as_deref()),
    };
    // картинка: весь экран — сами обои, чётко, как они встанут. Живые (gif, видео): мозаика и большая картинка в середине,
    // чтобы было видно движение (WE2)
    let live = wl.tiles.get(wl.cur).is_some_and(|p| is_live(p));
    // уход: прогресс 0..1; свою копию обоев колода больше не рисует (под ней те же, они растворяются в свои), верх уезжает
    let leave = wl.leaving.map(|at| (at.elapsed().as_secs_f32() / LEAVE.as_secs_f32()).clamp(0.0, 1.0));
    if leave.is_some_and(|k| k < 1.0) {
        ui.anim = true;
    }
    if leave.is_none() {
        ui.cv.fill(R::new(0, 0, w, h), t.bg);
        if let Some(img) = front_img {
            if live {
                mosaic(ui, img, w, h, (28.0 * (h as f32 / 1080.0).max(0.6)) as i32);
                ui.cv.fill(R::new(0, 0, w, h), t.bg.alpha(0.5));
            } else {
                crate::wall::cover(ui, img, w, h);
            }
        }
    }
    // the person's own darkening of the backdrop, so the cards and the header read on any picture
    if leave.is_none() && st.set.wall_deck_dim > 0.0 {
        ui.cv.fill(R::new(0, 0, w, h), t.bg.alpha(st.set.wall_deck_dim.clamp(0.0, 0.8)));
    }
    // верх (шапка, лента, примерка) уезжает вверх, всё быстрее; всё рисуется со сдвигом холста
    ui.cv.oy = -(leave.map_or(0.0, |k| k * k * k * (h as f32 * 0.6)) as i32);
    // the Orbit look: the header and the colour strip sit on one glass plate with blur under it (the shared plate, the popup's own choices)
    let orb = crate::orbitkit::on(st);
    let tk = crate::orbitkit::tok(ui, st);
    if orb {
        let s = &st.set;
        let own = crate::overrides::plate_own(s, s.popup_radius, 0, -1, s.popup_shadow, s.popup_blur, 0.6, -1, 0);
        crate::orbitkit::plate(ui, st, R::new(12, 8, w - 24, 106), neri_px::tokens::Plate::Popup, &own);
    } else {
        // шапка читается на любых обоях: полупрозрачная полоса сверху
        ui.cv.fill(R::new(0, 0, w, 96), t.bg.alpha(0.72));
    }
    // ── шапка ──
    let title = (ui.tr)("обои").to_string();
    let count = if n == 0 { String::new() } else if wl.more > 0 { format!("{} / {} +{}", wl.cur + 1, n, wl.more) } else { format!("{} / {}", wl.cur + 1, n) };
    if orb {
        let tile = R::new(24, 20, 28, 28);
        crate::popkit::fill(ui, tile, tk.radii.sm, tk.tile_on_fill);
        crate::popkit::ring(ui, tile, tk.radii.sm, tk.tile_on_border);
        crate::popkit::icon_in(ui, "wallpaper", tile, 16, tk.roles.accent);
    } else {
        ui.cv.icon("image", 28, 26, 3, t.red);
    }
    let face = crate::font::px(20);
    let tw = ui.f.width(face, &title);
    ui.cv.text_in(ui.f, face, R::new(64, 16, tw + 6, 30), &title, t.text_hi);
    let sub = if count.is_empty() { neri_px::paths::pretty(&wl.dir).to_string() } else { format!("{count}  ·  {}", neri_px::paths::pretty(&wl.dir)) };
    let sub = ui.f.elide(PX, &sub, 360);
    ui.cv.text_in(ui.f, PX, R::new(64, 44, 380, 18), &sub, t.text_dim);
    // K-11 (W-3, W-6): what is not in the deck is said, with the reason: «+120» alone explained nothing
    let mut notes: Vec<String> = vec![];
    if wl.more > 0 {
        notes.push(crate::tf!("+{} не поместились (первые {})", "+{} not shown (first {} only)", "+{} não exibidos (só as primeiras {})", wl.more, MAX));
    }
    if wl.skipped > 0 {
        notes.push(crate::tf!("{} в формате, который не читается", "{} in a format that cannot be read", "{} em formato não lido", wl.skipped));
    }
    if !notes.is_empty() {
        let line = ui.f.elide(PX, &notes.join("  ·  "), 640);
        ui.cv.text_in(ui.f, PX, R::new(64, 61, 660, 14), &line, t.warn);
    }
    // справа: кому, порядок, цвета, папка, файл, закрыть — одной плашкой
    let sort = match st.set.wall_sort.as_str() {
        "new" => "новые первыми",
        "hue" => "по цвету",
        _ => "по имени",
    };
    let chips = [("стол", "target_desktop", Target::Desktop), ("логин", "target_login", Target::Login), ("оба", "target_both", Target::Both)];
    let cw: Vec<i32> = chips.iter().map(|c| ui.w(PX, c.0) + 24).collect();
    let (sw, aw) = (ui.w(PX, sort) + 44, ui.w(PX, "цвета по обоям") + 44);
    let files_w = if wl.pick { 112 + 142 } else { 0 };
    let pw = 10 + cw.iter().sum::<i32>() + 4 * 2 + 14 + sw + 6 + aw + 14 + files_w + 30 + 8;
    let pr = R::new(w - 24 - pw, 18, pw, 40);
    if orb {
        crate::popkit::fill(ui, pr, tk.radii.md, tk.glass.card);
        crate::popkit::ring(ui, pr, tk.radii.md, tk.border.soft);
    } else {
        ui.cv.fill(pr, t.bg.alpha(0.85));
        ui.cv.outline(pr, t.border, 1);
    }
    let cy = pr.y + 7;
    let mut x = pr.x + 10;
    for ((label, act, me), bw) in chips.into_iter().zip(cw) {
        ui.button(R::new(x, cy, bw, 26), label, "", Tone::Plain, wl.target == me, true, Act::SWall(act));
        x += bw + 4;
    }
    x += 10;
    ui.button(R::new(x, cy, sw, 26), sort, "menu", Tone::Ghost, false, true, Act::SWall("sort"));
    x += sw + 6;
    ui.button(R::new(x, cy, aw, 26), "цвета по обоям", "drop", Tone::Ghost, st.set.wall_accent, true, Act::SWall("accent"));
    x += aw + 14;
    if wl.pick {
        ui.button(R::new(x, cy, 106, 26), "папка…", "folder", Tone::Plain, false, true, Act::WallsDir);
        x += 112;
        ui.button(R::new(x, cy, 136, 26), "другой файл…", "image", Tone::Plain, false, true, Act::WallsFile);
        x += 142;
    }
    ui.ghost(R::new(x, cy + 2, 24, 22), "close", Act::WallsBack);
    // ── лента цветов во всю ширину: скобка — рука, метки — избранное ──
    let rb = R::new(28, 76, w - 56, 8);
    if n > 0 {
        ui.cv.fill(rb, t.bg.alpha(0.7));
        for i in 0..n {
            let (x0, x1) = (rb.x + (rb.w as i64 * i as i64 / n as i64) as i32, rb.x + (rb.w as i64 * (i + 1) as i64 / n as i64) as i32);
            let c = match (chosen(wl, i), wl.accents.get(&i)) {
                (Some((a, _)), _) | (None, Some(&Some(a))) => crate::gfx::C(0xff00_0000 | a),
                _ => t.border,
            };
            ui.cv.fill(R::new(x0, rb.y, (x1 - x0).max(1), rb.h), c);
            if fav(i) {
                ui.cv.fill(R::new(x0, rb.y - 4, (x1 - x0).max(2), 2), t.text_hi);
            }
            ui.zone(R::new(x0, rb.y - 4, (x1 - x0).max(1), rb.h + 8), Act::WallFront(i), Cur::Pointer);
        }
        // скобка — рука; у края папки она продолжается с другого конца (круг)
        let (rl, rr) = reach_lr(n);
        let a = (wl.cur as i64 - rl as i64).rem_euclid(n as i64) as usize;
        let b = (wl.cur + rr) % n + 1;
        let xs = |i: usize| rb.x + (rb.w as i64 * i as i64 / n as i64) as i32;
        let spans: Vec<(usize, usize)> = if a < b { vec![(a, b)] } else { vec![(a, n), (0, b)] };
        for (a, b) in spans {
            if orb {
                ui.cv.outline(R::new(xs(a) - 2, rb.y - 2, xs(b) - xs(a) + 4, rb.h + 4), tk.roles.accent, 2);
            } else {
                ui.cv.outline(R::new(xs(a) - 2, rb.y - 2, xs(b) - xs(a) + 4, rb.h + 4), t.text_hi, 1);
            }
        }
    }
    if wl.peek {
        // пробел: только обои, без колоды
        if let Some(img) = front_img {
            crate::wall::cover(ui, img, w, h);
        }
        let msg = (ui.tr)("пробел — снова колода").to_string();
        let mw = ui.f.width(PX, &msg) + 24;
        ui.cv.fill(R::new((w - mw) / 2, h - 44, mw, 28), t.bg.alpha(0.85));
        ui.cv.text_in(ui.f, PX, R::new((w - mw) / 2 + 12, h - 40, mw, 20), &msg, t.text);
        return;
    }
    // ── вверху посередине: как будет выглядеть стол — обои с баром, виджетами и доком в цветах этой карты (для живых —
    // большая картинка, где видно движение); под ним «поставить обои» ──
    if let Some(img) = front_img {
        let pw = (w as f32 * if live { 0.38 } else { 0.27 }) as i32;
        let ph = pw * h.max(1) / w.max(1);
        let pr = R::new((w - pw) / 2, rb.bottom() + 36, pw, ph);
        // Orbit: no small picture of the desktop in the middle of the desktop. The whole screen behind the deck already is the preview (the wallpaper and
        // the accent follow the front card), as in the wallpaper-engine video; the button and the colours sit in its place
        let pr = if orb { R::new(pr.x, pr.y, pr.w, 0) } else { pr };
        if !orb {
            ui.cv.fill(R::new(pr.x - 4, pr.y - 4, pr.w + 8, pr.h + 8), t.bg.alpha(0.7));
            crate::wall::cover_in(ui, img, pr);
            if !live {
                let acc = if st.set.wall_accent { chosen(wl, wl.cur) } else { None };
                desk_preview(ui, st, &card_theme(st, acc), pr, w, h);
            }
            ui.cv.outline(R::new(pr.x - 1, pr.y - 1, pr.w + 2, pr.h + 2), t.red, 1);
        }
        let done = wl.set_now == Some(wl.cur);
        // Orbit says what is going on: the picture is being made ("applying"), then it stands ("applied")
        let applying = orb && st.wall_busy && !done;
        let label = if done { "✓ поставлено" } else if applying { "применяю…" } else { "поставить обои" };
        let lw = ui.w(PX, label) + 50;
        ui.button(R::new((w - lw) / 2, pr.bottom() + 12, lw, 32), label, if done { "" } else { "check" }, Tone::Primary, done, !done && !applying, Act::WallPick(wl.cur));
        // the palette this wallpaper gives in the chosen mode, as it was extracted: click a colour to make it the accent (the desktop above follows), the
        // button under it changes the mode; the hex is the colour that will lead the desktop
        if !live && !done && st.set.wall_accent {
            let y0 = pr.bottom() + 12 + 32 + 12;
            let sw = ((h as f32 / 36.0) as i32).clamp(22, 30);
            if let Some(p) = wl.pals.get(&wl.cur) {
                let n = p.swatches.len().min(8) as i32;
                let picked = wl.swatch_pick.get(&wl.cur).copied();
                let gap = 8;
                let total = n * sw + (n - 1).max(0) * gap;
                for (k, c) in p.swatches.iter().take(8).enumerate() {
                    let r = R::new((w - total) / 2 + k as i32 * (sw + gap), y0, sw, sw);
                    ui.cv.fill(r, crate::gfx::C::hex(crate::wallpal::pack_rgb(*c)));
                    ui.cv.outline(R::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2), t.border, 1);
                    if picked == Some(k) {
                        ui.cv.outline(R::new(r.x - 4, r.y - 4, r.w + 8, r.h + 8), t.text, 2);
                    }
                    ui.zone(r, Act::WallColour(k), Cur::Pointer);
                }
            }
            // one row under the strip: the colour that will lead the desktop (hex), and the button that changes the mode
            let mode = crate::wall::SCHEMES.iter().find(|x| x.0 == st.set.wall_scheme).map(|x| x.1).unwrap_or("тональная");
            let label = crate::tf!("режим: {}", "mode: {}", "modo: {}", crate::i18n::tr(mode));
            let (bw, hex) = (ui.w(PX, &label) + 40, chosen(wl, wl.cur).map(|(a, _)| format!("#{a:06x}")).unwrap_or_default());
            let hw = ui.w(PX, &hex).max(60);
            let total = hw + 16 + bw;
            let ry = y0 + sw + 8;
            ui.text_in(PX, R::new((w - total) / 2, ry + 5, hw, 20), &hex, t.text_dim);
            ui.button(R::new((w - total) / 2 + hw + 16, ry, bw, 26), &label, "drop", Tone::Ghost, false, true, Act::WallMode);
        }
    }
    ui.cv.oy = 0;
    // ── рука: веер по дуге огромного круга, центр которого далеко под экраном; карта повёрнута по дуге, передняя крупнее и выше ──
    // под рукой — лёгкая тень, чтобы карты читались на любых обоях
    let vh = (300.0 * (h as f32 / 1080.0).clamp(0.55, 1.3)) as i32;
    for k in 0..6 {
        ui.cv.fill(R::new(0, h - vh + k * vh / 6, w, vh / 6 + 1), t.bg.alpha(0.06 * (k + 1) as f32));
    }
    // движение руки (не при «меньше движения»): скольжение к новой передней карте и подъём при открытии
    let live = st.set.anim();
    let off = hand_offset(wl, live, ui);
    let rise = match wl.opened {
        Some(at) if live => {
            // measured: a critically damped spring (MOTION-CATALOGUE.md C), not an out-cubic
            let e = neri_px::motion::Motion::new(true, st.set.anim_speed, false).deck_rise(at.elapsed().as_secs_f32());
            if e < 0.997 {
                ui.anim = true;
            }
            ((1.0 - e) * 320.0) as i32
        }
        _ => 0,
    };
    let lift_out = leave.map_or(0, |k| (k * k * (h as f32 * 0.45 + 160.0)) as i32);
    // по кругу: за последней картой — первая, без конца в обе стороны
    let (rl, rr) = reach_lr(n);
    let mut order: Vec<i32> = (1..=hand() as i32 + 1).rev().flat_map(|d| [-d, d]).collect();
    order.push(0);
    // a small folder has fewer cards than the hand has places: each card is drawn once
    let mut seen: Vec<usize> = vec![];
    // the turned cards of the hand are collected and blended together, over several threads (see `lay_hand`)
    let mut pending: Vec<Turned> = vec![];
    for d in order {
        if (d < 0 && d.unsigned_abs() as usize > rl + 1) || (d > 0 && d as usize > rr + 1) || n == 0 {
            continue;
        }
        let i = (wl.cur as i64 + d as i64).rem_euclid(n as i64) as usize;
        if seen.contains(&i) {
            continue;
        }
        seen.push(i);
        let df = d as f32 + off;
        if df.abs() > hand() as f32 + 0.5 {
            continue;
        }
        let (g, fade) = if orb { flat(df, w, h, st.set.wall_card.clamp(0.6, 1.4), O_CARD_H) } else { (fan(df, w, h, st.set.wall_card.clamp(0.6, 1.4)), 1.0) };
        // Orbit: the cards come up one after another from the middle outwards (the shared stagger), each on the deck's spring
        let (rise, fade_in) = if orb { stagger_rise(st, wl, d.unsigned_abs() as usize, ui) } else { (rise, 1.0) };
        let rise = rise + lift_out;
        let fade = fade * fade_in;
        let radius = crate::overrides::effective(st.set.wall_radius, neri_px::style::current().radius as i32, crate::overrides::mode_of(&st.set, crate::overrides::Group::Radius));
        let (cx, mut cy) = (g.cx, g.cy + rise);
        // the card under the pointer steps out of the hand a little (the front one already stands out)
        let (zw0, zh0) = if orb { (((CARD_W as f32) * g.scale) as i32, ((O_CARD_H as f32) * g.scale) as i32) } else { (((CARD_W as f32) * g.scale * 0.6) as i32, ((CARD_H as f32) * g.scale * 0.8) as i32) };
        if d != 0 && live && ui.hover(R::new(cx - zw0 / 2, cy - zh0 / 2, zw0, zh0)) {
            cy -= (zh0 as f32 * if orb { 0.05 } else { 0.07 }) as i32;
        }
        let acc = chosen(wl, i);
        let th = card_theme(st, acc);
        let name = if i == 0 { crate::i18n::tr("пиксельные из палитры").to_string() } else { file_name(&wl.tiles[i]) };
        let thumb = wl.thumbs.get(&i).map(|t| t.as_deref());
        let bmp = if orb { card_bmp_orbit(wl, i, ui.f, ui.tr, &th, &name, thumb, is_on(i), fav(i), radius.max(tk.radii.md)) } else { card_bmp(wl, i, ui.f, ui.tr, &th, &name, thumb, is_on(i), fav(i), radius, st.set.wall_shadow > 0) };
        // a card still waiting for its picture breathes a little (the clock only runs while one is on screen)
        let fade = if orb && thumb.is_none() && live {
            ui.anim = true;
            fade * (0.8 + 0.2 * (wl.opened.map_or(0.0, |a| a.elapsed().as_secs_f32()) * std::f32::consts::TAU / 1.2).sin().abs())
        } else {
            fade
        };
        // дальние карты притемнены, как карты позади в руке
        if !bmp.sh.is_empty() {
            // a soft drop shadow: the card's silhouette, a little lower and larger, at the setting's strength
            let o = (6.0 * g.scale) as i32;
            pending.push(Turned { bmp: bmp.clone(), shadow: true, cx: cx + o / 2, cy: cy + o, angle: g.angle, scale: g.scale * 1.03, k: 0.6 * st.set.wall_shadow as f32 / 100.0 });
        }
        pending.push(Turned { bmp: bmp.clone(), shadow: false, cx, cy, angle: g.angle, scale: g.scale, k: st.set.wall_card_alpha.clamp(0.5, 1.0) * fade });
        // the front card is the last of the hand: everything is laid over the picture now (the rings below go on top of it)
        if d == 0 {
            lay_hand(ui, &mut pending);
        }
        let k_hit = if orb { (1.0, 1.0) } else { (0.6, 0.8) };
        let (zw, zh) = ((bmp.w as f32 * g.scale * k_hit.0) as i32, (bmp.h as f32 * g.scale * k_hit.1) as i32);
        let zr = R::new(cx - zw / 2, cy - zh / 2, zw, zh);
        // Orbit: the front card wears the accent ring its picture gives the desktop; the card under the pointer a faint one
        if orb && (d == 0 || (live && ui.hover(zr))) {
            let (bw, bh) = ((bmp.w as f32 * g.scale) as i32, (bmp.h as f32 * g.scale) as i32);
            let rr = R::new(cx - bw / 2 - 4, cy - bh / 2 - 4, bw + 8, bh + 8);
            let c = if d == 0 { th.red.alpha(fade) } else { tk.border.focus };
            crate::widgetpanel::round_ring(ui, rr, radius.max(tk.radii.md) + 4, 2, c);
        }
        // только что поставлена: кольца шагают от карты наружу и гаснут, по картинке проходит полоса света
        if d == 0 && wl.set_now == Some(i) && st.set.anim() {
            if let Some(at) = wl.set_at {
                let e = at.elapsed().as_secs_f32() / SET_FX.as_secs_f32();
                if e < 1.0 {
                    ui.anim = true;
                    let (bw, bh) = ((bmp.w as f32 * g.scale) as i32, (bmp.h as f32 * g.scale) as i32);
                    let r = R::new(cx - bw / 2, cy - bh / 2, bw, bh);
                    for ring in 0..3 {
                        let k = (e * 1.4 - ring as f32 * 0.18).clamp(0.0, 1.0);
                        if k <= 0.0 || k >= 1.0 {
                            continue;
                        }
                        // шаг в 4 точки — пиксельно, без плавного размытия
                        let gg = ((k * 28.0) as i32 / 4) * 4 + 4;
                        if orb {
                            // smooth rounded rings out of the card's own corners
                            let g1 = (k * 28.0) as i32 + 2;
                            crate::widgetpanel::round_ring(ui, R::new(r.x - g1, r.y - g1, r.w + 2 * g1, r.h + 2 * g1), radius + g1, 2, th.red.alpha(1.0 - k));
                        } else {
                            ui.cv.outline(R::new(r.x - gg, r.y - gg, r.w + 2 * gg, r.h + 2 * gg), th.red.alpha(1.0 - k), 2);
                        }
                    }
                    let pic = R::new(r.x + (CARD_PAD as f32 * g.scale) as i32, r.y + (CARD_PAD as f32 * g.scale) as i32, ((CARD_W - 2 * CARD_PAD) as f32 * g.scale) as i32, (PIC_H as f32 * g.scale) as i32);
                    let bx = pic.x + ((pic.w + 80) as f32 * ease(e)) as i32 - 60;
                    ui.cv.push_clip(pic);
                    ui.cv.fill(R::new(bx, pic.y, 24, pic.h), th.text_hi.alpha(0.22 * (1.0 - e)));
                    ui.cv.fill(R::new(bx + 28, pic.y, 8, pic.h), th.text_hi.alpha(0.14 * (1.0 - e)));
                    ui.cv.pop_clip();
                }
            }
        }
        if d == 0 {
            ui.zone(zr, Act::WallPick(i), Cur::Pointer);
        } else {
            ui.zone(zr, Act::WallFront(i), Cur::Pointer);
        }
    }
    lay_hand(ui, &mut pending);
    // строка под лентой: слева — все / избранное, справа — поиск по имени, между ними подсказка (сколько влезет)
    let fy = rb.bottom() + 6;
    let nf = st.set.wall_favs.len();
    let all_l = ui.w(PX, "все") + 20;
    let fav_l = format!("{} {nf}", (ui.tr)("избранное"));
    let fav_w = ui.w(PX, &fav_l) + 20;
    ui.button(R::new(rb.x, fy, all_l, 22), "все", "", Tone::Plain, !wl.favs_only, true, Act::SWall("view_all"));
    ui.button(R::new(rb.x + all_l + 4, fy, fav_w, 22), &fav_l, "", Tone::Plain, wl.favs_only, true, Act::SWall("view_favs"));
    let sw = 190;
    let sr = R::new(rb.right() - sw, fy, sw, 22);
    if orb {
        crate::popkit::fill(ui, sr, tk.radii.sm.min(sr.h / 2), tk.glass.card);
        crate::popkit::ring(ui, sr, tk.radii.sm.min(sr.h / 2), if wl.typing { tk.border.focus } else { tk.border.soft });
    } else {
        ui.cv.fill(sr, t.bg.alpha(0.85));
        ui.cv.outline(sr, if wl.typing { t.red } else { t.border }, 1);
    }
    let q = if wl.query.is_empty() && !wl.typing { (ui.tr)("/ — поиск по имени").to_string() } else { format!("{}{}", wl.query, if wl.typing { "_" } else { "" }) };
    let q = ui.f.elide(PX, &q, sw - 16);
    ui.cv.text_in(ui.f, PX, R::new(sr.x + 8, sr.y, sw - 12, 22), &q, if wl.query.is_empty() && !wl.typing { t.text_faint } else { t.text_hi });
    ui.zone(sr, Act::SWall("search"), Cur::Pointer);
    let hint = (ui.tr)("← → листать · Enter — поставить · F — избранное · S — порядок · Tab — источник · пробел — взглянуть · Esc — закрыть").to_string();
    let left = rb.x + all_l + fav_w + 16;
    let room = sr.x - 12 - left;
    let hint = ui.f.elide(PX, &hint, room.max(0));
    let hw = ui.f.width(PX, &hint);
    if !orb {
        ui.cv.fill(R::new(left + (room - hw) / 2 - 8, fy, hw + 16, 22), t.bg.alpha(0.8));
    }
    ui.cv.text_in(ui.f, PX, R::new(left + (room - hw) / 2, fy, hw + 4, 22), &hint, t.text_dim);
    // пустая колода: что случилось и что делать (карта 0 — пиксельные из палитры — есть всегда)
    if n <= 1 {
        let (title, sub) = if n == 0 {
            ((ui.tr)("читаю папку…").to_string(), String::new())
        } else if !wl.query.is_empty() {
            (crate::tf!("нет обоев с «{}» в названии", "no wallpaper has “{}” in its name", "nenhum papel de parede com “{}” no nome", wl.query), (ui.tr)("Esc стирает поиск").to_string())
        } else if wl.favs_only {
            ((ui.tr)("в избранном пусто").to_string(), (ui.tr)("F отмечает обои сердцем").to_string())
        } else {
            (crate::tf!("в папке {} нет картинок, которые шелл читает", "no readable pictures in {}", "nenhuma imagem legível em {}", neri_px::paths::pretty(&wl.dir)), (ui.tr)("выберите другую папку кнопкой «папка…»").to_string())
        };
        if orb {
            // the shared states kit: a tile with its halo, a title, one calm line; the folder button where another folder is the way out
            use neri_px::states::State;
            let area = R::new((w - 460) / 2, (h / 2 - 170).max(120), 460, 240);
            if n == 0 {
                neri_px::states::loading_state(ui, area, &title);
            } else if wl.query.is_empty() && !wl.favs_only {
                neri_px::states::show(ui, area, State::<Act>::warn("image", &title, &sub).action("папка…", Act::WallsDir));
            } else {
                neri_px::states::show(ui, area, State::<Act>::empty(if wl.query.is_empty() { "star" } else { "search" }, &title, &sub));
            }
        } else {
            let mw = (ui.f.width(PX, &title).max(ui.f.width(PX, &sub)) + 40).min(w - 40);
            let mh = if sub.is_empty() { 36 } else { 56 };
            let mr = R::new((w - mw) / 2, h / 2 - 90, mw, mh);
            ui.cv.fill(mr, t.bg.alpha(0.88));
            ui.cv.outline(mr, t.border, 1);
            ui.cv.text_in(ui.f, PX, R::new(mr.x + 20, mr.y + 6, mw - 24, 22), &title, t.text_hi);
            if !sub.is_empty() {
                ui.cv.text_in(ui.f, PX, R::new(mr.x + 20, mr.y + 30, mw - 24, 20), &sub, t.text_dim);
            }
        }
    }
    let _ = (Tone::Danger, MAX);
}

impl App {
    /// открыть выбор (или закрыть, если открыт): back — из настроек, вернуться туда
    pub fn walls_open(&mut self, back: bool) {
        if self.st.modal == Some(Modal::Walls) {
            self.walls_back();
            return;
        }
        self.walls_start(back);
    }

    /// открыть (уже открытый — заново, на новой папке): папку читает нить, клетки придут в
    /// walls_listed. Wayland-нить диск не ждёт: в ~/Pictures бывают тысячи фото, папка — сетевой
    pub(crate) fn walls_start(&mut self, back: bool) {
        HAND_N.store(self.st.set.wall_hand.clamp(2, 6) as usize, std::sync::atomic::Ordering::Relaxed);
        if self.st.modal != Some(Modal::Walls) {
            self.toggle_modal(Modal::Walls, false);
            if self.st.modal != Some(Modal::Walls) {
                return;
            }
        }
        let gen = self.st.walls.gen + 1;
        if self.st.walls.listed {
            // the deck stays on screen until the new listing arrives (typing in the search must not flash an empty hand)
            self.st.walls.gen = gen;
            self.st.walls.back = back;
            self.st.walls.slide_ms = self.st.set.wall_slide.max(0) as u64;
        } else {
            let o = std::mem::take(&mut self.st.walls);
            self.st.walls = Walls { gen, back, target: o.target, pick: crate::proc::have("neri-files"), query: o.query, typing: o.typing, favs_only: o.favs_only, cards: o.cards, slide_ms: self.st.set.wall_slide.max(0) as u64, ..Default::default() };
        }
        let f = Filter { favs: self.st.set.wall_favs.clone(), favs_only: self.st.walls.favs_only, query: self.st.walls.query.clone(), scheme: self.st.set.wall_scheme.clone() };
        let (wd, cur, tx, sort) = (self.st.set.wall_dir.clone(), crate::wall::own(&self.st.set), self.tx.clone(), self.st.set.wall_sort.clone());
        let _ = std::thread::Builder::new().name("walls-list".into()).spawn(move || {
            crate::wall::lower_priority();
            let d = dir(&wd, cur.as_deref());
            let (files, more, skipped) = list(&d, &sort, &f);
            let _ = tx.send(Msg::WallsListed(gen, d, files, more, skipped));
            // кеш миниатюр общий с neri-files: убрать старое (раз в сутки), уже после списка
            crate::icons::thumbs_tidy();
        });
        self.dirty(&SKind::Modal);
    }

    /// папка прочитана: клетки, текущие обои под клавиатурой и видны, нить миниатюр — с их строк
    pub fn walls_listed(&mut self, gen: u64, dir: PathBuf, files: Vec<PathBuf>, more: usize, skipped: usize) {
        if gen != self.st.walls.gen || self.st.modal != Some(Modal::Walls) {
            return;
        }
        let tiles: Arc<[PathBuf]> = std::iter::once(crate::wall::generated()).chain(files).collect();
        let own = crate::wall::own(&self.st.set);
        let cur = own.and_then(|p| tiles.iter().skip(1).position(|t| *t == p).map(|i| i + 1)).unwrap_or(0);
        let top = cur;
        let q = Arc::new((Mutex::new(Q { top, have: vec![false; tiles.len()], stop: false }), Condvar::new()));
        let tx = self.tx.clone();
        spawn(tiles.clone(), q.clone(), self.st.set.wall_scheme.clone(), move |i, img, pal| tx.send(Msg::WallThumb(gen, i, img, pal)).is_ok());
        let o = std::mem::take(&mut self.st.walls);
        let opened = if o.listed { None } else { Some(std::time::Instant::now()) };
        let scheme = self.st.set.wall_scheme.clone();
        let tx = self.tx.clone();
        crate::wallcolour::pass(tiles.clone(), cur, scheme, move |b| tx.send(Msg::WallsColours(gen, b)).is_ok());
        self.st.walls = Walls { gen, dir, tiles, cur, top, back: o.back, more, skipped, query: o.query, typing: o.typing, favs_only: o.favs_only, target: o.target, pick: o.pick, listed: true, slide_ms: o.slide_ms, cards: o.cards, worker: Some(Worker(q)), opened, ..Default::default() };
        self.dirty(&SKind::Modal);
    }

    /// закрыть с уходом: рука опускается, шапка и примерка уезжают вверх, а примеренные обои и цвета растворяются в свои
    /// (колода уже не рисует свою копию обоев: под ней те же); потом — walls_back_now. Без движения — сразу
    pub fn walls_back(&mut self) {
        if self.st.modal != Some(Modal::Walls) || !self.st.set.anim() || self.st.walls.tiles.is_empty() {
            return self.walls_back_now();
        }
        if self.st.walls.leaving.is_some() {
            return;
        }
        self.st.walls.leaving = Some(std::time::Instant::now());
        if self.st.wall_preview.take().is_some() {
            self.preview_accent(None);
            self.sync_wall();
        }
        self.dirty(&SKind::Modal);
    }

    /// закрыть сразу; открыт из настроек — вернуться на вкладку «обои»
    pub fn walls_back_now(&mut self) {
        let back = self.st.walls.back;
        self.close_modal();
        if back {
            self.open_settings_tab("wall");
        }
    }

    /// отпустить миниатюры и нить (close_modal)
    pub fn walls_free(&mut self) {
        // закрыли, не выбрав: вернуть свои обои и свои цвета, сразу
        if self.st.wall_preview.take().is_some() {
            self.st.wall_instant = !crate::orbitkit::on(&self.st);
            self.preview_accent(None);
            self.sync_wall();
        }
        let gen = self.st.walls.gen;
        self.st.walls = Walls { gen, ..Default::default() };
        neri_px::trim_heap();
    }

    pub fn walls_thumb(&mut self, gen: u64, i: usize, img: Option<Img>, pal: Option<crate::wallpal::Palette>) {
        let wl = &mut self.st.walls;
        if gen != wl.gen || self.st.modal != Some(Modal::Walls) {
            return;
        }
        // рука — кольцо (после последней карты первая): то же окно, что у нити миниатюр. Прежняя проверка по окну сетки
        // выбрасывала карты слева от передней, и нить делала их снова и снова (≈100 мс процессора на каждую карту)
        if ring(wl.top, wl.tiles.len(), hand() + SPARE).contains(&i) {
            // the palette came with the thumbnail; if the mode was changed meanwhile, walls_mode made the cards' palettes again and this one is for the old mode
            if let (Some(p), true) = (pal, img.is_some()) {
                wl.pals.insert(i, p);
            }
            wl.thumbs.insert(i, img.map(Rc::new));
            // запасные карты не видны: перерисовывать нечего
            if ring(wl.top, wl.tiles.len(), hand()).contains(&i) {
                self.dirty(&SKind::Modal);
            }
        } else if let Some(w) = &wl.worker {
            // пока делалась, её прокрутили из виду: понадобится — сделается снова
            if let Ok(mut q) = w.0 .0.lock() {
                q.have[i] = false;
            }
        }
    }

    /// прокрутить так, чтобы клетка i была видна
    fn walls_show(&mut self, i: usize) {
        // миниатюры — у руки: передняя и по hand() с каждой стороны (и запасные)
        self.st.walls.top = i;
        self.walls_sync();
    }

    /// окно сдвинулось: лишние миниатюры — отпустить, нити — новое окно
    fn walls_sync(&mut self) {
        let wl = &mut self.st.walls;
        let win = ring(wl.top, wl.tiles.len(), hand() + SPARE);
        let gone: Vec<usize> = wl.thumbs.keys().copied().filter(|i| !win.contains(i)).collect();
        for i in &gone {
            wl.thumbs.remove(i);
        }
        if let Some(w) = &wl.worker {
            if let Ok(mut q) = w.0 .0.lock() {
                q.top = wl.top;
                for i in gone {
                    q.have[i] = false;
                }
            }
            w.0 .1.notify_all();
        }
        self.dirty(&SKind::Modal);
    }

    pub fn walls_scroll(&mut self, d: i32) {
        let n = self.st.walls.tiles.len();
        if n == 0 {
            return;
        }
        let to = (self.st.walls.cur as i64 + d as i64).rem_euclid(n as i64) as usize;
        self.walls_front(to);
    }

    /// карта i — вперёд: показать её на столе и подтянуть миниатюры
    pub fn walls_front(&mut self, i: usize) {
        if i >= self.st.walls.tiles.len() {
            return;
        }
        // рука скользит от прежней передней к новой (далёкий прыжок — не больше трёх карт хода)
        let n = self.st.walls.tiles.len() as f32;
        let mut k = i as f32 - self.st.walls.cur as f32;
        if k > n / 2.0 {
            k -= n;
        } else if k < -n / 2.0 {
            k += n;
        }
        // a new step during a slide carries on from where the hand is now, at the speed it has now
        let (x, v) = hand_state_now(&self.st.walls);
        let k = (k + x).clamp(-(hand() as f32), hand() as f32);
        if k != 0.0 {
            self.st.walls.slide = Some(Slide { x0: k, v0: v, at: std::time::Instant::now() });
        }
        self.st.walls.cur = i;
        self.st.walls.peek = false;
        self.walls_show(i);
        self.walls_preview(i);
        self.dirty(&SKind::Modal);
    }

    /// выбрать: передняя карта растёт в обои (если анимации есть), потом обои ставятся
    /// выбрать: сразу поставить, без анимации; карта говорит «поставлено», колода остаётся открытой (Esc — закрыть)
    /// swatch `k` of the front card's palette becomes the accent of the preview (and, with "set wallpaper", of the desktop)
    pub fn walls_colour(&mut self, k: usize) {
        let i = self.st.walls.cur;
        if self.st.walls.pals.get(&i).and_then(|p| p.swatches.get(k)).is_none() {
            return;
        }
        self.st.walls.swatch_pick.insert(i, k);
        let c = chosen(&self.st.walls, i);
        self.preview_accent(c);
        self.dirty(&SKind::Modal);
    }

    /// the next palette mode (tonal, as in picture, vivid, muted, mono): every card's palette is made again in it, and the desktop preview follows
    pub fn walls_mode(&mut self) {
        let next = crate::wall::next_scheme(&self.st.set.wall_scheme);
        self.st.set.wall_scheme = next.into();
        let scheme = self.st.set.wall_scheme.clone();
        let wl = &mut self.st.walls;
        wl.swatch_pick.clear();
        let loaded: Vec<usize> = wl.pals.keys().copied().collect();
        for i in loaded {
            if let Some(Some(im)) = wl.thumbs.get(&i) {
                let p = crate::wallpal::palette_of_img(im, &scheme);
                wl.pals.insert(i, p);
            }
        }
        let c = chosen(&self.st.walls, self.st.walls.cur);
        self.preview_accent(c);
        self.settings_changed();
        self.dirty(&SKind::Modal);
    }

    pub fn walls_choose(&mut self, i: usize) {
        if i != self.st.walls.cur {
            return self.walls_front(i);
        }
        let Some(p) = self.st.walls.tiles.get(i).cloned() else { return };
        self.st.wall_preview = None;
        self.st.wall_instant = !crate::orbitkit::on(&self.st);
        // сначала обои (иначе пересчёт настроек на миг вернул бы прежние), потом примеренный акцент становится настоящим
        self.walls_set(&if i == 0 { String::new() } else { p.to_string_lossy().to_string() });
        if let Some((a, a2)) = self.st.accent_preview.take() {
            let hex = format!("#{a:06x}");
            self.st.set.accent2 = a2.map(|c| format!("#{c:06x}")).unwrap_or_default();
            self.st.set.accent = hex.clone();
            self.st.hex.set(&hex);
            self.settings_changed();
        }
        self.st.walls.set_now = Some(i);
        // поставлено: короткое празднование на карте, потом колода закрывается сама (без анимаций — сразу)
        if self.st.set.anim() {
            self.st.walls.set_at = Some(std::time::Instant::now());
            self.dirty(&SKind::Modal);
        } else {
            self.walls_back();
        }
    }

    /// раз в тик: празднование кончилось — закрыть колоду. В следующий раз она откроется на этих обоях
    pub fn walls_set_tick(&mut self) {
        if self.st.modal != Some(Modal::Walls) {
            return;
        }
        if self.st.walls.set_at.is_some_and(|t| t.elapsed() >= SET_FX) {
            self.st.walls.set_at = None;
            self.walls_back();
        }
        if self.st.walls.leaving.is_some_and(|t| t.elapsed() >= LEAVE) {
            self.walls_back_now();
        }
    }

    /// F: избранное — сердце на карте, метка на ленте
    pub fn walls_fav(&mut self) {
        let wl = &self.st.walls;
        let i = wl.cur;
        if i == 0 || i >= wl.tiles.len() {
            return;
        }
        let p = wl.tiles[i].to_string_lossy().to_string();
        let favs = &mut self.st.set.wall_favs;
        if let Some(k) = favs.iter().position(|f| *f == p) {
            favs.remove(k);
        } else {
            favs.push(p);
        }
        self.settings_changed();
        self.dirty(&SKind::Modal);
    }

    /// поставить обои отсюда (пусто — пиксельные): выбор здесь главнее skwd-wall
    fn walls_set(&mut self, p: &str) {
        let target = self.st.walls.target;
        if target != Target::Login {
            if self.st.skwd_drives() {
                self.st.set.wall_skwd = false;
            }
            self.set_wall(p);
        }
        if target != Target::Desktop {
            // экран входа: пиксельные из палитры (клетка 0) или своя картинка
            if p.is_empty() {
                self.st.set.greet_wall = "pixel".into();
            } else {
                self.st.set.greet_wall = "image".into();
                self.st.set.greet_wall_file = neri_px::paths::expand(p).to_string_lossy().to_string();
            }
            self.settings_changed();
        }
    }


    /// примерить карточку i на самом столе (DH1): не сохраняется; закрытие выбора возвращает свои обои
    pub fn walls_preview(&mut self, i: usize) {
        if self.st.walls.target == Target::Login || self.st.walls.previewing == Some(i) {
            return;
        }
        let Some(p) = self.st.walls.tiles.get(i).cloned() else { return };
        self.st.walls.previewing = Some(i);
        self.st.walls.set_now = None;
        self.st.wall_preview = Some(if i == 0 { None } else { Some(p) });
        // trying a card shows it at once (the e2e case `walltrans` holds this); the set celebration marks the choice
        self.st.wall_instant = !crate::orbitkit::on(&self.st);
        self.sync_wall();
        self.dirty(&SKind::Modal);
    }


    /// другая папка или файл — через окно выбора neri-files. Выбор обоев на это время закрыт
    /// (он слой поверх окон, окно выбора открылось бы под ним), потом открывается снова
    pub fn walls_ask(&mut self, folder: bool) {
        let back = self.st.walls.back;
        let from = self.st.walls.dir.clone();
        self.close_modal();
        let tx = self.tx.clone();
        let title = crate::i18n::tr(if folder { "папка обоев" } else { "обои" }).to_string();
        std::thread::spawn(move || {
            let got = if folder {
                crate::proc::files_pick("dir", &from, &["--title", &title])
            } else {
                let pats: Vec<String> = crate::wall::IMAGES.iter().map(|e| format!("*.{e}")).collect();
                let filter = format!("Images|{}|image/png;image/jpeg;image/webp", pats.join(";"));
                crate::proc::files_pick("open", &from, &["--title", &title, "--filter", &filter])
            };
            let _ = tx.send(Msg::WallsAsked(folder, got, back));
        });
    }

    /// папка обоев из настроек: окно выбора neri-files (настройки на это время закрыты: они слой
    /// поверх окон), потом выбор обоев на новой папке и назад в настройки; отмена — сразу назад
    pub fn wall_dir_ask(&mut self) {
        let s = &self.st.set;
        let from = if s.wall_dir.trim().is_empty() { neri_px::paths::pictures() } else { neri_px::paths::expand(&s.wall_dir) };
        self.close_modal();
        let tx = self.tx.clone();
        let title = crate::i18n::tr("папка обоев").to_string();
        std::thread::spawn(move || {
            let got = crate::proc::files_pick("dir", &from, &["--title", &title]);
            let _ = tx.send(Msg::WallDir(got));
        });
    }

    pub fn wall_dir_picked(&mut self, got: Option<String>) {
        match got {
            Some(d) => {
                self.st.set.wall_dir = d;
                self.walls_start(true);
            }
            None => self.open_settings_tab("wall"),
        }
    }

    /// в поле пути вписали папку: она — папка обоев, и выбор открывается на ней
    pub fn wall_dir_typed(&mut self, p: &str) -> bool {
        let p = p.trim();
        if p.is_empty() || !neri_px::paths::expand(p).is_dir() {
            return false;
        }
        self.st.set.wall_dir = p.to_string();
        self.st.wall_field.set(&self.st.set.wallpaper.clone());
        self.st.field_focus = None;
        self.walls_open(true);
        true
    }

    /// ответ окна выбора: папка — открыть выбор на ней, файл — поставить обои, отмена — назад в выбор
    pub fn walls_asked(&mut self, folder: bool, got: Option<String>, back: bool) {
        match (folder, got) {
            (true, Some(d)) => {
                // сохранится само (flush); пересобирать тему и обои ради папки незачем
                self.st.set.wall_dir = d;
                self.walls_start(back);
            }
            (false, Some(p)) => {
                self.walls_set(&p);
                if back {
                    self.open_settings_tab("wall");
                }
            }
            (_, None) => self.walls_start(back),
        }
    }

    pub fn walls_key(&mut self, e: &KeyEvent) {
        // колода уходит: клавиши уже не нужны
        if self.st.walls.leaving.is_some() {
            return;
        }
        let n = self.st.walls.tiles.len();
        let cur = self.st.walls.cur;
        if self.st.walls.typing {
            return self.walls_type(e);
        }
        let to = match e.keysym {
            Keysym::Escape if self.st.walls.peek => {
                self.st.walls.peek = false;
                self.dirty(&SKind::Modal);
                return;
            }
            Keysym::Escape if !self.st.walls.query.is_empty() => return self.walls_query(String::new()),
            Keysym::Escape => return self.walls_back(),
            Keysym::Tab | Keysym::ISO_Left_Tab => return self.walls_view(!self.st.walls.favs_only),
            Keysym::slash => {
                self.st.walls.typing = true;
                self.dirty(&SKind::Modal);
                return;
            }
            Keysym::Return | Keysym::KP_Enter => return self.walls_choose(cur),
            Keysym::space => {
                self.st.walls.peek = !self.st.walls.peek;
                self.dirty(&SKind::Modal);
                return;
            }
            // по кругу: за последней — первая, перед первой — последняя
            Keysym::Right | Keysym::Down => (cur + 1) % n.max(1),
            Keysym::Left | Keysym::Up => (cur + n.max(1) - 1) % n.max(1),
            Keysym::Page_Down => (cur + page()) % n.max(1),
            Keysym::Page_Up => (cur + n.max(1) * page() - page()) % n.max(1),
            Keysym::Home => 0,
            Keysym::End => n.saturating_sub(1),
            _ => match crate::keys::latin_letter(e) {
                Some('F') => return self.walls_fav(),
                Some('S') => return self.walls_sort(),
                Some('R') if n > 1 => (neri_px::time::unix_now() as usize).wrapping_mul(2654435761) % n,
                _ => return,
            },
        };
        self.walls_front(to.min(n.saturating_sub(1)));
    }

    /// keys while the search box has them: letters go into the name, Backspace takes one out, Enter or Esc hand the keys back
    fn walls_type(&mut self, e: &KeyEvent) {
        let mut q = self.st.walls.query.clone();
        match e.keysym {
            Keysym::Return | Keysym::KP_Enter => self.st.walls.typing = false,
            Keysym::Escape => {
                self.st.walls.typing = false;
                if !q.is_empty() {
                    return self.walls_query(String::new());
                }
            }
            Keysym::BackSpace => {
                q.pop();
                return self.walls_query(q);
            }
            _ => {
                let Some(t) = e.utf8.as_deref().filter(|t| t.chars().all(|c| !c.is_control())) else { return };
                if t.is_empty() || q.chars().count() >= 40 {
                    return;
                }
                q.push_str(t);
                return self.walls_query(q);
            }
        }
        self.dirty(&SKind::Modal);
    }

    /// a new search text: the deck is listed again with only the names that contain it
    pub fn walls_query(&mut self, q: String) {
        self.st.walls.query = q;
        let back = self.st.walls.back;
        self.walls_start(back);
    }

    /// favourites only (true) or everything (false)
    pub fn walls_view(&mut self, favs: bool) {
        if self.st.walls.favs_only == favs {
            return;
        }
        self.st.walls.favs_only = favs;
        let back = self.st.walls.back;
        self.walls_start(back);
    }

    /// the colours of the cards read ahead on the quiet thread arrived: they paint the ribbon
    pub fn walls_colours(&mut self, gen: u64, b: Vec<(usize, Option<u32>)>) {
        if gen != self.st.walls.gen || self.st.modal != Some(Modal::Walls) {
            return;
        }
        self.st.walls.accents.extend(b);
        self.dirty(&SKind::Modal);
    }

    /// S или кнопка: по имени ↔ новые первыми (колода перечитывается в новом порядке)
    pub fn walls_sort(&mut self) {
        self.st.set.wall_sort = match self.st.set.wall_sort.as_str() {
            "" => "new",
            "new" => "hue",
            _ => "",
        }
        .into();
        self.settings_changed();
        let back = self.st.walls.back;
        self.walls_start(back);
    }
}

/// для `shot walls`: папка-образец с картинками в тонах палитры, без нити и диска
pub fn mock(st: &mut State) {
    // показ на своих обоях (offscreen, не снимок экрана): NERI_SHOT_WALLDIR — папка с картинками
    if let Some(d) = std::env::var_os("NERI_SHOT_WALLDIR") {
        let d = PathBuf::from(d);
        let (files, _, _) = list(&d, "", &Filter::default());
        let tiles: Arc<[PathBuf]> = std::iter::once(PathBuf::from("/shot/wallpaper.png")).chain(files).collect();
        let cur = 4.min(tiles.len().saturating_sub(1));
        let mut thumbs = HashMap::new();
        let mut pals = HashMap::new();
        for i in 1..tiles.len().min(cur + hand() + 1) {
            let img = make(&tiles[i]);
            if let Some(im) = &img {
                pals.insert(i, crate::wallpal::palette_of_img(im, &st.set.wall_scheme));
            }
            thumbs.insert(i, img.map(Rc::new));
        }
        // за колодой — передняя карта во весь экран, как её показывает слой обоев (примерка)
        if let Ok(full) = crate::wall::open_any(&tiles[cur]) {
            let f = crate::wall::upright(full, crate::wall::orientation_of(&tiles[cur])).thumbnail(1920, 1920).to_rgba8();
            let px = f.pixels().map(|p| 0xff00_0000 | (p.0[0] as u32) << 16 | (p.0[1] as u32) << 8 | p.0[2] as u32).collect();
            st.wall = Some(Rc::new(Img { w: f.width() as i32, h: f.height() as i32, px }));
        }
        st.walls = Walls { gen: 1, dir: d, tiles, thumbs, pals, cur, top: cur.saturating_sub(hand()), back: true, pick: true, previewing: Some(cur), ..Default::default() };
        return;
    }
    // walls-accent: солнца разных цветов и акцент из обоев — на карточках видны разные полосы палитры (DH1)
    let colorful = st.set.wall_accent;
    let t = st.t;
    let names = ["dusk-field.png", "pixel-rain.jpg", "ash-city.png", "night-train.webp", "tokyo-2.jpg", "tokyo-10.jpg", "lantern.png", "snow-dither.png", "neon-alley.jpg", "moon-sea.png"];
    let dir = config::home().join("Pictures/Wallpapers");
    let tiles: Arc<[PathBuf]> = std::iter::once(PathBuf::from("/shot/wallpaper.png")).chain(names.iter().map(|n| dir.join(n))).collect();
    let (w, h) = (TW - 6, TH - 6);
    let tones = [t.bg, t.panel, t.surface_hi, t.dim, t.red, t.ember, t.text_dim];
    let mut thumbs = HashMap::new();
    let mut pals = HashMap::new();
    for i in 0..tiles.len() {
        // полосы горизонта и «солнце»: у каждой своя высота и тон, чтобы клетки различались
        let mut px = vec![0u32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let band = (y * 5 / h + i as i32) as usize % tones.len();
                let (sx, sy) = (w * (2 + i as i32 % 5) / 8, h / 3 + i as i32 % 3 * 6);
                let sun = (x - sx).pow(2) + (y - sy).pow(2) < (10 + i as i32 % 4 * 3).pow(2);
                let sun_c = if colorful { [0xe0503a, 0xe8a33a, 0x4fb36a, 0x3a8fe0, 0xa05ae0, 0xe05aa0, 0x3ac8c8, 0xd0d040, 0xe07a3a, 0x5a6ae0, 0x40a080][i % 11] } else { t.ember.0 & 0xffffff };
                let c = if sun { sun_c } else { tones[band].0 & 0xffffff };
                px[(y * w + x) as usize] = 0xff000000 | c;
            }
        }
        let img = Img { w, h, px };
        if colorful && i != 7 {
            pals.insert(i, crate::wallpal::palette_of_img(&img, &st.set.wall_scheme));
        }
        thumbs.insert(i, if i == 7 { None } else { Some(Rc::new(img)) });
    }
    // NERI_SHOT_MOTION=MS: the deck was opened MS ms ago (the opening strip of tools/motion-strip.py)
    let opened = std::env::var("NERI_SHOT_MOTION").ok().and_then(|v| v.split(':').next()?.parse::<u64>().ok()).and_then(|ms| std::time::Instant::now().checked_sub(std::time::Duration::from_millis(ms)));
    st.walls = Walls { gen: 1, dir, tiles, thumbs, cur: 2, back: true, pick: true, pals, opened, ..Default::default() };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-walls-{name}-{}", std::process::id()));
        crate::config::rm_dir(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn list_and_thumbs() {
        let _env = crate::wallcolour::CACHE_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let d = tmp("list");
        // кеш миниатюр — во временной папке, не в настоящем ~/.cache. Другие тесты кеш не читают;
        // переменная возвращается в конце
        let was = std::env::var_os("XDG_CACHE_HOME");
        std::env::set_var("XDG_CACHE_HOME", d.join("cache"));
        image::RgbaImage::from_pixel(400, 300, image::Rgba([200, 40, 30, 255])).save(d.join("b10.png")).unwrap();
        image::RgbImage::from_pixel(1000, 200, image::Rgb([20, 40, 200])).save(d.join("b2.jpg")).unwrap();
        image::RgbaImage::from_pixel(90, 160, image::Rgba([0, 255, 0, 255])).save(d.join("A1.png")).unwrap();
        std::fs::write(d.join(".hidden.png"), b"x").unwrap();
        std::fs::write(d.join("notes.txt"), b"x").unwrap();
        std::fs::write(d.join("broken.png"), b"not a png").unwrap();
        // formats the shell does not read: not in the deck, but counted (and said in the header), a hidden one and a text are not
        std::fs::write(d.join("photo.avif"), b"x").unwrap();
        std::fs::write(d.join("scan.TIFF"), b"x").unwrap();
        std::fs::write(d.join(".hidden.heic"), b"x").unwrap();
        let (v, more, skipped) = list(&d, "", &Filter::default());
        assert_eq!(skipped, 2, "the avif and the tiff (any case); not the hidden one, not the text");
        let names: Vec<String> = v.iter().map(|p| file_name(p)).collect();
        assert_eq!(names, ["A1.png", "b2.jpg", "b10.png", "broken.png"]);
        assert_eq!(more, 0);
        // любая картинка — ровно в окно клетки, пропорции любые; битая — None
        for p in &v[..3] {
            let img = make(p).unwrap();
            assert_eq!((img.w, img.h), (TW - 6, TH - 6), "{}", p.display());
        }
        assert!(make(&v[3]).is_none());
        // второй раз — из кеша
        assert!(std::fs::read_dir(d.join("cache/neri/thumbs")).unwrap().count() >= 3);
        match was {
            Some(v) => std::env::set_var("XDG_CACHE_HOME", v),
            None => std::env::remove_var("XDG_CACHE_HOME"),
        }
        crate::config::rm_dir(&d);
    }

    #[test]
    fn worker_follows_the_window() {
        let d = tmp("worker");
        let tiles: Arc<[PathBuf]> = (0..60).map(|i| d.join(format!("{i}.png"))).collect();
        let q = Arc::new((Mutex::new(Q { top: 0, have: vec![false; tiles.len()], stop: false }), Condvar::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(tiles, q.clone(), String::new(), move |i, _, _| tx.send(i).is_ok());
        let w = Worker(q.clone());
        let got = |n: usize| -> Vec<usize> { (0..n).map(|_| rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap()).collect() };
        // передняя — первой, потом по кругу: у первой карты соседи слева — последние в папке
        let want = ring(0, 60, hand() + SPARE);
        let a = got(want.len());
        assert_eq!(a[0], 0, "the front card first");
        let (mut a, mut want) = (a, want);
        a.sort();
        want.sort();
        assert_eq!(a, want);
        assert!(a.contains(&59), "the card before the first is the last one");
        assert!(rx.recv_timeout(std::time::Duration::from_millis(200)).is_err());
        // закрыли — нить выходит и роняет send
        drop(w);
        assert!(matches!(rx.recv_timeout(std::time::Duration::from_secs(5)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected)));
        crate::config::rm_dir(&d);
    }

    #[test]
    fn the_arc_is_symmetric_and_the_front_card_stands_out() {
        let (w, h) = (1920, 1080);
        let (l, c, r) = (fan(-1.0, w, h, 1.0), fan(0.0, w, h, 1.0), fan(1.0, w, h, 1.0));
        assert_eq!(l.cx + r.cx, 2 * c.cx, "left and right mirror about the centre");
        assert_eq!(l.cy, r.cy);
        assert!((l.angle + r.angle).abs() < 1e-6 && c.angle == 0.0 && r.angle > 0.0, "cards lean outward along the arc");
        assert!(c.cy < r.cy, "the middle is higher than the edges");
        assert!(c.scale > r.scale, "the front card is bigger");
        // sliding is continuous: half a card on is between the two places
        let m = fan(0.5, w, h, 1.0);
        assert!(m.cx > c.cx && m.cx < r.cx && m.angle > 0.0 && m.angle < r.angle);
        assert!(fan(0.0, w, h, 1.4).scale > c.scale, "the card-size setting scales it");
    }

    #[test]
    fn a_turned_picture_lands_where_it_should() {
        use crate::gfx::Canvas;
        // a 10x10 opaque square turned by a quarter turn about its centre is the same square; turned by nothing and shifted, it moves
        let src = vec![0xffff_ffffu32; 100];
        let mut buf = vec![0u32; 40 * 40];
        {
            let mut cv = Canvas::new(&mut buf, 40, 40);
            cv.image_xform(&src, 10, 10, 20, 20, std::f32::consts::FRAC_PI_2, 1.0, 1.0);
        }
        assert_eq!(buf[20 * 40 + 20], 0xffff_ffff, "the centre is covered");
        assert_eq!(buf[20 * 40 + 27], 0, "outside the square stays clear");
        assert_eq!(buf[3 * 40 + 3], 0);
        let mut buf = vec![0u32; 40 * 40];
        {
            let mut cv = Canvas::new(&mut buf, 40, 40);
            cv.image_xform(&src, 10, 10, 10, 30, 0.0, 2.0, 1.0);
        }
        assert_eq!(buf[30 * 40 + 18], 0xffff_ffff, "scaled by two: 20 px wide about x = 10");
        assert_eq!(buf[30 * 40 + 22], 0);
    }

    #[test]
    fn the_hand_goes_round_without_repeating() {
        assert_eq!(ring(0, 10, 2), vec![0, 1, 9, 2, 8]);
        assert_eq!(ring(9, 10, 1), vec![9, 0, 8]);
        assert_eq!(ring(0, 3, 4), vec![0, 1, 2], "a small folder shows each card once");
        assert_eq!(reach_lr(3), (1, 1));
        assert_eq!(reach_lr(100), (hand(), hand()));
        assert_eq!(reach_lr(1), (0, 0));
    }

    #[test]
    fn the_hand_slide_is_one_continuous_motion() {
        let w = 30.0;
        // it comes to rest on the front card and never runs past it by more than a hair
        let (x, v) = spring(2.0, 0.0, 1.0, w);
        assert!(x.abs() < 0.001 && v.abs() < 0.01, "rest after a second: {x} {v}");
        let mut worst = 0.0f32;
        for i in 0..200 {
            let (x, _) = spring(2.0, 0.0, i as f32 / 100.0, w);
            worst = worst.min(x);
        }
        assert!(worst > -0.001, "no overshoot from rest: {worst}");
        // a retarget half-way keeps position and speed: the new slide begins exactly where the old one was
        let (x1, v1) = spring(2.0, 0.0, 0.05, w);
        let (xa, va) = spring(x1 + 1.0, v1, 0.0, w);
        assert!((xa - (x1 + 1.0)).abs() < 1e-6 && (va - v1).abs() < 1e-6);
        // the speed is continuous across a retarget that changes only the distance
        let (_, v2) = spring(x1, v1, 0.001, w);
        assert!((v2 - v1).abs() < 1.0, "speed jumps: {v1} -> {v2}");
    }

    #[test]
    fn the_orbit_row_is_flat_symmetric_and_the_front_card_leads() {
        let (w, h, bh) = (1920, 1080, O_CARD_H);
        let (f, kf) = flat(0.0, w, h, 1.0, bh);
        let (l, kl) = flat(-1.0, w, h, 1.0, bh);
        let (r, kr) = flat(1.0, w, h, 1.0, bh);
        assert_eq!(f.angle, 0.0, "no turning in the Orbit row");
        assert_eq!(f.cx, w / 2);
        assert_eq!(w - r.cx, l.cx + (w - 2 * (w / 2)), "mirror image about the middle");
        assert!(f.scale > l.scale && f.cy < l.cy, "the front card is larger and lifted");
        assert!(kf > kl && (kl - kr).abs() < 1e-6, "farther cards are fainter, both sides the same");
        // while the hand slides the card moves continuously
        let (a, _) = flat(0.5, w, h, 1.0, bh);
        assert!(a.cx > f.cx && a.cx < r.cx);
        // the bottoms of all cards of the row are on one line (up to the lift of the front card)
        let bottom = |g: &Fan| g.cy as f32 + bh as f32 * g.scale / 2.0;
        assert!(bottom(&f) <= bottom(&l) + 1.0);
    }

    #[test]
    fn rounding_a_card_fades_the_corner_and_keeps_the_middle() {
        let (w, h) = (40, 30);
        let mut px = vec![0xff80_8080u32; (w * h) as usize];
        round_mask(&mut px, w, R::new(0, 0, w, h), 10);
        assert_eq!(px[0] >> 24, 0, "the corner pixel is gone");
        assert_eq!(px[(15 * w + 20) as usize], 0xff80_8080, "the middle is untouched");
        assert_eq!(px[(h * w - 1) as usize] >> 24, 0, "all four corners");
        assert!(px[..(10 * w) as usize].iter().any(|p| (1..255).contains(&(p >> 24))), "the arc is anti-aliased");
    }
}
