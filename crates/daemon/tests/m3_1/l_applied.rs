//! `memory_applied` (MA): T-M3-58 to 63, 65 to 69 and 18.

use std::sync::Arc;

use serde_json::{Value, json};
use svapna_agent::tools::memory_applied::{answer, distinct, kept_note};

use crate::fix::*;
use crate::h::snap;
use crate::nodes::PA;
use crate::r::{MODEL, R};
use crate::support::{Client, call, turn};
use crate::t::*;
use crate::w::*;

fn applied(id: &str, scope: &str, in_root: bool, opened: bool) -> Value {
    json!({ "id": id, "scope": scope, "inRoot": in_root, "opened": opened })
}

/// The same as its call keeps it, with the title it has in MEM.
fn kept(id: &str, scope: &str, in_root: bool, opened: bool) -> Value {
    let mut item = applied(id, scope, in_root, opened);
    item["title"] = json!(title(id));
    item
}

fn not(id: &str, reason: &str) -> Value {
    json!({ "id": id, "reason": reason })
}

/// The answer's lines for ids recorded and not.
fn told(recorded: &[&str], refused: &[&str]) -> String {
    let mut lines: Vec<String> = recorded
        .iter()
        .map(|id| format!("{id}: recorded"))
        .collect();
    lines.extend(refused.iter().map(|id| format!("{id}: not recorded")));
    if !refused.is_empty() {
        lines.push(ONLY.to_owned());
    }
    lines.join("\n")
}

