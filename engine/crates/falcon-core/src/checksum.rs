//! File checksums (MD5, SHA-1, SHA-256), computed off the async threads.

use crate::error::{Error, Result};
use crate::store::HashAlgo;
use std::io::Read;
use std::path::Path;

pub fn hash_file(path: &Path, algo: HashAlgo) -> Result<String> {
    hash_file_until(path, algo, || false)
}

/// The same, but gives up with `Cancelled` as soon as `stop` says so (large files take minutes).
pub fn hash_file_until(path: &Path, algo: HashAlgo, stop: impl Fn() -> bool) -> Result<String> {
    use sha2::Digest;
    let mut f = std::fs::File::open(crate::platform::long_path(path)).map_err(Error::from_io)?;
    let mut buf = vec![0u8; 1 << 20];
    macro_rules! run {
        ($h:expr) => {{
            let mut h = $h;
            loop {
                if stop() {
                    return Err(Error::Cancelled);
                }
                let n = f.read(&mut buf).map_err(Error::from_io)?;
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
            }
            hex::encode(h.finalize())
        }};
    }
    Ok(match algo {
        HashAlgo::Md5 => run!(md5::Md5::new()),
        HashAlgo::Sha1 => run!(sha1::Sha1::new()),
        HashAlgo::Sha256 => run!(sha2::Sha256::new()),
    })
}

/// Compares hex digests, ignoring case and surrounding spaces.
pub fn matches(expected: &str, actual: &str) -> bool {
    expected.trim().eq_ignore_ascii_case(actual.trim())
}
