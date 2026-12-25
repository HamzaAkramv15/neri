// Explicit, reversible theming of GTK 3/4, libadwaita, Qt 5/6 and KDE apps: `neri toolkit apply | restore | status`
// and the buttons in Settings > Colour > programs. Written only on that action. The first apply stores the original
// of every file it may touch (or "was absent") and the previous gsettings values in ~/.local/state/neri/toolkit-backup;
// restore puts exactly that back. The colours come from the live palette (light or dark, accent) through the writers in recolor_apps.rs.
// i18n: inline pairs

use crate::recolor::*;
use crate::recolor_apps as a;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// every file apply may create or change, relative to the config folder (the KDE scheme lives under the data folder)
const FILES: &[&str] = &[
    "gtk-3.0/settings.ini", "gtk-3.0/gtk.css", "gtk-3.0/neri.css", "gtk-4.0/settings.ini", "gtk-4.0/gtk.css", "gtk-4.0/neri.css",
    "qt5ct/qt5ct.conf", "qt5ct/colors/neri.conf", "qt5ct/qss/neri.qss", "qt6ct/qt6ct.conf", "qt6ct/colors/neri.conf", "qt6ct/qss/neri.qss", "kdeglobals",
];
const SCHEME: &str = "color-schemes/Neri.colors";
/// the portal and libadwaita read these (org.gnome.desktop.interface)
const GS: &[&str] = &["color-scheme", "gtk-theme", "accent-color", "icon-theme"];

fn dir(cx: &Cx) -> PathBuf {
    cx.state.join("toolkit-backup")
}

fn paths(cx: &Cx) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = FILES.iter().map(|f| cx.cfg.join(f)).collect();
    v.push(cx.data.join(SCHEME));
    v
}

