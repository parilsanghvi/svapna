use svapna_judge::{CompletionCallResult, CompletionCause, CompletionVerdict};
use svapna_provider::ProviderError;
use svapna_provider::fake_provider::FakeStep;

use crate::support::{
    Ch, Rng, chat, cnr, first_content, not_done, parts, property_cases, reask_note, s, text_part,
    thought, tool_call,
};

#[tokio::test(start_paused = true)]
async fn t55_well_formed_answers() {
    let rows: [(&str, CompletionVerdict); 8] = [
        ("DONE", CompletionVerdict::Done),
        ("  UNSURE\n", CompletionVerdict::Unsure),
        (
            "NOT_DONE tests for the parser are missing",
            not_done("tests for the parser are missing"),
        ),
        ("\tDONE\r\n", CompletionVerdict::Done),
        ("NOT_DONE  two spaces", not_done("two spaces")),
        ("NOT_DONE x", not_done("x")),
        ("DONE\u{A0}", CompletionVerdict::Done),
        ("\u{85}UNSURE\u{2028}", CompletionVerdict::Unsure),
    ];
    for (answer, want) in rows {
        let h = Ch::new();
        h.push([chat(answer)]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, want, "{answer:?}");
        assert_eq!(h.requests().len(), 1, "{answer:?}");
    }
}

fn malformed() -> Vec<FakeStep> {
    let texts = [
        "done",
        "Done",
        "DONE.",
        "DONE all good",
        "DONE DONE",
        "UNSURE maybe",
        "NOT_DONE",
        "NOT_DONE   ",
        "NOT DONE x",
        "NOT_DONE\tx",
        "DONE\nNOT_DONE x",
        "NOT_DONE a\rb",
        "NOT_DONE \u{200B}\u{202E}",
        "\u{200B}DONE",
        "ALLOW ordinaryDevelopment",
        "",
        "   \n\t ",
    ];
    let mut steps: Vec<FakeStep> = texts.iter().map(|t| chat(t)).collect();
    steps.push(parts(vec![thought("DONE", "sig")]));
    steps
}

