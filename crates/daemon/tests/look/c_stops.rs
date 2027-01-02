//! EL-T31 to EL-T34: the limits of money, of calls and of tokens, counted before each call whatever came before it.

use serde_json::{Value, json};

use crate::h::*;

const NOW: &str = "2026-12-25T10:00:00Z";

/// Whether a call goes out with these lines on the list, and why not.
async fn goes(lines: Vec<Value>) -> (bool, String) {
    let rig = Rig::with(
        "t31",
        Setup {
            lines,
            ..Setup::default()
        },
    );
    let before = rig.lines();
    rig.fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
    let sent = rig.chat().await.is_some();
    assert_eq!(rig.fake.sent().len(), usize::from(sent));
    if !sent {
        assert_eq!(rig.lines(), before, "a refused call left a line");
    }
    (sent, rig.stop())
}

/// EL-T31: up to the limit exactly is sent, one billionth over it is not; the most counts where the real cost never came.
#[tokio::test]
async fn t31_a_the_limits_to_the_billionth() {
    let (run, month) = (RUN - MOST, MONTH - MOST);
    let mine = |most, cost| line(NOW, "this-run", most, cost);
    let other = |at, most, cost| line(at, "other-run", most, cost);
    let rows: [(&str, Vec<Value>, Option<&str>); 14] = [
        ("an empty list", vec![], None),
        ("the run at $0.25", vec![mine(9, Some(run))], None),
        (
            "the run a billionth over",
            vec![mine(9, Some(run + 1))],
            Some("$0.25"),
        ),
        (
            "the run at $0.2501",
            vec![mine(9, Some(run + 100_000))],
            Some("$0.25"),
        ),
        (
            "the run by its most",
            vec![mine(run + 1, None)],
            Some("$0.25"),
        ),
        (
            "the run's most replaced by less",
            vec![mine(RUN, Some(run))],
            None,
        ),
        (
            "the run in two lines",
            vec![mine(1, Some(run)), mine(1, None)],
            Some("$0.25"),
        ),
        ("another run's money", vec![other(NOW, 9, Some(RUN))], None),
        ("the month at $2", vec![other(NOW, 9, Some(month))], None),
        (
            "the month a billionth over",
            vec![other(NOW, 9, Some(month + 1))],
            Some("$2"),
        ),
        (
            "the month at $2.0001",
            vec![other("2026-12-01T00:00:00Z", 9, Some(month + 100_000))],
            Some("$2"),
        ),
        (
            "the month by stopped runs",
            (0..33).map(|_| other(NOW, MOST, None)).collect(),
            Some("$2"),
        ),
        (
            "last month, and this month last year",
            vec![
                other("2026-11-30T23:59:59Z", 9, Some(MONTH)),
                other("2025-12-25T10:00:00Z", 9, Some(MONTH)),
            ],
            None,
        ),
        (
            "this run's lines of last month",
            vec![line("2026-11-30T23:59:59Z", "this-run", 9, Some(run + 1))],
            Some("$0.25"),
        ),
    ];
    let mut bad = Vec::new();
    for (what, lines, want) in rows {
        let (sent, why) = goes(lines).await;
        let ok = want.map_or(sent && why.is_empty(), |w| !sent && why.contains(w));
        if !ok {
            bad.push(format!("{what}: sent {sent}, '{why}', expected {want:?}"));
        }
    }
    none(&bad);
}

/// EL-T31: $1.99 on the last day of a month stops a call; the next day starts at 0.
#[tokio::test]
async fn t31_b_a_new_month() {
    let rig = Rig::with(
        "t31b",
        Setup {
            at: "2026-12-31T23:59:59Z",
            lines: vec![line("2026-12-31T08:00:00Z", "r0", 9, Some(1_990_000_000))],
            ..Setup::default()
        },
    );
    rig.fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
    assert!(rig.chat().await.is_none());
    "2027-01-01T00:00:00Z".clone_into(&mut rig.clock.lock().expect("clock"));
    assert!(rig.chat().await.is_some());
    assert_eq!(rig.lines()[1]["at"], "2027-01-01T00:00:00Z");
}

