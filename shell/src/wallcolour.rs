// The colour of every wallpaper in the deck's folder, read ahead on a quiet thread: the ribbon under the header shows one segment per
// picture in the colour it would lead the desktop with, and "sort by colour" walks the hue wheel. Reading a picture means its cached
// thumbnail (icons::thumb, shared with neri-files), so a folder is decoded once; the answers are kept in ~/.cache/neri/wallcolours-MODE.tsv
// (mtime, size, accent, path), and a picture that changed is read again. Nothing here runs on the UI thread.
// i18n: none

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// what is known of one file: its mtime and size when read, and the accent (None: grey, nothing worth leading with)
type Entry = (i64, u64, Option<u32>);

pub struct Cache {
    path: PathBuf,
    map: HashMap<String, Entry>,
    dirty: bool,
}

impl Cache {
    pub fn load(scheme: &str) -> Cache {
        let path = neri_px::paths::cache_dir().join(format!("neri/wallcolours-{}.tsv", scheme.replace(|c: char| !c.is_ascii_alphanumeric(), "_")));
        let mut map = HashMap::new();
        for l in std::fs::read_to_string(&path).unwrap_or_default().lines() {
            let mut it = l.splitn(4, '\t');
            if let (Some(m), Some(s), Some(a), Some(p)) = (it.next(), it.next(), it.next(), it.next()) {
                if let (Ok(m), Ok(s)) = (m.parse(), s.parse()) {
                    map.insert(p.to_string(), (m, s, u32::from_str_radix(a, 16).ok()));
                }
            }
        }
        Cache { path, map, dirty: false }
    }

    /// the accent of a picture: from the cache while the file is unchanged, else read from its thumbnail (None inside: grey; outer None: unreadable)
    pub fn accent(&mut self, p: &Path, scheme: &str) -> Option<Option<u32>> {
        let md = std::fs::metadata(p).ok()?;
        let key = p.to_string_lossy().to_string();
        if let Some((m, s, a)) = self.map.get(&key) {
            if *m == md.mtime() && *s == md.len() {
                return Some(*a);
            }
        }
        let t = crate::icons::thumb(p, md.mtime(), 192)?;
        let img = crate::icons::from_rgba(&t);
        let a = crate::wallpal::palette_of_img(&img, scheme).accent.map(crate::wallpal::pack_rgb);
        self.map.insert(key, (md.mtime(), md.len(), a));
        self.dirty = true;
        Some(a)
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let mut text = String::new();
        for (p, (m, s, a)) in &self.map {
            text.push_str(&format!("{m}\t{s}\t{}\t{p}\n", a.map(|a| format!("{a:06x}")).unwrap_or_else(|| "-".into())));
        }
        if let Some(d) = self.path.parent() {
            let _ = std::fs::create_dir_all(d); // ignore-ok: a cache; without it the colours are read again next time
        }
        let _ = neri_px::paths::write_atomic(&self.path, &text); // ignore-ok: a cache; without it the colours are read again next time
        self.dirty = false;
    }
}

/// hue of a packed colour, 0..360
pub fn hue(c: u32) -> f32 {
    let (r, g, b) = (((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    if d == 0.0 {
        return 0.0;
    }
    let h = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    h * 60.0
}

/// order files round the hue wheel; pictures with no colour come last, in name order (the list is already in name order and the sort is stable)
pub fn sort_by_hue(files: &mut [PathBuf], scheme: &str) {
    let mut c = Cache::load(scheme);
    let mut key: HashMap<PathBuf, f32> = HashMap::new();
    for p in files.iter() {
        let k = c.accent(p, scheme).flatten().map_or(1000.0, hue);
        key.insert(p.clone(), k);
    }
    c.save();
    files.sort_by(|a, b| key[a].total_cmp(&key[b]));
}

/// the quiet pass: accents of every picture, front first, sent in batches (card number, accent); `go` says whether to go on
pub fn pass(tiles: std::sync::Arc<[PathBuf]>, from: usize, scheme: String, send: impl Fn(Vec<(usize, Option<u32>)>) -> bool + Send + 'static) {
    let _ = std::thread::Builder::new().name("walls-colours".into()).spawn(move || {
        crate::wall::idle_priority();
        let mut c = Cache::load(&scheme);
        let n = tiles.len();
        let mut batch = vec![];
        for k in 0..n {
            let i = (from + k) % n;
            if i == 0 {
                continue;
            }
            if let Some(a) = c.accent(&tiles[i], &scheme) {
                batch.push((i, a));
            }
            if batch.len() >= 12 {
                if !send(std::mem::take(&mut batch)) {
                    return;
                }
                c.save();
                // quiet: the hand's thumbnails come first
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
        }
        send(batch);
        c.save();
    });
}

/// tests that point XDG_CACHE_HOME somewhere else take this lock: the environment is one per process
#[cfg(test)]
pub(crate) static CACHE_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hue_wheel_and_the_cache() {
        let _env = crate::wallcolour::CACHE_ENV.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(hue(0xff0000) as i32, 0);
        assert_eq!(hue(0x00ff00) as i32, 120);
        assert_eq!(hue(0x0000ff) as i32, 240);
        let d = std::env::temp_dir().join(format!("neri-wc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test clean-up
        std::fs::create_dir_all(&d).unwrap();
        let was = std::env::var_os("XDG_CACHE_HOME");
        std::env::set_var("XDG_CACHE_HOME", d.join("c"));
        image::RgbaImage::from_pixel(64, 64, image::Rgba([20, 40, 220, 255])).save(d.join("blue.png")).unwrap();
        image::RgbaImage::from_pixel(64, 64, image::Rgba([220, 30, 30, 255])).save(d.join("red.png")).unwrap();
        let mut v = vec![d.join("blue.png"), d.join("red.png")];
        sort_by_hue(&mut v, "tonal");
        assert!(v[0].ends_with("red.png"), "red (hue ~0) before blue (hue ~240): {v:?}");
        // the second run reads the answers from the file
        assert!(Cache::load("tonal").map.len() >= 2);
        match was {
            Some(x) => std::env::set_var("XDG_CACHE_HOME", x),
            None => std::env::remove_var("XDG_CACHE_HOME"),
        }
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test clean-up
    }
}
