//! Property tests: everything that reads text or bytes from outside must survive anything, and
//! what comes out must be safe to use. The inputs are real samples, damaged at random (always the
//! same way, so that a failure can be repeated).

use falcon_core::error::{Error, Result};
use falcon_core::zip_remote::{self, RangeReader};
use falcon_core::{batch, filename, grabber, import_export, links, media, source};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

const NASTY: &[&str] = &[
    "\0", "\r\n", "\"", "'", "<", ">", "=", "%", "%00", "%2e%2e%2f", "..", "../", "..\\", "/", "\\", ":", "::$DATA", ";", ",", "*", "?", "[", "]", "$", "$$", "@", "-", "\u{202E}", "\u{061C}", "\u{FEFF}", "É", "ملف", "🎬", " ", ".", "CON", "aux.",
    "COM¹", "0", "-1", "4294967295", "18446744073709551615", "99999999999999999999999", "0000000000", "1e309", "NaN", "bytes ", "filename*=UTF-8''", "#EXTINF:", "#EXT-X-BYTERANGE:", "BYTERANGE=", "https://", "file:///", "data:", "srcset", "href=",
];

struct Rng(fastrand::Rng);

impl Rng {
    fn damage(&mut self, sample: &str) -> String {
        let mut c: Vec<char> = sample.chars().collect();
        for _ in 0..self.0.usize(1..6) {
            let at = self.0.usize(0..=c.len());
            let end = (at + self.0.usize(0..12)).min(c.len());
            match self.0.u8(0..6) {
                0 => drop(c.drain(at..end)),
                1 => drop(c.splice(at..at, NASTY[self.0.usize(0..NASTY.len())].chars())),
                2 => drop(c.splice(at..end, NASTY[self.0.usize(0..NASTY.len())].chars())),
                3 => c.truncate(at),
                4 => {
                    let copy: Vec<char> = c[at..end].to_vec();
                    let to = self.0.usize(0..=c.len());
                    c.splice(to..to, copy);
                }
                _ if at < c.len() => c[at] = self.0.char(..),
                _ => {}
            }
        }
        c.into_iter().collect()
    }
}

fn many(samples: &[&str], times: usize, mut check: impl FnMut(&str)) {
    let mut r = Rng(fastrand::Rng::with_seed(20261228));
    for s in samples {
        check(s);
    }
    for i in 0..times {
        let s = r.damage(samples[i % samples.len()]);
        check(&s);
    }
}

fn assert_safe_name(n: &str, from: &str) {
    let why = format!("{from:?} became {n:?}");
    assert!(!n.is_empty() && n.len() <= 200, "{why}");
    assert!(!n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0', '\r', '\n', '\u{202E}', '\u{061C}']), "{why}");
    assert!(!n.ends_with(['.', ' ']) && !n.starts_with(' '), "{why}");
    let stem = n.split('.').next().unwrap().trim_end().to_uppercase();
    for bad in ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "COM1", "COM9", "LPT1", "COM¹", "COM²", "LPT³"] {
        assert_ne!(stem, bad, "{why}");
    }
    assert_eq!(Path::new(n).components().count(), 1, "{why}");
    assert_eq!(filename::sanitize(n), n, "{why}: not stable");
}

#[test]
fn file_names() {
    let long = format!("{}. .mp4", "a".repeat(195));
    let samples = [
        "report.pdf", "CON .txt", "con.tar.gz", "CONIN$", "conout$.txt", "COM¹.log", "lpt³", "../../x", "C:\\Windows\\x.exe", "a.txt:evil.exe", " .hidden", "...", "نص\u{061C}exe.txt", "x\u{202E}gpj.exe", "محاضرة ٣.pdf", &long,
        "nul", "a.", "a .", "\u{a0}a\u{a0}",
    ];
    many(&samples, 20_000, |s| assert_safe_name(&filename::sanitize(s), s));
    let u = url::Url::parse("https://a.test/dir/f.zip").unwrap();
    many(&["attachment; filename=\"a;b.zip\"; filename*=UTF-8''%D9%85.pdf", "filename=x", "attachment; filename*=iso-8859-1'en'%A3.txt", "inline; filename=\"\\\"q\\\".txt\""], 20_000, |s| assert_safe_name(&filename::pick_filename(Some(s), &u), s));
    many(&["https://a.test/%D9%83.zip?x=1", "http://a.test/..%2f..%2fx", "http://a.test/a%00b", "http://[::1]/"], 10_000, |s| {
        if let Ok(u) = url::Url::parse(s) {
            assert_safe_name(&filename::pick_filename(None, &u), s);
        }
    });
}

