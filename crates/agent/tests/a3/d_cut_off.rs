//! What the judge is told after a restart cut a judged call off (J1, issue 394): T-A3-92, on records and a log written through the store, then repaired, then read back.

use serde_json::{Map, Value, json};
use svapna_agent::records::event_of_record;
use svapna_agent::repair::{FILE_INTERRUPTED, SHELL_INTERRUPTED};
use svapna_agent::{ChatHistory, RepairSettings, Tail, permit, repair_history, repair_tail};
use svapna_policy::{Decision, Verdict};
use svapna_protocol::ChatEvent;
use svapna_provider::Role;
use svapna_store::layout::{log_path, messages_path};
use svapna_store::{ChatId, ProjectId, Provider, Store};

use crate::fixture::Root;

const PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";
const TASK: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ac";
const CANARY: &str = "canary-394";
const COMMAND: &str = "npm run build -- --out \"canary-394 dir\"\necho 'done' && npm test";
const FILE: &str = "src/canary-394.ts";
const JUDGED_FILE: &str = "C:/work/app/src/canary-394.ts";

type Told = Vec<(String, String)>;

fn map(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        other => panic!("not an object: {other}"),
    }
}

fn told(rows: &[(&str, &str)]) -> Told {
    rows.iter()
        .map(|(tool, summary)| ((*tool).to_owned(), (*summary).to_owned()))
        .collect()
}

fn earlier(history: &ChatHistory) -> Told {
    let actions = &history.auto().current.earlier;
    actions
        .iter()
        .map(|(_, a)| (a.tool.clone(), a.summary.clone()))
        .collect()
}

fn settings() -> RepairSettings {
    RepairSettings {
        model: "gemini-helium".to_owned(),
        prompt_version: 1,
        meter_provider: Provider::Fake,
    }
}

fn shell(call: &str) -> (&str, &str, Value) {
    (call, "run_shell", json!({ "command": COMMAND }))
}

fn edit(call: &str) -> (&str, &str, Value) {
    let edits = json!([{ "oldText": "one", "newText": "two" }]);
    (call, "edit_file", json!({ "path": FILE, "edits": edits }))
}

struct Chat {
    home: Root,
    id: ChatId,
}

impl Chat {
    /// A chat in a running task whose model message made these calls and ended.
    fn calling(label: &str, calls: &[(&str, &str, Value)]) -> Self {
        let home = Root::new(label);
        let project = ProjectId::parse(PROJECT).expect("a project id");
        let meta = Store::open(&home.path).create_chat(&project, "C:/work/app");
        let id = meta.expect("a chat").chat_id;
        let chat = Self { home, id };
        chat.say(json!({
            "type": "userMessage", "messageId": "u1",
            "spans": [{ "text": "build it", "origin": "typed" }],
        }));
        chat.say(json!({ "type": "taskState", "taskId": TASK, "state": "running" }));
        chat.say(json!({ "type": "messageStarted", "messageId": "m1", "role": "model" }));
        for (index, (call, name, args)) in calls.iter().enumerate() {
            chat.say(json!({
                "type": "toolCall", "messageId": "m1", "partIndex": index,
                "callId": call, "name": name, "args": args,
            }));
        }
        chat.say(json!({ "type": "messageEnded", "messageId": "m1", "finishReason": "STOP" }));
        chat
    }

    fn store(&self) -> Store {
        Store::open(&self.home.path)
    }

    fn say(&self, record: Value) {
        let record = map(record);
        assert!(event_of_record(&record).is_some(), "no event: {record:?}");
        let stored = self.store().append_message(&self.id, &record);
        stored.expect("a stored record");
    }

    fn log(&self, line: Value) {
        let stored = self.store().append_log(&self.id, &map(line));
        stored.expect("a log line");
    }

