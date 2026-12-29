//! Turn raw account readings into the bar, the groups, and the recommendation.
//!
//! This module does not touch disk or the network. Providers and the demo
//! fixtures hand it readings; it decides what is critical and what has room.

use crate::models::*;
use crate::notices;
use std::collections::HashMap;

#[derive(Clone)]
struct Prepared {
    raw: RawAccount,
    ratio: Option<f64>,
    windows: Vec<LimitWindow>,
    binding: Option<usize>,
    note: String,
    source: ReadingSource,
    notices: Vec<CapacityNotice>,
    updated_at_ms: Option<i64>,
}

pub fn assemble(
    raw_accounts: Vec<RawAccount>,
    preferred: &HashMap<ServiceId, String>,
    demo_mode: bool,
    dock: Dock,
    refreshed_at_ms: i64,
    refresh_secs: u64,
    announcements: bool,
    announcements_at_ms: Option<i64>,
) -> Snapshot {
    let prepared: Vec<Prepared> = raw_accounts.into_iter().map(prepare).collect();
    // A stored preference that points at an account we are not showing
    // (a demo id, after demo mode is turned off) must not mark every
    // remaining sibling as Switch.
    let preferred = live_preferred(preferred, &prepared);

    let mut bar_picks: Vec<(ServiceId, String)> = Vec::new();
    for service in ServiceId::ALL {
        let members: Vec<&Prepared> = prepared.iter().filter(|item| item.raw.service == service).collect();
        if members.is_empty() {
            continue;
        }
        let pick = members
            .iter()
            .copied()
            .min_by(|a, b| cmp_critical(a, b))
            .expect("members is non-empty");
        bar_picks.push((service, pick.raw.id.clone()));
    }

    bar_picks.sort_by(|a, b| {
        let left = prepared.iter().find(|item| item.raw.id == a.1);
        let right = prepared.iter().find(|item| item.raw.id == b.1);
        cmp_option_ratio(left.and_then(|item| item.ratio), right.and_then(|item| item.ratio))
    });

    let most_room_id = prepared
        .iter()
        .filter(|item| item.ratio.is_some())
        .max_by(|a, b| cmp_room(a, b))
        .map(|item| item.raw.id.clone());

    let mut groups = Vec::new();
    let mut bar = Vec::new();

    for (service, bar_id) in &bar_picks {
        let mut members: Vec<&Prepared> = prepared.iter().filter(|item| item.raw.service == *service).collect();
        members.sort_by(|a, b| cmp_critical(a, b));

        let mut accounts = Vec::new();
        for item in members {
            let on_bar = item.raw.id == *bar_id;
            let most_room = most_room_id.as_deref() == Some(item.raw.id.as_str());
            let view = present(item, &preferred, most_room, on_bar, refreshed_at_ms);
            accounts.push(view);
        }

        let headline = headline_notices(&accounts, 2);
        if let Some(account) = accounts.iter().find(|account| account.id == *bar_id) {
            bar.push(BarChip {
                account_id: account.id.clone(),
                short_name: account.short_name.clone(),
                account_label: account.label.clone(),
                remaining_pct: account.remaining_pct,
                resets_at_ms: account.resets_at_ms,
                tone: account.tone,
                notice: join_field(&headline, |notice| notice.bar.as_str()),
                notice_detail: join_field(&headline, |notice| notice.detail.as_str()),
            });
        }

        groups.push(GroupView {
            service: *service,
            name: service.group_name().to_string(),
            accounts,
        });
    }

    let recommendation = most_room_id.as_ref().and_then(|id| {
        groups.iter().flat_map(|group| group.accounts.iter()).find(|account| &account.id == id).map(|account| {
            Recommendation {
                account_id: account.id.clone(),
                label: account.label.clone(),
                product_name: account.product_name.clone(),
                kind_label: account.kind_label.clone(),
                remaining_pct: account.remaining_pct.unwrap_or(0),
                window_label: account.window_label.clone(),
                resets_at_ms: account.resets_at_ms,
                action_label: account.action_label.clone(),
            }
        })
    });

    let worst_tone = bar.iter().map(|chip| chip.tone).max_by_key(|tone| tone.severity()).unwrap_or(Tone::Unknown);
    let mut headlines = Vec::new();
    for group in &groups {
        for notice in headline_notices(&group.accounts, 4) {
            if headlines.iter().any(|existing: &NoticeView| existing.detail == notice.detail) {
                continue;
            }
            headlines.push(notice);
            if headlines.len() == 4 {
                break;
            }
        }
        if headlines.len() == 4 {
            break;
        }
    }

    Snapshot {
        revision: 0,
        groups,
        bar,
        recommendation,
        demo_mode,
        dock,
        auto_hide: false,
        float_edge: FloatEdge::Bottom,
        float_along: 0.5,
        place_x: 0.92,
        place_y: 0.5,
        revealed: false,
        launches: 0,
        refreshed_at_ms,
        refresh_secs: clamp_refresh(refresh_secs),
        quota_line: QUOTA_LINE.to_string(),
        worst_tone,
        notices: headlines,
        announcements,
        announcements_at_ms,
    }
}

