//! Importing and exporting download lists.
//!
//! Import understands: a plain list of addresses (one per line, `#` comments allowed),
//! Falcon's own JSON export, and the common `.ef2` export format used by other download managers
//! (`<` / address / `referer: …` / `User-Agent: …` / `cookie: …` / `filename: …` / `>`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cookie: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

impl ListItem {
    /// Request headers to send with this download.
    pub fn headers(&self) -> Vec<(String, String)> {
        let mut h = Vec::new();
        if let Some(r) = &self.referer {
            h.push(("Referer".to_string(), r.clone()));
        }
        if let Some(u) = &self.user_agent {
            h.push(("User-Agent".to_string(), u.clone()));
        }
        if let Some(c) = &self.cookie {
            h.push(("Cookie".to_string(), c.clone()));
        }
        h
    }
}

#[derive(Serialize, Deserialize)]
struct JsonExport {
    falcon_export: u32,
    downloads: Vec<ListItem>,
}

fn is_address(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    (l.starts_with("http://") || l.starts_with("https://") || l.starts_with("ftp://")) && url::Url::parse(s).is_ok()
}

pub fn parse_list(text: &str) -> Vec<ListItem> {
    let t = text.trim_start_matches('\u{feff}').trim();
    if t.starts_with('{') {
        if let Ok(j) = serde_json::from_str::<JsonExport>(t) {
            return j.downloads.into_iter().filter(|d| is_address(&d.url)).collect();
        }
    }
    let mut out = Vec::new();
    let mut cur: Option<ListItem> = None;
    for line in t.lines() {
        let line = line.trim();
        if line == "<" {
            cur = Some(ListItem::default());
            continue;
        }
        if line == ">" {
            if let Some(item) = cur.take() {
                if is_address(&item.url) {
                    out.push(item);
                }
            }
            continue;
        }
        if let Some(item) = cur.as_mut() {
            if item.url.is_empty() && is_address(line) {
                item.url = line.to_string();
            } else if let Some((k, v)) = line.split_once(':') {
                let v = v.trim().to_string();
                match k.trim().to_ascii_lowercase().as_str() {
                    "referer" => item.referer = Some(v),
                    "user-agent" => item.user_agent = Some(v),
                    "cookie" => item.cookie = Some(v),
                    "filename" => item.filename = Some(v),
                    _ => {}
                }
            }
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        for u in crate::links::find_links(line, &[]) {
            out.push(ListItem { url: u, ..Default::default() });
        }
    }
    out
}

/// A list to share or import again: without a login in the address, and without line breaks in
/// the fields (each would start a field or an item of its own).
fn clean(i: &ListItem) -> ListItem {
    let one_line = |s: &str| s.split(['\r', '\n']).collect::<Vec<_>>().join(" ").trim().to_string();
    let field = |s: &Option<String>| s.as_deref().map(one_line).filter(|s| !s.is_empty());
    let url = match crate::web::split_login(&i.url) {
        Ok((u, Some(_))) => u.to_string(),
        // a browser ignores these inside an address
        _ => i.url.replace(['\r', '\n', '\t'], ""),
    };
    ListItem { url, filename: field(&i.filename), referer: field(&i.referer), user_agent: field(&i.user_agent), cookie: field(&i.cookie), category: i.category.clone(), sha256: i.sha256.clone() }
}

pub fn export_text(items: &[ListItem]) -> String {
    let mut s = String::new();
    for i in items.iter().map(clean) {
        s.push_str(&i.url);
        s.push_str("\r\n");
    }
    s
}

pub fn export_json(items: &[ListItem]) -> String {
    serde_json::to_string_pretty(&JsonExport { falcon_export: 1, downloads: items.iter().map(clean).collect() }).unwrap_or_default()
}

pub fn export_ef2(items: &[ListItem]) -> String {
    let mut s = String::new();
    for i in items.iter().map(clean) {
        s.push_str("<\r\n");
        s.push_str(&i.url);
        s.push_str("\r\n");
        if let Some(r) = &i.referer {
            s.push_str(&format!("referer: {r}\r\n"));
        }
        if let Some(u) = &i.user_agent {
            s.push_str(&format!("User-Agent: {u}\r\n"));
        }
        if let Some(f) = &i.filename {
            s.push_str(&format!("filename: {f}\r\n"));
        }
        s.push_str(">\r\n");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_lists() {
        let v = parse_list("# my list\nhttps://a.test/1.zip\n\nnot a link\nhttps://a.test/2.zip https://a.test/3.zip\n");
        assert_eq!(v.iter().map(|i| i.url.as_str()).collect::<Vec<_>>(), vec!["https://a.test/1.zip", "https://a.test/2.zip", "https://a.test/3.zip"]);
    }

    #[test]
    fn ef2_roundtrip() {
        let items = vec![
            ListItem { url: "https://a.test/f.iso".into(), referer: Some("https://a.test/".into()), user_agent: Some("UA/1".into()), filename: Some("ملف.iso".into()), ..Default::default() },
            ListItem { url: "https://b.test/g.zip".into(), ..Default::default() },
        ];
        let text = export_ef2(&items);
        assert_eq!(parse_list(&text), items);
        assert_eq!(items[0].headers().len(), 2);
    }

    #[test]
    fn exports_hold_no_password_and_no_extra_lines() {
        let items = vec![ListItem { url: "ftp://me:pw@a.test/f.iso".into(), referer: Some("https://a.test/\r\n>\r\n<\r\nhttps://evil.test/x.exe".into()), ..Default::default() }];
        for text in [export_text(&items), export_ef2(&items), export_json(&items)] {
            assert!(!text.contains("pw"), "{text}");
            let back = parse_list(&text);
            assert_eq!(back.iter().map(|i| i.url.as_str()).collect::<Vec<_>>(), ["ftp://a.test/f.iso"], "{text}");
        }
    }

    #[test]
    fn json_roundtrip() {
        let items = vec![ListItem { url: "https://a.test/f.iso".into(), category: Some("compressed".into()), sha256: Some("ab".into()), ..Default::default() }];
        assert_eq!(parse_list(&export_json(&items)), items);
        assert_eq!(export_text(&items), "https://a.test/f.iso\r\n");
    }
}
