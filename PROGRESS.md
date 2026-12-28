# Progress

Last updated: 2026-12-28

## Done
- Repo access proven from the cloud session: cloned, pushed branch `test/push-check`, and a tiny Actions run passed (ubuntu, run 51852508884).
- Found: this session can read Actions logs but can't download Actions artifacts (blocked host), so CI will push screenshots and reports to a `ci-results` branch.
- Omar picked the name **Falcon**, approved the plan and added performance targets.
- Figma design done on page "falcon" in "My Side Stuff": main window (light, dark, Arabic RTL), new download, download complete, tray menu, Windows notification, settings (connections), scheduler and queues, browser integration. Theme "Cobalt Sky", Readex Pro + Geist Mono, variables "Falcon" (Light/Dark).
- Plan approved: `docs/ARCHITECTURE.md`, `docs/PARITY.md`, name ideas in `README.md` (branch `docs/plan`).

## Where it stands (2026-12-26, 06:40 UTC)
- M1 to M4 built and tested. Pre-releases: v0.1.0-m1 and v0.4.0-m4 are GitHub pre-releases; v0.2.0-m2 and
  v0.3.0-m3 are on the `prereleases` branch, because GitHub refused the Actions token when creating those releases
  (HTTP 403, cause unknown; the M4 one went through). PRs #1 to #4 are open, each into the previous milestone.
- M4 run 51903344262: 79 engine tests, 25 screen tests, 4 app tests with the real engine, install test (quiet
  update, saved-login cleanup) all passed. Extension browser test 8 of 8 (runs 51910742326, 51911506258).

## 0.4.1 (2026-12-26, after Omar's first test on a real PC)
- Browser downloads while Falcon is in the tray open a small popup window with only the dialog
  (lib/src/ui/popup.dart, Desktop.present; native sizing in app/rust/src/winutil.rs). The host calls
  AllowSetForegroundWindow so the popup can come to the front.
- Tray Quit hung on awaiting Rust stream cancels; quit() no longer awaits them, times the engine
  shutdown and exits. `falcon.exe --quit` runs the same code (used by the install test).
- Tray menu theme via uxtheme SetPreferredAppMode; tested by a screen capture in the integration test.
- Repo renamed to Falcon (updater default repo changed); stray root Flutter project removed.
- Flood after a restart (thousands of New download windows): root cause not reproduced. Guards against
  both likely causes (history downloads reported as new at browser start; a page restarting its
  download): extension isFreshDownload/makeGate, no removeFile, host start lock, Falcon one window at a
  time with a capped waiting list. Extension 0.4.1 must be reloaded on the extensions page.
- Published: GitHub pre-release v0.4.1 from Windows run 51949195931 (all tests passed).

## 0.4.2 (2026-12-28, branch `hardening/0.4.2` into `m4-advanced`)
- Full audit after the freeze on a real PC. All findings with cause, fix, test and proof: `docs/AUDIT.md`.
- New parts: `engine/slots.rs` (the only place that starts downloads), `web.rs` (which header may go to which
  site), `vault.rs` (DPAPI), `startup.rs` (safe start), `falcon-ipc` split into transport / pending / win,
  `extension/src/link.js` (one helper with a time limit), `app/rust/src/shell.rs` (no `explorer.exe`).
- Saved list: schema 5 (column `secret`, encrypted). `EngineConfig::hold` keeps downloads waiting until the app
  has set the limits and the proxy (`settings_applied`).
- Environment overrides work only in test builds: Rust feature `test-overrides`, Dart `FALCON_TEST_BUILD`.
- CI: `[win-ci]`, `[ext-ci]`, `[win-ci stress]` (floods, hung Falcon, idle, speed; old versions and this one),
  `[ext-ci history]`, `[win-ci soak]` (1 hour). `cargo deny` runs with `[ext-ci]`.
- **Open:** the last Windows run of all tests. GitHub refused the jobs for `690d75d` (account payments or spending limit). Once that is
  solved: a commit with `[win-ci] [ext-ci] [win-ci stress] [win-ci soak]`. See "Not confirmed on Windows yet" in `docs/AUDIT.md`.
- Not released. Before the first signed update Omar has to make the key: `docs/RELEASING.md`.