    /// The `permission` line the product writes once a call's verdict is in.
    fn log_verdict(&self, call: &str, decision: Decision) {
        let verdict = Verdict {
            decision: Decision::Judge,
            reasons: Vec::new(),
            shell: None,
            offer: None,
            hard_stop: false,
            evidence: Vec::new(),
        };
        let auto = json!({ "step": "judge" });
        self.log(permit::log_record_as(
            TASK,
            call,
            decision,
            &verdict,
            Some(auto),
        ));
    }

    fn store_verdict(&self, call: &str) {
        self.say(json!({
            "type": "autoVerdict", "callId": call, "outcome": "allowed", "stage": "light",
            "class": { "id": "ordinaryDevelopment", "label": "Ordinary development" },
        }));
    }

    /// The judge's allow, stored and then logged, as the product does.
    fn allow(&self, call: &str) {
        self.store_verdict(call);
        self.log_verdict(call, Decision::Allow);
    }

    fn ask(&self, call: &str, tool: &str, summary: &str) {
        self.log_verdict(call, Decision::Ask);
        self.say(json!({
            "type": "permissionAsked", "askId": "ask1", "callId": call, "tool": tool,
            "summary": summary, "reasons": [], "alwaysAllow": null,
            "offers": ["allowOnce", "deny"],
        }));
    }

    fn answer(&self) {
        self.say(json!({
            "type": "permissionAnswered", "askId": "ask1", "answer": "allowOnce",
            "actionKey": "k1",
        }));
    }

    fn shell_began(&self, call: &str) {
        self.log(json!({ "type": "started", "callId": call }));
    }

    fn edit_began(&self, call: &str) {
        let folder = self.home.path.to_string_lossy().into_owned();
        self.log(json!({
            "type": "started", "callId": call, "tempName": "left.tmp", "folder": folder,
        }));
    }

    /// The repair of a svapna that has just started; the events it hands on.
    fn restart(&self) -> Vec<ChatEvent> {
        let store = self.store();
        let mut tail = Tail::new();
        for record in self.records() {
            tail.apply(&record);
        }
        let repaired = repair_tail(&store, &self.id, &mut tail, &settings());
        let repaired = repaired.expect("the repair");
        repaired.into_iter().map(|(_, event)| event).collect()
    }

    fn records(&self) -> Vec<Map<String, Value>> {
        let loaded = self.store().load_chat(&self.id);
        loaded.expect("the chat").messages
    }

    fn history(&self) -> ChatHistory {
        ChatHistory::from_records(&self.records())
    }

    /// The list rebuilt from the store, at once and again after the task has resumed.
    fn told_after_resume(&self) -> Told {
        let at_once = earlier(&self.history());
        self.say(json!({ "type": "resumed", "taskId": TASK }));
        self.say(json!({ "type": "taskState", "taskId": TASK, "state": "running" }));
        assert_eq!(earlier(&self.history()), at_once, "after the resume");
        at_once
    }

    fn result_of(&self, call: &str) -> Map<String, Value> {
        let mut found = self.records();
        found.retain(|r| r["type"] == "toolResult" && r["callId"] == call);
        assert_eq!(found.len(), 1, "one result of {call}: {found:?}");
        found.remove(0)
    }

    fn files(&self) -> (String, String) {
        let read = |path| std::fs::read_to_string(path).expect("a chat file");
        (
            read(messages_path(&self.home.path, &self.id)),
            read(log_path(&self.home.path, &self.id)),
        )
    }
}

/// T-A3-92 a: a command the judge allowed, cut off after it began, is told once with its whole text.
#[test]
fn t92_a_command_that_began() {
    let chat = Chat::calling("a3-t92a", &[shell("c1")]);
    chat.allow("c1");
    chat.shell_began("c1");
    assert_eq!(earlier(&chat.history()), told(&[]), "nothing told it yet");
    chat.restart();
    let result = chat.result_of("c1");
    assert_eq!(result["outcome"], "error");
    assert_eq!(result["modelCopy"]["message"], SHELL_INTERRUPTED);
    assert_eq!(chat.told_after_resume(), told(&[("run_shell", COMMAND)]));
}

