//! Provider registry.
//!
//! Adding a service:
//! 1. Add a `ServiceId` variant and its names and URLs in `models.rs`.
//! 2. Add `ServiceId::ALL` entry (same file).
//! 3. Create `providers/<name>.rs` with a type that implements [`UsageProvider`].
//! 4. Register it in [`Registry::builtin`].
//! 5. Add a demo account in `fixtures.rs` and the same numbers in `src/preview.ts`.
//!
//! # Quota
//!
//! [`UsageProvider::read_cached`] is the only refresh path. The default
//! implementation reads JSON files on disk. It does not open a socket.
//! Codex falls back to the limits in its own session logs, see `codex_log`.
//! Credentials are not passed in. Extra credits, banked resets, and boosts
//! are fields in that same file. Public announcement trackers live in
//! `announcements` and are not called from here.

mod claude;
mod codex_log;
mod detect;
pub(crate) mod fixtures;
mod gemini;
mod grok;
mod openai;

pub use fixtures::demo_accounts;

use crate::models::{
    CapacityNotice, CapacityReading, LimitWindow, NoticeKind, NoticeSource, ReadingSource, ServiceId,
    StoredAccount,
};
use crate::notices;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub struct RefreshContext {
    pub cache_dir: PathBuf,
    pub now_ms: i64,
}

pub struct DiscoveredAccount {
    pub key: String,
    pub account: StoredAccount,
}

pub trait UsageProvider: Send + Sync {
    fn id(&self) -> ServiceId;

    /// Notice a local CLI home. Must not read token files.
    fn discover(&self, home: &Path) -> Vec<DiscoveredAccount> {
        let _ = home;
        Vec::new()
    }

    /// Extra cache files, usually `<session>/leeway-usage.json`.
    fn extra_cache_paths(&self, account: &StoredAccount) -> Vec<PathBuf> {
        let _ = account;
        Vec::new()
    }

    fn read_cached(&self, ctx: &RefreshContext, account: &StoredAccount) -> Option<CapacityReading> {
        self.read_supplied(ctx, account)
    }

    /// A usage file the user supplied. It wins over anything a provider can find itself.
    fn read_supplied(&self, ctx: &RefreshContext, account: &StoredAccount) -> Option<CapacityReading> {
        let mut paths = vec![ctx.cache_dir.join(format!("{}.json", account.id))];
        paths.extend(self.extra_cache_paths(account));
        for path in paths {
            if let Some(reading) = read_cache_file(&path, ctx.now_ms) {
                return Some(reading);
            }
        }
        None
    }
}

pub struct Registry {
    providers: Vec<Box<dyn UsageProvider>>,
}

impl Registry {
    pub fn builtin() -> Self {
        Self {
            providers: vec![
                Box::new(claude::ClaudeProvider),
                Box::new(openai::OpenAiProvider),
                Box::new(gemini::GeminiProvider),
                Box::new(grok::GrokProvider),
                Box::new(detect::COPILOT),
                Box::new(detect::CURSOR),
                Box::new(detect::KIMI),
                Box::new(detect::MUSE),
                Box::new(detect::ReplitProvider),
            ],
        }
    }

    pub fn ids(&self) -> Vec<ServiceId> {
        self.providers.iter().map(|provider| provider.id()).collect()
    }

    pub fn discover_all(&self, home: &Path) -> Vec<DiscoveredAccount> {
        self.providers
            .iter()
            .flat_map(|provider| provider.discover(home))
            .collect()
    }

    pub fn read_cached(
        &self,
        service: ServiceId,
        ctx: &RefreshContext,
        account: &StoredAccount,
    ) -> Option<CapacityReading> {
        self.providers
            .iter()
            .find(|provider| provider.id() == service)
            .and_then(|provider| provider.read_cached(ctx, account))
    }
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

pub fn read_cache_file(path: &Path, now_ms: i64) -> Option<CapacityReading> {
    let text = read_small(path)?;
    let mut reading = read_cache_at(&text, now_ms)?;
    reading.updated_at_ms = modified_ms(path);
    Some(reading)
}

fn modified_ms(path: &Path) -> Option<i64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let since = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(since.as_millis() as i64)
}

