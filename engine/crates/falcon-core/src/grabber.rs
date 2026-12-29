//! Site grabber: follows links from a start page to a chosen depth, collects the files that match
//! your filters, and can save the pages too for reading offline (links rewritten to the local
//! copies). It asks each site's robots.txt first and skips what the site doesn't allow, waits
//! between pages, and stops at a page limit. Pages that build their links with JavaScript aren't
//! followed (there is no browser engine here).

use crate::error::{Error, Result};
use crate::web::{Secrets, Web};
use reqwest::header::HeaderMap;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GrabberProject {
    pub id: i64,
    pub name: String,
    pub start_url: String,
    /// 0 = only the start page; 1 = also the pages it links to; ...
    pub max_depth: u32,
    /// Only follow pages on the start page's site.
    pub same_site: bool,
    /// File types to download ("jpg", "pdf", "r0*"). Empty = none (pages only).
    pub file_types: Vec<String>,
    /// Skip addresses containing any of these (wildcards * allowed).
    pub exclude: Vec<String>,
    /// Stop after this many pages.
    pub max_pages: u32,
    /// Save the pages too, with links pointing at the local copies.
    pub offline_copy: bool,
    /// Where files (and the offline copy) go.
    pub dest_dir: String,
    /// Queue the files go to.
    pub queue_id: i64,
    /// Pause between pages, in milliseconds (robots.txt Crawl-delay wins when longer).
    pub delay_ms: u32,
    /// Run again every this many hours (0 = only when you start it).
    #[serde(default)]
    pub repeat_hours: u32,
    /// When it last ran (seconds since 1970).
    #[serde(default)]
    pub last_run: i64,
}

