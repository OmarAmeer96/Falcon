//! Filename detection and Windows-safe sanitizing (Arabic and other Unicode names keep their letters).

use percent_encoding::percent_decode_str;
use std::path::{Path, PathBuf};

/// Picks a filename from `Content-Disposition`, falling back to the URL's last path segment.
pub fn pick_filename(content_disposition: Option<&str>, url: &url::Url) -> String {
    let from_cd = content_disposition.and_then(parse_content_disposition);
    let raw = from_cd.or_else(|| {
        url.path_segments()
            .and_then(|mut s| s.next_back().map(|x| x.to_string()))
            .filter(|s| !s.is_empty())
            .map(|s| percent_decode_str(&s).decode_utf8_lossy().into_owned())
    });
    sanitize(raw.as_deref().unwrap_or("download"))
}

/// Parses RFC 6266 `Content-Disposition`, preferring the RFC 5987 `filename*` form.
pub fn parse_content_disposition(v: &str) -> Option<String> {
    let mut plain: Option<String> = None;
    let mut star: Option<String> = None;
    for part in split_params(v) {
        let part = part.trim();
        let Some((k, val)) = part.split_once('=') else { continue };
        let k = k.trim().to_ascii_lowercase();
        let val = val.trim();
        if k == "filename*" {
            // charset'lang'percent-encoded
            let mut it = val.splitn(3, '\'');
            let charset = it.next().unwrap_or("").to_ascii_lowercase();
            let _lang = it.next();
            if let Some(enc) = it.next() {
                let bytes: Vec<u8> = percent_decode_str(enc.trim_matches('"')).collect();
                let s = if charset == "utf-8" || charset.is_empty() {
                    String::from_utf8_lossy(&bytes).into_owned()
                } else {
                    // iso-8859-1 and friends: map bytes 1:1 to code points
                    bytes.iter().map(|&b| b as char).collect()
                };
                if !s.is_empty() {
                    star = Some(s);
                }
            }
        } else if k == "filename" {
            let unq = unquote(val);
            // Some servers send raw UTF-8 or percent-encoded names here
            let dec = if unq.contains('%') {
                percent_decode_str(&unq).decode_utf8().map(|c| c.into_owned()).unwrap_or(unq.clone())
            } else {
                unq
            };
            if !dec.is_empty() {
                plain = Some(dec);
            }
        }
    }
    star.or(plain)
}

fn split_params(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    let mut esc = false;
    for c in v.chars() {
        if esc {
            cur.push(c);
            esc = false;
            continue;
        }
        match c {
            '\\' if in_q => {
                cur.push(c);
                esc = true;
            }
            '"' => {
                in_q = !in_q;
                cur.push(c);
            }
            ';' if !in_q => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut out = String::new();
        let mut esc = false;
        for c in inner.chars() {
            if esc {
                out.push(c);
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else {
                out.push(c);
            }
        }
        out
    } else {
        s.to_string()
    }
}

/// Names Windows keeps for devices, whatever extension follows ("con.txt", "CON .txt").
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim_end().to_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) {
        return true;
    }
    let number = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT")).unwrap_or("");
    let mut c = number.chars();
    matches!((c.next(), c.next()), (Some('0'..='9' | '\u{B9}' | '\u{B2}' | '\u{B3}'), None))
}

/// Makes a name safe on Windows (and everywhere else) while keeping Unicode letters.
pub fn sanitize(name: &str) -> String {
    // keep only the last path component
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut s: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            // direction marks can disguise extensions (e.g. "exe.txt" shown reversed)
            '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' | '\u{061C}' => '_',
            // what was wrongly encoded, and marks that no one can see
            '\u{FEFF}' | '\u{FFFE}' | '\u{FFFF}' => '_',
            c => c,
        })
        .collect();
    let tidy = |s: &str| s.trim().trim_end_matches(|c: char| c == '.' || c.is_whitespace()).to_string();
    s = tidy(&s);
    if s.is_empty() {
        s = "download".into();
    }
    if is_device(&s) {
        s.insert(0, '_');
    }
    tidy(&truncate_keep_ext(&s, 200)) // cutting can leave a space or dot at the end again
}