/// Parse a usage cache. Unknown fields are ignored and never logged.
/// A window whose `resetsAt` has passed is dropped, because its new value is unknown.
pub fn read_cache_at(text: &str, now_ms: i64) -> Option<CapacityReading> {
    let file: CacheFile = serde_json::from_str(text).ok()?;
    let windows: Vec<LimitWindow> = file
        .windows
        .iter()
        .filter_map(|window| {
            let remaining = window.remaining.or_else(|| window.remaining_pct.map(|pct| pct / 100.0))?;
            if !remaining.is_finite() {
                return None;
            }
            let label = window.label.trim().to_string();
            if label.is_empty() {
                return None;
            }
            let resets_in_secs = match &window.resets_at {
                Some(at) => Some(secs_until(at, now_ms)?),
                None => window.resets_in_secs,
            };
            Some(LimitWindow {
                label,
                remaining: remaining.clamp(0.0, 1.0),
                resets_in_secs,
            })
        })
        .collect();
    let parsed = cache_notices(&file);
    if windows.is_empty() && parsed.is_empty() {
        return None;
    }
    Some(CapacityReading {
        windows,
        note: file.note.unwrap_or_default(),
        source: ReadingSource::Cache,
        notices: parsed,
        updated_at_ms: None,
    })
}

/// Seconds left until a reset. None when it has passed or cannot be read.
fn secs_until(at: &FlexTime, now_ms: i64) -> Option<u64> {
    let left = at.as_ms()?.saturating_sub(now_ms);
    if left <= 0 {
        return None;
    }
    Some((left as u64).div_ceil(1000))
}

fn cache_notices(file: &CacheFile) -> Vec<CapacityNotice> {
    let mut explicit = Vec::new();
    for entry in &file.notices {
        let Some(kind) = notices::kind_from_label(&entry.kind) else {
            continue;
        };
        let until_ms = entry.until.as_ref().and_then(FlexTime::as_ms);
        let built = match kind {
            NoticeKind::FreeReset => notices::free_reset_notice(),
            NoticeKind::BankedReset => notices::banked_notice(entry.credits.unwrap_or(1.0).round().clamp(1.0, 99.0) as u32),
            NoticeKind::Boost => {
                let label = entry
                    .bar
                    .as_deref()
                    .filter(|text| !text.trim().is_empty())
                    .unwrap_or("Weekly");
                let factor = entry.multiplier.unwrap_or(2.0);
                match notices::boost_notice(label, factor, until_ms) {
                    Some(notice) => notice,
                    None => continue,
                }
            }
            NoticeKind::Announced => CapacityNotice {
                kind,
                source: NoticeSource::Official,
                bar: "Reset announced".to_string(),
                detail: "Reset announced".to_string(),
                until_ms,
            },
        };
        let mut notice = built;
        if let Some(bar) = entry.bar.as_deref().map(|text| notices::clip(text, 40)).filter(|text| !text.is_empty()) {
            if kind != NoticeKind::Boost || entry.detail.is_some() {
                notice.bar = bar;
            }
        }
        if let Some(detail) = entry
            .detail
            .as_deref()
            .map(|text| notices::clip(text, 96))
            .filter(|text| !text.is_empty())
        {
            notice.detail = detail;
        }
        notice.source = NoticeSource::Official;
        explicit.push(notice);
    }

    let mut derived = Vec::new();
    let credits = positive_count(file.extra_credits);
    let has_free = explicit.iter().any(|notice| notice.kind == NoticeKind::FreeReset);
    if !has_free && (credits >= 1 || file.full_reset_available) {
        let mut notice = notices::free_reset_notice();
        if credits >= 2 {
            notice.detail = format!("{credits} free resets available");
        }
        derived.push(notice);
    }
    let banked = positive_count(file.banked_resets);
    if banked >= 1 && !explicit.iter().any(|notice| notice.kind == NoticeKind::BankedReset) {
        derived.push(notices::banked_notice(banked));
    }
    let has_boost = explicit.iter().any(|notice| notice.kind == NoticeKind::Boost);
    if !has_boost {
        if let Some(factor) = file.usage_multiplier {
            let label = file.boost_label.as_deref().unwrap_or("Weekly");
            let until_ms = file.boost_until.as_ref().and_then(FlexTime::as_ms);
            if let Some(notice) = notices::boost_notice(label, factor, until_ms) {
                derived.push(notice);
            }
        }
        for window in &file.windows {
            let Some(factor) = window.multiplier else {
                continue;
            };
            let label = window.label.trim();
            let until_ms = window.boost_until.as_ref().and_then(FlexTime::as_ms);
            if let Some(notice) = notices::boost_notice(label, factor, until_ms) {
                if derived.iter().any(|existing| existing.detail == notice.detail) {
                    continue;
                }
                derived.push(notice);
            }
        }
    }
    explicit.extend(derived);
    explicit.truncate(4);
    explicit
}

