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

## M3 — Browser (built in v0.3.0-m3)

| Feature | Status | Limits |
|---|---|---|
| Take over browser downloads with cookies, referrer, user agent | Partial | Done for Chrome/Edge (decided before anything is saved) and Firefox. Downloads from a form POST can't be replayed (the browser API doesn't give the form body), private-window downloads stay in the browser on purpose (their cookies stay private). If Falcon isn't installed, the browser keeps the download |
| Falcon not running when a download starts | Full | The native host starts Falcon in the tray and hands the file over |
| Right-click "Download with Falcon" / "Download all links" | Full | "All links" lists the page's (or the selection's) links; files are pre-ticked, pages aren't; filter by text and type |
| Rules by file type, size, site; skip key | Full | Types and the minimum size in Settings → Browser; sites to skip and sites to always take; Alt+click leaves a download to the browser |
| "Ask for each download" or start right away | Full | |
| Video button for direct media | Full | Button over playing videos (≥200×120) plus a list in the extension menu; plain video files go through the normal dialog |
| Unencrypted HLS / DASH with quality choice | Full | Master playlists and DASH (SegmentTemplate with number or timeline, SegmentList, BaseURL), byte ranges, fMP4 and MPEG-TS, several segments at once, appended in order as they arrive (no merge pass), resumes after a stop |
| FFmpeg merging | Partial | Joins separate picture and sound with FFmpeg (stream copy, no re-encoding), but FFmpeg isn't bundled: you choose ffmpeg.exe in Settings → Browser or put it next to falcon.exe. Without it, single-track HLS is saved as .ts, and separate tracks wait for FFmpeg |
| Encrypted / DRM streams | Not supported by design | AES-128 HLS and DASH ContentProtection are refused with a clear message. No DRM bypass |
| Live streams | Gap | Refused for now (no end to the playlist) |
| YouTube and similar sites | Gap | They use protected or obfuscated streams; supporting them means reverse engineering each site and likely breaks their terms |
| Chrome, Edge, Firefox | Partial | Not on the browser stores without your OK (publishing). Chrome/Edge: Load unpacked in developer mode (folder installed with Falcon). Firefox keeps an unsigned add-on only until it closes, so permanent use needs Mozilla signing (free, but an upload to Mozilla) |
| Opera, Brave, Vivaldi | Partial | Brave's host key is registered; the Chromium build should work in all three; not tested |

## M4 — Advanced (built in v0.4.0-m4)

| Feature | Status | Limits |
|---|---|---|
| Scheduler: start/stop times, days of the week or once, per queue | Full | Checked every 15 seconds; a start or stop more than 10 minutes late (computer was off) is skipped rather than run hours late |
| Periodic synchronization (re-check finished files for changes) | Full | Every 30 min to daily; compares size, ETag and Last-Modified, downloads changed files again and replaces the old file when the new one is complete |
| When done: close Falcon, sleep, hibernate, shut down | Full | 30-second countdown you can cancel. Hibernate needs hibernation turned on in Windows. CI checks the action with a dry run (it can't shut the runner down). Dial-up "hang up" not planned |
| Site grabber: filters, depth, same-site, offline copy, repeating projects, robots.txt | Partial | Follows links in HTML (href, src, srcset, poster), keeps file types you list, skips patterns, stops at a page limit, waits between pages and obeys robots.txt (Allow/Disallow, wildcards, Crawl-delay). Offline copy saves pages laid out like the site with links pointing at the local copies. Pages that build their links with JavaScript aren't followed (no browser engine), and CSS-referenced files are only kept if their type is listed |
| HTTP / HTTPS / SOCKS5 proxies | Full | Per-scheme proxies, user:password in the address, bypass list, local addresses always direct. SOCKS4 not planned |
| Windows system proxy and setup scripts (PAC / automatic detection) | Partial | Read through WinHTTP, the same way Windows apps do. Tested on CI only on a runner without a proxy; corporate PAC files need your hand test |
| Basic login | Full | Answers the server's challenge with the saved login for that site (0.4.2: subdomains only when it is saved as `*.example.com`) |
| NTLM, Negotiate / Kerberos | Partial | Only to servers on your own network or domain (0.4.2). Through WinHTTP with your Windows account, or the saved login for that site. CI tests Negotiate against a real Windows (SSPI) server on the runner, which uses NTLM there; Kerberos needs a domain-joined PC |
| Site logins in Windows Credential Manager | Full | Settings → Network. CI saves, lists and removes a real entry |
| ZIP preview, download chosen files only | Full | Reads only the ZIP's directory (needs range support), ZIP64 included, stored and deflate entries, checks each file's CRC. Protected entries are shown but can't be picked; other archive types not planned |
| Scan when a download finishes | Full | Microsoft Defender (`MpCmdRun -ScanType 3`) or any program you choose (`{file}` in its arguments). A file the scanner flags is marked as failed; what happens to the file is up to the scanner |
| Auto-update | Partial | Daily check (can be turned off) and "Check now" in Settings → Updates. While the repo is private it needs a read-only GitHub token you paste once, kept in Credential Manager. 0.4.2: Falcon installs only what is signed with the maker's key (see RELEASING.md); without a key it opens the download page |
| Clean uninstall | Full | Removes the program, shortcuts, the Run entry and the browser host registrations. If you choose to remove your data it also deletes the download list, settings, saved logins and the update token (CI checks the logins part) |
| FTPS (FTP over TLS) | Gap | Planned for M4 but not built; plain FTP works |

## Things I won't be able to prove myself

- "Installs on a clean Windows machine": CI runners already have developer tools. I'll check the exe only depends on system DLLs plus the bundled ones, but the final proof is your hand test on another PC or a fresh VM.
- Real browsers on CI: the extension runs in real Chromium on Linux CI with the real native host and a stand-in app, and the Windows CI drives the real host → named pipe → app hand-off, but Chrome-on-Windows → Falcon end to end, Edge and Firefox need your hand test.
- Kerberos, corporate proxies, PAC files: tested against local mocks only.
- The 5 GB kill test runs on Linux; on the Windows runner a smaller (1 GB) version runs to save minutes and disk.
- Smoothness numbers come from a CI runner with no GPU, so they're a floor, not your real experience.
