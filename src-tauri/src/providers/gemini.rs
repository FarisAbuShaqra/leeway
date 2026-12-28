//! Antigravity. The CLI and the app keep their home in `~/.gemini`.
//! Discovery checks that the directory exists. It does not read tokens.

use super::claude::session_cache;
use super::{DiscoveredAccount, UsageProvider, stable_id};
use crate::models::{AccountKind, ServiceId, StoredAccount};
use std::path::{Path, PathBuf};

pub struct GeminiProvider;

impl UsageProvider for GeminiProvider {
    fn id(&self) -> ServiceId {
        ServiceId::Gemini
    }

    fn discover(&self, home: &Path) -> Vec<DiscoveredAccount> {
        let dir = home.join(".gemini");
        if !dir.is_dir() {
            return Vec::new();
        }
        let key = format!("gemini:{}", dir.display());
        vec![DiscoveredAccount {
            account: StoredAccount {
                id: stable_id("gemini", &key),
                service: ServiceId::Gemini,
                label: "Antigravity".to_string(),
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
