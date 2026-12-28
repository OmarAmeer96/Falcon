//! ZIP preview on top of the engine's sources (HTTP, Windows sign-in, FTP).

use super::*;
use crate::zip_remote::{self, RangeReader, ZipEntry};

struct SourceReader {
    src: Source,
    total: u64,
}

impl RangeReader for SourceReader {
    fn total(&self) -> u64 {
        self.total
    }
    async fn fetch(&self, start: u64, len: u64) -> Result<Vec<u8>> {
        let (mut stream, whole) = self.src.open(start, Some(start + len), &Validator::default(), true).await?;
        let mut out = Vec::with_capacity(len as usize);
        let mut skipped = 0u64;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            if whole && skipped < start {
                // the server sent the whole file: skip to our part
                let skip = ((start - skipped) as usize).min(chunk.len());
                skipped += skip as u64;
                out.extend_from_slice(&chunk[skip..]);
            } else {
                out.extend_from_slice(&chunk);
            }
            if out.len() as u64 >= len {
                out.truncate(len as usize);
                break;
            }
        }
        if (out.len() as u64) < len {
            return Err(Error::Network("the server sent less than asked".into()));
        }
        Ok(out)
    }
}

impl Engine {
    async fn zip_reader(&self, url: &str, headers: &[(String, String)]) -> Result<SourceReader> {
        self.inner.proxies.warm(url).await;
        let mut src = self.source_for(url, headers)?;
        let info = match self.guarded(&self.inner.shutdown, src.probe()).await {
            Err(Error::NeedsWindowsAuth(_)) => {
                src = self.winhttp_source(url, headers);
                self.guarded(&self.inner.shutdown, src.probe()).await?
            }
            r => r?,
        };
        let total = info.total.ok_or_else(|| Error::Invalid("the server doesn't say how big the file is, so its contents can't be listed".into()))?;
        if !info.resumable {
            return Err(Error::Invalid("the server can't send parts of the file, so its contents can't be listed".into()));
        }
        Ok(SourceReader { src, total })
    }

    /// Lists a ZIP file on a server without downloading it.
    pub async fn zip_list(&self, url: &str, headers: &[(String, String)]) -> Result<Vec<ZipEntry>> {
        let r = self.zip_reader(url, headers).await?;
        zip_remote::list(&r).await
    }

    /// Downloads only the named entries of a ZIP file on a server into `dest`. Returns the files written.
    pub async fn zip_extract(&self, url: &str, headers: &[(String, String)], names: &[String], dest: &Path) -> Result<Vec<PathBuf>> {
        let r = self.zip_reader(url, headers).await?;
        let entries = zip_remote::list(&r).await?;
        let mut out = Vec::new();
        for e in entries.iter().filter(|e| names.contains(&e.name)) {
            out.push(zip_remote::extract(&r, e, dest).await?);
        }
        Ok(out)
    }
}
