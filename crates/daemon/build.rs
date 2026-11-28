//! Sets `SVAPNA_BUILD_ID` through the one shared build-id helper (K2).

#[path = "../protocol/build_id.rs"]
mod build_id;

fn main() {
    build_id::emit();
}
