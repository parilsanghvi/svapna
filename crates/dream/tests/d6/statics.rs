//! What the sources must hold: only a dream sets the new fields of a call (T-D6-38, PV1).

use std::path::{Path, PathBuf};

fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("list").flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(sources(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
    out
}

#[test]
fn t38_chats_and_judges_leave_the_new_fields_alone() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates = here.parent().expect("crates");
    let mut uses = 0;
    for entry in std::fs::read_dir(crates).expect("crates").flatten() {
        let name = entry.file_name();
        if name == "dream" || name == "provider" {
            continue;
        }
        let src = entry.path().join("src");
        for file in sources(&src) {
            let text = std::fs::read_to_string(&file).expect("text");
            let named = text.matches("CallOptions").count();
            let default = text.matches("CallOptions::default()").count();
            assert_eq!(named, default, "{}", file.display());
            for field in ["counted_input", "max_output_tokens", "Tier::Flex"] {
                assert!(!text.contains(field), "{}: {field}", file.display());
            }
            uses += default;
        }
    }
    assert!(
        uses >= 4,
        "the chat's call, the judge's two and the completion judge's: {uses}"
    );
}