fn inside(dest: &Path, p: &Path) -> bool {
    p.strip_prefix(dest).is_ok_and(|r| r.components().all(|c| matches!(c, Component::Normal(_))))
}

#[test]
fn paths_stay_in_their_folder() {
    let dest = Path::new("/out");
    many(&["a/b/c.txt", "../evil", "a\\..\\..\\b", "C:\\x", "C:x", "/abs", "a/./b", "\\\\server\\share\\x", "a:b/c", "dir/"], 20_000, |s| {
        if let Some(p) = zip_remote::safe_path(dest, s) {
            assert!(inside(dest, &p) && p != dest, "{s:?} became {p:?}");
        }
    });
    many(&["https://s.test/a/b?q=1", "http://s.test/%2e%2e/%2e%2e/x", "http://s.test/a%5c..%5cb/", "http://s.test//"], 10_000, |s| {
        if let Ok(u) = url::Url::parse(s) {
            for page in [true, false] {
                let p = grabber::local_path(dest, &u, page);
                assert!(inside(dest, &p) && p != dest, "{s:?} became {p:?}");
            }
        }
    });
}

#[test]
fn playlists() {
    let master = "#EXTM3U\n#EXT-X-SESSION-KEY:METHOD=NONE\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aud\",NAME=\"English\",URI=\"audio/en.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,AUDIO=\"aud\"\nlow/index.m3u8\n";
    let list = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\",BYTERANGE=\"5@0\"\n#EXTINF:4.0,\n#EXT-X-BYTERANGE:100@5\nseg0.m4s\n#EXT-X-BYTERANGE:50\n#EXTINF:3.5,\nseg0.m4s\n#EXT-X-ENDLIST\n";
    many(&[master, list], 20_000, |s| {
        let _ = media::parse_hls_master("https://s.test/a/m.m3u8", s);
        if let Ok((plan, _)) = media::parse_hls_media("https://s.test/a/m.m3u8", s) {
            assert!(!plan.segments.is_empty());
            for (o, l) in plan.segments.iter().chain(&plan.init).filter_map(|s| s.range) {
                assert!(l > 0 && o.checked_add(l).is_some(), "{s}");
            }
        }
    });
    let mpd = |inner: &str| {
        format!("<MPD type=\"static\" mediaPresentationDuration=\"PT10.0S\"><BaseURL>https://cdn.test/</BaseURL><Period><AdaptationSet mimeType=\"video/mp4\"><Representation id=\"v\" bandwidth=\"2500000\" height=\"720\">{inner}</Representation></AdaptationSet></Period></MPD>")
    };
    let a = mpd("<SegmentTemplate timescale=\"1000\" duration=\"4000\" startNumber=\"1\" initialization=\"i\" media=\"$RepresentationID$-$Number%05d$\"/>");
    let b = mpd("<SegmentTemplate timescale=\"48000\" media=\"$Time$\"><SegmentTimeline><S t=\"0\" d=\"96000\" r=\"2\"/><S d=\"48000\" r=\"-1\"/></SegmentTimeline></SegmentTemplate>");
    let c = mpd("<SegmentList><Initialization range=\"0-99\"/><SegmentURL media=\"x\" mediaRange=\"100-199\"/></SegmentList>");
    many(&[&a, &b, &c], 20_000, |s| {
        let _ = media::parse_dash("https://s.test/m.mpd", s);
        if let Ok(plan) = media::dash_plan("https://s.test/m.mpd", s, "v") {
            assert!(plan.segments.len() <= 200_000);
            for (o, l) in plan.segments.iter().chain(&plan.init).filter_map(|s| s.range) {
                assert!(l > 0 && o.checked_add(l).is_some(), "{s}");
            }
        }
    });
    many(&["PT1H2M3.5S", "P1Y2M3DT4H"], 5_000, |s| {
        let _ = media::parse_iso_duration(s);
    });
}

