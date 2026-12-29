import type { Actions } from "./api";
import { el } from "./dom";
import { applyTicks, formatAgo, formatResets, hasOwnRow } from "./format";
import { logo } from "./logos";
import type { AccountView, ServiceId, Snapshot } from "./types";
import { ADDABLE, groupName, webOnly } from "./urls";

const HOVER_OPEN_MS = 300;
const LEAVE_MS = 180;
const LAUNCH_MS = 4000;
const DRAG_PX = 6;
const ANCHOR = 24;
const INSET = 8;

export interface BarController {
  update(snapshot: Snapshot): void;
}

export function mountBar(
  root: HTMLElement,
  actions: Actions,
  preview: boolean,
  shellError: string | null,
): BarController {
  let snapshot: Snapshot | null = null;
  let pending = false;
  let error: string | null = null;
  let armedId: string | null = null;
  let pinned = false;
  let quietOpen = false;
  let hoverLatch = false;
  let concealTimer = 0;
  let hoverTimer = 0;
  let launchTimer = 0;
  let launchesSeen = 0;
  let pointerX = -1;
  let pointerY = -1;

  const frame = el("div", { class: "orb" });
  const dot = el("button", {
    class: "dot",
    type: "button",
    "aria-label": "Leeway",
    "aria-expanded": "false",
  });
  const card = el("div", { class: "card" });
  frame.append(dot, card);
  root.append(frame);

  const paint = (next: Snapshot) => {
    snapshot = next;
    if (!next.revealed) {
      pinned = false;
      endLaunch();
    }
    dot.className = `dot tone-${next.worstTone}`;
    dot.setAttribute("aria-expanded", next.revealed ? "true" : "false");
    if (next.launches !== launchesSeen) {
      launchesSeen = next.launches;
      startLaunch();
    }
    if (busy()) {
      pending = true;
      return;
    }
    pending = false;
    render();
  };

  card.addEventListener("click", () => {
    if (launchTimer) pinned = true;
  });
  card.addEventListener("animationend", (event) => {
    if (event.animationName === "launch-glow") card.classList.remove("launching");
  });

  card.addEventListener("focusout", () => {
    window.setTimeout(() => {
      if (pending && snapshot && !busy()) {
        pending = false;
        render();
      }
    }, 0);
  });

  const setGrabbing = (on: boolean) => {
    document.body.dataset.grabbing = on ? "true" : "false";
  };

  const notePointer = (event: PointerEvent) => {
    // Windows runs the desktop drag and swallows the release, so the first
    // sign that it ended is a pointer with no button down.
    if (event.buttons === 0) setGrabbing(false);
    pointerX = event.clientX;
    pointerY = event.clientY;
  };
  document.addEventListener("pointermove", notePointer);
  frame.addEventListener("pointerenter", (event) => {
    notePointer(event);
    if (event.buttons === 0) frame.dataset.dragging = "false";
    window.clearTimeout(concealTimer);
    if (hoverLatch) return;
    armHover();
  });
  card.addEventListener("pointerenter", (event) => {
    notePointer(event);
    window.clearTimeout(concealTimer);
  });
  frame.addEventListener("pointerleave", (event) => {
    notePointer(event);
    window.clearTimeout(hoverTimer);
    hoverLatch = false;
    if (launchTimer) return;
    if (pinned || frame.dataset.dragging === "true" || frame.dataset.pressed === "true") return;
    window.clearTimeout(concealTimer);
    concealTimer = window.setTimeout(() => {
      if (pinned || frame.dataset.dragging === "true" || frame.dataset.pressed === "true") return;
      if (stillInside()) return;
      if (!isOpen()) return;
      dot.setAttribute("aria-expanded", "false");
      void actions.conceal();
    }, LEAVE_MS);
  });
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.repeat) return;
    const armed = armedId !== null;
    const open = isOpen();
    if (!armed && !open) return;
    event.preventDefault();
    armedId = null;
    if (armed && snapshot) render();
    if (open) closeNow();
  });

  wireDrag(dot, false);
  dot.addEventListener("click", (event) => {
    if (dot.dataset.dragged === "true") {
      event.preventDefault();
      dot.dataset.dragged = "false";
      return;
    }
    if (isOpen() && pinned) closeNow();
    else openPinned();
  });

  function busy(): boolean {
    if (armedId) return true;
    const active = document.activeElement;
    if (!active || !card.contains(active)) return false;
    if (active instanceof HTMLTextAreaElement || active instanceof HTMLSelectElement) return true;
    if (active instanceof HTMLInputElement && active.type !== "checkbox" && active.type !== "radio") return true;
    return false;
  }

  function render(): void {
    if (!snapshot) return;
    const current = snapshot;
    card.replaceChildren();
    const head = el("header", { class: "head" });
    const brand = el("button", { class: "brand", type: "button" }, "Leeway");
    brand.addEventListener("click", (event) => {
      if (head.dataset.dragged === "true") {
        event.preventDefault();
        head.dataset.dragged = "false";
        return;
      }
      closeNow();
    });
    head.append(brand);
    if (shellError) head.append(el("span", { class: "hint" }, "Preview"));
    wireDrag(head, true);
    const rows = el("div", { class: "rows" });
    if (error) rows.append(el("p", { class: "alert", role: "alert" }, error));
    const accounts = current.groups.flatMap((group) => group.accounts);
    if (accounts.length === 0) {
      rows.append(el("p", { class: "empty" }, "No accounts yet"));
    } else {
      const shown = accounts.filter(hasOwnRow);
      const quiet = accounts.filter((account) => !hasOwnRow(account));
      for (const account of shown) rows.append(accountRow(account));
      if (quiet.length > 0) rows.append(quietRows(quiet, shown.length > 0));
    }
    card.append(head, rows, footer(current));
    applyTicks(card);
  }

  /** Everything found without a number, folded into one line. */
  function quietRows(accounts: AccountView[], more: boolean): HTMLElement {
    const details = el("details", { class: "found" });
    details.open = quietOpen;
    details.addEventListener("toggle", () => {
      quietOpen = details.open;
    });
    details.append(el("summary", {}, `${accounts.length}${more ? " more" : ""} found, no reading`));
    for (const account of accounts) details.append(accountRow(account));
    return details;
  }

  function accountRow(account: AccountView): HTMLElement {
    const article = el("article", { class: `acct tone-${account.tone}` });
    article.append(logo(account.service, account.kind));
    const copy = el("div", { class: "copy" });
    const title = el("p", { class: "title" });
    title.append(el("span", { class: "name" }, account.productName), el("span", { class: "who", title: account.label }, account.label));
    const bits: Array<Node | string> = [];
    if (account.mostRoom) bits.push("room");
    if (account.webOnly) {
      bits.push("Check on web");
    } else if (account.kind === "web" && account.kindLabel) {
      if (bits.length) bits.push(" · ");
      bits.push(account.kindLabel);
    }
    if (account.resetsAtMs != null) {
      if (bits.length) bits.push(" · ");
      const reset = el("span", { class: "num" });
      reset.dataset.resetsAt = String(account.resetsAtMs);
      reset.textContent = formatResets(Math.max(0, Math.round((account.resetsAtMs - Date.now()) / 1000)));
      bits.push(reset);
    }
    if (account.secondary) {
      if (bits.length) bits.push(" · ");
      bits.push(account.secondary);
    }
    if (account.status === "unknown" && bits.length === 0) bits.push("No reading");
    copy.append(title);
    const lines = el("div", { class: "lines" });
    if (bits.length || account.updatedAtMs != null) {
      const meta = el("p", { class: "meta" }, el("span", { class: "bits" }, ...bits));
      if (account.updatedAtMs != null) {
        const ago = el("span", { "data-ago": String(account.updatedAtMs) }, formatAgo(account.updatedAtMs));
        meta.append(el("span", { class: "seen", title: new Date(account.updatedAtMs).toLocaleString() }, "updated ", ago));
      }
      lines.append(meta);
    }
    if (account.notices.length > 0) {
      lines.append(
        el(
          "p",
          { class: "offer", title: account.notices.map((notice) => notice.detail).join(" · ") },
          account.notices.map((notice) => notice.bar).join(" · "),
        ),
      );
    }
    const side = el("div", { class: "side" });
    if (!account.webOnly) {
      side.append(el("span", { class: "pct num" }, account.remainingPct == null ? "—" : `${account.remainingPct}%`));
    }
    const action = el("button", { class: "quiet", type: "button" }, account.actionLabel);
    action.addEventListener("click", () => {
      void run(() => actions.activate(account.id));
    });
    const remove = el(
      "button",
      { class: "x", type: "button", "aria-label": armedId === account.id ? "Confirm remove" : `Remove ${account.label}` },
      armedId === account.id ? "×?" : "×",
    );
    remove.addEventListener("click", () => {
      if (armedId !== account.id) {
        armedId = account.id;
        render();
        return;
      }
      armedId = null;
      void run(() => actions.remove(account.id));
    });
    side.append(action, remove);
    article.append(copy, side);
    if (lines.childElementCount > 0) article.append(lines);
    if (account.remainingPct != null) {
      const meter = el("span", { class: "meter", "aria-hidden": "true" });
      const fill = el("span", {});
      fill.style.width = `${account.remainingPct}%`;
      meter.append(fill);
      article.append(meter);
    }
    return article;
  }

  function footer(current: Snapshot): HTMLElement {
    const block = el("footer", { class: "foot" });
    const tools = el("div", { class: "tools" });
    const refresh = el("button", { class: "quiet", type: "button" }, "Refresh");
    refresh.addEventListener("click", () => {
      void run(() => actions.refresh());
    });
    const ago = el("span", { class: "ago num", "data-ago": String(current.refreshedAtMs) }, "just now");
    tools.append(refresh, ago, toggle("Demo", current.demoMode, (enabled) => actions.setDemo(enabled)));
    tools.append(toggle("Notices", current.announcements, (enabled) => actions.setAnnouncements(enabled)));
    block.append(tools, el("p", { class: "quota" }, current.quotaLine), addForm());
    return block;
  }

  function toggle(label: string, checked: boolean, apply: (enabled: boolean) => Promise<void>): HTMLLabelElement {
    const input = el("input", { type: "checkbox" }) as HTMLInputElement;
    input.checked = checked;
    input.addEventListener("change", () => {
      void run(() => apply(input.checked));
    });
    return el("label", { class: "check" }, input, el("span", {}, label));
  }

  function addForm(): HTMLElement {
    const details = el("details", { class: "add" });
    details.append(el("summary", {}, "Add an account"));
    const form = el("div", { class: "form" });
    const service = select(ADDABLE.map((id) => [id, groupName(id)]));
    const kind = select([
      ["cli", "CLI"],
      ["web", "Web"],
    ]);
    const label = el("input", { type: "text", maxlength: "48", placeholder: "Label", "aria-label": "Label" });
    const path = el("input", {
      type: "text",
      maxlength: "260",
      placeholder: "Session path, optional",
      "aria-label": "Session path",
    });
    const secret = el("input", {
      type: "password",
      maxlength: "4096",
      placeholder: "Secret, optional",
      "aria-label": "Secret",
      autocomplete: "off",
    });
    // A web link needs only a label.
    service.addEventListener("change", () => {
      const link = webOnly((service as HTMLSelectElement).value as ServiceId);
      for (const field of [kind, path, secret]) field.hidden = link;
    });
    const submit = el("button", { class: "quiet", type: "button" }, "Add");
    submit.addEventListener("click", () => {
      void run(() =>
        actions.add({
          service: (service as HTMLSelectElement).value as ServiceId,
          kind: (kind as HTMLSelectElement).value === "cli" ? "cli" : "web",
          label: (label as HTMLInputElement).value,
          sessionPath: (path as HTMLInputElement).value.trim() ? (path as HTMLInputElement).value : null,
          secret: (secret as HTMLInputElement).value ? (secret as HTMLInputElement).value : null,
        }),
      );
    });
    form.append(service, kind, label, path, secret, submit);
    details.append(form);
    return details;
  }

  function select(options: Array<[string, string]>): HTMLSelectElement {
    const node = el("select", {}) as HTMLSelectElement;
    for (const [value, label] of options) node.append(el("option", { value }, label));
    return node;
  }

  async function run(work: () => Promise<void>): Promise<void> {
    try {
      error = null;
      await work();
    } catch (caught) {
      error = caught instanceof Error ? caught.message : String(caught);
      if (snapshot) render();
    }
  }

  function isOpen(): boolean {
    return document.body.dataset.revealed === "true";
  }

  function stillInside(): boolean {
    if (frame.matches(":hover")) return true;
    const hit = document.elementFromPoint(pointerX, pointerY);
    return Boolean(hit && frame.contains(hit));
  }

  function startLaunch(): void {
    window.clearTimeout(launchTimer);
    window.clearTimeout(hoverTimer);
    window.clearTimeout(concealTimer);
    hoverLatch = false;
    card.classList.remove("launching");
    void card.offsetWidth; // Restarts the animation when it is already running.
    card.classList.add("launching");
    // A close that was already on its way would win otherwise.
    void actions.reveal();
    launchTimer = window.setTimeout(() => {
      launchTimer = 0;
      // Only the live hover state counts. The last pointer position can be stale by now.
      if (pinned || !isOpen() || frame.matches(":hover")) return;
      closeNow();
      hoverLatch = false;
    }, LAUNCH_MS);
  }

  function endLaunch(): void {
    window.clearTimeout(launchTimer);
    launchTimer = 0;
    card.classList.remove("launching");
  }

  function openPinned(): void {
    pinned = true;
    hoverLatch = false;
    window.clearTimeout(hoverTimer);
    window.clearTimeout(concealTimer);
    dot.setAttribute("aria-expanded", "true");
    void actions.reveal();
  }

  function closeNow(): void {
    endLaunch();
    pinned = false;
    hoverLatch = stillInside();
    window.clearTimeout(hoverTimer);
    window.clearTimeout(concealTimer);
    dot.setAttribute("aria-expanded", "false");
    void actions.conceal();
  }

  function armHover(): void {
    window.clearTimeout(hoverTimer);
    if (hoverLatch || pinned || frame.dataset.dragging === "true" || frame.dataset.pressed === "true") return;
    if (isOpen()) return;
    hoverTimer = window.setTimeout(() => {
      if (hoverLatch || pinned || frame.dataset.dragging === "true" || frame.dataset.pressed === "true") return;
      if (isOpen() || (!frame.matches(":hover") && !stillInside())) return;
      dot.setAttribute("aria-expanded", "true");
      void actions.reveal();
    }, HOVER_OPEN_MS);
  }

  function readPlace(): { x: number; y: number } {
    const styles = document.body.style;
    const rawX = styles.getPropertyValue("--place-x") || getComputedStyle(document.body).getPropertyValue("--place-x");
    const rawY = styles.getPropertyValue("--place-y") || getComputedStyle(document.body).getPropertyValue("--place-y");
    const x = Number(rawX);
    const y = Number(rawY);
    return { x: Number.isFinite(x) ? x : 0.72, y: Number.isFinite(y) ? y : 0.2 };
  }

  function writePlace(x: number, y: number): { x: number; y: number } {
    const px = Math.min(1, Math.max(0, x));
    const py = Math.min(1, Math.max(0, y));
    document.body.style.setProperty("--place-x", String(px));
    document.body.style.setProperty("--place-y", String(py));
    document.body.dataset.flipX = px > 0.55 ? "true" : "false";
    document.body.dataset.flipY = py > 0.62 ? "true" : "false";
    return { x: px, y: py };
  }

  function wireDrag(handle: HTMLElement, header: boolean): void {
    handle.addEventListener("pointerdown", (event) => {
      setGrabbing(false);
      if (event.button !== 0) return;
      if (header && event.target !== handle && !(event.target as Element).classList?.contains("brand")) return;
      window.clearTimeout(hoverTimer);
      const originX = event.clientX;
      const originY = event.clientY;
      const origin = readPlace();
      let dragged = false;
      let placed = origin;
      handle.dataset.dragged = "false";
      frame.dataset.pressed = "true";
      // On the document, because a refresh can redraw the header mid-press.
      const stop = () => {
        document.removeEventListener("pointermove", move);
        document.removeEventListener("pointerup", up);
        document.removeEventListener("pointercancel", up);
      };
      const move = (next: PointerEvent) => {
        const dx = next.clientX - originX;
        const dy = next.clientY - originY;
        if (dx * dx + dy * dy <= DRAG_PX * DRAG_PX) return;
        if (!dragged) {
          dragged = true;
          handle.dataset.dragged = "true";
          frame.dataset.dragging = "true";
          window.clearTimeout(hoverTimer);
          window.clearTimeout(concealTimer);
          setGrabbing(true);
          if (!preview) {
            stop();
            frame.dataset.dragging = "false";
            frame.dataset.pressed = "false";
            void actions.dragBar();
            return;
          }
        }
        if (!preview) return;
        const spanX = Math.max(1, window.innerWidth - INSET * 2 - ANCHOR);
        const spanY = Math.max(1, window.innerHeight - INSET * 2 - ANCHOR);
        placed = writePlace(origin.x + dx / spanX, origin.y + dy / spanY);
      };
      const up = () => {
        stop();
        setGrabbing(false);
        frame.dataset.dragging = "false";
        frame.dataset.pressed = "false";
        handle.dataset.dragged = dragged ? "true" : "false";
        if (dragged && preview) void actions.place(placed.x, placed.y);
        if (frame.matches(":hover") || stillInside()) {
          window.clearTimeout(concealTimer);
        } else if (!pinned && !launchTimer && isOpen()) {
          window.clearTimeout(concealTimer);
          concealTimer = window.setTimeout(() => {
            if (pinned || frame.dataset.dragging === "true" || frame.matches(":hover")) return;
            dot.setAttribute("aria-expanded", "false");
            void actions.conceal();
          }, LEAVE_MS);
        }
      };
      document.addEventListener("pointermove", move);
      document.addEventListener("pointerup", up);
      document.addEventListener("pointercancel", up);
      try {
        // Capture on the pressed element, so a click on the brand still reaches it.
        (event.target as Element).setPointerCapture(event.pointerId);
      } catch {
        // A pointer that is already gone still gets the move and up listeners.
      }
    });
  }

  return { update: paint };
}