fn prepare(raw: RawAccount) -> Prepared {
    let (windows, note, source, notices, updated_at_ms) = match raw.reading.clone() {
        Some(reading) => (
            sanitize_windows(reading.windows),
            reading.note,
            reading.source,
            reading.notices,
            reading.updated_at_ms,
        ),
        None => (Vec::new(), String::new(), ReadingSource::None, Vec::new(), None),
    };
    let binding = binding_index(&windows);
    let ratio = binding.map(|index| windows[index].remaining);
    Prepared {
        raw,
        ratio,
        windows,
        binding,
        note,
        source,
        notices,
        updated_at_ms,
    }
}

fn present(
    item: &Prepared,
    preferred: &HashMap<ServiceId, String>,
    most_room: bool,
    on_bar: bool,
    refreshed_at_ms: i64,
) -> AccountView {
    let service = item.raw.service;
    let kind = item.raw.kind;
    let (remaining_pct, resets_at_ms, window_label, secondary, tone, status, note) = match item.binding {
        Some(index) => {
            let window = &item.windows[index];
            let secondary = secondary_line(&item.windows, index);
            let resets_at_ms = window
                .resets_in_secs
                .map(|secs| refreshed_at_ms.saturating_add((secs as i64).saturating_mul(1000)));
            let note = if item.note.is_empty() {
                String::new()
            } else {
                item.note.clone()
            };
            (
                Some(percent(window.remaining)),
                resets_at_ms,
                Some(window_phrase(&window.label)),
                secondary,
                Tone::from_ratio(Some(window.remaining)),
                ReadingStatus::Live,
                note,
            )
        }
        None => (
            None,
            None,
            None,
            None,
            Tone::Unknown,
            ReadingStatus::Unknown,
            if !item.note.is_empty() {
                item.note.clone()
            } else if item.source == ReadingSource::Cache {
                String::new()
            } else {
                "No local cache yet. Refresh will not call the API.".to_string()
            },
        ),
    };

    let preferred_id = preferred.get(&service);

    AccountView {
        id: item.raw.id.clone(),
        service,
        short_name: service.short_name().to_string(),
        group_name: service.group_name().to_string(),
        product_name: service.product_name(kind).to_string(),
        label: item.raw.label.clone(),
        kind,
        kind_label: kind.label().to_string(),
        remaining_pct,
        resets_at_ms,
        window_label,
        secondary,
        tone,
        status,
        source: item.source,
        note,
        has_credential: item.raw.has_credential,
        preferred: preferred_id.is_some_and(|id| id == &item.raw.id),
        most_room,
        on_bar,
        action_label: action_for(service, &item.raw.id, preferred),
        open_url: service.open_url(kind).to_string(),
        session_path: item.raw.session_path.clone(),
        notices: {
            let mut list: Vec<_> = item
                .notices
                .iter()
                .map(|notice| notices::qualify(service.short_name(), notice))
                .collect();
            list.sort_by_key(|notice| (notice.kind.rank(), notice.source.rank()));
            list
        },
        web_only: service.web_only(),
        updated_at_ms: item.binding.and(item.updated_at_ms),
    }
}

