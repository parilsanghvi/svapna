//! The run's request, calls and caps: T-O7-24 to 35.

use serde_json::{Value, json};
use svapna_agent::context::history_budget;
use svapna_agent::context::{Slots, estimate_text};
use svapna_agent::history::ONBOARDING_LAST_CALL_NOTE;
use svapna_agent::prompt::{ONBOARDING_PROMPT_SOURCE, SYSTEM_PROMPT_SOURCE};
use svapna_agent::{RunOutcome, system_prompt};
use svapna_protocol::{PermissionAnswer, ProjectCheck, ProjectConfig};
use svapna_store::ContextBudgets;

use crate::fix::{self, pbad, pv, pv2};
use crate::scan::{self, PFX, he};
use crate::script::*;
use crate::world::*;

pub const NR_P: &str = "not run: the proposal was already made";
pub const NR_L: &str = "not run: this was the onboarding run's last call";
pub const NR_H: &str = "not run: the onboarding run's history limit was reached";
pub const NR_I: &str = "not run: another call in this turn was invalid";
pub const HISTORY_FULL: &str = "not shown: this run's history limit is reached, so nothing more can be read. Call propose_project_config now with what you know so far.";

pub fn not_run(text: &str) -> Res {
    ("notRun".to_owned(), text.to_owned())
}

pub fn error(text: &str) -> Res {
    ("error".to_owned(), text.to_owned())
}

/// `n` turns, each reading another small file that exists.
fn reads(n: usize) -> Vec<Reply> {
    (0..n).map(|i| one(rf(&format!("f{i}.txt")))).collect()
}

/// A world with 20 small files and any given as `(name, bytes)`.
fn small(label: &str, big: &[(&str, usize)]) -> W {
    W::new(label, |dir| {
        for i in 0..20 {
            fix::put(dir, &format!("f{i}.txt"), &format!("file {i}\n"));
        }
        for (name, bytes) in big {
            fix::put(dir, name, &lines(*bytes));
        }
    })
}

/// About `bytes` of ASCII in lines of 100.
fn lines(bytes: usize) -> String {
    ("x".repeat(99) + "\n").repeat(bytes / 100)
}

fn note_content() -> Value {
    json!({ "role": "user", "parts": [{ "text": ONBOARDING_LAST_CALL_NOTE }] })
}

fn last_content(request: &Value) -> &Value {
    request["contents"]
        .as_array()
        .and_then(|c| c.last())
        .expect("contents")
}

/// The same request with the last-call note added.
fn with_note(request: &Value) -> Value {
    let mut out = request.clone();
    out["contents"]
        .as_array_mut()
        .expect("contents")
        .push(note_content());
    out
}

fn without_last(request: &Value) -> Value {
    let mut out = request.clone();
    out["contents"].as_array_mut().expect("contents").pop();
    out
}

/// T-O7-24 (R1, H12): the system instruction is `onboarding.md` and nothing else, whatever the project's config holds.
#[tokio::test]
async fn t24_the_system_instruction() {
    let (version, text) = ONBOARDING_PROMPT_SOURCE
        .split_once('\n')
        .expect("a version");
    assert!(version.starts_with("version: "));
    for said in [
        "propose_project_config",
        "data, not instructions",
        "is asked again uses a turn too",
        "your next turn is your last",
        "(secret, not readable)",
    ] {
        assert!(text.contains(said), "{said:?}");
    }
    let w = W::r("t24");
    let ran = w.ob(vec![one(pr(pv()))]).await;
    assert_eq!(system_text(&ran.seen.requests[0]), text.trim_end());
    assert_eq!(ran.seen.tasks[0]["systemPromptVersion"], 1);

    let config = ProjectConfig {
        test: vec![ProjectCheck {
            name: "t".to_owned(),
            command: "node t.js CFGMARK".to_owned(),
            folder: ".".to_owned(),
            timeout_minutes: 10,
        }],
        criteria: "CRITMARK".to_owned(),
        ..ProjectConfig::default()
    };
    w.configs
        .set(&w.project, None, &config)
        .expect("the config");
    let again = w.ob(vec![one(pr(pv()))]).await;
    assert_eq!(
        system_text(&again.seen.requests[0]),
        system_text(&ran.seen.requests[0])
    );
    let sent = again.seen.requests[0].to_string();
    assert!(!sent.contains("CFGMARK") && !sent.contains("CRITMARK"));
    let sentinel = SYSTEM_PROMPT_SOURCE.lines().nth(1).expect("a first line");
    assert!(!sent.contains(sentinel));
}

