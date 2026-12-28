# Leeway

The room you still have before a limit.

Leeway is a small Windows control for coding CLIs: Claude Code, Codex, Antigravity, and Grok. It rests in the work area until you need it, then shows the tightest window for each account and the one with the most room left. A 5-hour window at 28% matters more than a weekly window at 61%. A web account you already saved still shows, under its chat name.

## The control

Idle, Leeway is a 22px glassy soft square. It is translucent, and you can drag it anywhere in the work area. It does not reserve desktop space and it does not sit across the top of the screen.

Rest on it and, after a short delay, a compact glass card opens. The card stays open while the pointer is over the control or the card. Click toggles it. One **Escape** closes it. Dragging past a few pixels moves the control and does not open the card. The card grows away from the screen edge, with a short fade, and the control stays where it is. Click **Leeway** to close it. The card shows the logo, the remaining percent, the reset, and a short offer line such as “Free reset · Weekly ×2”.

```text
Claude Code · Work · 28% · 1h 12m · Free reset · Weekly ×2
Grok · Build · 45% · 55m
Codex · Dev · 70% · 6h 10m
Antigravity · Local · 71% · 3h 04m · Reset announced
```

Under 30% is drawn in a warm gray, under 50% in a cooler gray. The rest stays neutral. Reset labels: `55m`, `1h 12m`, `3h 04m`, `3d 4h`.

## The card

Each account has **Open** or **Switch**. Switch appears only after you have opened another account on that same service. A preference that points at an account you are not showing does not force Switch. The account with the most remaining headroom is marked “room”.

Offer lines use the short form. Hover one for the full sentence, for example “Claude free reset available · Weekly doubled until Jan 3”. **Official** means the line came from a local usage cache, or from a full reset that landed in that cache before the scheduled time. **Tracker** means a public announcement, used only when the cache is silent on that kind of notice. The tray tooltip repeats the tightest account.

The tray is the fallback: **Show Leeway**, **Refresh caches**, and **Quit Leeway**. Left click toggles the card. Closing the window does not quit.

![Bar layout reference](docs/screenshots/bar.svg)

![Panel layout reference](docs/screenshots/panel.svg)

Those pictures are layout references, not screenshots.

The tray icon is the same thin ring. The process stays up until **Quit Leeway**.

## Resets, credits, and boosts

Three different things get called a reset:

- Your own session or weekly window, which expires on its own clock.
- A free or banked reset: extra credit on the account. A banked reset applies when you use it. A free reset is ready now, including one that filled the window early.
- An announced boost, such as a weekly window doubled until a date.

Leeway reads them in this order.

