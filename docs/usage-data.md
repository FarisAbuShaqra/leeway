# Usage data

[Back to the README](../README.md)

**Claude Code usage works through a script you connect.** It is a [status line script](claude-code.md) that saves your limits where Leeway reads them.

**Codex, Antigravity, and Grok still need your own data.** Their numbers appear only if something else, such as a script of yours, supplies JSON in the [format below](#usage-cache). Until then, those accounts show "No reading".

To use your own accounts, open the card in the desktop app and clear **Demo**. Leeway looks for `~/.claude`, `~/.codex`, `~/.gemini` (Antigravity), and `~/.grok`, and adds what it finds.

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
