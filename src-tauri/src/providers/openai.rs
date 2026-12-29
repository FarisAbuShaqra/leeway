//! Codex is the coding account. A leftover ChatGPT web account can share
//! `ServiceId::Openai`, but discovery only notices the CLI home.
//!
//! Discovery checks that `~/.codex`, or the folder in `CODEX_HOME`, exists.
//! It does not open `auth.json`. Limits come from the session logs.

use super::claude::session_cache;
use super::{DiscoveredAccount, RefreshContext, UsageProvider, codex_log, stable_id};
use crate::models::{AccountKind, CapacityReading, ServiceId, StoredAccount};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub struct OpenAiProvider;

impl UsageProvider for OpenAiProvider {
    fn id(&self) -> ServiceId {
        ServiceId::Openai
    }

    fn discover(&self, home: &Path) -> Vec<DiscoveredAccount> {
        let Some(dir) = codex_home(home, std::env::var_os("CODEX_HOME")) else {
            return Vec::new();
        };
        let key = format!("codex:{}", dir.display());
        vec![DiscoveredAccount {
            account: StoredAccount {
                id: stable_id("codex", &key),
                service: ServiceId::Openai,
                label: "Codex CLI".to_string(),
                kind: AccountKind::Cli,
                session_path: Some(dir.display().to_string()),
                has_credential: false,
                discovery_key: Some(key.clone()),
            },
            key,
        }]
    }

    fn extra_cache_paths(&self, account: &StoredAccount) -> Vec<PathBuf> {
        session_cache(account)
    }

    fn read_cached(&self, ctx: &RefreshContext, account: &StoredAccount) -> Option<CapacityReading> {
        if let Some(reading) = self.read_supplied(ctx, account) {
            return Some(reading);
        }
        if account.kind != AccountKind::Cli {
            return None;
        }
        codex_log::read(Path::new(account.session_path.as_ref()?), ctx.now_ms)
    }
}

/// `CODEX_HOME` when it points at a folder, else `~/.codex`.
fn codex_home(home: &Path, moved: Option<OsString>) -> Option<PathBuf> {
    let moved = moved.filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(dir) = moved.filter(|dir| dir.is_dir()) {
        return Some(dir);
    }
    let dir = home.join(".codex");
    dir.is_dir().then_some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_home_is_respected() {
        let root = std::env::temp_dir().join(format!("leeway-codex-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".codex")).unwrap();
        std::fs::create_dir_all(root.join("moved")).unwrap();
        assert_eq!(codex_home(&root, None), Some(root.join(".codex")));
        assert_eq!(codex_home(&root, Some(root.join("moved").into_os_string())), Some(root.join("moved")));
        assert_eq!(codex_home(&root, Some(root.join("gone").into_os_string())), Some(root.join(".codex")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_supplied_file_wins_over_the_logs() {
        let root = std::env::temp_dir().join(format!("leeway-codex-wins-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let day = root.join("sessions").join("2026").join("12").join("27");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(
            day.join("rollout-a.jsonl"),
            r#"{"timestamp":"2026-12-27T23:00:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","primary":{"used_percent":7.0,"window_minutes":10080,"resets_at":1798689600}}}}"#,
        )
        .unwrap();
        let account = StoredAccount {
            id: "codex-test".into(),
            service: ServiceId::Openai,
            label: "Codex CLI".into(),
            kind: AccountKind::Cli,
            session_path: Some(root.display().to_string()),
            has_credential: false,
            discovery_key: None,
        };
        let ctx = RefreshContext {
            cache_dir: root.join("cache"),
            now_ms: 1_798_416_000_000,
        };
        let from_logs = OpenAiProvider.read_cached(&ctx, &account).expect("logs");
        assert!((from_logs.windows[0].remaining - 0.93).abs() < 0.001);
        std::fs::write(
            root.join("leeway-usage.json"),
            r#"{ "windows": [ { "label": "Weekly", "remainingPct": 50, "resetsAt": 1798689600 } ] }"#,
        )
        .unwrap();
        let supplied = OpenAiProvider.read_cached(&ctx, &account).expect("file");
        assert!((supplied.windows[0].remaining - 0.50).abs() < 0.001);
        assert!(supplied.updated_at_ms.is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn discover_ignores_auth_json_contents() {
        let root = std::env::temp_dir().join(format!("leeway-codex-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".codex")).unwrap();
        std::fs::write(root.join(".codex").join("auth.json"), r#"{ "token": "sk-secret" }"#).unwrap();
        let found = OpenAiProvider.discover(&root);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].account.label, "Codex CLI");
        assert_eq!(found[0].account.service, ServiceId::Openai);
        let _ = std::fs::remove_dir_all(&root);
    }
}
