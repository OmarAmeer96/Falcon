//! Updates from GitHub releases. While the repository is private, reading its releases needs a
//! personal access token (read-only "Contents" permission on that one repository), kept in
//! Windows Credential Manager; once it's public no token is needed. The token only goes to
//! GitHub's API.
//!
//! What GitHub says about a release isn't enough to run a program: whoever can change the release
//! can change its checksum too. Each release therefore has `Falcon-update.json` (version, file name,
//! size and SHA-256 of the installer) with a signature, made with a private key that is neither in the
//! repository nor on GitHub's releases page. Falcon knows the public key (`release/update-key.pub`)
//! and installs nothing that it doesn't cover.

use crate::error::{Error, Result};
use crate::web::{read_at_most, Secrets, Web};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

pub const DEFAULT_REPO: &str = "OmarAmeer96/Falcon";
const MANIFEST: &str = "Falcon-update.json";
const MANIFEST_SIGNATURE: &str = "Falcon-update.json.sig";
/// What the signature is for, so that one made for something else is no use here.
const NAMESPACE: &str = "falcon-update";
/// The largest installer accepted (today's is about 20 MB).
const MAX_INSTALLER: u64 = 500 << 20;

/// The key that updates must be signed with, if this build has one.
fn pinned_key() -> Option<[u8; 32]> {
    include_str!("../../../../release/update-key.pub").lines().find_map(parse_key)
}

/// Reads "ssh-ed25519 AAAA... comment".
pub fn parse_key(line: &str) -> Option<[u8; 32]> {
    use base64::Engine as _;
    let blob = base64::engine::general_purpose::STANDARD.decode(line.trim().strip_prefix("ssh-ed25519 ")?.split_whitespace().next()?).ok()?;
    let mut rest = &blob[..];
    (take_string(&mut rest)? == b"ssh-ed25519").then_some(())?;
    take_string(&mut rest)?.try_into().ok()
}

/// SSH's strings: a length (4 bytes, big-endian), then the bytes.
fn take_string<'a>(b: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (len, rest) = b.split_first_chunk::<4>()?;
    let (s, rest) = rest.split_at_checked(u32::from_be_bytes(*len) as usize)?;
    *b = rest;
    Some(s)
}

/// Checks a signature made by `ssh-keygen -Y sign -n falcon-update`.
fn is_signed(key: &[u8; 32], message: &[u8], signature: &str) -> bool {
    use base64::Engine as _;
    let check = || {
        let body: String = signature.trim().strip_prefix("-----BEGIN SSH SIGNATURE-----")?.strip_suffix("-----END SSH SIGNATURE-----")?.split_whitespace().collect();
        let blob = base64::engine::general_purpose::STANDARD.decode(body).ok()?;
        let mut rest = blob.strip_prefix(b"SSHSIG\0\0\0\x01")?;
        let mut signer = take_string(&mut rest)?;
        let (namespace, reserved, hash) = (take_string(&mut rest)?, take_string(&mut rest)?, take_string(&mut rest)?);
        let mut sig = take_string(&mut rest)?;
        let ok = take_string(&mut signer)? == b"ssh-ed25519" && take_string(&mut signer)? == key && namespace == NAMESPACE.as_bytes() && take_string(&mut sig)? == b"ssh-ed25519";
        ok.then_some(())?;
        let digest = match hash {
            b"sha512" => sha2::Sha512::digest(message).to_vec(),
            b"sha256" => sha2::Sha256::digest(message).to_vec(),
            _ => return None,
        };
        let mut signed = b"SSHSIG".to_vec();
        for part in [namespace, reserved, hash, &digest] {
            signed.extend((part.len() as u32).to_be_bytes());
            signed.extend(part);
        }
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key).verify(&signed, take_string(&mut sig)?).ok()
    };
    check().is_some()
}

