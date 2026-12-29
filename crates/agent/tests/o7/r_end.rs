//! How a run ends, its copy, meter and records: T-O7-22, 36 to 41, 63, 72 to 75, 81.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};
use svapna_agent::copy::{
    onboarding_layer1_exhausted, onboarding_provider_copy, onboarding_repeated_failure,
    provider_copy,
};
use svapna_agent::workspace::{self, Prepared, WorkspaceEnv};
use svapna_agent::{CancelToken, RunOutcome};
use svapna_protocol::{ChatEvent, ProjectCheck, ProjectConfig, ReviewLevel, WorkspaceState};
use svapna_provider::{AuthCause, ProviderError, TooLargeLimit};
use svapna_store::{GitLocatorInputs, locate_git};

use crate::fix::{self, pbad, pv, pv2};
use crate::fixture::git;
use crate::r_run::{NR_L, NR_P, not_run};
use crate::scan;
use crate::script::*;
use crate::world::*;

const OK_TEXT: &str =
    "The proposal is shown to the user, who decides what to keep. This run is over.";
const CLOSE: [&str; 3] = ["onboardingProposal", "taskFinished", "taskState"];

fn ok() -> Res {
    ("ok".to_owned(), OK_TEXT.to_owned())
}

fn warm(n: usize) -> Vec<Reply> {
    (0..n).map(|i| one(sr(&format!("w{i}"), "lib"))).collect()
}

/// T-O7-36 (R9, E1, P4): the proposal's records in order, and nothing after them.
#[tokio::test]
async fn t36_a_proposal_ends_the_run() {
    let mut w = W::r("t36");
    let checkout = w.root.path.join("checkout");
    fix::r(&checkout);
    git(&checkout, &["init", "-q"]);
    git(&checkout, &["add", "-A"]);
    git(&checkout, &["commit", "-qm", "one"]);
    let env = WorkspaceEnv {
        git: locate_git(&GitLocatorInputs::from_system()),
        home: w.home.clone(),
        clones_root: w.root.path.join("svwt"),
        global_excludes: None,
    };
    let seed = w
        .store
        .create_chat(&w.project, &checkout.display().to_string())
        .expect("a chat")
        .chat_id;
    let made = workspace::prepare(
        &env,
        &w.store,
        &seed,
        &checkout,
        0,
        &CancelToken::new(),
        &mut |_| {},
    );
    let Prepared::Done(record) = made else {
        panic!("the clone was cancelled")
    };
    assert_eq!(record.state, WorkspaceState::Ready);
    w.clone = record.path.expect("the clone").into();
    let head = std::fs::read(w.clone.join(".git/HEAD")).expect("HEAD");

    let turn = calls([rf("README.md"), pr(pv()), rf("src/a.js"), pr(pv2())]);
    let ran = w.ob(vec![one(rf("package.json")), turn]).await;
    let kinds = ran.kinds();
    let end = kinds
        .iter()
        .rposition(|k| *k == "messageEnded")
        .expect("a turn");
    assert_eq!(
        kinds[end + 1..],
        [["toolResult"; 4].as_slice(), CLOSE.as_slice()].concat()
    );
    let results = ran.results();
    assert_eq!(results[1].0, "ok");
    assert_eq!(results[2..], [ok(), not_run(NR_P), not_run(NR_P)]);
    let stored = scan::stored_calls(&ran.seen.messages);
    let event = scan::of(&ran.seen.messages, "onboardingProposal")[0];
    assert_eq!(event["callId"], json!(stored[2].0));
    assert_eq!(event["taskId"], json!(ran.task));
    let finished = scan::of(&ran.seen.messages, "taskFinished")[0];
    assert_eq!(
        (&finished["by"], &finished["closedAs"]),
        (&json!("agent"), &json!("done"))
    );
    assert!(finished.get("commit").is_none_or(Value::is_null));
    assert!(
        finished
            .get("files")
            .is_none_or(|f| f.as_array().is_none_or(Vec::is_empty))
    );
    assert_eq!(
        ran.seen.messages.last().expect("a record")["state"],
        "finished"
    );
    let mirrors = scan::of(&ran.seen.tasks, "finished");
    assert_eq!(mirrors.len(), 1);
    assert_eq!(mirrors[0]["by"], "agent");
    assert_eq!(
        std::fs::read(w.clone.join(".git/HEAD")).expect("HEAD"),
        head
    );
    ran.proposed(&pv(), 2);
}

