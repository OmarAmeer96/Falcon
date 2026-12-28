# Architecture (approved by Omar on 2026-12-25)

App name: **Falcon** (chosen by Omar on 2026-12-25).
Windows 10/11 first. The engine is portable Rust; only a thin `platform` layer is Windows-specific.
Running cost is zero: no server, no telemetry, no accounts.

## Pieces

```
 Browser (Chrome / Edge / Firefox)
   MV3 extension ──native messaging (stdin/stdout JSON)──► falcon-host.exe (Rust, tiny)
                                                              │ private named pipe, random name
 Flutter Windows app (Riverpod) ◄──── flutter_rust_bridge ───► falcon-engine (Rust, in-process)
   UI, tray, notifications,                                   │
   taskbar progress, settings                                  ├─ SQLite (WAL) state: downloads, segments, queues, rules
                                                              ├─ .part files written with positioned writes
                                                              └─ FFmpeg.exe (only for merging HLS/DASH tracks)
```

## Repo layout

| Path | What |
|---|---|
| `engine/crates/falcon-core` | The engine: slots and queues, segments, HTTP/HTTPS/FTP, retries, limits, checksums, HLS/DASH, grabber, scheduler, updates, the SQLite list (`store.rs`), and the few Windows-only parts (proxy, NTLM, DPAPI, Credential Manager, marks) |
| `engine/crates/falcon-ipc` | The private pipe between the browser's helper and Falcon |
| `engine/crates/falcon-host` | Native messaging host exe that relays browser requests to the app over that pipe |
| `engine/crates/falcon-cli` | Command line for tests and benchmarks |
| `engine/crates/falcon-testserver` | Local fault-injecting HTTP and FTP server used by all tests |
| `engine/crates/falcon-stress` | Flood, hang and soak tests; runs only on GitHub Actions |
| `app/rust` | The `flutter_rust_bridge` API the app calls |
| `app/` | Flutter Windows app (Riverpod, en + ar with full RTL) |
| `extension/` | One MV3 source, built for Chromium (service worker) and Firefox (background script) |
| `installer/` | Inno Setup script (free) producing the `.exe` installer and uninstaller |
| `.github/workflows/` | Windows build, UI and integration tests, pre-release publishing |

## How a download works

