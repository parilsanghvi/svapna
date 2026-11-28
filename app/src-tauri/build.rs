//! Tauri's build step: embeds the config, capabilities and Windows resources.
//! It also sets `SVAPNA_BUILD_ID` through the one shared build-id helper, so
//! the app and the daemon from the same tree agree on `buildId` (P1.1 K2).

#[path = "../../crates/protocol/build_id.rs"]
mod build_id;

fn main() {
    build_id::emit();
    tauri_build::build();
}
