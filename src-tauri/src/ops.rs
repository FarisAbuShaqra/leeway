//! Commands that change state and then tell both windows.
//!
//! `publish` emits the snapshot and updates the tray tooltip. It does not
//! read credentials. `refresh` does not open a network connection.
//! Announcement polling is a separate thread and a separate command.

use crate::models::{self, Dock, FloatEdge, Snapshot};
use crate::notices;
use crate::state::{self, AppState, NewAccount};
use crate::{tray, windowing};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

static REFRESH_GATE: Mutex<()> = Mutex::new(());

pub fn publish(app: &AppHandle) -> Result<Snapshot, String> {
    let snapshot = {
        let state = app.state::<AppState>();
        let snapshot = state.lock().snapshot();
        snapshot
    };
    app.emit("snapshot", &snapshot).map_err(|err| err.to_string())?;
    tray::set_tooltip(app, &tray::tooltip(&snapshot));
    Ok(snapshot)
}

pub fn refresh(app: &AppHandle) -> Result<Snapshot, String> {
    let _gate = REFRESH_GATE.lock().unwrap_or_else(|poison| poison.into_inner());
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        inner.sync_discovered()?;
        inner.observe_readings();
    }
    publish(app)
}

pub fn set_announcements(app: &AppHandle, enabled: bool) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        inner.set_announcements(enabled)?;
    }
    if enabled {
        let app = app.clone();
        std::thread::Builder::new()
            .name("leeway-announcements-now".into())
            .spawn(move || {
                let _ = poll_announcements(&app);
            })
            .map_err(|err| err.to_string())?;
    }
    publish(app)
}

pub fn set_dock(app: &AppHandle, dock: Dock) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        let open = inner.revealed;
        inner.set_dock(dock)?;
        if open {
            let _ = inner.reveal_bar();
        }
    }
    windowing::place_all(app);
    tray::sync_menu(app)?;
    publish(app)
}

pub fn set_auto_hide(app: &AppHandle, enabled: bool) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        let open = inner.revealed;
        inner.set_auto_hide(enabled)?;
        if open {
            let _ = inner.reveal_bar();
        }
    }
    windowing::place_all(app);
    tray::sync_menu(app)?;
    publish(app)
}

pub fn place_dot(app: &AppHandle, x: f64, y: f64) -> Result<(), String> {
    app.state::<AppState>().lock().place_dot(x, y)
}

pub fn pin_float(app: &AppHandle, edge: FloatEdge, along: f64) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        inner.pin_float(edge, along)?;
    }
    windowing::place_all(app);
    tray::sync_menu(app)?;
    publish(app)
}

pub fn reveal_bar(app: &AppHandle) -> bool {
    windowing::reveal(app)
}

pub fn conceal_bar(app: &AppHandle) -> bool {
    windowing::conceal(app)
}

pub fn set_demo_mode(app: &AppHandle, enabled: bool) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        inner.set_demo_mode(enabled)?;
    }
    refresh(app)
}

pub fn add_account(app: &AppHandle, account: NewAccount) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        inner.add_account(account)?;
    }
    publish(app)
}

pub fn remove_account(app: &AppHandle, id: &str) -> Result<Snapshot, String> {
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        inner.remove_account(id)?;
    }
    publish(app)
}

/// Open the account in the system browser, then remember it as preferred
/// for its service. The browser open happens before the preference is saved,
/// so a failed launch does not claim the switch happened.
pub fn activate(app: &AppHandle, id: &str) -> Result<Snapshot, String> {
    let (url, service) = {
        let snapshot = app.state::<AppState>().lock().snapshot();
        let account = snapshot
            .find(id)
            .ok_or_else(|| "That account is not in the list.".to_string())?;
        (account.open_url.clone(), account.service)
    };
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|err| err.to_string())?;
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        // Demo ids are allowed. They stop affecting labels once demo mode is off.
        inner.prefer(service, id)?;
    }
    publish(app)
}

pub fn handle_menu(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let result = match event.id.as_ref() {
        "panel" => {
            windowing::toggle_panel(app);
            Ok(())
        }
        "refresh" => refresh(app).map(|_| ()),
        "quit" => {
            app.exit(0);
            Ok(())
        }
        _ => Ok(()),
    };
    if let Err(err) = result {
        eprintln!("leeway: {err}");
    }
}

enum Poll {
    Disabled,
    Updated { next_secs: u64 },
    Failed,
}

/// Public tracker fetch. Not called from [`refresh`].
pub fn poll_announcements(app: &AppHandle) -> bool {
    match poll_once(app) {
        Poll::Updated { .. } => true,
        Poll::Disabled | Poll::Failed => false,
    }
}

fn poll_once(app: &AppHandle) -> Poll {
    let enabled = app.state::<AppState>().lock().config.announcements;
    if !enabled {
        return Poll::Disabled;
    }
    let body = match crate::announcements::fetch_body() {
        Ok(body) => body,
        Err(err) => {
            eprintln!("leeway announcements: {err}");
            return Poll::Failed;
        }
    };
    let next_secs = notices::poll_wait_secs(&body);
    let now = models::now_ms();
    {
        let state = app.state::<AppState>();
        let mut inner = state.lock();
        if !inner.config.announcements {
            return Poll::Disabled;
        }
        if let Err(err) = inner.store_tracker(body, now) {
            eprintln!("leeway announcements: {err}");
            return Poll::Failed;
        }
    }
    if let Err(err) = publish(app) {
        eprintln!("leeway announcements: {err}");
    }
    Poll::Updated { next_secs }
}

pub fn spawn_announcements(app: AppHandle) {
    std::thread::Builder::new()
        .name("leeway-announcements".into())
        .spawn(move || {
            let mut wait = Duration::from_secs(3);
            loop {
                std::thread::sleep(wait);
                wait = match poll_once(&app) {
                    Poll::Disabled => Duration::from_secs(30),
                    Poll::Failed => Duration::from_secs(600),
                    Poll::Updated { next_secs } => Duration::from_secs(next_secs),
                };
            }
        })
        .expect("leeway announcements thread");
}

pub fn spawn_refresh(app: AppHandle) {
    std::thread::Builder::new()
        .name("leeway-refresh".into())
        .spawn(move || {
            loop {
                let secs = app.state::<AppState>().lock().config.refresh_secs;
                std::thread::sleep(Duration::from_secs(secs));
                if let Err(err) = refresh(&app) {
                    eprintln!("leeway refresh: {err}");
                }
            }
        })
        .expect("leeway refresh thread");
}
