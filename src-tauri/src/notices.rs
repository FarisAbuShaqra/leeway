//! Free resets, banked resets, and announced boosts.
//!
//! Official signals come from a usage cache already on disk, or from a jump
//! in that cache that landed before the scheduled reset. Public trackers are
//! a separate, optional feed. They never ride along with the quota-safe
//! refresh, and an official notice of the same kind replaces them.

use crate::models::{CapacityNotice, NoticeKind, NoticeSource, NoticeView, ServiceId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub const TRACKER_URLS: [&str; 2] = [
    "https://data.whenreset.dev/resets.json",
    "https://whenreset.app/api/v1/latest.json",
];

const RESET_FRESH_MS: i64 = 36 * 3_600_000;
const BANKED_FRESH_MS: i64 = 21 * 24 * 3_600_000;
const WATCH_GRACE_MS: i64 = 2 * 3_600_000;
const OFF_SCHEDULE_WAIT_MS: i64 = 15 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub remaining: f64,
    pub resets_at_ms: i64,
    pub seen_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedNotice {
    pub kind: NoticeKind,
    pub bar: String,
    pub detail: String,
    pub until_ms: Option<i64>,
    pub expires_at_ms: i64,
}

impl DetectedNotice {
    pub fn as_notice(&self) -> CapacityNotice {
        CapacityNotice {
            kind: self.kind,
            source: NoticeSource::Official,
            bar: self.bar.clone(),
            detail: self.detail.clone(),
            until_ms: self.until_ms,
        }
    }
}

/// Last local sample versus the one just read. A full window that arrives
/// while the previous countdown still had time left is not the regular reset.
pub fn off_schedule(previous: &Sample, next_remaining: f64, now_ms: i64) -> bool {
    if !next_remaining.is_finite() || !previous.remaining.is_finite() {
        return false;
    }
    let wait = previous.resets_at_ms.saturating_sub(now_ms);
    previous.remaining < 0.85
        && next_remaining >= 0.98
        && (next_remaining - previous.remaining) >= 0.20
        && wait > OFF_SCHEDULE_WAIT_MS
}

pub fn free_reset_hit(now_ms: i64, resets_at_ms: i64) -> DetectedNotice {
    DetectedNotice {
        kind: NoticeKind::FreeReset,
        bar: "Free reset".to_string(),
        detail: "Free reset available".to_string(),
        until_ms: None,
        expires_at_ms: expires_at(now_ms, resets_at_ms),
    }
}

pub fn expires_at(now_ms: i64, resets_at_ms: i64) -> i64 {
    let candidate = if resets_at_ms > now_ms {
        resets_at_ms
    } else {
        now_ms.saturating_add(6 * 3_600_000)
    };
    let soon = now_ms.saturating_add(3_600_000);
    let day = now_ms.saturating_add(24 * 3_600_000);
    candidate.clamp(soon, day)
}

pub fn free_reset_notice() -> CapacityNotice {
    CapacityNotice {
        kind: NoticeKind::FreeReset,
        source: NoticeSource::Official,
        bar: "Free reset".to_string(),
        detail: "Free reset available".to_string(),
        until_ms: None,
    }
}

pub fn banked_notice(count: u32) -> CapacityNotice {
    let detail = if count <= 1 {
        "Banked reset available".to_string()
    } else {
        format!("{count} banked resets")
    };
    CapacityNotice {
        kind: NoticeKind::BankedReset,
        source: NoticeSource::Official,
        bar: "Banked reset".to_string(),
        detail,
        until_ms: None,
    }
}

/// `Weekly` and a factor of 2 produce "Weekly doubled until Jan 3".
pub fn boost_notice(label: &str, multiplier: f64, until_ms: Option<i64>) -> Option<CapacityNotice> {
    if !multiplier.is_finite() || multiplier < 1.5 || multiplier > 20.0 {
        return None;
    }
    let factor = multiplier.round() as u32;
    let label = {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            "Weekly"
        } else {
            trimmed
        }
    };
    let bar = if factor == 2 {
        format!("{label} ×2")
    } else {
        format!("{label} ×{factor}")
    };
    let detail = match (factor == 2, until_ms) {
        (true, Some(ms)) => format!("{label} doubled until {}", format_until(ms)),
        (true, None) => format!("{label} doubled"),
        (false, Some(ms)) => format!("{label} ×{factor} until {}", format_until(ms)),
        (false, None) => format!("{label} ×{factor}"),
    };
    Some(CapacityNotice {
        kind: NoticeKind::Boost,
        source: NoticeSource::Official,
        bar: clip(&bar, 40),
        detail: clip(&detail, 96),
        until_ms,
    })
}