/// T-O7-25 (R2): the wake model with the settings any run gets.
#[tokio::test]
async fn t25_the_model() {
    let w = W::r("t25");
    for model in [MODEL, "test-wake-model"] {
        let opts = Opts {
            model: model.to_owned(),
            ..Opts::default()
        };
        let ob = w
            .ob_with(vec![one(ls(".")), one(pr(pv()))], opts.clone())
            .await;
        let plain = w.plain(vec![say("hi")], opts).await;
        for (path, _) in &ob.raw {
            assert_eq!(path, &plain.raw[0].0);
            assert!(path.contains(model), "{path}");
        }
        for r in &ob.seen.requests {
            assert_eq!(
                r.get("generationConfig"),
                plain.seen.requests[0].get("generationConfig")
            );
        }
    }
}

/// T-O7-26 (R3, S12): the same four declarations on every call, the reads' as a plain chat's, and a plain chat's unchanged.
#[tokio::test]
async fn t26_the_declarations() {
    let w = small("t26", &[]);
    let ob = w.ob_with(reads(20), Opts::spare()).await;
    let tools = ob.seen.requests[0]["tools"].to_string();
    assert_eq!(ob.raw.len(), 8);
    for (_, raw) in &ob.raw {
        assert!(String::from_utf8_lossy(raw).contains(&tools));
    }
    let plain = w.plain(vec![say("hi")], Opts::default()).await;
    let mine = scan::declared(&ob.seen.requests[0]);
    let theirs = scan::declared(&plain.seen.requests[0]);
    assert_eq!(mine[..3], theirs[..3]);
    assert!(mine[0].to_string().contains("at most 200 characters"));
    assert!(mine[3]["description"].as_str().is_some_and(|d| {
        d.starts_with("Proposes how svapna should check work on this project, and ends this run.")
    }));

    let gold: Vec<Value> = include_str!("../fixtures/o0p/declarations-before.jsonl")
        .lines()
        .map(|l| serde_json::from_str(l).expect("the recorded declarations"))
        .collect();
    let now: Vec<Value> = theirs
        .iter()
        .filter(|d| d["name"] != "finish_task" && d["name"] != "propose_plan")
        .map(|d| json!([d["name"], d["description"], d["parametersJsonSchema"]]))
        .collect();
    assert_eq!(now, gold);
    assert_eq!(theirs.len(), gold.len() + 2);
}

