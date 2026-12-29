//! Shared types for accounts, limits, and the view the UI renders.
//!
//! Percentages in the UI are derived from the binding window: the limit
//! with the least remaining fraction. A weekly cap at 61% does not matter
//! while the 5-hour window is at 28%.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// One sentence, owned here so the bar and the panel cannot drift apart.
pub const QUOTA_LINE: &str =
    "Refresh reads local caches only. It does not spend quota.";

pub const MIN_REFRESH_SECS: u64 = 15;
pub const MAX_REFRESH_SECS: u64 = 3600;
pub const DEFAULT_REFRESH_SECS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServiceId {
    Claude,
    Openai,
    Gemini,
    Grok,
    Copilot,
    Cursor,
    Kimi,
    Muse,
    Replit,
}

impl ServiceId {
    pub const ALL: [ServiceId; 9] = [
        ServiceId::Claude,
        ServiceId::Openai,
        ServiceId::Gemini,
        ServiceId::Grok,
        ServiceId::Copilot,
        ServiceId::Cursor,
        ServiceId::Kimi,
        ServiceId::Muse,
        ServiceId::Replit,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Openai => "openai",
            Self::Gemini => "gemini",
            Self::Grok => "grok",
            Self::Copilot => "copilot",
            Self::Cursor => "cursor",
            Self::Kimi => "kimi",
            Self::Muse => "muse",
            Self::Replit => "replit",
        }
    }

    /// Name used on the bar. One label per service, even when several accounts exist.
    /// Coding tools win: Claude Code, Codex, Antigravity, Grok.
    pub fn short_name(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Openai => "Codex",
            Self::Gemini => "Antigravity",
            Self::Grok => "Grok",
            Self::Copilot => "GitHub Copilot",
            Self::Cursor => "Cursor",
            Self::Kimi => "Kimi Code",
            Self::Muse => "Muse Code",
            Self::Replit => "Replit",
        }
    }

    pub fn group_name(self) -> &'static str {
        self.short_name()
    }

    /// CLI is the coding tool. Web is a leftover chat account and stays named as chat.
    pub fn product_name(self, kind: AccountKind) -> &'static str {
        match (self, kind) {
            (Self::Openai, AccountKind::Web) => "ChatGPT",
            (Self::Claude, AccountKind::Web) => "Claude",
            (Self::Gemini, AccountKind::Web) => "Gemini",
            _ => self.short_name(),
        }
    }

    /// Where Open and Switch send the system browser.
    /// Kept in sync with `src/urls.ts`.
    pub fn open_url(self, kind: AccountKind) -> &'static str {
        match (self, kind) {
            (Self::Openai, AccountKind::Cli) => "https://chatgpt.com/codex",
            (Self::Openai, AccountKind::Web) => "https://chatgpt.com/",
            (Self::Claude, AccountKind::Cli) => "https://claude.ai/code",
            (Self::Claude, AccountKind::Web) => "https://claude.ai/new",
            (Self::Gemini, AccountKind::Cli) => "https://antigravity.google/",
            (Self::Gemini, AccountKind::Web) => "https://gemini.google.com/app",
            (Self::Grok, _) => "https://grok.com/",
            (Self::Copilot, _) => "https://github.com/settings/copilot",
            (Self::Cursor, _) => "https://cursor.com/dashboard",
            (Self::Kimi, _) => "https://www.kimi.com/code",
            (Self::Muse, _) => "https://dev.meta.ai/",
            (Self::Replit, _) => "https://replit.com/usage",
        }
    }

    /// Usage is only on a web page. The row links to it and never shows a percentage.
    pub fn web_only(self) -> bool {
        self == Self::Replit
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    /// A local CLI session. Leeway may notice the session directory.
    /// It does not launch the CLI and does not read token files.
    Cli,
    /// A browser account with no local session directory.
    Web,
}

impl AccountKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cli => "CLI",
            Self::Web => "Web",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dock {
    /// Old configs used this for the monitor origin. It is rewritten to
    /// [`Dock::Taskbar`] on load so the bar does not cover the tab strip.
    Top,
    /// In the work area, against the taskbar: under a top taskbar, above a bottom one.
    Taskbar,
    /// A shorter bar. Dragging pins it to the bottom or to either side.
    Float,
}

impl Default for Dock {
    fn default() -> Self {
        Self::Taskbar
    }
}

/// Where a floating bar sticks after a drag. The top edge is not a pin:
/// that strip belongs to the window under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FloatEdge {
    Bottom,
    Left,
    Right,
}