/// T-O7-37 (R9, T4): a refused proposal lets the run go on.
#[tokio::test]
async fn t37_a_refused_proposal() {
    let w = W::r("t37");
    let ran = w.ob(vec![one(pr(pbad(1))), one(pr(pv()))]).await;
    let (outcome, text) = ran.results()[0].clone();
    assert_eq!(outcome, "error");
    assert!(
        text.contains("/test/0/command") && text.contains("on one line"),
        "{text}"
    );
    ran.proposed(&pv(), 2);
    let ran = w.ob(vec![calls([pr(pbad(1)), pr(pv())])]).await;
    assert_eq!(ran.results()[0].0, "error");
    assert_eq!(ran.results()[1], ok());
    ran.proposed(&pv(), 1);
}

/// The last turn, each call's result (`None`: any error), and the proposal it ends with.
type LastTurn = (Vec<C>, Vec<Option<Res>>, Option<Value>);

/// T-O7-38 (R9): on the last call only proposals run, until one passes.
#[tokio::test]
async fn t38_the_last_call() {
    let w = W::r("t38");
    let read = || rf("README.md");
    let late = || not_run(NR_L);
    let rows: Vec<LastTurn> = vec![
        (
            vec![read(), pr(pv())],
            vec![Some(late()), Some(ok())],
            Some(pv()),
        ),
        (
            vec![pr(pbad(1)), pr(pv())],
            vec![None, Some(ok())],
            Some(pv()),
        ),
        (
            vec![pr(pv()), read()],
            vec![Some(ok()), Some(late())],
            Some(pv()),
        ),
        (
            vec![pr(pv()), pr(pv2())],
            vec![Some(ok()), Some(not_run(NR_P))],
            Some(pv()),
        ),
        (vec![read(), pr(pbad(1))], vec![Some(late()), None], None),
        (
            vec![read(), rf("src/a.js")],
            vec![Some(late()), Some(late())],
            None,
        ),
        (vec![pr(pbad(1)), pr(pbad(2))], vec![None, None], None),
        (
            vec![pr(pv()), read(), pr(pv2()), ls(".")],
            vec![Some(ok()), Some(late()), Some(not_run(NR_P)), Some(late())],
            Some(pv()),
        ),
    ];
    for (i, (turn, expected, stored)) in rows.into_iter().enumerate() {
        for (before, number) in [(warm(7), 8), ([warm(2), vec![say("hmm")]].concat(), 4)] {
            let script = [before, vec![calls(turn.clone()), say("never sent")]].concat();
            let ran = w.ob_with(script, Opts::spare()).await;
            let results = ran.results();
            let last = &results[results.len() - turn.len()..];
            for (got, want) in last.iter().zip(&expected) {
                match want {
                    Some(want) => assert_eq!(got, want, "row {i}"),
                    None => assert_eq!(got.0, "error", "row {i}"),
                }
            }
            assert_eq!(ran.engine.len(), results.len() - turn.len(), "no read ran");
            match &stored {
                Some(p) => ran.proposed(p, number),
                None => ran.limit(number),
            }
        }
    }
}

/// T-O7-39 (R9, Fix 7): a project whose checks are set runs none of them, and nothing is held.
#[tokio::test]
async fn t39_no_gate() {
    let w = W::r("t39");
    let mark = w
        .marks
        .join("gate")
        .display()
        .to_string()
        .replace('\\', "/");
    let config = ProjectConfig {
        test: vec![ProjectCheck {
            name: "g".to_owned(),
            command: format!("touch '{mark}'"),
            folder: ".".to_owned(),
            timeout_minutes: 10,
        }],
        criteria: "the result does what I asked".to_owned(),
        review_minimum: ReviewLevel::Inspect,
        ..ProjectConfig::default()
    };
    w.configs
        .set(&w.project, None, &config)
        .expect("the config");
    let ran = w.ob(vec![one(pr(pv()))]).await;
    assert!(ran.kinds().iter().all(|k| !k.starts_with("gate")));
    assert_eq!(ran.seen.meter.len(), 1, "no judge call");
    ran.proposed(&pv(), 1);
}

/// What a chat that takes no message must not say, in any letter case; the quota's own "try again later" names no button.
const NEVER: [&str; 4] = [
    "send a message",
    "send your message",
    "press try again",
    "start a new chat",
];

fn tells_to_write(copy: &str) -> bool {
    let lower = copy.to_lowercase();
    copy.contains("Try again") || NEVER.iter().any(|n| lower.contains(n))
}