#[test]
fn web_pages_and_robots() {
    let html = r#"<base href="/x/"><a href="a.html">A</a> <img src='img/p.jpg' srcset="img/p.jpg 1x, img/p2.jpg 2x"><a href=b.html#top>B</a><video poster=p.png data-src = "É">"#;
    let page = url::Url::parse("https://s.test/docs/index.html").unwrap();
    many(&[html], 20_000, |s| {
        let v = grabber::link_values(s);
        let mut map = HashMap::new();
        for (a, b, text) in &v {
            assert_eq!(&s[*a..*b], text);
            if let Ok(u) = page.join(text) {
                map.insert(u.to_string(), PathBuf::from("/out/s.test/f"));
            }
        }
        grabber::rewrite(s, &page, Path::new("/out/s.test/index.html"), &map);
    });
    many(&["User-agent: *\nDisallow: /private/*.cgi$\nAllow: /private/ok\nCrawl-delay: 2\n"], 10_000, |s| {
        let r = grabber::Robots::parse(s);
        r.allowed("/private/É/x.cgi");
        r.allowed("");
    });
    // a page of one million unfinished links must not take minutes
    let t = std::time::Instant::now();
    for evil in ["href=\"", "href = ", "srcset=','", "<base ", "href='x' "] {
        let page_text = evil.repeat(1_000_000 / evil.len());
        grabber::link_values(&page_text);
        grabber::rewrite(&page_text, &page, Path::new("/out/x"), &HashMap::new());
    }
    assert!(t.elapsed().as_secs() < 20, "took {:?}", t.elapsed());
}

#[test]
fn addresses_and_lists() {
    many(&["https://x.test/pic[008-011].jpg", "a[0-10:5]", "s[a-c]/e[01-03]", "http://[::1]:8080/f[1-2]", "a[18446744073709551610-18446744073709551615:7]", "x[1-99999999999]"], 20_000, |s| {
        if let Ok(v) = batch::expand(s) {
            assert!(v.len() <= batch::MAX_BATCH);
        }
    });
    let mut r = fastrand::Rng::with_seed(1);
    for (from, to) in [("8", "10"), ("x", "z"), ("0", "18446744073709551615"), ("18446744073709551615", "18446744073709551614"), ("a", "É"), ("", "")] {
        for width in [0, 3, r.usize(..), usize::MAX] {
            if let Ok(v) = batch::expand_wildcard("https://x.test/*.jpg", from, to, width) {
                assert!(v.len() <= batch::MAX_BATCH && v.iter().all(|s| s.len() < 100), "{from} {to} {width}");
            }
        }
    }
    many(&["see https://a.test/x.zip, and (http://b.test/y.pdf). HTTPS://É.test/İ", "ftp://c.test/z.iso"], 20_000, |s| {
        for l in links::find_links(s, &[]) {
            assert!(url::Url::parse(&l).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "ftp")), "{l}");
        }
    });
    let lists = ["<\r\nhttps://a.test/f.iso\r\nreferer: https://a.test/\r\nfilename: x\r\n>\r\n", "{\"falcon_export\":1,\"downloads\":[{\"url\":\"https://a.test/f.iso\",\"sha256\":\"ab\"}]}", "# c\nhttps://a.test/1.zip\n"];
    many(&lists, 20_000, |s| {
        let items = import_export::parse_list(s);
        // what one item says can't turn into another item, or into other fields
        let again = import_export::parse_list(&import_export::export_ef2(&items));
        assert_eq!(again.len(), items.len(), "{s:?}");
    });
    many(&["bytes 0-0/1234", "bytes 10-19/*"], 10_000, |s| {
        if let Some((a, b, t)) = source::parse_content_range(s) {
            assert!(a <= b && t.is_none_or(|t| b < t), "{s}");
        }
    });
    // 300,000 different addresses in one text
    let t = std::time::Instant::now();
    let text: String = (0..300_000).map(|i| format!("http://a.test/{i} ")).collect();
    assert_eq!(links::find_links(&text, &[]).len(), 300_000);
    assert!(t.elapsed().as_secs() < 20, "took {:?}", t.elapsed());
}