## Waiting on
- Omar: merging PRs #1 to #4 in order, and the hand tests. Omar asked on 2026-12-26 to run M2 → M3 → M4 without pausing and to leave merging the PRs to him.
- Publishing the extension in the Chrome Web Store, Edge Add-ons or Mozilla's add-on site needs his OK
  (accounts, and $5 once for Chrome). Until then it's loaded from Falcon's `extension` folder.

## M1 status (branch `m1-engine`)
First half done:
- Rust workspace `engine/`: `falcon-core` (engine), `falcon-testserver` (fault-injecting server), `falcon-cli` (driver).
- HTTP/HTTPS with dynamic segmentation (split the largest remaining part when a connection frees up), 1–32 connections, adaptive mode.
- Crash-safe resume: data is fsynced before progress is saved in SQLite (WAL); checkpoint every 1 s or 16 MB.
- ETag / Last-Modified / size validation, `If-Range`; single-connection fallback without ranges; unknown-length streams.
- Retries with backoff and jitter; expired links go to "needs new address" and continue with the same parts after a refresh.
- Checksums (MD5, SHA-1, SHA-256); Arabic / RFC 5987 filenames; Windows-safe names; `\\?\` long paths; disk-full pauses.
- Tests: 7 unit + 12 engine integration + kill-and-resume (5 GB passed: killed at 2.0 GB, resumed, SHA-256 matched).
- Benchmarks in docs/BENCHMARKS.md: 103% of aria2 with the same connections.

Second half done:
- FTP (plain) with SIZE/MDTM/REST and segments; local test FTP server; 3 FTP tests. Explicit FTPS moved to M4.
- Minimal Flutter Windows test screen (`app/`) over flutter_rust_bridge 2.13 (`app/rust` = `falcon_bridge`), Riverpod, dark theme.
- `.github/workflows/windows.yml`: runs for `[win-ci]` commits, `v*` tags or by hand. Rust tests, 1 GB kill test, widget test,
  release build, integration test with screenshots, startup/RAM/CPU, installer, silent install + run without dev tools + uninstall.
  Results go to the `ci-results` branch (`latest/` and `runs/<id>/`), because this cloud session can't download Actions artifacts.
- Inno Setup installer (`installer/falcon.iss`), per-user, no admin.
- First Windows run (51859734136): everything passed. Numbers in docs/BENCHMARKS.md.
- Release run (51863496720): everything passed again and published the pre-release, but under the tag `vX`
  (the tag pattern matched a placeholder in the commit message; fixed for next time). Renaming it from CI was refused
  (HTTP 403 for the workflow token), so the M1 installer is on the `vX` pre-release. PR #1 (m1-engine → main) is open.

## M2 status (branch `m2-app`, from `m1-engine`)
Omar said "Start M2" on 2026-12-26. First half done:
- Engine: SQLite schema v2 (categories, queues, order, per-download limit), automatic categories by type,
  queues with their own "at the same time" limit, start/stop and drag order, an overall limit, per-download speed
  limit, hourly quota (waits for the next hour), batch patterns (`[001-120]`, `[a-z]`, several ranges, `*` wildcard),
  import/export (plain list, Falcon JSON, `.ef2`), link finder, adding without probing (batch/import learn the file on start),
  faster adaptive ramp (94–99% of aria2 on capped servers). 40 engine tests pass on Linux.
- Bridge (`app/rust/src/api/falcon.rs`): queues, categories, limits, quota, batch, lists, settings (stored in the
  SQLite meta table as `app.settings`), free disk space.
- App: the main window from the Figma design (sidebar with counts, customizable toolbar, sortable/searchable list
  with live progress, right-click menus, multi-select, details panel with segment map and per-connection speed,
  status bar), new download dialog (probe, category + folder, connections, checksum, remember per site),
  batch dialog (pattern or pasted links), queue dialog, settings (general, connections, speed and quota,
  categories, toolbar and columns), dark default + light + Windows setting, English strings in ARB files
  (`app/lib/src/l10n`), bundled Readex Pro and Geist Mono (OFL).
- Tests: 9 widget tests (fake engine) incl. 1,000 rows; integration test with the real engine on Windows;
  profile-mode frame timings with 1,000 downloads (`integration_test/perf_test.dart`, `test_driver/perf_driver.dart`);
  RAM/CPU with 1,000 downloads (`bench/windows_perf.ps1 -Cli`, `falcon-cli seed 1000`).

First Windows run (51871466998): all passed except two checks in the app test that matched the sidebar's
"Completed"/"Downloading" text (fixed: look inside the list). 142 MB / 0.08% CPU with 1,000 downloads; frames
average 1.9 ms build, 99th percentile 22 ms, 70 of 2,595 frames over budget while scrolling (CI VM, no GPU).

Second half done (2026-12-26): Omar asked to skip the pauses and run M2 → M3 → M4 straight through.
- Rust: stop events stream (notifications, tray), clipboard watcher (`app/rust/src/clipboard.rs`, Windows API,
  checks the change counter twice a second). Cross-checked with `cargo check --target x86_64-pc-windows-gnu`
  (mingw installed in the cloud VM).
- Windows runner: single instance (named mutex; a second start writes its arguments to
  `%LOCALAPPDATA%\Falcon\inbox` and brings the window forward), `--minimized` starts in the tray.
- `lib/src/desktop/desktop.dart`: tray (window_manager 0.5 + tray_manager 0.5; closing hides to the tray and stops
  all UI updates), taskbar progress (own light subscription), notifications (local_notifier; the installer's
  Start-menu shortcut carries AppUserModelID "Falcon"), sound, start with Windows (launch_at_startup 0.5),
  clipboard links (dialog when the window is in front, notification otherwise), command-line addresses.
- Drag and drop (super_drag_and_drop): links, `.url` files, link lists.
- Arabic translation (`app_ar.arb`) with right-to-left layout; language switch in Settings → General.
- Installer: removes the Run key value and stops a running Falcon on uninstall.
- Release: `[release v0.2.0-m2]`; the workflow also tries to rename the M1 pre-release vX → v0.1.0-m1.
- Release run 51877016448: everything passed except the batch check in the app test (six downloads with the same
  address path got the same file name before either existed; fixed in the engine: names are now kept free across
  waiting downloads) and the tray measurement (the script started Falcon again before the previous one had fully
  closed; it now waits). The M1 pre-release was renamed to v0.1.0-m1 in that run.
- Found while building M4: the real app never started its Windows side (tray, notifications, taskbar progress,
  clipboard watcher, addresses from a second start); only the tests did. `main()` now starts it, and the install
  test checks that an address given to a second `falcon.exe` reaches the running one. Rerun 51881306516 was
  cancelled so this went into the M2 pre-release.

## M3 status (branch `m3-browser`, from `m2-app`)
- Engine: `falcon-ipc` (named pipe `\\.\pipe\falcon-ipc-<user>`, local clients only; Chrome's 4-byte native
  messages), `falcon-host` (native messaging host: answers ping/config itself, starts `falcon.exe --minimized` when
  there's work), streaming video (`media.rs`, `engine/media_run.rs`): HLS master/media playlists and DASH
  (SegmentTemplate with number or timeline, SegmentList, BaseURL), quality choice, parallel segments written in
  order with resume, FFmpeg join without re-encoding (`-c copy`), a single TS stream saved as .ts without FFmpeg.
  Encrypted (AES-128, SAMPLE-AES, ContentProtection) and live streams are refused. SQLite schema v3.
- Extension (`extension/`, MV3, one source for Chromium and Firefox, `node build.mjs`): takeover with cookies,
  referrer and user agent (Chrome: decided at the file-naming step, with a fallback for downloads that skip it),
  rules (types, minimum size, skip/always sites, Alt+click, private windows left alone), context menus,
  "Download all links", video button (shadow DOM) and a popup with videos seen on the page. Fixed Chrome id
  `leejehnkfakjpcfhdhlapdooegecfcaf` (manifest key), Firefox id `falcon@omarameer96.github.io`.
- Installer: registers `dev.falcon.host` for Chrome, Edge, Chromium, Brave and Firefox (HKCU), copies the extension.
- App: browser bridge (download dialog with the browser's cookies, "ask for each download" switch, links dialog,
  video quality dialog), Settings → Browser (rules, connection status, FFmpeg location, open extension folder).
- Tests: 5 media engine tests (incl. a real FFmpeg join), 3 IPC, 2 host, 4 extension rule tests, 7 widget tests,
  Windows integration test through the real host (cookie- and referrer-protected file, HLS stream), and a
  Playwright test in real Chromium on Linux (`extension.yml`): 8 of 8 pass (run 51884067887).

## M4 status (branch `m4-advanced`, from `m3-browser`)
- Engine: scheduler (`schedule.rs`, `engine/scheduler.rs`; schema v4 `schedules`), start/stop/sync per queue,
  "finished" events for the when-done action; proxies (`net.rs`: none / Windows via WinHTTP incl. PAC and
  auto-detect / manual HTTP, HTTPS, SOCKS5 with bypass); saved logins in Credential Manager (`creds.rs`, names
  `Falcon/<host>`, Falcon's own secrets start with `~`); Basic login from saved logins; NTLM/Negotiate through
  WinHTTP (`winhttp.rs`) with the Windows account or a saved login; ZIP preview (`zip_remote.rs`,
  `engine/zip_preview.rs`); virus scan on completion (`scan.rs`: Defender MpCmdRun or a custom program);
  site grabber (`grabber.rs`, `engine/grabber_run.rs`: robots.txt, depth, types, exclude, same-site, page limit,
  offline copy with local links, repeating projects, table `grabber_projects`); updates (`update.rs`: GitHub
  releases API, token for the private repo, SHA-256 from GitHub's digest or SHA256SUMS.txt, quiet install with
  `/UPDATE=1` which restarts Falcon).
- `falcon-host --uninstall-cleanup` removes every `Falcon/...` credential; the uninstaller runs it when you choose
  to remove your data.
- App: bridge `app/rust/src/api/advanced.rs` (settings objects travel as JSON), `power.rs` (sleep, hibernate,
  shutdown; `FALCON_POWER_DRY_RUN` writes the action to a file instead), Dart `AdvancedApi`/`RustAdvanced`,
  scheduler dialog with when-done countdown, Settings → Network / Safety / Updates, grabber dialog, ZIP preview,
  desktop notifications for schedules and grabber runs, daily update check. Version comes from CI
  (`--dart-define=FALCON_VERSION`).
- Found and fixed (also in M2/M3): the real app never started its Windows side (tray, notifications, clipboard,
  second-start addresses, and in M3 the browser bridge). `main()` starts it now.
- Tests on Linux: 80+ engine tests (scheduler, proxy, logins, Windows sign-in error path, ZIP, scan with a
  stand-in scanner, grabber against a local site, updates against a stand-in GitHub API), 24 widget tests.
  On Windows CI: the same Rust tests with real Defender and a real SSPI server, plus an integration test for the
  scheduler, Credential Manager, the power action (dry run), grabber, ZIP preview and updates, and an install test
  for the quiet update and the uninstall cleanup.
- Release: a `[release v0.4.0-m4]` commit on `m4-advanced` builds and tests on Windows; then `release/publish.json`
  names that run, and `publish.yml` makes the pre-release (or, while GitHub refuses the job token, puts the files on
  the `prereleases` branch). Found on Linux before this run: the app bridge called the engine outside its runtime
  (crash when starting the grabber), and stopping the browser listener hung the app test.

Earlier: M1 (the engine) after Omar's go-ahead. Regenerate bindings with `flutter_rust_bridge_codegen generate` (in `app/`) after changing `app/rust/src/api`.

## How to run
```
cd engine
cargo test                                   # unit + engine tests
FALCON_SMALL_FS=/mnt/small cargo test        # also the disk-full test (needs a ~16 MB tmpfs)
FALCON_KILL_SIZE=5368709120 FALCON_KILL_RATE=40000000 cargo test --release -p falcon-cli --test kill_resume -- --nocapture
../bench/compare_aria2.sh 536870912 8 10000000 20 3
```

## Notes for whoever picks this up
- Work only in this repo; Rust tests on Linux, Windows builds on Actions only for commits with `[win-ci]` or release tags.
- Milestones run straight through (Omar, 2026-12-26). Each gets a branch, a PR to the previous milestone's
  branch, and a pre-release made by a `[release vX.Y.Z-mN]` commit. Omar merges the PRs.
- Extension tests: `cd extension && npm ci && node build.mjs && node --test test/rules.test.mjs`; the browser test
  runs on GitHub's Linux runner (Playwright can't fetch its browser from this cloud machine).
