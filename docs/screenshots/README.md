# Retaking the screenshots

The two images come from the browser preview (`npm run dev`), not the desktop app. They share one frame, so the pair reads as closed and then open.

| File | Shows |
| --- | --- |
| `idle.png` | The closed square |
| `card.png` | The same spot with the card open, listing the five sample accounts |

1. Run `npm run dev` and open http://localhost:1420 on a 2x display, or at 2x scale.
2. Leave **Demo** on and add no accounts, so no real emails appear. The card should list only Work, Laptop, Build, Dev, and Local.
3. In dev tools, swap the preview backdrop for a soft gradient. It stands in for a wallpaper and lets the glass show. Do not commit that change.
4. Wait about 4 seconds for the launch effect to finish and the card to close. Then capture a 312 by 416 area with the square 23px from the top and 33px from the right. Click the square and capture the same area again. Keep the pointer out of both.
5. Round the corners by 14px with a transparent background. The files are 624 by 832.

They appear in [Using Leeway](../using-leeway.md). If they are ever replaced with captures of the desktop app, change the caption there.

## The demo GIF

`docs/demo.gif` in the main README also comes from the browser preview with demo data. It is 5 seconds long, loops forever, and is 840 by 840, shown 420px wide. To retake it, let the launch effect finish, then record the pointer moving to the square, the card opening on hover, a pause, and the pointer leaving so the card closes. Start and end with the pointer in the same place so the loop is clean, and keep the file under 3 MB.
