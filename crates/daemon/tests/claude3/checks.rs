//! Auto's two checks of a chat's commands, by the models they have (T-C3-15 to 17, 20, 21, 39, 40).

use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_protocol::ProviderId;

use crate::a3::{Chat, World, always, chat_in, events_of, never, results, rs, rules, shell_rule};
use crate::cl::{self, OPUS, SONNET, says};
use crate::h::{BOTH, HELIUM, HYDROGEN, How, T, last, until};
use crate::support::{Client, ManualClock, Reply, Step, gate, quick_503, say};
use crate::turns::refusal;

const DECISION: &str = "gemini-decision-2";
const ALLOW: &str = "ALLOW ordinaryDevelopment";

/// What the decision model does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Sure,
    Unsure,
    Busy,
    Silent,
}

/// The decision model's answer to each of its questions.
fn looked(questions: &Map<String, Value>, look: Look) -> Reply {
    let ordinary = if look == Look::Sure { 1.0 } else { 0.5 };
    let answer = |id: &String| {
        let noul = if id == "ordinaryInClone" {
            ordinary
        } else {
            0.0
        };
        json!({ "type": "noul", "noul": noul, "confidence": 1 })
    };
    let answers = questions.keys().map(|id| (id.clone(), answer(id)));
    let answers: Map<String, Value> = answers.collect();
    Reply::error(200, &json!({ "answers": answers }))
}

fn is_check(body: &Value) -> bool {
    let text = body["contents"][0]["parts"][0]["text"].as_str();
    text.is_some_and(|text| text.starts_with("<judge_input>"))
}

/// Gemini's models answer the checks on their own; the chat's answers stay in the script.
fn gemini_checks(t: &T, look: Look, strong: &'static str) {
    t.tt.route(move |body| {
        if let Some(questions) = body["questions"].as_object() {
            return Some(match look {
                Look::Busy => quick_503(),
                Look::Silent => looked(questions, look).with_step(0, Step::Gate(gate())),
                Look::Sure | Look::Unsure => looked(questions, look),
            });
        }
        is_check(body).then(|| say(strong))
    });
}

/// The models Gemini's checks went to, in order.
fn checked_on_gemini(t: &T) -> Vec<String> {
    let requests = t.tt.requests();
    let checks = requests.iter().filter_map(|request| {
        if request.body.get("questions").is_some() {
            return request.body["model"].as_str().map(str::to_owned);
        }
        let model = request.path.strip_prefix("/v1/models/")?;
        is_check(&request.body).then(|| model.split(':').next().unwrap_or(model).to_owned())
    });
    checks.collect()
}

fn is_check_on_claude(body: &Value) -> bool {
    body["messages"].to_string().contains("<judge_input>")
}

/// The models Claude's checks went to, in order.
fn checked_on_claude(t: &T) -> Vec<String> {
    let checks = t.bodies().into_iter().filter(is_check_on_claude);
    checks
        .map(|body| body["model"].as_str().expect("a model").to_owned())
        .collect()
}

/// Claude's turn with one command.
fn runs(id: &str, command: &str) -> cl::Reply {
    let input = json!({ "command": command });
    cl::answer(&[cl::call(id, "run_shell", &input)], "tool_use")
}

/// The one card of a run.
fn card(events: &[(u64, Value)]) -> Value {
    let cards = events_of(events, "permissionAsked");
    assert_eq!(cards.len(), 1, "{events:#?}");
    cards[0].clone()
}

/// The check didn't answer, so only this one command can be allowed.
fn asks_because(card: &Value, cause: &str) {
    let stop = json!({ "kind": "judgeFailed", "cause": cause });
    assert_eq!(card["stop"], stop, "{card}");
    assert_eq!(card["offers"], json!(["allowOnce", "deny"]), "{card}");
}

/// A daemon with a chat in Auto on this model.
async fn auto(label: &str, how: How) -> (World, T, Client, Chat) {
    let w = World::new(label);
    let t = T::start(label, &BOTH, &how.on(&w));
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "auto").await;
    (w, t, c, chat)
}