pub fn kind_from_label(text: &str) -> Option<NoticeKind> {
    let key: String = text
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect();
    match key.as_str() {
        "freereset" | "fullreset" | "resetavailable" => Some(NoticeKind::FreeReset),
        "bankedreset" | "banked" | "card" | "resetcard" => Some(NoticeKind::BankedReset),
        "boost" | "multiplier" | "doubled" | "double" => Some(NoticeKind::Boost),
        "announced" | "reset" | "usagereset" => Some(NoticeKind::Announced),
        _ => None,
    }
}

/// Keep official notices. Add tracker lines only for kinds the official set does not already cover.
pub fn apply_feed(
    existing: Vec<CapacityNotice>,
    feed: &[CapacityNotice],
    enabled: bool,
) -> Vec<CapacityNotice> {
    let mut kept: Vec<CapacityNotice> = if enabled {
        existing
    } else {
        existing
            .into_iter()
            .filter(|notice| notice.source != NoticeSource::Tracker)
            .collect()
    };
    if enabled {
        kept.extend(feed.iter().cloned());
    }
    let official: Vec<NoticeKind> = kept
        .iter()
        .filter(|notice| notice.source == NoticeSource::Official)
        .map(|notice| notice.kind)
        .collect();
    kept.retain(|notice| {
        notice.source != NoticeSource::Tracker
            || !official.iter().any(|kind| covers(*kind, notice.kind))
    });
    kept.sort_by_key(|notice| (notice.kind.rank(), notice.source.rank()));
    let mut out = Vec::new();
    for notice in kept {
        if out.iter().any(|existing: &CapacityNotice| {
            existing.kind == notice.kind && existing.detail == notice.detail
        }) {
            continue;
        }
        out.push(notice);
        if out.len() == 4 {
            break;
        }
    }
    out
}

pub fn covers(official: NoticeKind, tracker: NoticeKind) -> bool {
    match official {
        NoticeKind::FreeReset | NoticeKind::BankedReset => matches!(
            tracker,
            NoticeKind::FreeReset | NoticeKind::BankedReset | NoticeKind::Announced
        ),
        NoticeKind::Boost => tracker == NoticeKind::Boost,
        NoticeKind::Announced => tracker == NoticeKind::Announced,
    }
}

pub fn qualify(service_name: &str, notice: &CapacityNotice) -> NoticeView {
    let bar = if notice.bar.trim().is_empty() {
        default_bar(notice.kind).to_string()
    } else {
        clip(&notice.bar, 40)
    };
    let (bar, detail) = if notice.source == NoticeSource::Tracker {
        (announced_bar(&bar), notice.detail.replace(" available", " announced"))
    } else {
        (bar, notice.detail.clone())
    };
    NoticeView {
        kind: notice.kind,
        source: notice.source,
        bar,
        detail: qualify_detail(service_name, &detail),
        until_ms: notice.until_ms,
    }
}

/// A tracker reports what was announced to everyone. "Banked reset" alone would
/// read as credit on this account, so every tracker line says it was announced.
fn announced_bar(bar: &str) -> String {
    if bar.to_lowercase().contains("announced") {
        return bar.to_string();
    }
    format!("{} announced", clip(bar, 30))
}

pub fn parse_stamp(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.len() < 10 {
        return None;
    }
    let year: i32 = text.get(0..4)?.parse().ok()?;
    let bytes = text.as_bytes();
    if bytes.get(4) != Some(&b'-') || bytes.get(7) != Some(&b'-') {
        return None;
    }
    let month: u32 = text.get(5..7)?.parse().ok()?;
    let day: u32 = text.get(8..10)?.parse().ok()?;
    if text.len() == 10 {
        return unix_ms(year, month, day, 0, 0, 0);
    }
    if bytes.get(10) != Some(&b'T') && bytes.get(10) != Some(&b' ') {
        return None;
    }
    if text.len() < 19 {
        return None;
    }
    let hour: u32 = text.get(11..13)?.parse().ok()?;
    let minute: u32 = text.get(14..16)?.parse().ok()?;
    let second: u32 = text.get(17..19)?.parse().ok()?;
    let rest = text[19..].trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    if !(rest.is_empty() || rest == "Z" || rest == "+00:00" || rest == "-00:00") {
        return None;
    }
    unix_ms(year, month, day, hour, minute, second)
}

