//! Batch addresses: `https://site/pic[001-120].jpg`, `…/part[a-f].bin`, several ranges at once,
//! and the `*` wildcard with an explicit range (like the "Add batch download" dialog).

use crate::error::{Error, Result};

/// The most addresses one pattern may produce.
pub const MAX_BATCH: usize = 10_000;

/// The most digits a number is padded to.
const MAX_WIDTH: usize = 20;

#[derive(Debug, Clone, PartialEq)]
enum Part {
    Lit(String),
    Range(Vec<String>),
}

fn range_values(spec: &str) -> Option<Vec<String>> {
    let (a, rest) = spec.split_once('-')?;
    // optional step: [1-100:5]
    let (b, step) = match rest.split_once(':') {
        Some((b, s)) => (b, s.parse::<u64>().ok().filter(|&s| s > 0)?),
        None => (rest, 1),
    };
    if !a.is_empty() && !b.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.chars().all(|c| c.is_ascii_digit()) {
        let (x, y): (u64, u64) = (a.parse().ok()?, b.parse().ok()?);
        let width = if a.len() > 1 && a.starts_with('0') { a.len().min(MAX_WIDTH) } else { 0 };
        let mut v = Vec::new();
        let (lo, hi, rev) = if x <= y { (x, y, false) } else { (y, x, true) };
        let mut i = lo;
        while i <= hi {
            v.push(format!("{:0width$}", i, width = width));
            if v.len() > MAX_BATCH {
                return None;
            }
            let Some(next) = i.checked_add(step) else { break };
            i = next;
        }
        if rev {
            v.reverse();
        }
        return Some(v);
    }
    let (ca, cb) = (a.chars().collect::<Vec<_>>(), b.chars().collect::<Vec<_>>());
    if ca.len() == 1 && cb.len() == 1 && ca[0].is_ascii_alphabetic() && cb[0].is_ascii_alphabetic() && ca[0].is_ascii_lowercase() == cb[0].is_ascii_lowercase() {
        let (x, y) = (ca[0] as u8, cb[0] as u8);
        let (lo, hi) = (x.min(y), x.max(y));
        let mut v: Vec<String> = (lo..=hi).step_by(step as usize).map(|c| (c as char).to_string()).collect();
        if x > y {
            v.reverse();
        }
        return Some(v);
    }
    None
}

fn parse(pattern: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut lit = String::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('[') {
        let Some(close_rel) = rest[open..].find(']') else { break };
        let spec = &rest[open + 1..open + close_rel];
        match range_values(spec) {
            Some(v) => {
                lit.push_str(&rest[..open]);
                if !lit.is_empty() {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                }
                parts.push(Part::Range(v));
            }
            // not a range (e.g. an IPv6 host or a literal bracket): keep as text
            None => lit.push_str(&rest[..open + close_rel + 1]),
        }
        rest = &rest[open + close_rel + 1..];
    }
    lit.push_str(rest);
    if !lit.is_empty() {
        parts.push(Part::Lit(lit));
    }
    parts
}

/// Expands every `[from-to]` range in the pattern (cartesian product, left to right).
pub fn expand(pattern: &str) -> Result<Vec<String>> {
    let parts = parse(pattern.trim());
    let mut count: usize = 1;
    for p in &parts {
        if let Part::Range(v) = p {
            count = count.saturating_mul(v.len());
        }
    }
    if count > MAX_BATCH {
        return Err(Error::Invalid(format!("That pattern makes {count} addresses; the most is {MAX_BATCH}.")));
    }
    let mut out = vec![String::new()];
    for p in parts {
        match p {
            Part::Lit(s) => out.iter_mut().for_each(|o| o.push_str(&s)),
            Part::Range(v) => {
                out = out.iter().flat_map(|o| v.iter().map(move |x| format!("{o}{x}"))).collect();
            }
        }
    }
    Ok(out)
}

/// Replaces `*` with numbers `from..=to` (zero-padded to `width`) or letters when `from`/`to` are letters.
pub fn expand_wildcard(pattern: &str, from: &str, to: &str, width: usize) -> Result<Vec<String>> {
    if !pattern.contains('*') {
        return Err(Error::Invalid("Put a * where the number or letter changes.".into()));
    }
    let width = width.min(MAX_WIDTH);
    let values = if from.chars().all(|c| c.is_ascii_digit()) && to.chars().all(|c| c.is_ascii_digit()) && !from.is_empty() && !to.is_empty() {
        let too_long = |_| Error::Invalid("That number is too long.".into());
        let (x, y): (u64, u64) = (from.parse().map_err(too_long)?, to.parse().map_err(too_long)?);
        if x.abs_diff(y) >= MAX_BATCH as u64 {
            return Err(Error::Invalid(format!("The most is {MAX_BATCH} addresses.")));
        }
        let (lo, hi) = (x.min(y), x.max(y));
        (lo..=hi).map(|i| format!("{:0width$}", i, width = width)).collect::<Vec<_>>()
    } else {
        range_values(&format!("{from}-{to}")).ok_or_else(|| Error::Invalid("Use two numbers or two letters.".into()))?
    };
    Ok(values.iter().map(|v| pattern.replacen('*', v, 1)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_ranges_keep_padding() {
        let v = expand("https://x.test/pic[008-011].jpg").unwrap();
        assert_eq!(v, vec!["https://x.test/pic008.jpg", "https://x.test/pic009.jpg", "https://x.test/pic010.jpg", "https://x.test/pic011.jpg"]);
        assert_eq!(expand("a[1-3]").unwrap(), vec!["a1", "a2", "a3"]);
        assert_eq!(expand("a[0-10:5]").unwrap(), vec!["a0", "a5", "a10"]);
    }

    #[test]
    fn letters_and_products() {
        assert_eq!(expand("f[a-c].bin").unwrap(), vec!["fa.bin", "fb.bin", "fc.bin"]);
        let v = expand("s[1-2]/e[01-03].mp4").unwrap();
        assert_eq!(v.len(), 6);
        assert_eq!(v[0], "s1/e01.mp4");
        assert_eq!(v[5], "s2/e03.mp4");
    }

    #[test]
    fn non_ranges_are_literal() {
        assert_eq!(expand("http://[::1]:8080/f[1-2]").unwrap(), vec!["http://[::1]:8080/f1", "http://[::1]:8080/f2"]);
        assert_eq!(expand("plain").unwrap(), vec!["plain"]);
    }

    #[test]
    fn limits_and_wildcard() {
        assert!(expand("a[1-200]b[1-200]").is_err());
        assert_eq!(expand_wildcard("img*.png", "8", "10", 3).unwrap(), vec!["img008.png", "img009.png", "img010.png"]);
        assert_eq!(expand_wildcard("v*.zip", "x", "z", 0).unwrap(), vec!["vx.zip", "vy.zip", "vz.zip"]);
        assert!(expand_wildcard("none", "1", "2", 0).is_err());
    }
}
