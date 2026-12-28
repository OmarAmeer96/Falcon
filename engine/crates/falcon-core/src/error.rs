use std::io;

#[derive(thiserror::Error, Debug, Clone)]
pub enum Error {
    #[error("network error: {0}")]
    Network(String),
    #[error("server answered HTTP {0}")]
    Http(u16),
    #[error("the download link has expired or was refused (HTTP {0})")]
    LinkExpired(u16),
    #[error("the file changed on the server")]
    RemoteChanged,
    #[error("the server stopped honouring byte ranges")]
    RangeNotHonoured,
    /// Dropped again and again by a server that can't continue a file.
    #[error("the connection keeps breaking, and this server can only send the file from the beginning")]
    Interrupted,
    #[error("the disk is full")]
    DiskFull,
    #[error("file error: {0}")]
    Io(String),
    #[error("database error: {0}")]
    Db(String),
    #[error("checksum mismatch: expected {expected}, got {actual}")]
    Checksum { expected: String, actual: String },
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    Invalid(String),
    #[error("timed out waiting for data")]
    Timeout,
    #[error("this video is encrypted or protected (DRM); Falcon doesn't download protected streams")]
    Encrypted,
    #[error("{0}")]
    NeedsFfmpeg(String),
    /// The server asks for a login Falcon doesn't have.
    #[error("{0} asks for a user name and password. Add a login for it in Settings > Logins, then resume.")]
    NeedsLogin(String),
    /// The server wants Windows sign-in (NTLM or Negotiate/Kerberos).
    #[error("this site uses Windows sign-in ({0})")]
    NeedsWindowsAuth(String),
}

impl Error {
    /// Errors worth retrying on the same connection slot.
    pub fn is_retryable(&self) -> bool {
        matches!(self, Error::Network(_) | Error::Timeout)
            || matches!(self, Error::Http(code) if *code >= 500 || *code == 408 || *code == 429)
    }

    pub fn from_io(e: io::Error) -> Error {
        if is_disk_full(&e) {
            Error::DiskFull
        } else {
            Error::Io(e.to_string())
        }
    }
}

pub fn is_disk_full(e: &io::Error) -> bool {
    if e.kind() == io::ErrorKind::StorageFull {
        return true;
    }
    match e.raw_os_error() {
        // ENOSPC on Unix; ERROR_HANDLE_DISK_FULL (39) and ERROR_DISK_FULL (112) on Windows
        #[cfg(unix)]
        Some(28) => true,
        #[cfg(windows)]
        Some(39) | Some(112) => true,
        _ => false,
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::from_io(e)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Db(e.to_string())
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            Error::Timeout
        } else if let Some(s) = e.status() {
            Error::Http(s.as_u16())
        } else {
            // without the address: it can hold a token, and errors are shown, saved and copied
            let e = e.without_url();
            let mut cause: &dyn std::error::Error = &e;
            while let Some(c) = cause.source() {
                cause = c;
            }
            let (text, cause) = (e.to_string(), cause.to_string());
            Error::Network(if cause == text { text } else { format!("{text} ({cause})") })
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn no_address_in_messages() {
        for url in ["http://127.0.0.1:1/f?token=secret", "http://nowhere.invalid/f?token=secret"] {
            let e: super::Error = reqwest::Client::builder().no_proxy().build().unwrap().get(url).send().await.unwrap_err().into();
            assert!(!format!("{e} {e:?}").contains("secret"), "{e}");
        }
    }
}
