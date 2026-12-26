# Progress

Last updated: 2026-12-26

## Done
- Repo access proven from the cloud session: cloned, pushed branch `test/push-check`, and a tiny Actions run passed (ubuntu, run 51852508884).
- Found: this session can read Actions logs but can't download Actions artifacts (blocked host), so CI will push screenshots and reports to a `ci-results` branch.
- Omar picked the name **Falcon**, approved the plan and added performance targets.
- Figma design done on page "falcon" in "My Side Stuff": main window (light, dark, Arabic RTL), new download, download complete, tray menu, Windows notification, settings (connections), scheduler and queues, browser integration. Theme "Cobalt Sky", Readex Pro + Geist Mono, variables "Falcon" (Light/Dark).
- Plan approved: `docs/ARCHITECTURE.md`, `docs/PARITY.md`, name ideas in `README.md` (branch `docs/plan`).

## Waiting on
- M2 halfway: Omar's go-ahead to continue with the second half (he checks his remaining credit at each pause).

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
- Pause at each milestone end (and halfway through big ones) until Omar says continue.
