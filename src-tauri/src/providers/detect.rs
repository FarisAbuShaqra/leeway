//! Tools Leeway can only notice. A folder in the home directory says the tool is
//! here. Nothing inside it is opened, apart from a `leeway-usage.json` the user
//! puts there. None of these has a source of remaining usage that is safe to read.

use super::claude::session_cache;
use super::{DiscoveredAccount, RefreshContext, UsageProvider, stable_id};
use crate::models::{AccountKind, CapacityReading, ServiceId, StoredAccount};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub struct FolderProvider {
    service: ServiceId,
    /// Variable the tool itself uses to move its folder.
    env: Option<&'static str>,
    folder: &'static str,
}

pub const COPILOT: FolderProvider = FolderProvider {
    service: ServiceId::Copilot,
    env: Some("COPILOT_HOME"),
    folder: ".copilot",
};
pub const CURSOR: FolderProvider = FolderProvider {
    service: ServiceId::Cursor,
    env: Some("CURSOR_CONFIG_DIR"),
    folder: ".cursor",
};
pub const KIMI: FolderProvider = FolderProvider {
    service: ServiceId::Kimi,
    env: Some("KIMI_CODE_HOME"),
    folder: ".kimi-code",
};
pub const MUSE: FolderProvider = FolderProvider {
    service: ServiceId::Muse,
    env: None,
    folder: ".config/muse",
};

/// The folder a tool uses: its own variable when that points at a folder, else the default.
pub fn tool_home(home: &Path, folder: &str, moved: Option<OsString>) -> Option<PathBuf> {
    let moved = moved.filter(|value| !value.is_empty()).map(PathBuf::from);
    if let Some(dir) = moved.filter(|dir| dir.is_dir()) {
        return Some(dir);
    }
    let dir = folder.split('/').fold(home.to_path_buf(), |path, part| path.join(part));
    dir.is_dir().then_some(dir)
}

impl UsageProvider for FolderProvider {
    fn id(&self) -> ServiceId {
        self.service
    }

    fn discover(&self, home: &Path) -> Vec<DiscoveredAccount> {
        let Some(dir) = tool_home(home, self.folder, self.env.and_then(|name| std::env::var_os(name))) else {
            return Vec::new();
        };
        let prefix = self.service.as_str();
        let key = format!("{prefix}:{}", dir.display());
        vec![DiscoveredAccount {
            account: StoredAccount {
                id: stable_id(prefix, &key),
                service: self.service,
                label: "Found on this PC".to_string(),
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

/// Replit runs in the browser. There is nothing to find, and never a number to show.
pub struct ReplitProvider;

impl UsageProvider for ReplitProvider {
    fn id(&self) -> ServiceId {
        ServiceId::Replit
    }

    fn read_cached(&self, _ctx: &RefreshContext, _account: &StoredAccount) -> Option<CapacityReading> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_enough_and_a_missing_one_finds_nothing() {
        let root = std::env::temp_dir().join(format!("leeway-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".kimi-code")).unwrap();
        std::fs::create_dir_all(root.join(".config").join("muse")).unwrap();
        std::fs::create_dir_all(root.join("moved")).unwrap();
        assert_eq!(tool_home(&root, ".kimi-code", None), Some(root.join(".kimi-code")));
        assert_eq!(tool_home(&root, ".config/muse", None), Some(root.join(".config").join("muse")));
        assert_eq!(tool_home(&root, ".cursor", None), None);
        let moved = Some(root.join("moved").into_os_string());
        assert_eq!(tool_home(&root, ".cursor", moved), Some(root.join("moved")));
        let gone = Some(root.join("gone").into_os_string());
        assert_eq!(tool_home(&root, ".kimi-code", gone), Some(root.join(".kimi-code")));
        let found = MUSE.discover(&root);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].account.service, ServiceId::Muse);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn replit_never_shows_a_percentage() {
        let root = std::env::temp_dir().join(format!("leeway-replit-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("r1.json"), r#"{ "windows": [ { "label": "Weekly", "remainingPct": 50 } ] }"#).unwrap();
        let account = StoredAccount {
            id: "r1".into(),
            service: ServiceId::Replit,
            label: "Web".into(),
            kind: AccountKind::Web,
            session_path: None,
            has_credential: false,
            discovery_key: None,
        };
        let ctx = RefreshContext { cache_dir: root.clone(), now_ms: 0 };
        assert!(ReplitProvider.read_cached(&ctx, &account).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
