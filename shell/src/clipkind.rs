// What a clipboard entry is: text, link, code, colour, image, file path, number, e-mail (CB-3).
// Pure functions, no I/O. Prose in any script (Russian, Arabic, Portuguese, Chinese...) stays text:
// code is recognised by punctuation and keywords, never by letters.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClipKind {
    Text,
    Link,
    Code,
    Colour,
    Image,
    Path,
    Number,
    Email,
}

impl ClipKind {
    #[cfg(test)]
    pub const ALL: [ClipKind; 8] = [ClipKind::Text, ClipKind::Link, ClipKind::Code, ClipKind::Colour, ClipKind::Image, ClipKind::Path, ClipKind::Number, ClipKind::Email];

    /// the short word shown on a row and on a filter tab
    pub fn label(self) -> String {
        match self {
            ClipKind::Text => crate::tf!("текст", "text", "texto"),
            ClipKind::Link => crate::tf!("ссылка", "link", "link"),
            ClipKind::Code => crate::tf!("код", "code", "código"),
            ClipKind::Colour => crate::tf!("цвет", "colour", "cor"),
            ClipKind::Image => crate::tf!("картинка", "image", "imagem"),
            ClipKind::Path => crate::tf!("путь", "path", "caminho"),
            ClipKind::Number => crate::tf!("число", "number", "número"),
            ClipKind::Email => crate::tf!("почта", "email", "e-mail"),
        }
    }
}

/// a `cliphist list` line is `ID<TAB>preview`; images show as `[[ binary data 23 KiB png 1920x1080 ]]`
pub fn is_binary_preview(preview: &str) -> bool {
    preview.trim_start().starts_with("[[ binary data")
}

/// classify the preview text of one history entry
pub fn classify(text: &str) -> ClipKind {
    if is_binary_preview(text) {
        return ClipKind::Image;
    }
    let t = text.trim();
    if t.is_empty() {
        return ClipKind::Text;
    }
    if is_link(t) {
        return ClipKind::Link;
    }
    if is_colour(t) {
        return ClipKind::Colour;
    }
    if is_email(t) {
        return ClipKind::Email;
    }
    if is_path(t) {
        return ClipKind::Path;
    }
    if is_number(t) {
        return ClipKind::Number;
    }
    if is_code(t) {
        return ClipKind::Code;
    }
    ClipKind::Text
}

fn single_token(t: &str) -> bool {
    !t.chars().any(char::is_whitespace)
}

fn is_link(t: &str) -> bool {
    if !single_token(t) {
        return false;
    }
    let l = t.to_lowercase();
    for p in ["http://", "https://", "ftp://", "file://", "mailto:", "magnet:?"] {
        if l.starts_with(p) && l.len() > p.len() {
            return true;
        }
    }
    if let Some(rest) = l.strip_prefix("www.") {
        return rest.contains('.') || rest.len() > 2;
    }
    false
}

fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn is_colour(t: &str) -> bool {
    if let Some(h) = t.strip_prefix('#') {
        return matches!(h.len(), 3 | 4 | 6 | 8) && is_hex(h);
    }
    let l = t.to_lowercase();
    for f in ["rgb(", "rgba(", "hsl(", "hsla(", "oklch(", "oklab("] {
        if l.starts_with(f) && l.ends_with(')') && l.len() < 60 && !l[f.len()..l.len() - 1].contains(['(', ';', '{']) {
            return true;
        }
    }
    false
}

fn is_email(t: &str) -> bool {
    if !single_token(t) || t.len() > 254 {
        return false;
    }
    let Some((local, domain)) = t.split_once('@') else { return false };
    if local.is_empty() || domain.contains('@') || !domain.contains('.') {
        return false;
    }
    let ok_local = local.chars().all(|c| c.is_alphanumeric() || "._%+-".contains(c));
    let ok_domain = domain.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-')) && domain.rsplit('.').next().is_some_and(|tld| tld.chars().count() >= 2);
    ok_local && ok_domain
}