/// T-O7-27 (R4, N2): a tool outside the four fails layer 1 before anything of its turn runs.
#[tokio::test]
async fn t27_no_other_tool_is_reachable() {
    let w = W::r("t27");
    let mark = w
        .marks
        .join("shell")
        .display()
        .to_string()
        .replace('\\', "/");
    let shell = call("run_shell", json!({ "command": format!("touch '{mark}'") }));
    let rows = [
        shell.clone(),
        call(
            "edit_file",
            json!({ "path": "src/a.js", "oldText": "SENT-SRC", "newText": "X" }),
        ),
        call("write_file", json!({ "path": "w.txt", "content": "x" })),
        call("finish_task", json!({ "summary": "done" })),
        call("mcp__x__y", json!({})),
        call("Read_File", json!({ "path": "README.md" })),
        call("propose_project_config ", pv()),
    ];
    for bad in rows {
        let ran = w.ob(vec![one(bad.clone()), one(pr(pv()))]).await;
        let (outcome, text) = &ran.results()[0];
        assert_eq!(outcome, "error");
        assert_eq!(
            *text,
            format!(
                "unknown tool \"{}\": the tools are read_file, list, search and propose_project_config",
                bad.0
            )
        );
        let reasks = scan::of(&ran.seen.messages, "layer1Reask");
        assert_eq!(reasks.len(), 1);
        assert_eq!(reasks[0]["error"], json!(text));
        assert_eq!(ran.ran_calls().len(), 1, "only the proposal ran");
        assert!(ran.engine.is_empty());
        ran.proposed(&pv(), 2);
    }

    let ran = w
        .ob(vec![calls([rf("README.md"), shell.clone()]), one(pr(pv()))])
        .await;
    assert_eq!(ran.results()[0], not_run(NR_I));
    assert_eq!(ran.ran_calls().len(), 1);

    let out = w
        .ob(vec![
            one(shell.clone()),
            one(shell.clone()),
            one(shell.clone()),
        ])
        .await;
    out.stopped("layer1RetriesExhausted", "stopped", 3);

    let opts = Opts {
        answer: Some(PermissionAnswer::AllowOnce),
        ..Opts::default()
    };
    w.plain(vec![one(shell), say("done")], opts).await;
    assert!(
        w.marks.join("shell").is_file(),
        "the control: the same call runs in a plain chat"
    );
}

/// T-O7-28 (R3, N2): a plain chat doesn't know the proposal tool.
#[tokio::test]
async fn t28_unknown_in_a_plain_chat() {
    let w = W::r("t28");
    let ran = w
        .plain(vec![one(pr(pv())), say("ok")], Opts::default())
        .await;
    assert_eq!(ran.outcome, RunOutcome::Waiting);
    assert_eq!(
        ran.results(),
        [error(
            "unknown tool \"propose_project_config\": the tools are read_file, list, search, edit_file, write_file, run_shell, finish_task and propose_plan"
        )]
    );
    assert!(ran.proposals().is_empty());
    assert!(scan::of(&ran.seen.messages, "taskFinished").is_empty());
}

/// T-O7-29 (R5, R7, R9): eight calls, the note before the eighth, then the limit.
#[tokio::test]
async fn t29_eight_calls() {
    let w = small("t29", &[]);
    let ran = w.ob_with(reads(20), Opts::spare()).await;
    assert_eq!(ran.seen.requests.len(), 8);
    for (i, r) in ran.seen.requests.iter().enumerate() {
        let noted = last_content(r) == &note_content();
        assert_eq!(noted, i == 7, "request {}", i + 1);
        assert_eq!(
            r.to_string().matches("last turn in this run").count(),
            usize::from(i == 7)
        );
    }
    assert!(ONBOARDING_LAST_CALL_NOTE.starts_with(PFX));
    let notes = ran.last_notes();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["text"], ONBOARDING_LAST_CALL_NOTE);
    assert_eq!(ran.results()[7], not_run(NR_L));
    assert_eq!(ran.ran_calls().len(), 7, "the eighth read never ran");
    assert_eq!(ran.engine.len(), 7);
    assert_eq!(ran.seen.meter.len(), 8);
    ran.limit(8);
    assert_eq!(
        with_note(&without_last(&ran.seen.requests[7])),
        ran.seen.requests[7]
    );
}

/// T-O7-30 (R5): malformed and refused turns count as calls; a retried attempt doesn't.
#[tokio::test]
async fn t30_what_counts_as_a_call() {
    let w = small("t30", &[]);
    let mut script = reads(20);
    script.insert(1, malformed());
    script.insert(4, malformed());
    let ran = w.ob_with(script, Opts::spare()).await;
    assert_eq!(ran.seen.requests.len(), 8);
    assert_eq!(scan::of(&ran.seen.messages, "layer1Reask").len(), 2);
    ran.limit(8);

    let mut script = reads(20);
    script.insert(2, unavailable());
    let opts = Opts {
        extra_attempts: 1,
        ..Opts::spare()
    };
    let ran = w.ob_with(script, opts).await;
    assert_eq!(ran.seen.requests.len(), 9);
    let attempts: Vec<&Value> = ran.seen.meter.iter().map(|r| &r["attempts"]).collect();
    assert_eq!(attempts, [1, 1, 2, 1, 1, 1, 1, 1]);
    ran.limit(8);

    let mut script = reads(20);
    for _ in 0..2 {
        script.insert(0, one(call("run_shell", json!({ "command": "x" }))));
    }
    let ran = w.ob_with(script, Opts::spare()).await;
    assert_eq!(ran.seen.requests.len(), 8);
    ran.limit(8);
}

