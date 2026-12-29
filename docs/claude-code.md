# Connect Claude Code

[Back to the README](../README.md)

Leeway needs a small script to see your Claude Code usage. The app itself does not collect usage or parse the CLIs' own data.

You also need the desktop app, because the browser preview only shows sample data. See [Development](development.md) to run or build it.

Claude Code passes your 5-hour and weekly limits to its status line command. [`scripts/claude-statusline.ps1`](../scripts/claude-statusline.ps1) saves them to `~/.claude/leeway-usage.json` and prints a line such as "5h 72% left, week 59% left". It saves nothing else and makes no network requests.

1. From the `leeway` folder, copy the script next to your Claude Code settings:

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

3. Send a message in Claude Code, then open the card and clear **Demo**. Demo mode is on at first launch, so the first numbers you see are samples.

What to expect:

- It needs a paid Claude plan (Pro, Max, or Ultra). API key accounts get no limits data.
- Numbers appear after the first response in a session, and update only while Claude Code is running. Usage from claude.ai or another computer shows up after your next Claude Code response.
- When a window resets, Leeway drops it until Claude Code reports the new one.
- With several sessions open, the lowest remaining number wins until that window resets, so an idle session cannot bring back an old one. The catch is that if your allowance goes up mid-window without a new reset time, or you switch accounts, the number stays too low until the reset. Delete `~/.claude/leeway-usage.json` to clear it sooner. An idle session can write its old number back until every session has had a new response.