struct InMemory(Vec<u8>);

impl RangeReader for InMemory {
    fn total(&self) -> u64 {
        self.0.len() as u64
    }
    async fn fetch(&self, start: u64, len: u64) -> Result<Vec<u8>> {
        let end = start.checked_add(len).filter(|&e| e <= self.0.len() as u64).ok_or_else(|| Error::Invalid("out of range".into()))?;
        Ok(self.0[start as usize..end as usize].to_vec())
    }
}

fn sample_zip() -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    z.start_file("a/hello.txt", deflated).unwrap();
    z.write_all(&b"hello hello hello ".repeat(400)).unwrap();
    z.start_file("ملف.bin", deflated.compression_method(zip::CompressionMethod::Stored)).unwrap();
    z.write_all(&[7u8; 500]).unwrap();
    z.start_file("big.bin", deflated.large_file(true)).unwrap();
    z.write_all(&[0u8; 9000]).unwrap();
    z.finish().unwrap().into_inner()
}

#[tokio::test]
async fn zip_files() {
    let good = sample_zip();
    let dir = tempfile::tempdir().unwrap();
    let mut r = fastrand::Rng::with_seed(7);
    let t = std::time::Instant::now();
    for round in 0..3_000 {
        let mut bytes = good.clone();
        for _ in 0..if round == 0 { 0 } else { r.usize(1..5) } {
            // mostly in the directory at the end, where the numbers are
            let from = if r.bool() { bytes.len().saturating_sub(300) } else { 0 };
            let at = r.usize(from..bytes.len());
            match r.u8(0..5) {
                0 => bytes[at] ^= 1 << r.u8(0..8),
                1 => bytes[at] = 0xFF,
                2 => bytes[at..].iter_mut().take(4).for_each(|b| *b = 0xFF),
                3 => bytes[at..].iter_mut().take(8).for_each(|b| *b = r.u8(..)),
                _ if at > 30 => bytes.truncate(at),
                _ => {}
            }
        }
        let z = InMemory(bytes);
        let Ok(entries) = zip_remote::list(&z).await else { continue };
        if round == 0 {
            assert_eq!(entries.len(), 3);
        }
        for e in entries.iter().take(5) {
            let out = tokio::time::timeout(std::time::Duration::from_secs(10), zip_remote::extract(&z, e, dir.path())).await.expect("never ends");
            assert!(round > 0 || out.is_ok(), "{out:?}");
            if let Ok(p) = out {
                assert!(inside(dir.path(), &p));
                if p.is_file() {
                    assert_eq!(std::fs::metadata(&p).unwrap().len(), e.size);
                    std::fs::remove_file(p).unwrap();
                }
            }
        }
        assert!(t.elapsed().as_secs() < 60);
    }
    // nothing half-written stays behind
    let left: Vec<_> = walk(dir.path());
    assert!(left.is_empty(), "{left:?}");
}

fn walk(d: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(d).unwrap().flatten().flat_map(|e| if e.path().is_dir() { walk(&e.path()) } else { vec![e.path()] }).collect()
}

/// A small entry that unpacks to far more than it says is stopped.
#[tokio::test]
async fn zip_bombs() {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("bomb", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(&vec![0u8; 50_000_000]).unwrap();
    let z = InMemory(z.finish().unwrap().into_inner());
    let dir = tempfile::tempdir().unwrap();
    let mut e = zip_remote::list(&z).await.unwrap().remove(0);
    e.size = 1000;
    let r = zip_remote::extract(&z, &e, dir.path()).await;
    // refused as soon as it goes past its size, not after unpacking everything
    assert!(r.is_err_and(|e| e.to_string().contains("larger than it says")));
    assert!(walk(dir.path()).is_empty());
}
