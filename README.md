<div align="center">

<img src="docs/logo.svg" width="112" alt="Leeway logo">

# Leeway

**The room you still have before a limit.**

A small glass square for Windows that shows the usage left in your coding CLIs.

<table>
  <tr>
    <td align="center"><img src="docs/screenshots/idle.png" width="312" alt="The closed Leeway square resting on a desktop backdrop"></td>
    <td align="center"><img src="docs/screenshots/card.png" width="312" alt="The open Leeway card listing five sample accounts"></td>
  </tr>
  <tr>
    <td align="center"><strong>Idle.</strong> A 22px square, out of the way.</td>
    <td align="center"><strong>Open.</strong> What is left, when it resets, any boost.</td>
  </tr>
</table>

<sub>Browser preview with demo data.</sub>

</div>

## Features

- **Tightest window first.** A 5-hour window at 28% matters more than a weekly one at 61%, so that is the number you see.
- **Discreet.** A small translucent square you can drag anywhere in the work area. It reserves no desktop space.
- **Coding CLIs only.** Claude Code, Codex, Antigravity, and Grok.
- **Free reset and boost detection.** Read from the usage cache, with public trackers as a fallback.
- **Multi-account.** Up to 24 accounts, with the one that has the most room marked.
- **No quota spent on refresh.** Refresh reads local files and never calls a provider.

## Status

**The installed app has been run by hand, with real Claude Code numbers.** The newest changes, such as the launch effect and the tray fixes, have so far been checked only in the browser preview and by the tests on Windows CI.

