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

**The desktop app has been tested by hand on one Windows PC**, with real Claude Code numbers. Other PCs and setups are untested.

**Claude Code usage works through a script you connect.** It is a [status line script](docs/claude-code.md) that saves your limits where Leeway reads them. The app itself does not collect usage or parse the CLIs' own data.

**Codex, Antigravity, and Grok still need your own data.** Their numbers appear only if something else, such as a script of yours, supplies JSON in the [format below](docs/usage-data.md#usage-cache). Until then, those accounts show "No reading".

## License

MIT. See [LICENSE](LICENSE).