fn pixels(cx: &Cx) -> Vec<PathBuf> {
    std::fs::read_dir(cx.cfg.join("qt6ct/qss/neri")).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

fn gs_get(k: &str) -> Option<String> {
    if !which("gsettings") {
        return None;
    }
    output_of(&["gsettings", "get", "org.gnome.desktop.interface", k]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn applied(cx: &Cx) -> bool {
    dir(cx).join("manifest.json").is_file()
}

/// the originals, once: a second apply keeps the first backup, so restore always goes back to before Neri
fn backup(cx: &Cx, gs: bool) -> Res {
    if applied(cx) {
        return Ok(());
    }
    let d = dir(cx);
    std::fs::create_dir_all(d.join("files"))?;
    let mut files = vec![];
    for (i, p) in paths(cx).iter().enumerate() {
        let saved = if p.is_file() {
            std::fs::copy(p, d.join("files").join(i.to_string()))?;
            Some(i)
        } else {
            None
        };
        files.push(json!({"path": p, "saved": saved}));
    }
    let before: Vec<Value> = pixels(cx).iter().map(|p| json!(p)).collect();
    let prev: Vec<Value> = if gs { GS.iter().filter_map(|k| gs_get(k).map(|v| json!([k, v]))).collect() } else { vec![] };
    write(&d.join("manifest.json"), &(serde_json::to_string_pretty(&json!({"files": files, "pixels": before, "gsettings": prev})).unwrap_or_default() + "\n"))
}

/// the files are written; no gsettings, no signals (this is what the tests run)
pub fn write_files(cx: &Cx, p: &P) -> Res {
    let mut cx = cx.clone();
    cx.apps.insert("gtk".into());
    cx.apps.insert("qt".into());
    // GTK only edits a settings.ini that exists: make one, with our keys alone
    for v in ["3.0", "4.0"] {
        let ini = cx.cfg.join(format!("gtk-{v}/settings.ini"));
        if !ini.exists() {
            write(&ini, "[Settings]\n")?;
        }
    }
    a::qt6ct(&cx, p)?;
    a::kde(&cx, p)?;
    a::gtk(&cx, p)?;
    // qt6ct and qt5ct take the scheme, the Fusion style and the stylesheet only if their conf names them
    for (qt, other) in [("qt6ct", false), ("qt5ct", true)] {
        let conf = cx.cfg.join(format!("{qt}/{qt}.conf"));
        if other {
            write(&cx.cfg.join("qt5ct/colors/neri.conf"), &a::qt_scheme(p))?;
            write(&cx.cfg.join("qt5ct/qss/neri.qss"), &read_lossy(&cx.cfg.join("qt6ct/qss/neri.qss")).unwrap_or_default())?;
        }
        a::ini_set(&conf, "color_scheme_path", &cx.cfg.join(format!("{qt}/colors/neri.conf")).display().to_string(), "[Appearance]")?;
        a::ini_set(&conf, "custom_palette", "true", "[Appearance]")?;
        a::ini_set(&conf, "style", "Fusion", "[Appearance]")?;
        a::ini_set(&conf, "stylesheets", &cx.cfg.join(format!("{qt}/qss/neri.qss")).display().to_string(), "[Interface]")?;
    }
    Ok(())
}

pub fn apply(cx: &Cx, p: &P) -> Res {
    backup(cx, true)?;
    write_files(cx, p)?;
    // pictures the Qt style drew for the first time are ours: restore removes them
    let path = dir(cx).join("manifest.json");
    let mut m: Value = serde_json::from_str(&read_lossy(&path)?).unwrap_or(Value::Null);
    let old: Vec<String> = m["pixels"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let new: Vec<Value> = pixels(cx).iter().map(|p| p.display().to_string()).filter(|p| !old.contains(p)).map(Value::from).collect();
    m["created"] = Value::Array(new);
    write(&path, &(serde_json::to_string_pretty(&m).unwrap_or_default() + "\n"))
}

/// files back as they were (absent ones removed), gsettings back, the backup gone
pub fn restore(cx: &Cx, gs: bool) -> Res {
    let d = dir(cx);
    let m: Value = serde_json::from_str(&read_lossy(&d.join("manifest.json"))?).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    for f in m["files"].as_array().into_iter().flatten() {
        let Some(p) = f["path"].as_str().map(Path::new) else { continue };
        match f["saved"].as_u64() {
            Some(i) => {
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(d.join("files").join(i.to_string()), p)?;
            }
            None => crate::config::rm_file(p),
        }
    }
    for p in m["created"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
        crate::config::rm_file(p);
    }
    if gs {
        for kv in m["gsettings"].as_array().into_iter().flatten() {
            if let (Some(k), Some(v)) = (kv[0].as_str(), kv[1].as_str()) {
                gs_set(k, v);
            }
        }
    }
    std::fs::remove_dir_all(&d)
}

/// `neri toolkit apply [--accent #rrggbb [--light]] | restore | status`
pub fn run(args: &[&str]) -> i32 {
    let cx = Cx::new();
    let r = match args.first().copied() {
        Some("apply") => apply(&cx, &cx.palette(&args.iter().skip(1).map(|s| s.to_string()).collect::<Vec<_>>())).map(|_| crate::tf!("записано: GTK, libadwaita, Qt 5/6, KDE; прежнее сохранено, вернуть: neri toolkit restore", "written: GTK, libadwaita, Qt 5/6, KDE; the old files are saved, undo with: neri toolkit restore", "gravado: GTK, libadwaita, Qt 5/6, KDE; os arquivos antigos foram guardados, desfazer: neri toolkit restore")),
        Some("restore") if applied(&cx) => restore(&cx, true).map(|_| crate::tf!("возвращено, как было", "restored as it was", "restaurado como estava")),
        Some("restore") => Ok(crate::tf!("нечего возвращать: neri ничего не записывал", "nothing to restore: neri wrote nothing", "nada a restaurar: o neri não gravou nada")),
        Some("status") | None => Ok(if applied(&cx) { crate::tf!("записано; вернуть: neri toolkit restore", "written; undo with: neri toolkit restore", "gravado; desfazer: neri toolkit restore") } else { crate::tf!("не записано: neri не трогал GTK и Qt по этой кнопке", "not written: neri has not touched GTK or Qt through this button", "não gravado: o neri não mexeu no GTK nem no Qt por este botão") }),
        _ => {
            eprintln!("neri toolkit [apply | restore | status]");
            return 2;
        }
    };
    match r {
        Ok(s) => {
            println!("{s}");
            0
        }
        Err(e) => {
            eprintln!("neri toolkit: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-toolkit-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: a fresh scratch folder
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn apply_writes_every_toolkit_and_restore_returns_the_originals() {
        let h = scratch("a");
        let cx = Cx::at(&h, Default::default());
        std::fs::create_dir_all(cx.cfg.join("gtk-4.0")).unwrap();
        std::fs::write(cx.cfg.join("gtk-4.0/gtk.css"), "button { color: red; }\n").unwrap();
        std::fs::write(cx.cfg.join("kdeglobals"), "[General]\nfont=Mine\n").unwrap();
        let p = derive("#2a9d8f", 1.0, true);
        backup(&cx, false).unwrap();
        write_files(&cx, &p).unwrap();
        let rd = |f: &str| std::fs::read_to_string(cx.cfg.join(f)).unwrap();
        assert!(rd("gtk-4.0/neri.css").contains("@define-color accent_bg_color #2a9d8f"));
        assert!(rd("gtk-4.0/gtk.css").contains("@import") && rd("gtk-4.0/gtk.css").contains("button { color: red; }"));
        assert!(rd("gtk-3.0/settings.ini").contains("gtk-theme-name=adw-gtk3\n") && rd("gtk-3.0/settings.ini").contains("prefer-dark-theme=false"));
        for q in ["qt5ct", "qt6ct"] {
            let c = rd(&format!("{q}/{q}.conf"));
            assert!(c.contains("custom_palette=true") && c.contains("style=Fusion") && c.contains(&format!("{q}/colors/neri.conf")));
            assert!(c.contains("stylesheets="));
            assert!(rd(&format!("{q}/colors/neri.conf")).starts_with("[ColorScheme]"));
        }
        assert!(rd("kdeglobals").contains("font=Mine") && rd("kdeglobals").contains("ColorScheme=Neri"));
        assert!(cx.data.join(SCHEME).is_file());
        // a dark palette flips the base
        write_files(&cx, &derive("#2a9d8f", 1.0, false)).unwrap();
        assert!(rd("gtk-3.0/settings.ini").contains("gtk-theme-name=adw-gtk3-dark"));
        restore(&cx, false).unwrap();
        assert_eq!(rd("gtk-4.0/gtk.css"), "button { color: red; }\n");
        assert_eq!(rd("kdeglobals"), "[General]\nfont=Mine\n");
        for f in ["gtk-3.0/settings.ini", "gtk-4.0/neri.css", "qt5ct/qt5ct.conf", "qt6ct/qt6ct.conf", "qt6ct/qss/neri.qss"] {
            assert!(!cx.cfg.join(f).exists(), "{f} should be gone");
        }
        assert!(!applied(&cx) && !cx.data.join(SCHEME).exists());
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: scratch cleanup
    }

    #[test]
    fn a_second_apply_keeps_the_first_backup() {
        let h = scratch("b");
        let cx = Cx::at(&h, Default::default());
        std::fs::create_dir_all(&cx.cfg).unwrap();
        std::fs::write(cx.cfg.join("kdeglobals"), "[General]\nx=1\n").unwrap();
        backup(&cx, false).unwrap();
        write_files(&cx, &derive("#c4161c", 1.0, false)).unwrap();
        backup(&cx, false).unwrap();
        restore(&cx, false).unwrap();
        assert_eq!(std::fs::read_to_string(cx.cfg.join("kdeglobals")).unwrap(), "[General]\nx=1\n");
        let _ = std::fs::remove_dir_all(&h); // ignore-ok: scratch cleanup
    }
}
