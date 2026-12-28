/// App commands named in `capabilities/default.json`. Keep in step with
/// `generate_handler!` in `src/lib.rs`.
const COMMANDS: &[&str] = &[
    "snapshot",
    "toggle_panel",
    "hide_panel",
    "set_dock",
    "set_auto_hide",
    "pin_float",
    "place_dot",
    "reveal_bar",
    "conceal_bar",
    "refresh_now",
    "activate_account",
    "add_account",
    "remove_account",
    "set_demo_mode",
    "set_announcements",
];

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to run tauri-build");
}