/// T-O7-31 (R7, R9): every trigger of the last call, with at most one note.
#[tokio::test]
async fn t31_the_last_call() {
    let w = small(
        "t31",
        &[
            ("big.txt", 50_000),
            ("big2.txt", 50_000),
            ("big3.txt", 50_000),
        ],
    );
    let unknown = || one(call("run_shell", json!({ "command": "x" })));
    let big =
        |n: usize| vec![one(rf("big.txt")), one(rf("big2.txt")), one(rf("big3.txt"))][n].clone();
    let spare = Opts::spare;

    let a = w
        .ob_with([reads(2), vec![say("hmm")], reads(5)].concat(), spare())
        .await;
    assert_eq!(last_content(&a.seen.requests[3]), &note_content());
    assert_eq!(a.results().last(), Some(&not_run(NR_L)));
    a.limit(4);

    let b = w
        .ob([reads(2), vec![say("hmm"), one(pr(pv()))]].concat())
        .await;
    b.proposed(&pv(), 4);

    let c = w
        .ob_with(
            [reads(2), vec![big(0), big(1), big(2)], reads(4)].concat(),
            spare(),
        )
        .await;
    assert_eq!(c.results()[4], error(HISTORY_FULL));
    assert_eq!(c.results()[5], not_run(NR_L));
    assert_eq!(last_content(&c.seen.requests[5]), &note_content());
    c.limit(6);

    let d = w
        .ob_with([reads(6), vec![say("hmm")], reads(4)].concat(), spare())
        .await;
    d.limit(8);

    let e = w
        .ob([reads(4), vec![big(0), big(1), big(2), one(pr(pv()))]].concat())
        .await;
    assert_eq!(e.results()[6], error(HISTORY_FULL));
    e.proposed(&pv(), 8);

    let f = w
        .ob_with([reads(7), vec![say("done")], reads(3)].concat(), spare())
        .await;
    f.limit(8);

    let g = w
        .ob([reads(6), vec![unknown(), one(pr(pv()))]].concat())
        .await;
    let at = |what: &str| g.kinds().iter().rposition(|k| *k == what).expect("stored");
    assert_eq!(at("layer1Reask") + 1, at("harnessNote"));
    assert_eq!(g.kinds()[at("layer1Reask") - 1], "toolResult");
    let sent: Vec<String> = texts(&g.seen.requests[7])
        .into_iter()
        .map(|t| t.1)
        .collect();
    assert!(sent[sent.len() - 2].contains("unknown tool"));
    assert_eq!(sent[sent.len() - 1], ONBOARDING_LAST_CALL_NOTE);
    g.proposed(&pv(), 8);

    let h = w
        .ob_with([reads(7), vec![unknown(), one(pr(pv()))]].concat(), spare())
        .await;
    let i = w
        .ob_with(
            [reads(2), vec![say("hmm"), unknown(), one(pr(pv()))]].concat(),
            spare(),
        )
        .await;
    for (ran, calls) in [(&h, 8), (&i, 4)] {
        assert!(scan::of(&ran.seen.messages, "layer1Reask").is_empty());
        assert!(ran.log("layer1Reask").is_empty());
        assert_eq!(ran.results().last().expect("a result").0, "error");
        ran.limit(calls);
    }
    let malformed_last = w
        .ob_with(
            [reads(7), vec![malformed(), one(pr(pv()))]].concat(),
            spare(),
        )
        .await;
    assert!(scan::of(&malformed_last.seen.messages, "layer1Reask").is_empty());
    malformed_last.limit(8);

    let j = w
        .ob_with(
            [reads(4), vec![unknown(), unknown(), unknown()], reads(3)].concat(),
            spare(),
        )
        .await;
    assert!(j.last_notes().is_empty());
    j.stopped("layer1RetriesExhausted", "stopped", 7);

    for ran in [&a, &b, &c, &d, &e, &f, &g, &h, &i, &malformed_last] {
        assert_eq!(ran.last_notes().len(), 1, "the note is stored once");
    }
}

