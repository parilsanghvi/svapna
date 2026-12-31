//! The mcp3 harness: a chat of a git project whose tasks have the outside tools, a model that says what the test wants, and what the model, the user and the log got.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::fp::{Reports, fp_exe};
use crate::fs::Fs;
use crate::h::{T, Window, server, service};
use crate::h24::{self, clone_chat, one};
use crate::support::Reply;

pub const MAY_HAVE_RUN: &str = "may have run";

/// The chat of a test, with the daemon and the window it is in.
pub struct S {
    pub t: T,
    pub a: Window,
    pub chat: String,
    pub project: String,
    pub clone: PathBuf,
}

/// The model looks up a tool.
pub fn find(query: &str) -> Reply {
    one("find_tool", &json!({ "query": query }))
}

/// The model asks about a kept result.
pub fn kept(args: &Value) -> Reply {
    one("find_tool", args)
}

/// The model calls a tool.
pub fn call(server: &str, tool: &str, input: &Value) -> Reply {
    one("call_tool", &args(server, tool, input))
}

pub fn args(server: &str, tool: &str, input: &Value) -> Value {
    json!({ "server": server, "tool": tool, "input": input })
}

/// The cards among a run's events.
pub fn cards(events: &[Value]) -> Vec<Value> {
    let asked = events.iter().filter(|e| e["type"] == "permissionAsked");
    asked.cloned().collect()
}