/// T-M3-58, 61, 85 (MA2, MA4, MA7, RC1, R16): what a task was shown or opened is recorded, with which of the two it was; what was only listed isn't, nor what it can't see, and the answer doesn't say why.
#[tokio::test(flavor = "multi_thread")]
async fn t58_what_counts() {
    let w = W::holding("counts", &mem_x(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let good = [U1, U3, A3, A2];
    let bad = [
        A4,
        "abcdefgh",
        "00000000",
        "zzzzzzzz",
        B1,
        "root",
        "NOT AN ID",
    ];
    let every = [&good[..], &bad[..]].concat();
    let turns: [&[Value]; 3] = [&[mo(A3)], &[mo(A2)], &[ma(&every)]];
    let got = calls(&w, &mut c, &chat, &turns).await;
    let model = w.starts(&chat)[0]["model"].clone();
    assert_eq!(got[2].answer(), ("ok", told(&good, &bad).as_str()));
    assert_eq!(got[2].display, "memory_applied: 4 recorded, 7 not recorded");
    let mut refused = vec![not(A4, "notOpened")];
    refused.extend(bad[1..].iter().map(|id| not(id, "unknown")));
    let want = json!({
        "applied": [
            kept(U1, "user", true, false),
            kept(U3, "user", true, false),
            kept(A3, "project", true, true),
            kept(A2, "project", false, true),
        ],
        "refused": refused,
        "model": model,
    });
    assert_eq!(got[2].memory, want);
    nothing_stored_is_sent(&w, &mut c, &chat).await;

    let chat = w.chat(&mut c, "pa").await;
    let turns: [&[Value]; 2] = [&[mo(A2)], &[ma(&good)]];
    let got = calls(&w, &mut c, &chat, &turns).await;
    assert_eq!(got[1].text, told(&good, &[]));
    assert_eq!(got[1].display, "memory_applied: 4 recorded");
    w.stop().await;
}

/// T-M3-59, 62, 63, 86 (MA2, MA3, RC2): calls of one turn are judged in order, an id is recorded once with its first note, and one refused can be recorded once it is opened.
#[tokio::test(flavor = "multi_thread")]
async fn t59_t62_t63_order_and_repeats() {
    let w = W::holding("order", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    let got = calls(&w, &mut c, &chat, &[&[mo(A2), ma(&[A2])]]).await;
    assert_eq!(
        got[1].memory["applied"],
        json!([kept(A2, "project", false, true)])
    );

    let chat = w.chat(&mut c, "pa").await;
    let turns: [&[Value]; 5] = [
        &[ma(&[A2]), mo(A2)],
        &[ma(&[A2])],
        &[noted(&[U1, U1], "first")],
        &[noted(&[U1, A1], "second")],
        &[mo(U1), noted(&[U1], "third")],
    ];
    let got = calls(&w, &mut c, &chat, &turns).await;
    let after = calls(&w, &mut c, &chat, &[&[noted(&[U1], "fourth")]]).await;
    calls_and_fin(&w, &mut c, &chat, &[]).await;
    assert_eq!(got[0].memory["refused"], json!([not(A2, "notOpened")]));
    assert_eq!(got[2].text, told(&[A2], &[]));
    assert_eq!(got[3].text, told(&[U1], &[]));
    assert_eq!(
        got[3].memory["applied"],
        json!([kept(U1, "user", true, false)])
    );
    assert_eq!(got[3].memory["note"], "first");
    assert_eq!(got[4].text, told(&[U1, A1], &[]));
    assert_eq!(got[4].display, "memory_applied: 2 recorded");
    assert_eq!(
        got[4].memory["applied"],
        json!([kept(A1, "project", true, false)])
    );
    for again in [&got[6], &after[0]] {
        assert_eq!(again.answer(), ("ok", told(&[U1], &[]).as_str()));
        assert_eq!(again.memory["applied"], json!([]));
        assert!(again.memory.get("note").is_none(), "{}", again.memory);
    }
    let fm = fm(&w, &chat);
    let model = w.starts(&chat)[0]["model"].clone();
    let with = |mut item: Value, at: &Value, note: Option<&str>| {
        item["at"] = at.clone();
        item["model"] = model.clone();
        if let Some(note) = note {
            item["note"] = json!(note);
        }
        item
    };
    assert_eq!(
        fm["declared"],
        json!([
            with(applied(A2, "project", false, true), &got[2].at, None),
            with(applied(U1, "user", true, false), &got[3].at, Some("first")),
            with(
                applied(A1, "project", true, false),
                &got[4].at,
                Some("second")
            ),
        ])
    );
    let first = with(not(A2, "notOpened"), &got[0].at, None);
    assert_eq!(fm["refused"], json!([first]), "kept after it was recorded");
    w.stop().await;
}

/// T-M3-60, 96 (RC1, MA2, MA4): without an open, whose memory an id is and why it was refused come from the list of files, and no memory is read but a newly recorded one, for its title.
#[tokio::test(flavor = "multi_thread")]
async fn t60_from_the_list_of_files() {
    let u = Arc::new(U::of("list", &mem_x()));
    let r = R::on(&u, PA).await;
    r.calls(&[]).await;
    u.steps.taken();
    r.calls(&[]).await;
    let section = u.steps.taken();
    let got = r.call(ma(&[U3, A1, A2, "abcdefgh"])).await;
    let steps = u.steps.taken();
    let read = |more: &[&str]| {
        let more: Vec<String> = more.iter().map(|step| (*step).to_owned()).collect();
        [&section[..], &more[..]].concat()
    };
    assert_eq!(steps, read(&["tree", "user/t5v6w7y8", "PA/0d4vh8tr"]));
    let want = json!({
        "applied": [kept(U3, "user", true, false), kept(A1, "project", true, false)],
        "refused": [not(A2, "notOpened"), not("abcdefgh", "unknown")],
        "model": MODEL,
    });
    assert_eq!(got.memory, want);
    r.call(ma(&[U3, A1, A2])).await;
    assert_eq!(u.steps.taken(), read(&["tree"]), "nothing is new");
}

/// T-M3-61 (MA4, MN5): the answers for a memory only listed, a benched one, a deleted one, another project's and none at all differ in the id alone.
#[tokio::test(flavor = "multi_thread")]
async fn t61_refusals_tell_nothing() {
    let u = Arc::new(U::of("tells", &mem()));
    let r = R::on(&u, PA).await;
    let bad = [A4, "00000000", "zzzzzzzz", B1, "n0n0n0n0"];
    let parts: Vec<Vec<Value>> = bad.iter().map(|id| vec![ma(&[id])]).collect();
    let mut turns: Vec<&[Value]> = vec![];
    let opened = [mo(A1)];
    turns.push(&opened);
    turns.extend(parts.iter().map(Vec::as_slice));
    let got = r.calls(&turns).await;
    for (got, id) in got[1..].iter().zip(bad) {
        assert_eq!(got.answer(), ("ok", told(&[], &[id]).as_str()));
        assert_eq!(got.display, "memory_applied: 0 recorded, 1 not recorded");
    }
    let got = r.call(ma(&[A1, A4])).await;
    assert_eq!(
        got.text,
        format!("{A1}: recorded\n{A4}: not recorded\n{ONLY}")
    );
}

/// T-M3-65 (MA5): what is kept of a note, cut first and checked then.
#[test]
fn t65_the_note() {
    let a = |n: usize| "a".repeat(n);
    let face = "\u{1F600}";
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let wide = |text: &str| format!("{}{text}{}", " ".repeat(150), " ".repeat(150));
    let kept = [
        (a(200), Some(a(200))),
        (a(201), Some(a(200))),
        (face.repeat(201), Some(face.repeat(200))),
        (wide("x"), Some("x".to_owned())),
        ("   ".to_owned(), None),
        (String::new(), None),
        ("\n\t\n".to_owned(), None),
        (format!("{}\u{202E}", a(200)), Some(a(200))),
        (family.to_owned(), Some(family.to_owned())),
        (
            "</memory-root>".to_owned(),
            Some("</memory-root>".to_owned()),
        ),
        (a(5_000), Some(a(200))),
    ];
    for (note, want) in kept {
        assert_eq!(kept_note(Some(&note)), Ok(want), "{note:?}");
    }
    assert_eq!(kept_note(None), Ok(None));
    let refused = [
        format!("{}\u{202E}", a(199)),
        "a\nb".to_owned(),
        "a\tb".to_owned(),
        "a\u{200B}b".to_owned(),
        "a\u{E0041}b".to_owned(),
    ];
    for note in refused {
        assert_eq!(kept_note(Some(&note)), Err(NOTE), "{note:?}");
    }
}

/// T-M3-65, 66 (MA3, MA5): a note is stored with a newly recorded id and never else, and a bad one is answered last, whatever became of the ids.
#[tokio::test(flavor = "multi_thread")]
async fn t66_when_a_note_is_stored() {
    let u = Arc::new(U::of("notes", &mem()));
    let r = R::on(&u, PA).await;
    let bad = "a\nb";
    let long = format!("  {}", "n".repeat(201));
    let turns: [&[Value]; 6] = [
        &[noted(&[A4], "good")],
        &[noted(&[A4, U1], bad)],
        &[noted(&[A4], bad)],
        &[noted(&[U1], bad)],
        &[noted(&[U2, A1, A3], &long)],
        &[noted(&[U2], "later")],
    ];
    let got = r.calls(&turns).await;
    let none = told(&[], &[A4]);
    assert_eq!(got[0].text, none);
    assert_eq!(
        got[1].text,
        format!("{A4}: not recorded\n{U1}: recorded\n{ONLY}\n{NOTE}")
    );
    assert_eq!(got[2].text, format!("{none}\n{NOTE}"));
    assert_eq!(got[3].text, format!("{U1}: recorded\n{NOTE}"));
    assert_eq!(got[4].text, told(&[U2, A1, A3], &[]), "a cut says nothing");
    for (n, got) in got.iter().enumerate() {
        let want = if n == 4 {
            json!("n".repeat(200))
        } else {
            Value::Null
        };
        assert_eq!(got.memory["note"], want, "{n}");
        assert_eq!(got.memory.get("note").is_some(), n == 4, "{n}");
        assert_eq!(got.outcome, "ok");
    }
    assert_eq!(got[4].memory["applied"].as_array().map(Vec::len), Some(3));
}

/// T-M3-67 (MA4, DS2): an id is compared, answered and stored by its first 64 characters, on one line.
#[tokio::test(flavor = "multi_thread")]
async fn t67_the_echoed_id() {
    let u = Arc::new(U::of("echo", &mem()));
    let r = R::on(&u, PA).await;
    let n = |count: usize| "n".repeat(count);
    let rows = [
        (n(64), n(64)),
        (format!("{}x", n(64)), n(64)),
        ("\u{1F600}".repeat(65), "\u{1F600}".repeat(64)),
        ("<".repeat(65), r"\u003c".repeat(64)),
        (
            "a\n0d4vh8tr: recorded".to_owned(),
            r"a\u000a0d4vh8tr: recorded".to_owned(),
        ),
        ("\u{202E}".to_owned(), r"\u202e".to_owned()),
        (String::new(), String::new()),
        (format!("{A1}{}", n(60)), format!("{A1}{}", n(56))),
    ];
    for (id, shown) in &rows {
        let got = r.call(ma(&[id])).await;
        assert_eq!(got.text, format!("{shown}: not recorded\n{ONLY}"));
        assert_eq!(got.memory["refused"], json!([not(shown, "unknown")]));
        assert_eq!(got.text.lines().count(), 2);
    }
    let (one, two) = (format!("{}aaaaaa", n(64)), format!("{}bbbbbb", n(64)));
    let got = r.call(ma(&[&one, &two])).await;
    assert_eq!(got.text, told(&[], &[&n(64)]));
    assert_eq!(got.memory["refused"].as_array().map(Vec::len), Some(1));
    assert_eq!(got.display, "memory_applied: 0 recorded, 1 not recorded");
    let (one, two) = (format!("{}a", n(63)), format!("{}b", n(63)));
    let got = r.call(ma(&[&one, &two])).await;
    assert_eq!(got.text, told(&[], &[&one, &two]));
    let long = format!("{A1}{}", n(60));
    let got = r.call(ma(&[A1, &long])).await;
    assert_eq!(got.display, "memory_applied: 1 recorded, 1 not recorded");

    let ids: Vec<String> = [A1, A2, A1, A3, A2].map(str::to_owned).into();
    assert_eq!(distinct(&ids), [A1, A2, A3], "call order");
    let two = [(A1.to_owned(), true), (A2.to_owned(), false)];
    let want = format!("{A1}: recorded\n{A2}: not recorded\n{ONLY}\n{NOTE}");
    assert_eq!(answer(&two, Some(NOTE)), want);
}

/// T-M3-68 (MA6, UH3, P2.5 F2, M3-A13): a refused id and an answer that memory isn't available let the same turn finish the task; an id that opens nothing doesn't.
#[tokio::test(flavor = "multi_thread")]
async fn t68_finishing_in_the_same_turn() {
    let w = W::holding("finish", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.tt.push(turn(&[ma(&["abcdefgh"]), finish()], "STOP"));
    ended(&w, &mut c, &chat, "finished").await;

    let same = [ma(&["abcdefgh"])];
    calls(&w, &mut c, &chat, &[&same[..]; 4]).await;

    w.tt.push(turn(&[mo("abcdefgh"), finish()], "STOP"));
    w.tt.push(fin("then"));
    ended(&w, &mut c, &chat, "finished").await;
    let got = results(&w, &chat);
    let last: Vec<(&str, &str)> = got[got.len() - 3..]
        .iter()
        .map(|g| (g.name.as_str(), g.outcome.as_str()))
        .collect();
    let want = [
        ("memory_open", "error"),
        ("finish_task", "notRun"),
        ("finish_task", "ok"),
    ];
    assert_eq!(last, want);

    w.run(&mut c, &chat).await;
    lose(&w);
    w.tt.push(turn(&[mo(A1), ma(&["abcdefgh"]), finish()], "STOP"));
    ended(&w, &mut c, &chat, "finished").await;
    let got = results(&w, &chat);
    assert_eq!(got[got.len() - 3].answer(), ("ok", OUT));
    assert_eq!(got[got.len() - 2].answer(), ("ok", OUT));
    w.stop().await;
}

/// What a task left besides its records of memory.
async fn left(w: &W, c: &mut Client, extra: &[Value]) -> (Value, String) {
    let chat = w.chat(c, "pa").await;
    let clone = crate::h24::clone_of(w.d(), &chat).await.expect("a clone");
    let r = c
        .call(
            "chat.setMode",
            json!({ "chatId": chat, "mode": "acceptEdits" }),
        )
        .await;
    assert!(r.get("result").is_some(), "{r}");
    let edit = json!({ "path": "a.txt", "oldString": "one", "newString": "two" });
    let mut parts = vec![call("read_file", &json!({ "path": "a.txt" }))];
    parts.push(call("edit_file", &edit));
    parts.extend(extra.iter().cloned());
    w.tt.push(turn(&parts, "STOP"));
    w.tt.push(fin("Changed a"));
    let events = ended(w, c, &chat, "finished").await;
    assert!(events.iter().all(|e| e["type"] != "harnessNote" || {
        let text = e["text"].as_str().unwrap_or_default();
        !text.to_lowercase().contains("memor")
    }));
    let mut record = finished(w, &chat).pop().expect("finished");
    assert_eq!(
        record["files"].as_array().map(Vec::len),
        Some(1),
        "{record}"
    );
    let fields = record.as_object_mut().expect("a record");
    for own in [
        "memory",
        "taskId",
        "at",
        "commit",
        "startCommit",
        "seq",
        "lastSeq",
    ] {
        fields.remove(own);
    }
    let tree = crate::h25::tree(&clone, "HEAD");
    (record, tree)
}

/// T-M3-69 (MA8, MN2, N6): recording changes nothing of the close, and neither tool changes a byte of memory.
#[tokio::test(flavor = "multi_thread")]
async fn t69_nothing_else_changes() {
    let mut tasks = Vec::new();
    for extra in [vec![], vec![mo(A1), noted(&[A1, A4], "used")]] {
        let w = W::holding("else", &mem(), &Opts::default()).await;
        let mut c = w.client().await;
        crate::a_open::in_git(&w.folder("pa"));
        let repo = w.lab().repo();
        let state = w.lab().home.join("memory.state.json");
        let before = (snap(&repo), std::fs::read(&state).expect("state"));
        tasks.push(left(&w, &mut c, &extra).await);
        let after = (snap(&repo), std::fs::read(&state).expect("state"));
        assert!(before == after, "memory's files changed");
        w.stop().await;
    }
    assert_eq!(tasks[0], tasks[1]);
}

/// T-M3-18 (PN8, MA2, RC1): what counts as shown is what the task was first shown, also in a later run whose section is cut further.
#[tokio::test(flavor = "multi_thread")]
async fn t18_shown_stays_shown() {
    let w = W::holding("cut-later", &mem(), &Opts::default()).await;
    let mut c = w.client().await;
    let chat = w.chat(&mut c, "pa").await;
    w.run(&mut c, &chat).await;
    let w = w.restart(&with_budget(1)).await;
    let mut c = w.client().await;
    let got = calls_and_fin(&w, &mut c, &chat, &[&[ma(&[A1, A2])]]).await;
    let last = w.tt.model_requests().pop().expect("a request");
    assert_eq!(slot(&last), None);
    assert_eq!(got[0].text, told(&[A1], &[A2]));
    assert_eq!(fm(&w, &chat)["shown"]["project"], json!([A1, A3]));
    w.stop().await;
}