fn is_path(t: &str) -> bool {
    // a path is one line; spaces are allowed only inside a path that starts like one and has no prose after it
    if t.contains('\n') || t.chars().count() < 3 {
        return false;
    }
    let abs = t.starts_with('/') || t.starts_with("~/") || t.starts_with("./") || t.starts_with("../");
    if !abs {
        return false;
    }
    if t.starts_with("//") {
        return false; // a comment line, not a path
    }
    if t.contains(['{', '}', ';', '|', '<', '>', '"', '*', '?']) {
        return false;
    }
    if t.contains(' ') {
        // "/home/me/My Docs/a.txt" is a path, "/ is the root" is a sentence: need two separators and no sentence stops
        return t.matches('/').count() >= 2 && !t.ends_with('.') && !t.contains(", ");
    }
    t.len() > 2
}

fn is_number(t: &str) -> bool {
    if t.chars().count() > 40 {
        return false;
    }
    let mut digits = 0;
    for (i, c) in t.chars().enumerate() {
        match c {
            '0'..='9' => digits += 1,
            '+' | '-' if i == 0 => {}
            '.' | ',' | ' ' | '_' | '\u{a0}' | '\u{202f}' => {}
            '%' | '$' | '€' | '£' | '₽' if i > 0 || c == '$' || c == '€' || c == '£' || c == '₽' => {}
            _ => return false,
        }
    }
    // an IP address, a date and a phone number are numbers for the filter
    digits > 0 && !t.starts_with(' ') && !t.ends_with(' ')
}

