//! The idle window is a 24px soft square. A short hover or a click grows it
//! into a compact card anchored at the same point. A drag past a few pixels
//! does not open it. The card grows away from the work-area edges.
//!
//! The window does not reserve desktop space. Closing it is ignored; quit
//! stays on the tray.

use crate::state::AppState;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Position, Size, WebviewWindow};

const DOT: f64 = 24.0;
/// Keep in step with `--card-w` in `src/styles.css`. The flip inset is width minus the dot.
const CARD_W: f64 = 248.0;
const CARD_MAX_H: f64 = 380.0;

static SUPPRESS_MOVE: AtomicU32 = AtomicU32::new(0);
static MOVE_GEN: AtomicU64 = AtomicU64::new(0);
static FLIP_X: AtomicBool = AtomicBool::new(false);
static FLIP_Y: AtomicBool = AtomicBool::new(false);

struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

struct OrbLayout {
    rect: Rect,
    flip_x: bool,
    flip_y: bool,
}

pub fn attach(app: &AppHandle) {
    let Some(bar) = app.get_webview_window("bar") else {
        return;
    };
    let handle = app.clone();
    bar.on_window_event(move |event| match event {
        tauri::WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
        }
        tauri::WindowEvent::ScaleFactorChanged { .. } => place_all(&handle),
        tauri::WindowEvent::Moved(position) => note_drag(&handle, position.x, position.y),
        _ => {}
    });
}

pub fn place_all(app: &AppHandle) {
    let Some(rect) = layout(app) else {
        return;
    };
    if let Some(window) = app.get_webview_window("bar") {
        apply(&window, &rect.rect, rect.flip_x, rect.flip_y);
    }
}

/// Shell-side opens and closes (tray, menu, second launch) publish, because the
/// page did not ask for them. The state lock is released before every window
/// call and before the publish. The page only paints a snapshot, so a publish
/// never comes back as another show or hide.
pub fn show_panel(app: &AppHandle) {
    let _ = app.state::<AppState>().lock().reveal_bar();
    bring_to_front(app);
    tell_page(app);
}

/// First start and every later one. The page sees the launch count rise, plays
/// the effect, and closes the card itself, since it knows where the mouse is.
pub fn launch(app: &AppHandle) {
    app.state::<AppState>().lock().note_launch();
    bring_to_front(app);
    tell_page(app);
}

fn bring_to_front(app: &AppHandle) {
    place_all(app);
    if let Some(window) = app.get_webview_window("bar") {
        let _ = window.show();
        // Setting topmost again does nothing while it is already set, so drop it
        // first. That lifts the square over other topmost windows.
        let _ = window.set_always_on_top(false);
        let _ = window.set_always_on_top(true);
        let _ = window.set_focus();
    }
}

pub fn hide_panel(app: &AppHandle) {
    let _ = conceal(app);
    tell_page(app);
}

fn tell_page(app: &AppHandle) {
    if let Err(err) = crate::ops::publish(app) {
        eprintln!("leeway: {err}");
    }
}

pub fn toggle_panel(app: &AppHandle) {
    let open = app.state::<AppState>().lock().revealed;
    if open {
        hide_panel(app);
    } else {
        show_panel(app);
    }
}

pub fn reveal(app: &AppHandle) -> bool {
    let changed = app.state::<AppState>().lock().reveal_bar();
    if changed {
        place_all(app);
    }
    changed || app.state::<AppState>().lock().revealed
}

pub fn conceal(app: &AppHandle) -> bool {
    let changed = app.state::<AppState>().lock().conceal_bar();
    if changed {
        place_all(app);
    }
    changed
}

fn note_drag(app: &AppHandle, physical_x: i32, physical_y: i32) {
    if SUPPRESS_MOVE.load(Ordering::SeqCst) > 0 {
        return;
    }
    let gen = MOVE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        if MOVE_GEN.load(Ordering::SeqCst) != gen || SUPPRESS_MOVE.load(Ordering::SeqCst) > 0 {
            return;
        }
        save_anchor(&app, physical_x, physical_y);
    });
}

fn save_anchor(app: &AppHandle, physical_x: i32, physical_y: i32) {
    let Some(window) = app.get_webview_window("bar") else {
        return;
    };
    let Some(monitor) = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())
    else {
        return;
    };
    let Ok(size) = window.outer_size() else {
        return;
    };
    let scale = monitor.scale_factor().max(1.0);
    let work = monitor.work_area();
    let dot = DOT * scale;
    let expanded = size.width as f64 > dot + 8.0 * scale;
    let ax = if expanded && FLIP_X.load(Ordering::SeqCst) {
        physical_x as f64 + size.width as f64 - dot
    } else {
        physical_x as f64
    };
    let ay = if expanded && FLIP_Y.load(Ordering::SeqCst) {
        physical_y as f64 + size.height as f64 - dot
    } else {
        physical_y as f64
    };
    let span_x = (work.size.width as f64 - dot).max(1.0);
    let span_y = (work.size.height as f64 - dot).max(1.0);
    let place_x = ((ax - work.position.x as f64) / span_x).clamp(0.0, 1.0);
    let place_y = ((ay - work.position.y as f64) / span_y).clamp(0.0, 1.0);
    let changed = {
        let state = app.state::<AppState>();
        let inner = state.lock();
        (inner.config.place_x - place_x).abs() > 0.008 || (inner.config.place_y - place_y).abs() > 0.008
    };
    if !changed {
        return;
    }
    let _ = app.state::<AppState>().lock().place_dot(place_x, place_y);
}

