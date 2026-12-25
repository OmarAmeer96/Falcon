# Architecture (proposal, waiting for Omar's OK)

App name: not chosen yet (see README for the three ideas). "IDM-Plus" is only the repo name.
Windows 10/11 first. The engine is portable Rust; only a thin `platform` layer is Windows-specific.
Running cost is zero: no server, no telemetry, no accounts.

## Pieces

```
 Browser (Chrome / Edge / Firefox)
   MV3 extension ──native messaging (stdin/stdout JSON)──► dm-host.exe (Rust, tiny)
                                                              │ local named pipe \\.\pipe\dm-<user>
 Flutter Windows app (Riverpod) ◄──── flutter_rust_bridge ───► dm-engine (Rust, in-process)
   UI, tray, notifications,                                   │
   taskbar progress, settings                                  ├─ SQLite (WAL) state: downloads, segments, queues, rules
                                                              ├─ .part files written with positioned writes
                                                              └─ FFmpeg.exe (only for merging HLS/DASH tracks)
```

## Repo layout

| Path | What |
|---|---|
| `engine/crates/core` | Portable engine: scheduler, segmenter, HTTP/HTTPS/FTP, retries, limiter, queues, checksums, HLS/DASH, grabber |
| `engine/crates/store` | SQLite schema and migrations (`rusqlite`, bundled SQLite, WAL mode) |
| `engine/crates/platform` | Windows-only bits behind `cfg(windows)`: system proxy/PAC (WinHTTP), shutdown/sleep, Defender scan, Mark-of-the-Web, Credential Manager |
| `engine/crates/ffi` | The `flutter_rust_bridge` API surface the app calls |
| `engine/crates/host` | Native messaging host exe that relays browser requests to the app over a named pipe |
| `engine/crates/testserver` | Local fault-injecting HTTP and FTP server used by all tests |
| `app/` | Flutter Windows app (Riverpod, en + ar with full RTL) |
| `extension/` | One MV3 source, built for Chromium (service worker) and Firefox (background script) |
| `installer/` | Inno Setup script (free) producing the `.exe` installer and uninstaller |
| `.github/workflows/` | Windows build, UI and integration tests, pre-release publishing |

## How a download works

1. **Probe**: HEAD (or ranged GET `bytes=0-0`) to learn size, `Accept-Ranges`, `ETag`, `Last-Modified`, filename (`Content-Disposition` with RFC 5987 `filename*`, so Arabic names decode correctly).
2. **Plan**: create the `.part` file, check free disk space first, store the download and its first segment in SQLite.
3. **Dynamic segmentation**: start with one connection. Each time a connection is free (up to the 1–32 limit), split the **largest remaining segment** at its midpoint (never below 1 MiB). The running worker's end offset is shrunk atomically, the new worker takes the upper half. Same as IDM's "smart" splitting.
4. **Durability**: data is flushed to disk *before* the segment's progress is committed in SQLite (every ~2 MiB or 1 s). After a crash or power cut, at most the last un-committed chunk is fetched again; nothing is ever marked done that isn't on disk.
5. **Resume validation**: on resume, compare stored `ETag` / `Last-Modified` / length (and send `If-Range`). If the file changed on the server, stop and ask (or restart, per setting) instead of producing a corrupt file.
6. **No range support**: fall back to one connection; resume then means restart, and the UI says so.
7. **Retries**: exponential backoff with jitter, read timeouts to detect silent drops, per-error rules (403/410 = link expired, 416 = range problem, 5xx = retry).
8. **Expired links**: the download goes to "Needs new address". The user (or the browser extension in M3) supplies a new URL; it is accepted only if size and validators still match, then the same segments continue (IDM's "Refresh download address").
9. **Finish**: optional checksum (MD5 / SHA-1 / SHA-256), rename `.part` to the final name, add Mark-of-the-Web, optional antivirus scan (M4).

Windows specifics: paths use the `\\?\` long-path form inside the engine and the app manifest is `longPathAware`; reserved names (`CON`, `NUL`…) and invalid characters are sanitized; "disk full" pauses the download in a resumable state instead of failing it.

## Engine ↔ UI

- Commands are async Rust functions exposed through `flutter_rust_bridge`.
- Progress is one event stream, **batched and throttled** (~5 updates/s, only changed rows), so 1,000 listed downloads stay smooth. The list is a virtualized table.
- The engine runs in-process; the app keeps running in the tray so the browser host can always reach it. The host starts the app if it isn't running.

## Networking stack

- HTTP/HTTPS: `reqwest`/`hyper` with `rustls` and the Windows certificate store (so company CAs work).
- FTP: `suppaftp` (with `REST` for resume and segmenting).
- Proxies: HTTP, HTTPS and SOCKS5, plus Windows system proxy settings and PAC (resolved through WinHTTP).
- Auth: Basic in-engine; NTLM and Negotiate/Kerberos through Windows SSPI; saved logins in Windows Credential Manager (`keyring`).

## Browser integration (M3)

- Extension sees new downloads (`downloads.onCreated` / `onDeterminingFilename`), cancels the browser's copy and hands URL, cookies (`cookies` API, includes HttpOnly), referrer and user agent to the host.
- Context menus: "Download with <App>", "Download all links with <App>".
- Rules by file type, size and site; a modifier key to skip takeover once.
- Media: watches requests for direct media and `.m3u8` / `.mpd` manifests, shows a small in-page button with quality choice. Only **unencrypted** streams; tracks are merged with FFmpeg. No DRM bypass.
- Installer registers the native host for Chrome, Edge and Firefox under HKCU (no admin needed).

## Build, test, ship

- **Rust tests** run on the Linux cloud machine against `testserver`, which simulates drops, slow links, no range support, expired links and changed files. The 5 GB crash test kills the engine process mid-download, resumes, and compares SHA-256 (the server generates content from a seed, so no 5 GB fixture is stored).
- **Windows CI** (GitHub Actions `windows-latest`) builds Rust + Flutter, runs widget and integration tests, the 1,000-row smoothness test, a smaller kill-and-resume test, and builds the installer. It runs only on commits that ask for it (`[win-ci]` in the message) or on release tags, to stay inside the free allowance.
- **Results**: this session can read Actions logs but can't download Actions artifacts, so the runner pushes screenshots and test reports to a `ci-results` branch, and publishes the installer as a GitHub **pre-release** itself.
- **Installer**: Inno Setup, per-user install in `%LOCALAPPDATA%\Programs` (no admin prompt), VC++ runtime DLLs bundled next to the exe, clean uninstall of registry keys, startup entry and native host manifests (user data removal optional).
- **Not code-signed**: signing certificates cost money, so Windows SmartScreen will show "unknown publisher" on first run.

## Auto-update while the repo is private (proposal)

A private repo can't serve updates without a credential, and baking a token into the app would let anyone who has the exe read the whole repo. Proposed free method:

- **Now**: in Settings, you paste a **fine-grained GitHub token, read-only, for IDM-Plus only**. It's stored in Windows Credential Manager, never in the build. The app checks the latest pre-release via the GitHub API, downloads the installer, checks its SHA-256 and an Ed25519 signature (key kept as an Actions secret), then runs it silently.
- **Later, if you want updates for other people**: a separate public "releases only" repo with no source code, so no token is needed. That is publishing, so only on your OK.
