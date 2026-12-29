//! The words of the questions (T-D4-56).

use std::fs;
use std::path::Path;

use serde_json::Value;
use sha2::{Digest as _, Sha256};
use svapna_dream::reading::{
    ANSWER_SCHEMA, ANSWER_TOKENS, BLAME, BLAME_SCHEMA, BLAME_TOKENS, INSTRUCTIONS, LOGIC, PROBE,
    THINKING,
};

use crate::rig::*;
use crate::talk::{self, HINTS};

/// The spec's text, as it is quoted there.
fn quoted() -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/specs/d4-reading-chats.md");
    let spec = fs::read_to_string(file)
        .expect("the spec")
        .replace("\r\n", "\n");
    let (_, section) = spec.split_once("\n## The prompt\n").expect("the section");
    let (section, _) = section.split_once("\n## ").expect("the next one");
    let lines = section.lines().filter_map(|line| line.strip_prefix('>'));
    lines
        .map(|line| format!("{}\n", line.strip_prefix(' ').unwrap_or(line)))
        .collect()
}

#[test]
fn t56_the_texts_are_the_specs() {
    let prompt = quoted();
    assert!(prompt.starts_with("You read part of one chat"));
    assert_eq!(INSTRUCTIONS, prompt);
    let start = prompt.find("Kinds:\n").expect("the kinds");
    let question =
        "One question only: what caused this task to go wrong? Give the cause with one citation.\n";
    assert_eq!(BLAME, format!("{}{question}", &prompt[..start]));
    for hint in HINTS {
        let line = format!("\n- {hint}: true only when ");
        assert_eq!(INSTRUCTIONS.matches(&line).count(), 1, "{hint}");
    }
}

/// Whoever changes a word, a schema or a limit raises `LOGIC` and measures again (D11).
#[test]
fn t56_the_hash_beside_the_version() {
    let limits = format!("{THINKING} {ANSWER_TOKENS} {BLAME_TOKENS}");
    let texts = [
        INSTRUCTIONS,
        BLAME,
        ANSWER_SCHEMA,
        BLAME_SCHEMA,
        PROBE,
        &limits,
    ];
    let hash = Sha256::digest(texts.join("\0"));
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(
        (LOGIC, &*hash),
        (
            "1",
            "5517e5f803bfb915cab8bbba8fbf2cace5c4addc0de8b510c07b259aeecb93f7"
        )
    );
    assert_eq!(LOGIC, talk::LOGIC);
}

#[tokio::test(start_paused = true)]
async fn t56_the_instructions_are_the_same_in_every_request() {
    let rig = Rig::new("d4t56");
    rig.chat("alpha", 0, &long("alpha", 2));
    rig.chat("beta", 10, &lesson("beta"));
    rig.sc.wild(|_| A::nothing());
    rig.night(0).await;
    let sent = rig.sc.take();
    assert_eq!(sent.len(), 3);
    let same = |field: &str| -> Vec<&Value> { sent.iter().map(|one| &one.body[field]).collect() };
    for field in ["systemInstruction", "generationConfig"] {
        let all = same(field);
        assert!(all.iter().all(|one| *one == all[0]), "{field}");
    }
    let text = &sent[0].body["systemInstruction"]["parts"][0]["text"];
    assert_eq!(*text, INSTRUCTIONS);
}
