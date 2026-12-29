//! Virus scan when a download finishes: Windows Security (Microsoft Defender) by default, or the
//! scanner you choose (any program that takes the file and returns 0 when it's clean).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct ScanConfig {
    pub enabled: bool,
    /// None = Microsoft Defender.
    pub program: Option<PathBuf>,
    /// Arguments; {file} is replaced by the file's path.
    pub args: String,
}

#[derive(Debug, PartialEq)]
pub enum ScanResult {
    Clean,
    /// The scanner found something (and may have removed it).
    Threat(String),
    /// The scan couldn't run.
    Unavailable(String),
}

pub fn defender() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let p = base.join("Windows Defender").join("MpCmdRun.exe");
    p.is_file().then_some(p)
}

pub async fn scan(cfg: &ScanConfig, file: &Path) -> ScanResult {
    let (program, args, name) = match &cfg.program {
        Some(p) => (p.clone(), if cfg.args.trim().is_empty() { "{file}".to_string() } else { cfg.args.clone() }, p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "the virus scanner".into())),
        None => match defender() {
            Some(p) => (p, "-Scan -ScanType 3 -File {file}".to_string(), "Windows Security".to_string()),
            None => return ScanResult::Unavailable("Windows Security's scanner wasn't found".into()),
        },
    };
    let file_s = file.to_string_lossy().into_owned();
    let mut cmd = tokio::process::Command::new(&program);
    for a in split_args(&args) {
        cmd.arg(a.replace("{file}", &file_s));
    }
    cmd.kill_on_drop(true); // a scan that takes too long is stopped, not left running
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    match tokio::time::timeout(std::time::Duration::from_secs(600), cmd.status()).await {
        Err(_) => ScanResult::Unavailable(format!("{name} took too long")),
        Ok(Err(e)) => ScanResult::Unavailable(format!("couldn't start {name}: {e}")),
        Ok(Ok(st)) if st.success() => ScanResult::Clean,
        // MpCmdRun: 2 means a threat was found; other codes mean the scan itself failed
        Ok(Ok(st)) if cfg.program.is_none() && st.code() != Some(2) => ScanResult::Unavailable(format!("{name} couldn't scan the file (code {})", st.code().unwrap_or(-1))),
        Ok(Ok(st)) => ScanResult::Threat(format!("{name} reported a problem with this file (code {}). It may have been removed.", st.code().unwrap_or(-1))),
    }
}

/// Splits "a b \"c d\"" into [a, b, c d].
pub fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args() {
        assert_eq!(split_args(r#"-Scan -File "{file}" x"#), vec!["-Scan", "-File", "{file}", "x"]);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn custom_scanner_exit_codes() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let script = d.path().join("av.sh");
        std::fs::write(&script, "#!/bin/sh\ngrep -q BAD \"$1\" && exit 2\nexit 0\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let clean = d.path().join("ok.txt");
        std::fs::write(&clean, "fine").unwrap();
        let bad = d.path().join("bad.txt");
        std::fs::write(&bad, "BAD stuff").unwrap();
        let cfg = ScanConfig { enabled: true, program: Some(script), args: "{file}".into() };
        assert_eq!(scan(&cfg, &clean).await, ScanResult::Clean);
        assert!(matches!(scan(&cfg, &bad).await, ScanResult::Threat(_)));
    }
}