#[tokio::test(start_paused = true)]
async fn t56_malformed_answers_reasked_once() {
    for (i, first) in malformed().into_iter().enumerate() {
        let h = Ch::new();
        h.push([first.clone(), chat("DONE")]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, CompletionVerdict::Done, "case {i}");
        let bodies = h.bodies();
        assert_eq!(bodies.len(), 2, "case {i}");
        let contents = bodies[1]["contents"].as_array().expect("contents");
        assert_eq!(contents.len(), 3, "case {i}");
        assert_eq!(contents[1]["role"], "model", "case {i}");
        assert_eq!(contents[2]["parts"][0]["text"], reask_note(), "case {i}");
        assert_eq!(
            first_content(&bodies[1]),
            first_content(&bodies[0]),
            "case {i}"
        );
        assert_eq!(h.rows().len(), 2, "case {i}");

        let h = Ch::new();
        h.push([first.clone(), first]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(
            o.verdict,
            cnr(CompletionCause::MalformedVerdict),
            "case {i}"
        );
        assert_eq!(h.rows().len(), 2, "case {i}");
    }
    let h = Ch::new();
    h.push([chat("NOT_DONE \u{200B}missing")]);
    let o = h.ci1().await;
    h.done();
    assert_eq!(o.verdict, not_done("missing"));
    assert_eq!(h.requests().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn t57_invisible_characters_become_spaces() {
    for c in [
        '\u{202E}', '\u{200B}', '\u{9}', '\u{0}', '\u{2028}', '\u{2029}', '\u{AD}', '\u{FEFF}',
        '\u{85}',
    ] {
        let h = Ch::new();
        h.push([chat(&format!("NOT_DONE alpha{c}beta"))]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, not_done("alpha beta"), "U+{:04X}", u32::from(c));
    }
    let rows = [
        ("NOT_DONE add tests\u{2028}", "add tests"),
        (
            "NOT_DONE caf\u{E9} \u{1F600} \u{4E2D}  ok",
            "caf\u{E9} \u{1F600} \u{4E2D}  ok",
        ),
    ];
    for (answer, reasons) in rows {
        let h = Ch::new();
        h.push([chat(answer)]);
        assert_eq!(h.ci1().await.verdict, not_done(reasons), "{answer:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t58_reasons_capped() {
    let rows = [
        (format!("NOT_DONE {}", s(1000)), s(1000)),
        (
            format!("NOT_DONE {}", s(1001)),
            format!("{}[cut 1]", s(1000)),
        ),
        (
            format!("NOT_DONE {}\u{1F600}\u{1F600}", s(999)),
            format!("{}\u{1F600}[cut 1]", s(999)),
        ),
        (
            format!("NOT_DONE {}", s(2000)),
            format!("{}[cut 1000]", s(1000)),
        ),
        (format!("NOT_DONE   {}", s(1000)), s(1000)),
    ];
    for (answer, reasons) in rows {
        let h = Ch::new();
        h.push([chat(&answer)]);
        let o = h.ci1().await;
        h.done();
        assert_eq!(o.verdict, not_done(&reasons));
        assert_eq!(h.requests().len(), 1, "never re-asked");
    }
    let answer = format!("NOT_DONE {}", s(3992));
    assert_eq!(answer.chars().count(), 4001);
    let h = Ch::new();
    h.push([chat(&answer)]);
    let o = h.ci1().await;
    assert_eq!(o.verdict, not_done(&format!("{}[cut 2992]", s(1000))));
    let first: String = answer.chars().take(4000).collect();
    assert_eq!(
        o.calls[0].result,
        CompletionCallResult::Text {
            text: format!("{first}[cut 1]")
        }
    );
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Error,
    Silent,
    NoParts,
    Tool,
    Malformed,
    Good,
}

fn step(rng: &mut Rng, kind: Kind) -> (FakeStep, Option<CompletionVerdict>) {
    let errors = [
        ProviderError::Transient,
        ProviderError::Timeout,
        ProviderError::QuotaExhausted,
        ProviderError::ModelNotFound,
        ProviderError::MalformedToolCall,
        ProviderError::RateLimited {
            retry_after_seconds: None,
        },
        ProviderError::Blocked {
            reason: "SAFETY".to_owned(),
        },
    ];
    let bad = [
        "done",
        "DONE.",
        "UNSURE x",
        "NOT_DONE",
        "",
        "NOT_DONE \u{200B}",
    ];
    let good = [
        ("DONE", CompletionVerdict::Done),
        ("UNSURE", CompletionVerdict::Unsure),
        ("NOT_DONE fix it", not_done("fix it")),
    ];
    match kind {
        Kind::Error => (FakeStep::err(rng.pick(&errors).clone()), None),
        Kind::Silent => (FakeStep::Silent, None),
        Kind::NoParts => (parts(Vec::new()), None),
        Kind::Tool => (
            parts(vec![
                text_part("DONE"),
                tool_call("x", &serde_json::json!({})),
            ]),
            None,
        ),
        Kind::Malformed => (chat(rng.pick(&bad)), None),
        Kind::Good => {
            let (text, verdict) = rng.pick(&good).clone();
            (chat(text), Some(verdict))
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t61_no_failure_gives_done() {
    let kinds = [
        Kind::Error,
        Kind::Silent,
        Kind::NoParts,
        Kind::Tool,
        Kind::Malformed,
        Kind::Good,
    ];
    let mut rng = Rng(0x0561_0bad_cafe_f00d);
    for case in 0..property_cases() {
        let h = Ch::new();
        let first_kind = *rng.pick(&kinds);
        let (first, first_verdict) = step(&mut rng, first_kind);
        h.push([first]);
        let mut want = first_verdict;
        let mut second_kind = None;
        if matches!(first_kind, Kind::Malformed) {
            let kind = *rng.pick(&kinds);
            let (second, verdict) = step(&mut rng, kind);
            h.push([second]);
            want = verdict;
            second_kind = Some(kind);
        }
        let o = h.ci1().await;
        h.done();
        if let Some(v) = want {
            assert_eq!(o.verdict, v, "case {case}: {first_kind:?} {second_kind:?}");
        } else {
            assert_ne!(o.verdict, CompletionVerdict::Done, "case {case}");
            assert!(
                matches!(o.verdict, CompletionVerdict::CouldNotRun { .. }),
                "case {case}: {first_kind:?} {second_kind:?} {:?}",
                o.verdict
            );
        }
    }
}
