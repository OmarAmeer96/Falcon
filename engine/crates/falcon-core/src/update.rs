//! Updates from GitHub releases. While the repository is private, reading its releases needs a
//! personal access token (read-only "Contents" permission on that one repository), kept in
//! Windows Credential Manager; once it's public no token is needed. The installer is checked
//! against the SHA-256 that GitHub records for the release asset (or a SHA256SUMS.txt asset)
//! before it's run. Nothing is sent anywhere but GitHub's API.

use crate::error::{Error, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

pub const DEFAULT_REPO: &str = "OmarAmeer96/IDM-Plus";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpdateSource {
    /// "owner/name"
    pub repo: String,
    pub token: Option<String>,
    /// Also offer pre-releases (the milestone builds are all pre-releases).
    pub prereleases: bool,
    /// For tests; normally https://api.github.com
    pub api_base: String,
}

impl Default for UpdateSource {
    fn default() -> Self {
        UpdateSource { repo: DEFAULT_REPO.into(), token: None, prereleases: true, api_base: "https://api.github.com".into() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub size: u64,
    pub sha256: Option<String>,
    /// SHA256SUMS.txt asset, used when GitHub has no digest for the installer.
    pub sums_url: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

/// "v0.4.0-m4" → (0, 4, 0)
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u32>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

fn request(client: &reqwest::Client, src: &UpdateSource, url: &str, accept: &str) -> reqwest::RequestBuilder {
    let mut r = client.get(url).header(reqwest::header::ACCEPT, accept).header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(t) = src.token.as_deref().filter(|t| !t.trim().is_empty()) {
        r = r.bearer_auth(t.trim());
    }
    r
}

/// The newest release newer than `current`, if any.
pub async fn check(client: &reqwest::Client, src: &UpdateSource, current: &str) -> Result<Option<UpdateInfo>> {
    let url = format!("{}/repos/{}/releases?per_page=20", src.api_base.trim_end_matches('/'), src.repo);
    let resp = request(client, src, &url, "application/vnd.github+json").send().await.map_err(|e| Error::Network(e.to_string()))?;
    match resp.status().as_u16() {
        200 => {}
        401 => return Err(Error::Invalid("GitHub didn't accept the update token".into())),
        404 => return Err(Error::Invalid("the release list wasn't found (a private repository needs an update token)".into())),
        403 | 429 => return Err(Error::Network("GitHub asked Falcon to wait before checking again".into())),
        c => return Err(Error::Network(format!("GitHub answered {c}"))),
    }
    let body = resp.bytes().await.map_err(|e| Error::Network(e.to_string()))?;
    let releases: Vec<Release> = serde_json::from_slice(&body).map_err(|e| Error::Network(format!("unexpected answer from GitHub: {e}")))?;
    let cur = parse_version(current).unwrap_or((0, 0, 0));
    let best = releases
        .into_iter()
        .filter(|r| !r.draft && (src.prereleases || !r.prerelease))
        .filter_map(|r| parse_version(&r.tag_name).map(|v| (v, r)))
        .filter(|(v, _)| *v > cur)
        .max_by_key(|(v, _)| *v);
    let Some((v, r)) = best else { return Ok(None) };
    let Some(asset) = r.assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe")) else { return Ok(None) };
    let sums_url = r.assets.iter().find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt")).map(|a| a.url.clone());
    Ok(Some(UpdateInfo {
        version: format!("{}.{}.{}", v.0, v.1, v.2),
        tag: r.tag_name.clone(),
        notes: r.body.clone().unwrap_or_default(),
        asset_name: asset.name.clone(),
        asset_url: asset.url.clone(),
        size: asset.size,
        sha256: asset.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).map(|d| d.to_ascii_lowercase()),
        sums_url,
    }))
}

/// Downloads the installer into `dir` and checks its SHA-256. Returns its path.
pub async fn download(client: &reqwest::Client, src: &UpdateSource, info: &UpdateInfo, dir: &Path) -> Result<PathBuf> {
    let expected = match &info.sha256 {
        Some(h) => h.clone(),
        None => {
            let url = info.sums_url.as_deref().ok_or_else(|| Error::Invalid("this release has no checksum, so Falcon won't install it".into()))?;
            let text = request(client, src, url, "application/octet-stream").send().await.and_then(|r| r.error_for_status()).map_err(|e| Error::Network(e.to_string()))?.text().await.map_err(|e| Error::Network(e.to_string()))?;
            text.lines()
                .filter_map(|l| l.split_once(char::is_whitespace))
                .find(|(_, name)| name.trim().trim_start_matches('*') == info.asset_name)
                .map(|(h, _)| h.to_ascii_lowercase())
                .ok_or_else(|| Error::Invalid("the checksum list doesn't name the installer".into()))?
        }
    };
    std::fs::create_dir_all(dir).map_err(Error::from_io)?;
    let path = dir.join(crate::filename::sanitize(&info.asset_name));
    let part = path.with_extension("part");
    let resp = request(client, src, &info.asset_url, "application/octet-stream").send().await.and_then(|r| r.error_for_status()).map_err(|e| Error::Network(e.to_string()))?;
    let mut f = tokio::fs::File::create(&part).await.map_err(Error::from_io)?;
    let mut hasher = sha2::Sha256::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| Error::Network(e.to_string()))?;
        hasher.update(&chunk);
        f.write_all(&chunk).await.map_err(Error::from_io)?;
    }
    f.flush().await.map_err(Error::from_io)?;
    drop(f);
    let got = hex::encode(hasher.finalize());
    if got != expected {
        let _ = std::fs::remove_file(&part);
        return Err(Error::Checksum { expected, actual: got });
    }
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&part, &path).map_err(Error::from_io)?;
    Ok(path)
}

/// Starts the installer quietly; it closes Falcon, updates it and starts it again.
pub fn install(installer: &Path) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new(installer);
    cmd.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS", "/UPDATE=1"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(DETACHED_PROCESS);
    }
    cmd.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert_eq!(parse_version("v0.4.0-m4"), Some((0, 4, 0)));
        assert_eq!(parse_version("1.2"), Some((1, 2, 0)));
        assert!(parse_version("v0.10.0") > parse_version("v0.9.3"));
        assert_eq!(parse_version("latest"), None);
    }
}