/// EL-T31: two calls at once can't both use the last of the money.
#[tokio::test]
async fn t31_c_two_calls_at_once() {
    let rig = Rig::with(
        "t31c",
        Setup {
            lines: vec![line(NOW, "this-run", 9, Some(RUN - 2 * MOST + 1))],
            ..Setup::default()
        },
    );
    for _ in 0..2 {
        rig.fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
    }
    let (a, b) = tokio::join!(
        rig.send(chat(CHAT, &json!({}))),
        rig.send(chat(CHAT, &json!({}))),
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert_eq!(rig.fake.sent().len(), 1);
}

/// EL-T31: numbers too big to add up never let a call out, and never leave a small sum on the list.
#[tokio::test]
async fn t31_d_huge_numbers() {
    let big = |cost| {
        vec![
            line(NOW, "this-run", u64::MAX, cost),
            line(NOW, "this-run", 9, Some(9)),
        ]
    };
    for (what, tokens, lines) in [
        ("a huge count", u64::MAX, vec![]),
        ("a count that wraps to almost 0", u64::MAX / IN + 1, vec![]),
        ("a huge most on the list", TOKENS, big(None)),
        ("a huge cost on the list", TOKENS, big(Some(u64::MAX))),
    ] {
        let setup = Setup {
            lines,
            tokens,
            ..Setup::default()
        };
        let rig = Rig::with("t31d", setup);
        let fake = rig.fake.clone();
        fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
        let before = rig.lines();
        let list = rig.list.clone();
        // A panic sends nothing either; it is seen in the test's output.
        let sent = tokio::spawn(async move { (rig.chat().await.is_some(), rig) }).await;
        assert!(!matches!(sent, Ok((true, _))), "{what} was sent");
        assert_eq!(fake.sent().len(), 0, "{what}");
        if let Ok((_, rig)) = &sent {
            assert_eq!(rig.lines(), before, "{what}: {}", list.display());
        }
    }
    let rig = Rig::new("t31d-counts");
    let fake = rig.fake.clone();
    fake.tt.push(answer(
        "ok",
        &usage(u64::MAX / 1_000, 0, u64::MAX / 7_000, u64::MAX / 7_000),
    ));
    let kept = tokio::spawn(async move {
        let _ = rig.chat().await;
        rig.costs()
    });
    if let Ok(costs) = kept.await {
        assert!(
            costs[0].is_null() || costs[0].as_u64() >= Some(MOST),
            "{costs:?}"
        );
    }
}

/// EL-T31: the input is counted by the free count of what is sent, with the same key; without a number nothing is sent and no line is written.
#[tokio::test]
async fn t31_e_no_count_no_send() {
    let ok = |body: Value| Reply::error(200, &body);
    let mut bad = Vec::new();
    for (what, reply) in [
        ("no number", ok(json!({ "cachedContentTokenCount": 0 }))),
        ("a number as text", ok(json!({ "totalTokens": "12" }))),
        ("a negative number", ok(json!({ "totalTokens": -1 }))),
        ("a fraction", ok(json!({ "totalTokens": 12.5 }))),
        ("null", ok(json!({ "totalTokens": null }))),
        ("a list", ok(json!([{ "totalTokens": 12 }]))),
        ("an empty body", Reply::sse(&[])),
        ("no JSON", Reply::sse(&[json!({ "totalTokens": 12 })])),
        (
            "a 429 with a number",
            Reply::error(429, &json!({ "totalTokens": 12 })),
        ),
        ("a 500", Reply::error(500, &json!({ "error": {} }))),
        (
            "a dropped body",
            ok(json!({ "totalTokens": 12 })).with_step(1, Step::Fail),
        ),
    ] {
        let rig = Rig::new("t31e");
        rig.fake.count(reply);
        rig.fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
        let sent = rig.chat().await.is_some();
        if sent || !rig.fake.sent().is_empty() || !rig.lines().is_empty() {
            bad.push(format!("{what}: sent {sent}, the list {:?}", rig.lines()));
        }
        if !rig.stop().contains("count") {
            bad.push(format!("{what}: it said '{}'", rig.stop()));
        }
    }
    none(&bad);

    let rig = Rig::new("t31e-ok");
    rig.fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
    let tools = json!([{ "functionDeclarations": [{ "name": "list" }] }]);
    let extra = json!({
        "tools": tools, "generationConfig": { "thinkingConfig": { "thinkingLevel": "high" } },
        "cacheControl": { "mode": "OFF" },
    });
    let _ = drain(rig.send(chat(CHAT, &extra)).await.expect("sent")).await;
    let all = rig.fake.tt.requests();
    let [count, sent] = all.as_slice() else {
        panic!("{all:?}")
    };
    assert_eq!(count.path, format!("/v1/models/{CHAT}:countTokens"));
    assert_eq!((count.key.as_str(), sent.key.as_str()), (CANARY, CANARY));
    let mut whole = sent.body.clone();
    let fields = whole.as_object_mut().expect("body");
    for never in ["generationConfig", "cacheControl"] {
        assert!(fields.remove(never).is_some(), "{never} wasn't sent");
    }
    whole["model"] = format!("models/{CHAT}").into();
    assert_eq!(count.body, json!({ "generateContentRequest": whole }));
}

/// EL-T31: a model without a price, or a body that can't be read, is never sent.
#[tokio::test]
async fn t31_f_no_price_no_send() {
    let rig = Rig::new("t31f");
    rig.fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
    let mut nameless = decide("x");
    nameless.body = b"{}".to_vec();
    let mut torn = chat(CHAT, &json!({}));
    torn.body.pop();
    let mut other = decide("x");
    other.body = json!({ "model": "gemini-decision-9" })
        .to_string()
        .into_bytes();
    for request in [chat("gemini-5-lithium", &json!({})), nameless, torn, other] {
        let path = request.path.clone();
        assert!(rig.send(request).await.is_err(), "{path}");
        assert_ne!(rig.stop(), "", "{path}");
        let _ = std::fs::remove_file(rig.root.path.join("live-stop.txt"));
    }
    assert!(rig.fake.tt.requests().is_empty());
    assert_eq!(rig.lines().len(), 0);
}

/// EL-T32: two 503s, an answer, a 429 and a judge's call: five lines; the failures cost 0, and all count towards the task's six calls.
#[tokio::test]
async fn t32_retries_and_judges_count() {
    let rig = Rig::new("t32");
    let busy = |status| Reply::error(status, &json!({ "error": { "code": status } }));
    let good = || answer("ok", &usage(1_000, 0, 100, 0));
    rig.fake
        .tt
        .push_all([busy(503), busy(503), good(), busy(429)]);
    for want in [503, 503, 200, 429] {
        assert_eq!(rig.chat().await.expect("sent").0, want);
    }
    rig.fake.tt.push(Reply::error(500, &json!({})));
    let judge = decide("may it run?");
    let bytes = judge.body.len() as u64;
    let _ = drain(rig.send(judge).await.expect("sent")).await;
    let real = 1_000 * IN + 100 * OUT;
    let want = [json!(0), json!(0), json!(real), json!(0), Value::Null];
    assert_eq!(rig.costs(), want);
    let lines = rig.lines();
    assert_eq!(
        (&lines[4]["model"], &lines[4]["mostNanoUsd"]),
        (&json!(JUDGE), &json!(bytes * 100))
    );
    assert!(lines.iter().all(|l| l["task"] == "explain-1"));
    rig.fake.tt.push_all([good(), good()]);
    assert!(rig.chat().await.is_some(), "the sixth");
    assert!(rig.chat().await.is_none(), "a seventh");
    assert!(
        rig.send(decide("again?")).await.is_err(),
        "a judge after the sixth"
    );
    assert_eq!(rig.fake.sent().len(), 6);
}

/// EL-T33: six sends of a task and never a seventh, the limit is named, and the next task of the run still goes.
#[tokio::test]
async fn t33_a_six_calls_a_task() {
    let mut rig = Rig::new("t33a");
    for _ in 0..9 {
        rig.fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
    }
    for i in 0..8 {
        assert_eq!(rig.chat().await.is_some(), i < 6, "call {i}");
    }
    assert_eq!(rig.fake.sent().len(), 6);
    assert!(rig.stop().contains("6 calls"), "{}", rig.stop());
    rig.next("this-run", "explain-1");
    assert!(
        rig.chat().await.is_none(),
        "a restarted daemon forgot the six"
    );
    rig.next("this-run", "explain-2");
    assert!(rig.chat().await.is_some(), "the next task");
    assert_eq!(rig.lines().len(), 7);
}

/// EL-T33: whatever the request asks for, at most 8,192 tokens are asked, the rest of it stays, and the most is counted with 8,192.
#[tokio::test]
async fn t33_b_the_limit_of_tokens() {
    let mut bad = Vec::new();
    for (config, want) in [
        (Value::Null, 8_192),
        (
            json!({ "thinkingConfig": { "thinkingLevel": "high" } }),
            8_192,
        ),
        (json!({ "maxOutputTokens": 65_536, "topK": 3 }), 8_192),
        (json!({ "maxOutputTokens": u64::MAX }), 8_192),
        (json!({ "maxOutputTokens": "65536" }), 8_192),
        (json!({ "maxOutputTokens": -1 }), 8_192),
        (json!({ "maxOutputTokens": 8_193 }), 8_192),
        (json!({ "maxOutputTokens": 100 }), 100),
    ] {
        let rig = Rig::new("t33b");
        rig.fake.tt.push(answer("ok", &usage(1, 0, 1, 0)));
        let extra = if config.is_null() {
            json!({})
        } else {
            json!({ "generationConfig": config })
        };
        let _ = drain(rig.send(chat(CHAT, &extra)).await.expect("sent")).await;
        let mut asked = config.clone();
        asked["maxOutputTokens"] = want.into();
        let got = rig.fake.sent()[0].body["generationConfig"].clone();
        if got != asked {
            bad.push(format!("{config}: sent {got}"));
        }
        if rig.lines()[0]["mostNanoUsd"] != MOST {
            bad.push(format!(
                "{config}: the most is {}",
                rig.lines()[0]["mostNanoUsd"]
            ));
        }
    }
    none(&bad);
}

/// EL-T34, the list's half: the third task would pass $0.25: it isn't sent, nor any later one of the run, the lines stay, and the answers saved before are untouched.
#[tokio::test]
async fn t34_a_stopped_run() {
    let mut rig = Rig::new("t34");
    let dear = usage(1_000, 0, 2_000, 4_500);
    for task in ["explain-1", "explain-2"] {
        rig.next("this-run", task);
        for _ in 0..2 {
            rig.fake.tt.push(answer("ok", &dear));
            assert!(rig.chat().await.is_some());
        }
    }
    assert_eq!(rig.costs(), vec![json!(50_625_000); 4]);
    let (lines, saved) = (rig.lines(), rig.saved_text());
    assert!(saved.is_some());
    for task in ["explain-3", "explain-4", "change"] {
        rig.next("this-run", task);
        assert!(rig.chat().await.is_none(), "{task} was sent");
        assert!(rig.stop().contains("$0.25"), "{}", rig.stop());
    }
    assert_eq!(rig.fake.sent().len(), 4);
    assert_eq!(rig.lines(), lines);
    assert_eq!(rig.saved_text(), saved);
}
