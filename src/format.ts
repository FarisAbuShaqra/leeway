import type { AccountView, Snapshot, Tone } from "./types";

/** Keep in step with `format_resets` in `src-tauri/src/models.rs`. */
export function formatResets(secs: number): string {
  const whole = Math.max(0, Math.floor(secs));
  if (whole < 60) return `${whole}s`;
  const minutes = Math.floor(whole / 60);
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  const mins = minutes % 60;
  if (hours < 48) return `${hours}h ${String(mins).padStart(2, "0")}m`;
  const days = Math.floor(hours / 24);
  const rem = hours % 24;
  return rem === 0 ? `${days}d` : `${days}d ${rem}h`;
}

export function formatAgo(thenMs: number, nowMs = Date.now()): string {
  const secs = Math.max(0, Math.round((nowMs - thenMs) / 1000));
  if (secs < 5) return "just now";
  if (secs < 60) return `${secs}s ago`;
  const minutes = Math.floor(secs / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 48) return `${hours}h ago`;
  return `${Math.floor(hours / 24)}d ago`;
}

/** Accounts without a number or a web link share one line. Keep in step with `has_own_row` in `src-tauri/src/models.rs`. */
export function hasOwnRow(account: AccountView): boolean {
  return account.remainingPct != null || account.webOnly;
}

export function cardRows(snapshot: Snapshot): number {
  const accounts = snapshot.groups.flatMap((group) => group.accounts);
  const shown = accounts.filter(hasOwnRow).length;
  return shown + (shown < accounts.length ? 1 : 0);
}

export function ticking(baseSecs: number, elapsedSecs: number): number {
  if (baseSecs === 0) return 0;
  const into = elapsedSecs % baseSecs;
  return into === 0 ? baseSecs : baseSecs - into;
}

export function percent(ratio: number): number {
  return Math.round(Math.min(1, Math.max(0, ratio)) * 100);
}

export function toneOf(ratio: number | null): Tone {
  if (ratio == null || Number.isNaN(ratio)) return "unknown";
  if (ratio < 0.3) return "critical";
  if (ratio < 0.5) return "low";
  return "ok";
}

export function windowPhrase(label: string): string {
  const lower = label.toLowerCase();
  if (lower.includes("window") || lower.includes("session")) return label;
  return `${label} window`;
}

export function applyTicks(root: ParentNode, nowMs = Date.now()): void {
  root.querySelectorAll<HTMLElement>("[data-resets-at]").forEach((el) => {
    const at = Number(el.dataset.resetsAt);
    if (!Number.isFinite(at)) return;
    const secs = Math.max(0, Math.round((at - nowMs) / 1000));
    el.textContent = formatResets(secs);
  });
  root.querySelectorAll<HTMLElement>("[data-ago]").forEach((el) => {
    const at = Number(el.dataset.ago);
    if (!Number.isFinite(at)) return;
    el.textContent = formatAgo(at, nowMs);
  });
}