pub fn format_until(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let (_year, month, day) = civil_from_days(days);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let name = MONTHS.get(month.wrapping_sub(1) as usize).copied().unwrap_or("?");
    format!("{name} {day}")
}

pub fn is_feed(body: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return false;
    };
    value.get("events").and_then(Value::as_array).is_some()
        || value.get("products").and_then(Value::as_object).is_some()
        || value.get("watch").and_then(Value::as_object).is_some()
        || value.get("services").and_then(Value::as_object).is_some()
}

pub fn poll_wait_secs(body: &str) -> u64 {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return 1800;
    };
    let minimum = value
        .get("api")
        .and_then(|api| api.get("minimumPollSeconds"))
        .and_then(Value::as_u64)
        .unwrap_or(300);
    1800.max(minimum).min(6 * 3600)
}

pub fn parse_tracker(text: &str, now_ms: i64) -> HashMap<ServiceId, Vec<CapacityNotice>> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return HashMap::new();
    };
    let mut grouped: HashMap<ServiceId, Vec<CapacityNotice>> = HashMap::new();
    if let Some(events) = value.get("events").and_then(Value::as_array) {
        push_events(&mut grouped, events, now_ms);
    }
    if let Some(watch) = value.get("watch").and_then(Value::as_object) {
        for (key, item) in watch {
            let Some(service) = service_key(key) else {
                continue;
            };
            if let Some(notice) = watch_notice(service, item, now_ms) {
                grouped.entry(service).or_default().push(notice);
            }
        }
    }
    if let Some(products) = value.get("products").and_then(Value::as_object) {
        for (key, item) in products {
            let Some(service) = service_key(key) else {
                continue;
            };
            if let Some(notice) = product_notice(service, item, now_ms) {
                grouped.entry(service).or_default().push(notice);
            }
        }
    }
    if let Some(services) = value.get("services").and_then(Value::as_object) {
        for (key, item) in services {
            let Some(service) = service_key(key) else {
                continue;
            };
            if let Some(list) = item.as_array() {
                for entry in list {
                    if let Some(notice) = explicit_tracker(service, entry) {
                        grouped.entry(service).or_default().push(notice);
                    }
                }
            }
        }
    }
    for notices in grouped.values_mut() {
        let scheduled = notices.iter().any(|notice| {
            notice.kind == NoticeKind::Announced && notice.detail.contains("reset by")
        });
        if scheduled {
            notices.retain(|notice| !notice.detail.contains("usage reset announced"));
        }
        let snapshot = notices.clone();
        *notices = apply_feed(Vec::new(), &snapshot, true);
    }
    grouped
}

fn push_events(
    grouped: &mut HashMap<ServiceId, Vec<CapacityNotice>>,
    events: &[Value],
    now_ms: i64,
) {
    let mut newest_reset: HashMap<ServiceId, i64> = HashMap::new();
    let mut newest_card: HashMap<ServiceId, i64> = HashMap::new();
    for event in events {
        let Some(service) = event
            .get("provider")
            .and_then(Value::as_str)
            .and_then(service_key)
        else {
            continue;
        };
        let Some(at) = event_time(event) else {
            continue;
        };
        let age = now_ms.saturating_sub(at);
        if age < 0 {
            continue;
        }
        let kind = event.get("type").and_then(Value::as_str).unwrap_or("");
        let card = kind.eq_ignore_ascii_case("card") || kind.eq_ignore_ascii_case("banked");
        if card {
            if age > BANKED_FRESH_MS {
                continue;
            }
            if newest_card.get(&service).is_some_and(|seen| *seen >= at) {
                continue;
            }
            newest_card.insert(service, at);
            grouped.entry(service).or_default().push(tracker_notice(
                service,
                NoticeKind::BankedReset,
                "Banked reset",
                &format!("{} banked reset announced", tracker_name(service)),
                None,
                event,
            ));
        } else if age <= RESET_FRESH_MS {
            if newest_reset.get(&service).is_some_and(|seen| *seen >= at) {
                continue;
            }
            newest_reset.insert(service, at);
            grouped.entry(service).or_default().push(usage_or_boost(
                service,
                event,
                &format!("{} usage reset announced", tracker_name(service)),
                None,
            ));
        }
    }
}

