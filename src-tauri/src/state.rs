//! Config, account list, and the snapshot for this refresh.
//!
//! Window placement and the tray live elsewhere so this file can stay
//! about data. Mutations save `config.json` before they return. Secrets
//! are written through `credentials` and are not part of the file.

use crate::credentials;
use crate::models::*;
use crate::notices;
use crate::providers::fixtures;
use crate::providers::{RefreshContext, Registry, home_dir};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;
use tauri::Manager;

const MAX_ACCOUNTS: usize = 24;

pub struct AppState {
    inner: Mutex<Inner>,
}

pub struct Inner {
    pub config: AppConfig,
    pub config_dir: PathBuf,
    pub started: Instant,
    /// Runtime only. The control starts closed. A short hover opens the card. A click toggles it.
    pub revealed: bool,
    launches: u32,
    /// Snapshots taken so far. Atomic because `snapshot` only borrows.
    revision: AtomicU64,
    registry: Registry,
    tracker_body: Option<String>,
    tracker_fetched_at: Option<i64>,
    book: ReadingBook,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAccount {
    pub service: ServiceId,
    pub label: String,
    pub kind: AccountKind,
    pub session_path: Option<String>,
    pub secret: Option<String>,
}

impl AppState {
    pub fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poison| poison.into_inner())
    }
}

pub fn load(config_dir: PathBuf) -> AppState {
    let path = config_dir.join("config.json");
    let config = read_config(&path);
    let revealed = false;
    let tracker = read_tracker(&config_dir.join("tracker.json"));
    AppState {
        inner: Mutex::new(Inner {
            config,
            config_dir: config_dir.clone(),
            started: Instant::now(),
            revealed,
            launches: 0,
            revision: AtomicU64::new(0),
            registry: Registry::builtin(),
            tracker_body: tracker.as_ref().map(|file| file.body.clone()),
            tracker_fetched_at: tracker.map(|file| file.fetched_at_ms),
            book: read_book(&config_dir.join("readings.json")),
        }),
    }
}

impl Inner {
    pub fn snapshot(&self) -> Snapshot {
        let elapsed = self.started.elapsed().as_secs();
        let now = now_ms();
        let mut raw = Vec::new();
        if self.config.demo_mode {
            raw.extend(fixtures::demo_accounts(now, elapsed));
        }
        let ctx = RefreshContext {
            cache_dir: self.config_dir.join("cache"),
            now_ms: now,
        };
        for account in self.config.accounts.iter().filter(|account| still_installed(account)) {
            let reading = self.registry.read_cached(account.service, &ctx, account);
            raw.push(RawAccount::from_stored(account, reading));
        }
        self.attach_notices(&mut raw, now);
        assemble_from(raw, self, now)
    }

    /// Compare this cache read with the previous one. A jump to a full window
    /// while the old countdown still had time left becomes an official free reset.
    /// Demo accounts are skipped so the sample timers cannot trip the detector.
    pub fn observe_readings(&mut self) {
        if self.config.demo_mode {
            return;
        }
        let now = now_ms();
        let ctx = RefreshContext {
            cache_dir: self.config_dir.join("cache"),
            now_ms: now,
        };
        let mut changed = false;
        for account in &self.config.accounts {
            let Some(reading) = self.registry.read_cached(account.service, &ctx, account) else {
                continue;
            };
            let Some(window) = reading.windows.iter().min_by(|left, right| {
                left.remaining
                    .partial_cmp(&right.remaining)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }) else {
                continue;
            };
            let Some(secs) = window.resets_in_secs else {
                continue;
            };
            let resets_at = now.saturating_add((secs as i64).saturating_mul(1000));
            let next = notices::Sample {
                remaining: window.remaining,
                resets_at_ms: resets_at,
                seen_at_ms: now,
            };
            if let Some(previous) = self.book.samples.get(&account.id).cloned() {
                if notices::off_schedule(&previous, next.remaining, now) {
                    self.book
                        .detected
                        .insert(account.id.clone(), vec![notices::free_reset_hit(now, resets_at)]);
                } else if next.remaining < 0.90 {
                    self.book.detected.remove(&account.id);
                }
            }
            self.book.samples.insert(account.id.clone(), next);
            changed = true;
        }
        for hits in self.book.detected.values_mut() {
            hits.retain(|hit| hit.expires_at_ms > now);
        }
        self.book.detected.retain(|_, hits| !hits.is_empty());
        if changed {
            let _ = self.save_book();
        }
    }

