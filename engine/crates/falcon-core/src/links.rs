//! Finding download addresses in text (clipboard, pasted lists, dropped text).

/// Returns http(s)/ftp addresses in `text`, in order, without duplicates.
/// When `extensions` isn't empty, keeps only addresses whose path ends with one of them.
pub fn find_links(text: &str, extensions: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for raw in text.split(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == '<' || c == '>') {
        let lower = raw.to_ascii_lowercase();
        let start = ["https://", "http://", "ftp://"].iter().filter_map(|p| lower.find(p)).min();
        let Some(start) = start else { continue };
        let cand = raw[start..].trim_end_matches([')', ']', ',', '.', ';', '!', '?']);
        let Ok(u) = url::Url::parse(cand) else { continue };
        if u.host_str().is_none() {
            continue;
        }
        if !extensions.is_empty() {
            let path = u.path().to_ascii_lowercase();
            let ext = path.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
            if !extensions.iter().any(|e| e.trim_start_matches('.').eq_ignore_ascii_case(ext)) {
                continue;
            }
        }
        if seen.insert(cand) {
            out.push(cand.to_string());
        }
    }
    out
}

/// The default extensions the clipboard watcher reacts to (every category's list).
pub fn default_watch_extensions() -> Vec<String> {
    crate::categories::CATEGORIES.iter().flat_map(|c| c.extensions.iter().map(|e| e.to_string())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_links() {
        let t = "see https://a.test/x.zip, and (http://b.test/y.pdf). also ftp://c.test/z.iso\nhttps://a.test/x.zip again; page https://site.test/about";
        assert_eq!(find_links(t, &[]).len(), 4);
        let exts = default_watch_extensions();
        assert_eq!(find_links(t, &exts), vec!["https://a.test/x.zip", "http://b.test/y.pdf", "ftp://c.test/z.iso"]);
        assert!(find_links("no links here", &[]).is_empty());
        assert_eq!(find_links("https://x.test/%D9%85.pdf", &exts).len(), 1);
    }
}
