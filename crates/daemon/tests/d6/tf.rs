//! TF: the transport of a daemon that dreams. A dream's question is answered from a script on FC and logged, anything else goes to the tasks' own transport; and TRUE, what a night has cost by that log alone.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_provider::ResponseBody;
use svapna_provider::clock::BoxFuture;

use crate::fc::{Fc, label, night};
use crate::lab::MARK;
use crate::support::Tt;

/// How a dream's request is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A {
    /// The standard answer after this many seconds.
    Good(u64),
    /// This HTTP status at once.
    Status(u16),
}

/// One HTTP request of a dream as TF saw it.
#[derive(Debug, Clone)]
pub struct Seen {
    pub at: String,
    pub night: String,
    pub key: String,
    /// The provider's key it carried.
    pub api: String,
    /// Where it went, the model's name included.
    pub path: String,
    pub count: bool,
    pub reserved: u64,
    pub cost: u64,
    /// Whether the user's yes held when it was sent.
    pub allowed: bool,
    /// Whether the daemon dropped the connection before its answer.
    pub dropped: bool,
}

struct State {
    seen: Vec<Seen>,
    /// The body of each of them.
    bodies: Vec<String>,
    answers: HashMap<String, VecDeque<A>>,
    /// Every request without an answer of its own.
    all: A,
    count_takes: u64,
    allowed: bool,
    in_flight: usize,
    overlapped: bool,
}

#[derive(Clone)]
pub struct Tf {
    pub tt: Tt,
    fc: Fc,
    state: Arc<Mutex<State>>,
}

struct Body(Option<Vec<u8>>);

impl ResponseBody for Body {
    fn next_chunk(&mut self) -> BoxFuture<'_, Result<Option<Vec<u8>>, TransportError>> {
        let chunk = self.0.take();
        Box::pin(async move { Ok(chunk) })
    }
}

/// A connection that is open.
struct Open {
    tf: Tf,
    index: usize,
    done: bool,
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut state = self.tf.state();
        state.in_flight -= 1;
        let seen = state.seen.get_mut(self.index).filter(|_| !self.done);
        if let Some(seen) = seen {
            seen.dropped = true;
            seen.cost = seen.reserved;
        }
    }
}

/// The input and output of a standard call's answer, and its output limit.
pub fn standard(key: &str) -> (u64, u64, u64) {
    match key {
        "r1" => (18_000, 9_000, 16_000),
        "r2" => (20_000, 10_000, 16_000),
        "r3" => (19_000, 5_000, 16_000),
        "r4" => (5_000, 2_000, 16_000),
        "g1" | "g2" => (4_000, 1_000, 8_000),
        "n1" => (500, 100, 16_000),
        "d1" | "d2" => (2_000, 500, 8_000),
        _ if key.starts_with('a') => (3_000, 4_000, 8_000),
        _ if key.starts_with('s') => (4_500, 3_500, 8_000),
        _ if key.starts_with('v') => (6_000, 5_000, 8_000),
        _ => panic!("no standard call: {key}"),
    }
}

fn word(text: &str, name: &str) -> String {
    let after = text.split_once(name).expect("a question of the script").1;
    let end = after.find([' ', '"', '\\']).unwrap_or(after.len());
    after[..end].to_owned()
}

fn respond(status: u16, body: String) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: Box::new(Body(Some(body.into_bytes()))),
    }
}

/// What each role of a debate says, which the validator then accepts for the newest source, or rejects.
fn in_debate(body: &Value, is_accepted: bool) -> Value {
    let own = body["contents"][0]["parts"][1]["text"].as_str();
    let own = own.expect("a role's text");
    let is_by = |role: &str| own.starts_with(&format!("You are the {role}."));
    let argument = format!("{MARK} argument");
    if is_by("ADVOCATE") {
        let memory = json!({
            "kind": "preference", "scope": "project", "title": "A rule",
            "summary": "A rule.", "open_when": "When it matters.", "body": "A rule.",
        });
        json!({ "memory": memory, "argument": argument })
    } else if is_by("SKEPTIC") {
        json!({ "argument": argument })
    } else {
        assert!(is_by("VALIDATOR"), "{own}");
        let (verdict, reason) = if is_accepted {
            ("accept", "none")
        } else {
            ("reject", "not_useful")
        };
        let cited = json!([{ "message": "s1", "quote": format!("{MARK} second") }]);
        json!({
            "verdict": verdict, "reason_code": reason, "memory": null,
            "standing_rule": false, "reply_supported": false, "everywhere": false,
            "action_habit": false, "contradicts": [],
            "citations": if is_accepted { cited } else { json!([]) },
        })
    }
}

/// Everything new that a real dream wants sorted, as one group.
fn as_one_group(body: &Value) -> Value {
    let asked = body["contents"].to_string();
    let names = (1..).map(|n| format!("n{n}"));
    let is_there = |name: &String| asked.contains(&format!("{name} | "));
    let names: Vec<String> = names.take_while(is_there).collect();
    json!({ "groups": [names], "contradicts": [] })
}

fn answer(key: &str, tier: &str, body: &Value) -> String {
    let (input, output, _) = standard(key);
    // The question of a real dream, whose answer finds nothing.
    let text = if key == "n1" {
        json!({ "observations": [], "bad_tasks": [], "answers": [] }).to_string()
    } else if key.starts_with('d') {
        in_debate(body, key == "d2").to_string()
    } else if key == "g2" {
        as_one_group(body).to_string()
    } else {
        format!("{MARK} answer")
    };
    let chunk = json!({
        "candidates": [{
            "content": { "parts": [{ "text": text }], "role": "model" },
            "finishReason": "STOP", "index": 0,
        }],
        "usageMetadata": {
            "promptTokenCount": input, "candidatesTokenCount": output,
            "totalTokenCount": input + output, "serviceTier": tier,
        },
    });
    format!("data: {chunk}\r\n\r\n")
}

