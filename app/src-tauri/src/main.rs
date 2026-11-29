//! Entry point of the svapna desktop app.

// Hides the extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    svapna_app_lib::run();
}
