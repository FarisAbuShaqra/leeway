//! Codex limits from its own session logs, `<home>/sessions/YYYY/MM/DD/rollout-*.jsonl`.
//!
//! Those logs hold private conversations. Only the end of a file is read, only
//! lines that name both `token_count` and `rate_limits` are parsed, and only the
//! percentages, window lengths, reset times, and the event time are kept.
//! Nothing here opens a socket, runs Codex, or touches `auth.json`.

use crate::models::{CapacityReading, LimitWindow, ReadingSource};
use crate::notices;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

/// How much of the end of a log to read. The last limits sit well inside this.
const TAIL_BYTES: u64 = 256 * 1024;
/// Logs looked at per refresh, newest first.
const MAX_FILES: usize = 40;
/// An event stamped further ahead than this is not trusted.
const MAX_AHEAD_MS: i64 = 5 * 60 * 1000;

#[derive(Debug, Clone, PartialEq)]
struct Limit {
    label: String,
    remaining: f64,
    resets_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq)]
struct Event {
    at_ms: i64,
    limits: Vec<Limit>,
}

/// The last event found in each log, with the file length it was found at, so
/// an unchanged log is not read again.
static SEEN: Mutex<Option<HashMap<PathBuf, (u64, Option<Event>)>>> = Mutex::new(None);

pub fn read(home: &Path, now_ms: i64) -> Option<CapacityReading> {
    let event = newest_event(&home.join("sessions"), now_ms)?;
    let windows: Vec<LimitWindow> = event
        .limits
        .iter()
        .filter_map(|limit| {
            let left = limit.resets_at_ms.saturating_sub(now_ms);
            if left <= 0 {
                return None;
            }
            Some(LimitWindow {
                label: limit.label.clone(),
                remaining: limit.remaining,
                resets_in_secs: Some((left as u64).div_ceil(1000)),
            })
        })
        .collect();
    if windows.is_empty() {
        return None;
    }
    Some(CapacityReading {
        windows,
        note: String::new(),
        source: ReadingSource::Cache,
        notices: Vec::new(),
        updated_at_ms: Some(event.at_ms),
    })
}

/// File dates only pick which logs to open. Windows can leave the date of a log
/// that is still open hours behind, so the times inside decide which is newest.
fn newest_event(sessions: &Path, now_ms: i64) -> Option<Event> {
    let files = recent_logs(sessions);
    let mut guard = SEEN.lock().unwrap_or_else(|poison| poison.into_inner());
    let seen = guard.get_or_insert_with(HashMap::new);
    let mut best: Option<Event> = None;
    for path in &files {
        let Some(event) = last_event(path, seen) else {
            continue;
        };
        if event.at_ms > now_ms.saturating_add(MAX_AHEAD_MS) {
            continue;
        }
        if best.as_ref().map_or(true, |current| event.at_ms > current.at_ms) {
            best = Some(event);
        }
    }
    seen.retain(|path, _| !path.starts_with(sessions) || files.contains(path));
    best
}

fn last_event(path: &Path, seen: &mut HashMap<PathBuf, (u64, Option<Event>)>) -> Option<Event> {
    let mut file = File::open(path).ok()?;
    let len = file.seek(SeekFrom::End(0)).ok()?;
    if let Some((known, event)) = seen.get(path) {
        if *known == len {
            return event.clone();
        }
    }
    let start = len.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut tail = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut tail).ok()?;
    let event = event_in(&String::from_utf8_lossy(&tail));
    seen.insert(path.to_path_buf(), (len, event.clone()));
    event
}

/// The last usable limits in a piece of a log. A line cut in half does not parse and is skipped.
fn event_in(text: &str) -> Option<Event> {
    text.lines()
        .rev()
        .filter(|line| line.contains("\"token_count\"") && line.contains("\"rate_limits\""))
        .find_map(parse_event)
}

fn parse_event(line: &str) -> Option<Event> {
    let line: Line = serde_json::from_str(line).ok()?;
    if line.kind != "event_msg" || line.payload.kind != "token_count" {
        return None;
    }
    let limits = line.payload.rate_limits?;
    // Codex can also report a separate limit for one model. It is not the account's own.
    if limits.limit_id.as_deref().is_some_and(|id| id != "codex") {
        return None;
    }
    let found: Vec<Limit> = [limits.primary, limits.secondary]
        .into_iter()
        .flatten()
        .filter_map(|window| window.limit())
        .collect();
    if found.is_empty() {
        return None;
    }
    Some(Event {
        at_ms: notices::parse_stamp(&line.timestamp)?,
        limits: found,
    })
}

