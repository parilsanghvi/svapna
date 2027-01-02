//! B8 dream tests (T-PC-39), written by the test agent from b8-pictures-tests.md: a dream reads a chat's text and knows nothing of its pictures.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_collect,
    clippy::single_range_in_vec_init,
    clippy::type_complexity,
    reason = "a case's rows stay together, as in its table"
)]

#[path = "../../../memory/tests/m1/h.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod h;
#[path = "../d1/lab.rs"]
#[expect(dead_code, reason = "D1's target uses the rest")]
mod lab;
#[path = "../../../memory/tests/m1/nodes.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod nodes;
#[path = "../d4/oracle.rs"]
#[expect(dead_code, reason = "D4's target uses the rest")]
mod oracle;
#[path = "../../../memory/tests/m1_write/own.rs"]
#[expect(dead_code, reason = "memory's targets use the rest")]
mod own;
#[path = "../d2/rec.rs"]
#[expect(dead_code, reason = "D2's target uses the rest")]
mod rec;
#[path = "../d4/stored.rs"]
#[expect(dead_code, reason = "D4's target uses the rest")]
mod stored;
#[path = "../d4/talk.rs"]
#[expect(dead_code, reason = "D4's target uses the rest")]
mod talk;

use serde_json::{Value, json};

use crate::rec::Pc;
use crate::talk::{Case, Script};

fn script() -> Script {
    Script::new()
        .typed("make it look like this")
        .agent("Done as shown.")
        .says(&[("typed", "no, like "), ("pasted", "the other one")])
        .agent("Now it does.")
        .close()
}

/// T-PC-39 (OR3, PN1), with the plant's case: what a dream asks about a chat with pictures equals what it asks about the same chat without them, byte for byte.
#[test]
fn t39_a_dream_reads_the_text_alone() {
    let pc = Pc::new("b8t39");
    let chat = script().write(&pc);
    let text = |pc: &Pc| {
        let read = script()
            .read(pc, &chat)
            .expect("a chat as svapna writes it");
        Case::with_chat(script(), read).text()
    };
    let before = text(&pc);
    assert!(before.contains("make it look like this"), "{before}");
    let file = pc.file(&chat, "messages.jsonl");
    let lines = std::fs::read_to_string(&file).expect("the records");
    let mut count = 0;
    let changed = lines.lines().map(|line| {
        let mut record: Value = serde_json::from_str(line).expect("a record");
        if record["type"] == "userMessage" {
            count += 1;
            record["pictures"] = json!([{
                "id": "LEAKID", "number": count, "type": "image/png", "width": 64,
                "height": 48, "bytes": 100, "sha256": "LEAKHASH",
            }]);
        }
        format!("{record}\n")
    });
    let changed: Vec<String> = changed.collect();
    std::fs::write(&file, changed.concat()).expect("with pictures");
    assert_eq!(count, 2);
    assert_eq!(text(&pc), before);
}
