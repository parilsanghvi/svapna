//! Tells the crate which of Claude's models is measured, from the committed results files (Claude C6 M1).

use std::path::Path;

#[path = "src/measured.rs"]
mod measured;

fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evals/judge");
    let read = |name: &str| {
        let file = folder.join(name);
        // Cargo takes a missing file for a changed one each time, so its folder is watched instead.
        let watched = if file.exists() { &file } else { &folder };
        println!("cargo:rerun-if-changed={}", watched.display());
        std::fs::read_to_string(&file).ok()
    };
    let gemini = read("results.json").unwrap_or_default();
    let claude = read("results-claude.json");
    let model = measured::measured_on_claude(&gemini, claude.as_deref()).unwrap_or_default();
    println!("cargo:rerun-if-changed=src/measured.rs");
    println!("cargo:rustc-env=SVAPNA_MEASURED_ON_CLAUDE={model}");
}