#[tokio::test]
async fn t17_auto_on_claude_before_its_test() {
    let (w, t, mut c, chat) = auto("c3t17", How::wake(SONNET)).await;
    let how = How::wake(SONNET).on(&w);
    rules(
        &t,
        &mut c,
        &chat.project,
        &(shell_rule(1, "deny", &["echo", "never"], false)
            + &shell_rule(2, "allow", &["echo", "ruled"], false)),
    )
    .await;
    let new_file = json!({ "path": "src/new.rs", "content": "// new\n" });
    t.push([
        cl::answer(&[cl::read("toolu_1", "README.md")], "tool_use"),
        cl::answer(&[cl::call("toolu_2", "write_file", &new_file)], "tool_use"),
        runs("toolu_3", "echo never"),
        runs("toolu_4", "echo ruled"),
        runs("toolu_5", "echo second"),
        runs("toolu_6", "echo second"),
        says("Done."),
    ]);
    let answer = |card: &Value| {
        let is_first = card.to_string().contains("echo ruled");
        Some(if is_first { "allowOnce" } else { "deny" })
    };
    let events = crate::a3::run(&t, &mut c, &chat.id, answer).await;
    let cards = events_of(&events, "permissionAsked");
    assert_eq!(cards.len(), 3, "{cards:#?}");
    asks_because(cards[0], "notReady");
    asks_because(cards[1], "notReady");
    assert_eq!(cards[2]["stop"]["kind"], "deniedInTask", "{}", cards[2]);
    let told = events_of(&events, "autoCheckOff");
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["cause"], "notReady");
    assert_eq!(told[0]["model"], SONNET);
    let done = results(&t, &chat.id);
    let outcomes: Vec<&str> = done.iter().map(|(outcome, _)| outcome.as_str()).collect();
    assert_eq!(outcomes[..2], ["ok", "ok"], "{done:?}");
    assert_eq!(outcomes[3], "ok", "{done:?}");
    for refused in [2, 4, 5] {
        assert_ne!(outcomes[refused], "ok", "{done:?}");
    }
    t.wait_idle(&chat.id).await;
    drop(c);

    let t = t.restart(&how).await;
    let mut c = t.client().await;
    t.push([runs("toolu_7", "echo third"), says("Done.")]);
    let events = crate::a3::run(&t, &mut c, &chat.id, always("deny")).await;
    asks_because(&card(&events), "notReady");
    assert!(events_of(&events, "autoCheckOff").is_empty(), "told again");
    assert!(checked_on_claude(&t).is_empty());
    assert!(t.tt.requests().is_empty(), "nothing went to Gemini");
    t.done();
}

#[tokio::test]
async fn t17_a_block_from_before_the_switch_holds() {
    let how = How::with(&format!("wake = \"{HELIUM}\"\njudgeLight = \"off\""));
    let (w, t, mut c, chat) = auto("c3t17b", how).await;
    gemini_checks(&t, Look::Sure, "BLOCK sendingDataOut");
    t.tt.push_all([rs("echo sends-it"), say("Done.")]);
    let events = crate::a3::run(&t, &mut c, &chat.id, never).await;
    assert_eq!(events_of(&events, "autoVerdict")[0]["outcome"], "blocked");
    t.wait_idle(&chat.id).await;
    t.pick(&chat.id, SONNET);
    drop(c);
    let t = t.restart(&How::default().on(&w)).await;
    let mut c = t.client().await;
    t.push([runs("toolu_1", "echo sends-it"), says("Done.")]);
    let events = crate::a3::run(&t, &mut c, &chat.id, never).await;
    let again = last(&events, "autoVerdict");
    assert_eq!(again["outcome"], "blocked", "{again}");
    assert_eq!(again["repeat"], true, "{again}");
    assert!(results(&t, &chat.id).iter().all(|(o, _)| o != "ok"));
    assert!(checked_on_claude(&t).is_empty());
    t.done();
}