fn watch_notice(service: ServiceId, item: &Value, now_ms: i64) -> Option<CapacityNotice> {
    if item.is_null() {
        return None;
    }
    let at = item
        .get("scheduledAt")
        .or_else(|| item.get("at"))
        .and_then(Value::as_str)
        .and_then(parse_stamp)?;
    let delta = at.saturating_sub(now_ms);
    if delta < -WATCH_GRACE_MS {
        return None;
    }
    let detail = if delta > 0 {
        format!("{} reset by {}", tracker_name(service), format_until(at))
    } else {
        format!("{} usage reset announced", tracker_name(service))
    };
    Some(usage_or_boost(service, item, &detail, Some(at)))
}

fn product_notice(service: ServiceId, item: &Value, now_ms: i64) -> Option<CapacityNotice> {
    let event = item.get("latest_event")?;
    let at = event
        .get("ts")
        .or_else(|| event.get("date"))
        .and_then(Value::as_str)
        .and_then(parse_stamp)?;
    let age = now_ms.saturating_sub(at);
    let banked = event
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(|kind| kind.eq_ignore_ascii_case("banked") || kind.eq_ignore_ascii_case("card"));
    if banked {
        if age > BANKED_FRESH_MS {
            return None;
        }
        return Some(tracker_notice(
            service,
            NoticeKind::BankedReset,
            "Banked reset",
            &format!("{} banked reset announced", tracker_name(service)),
            None,
            event,
        ));
    }
    if age > RESET_FRESH_MS {
        return None;
    }
    Some(usage_or_boost(
        service,
        event,
        &format!("{} usage reset announced", tracker_name(service)),
        None,
    ))
}

fn explicit_tracker(service: ServiceId, entry: &Value) -> Option<CapacityNotice> {
    let kind = kind_from_label(entry.get("kind").and_then(Value::as_str).unwrap_or(""))?;
    let bar = entry
        .get("bar")
        .and_then(Value::as_str)
        .map(|text| clip(text, 40))
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| default_bar(kind).to_string());
    let detail = entry
        .get("detail")
        .and_then(Value::as_str)
        .map(|text| clip(text, 96))
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| announced_bar(&bar));
    let until_ms = entry
        .get("until")
        .and_then(Value::as_str)
        .and_then(parse_stamp);
    let _ = service;
    Some(CapacityNotice {
        kind,
        source: NoticeSource::Tracker,
        bar,
        detail,
        until_ms,
    })
}

fn usage_or_boost(service: ServiceId, item: &Value, detail: &str, until_ms: Option<i64>) -> CapacityNotice {
    if let Some(factor) = boost_factor(item) {
        let name = tracker_name(service);
        let (bar, detail) = if factor == 2 {
            (
                "×2".to_string(),
                match until_ms {
                    Some(ms) => format!("{name} usage doubled until {}", format_until(ms)),
                    None => format!("{name} usage doubled"),
                },
            )
        } else {
            (
                format!("×{factor}"),
                match until_ms {
                    Some(ms) => format!("{name} usage ×{factor} until {}", format_until(ms)),
                    None => format!("{name} usage ×{factor}"),
                },
            )
        };
        return CapacityNotice {
            kind: NoticeKind::Boost,
            source: NoticeSource::Tracker,
            bar,
            detail,
            until_ms,
        };
    }
    tracker_notice(service, NoticeKind::Announced, "Reset announced", detail, until_ms, item)
}

fn tracker_notice(
    _service: ServiceId,
    kind: NoticeKind,
    bar: &str,
    detail: &str,
    until_ms: Option<i64>,
    _item: &Value,
) -> CapacityNotice {
    CapacityNotice {
        kind,
        source: NoticeSource::Tracker,
        bar: bar.to_string(),
        detail: clip(detail, 96),
        until_ms,
    }
}

fn boost_factor(item: &Value) -> Option<u32> {
    let mut text = String::new();
    for key in ["text", "summary", "title", "reasonNote"] {
        if let Some(value) = item.get(key) {
            text.push(' ');
            text.push_str(&english(value));
        }
    }
    if text.chars().count() > 800 {
        text = text.chars().take(800).collect();
    }
    let lower = text.to_lowercase();
    if lower.contains("3x") || lower.contains("3×") || lower.contains("triple") {
        Some(3)
    } else if lower.contains("2x")
        || lower.contains("2×")
        || lower.contains("double")
        || lower.contains("doubled")
    {
        Some(2)
    } else {
        None
    }
}

fn english(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Object(map) => map
            .get("en")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    }
}

fn event_time(event: &Value) -> Option<i64> {
    event
        .get("landedAt")
        .or_else(|| event.get("at"))
        .or_else(|| event.get("ts"))
        .and_then(Value::as_str)
        .and_then(parse_stamp)
}

