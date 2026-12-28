//! Codex is the coding account. A leftover ChatGPT web account can share
//! `ServiceId::Openai`, but discovery only notices the CLI home.
//!
//! Discovery checks that `~/.codex` exists. It does not open `auth.json`.

use super::claude::session_cache;
use super::{DiscoveredAccount, UsageProvider, stable_id};
use crate::models::{AccountKind, ServiceId, StoredAccount};
use std::path::{Path, PathBuf};

pub struct OpenAiProvider;

impl UsageProvider for OpenAiProvider {
    fn id(&self) -> ServiceId {
        ServiceId::Openai
    }

    fn discover(&self, home: &Path) -> Vec<DiscoveredAccount> {
        let dir = home.join(".codex");
        if !dir.is_dir() {
            return Vec::new();
        }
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