impl Default for GrabberProject {
    fn default() -> Self {
        GrabberProject {
            id: 0,
            name: String::new(),
            start_url: String::new(),
            max_depth: 2,
            same_site: true,
            file_types: vec![],
            exclude: vec![],
            max_pages: 500,
            offline_copy: false,
            dest_dir: String::new(),
            queue_id: 1,
            delay_ms: 250,
            repeat_hours: 0,
            last_run: 0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct GrabResult {
    pub pages: Vec<String>,
    /// (file address, the page it was found on)
    pub files: Vec<(String, String)>,
    pub skipped_by_robots: u32,
    /// Pages saved for offline reading.
    pub saved_pages: Vec<PathBuf>,
}

// ------------------------------------------------------------------ robots.txt

#[derive(Debug, Default, Clone)]
pub struct Robots {
    /// (allow?, path prefix), for our group
    rules: Vec<(bool, String)>,
    pub crawl_delay: Option<f64>,
}

impl Robots {
    /// Parses robots.txt, keeping the group for "Falcon" if there is one, else "*".
    pub fn parse(text: &str) -> Robots {
        let mut groups: Vec<(Vec<String>, Robots)> = Vec::new();
        let mut agents: Vec<String> = Vec::new();
        let mut cur = Robots::default();
        let mut in_rules = false;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once(':') else { continue };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_string());
            match k.as_str() {
                "user-agent" => {
                    if in_rules {
                        groups.push((std::mem::take(&mut agents), std::mem::take(&mut cur)));
                        in_rules = false;
                    }
                    agents.push(v.to_ascii_lowercase());
                }
                "disallow" | "allow" => {
                    in_rules = true;
                    if !v.is_empty() && cur.rules.len() < MAX_RULES {
                        cur.rules.push((k == "allow", v));
                    }
                }
                "crawl-delay" => {
                    in_rules = true;
                    cur.crawl_delay = v.parse().ok();
                }
                _ => {}
            }
        }
        if !agents.is_empty() {
            groups.push((agents, cur));
        }
        groups
            .iter()
            .find(|(a, _)| a.iter().any(|x| x.contains("falcon")))
            .or_else(|| groups.iter().find(|(a, _)| a.iter().any(|x| x == "*")))
            .map(|(_, r)| r.clone())
            .unwrap_or_default()
    }

    /// Longest matching rule wins; Allow wins a tie. `*` and `$` are understood.
    pub fn allowed(&self, path_and_query: &str) -> bool {
        let mut best: Option<(usize, bool)> = None;
        for (allow, pat) in &self.rules {
            if pattern_match(pat, path_and_query) {
                let len = pat.len();
                if best.map(|(l, a)| len > l || (len == l && *allow && !a)).unwrap_or(true) {
                    best = Some((len, *allow));
                }
            }
        }
        best.map(|(_, a)| a).unwrap_or(true)
    }
}

fn pattern_match(pat: &str, path: &str) -> bool {
    let anchored = pat.ends_with('$');
    let pat = pat.trim_end_matches('$');
    let parts: Vec<&str> = pat.split('*').collect();
    if anchored && parts.len() > 1 {
        // the last piece belongs to the end, wherever else it also occurs
        let last = parts[parts.len() - 1];
        let Some(front) = path.strip_suffix(last) else { return false };
        return pattern_match(&pat[..pat.len() - last.len()], front);
    }
    let mut pos = 0usize;
    for (i, p) in parts.iter().enumerate() {
        if i == 0 {
            if !path.starts_with(p) {
                return false;
            }
            pos = p.len();
        } else if let Some(f) = path[pos..].find(p) {
            pos += f + p.len();
        } else {
            return false;
        }
    }
    !anchored || pos == path.len()
}

// ------------------------------------------------------------------ links in HTML

/// Attribute values that hold addresses: href, src, srcset (each candidate), data-src, poster.
/// Returns (start, end) byte ranges of each value inside `html`, and the value.
pub fn link_values(html: &str) -> Vec<(usize, usize, String)> {
    let bytes = html.as_bytes();
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    for attr in ["href", "src", "srcset", "data-src", "poster"] {
        let mut from = 0;
        // a kind of quote that doesn't come again is not looked for again (that would read the rest of
        // the page once for every link)
        let mut gone = [false; 2];
        while let Some(i) = lower[from..].find(attr) {
            let at = from + i;
            from = at + attr.len();
            // must be a whole attribute name inside a tag
            if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'-') {
                continue;
            }
            let mut j = at + attr.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j >= bytes.len() || bytes[j] != b'=' {
                continue;
            }
            j += 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j >= bytes.len() {
                break;
            }
            let (start, end) = match bytes[j] {
                q @ (b'"' | b'\'') => {
                    let s = j + 1;
                    let kind = usize::from(q == b'"');
                    if gone[kind] {
                        continue;
                    }
                    match html[s..].find(q as char) {
                        Some(e) => (s, s + e),
                        None => {
                            gone[kind] = true;
                            continue;
                        }
                    }
                }
                _ => {
                    let s = j;
                    let e = html[s..].find(|c: char| c.is_whitespace() || c == '>').map(|e| s + e).unwrap_or(html.len());
                    (s, e)
                }
            };
            let v = &html[start..end];
            if attr == "srcset" {
                // "a.jpg 1x, b.jpg 2x": each address separately
                let mut off = start;
                for cand in v.split(',') {
                    let lead = cand.len() - cand.trim_start().len();
                    let url = cand.split_whitespace().next().unwrap_or("");
                    if !url.is_empty() {
                        let s = off + lead;
                        out.push((s, s + url.len(), url.to_string()));
                    }
                    off += cand.len() + 1;
                }
            } else {
                out.push((start, end, v.to_string()));
            }
            from = end;
        }
    }
    out.sort_by_key(|x| x.0);
    out
}

fn base_href(html: &str, page: &url::Url) -> url::Url {
    let lower = html.to_ascii_lowercase();
    if let Some(i) = lower.find("<base") {
        let tag_end = lower[i..].find('>').map(|e| i + e).unwrap_or(lower.len());
        for (s, _, v) in link_values(&html[i..tag_end]) {
            let _ = s;
            if let Ok(u) = page.join(&v) {
                return u;
            }
        }
    }
    page.clone()
}

fn type_matches(url: &url::Url, types: &[String]) -> bool {
    let name = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or("");
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    !ext.is_empty()
        && types.iter().any(|t| {
            let t = t.trim().trim_start_matches('.').to_ascii_lowercase();
            if let Some(p) = t.strip_suffix('*') {
                ext.starts_with(p)
            } else {
                ext == t
            }
        })
}

fn excluded(url: &str, patterns: &[String]) -> bool {
    patterns.iter().map(|p| p.trim()).filter(|p| !p.is_empty()).any(|p| if p.contains('*') { pattern_match(&format!("*{p}*"), url) } else { url.contains(p) })
}

fn site_of(u: &url::Url) -> String {
    u.host_str().unwrap_or("").trim_start_matches("www.").to_ascii_lowercase()
}

