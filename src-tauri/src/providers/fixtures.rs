//! Demo accounts. Numbers are fixed so the bar tells the same story every launch.
//! Reset timers count down from process start and wrap, so a long-lived demo
//! does not expire.

use crate::models::{
    AccountKind, CapacityNotice, CapacityReading, LimitWindow, NoticeKind, NoticeSource, RawAccount,
    ReadingSource, ServiceId, ticking,
};

pub fn is_demo_id(id: &str) -> bool {
    id.starts_with("demo-")
}

pub fn demo_accounts(now_ms: i64, elapsed_secs: u64) -> Vec<RawAccount> {
    let mut accounts = vec![
        demo(
            "demo-claude-work",
            ServiceId::Claude,
            "Work",
            AccountKind::Cli,
            vec![
                window("5h", 0.28, ticking(4320, elapsed_secs)),
                window("Weekly", 0.61, ticking(273_600, elapsed_secs)),
            ],
            "5h window is the tight one.",
            vec![
                CapacityNotice {
                    kind: NoticeKind::FreeReset,
                    source: NoticeSource::Official,
                    bar: "Free reset".to_string(),
                    detail: "Claude free reset available".to_string(),
                    until_ms: None,
                },
                CapacityNotice {
                    kind: NoticeKind::Boost,
                    source: NoticeSource::Official,
                    bar: "Weekly ×2".to_string(),
                    detail: "Weekly doubled until Jan 3".to_string(),
                    until_ms: None,
                },
            ],
        ),
        demo(
            "demo-claude-personal",
            ServiceId::Claude,
            "Laptop",
            AccountKind::Cli,
            vec![window("5h", 0.81, ticking(14_520, elapsed_secs))],
            "Widest margin of the set.",
            Vec::new(),
        ),
        demo(
            "demo-openai-codex",
            ServiceId::Openai,
            "Dev",
            AccountKind::Cli,
            vec![window("5h", 0.70, ticking(22_200, elapsed_secs))],
            "Sample Codex CLI session.",
            Vec::new(),
        ),
        demo(
            "demo-antigravity",
            ServiceId::Gemini,
            "Local",
            AccountKind::Cli,
            vec![window("session", 0.71, ticking(11_040, elapsed_secs))],
            "",
            vec![CapacityNotice {
                kind: NoticeKind::Announced,
                source: NoticeSource::Tracker,
                bar: "Reset announced".to_string(),
                detail: "Antigravity usage reset announced".to_string(),
                until_ms: None,
            }],
        ),
        demo(
            "demo-grok-default",
            ServiceId::Grok,
            "Build",
            AccountKind::Cli,
            vec![window("session", 0.45, ticking(3300, elapsed_secs))],
            "",
            Vec::new(),
        ),
    ];
    // Fixed ages, so the sample card reads the same every time.
    for (account, minutes) in accounts.iter_mut().zip([2, 14, 5, 31, 8]) {
        if let Some(reading) = account.reading.as_mut() {
            reading.updated_at_ms = Some(now_ms - minutes * 60_000);
        }
    }
    accounts
}

fn demo(
    id: &str,
    service: ServiceId,
    label: &str,
    kind: AccountKind,
    windows: Vec<LimitWindow>,
    note: &str,
    notices: Vec<CapacityNotice>,
) -> RawAccount {
    RawAccount {
        id: id.to_string(),
        service,
        label: label.to_string(),
        kind,
        session_path: None,
        has_credential: false,
        reading: Some(CapacityReading {
            windows,
            note: note.to_string(),
            source: ReadingSource::Demo,
            notices,
            updated_at_ms: None,
        }),
    }
}

fn window(label: &str, remaining: f64, resets_in_secs: u64) -> LimitWindow {
    LimitWindow {
        label: label.to_string(),
        remaining,
        resets_in_secs: Some(resets_in_secs),
    }
}
