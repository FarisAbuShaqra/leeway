# Usage data

[Back to the README](../README.md)

**Claude Code usage works through a script you connect.** It is a [status line script](claude-code.md) that saves your limits where Leeway reads them.

**Codex works with no setup.** Leeway reads the limits Codex writes to its own session logs. See [Codex](#codex).

**Other tools are only noticed.** Leeway sees that Antigravity, Grok, GitHub Copilot, Cursor, Kimi Code, or Muse Code is installed, but has no safe way to read what you have left. They show "No reading" unless something else, such as a script of yours, supplies JSON in the [format below](#usage-cache).

**Replit is a link.** It runs in the browser, so there is nothing to find on your PC. Choose **Replit** under **Add an account** for a row labelled "Check on web" that opens your usage page. It never shows a percentage.

To use your own accounts, open the card in the desktop app and clear **Demo**. Leeway looks for these folders and adds what it finds. An account it found this way is hidden while its folder is gone.

| Tool | Folder | Moved by |
| --- | --- | --- |
| Claude Code | `~/.claude` | |
| Codex | `~/.codex` | `CODEX_HOME` |
| Antigravity | `~/.gemini` | |
| Grok | `~/.grok` | |
| GitHub Copilot | `~/.copilot` | `COPILOT_HOME` |
| Cursor | `~/.cursor` | `CURSOR_CONFIG_DIR` |
| Kimi Code | `~/.kimi-code` | `KIMI_CODE_HOME` |
| Muse Code | `~/.config/muse` | |

A folder can exist without the command line tool. VS Code, for example, can create `~/.copilot`.

## Codex

Codex records your limits in `~/.codex/sessions` as you use it. Leeway looks at the 40 most recent logs, reads at most the last 256 KB of each, and uses the newest limits it finds.

- It keeps only the percentages, window lengths, reset times, and the time they were recorded. The logs also hold your conversations, and Leeway does not keep, copy, or show any of that text.
- A 300-minute window is "5h" and a 10,080-minute one is "Weekly". Any other length is named by its duration, such as "30d".
- Numbers change only when you use Codex on this PC. The card shows when they were last updated.
- Once a window's reset time passes, Leeway drops it until Codex records a new one.
- Your own `leeway-usage.json` wins over the logs.

## Usage cache

For each account except Replit, Leeway uses the first valid file it finds:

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