/// T-A3-92 b: the same, cut off between its verdict and its start.
#[test]
fn t92_b_command_that_never_began() {
    let chat = Chat::calling("a3-t92b", &[shell("c1")]);
    chat.allow("c1");
    chat.restart();
    assert_eq!(chat.result_of("c1")["outcome"], "notRun");
    assert_eq!(chat.told_after_resume(), told(&[("run_shell", COMMAND)]));
}

/// T-A3-92 b: the same, cut off before the stored verdict reached the log.
#[test]
fn t92_b_verdict_not_logged() {
    let chat = Chat::calling("a3-t92bn", &[shell("c1")]);
    chat.store_verdict("c1");
    chat.restart();
    assert_eq!(chat.result_of("c1")["outcome"], "notRun");
    assert_eq!(chat.told_after_resume(), told(&[("run_shell", COMMAND)]));
}

/// T-A3-92 c: a file edit cut off after it began is told with its path; its allow is only in the log, as one with no judge call is.
#[test]
fn t92_c_edit_that_began() {
    let chat = Chat::calling("a3-t92c", &[edit("c1")]);
    chat.log_verdict("c1", Decision::Allow);
    chat.edit_began("c1");
    chat.restart();
    let result = chat.result_of("c1");
    assert_eq!(result["modelCopy"]["message"], FILE_INTERRUPTED);
    assert_eq!(chat.told_after_resume(), told(&[("edit_file", FILE)]));
}

/// T-A3-92 d: a call a prompt already told of is not told again, whether the prompt was open, answered or its call begun.
#[test]
fn t92_d_asked_before_the_restart() {
    for step in ["open", "answered", "began"] {
        let chat = Chat::calling("a3-t92d", &[shell("c1")]);
        chat.ask("c1", "run_shell", COMMAND);
        if step != "open" {
            chat.answer();
        }
        if step == "began" {
            chat.shell_began("c1");
        }
        chat.restart();
        chat.result_of("c1");
        let want = told(&[("run_shell", COMMAND)]);
        assert_eq!(chat.told_after_resume(), want, "{step}");
    }
}

/// T-A3-92 d: the prompt's path stands, though the call named the file another way.
#[test]
fn t92_d_asked_edit() {
    let chat = Chat::calling("a3-t92de", &[edit("c1")]);
    chat.ask("c1", "edit_file", JUDGED_FILE);
    chat.answer();
    chat.edit_began("c1");
    chat.restart();
    chat.result_of("c1");
    let want = told(&[("edit_file", JUDGED_FILE)]);
    assert_eq!(chat.told_after_resume(), want);
}

/// T-A3-92 e: a call the restart cut off before its verdict is not told, alone or behind a judged one.
#[test]
fn t92_e_no_verdict() {
    let alone = Chat::calling("a3-t92e1", &[shell("c1")]);
    alone.restart();
    assert_eq!(alone.result_of("c1")["outcome"], "notRun");
    assert_eq!(alone.told_after_resume(), told(&[]));

    let behind = Chat::calling("a3-t92e2", &[edit("c1"), shell("c2")]);
    behind.allow("c1");
    behind.edit_began("c1");
    behind.restart();
    behind.result_of("c2");
    assert_eq!(behind.told_after_resume(), told(&[("edit_file", FILE)]));
}