pub fn service_key(key: &str) -> Option<ServiceId> {
    match key.to_ascii_lowercase().as_str() {
        "claude" => Some(ServiceId::Claude),
        "codex" | "openai" | "chatgpt" => Some(ServiceId::Openai),
        "gemini" | "antigravity" => Some(ServiceId::Gemini),
        "grok" => Some(ServiceId::Grok),
        _ => None,
    }
}

fn tracker_name(service: ServiceId) -> &'static str {
    match service {
        ServiceId::Claude => "Claude Code",
        ServiceId::Openai => "Codex",
        ServiceId::Gemini => "Antigravity",
        other => other.short_name(),
    }
}

fn qualify_detail(service_name: &str, detail: &str) -> String {
    let detail = clip(detail, 96);
    if detail.is_empty() {
        return service_name.to_string();
    }
    if names_itself(&detail) {
        return detail;
    }
    match detail.as_str() {
        "Free reset available" => format!("{service_name} free reset available"),
        "Banked reset available" => format!("{service_name} banked reset available"),
        "Free reset announced" => format!("{service_name} free reset announced"),
        "Reset announced" => format!("{service_name} reset announced"),
        "Usage reset announced" => format!("{service_name} usage reset announced"),
        "Banked reset announced" => format!("{service_name} banked reset announced"),
        "Boost announced" => format!("{service_name} boost announced"),
        other => format!("{service_name} · {other}"),
    }
}

fn names_itself(detail: &str) -> bool {
    const NAMES: [&str; 7] = ["Claude", "ChatGPT", "Codex", "Gemini", "Antigravity", "Grok", "Weekly"];
    NAMES.iter().any(|name| detail.contains(name)) || detail.to_lowercase().contains("doubled")
}

fn default_bar(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::FreeReset => "Free reset",
        NoticeKind::BankedReset => "Banked reset",
        NoticeKind::Boost => "Boost",
        NoticeKind::Announced => "Reset announced",
    }
}

