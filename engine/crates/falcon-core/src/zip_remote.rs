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

fn u16le(b: &[u8], i: usize) -> Result<u16> {
    let v = b.get(i..).and_then(|b| b.first_chunk()).ok_or_else(|| bad("cut short"))?;
    Ok(u16::from_le_bytes(*v))
}
fn u32le(b: &[u8], i: usize) -> Result<u32> {
    let v = b.get(i..).and_then(|b| b.first_chunk()).ok_or_else(|| bad("cut short"))?;
    Ok(u32::from_le_bytes(*v))
}
fn u64le(b: &[u8], i: usize) -> Result<u64> {
    let v = b.get(i..).and_then(|b| b.first_chunk()).ok_or_else(|| bad("cut short"))?;
    Ok(u64::from_le_bytes(*v))
}

/// The list of files is read into memory: real ones are far below this.
const MAX_DIRECTORY: u64 = 64 << 20;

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
    let mark = 0x0605_4b50u32.to_le_bytes();
    let eocd = tail.windows(22).rposition(|w| w[..4] == mark).ok_or_else(|| bad("no end record"))?;
    let mut count = u16le(&tail, eocd + 10)? as u64;
    let mut cd_size = u32le(&tail, eocd + 12)? as u64;
    let mut cd_off = u32le(&tail, eocd + 16)? as u64;
    if count == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_off == 0xFFFF_FFFF {
        // ZIP64: the locator sits just before the end record
        let locator = eocd.checked_sub(20).ok_or_else(|| bad("ZIP64 locator missing"))?;
        if u32le(&tail, locator)? != 0x0706_4b50 {
            return Err(bad("ZIP64 locator missing"));
        }
        let z64_off = u64le(&tail, locator + 8)?;
        if z64_off.checked_add(56).is_none_or(|e| e > total) {
            return Err(bad("ZIP64 record out of range"));
        }
        let rec = r.fetch(z64_off, 56).await?;
        if u32le(&rec, 0)? != 0x0606_4b50 {
            return Err(bad("ZIP64 record missing"));
        }
        count = u64le(&rec, 32)?;
        cd_size = u64le(&rec, 40)?;
        cd_off = u64le(&rec, 48)?;
    }
    if cd_off.checked_add(cd_size).is_none_or(|e| e > total) || cd_size > MAX_DIRECTORY {
        return Err(bad("directory out of range"));
    }
    let cd = r.fetch(cd_off, cd_size).await?;
    let mut out = Vec::with_capacity(count.min(cd_size / 46) as usize);
    let mut i = 0usize;
    while i + 46 <= cd.len() && u32le(&cd, i)? == 0x0201_4b50 {
        let flags = u16le(&cd, i + 8)?;
        let method = u16le(&cd, i + 10)?;
        let crc32 = u32le(&cd, i + 16)?;
        let mut compressed = u32le(&cd, i + 20)? as u64;
        let mut size = u32le(&cd, i + 24)? as u64;
        let name_len = u16le(&cd, i + 28)? as usize;
        let extra_len = u16le(&cd, i + 30)? as usize;
        let comment_len = u16le(&cd, i + 32)? as usize;
        let mut offset = u32le(&cd, i + 42)? as u64;
        let name_end = i + 46 + name_len;
        if name_end + extra_len > cd.len() {
            return Err(bad("truncated entry"));
        }
        let name = decode_name(&cd[i + 46..name_end], flags & 0x0800 != 0);
        // ZIP64 extra field: the values that were 0xFFFFFFFF, in order
        let mut extra = &cd[name_end..name_end + extra_len];
        while extra.len() >= 4 {
            let (id, len) = (u16le(extra, 0)?, u16le(extra, 2)? as usize);
            let field = &extra[4..(4 + len).min(extra.len())];
            if id == 0x0001 {
                let mut at = 0;
                for v in [&mut size, &mut compressed, &mut offset] {
                    if *v == 0xFFFF_FFFF && at + 8 <= field.len() {
                        *v = u64le(field, at)?;
                        at += 8;
                    }
                }
            }
            extra = &extra[(4 + len).min(extra.len())..];
        }
        if offset.checked_add(compressed).is_none_or(|e| e > total) {
            return Err(bad("entry out of range"));
        }
        out.push(ZipEntry { is_dir: name.ends_with('/'), name, size, compressed, method, crc32, encrypted: flags & 1 != 0, offset });
        i = name_end + extra_len + comment_len;
    }
    // fewer than the file says: a damaged list must not look like the whole one
    if (out.len() as u64) < count && count != 0xFFFF {
        return Err(bad("the list of files is damaged"));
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
    if u32le(&head, 0)? != 0x0403_4b50 {
        return Err(bad("local header missing"));
    }
    let data_start = entry.offset + 30 + u16le(&head, 26)? as u64 + u16le(&head, 28)? as u64;
    if data_start.checked_add(entry.compressed).is_none_or(|e| e > r.total()) {
        return Err(bad("entry out of range"));
    }
    let mut out = Unpack::create(&path, entry).await?;
    // in pieces, so a large entry doesn't sit in memory
    const PIECE: u64 = 8 << 20;
    let mut done = 0u64;
    while done < entry.compressed {
        let n = PIECE.min(entry.compressed - done);
        let chunk = r.fetch(data_start + done, n).await?;
        done += n;
        out = blocking(move || out.write(&chunk).map(|_| out)).await?;
    }
    let (path, dest) = (path.clone(), dest.to_path_buf());
    blocking(move || out.finish(path, &dest)).await
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f).await.map_err(|e| Error::Io(e.to_string()))?
}