/// Where a page or file is kept in the offline copy: dest/host/path (index.html for folders).
pub fn local_path(dest: &Path, u: &url::Url, is_page: bool) -> PathBuf {
    let mut p = dest.join(crate::filename::sanitize(u.host_str().unwrap_or("site")));
    let segs: Vec<&str> = u.path_segments().map(|s| s.filter(|x| !x.is_empty()).collect()).unwrap_or_default();
    let ends_slash = u.path().ends_with('/');
    for (i, s) in segs.iter().enumerate() {
        let decoded = percent_encoding::percent_decode_str(s).decode_utf8_lossy().into_owned();
        let last = i == segs.len() - 1 && !ends_slash;
        let mut name = crate::filename::sanitize(&decoded);
        if last && is_page && !name.to_ascii_lowercase().ends_with(".html") && !name.to_ascii_lowercase().ends_with(".htm") {
            name.push_str(".html");
        }
        p.push(name);
    }
    if segs.is_empty() || ends_slash {
        p.push("index.html");
    }
    if let Some(q) = u.query().filter(|_| is_page) {
        // keep pages with different queries apart
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let h = q.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        p.set_file_name(format!("{stem}-{h:08x}.html"));
    }
    p
}

fn relative(from_file: &Path, to: &Path) -> String {
    let from_dir = from_file.parent().unwrap_or(Path::new(""));
    let a: Vec<_> = from_dir.components().collect();
    let b: Vec<_> = to.components().collect();
    let common = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<String> = std::iter::repeat_n("..".to_string(), a.len() - common).collect();
    parts.extend(b[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

/// Rewrites the links of a saved page to the local copies of pages and files.
pub fn rewrite(html: &str, page_url: &url::Url, page_file: &Path, map: &HashMap<String, PathBuf>) -> String {
    let base = base_href(html, page_url);
    let mut out = String::with_capacity(html.len());
    let mut last = 0;
    for (s, e, v) in link_values(html) {
        if s < last {
            continue;
        }
        let Ok(mut u) = base.join(&v) else { continue };
        let frag = u.fragment().map(|f| format!("#{f}"));
        u.set_fragment(None);
        if let Some(local) = map.get(u.as_str()) {
            out.push_str(&html[last..s]);
            out.push_str(&relative(page_file, local));
            if let Some(f) = frag {
                out.push_str(&f);
            }
            last = e;
        }
    }
    out.push_str(&html[last..]);
    out
}

// ------------------------------------------------------------------ the crawl

/// More than any real robots.txt or page needs.
const MAX_ROBOTS: usize = 1 << 20;
const MAX_PAGE: usize = 20 << 20;
const MAX_RULES: usize = 5000;
/// Whatever a site makes up: this many addresses from one page, files from one run, pages waiting, and
/// sites whose robots.txt is read.
const MAX_LINKS: usize = 20_000;
const MAX_FILES: usize = 50_000;
const MAX_WAITING: usize = 50_000;
const MAX_SITES: usize = 200;

/// In your own network: this computer, a private address, or a name without a domain.
fn in_local_network(u: &url::Url) -> bool {
    match u.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified(),
        Some(url::Host::Ipv6(ip)) => {
            let mapped = ip.to_ipv4_mapped().is_some_and(|ip| ip.is_loopback() || ip.is_private() || ip.is_link_local());
            ip.is_loopback() || ip.is_unspecified() || mapped || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80
        }
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.');
            !d.contains('.') || [".local", ".localhost", ".lan", ".home", ".internal", ".intranet"].iter().any(|e| d.ends_with(e))
        }
        None => true,
    }
}

fn save_page(file: &Path, html: &str) -> Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(crate::platform::long_path(parent)).map_err(Error::from_io)?;
    }
    std::fs::write(crate::platform::long_path(file), html).map_err(Error::from_io)
}

pub struct Crawler {
    pub web: Web,
}

impl Crawler {
    async fn robots_for(&self, u: &url::Url, cache: &mut HashMap<String, Robots>) -> Robots {
        let origin = u.origin().ascii_serialization();
        if let Some(r) = cache.get(&origin) {
            return r.clone();
        }
        if cache.len() >= MAX_SITES {
            return Robots { rules: vec![(false, "/".into())], crawl_delay: None };
        }
        let r = match self.web.text(&format!("{origin}/robots.txt"), &Secrets::none(), MAX_ROBOTS).await {
            Ok(text) => Robots::parse(&text),
            Err(Error::LinkExpired(401 | 403) | Error::NeedsLogin(_) | Error::NeedsWindowsAuth(_)) => Robots { rules: vec![(false, "/".into())], crawl_delay: None },
            Err(_) => Robots::default(),
        };
        cache.insert(origin, r.clone());
        r
    }

