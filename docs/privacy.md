# Network and privacy

[Back to the README](../README.md)

Leeway is not fully offline. It polls the trackers shortly after launch and then about every 30 minutes, including in demo mode, unless you clear **Notices** on the card. The requests carry no credentials or account data. Refresh does not trigger them.

Refresh runs every 60 seconds and on demand. It makes no network requests.

Discovery runs as part of refresh when demo mode is off. For every tool except Claude Code it only checks that the tool's folder exists. For Claude Code it also opens `~/.claude.json` and reads the account email to use as the label. That file can contain session secrets. Leeway keeps only the email, which it saves in its own config. It does not open the CLIs' separate token files, such as `~/.codex/auth.json`.

An account you remove stays removed.

For Codex, refresh also reads the end of recent session logs to find your limits. Those logs contain your conversations. Leeway keeps only the limit numbers and their times. It saves the last ones in its own data folder to notice early resets, and never saves, sends, or logs the rest. [How it works](usage-data.md#codex).