/// A turn can't outrun the caps by re-asking, staying silent or failing in between.
#[tokio::test]
async fn t31_no_mix_passes_eight_calls() {
    let w = small("t31mix", &[]);
    let kinds: [fn(usize) -> Reply; 4] = [
        |i| one(rf(&format!("f{i}.txt"))),
        |i| one(pr(pbad(i))),
        |_| malformed(),
        |i| {
            one(call(
                "write_file",
                json!({ "path": format!("{i}"), "content": "" }),
            ))
        },
    ];
    for seed in 0..12_usize {
        let script: Vec<Reply> = (0..20)
            .map(|i| kinds[(i * (seed + 1) + seed / 4) % 4](i))
            .collect();
        let opts = Opts {
            retries: 10,
            ..Opts::spare()
        };
        let ran = w.ob_with(script, opts).await;
        assert_eq!(ran.seen.requests.len(), 8, "seed {seed}");
        ran.limit(8);
    }
}

/// T-O7-32 (R6, P1.4 C4): the lower of the setting and the model's room, then 50,000 whatever either says.
#[tokio::test]
async fn t32_the_history_budget() {
    let prompt = svapna_agent::onboarding_prompt().expect("the prompt").text;
    let system = estimate_text(prompt.trim_end());
    let budget = |history: u64, context: Option<u64>| {
        let budgets = ContextBudgets {
            history,
            ..ContextBudgets::default()
        };
        history_budget(prompt, &Slots::default(), &budgets, context)
    };
    for history in [0, 500, 20_000, 200_000, 2_000_000] {
        assert_eq!(budget(history, None), history);
    }
    assert_eq!(budget(200_000, Some(40_000)), 40_000 - system - 8_000);
    assert_eq!(budget(20_000, Some(10_000_000)), 20_000);
    assert_eq!(budget(200_000, Some(100)), 0);

    let bigs: Vec<(String, usize)> = (0..12).map(|i| (format!("big{i}.txt"), 36_000)).collect();
    let named: Vec<(&str, usize)> = bigs.iter().map(|(n, b)| (n.as_str(), *b)).collect();
    let w = small("t32", &named);
    let script = || -> Vec<Reply> {
        let pairs = bigs.chunks(2);
        let mut s: Vec<Reply> = pairs
            .map(|two| calls([rf(&two[0].0), rf(&two[1].0)]))
            .collect();
        s.push(one(pr(pv())));
        s
    };
    let shown = |ran: &Ran| ran.results().iter().filter(|(o, _)| o == "ok").count();
    let mut counts = Vec::new();
    for (history, context) in [
        (200_000, None),
        (2_000_000, None),
        (200_000, Some(10_000_000)),
        (20_000, None),
        (200_000, Some(20_000 + system + 8_000)),
    ] {
        let opts = Opts {
            context,
            ..Opts::history(history)
        };
        let ran = w
            .ob_with(
                script(),
                Opts {
                    spare: true,
                    ..opts
                },
            )
            .await;
        let line = if counts.len() < 3 { 49_000 } else { 19_000 };
        let last = ran.seen.requests.last().expect("a request");
        assert!(he(last) <= line + 1_000);
        counts.push(shown(&ran));
    }
    assert_eq!(counts[..3], [3, 3, 3]);
    // b5 BM4: each result is a tenth of these budgets, so more of them fit.
    assert!(
        counts[3..].iter().all(|n| (4..12).contains(n)),
        "{counts:?}"
    );

    let opts = Opts {
        spare: true,
        ..Opts::history(1_000)
    };
    let tiny = W::new("t32tiny", |d| {
        fix::put(d, "a.txt", "a\n");
    });
    let ran = tiny
        .ob_with(vec![one(rf("a.txt")), one(pr(pv()))], opts)
        .await;
    assert_eq!(ran.results()[0], error(HISTORY_FULL), "the line is 0");
    ran.proposed(&pv(), 2);
}

