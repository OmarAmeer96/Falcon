# Falcon

Falcon is a Windows 10/11 download manager with its own name, icon and design, built with a Rust engine and a Flutter Windows UI. "IDM-Plus" is only the repo name.

- Plan: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- Feature parity: [docs/PARITY.md](docs/PARITY.md)
- Where the work stands: [PROGRESS.md](PROGRESS.md)

## Status
M1 (engine), M2 (app), M3 (browser) and M4 (advanced) are built: see PROGRESS.md, docs/PARITY.md and the
pre-releases.

## Updates while the repo is private
Falcon reads new versions from this repository's releases. Until it's public, paste a fine-grained GitHub token
with read-only "Contents" access to IDM-Plus in Settings → Updates (kept in Windows Credential Manager).

## Browser extension
`extension/` holds one MV3 source for Chrome, Edge and Firefox. `cd extension && node build.mjs` writes
`build/chromium` and `build/firefox`; the installer copies both into Falcon's `extension` folder and registers the
native messaging host `dev.falcon.host`. Load it unpacked from there (see the M3 release notes).

## Build
- Engine: `cd engine && cargo test`
- App (Windows): `cd app && flutter build windows --release`
- Installer: `iscc installer/falcon.iss`
- Windows CI: put `[win-ci]` in a commit message, push a `v*` tag, or run the workflow by hand.

## Stack

Flutter for Windows + Riverpod · Rust engine via flutter_rust_bridge · SQLite · Manifest V3 extension + native messaging host · Inno Setup installer · GitHub Actions.