1. **Local usage cache.** This is the official payload already on disk. Refresh parses extra credits, banked resets, a full-reset flag, and a usage multiplier. It also compares the new remaining fraction with the previous sample in `readings.json`. If the window jumps to full while the old countdown still had more than 15 minutes left, that is an off-schedule full reset: “Claude free reset available”. The first sample only sets a baseline. It does not invent a reset.
2. **Public announcement trackers**, only when the cache has no official notice of that kind. The feed is [whenreset.dev](https://data.whenreset.dev/resets.json), then [whenreset.app](https://whenreset.app/api/v1/latest.json). A future scheduled reset, a usage reset from the last 36 hours, and a banked card from the last 21 days are shown. Older history stays in the feed and off the bar. Copy stays short (“Codex reset by Dec 28”, “Claude banked reset announced”) and does not paste the original post.
3. The card’s **Notices** check turns the tracker off. Official cache lines stay. The poll is about every 30 minutes, on its own thread, with no credential and no provider usage URL. **Refresh does not call it.**

Provider usage HTTP endpoints are not called. Those requests need the session secret. Refresh does not read the credential store, and it does not spend quota. If a CLI has already saved a usage payload, point Leeway at that file or copy the fields below into `leeway-usage.json`.

## Quota

Refresh reads local caches only. It does not spend quota.

The background pass and the **Refresh** button do three local things: notice CLI home directories (existence only), read usage JSON, and compare it with the last sample. They do not open a chat, completion, or usage URL, and they do not open token files.

Demo mode is on at first launch so the sample set stays clean. Turn it off to pick up Claude Code (`~/.claude`), Codex (`~/.codex`), Antigravity (`~/.gemini`), and Grok (`~/.grok`). Removing a discovered account keeps it removed.

## Layout

```text
index.html              one page; the desktop window is the control
src/                    the UI (Vite, no framework)
src-tauri/src/models.rs     shared types and the quota sentence
src-tauri/src/providers/    one module per service, plus demo fixtures
src-tauri/src/notices.rs    reset and boost rules (no network)
src-tauri/src/announcements.rs   optional tracker poll
src-tauri/src/assemble.rs   bar, groups, recommendation
src-tauri/capabilities/     IPC allow-list, no filesystem or shell
docs/screenshots/       layout references
```

Outside the desktop shell, `npm run dev` renders the control in the browser from `src/preview.ts`. Open http://localhost:1420. Rest on it to open the card, click it to toggle, or drag it. A drag does not open the card. That preview does not store secrets.

## Add a service

1. Add a `ServiceId` variant, its names, and its open URL in `src-tauri/src/models.rs`.
2. Add it to `ServiceId::ALL`.
3. Add `providers/<name>.rs` implementing `UsageProvider`. Discovery may check that a directory exists. It must not read token files.
4. Register it in `Registry::builtin`.
5. Add a demo account in `providers/fixtures.rs` and the same numbers in `src/demo` data inside `src/preview.ts`.
6. Add the open URL in `src/urls.ts`.

`UsageProvider::read_cached` is the refresh path. The default reads JSON. A network status call does not belong there.

## Usage cache

Unknown fields are ignored and never logged. Either fraction wins over `remainingPct` when both are present.

```json
{
  "windows": [
    { "label": "5h", "remaining": 0.28, "resetsInSecs": 4320 },
    { "label": "Weekly", "remainingPct": 61, "multiplier": 2, "boostUntil": "2027-01-03T00:00:00Z" }
  ],
  "extraCredits": 1,
  "bankedResets": 2,
  "fullResetAvailable": false,
  "usageMultiplier": 2,
  "boostLabel": "Weekly",
  "boostUntil": "2027-01-03T00:00:00Z",
  "note": "optional",
  "notices": [
    { "kind": "freeReset", "detail": "Claude free reset available", "bar": "Free reset" }
  ]
}
```

`kind` is `freeReset`, `bankedReset`, `boost`, or `announced`. An explicit notice replaces the derived notice of the same kind. `2` with `Weekly` and that date renders as “Weekly doubled until Jan 3”.

Search order for an account:

- `%AppData%\Leeway\cache\{accountId}.json`
- `{session}\leeway-usage.json` when the account has a session path

Empty or invalid JSON leaves the account unknown: “No local cache yet. Refresh will not call the API.”

## Credentials

A secret is optional. On Windows it goes to Credential Manager under the service name `Leeway`, with the account id as the user name. The config file stores `hasCredential` and nothing else. Refresh never asks the credential store for the value. Other platforms refuse to store a secret. The list holds 24 accounts. Labels are 1–48 characters.

## Build

Rust is not required for the browser preview.

```powershell
npm install
npm run dev
```

Open `http://localhost:1420`. The page shows the control. Rest on it to open the card. Click toggles the card. Dragging it moves the control and leaves the card closed.

The desktop shell needs the MSVC Rust toolchain and the Tauri prerequisites, then:

```powershell
npm run tauri dev
```

`npm run tauri build` produces the installer. `Cargo.lock` appears after the first Cargo run; it is not committed beforehand. `cargo test` covers the reset labels, the demo account order, cache parsing, the tracker fallback, and where the card opens.

Release builds use a small profile: abort on panic, thin local symbols, `opt-level = "s"`, one codegen unit.

## License

MIT. See [LICENSE](LICENSE).