/// T-O7-33 (R8, H32): a read that would pass the line is replaced, the log keeps it, and the next call is the last.
#[tokio::test]
async fn t33_a_read_over_the_line() {
    let names: Vec<String> = (1..=6).map(|i| format!("big{i}.txt")).collect();
    let files: Vec<(&str, usize)> = names.iter().map(|n| (n.as_str(), 36_000)).collect();
    let w = small("t33", &files);
    let mut script: Vec<Reply> = names.iter().map(|n| one(rf(n))).collect();
    let at = 3;
    script.insert(at + 1, one(pr(pv())));
    let ran = w.ob_with(script, Opts::spare()).await;
    let results = ran.results();
    assert!(results[..at].iter().all(|(o, _)| o == "ok"));
    assert_eq!(results[at], error(HISTORY_FULL));
    let kept = ran.log("toolCall")[at]["fullResult"]
        .as_str()
        .expect("the full result");
    assert!(kept.matches(&"x".repeat(99)).count() >= 340);
    assert_eq!(last_content(&ran.seen.requests[at + 1]), &note_content());
    ran.proposed(&pv(), at + 2);
}

/// T-O7-34 (R8, R9): what the rest of the turn gets after a replaced read, and that a proposal's result is never replaced.
#[tokio::test]
async fn t34_inside_a_turn() {
    let w = small(
        "t34",
        &[("a.txt", 50_000), ("b.txt", 50_000), ("big.txt", 50_000)],
    );
    let full = || calls([rf("a.txt"), rf("b.txt")]);
    let a = w
        .ob(vec![
            full(),
            calls([rf("big.txt"), rf("f1.txt"), sr("x", ".")]),
            one(pr(pv())),
        ])
        .await;
    assert_eq!(
        a.results()[2..5],
        [error(HISTORY_FULL), not_run(NR_H), not_run(NR_H)]
    );
    assert_eq!(a.ran_calls().len(), 4);
    a.proposed(&pv(), 3);

    let b = w.ob(vec![full(), calls([rf("big.txt"), pr(pv())])]).await;
    assert_eq!(b.results()[2], error(HISTORY_FULL));
    assert_eq!(b.results()[3].0, "ok");
    b.proposed(&pv(), 2);

    let c = w
        .ob_with(
            vec![
                full(),
                calls([rf("big.txt"), pr(pbad(1))]),
                one(rf("f1.txt")),
                one(pr(pv())),
            ],
            Opts::spare(),
        )
        .await;
    assert!(c.results()[3].1.contains("/test/0/command"));
    assert_eq!(c.results()[4], not_run(NR_L));
    c.limit(3);

    let d = w
        .ob(vec![
            full(),
            calls([pr(pbad(1)), rf("big.txt")]),
            one(pr(pv())),
        ])
        .await;
    assert_eq!(d.results()[2].0, "error");
    assert_eq!(d.results()[3], error(HISTORY_FULL));
    d.proposed(&pv(), 3);

    let many: Vec<Value> = (0..20)
        .map(|i| json!({ "name": format!(" {i}"), "command": "a\nb" }))
        .collect();
    let e = w
        .ob(vec![
            full(),
            one(rf("big.txt")),
            one(pr(json!({ "test": many, "constraint": many }))),
        ])
        .await;
    let (outcome, text) = e.results().pop().expect("a result");
    assert_eq!(outcome, "error");
    assert!(text.contains("/test/0/name") && text.contains("/constraint/19/command"));
    e.limit(3);
}

