# Progress

Last updated: 2026-12-25

## Done
- Repo access proven from the cloud session: cloned, pushed branch `test/push-check`, and a tiny Actions run passed (ubuntu, run 51852508884).
- Found: this session can read Actions logs but can't download Actions artifacts (blocked host), so CI will push screenshots and reports to a `ci-results` branch.
- Omar picked the name **Falcon**, approved the plan and added performance targets.
- Figma design done on page "falcon" in "My Side Stuff": main window (light, dark, Arabic RTL), new download, download complete, tray menu, Windows notification, settings (connections), scheduler and queues, browser integration. Theme "Cobalt Sky", Readex Pro + Geist Mono, variables "Falcon" (Light/Dark).
- Plan approved: `docs/ARCHITECTURE.md`, `docs/PARITY.md`, name ideas in `README.md` (branch `docs/plan`).

## Waiting on
- Omar's OK on the Figma design: file "My Side Stuff", page "falcon" (2026-12-25).

## Next
1. M1 engine on branch `m1-engine` with a PR, pre-release installer.

## Notes for whoever picks this up
- Work only in this repo; Rust tests on Linux, Windows builds on Actions only for commits with `[win-ci]` or release tags.
- Pause at each milestone end (and halfway through big ones) until Omar says continue.