1. **Probe**: HEAD (or ranged GET `bytes=0-0`) to learn size, `Accept-Ranges`, `ETag`, `Last-Modified`, filename (`Content-Disposition` with RFC 5987 `filename*`, so Arabic names decode correctly).
2. **Plan**: create the `.part` file, check free disk space first, store the download and its first segment in SQLite.
3. **Dynamic segmentation**: start with one connection. Each time a connection is free and adding one still speeds things up (up to the 1–32 limit), split the **largest remaining segment** at its midpoint (never below 1 MiB). The running worker's end offset is shrunk atomically, the new worker takes the upper half. Same as IDM's "smart" splitting.
4. **Durability**: data is flushed to disk *before* the segment's progress is committed in SQLite (every 3 s or 32 MB, and when a download stops). After a crash or power cut, at most the last un-committed chunk is fetched again; nothing is ever marked done that isn't on disk. In between, the progress is noted each second without a flush. That note counts only if the computer hasn't restarted since (`platform::boot_id`), because then the system still has the data: a killed Falcon loses about a second.
5. **Resume validation**: on resume, compare stored `ETag` / `Last-Modified` / length (and send `If-Range`). If the file changed on the server, stop and ask (or restart, per setting) instead of producing a corrupt file.
6. **No range support**: fall back to one connection; resume then means restart, and the UI says so.
7. **Retries**: exponential backoff with jitter, read timeouts to detect silent drops, per-error rules (403/410 = link expired, 416 = range problem, 5xx = retry).
8. **Expired links**: the download goes to "Needs new address". The user (or the browser extension in M3) supplies a new URL; it is accepted only if size and validators still match, then the same segments continue (IDM's "Refresh download address").
9. **Finish**: optional checksum (MD5 / SHA-1 / SHA-256), rename `.part` to the final name, add Mark-of-the-Web, optional antivirus scan (M4).

Windows specifics: paths use the `\\?\` long-path form inside the engine and the app manifest is `longPathAware`; reserved names (`CON`, `NUL`…) and invalid characters are sanitized; "disk full" pauses the download in a resumable state instead of failing it.

## Performance rules (added by Omar, 2026-12-25)

- All networking, disk writes and hashing stay in Rust on `tokio`. Dart only displays state.
- Progress goes to Flutter in batches, **at most 5 updates a second**, never per chunk.
- Files are preallocated and each segment writes at its own offset with buffered writes, so there is **no merge step** at the end; finishing is a rename.
  - Windows detail: the full size is reserved up front (so disk-full shows at the start). NTFS can stall when a write lands far past the written part of a file, so M1 benchmarks a sparse file against a background fill and keeps the faster one.
- **Adaptive connections**: a new connection is added only if the last one raised total speed by a measurable amount (about 5% over a few seconds); otherwise Falcon stops adding, up to the user's 1–32 limit.
- Dark mode is the default theme (Omar, 2026-12-25); light is an option in Settings.
- When minimized to the tray, the UI stops rendering and unsubscribes from progress; the engine keeps working.

| Target | How it's measured |
|---|---|
| ≥ 95% of aria2's speed with the same connection count | Same file from the local test server with per-connection speed caps and added latency, Falcon engine vs `aria2c`, on Linux and on the Windows runner |
| < 150 MB RAM idle | Working set of the running app on the Windows runner, idle with 1,000 finished downloads listed |
| < 5% CPU idle | Average over 60 s on the Windows runner, window open and idle |
| Cold start < 2 s | Launch to first frame on the Windows runner |

Real numbers are reported at every milestone in PROGRESS.md and the pre-release notes. Runner numbers come from a shared VM with no GPU, so they're a rough guide rather than your PC's numbers.

## Engine ↔ UI

- Commands are async Rust functions exposed through `flutter_rust_bridge`.
- Progress is one event stream, **batched and throttled** (at most 5 updates/s, only changed rows), so 1,000 listed downloads stay smooth. The list is a virtualized table.
- The engine runs in-process; the app keeps running in the tray so the browser host can always reach it. The host starts the app if it isn't running.

## Networking stack

- HTTP/HTTPS: `reqwest`/`hyper` with `rustls` and the Windows certificate store (so company CAs work).
- FTP: `suppaftp` (with `REST` for resume and segmenting).
- Proxies: HTTP, HTTPS and SOCKS5, plus Windows system proxy settings and PAC (resolved through WinHTTP).
- Auth: Basic in-engine; NTLM and Negotiate/Kerberos through Windows SSPI; saved logins in Windows Credential Manager. Each login and cookie goes only to the site it belongs to (`web.rs`).

## Browser integration (M3)

- Extension sees new downloads (`downloads.onCreated` / `onDeterminingFilename`), hands URL, cookies (`cookies` API, includes HttpOnly), referrer and user agent to the host. The browser's copy is cancelled only when Falcon says it has taken the download.
- Context menus: "Download with Falcon", "Download all links with Falcon".
- Rules by file type, size and site; a modifier key to skip takeover once.
- Media: watches requests for direct media and `.m3u8` / `.mpd` manifests, shows a small in-page button with quality choice. Only **unencrypted** streams; tracks are merged with FFmpeg. No DRM bypass.
- Installer registers the native host for Chrome, Edge and Firefox under HKCU (no admin needed).

## Build, test, ship

- **Rust tests** run on the Linux cloud machine against `testserver`, which simulates drops, slow links, no range support, expired links and changed files. The 5 GB crash test kills the engine process mid-download, resumes, and compares SHA-256 (the server generates content from a seed, so no 5 GB fixture is stored).
- **Windows CI** (GitHub Actions `windows-latest`) builds Rust + Flutter, runs widget and integration tests, the 5,000-row smoothness test, a smaller kill-and-resume test, and builds the installer. It runs only on commits that ask for it (`[win-ci]` in the message) or on release tags, to stay inside the free allowance.
- **Results**: this session can read Actions logs but can't download Actions artifacts, so the runner pushes screenshots and test reports to a `ci-results` branch, and publishes the installer as a GitHub **pre-release** itself.
- **Installer**: Inno Setup, per-user install in `%LOCALAPPDATA%\Programs` (no admin prompt), VC++ runtime DLLs bundled next to the exe, clean uninstall of registry keys, startup entry and native host manifests (user data removal optional).
- **Not code-signed**: signing certificates cost money, so Windows SmartScreen will show "unknown publisher" on first run.

## Updates

- Falcon checks the latest release through GitHub's API. While the repository is private, that needs a **fine-grained GitHub token, read-only, for the Falcon repository only**, pasted in Settings and kept in Windows Credential Manager. It goes to GitHub's API and nowhere else.
- It installs one only with an Ed25519 signature by a key that only the maker has (`docs/RELEASING.md`). The public key is built into Falcon (`release/update-key.pub`); the private key is never in the repository or on GitHub. Older versions are refused.
- **Later, if you want updates for other people**: a separate public "releases only" repository with no source code, so no token is needed.
