//! ZIP preview: lists a ZIP file on a server from its central directory (a few small range
//! requests), and downloads only the files you pick. ZIP64 is supported; encrypted entries and
//! compression methods other than stored and deflate aren't.

use crate::error::{Error, Result};
use serde::Serialize;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ZipEntry {
    pub name: String,
    pub size: u64,
    pub compressed: u64,
    pub method: u16,
    pub crc32: u32,
    pub encrypted: bool,
    pub is_dir: bool,
    /// Offset of the local header.
    pub offset: u64,
}

impl ZipEntry {
    pub fn supported(&self) -> bool {
        !self.encrypted && (self.method == 0 || self.method == 8)
    }
}

/// Reads a range of the remote file: `fetch(start, len)` must return exactly those bytes.
pub trait RangeReader {
    fn total(&self) -> u64;
    fn fetch(&self, start: u64, len: u64) -> impl std::future::Future<Output = Result<Vec<u8>>> + Send;
}

fn u16le(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32le(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn u64le(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().unwrap())
}

fn bad(msg: &str) -> Error {
    Error::Invalid(format!("not a readable ZIP file ({msg})"))
}

/// Names from older tools are in the DOS code page; show them as Latin-1 when they aren't UTF-8.
fn decode_name(raw: &[u8], utf8_flag: bool) -> String {
    if utf8_flag {
        return String::from_utf8_lossy(raw).into_owned();
    }
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => raw.iter().map(|&c| c as char).collect(),
    }
}

pub async fn list(r: &impl RangeReader) -> Result<Vec<ZipEntry>> {
    let total = r.total();
    if total < 22 {
        return Err(bad("too small"));
    }
    let tail_len = total.min(65_557 + 20);
    let tail = r.fetch(total - tail_len, tail_len).await?;
    let eocd = (0..=tail.len() - 22).rev().find(|&i| u32le(&tail, i) == 0x0605_4b50).ok_or_else(|| bad("no end record"))?;
    let mut count = u16le(&tail, eocd + 10) as u64;
    let mut cd_size = u32le(&tail, eocd + 12) as u64;
    let mut cd_off = u32le(&tail, eocd + 16) as u64;
    if count == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_off == 0xFFFF_FFFF {
        // ZIP64: the locator sits just before the end record
        if eocd < 20 || u32le(&tail, eocd - 20) != 0x0706_4b50 {
            return Err(bad("ZIP64 locator missing"));
        }
        let z64_off = u64le(&tail, eocd - 20 + 8);
        let rec = r.fetch(z64_off, 56).await?;
        if u32le(&rec, 0) != 0x0606_4b50 {
            return Err(bad("ZIP64 record missing"));
        }
        count = u64le(&rec, 32);
        cd_size = u64le(&rec, 40);
        cd_off = u64le(&rec, 48);
    }
    if cd_off + cd_size > total || cd_size > 256 << 20 {
        return Err(bad("directory out of range"));
    }
    let cd = r.fetch(cd_off, cd_size).await?;
    let mut out = Vec::with_capacity(count.min(100_000) as usize);
    let mut i = 0usize;
    while i + 46 <= cd.len() && u32le(&cd, i) == 0x0201_4b50 {
        let flags = u16le(&cd, i + 8);
        let method = u16le(&cd, i + 10);
        let crc32 = u32le(&cd, i + 16);
        let mut compressed = u32le(&cd, i + 20) as u64;
        let mut size = u32le(&cd, i + 24) as u64;
        let name_len = u16le(&cd, i + 28) as usize;
        let extra_len = u16le(&cd, i + 30) as usize;
        let comment_len = u16le(&cd, i + 32) as usize;
        let mut offset = u32le(&cd, i + 42) as u64;
        let name_end = i + 46 + name_len;
        if name_end + extra_len > cd.len() {
            return Err(bad("truncated entry"));
        }
        let name = decode_name(&cd[i + 46..name_end], flags & 0x0800 != 0);
        // ZIP64 extra field: the values that were 0xFFFFFFFF, in order
        let mut e = name_end;
        while e + 4 <= name_end + extra_len {
            let id = u16le(&cd, e);
            let len = u16le(&cd, e + 2) as usize;
            if id == 0x0001 {
                let mut p = e + 4;
                if size == 0xFFFF_FFFF && p + 8 <= e + 4 + len {
                    size = u64le(&cd, p);
                    p += 8;
                }
                if compressed == 0xFFFF_FFFF && p + 8 <= e + 4 + len {
                    compressed = u64le(&cd, p);
                    p += 8;
                }
                if offset == 0xFFFF_FFFF && p + 8 <= e + 4 + len {
                    offset = u64le(&cd, p);
                }
            }
            e += 4 + len;
        }
        out.push(ZipEntry { is_dir: name.ends_with('/'), name, size, compressed, method, crc32, encrypted: flags & 1 != 0, offset });
        i = name_end + extra_len + comment_len;
    }
    Ok(out)
}

