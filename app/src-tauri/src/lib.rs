//! The svapna desktop app. It will be a thin relay to the daemon; for now it
//! only opens an empty window.

/// Starts the Tauri app and blocks until its window closes.
///
/// # Panics
///
/// Panics if Tauri fails to start.
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("the Tauri app failed to start");
}