#[track_caller]
fn fits_the_chat(copy: &str) {
    assert!(!tells_to_write(copy), "{copy:?}");
}

/// T-O7-40 (R9, P1.4 L7), T-POL1-05 (TB8): each provider error stops the run with its reason and copy that fits a chat taking no message, after five attempts where it is retried.
#[tokio::test]
async fn t40_provider_errors() {
    let w = W::r("t40");
    let repeat = |r: fn() -> Reply| vec![r(), r(), r(), r(), r(), r(), r(), r()];
    let rows: [(&str, Vec<Reply>, &str); 8] = [
        ("quotaExhausted", vec![day_limit()], "try again later"),
        ("quotaExhausted", repeat(unnamed_limit), "try again later"),
        (
            "rateLimited",
            repeat(minute_limit),
            "Gemini is rate-limiting this key. Wait a minute, then run the setup again from this project's settings.",
        ),
        (
            "transient",
            repeat(unavailable),
            "Gemini had a problem or the connection dropped, so the setup run stopped. You can run it again from this project's settings.",
        ),
        (
            "transient",
            vec![broken_off("Hel")],
            "Gemini had a problem or the connection dropped, so the setup run stopped. You can run it again from this project's settings.",
        ),
        (
            "authFailed",
            vec![refused(403, "PERMISSION_DENIED")],
            "Set it again",
        ),
        (
            "modelNotFound",
            vec![refused(404, "NOT_FOUND")],
            "models.wake",
        ),
        (
            "invalidRequest",
            vec![refused(400, "INVALID_ARGUMENT")],
            "rejected the request",
        ),
    ];
    for (reason, replies, copy) in rows {
        let opts = Opts {
            extra_attempts: replies.len(),
            ..Opts::spare()
        };
        let tries = replies.len().min(5);
        let ran = w.ob_with([warm(2), replies].concat(), opts).await;
        assert_eq!(ran.seen.requests.len(), 2 + tries, "{reason}");
        let (kind, message) = ran.error();
        assert_eq!(kind, reason);
        assert!(message.contains(copy), "{message}");
        fits_the_chat(&message);
        ran.stopped(reason, "stopped", 3);
        w.ob(vec![one(pr(pv()))]).await.proposed(&pv(), 1);
    }
}

/// T-O7-40, stop copy (R9 "Copy for other stops"): a request over the per-minute limit.
#[tokio::test]
async fn t40_request_too_large() {
    let w = W::r("t40big");
    let opts = Opts {
        tpm: Some(100),
        ..Opts::spare()
    };
    let ran = w.ob_with(vec![counted(5_000), one(pr(pv()))], opts).await;
    let (kind, message) = ran.error();
    assert_eq!(kind, "requestTooLarge");
    assert_eq!(
        message,
        "The setup run's request was too big for your account's per-minute token limit (5000 tokens over 100). You can run it again from this project's settings."
    );
    fits_the_chat(&message);
}

/// T-O7-40, stop copy: layer 1 exhausted.
#[tokio::test]
async fn t40_layer1_copy() {
    let w = W::r("t40layer1");
    let bad = || one(call("run_shell", json!({ "command": "x" })));
    let ran = w.ob(vec![bad(), bad(), bad()]).await;
    let (kind, message) = ran.error();
    assert_eq!(kind, "layer1RetriesExhausted");
    let last = "unknown tool \"run_shell\": the tools are read_file, list, search and propose_project_config";
    assert_eq!(
        message,
        format!(
            "The model's tool calls kept failing validation, so the setup run stopped. The last error was: {last}. You can run it again from this project's settings."
        )
    );
    assert_eq!(message, onboarding_layer1_exhausted(last));
    fits_the_chat(&message);
}

/// T-O7-40, stop copy: the repeated-failure breaker.
#[tokio::test]
async fn t40_repeated_failure_copy() {
    let w = W::r("t40repeat");
    let bad = || one(rf("missing.txt"));
    let ran = w.ob(vec![bad(), bad(), bad()]).await;
    let (kind, message) = ran.error();
    assert_eq!(kind, "repeatedToolFailure");
    assert_eq!(
        message,
        "The same tool call failed three times in a row (read_file {\"path\":\"missing.txt\"}), so the setup run stopped. You can run it again from this project's settings."
    );
    assert_eq!(
        message,
        onboarding_repeated_failure("read_file", "{\"path\":\"missing.txt\"}")
    );
    fits_the_chat(&message);
    ran.stopped("repeatedToolFailure", "stopped", 3);
}