fn headline_notices(accounts: &[AccountView], cap: usize) -> Vec<NoticeView> {
    let mut all = Vec::new();
    for account in accounts {
        for notice in &account.notices {
            if all.iter().any(|existing: &NoticeView| existing.detail == notice.detail) {
                continue;
            }
            all.push(notice.clone());
        }
    }
    let official: Vec<NoticeKind> = all
        .iter()
        .filter(|notice| notice.source == NoticeSource::Official)
        .map(|notice| notice.kind)
        .collect();
    all.retain(|notice| {
        notice.source != NoticeSource::Tracker
            || !official.iter().any(|kind| notices::covers(*kind, notice.kind))
    });
    all.sort_by_key(|notice| (notice.kind.rank(), notice.source.rank()));
    all.truncate(cap);
    all
}

fn join_field(notices: &[NoticeView], field: impl Fn(&NoticeView) -> &str) -> Option<String> {
    let text = notices
        .iter()
        .map(field)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn live_preferred(
    preferred: &HashMap<ServiceId, String>,
    prepared: &[Prepared],
) -> HashMap<ServiceId, String> {
    preferred
        .iter()
        .filter(|(service, id)| {
            prepared
                .iter()
                .any(|item| item.raw.service == **service && &item.raw.id == *id)
        })
        .map(|(service, id)| (*service, id.clone()))
        .collect()
}

/// Open when this account is preferred, or when nothing on the service is.
/// Switch when another visible account on the same service is preferred.
fn action_for(service: ServiceId, id: &str, preferred: &HashMap<ServiceId, String>) -> String {
    match preferred.get(&service) {
        Some(preferred_id) if preferred_id == id => "Open".to_string(),
        Some(_) => "Switch".to_string(),
        None => "Open".to_string(),
    }
}

fn sanitize_windows(windows: Vec<LimitWindow>) -> Vec<LimitWindow> {
    windows
        .into_iter()
        .filter_map(|mut window| {
            if !window.remaining.is_finite() {
                return None;
            }
            window.remaining = window.remaining.clamp(0.0, 1.0);
            window.label = window.label.trim().to_string();
            if window.label.is_empty() {
                window.label = "window".to_string();
            }
            Some(window)
        })
        .collect()
}

fn binding_index(windows: &[LimitWindow]) -> Option<usize> {
    windows
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| {
            left.remaining
                .partial_cmp(&right.remaining)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, _)| index)
}

