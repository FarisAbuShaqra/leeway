//! Claude. Discovers a local Claude Code home without reading its tokens.
//!
//! `~/.claude.json` is opened only to copy `oauthAccount.emailAddress` into
//! the account label. The rest of the file, including any session key, is
//! dropped with the parsed value.

use super::{DiscoveredAccount, UsageProvider, stable_id};
use crate::models::{AccountKind, ServiceId, StoredAccount};
use std::path::{Path, PathBuf};

pub struct ClaudeProvider;

impl UsageProvider for ClaudeProvider {
    fn id(&self) -> ServiceId {
        ServiceId::Claude
    }

    fn discover(&self, home: &Path) -> Vec<DiscoveredAccount> {
        let dir = home.join(".claude");
        let config = home.join(".claude.json");
        if !dir.is_dir() && !config.is_file() {
            return Vec::new();
        }
        let session = if dir.is_dir() { dir.clone() } else { home.to_path_buf() };
        let key = format!("claude:{}", session.display());
        let label = config
            .is_file()
            .then(|| read_email(&config))
            .flatten()
            .unwrap_or_else(|| "CLI session".to_string());
        vec![account(key, label, session)]
    }

    fn extra_cache_paths(&self, account: &StoredAccount) -> Vec<PathBuf> {
        session_cache(account)
    }
}

fn account(key: String, label: String, session: PathBuf) -> DiscoveredAccount {
    DiscoveredAccount {
        account: StoredAccount {
            id: stable_id("claude", &key),
            service: ServiceId::Claude,
            label,
            kind: AccountKind::Cli,
            session_path: Some(session.display().to_string()),
            has_credential: false,
            discovery_key: Some(key.clone()),
        },
        key,
    }
}

fn read_email(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 1_048_576 {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    email_from_claude_json(&text)
}

pub fn email_from_claude_json(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let email = value.get("oauthAccount")?.get("emailAddress")?.as_str()?.trim();
    if email.is_empty() || email.len() > 254 || email.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    Some(email.to_string())
}

pub(crate) fn session_cache(account: &StoredAccount) -> Vec<PathBuf> {
    account
        .session_path
        .as_ref()
        .map(|path| vec![PathBuf::from(path).join("leeway-usage.json")])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_parse_drops_everything_else() {
        let text = r#"{
            "oauthAccount": { "emailAddress": "ada@example.com", "accessToken": "sk-secret" },
            "sessionKey": "sk-other"
        }"#;
        assert_eq!(email_from_claude_json(text).as_deref(), Some("ada@example.com"));
    }

    #[test]
    fn discover_requires_a_claude_home() {
        let root = std::env::temp_dir().join(format!("leeway-claude-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".claude")).unwrap();
        std::fs::write(
            root.join(".claude.json"),
            r#"{ "oauthAccount": { "emailAddress": "ada@example.com", "accessToken": "sk-secret" } }"#,
        )
        .unwrap();
        let found = ClaudeProvider.discover(&root);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].account.label, "ada@example.com");
        assert_eq!(found[0].account.kind, AccountKind::Cli);
        assert!(!found[0].account.has_credential);
        let _ = std::fs::remove_dir_all(&root);
    }
}