/// A safe path under `dest` for an entry name (no "..", no absolute paths, Windows-safe names).
pub fn safe_path(dest: &Path, name: &str) -> Option<PathBuf> {
    let mut p = dest.to_path_buf();
    let mut any = false;
    for part in name.replace('\\', "/").split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || Path::new(part).components().any(|c| matches!(c, Component::Prefix(_) | Component::RootDir)) {
            return None;
        }
        p.push(crate::filename::sanitize(part));
        any = true;
    }
    any.then_some(p)
}

/// Downloads one entry and writes it under `dest`. Returns the file's path.
pub async fn extract(r: &impl RangeReader, entry: &ZipEntry, dest: &Path) -> Result<PathBuf> {
    if !entry.supported() {
        return Err(Error::Invalid(format!("{}: {}", entry.name, if entry.encrypted { "encrypted" } else { "unsupported compression" })));
    }
    let path = safe_path(dest, &entry.name).ok_or_else(|| Error::Invalid(format!("unsafe name in the ZIP: {}", entry.name)))?;
    if entry.is_dir {
        std::fs::create_dir_all(crate::platform::long_path(&path)).map_err(Error::from_io)?;
        return Ok(path);
    }
    let head = r.fetch(entry.offset, 30).await?;
    if u32le(&head, 0) != 0x0403_4b50 {
        return Err(bad("local header missing"));
    }
    let data_start = entry.offset + 30 + u16le(&head, 26) as u64 + u16le(&head, 28) as u64;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(crate::platform::long_path(parent)).map_err(Error::from_io)?;
    }
    let tmp = crate::filename::part_path(&path);
    let file = std::fs::File::create(crate::platform::long_path(&tmp)).map_err(Error::from_io)?;
    let mut out = std::io::BufWriter::new(file);
    let mut crc = crc32fast::Hasher::new();
    // in pieces, so a large entry doesn't sit in memory
    const PIECE: u64 = 8 << 20;
    let mut inflater = (entry.method == 8).then(|| flate2::Decompress::new(false));
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    let mut written = 0u64;
    while done < entry.compressed {
        let n = PIECE.min(entry.compressed - done);
        let chunk = r.fetch(data_start + done, n).await?;
        done += n;
        match inflater.as_mut() {
            None => {
                crc.update(&chunk);
                out.write_all(&chunk).map_err(Error::from_io)?;
                written += chunk.len() as u64;
            }
            Some(z) => {
                let mut input = &chunk[..];
                loop {
                    let before_in = z.total_in();
                    let before_out = z.total_out();
                    let status = z.decompress(input, &mut buf, flate2::FlushDecompress::None).map_err(|e| bad(&e.to_string()))?;
                    let used = (z.total_in() - before_in) as usize;
                    let made = (z.total_out() - before_out) as usize;
                    crc.update(&buf[..made]);
                    out.write_all(&buf[..made]).map_err(Error::from_io)?;
                    written += made as u64;
                    input = &input[used..];
                    if status == flate2::Status::StreamEnd || (input.is_empty() && made < buf.len()) {
                        break;
                    }
                }
            }
        }
    }
    out.flush().map_err(Error::from_io)?;
    drop(out);
    if written != entry.size || crc.finalize() != entry.crc32 {
        let _ = std::fs::remove_file(crate::platform::long_path(&tmp));
        return Err(Error::Checksum { expected: format!("{:08x}", entry.crc32), actual: format!("{} bytes", written) });
    }
    let final_path = if crate::platform::long_path(&path).exists() {
        crate::filename::unique_path(path.parent().unwrap_or(dest), &path.file_name().unwrap_or_default().to_string_lossy())
    } else {
        path
    };
    std::fs::rename(crate::platform::long_path(&tmp), crate::platform::long_path(&final_path)).map_err(Error::from_io)?;
    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zip_slip_is_refused() {
        let d = Path::new("/out");
        assert_eq!(safe_path(d, "a/b.txt"), Some(PathBuf::from("/out/a/b.txt")));
        assert_eq!(safe_path(d, "../evil.txt"), None);
        assert_eq!(safe_path(d, "a/../../evil.txt"), None);
        assert_eq!(safe_path(d, "/abs.txt"), Some(PathBuf::from("/out/abs.txt")));
        assert_eq!(safe_path(d, ""), None);
    }
}
