// The Proton runner a Windows program needs: found in the folders Steam and Neri use, or fetched once, with the person's go-ahead, from the
// Proton-GE releases (GloriousEggroll/proton-ge-custom). The download is checked against the .sha512sum file of the same release; that
// catches a broken or cut download. It does not prove who made the file (the release has no signature), and the message says so.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// the x86_64 archive and its checksum file in the JSON of a GitHub release: (tag, archive name, archive url, size, checksum url)
pub fn pick_asset(release_json: &str) -> Option<(String, String, String, u64, String)> {
    let v: serde_json::Value = serde_json::from_str(release_json).ok()?;
    let tag = v.get("tag_name")?.as_str()?.to_string();
    let assets = v.get("assets")?.as_array()?;
    let find = |end: &str| {
        assets.iter().find_map(|a| {
            let n = a.get("name")?.as_str()?;
            // the x86_64 file, or an older release's file that names no architecture; never the ARM one
            if !(n.starts_with("GE-Proton") && n.ends_with(end) && !n.contains("aarch64")) {
                return None;
            }
            Some((n.to_string(), a.get("browser_download_url")?.as_str()?.to_string(), a.get("size").and_then(|s| s.as_u64()).unwrap_or(0)))
        })
    };
    let (name, url, size) = find(".tar.gz")?;
    let (_, sum_url, _) = find(".sha512sum")?;
    // the tag is a folder name too: only plain characters
    tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_').then_some((tag, name, url, size, sum_url))
}

/// "<hash>  <name>" → the hash, if it is for `name`
pub fn checksum_for(sumfile: &str, name: &str) -> Option<String> {
    sumfile.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let (h, n) = (it.next()?, it.next()?.trim_start_matches('*'));
        (n == name && h.len() == 128 && h.chars().all(|c| c.is_ascii_hexdigit())).then(|| h.to_lowercase())
    })
}

/// SE-2: the arguments of one download: https only (also after a redirect), a size ceiling so a wrong or hostile answer cannot fill the disk,
/// a time limit, and a resume of a half download
fn curl_args(url: &str, out: &Path, max_bytes: u64) -> Vec<String> {
    let mut a: Vec<String> = ["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--retry", "3", "--connect-timeout", "20", "--max-time", "3600", "--max-filesize"].map(String::from).to_vec();
    a.push(max_bytes.to_string());
    a.extend(["-A", "neri-game", "-C", "-", "-o"].map(String::from));
    a.push(out.display().to_string());
    a.push(url.to_string());
    a
}

fn curl(url: &str, out: &Path, max_bytes: u64) -> Result<(), String> {
    let st = Command::new("curl").args(curl_args(url, out, max_bytes)).stdin(Stdio::null()).status().map_err(|e| format!("curl: {e}"))?;
    st.success().then_some(()).ok_or_else(|| format!("the download of {url} failed"))
}

/// fetch the newest Proton-GE into `runners` (a folder of Neri's own); returns the runner folder. Resumes a half download. Err: a sentence.
pub fn prepare(runners: &Path, tmp: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(runners).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(tmp).map_err(|e| e.to_string())?;
    let rel = tmp.join("release.json");
    // the release page is fetched fresh each time: a resumed download would append the new page to the old one (two JSON documents in one file)
    let _ = std::fs::remove_file(&rel); // ignore-ok: none from before
    curl("https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest", &rel, 4 << 20)?;
    let (tag, name, url, size, sum_url) = pick_asset(&std::fs::read_to_string(&rel).map_err(|e| e.to_string())?).ok_or("the release page has no Proton-GE archive for x86_64")?;
    let dest = runners.join(&tag);
    if dest.join("proton").exists() {
        return Ok(dest);
    }
    eprintln!("neri-game: {tag}, {} MB, from github.com/GloriousEggroll/proton-ge-custom", size / 1_000_000);
    let sum = tmp.join(format!("{name}.sha512sum"));
    let _ = std::fs::remove_file(&sum); // ignore-ok: none from before; a checksum file is tiny, never resumed
    curl(&sum_url, &sum, 1 << 20)?;
    let want = checksum_for(&std::fs::read_to_string(&sum).map_err(|e| e.to_string())?, &name).ok_or("the checksum file does not name the archive")?;
    let tar = tmp.join(&name);
    curl(&url, &tar, 4 << 30)?;
    let got = Command::new("sha512sum").arg(&tar).output().map_err(|e| format!("sha512sum: {e}"))?;
    let got = String::from_utf8_lossy(&got.stdout).split_whitespace().next().unwrap_or("").to_lowercase();
    if got != want {
        let _ = std::fs::remove_file(&tar);
        return Err(format!("the download does not match its checksum (got {}…, wanted {}…): removed, nothing was installed", got.chars().take(12).collect::<String>(), &want[..12]));
    }
    eprintln!("neri-game: the checksum matches (it shows the file is whole; the release carries no signature, so it does not show who made it)");
    // unpack beside the final name, then rename: a half-unpacked runner is never taken for a whole one
    let part = runners.join(format!(".{tag}.part"));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    let st = Command::new("tar").args(["-xzf"]).arg(&tar).arg("-C").arg(&part).status().map_err(|e| format!("tar: {e}"))?;
    if !st.success() {
        let _ = std::fs::remove_dir_all(&part);
        return Err("unpacking the archive failed".into());
    }
    // the archive holds one folder named like the tag
    let inner = std::fs::read_dir(&part).map_err(|e| e.to_string())?.flatten().find(|e| e.path().join("proton").exists()).map(|e| e.path()).ok_or("the archive holds no runner")?;
    std::fs::rename(&inner, &dest).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&part);
    let _ = std::fs::remove_file(&tar);
    Ok(dest)
}