/// T-O7-38 (R9): a third identical refused proposal on the last call stops the run as `repeatedToolFailure`, not `onboardingLimit`; two of them, or a third that differs, end at the limit.
#[tokio::test]
async fn t38_a_third_refusal_on_the_last_call() {
    let w = W::r("t38third");
    let bad = |n| pr(pbad(n));
    let tripped = [
        [warm(5), vec![one(bad(1)), one(bad(1)), one(bad(1))]].concat(),
        [warm(7), vec![calls([bad(1), bad(1), bad(1)])]].concat(),
    ];
    for script in tripped {
        let ran = w.ob(script).await;
        let (kind, message) = ran.error();
        assert_eq!(kind, "repeatedToolFailure");
        let args = pbad(1).to_string();
        assert_eq!(
            message,
            onboarding_repeated_failure("propose_project_config", &args)
        );
        fits_the_chat(&message);
        ran.stopped("repeatedToolFailure", "stopped", 8);
    }
    let limited = [
        [warm(6), vec![one(bad(1)), one(bad(1))]].concat(),
        [warm(5), vec![one(bad(1)), one(bad(1)), one(bad(2))]].concat(),
    ];
    for script in limited {
        w.ob(script).await.limit(8);
    }
}

/// T-O7-40, stop copy: no provider error's copy tells the user to write, and copy that never did is unchanged.
#[test]
fn t40_every_provider_copy() {
    let errors = [
        ProviderError::QuotaExhausted,
        ProviderError::Transient,
        ProviderError::Timeout,
        ProviderError::ModelNotFound,
        ProviderError::MalformedToolCall,
        ProviderError::MalformedDecision,
        ProviderError::AuthFailed {
            cause: AuthCause::KeyMissing,
        },
        ProviderError::AuthFailed {
            cause: AuthCause::KeyRejected,
        },
        ProviderError::Blocked {
            reason: "SAFETY".to_owned(),
        },
        ProviderError::InvalidRequest {
            message: "m".to_owned(),
        },
        ProviderError::RateLimited {
            retry_after_seconds: None,
        },
        ProviderError::RequestTooLarge {
            input_tokens: 9,
            limit: TooLargeLimit::AccountTokensPerMinute,
            max: 5,
        },
    ];
    for e in errors {
        let (copy, plain) = (onboarding_provider_copy(&e, "m"), provider_copy(&e, "m"));
        fits_the_chat(&copy);
        let instructs = tells_to_write(&plain);
        assert_eq!(copy == plain, !instructs, "{e:?}: {copy}");
        if instructs {
            assert!(copy.ends_with("from this project's settings."), "{copy}");
        }
    }
}

/// T-O7-41 (R10): one row per call, for the wake role, the task and the chat.
#[tokio::test]
async fn t41_the_meter() {
    let w = W::r("t41");
    let mut script = warm(8);
    script.insert(2, unavailable());
    let opts = Opts {
        extra_attempts: 1,
        ..Opts::default()
    };
    let ran = w.ob_with(script, opts).await;
    assert_eq!(ran.seen.meter.len(), 8);
    for (i, row) in ran.seen.meter.iter().enumerate() {
        assert_eq!(row["role"], "wake");
        assert_eq!(row["owner"], json!(ran.task));
        assert_eq!(row["chatId"], json!(ran.chat.to_string()));
        assert_eq!(row["attempts"], if i == 2 { 2 } else { 1 });
    }
    ran.limit(8);

    let ran = w.ob_with(warm(3), stop_at("toolResult", 1)).await;
    assert_eq!(ran.seen.requests.len(), 1);
    assert_eq!(ran.seen.meter.len(), 1);
    ran.stopped("userStopped", "stopped", 1);
}

/// Cancels the run as soon as the `n`th record of this kind is published.
fn stop_at(kind: &'static str, n: usize) -> Opts {
    let seen = AtomicUsize::new(0);
    Opts {
        hook: Some(Arc::new(move |event: &ChatEvent, cancel, _| {
            let is = serde_json::to_value(event).expect("an event")["type"] == kind;
            if is && seen.fetch_add(1, Ordering::SeqCst) + 1 == n {
                cancel.cancel();
            }
        })),
        ..Opts::spare()
    }
}

