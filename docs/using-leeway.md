# Using Leeway

[Back to the README](../README.md)

<table>
  <tr>
    <td align="center"><img src="screenshots/idle.png" width="312" alt="The closed Leeway square resting on a desktop backdrop"></td>
    <td align="center"><img src="screenshots/card.png" width="312" alt="The open Leeway card listing five sample accounts"></td>
  </tr>
  <tr>
    <td align="center"><strong>Idle.</strong> A 22px square, out of the way.</td>
    <td align="center"><strong>Open.</strong> What is left, when it resets, any boost.</td>
  </tr>
</table>

<sub>Browser preview with demo data.</sub>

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

What the card shows:

- Each account shows its tightest window. A 5-hour window at 28% matters more than a weekly one at 61%, so that is the number you see.
- Tools with a number come first, with the tightest tool at the top. Accounts of the same tool stay together.
- Each number shows when it was last updated at its source, such as "updated 5m ago".
- Tools that were found but have no number share one folded line, such as "3 more found, no reading". Click it to see them. Tools you do not have never appear.
- A Replit row says "Check on web" and opens your usage page. See [Usage data](usage-data.md) for what each tool supports.
- You can have up to 24 accounts. The one with the most room is marked "room".
- The square reserves no desktop space.

## Resets and boosts

Three different things get called a reset:

- **Your own window**, which expires on its own clock.
- **A free or banked reset**, which is extra credit on the account. A free reset is ready now. A banked one applies when you use it.
- **An announcement**, such as a scheduled reset or a weekly window doubled until a date.

Leeway looks for them in two places.

**The [usage cache](usage-data.md) comes first.** It can state credits, banked resets, and boosts directly. Leeway also compares each reading with the previous one. If the tightest window jumps from under 85% to at least 98%, by 20 points or more, with over 15 minutes left on the old countdown, it is reported as a free reset. The first reading only sets a baseline.

**Public trackers fill the gaps.** Leeway polls [whenreset.dev](https://data.whenreset.dev/resets.json), then [whenreset.app](https://whenreset.app/api/v1/latest.json) if the first fails. It shows scheduled resets, usage resets from the last 36 hours, and banked resets from the last 21 days. Every tracker line says it was announced, such as "Banked reset announced", because it is public news and not credit on your account. "Banked reset" alone comes from your own usage cache. A free or banked reset in the cache hides tracker reset lines for that account.
