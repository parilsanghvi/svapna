//! `models.set` for the two checks: what it takes, what it writes, and what every window hears (T-C4-27, 28 and 37).

use serde_json::{Value, json};
use svapna_protocol::ProviderId;

use crate::cl::{OPUS, SONNET};
use crate::h::{BOTH, HELIUM, HYDROGEN, How, T, remove_key, set_key};
use crate::looks::DECISION;
use crate::pick::*;
use crate::support::{code, reason};

const MINE: &str = "# mine\n\
[models]\n\
# the strong one\n\
judgeStrong = \"gemini-4-hydrogen\"\n\
wake = \"gemini-helium\" # for chats\n\
somebody = \"else\"\n\
\n\
[unknown]\n\
key = [1,  2]\n";

fn mine() -> How {
    How {
        config: Some(MINE.to_owned()),
        ..How::default()
    }
}

/// The three names of the checks in config.toml.
fn names(t: &T) -> [Option<String>; 3] {
    ["judgeLight", "judgeStrong", "completionJudge"].map(|role| named(t, role))
}

/// What is left of the file without the checks' lines.
fn rest(text: &str) -> Vec<String> {
    let of_a_check = |line: &&str| line.contains("judge") || line.contains("completionJudge");
    let lines = text.lines().filter(|line| !of_a_check(line));
    lines.map(str::to_owned).collect()
}

#[tokio::test]
async fn t27_a_checks_model() {
    let how = mine().released();
    let t = T::start("c4t27", &BOTH, &how);
    let mut c = t.client().await;
    let pair = |first: &str, strong: &str| [Some(first.to_owned()), Some(strong.to_owned())];
    let mut end = None;
    for (job, model, both) in [
        ("autoChecks", json!(HELIUM), pair(DECISION, HELIUM)),
        ("endCheck", json!(SONNET), pair(DECISION, HELIUM)),
        ("autoChecks", json!(SONNET), pair("off", SONNET)),
        ("endCheck", json!(HELIUM), pair("off", SONNET)),
        ("autoChecks", Value::Null, [None, None]),
        ("endCheck", Value::Null, [None, None]),
    ] {
        let row = format!("{job} {model}");
        sets(&mut c, job, &model).await;
        if job == "endCheck" {
            end = model.as_str().map(str::to_owned);
        }
        let [first, strong] = both;
        assert_eq!(names(&t), [first, strong.clone(), end.clone()], "{row}");
        assert_eq!(rest(&text(&t)), rest(MINE), "{row}");
        let now = jobs(&mut c).await;
        assert_eq!(now["autoChecks"]["picked"], json!(strong), "{row}");
        assert_eq!(now["endCheck"]["picked"], json!(end), "{row}");
        for job in ["autoChecks", "endCheck"] {
            let one = &now[job];
            let follows = one["picked"].is_null();
            let (on_gemini, on_claude) = if follows {
                (json!(HELIUM), json!(SONNET))
            } else {
                (one["picked"].clone(), one["picked"].clone())
            };
            assert_eq!(one["onGemini"], on_gemini, "{row}: {now}");
            assert_eq!(one["onClaude"], on_claude, "{row}: {now}");
            assert_eq!(one["offered"], json!([HELIUM, SONNET]), "{row}: {now}");
        }
    }
    t.done();
}

#[tokio::test]
async fn t27_what_a_job_doesnt_take() {
    let t = T::start("c4t27b", &BOTH, &mine().held_back());
    let mut c = t.client().await;
    let before = (text(&t), jobs(&mut c).await);
    for job in ["autoChecks", "endCheck"] {
        assert_eq!(before.1[job]["offered"], json!([HELIUM]));
        for model in [OPUS, HYDROGEN, DECISION, "off", "claude-x", ""] {
            let answer = set_job(&mut c, job, &json!(model)).await;
            is_refused(&answer, "unknownModel");
        }
        let answer = set_job(&mut c, job, &json!(SONNET)).await;
        is_refused(&answer, "notReleased");
    }
    let answer = set_job(&mut c, "dreams", &Value::Null).await;
    is_refused(&answer, "unknownModel");
    for job in ["wake", "judgeStrong", ""] {
        is_refused(&set_job(&mut c, job, &json!(HELIUM)).await, "unknownJob");
    }
    for params in [
        json!({ "job": "endCheck" }),
        json!({ "model": HELIUM }),
        json!({ "job": "endCheck", "model": 5 }),
        json!({ "job": 5, "model": HELIUM }),
    ] {
        let answer = c.call("models.set", params.clone()).await;
        let told = (code(&answer), reason(&answer));
        assert_eq!(told, (Some(-32602), None), "{params}: {answer}");
    }
    assert_eq!((text(&t), jobs(&mut c).await), before);
    t.done();
}

/// T-C4-28: two windows at once leave the pair of one of them, in the file and in use.
#[tokio::test]
async fn t28_two_windows_set_autos_checks() {
    let t = T::start("c4t28", &BOTH, &mine().released());
    let (mut a, mut b) = (t.client().await, t.client().await);
    let pairs = [
        (json!(HELIUM), [Some(DECISION), Some(HELIUM)]),
        (json!(SONNET), [Some("off"), Some(SONNET)]),
        (Value::Null, [None, None]),
    ];
    for round in 0..60 {
        let (one, two) = (&pairs[round % 3], &pairs[(round + 1) % 3]);
        tokio::join!(
            sets(&mut a, "autoChecks", &one.0),
            sets(&mut b, "autoChecks", &two.0)
        );
        let [first, strong, _] = names(&t);
        let left = [first.as_deref(), strong.as_deref()];
        assert!(left == one.1 || left == two.1, "round {round}: {left:?}");
        let now = jobs(&mut a).await;
        assert_eq!(now["autoChecks"]["picked"], json!(strong), "round {round}");
    }
    t.done();
}

/// T-C4-37: the window that asked, another one and a later one all know the same.
#[tokio::test]
async fn t37_every_window_knows_every_job() {
    let t = T::start("c4t37", &BOTH, &mine().released());
    let (mut a, mut b) = (t.client().await, t.client().await);
    sets(&mut a, "autoChecks", &json!(SONNET)).await;
    let want = jobs(&mut a).await;
    assert_eq!(want["keys"], json!(["gemini", "claude"]));
    assert_eq!(hears(&mut a).await, want);
    assert_eq!(hears(&mut b).await, want);
    assert_eq!(jobs(&mut b).await, want);
    let removed = remove_key(&mut a, ProviderId::Claude).await;
    assert!(removed.get("result").is_some(), "{removed}");
    let want = jobs(&mut a).await;
    assert_eq!(want["keys"], json!(["gemini"]));
    assert_eq!(want["autoChecks"]["picked"], SONNET, "a pick stays one");
    assert_eq!(hears(&mut b).await, want);
    let stored = set_key(&mut a, ProviderId::Claude, &t.claude).await;
    assert!(stored.get("result").is_some(), "{stored}");
    let want = jobs(&mut a).await;
    assert_eq!(want["keys"], json!(["gemini", "claude"]));
    assert_eq!(hears(&mut b).await, want, "a stored key");
    let mut later = t.client().await;
    assert_eq!(jobs(&mut later).await, want);
    t.done();
}
