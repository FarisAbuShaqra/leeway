/**
 * Browser stand-in for the Rust snapshot. Numbers and phrases match
 * `src-tauri/src/providers/fixtures.rs`. The desktop app is the source of truth.
 */

import { percent, ticking, toneOf, windowPhrase } from "./format";
import type {
  AccountKind,
  AccountView,
  BarChip,
  Dock,
  FloatEdge,
  GroupView,
  NewAccount,
  Notice,
  NoticeKind,
  ReadingSource,
  Recommendation,
  ServiceId,
  Snapshot,
} from "./types";
import { groupName, kindLabel, openUrl, productName, SERVICE_ORDER, shortName, webOnly } from "./urls";

export const QUOTA_LINE = "Refresh reads local caches only. It does not spend quota.";

const UNKNOWN_NOTE = "No local cache yet. Refresh will not call the API.";
const PREVIEW_SECRET = "The preview does not store secrets. Run the desktop app to write Windows Credential Manager.";

interface Draft {
  id: string;
  service: ServiceId;
  label: string;
  kind: AccountKind;
  sessionPath: string | null;
  hasCredential: boolean;
  windows: Array<{ label: string; remaining: number; resetsInSecs: number | null }>;
  note: string;
  source: ReadingSource;
  notices: Notice[];
  updatedMinsAgo: number | null;
}

interface PreviewState {
  revision: number;
  demoMode: boolean;
  dock: Dock;
  autoHide: boolean;
  floatEdge: FloatEdge;
  floatAlong: number;
  placeX: number;
  placeY: number;
  revealed: boolean;
  launches: number;
  announcements: boolean;
  refreshSecs: number;
  startedMs: number;
  accounts: Draft[];
  preferred: Partial<Record<ServiceId, string>>;
  refreshedAtMs: number;
}

const state: PreviewState = {
  revision: 0,
  demoMode: true,
  dock: "taskbar",
  autoHide: false,
  floatEdge: "bottom",
  floatAlong: 0.5,
  placeX: 0.72,
  placeY: 0.2,
  revealed: true,
  launches: 1,
  announcements: true,
  refreshSecs: 60,
  startedMs: Date.now(),
  accounts: [],
  preferred: {},
  refreshedAtMs: Date.now(),
};

export function previewSnapshot(): Snapshot {
  state.refreshedAtMs = Date.now();
  state.revision += 1;
  const elapsed = Math.floor((state.refreshedAtMs - state.startedMs) / 1000);
  const drafts = [...(state.demoMode ? demoDrafts(elapsed) : []), ...state.accounts];
  return assemble(drafts, state);
}

export function previewSetDock(dock: Dock): Snapshot {
  state.dock = dock === "top" ? "taskbar" : dock;
  if (state.autoHide) state.revealed = false;
  return previewSnapshot();
}

export function previewSetAutoHide(enabled: boolean): Snapshot {
  state.autoHide = enabled;
  state.revealed = !enabled;
  return previewSnapshot();
}

export function previewPin(edge: FloatEdge, along: number): Snapshot {
  if (!Number.isFinite(along)) return previewSnapshot();
  state.dock = "float";
  state.floatEdge = edge;
  state.floatAlong = Math.min(1, Math.max(0, along));
  return previewSnapshot();
}

export function previewPlace(x: number, y: number): Snapshot {
  if (!Number.isFinite(x) || !Number.isFinite(y)) return previewSnapshot();
  state.placeX = Math.min(1, Math.max(0, x));
  state.placeY = Math.min(1, Math.max(0, y));
  return previewSnapshot();
}

export function previewLaunch(): Snapshot {
  state.launches += 1;
  state.revealed = true;
  return previewSnapshot();
}

export function previewReveal(): void {
  state.revealed = true;
}

export function previewConceal(): void {
  state.revealed = false;
}

export function previewRefresh(): Snapshot {
  return previewSnapshot();
}

export function previewSetDemo(enabled: boolean): Snapshot {
  state.demoMode = enabled;
  return previewSnapshot();
}

export function previewSetAnnouncements(enabled: boolean): Snapshot {
  state.announcements = enabled;
  return previewSnapshot();
}

export function previewActivate(id: string): Snapshot {
  const snapshot = previewSnapshot();
  const account = findAccount(snapshot, id);
  if (!account) throw new Error("That account is not in the list.");
  const opened = window.open(account.openUrl, "_blank", "noopener");
  if (!opened) throw new Error("The browser did not open the page.");
  state.preferred[account.service] = id;
  return previewSnapshot();
}

