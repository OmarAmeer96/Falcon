# Falcon

Falcon is a Windows 10/11 download manager with its own name, icon and design, built with a Rust engine and a Flutter Windows UI. "IDM-Plus" is only the repo name.

- Plan: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- Feature parity: [docs/PARITY.md](docs/PARITY.md)
- Where the work stands: [PROGRESS.md](PROGRESS.md)

## Status
M1 (engine + test screen) is done: see PROGRESS.md and the `v0.1.0-m1` pre-release.

## Build
- Engine: `cd engine && cargo test`
- App (Windows): `cd app && flutter build windows --release`
- Installer: `iscc installer/falcon.iss`
- Windows CI: put `[win-ci]` in a commit message, push a `v*` tag, or run the workflow by hand.

## Stack

Flutter for Windows + Riverpod · Rust engine via flutter_rust_bridge · SQLite · Manifest V3 extension + native messaging host · Inno Setup installer · GitHub Actions.