/// code: several lines with brackets or a statement ending, a keyword line, a shell command with a flag, or a one-line call
fn is_code(t: &str) -> bool {
    if t.starts_with("#!/") {
        return true;
    }
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    let n = lines.len();
    if n == 0 {
        return false;
    }
    const KW: [&str; 28] = [
        "fn ", "let ", "const ", "pub ", "use ", "impl ", "struct ", "enum ", "def ", "class ", "import ", "from ", "return ", "function ", "var ", "if (", "for (", "while (", "#include", "package ", "SELECT ", "INSERT ", "UPDATE ", "DELETE ", "sudo ", "git ", "cargo ", "#!/",
    ];
    let starts_kw = |l: &str| {
        let l = l.trim_start();
        KW.iter().any(|k| l.starts_with(k))
    };
    let kw_lines = lines.iter().filter(|l| starts_kw(l)).count();
    let end_lines = lines.iter().filter(|l| {
        let l = l.trim_end();
        l.ends_with(';') || l.ends_with('{') || l.ends_with('}') || l.ends_with("=>") || l.ends_with("):") || l.ends_with(',') && l.contains(['(', '['])
    }).count();
    let indented = lines.iter().filter(|l| l.starts_with("    ") || l.starts_with('\t')).count();
    // symbols that appear in code far more than in prose
    let sym = t.chars().filter(|c| "{}[]();=<>|&_\\".contains(*c)).count();
    let len = t.chars().count().max(1);
    let dense = sym * 100 / len >= 8;
    if n >= 2 {
        let braces = t.contains('{') && t.contains('}');
        return (kw_lines >= 1 && (end_lines >= 1 || indented >= 1 || braces)) || end_lines * 2 >= n || (indented * 2 >= n && dense) || (braces && dense);
    }
    let l = lines[0].trim();
    let shell = ["sudo ", "git ", "cargo "].iter().any(|k| l.starts_with(k));
    let words = l.split_whitespace().count();
    if starts_kw(l) && (l.contains(['{', '=', ';']) || l.starts_with("#include") || (shell && (l.contains(" -") || words >= 3))) {
        return true;
    }
    // `import os`, `use std::fs`, `from a import b`: a short line, no sentence stop
    if ["import ", "use ", "from "].iter().any(|k| l.starts_with(k)) && words <= 4 && !l.ends_with(['.', '?', '!']) && (l.starts_with("import ") || l.contains("::") || l.contains(" import ")) {
        return true;
    }
    if l.ends_with(';') || l.ends_with('{') || l.ends_with("=>") {
        return dense || l.contains('(') || l.contains('=');
    }
    // a call or an assignment: name(args) or name = value, no spaces around prose
    let call = l.find('(').is_some_and(|i| i > 0 && l[..i].chars().all(|c| c.is_alphanumeric() || "_.:".contains(c)) && l.ends_with(')'));
    call && words <= 6 && !l.ends_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use ClipKind::*;

    #[test]
    fn links() {
        for s in ["https://example.com", "http://a.b/c?d=1#e", "www.example.org", "  https://x.io/a  ", "file:///home/me/a.txt", "mailto:a@b.co"] {
            assert_eq!(classify(s), Link, "{s}");
        }
        assert_eq!(classify("see https://example.com for more"), Text);
        assert_eq!(classify("https://"), Text);
    }

    #[test]
    fn colours() {
        for s in ["#fff", "#FFAA00", "#12345678", "rgb(1, 2, 3)", "hsl(120 50% 50%)", "oklch(0.7 0.1 200)"] {
            assert_eq!(classify(s), Colour, "{s}");
        }
        assert_eq!(classify("#ggg"), Text);
        assert_eq!(classify("#12345"), Text);
        assert_eq!(classify("#include <stdio.h>"), Code);
    }

    #[test]
    fn images() {
        assert_eq!(classify("[[ binary data 23 KiB png 1920x1080 ]]"), Image);
    }

    #[test]
    fn emails() {
        assert_eq!(classify("me@example.com"), Email);
        assert_eq!(classify("иван.петров@почта.рф"), Email); // i18n-ok
        assert_eq!(classify("write to me@example.com today"), Text);
        assert_eq!(classify("@handle"), Text);
        assert_eq!(classify("a@b"), Text);
    }

    #[test]
    fn paths() {
        for s in ["/home/me/file.txt", "~/Documents", "./run.sh", "../a/b", "/home/me/My Docs/a.txt", "/usr/bin/env"] {
            assert_eq!(classify(s), Path, "{s}");
        }
        assert_eq!(classify("/ is the root of everything"), Text);
        assert_eq!(classify("// a comment"), Text);
        assert_eq!(classify("/ "), Text);
    }

    #[test]
    fn numbers() {
        for s in ["42", "-3.14", "1,234.50", "1 000 000", "+7 999 123 45 67", "$19.99", "50%", "192.168.0.1"] {
            assert_eq!(classify(s), Number, "{s}");
        }
        assert_eq!(classify("42 apples"), Text);
        assert_eq!(classify("-"), Text);
        assert_eq!(classify("."), Text);
    }

    #[test]
    fn code() {
        for s in [
            "fn main() {\n    println!(\"hi\");\n}",
            "let x = 5;",
            "def f(x):\n    return x + 1",
            "import os",
            "SELECT * FROM users WHERE id = 1;",
            "sudo dnf install foo",
            "git commit -m \"x\"",
            "foo.bar(1, 2)",
            "const a = () => {\n  return 1;\n};",
            "#!/bin/bash\necho hi",
            "if (x > 1) {\n  y();\n}",
            "{\"a\": [1, 2], \"b\": {\"c\": 3}}\n{\"d\": 4}",
        ] {
            assert_eq!(classify(s), Code, "{s}");
        }
    }

    #[test]
    fn prose_in_any_script_stays_text() {
        for s in [
            "Привет, как дела? Давай встретимся завтра в пять.", // i18n-ok
            "مرحبا بكم في سطح المكتب الجديد، كيف حالك اليوم؟",
            "Olá, tudo bem? Vamos nos encontrar amanhã às cinco.",
            "今日は天気がいいですね。散歩に行きましょう。",
            "The quick brown fox jumps over the lazy dog.",
            "Meeting notes:\n- buy milk\n- call Anna (about the trip)\n- send the report",
            "Use the import button (top right) to load your file.",
            "let me know if you can come, I will bring the cake",
            "from now on we meet at five",
            "return to sender (address unknown)",
            "hello",
            "",
        ] {
            assert_eq!(classify(s), Text, "{s}");
        }
    }

    #[test]
    fn labels_exist() {
        for k in ClipKind::ALL {
            assert!(!k.label().is_empty());
        }
    }
}