/// T-O7-22 (H7, R9), at the loop: a Stop in a call, between two calls of a turn, and before the first call.
#[tokio::test]
async fn t22_stop() {
    let w = W::r("t22");
    let hold = gate();
    let script = [warm(2), vec![one(pr(pv())).held(&hold)]].concat();
    let opts = stop_at("messageStarted", 3);
    let ran = w.ob_with(script, opts).await;
    assert!(ran.cancelled);
    ran.stopped("userStopped", "stopped", 3);

    let turn = calls([sr("a", "lib"), rf("README.md"), pr(pv())]);
    let ran = w.ob_with(vec![turn], stop_at("toolResult", 1)).await;
    let results = ran.results();
    assert_eq!(results[0].0, "ok");
    assert!(
        results[1..]
            .iter()
            .all(|(o, t)| o == "notRun" && t.contains("interrupted by the user")),
        "{results:?}"
    );
    ran.stopped("userStopped", "stopped", 1);

    let ran = w
        .ob_with(vec![one(pr(pv()))], stop_at("harnessNote", 1))
        .await;
    assert!(ran.seen.requests.is_empty());
    ran.stopped("userStopped", "stopped", 0);
}

/// T-O7-63 (T2, R9): an empty proposal is a valid answer.
#[tokio::test]
async fn t63_the_empty_proposal() {
    let w = W::r("t63");
    let ran = w.ob(vec![one(pr(json!({})))]).await;
    assert_eq!(ran.results(), [ok()]);
    assert_eq!(ran.proposals()[0]["install"], Value::Null);
    assert_eq!(ran.proposals()[0]["test"], json!([]));
    ran.proposed(&json!({}), 1);
}

/// The record kinds with each call's own events folded into `call`.
fn folded(ran: &Ran) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in &ran.seen.messages {
        match scan::kind(m) {
            "messageStarted" => out.push("call".to_owned()),
            "retrying" | "textDelta" | "partEnd" | "toolCall" | "messageEnded" => {}
            "toolResult" => out.push(m["outcome"].as_str().expect("an outcome").to_owned()),
            "harnessNote" => out.push(m["kind"].as_str().expect("a kind").to_owned()),
            "taskState" => out.push(format!("state {}", m["state"].as_str().expect("a state"))),
            other => out.push(other.to_owned()),
        }
    }
    out
}

/// T-O7-72 (E1): the records in order for a proposal, the limit and a stop.
#[tokio::test]
async fn t72_the_records() {
    let w = W::r("t72");
    let open = ["onboardingListing", "state running"];
    let ran = w
        .ob(vec![
            one(sr("a", "lib")),
            calls([pr(pv()), rf("README.md")]),
        ])
        .await;
    assert_eq!(
        folded(&ran),
        [
            open.as_slice(),
            &[
                "call",
                "ok",
                "call",
                "ok",
                "notRun",
                "onboardingProposal",
                "taskFinished",
                "state finished"
            ]
        ]
        .concat()
    );
    let task = &ran.seen.tasks[0];
    assert_eq!(task["requestSeq"], ran.seen.messages[0]["seq"]);
    assert_eq!(task["taskId"], json!(ran.task));

    let ran = w.ob(warm(8)).await;
    let mut want: Vec<&str> = open.to_vec();
    want.extend(["call", "ok"].repeat(7));
    want.extend([
        "onboardingLastCall",
        "call",
        "notRun",
        "error",
        "state stopped",
    ]);
    assert_eq!(folded(&ran), want);

    let ran = w
        .ob(vec![one(sr("a", "lib")), refused(400, "INVALID_ARGUMENT")])
        .await;
    assert_eq!(
        folded(&ran),
        [
            open.as_slice(),
            &["call", "ok", "call", "error", "state stopped"]
        ]
        .concat()
    );
    let published: Vec<u64> = ran.events.iter().map(|(s, _)| *s).collect();
    let stored: Vec<u64> = ran
        .seen
        .messages
        .iter()
        .map(|m| m["seq"].as_u64().expect("a seq"))
        .collect();
    assert_eq!(published, stored);
}

/// T-O7-72 (H10, G4): a listing that can't be built leaves one `error` with no task and asks nothing.
#[tokio::test]
async fn t72_never_started() {
    let w = W::r("t72never");
    std::fs::remove_dir_all(&w.clone).expect("no clone");
    let ran = w.ob_with(vec![one(pr(pv()))], Opts::spare()).await;
    assert_eq!(ran.kinds(), ["error"]);
    assert_eq!(
        ran.error(),
        (
            "onboardingLimit".to_owned(),
            svapna_agent::copy::ONBOARDING_NOT_STARTED.to_owned()
        )
    );
    assert!(ran.seen.tasks.is_empty() && ran.seen.requests.is_empty());
    assert!(
        ran.log("onboardingEnded").is_empty(),
        "T-O7-73: no run, no end"
    );
}