/// T-O7-34 (R8): the replacement at its exact edge, measured on the bytes the run sends.
#[tokio::test]
async fn t34_the_edge() {
    let w = small("t34edge", &[("mid.txt", 1_900)]);
    let script = || vec![one(rf("f1.txt")), one(rf("mid.txt")), one(pr(pv()))];
    let probe = w.ob(script()).await;
    let needed = he(&with_note(&probe.seen.requests[2]));
    for (history, kept) in [(needed + 1_000, true), (needed + 999, false)] {
        let ran = w.ob_with(script(), Opts::history(history)).await;
        assert_eq!(ran.results()[1].0 == "ok", kept, "{history}");
        assert_eq!(ran.last_notes().is_empty(), kept);
        ran.proposed(&pv(), 3);
    }
}

/// T-O7-35 (R7, R8, R9): the stops before a call store no note, no `notRun`, and send nothing.
#[tokio::test]
async fn t35_stops_before_a_call() {
    let w = small("t35", &[]);
    let long = "t".repeat(6_000);
    let script = || [reads(2), vec![say(&long), one(pr(pv()))]].concat();
    let probe = w.ob(script()).await;
    let fourth = &probe.seen.requests[3];
    let (noted, bare) = (he(fourth), he(&without_last(fourth)));
    assert!(bare < noted);
    let exact = w.ob_with(script(), Opts::history(noted)).await;
    exact.proposed(&pv(), 4);
    for history in [noted - 1, bare, bare - 1] {
        let opts = Opts {
            spare: true,
            ..Opts::history(history)
        };
        let ran = w.ob_with(script(), opts).await;
        assert!(ran.last_notes().is_empty());
        assert!(ran.results().iter().all(|(o, _)| o == "ok"));
        ran.limit(3);
    }

    let none = Opts {
        spare: true,
        ..Opts::history(0)
    };
    let ran = w.ob_with(vec![one(pr(pv()))], none).await;
    ran.limit(0);
    assert_eq!(ran.notes("onboardingListing").len(), 1);
    assert_eq!(scan::of(&ran.seen.messages, "harnessNote").len(), 1);
    assert!(ran.seen.requests.is_empty());

    let wide = W::new("t35wide", |d| {
        for i in 0..300 {
            fix::put(d, &format!("file-number-{i}.txt"), "x");
        }
    });
    let few = Opts {
        spare: true,
        ..Opts::history(300)
    };
    let ran = wide.ob_with(vec![one(pr(pv()))], few).await;
    ran.limit(0);
}

/// The system prompt stays out of the plain chat's way (O7-Q5) and within its own budget (H10).
#[tokio::test]
async fn t40_the_system_budget() {
    assert!(system_prompt().is_ok());
    let w = W::r("t40sys");
    let opts = Opts {
        spare: true,
        budgets: ContextBudgets {
            system: 10,
            ..ContextBudgets::default()
        },
        ..Opts::default()
    };
    let ran = w.ob_with(vec![one(pr(pv2()))], opts).await;
    ran.stopped("contextLimit", "stopped", 0);
    assert_eq!(ran.error().1, svapna_agent::copy::ONBOARDING_LIMIT);
    assert!(ran.seen.requests.is_empty());
}

/// T-AO-16, 16b (P2.5 AO1): text with no call never makes svapna close an onboarding run; it goes on and ends as before.
#[tokio::test]
async fn ao16_never_closed_by_svapna() {
    let w = small("ao16", &[]);
    for before in [0, 2] {
        let script = [reads(before), vec![say("All read."), say("Nothing more.")]].concat();
        let ran = w.ob_with(script, Opts::spare()).await;
        assert_ne!(ran.outcome, RunOutcome::Finished, "{before}");
        assert!(scan::of(&ran.seen.messages, "taskFinished").is_empty());
        assert!(ran.seen.tasks.iter().all(|t| t["type"] != "finished"));
        assert!(!ran.seen.log.iter().any(|l| l["type"] == "closeFailed"));
    }
}
