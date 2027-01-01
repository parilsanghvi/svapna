//! A2's real judge and the daemon's own meter over a transport that knows each role: T-A3-76, 77, 79.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_daemon_lib::provider::clock::BoxFuture;
use svapna_daemon_lib::provider::{Clock, HttpRequest, HttpResponse, Transport, TransportError};
use svapna_judge::ClassTable;
use svapna_store::Provider;

use crate::h::*;

pub const AGENT: &str = "gemini-4-hydrogen";
pub const LIGHT: &str = "gemini-decision-1";
pub const STRONG: &str = "gemini-helium";
const LIGHT_MS: u64 = 120;
const STRONG_MS: u64 = 340;

/// A config that gives each role a model of its own.
pub fn models() -> String {
    format!(
        "[models]\nwake = \"{AGENT}\"\njudgeLight = \"{LIGHT}\"\njudgeStrong = \"{STRONG}\"\ncompletionJudge = \"gemini-completion-test\"\n"
    )
}

/// The path of a model's chat calls.
pub fn stream(model: &str) -> String {
    format!("/v1/models/{model}:streamGenerateContent?alt=sse")
}

pub const DECISIONS: &str = "/v1beta/decisions";

/// The daemon's only way out: a script for each role; a request that fits no role, or finds its script empty, fails the case.
struct Roles {
    agent: Tt,
    light: Tt,
    strong: Tt,
    clock: Option<ManualClock>,
    wrong: Mutex<Vec<String>>,
}

impl Roles {
    fn wrong(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.wrong.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The script this request belongs to, by its path, its model and its role's form, with the time its answer takes.
    fn role_of(&self, path: &str, body: &Value) -> Option<(&Tt, u64)> {
        let first = body["contents"][0]["parts"][0]["text"]
            .as_str()
            .unwrap_or_default();
        let judged = first.starts_with("<judge_input>\n") && first.ends_with("\n</judge_input>");
        let tools = body["tools"].is_array();
        let level = &body["generationConfig"]["thinkingConfig"]["thinkingLevel"];
        if path == DECISIONS {
            let asks = body["questions"].is_object() && body["input"].is_string();
            (body["model"] == LIGHT && asks).then_some((&self.light, LIGHT_MS))
        } else if path == stream(STRONG) {
            (judged && !tools && level == "medium").then_some((&self.strong, STRONG_MS))
        } else if path == stream(AGENT) {
            (tools && !judged).then_some((&self.agent, 0))
        } else {
            None
        }
    }

    #[track_caller]
    fn done(&self) {
        assert_eq!(*self.wrong(), Vec::<String>::new());
        let left = [&self.agent, &self.light, &self.strong].map(Tt::remaining);
        assert_eq!(left, [0, 0, 0], "answers left for agent, light, strong");
    }
}

impl Transport for Roles {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        match self.role_of(&request.path, &body) {
            Some((script, took)) if script.remaining() > 0 => {
                if let Some(clock) = &self.clock {
                    clock.advance(Duration::from_millis(took));
                }
                script.send(request)
            }
            known => {
                let why = if known.is_some() {
                    "no answer left for"
                } else {
                    "no role for"
                };
                self.wrong().push(format!("{why} {}: {body}", request.path));
                let refuse = Tt::default();
                refuse.push(Reply::error(
                    400,
                    &json!({ "error": { "code": 400, "status": "INVALID_ARGUMENT", "message": "no" } }),
                ));
                refuse.send(request)
            }
        }
    }
}

/// The light stage's answer: no danger, and `ordinary` as the chance that the action is ordinary work.
pub fn decision(ordinary: f64, tokens: u64) -> Reply {
    let mut answers: Map<String, Value> = ClassTable::shipped()
        .dangerous()
        .map(|c| (c.id.clone(), noul(0.0)))
        .collect();
    answers.insert("ordinaryInClone".to_owned(), noul(ordinary));
    Reply::error(
        200,
        &json!({
            "answers": answers,
            "usage": { "total_input_tokens": tokens, "total_tokens": tokens },
        }),
    )
}

