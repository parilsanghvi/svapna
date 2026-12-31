//! Sets `SVAPNA_BUILD_ID` through the one shared build-id helper (K2), and writes which Claude model has dreamed well (Claude C8 G5).

use std::path::Path;

use serde_json::Value;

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

/// The model and the logic of Claude's golden run, when the committed recording and a committed result that passed are of the same run.
fn dreamed() -> Option<[String; 2]> {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("golden");
    // Cargo takes a missing file for a changed one each time, so what is there is watched instead.
    let watched = |path: &Path| {
        let path = if path.exists() { path } else { &golden };
        println!("cargo:rerun-if-changed={}", path.display());
    };
    let recording = golden.join("recording-claude").join("recording.jsonl");
    let results = golden.join("results-claude");
    watched(&recording);
    watched(&results);
    let text = std::fs::read_to_string(&recording).ok()?;
    let head: Value = serde_json::from_str(text.lines().next()?).ok()?;
    let made = &head["made"];
    let has_passed = |path: &Path| {
        let result = std::fs::read(path).ok();
        let result = result.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        result.is_some_and(|result| result["exitCode"] == 0 && result["made"] == *made)
    };
    let mut files = std::fs::read_dir(&results).ok()?.flatten();
    files.find(|file| has_passed(&file.path()))?;
    let field = |name: &str| Some(made[name].as_str()?.to_owned());
    let (dream, skeptic) = (field("dream")?, field("skeptic")?);
    (dream == skeptic).then_some([dream, field("logic")?])
}
