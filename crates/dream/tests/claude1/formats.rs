//! Every answer format svapna has, translated for Claude, and the rules that leaves to the dream's own parser (Claude C2, T-C2-20 and 21).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use svapna_dream::ANSWER_FORMATS;
use svapna_dream::across::{Compared, Trait, compare};
use svapna_dream::reading::Kind;
use svapna_provider::TokioClock;
use svapna_provider::claude::format::translate;
use svapna_provider::fake_provider::{FakeProvider, FakeStep};

use crate::asks::{CLAUDE, caller, models};
use crate::lab::node_id;
use crate::rec::{prj, row_project};
use crate::rig::Rig;
use crate::schema::fault;

/// The texts of a schema in order: every keyword, name and value.
fn texts(schema: &str) -> Vec<&str> {
    schema.split('"').skip(1).step_by(2).collect()
}

const TAKEN_OUT: [&str; 4] = ["minItems", "maxItems", "minimum", "maximum"];

#[test]
fn c2_t20_claude_takes_every_format() {
    for source in ANSWER_FORMATS {
        assert!(!source.contains('\\'), "{source}");
        let translated = translate(source).expect("JSON");
        assert!(translated.unknown.is_empty(), "{:?}", translated.unknown);
        let text = serde_json::to_string(&translated.schema).expect("json");
        let schema: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(fault(&schema), None, "{text}");
        let mut before = texts(source);
        before.retain(|word| !TAKEN_OUT.contains(word));
        let mut after = texts(&text);
        after.retain(|word| *word != "additionalProperties");
        assert_eq!(after, before, "the order of the fields is kept");
    }
}

#[test]
fn c2_t20_the_list_of_formats_is_whole() {
    let prompts = Path::new(env!("CARGO_MANIFEST_DIR")).join("prompts");
    let mut found = BTreeSet::new();
    for file in std::fs::read_dir(prompts).expect("the prompts").flatten() {
        if file.file_name().to_string_lossy().ends_with(".json") {
            found.insert(std::fs::read_to_string(file.path()).expect("a format"));
        }
    }
    let listed: BTreeSet<String> = ANSWER_FORMATS.map(str::to_owned).into();
    assert_eq!(listed.len(), 9);
    assert_eq!(found, listed);
}

/// A new rule that Claude can't be given needs a row in the test below.
#[test]
fn c2_t21_only_one_format_loses_rules() {
    let losing: Vec<Vec<&str>> = ANSWER_FORMATS
        .iter()
        .map(|source| {
            let mut words = texts(source);
            words.retain(|word| TAKEN_OUT.contains(word));
            words
        })
        .filter(|words| !words.is_empty())
        .collect();
    assert_eq!(losing, [["minItems", "maxItems"]]);
    let comparing = ANSWER_FORMATS.iter().filter(|source| {
        let source: String = source.split_whitespace().collect();
        source.contains(r#""pairs""#) && source.contains(r#""minItems":2,"maxItems":2"#)
    });
    assert_eq!(comparing.count(), 1);
}

/// Something two projects know of the user.
pub fn known(n: usize) -> Trait {
    Trait {
        id: node_id(&n.to_string().repeat(8)),
        project: prj(&row_project(n)),
        kind: Kind::Preference,
        text: "Wants short answers.".to_owned(),
        made: "2026-12-20T10:00:00.000Z".to_owned(),
        chats: Vec::new(),
        mark: format!("mark-{n}"),
    }
}

/// What a comparison makes of these answers, and what its run then holds.
async fn compared(label: &str, answers: &[&str]) -> (Compared, String) {
    let rig = Rig::new(label);
    let run = rig.begin();
    let fake = FakeProvider::new(Arc::new(TokioClock::new()));
    fake.push(answers.iter().map(|answer| FakeStep::chat(answer)));
    let mut caller = caller(&rig, &run, Arc::new(fake.clone()), models(CLAUDE, CLAUDE));
    let all = [known(1), known(2)];
    let end = compare(&mut caller, &all, &BTreeSet::new()).await;
    fake.assert_done();
    let folder = rig.home.d().join("runs").join(run.id().as_str());
    let held = std::fs::read_to_string(folder.join("debates.jsonl")).expect("the run's lines");
    (end.expect("a comparison"), held)
}

#[tokio::test(start_paused = true)]
async fn c2_t21_the_parser_still_checks_the_rules_taken_out() {
    let good = r#"{"pairs":[["u1","u2"]]}"#;
    let (end, held) = compared("c2t21", &[good]).await;
    let Compared::Pairs(pairs, _) = end else {
        panic!("{end:?}")
    };
    assert_eq!(pairs.len(), 1);
    assert!(held.contains("\"pairs\""), "{held}");
    for (n, bad) in [
        r#"{"pairs":[["u1","u2","u1"]]}"#,
        r#"{"pairs":[["u1"]]}"#,
        r#"{"pairs":[[]]}"#,
        r#"{"pairs":[["u1","u2"],["u1","u2","u2"]]}"#,
    ]
    .into_iter()
    .enumerate()
    {
        let (end, held) = compared(&format!("c2t21{n}"), &[bad, bad]).await;
        assert_eq!(end, Compared::Failed, "{bad}");
        assert!(!held.contains("\"pairs\""), "kept in part: {held}");
    }
}