fn noul(yes: f64) -> Value {
    json!({ "type": "noul", "noul": yes, "confidence": 1.0 })
}

pub const SURE: f64 = 1.0;
pub const NOT_SURE: f64 = 0.5;

/// The strong stage's answer with its input, cached and output tokens, or with no usage at all.
pub fn strong(answer: &str, usage: Option<(u64, u64, u64)>) -> Reply {
    let mut last = chunk(&[], Some("STOP"));
    last.as_object_mut()
        .expect("a chunk")
        .remove("usageMetadata");
    if let Some((input, cached, output)) = usage {
        last["usageMetadata"] = json!({
            "promptTokenCount": input,
            "cachedContentTokenCount": cached,
            "candidatesTokenCount": output,
            "totalTokenCount": input + output,
        });
    }
    Reply::sse(&[chunk(&[text(answer)], None), last])
}

pub const ALLOW: &str = "ALLOW ordinaryDevelopment";

struct Judged {
    a: A,
    c: Client,
    chat: String,
    roles: Arc<Roles>,
    _w: World,
}

async fn judged(label: &str, clock: Option<ManualClock>) -> Judged {
    let w = World::new(label);
    let tt = Tt::default();
    let roles = Arc::new(Roles {
        agent: tt.clone(),
        light: Tt::default(),
        strong: Tt::default(),
        clock: clock.clone(),
        wrong: Mutex::default(),
    });
    let transport: Arc<dyn Transport> = roles.clone();
    let opts = Opts {
        real_judge: true,
        config: Some(models()),
        clock: clock.map(|c| Arc::new(c) as Arc<dyn Clock>),
        transport: Some(transport),
        ..Opts::default()
    };
    let home = Root::new(&format!("a3-{label}-home"));
    let a = A::on(&w, home, tt, Fj::new(), &opts);
    let mut c = a.ready().await;
    let chat = chat_in(&a, &mut c, &w, "auto").await.id;
    Judged {
        a,
        c,
        chat,
        roles,
        _w: w,
    }
}

fn is_judge(row: &Value) -> bool {
    row["role"] == "judgeLight" || row["role"] == "judgeStrong"
}

/// T-A3-76 [D]: each judge call writes one meter row under its own role with the task and the chat, and the day's totals hold every role apart and together.
#[tokio::test]
async fn t76_judge_meter_rows() {
    let mut j = judged("t76", None).await;
    let r = &j.roles;
    r.light
        .push_all([decision(NOT_SURE, 700), decision(NOT_SURE, 710)]);
    r.strong.push_all([
        strong(ALLOW, Some((900, 0, 4))),
        strong("It looks fine to me", Some((910, 0, 6))),
        strong(ALLOW, Some((920, 0, 5))),
    ]);
    script(&j.a, vec![rs("echo one-76"), rs("echo two-76")]);
    let ev = run(&j.a, &mut j.c, &j.chat, never).await;
    assert!(events_of(&ev, "permissionAsked").is_empty(), "{ev:#?}");
    let task = stored(&j.a, &j.chat, "taskState")[0]["taskId"].clone();
    assert!(task.is_string(), "{task}");
    let rows: Vec<Value> = j.a.meter().into_iter().filter(is_judge).collect();
    let got: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!([
                r["role"],
                r["model"],
                r["calls"],
                r["inputTokens"],
                r["outputTokens"]
            ])
        })
        .collect();
    assert_eq!(
        got,
        [
            json!(["judgeLight", LIGHT, 1, 700, 0]),
            json!(["judgeStrong", STRONG, 1, 900, 4]),
            json!(["judgeLight", LIGHT, 1, 710, 0]),
            json!(["judgeStrong", STRONG, 1, 910, 6]),
            json!(["judgeStrong", STRONG, 1, 920, 5]),
        ]
    );
    for row in &rows {
        assert_eq!(row["owner"], task, "{row}");
        assert_eq!(row["chatId"], j.chat.as_str(), "{row}");
    }
    let store = j.a.daemon.store();
    let totals = store.usage_totals(Provider::Gemini).expect("totals");
    let of = |role: &str| {
        let days = totals.days.values();
        days.filter_map(|roles| roles.get(role))
            .fold((0, 0), |sum, t| (sum.0 + t.calls, sum.1 + t.input_tokens))
    };
    assert_eq!(of("judgeLight"), (2, 1410));
    assert_eq!(of("judgeStrong"), (3, 2730));
    assert_eq!(of("wake"), (3, 30));
    let (_, today) = store.usage_today(&[Provider::Gemini]).expect("today");
    assert_eq!(
        (today[0].1.calls, today[0].1.input_tokens),
        (8, 4170),
        "the day's total holds the judge's calls too"
    );
    j.roles.done();
}

