//! Tauri's build step, declaring the window's commands so Tauri enforces them (P1.6 A4), plus `SVAPNA_BUILD_ID` (P1.1 K2).

#[path = "../../crates/protocol/build_id.rs"]
mod build_id;

const COMMANDS: &[&str] = &[
    "daemon_request",
    "set_key",
    "daemon_status",
    "attach_events",
    "ack_events",
    "daemon_restart",
    "quit_old_daemon",
    "open_diagnostics_log",
    "pick_folder",
    "open_url",
    "notify_waiting",
    "hold_close",
    "pick_pictures",
    "add_dropped_picture",
];

const TEST_SEAM_COMMANDS: &[&str] = &[
    "daemon_request",
    "set_key",
    "daemon_status",
    "attach_events",
    "ack_events",
    "daemon_restart",
    "quit_old_daemon",
    "open_diagnostics_log",
    "pick_folder",
    "open_url",
    "notify_waiting",
    "hold_close",
    "pick_pictures",
    "add_dropped_picture",
    "test_drop_connection",
];

fn main() {
    build_id::emit();
    println!("cargo:rerun-if-changed=test-seam-capability.json");
    let commands = if std::env::var_os("CARGO_FEATURE_TEST_SEAM").is_some() {
        TEST_SEAM_COMMANDS
    } else {
        COMMANDS
    };
    let manifest = tauri_build::AppManifest::new().commands(commands);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("the Tauri build step failed");
}