**Claude Code usage works through a script you connect.** It is a [status line script](#connect-claude-code) that saves your limits where Leeway reads them. The app itself does not collect usage or parse the CLIs' own data.

**Codex, Antigravity, and Grok still need your own data.** Their numbers appear only if something else, such as a script of yours, supplies JSON in the [format below](#usage-cache). Until then, those accounts show "No reading".

## Quick start

The browser preview needs only Node.js:

```powershell
git clone https://github.com/FarisAbuShaqra/leeway.git
cd leeway
npm install
npm run dev
```

Open http://localhost:1420. The preview uses sample data and does not store secrets. It plays the launch effect when the page loads. To play it again, run `dispatchEvent(new Event("leeway:launch"))` in the browser console.

The desktop app also needs the MSVC Rust toolchain and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for Windows:

```powershell
npm run tauri dev
```

Demo mode is on at first launch, so the first numbers you see are samples. To use your own accounts in the desktop app:

1. Open the card and clear **Demo**. Leeway looks for `~/.claude`, `~/.codex`, `~/.gemini` (Antigravity), and `~/.grok`, and adds what it finds.
2. For Claude Code, [connect the status line script](#connect-claude-code). For the others, supply a [usage cache](#usage-cache).

## Connect Claude Code

Claude Code passes your 5-hour and weekly limits to its status line command. `scripts/claude-statusline.ps1` saves them to `~/.claude/leeway-usage.json` and prints a line such as "5h 72% left, week 59% left". It saves nothing else and makes no network requests.

1. Copy the script next to your Claude Code settings:

   ```powershell
   Copy-Item scripts/claude-statusline.ps1 "$HOME/.claude/"
   ```

2. Add this to `~/.claude/settings.json`, with your own user name and forward slashes in the path. If you already have a `statusLine`, this would replace it.

   ```json
   {
     "statusLine": {
       "type": "command",
       "command": "powershell -NoProfile -ExecutionPolicy Bypass -File C:/Users/YOU/.claude/claude-statusline.ps1"
     }
   }
   ```

   `-ExecutionPolicy Bypass` applies to this one command. Windows blocks script files by default.

3. Send a message in Claude Code, then clear **Demo** in Leeway.

What to expect:

- It needs a paid Claude plan (Pro, Max, or Ultra). API key accounts get no limits data.
- Numbers appear after the first response in a session, and update only while Claude Code is running. Usage from claude.ai or another computer shows up after your next Claude Code response.
- When a window resets, Leeway drops it until Claude Code reports the new one.
- With several sessions open, the lowest remaining number wins until that window resets, so an idle session cannot bring back an old one. The catch is that if your allowance goes up mid-window without a new reset time, or you switch accounts, the number stays too low until the reset. Delete `~/.claude/leeway-usage.json` to clear it sooner. An idle session can write its old number back until every session has had a new response.

## Using it

- Starting Leeway brings the square to the front and opens the card for about 4 seconds, with a soft glow that pulses twice. Starting it again while it is running does the same. The card stays open if the mouse is on it or you click it. With reduced motion turned on in Windows, it opens without the glow.
- Hover for about a third of a second, or click, to open the card. A card opened by hover closes when the pointer leaves. The first click on the square keeps the card open, even if hovering already opened it. The second click closes it.
- **Escape** or a click on **Leeway** in the header also closes it.
- Drag the square or the card's header to move it. Dragging does not open the card.
- **Open** launches the service in your browser. It reads **Switch** when you last opened a different account on the same service. Neither one changes the CLI's login.
- Remaining usage under 30% is drawn in a warm gray, and under 50% in a cooler gray.
- A long account label, such as an email, is cut with an ellipsis. Hover it for the full label.
- Hover an offer line, such as "Free reset · Weekly ×2", for the full sentence.
- The tray menu has **Show Leeway**, **Refresh caches**, and **Quit Leeway**. **Show Leeway** always opens the card. Left-clicking the tray icon toggles the card, and its tooltip shows the tightest account.

## Resets and boosts

Three different things get called a reset:

- **Your own window**, which expires on its own clock.
- **A free or banked reset**, which is extra credit on the account. A free reset is ready now. A banked one applies when you use it.
- **An announcement**, such as a scheduled reset or a weekly window doubled until a date.

Leeway looks for them in two places.

**The usage cache comes first.** It can state credits, banked resets, and boosts directly. Leeway also compares each reading with the previous one. If the tightest window jumps from under 85% to at least 98%, by 20 points or more, with over 15 minutes left on the old countdown, it is reported as a free reset. The first reading only sets a baseline.

**Public trackers fill the gaps.** Leeway polls [whenreset.dev](https://data.whenreset.dev/resets.json), then [whenreset.app](https://whenreset.app/api/v1/latest.json) if the first fails. It shows scheduled resets, usage resets from the last 36 hours, and banked resets from the last 21 days. Every tracker line says it was announced, such as "Banked reset announced", because it is public news and not credit on your account. "Banked reset" alone comes from your own usage cache. A free or banked reset in the cache hides tracker reset lines for that account.

## Network and privacy

Leeway is not fully offline. It polls the trackers shortly after launch and then about every 30 minutes, including in demo mode, unless you clear **Notices** on the card. The requests carry no credentials or account data. Refresh does not trigger them.

Refresh runs every 60 seconds and on demand. It makes no network requests.

Discovery runs as part of refresh when demo mode is off. For Codex, Antigravity, and Grok it only checks that the home directory exists. For Claude Code it also opens `~/.claude.json` and reads the account email to use as the label. That file can contain session secrets. Leeway keeps only the email, which it saves in its own config. It does not open the CLIs' separate token files, such as `~/.codex/auth.json`.

An account you remove stays removed.

## Usage cache

For each account, Leeway uses the first valid file it finds:

1. `%AppData%\app.leeway.desktop\cache\{accountId}.json`
2. `{session}\leeway-usage.json`, where the session is the CLI home (for example `~/.codex`) or the path you entered

Account ids are in `%AppData%\app.leeway.desktop\config.json`.

```json
{
  "windows": [
    { "label": "5h", "remaining": 0.28, "resetsAt": 1798999200 },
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

- A file needs at least one valid window or one notice. Everything else is optional.
- `remaining` is a fraction from 0 to 1. It wins over `remainingPct` when both are present.
- `resetsAt` is when the window resets, as epoch seconds or a UTC ISO time such as `2027-01-03T18:00:00Z`. Once it passes, or if it cannot be read, the window is dropped.
- `resetsInSecs` is the older alternative, used only without `resetsAt`. It counts from the moment Leeway reads the file, not from when it was written, so whatever writes the file has to keep it current.
- `kind` is `freeReset`, `bankedReset`, `boost`, or `announced`. An explicit notice replaces the derived one of the same kind.
- Unknown fields are ignored and never logged. Files over 1 MB are skipped.

## Credentials

You can attach a secret when adding an account, but nothing in Leeway reads it back yet. It goes to Windows Credential Manager under the service name `Leeway`, with the account id as the user name. The config file records only that a secret exists. Removing the account deletes it. Other platforms refuse to store one.

## Layout

```text
index.html                       one page, used by the app and the preview
src/                             the UI (Vite, no framework)
src/preview.ts                   sample data for the browser preview
src-tauri/src/models.rs          shared types
src-tauri/src/state.rs           config, accounts, and snapshots
src-tauri/src/providers/         one module per service, plus demo fixtures
src-tauri/src/notices.rs         reset and boost rules, no network
src-tauri/src/announcements.rs   tracker requests
src-tauri/src/assemble.rs        ordering and the "most room" pick
src-tauri/capabilities/          IPC allow-list, no filesystem or shell
scripts/claude-statusline.ps1    saves Claude Code limits for Leeway
.github/workflows/ci.yml         Windows CI
docs/logo.svg                    the logo
docs/screenshots/                screenshots and how to retake them
```

## Add a service

1. In `src-tauri/src/models.rs`, add a `ServiceId` variant, its names and open URL, and an entry in `ServiceId::ALL`.
2. Add `src-tauri/src/providers/<name>.rs` implementing `UsageProvider`, and register it in `Registry::builtin`. Discovery must not read token files.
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

## License

MIT. See [LICENSE](LICENSE).
