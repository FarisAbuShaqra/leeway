import { connect } from "./api";
import { mountBar } from "./bar";
import { applyTicks } from "./format";
import type { Snapshot } from "./types";

const app = document.querySelector<HTMLElement>("#app");
if (!app) throw new Error("Missing #app");

void start(app);

async function start(root: HTMLElement): Promise<void> {
  const session = await connect();
  if (session.preview) document.body.classList.add("preview");
  applyChrome(session.snapshot);
  document.body.dataset.view = session.view;

  const frame = document.createElement("div");
  frame.className = "orb-frame";
  root.append(frame);

  const bar = mountBar(frame, session.actions, session.preview, session.preview ? session.shellError : null);

  const paint = (snapshot: typeof session.snapshot) => {
    applyChrome(snapshot);
    bar.update(snapshot);
    applyTicks(document);
  };

  paint(session.snapshot);
  session.subscribe(paint);
  window.setInterval(() => applyTicks(document), 1000);
}

function applyChrome(snapshot: Snapshot): void {
  const frame = document.querySelector<HTMLElement>(".orb");
  const dragging = frame?.dataset.dragging === "true";
  document.body.dataset.tone = snapshot.worstTone;
  if (dragging) return;
  document.body.dataset.revealed = snapshot.revealed ? "true" : "false";
  const preview = document.body.classList.contains("preview");
  const accounts = snapshot.groups.reduce((total, group) => total + group.accounts.length, 0);
  const flip = preview
    ? { x: snapshot.placeX > 0.55, y: snapshot.placeY > 0.62 }
    : desktopFlip(snapshot.placeX, snapshot.placeY, accounts);
  document.body.dataset.flipX = flip.x ? "true" : "false";
  document.body.dataset.flipY = flip.y ? "true" : "false";
  document.body.style.setProperty("--place-x", String(snapshot.placeX));
  document.body.style.setProperty("--place-y", String(snapshot.placeY));
  if (frame) {
    frame.style.left = "";
    frame.style.top = "";
    frame.style.marginLeft = "";
    frame.style.transform = "";
  }
}

function desktopFlip(x: number, y: number, accounts: number): { x: boolean; y: boolean } {
  const workW = window.screen.availWidth;
  const workH = window.screen.availHeight;
  const dot = 24;
  const inset = 8;
  const width = Math.min(248, Math.max(dot, workW - inset));
  const grown = Math.min(380, Math.max(168, 108 + Math.max(1, accounts) * 50));
  const height = Math.min(grown, Math.max(dot, workH - inset));
  const ax = Math.max(0, workW - dot) * x;
  const ay = Math.max(0, workH - dot) * y;
  return { x: ax + width > workW - inset, y: ay + height > workH - inset };
}