/// T-O7-73 (E3, N9): the proposal's call keeps its arguments in the log, and no file name reaches the end record.
#[tokio::test]
async fn t73_the_end_record() {
    let w = W::r("t73");
    let ran = w
        .ob(vec![one(rf("NAMECANARY.txt")), one(ls(".")), one(pr(pv()))])
        .await;
    let call = *ran.log("toolCall").last().expect("the proposal's call");
    assert_eq!(call["name"], "propose_project_config");
    assert_eq!(call["args"], pv());
    assert_eq!(call["outcome"], "ok");
    let mut keys: Vec<&String> = ran.log("onboardingEnded")[0]
        .as_object()
        .expect("a record")
        .keys()
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        ["calls", "historyTokens", "outcome", "taskId", "type", "v"]
    );
    ran.proposed(&pv(), 3);
}

/// T-O7-74 (D5): a plain chat's `permission` records hold the same fields as before.
#[tokio::test]
async fn t74_plain_records() {
    let w = W::r("t74");
    w.set_rules(&[("read", "src/**", "ask"), ("read", "internal/**", "deny")]);
    let opts = Opts {
        answer: Some(svapna_protocol::PermissionAnswer::AllowOnce),
        ..Opts::default()
    };
    let turn = calls([rf("README.md"), rf("internal/k.txt"), rf("src/a.js")]);
    let ran = w.plain(vec![turn, say("ok")], opts).await;
    let records = ran.log("permission");
    assert!(records.len() >= 3);
    for r in &records {
        let mut keys: Vec<&String> = r.as_object().expect("a record").keys().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "callId",
                "decision",
                "fullyParsed",
                "reasons",
                "ruleIds",
                "taskId",
                "type",
                "v"
            ],
            "{r}"
        );
    }
    assert_eq!(ran.outcome, RunOutcome::Waiting);
}

/// T-O7-75 (E4): the closed task holds P2.5's fields and no label.
#[tokio::test]
async fn t75_no_label() {
    let w = W::r("t75");
    let ran = w.ob(vec![one(pr(pv()))]).await;
    let all = [&ran.seen.tasks, &ran.seen.messages, &ran.seen.log];
    for r in all.into_iter().flatten() {
        assert!(
            !["outcome", "label", "reward"].contains(&scan::kind(r)),
            "{r}"
        );
    }
    let finished = scan::of(&ran.seen.tasks, "finished")[0];
    for key in ["outcome", "label", "reward"] {
        assert!(finished.get(key).is_none(), "{key}");
    }
    assert_eq!(finished["closedAs"], "done");
}

/// T-O7-81 (R9): a Stop taken inside the proposal's records doesn't split them.
#[tokio::test]
async fn t81_a_cancel_in_the_close() {
    let w = W::r("t81");
    for at in ["toolResult", "onboardingProposal", "taskFinished"] {
        for waits in [false, true] {
            let opts = Opts {
                hook: Some(Arc::new(move |event: &ChatEvent, cancel, writes| {
                    if serde_json::to_value(event).expect("an event")["type"] != at {
                        return;
                    }
                    if waits {
                        let (cancel, writes) = (Arc::clone(cancel), Arc::clone(writes));
                        std::thread::spawn(move || {
                            let _held = lock(&writes);
                            cancel.cancel();
                        });
                    } else {
                        cancel.cancel();
                    }
                })),
                ..Opts::default()
            };
            let ran = w
                .ob_with(vec![calls([pr(pv()), rf("README.md")])], opts)
                .await;
            assert_eq!(ran.results(), [ok(), not_run(NR_P)], "{at}");
            assert_eq!(
                folded(&ran)[3..],
                [
                    "ok",
                    "notRun",
                    "onboardingProposal",
                    "taskFinished",
                    "state finished"
                ]
            );
            ran.proposed(&pv(), 1);
        }
    }
}

/// R9, H7: a Stop accepted before the first record of the close wins, and nothing of the proposal is stored.
#[tokio::test]
async fn t81_a_cancel_before_the_close() {
    let w = W::r("t81before");
    let ran = w
        .ob_with(
            vec![calls([pr(pv()), rf("README.md")])],
            stop_at("messageEnded", 1),
        )
        .await;
    assert!(ran.results().iter().all(|(o, _)| o == "notRun"));
    ran.stopped("userStopped", "stopped", 1);
}
