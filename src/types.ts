/** Snapshot shape. Field names match the Rust `Snapshot` serde output. */

export type ServiceId = "claude" | "openai" | "gemini" | "grok" | "copilot" | "cursor" | "kimi" | "muse" | "replit";
export type AccountKind = "cli" | "web";
export type Dock = "top" | "taskbar" | "float";
export type FloatEdge = "bottom" | "left" | "right";
export type Tone = "unknown" | "critical" | "low" | "ok";
export type ReadingSource = "demo" | "cache" | "none";
export type ReadingStatus = "live" | "unknown";
export type NoticeKind = "freeReset" | "bankedReset" | "boost" | "announced";
export type NoticeSource = "official" | "tracker";

export interface Notice {
  kind: NoticeKind;
  source: NoticeSource;
  bar: string;
  detail: string;
  untilMs: number | null;
}

export interface AccountView {
  id: string;
  service: ServiceId;
  shortName: string;
  groupName: string;
  productName: string;
  label: string;
  kind: AccountKind;
  kindLabel: string;
  remainingPct: number | null;
  resetsAtMs: number | null;
  windowLabel: string | null;
  secondary: string | null;
  tone: Tone;
  status: ReadingStatus;
  source: ReadingSource;
  note: string;
  hasCredential: boolean;
  preferred: boolean;
  mostRoom: boolean;
  onBar: boolean;
  actionLabel: string;
  openUrl: string;
  sessionPath: string | null;
  notices: Notice[];
  /** Only links to a usage page, labelled "Check on web". Never has a percentage. */
  webOnly: boolean;
  /** When the percentage was last updated at its source. */
  updatedAtMs: number | null;
}

export interface BarChip {
  accountId: string;
  shortName: string;
  accountLabel: string;
  remainingPct: number | null;
  resetsAtMs: number | null;
  tone: Tone;
  notice: string | null;
  noticeDetail: string | null;
}

export interface Recommendation {
  accountId: string;
  label: string;
  productName: string;
  kindLabel: string;
  remainingPct: number;
  windowLabel: string | null;
  resetsAtMs: number | null;
  actionLabel: string;
}

export interface GroupView {
  service: ServiceId;
  name: string;
  accounts: AccountView[];
}

export interface Snapshot {
  /** Rises with every snapshot taken. A lower one arrived late. */
  revision: number;
  groups: GroupView[];
  bar: BarChip[];
  recommendation: Recommendation | null;
  demoMode: boolean;
  dock: Dock;
  autoHide: boolean;
  floatEdge: FloatEdge;
  floatAlong: number;
  placeX: number;
  placeY: number;
  revealed: boolean;
  /** Rises on the first start and on every repeat launch. */
  launches: number;
  refreshedAtMs: number;
  refreshSecs: number;
  quotaLine: string;
  worstTone: Tone;
  notices: Notice[];
  announcements: boolean;
  announcementsAtMs: number | null;
}

export interface NewAccount {
  service: ServiceId;
  label: string;
  kind: AccountKind;
  sessionPath: string | null;
  secret: string | null;
}