pub async fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(Instant::now() < deadline, "never: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Waits until FP's last process is gone and svapna has heard of it.
pub async fn ended(reports: &Reports) {
    let last = reports.runs().pop().expect("a start");
    until("the program is gone", || !last.is_running()).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
}

impl S {
    pub async fn new(label: &str) -> Self {
        let (t, a, _) = T::new(&format!("m3-{label}")).await;
        t.d.daemon.offer_outside_tools();
        Self::in_a_chat(t, a).await
    }

    /// A chat with its own copy of the repo; the daemon offers the outside tools only if the caller said so.
    pub async fn in_a_chat(t: T, mut a: Window) -> Self {
        let (chat, project, clone) = clone_chat(&t.d, &mut a.c, &t.w).await;
        Self {
            t,
            a,
            chat,
            project,
            clone,
        }
    }

    /// Goes on in another chat of the same project; gives the one before.
    pub async fn new_chat(&mut self) -> String {
        let (chat, _, clone) = clone_chat(&self.t.d, &mut self.a.c, &self.t.w).await;
        self.clone = clone;
        std::mem::replace(&mut self.chat, chat)
    }

    /// Stops the daemon and starts it again on the same home.
    pub async fn restart(self) -> Self {
        let Self {
            t,
            chat,
            project,
            clone,
            ..
        } = self;
        let t = t.restart().await;
        t.d.daemon.offer_outside_tools();
        let a = Window::open(&t.d).await;
        Self {
            t,
            a,
            chat,
            project,
            clone,
        }
    }

    /// Stops the daemon and with it every program, so that the folders can go.
    pub async fn close(self) {
        let T { w, d, .. } = self.t;
        let _ = d.daemon.stop().await.expect("stop");
        drop((w, d.home));
    }

    /// Adds a service and waits for svapna's own first reading of its list.
    pub async fn add(&mut self, name: &str, fs: &Fs, key: Option<&str>) -> String {
        self.add_read(&service(name, &fs.url(), key)).await
    }

    pub async fn add_read(&mut self, server: &Value) -> String {
        let id = self.a.add(&self.project, server).await;
        self.a.read_by_itself(&self.project, &id).await;
        id
    }

    /// A folder for FP's plan and reports.
    pub fn reports(&self, name: &str, plan: &Value) -> Reports {
        let folder = self.t.w.base.join("fp").join(name);
        std::fs::create_dir_all(&folder).expect("the reports");
        let reports = Reports::new(folder);
        reports.plan(plan);
        reports
    }

    /// Adds FP under this name, with these arguments as sent.
    pub async fn add_program(&mut self, name: &str, reports: &Reports, args: &Value) -> String {
        let place = json!({ "text": reports.display().to_string() });
        let setup = json!({
            "kind": "program", "command": fp_exe().display().to_string(), "args": args,
            "env": [{ "name": "FP_DIR", "value": place }],
        });
        self.a.add(&self.project, &server(name, &setup)).await
    }

    /// Writes a file of the chat's copy, as the agent or one of its commands would.
    pub fn put(&self, rel: &str, text: &str) {
        std::fs::write(self.clone.join(rel), text).expect("a file");
    }

    pub async fn set_on(&mut self, id: &str, on: bool) {
        let params = json!({ "serverId": id, "on": on });
        let _ = self.a.done("toolServers.setOn", params).await;
    }

    pub async fn edit(&mut self, id: &str, server: &Value) {
        let base = self.a.view(&self.project, id).await["hash"].clone();
        let params = json!({ "serverId": id, "base": base, "server": server });
        let _ = self.a.done("toolServers.edit", params).await;
    }

    /// Sends a message to a model that will answer so.
    pub async fn start(&mut self, replies: impl IntoIterator<Item = Reply>) {
        self.t.d.tt.push_all(replies);
        let sent = self.t.d.send(&mut self.a.c, &self.chat, "go").await;
        assert!(sent["result"].is_object(), "chat.send: {sent}");
    }

    /// The next card.
    pub async fn card(&mut self) -> Value {
        let mut events = h24::until(&mut self.a.c, &self.chat, "permissionAsked").await;
        events.pop().expect("a card")
    }

    pub async fn answer(&mut self, card: &Value, answer: &str) {
        let done = h24::answer(&mut self.a.c, &self.chat, card, answer).await;
        assert!(done["result"].is_object(), "{answer}: {done}");
    }

    /// The events to the end of the run, with no answer to any card.
    pub async fn end(&mut self) -> Vec<Value> {
        let events = self.t.d.collect(&mut self.a.c, &self.chat).await;
        events.into_iter().map(|(_, event)| event).collect()
    }

    /// A whole run with one answer to every card.
    pub async fn run(
        &mut self,
        replies: impl IntoIterator<Item = Reply>,
        answer: &'static str,
    ) -> Vec<Value> {
        self.start(replies).await;
        let events = self
            .t
            .d
            .collect_answering(&mut self.a.c, &self.chat, |_| Some(answer))
            .await;
        events.into_iter().map(|(_, event)| event).collect()
    }

    /// A whole run that must show no card.
    pub async fn quiet(&mut self, replies: impl IntoIterator<Item = Reply>) -> Vec<Value> {
        let events = self.run(replies, "deny").await;
        assert_eq!(cards(&events), Vec::<Value>::new(), "a card");
        events
    }

    pub async fn stop(&mut self) {
        let chat = json!({ "chatId": self.chat });
        let _ = self.a.done("chat.cancel", chat).await;
    }

    /// Outcome and text of every tool result of the chat, as the model gets them.
    pub fn results(&self) -> Vec<(String, String)> {
        h24::result_texts(&self.t.d, &self.chat)
    }

    /// The last result's text, which must have this outcome.
    #[track_caller]
    pub fn last(&self, outcome: &str) -> String {
        let (own, text) = self.results().pop().expect("a result");
        assert_eq!(own, outcome, "{text}");
        text
    }

    /// The bodies of all model requests.
    pub fn requests(&self) -> Vec<Value> {
        let requests = self.t.d.tt.model_requests();
        requests.into_iter().map(|r| r.body).collect()
    }

    /// The chat's log records of this type.
    pub fn logged(&self, kind: &str) -> Vec<Value> {
        let mut records = self.t.d.log(&self.chat);
        records.retain(|r| r["type"] == kind);
        records
    }

    /// The text of the chat's log.
    pub fn log_text(&self) -> String {
        let path = self.t.d.chat_dir(&self.chat).join("log.jsonl");
        std::fs::read_to_string(path).expect("the log")
    }
}

/// The names of the tools a request offers.
pub fn offered(request: &Value) -> Vec<&str> {
    let tools = request["tools"].as_array().expect("tools").iter();
    let each = tools.flat_map(|t| t["functionDeclarations"].as_array().expect("declarations"));
    each.map(|d| d["name"].as_str().expect("a name")).collect()
}

/// The system prompt of a request.
pub fn system(request: &Value) -> &str {
    let text = &request["systemInstruction"]["parts"][0]["text"];
    text.as_str().expect("a system prompt")
}

/// The text of every tool result in a request, in order.
pub fn told(request: &Value) -> Vec<&str> {
    let contents = request["contents"].as_array().expect("contents").iter();
    contents
        .flat_map(|c| c["parts"].as_array().expect("parts"))
        .filter_map(|part| part.get("functionResponse"))
        .map(|answer| {
            let answer = &answer["response"];
            let text = answer["output"].as_str().or(answer["error"].as_str());
            text.expect("a text")
        })
        .collect()
}
