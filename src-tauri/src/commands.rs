//! IPC surface. The window calls these; none of them forward a prompt to a model.

use crate::models::{Dock, FloatEdge, Snapshot};
use crate::state::NewAccount;
use crate::{ops, windowing};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn snapshot(app: AppHandle) -> Snapshot {
    app.state::<crate::state::AppState>().lock().snapshot()
}

#[tauri::command]
pub fn toggle_panel(app: AppHandle) {
    windowing::toggle_panel(&app);
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) {
    windowing::hide_panel(&app);
}

#[tauri::command]
pub fn set_dock(app: AppHandle, dock: Dock) -> Result<Snapshot, String> {
    ops::set_dock(&app, dock)
}

#[tauri::command]
pub fn set_auto_hide(app: AppHandle, enabled: bool) -> Result<Snapshot, String> {
    ops::set_auto_hide(&app, enabled)
}

#[tauri::command]
pub fn pin_float(app: AppHandle, edge: FloatEdge, along: f64) -> Result<Snapshot, String> {
    ops::pin_float(&app, edge, along)
}

#[tauri::command]
pub fn place_dot(app: AppHandle, x: f64, y: f64) -> Result<(), String> {
    ops::place_dot(&app, x, y)
}

#[tauri::command]
pub fn reveal_bar(app: AppHandle) -> bool {
    ops::reveal_bar(&app)
}

#[tauri::command]
pub fn conceal_bar(app: AppHandle) -> bool {
    ops::conceal_bar(&app)
}

#[tauri::command]
pub fn refresh_now(app: AppHandle) -> Result<Snapshot, String> {
    ops::refresh(&app)
}

#[tauri::command]
pub fn activate_account(app: AppHandle, id: String) -> Result<Snapshot, String> {
    ops::activate(&app, &id)
}

#[tauri::command]
pub fn add_account(app: AppHandle, account: NewAccount) -> Result<Snapshot, String> {
    ops::add_account(&app, account)
}

#[tauri::command]
pub fn remove_account(app: AppHandle, id: String) -> Result<Snapshot, String> {
    ops::remove_account(&app, &id)
}

#[tauri::command]
pub fn set_demo_mode(app: AppHandle, enabled: bool) -> Result<Snapshot, String> {
    ops::set_demo_mode(&app, enabled)
}

#[tauri::command]
pub fn set_announcements(app: AppHandle, enabled: bool) -> Result<Snapshot, String> {
    ops::set_announcements(&app, enabled)
}
