# Progress

Last updated: 2026-12-25

## Done
- Repo access proven from the cloud session: cloned, pushed branch `test/push-check`, and a tiny Actions run passed (ubuntu, run 51852508884).
- Found: this session can read Actions logs but can't download Actions artifacts (blocked host), so CI will push screenshots and reports to a `ci-results` branch.
- Omar picked the name **Falcon**, approved the plan and added performance targets.
- Figma design done on page "falcon" in "My Side Stuff": main window (light, dark, Arabic RTL), new download, download complete, tray menu, Windows notification, settings (connections), scheduler and queues, browser integration. Theme "Cobalt Sky", Readex Pro + Geist Mono, variables "Falcon" (Light/Dark).
- Plan approved: `docs/ARCHITECTURE.md`, `docs/PARITY.md`, name ideas in `README.md` (branch `docs/plan`).

## Waiting on
- Omar's go-ahead after the M1 halfway pause (credit check), 2026-12-25.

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

Second half (next):
1. FTP (plain + explicit FTPS) with resume and segments; local FTP test server.
2. Minimal Flutter Windows test UI via flutter_rust_bridge (Flutter SDK is downloaded at /home/user/sdk on the cloud VM; it doesn't persist).
3. GitHub Actions Windows workflow (`[win-ci]` commits / tags): build, Rust tests on Windows, UI test, 1 GB kill test, screenshots pushed to `ci-results`.
4. Inno Setup installer, pre-release, RAM/CPU/cold-start numbers.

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
