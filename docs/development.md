# Development

[Back to the README](../README.md)

## Browser preview

The preview needs only Node.js:

```powershell
npm install
npm run dev
```

Open http://localhost:1420. The preview uses sample data and does not store secrets. It plays the launch effect when the page loads. To play it again, run `dispatchEvent(new Event("leeway:launch"))` in the browser console.

## Desktop app

The desktop app also needs the MSVC Rust toolchain and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for Windows:

```powershell
npm run tauri dev
```

Demo mode is on at first launch. To see your own numbers, [connect Claude Code](claude-code.md) or supply a [usage cache](usage-data.md#usage-cache).

## Layout

```text
index.html                       one page, used by the app and the preview
src/                             the UI (Vite, no framework)
src/preview.ts                   sample data for the browser preview
src-tauri/src/models.rs          shared types
src-tauri/src/state.rs           config, accounts, and snapshots
src-tauri/src/providers/         one module per service, the Codex log reader, and demo fixtures
src-tauri/src/notices.rs         reset and boost rules, no network
src-tauri/src/announcements.rs   tracker requests
src-tauri/src/assemble.rs        ordering and the "most room" pick
src-tauri/capabilities/          IPC allow-list, no filesystem or shell
scripts/claude-statusline.ps1    saves Claude Code limits for Leeway
.github/workflows/ci.yml         Windows CI
docs/logo.svg                    the logo
docs/demo.gif                    the demo in the README
docs/screenshots/                screenshots and how to retake them
docs/*.md                        the guides
```

## Add a service

1. In `src-tauri/src/models.rs`, add a `ServiceId` variant, its names and open URL, and an entry in `ServiceId::ALL`.
2. Add `src-tauri/src/providers/<name>.rs` implementing `UsageProvider`, and register it in `Registry::builtin`. Discovery must not read token files. A tool that can only be noticed needs just a `FolderProvider` in `providers/detect.rs`.
3. In `src-tauri/src/notices.rs`, add its tracker key and name.
4. In the UI, add the id to `src/types.ts`, the names, URL, and order to `src/urls.ts`, and a mark to `src/logos.ts`.
5. Add a demo account to `providers/fixtures.rs` and the same numbers to `src/preview.ts`.

`UsageProvider::read_cached` is the refresh path. Keep network calls out of it.

## Build

```powershell
npm run tauri build
```

This produces the installer. `src-tauri/Cargo.lock` is committed, since Leeway is an application.

To run the tests:

```powershell
cd src-tauri
cargo test
```

They cover reset labels, launches and card state, demo account order, cache parsing, tracker parsing, and where the card opens. CI runs the frontend build, the tests, and a debug build on Windows. It also builds the installer and keeps it as the `leeway-windows-installer` artifact.
