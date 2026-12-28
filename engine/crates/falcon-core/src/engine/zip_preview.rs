//! ZIP preview on top of the engine's sources (HTTP, Windows sign-in, FTP).

use super::*;
use crate::zip_remote::{self, RangeReader, ZipEntry};

struct SourceReader {
    src: Source,
    total: u64,
    /// The file must stay the same between the list and the last piece.
    same: Validator,
    timeout: Duration,
}

impl RangeReader for SourceReader {
    fn total(&self) -> u64 {
        self.total
    }
    async fn fetch(&self, start: u64, len: u64) -> Result<Vec<u8>> {
        let end = start.checked_add(len).filter(|&e| e <= self.total).ok_or_else(|| Error::Invalid("not a readable ZIP file".into()))?;
        if len == 0 {
            return Ok(vec![]);
        }
        let late = |_| Error::Timeout;
        let (mut stream, whole) = tokio::time::timeout(self.timeout, self.src.open(start, Some(end), &self.same, true)).await.map_err(late)??;
        let mut out = Vec::with_capacity(len as usize);
        let mut skip = if whole { start } else { 0 }; // the server sent the whole file: skip to our part
        while (out.len() as u64) < len {
            let Some(chunk) = tokio::time::timeout(self.timeout, stream.next()).await.map_err(late)? else { break };
            let chunk = chunk?;
            let from = skip.min(chunk.len() as u64) as usize;
            skip -= from as u64;
            let left = len as usize - out.len();
            out.extend(chunk[from..].iter().take(left));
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
        Ok(SourceReader { src, total, same: Validator { etag: info.etag, last_modified: info.last_modified, total: Some(total) }, timeout: self.inner.cfg.read_timeout })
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
            let path = zip_remote::extract(&r, e, dest).await?;
            if !e.is_dir {
                // from the internet, like any download: Windows and the virus scanner treat it so
                let referer = headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("referer")).map(|(_, v)| v.as_str());
                platform::mark_downloaded(&path, url, referer);
                let scan = self.inner.scan.lock().unwrap().clone();
                if scan.enabled {
                    if let crate::scan::ScanResult::Threat(msg) = crate::scan::scan(&scan, &path).await {
                        return Err(Error::Invalid(format!("{}: {msg}", e.name)));
                    }
                }
            }
            out.push(path);
        }
        Ok(out)
    }
}