impl Default for FloatEdge {
    fn default() -> Self {
        Self::Bottom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Unknown,
    Critical,
    Low,
    Ok,
}

impl Tone {
    pub fn from_ratio(ratio: Option<f64>) -> Self {
        match ratio {
            None => Self::Unknown,
            Some(ratio) if ratio < 0.30 => Self::Critical,
            Some(ratio) if ratio < 0.50 => Self::Low,
            Some(_) => Self::Ok,
        }
    }

    /// The tone that should win a "worst of" reduction. Unknown is not worse than critical.
    pub fn severity(self) -> u8 {
        match self {
            Self::Critical => 3,
            Self::Low => 2,
            Self::Ok => 1,
            Self::Unknown => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReadingSource {
    Demo,
    Cache,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReadingStatus {
    Live,
    Unknown,
}

/// A temporary credit, a banked reset, or an announced boost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoticeKind {
    /// A full reset the account can use now, including one that landed off schedule.
    FreeReset,
    /// A reset credited to the account that applies only when it is used.
    BankedReset,
    /// A temporary multiplier, such as a doubled weekly window.
    Boost,
    /// A public announcement that a provider reset or will reset a group of accounts.
    Announced,
}

impl NoticeKind {
    pub fn rank(self) -> u8 {
        match self {
            Self::FreeReset => 0,
            Self::BankedReset => 1,
            Self::Boost => 2,
            Self::Announced => 3,
        }
    }
}

/// Where a notice was read. Official cache data wins over a public tracker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoticeSource {
    Official,
    Tracker,
}

impl NoticeSource {
    pub fn rank(self) -> u8 {
        match self {
            Self::Official => 0,
            Self::Tracker => 1,
        }
    }
}

/// Internal notice, before the service name is applied to the sentence.
#[derive(Debug, Clone, PartialEq)]
pub struct CapacityNotice {
    pub kind: NoticeKind,
    pub source: NoticeSource,
    pub bar: String,
    pub detail: String,
    pub until_ms: Option<i64>,
}

/// Notice the bar and the panel render.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticeView {
    pub kind: NoticeKind,
    pub source: NoticeSource,
    pub bar: String,
    pub detail: String,
    pub until_ms: Option<i64>,
}

/// A single limit window. `remaining` is a fraction still available, 0.0 to 1.0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitWindow {
    pub label: String,
    pub remaining: f64,
    pub resets_in_secs: Option<u64>,
}

/// What a provider knows after a cache-only read.
#[derive(Debug, Clone, PartialEq)]
pub struct CapacityReading {
    pub windows: Vec<LimitWindow>,
    pub note: String,
    pub source: ReadingSource,
    pub notices: Vec<CapacityNotice>,
    /// When the numbers were written down, not when Leeway read them.
    pub updated_at_ms: Option<i64>,
}

/// Account as stored on disk. Secrets are not in this struct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredAccount {
    pub id: String,
    pub service: ServiceId,
    pub label: String,
    pub kind: AccountKind,
    pub session_path: Option<String>,
    /// True when a secret was written to the OS credential store.
    /// Refresh does not consult this flag to decide whether to make a network call,
    /// because refresh never makes one.
    pub has_credential: bool,
    /// Set when the account was found from a local CLI home, so removal can stay removed.
    pub discovery_key: Option<String>,
}

/// An account plus the reading for this refresh, before presentation.
#[derive(Debug, Clone)]
pub struct RawAccount {
    pub id: String,
    pub service: ServiceId,
    pub label: String,
    pub kind: AccountKind,
    pub session_path: Option<String>,
    pub has_credential: bool,
    pub reading: Option<CapacityReading>,
}