#[cfg(test)]
mod curl_tests {
    use super::*;

    // SE-2: every download is https-only (also after a redirect), has a size ceiling and a time limit
    #[test]
    fn a_download_is_https_only_and_size_limited() {
        let a = curl_args("https://example.org/x.tar.gz", Path::new("/tmp/x"), 123);
        let at = |k: &str| a.iter().position(|s| s == k).unwrap_or_else(|| panic!("{k} is missing: {a:?}"));
        assert_eq!(a[at("--proto") + 1], "=https");
        assert_eq!(a[at("--proto-redir") + 1], "=https");
        assert_eq!(a[at("--max-filesize") + 1], "123");
        assert!(a.iter().any(|s| s == "--max-time"));
        assert_eq!(a.last().unwrap(), "https://example.org/x.tar.gz");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REL: &str = r#"{"tag_name":"GE-Proton11-16","assets":[
        {"name":"GE-Proton11-16-aarch64.sha512sum","size":160,"browser_download_url":"https://x/a.sha"},
        {"name":"GE-Proton11-16-aarch64.tar.gz","size":682489250,"browser_download_url":"https://x/a.tgz"},
        {"name":"GE-Proton11-16-x86_64.sha512sum","size":159,"browser_download_url":"https://x/x.sha"},
        {"name":"GE-Proton11-16-x86_64.tar.gz","size":598727793,"browser_download_url":"https://x/x.tgz"}]}"#;

    #[test]
    fn the_x86_64_archive_and_its_checksum_are_picked_not_the_arm_ones() {
        let (tag, name, url, size, sum) = pick_asset(REL).unwrap();
        assert_eq!((tag.as_str(), name.as_str(), url.as_str(), size, sum.as_str()), ("GE-Proton11-16", "GE-Proton11-16-x86_64.tar.gz", "https://x/x.tgz", 598727793, "https://x/x.sha"));
        // an older release with no architecture in the name
        let old = r#"{"tag_name":"GE-Proton9-27","assets":[{"name":"GE-Proton9-27.tar.gz","size":1,"browser_download_url":"u"},{"name":"GE-Proton9-27.sha512sum","size":1,"browser_download_url":"s"}]}"#;
        assert_eq!(pick_asset(old).unwrap().1, "GE-Proton9-27.tar.gz");
        for bad in ["", "{}", r#"{"tag_name":"x","assets":[]}"#, r#"{"tag_name":"../etc","assets":[{"name":"GE-Proton1-x86_64.tar.gz","browser_download_url":"u"},{"name":"GE-Proton1-x86_64.sha512sum","browser_download_url":"s"}]}"#] {
            assert!(pick_asset(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn the_checksum_is_read_for_the_right_name_only() {
        let h = "a".repeat(128);
        assert_eq!(checksum_for(&format!("{h}  GE-Proton11-16-x86_64.tar.gz\n"), "GE-Proton11-16-x86_64.tar.gz"), Some(h.clone()));
        assert_eq!(checksum_for(&format!("{h} *GE-Proton11-16-x86_64.tar.gz"), "GE-Proton11-16-x86_64.tar.gz"), Some(h.clone()), "binary-mode marker");
        assert!(checksum_for(&format!("{h}  other.tar.gz"), "GE-Proton11-16-x86_64.tar.gz").is_none());
        assert!(checksum_for("short  GE-Proton11-16-x86_64.tar.gz", "GE-Proton11-16-x86_64.tar.gz").is_none(), "not a sha512");
        assert!(checksum_for("", "x").is_none());
    }
}