export function previewAdd(account: NewAccount): Snapshot {
  if (account.secret && account.secret.length > 0) throw new Error(PREVIEW_SECRET);
  if (state.accounts.length >= 24) throw new Error("Leeway keeps this list small. Remove one first.");
  const link = webOnly(account.service);
  const label = cleanLabel(link && !account.label.trim() ? "Web" : account.label);
  const sessionPath = link ? null : cleanPath(account.sessionPath);
  state.accounts.push({
    id: `${account.service}-${Date.now()}`,
    service: account.service,
    label,
    kind: link ? "web" : account.kind,
    sessionPath,
    hasCredential: false,
    windows: [],
    note: "",
    source: "none",
    notices: [],
    updatedMinsAgo: null,
  });
  return previewSnapshot();
}

export function previewRemove(id: string): Snapshot {
  const index = state.accounts.findIndex((account) => account.id === id);
  if (index < 0) {
    if (id.startsWith("demo-")) throw new Error("Demo accounts stay until you turn the demo off.");
    throw new Error("No account with that id.");
  }
  state.accounts.splice(index, 1);
  for (const service of SERVICE_ORDER) {
    if (state.preferred[service] === id) delete state.preferred[service];
  }
  return previewSnapshot();
}

function demoDrafts(elapsed: number): Draft[] {
  const notice = (
    kind: NoticeKind,
    source: Notice["source"],
    bar: string,
    detail: string,
  ): Notice => ({ kind, source, bar, detail, untilMs: null });
  return [
    draft("demo-claude-work", "claude", "Work", "cli", [
      ["5h", 0.28, ticking(4320, elapsed)],
      ["Weekly", 0.61, ticking(273600, elapsed)],
    ], "5h window is the tight one.", [
      notice("freeReset", "official", "Free reset", "Claude free reset available"),
      notice("boost", "official", "Weekly ×2", "Weekly doubled until Jan 3"),
    ]),
    draft("demo-claude-personal", "claude", "Laptop", "cli", [
      ["5h", 0.81, ticking(14520, elapsed)],
    ], "Widest margin of the set.", []),
    draft("demo-openai-codex", "openai", "Dev", "cli", [
      ["5h", 0.7, ticking(22200, elapsed)],
    ], "Sample Codex CLI session.", []),
    draft("demo-antigravity", "gemini", "Local", "cli", [
      ["session", 0.71, ticking(11040, elapsed)],
    ], "", [
      notice("announced", "tracker", "Reset announced", "Antigravity usage reset announced"),
    ]),
    draft("demo-grok-default", "grok", "Build", "cli", [
      ["session", 0.45, ticking(3300, elapsed)],
    ], "", []),
  ];
}

/** Same ages as `demo_accounts` in `fixtures.rs`. */
const DEMO_AGES: Record<string, number> = {
  "demo-claude-work": 2,
  "demo-claude-personal": 14,
  "demo-openai-codex": 5,
  "demo-antigravity": 31,
  "demo-grok-default": 8,
};

function draft(
  id: string,
  service: ServiceId,
  label: string,
  kind: AccountKind,
  windows: Array<[string, number, number]>,
  note: string,
  notices: Notice[],
): Draft {
  return {
    id,
    service,
    label,
    kind,
    sessionPath: null,
    hasCredential: false,
    windows: windows.map(([name, remaining, resetsInSecs]) => ({ label: name, remaining, resetsInSecs })),
    note,
    source: "demo",
    notices,
    updatedMinsAgo: DEMO_AGES[id] ?? null,
  };
}

