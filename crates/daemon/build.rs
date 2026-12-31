//! Sets `SVAPNA_BUILD_ID` through the one shared build-id helper (K2), and writes which Claude model has dreamed well (Claude C8 G5).

use std::path::Path;

#[path = "../protocol/build_id.rs"]
mod build_id;

fn main() {
    build_id::emit();
    let list = match dreamed() {
        Some([model, logic]) => format!("Some(({model:?}, {logic:?}))"),
        None => "None".to_owned(),
    };
    let out = std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR");
    std::fs::write(Path::new(&out).join("dreamed_on_claude.rs"), list)
        .expect("the file can be written");
}

/// The model and the logic of Claude's recorded golden run; there is a recording only of a run that passed.
fn dreamed() -> Option<[String; 2]> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("golden");
    let file = folder.join("recording-claude").join("recording.jsonl");
    // Cargo takes a missing file for a changed one each time, so its folder is watched instead.
    let watched = if file.exists() { &file } else { &folder };
    println!("cargo:rerun-if-changed={}", watched.display());
    let text = std::fs::read_to_string(&file).ok()?;
    let head: serde_json::Value = serde_json::from_str(text.lines().next()?).ok()?;
    let made = |field: &str| Some(head["made"][field].as_str()?.to_owned());
    let (dream, skeptic) = (made("dream")?, made("skeptic")?);
    (dream == skeptic).then_some([dream, made("logic")?])
}
