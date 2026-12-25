// The translation tables, compressed (docs/adr/0001-binary-size-budget.md: Q2b). The tables stay what people and tools edit — Rust
// source in src/i18n*.rs, read by neri-dev — but the binary no longer carries them as pairs of pointers: this script reads the same
// source, writes each table as one deflated blob, and i18n.rs inflates only the language in use (English and Russian need just the
// ru → en table). A test in i18n.rs checks every pair of every blob against the compiler's own reading of the source tables.
use std::io::Write;
use std::path::PathBuf;

/// the two string literals of every pair of the table that starts at `marker` (up to the line that starts with `];`)
fn table(src: &str, marker: &str) -> Vec<(String, String)> {
    let start = src.find(marker).unwrap_or_else(|| panic!("build.rs: no `{marker}`")) + marker.len();
    let body = &src[start..];
    let end = body.find("\n];").expect("build.rs: the table does not end with `];`");
    let body = &body[..end];
    let mut strs: Vec<String> = vec![];
    let b: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            '/' if b.get(i + 1) == Some(&'/') => {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            }
            '"' => {
                let mut s = String::new();
                i += 1;
                while b[i] != '"' {
                    if b[i] == '\\' {
                        i += 1;
                        match b[i] {
                            'n' => s.push('\n'),
                            '"' => s.push('"'),
                            '\\' => s.push('\\'),
                            c => panic!("build.rs: an escape this script does not know: \\{c}"),
                        }
                    } else {
                        s.push(b[i]);
                    }
                    i += 1;
                }
                strs.push(s);
                i += 1;
            }
            _ => i += 1,
        }
    }
    assert!(strs.len().is_multiple_of(2), "build.rs: a table with an odd number of strings ({marker})");
    strs.chunks(2).map(|c| (c[0].clone(), c[1].clone())).collect()
}

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let tables = [
        ("pairs", "src/i18n.rs", "const PAIRS: &[(&str, &str)] = &[\n"),
        ("pt_br", "src/i18n_pt_br.rs", "const PT_BR: &[(&str, &str)] = &[\n"),
        ("es", "src/i18n_es.rs", "const ES: &[(&str, &str)] = &[\n"),
        ("de", "src/i18n_de.rs", "const DE: &[(&str, &str)] = &[\n"),
        ("fr", "src/i18n_fr.rs", "const FR: &[(&str, &str)] = &[\n"),
        ("uk", "src/i18n_uk.rs", "const UK: &[(&str, &str)] = &[\n"),
        ("pl", "src/i18n_pl.rs", "const PL: &[(&str, &str)] = &[\n"),
        ("ar", "src/i18n_ar.rs", "const AR: &[(&str, &str)] = &[\n"),
    ];
    for (name, file, marker) in tables {
        println!("cargo:rerun-if-changed={file}");
        let src = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("build.rs: {file}: {e}"));
        let mut blob: Vec<u8> = vec![];
        for (k, v) in table(&src, marker) {
            assert!(!k.contains(['\0', '\u{1}']) && !v.contains(['\0', '\u{1}']), "build.rs: a control character in a table");
            blob.extend_from_slice(k.as_bytes());
            blob.push(0);
            blob.extend_from_slice(v.as_bytes());
            blob.push(1);
        }
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&blob, 10);
        std::fs::File::create(out.join(format!("{name}.z"))).and_then(|mut f| f.write_all(&z)).expect("build.rs: write");
    }
    println!("cargo:rerun-if-changed=build.rs");
    // `strip = true` in the release profile only removes the debug info with this cargo (it passes strip=debuginfo): .symtab and
    // .strtab (2.45 MB) stayed in the file. Nothing reads them (no backtraces), so the linker drops them
    if std::env::var("PROFILE").as_deref() == Ok("release") && std::env::var_os("NERI_KEEP_SYMBOLS").is_none() {
        println!("cargo:rustc-link-arg-bins=-Wl,--strip-all");
    }
}
