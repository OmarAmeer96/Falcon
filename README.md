# IDM-Plus (repo name only)

A Windows 10/11 download manager with its own name, icon and design, built with a Rust engine and a Flutter Windows UI. The app name is not chosen yet.

- Plan: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- Feature parity: [docs/PARITY.md](docs/PARITY.md)
- Where the work stands: [PROGRESS.md](PROGRESS.md)

## Name ideas (waiting for a pick)

1. **Burq** (برق, "lightning"): short, works in both languages; icon is a bolt that turns into a down arrow.
2. **Tayyar** (تيّار, "current/stream"): calm and technical; icon is three flowing lines that merge into one.
3. **Shaheen** (شاهين, "falcon"): speed with character; icon is a diving falcon shaped like an arrow.

## Stack

Flutter for Windows + Riverpod · Rust engine via flutter_rust_bridge · SQLite · Manifest V3 extension + native messaging host · Inno Setup installer · GitHub Actions.
