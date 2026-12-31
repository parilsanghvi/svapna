//! What a question on Claude sets aside and costs, and the form it goes out in (T-C8-18 to 23).

use serde_json::{Value, json};
use svapna_dream::{ANSWER_FORMATS, Asked, Over, Stop};

use crate::both::*;
use crate::cl::{self, OPUS, Reply, SONNET, Step};
use crate::rig::{N22, Q, good};
use crate::tf::A;

const FORMAT: &str =
    r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}"#;
const OVER: Asked = Asked::Stop(Stop::Over(Over::Budget));

/// What the last line of spending set aside.
fn reserved(two: &Two, run: &svapna_dream::Run) -> Value {
    let lines = two.rig.lines(run);
    let mut own = lines.iter().rev();
    let own = own.find_map(|(_, line)| line.get("reserved").cloned());
    own.expect("a reservation")
}

#[tokio::test(start_paused = true)]
async fn c8_t18_the_count_holds_the_format_already() {
    let two = Two::new("c8t18", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    for (key, schema) in [("d1", None), ("d2", Some(FORMAT))] {
        two.next(1_000, fine(900, 50));
        let asked = ask_with(&mut caller, &q(key), Some("low"), schema).await;
        assert!(good(&asked), "{key}: {asked:?}");
        assert_eq!(reserved(&two, &run), 3_000, "{key}: the count and 2,000");
    }
    let counted = two.cl.seen()[2].json();
    assert!(counted["output_config"]["format"].is_object(), "{counted}");
    assert_eq!(two.spent(), 1_900);
    two.finish();
}

/// Gemini's count leaves the format out, so there it is set aside as before.
#[tokio::test(start_paused = true)]
async fn c8_t18_on_gemini_the_format_is_set_aside_as_before() {
    let two = Two::new("c8t18g", HELIUM, HELIUM);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.rig.tf.answer([A::Ok(1_000, 50)]);
    let asked = ask_with(&mut caller, &q("d1"), Some("low"), Some(FORMAT)).await;
    assert!(good(&asked), "{asked:?}");
    let half = u64::try_from(FORMAT.len().div_ceil(2)).expect("small");
    assert_eq!(reserved(&two, &run), 3_000 + half);
    two.finish();
}

#[tokio::test(start_paused = true)]
async fn c8_t18_without_a_count_the_estimate_is_set_aside() {
    for (row, reply) in [
        ("529", cl::overloaded()),
        ("500", cl::error(500, "api_error", "No.")),
        ("no connection", Reply::NoConnection),
        ("no answer", Reply::Silent),
        ("no number", cl::plain(200, "{}")),
    ] {
        let two = Two::new("c8t18e", SONNET, SONNET);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.cl.push(reply);
        two.cl.push(fine(900, 50));
        let asked = ask_with(&mut caller, &q("d1"), Some("low"), Some(FORMAT)).await;
        assert!(good(&asked), "{row}: {asked:?}");
        let sent = two.cl.seen().pop().expect("a question");
        let format = sent.json()["output_config"]["format"].to_string().len();
        let estimate = (sent.body.len() - format).div_ceil(2) + format;
        let estimate = u64::try_from(estimate).expect("small");
        assert_eq!(reserved(&two, &run), estimate + 2_000, "{row}");
        two.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn c8_t18_a_count_that_is_refused_ends_the_model_steps() {
    for (status, kind, over) in [
        (401, "authentication_error", Over::Auth),
        (403, "permission_error", Over::Auth),
        (404, "not_found_error", Over::Model),
    ] {
        let two = Two::new("c8t18r", SONNET, SONNET);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.cl.push(cl::error(status, kind, "No."));
        for key in ["d1", "d2"] {
            let asked = ask(&mut caller, &q(key)).await;
            assert_eq!(asked, Asked::Stop(Stop::Over(over)), "{status}: {key}");
        }
        assert_eq!((two.counts(), two.asked().len()), (1, 0), "{status}");
        assert_eq!(two.spent(), 0, "{status}");
        assert!(two.rig.meter().is_empty(), "{status}: a count is no call");
        two.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn c8_t18_the_last_token_of_the_night() {
    for (cap, counts, is_sent) in [
        (0, 0, false),
        (2_000, 0, false),
        (2_999, 1, false),
        (3_000, 1, true),
    ] {
        let mut two = Two::new("c8t18c", SONNET, SONNET);
        two.rig.cap = cap;
        two.switch.cap(cap);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        if counts > 0 {
            two.cl.push(cl::counted(1_000));
        }
        if is_sent {
            two.cl.push(fine(1_000, 2_000));
        }
        let asked = ask(&mut caller, &q("d1")).await;
        if is_sent {
            assert!(good(&asked), "{cap}: {asked:?}");
        } else {
            assert_eq!(asked, OVER, "{cap}");
        }
        assert_eq!(two.counts(), counts, "{cap}");
        assert_eq!(two.asked().len(), usize::from(is_sent), "{cap}");
        two.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn c8_t18_an_answer_dearer_than_its_reserve_is_the_nights_last() {
    let mut two = Two::new("c8t18o", SONNET, SONNET);
    two.rig.over = true;
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.next(1_000, fine(1_001, 2_000));
    assert!(good(&ask(&mut caller, &q("d1")).await), "it is paid for");
    assert_eq!(ask(&mut caller, &q("d2")).await, OVER);
    two.switch.to(HELIUM, HELIUM);
    assert_eq!(ask(&mut caller, &q("d3")).await, OVER, "nor on Gemini");
    drop(caller);
    drop(run);
    two.rig.restart();
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    assert_eq!(
        ask(&mut caller, &q("d4")).await,
        OVER,
        "nor after a restart"
    );
    assert_eq!((two.asked().len(), two.spent()), (1, 3_001));
    assert!(two.rig.tf.all().is_empty());
    two.finish();
}

/// All input and output is counted once, whatever became of the answer.
#[tokio::test(start_paused = true)]
async fn c8_t19_the_night_counts_what_claude_reports() {
    let two = Two::new("c8t19", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    let used = [10, 20, 70, 50];
    for (n, (text, stop, wanted)) in [
        ("fine", "end_turn", None),
        ("", "refusal", Some(Asked::Declined)),
        ("half", "refusal", Some(Asked::Declined)),
        ("fine", "max_tokens", Some(Asked::Bad)),
        ("bad", "end_turn", Some(Asked::Bad)),
        ("fine", "schema_enforcement_failed", Some(Asked::Bad)),
    ]
    .into_iter()
    .enumerate()
    {
        two.next(100, ended(text, stop, used));
        let asked = ask(&mut caller, &q(&format!("d{n}"))).await;
        match wanted {
            None => assert!(good(&asked), "{stop}: {asked:?}"),
            Some(wanted) => assert_eq!(asked, wanted, "{stop}"),
        }
        let calls = u64::try_from(n + 1).expect("small");
        assert_eq!(two.spent(), calls * 150, "{stop}");
        let rows = two.rig.meter();
        assert_eq!(rows.len(), n + 1, "{stop}");
        let row = &rows[n];
        let own = [
            "inputTokens",
            "cachedInputTokens",
            "cacheWriteTokens",
            "outputTokens",
        ];
        assert_eq!(
            own.map(|name| &row[name]),
            [&json!(100), &json!(70), &json!(20), &json!(50)]
        );
        assert_eq!(
            (&row["model"], &row["provider"]),
            (&json!(SONNET), &json!("claude"))
        );
        assert_eq!(row["tokensComplete"], true, "{stop}");
    }
    two.finish();
}

/// No half price is asked for on Claude, none is refused, and Gemini's stays as it was.
#[tokio::test(start_paused = true)]
async fn c8_t20_no_half_price_on_claude() {
    let two = Two::new("c8t20", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.next(1_000, fine(1_000, 50));
    assert!(good(&ask(&mut caller, &q("d1")).await));
    two.switch.to(HELIUM, HELIUM);
    two.rig.tf.answer([A::Ok(1_000, 50)]);
    assert!(good(&ask(&mut caller, &q("d2")).await));
    assert_eq!(two.rig.tf.asked(), ["d2 flex"], "it is asked for at once");
    two.switch.to(SONNET, SONNET);
    two.next(1_000, fine(1_000, 50));
    assert!(good(&ask(&mut caller, &q("d3")).await));
    for seen in two.cl.seen() {
        let text = seen.text();
        assert!(!text.contains("tier") && !text.contains("flex"), "{text}");
    }
    let tiers: Vec<Value> = two
        .rig
        .meter()
        .iter()
        .map(|row| row["tier"].clone())
        .collect();
    assert_eq!(tiers, ["standard", "flex", "standard"]);
    assert_eq!(two.asked().len(), 2, "one request for each question");
    two.finish();
}

/// The wait of 15 minutes is the half price's alone: on Claude the first byte has the usual five.
#[tokio::test(start_paused = true)]
async fn c8_t20_how_long_claude_may_think() {
    let two = Two::new("c8t20w", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    two.next(1_000, Reply::After(299, Box::new(fine(1_000, 50))));
    assert!(good(&ask(&mut caller, &q("d1")).await), "299 seconds");
    assert_eq!(two.spent(), 1_050);
    two.next(1_000, Reply::After(301, Box::new(fine(1_000, 50))));
    two.next(1_000, fine(1_000, 50));
    assert!(good(&ask(&mut caller, &q("d2")).await), "asked once more");
    assert_eq!(two.asked().len(), 3);
    assert_eq!(
        two.spent(),
        1_050 + 3_000 + 1_050,
        "the one nobody answered counts in full"
    );
    two.finish();
}

#[tokio::test(start_paused = true)]
async fn c8_t21_every_format_in_claudes_form() {
    let two = Two::new("c8t21", SONNET, SONNET);
    let run = two.rig.begin();
    let mut caller = two.caller(&run);
    let mut n = 0;
    for schema in ANSWER_FORMATS {
        for (asked, wanted) in [
            ("minimal", "low"),
            ("low", "low"),
            ("medium", "medium"),
            ("high", "high"),
        ] {
            n += 1;
            let limit = 1_000 + n;
            let one = Q {
                limit,
                ..q(&format!("d{n}"))
            };
            two.next(10, fine(10, 5));
            let answer = ask_with(&mut caller, &one, Some(asked), Some(schema)).await;
            assert!(good(&answer), "{answer:?}: {:?}", two.cl.refused());
            let sent = two.cl.seen().pop().expect("a question");
            let body = sent.json();
            assert_eq!(body["output_config"]["effort"], wanted, "{asked}");
            assert_eq!(body["max_tokens"], limit);
            assert!(body["output_config"]["format"].is_object());
            assert_eq!(body["messages"].as_array().map(Vec::len), Some(1));
            assert_eq!(body["thinking"], json!({ "type": "adaptive" }), "no notes");
            assert!(body.get("tools").is_none(), "{body}");
            assert!(!sent.text().contains("cache_control"), "{body}");
            assert_eq!(sent.header("anthropic-beta"), None);
        }
    }
    two.finish();
}

/// Only `end_turn` and `stop_sequence` end a whole answer; of any other nothing is stored.
#[tokio::test(start_paused = true)]
async fn c8_t23_which_answers_are_whole() {
    let used = [100, 0, 0, 5];
    for (stop, is_whole) in [
        ("end_turn", true),
        ("stop_sequence", true),
        ("max_tokens", false),
        ("tool_use", false),
        ("pause_turn", false),
        ("a_new_end", false),
        ("STOP", false),
        ("schema_enforcement_failed", false),
    ] {
        for text in ["{\"text\":\"fine\"}", "fine"] {
            let two = Two::new("c8t23", SONNET, OPUS);
            let run = two.rig.begin();
            let mut caller = two.caller(&run);
            two.next(100, ended(text, stop, used));
            let one = q("d1");
            let asked = ask(&mut caller, &one).await;
            assert_eq!(good(&asked), is_whole, "{stop}: {asked:?}");
            if !is_whole {
                assert_eq!(asked, Asked::Bad, "{stop}");
            }
            let stored = run.stored(one.trace(), &one.key).expect("the trace");
            assert_eq!(stored.is_some(), is_whole, "{stop}");
            two.finish();
        }
    }
}

/// A stream that breaks off is no answer: what was set aside counts, and it is asked again.
#[tokio::test(start_paused = true)]
async fn c8_t23_a_stream_without_its_end() {
    let usage = cl::usage(100, 0, 0, 5);
    let mut events = vec![cl::start(SONNET, &usage)];
    events.extend(cl::block(0, &cl::text("fine")));
    let half = cl::stream(&events);
    events.push(cl::ending("end_turn", &Value::Null, &usage));
    let no_stop = cl::stream(&events);
    let broken = half.clone().then([Step::Fail]);
    for (row, reply) in [
        ("half", half),
        ("no last event", no_stop),
        ("broken", broken),
    ] {
        let two = Two::new("c8t23c", SONNET, SONNET);
        let run = two.rig.begin();
        let mut caller = two.caller(&run);
        two.next(100, reply);
        two.next(100, fine(100, 5));
        assert!(good(&ask(&mut caller, &q("d1")).await), "{row}");
        assert_eq!(two.rig.spent(N22), 2_100 + 105, "{row}");
        two.finish();
    }
}