/// An entry on its way to the disk, in a temporary file that goes away unless it is finished.
struct Unpack {
    out: Option<std::io::BufWriter<std::fs::File>>,
    tmp: PathBuf,
    crc: crc32fast::Hasher,
    inflater: Option<flate2::Decompress>,
    ended: bool,
    written: u64,
    size: u64,
    crc_wanted: u32,
    buf: Vec<u8>,
}

impl Drop for Unpack {
    fn drop(&mut self) {
        if self.out.take().is_some() {
            let _ = std::fs::remove_file(&self.tmp);
        }
    }
}

impl Unpack {
    async fn create(path: &Path, entry: &ZipEntry) -> Result<Unpack> {
        let (path, inflate, size, crc_wanted) = (path.to_path_buf(), entry.method == 8, entry.size, entry.crc32);
        blocking(move || {
            let dir = path.parent().unwrap_or(Path::new("."));
            std::fs::create_dir_all(crate::platform::long_path(dir)).map_err(Error::from_io)?;
            // a name of its own: never the partial file of a download
            let (file, tmp) = (0..100)
                .find_map(|_| {
                    let tmp = crate::platform::long_path(&dir.join(format!("{:016x}.falcon-unzip", fastrand::u64(..))));
                    match std::fs::File::create_new(&tmp) {
                        Ok(f) => Some(Ok((f, tmp))),
                        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                        Err(e) => Some(Err(Error::from_io(e))),
                    }
                })
                .unwrap_or_else(|| Err(Error::Io("no free name for a temporary file".into())))?;
            Ok(Unpack {
                out: Some(std::io::BufWriter::new(file)),
                tmp,
                crc: crc32fast::Hasher::new(),
                inflater: inflate.then(|| flate2::Decompress::new(false)),
                ended: false,
                written: 0,
                size,
                crc_wanted,
                buf: vec![0u8; 256 * 1024],
            })
        })
        .await
    }

    fn put(&mut self, data: &[u8]) -> Result<()> {
        self.written += data.len() as u64;
        if self.written > self.size {
            return Err(bad("a file in it is larger than it says"));
        }
        self.crc.update(data);
        self.out.as_mut().expect("open until finished").write_all(data).map_err(Error::from_io)
    }

    fn write(&mut self, mut input: &[u8]) -> Result<()> {
        let Some(mut z) = self.inflater.take() else { return self.put(input) };
        let mut buf = std::mem::take(&mut self.buf);
        while !self.ended {
            let (before_in, before_out) = (z.total_in(), z.total_out());
            let status = z.decompress(input, &mut buf, flate2::FlushDecompress::None).map_err(|e| bad(&e.to_string()))?;
            let (used, made) = ((z.total_in() - before_in) as usize, (z.total_out() - before_out) as usize);
            self.put(&buf[..made])?;
            input = &input[used..];
            self.ended = status == flate2::Status::StreamEnd;
            // it needs more input, or can't go on
            if (input.is_empty() && made < buf.len()) || (used == 0 && made == 0) {
                break;
            }
        }
        self.buf = buf;
        self.inflater = Some(z);
        Ok(())
    }

    fn finish(mut self, path: PathBuf, dest: &Path) -> Result<PathBuf> {
        self.out.as_mut().expect("open until finished").flush().map_err(Error::from_io)?;
        let crc = std::mem::take(&mut self.crc).finalize();
        if self.written != self.size || crc != self.crc_wanted {
            return Err(Error::Checksum { expected: format!("{:08x}, {} bytes", self.crc_wanted, self.size), actual: format!("{crc:08x}, {} bytes", self.written) });
        }
        let final_path = if crate::filename::in_use(&path) {
            crate::filename::unique_path(path.parent().unwrap_or(dest), &path.file_name().unwrap_or_default().to_string_lossy())
        } else {
            path
        };
        self.out = None; // closed; from here on the file is kept, or removed just below
        if let Err(e) = std::fs::rename(&self.tmp, crate::platform::long_path(&final_path)) {
            let _ = std::fs::remove_file(&self.tmp);
            return Err(Error::from_io(e));
        }
        Ok(final_path)
    }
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