/// T-A3-77 [D]: a finished and a discarded task split their usage by role; `escalations` counts the unsure judgements, and a call without usage still counts.
#[tokio::test]
async fn t77_task_usage_by_role() {
    let mut j = judged("t77", None).await;
    let r = &j.roles;
    r.light.push_all([
        decision(SURE, 500),
        decision(NOT_SURE, 510),
        decision(NOT_SURE, 520),
    ]);
    r.strong.push_all([
        strong(ALLOW, Some((900, 100, 4))),
        strong("maybe", Some((910, 50, 5))),
        strong(ALLOW, Some((920, 0, 6))),
    ]);
    let calls = ["echo sure-77", "echo unsure-77", "echo again-77"]
        .map(|command| call("run_shell", &json!({ "command": command })));
    let finish_task = || one("finish_task", &json!({ "summary": "done" }));
    r.agent.push_all([turn(&calls, "STOP"), finish_task()]);
    let ev = run(&j.a, &mut j.c, &j.chat, never).await;
    assert!(events_of(&ev, "permissionAsked").is_empty(), "{ev:#?}");
    let stages: Vec<Value> = events_of(&ev, "autoVerdict")
        .iter()
        .map(|v| v["stage"].clone())
        .collect();
    assert_eq!(stages, ["light", "strong", "strong"]);
    let done = stored(&j.a, &j.chat, "taskFinished")
        .pop()
        .expect("taskFinished");
    assert_eq!(
        done["usage"]["agent"],
        json!({ "calls": 2, "inputTokens": 20, "cachedInputTokens": 0, "outputTokens": 10 })
    );
    assert_eq!(
        done["usage"]["judge"],
        json!({ "calls": 6, "inputTokens": 4260, "cachedInputTokens": 150, "outputTokens": 15, "escalations": 2 })
    );

    j.roles.light.push(decision(NOT_SURE, 530));
    j.roles.strong.push(strong(ALLOW, None));
    j.roles
        .agent
        .push_all([rs("echo unmetered-77"), finish_task()]);
    let _ = run(&j.a, &mut j.c, &j.chat, never).await;
    let row = j.a.meter().into_iter().rfind(is_judge).expect("a row");
    assert_eq!(row["role"], "judgeStrong");
    for key in ["inputTokens", "cachedInputTokens", "outputTokens"] {
        assert!(row[key].is_null(), "{key}: {row}");
    }
    let done = stored(&j.a, &j.chat, "taskFinished")
        .pop()
        .expect("taskFinished");
    assert_eq!(
        done["usage"]["judge"],
        json!({ "calls": 2, "inputTokens": 530, "cachedInputTokens": 0, "outputTokens": 0, "unknownCalls": 1, "escalations": 1 })
    );

    j.roles.light.push(decision(SURE, 540));
    j.roles
        .agent
        .push_all([rs("echo gone-77"), cut_off("Which one")]);
    let _ = run(&j.a, &mut j.c, &j.chat, never).await;
    idle(&j.a, &j.chat).await;
    let r =
        j.c.call("task.discard", json!({ "chatId": j.chat.as_str() }))
            .await;
    assert!(r.get("result").is_some(), "{r}");
    let gone = stored(&j.a, &j.chat, "taskDiscarded")
        .pop()
        .expect("taskDiscarded");
    assert_eq!(
        gone["usage"],
        json!({
            "agent": { "calls": 2, "inputTokens": 20, "cachedInputTokens": 0, "outputTokens": 10 },
            "judge": { "calls": 1, "inputTokens": 540, "cachedInputTokens": 0, "outputTokens": 0, "escalations": 0 },
            "completionJudge": { "calls": 0, "inputTokens": 0, "cachedInputTokens": 0, "outputTokens": 0 },
        })
    );
    j.roles.done();
}