    pub fn set_announcements(&mut self, enabled: bool) -> Result<(), String> {
        self.config.announcements = enabled;
        self.save()
    }

    pub fn store_tracker(&mut self, body: String, fetched_at_ms: i64) -> Result<(), String> {
        self.tracker_body = Some(body.clone());
        self.tracker_fetched_at = Some(fetched_at_ms);
        let file = TrackerFile { fetched_at_ms, body };
        let path = self.config_dir.join("tracker.json");
        let encoded = serde_json::to_string(&file).map_err(|err| err.to_string())?;
        write_atomic(&path, encoded.as_bytes())
    }

    fn attach_notices(&self, raw: &mut [RawAccount], now: i64) {
        let feed = if self.config.announcements {
            self.tracker_body
                .as_deref()
                .map(|body| notices::parse_tracker(body, now))
                .unwrap_or_default()
        } else {
            HashMap::new()
        };
        for account in raw.iter_mut() {
            let detected = if fixtures::is_demo_id(&account.id) {
                Vec::new()
            } else {
                self.active_hits(&account.id, now)
            };
            let incoming = feed.get(&account.service).map(Vec::as_slice).unwrap_or(&[]);
            let mut existing = account
                .reading
                .as_ref()
                .map(|reading| reading.notices.clone())
                .unwrap_or_default();
            existing.extend(detected);
            let notices = notices::apply_feed(existing, incoming, self.config.announcements);
            if let Some(reading) = account.reading.as_mut() {
                reading.notices = notices;
                continue;
            }
            if notices.is_empty() {
                continue;
            }
            account.reading = Some(CapacityReading {
                windows: Vec::new(),
                note: String::new(),
                source: ReadingSource::None,
                notices,
                updated_at_ms: None,
            });
        }
    }