/// 300 minutes is "5h" and 10080 is "Weekly". Any other length is named by its real duration.
fn window_label(minutes: u64) -> Option<String> {
    match minutes {
        0 => None,
        10_080 => Some("Weekly".to_string()),
        m if m % 1440 == 0 => Some(format!("{}d", m / 1440)),
        m if m % 60 == 0 => Some(format!("{}h", m / 60)),
        m => Some(format!("{m}m")),
    }
}

fn recent_logs(sessions: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect_logs(sessions, 3, &mut found);
    found.sort_by(|left, right| right.cmp(left));
    found.truncate(MAX_FILES);
    found.into_iter().map(|(_, path)| path).collect()
}

/// Year, month, and day folders, then the logs. Links are not followed.
fn collect_logs(dir: &Path, depth: usize, found: &mut Vec<(SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && depth > 0 {
            collect_logs(&entry.path(), depth - 1, found);
        } else if kind.is_file() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
                continue;
            }
            let modified = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            found.push((modified, entry.path()));
        }
    }
}

#[derive(Deserialize)]
struct Line {
    timestamp: String,
    #[serde(rename = "type")]
    kind: String,
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    rate_limits: Option<RateLimits>,
}

#[derive(Deserialize)]
struct RateLimits {
    #[serde(default)]
    limit_id: Option<String>,
    #[serde(default)]
    primary: Option<Window>,
    #[serde(default)]
    secondary: Option<Window>,
}

#[derive(Deserialize)]
struct Window {
    #[serde(default)]
    used_percent: Option<f64>,
    #[serde(default)]
    window_minutes: Option<u64>,
    #[serde(default)]
    resets_at: Option<i64>,
}