/// The signed description of an installer.
#[derive(Deserialize)]
struct Manifest {
    version: String,
    file: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpdateSource {
    /// "owner/name"
    pub repo: String,
    pub token: Option<String>,
    /// Also offer pre-releases (the milestone builds are all pre-releases).
    pub prereleases: bool,
    /// For tests; normally https://api.github.com
    pub api_base: String,
    /// The key that updates must be signed with.
    pub key: Option<[u8; 32]>,
}

impl Default for UpdateSource {
    fn default() -> Self {
        UpdateSource { repo: DEFAULT_REPO.into(), token: None, prereleases: true, api_base: "https://api.github.com".into(), key: pinned_key() }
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
    /// The release's page, for installing by hand.
    pub page: String,
    /// Whether Falcon can check who made it, and so install it by itself.
    pub installable: bool,
    #[serde(skip)]
    manifest_url: Option<String>,
    #[serde(skip)]
    signature_url: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    html_url: String,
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
}

/// "v0.4.0-m4" → (0, 4, 0)
pub fn parse_version(s: &str) -> Option<(u32, u32, u32)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let core = s.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u32>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

/// Asks GitHub's API; the token goes there and nowhere else (not to the storage it redirects to).
async fn ask(web: &Web, src: &UpdateSource, url: &str, accept: &'static str) -> Result<reqwest::Response> {
    let base = src.api_base.trim_end_matches('/');
    if !url.strip_prefix(base).is_some_and(|rest| rest.starts_with('/')) {
        return Err(Error::Invalid("the release has files somewhere else than on GitHub".into()));
    }
    let token = src.token.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let headers: Vec<_> = token.map(|t| ("Authorization".to_string(), format!("Bearer {t}"))).into_iter().collect();
    let mut extra = HeaderMap::new();
    extra.insert(ACCEPT, HeaderValue::from_static(accept));
    extra.insert("X-GitHub-Api-Version", HeaderValue::from_static("2022-11-28"));
    let resp = match web.get(url, &Secrets::new(base, &headers), &extra).await {
        Err(Error::NeedsLogin(_)) => return Err(Error::Invalid("GitHub didn't accept the update token".into())),
        r => r?,
    };
    match resp.status().as_u16() {
        200 => Ok(resp),
        404 => Err(Error::Invalid("the release list wasn't found (a private repository needs an update token)".into())),
        403 | 429 => Err(Error::Network("GitHub asked Falcon to wait before checking again".into())),
        c => Err(Error::Network(format!("GitHub answered {c}"))),
    }
}

/// The newest release newer than `current`, if any.
pub async fn check(web: &Web, src: &UpdateSource, current: &str) -> Result<Option<UpdateInfo>> {
    let url = format!("{}/repos/{}/releases?per_page=20", src.api_base.trim_end_matches('/'), src.repo);
    let body = read_at_most(ask(web, src, &url, "application/vnd.github+json").await?, 8 << 20).await?;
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
    let named = |name: &str| r.assets.iter().find(|a| a.name == name).map(|a| a.url.clone());
    let (manifest_url, signature_url) = (named(MANIFEST), named(MANIFEST_SIGNATURE));
    Ok(Some(UpdateInfo {
        version: format!("{}.{}.{}", v.0, v.1, v.2),
        tag: r.tag_name.clone(),
        notes: r.body.clone().unwrap_or_default(),
        asset_name: asset.name.clone(),
        asset_url: asset.url.clone(),
        size: asset.size,
        page: r.html_url.clone(),
        installable: src.key.is_some() && manifest_url.is_some() && signature_url.is_some(),
        manifest_url,
        signature_url,
    }))
}

/// An installer that was checked. Nobody can change its file before it runs: it stays open.
pub struct Installer {
    pub path: PathBuf,
    _open: std::fs::File,
}

/// Downloads the installer into a new folder under `dir`, if the pinned key signed it as `info`'s
/// version and that is newer than `current`.
pub async fn download(web: &Web, src: &UpdateSource, info: &UpdateInfo, current: &str, dir: &Path) -> Result<Installer> {
    let (Some(key), Some(manifest), Some(signature)) = (&src.key, &info.manifest_url, &info.signature_url) else {
        return Err(Error::Invalid("Falcon can't check who made this update, so it doesn't install it. Download it from the releases page.".into()));
    };
    let bytes = "application/octet-stream";
    let manifest = read_at_most(ask(web, src, manifest, bytes).await?, 64 << 10).await?;
    let signature = read_at_most(ask(web, src, signature, bytes).await?, 16 << 10).await?;
    if !is_signed(key, &manifest, &String::from_utf8_lossy(&signature)) {
        return Err(Error::Invalid("this update isn't signed by Falcon's maker, so it wasn't installed".into()));
    }
    let m: Manifest = serde_json::from_slice(&manifest).map_err(|_| Error::Invalid("the update's description can't be read".into()))?;
    // signed, but for another version: an old release (with its known faults) under a new name
    let version = parse_version(&m.version);
    if version.is_none() || version != parse_version(&info.version) || version <= parse_version(current) || m.file != info.asset_name || m.size > MAX_INSTALLER {
        return Err(Error::Invalid("the update isn't what its release says it is, so it wasn't installed".into()));
    }

    clean(dir);
    let dir = dir.join(format!("{:016x}", fastrand::u64(..)));
    std::fs::create_dir_all(&dir).map_err(Error::from_io)?;
    let path = dir.join("Falcon-setup.exe");
    let r = fetch(web, src, info, &m, &path).await;
    if r.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    r.map(|open| Installer { path, _open: open })
}

/// Removes what earlier updates left.
pub fn clean(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir); // in use or not there: next time
}

async fn fetch(web: &Web, src: &UpdateSource, info: &UpdateInfo, m: &Manifest, path: &Path) -> Result<std::fs::File> {
    const SILENCE: std::time::Duration = std::time::Duration::from_secs(60);
    let mut resp = ask(web, src, &info.asset_url, "application/octet-stream").await?;
    let mut f = std::fs::File::create_new(path).map_err(Error::from_io)?;
    let mut size = 0;
    while let Some(chunk) = tokio::time::timeout(SILENCE, resp.chunk()).await.map_err(|_| Error::Timeout)?? {
        size += chunk.len() as u64;
        if size > m.size {
            break;
        }
        f.write_all(&chunk).map_err(Error::from_io)?;
    }
    f.sync_all().map_err(Error::from_io)?;
    drop(f);
    // read back from the open file that stays open until the installer has started
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        o.share_mode(FILE_SHARE_READ); // nobody may write to it, rename it or delete it
    }
    let mut f = o.open(path).map_err(Error::from_io)?;
    let mut h = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(Error::from_io)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    let actual = hex::encode(h.finalize());
    if size != m.size || !crate::checksum::matches(&m.sha256, &actual) {
        return Err(Error::Checksum { expected: m.sha256.clone(), actual });
    }
    f.rewind().map_err(Error::from_io)?;
    Ok(f)
}