impl RawAccount {
    pub fn from_stored(account: &StoredAccount, reading: Option<CapacityReading>) -> Self {
        Self {
            id: account.id.clone(),
            service: account.service,
            label: account.label.clone(),
            kind: account.kind,
            session_path: account.session_path.clone(),
            has_credential: account.has_credential,
            reading,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub service: ServiceId,
    pub short_name: String,
    pub group_name: String,
    pub product_name: String,
    pub label: String,
    pub kind: AccountKind,
    pub kind_label: String,
    pub remaining_pct: Option<u8>,
    pub resets_at_ms: Option<i64>,
    pub window_label: Option<String>,
    pub secondary: Option<String>,
    pub tone: Tone,
    pub status: ReadingStatus,
    pub source: ReadingSource,
    pub note: String,
    pub has_credential: bool,
    pub preferred: bool,
    pub most_room: bool,
    pub on_bar: bool,
    pub action_label: String,
    pub open_url: String,
    pub session_path: Option<String>,
    pub notices: Vec<NoticeView>,
    /// True for a row that only links to a usage page, labelled "Check on web".
    pub web_only: bool,
    /// When the percentage was last updated at its source. None without a percentage.
    pub updated_at_ms: Option<i64>,
}

impl AccountView {
    pub fn has_own_row(&self) -> bool {
        self.remaining_pct.is_some() || self.web_only
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarChip {
    pub account_id: String,
    pub short_name: String,
    pub account_label: String,
    pub remaining_pct: Option<u8>,
    pub resets_at_ms: Option<i64>,
    pub tone: Tone,
    /// Short tags, for example "Free reset · Weekly ×2".
    pub notice: Option<String>,
    /// Full sentences for the tooltip, for example "Claude free reset available".
    pub notice_detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub account_id: String,
    pub label: String,
    pub product_name: String,
    pub kind_label: String,
    pub remaining_pct: u8,
    pub window_label: Option<String>,
    pub resets_at_ms: Option<i64>,
    pub action_label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupView {
    pub service: ServiceId,
    pub name: String,
    pub accounts: Vec<AccountView>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Rises with every snapshot taken, so the page can ignore one that arrives late.
    pub revision: u64,
    pub groups: Vec<GroupView>,
    pub bar: Vec<BarChip>,
    pub recommendation: Option<Recommendation>,
    pub demo_mode: bool,
    pub dock: Dock,
    pub auto_hide: bool,
    pub float_edge: FloatEdge,
    /// 0 at the start of the pinned edge, 1 at the end.
    pub float_along: f64,
    /// Anchor of the idle control in the work area, 0–1. The idle window is a small soft square.
    pub place_x: f64,
    pub place_y: f64,
    /// True while the compact card is open.
    pub revealed: bool,
    /// How many times Leeway was launched while this process ran, the first start included.
    pub launches: u32,
    pub refreshed_at_ms: i64,
    pub refresh_secs: u64,
    pub quota_line: String,
    pub worst_tone: Tone,
    /// Headline notices, official first, with tracker lines only as fallback.
    pub notices: Vec<NoticeView>,
    pub announcements: bool,
    pub announcements_at_ms: Option<i64>,
}

impl Snapshot {
    /// Lines the card needs: one per account with a number or a web link, plus one for all the
    /// rest together. Keep in step with `cardRows` in `src/format.ts`.
    pub fn card_rows(&self) -> usize {
        let accounts = || self.groups.iter().flat_map(|group| group.accounts.iter());
        let shown = accounts().filter(|account| account.has_own_row()).count();
        shown + usize::from(shown < accounts().count())
    }

    pub fn find(&self, id: &str) -> Option<&AccountView> {
        self.groups
            .iter()
            .flat_map(|group| group.accounts.iter())
            .find(|account| account.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "default_demo")]
    pub demo_mode: bool,
    #[serde(default)]
    pub dock: Dock,
    /// Collapse the bar to a thin edge until the pointer is over it.
    #[serde(default)]
    pub auto_hide: bool,
    #[serde(default)]
    pub float_edge: FloatEdge,
    #[serde(default = "default_along")]
    pub float_along: f64,
    /// Horizontal anchor of the dot, 0 at the left of the work area.
    #[serde(default = "default_place_x")]
    pub place_x: f64,
    /// Vertical anchor of the dot, 0 at the top of the work area.
    #[serde(default = "default_place_y")]
    pub place_y: f64,
    #[serde(default = "default_refresh")]
    pub refresh_secs: u64,
    #[serde(default)]
    pub accounts: Vec<StoredAccount>,
    #[serde(default)]
    pub preferred: HashMap<ServiceId, String>,
    /// Discovery keys the user removed. Refresh will not add them back.
    #[serde(default)]
    pub suppressed_discovery: Vec<String>,
    /// Public reset trackers. Separate from refresh, and off by choice.
    /// Official cache notices still show when this is false.
    #[serde(default = "default_announcements")]
    pub announcements: bool,
}

fn default_demo() -> bool {
    true
}

fn default_refresh() -> u64 {
    DEFAULT_REFRESH_SECS
}

fn default_announcements() -> bool {
    true
}

fn default_along() -> f64 {
    0.5
}

pub(crate) fn default_place_x() -> f64 {
    0.92
}

pub(crate) fn default_place_y() -> f64 {
    0.5
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            demo_mode: true,
            dock: Dock::Taskbar,
            auto_hide: false,
            float_edge: FloatEdge::Bottom,
            float_along: 0.5,
            place_x: default_place_x(),
            place_y: default_place_y(),
            refresh_secs: DEFAULT_REFRESH_SECS,
            accounts: Vec::new(),
            preferred: HashMap::new(),
            suppressed_discovery: Vec::new(),
            announcements: true,
        }
    }
}

pub fn clamp_refresh(secs: u64) -> u64 {
    secs.clamp(MIN_REFRESH_SECS, MAX_REFRESH_SECS)
}

pub fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub fn percent(ratio: f64) -> u8 {
    (ratio.clamp(0.0, 1.0) * 100.0).round() as u8
}

/// Compact reset label. Minutes under an hour stay bare (`55m`).
/// Longer windows zero-pad the minutes (`3h 04m`) so the bar does not jitter in width.
pub fn format_resets(secs: u64) -> String {
    if secs < 60 {
        return format!("{secs}s");
    }
    let minutes = secs / 60;
    if minutes < 60 {
        return format!("{minutes}m");
    }
    let hours = minutes / 60;
    let mins = minutes % 60;
    if hours < 48 {
        return format!("{hours}h {mins:02}m");
    }
    let days = hours / 24;
    let rem_h = hours % 24;
    if rem_h == 0 {
        format!("{days}d")
    } else {
        format!("{days}d {rem_h}h")
    }
}

pub fn window_phrase(label: &str) -> String {
    let lower = label.to_lowercase();
    if lower.contains("window") || lower.contains("session") {
        label.to_string()
    } else {
        format!("{label} window")
    }
}

/// Demo timers wrap so a long-lived preview does not sit on `0s`.
pub fn ticking(base_secs: u64, elapsed_secs: u64) -> u64 {
    if base_secs == 0 {
        return 0;
    }
    let into = elapsed_secs % base_secs;
    if into == 0 {
        base_secs
    } else {
        base_secs - into
    }
}

pub fn clean_label(input: &str) -> Result<String, String> {
    let label: String = input.chars().filter(|c| !c.is_control()).collect();
    let label = label.trim().to_string();
    let count = label.chars().count();
    if count == 0 || count > 48 {
        return Err("Label must be 1–48 characters.".into());
    }
    Ok(label)
}

pub fn clean_secret(input: Option<String>) -> Result<Option<String>, String> {
    let Some(secret) = input else {
        return Ok(None);
    };
    if secret.chars().any(|c| c.is_control()) {
        return Err("The secret cannot contain control characters.".into());
    }
    if secret.is_empty() {
        return Ok(None);
    }
    if secret.chars().count() > 4096 {
        return Err("That secret is longer than Leeway will store.".into());
    }
    Ok(Some(secret))
}

pub fn clean_path(input: Option<String>) -> Result<Option<String>, String> {
    let Some(path) = input else {
        return Ok(None);
    };
    let path = path.trim().to_string();
    if path.is_empty() {
        return Ok(None);
    }
    if path.chars().count() > 260 || path.chars().any(|c| c.is_control()) {
        return Err("Session path looks wrong.".into());
    }
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_labels_match_the_bar() {
        assert_eq!(format_resets(0), "0s");
        assert_eq!(format_resets(59), "59s");
        assert_eq!(format_resets(60), "1m");
        assert_eq!(format_resets(3300), "55m");
        assert_eq!(format_resets(4320), "1h 12m");
        assert_eq!(format_resets(11040), "3h 04m");
        assert_eq!(format_resets(273600), "3d 4h");
    }

    #[test]
    fn ticking_wraps_without_landing_on_zero() {
        assert_eq!(ticking(4320, 0), 4320);
        assert_eq!(ticking(4320, 10), 4310);
        assert_eq!(ticking(4320, 4320), 4320);
        assert_eq!(ticking(4320, 4321), 4319);
    }

    #[test]
    fn tone_thresholds() {
        assert_eq!(Tone::from_ratio(Some(0.28)), Tone::Critical);
        assert_eq!(Tone::from_ratio(Some(0.45)), Tone::Low);
        assert_eq!(Tone::from_ratio(Some(0.54)), Tone::Ok);
        assert_eq!(Tone::from_ratio(None), Tone::Unknown);
    }
}