/// Shortens a name to at most `max_bytes` UTF-8 bytes, keeping the extension.
fn truncate_keep_ext(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let (stem, ext) = match s.rfind('.') {
        Some(i) if s.len() - i <= 16 => (&s[..i], &s[i..]),
        _ => (s, ""),
    };
    let budget = max_bytes.saturating_sub(ext.len());
    let mut cut = budget.min(stem.len());
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}{}", &stem[..cut], ext)
}

/// Returns `dir/name`, or `dir/name (1).ext`, `(2)`… if it already exists.
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    unique_path_avoiding(dir, name, |_| false)
}

/// Like `unique_path`, also skipping names `taken` says another download already uses
/// (downloads that haven't created their file yet).
pub fn unique_path_avoiding(dir: &Path, name: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let exists = |p: &Path| exists(p) || taken(p);
    let p = dir.join(name);
    if !exists(&p) {
        return p;
    }
    for n in 1..10_000 {
        let c = dir.join(numbered(name, n));
        if !exists(&c) {
            return c;
        }
    }
    dir.join(numbered(name, fastrand::u32(10_000..)))
}

/// "name (2).ext"
pub fn numbered(name: &str, n: u32) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 => format!("{} ({n}){}", &name[..i], &name[i..]),
        _ => format!("{name} ({n})"),
    }
}

/// Whether `name` is `of`, or `of` with a number because that name was taken.
pub fn is_numbered(name: &str, of: &str) -> bool {
    let digits = |s: &str| s.rsplit_once(" (").and_then(|(_, r)| r.split_once(')')).and_then(|(n, _)| n.parse().ok());
    name == of || digits(name).is_some_and(|n| numbered(of, n) == name)
}

/// Whether a file, or a download's partial file, is already there.
pub fn in_use(p: &Path) -> bool {
    exists(p)
}

fn exists(p: &Path) -> bool {
    std::fs::symlink_metadata(crate::platform::long_path(p)).is_ok()
        || std::fs::symlink_metadata(crate::platform::long_path(&part_path(p))).is_ok()
}

/// The temporary path used while downloading.
pub fn part_path(final_path: &Path) -> PathBuf {
    let mut s = final_path.as_os_str().to_owned();
    s.push(".falcon-part");
    PathBuf::from(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc5987_arabic() {
        let cd = "attachment; filename=\"x.pdf\"; filename*=UTF-8''%D9%85%D8%AD%D8%A7%D8%B6%D8%B1%D8%A9%20%D9%A3.pdf";
        assert_eq!(parse_content_disposition(cd).unwrap(), "محاضرة ٣.pdf");
    }

    #[test]
    fn plain_quoted_with_semicolon() {
        assert_eq!(parse_content_disposition("attachment; filename=\"a;b.zip\"").unwrap(), "a;b.zip");
    }

    #[test]
    fn url_fallback_decodes() {
        let u = url::Url::parse("https://x.example/files/%D9%83%D8%AA%D8%A7%D8%A8.zip?x=1").unwrap();
        assert_eq!(pick_filename(None, &u), "كتاب.zip");
    }

    #[test]
    fn sanitize_windows() {
        assert_eq!(sanitize("a<b>:c?.txt"), "a_b__c_.txt");
        assert_eq!(sanitize("CON.txt"), "_CON.txt");
        assert_eq!(sanitize("com¹ .log"), "_com¹ .log");
        assert_eq!(sanitize("COM10.txt"), "COM10.txt");
        assert_eq!(sanitize("console.txt"), "console.txt");
        assert_eq!(sanitize("name. . "), "name");
        assert_eq!(sanitize("../../etc/passwd"), "passwd");
        assert_eq!(sanitize("evil\u{202E}txt.exe"), "evil_txt.exe");
    }

    #[test]
    fn truncate_keeps_extension_and_utf8() {
        let long = format!("{}.mp4", "ع".repeat(300));
        let t = sanitize(&long);
        assert!(t.len() <= 200);
        assert!(t.ends_with(".mp4"));
    }

    #[test]
    fn numbered_names() {
        for (name, of, same) in [("a.zip", "a.zip", true), ("a (2).zip", "a.zip", true), ("a (b) (3)", "a (b)", true), ("a (x).zip", "a.zip", false), ("b (2).zip", "a.zip", false), ("(", "a", false), (" (1", "", false)] {
            assert_eq!(is_numbered(name, of), same, "{name} {of}");
        }
    }
}