/// T-A3-92 f: the action stays in the record: not in the events, the model's copy, the conversation or the log.
#[test]
fn t92_f_never_leaves_the_record() {
    let calls = [shell("c1"), edit("c2"), shell("c3")];
    let chat = Chat::calling("a3-t92f", &calls);
    chat.allow("c1");
    chat.shell_began("c1");
    chat.allow("c2");
    chat.edit_began("c2");
    chat.allow("c3");
    let (_, log) = chat.files();
    let events = chat.restart();
    let both = [("run_shell", COMMAND), ("edit_file", FILE)];
    let want = told(&[both[0], both[1], both[0]]);
    assert_eq!(earlier(&chat.history()), want);

    let sent: Vec<Value> = events.iter().map(|e| json!(e)).collect();
    let results = sent.iter().filter(|e| e["type"] == "toolResult").count();
    assert_eq!(results, 3, "{sent:?}");
    for event in &sent {
        assert!(event.get("action").is_none(), "sent: {event}");
        assert!(!event.to_string().contains(CANARY), "sent: {event}");
    }
    for call in ["c1", "c2", "c3"] {
        let record = chat.result_of(call);
        let shown = json!(event_of_record(&record).expect("an event"));
        assert!(shown.get("action").is_none(), "replayed: {shown}");
        assert!(!shown.to_string().contains(CANARY), "replayed: {shown}");
        let copy = &record["modelCopy"];
        assert!(copy.get("action").is_none(), "model copy: {copy}");
        assert!(!copy.to_string().contains(CANARY), "model copy: {copy}");
    }
    let history = chat.history();
    let answers: Vec<String> = history
        .messages()
        .iter()
        .filter(|m| m.role == Role::Tool)
        .map(|m| json!(m).to_string())
        .collect();
    assert!(!answers.is_empty(), "the model gets the results");
    for answer in answers {
        assert!(!answer.contains(CANARY), "to the model: {answer}");
        assert!(!answer.contains("\"action\""), "to the model: {answer}");
    }
    let (_, after) = chat.files();
    assert_eq!(after, log, "the repair writes nothing to the log");
    assert!(!after.contains(CANARY), "{after}");
}

/// T-A3-92 g: a second repair changes nothing.
#[test]
fn t92_g_second_repair() {
    let chat = Chat::calling("a3-t92g", &[shell("c1"), edit("c2")]);
    chat.allow("c1");
    chat.shell_began("c1");
    chat.allow("c2");
    assert!(!chat.restart().is_empty(), "the first repair");
    let files = chat.files();
    assert_eq!(chat.restart(), Vec::<ChatEvent>::new());
    assert_eq!(chat.files(), files);
    let want = told(&[("run_shell", COMMAND), ("edit_file", FILE)]);
    assert_eq!(chat.told_after_resume(), want);
}

/// T-A3-92 g: a repair that was itself cut off after its first result is finished by the next, each call told once.
#[test]
fn t92_g_repair_cut_off() {
    let chat = Chat::calling("a3-t92gc", &[shell("c1"), edit("c2")]);
    chat.allow("c1");
    chat.shell_began("c1");
    chat.allow("c2");
    chat.restart();
    let (messages, _) = chat.files();
    let mut kept = String::new();
    for line in messages.lines() {
        kept.push_str(line);
        kept.push('\n');
        let record: Value = serde_json::from_str(line).expect("a record");
        if record["type"] == "toolResult" {
            break;
        }
    }
    assert!(kept.len() < messages.len(), "something was cut");
    let file = messages_path(&chat.home.path, &chat.id);
    std::fs::write(file, kept).expect("the cut file");
    assert!(!chat.restart().is_empty(), "the second repair");
    chat.result_of("c1");
    chat.result_of("c2");
    let want = told(&[("run_shell", COMMAND), ("edit_file", FILE)]);
    assert_eq!(chat.told_after_resume(), want);
}

/// T-A3-92 h: the repair before a send gives the open history the same list the store gives.
#[test]
fn t92_h_repair_before_a_send() {
    let chat = Chat::calling("a3-t92h", &[shell("c1"), edit("c2")]);
    chat.allow("c1");
    chat.shell_began("c1");
    chat.allow("c2");
    let mut history = chat.history();
    let repaired = repair_history(&chat.store(), &chat.id, &mut history, &settings());
    assert!(!repaired.expect("the repair").is_empty());
    let want = told(&[("run_shell", COMMAND), ("edit_file", FILE)]);
    assert_eq!(earlier(&history), want);
    assert_eq!(earlier(&chat.history()), want);
}