/// Starts the installer quietly; it closes Falcon, updates it and starts it again.
pub fn install(installer: Installer) -> std::io::Result<()> {
    let mut cmd = std::process::Command::new(&installer.path);
    cmd.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS", "/UPDATE=1"]);
    cmd.current_dir(installer.path.parent().unwrap_or(Path::new(".")));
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

    /// Made with `ssh-keygen -Y sign -n falcon-update` and a key that was thrown away.
    const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIIgTs7wk6VoDGWqSv4ks2LJKFy37TyEZznMxdrVC4lHE throwaway";
    const SIGNATURE: &str = "-----BEGIN SSH SIGNATURE-----
U1NIU0lHAAAAAQAAADMAAAALc3NoLWVkMjU1MTkAAAAgiBOzvCTpWgMZapK/iSzYskoXLf
tPIRnOczF2tULiUcQAAAANZmFsY29uLXVwZGF0ZQAAAAAAAAAGc2hhNTEyAAAAUwAAAAtz
c2gtZWQyNTUxOQAAAEBbXszeUeeKaiPAHnEluUpGvTEOg3IqTefE5Qt+zsL6SKJKGpuVUT
MWxGH/fFYNHhG1u8lUArfnyXwO/vQ0llkN
-----END SSH SIGNATURE-----";

    #[test]
    fn signatures_from_ssh_keygen() {
        let key = parse_key(KEY).unwrap();
        assert!(is_signed(&key, b"falcon", SIGNATURE));
        assert!(!is_signed(&key, b"falcom", SIGNATURE));
        assert!(!is_signed(&[1; 32], b"falcon", SIGNATURE));
        // any damage: refused, and no panic
        for i in 0..SIGNATURE.len() {
            let cut = &SIGNATURE[..i];
            assert!(!is_signed(&key, b"falcon", cut));
            let mut changed = SIGNATURE.as_bytes().to_vec();
            changed[i] = if changed[i] == b'A' { b'B' } else { b'A' };
            assert!(!is_signed(&key, b"falcon", std::str::from_utf8(&changed).unwrap()), "{i}");
        }
        assert_eq!(parse_key("# comment"), None);
        assert_eq!(parse_key("ssh-ed25519 AAAA"), None);
    }
}