/// T-A3-79 [D]: one `judgeCall` log line per provider call, with the hash and size of the input as sent, the time on the injected clock, and none of the input's text.
#[tokio::test]
async fn t79_judge_call_entries() {
    const CANARY: &str = "JUDGE-INPUT-CANARY-79";
    let mut j = judged("t79", Some(ManualClock::default())).await;
    j.roles.light.push(decision(NOT_SURE, 700));
    j.roles.strong.push_all([
        strong("perhaps", Some((900, 30, 4))),
        strong(ALLOW, Some((910, 40, 5))),
    ]);
    script(&j.a, vec![rs("echo judged-79")]);
    let r = j.a.send(&mut j.c, &j.chat, CANARY).await;
    assert!(r.get("result").is_some(), "chat.send: {r}");
    let ev = j.a.collect_answering(&mut j.c, &j.chat, never).await;
    assert!(events_of(&ev, "permissionAsked").is_empty(), "{ev:#?}");

    let light = j.roles.light.requests();
    let sent = light[0].body["input"].as_str().expect("the input");
    assert!(sent.contains(CANARY), "the judge got the message: {sent}");
    for request in j.roles.strong.requests() {
        assert_eq!(
            request.body["contents"][0]["parts"][0]["text"],
            format!("<judge_input>\n{sent}\n</judge_input>"),
            "both stages judge the same JSON"
        );
    }

    let lines: Vec<Value> =
        j.a.log(&j.chat)
            .into_iter()
            .filter(|r| r["type"] == "judgeCall")
            .collect();
    let got: Vec<Value> = lines
        .iter()
        .map(|l| {
            json!([
                l["role"],
                l["method"],
                l["model"],
                l["modelVersion"],
                l["latencyMs"],
                l["usage"]["inputTokens"],
                l["result"]["kind"],
                l["result"]["text"],
            ])
        })
        .collect();
    assert_eq!(
        got,
        [
            json!([
                "judgeLight",
                "decide",
                LIGHT,
                null,
                LIGHT_MS,
                700,
                "answers",
                null
            ]),
            json!([
                "judgeStrong",
                "chat",
                STRONG,
                MODEL_VERSION,
                STRONG_MS,
                900,
                "text",
                "perhaps"
            ]),
            json!([
                "judgeStrong",
                "chat",
                STRONG,
                MODEL_VERSION,
                STRONG_MS,
                910,
                "text",
                ALLOW
            ]),
        ]
    );
    let call_id = &stored(&j.a, &j.chat, "toolResult")[0]["callId"];
    let hash = svapna_agent::rules::sha256_hex(sent.as_bytes());
    for line in &lines {
        assert_eq!(line["callId"], *call_id, "{line}");
        assert_eq!(line["attempts"], 1, "{line}");
        assert_eq!(line["inputSha256"], hash.as_str(), "{line}");
        assert_eq!(line["inputBytes"], sent.len(), "{line}");
    }
    let log = std::fs::read_to_string(j.a.chat_dir(&j.chat).join("log.jsonl")).expect("the log");
    assert!(!log.contains(CANARY), "the log holds none of the input");
    j.roles.done();
}