fn positive_count(value: Option<f64>) -> u32 {
    match value {
        Some(number) if number.is_finite() && number > 0.0 => number.round().clamp(0.0, 99.0) as u32,
        _ => 0,
    }
}

fn read_small(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 1_048_576 {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheFile {
    #[serde(default)]
    windows: Vec<CacheWindow>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    extra_credits: Option<f64>,
    #[serde(default)]
    banked_resets: Option<f64>,
    #[serde(default)]
    full_reset_available: bool,
    #[serde(default)]
    usage_multiplier: Option<f64>,
    #[serde(default)]
    boost_until: Option<FlexTime>,
    #[serde(default)]
    boost_label: Option<String>,
    #[serde(default)]
    notices: Vec<CacheNotice>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheWindow {
    label: String,
    remaining: Option<f64>,
    remaining_pct: Option<f64>,
    resets_in_secs: Option<u64>,
    #[serde(default)]
    resets_at: Option<FlexTime>,
    #[serde(default)]
    multiplier: Option<f64>,
    #[serde(default)]
    boost_until: Option<FlexTime>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheNotice {
    kind: String,
    #[serde(default)]
    detail: Option<String>,
    #[serde(default)]
    bar: Option<String>,
    #[serde(default)]
    until: Option<FlexTime>,
    #[serde(default)]
    multiplier: Option<f64>,
    #[serde(default)]
    credits: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum FlexTime {
    Text(String),
    Number(f64),
}

impl FlexTime {
    fn as_ms(&self) -> Option<i64> {
        match self {
            Self::Text(text) => notices::parse_stamp(text),
            Self::Number(number) => {
                if !number.is_finite() || *number <= 0.0 {
                    return None;
                }
                if *number > 10_000_000_000.0 {
                    Some(*number as i64)
                } else if *number > 1_000_000_000.0 {
                    Some((*number as i64).saturating_mul(1000))
                } else {
                    None
                }
            }
        }
    }
}

pub fn stable_id(prefix: &str, key: &str) -> String {
    format!("{prefix}-{}", &fnv_hex(key)[..8])
}

fn fnv_hex(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW_MS: i64 = 1_798_416_000_000; // 2026-12-28T00:00:00Z

    fn read_cache_str(text: &str) -> Option<CapacityReading> {
        read_cache_at(text, NOW_MS)
    }

    #[test]
    fn registry_lists_every_service_in_order() {
        let registry = Registry::builtin();
        assert_eq!(
            registry.ids(),
            vec![
                ServiceId::Claude,
                ServiceId::Openai,
                ServiceId::Gemini,
                ServiceId::Grok,
                ServiceId::Copilot,
                ServiceId::Cursor,
                ServiceId::Kimi,
                ServiceId::Muse,
                ServiceId::Replit
            ]
        );
        assert_eq!(registry.ids(), ServiceId::ALL.to_vec());
    }

    #[test]
    fn cache_file_prefers_fraction_and_ignores_unknown_fields() {
        let reading = read_cache_str(
            r#"{
                "token": "should-not-surface",
                "windows": [
                    { "label": "5h", "remaining": 0.28, "remainingPct": 99, "resetsInSecs": 4320 },
                    { "label": "Weekly", "remainingPct": 61 }
                ],
                "note": "imported"
            }"#,
        )
        .expect("cache");
        assert_eq!(reading.windows[0].remaining, 0.28);
        assert_eq!(reading.windows[0].resets_in_secs, Some(4320));
        assert!((reading.windows[1].remaining - 0.61).abs() < 0.001);
        assert_eq!(reading.note, "imported");
        assert_eq!(reading.source, ReadingSource::Cache);
        assert!(reading.notices.is_empty());
    }

    #[test]
    fn cache_file_reads_credits_and_a_dated_boost() {
        let reading = read_cache_str(
            r#"{
                "token": "should-not-surface",
                "extraCredits": 1,
                "bankedResets": 2,
                "usageMultiplier": 2,
                "boostLabel": "Weekly",
                "boostUntil": "2027-01-03T00:00:00Z",
                "windows": [
                    { "label": "5h", "remaining": 0.28, "resetsInSecs": 4320 }
                ]
            }"#,
        )
        .expect("cache");
        let details: Vec<_> = reading.notices.iter().map(|notice| notice.detail.as_str()).collect();
        assert_eq!(
            details,
            vec![
                "Free reset available",
                "2 banked resets",
                "Weekly doubled until Jan 3"
            ]
        );
        assert!(reading.note.is_empty());
    }

    #[test]
    fn explicit_notice_wins_over_the_same_derived_kind() {
        let reading = read_cache_str(
            r#"{
                "extraCredits": 1,
                "notices": [
                    { "kind": "freeReset", "detail": "Claude free reset available", "bar": "Free reset" }
                ],
                "windows": [ { "label": "5h", "remainingPct": 28, "resetsInSecs": 10 } ]
            }"#,
        )
        .expect("cache");
        assert_eq!(reading.notices.len(), 1);
        assert_eq!(reading.notices[0].detail, "Claude free reset available");
    }

    #[test]
    fn cache_file_rejects_an_empty_window_list() {
        assert!(read_cache_str(r#"{ "windows": [] }"#).is_none());
        assert!(read_cache_str(r#"{ "windows": [ { "label": "5h" } ] }"#).is_none());
    }

    #[test]
    fn resets_at_accepts_epoch_seconds_and_iso() {
        let reading = read_cache_str(
            r#"{ "windows": [
                { "label": "5h", "remainingPct": 72, "resetsAt": 1798420320 },
                { "label": "Weekly", "remainingPct": 59, "resetsAt": "2026-12-31T04:00:00Z" }
            ] }"#,
        )
        .expect("cache");
        assert_eq!(reading.windows[0].resets_in_secs, Some(4320));
        assert_eq!(reading.windows[1].resets_in_secs, Some(273_600));
    }

    #[test]
    fn resets_at_counts_down_between_reads() {
        let text = r#"{ "windows": [ { "label": "5h", "remainingPct": 72, "resetsAt": 1798420320, "resetsInSecs": 9 } ] }"#;
        let first = read_cache_at(text, NOW_MS).expect("cache");
        let later = read_cache_at(text, NOW_MS + 60_000).expect("cache");
        assert_eq!(first.windows[0].resets_in_secs, Some(4320));
        assert_eq!(later.windows[0].resets_in_secs, Some(4260));
    }

    #[test]
    fn an_expired_window_is_dropped_and_the_other_stays() {
        let text = r#"{ "windows": [
            { "label": "5h", "remainingPct": 3, "resetsAt": 1798420320 },
            { "label": "Weekly", "remainingPct": 59, "resetsAt": "2026-12-31T04:00:00Z" }
        ] }"#;
        let at_reset = read_cache_at(text, 1_798_420_320_000).expect("cache");
        assert_eq!(at_reset.windows.len(), 1);
        assert_eq!(at_reset.windows[0].label, "Weekly");
        let next_year = read_cache_at(text, NOW_MS + 30 * 86_400_000);
        assert!(next_year.is_none());
    }

    #[test]
    fn an_unreadable_resets_at_drops_the_window() {
        assert!(read_cache_str(
            r#"{ "windows": [ { "label": "5h", "remainingPct": 72, "resetsAt": "soon", "resetsInSecs": 60 } ] }"#
        )
        .is_none());
    }

    #[test]
    fn a_missing_window_is_not_invented() {
        let reading = read_cache_str(
            r#"{ "windows": [ { "label": "Weekly", "remainingPct": 59, "resetsAt": 1798689600 } ] }"#,
        )
        .expect("cache");
        assert_eq!(reading.windows.len(), 1);
        assert_eq!(reading.windows[0].label, "Weekly");
        assert_eq!(reading.windows[0].resets_in_secs, Some(273_600));
    }
}
