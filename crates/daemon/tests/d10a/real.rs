//! With svapna's own steps: when an accepted habit goes live, and a chat that is deleted while a dream reads it (T-D10a-18, 41 and 44).

use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::BenchState;

use crate::cast::*;
use crate::home::{CH1, CH2, Home, MARK, TK1, TK2};
use crate::n::*;
use crate::nodes::PA;
use crate::rec::{ENDED, Nights, Pc, STARTED, end_record};
use crate::tf::A;
use crate::w::*;
use crate::x::*;

/// A setup whose chats ask what TF can answer.
fn with_real_steps(mut setup: Setup) -> Setup {
    for words in &mut setup.words {
        words[0] = format!("{MARK} tokens=500 key=n1 end. {}", words[0]);
    }
    setup
}

pub async fn started(setup: Setup, label: &str, now: &str) -> Dd {
    let how = How {
        real_steps: true,
        ..How::default()
    };
    with_real_steps(setup).off(label, now).start(&how).await
}

/// The user works on this day at noon, in a chat whose words TF answers; what its task was sent.
async fn a_day_of_work(dd: &mut Dd, day: u32) -> String {
    let noon = format!("{day} 12:00");
    dd.pc.touched(&noon);
    dd.to(&noon).await;
    let chat = dd.chat().await;
    let before = dd.tf.bodies().len();
    let words = format!("{MARK} tokens=500 key=n1 end. Go on.");
    let asked = dd.a.say(&chat, &words).await;
    result(dd.a.answer(asked).await);
    until("the task's request", || dd.tf.bodies().len() > before).await;
    let opening = dd.tf.bodies()[before].clone();
    let limit = format!("{day} 13:00");
    let last = crate::fc::at(&limit);
    let what = format!("the task's end, with the clock no further than {limit}");
    until(&what, || {
        // An answer takes two minutes at most, so a longer timer isn't the task's.
        let left = last.duration_since(dd.fc.wall()).unwrap_or_default();
        let most = left.min(Duration::from_mins(2));
        if let Some(next) = dd.fc.next().filter(|next| *next <= most) {
            dd.fc.advance(next);
        }
        dd.running() == 0
    })
    .await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    // A task that svapna closed after a plain answer makes no active day (D2 W1).
    let records = dd.home().join("chats").join(&chat).join("tasks.jsonl");
    let text = std::fs::read_to_string(&records).expect("the records");
    let by_agent = text.replace(r#""by":"harness""#, r#""by":"agent""#);
    assert_ne!(by_agent, text);
    std::fs::write(&records, by_agent).expect("the records");
    opening
}

pub fn is_there(dd: &Dd, at: &str) -> bool {
    let lab = dd.lab();
    let full = crate::build::full(at);
    lab.tree(lab.live())
        .keys()
        .any(|path| path.as_str() == full.as_str())
}

/// T-D10a-18 a, b and e: HOLD is due after five active days, and not without the tap.
#[tokio::test(flavor = "multi_thread")]
async fn t18_when_an_accept_takes_effect() {
    for (row, tap) in [("a", Some(26)), ("b", Some(31)), ("never", None)] {
        let setup = super::reject::benched();
        let mut dd = started(setup, "t18", "25 23:30").await;
        let mut live_on = None;
        for day in 26..=31 {
            let opening = a_day_of_work(&mut dd, day).await;
            if tap == Some(day) {
                let base = dd.lab().live().to_string();
                let params = json!({ "id": HOLD, "base": base });
                assert_eq!(ok(&mut dd.a, "dream.accept", params).await, json!({}));
                assert_eq!(dd.lab().live().to_string(), base, "{row}: no commit");
            }
            assert!(
                !opening.contains("Push after"),
                "{row}: not before it is live"
            );
            dd.to(&format!("{day} 22:30")).await;
            if live_on.is_none() && is_there(&dd, &live(HOLD)) {
                live_on = Some(day);
            }
        }
        let days: Vec<Value> = ledger(dd.home())
            .into_iter()
            .map(|line| line["key"].clone())
            .filter(|key| !key.to_string().contains("source:"))
            .collect();
        let want = tap.map(|_| 31);
        assert_eq!(
            live_on,
            want,
            "{row}: {days:?} {:?} {}",
            dd.runs(),
            dd.status().await
        );
        assert_eq!(is_there(&dd, &bench(HOLD)), tap.is_none(), "{row}");
        let lines = ledger(dd.home());
        let taps = lines
            .iter()
            .filter(|line| line["key"] == format!("accepted:{HOLD}"))
            .count();
        assert_eq!(taps, usize::from(tap.is_some()), "{row}");
        dd.stop().await;
    }
}

/// The task of a third chat.
const TK3: &str = "5ac361a7-9f82-4e53-8cb6-c1723d4e5f66";

/// A PC with chats of PA, each with one closed task.
pub fn some_chats<const N: usize>(label: &str) -> (Off, [String; N]) {
    some_chats_with(label, "")
}

/// The same, whose users say this too.
pub fn some_chats_with<const N: usize>(label: &str, more: &str) -> (Off, [String; N]) {
    let home = Home::new(label);
    let pc = Pc::on(Nights {
        w: home.open(),
        home,
    });
    let tasks = [TK1, TK2, TK3];
    let chats = std::array::from_fn(|n| {
        let chat = pc.chat(PA);
        let said = format!("tokens=500 key=n1 end. MARK-CHAT{n} words{more}");
        let first = pc.say_text(&chat, STARTED, &said);
        pc.open(&chat, tasks[n], STARTED, first);
        let finished = json!({ "type": "taskFinished", "taskId": tasks[n] });
        let last = pc.append(&chat, ENDED, finished);
        pc.record(&chat, end_record(tasks[n], ENDED, "agent", "P", last));
        chat.as_str().to_owned()
    });
    let Nights { w, home } = pc.nights;
    drop(w);
    (Off::on(home, "22 21:55"), chats)
}

pub fn traces(dd: &Dd) -> String {
    let runs = dd.home().join("dreams").join("runs");
    let files = crate::support::all_files(&runs).into_iter();
    files
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .collect()
}

/// T-D10a-44 a, b, c, g, h and k.
#[tokio::test(flavor = "multi_thread")]
async fn t44_deleted_while_a_dream_reads_it() {
    for row in [
        "before",
        "in flight",
        "half",
        "stored",
        "result",
        "committed",
    ] {
        let (off, chats) = some_chats::<2>("t44");
        off.tf.always(A::Good(60));
        let how = How {
            real_steps: true,
            ..How::default()
        };
        let mut dd = off.start(&how).await;
        let gate = match row {
            "half" => Some(dd.seam.gate("append runs/R/observations.jsonl")),
            "stored" => Some(dd.seam.gate("appended runs/R/observations.jsonl")),
            "result" => Some(dd.seam.gate("placed runs/R/result.json")),
            "committed" => Some(dd.seam.gate("appended ledger.jsonl")),
            _ => None,
        };
        let mut gone = 0;
        if row != "before" {
            let mut waited = 0;
            while dd.tf.requests().is_empty() {
                dd.fc.advance(Duration::from_secs(30));
                dd.settle().await;
                waited += 1;
                assert!(waited < 60, "{row}: no request");
            }
            gone = usize::from(
                dd.tf
                    .bodies()
                    .last()
                    .expect("a body")
                    .contains("MARK-CHAT1"),
            );
        }
        if let Some(gate) = &gate {
            let what = format!("{row}: the gate");
            until_by(&dd, "22 23:30", &what, || gate.reached()).await;
        }
        let (chat, words) = (chats[gone].clone(), format!("MARK-CHAT{gone}"));
        let sent = dd.tf.bodies().len();
        let params = json!({ "chatId": chat, "memories": [], "items": [] });
        let done = ok(&mut dd.a, "chat.delete", params).await;
        assert_eq!(done["deleted"], true, "{row}: {done}");
        if row == "in flight" {
            assert!(!traces(&dd).contains(&chat), "{row}");
        }
        if let Some(gate) = &gate {
            gate.open();
        }
        dd.to("22 23:59").await;
        for body in &dd.tf.bodies()[sent..] {
            assert!(!body.contains(&words), "{row}: sent after the delete");
        }
        let home = dd.home().to_path_buf();
        until("the cleaning", || {
            let file = home.join("chats").join(&chat).join("deleted.json");
            std::fs::read_to_string(file).is_ok_and(|text| !text.contains("purge"))
        })
        .await;
        assert!(!traces(&dd).contains(&chat), "{row}: a line of it is left");
        let runs: Vec<Value> = dd
            .runs()
            .into_iter()
            .map(|run| run["ended"].clone())
            .collect();
        assert!(runs.iter().all(|ended| !ended.is_null()), "{row}: {runs:?}");
        let watermarks: Vec<Value> = ledger(dd.home())
            .into_iter()
            .filter(|line| line["event"]["kind"] == "watermark")
            .collect();
        let of = |chat: &str| {
            watermarks
                .iter()
                .filter(|line| line.to_string().contains(chat))
                .count()
        };
        assert_eq!(
            of(&chats[1 - gone]),
            1,
            "{row}: the other is read once: {watermarks:?}"
        );
        if ["before", "in flight", "half", "stored"].contains(&row) {
            assert_eq!(of(&chat), 0, "{row}: {watermarks:?}");
        }
        dd.stop().await;
    }
}

/// An open candidate with a source from each of these chats, whose claim ends with `more`.
pub fn a_claim_of_both(off: &Off, chats: &[String; 2], more: &str) {
    let proof = |n: usize, task: &str| {
        json!({
            "place": { "chat": chats[n], "task": task, "message": 1, "span": 0 },
            "sent": format!("2026-12-2{n}T09:00:00.000Z"),
            "first": format!("2026-12-2{n}T09:00:00.000Z"),
            "day": format!("2026-12-2{n}"), "origin": "typed",
            "words": { "snippet": [format!("MARK-CHAT{n} words")], "question": null },
            "rule": false, "everywhere": false, "corrects": false, "remembered": false,
        })
    };
    let item = json!({
        "id": "c0000001", "chats": chats, "state": "open", "project": PA, "kind": "preference",
        "claim": format!("{MARK} tokens=2000 key=d1 end.{more}"), "path": null,
        "appliesWhen": "When it matters.", "made": "2026-12-21T16:35:00.000Z",
        "fresh": "2026-12-21", "unseen": false, "failed": null,
        "compared": "2026-12-21T16:35:00.000Z", "proofs": [proof(0, TK1), proof(1, TK2)],
        "contradicts": [], "against": [], "debated": null, "text": null,
        "rejectedBefore": null, "rejected": null, "item": null,
    });
    let state = off.home.open();
    state
        .change(svapna_dream::By::User, |_| {
            vec![svapna_dream::Change::Put {
                store: svapna_dream::ItemStore::Candidates,
                scope: crate::build::scope_of("PA"),
                id: crate::nodes::id("c0000001"),
                item: item.as_object().expect("an item").clone(),
            }]
        })
        .expect("the claim");
    drop(state);
}

/// T-D10a-44 e: a debate on a claim from both chats is in flight.
#[tokio::test(flavor = "multi_thread")]
async fn t44_deleted_during_a_debate() {
    let (off, chats) = some_chats::<2>("t44e");
    a_claim_of_both(&off, &chats, "");
    off.tf.always(A::Good(60));
    let how = How {
        real_steps: true,
        ..How::default()
    };
    let mut dd = off.start(&how).await;
    let mut waited = 0;
    while !(dd.tf.keys().contains(&"d1".to_owned()) && dd.tf.in_flight() > 0) {
        dd.fc.advance(Duration::from_secs(10));
        dd.settle().await;
        waited += 1;
        assert!(waited < 200, "no debate: {:?}", dd.tf.sent());
    }
    let sent = dd.tf.bodies().len();
    let params = json!({ "chatId": chats[0], "memories": [], "items": [] });
    ok(&mut dd.a, "chat.delete", params).await;
    dd.to("22 23:59").await;
    let after = &dd.tf.bodies()[sent..];
    assert!(after.iter().all(|body| !body.contains("MARK-CHAT0")));
    let debates = after.iter().filter(|body| body.contains("You are the "));
    assert_eq!(debates.count(), 0, "no further debate call");
    assert!(after.len() <= 2, "one more grouping call at most");
    let home = dd.home().to_path_buf();
    let known = home.join("chats").join(&chats[0]).join("deleted.json");
    until("the cleaning", || {
        std::fs::read_to_string(&known).is_ok_and(|text| !text.contains("purge"))
    })
    .await;
    assert!(!traces(&dd).contains(&chats[0]));
    let left = home
        .join("dreams")
        .join("candidates")
        .join(format!("{PA}.json"));
    let left = std::fs::read_to_string(left).expect("candidates");
    assert!(
        !left.contains(&chats[0]) && left.contains("MARK-CHAT1"),
        "{left}"
    );
    dd.stop().await;
}

/// How many answers of the reading the traces hold.
fn read_so_far(dd: &Dd) -> usize {
    traces(dd).matches("\"key\":\"a:").count()
}

/// Lets the night go on until reading has stored this many answers, no further than `limit`, and holds it there.
pub async fn held_after(dd: &Dd, answers: usize, limit: &str) -> crate::own::Gate {
    let line = "appended runs/R/observations.jsonl";
    let mut gate = dd.seam.gate(line);
    loop {
        let what = format!("one more answer than {}", read_so_far(dd));
        until_by(dd, limit, &what, || gate.reached()).await;
        if read_so_far(dd) == answers {
            return gate;
        }
        let next = dd.seam.gate(line);
        gate.open();
        gate = next;
    }
}

/// How often the words of a chat were sent, counts left out.
fn times_sent(dd: &Dd, words: &str) -> usize {
    let (all, bodies) = (dd.tf.all(), dd.tf.bodies());
    let asked = all.iter().zip(&bodies).filter(|(seen, _)| !seen.count);
    asked.filter(|(_, body)| body.contains(words)).count()
}

async fn chat_deleted(dd: &mut Dd, chat: &str) {
    let params = json!({ "chatId": chat, "memories": [], "items": [] });
    let done = ok(&mut dd.a, "chat.delete", params).await;
    assert_eq!(done["deleted"], true, "{done}");
}

async fn all_clean(dd: &Dd, chat: &str) {
    let file = dd.home().join("chats").join(chat).join("deleted.json");
    until("the cleaning", || {
        std::fs::read_to_string(&file).is_ok_and(|text| !text.contains("purge"))
    })
    .await;
    assert!(!traces(dd).contains(chat), "a line of it is left");
}

/// How many lines of the ledger say that a chat was read.
fn read_marks(dd: &Dd, chat: &str) -> usize {
    let lines = ledger(dd.home()).into_iter();
    let marks = lines.filter(|line| line["event"]["kind"] == "watermark");
    marks.filter(|line| line.to_string().contains(chat)).count()
}

pub fn real() -> How {
    How {
        real_steps: true,
        ..How::default()
    }
}

/// T-D10a-41: a night that was stopped after two answers goes on without the chat that went meanwhile, and pays for no answer twice.
#[tokio::test(flavor = "multi_thread")]
async fn t41_a_stopped_night_goes_on() {
    let (off, chats) = some_chats::<3>("t41n");
    off.tf.always(A::Good(60));
    let mut dd = off.start(&real()).await;
    let gate = held_after(&dd, 2, "22 23:59").await;
    set(&mut dd, json!({ "enabled": false })).await;
    gate.open();
    dd.settle().await;
    let marks = [0, 1, 2].map(|n| format!("MARK-CHAT{n}"));
    let sent = marks.each_ref().map(|words| times_sent(&dd, words));
    assert_eq!(sent.iter().sum::<usize>(), 2, "{sent:?}");
    assert!(dd.runs()[0]["ended"].is_null(), "{:?}", dd.runs());
    let gone = sent.iter().position(|times| *times == 1).expect("one");
    let kept = sent.iter().rposition(|times| *times == 1).expect("one");
    let new = sent.iter().position(|times| *times == 0).expect("one");
    let stored = traces(&dd);
    assert!(stored.contains(&chats[gone]) && stored.contains(&chats[kept]));

    chat_deleted(&mut dd, &chats[gone]).await;
    all_clean(&dd, &chats[gone]).await;
    assert!(traces(&dd).contains(&chats[kept]));
    say_yes(&mut dd, &["gemini"]).await;
    dd.to("23 09:00").await;
    let runs = dd.runs();
    assert_eq!(runs.len(), 1, "the same run: {runs:?}");
    assert!(!runs[0]["ended"].is_null(), "{runs:?}");
    let sent = marks.each_ref().map(|words| times_sent(&dd, words));
    assert_eq!(sent, [1, 1, 1], "each once, the deleted one before it went");
    let marks = [gone, kept, new].map(|n| read_marks(&dd, &chats[n]));
    assert_eq!(marks, [0, 1, 1]);
    assert!(!traces(&dd).contains(&chats[gone]));
    dd.stop().await;
}

/// On the bench from CH1 alone, and due on the night of 25 Dec.
pub const DUE: &str = "mrdw0001";

fn due_tonight() -> Setup {
    due_as("Due tonight")
}

/// The same with this title.
pub fn due_as(title: &str) -> Setup {
    let mut setup = super::reject::benched();
    let said = typed(CH1, 9, "MARK-DUE keep log lines short");
    setup.words[0][8].clone_from(&said.words);
    let file = convention(title, std::slice::from_ref(&said));
    setup.files.add(&bench(DUE), file);
    let file = setup.files.node(&bench(DUE));
    let claim = Claim::new(
        DUE,
        "convention",
        "Keep log lines short.",
        std::slice::from_ref(&said),
    );
    setup.changes.extend([
        approved(DUE, &file),
        bench_line(DUE, BenchState::Probation, "2026-12-12"),
        said.line(DUE),
        claim.accepted("none").benched(false).put("PA"),
    ]);
    setup
}

/// T-D10a-44 f and j, with a memory from the chat alone that is due: the chat goes after the last answer, after the run is applied, or not at all.
#[tokio::test(flavor = "multi_thread")]
async fn t44_what_was_due_that_night() {
    for row in ["f", "j", "never"] {
        let mut dd = started(due_tonight(), "t44f", "25 21:55").await;
        let gate = match row {
            "f" => Some(held_after(&dd, 3, "26 03:00").await),
            "j" => {
                let gate = dd.seam.gate("placed runs/R/applied");
                until_by(&dd, "26 03:00", "the run is applied", || gate.reached()).await;
                Some(gate)
            }
            _ => None,
        };
        let sent = dd.tf.bodies().len();
        if let Some(gate) = gate {
            chat_deleted(&mut dd, CH1).await;
            gate.open();
        }
        dd.to("26 04:00").await;
        for body in &dd.tf.bodies()[sent..] {
            assert!(row == "never" || !body.contains("MARK-DUE"), "{row}");
        }
        let runs = dd.runs();
        assert_eq!(runs.len(), 1, "{row}: {runs:?}");
        assert!(!runs[0]["ended"].is_null(), "{row}: {runs:?}");
        if row != "never" {
            all_clean(&dd, CH1).await;
        }
        let is_live = row != "f";
        assert_eq!(is_there(&dd, &live(DUE)), is_live, "{row}");
        assert!(!is_there(&dd, &bench(DUE)), "{row}");
        assert_eq!(is_there(&dd, &stone(DUE)), !is_live, "{row}");
        assert_eq!(read_marks(&dd, CH1) > 0, is_live, "{row}");
        assert_ne!(read_marks(&dd, CH2), 0, "{row}: the other one is read");
        dd.stop().await;
    }
}

/// A claim from each of these chats that waits to be sorted, and ends with `more`.
pub fn a_claim_of_each(off: &Off, chats: &[String; 2], more: &str) {
    let state = off.home.open();
    let items = [TK1, TK2].iter().enumerate().map(|(n, task)| {
        let citation = json!({
            "chat": chats[n], "task": task, "message": 1, "span": 0,
            "sent": "2026-12-14T08:00:00.000Z", "origin": "typed",
            "snippet": [format!("MARK-CHAT{n} words")], "question": null,
        });
        let observation = json!({
            "id": format!("ob{n}"), "project": PA, "kind": "convention",
            "claim": format!("{MARK} tokens=4000 key=g2 end. MARK-CLAIM{n}{more}"),
            "path": null, "appliesWhen": "always", "standingRule": false, "everywhere": false,
            "correctsAgent": false, "memory": null, "noTypedSupport": false,
            "citations": [citation],
        });
        let node = format!("c000000{n}");
        let item = json!({
            "id": node, "chats": [chats[n]], "state": "ungrouped", "observation": observation,
        });
        svapna_dream::Change::Put {
            store: svapna_dream::ItemStore::Candidates,
            scope: crate::build::scope_of("PA"),
            id: crate::nodes::id(&node),
            item: item.as_object().expect("an item").clone(),
        }
    });
    let items: Vec<_> = items.collect();
    let seeded = state.change(svapna_dream::By::User, |_| items);
    seeded.expect("the claims");
    drop(state);
}

/// T-D10a-44 d: the call that sorts claims of both chats is in flight.
#[tokio::test(flavor = "multi_thread")]
async fn t44_deleted_while_claims_are_sorted() {
    let (off, chats) = some_chats::<2>("t44d");
    a_claim_of_each(&off, &chats, "");
    off.tf.always(A::Good(60));
    let mut dd = off.start(&real()).await;
    let mut waited = 0;
    while !(dd.tf.times("g2") == 1 && dd.tf.in_flight() > 0) {
        dd.fc.advance(Duration::from_secs(10));
        dd.settle().await;
        waited += 1;
        assert!(waited < 200, "nothing is sorted: {:?}", dd.tf.sent());
    }
    let asked = dd.tf.bodies().pop().expect("a body");
    assert!(asked.contains("MARK-CLAIM0") && asked.contains("MARK-CLAIM1"));
    let sent = dd.tf.bodies().len();
    chat_deleted(&mut dd, &chats[0]).await;
    dd.to("22 23:59").await;
    let after = &dd.tf.bodies()[sent..];
    let is_of_it = |body: &String| body.contains("MARK-CHAT0") || body.contains("MARK-CLAIM0");
    assert!(!after.iter().any(is_of_it), "{after:?}");
    assert!(
        dd.tf.times("g2") <= 2,
        "one more at most: {:?}",
        dd.tf.sent()
    );
    all_clean(&dd, &chats[0]).await;
    let file = dd.home().join("dreams").join("candidates");
    let left = std::fs::read_to_string(file.join(format!("{PA}.json"))).expect("candidates");
    assert!(
        !left.contains(&chats[0]) && !left.contains("MARK-CLAIM0"),
        "{left}"
    );
    assert!(left.contains("MARK-CLAIM1"), "{left}");
    let runs = dd.runs();
    assert!(runs.iter().all(|run| !run["ended"].is_null()), "{runs:?}");
    dd.stop().await;
}