function assemble(drafts: Draft[], live: PreviewState): Snapshot {
  const now = live.refreshedAtMs;
  const prepared = drafts.map((item) => prepare(item, live.announcements));
  const preferred = new Map<ServiceId, string>();
  for (const service of SERVICE_ORDER) {
    const id = live.preferred[service];
    if (id && prepared.some((item) => item.draft.service === service && item.draft.id === id)) {
      preferred.set(service, id);
    }
  }

  const barPicks: Array<{ service: ServiceId; id: string }> = [];
  for (const service of SERVICE_ORDER) {
    const members = prepared.filter((item) => item.draft.service === service);
    if (members.length === 0) continue;
    members.sort(compareCritical);
    barPicks.push({ service, id: members[0].draft.id });
  }
  barPicks.sort((left, right) => {
    const a = prepared.find((item) => item.draft.id === left.id)?.ratio ?? null;
    const b = prepared.find((item) => item.draft.id === right.id)?.ratio ?? null;
    return compareRatio(a, b);
  });

  const known = prepared.filter((item) => item.ratio != null);
  known.sort((left, right) => {
    const ratio = (right.ratio ?? 0) - (left.ratio ?? 0);
    if (ratio !== 0) return ratio;
    return (right.resetSecs ?? 0) - (left.resetSecs ?? 0);
  });
  const mostRoomId = known[0]?.draft.id ?? null;

  const groups: GroupView[] = [];
  const bar: BarChip[] = [];
  for (const pick of barPicks) {
    const members = prepared.filter((item) => item.draft.service === pick.service).sort(compareCritical);
    const accounts = members.map((item) =>
      present(item, preferred, item.draft.id === mostRoomId, item.draft.id === pick.id, now),
    );
    const headline = headlineNotices(accounts, 2);
    const account = accounts.find((item) => item.id === pick.id);
    if (account) {
      bar.push({
        accountId: account.id,
        shortName: account.shortName,
        accountLabel: account.label,
        remainingPct: account.remainingPct,
        resetsAtMs: account.resetsAtMs,
        tone: account.tone,
        notice: join(headline.map((notice) => notice.bar)),
        noticeDetail: join(headline.map((notice) => notice.detail)),
      });
    }
    groups.push({ service: pick.service, name: groupName(pick.service), accounts });
  }

  const recommendation: Recommendation | null = mostRoomId
    ? (() => {
        const account = groups.flatMap((group) => group.accounts).find((item) => item.id === mostRoomId);
        if (!account || account.remainingPct == null) return null;
        return {
          accountId: account.id,
          label: account.label,
          productName: account.productName,
          kindLabel: account.kindLabel,
          remainingPct: account.remainingPct,
          windowLabel: account.windowLabel,
          resetsAtMs: account.resetsAtMs,
          actionLabel: account.actionLabel,
        };
      })()
    : null;

  const notices: Notice[] = [];
  for (const group of groups) {
    for (const notice of headlineNotices(group.accounts, 4)) {
      if (notices.some((existing) => existing.detail === notice.detail)) continue;
      notices.push(notice);
      if (notices.length === 4) break;
    }
    if (notices.length === 4) break;
  }

  const worst = bar.map((chip) => chip.tone).sort((a, b) => severity(b) - severity(a))[0] ?? "unknown";

  return {
    revision: live.revision,
    groups,
    bar,
    recommendation,
    demoMode: live.demoMode,
    dock: live.dock === "top" ? "taskbar" : live.dock,
    autoHide: live.autoHide,
    floatEdge: live.floatEdge,
    floatAlong: live.floatAlong,
    placeX: live.placeX,
    placeY: live.placeY,
    revealed: live.revealed,
    launches: live.launches,
    refreshedAtMs: now,
    refreshSecs: live.refreshSecs,
    quotaLine: QUOTA_LINE,
    worstTone: worst,
    notices,
    announcements: live.announcements,
    announcementsAtMs: null,
  };
}

interface Prepared {
  draft: Draft;
  ratio: number | null;
  resetSecs: number | null;
  binding: number | null;
  notices: Notice[];
}

function prepare(draft: Draft, announcements: boolean): Prepared {
  const windows = draft.windows.filter((window) => Number.isFinite(window.remaining));
  let binding: number | null = null;
  windows.forEach((window, index) => {
    if (binding == null || window.remaining < windows[binding].remaining) binding = index;
  });
  const notices = (announcements ? draft.notices : draft.notices.filter((notice) => notice.source !== "tracker"))
    .slice()
    .sort((a, b) => kindRank(a.kind) - kindRank(b.kind));
  return {
    draft,
    ratio: binding == null ? null : windows[binding].remaining,
    resetSecs: binding == null ? null : windows[binding].resetsInSecs,
    binding,
    notices,
  };
}

