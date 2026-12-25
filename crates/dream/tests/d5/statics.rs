//! What the code may reach, read from its text: counting is code's work, and no model, clock or file takes part (SO1).

use std::path::Path;

#[test]
fn t11_the_rules_are_pure() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/grouping");
    for name in ["answer", "apply", "candidate", "count", "known", "lines"] {
        let text = std::fs::read_to_string(folder.join(format!("{name}.rs"))).expect("a file");
        for word in [
            "Clock",
            "SystemTime",
            "Instant",
            "Caller",
            "svapna_provider",
            "std::fs",
            "tokio",
            "async ",
        ] {
            assert!(!text.contains(word), "{name} reaches {word}");
        }
    }
}