    /// Crawls the project. `on_page` hears each page as it's read (for progress).
    pub async fn crawl(&self, p: &GrabberProject, cancel: &CancellationToken, mut on_page: impl FnMut(usize, usize)) -> Result<GrabResult> {
        let start = url::Url::parse(p.start_url.trim()).map_err(|e| Error::Invalid(format!("bad start address: {e}")))?;
        if !matches!(start.scheme(), "http" | "https") {
            return Err(Error::Invalid("the grabber starts from an http(s) page".into()));
        }
        let site = site_of(&start);
        let dest = PathBuf::from(&p.dest_dir);
        let mut robots = HashMap::new();
        let mut queue: VecDeque<(url::Url, u32)> = VecDeque::from([(start.clone(), 0)]);
        let mut seen_pages: HashSet<String> = HashSet::new();
        let mut seen_files: HashSet<String> = HashSet::new();
        let mut res = GrabResult::default();
        let mut saved: Vec<(url::Url, PathBuf)> = Vec::new();
        // a page on the internet must not make Falcon ask around in your own network
        let from_outside = !in_local_network(&start);
        let mut map: HashMap<String, PathBuf> = HashMap::new();
        seen_pages.insert(start.as_str().to_string());
        while let Some((page, depth)) = queue.pop_front() {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            if res.pages.len() as u32 >= p.max_pages {
                break;
            }
            let r = self.robots_for(&page, &mut robots).await;
            let pq = match page.query() {
                Some(q) => format!("{}?{q}", page.path()),
                None => page.path().to_string(),
            };
            if !r.allowed(&pq) {
                res.skipped_by_robots += 1;
                continue;
            }
            if !res.pages.is_empty() {
                let wait = (p.delay_ms as f64 / 1000.0).max(r.crawl_delay.unwrap_or(0.0).min(10.0));
                tokio::select! {
                    _ = cancel.cancelled() => return Err(Error::Cancelled),
                    _ = tokio::time::sleep(Duration::from_secs_f64(wait)) => {}
                }
            }
            let resp = match self.web.get_checked(page.as_str(), &Secrets::none(), &HeaderMap::new(), |u| (!p.same_site || site_of(u) == site) && !(from_outside && in_local_network(u))).await {
                Ok(r) if r.status().is_success() => r,
                _ => continue,
            };
            let is_html = resp.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).map(|v| v.contains("html")).unwrap_or(false);
            let final_url = resp.url().clone();
            if !is_html {
                continue;
            }
            let html = match crate::web::read_at_most(resp, MAX_PAGE).await {
                Ok(b) => String::from_utf8_lossy(&b).into_owned(),
                Err(_) => continue,
            };
            res.pages.push(page.as_str().to_string());
            on_page(res.pages.len(), res.files.len());
            if p.offline_copy {
                let lp = local_path(&dest, &final_url, true);
                map.insert(page.as_str().to_string(), lp.clone());
                map.insert(final_url.as_str().to_string(), lp.clone());
                // kept on the disk until all pages are known and the links can be changed
                match save_page(&lp, &html) {
                    Ok(()) => saved.push((final_url.clone(), lp)),
                    Err(e @ Error::DiskFull) => return Err(e),
                    Err(_) => {} // a page and a folder with the same name: that page isn't kept
                }
            }
            let base = base_href(&html, &final_url);
            for (_, _, v) in link_values(&html).into_iter().take(MAX_LINKS) {
                if v.starts_with('#') || v.starts_with("javascript:") || v.starts_with("mailto:") || v.starts_with("data:") {
                    continue;
                }
                let Ok(mut u) = base.join(&v) else { continue };
                u.set_fragment(None);
                if !matches!(u.scheme(), "http" | "https") || excluded(u.as_str(), &p.exclude) || (from_outside && in_local_network(&u)) {
                    continue;
                }
                if type_matches(&u, &p.file_types) {
                    if seen_files.contains(u.as_str()) || res.files.len() >= MAX_FILES {
                        continue;
                    }
                    let ur = self.robots_for(&u, &mut robots).await;
                    if !ur.allowed(u.path()) {
                        res.skipped_by_robots += 1;
                        continue;
                    }
                    if seen_files.insert(u.as_str().to_string()) {
                        if p.offline_copy {
                            map.insert(u.as_str().to_string(), local_path(&dest, &u, false));
                        }
                        res.files.push((u.as_str().to_string(), page.as_str().to_string()));
                    }
                    continue;
                }
                let name = u.path_segments().and_then(|mut s| s.next_back()).unwrap_or("");
                let looks_like_page = !name.contains('.') || [".html", ".htm", ".php", ".asp", ".aspx", ".jsp", ".shtml"].iter().any(|e| name.to_ascii_lowercase().ends_with(e));
                if depth < p.max_depth && looks_like_page && queue.len() < MAX_WAITING && (!p.same_site || site_of(&u) == site) && seen_pages.insert(u.as_str().to_string()) {
                    queue.push_back((u, depth + 1));
                }
            }
        }
        // write the offline copy, links pointing at local copies
        for (u, lp) in saved {
            let html = std::fs::read_to_string(crate::platform::long_path(&lp)).map_err(Error::from_io)?;
            save_page(&lp, &rewrite(&html, &u, &lp, &map))?;
            res.saved_pages.push(lp);
        }
        Ok(res)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn robots_rules() {
        let r = Robots::parse("User-agent: Googlebot\nDisallow: /\n\nUser-agent: *\nDisallow: /private/\nAllow: /private/ok.html\nDisallow: /*.cgi$\nCrawl-delay: 2\n");
        assert!(r.allowed("/index.html"));
        assert!(!r.allowed("/private/a.pdf"));
        assert!(r.allowed("/private/ok.html"));
        assert!(!r.allowed("/x/run.cgi"));
        assert!(r.allowed("/x/run.cgi?x=1"));
        assert!(!r.allowed("/a.cgi/b.cgi"), "the end counts, not the first place where it fits");
        assert_eq!(r.crawl_delay, Some(2.0));
        assert!(Robots::parse("").allowed("/anything"));
    }

