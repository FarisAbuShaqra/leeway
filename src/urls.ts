import type { AccountKind, ServiceId } from "./types";

/**
 * Open targets. Keep in sync with `ServiceId::open_url` in
 * `src-tauri/src/models.rs`.
 */
export function openUrl(service: ServiceId, kind: AccountKind): string {
  if (service === "openai" && kind === "cli") return "https://chatgpt.com/codex";
  if (service === "openai") return "https://chatgpt.com/";
  if (service === "claude" && kind === "cli") return "https://claude.ai/code";
  if (service === "claude") return "https://claude.ai/new";
  if (service === "gemini" && kind === "cli") return "https://antigravity.google/";
  if (service === "gemini") return "https://gemini.google.com/app";
  if (service === "copilot") return "https://github.com/settings/copilot";
  if (service === "cursor") return "https://cursor.com/dashboard";
  if (service === "kimi") return "https://www.kimi.com/code";
  if (service === "muse") return "https://dev.meta.ai/";
  if (service === "replit") return "https://replit.com/usage";
  return "https://grok.com/";
}

export function shortName(service: ServiceId): string {
  if (service === "openai") return "Codex";
  if (service === "claude") return "Claude Code";
  if (service === "gemini") return "Antigravity";
  if (service === "copilot") return "GitHub Copilot";
  if (service === "cursor") return "Cursor";
  if (service === "kimi") return "Kimi Code";
  if (service === "muse") return "Muse Code";
  if (service === "replit") return "Replit";
  return "Grok";
}

export function groupName(service: ServiceId): string {
  return shortName(service);
}

export function productName(service: ServiceId, kind: AccountKind): string {
  if (kind === "web") {
    if (service === "openai") return "ChatGPT";
    if (service === "claude") return "Claude";
    if (service === "gemini") return "Gemini";
  }
  return shortName(service);
}

export function kindLabel(kind: AccountKind): string {
  return kind === "cli" ? "CLI" : "Web";
}

export const SERVICE_ORDER: ServiceId[] = ["claude", "openai", "gemini", "grok", "copilot", "cursor", "kimi", "muse", "replit"];

/** Offered in the add form. The other tools are only ever found, never added by hand. */
export const ADDABLE: ServiceId[] = ["claude", "openai", "gemini", "grok", "replit"];

/** Usage is only on a web page. Keep in step with `web_only` in `models.rs`. */
export function webOnly(service: ServiceId): boolean {
  return service === "replit";
}