function present(
  item: Prepared,
  preferred: Map<ServiceId, string>,
  mostRoom: boolean,
  onBar: boolean,
  now: number,
): AccountView {
  const draft = item.draft;
  const windows = draft.windows;
  let remainingPct: number | null = null;
  let resetsAtMs: number | null = null;
  let windowLabel: string | null = null;
  let secondary: string | null = null;
  let note = draft.note;
  let status: AccountView["status"] = "unknown";
  const tone = toneOf(item.ratio);
  if (item.binding != null) {
    const window = windows[item.binding];
    remainingPct = percent(window.remaining);
    windowLabel = windowPhrase(window.label);
    if (window.resetsInSecs != null) resetsAtMs = now + window.resetsInSecs * 1000;
    const others = windows.filter((_, index) => index !== item.binding);
    others.sort((a, b) => a.remaining - b.remaining);
    if (others[0]) secondary = `${others[0].label} ${percent(others[0].remaining)}%`;
    status = "live";
  } else if (!note) {
    note = UNKNOWN_NOTE;
  }
  const preferredId = preferred.get(draft.service);
  return {
    id: draft.id,
    service: draft.service,
    shortName: shortName(draft.service),
    groupName: groupName(draft.service),
    productName: productName(draft.service, draft.kind),
    label: draft.label,
    kind: draft.kind,
    kindLabel: kindLabel(draft.kind),
    remainingPct,
    resetsAtMs,
    windowLabel,
    secondary,
    tone,
    status,
    source: draft.source,
    note,
    hasCredential: draft.hasCredential,
    preferred: preferredId === draft.id,
    mostRoom,
    onBar,
    actionLabel: !preferredId || preferredId === draft.id ? "Open" : "Switch",
    openUrl: openUrl(draft.service, draft.kind),
    sessionPath: draft.sessionPath,
    notices: item.notices,
    webOnly: webOnly(draft.service),
    updatedAtMs: item.binding == null || draft.updatedMinsAgo == null ? null : now - draft.updatedMinsAgo * 60_000,
  };
}

function headlineNotices(accounts: AccountView[], cap: number): Notice[] {
  const all: Notice[] = [];
  for (const account of accounts) {
    for (const notice of account.notices) {
      if (all.some((existing) => existing.detail === notice.detail)) continue;
      all.push(notice);
    }
  }
  const kept = all.filter(
    (notice) =>
      notice.source !== "tracker" ||
      !all.some((other) => other.source === "official" && covers(other.kind, notice.kind)),
  );
  kept.sort((a, b) => kindRank(a.kind) - kindRank(b.kind) || sourceRank(a.source) - sourceRank(b.source));
  return kept.slice(0, cap);
}

function covers(official: NoticeKind, tracker: NoticeKind): boolean {
  if (official === "freeReset" || official === "bankedReset") {
    return tracker === "freeReset" || tracker === "bankedReset" || tracker === "announced";
  }
  return official === tracker;
}

function kindRank(kind: NoticeKind): number {
  if (kind === "freeReset") return 0;
  if (kind === "bankedReset") return 1;
  if (kind === "boost") return 2;
  return 3;
}

function sourceRank(source: Notice["source"]): number {
  return source === "official" ? 0 : 1;
}

function compareCritical(left: Prepared, right: Prepared): number {
  return compareRatio(left.ratio, right.ratio) || left.draft.label.localeCompare(right.draft.label);
}

function compareRatio(left: number | null, right: number | null): number {
  if (left != null && right != null) return left - right;
  if (left != null) return -1;
  if (right != null) return 1;
  return 0;
}

function severity(tone: AccountView["tone"]): number {
  if (tone === "critical") return 3;
  if (tone === "low") return 2;
  if (tone === "ok") return 1;
  return 0;
}

function join(parts: string[]): string | null {
  const text = parts.filter(Boolean).join(" · ");
  return text || null;
}

function findAccount(snapshot: Snapshot, id: string): AccountView | undefined {
  return snapshot.groups.flatMap((group) => group.accounts).find((account) => account.id === id);
}

function cleanLabel(input: string): string {
  const label = input.replace(/[\u0000-\u001f\u007f]/g, "").trim();
  if (label.length === 0 || [...label].length > 48) throw new Error("Label must be 1–48 characters.");
  return label;
}

function cleanPath(input: string | null): string | null {
  if (!input) return null;
  const path = input.trim();
  if (!path) return null;
  if ([...path].length > 260 || /[\u0000-\u001f\u007f]/.test(path)) throw new Error("Session path looks wrong.");
  return path;
}