    #[test]
    fn a_page_of_open_quotes_is_read_quickly() {
        let html = "<a href=\"x' src='".replace('\'', "").repeat(400_000);
        let t = std::time::Instant::now();
        link_values(&html);
        let open = "<a href='".repeat(400_000).replacen('\'', "\"", 399_999);
        link_values(&open);
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    }

    #[test]
    fn local_network() {
        for u in ["http://localhost/", "http://127.0.0.1/", "http://192.168.1.1/x", "http://10.0.0.8/", "http://[::1]/", "http://[fe80::1]/", "http://[::ffff:192.168.1.1]/", "http://router/", "http://nas.local/", "http://169.254.169.254/"] {
            assert!(in_local_network(&url::Url::parse(u).unwrap()), "{u}");
        }
        for u in ["https://example.com/", "http://8.8.8.8/", "http://[2606:4700::1111]/"] {
            assert!(!in_local_network(&url::Url::parse(u).unwrap()), "{u}");
        }
    }

    #[test]
    fn links_and_rewrite() {
        let html = r#"<a href="a.html">A</a> <img src='img/p.jpg' srcset="img/p.jpg 1x, img/p2.jpg 2x"><a href=b.html#top>B</a><a data-href="no">"#;
        let v: Vec<String> = link_values(html).into_iter().map(|x| x.2).collect();
        assert_eq!(v, vec!["a.html", "img/p.jpg", "img/p.jpg", "img/p2.jpg", "b.html#top"]);
        let page = url::Url::parse("https://s.test/docs/index.html").unwrap();
        let dest = Path::new("/out");
        let mut map = HashMap::new();
        map.insert("https://s.test/docs/a.html".to_string(), local_path(dest, &url::Url::parse("https://s.test/docs/a.html").unwrap(), true));
        map.insert("https://s.test/docs/img/p.jpg".to_string(), local_path(dest, &url::Url::parse("https://s.test/docs/img/p.jpg").unwrap(), false));
        map.insert("https://s.test/docs/b.html".to_string(), local_path(dest, &url::Url::parse("https://s.test/docs/b.html").unwrap(), true));
        let me = local_path(dest, &page, true);
        let out = rewrite(html, &page, &me, &map);
        assert!(out.contains(r#"href="a.html""#));
        assert!(out.contains("src='img/p.jpg'"));
        assert!(out.contains("href=b.html#top"));
        assert_eq!(local_path(dest, &url::Url::parse("https://s.test/").unwrap(), true), PathBuf::from("/out/s.test/index.html"));
        assert_eq!(local_path(dest, &url::Url::parse("https://s.test/a/b").unwrap(), true), PathBuf::from("/out/s.test/a/b.html"));
        assert_eq!(relative(Path::new("/out/s.test/a/b.html"), Path::new("/out/s.test/img/x.jpg")), "../img/x.jpg");
    }
}