impl Window {
    fn limit(&self) -> Option<Limit> {
        let used = self.used_percent.filter(|used| used.is_finite() && *used >= 0.0)?;
        let resets_at = self.resets_at.filter(|at| *at > 1_000_000_000)?;
        Some(Limit {
            label: window_label(self.window_minutes?)?,
            remaining: ((100.0 - used) / 100.0).clamp(0.0, 1.0),
            resets_at_ms: resets_at.saturating_mul(1000),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW_MS: i64 = 1_798_416_000_000; // 2026-12-28T00:00:00Z

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("leeway-codex-log-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("sessions/2026/12/27")).unwrap();
            Self(root)
        }

        fn write(&self, name: &str, text: &str) {
            let path = self.0.join("sessions/2026/12/27").join(format!("rollout-{name}.jsonl"));
            std::fs::write(path, text).unwrap();
        }

        fn read(&self) -> Option<CapacityReading> {
            read(&self.0, NOW_MS)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn window(used: f64, minutes: u64, resets_at: i64) -> String {
        format!(r#"{{"used_percent":{used:.1},"window_minutes":{minutes},"resets_at":{resets_at}}}"#)
    }

    fn event(at: &str, primary: &str, secondary: &str) -> String {
        format!(
            r#"{{"timestamp":"{at}","ordinal":7,"type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{{"limit_id":"codex","limit_name":null,"primary":{primary},"secondary":{secondary},"credits":{{"has_credits":false,"unlimited":false,"balance":"0"}},"plan_type":"plus"}}}}}}"#
        )
    }

    const SOON: i64 = 1_798_420_320; // 72 minutes after NOW_MS
    const LATER: i64 = 1_798_689_600; // 76 hours after NOW_MS

    #[test]
    fn both_windows_become_remaining_room() {
        let home = Home::new("both");
        home.write("a", &event("2026-12-27T23:00:00.250Z", &window(12.0, 300, SOON), &window(41.0, 10080, LATER)));
        let reading = home.read().expect("reading");
        assert_eq!(reading.windows.len(), 2);
        assert_eq!(reading.windows[0].label, "5h");
        assert!((reading.windows[0].remaining - 0.88).abs() < 0.001);
        assert_eq!(reading.windows[0].resets_in_secs, Some(4320));
        assert_eq!(reading.windows[1].label, "Weekly");
        assert!((reading.windows[1].remaining - 0.59).abs() < 0.001);
        assert_eq!(reading.updated_at_ms, Some(NOW_MS - 3_600_000));
    }

    #[test]
    fn a_weekly_only_account_gets_one_window() {
        let home = Home::new("weekly");
        home.write("a", &event("2026-12-27T23:00:00Z", &window(7.0, 10080, LATER), "null"));
        let reading = home.read().expect("reading");
        assert_eq!(reading.windows.len(), 1);
        assert_eq!(reading.windows[0].label, "Weekly");
        assert!((reading.windows[0].remaining - 0.93).abs() < 0.001);
    }

    #[test]
    fn the_newest_event_wins_even_in_a_file_with_an_older_date() {
        let home = Home::new("newest");
        home.write("open", &event("2026-12-27T23:30:00Z", &window(30.0, 10080, LATER), "null"));
        std::thread::sleep(std::time::Duration::from_millis(30));
        home.write("closed", &event("2026-12-27T20:00:00Z", &window(10.0, 10080, LATER), "null"));
        let reading = home.read().expect("reading");
        assert!((reading.windows[0].remaining - 0.70).abs() < 0.001);
    }

    #[test]
    fn a_growing_log_is_read_again() {
        let home = Home::new("grow");
        let first = event("2026-12-27T22:00:00Z", &window(10.0, 10080, LATER), "null");
        home.write("a", &first);
        assert!((home.read().unwrap().windows[0].remaining - 0.90).abs() < 0.001);
        let second = event("2026-12-27T23:00:00Z", &window(20.0, 10080, LATER), "null");
        home.write("a", &format!("{first}\n{second}\n"));
        assert!((home.read().unwrap().windows[0].remaining - 0.80).abs() < 0.001);
    }

    #[test]
    fn only_the_end_of_a_huge_log_is_read() {
        let home = Home::new("huge");
        let filler = format!("{{\"type\":\"response_item\",\"text\":\"{}\"}}\n", "x".repeat(1000));
        let old = event("2026-12-27T22:00:00Z", &window(10.0, 10080, LATER), "null");
        home.write("a", &format!("{old}\n{}", filler.repeat(400)));
        assert!(home.read().is_none());
        let new = event("2026-12-27T23:00:00Z", &window(20.0, 10080, LATER), "null");
        home.write("a", &format!("{}{new}\n{}", filler.repeat(400), filler.repeat(50)));
        assert!((home.read().unwrap().windows[0].remaining - 0.80).abs() < 0.001);
    }

    #[test]
    fn expired_windows_are_dropped() {
        let home = Home::new("expired");
        let past = NOW_MS / 1000 - 60;
        home.write("a", &event("2026-12-27T23:00:00Z", &window(97.0, 300, past), &window(41.0, 10080, LATER)));
        let reading = home.read().expect("reading");
        assert_eq!(reading.windows.len(), 1);
        assert_eq!(reading.windows[0].label, "Weekly");
        home.write("a", &event("2026-12-27T23:00:00Z", &window(97.0, 300, past), "null"));
        assert!(home.read().is_none());
    }

    #[test]
    fn conversation_text_cannot_pass_as_limits() {
        let quoted = event("2026-12-27T23:30:00Z", &window(99.0, 10080, LATER), "null").replace('"', "\\\"");
        let chat = format!(
            r#"{{"timestamp":"2026-12-27T23:30:00Z","type":"response_item","payload":{{"type":"message","text":"{quoted}"}}}}"#
        );
        assert!(event_in(&chat).is_none());
        let wrong_type = event("2026-12-27T23:30:00Z", &window(99.0, 10080, LATER), "null").replace("event_msg", "response_item");
        assert!(event_in(&wrong_type).is_none());
    }

    #[test]
    fn unusable_events_fall_back_to_the_one_before() {
        let good = event("2026-12-27T22:00:00Z", &window(25.0, 10080, LATER), "null");
        let empty = event("2026-12-27T23:00:00Z", "null", "null");
        let other = event("2026-12-27T23:10:00Z", &window(90.0, 10080, LATER), "null").replace("\"codex\"", "\"premium\"");
        let missing = r#"{"timestamp":"2026-12-27T23:20:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":null}}"#;
        let cut = &good[..good.len() / 2];
        let found = event_in(&format!("{good}\n{empty}\n{other}\n{missing}\n{cut}")).expect("event");
        assert!((found.limits[0].remaining - 0.75).abs() < 0.001);
    }

    #[test]
    fn an_event_from_the_future_is_ignored() {
        let home = Home::new("future");
        home.write("a", &event("2026-12-29T00:00:00Z", &window(5.0, 10080, LATER), "null"));
        assert!(home.read().is_none());
    }

    #[test]
    fn windows_are_named_by_their_length() {
        assert_eq!(window_label(300).as_deref(), Some("5h"));
        assert_eq!(window_label(10_080).as_deref(), Some("Weekly"));
        assert_eq!(window_label(1440).as_deref(), Some("1d"));
        assert_eq!(window_label(43_200).as_deref(), Some("30d"));
        assert_eq!(window_label(90).as_deref(), Some("90m"));
        assert_eq!(window_label(0), None);
    }
}
