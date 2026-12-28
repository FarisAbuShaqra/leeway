//! Tray icon and menu. Click handling is passed in so this module does not
//! call back into the command layer.

use crate::models::{Snapshot, Tone};
use crate::models::format_resets;
use tauri::image::Image;
use tauri::menu::{Menu, MenuBuilder, MenuEvent};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

pub const TRAY_ID: &str = "leeway";

pub fn install<F, G>(app: &AppHandle, on_menu: F, on_click: G) -> Result<(), String>
where
    F: Fn(&AppHandle, MenuEvent) + Send + Sync + 'static,
    G: Fn(&AppHandle) + Send + Sync + 'static,
{
    let menu = build_menu(app)?;
    let icon = Image::new_owned(tray_icon_rgba(), 32, 32);
    let _tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("Leeway")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| on_menu(app, event))
        .on_tray_icon_event(move |tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                on_click(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|err| err.to_string())?;
    Ok(())
}

pub fn sync_menu(app: &AppHandle) -> Result<(), String> {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return Ok(());
    };
    let menu = build_menu(app)?;
    tray.set_menu(Some(menu)).map_err(|err| err.to_string())
}

pub fn set_tooltip(app: &AppHandle, text: &str) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}

pub fn tooltip(snapshot: &Snapshot) -> String {
    let Some(chip) = snapshot.bar.first() else {
        return "Leeway".to_string();
    };
    match (chip.remaining_pct, chip.resets_at_ms, chip.tone) {
        (None, _, _) | (_, _, Tone::Unknown) => format!("Leeway — {} has no reading", chip.short_name),
        (Some(pct), Some(resets_at), _) => {
            let now = crate::models::now_ms();
            let secs = ((resets_at - now) / 1000).max(0) as u64;
            let base = format!("Leeway — {} {pct}% · {}", chip.short_name, format_resets(secs));
            match &chip.notice {
                Some(notice) => format!("{base} · {notice}"),
                None => base,
            }
        }
        (Some(pct), None, _) => format!("Leeway — {} {pct}%", chip.short_name),
    }
}

fn build_menu(app: &AppHandle) -> Result<Menu<Wry>, String> {
    MenuBuilder::new(app)
        .text("panel", "Show Leeway")
        .text("refresh", "Refresh caches")
        .separator()
        .text("quit", "Quit Leeway")
        .build()
        .map_err(|err| err.to_string())
}

/// 32×32 tray mark: a thin ring. Drawn in code so the tray does not need a PNG decoder.
fn tray_icon_rgba() -> Vec<u8> {
    const N: i32 = 32;
    let mut pixels = vec![0u8; (N * N * 4) as usize];
    let center = 15.5_f32;
    for y in 0..N {
        for x in 0..N {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let distance = (dx * dx + dy * dy).sqrt();
            let alpha = if (5.2..=7.8).contains(&distance) {
                220
            } else if distance < 5.2 {
                36
            } else {
                0
            };
            if alpha == 0 {
                continue;
            }
            let index = ((y * N + x) * 4) as usize;
            pixels[index] = 214;
            pixels[index + 1] = 218;
            pixels[index + 2] = 224;
            pixels[index + 3] = alpha;
        }
    }
    pixels
}