pub fn clip(text: &str, max_chars: usize) -> String {
    let cleaned: String = text.chars().filter(|c| !c.is_control()).collect();
    let cleaned = cleaned.trim();
    if cleaned.chars().count() <= max_chars {
        return cleaned.to_string();
    }
    let mut out: String = cleaned.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn unix_ms(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Option<i64> {
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if civil_from_days(days) != (year, month, day) {
        return None;
    }
    Some(
        days.saturating_mul(86_400_000)
            + i64::from(hour) * 3_600_000
            + i64::from(minute) * 60_000
            + i64::from(second) * 1000,
    )
}

fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let mut y = i64::from(year);
    let m = i64::from(month);
    let d = i64::from(day);
    if m <= 2 {
        y -= 1;
    }
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2).div_euclid(5) + d - 1;
    let doe = yoe * 365 + yoe.div_euclid(4) - yoe.div_euclid(100) + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe.div_euclid(1460) + doe.div_euclid(36524) - doe.div_euclid(146096)).div_euclid(365);
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe.div_euclid(4) - yoe.div_euclid(100));
    let mp = (5 * doy + 2).div_euclid(153);
    let d = doy - (153 * mp + 2).div_euclid(5) + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    (y as i32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_and_month_names() {
        assert_eq!(parse_stamp("2027-01-03T00:00:00Z"), Some(1_798_934_400_000));
        assert_eq!(parse_stamp("2026-12-28T00:00:00.000Z"), Some(1_798_416_000_000));
        assert_eq!(format_until(1_798_934_400_000), "Jan 3");
        assert_eq!(format_until(1_798_416_000_000), "Dec 28");
        assert!(parse_stamp("2026-02-31T00:00:00Z").is_none());
    }

    #[test]
    fn weekly_double_uses_the_sample_phrase() {
        let notice = boost_notice("Weekly", 2.0, Some(1_798_934_400_000)).unwrap();
        assert_eq!(notice.detail, "Weekly doubled until Jan 3");
        assert_eq!(notice.bar, "Weekly ×2");
        let qualified = qualify("Claude", &notice);
        assert_eq!(qualified.detail, "Weekly doubled until Jan 3");
        let free = qualify("Claude", &free_reset_notice());
        assert_eq!(free.detail, "Claude free reset available");
    }

    #[test]
    fn off_schedule_full_reset_needs_time_still_on_the_clock() {
        let previous = Sample {
            remaining: 0.28,
            resets_at_ms: 2 * 3_600_000,
            seen_at_ms: 0,
        };
        assert!(off_schedule(&previous, 1.0, 0));
        assert!(!off_schedule(&previous, 1.0, previous.resets_at_ms - 5 * 60 * 1000));
        assert!(!off_schedule(&previous, 0.40, 0));
        let already_full = Sample {
            remaining: 0.99,
            resets_at_ms: 2 * 3_600_000,
            seen_at_ms: 0,
        };
        assert!(!off_schedule(&already_full, 1.0, 0));
    }

    #[test]
    fn official_free_reset_replaces_the_tracker_line() {
        let official = vec![free_reset_notice()];
        let tracker = vec![CapacityNotice {
            kind: NoticeKind::BankedReset,
            source: NoticeSource::Tracker,
            bar: "Banked reset".into(),
            detail: "Claude banked reset announced".into(),
            until_ms: None,
        }];
        let merged = apply_feed(official, &tracker, true);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].source, NoticeSource::Official);
        let hidden = apply_feed(tracker.clone(), &[], false);
        assert!(hidden.is_empty());
        let kept = apply_feed(Vec::new(), &tracker, true);
        assert_eq!(kept[0].detail, "Claude banked reset announced");
    }

    #[test]
    fn tracker_lines_never_read_as_account_credit() {
        let now = parse_stamp("2026-12-27T15:20:00Z").unwrap();
        let events = r#"{ "events": [
            { "provider": "claude", "type": "card", "landedAt": "2026-12-26T19:45:12Z" }
        ] }"#;
        let products = r#"{ "products": { "claude": {
            "latest_event": { "kind": "banked", "ts": "2026-12-26T19:45:12Z" }
        } } }"#;
        let services = r#"{ "services": { "claude": [{ "kind": "bankedReset", "bar": "Banked reset" }] } }"#;
        for feed in [events, products, services] {
            let parsed = parse_tracker(feed, now);
            let view = qualify("Claude", &parsed[&ServiceId::Claude][0]);
            assert_eq!(view.source, NoticeSource::Tracker);
            assert_eq!(view.bar, "Banked reset announced");
            assert!(view.detail.ends_with("banked reset announced"), "{}", view.detail);
        }
        let free = r#"{ "services": { "claude": [{ "kind": "freeReset", "detail": "Free reset available" }] } }"#;
        let view = qualify("Claude", &parse_tracker(free, now)[&ServiceId::Claude][0]);
        assert_eq!(view.bar, "Free reset announced");
        assert_eq!(view.detail, "Claude free reset announced");
    }

    #[test]
    fn an_account_banked_reset_keeps_its_own_words() {
        let view = qualify("Claude", &banked_notice(1));
        assert_eq!(view.bar, "Banked reset");
        assert_eq!(view.detail, "Claude banked reset available");
    }

    #[test]
    fn whenreset_feed_keeps_a_future_reset_and_a_fresh_card() {
        let now = parse_stamp("2026-12-27T15:20:00Z").unwrap();
        let feed = r#"{
            "api": { "minimumPollSeconds": 300 },
            "watch": {
                "codex": {
                    "type": "reset",
                    "scheduledAt": "2026-12-28T00:00:00.000Z",
                    "text": "Tomorrow there is another one to celebrate the holidays."
                },
                "claude": null,
                "gemini": null,
                "grok": null
            },
            "events": [
                {
                    "provider": "codex",
                    "type": "reset",
                    "landedAt": "2026-12-26T22:34:00.000Z"
                },
                {
                    "provider": "gemini",
                    "type": "reset",
                    "landedAt": "2026-12-24T22:51:24.000Z"
                },
                {
                    "provider": "claude",
                    "type": "card",
                    "landedAt": "2026-12-21T19:45:12.000Z",
                    "reasonNote": { "en": "Christmas holiday promotion" }
                },
                {
                    "provider": "grok",
                    "type": "reset",
                    "landedAt": "2026-11-09T19:17:20.000Z"
                }
            ]
        }"#;
        let parsed = parse_tracker(feed, now);
        let codex = &parsed[&ServiceId::Openai];
        assert_eq!(codex.len(), 1);
        assert_eq!(codex[0].detail, "Codex reset by Dec 28");
        assert_eq!(codex[0].kind, NoticeKind::Announced);
        let claude = &parsed[&ServiceId::Claude];
        assert_eq!(claude[0].detail, "Claude Code banked reset announced");
        assert!(parsed.get(&ServiceId::Gemini).is_none());
        assert!(parsed.get(&ServiceId::Grok).is_none());
        assert_eq!(poll_wait_secs(feed), 1800);
    }
}