fn primary(app: &AppHandle) -> Option<tauri::Monitor> {
    app.primary_monitor().ok().flatten()
}

fn apply(window: &WebviewWindow, rect: &Rect, flip_x: bool, flip_y: bool) {
    FLIP_X.store(flip_x, Ordering::SeqCst);
    FLIP_Y.store(flip_y, Ordering::SeqCst);
    SUPPRESS_MOVE.fetch_add(1, Ordering::SeqCst);
    let _ = window.set_size(Size::Logical(LogicalSize {
        width: rect.width,
        height: rect.height,
    }));
    let _ = window.set_position(Position::Logical(LogicalPosition {
        x: rect.x,
        y: rect.y,
    }));
    let _ = window.set_always_on_top(true);
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(280));
        SUPPRESS_MOVE.fetch_sub(1, Ordering::SeqCst);
    });
}

fn layout(app: &AppHandle) -> Option<OrbLayout> {
    let monitor = primary(app)?;
    let scale = monitor.scale_factor().max(1.0);
    let work = monitor.work_area();
    let (place_x, place_y, revealed, accounts) = {
        let state = app.state::<AppState>();
        let inner = state.lock();
        let accounts = inner.snapshot().groups.iter().map(|group| group.accounts.len()).sum();
        (inner.config.place_x, inner.config.place_y, inner.revealed, accounts)
    };
    Some(orb_layout(
        place_x,
        place_y,
        revealed,
        accounts,
        work.position.x as f64 / scale,
        work.position.y as f64 / scale,
        work.size.width as f64 / scale,
        work.size.height as f64 / scale,
    ))
}

fn card_height(accounts: usize) -> f64 {
    (108.0 + accounts.max(1) as f64 * 50.0).clamp(168.0, CARD_MAX_H)
}

/// `place_x` and `place_y` are 0–1 across the work area. The collapsed rect is
/// the dot. The open card keeps that corner and flips inward at the edges.
pub fn orb_layout(
    place_x: f64,
    place_y: f64,
    expanded: bool,
    accounts: usize,
    work_x: f64,
    work_y: f64,
    work_w: f64,
    work_h: f64,
) -> OrbLayout {
    let px = if place_x.is_finite() { place_x.clamp(0.0, 1.0) } else { 0.92 };
    let py = if place_y.is_finite() { place_y.clamp(0.0, 1.0) } else { 0.5 };
    let span_x = (work_w - DOT).max(0.0);
    let span_y = (work_h - DOT).max(0.0);
    let ax = work_x + span_x * px;
    let ay = work_y + span_y * py;
    if !expanded {
        return OrbLayout {
            rect: Rect {
                x: ax,
                y: ay,
                width: DOT,
                height: DOT,
            },
            flip_x: false,
            flip_y: false,
        };
    }
    let width = CARD_W.min((work_w - 8.0).max(DOT));
    let height = card_height(accounts).min((work_h - 8.0).max(DOT));
    let flip_x = ax + width > work_x + work_w - 8.0;
    let flip_y = ay + height > work_y + work_h - 8.0;
    let mut x = if flip_x { ax + DOT - width } else { ax };
    let mut y = if flip_y { ay + DOT - height } else { ay };
    let right = work_x + work_w;
    let bottom = work_y + work_h;
    if x < work_x {
        x = work_x;
    }
    if y < work_y {
        y = work_y;
    }
    if x + width > right {
        x = (right - width).max(work_x);
    }
    if y + height > bottom {
        y = (bottom - height).max(work_y);
    }
    OrbLayout {
        rect: Rect { x, y, width, height },
        flip_x,
        flip_y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_collapsed_dot_stays_on_its_anchor() {
        let layout = orb_layout(0.0, 0.0, false, 4, 0.0, 0.0, 1000.0, 800.0);
        assert!((layout.rect.x).abs() < 0.01);
        assert!((layout.rect.y).abs() < 0.01);
        assert!((layout.rect.width - DOT).abs() < 0.01);
        assert!((layout.rect.height - DOT).abs() < 0.01);
        assert!(!layout.flip_x && !layout.flip_y);
    }

    #[test]
    fn a_card_in_open_space_grows_down_and_right() {
        let layout = orb_layout(0.1, 0.1, true, 2, 0.0, 0.0, 1400.0, 900.0);
        assert!(!layout.flip_x && !layout.flip_y);
        assert!((layout.rect.x - 0.1 * (1400.0 - DOT)).abs() < 1.0);
        assert!((layout.rect.width - CARD_W).abs() < 0.01);
    }

    #[test]
    fn a_card_near_the_right_grows_left() {
        let layout = orb_layout(0.95, 0.2, true, 4, 0.0, 40.0, 1200.0, 800.0);
        assert!(layout.flip_x);
        assert!(!layout.flip_y);
        assert!(layout.rect.x + layout.rect.width <= 1200.0);
    }

    #[test]
    fn a_card_near_the_bottom_grows_up() {
        let layout = orb_layout(0.2, 0.92, true, 6, 0.0, 0.0, 1200.0, 800.0);
        assert!(!layout.flip_x);
        assert!(layout.flip_y);
        assert!(layout.rect.y + layout.rect.height <= 800.0);
    }
}
