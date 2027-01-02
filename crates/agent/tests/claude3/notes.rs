//! The notes Claude writes between its calls (T-C3-31, 33).

use serde_json::{Value, json};
use svapna_agent::RunOutcome;

use crate::cl::{answer, read, text, thinking};
use crate::gm;
use crate::rig::{HELIUM, Rig, stop_at};
use crate::turns::{cut, finish, refusal, shape};

const NOTES: [&str; 3] = [
    "NOTE-1 First I read the file to see what it holds.",
    "NOTE-2 It names another one, which I read as well.",
    "NOTE-3 Both say the same, so I can answer now.",
];

fn note(n: usize, id: &str) -> crate::cl::Reply {
    let seal = format!("sig-{n}");
    answer(
        &[thinking(NOTES[n - 1], &seal), read(id, "a.txt")],
        "tool_use",
    )
}

fn texts(notes: &[Value]) -> Vec<&str> {
    let texts = notes.iter().map(|note| note["text"].as_str());
    texts.map(|text| text.expect("a text")).collect()
}

/// The texts of a request that Claude reads as words, its reasoning left out.
fn words(body: &Value) -> String {
    let all = shape(body).into_iter();
    let all: Vec<String> = all.filter(|b| !b.contains(" reasoning ")).collect();
    all.join("\n")
}

#[tokio::test]
async fn t31_notes_are_lines_not_words_of_the_answer() {
    let mut rig = Rig::new("c3t31", []);
    let chat = rig.chat();
    rig.push([
        note(1, "toolu_1"),
        answer(
            &[text("Short remark one."), read("toolu_2", "a.txt")],
            "tool_use",
        ),
        note(2, "toolu_3"),
        answer(
            &[
                thinking("", "sig-4"),
                text("Short remark two."),
                read("toolu_4", "b.txt"),
            ],
            "tool_use",
        ),
        note(3, "toolu_5"),
        finish("toolu_6"),
    ]);
    let ran = rig.say(&chat, "read them").await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    let stored = rig.stored(&chat, "agentNote");
    assert_eq!(texts(&stored), NOTES);
    assert_eq!(texts(&ran.of("agentNote")), NOTES);
    for note in &stored {
        assert_eq!(note["partIndex"], 0, "{note}");
        let all = rig.records(&chat);
        let place = |kind: &str| {
            let is_it = |r: &serde_json::Map<String, Value>| {
                r["type"] == kind && r.get("messageId") == note.get("messageId")
            };
            all.iter().position(is_it).expect(kind)
        };
        assert_eq!(place("messageEnded"), place("agentNote") + 1);
    }
    let closed = &rig.stored(&chat, "taskFinished")[0];
    assert!(!closed.to_string().contains("NOTE-"), "{closed}");

    for body in rig.bodies() {
        assert!(!words(&body).contains("NOTE-"), "{:?}", shape(&body));
    }
    let last = shape(&rig.last_body());
    let at = |what: &str| {
        let place = last.iter().position(|block| block == what);
        place.unwrap_or_else(|| panic!("{what}: {last:?}"))
    };
    let remark = at("assistant Short remark two.");
    assert_eq!(at("assistant reasoning sig-4") + 1, remark);
    assert_eq!(at("assistant call toolu_4"), remark + 1);
    assert_eq!(
        at("assistant Short remark one.") + 1,
        at("assistant call toolu_2")
    );

    rig.restart(&chat);
    rig.push([answer(&[text("Hello.")], "end_turn")]);
    rig.say(&chat, "next").await;
    rig.done();
    let next = rig.last_body().to_string();
    assert!(!next.contains("NOTE-"), "{next}");
    assert!(next.contains("Short remark one.") && next.contains("Short remark two."));
    assert_eq!(texts(&rig.stored(&chat, "agentNote")), NOTES);
}

#[tokio::test]
async fn t31_an_empty_note_stores_nothing() {
    let rig = Rig::new("c3t31e", []);
    let chat = rig.chat();
    rig.push([
        answer(
            &[thinking("", "sig-1"), read("toolu_1", "a.txt")],
            "tool_use",
        ),
        answer(&[thinking("", "sig-2"), text("Done.")], "end_turn"),
    ]);
    rig.say(&chat, "read it").await;
    rig.done();
    assert_eq!(rig.stored(&chat, "agentNote"), [] as [serde_json::Value; 0]);
}

#[tokio::test]
async fn t31_a_refused_answers_note_goes_a_stopped_ones_stays() {
    let blocks = [thinking(NOTES[0], "sig-1"), text("Half a")];
    let rig = Rig::new("c3t31r", [refusal(&blocks, None)]);
    let chat = rig.chat();
    let ran = rig.say(&chat, "read it").await;
    rig.done();
    assert!(ran.of("agentNote").is_empty(), "{:?}", ran.sent);
    assert_eq!(rig.stored(&chat, "agentNote"), [] as [serde_json::Value; 0]);

    let rig = Rig::new("c3t31s", [cut(&blocks)]);
    let chat = rig.chat();
    rig.run(&chat, Some("read it"), stop_at("textDelta")).await;
    rig.done();
    let notes = rig.stored(&chat, "agentNote");
    assert_eq!(texts(&notes), NOTES[..1]);
    let ended = &rig.stored(&chat, "messageEnded")[0];
    assert_eq!(ended["messageId"], notes[0]["messageId"]);
    assert_eq!(ended["finishReason"], "interruptedByUser");
}

#[tokio::test]
async fn t31_a_kill_never_leaves_a_note_without_its_message() {
    for kind in ["toolCall", "agentNote"] {
        let mut rig = Rig::new("c3t31k", [note(1, "toolu_1")]);
        let chat = rig.chat();
        rig.killed(&chat, Some("read it"), kind).await;
        let notes = rig.stored(&chat, "agentNote");
        assert_eq!(notes.len(), usize::from(kind == "agentNote"), "{kind}");
        for note in &notes {
            let ended = rig.stored(&chat, "messageEnded");
            assert_eq!(ended.len(), 1, "{kind}");
            assert_eq!(ended[0]["messageId"], note["messageId"], "{kind}");
        }
        rig.push([answer(&[text("Done.")], "end_turn")]);
        let ran = rig.resume(&chat).await;
        rig.done();
        assert_eq!(ran.outcome, RunOutcome::Finished, "{kind}");
        assert!(!words(&rig.last_body()).contains("NOTE-"), "{kind}");
    }
}

#[tokio::test]
async fn t33_no_notes_from_gemini_and_none_asked_of_it() {
    let rig = Rig::new("c3t33", [note(1, "toolu_1"), cut(&[text("Half a")])]);
    let chat = rig.chat();
    rig.run(&chat, Some("read it"), stop_at("textDelta")).await;
    rig.switch(&chat, HELIUM);
    rig.gm.push([gm::one(gm::rf("b.txt")), gm::say("Done.")]);
    let ran = rig.say(&chat, "go on").await;
    rig.done();
    assert_eq!(ran.outcome, RunOutcome::Finished);
    assert!(ran.of("agentNote").is_empty(), "{:?}", ran.sent);
    assert_eq!(texts(&rig.stored(&chat, "agentNote")), NOTES[..1]);
    for request in rig.gm.requests() {
        assert!(!request.to_string().contains("NOTE-1"), "{request}");
        assert!(request.get("thinking").is_none(), "{request}");
        let usual = json!({ "thinkingConfig": { "thinkingLevel": "high" } });
        assert_eq!(request["generationConfig"], usual, "{request}");
    }
}
