//! Leeway. A small dot for the room you still have.
//!
//! Refresh reads local caches only. Announcement polling is separate and optional.

mod announcements;
mod assemble;
mod commands;
mod credentials;
mod models;
mod notices;
mod ops;
mod providers;
mod state;
mod tray;
mod windowing;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windowing::show_panel(app);
        }));
    }

    builder
        .setup(|app| {
            if let Err(err) = boot(app.handle()) {
                eprintln!("leeway: {err}");
                return Err(std::io::Error::new(std::io::ErrorKind::Other, err).into());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::toggle_panel,
            commands::hide_panel,
            commands::set_dock,
            commands::set_auto_hide,
            commands::pin_float,
            commands::place_dot,
            commands::reveal_bar,
            commands::conceal_bar,
            commands::refresh_now,
            commands::activate_account,
            commands::add_account,
            commands::remove_account,
            commands::set_demo_mode,
            commands::set_announcements,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Leeway");
}

fn boot(app: &tauri::AppHandle) -> Result<(), String> {
    let dir = state::config_dir(app);
    std::fs::create_dir_all(dir.join("cache")).map_err(|err| err.to_string())?;
    app.manage(state::load(dir));
    tray::install(app, ops::handle_menu, windowing::toggle_panel)?;
    windowing::attach(app);
    windowing::show_bar(app);
    ops::publish(app)?;
    ops::spawn_refresh(app.clone());
    ops::spawn_announcements(app.clone());
    Ok(())
}