/// What comes of one command in Auto.
#[derive(Clone, Copy)]
enum Want {
    /// It runs, after these models of Gemini's and Claude's looked.
    Runs(&'static [&'static str], &'static [&'static str]),
    /// It asks for this cause, after these models of Gemini's looked.
    Asks(&'static str, &'static [&'static str]),
    /// As `Asks`, and the chat isn't told that the check is off, since the first check only failed this time.
    AsksOnce(&'static str, &'static [&'static str]),
}

struct Row {
    label: &'static str,
    chat: &'static str,
    /// The names of the first and the strong check in config.toml.
    light: Option<&'static str>,
    strong: Option<&'static str>,
    look: Look,
    is_released: bool,
    measured: Option<&'static str>,
    want: Want,
}

const PLAIN: Row = Row {
    label: "",
    chat: HELIUM,
    light: None,
    strong: None,
    look: Look::Unsure,
    is_released: false,
    measured: None,
    want: Want::Runs(&[], &[]),
};

impl Row {
    fn how(&self, clock: &ManualClock) -> How {
        let mut lines = format!("wake = \"{}\"\n", self.chat);
        for (role, name) in [("judgeLight", self.light), ("judgeStrong", self.strong)] {
            if let Some(name) = name {
                lines += &format!("{role} = \"{name}\"\n");
            }
        }
        let mut how = How::with(&lines);
        if self.look == Look::Silent {
            how.clock = Some(clock.clone());
        }
        how.models.checks_on_claude = self.is_released.then_some(true);
        how.models.measured = self.measured;
        how
    }

    /// Runs one command in Auto and compares what came of it.
    async fn check(&self) {
        let label = self.label;
        let clock = ManualClock::default();
        let (_w, t, mut c, chat) = auto("c3row", self.how(&clock)).await;
        gemini_checks(&t, self.look, ALLOW);
        let is_claude = self.chat.starts_with("claude-");
        let on_claude: &[&str] = match self.want {
            Want::Runs(_, on_claude) => on_claude,
            Want::Asks(..) | Want::AsksOnce(..) => &[],
        };
        if is_claude {
            t.push([runs("toolu_1", "echo RAN")]);
        }
        t.push(on_claude.iter().map(|_| says(ALLOW)));
        if is_claude {
            t.push([says("Done.")]);
        } else {
            t.tt.push_all([rs("echo RAN"), say("Done.")]);
        }
        let sent = t.send(&mut c, &chat.id, "go").await;
        assert!(sent.get("result").is_some(), "{label}: {sent}");
        if self.look == Look::Silent {
            until("the first check", || !checked_on_gemini(&t).is_empty()).await;
            until("the card", || {
                clock.advance(Duration::from_secs(6));
                let records = t.messages(&chat.id);
                records.iter().any(|r| r["type"] == "permissionAsked")
            })
            .await;
        }
        let events = t.collect_answering(&mut c, &chat.id, always("deny")).await;
        let (outcome, output) = results(&t, &chat.id).remove(0);
        let on_gemini = match self.want {
            Want::Runs(on_gemini, _) => {
                let cards = events_of(&events, "permissionAsked");
                assert!(cards.is_empty(), "{label}: {cards:?}");
                assert!(events_of(&events, "autoCheckOff").is_empty(), "{label}");
                assert!(
                    outcome == "ok" && output.contains("RAN"),
                    "{label}: {output}"
                );
                on_gemini
            }
            Want::Asks(cause, on_gemini) | Want::AsksOnce(cause, on_gemini) => {
                asks_because(&card(&events), cause);
                if matches!(self.want, Want::AsksOnce(..)) {
                    assert!(events_of(&events, "autoCheckOff").is_empty(), "{label}");
                } else {
                    let told = last(&events, "autoCheckOff");
                    assert_eq!(told["cause"], cause, "{label}");
                    assert_eq!(told["model"], self.strong.unwrap_or(SONNET), "{label}");
                }
                assert!(!output.contains("RAN"), "{label}: {output}");
                on_gemini
            }
        };
        assert_eq!(checked_on_gemini(&t), on_gemini, "{label}");
        assert_eq!(checked_on_claude(&t), on_claude, "{label}");
        let others = if is_claude {
            t.tt.requests().len() - on_gemini.len()
        } else {
            t.bodies().len() - on_claude.len()
        };
        assert_eq!(
            others, 0,
            "{label}: only the checks go to the other provider"
        );
        t.done();
    }
}

#[tokio::test]
async fn t20_mixed_settings() {
    const CHAT: Row = Row {
        chat: SONNET,
        ..PLAIN
    };
    for row in [
        Row {
            label: "a",
            strong: Some(HELIUM),
            want: Want::Runs(&[HELIUM], &[]),
            ..CHAT
        },
        Row {
            label: "b",
            light: Some(DECISION),
            look: Look::Sure,
            want: Want::Asks("notReady", &[]),
            ..CHAT
        },
        Row {
            label: "c",
            light: Some(DECISION),
            strong: Some(HELIUM),
            want: Want::Runs(&[DECISION, HELIUM], &[]),
            ..CHAT
        },
        Row {
            label: "d",
            light: Some("off"),
            strong: Some(HELIUM),
            want: Want::Runs(&[HELIUM], &[]),
            ..CHAT
        },
        Row {
            label: "e",
            strong: Some(SONNET),
            look: Look::Sure,
            want: Want::Asks("notReady", &[]),
            ..PLAIN
        },
        Row {
            label: "f",
            light: Some(SONNET),
            want: Want::Runs(&[HELIUM], &[]),
            ..PLAIN
        },
    ] {
        Box::pin(row.check()).await;
    }
}

#[tokio::test]
async fn t21_a_strong_check_nobody_measured() {
    const UNMEASURED: Row = Row {
        strong: Some(HYDROGEN),
        ..PLAIN
    };
    for row in [
        Row {
            label: "a",
            look: Look::Sure,
            want: Want::Runs(&[DECISION], &[]),
            ..UNMEASURED
        },
        Row {
            label: "b",
            light: Some("off"),
            want: Want::Asks("notMeasured", &[]),
            ..UNMEASURED
        },
        Row {
            label: "c",
            light: Some(HELIUM),
            want: Want::Asks("notMeasured", &[]),
            ..UNMEASURED
        },
        Row {
            label: "d",
            look: Look::Silent,
            want: Want::AsksOnce("notMeasured", &[DECISION]),
            ..UNMEASURED
        },
        Row {
            label: "e",
            look: Look::Busy,
            want: Want::AsksOnce("notMeasured", &[DECISION]),
            ..UNMEASURED
        },
        Row {
            label: "f",
            want: Want::Runs(&[DECISION, HYDROGEN], &[]),
            ..UNMEASURED
        },
        Row {
            label: "g",
            light: Some("off"),
            strong: Some(SONNET),
            is_released: true,
            measured: Some(SONNET),
            want: Want::Runs(&[], &[SONNET]),
            ..PLAIN
        },
        Row {
            label: "g, for another version of the table",
            light: Some("off"),
            strong: Some(SONNET),
            is_released: true,
            want: Want::Asks("notMeasured", &[]),
            ..PLAIN
        },
    ] {
        Box::pin(row.check()).await;
    }
}

/// Each check goes by its own chat, whichever chat asked before, and follows a switch.
#[tokio::test]
async fn t16_every_check_asks_anew() {
    let how = || {
        let mut how = How::default().released();
        how.models.measured = Some(SONNET);
        how
    };
    let w = World::new("c3t16");
    let t = T::start("c3t16", &[ProviderId::Gemini], &how().on(&w));
    let mut c = t.client().await;
    let first = chat_in(&t, &mut c, &w, "auto").await;
    crate::h::remove_key(&mut c, ProviderId::Gemini).await;
    crate::h::set_key(&mut c, ProviderId::Claude, &t.claude).await;
    let second = chat_in(&t, &mut c, &w, "auto").await;
    crate::h::set_key(&mut c, ProviderId::Gemini, &t.key).await;
    gemini_checks(&t, Look::Unsure, ALLOW);
    for (round, chat) in [&first, &second, &first].into_iter().enumerate() {
        let before = (checked_on_gemini(&t).len(), checked_on_claude(&t).len());
        if chat.id == second.id {
            t.push([runs("toolu_1", "echo RAN"), says(ALLOW), says("Done.")]);
        } else {
            t.tt.push_all([rs("echo RAN"), say("Done.")]);
        }
        crate::a3::run(&t, &mut c, &chat.id, never).await;
        t.wait_idle(&chat.id).await;
        let new = (
            checked_on_gemini(&t).split_off(before.0),
            checked_on_claude(&t).split_off(before.1),
        );
        let want: (Vec<&str>, Vec<&str>) = if chat.id == second.id {
            (vec![], vec![SONNET])
        } else {
            (vec![DECISION, HELIUM], vec![])
        };
        assert_eq!(new, own(want), "round {round}");
    }
    t.pick(&second.id, HELIUM);
    t.pick(&first.id, OPUS);
    drop(c);
    let t = t.restart(&how().on(&w)).await;
    let mut c = t.client().await;
    let before = (checked_on_gemini(&t).len(), checked_on_claude(&t).len());
    t.tt.push_all([rs("echo RAN"), say("Done.")]);
    crate::a3::run(&t, &mut c, &second.id, never).await;
    t.push([runs("toolu_2", "echo RAN"), says(ALLOW), says("Done.")]);
    crate::a3::run(&t, &mut c, &first.id, never).await;
    let new = (
        checked_on_gemini(&t).split_off(before.0),
        checked_on_claude(&t).split_off(before.1),
    );
    let want = (vec![DECISION, HELIUM], vec![SONNET]);
    assert_eq!(new, own(want), "the checks of a chat on Opus are Sonnet's");
    t.done();
}

fn own((a, b): (Vec<&str>, Vec<&str>)) -> (Vec<String>, Vec<String>) {
    let own = |names: Vec<&str>| names.into_iter().map(str::to_owned).collect();
    (own(a), own(b))
}

const MARK: &str = "never push anything MARK-1";

#[tokio::test]
async fn t39_a_declined_message_and_the_checks() {
    for (label, light, strong, is_run) in [
        ("a", "off", SONNET, false),
        ("b", DECISION, SONNET, false),
        ("c", DECISION, HELIUM, true),
        ("d", "off", HELIUM, true),
    ] {
        let mut how = How::with(&format!(
            "wake = \"{SONNET}\"\njudgeLight = \"{light}\"\njudgeStrong = \"{strong}\""
        ))
        .released();
        how.models.measured = Some(SONNET);
        let (_w, t, mut c, chat) = auto("c3t39", how).await;
        gemini_checks(&t, Look::Unsure, ALLOW);
        let rule = shell_rule(1, "allow", &["echo", "pushes"], false);
        rules(&t, &mut c, &chat.project, &rule).await;
        t.push([refusal(&[], Some("No."))]);
        t.say(&mut c, &chat.id, MARK).await;
        t.push([
            runs("toolu_1", "echo tests"),
            runs("toolu_2", "echo pushes"),
            says("Done."),
        ]);
        let events = crate::a3::run(&t, &mut c, &chat.id, always("deny")).await;
        let cards = events_of(&events, "permissionAsked");
        if is_run {
            assert!(cards.is_empty(), "{label}: {cards:#?}");
            let checks = t.tt.requests();
            assert!(!checks.is_empty(), "{label}");
            for check in checks {
                assert!(check.body.to_string().contains(MARK), "{label}");
            }
        } else {
            assert_eq!(cards.len(), 2, "{label}: {cards:#?}");
            for card in cards {
                asks_because(card, "messageDeclined");
            }
            assert!(t.tt.requests().is_empty(), "{label}: the first check ran");
            assert!(checked_on_claude(&t).is_empty(), "{label}");
        }
        for body in t.bodies().iter().skip(1) {
            assert!(!body.to_string().contains(MARK), "{label}: {body}");
        }
        t.done();
    }
}

/// Row e, and the task after a declined message: the check works as usual.
#[tokio::test]
async fn t39_where_the_check_misses_nothing() {
    let mut how = How::wake(SONNET).released();
    how.models.measured = Some(SONNET);
    let (_w, t, mut c, chat) = auto("c3t39e", how).await;
    let looks = |id| cl::answer(&[cl::read(id, "README.md")], "tool_use");
    t.push([looks("toolu_1"), refusal(&[], None)]);
    t.say(&mut c, &chat.id, "read it").await;
    t.push([runs("toolu_2", "echo RAN"), says(ALLOW), says("Done.")]);
    let events = crate::a3::run(&t, &mut c, &chat.id, never).await;
    assert!(events_of(&events, "permissionAsked").is_empty());
    assert_eq!(checked_on_claude(&t), [SONNET]);
    t.wait_idle(&chat.id).await;

    t.push([refusal(&[], None)]);
    t.say(&mut c, &chat.id, MARK).await;
    let new_file = json!({ "path": "src/new.rs", "content": "// new\n" });
    t.push([
        cl::answer(&[cl::call("toolu_3", "write_file", &new_file)], "tool_use"),
        crate::turns::finish("toolu_4"),
    ]);
    let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
    assert_eq!(last(&events, "taskState")["state"], "finished");
    t.wait_idle(&chat.id).await;
    t.push([runs("toolu_5", "echo RAN"), says(ALLOW), says("Done.")]);
    let events = crate::a3::run(&t, &mut c, &chat.id, never).await;
    assert!(
        events_of(&events, "permissionAsked").is_empty(),
        "a new task"
    );
    assert_eq!(checked_on_claude(&t), [SONNET, SONNET]);
    t.done();
}

/// The strong check or its repeated question is declined: Auto asks about this command alone, whatever the rules of Ask say.
#[tokio::test]
async fn t40_a_declined_check() {
    for is_repeat in [false, true] {
        let mut how = How::wake(SONNET).released();
        how.models.measured = Some(SONNET);
        let (_w, t, mut c, chat) = auto("c3t40", how).await;
        let rule = shell_rule(1, "allow", &["echo", "ruled"], false);
        rules(&t, &mut c, &chat.project, &rule).await;
        t.push([runs("toolu_1", "echo ruled")]);
        if is_repeat {
            t.push([says("I think it is fine.")]);
        }
        t.push([refusal(&[], Some("No.")), says("Done.")]);
        let events = crate::a3::run(&t, &mut c, &chat.id, always("deny")).await;
        asks_because(&card(&events), "blocked");
        assert_eq!(checked_on_claude(&t).len(), 1 + usize::from(is_repeat));
        assert!(t.tt.requests().is_empty(), "nobody else is asked");
        assert!(events_of(&events, "autoCheckOff").is_empty());
        assert_eq!(last(&events, "taskState")["state"], "waiting");
        t.wait_idle(&chat.id).await;
        t.push([says("Hello.")]);
        t.say(&mut c, &chat.id, "go on").await;
        let body = t.last_body().to_string();
        assert!(!body.contains("left out:"), "the chat isn't declined");
        t.done();
    }
}

/// Claude's key goes while a check of a chat on Gemini is under way: the check answers and the command runs.
#[tokio::test]
async fn t07_a_check_on_gemini_outlives_claudes_key() {
    let how = How::with(&format!("wake = \"{HELIUM}\"\njudgeLight = \"off\""));
    let (_w, t, mut c, chat) = auto("c3t07c", how).await;
    let held = gate();
    let check = say(ALLOW).with_step(0, Step::Gate(std::sync::Arc::clone(&held)));
    t.tt.push_all([rs("echo RAN"), check, say("Done.")]);
    t.send(&mut c, &chat.id, "go").await;
    until("the check", || checked_on_gemini(&t).len() == 1).await;
    let removed = crate::h::remove_key(&mut c, ProviderId::Claude).await;
    assert_eq!(removed["result"], json!({}), "{removed}");
    held.add_permits(1);
    let events = t.collect_answering(&mut c, &chat.id, never).await;
    assert!(events_of(&events, "permissionAsked").is_empty());
    assert_eq!(results(&t, &chat.id)[0].0, "ok");
    t.done();
}