    fn active_hits(&self, id: &str, now: i64) -> Vec<CapacityNotice> {
        self.book
            .detected
            .get(id)
            .map(|hits| {
                hits.iter()
                    .filter(|hit| hit.expires_at_ms > now)
                    .map(notices::DetectedNotice::as_notice)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn save_book(&self) -> Result<(), String> {
        let path = self.config_dir.join("readings.json");
        let body = serde_json::to_string(&self.book).map_err(|err| err.to_string())?;
        write_atomic(&path, body.as_bytes())
    }

    /// Pull in CLI homes. Returns true when the account list changed.
    /// Skipped while the demo is on, so sample numbers stay a clean set
    /// until the user asks for the machine's own sessions.
    pub fn sync_discovered(&mut self) -> Result<bool, String> {
        if self.config.demo_mode {
            return Ok(false);
        }
        let Some(home) = home_dir() else {
            return Ok(false);
        };
        let found = self.registry.discover_all(&home);
        let mut changed = false;
        for item in found {
            let suppressed = self.config.suppressed_discovery.iter().any(|key| key == &item.key);
            let exists = self
                .config
                .accounts
                .iter()
                .any(|account| account.discovery_key.as_deref() == Some(item.key.as_str()));
            if suppressed || exists {
                continue;
            }
            if self.config.accounts.len() >= MAX_ACCOUNTS {
                break;
            }
            self.config.accounts.push(item.account);
            changed = true;
        }
        if changed {
            self.save()?;
        }
        Ok(changed)
    }

    pub fn add_account(&mut self, incoming: NewAccount) -> Result<(), String> {
        let incoming = if incoming.service.web_only() { as_web_link(incoming) } else { incoming };
        if self.config.accounts.len() >= MAX_ACCOUNTS {
            return Err("Leeway keeps this list small. Remove one first.".into());
        }
        let label = clean_label(&incoming.label)?;
        let session_path = clean_path(incoming.session_path)?;
        let secret = clean_secret(incoming.secret)?;
        let id = allocate_id(incoming.service);
        if let Some(secret) = &secret {
            credentials::store_secret(&id, secret)?;
        }
        self.config.accounts.push(StoredAccount {
            id: id.clone(),
            service: incoming.service,
            label,
            kind: incoming.kind,
            session_path,
            has_credential: secret.is_some(),
            discovery_key: None,
        });
        if let Err(err) = self.save() {
            self.config.accounts.pop();
            if secret.is_some() {
                let _ = credentials::delete_secret(&id);
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn remove_account(&mut self, id: &str) -> Result<(), String> {
        if fixtures::is_demo_id(id) && !self.config.accounts.iter().any(|account| account.id == id) {
            return Err("Demo accounts stay until you turn the demo off.".into());
        }
        let position = self
            .config
            .accounts
            .iter()
            .position(|account| account.id == id)
            .ok_or_else(|| "No account with that id.".to_string())?;
        if self.config.accounts[position].has_credential {
            credentials::delete_secret(id)?;
            self.config.accounts[position].has_credential = false;
        }
        let account = self.config.accounts.remove(position);
        if let Some(key) = account.discovery_key {
            if !self.config.suppressed_discovery.iter().any(|existing| existing == &key) {
                self.config.suppressed_discovery.push(key);
            }
        }
        self.config.preferred.retain(|_, preferred_id| preferred_id != id);
        self.save()
    }

    pub fn prefer(&mut self, service: ServiceId, id: &str) -> Result<(), String> {
        self.config.preferred.insert(service, id.to_string());
        self.save()
    }

    pub fn set_dock(&mut self, dock: Dock) -> Result<(), String> {
        self.config.dock = match dock {
            Dock::Top => Dock::Taskbar,
            other => other,
        };
        if self.config.auto_hide {
            self.revealed = false;
        }
        self.save()
    }

    pub fn set_auto_hide(&mut self, enabled: bool) -> Result<(), String> {
        self.config.auto_hide = enabled;
        self.revealed = !enabled;
        self.save()
    }

    pub fn pin_float(&mut self, edge: FloatEdge, along: f64) -> Result<(), String> {
        if !along.is_finite() {
            return Err("That position is not on the screen.".into());
        }
        self.config.dock = Dock::Float;
        self.config.float_edge = edge;
        self.config.float_along = along.clamp(0.0, 1.0);
        self.save()
    }

    /// Returns whether the window geometry should be applied again.
    pub fn place_dot(&mut self, x: f64, y: f64) -> Result<(), String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("That position is not on the screen.".into());
        }
        self.config.place_x = x.clamp(0.0, 1.0);
        self.config.place_y = y.clamp(0.0, 1.0);
        self.save()
    }

    /// Counts even when the card is already open, so a repeat launch restarts the effect.
    pub fn note_launch(&mut self) {
        self.launches = self.launches.wrapping_add(1);
        self.revealed = true;
    }

    pub fn reveal_bar(&mut self) -> bool {
        if self.revealed {
            return false;
        }
        self.revealed = true;
        true
    }

    pub fn conceal_bar(&mut self) -> bool {
        if !self.revealed {
            return false;
        }
        self.revealed = false;
        true
    }

    pub fn set_demo_mode(&mut self, enabled: bool) -> Result<(), String> {
        self.config.demo_mode = enabled;
        self.save()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = self.config_dir.join("config.json");
        let mut config = self.config.clone();
        config.refresh_secs = clamp_refresh(config.refresh_secs);
        let body = serde_json::to_string_pretty(&config).map_err(|err| err.to_string())?;
        write_atomic(&path, body.as_bytes())
    }
}

/// A web link needs no folder and no secret, so none is kept even if one was sent.
fn as_web_link(incoming: NewAccount) -> NewAccount {
    let label = if incoming.label.trim().is_empty() { "Web".to_string() } else { incoming.label };
    NewAccount {
        service: incoming.service,
        label,
        kind: AccountKind::Web,
        session_path: None,
        secret: None,
    }
}

/// A tool Leeway found by its folder is hidden while that folder is gone.
/// Accounts the user added stay.
fn still_installed(account: &StoredAccount) -> bool {
    account.discovery_key.is_none() || account.session_path.as_ref().map_or(true, |path| Path::new(path).is_dir())
}

fn assemble_from(raw: Vec<RawAccount>, inner: &Inner, now: i64) -> Snapshot {
    let mut snapshot = crate::assemble::assemble(
        raw,
        &inner.config.preferred,
        inner.config.demo_mode,
        inner.config.dock,
        now,
        inner.config.refresh_secs,
        inner.config.announcements,
        inner.tracker_fetched_at,
    );
    snapshot.auto_hide = inner.config.auto_hide;
    snapshot.float_edge = inner.config.float_edge;
    snapshot.float_along = inner.config.float_along;
    snapshot.place_x = inner.config.place_x;
    snapshot.place_y = inner.config.place_y;
    snapshot.revealed = inner.revealed;
    snapshot.launches = inner.launches;
    snapshot.revision = inner.revision.fetch_add(1, Ordering::Relaxed) + 1;
    snapshot
}

fn normalize_config(config: &mut AppConfig) {
    if config.dock == Dock::Top {
        config.dock = Dock::Taskbar;
    }
    if !config.float_along.is_finite() {
        config.float_along = 0.5;
    }
    config.float_along = config.float_along.clamp(0.0, 1.0);
    if !config.place_x.is_finite() {
        config.place_x = crate::models::default_place_x();
    }
    if !config.place_y.is_finite() {
        config.place_y = crate::models::default_place_y();
    }
    config.place_x = config.place_x.clamp(0.0, 1.0);
    config.place_y = config.place_y.clamp(0.0, 1.0);
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadingBook {
    #[serde(default)]
    samples: HashMap<String, notices::Sample>,
    #[serde(default)]
    detected: HashMap<String, Vec<notices::DetectedNotice>>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrackerFile {
    fetched_at_ms: i64,
    body: String,
}

fn read_book(path: &Path) -> ReadingBook {
    let Ok(text) = fs::read_to_string(path) else {
        return ReadingBook::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn read_tracker(path: &Path) -> Option<TrackerFile> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn allocate_id(service: ServiceId) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{}-{nanos}", service.as_str())
}

fn read_config(path: &Path) -> AppConfig {
    let Ok(text) = fs::read_to_string(path) else {
        return AppConfig::default();
    };
    match serde_json::from_str::<AppConfig>(&text) {
        Ok(mut config) => {
            config.refresh_secs = clamp_refresh(config.refresh_secs);
            let covered_the_top = config.dock == Dock::Top;
            normalize_config(&mut config);
            if covered_the_top {
                if let Ok(body) = serde_json::to_string_pretty(&config) {
                    let _ = write_atomic(path, body.as_bytes());
                }
            }
            config
        }
        Err(err) => {
            eprintln!("leeway: config.json could not be read ({err}). Starting from defaults.");
            AppConfig::default()
        }
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, bytes).map_err(|err| err.to_string())?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(_) => {
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path).map_err(|err| err.to_string())
        }
    }
}

pub fn config_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path().app_config_dir().unwrap_or_else(|_| {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Leeway")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> AppState {
        load(std::env::temp_dir().join("leeway-state-tests-never-written"))
    }

    #[test]
    fn snapshots_follow_the_real_card_state() {
        let state = fresh();
        assert!(!state.lock().snapshot().revealed);
        assert!(state.lock().reveal_bar());
        assert!(!state.lock().reveal_bar());
        assert!(state.lock().snapshot().revealed);
        assert!(state.lock().conceal_bar());
        assert!(!state.lock().snapshot().revealed);
    }

    #[test]
    fn every_launch_opens_the_card_and_counts() {
        let state = fresh();
        assert_eq!(state.lock().snapshot().launches, 0);
        state.lock().note_launch();
        let first = state.lock().snapshot();
        assert!(first.revealed);
        assert_eq!(first.launches, 1);
        state.lock().note_launch();
        let again = state.lock().snapshot();
        assert!(again.revealed);
        assert_eq!(again.launches, 2);
        state.lock().conceal_bar();
        let closed = state.lock().snapshot();
        assert!(!closed.revealed);
        assert_eq!(closed.launches, 2);
    }

    #[test]
    fn a_found_tool_hides_when_its_folder_is_gone() {
        let mut account = StoredAccount {
            id: "x".into(),
            service: ServiceId::Grok,
            label: "x".into(),
            kind: AccountKind::Cli,
            session_path: Some(std::env::temp_dir().display().to_string()),
            has_credential: false,
            discovery_key: Some("grok:x".into()),
        };
        assert!(still_installed(&account));
        account.session_path = Some(std::env::temp_dir().join("leeway-not-installed").display().to_string());
        assert!(!still_installed(&account));
        account.discovery_key = None;
        assert!(still_installed(&account));
    }

    #[test]
    fn a_web_link_keeps_no_path_and_no_secret() {
        let link = as_web_link(NewAccount {
            service: ServiceId::Replit,
            label: "  ".into(),
            kind: AccountKind::Cli,
            session_path: Some("C:/somewhere".into()),
            secret: Some("made-up".into()),
        });
        assert_eq!(link.label, "Web");
        assert_eq!(link.kind, AccountKind::Web);
        assert!(link.session_path.is_none() && link.secret.is_none());
    }

    #[test]
    fn each_snapshot_has_a_later_revision() {
        let state = fresh();
        let first = state.lock().snapshot().revision;
        let second = state.lock().snapshot().revision;
        assert!(second > first);
    }
}
