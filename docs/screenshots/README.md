# Retaking the screenshots

Both images come from the browser preview (`npm run dev`), not the desktop app.

| File | Shows | Crop |
| --- | --- | --- |
| `idle.png` | The closed square | The square plus a 21px margin |
| `card.png` | The open card with the five sample accounts | The card plus a 16px margin |

1. Run `npm run dev` and open http://localhost:1420 in a 1600 by 900 viewport at 2x scale. At that size the card opens over the plain part of the preview background.
2. Leave **Demo** on and add no accounts, so no real emails appear. The card should list only Work, Laptop, Build, Dev, and Local.
3. Capture the square with the pointer away from it.
4. Hover the square until the card is fully open, then capture the card.
5. Open both files at full size and check that nothing is cut off.

The current files were captured with Playwright driving Microsoft Edge. The script is not in the repo. The README shows both images at half their pixel width, so update the `width` attributes there if the crop changes.

If these are ever replaced with captures of the desktop app, use a plain, solid background, keep everything else out of the crop, and change the captions in the main README.