impl Tf {
    pub fn new(fc: &Fc) -> Self {
        let state = State {
            seen: Vec::new(),
            bodies: Vec::new(),
            answers: HashMap::new(),
            all: A::Good(120),
            count_takes: 0,
            allowed: true,
            in_flight: 0,
            overlapped: false,
        };
        Self {
            tt: Tt::default(),
            fc: fc.clone(),
            state: Arc::new(Mutex::new(state)),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next answers to this question.
    pub fn script(&self, key: &str, answers: impl IntoIterator<Item = A>) {
        let mut state = self.state();
        state
            .answers
            .entry(key.to_owned())
            .or_default()
            .extend(answers);
    }

    /// The answer to every question without one of its own.
    pub fn always(&self, answer: A) {
        self.state().all = answer;
    }

    /// Each count is answered after this many seconds.
    pub fn count_takes(&self, seconds: u64) {
        self.state().count_takes = seconds;
    }

    /// Whether dreams may send at all from here on (YES).
    pub fn allow(&self, allowed: bool) {
        self.state().allowed = allowed;
    }

    /// Everything a dream sent, counts included.
    pub fn all(&self) -> Vec<Seen> {
        self.state().seen.clone()
    }

    /// The bodies of all of that, one after the other.
    pub fn bodies(&self) -> Vec<String> {
        self.state().bodies.clone()
    }

    pub fn requests(&self) -> Vec<Seen> {
        let mut all = self.all();
        all.retain(|seen| !seen.count);
        all
    }

    /// Each request as `r1 22 22:05:00`.
    pub fn sent(&self) -> Vec<String> {
        let all = self.requests().into_iter();
        all.map(|seen| format!("{} {}", seen.key, seen.at))
            .collect()
    }

    pub fn keys(&self) -> Vec<String> {
        self.requests().into_iter().map(|seen| seen.key).collect()
    }

    pub fn times(&self, key: &str) -> usize {
        self.keys().iter().filter(|seen| *seen == key).count()
    }

    /// Forgets what was sent after the first `len`, by a daemon that was dead by then.
    pub fn cut_at(&self, len: usize) {
        self.state().seen.truncate(len);
    }

    pub fn in_flight(&self) -> usize {
        self.state().in_flight
    }

    /// TRUE.
    pub fn cost(&self, night: &str) -> u64 {
        let all = self.requests().into_iter();
        all.filter(|seen| seen.night == night)
            .map(|seen| seen.cost)
            .sum()
    }

    /// YES, CAP and ONE.
    #[track_caller]
    pub fn check(&self, cap: u64) {
        assert!(!self.state().overlapped, "two requests at once");
        for seen in self.all() {
            assert!(seen.allowed, "sent without a yes: {seen:?}");
            let cost = self.cost(&seen.night);
            assert!(cost <= cap, "{}: {cost}", seen.night);
        }
    }

    fn see(&self, request: &HttpRequest) -> (Seen, A) {
        let text = String::from_utf8_lossy(&request.body).into_owned();
        let key = word(&text, "key=");
        let input: u64 = word(&text, "tokens=").parse().expect("a number");
        let count = request.path.contains(":countTokens");
        let now = self.fc.wall();
        let (_, output, limit) = standard(&key);
        let mut state = self.state();
        state.overlapped |= state.in_flight > 0;
        state.in_flight += 1;
        let how = if count {
            A::Good(state.count_takes)
        } else {
            let own = state.answers.get_mut(&key).and_then(VecDeque::pop_front);
            own.unwrap_or(state.all)
        };
        let mut seen = Seen {
            at: label(now),
            night: night(now),
            key,
            api: request.api_key.expose().to_owned(),
            path: request.path.clone(),
            count,
            reserved: 0,
            cost: 0,
            allowed: state.allowed,
            dropped: false,
        };
        if !count {
            seen.reserved = input + limit;
            seen.cost = match how {
                A::Good(_) => input + output,
                A::Status(_) => 0,
            };
        }
        state.seen.push(seen.clone());
        state.bodies.push(text);
        (seen, how)
    }
}

impl Transport for Tf {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        if !String::from_utf8_lossy(&request.body).contains(MARK) {
            return self.tt.send(request);
        }
        let (seen, how) = self.see(&request);
        let open = Open {
            index: self.state().seen.len() - 1,
            tf: self.clone(),
            done: false,
        };
        let body: Value = serde_json::from_slice(&request.body).expect("a JSON body");
        let tier = body["serviceTier"]
            .as_str()
            .unwrap_or("standard")
            .to_owned();
        let fc = self.fc.clone();
        Box::pin(async move {
            let mut open = open;
            let got = match how {
                A::Good(seconds) => {
                    fc.nap(Duration::from_secs(seconds)).await;
                    Ok(if seen.count {
                        let (input, ..) = standard(&seen.key);
                        respond(200, json!({ "totalTokens": input }).to_string())
                    } else {
                        respond(200, answer(&seen.key, &tier, &body))
                    })
                }
                A::Status(status) => {
                    let error = json!({ "error": { "code": status, "message": "no" } });
                    Ok(respond(status, error.to_string()))
                }
            };
            open.done = true;
            got
        })
    }
}
