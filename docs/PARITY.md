# Feature parity with Internet Download Manager (approved 2026-12-25)

Status key: **Full** = intended to match IDM. **Partial** = works with the limit stated. **Gap** = not planned, with the reason.
Every row will be updated to Done / Tested by hand / Not tested as milestones land.

M1 done: HTTP/HTTPS/FTP, segmentation, resume, fallback, retries, expired links, checksums, long paths, Arabic names and disk-full handling pass on Linux and Windows CI (disk-full is tested on Linux only). Not yet tested by hand on a real PC.

## M1 — Engine (with a minimal test UI)

| Feature | Plan | Limits |
|---|---|---|
| HTTP / HTTPS downloads | Full | HTTP/1.1 and HTTP/2 |
| FTP downloads, resume, multi-connection | Full | Plain FTP in M1; explicit FTPS moves to M4 with proxies and logins. SFTP not planned (IDM doesn't do it either) |
| Dynamic segmentation, 1–32 connections | Full | Minimum segment 1 MiB; servers that cap connections per IP are respected automatically |
| Pause / resume across crashes, power loss, network drops | Full | Validated with ETag / Last-Modified / length |
| Single-connection fallback without range support | Full | Such downloads restart from zero on resume (same as IDM) |
| Retries with backoff | Full | Configurable count and delay |
| Refresh expired download address | Full | M1: paste new URL by hand; M3: browser supplies it |
| Checksum check (MD5, SHA-1, SHA-256) | Full | IDM has no built-in checksum, so this is extra |
| Long paths, Arabic / Unicode filenames | Full | Filenames from `Content-Disposition`, `filename*`, or the URL |
| Disk-full handling | Full | Pauses as "Disk full", resumes when space returns |
| Duplicate file handling (rename / overwrite / ask) | Full | |

| Performance targets (vs aria2, RAM, CPU, cold start) | Measured | Numbers reported each milestone; see ARCHITECTURE.md |

## M2 — App

M2 built: everything below; the rows marked Partial say what differs. Tested by the Windows CI run of the v0.2.0-m2 pre-release, not by hand on a real PC.

| Feature | Plan | Limits |
|---|---|---|
| Download list, search, sortable columns | Full | Virtualized, tested with 1,000 rows |
| Live per-segment progress map | Full | |
| "Download file info" and "Download complete" dialogs | Partial | M2: the New download dialog shows the file info; "complete" is a Windows notification with Open / Open folder instead of a dialog |
| Auto categories with their own folders | Full | Default set: Compressed, Documents, Music, Programs, Video, General |
| Multiple queues, concurrency limits, drag to reorder | Full | |
| Speed limiter (global and per download) | Full | |
| MB-per-hour quota | Full | |
| Batch URLs with wildcards (`file[01-50].zip`) | Full | |
| Import / export (text list, own JSON format, `.ef2`) | Full | M2: `.ef2` import and export added; cookies are never exported |
| Clipboard monitoring | Full | |
| Drag and drop links onto the window / a drop target | Partial | M2: links, `.url` files and link lists dropped on the main window; no separate floating drop box |
| System tray, taskbar progress, Windows notifications | Full | |
| Start with Windows | Full | |
| Command-line interface (add URL, folder, name, silent) | Full | `falcon.exe <url> [--dir D] [--name N] [--silent]`; a running Falcon receives them |
| Dark / light themes, customizable toolbar and columns | Full | Dark is the default |
| English + Arabic with full RTL | Full | Other languages not planned |
| Sounds on events | Partial | M2: one optional Windows sound when a download finishes |

## M3 — Browser

| Feature | Plan | Limits |
|---|---|---|
| Take over browser downloads with cookies, referrer, user agent | Partial | Downloads that came from a form POST can't be replayed (the browser API doesn't expose the body), so those stay in the browser |
| Right-click "Download with…" / "Download all links" | Full | |
| Rules by file type, size, site; skip key | Full | |
| Video button for direct media | Full | |
| Unencrypted HLS / DASH with quality choice, FFmpeg merging | Partial | Encrypted streams of any kind are skipped. No DRM bypass |
| YouTube and similar sites | Gap | They use protected or obfuscated streams; supporting them means reverse engineering each site and likely breaks their terms |
| Chrome, Edge, Firefox | Partial | Not on the browser stores without your OK (publishing). Chrome/Edge: loaded unpacked in developer mode. Firefox release builds only keep unsigned add-ons until restart, so Firefox needs Mozilla signing (free, but an upload to Mozilla) |
| Opera, Brave, Vivaldi | Partial | Likely work with the Chromium build; not tested |

## M4 — Advanced

| Feature | Plan | Limits |
|---|---|---|
| Scheduler: start/stop times, repeats | Full | |
| Periodic synchronization (re-check files for changes) | Full | |
| When done: quit, sleep, hibernate, shut down | Full | Dial-up "hang up" is obsolete, not planned |
| Site grabber: filters, depth, offline copy, scheduled projects, robots.txt | Partial | Pages that build their links with JavaScript aren't crawled (no browser engine in the grabber) |
| HTTP / HTTPS / SOCKS5 proxies, Windows system proxy, PAC | Full | SOCKS4 not planned |
| Basic, NTLM, Negotiate / Kerberos auth | Full | Kerberos can only be tested for real on a domain-joined PC, so CI tests it against a mock |
| Site logins saved in Windows Credential Manager | Full | |
| ZIP preview, download chosen files only | Full | Needs range support on the server; ZIP64 included; other archive types not planned |
| Scan on completion (Defender or custom antivirus) | Full | |
| Auto-update | Partial | Private-repo method needs a read-only token you paste once (see ARCHITECTURE.md) |
| Clean uninstall | Full | |

## Things I won't be able to prove myself

- "Installs on a clean Windows machine": CI runners already have developer tools. I'll check the exe only depends on system DLLs plus the bundled ones, but the final proof is your hand test on another PC or a fresh VM.
- Real browsers on CI: the extension's logic is tested in CI, but the full browser → app handoff needs your hand test.
- Kerberos, corporate proxies, PAC files: tested against local mocks only.
- The 5 GB kill test runs on Linux; on the Windows runner a smaller (1 GB) version runs to save minutes and disk.
- Smoothness numbers come from a CI runner with no GPU, so they're a floor, not your real experience.