fn secondary_line(windows: &[LimitWindow], binding: usize) -> Option<String> {
    let (index, window) = windows
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != binding)
        .min_by(|(_, left), (_, right)| {
            left.remaining
                .partial_cmp(&right.remaining)
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
    let _ = index;
    Some(format!("{} {}%", window.label, percent(window.remaining)))
}

/// Lower remaining first. Unknown readings sort after known ones.
fn cmp_critical(left: &Prepared, right: &Prepared) -> std::cmp::Ordering {
    cmp_option_ratio(left.ratio, right.ratio).then_with(|| left.raw.label.cmp(&right.raw.label))
}

fn cmp_option_ratio(left: Option<f64>, right: Option<f64>) -> std::cmp::Ordering {
    match (left, right) {
        (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

/// Higher remaining first. Longer reset wins a tie so a fresh window beats a stale one.
fn cmp_room(left: &Prepared, right: &Prepared) -> std::cmp::Ordering {
    let ratio = match (left.ratio, right.ratio) {
        (Some(a), Some(b)) => a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal),
        _ => std::cmp::Ordering::Equal,
    };
    ratio.then_with(|| {
        let left_reset = left.binding.and_then(|index| left.windows[index].resets_in_secs).unwrap_or(0);
        let right_reset = right
            .binding
            .and_then(|index| right.windows[index].resets_in_secs)
            .unwrap_or(0);
        left_reset.cmp(&right_reset)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::fixtures;

    fn window(label: &str, remaining: f64, resets: u64) -> LimitWindow {
        LimitWindow {
            label: label.into(),
            remaining,
            resets_in_secs: Some(resets),
        }
    }

    fn reading(windows: Vec<LimitWindow>) -> CapacityReading {
        CapacityReading {
            windows,
            note: String::new(),
            source: ReadingSource::Cache,
            notices: Vec::new(),
            updated_at_ms: None,
        }
    }

    fn account(id: &str, service: ServiceId, label: &str, kind: AccountKind, reading: Option<CapacityReading>) -> RawAccount {
        RawAccount {
            id: id.into(),
            service,
            label: label.into(),
            kind,
            session_path: None,
            has_credential: false,
            reading,
        }
    }

    #[test]
    fn binding_window_is_the_tighter_limit() {
        let snapshot = assemble(
            vec![account(
                "c",
                ServiceId::Claude,
                "Work",
                AccountKind::Cli,
                Some(reading(vec![window("5h", 0.28, 4320), window("Weekly", 0.61, 273600)])),
            )],
            &HashMap::new(),
            false,
            Dock::Top,
            1_000_000,
            60,
            true,
            None,
        );
        let view = &snapshot.groups[0].accounts[0];
        assert_eq!(view.remaining_pct, Some(28));
        assert_eq!(view.window_label.as_deref(), Some("5h window"));
        assert_eq!(view.secondary.as_deref(), Some("Weekly 61%"));
        assert_eq!(view.tone, Tone::Critical);
        assert_eq!(view.resets_at_ms, Some(1_000_000 + 4320 * 1000));
    }

    #[test]
    fn demo_story_picks_the_tight_bar_and_the_open_account() {
        let snapshot = assemble(
            fixtures::demo_accounts(5_000_000, 0),
            &HashMap::new(),
            true,
            Dock::Top,
            5_000_000,
            60,
            true,
            None,
        );
        let names: Vec<_> = snapshot.bar.iter().map(|chip| chip.short_name.as_str()).collect();
        assert_eq!(names, vec!["Claude Code", "Grok", "Codex", "Antigravity"]);
        assert_eq!(snapshot.bar[0].remaining_pct, Some(28));
        assert_eq!(snapshot.bar[0].tone, Tone::Critical);
        assert_eq!(snapshot.bar[1].remaining_pct, Some(45));
        assert_eq!(snapshot.worst_tone, Tone::Critical);

        let rec = snapshot.recommendation.expect("most room");
        assert_eq!(rec.account_id, "demo-claude-personal");
        assert_eq!(rec.remaining_pct, 81);
        assert_eq!(rec.action_label, "Open");
        assert!(snapshot.quota_line.contains("does not spend quota"));

        assert_eq!(snapshot.bar[0].notice.as_deref(), Some("Free reset · Weekly ×2"));
        assert_eq!(
            snapshot.bar[0].notice_detail.as_deref(),
            Some("Claude free reset available · Weekly doubled until Jan 3")
        );
        assert_eq!(snapshot.bar[1].notice, None);
        assert_eq!(snapshot.bar[2].notice, None);
        assert_eq!(snapshot.bar[3].notice.as_deref(), Some("Reset announced"));
        assert_eq!(snapshot.notices[0].detail, "Claude free reset available");
        assert_eq!(snapshot.notices[1].detail, "Weekly doubled until Jan 3");
        assert_eq!(snapshot.notices[2].detail, "Antigravity usage reset announced");
        assert_eq!(snapshot.notices[2].source, NoticeSource::Tracker);
    }

    #[test]
    fn switch_appears_only_after_a_preference() {
        let mut preferred = HashMap::new();
        preferred.insert(ServiceId::Claude, "demo-claude-work".to_string());
        let snapshot = assemble(
            fixtures::demo_accounts(0, 0),
            &preferred,
            true,
            Dock::Taskbar,
            0,
            60,
            true,
            None,
        );
        let claude = &snapshot.groups.iter().find(|group| group.service == ServiceId::Claude).unwrap().accounts;
        let work = claude.iter().find(|account| account.id == "demo-claude-work").unwrap();
        let personal = claude.iter().find(|account| account.id == "demo-claude-personal").unwrap();
        assert_eq!(work.action_label, "Open");
        assert!(work.preferred);
        assert_eq!(personal.action_label, "Switch");
        assert!(personal.most_room);
        assert_eq!(snapshot.recommendation.unwrap().action_label, "Switch");
    }

    #[test]
    fn unknown_reading_does_not_outrank_a_known_one() {
        let snapshot = assemble(
            vec![
                account("known", ServiceId::Grok, "Known", AccountKind::Web, Some(reading(vec![window("session", 0.40, 60)]))),
                account("missing", ServiceId::Grok, "Missing", AccountKind::Cli, None),
            ],
            &HashMap::new(),
            false,
            Dock::Top,
            0,
            60,
            true,
            None,
        );
        assert_eq!(snapshot.bar.len(), 1);
        assert_eq!(snapshot.bar[0].account_id, "known");
        assert_eq!(snapshot.recommendation.unwrap().account_id, "known");
        assert_eq!(snapshot.groups[0].accounts[0].id, "known");
        assert_eq!(snapshot.groups[0].accounts[1].status, ReadingStatus::Unknown);
        assert!(snapshot.groups[0].accounts[1].note.contains("will not call the API"));
    }

    #[test]
    fn accounts_without_a_number_share_one_card_row() {
        let known = |id: &str, service, remaining| {
            let mut found = reading(vec![window("Weekly", remaining, 600)]);
            found.updated_at_ms = Some(5_000);
            account(id, service, id, AccountKind::Cli, Some(found))
        };
        let build = |raw| assemble(raw, &HashMap::new(), false, Dock::Taskbar, 0, 60, true, None);
        let snapshot = build(vec![
            account("none", ServiceId::Claude, "none", AccountKind::Cli, None),
            known("roomy", ServiceId::Grok, 0.9),
            account("also-none", ServiceId::Gemini, "also-none", AccountKind::Cli, None),
            known("tight", ServiceId::Openai, 0.2),
        ]);
        let order: Vec<_> = snapshot.groups.iter().map(|group| group.accounts[0].id.as_str()).collect();
        assert_eq!(&order[..2], ["tight", "roomy"]);
        assert_eq!(snapshot.card_rows(), 3);
        assert_eq!(snapshot.groups[0].accounts[0].updated_at_ms, Some(5_000));
        assert_eq!(snapshot.find("none").unwrap().updated_at_ms, None);
        assert_eq!(build(vec![known("only", ServiceId::Claude, 0.5)]).card_rows(), 1);
        assert_eq!(build(Vec::new()).card_rows(), 0);
        let web = build(vec![account("r", ServiceId::Replit, "Web", AccountKind::Web, None)]);
        assert!(web.find("r").unwrap().web_only);
        assert_eq!(web.find("r").unwrap().remaining_pct, None);
        assert_eq!(web.card_rows(), 1);
    }

    #[test]
    fn a_missing_preference_does_not_force_switch() {
        let mut preferred = HashMap::new();
        preferred.insert(ServiceId::Claude, "demo-claude-personal".into());
        let snapshot = assemble(
            vec![account(
                "demo-claude-work",
                ServiceId::Claude,
                "Work",
                AccountKind::Cli,
                Some(reading(vec![window("5h", 0.28, 100)])),
            )],
            &preferred,
            false,
            Dock::Top,
            0,
            60,
            true,
            None,
        );
        assert_eq!(snapshot.groups[0].accounts[0].action_label, "Open");
        assert!(!snapshot.groups[0].accounts[0].preferred);
    }
}
