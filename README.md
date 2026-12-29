<div align="center">

<img src="docs/logo.svg" width="112" alt="Leeway logo">

# Leeway

**The room you still have before a limit.**

A tiny glass square that sits on your Windows desktop and shows how much Claude Code you have left.

[![CI](https://github.com/FarisAbuShaqra/leeway/actions/workflows/ci.yml/badge.svg)](https://github.com/FarisAbuShaqra/leeway/actions/workflows/ci.yml) [![MIT license](https://img.shields.io/badge/license-MIT-7dba9a)](LICENSE)

<img src="docs/demo.gif" width="420" alt="The Leeway square opening into its card">

<sub>Browser preview with demo data.</sub>

</div>

You're deep in a session, it's going well, and then you hit the limit. Leeway lets you see it coming.

## What you get

- **One glance.** What's left, and when it resets.
- **Out of the way.** 22 pixels. Drag it anywhere on your main screen, hover to open, move away to close.
- **The number that matters.** Your tightest limit comes first.
- **Reset news.** It shows publicly announced resets and boosts.
- **No cost.** Refreshing never spends your quota.
- **No login.** Leeway never asks for your Claude account.

## Try it

See it in your browser with demo data:

```powershell
git clone https://github.com/FarisAbuShaqra/leeway.git
cd leeway
npm install
npm run dev
```

Then open http://localhost:1420 and hover the square. For your real numbers, [connect Claude Code](docs/claude-code.md).

## Where it's at

Early, and working for Claude Code. Tested by hand on one Windows PC. Codex, Antigravity and Grok show up too, but need [your own usage data](docs/usage-data.md) for now.

[Using Leeway](docs/using-leeway.md) · [Connect Claude Code](docs/claude-code.md) · [Usage data](docs/usage-data.md) · [Privacy](docs/privacy.md) · [Development](docs/development.md)

MIT licensed. See [LICENSE](LICENSE).
