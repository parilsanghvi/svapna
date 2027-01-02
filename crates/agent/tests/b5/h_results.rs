//! How much of one tool result a model gets (b5 BM4).

use serde_json::Value;
use svapna_agent::RunOutcome;
use svapna_agent::tools::text::{both_ends, result_tokens};

use crate::cl::{SONNET, answer, call};
use crate::gm;
use crate::long::{B, Long, at};
use crate::rig::HELIUM;

#[test]
fn bm4_a_tenth_of_the_history() {
    for (history, want) in [
        (200_000, 20_000),
        (1_040_576, 20_000),
        (65_000, 6_500),
        (16_000, 1_600),
        (10_000, 1_000),
        (0, 1_000),
    ] {
        assert_eq!(result_tokens(history), want, "{history}");
    }
}

/// A command's output keeps both ends.
#[test]
fn bm4_both_ends() {
    let text = "\u{939}".repeat(1_000);
    assert_eq!(both_ends(&text, 3_000), text);
    let cut = both_ends(&text, 2_000);
    let lines: Vec<&str> = cut.lines().collect();
    let [head, mark, tail] = lines.as_slice() else {
        panic!("{} lines", lines.len());
    };
    assert_eq!((head.len(), tail.len()), (999, 999));
    assert_eq!(*mark, "[... 334 characters left out ...]");
}

/// The cap is the one of the model in use when the tool runs, and the line under a cut result names it.
#[tokio::test]
async fn bm4_after_a_change_of_model() {
    let mut long = Long::new("b5bm4", HELIUM);
    long.rig.history_tokens.insert(SONNET.to_owned(), 16_000);
    let line = format!("{}\n", "x".repeat(99));
    long.rig.root.write("work/big.txt", line.repeat(400));
    let read = || gm::one(gm::rf("big.txt"));
    long.rig.gm.push([read()]);
    let again = call(
        "toolu_1",
        "read_file",
        &serde_json::json!({ "path": "big.txt" }),
    );
    let find = serde_json::json!({ "pattern": "x", "path": "big.txt", "maxMatches": 400 });
    let find = call("toolu_2", "search", &find);
    long.rig.push([answer(&[again, find], "tool_use")]);
    long.says(SONNET, "Done.");
    let menu = long.rig.menu(&long.chat);
    let with = at("toolResult", 1, move |_| menu.pick(SONNET));
    let ran = long.run(Some("go"), with).await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    long.done();

    let results = long.stored("toolResult");
    let small = B / 10;
    for (result, tokens) in results.iter().zip([small, 1_600, 1_600]) {
        let text = match &result["modelCopy"]["output"] {
            Value::String(text) => text,
            other => panic!("{other}"),
        };
        let most = usize::try_from(tokens * 3).expect("small");
        assert!((most / 2..=most).contains(&text.len()), "{}", text.len());
        let named = format!(
            "(output capped at {},{:03} tokens",
            tokens / 1_000,
            tokens % 1_000
        );
        assert!(text.contains(&named), "{named}");
    }
    assert_eq!(results.len(), 3);
}
