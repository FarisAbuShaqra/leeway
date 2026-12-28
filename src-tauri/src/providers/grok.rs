//! Grok. Discovers `~/.grok` and otherwise waits for a cache file.

use super::claude::session_cache;
use super::{DiscoveredAccount, UsageProvider, stable_id};
use crate::models::{AccountKind, ServiceId, StoredAccount};
use std::path::{Path, PathBuf};

pub struct GrokProvider;

impl UsageProvider for GrokProvider {
    fn id(&self) -> ServiceId {
        ServiceId::Grok
    }

    fn discover(&self, home: &Path) -> Vec<DiscoveredAccount> {
        let dir = home.join(".grok");
        if !dir.is_dir() {
            return Vec::new();
        }
        let key = format!("grok:{}", dir.display());
        vec![DiscoveredAccount {
            account: StoredAccount {
                id: stable_id("grok", &key),
                service: ServiceId::Grok,
                label: "Grok CLI".to_string(),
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
