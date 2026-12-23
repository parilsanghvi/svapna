//! Tool labels (TL): U2-47 and 49 against `display`, U2-50 and 52.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::w::*;

/// The chat's calls as (name, label), in order.
fn labels(events: impl IntoIterator<Item = Value>) -> Vec<(String, String)> {
    events
        .into_iter()
        .filter(|e| e["type"] == "toolCall")
        .map(|e| (word(&e["name"]), word(&e["label"])))
        .collect()
}

/// Each `chat.event` or `chat.get` entry's event.
fn inner(events: &[Value]) -> Vec<Value> {
    events.iter().map(|e| e["event"].clone()).collect()
}

/// Denies the command that says so, and allows the rest.
fn deny_one(e: &Value) -> Option<&'static str> {
    let denied = e.to_string().contains("DENIED");
    Some(if denied { "deny" } else { "allowOnce" })
}

/// U2-50: for every tool, and for a denied, a failed, a malformed and a never-run call, the label is the same live, stored, in `chat.get` and on a replay after a restart that finds the private copy gone.
#[tokio::test]
async fn u50_live_equals_stored() {
    let g = G::with("u50", with_config(NO_RESUME));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.d.tt.push_all([
        calls(&[
            rd("src/a.txt"),
            call("list", &json!({ "path": "src" })),
            call("search", &json!({ "pattern": "a2" })),
            ed("src/a.txt", "a2", "A2"),
            wr("src/new.txt", "new\n"),
            sh("echo ONE"),
        ]),
        calls(&[sh("echo DENIED")]),
        calls(&[rd("src/none.txt")]),
        calls(&[call("read_file", &json!({}))]),
        calls(&[ed("src/a.txt", "not there", "x"), finish("early")]),
        fin("done"),
    ]);
    let ev = run_with(&g.d, &mut c, &chat.id, deny_one).await;
    assert_eq!(g.d.tt.remaining(), 0, "unused replies: {ev:#?}");
    let live = labels(ev.iter().map(|(_, e)| e.clone()));
    let want = [
        ("read_file", "Reading src/a.txt…"),
        ("list", "Listing src…"),
        ("search", "Searching for a2…"),
        ("edit_file", "Editing src/a.txt…"),
        ("write_file", "Writing src/new.txt…"),
        ("run_shell", "Running echo ONE…"),
        ("run_shell", "Running echo DENIED…"),
        ("read_file", "Reading src/none.txt…"),
        ("read_file", "Reading a file…"),
        ("edit_file", "Editing src/a.txt…"),
        ("finish_task", "Finishing the task…"),
        ("finish_task", "Finishing the task…"),
    ];
    let want: Vec<_> = want
        .iter()
        .map(|(name, label)| ((*name).to_owned(), (*label).to_owned()))
        .collect();
    assert_eq!(live, want);
    let outcomes: Vec<String> = of_type(&ev, "toolResult")
        .iter()
        .map(|e| word(&e["outcome"]))
        .collect();
    for outcome in ["ok", "error", "notRun"] {
        assert!(outcomes.iter().any(|o| o == outcome), "{outcomes:?}");
    }
    for r in of_type(&ev, "toolResult") {
        assert!(r.get("label").is_none(), "{r}");
    }

    assert_eq!(labels(g.d.messages(&chat.id)), want, "stored");
    let got = get(&mut c, &chat.id).await;
    let events = got["events"].as_array().expect("events");
    assert_eq!(labels(inner(events)), want, "chat.get");
    g.settled(&chat).await;
    drop(c);
    let aside = chat.clone.with_extension("aside");
    let g = g
        .restart(|_| std::fs::rename(&chat.clone, &aside).expect("the copy moves"))
        .await;
    let replay = replayed(&g, &chat).await;
    assert_eq!(labels(inner(&replay)), want, "a replay after the restart");
    std::fs::rename(&aside, &chat.clone).expect("the copy comes back");
}

/// What a label names, without its verb and last ellipsis.
#[track_caller]
fn named(label: &str) -> String {
    let verbs = [
        "Reading ",
        "Listing ",
        "Writing ",
        "Searching for ",
        "Running ",
    ];
    let rest = verbs.iter().find_map(|v| label.strip_prefix(v));
    let rest = rest.unwrap_or_else(|| panic!("no verb: {label}"));
    rest.strip_suffix('…').expect("an ellipsis").to_owned()
}

/// U2-47, 49: what the running line names, the finished one names too, in the same letters and slashes, for each way of writing a path and for hostile text.
#[tokio::test]
async fn u47_u49_the_label_and_display_agree() {
    let g = G::new("u47");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let absolute = chat.clone.join("src").join("a.txt");
    let absolute = absolute.to_str().expect("utf-8").to_owned();
    let (drive, rest) = absolute.split_at(1);
    let other = if drive == drive.to_uppercase() {
        drive.to_lowercase()
    } else {
        drive.to_uppercase()
    };
    let read = |path: &str| call("read_file", &json!({ "path": path }));
    let odd = "src/\u{202e}od\u{200b}d.txt";
    let rows = [
        (read("src/a.txt"), Some("src/a.txt")),
        (read(r"src\a.txt"), Some("src/a.txt")),
        (read(&absolute), Some("src/a.txt")),
        (read(&absolute.replace('\\', "/")), Some("src/a.txt")),
        (read(&format!("{other}{rest}")), Some("src/a.txt")),
        (call("list", &json!({ "path": "." })), Some(".")),
        (call("list", &json!({ "path": "src" })), Some("src")),
        (wr(odd, "odd\n"), Some(odd)),
        (
            call("search", &json!({ "pattern": "a\u{202e}1\u{200b}<b>" })),
            None,
        ),
        (sh("echo a\u{202e}b\tc \u{200b}'<img src=x>'"), None),
    ];
    let parts: Vec<Value> = rows.iter().map(|(part, _)| part.clone()).collect();
    g.d.tt
        .push_all([calls(&parts), say("ok"), say("still stopping")]);
    let ev = g.go(&mut c, &chat).await;
    let calls = of_type(&ev, "toolCall");
    assert_eq!(calls.len(), rows.len());
    for (called, (_, want)) in calls.iter().zip(&rows) {
        let label = word(&called["label"]);
        let shown = named(&label);
        let results = of_type(&ev, "toolResult");
        let result = results.iter().find(|r| r["callId"] == called["callId"]);
        let result = result.expect("a result");
        assert_eq!(result["outcome"], "ok", "{result}");
        let display = word(&result["display"]);
        assert!(display.contains(&shown), "{label:?} and {display:?}");
        if let Some(want) = want {
            assert_eq!(shown, *want, "{label:?}");
        }
    }
    let command = word(&calls.last().expect("the command")["label"]);
    assert!(!command.contains(['\u{202e}', '\t']), "{command:?}");
}

/// The first request a daemon sends on a crash image of `g`'s home, once `change` has been at it.
async fn first_request(g: &G, chat: &str, label: &str, change: impl FnOnce(&Path)) -> Req {
    let image = crash_image(&g.d, label);
    change(&image.path);
    let d = start_image(&g.w, image, &g.d, &Opts::default());
    let hold = gate();
    d.tt.push(say("ok").with_step(0, Step::Gate(hold)));
    let c = d.client().await;
    eventually_within(60, "the resumed run asks", || {
        !d.tt.model_requests().is_empty()
    })
    .await;
    let first = d.tt.model_requests().remove(0);
    let resumed = recs(&d, chat, "resumed");
    assert_eq!(resumed.len(), 1, "{label}");
    drop(c);
    let _ = d.daemon.stop().await.expect("stop");
    first
}

/// U2-52, and U2-59's part over a restart: the history that stored calls give is the same, byte for byte, with labels and times in their records and without; a call's own argument `label` stays.
#[tokio::test]
async fn u52_the_history_has_no_label() {
    let g = G::new("u52");
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    g.d.tt.push_all([
        calls(&[rd("src/a.txt"), ed("src/a.txt", "a2", "A2"), sh("echo ONE")]),
        quick_503(),
        fin("first"),
    ]);
    g.go(&mut c, &chat).await;
    g.settled(&chat).await;
    idle(&mut c, &chat.id).await;
    let own = json!({ "path": "src/b.txt", "label": "MY-LABEL", "storedAt": "MY-TIME" });
    let hold = gate();
    let held = say("ok").with_step(0, Step::Gate(hold.clone()));
    let sent = g.d.tt.model_requests().len();
    let replies = vec![
        calls(&[call("read_file", &own)]),
        calls(&[ed("src/b.txt", "b2", "B2")]),
        held,
    ];
    g.begin(&mut c, &chat, replies).await;
    until_so(&mut c, &chat, "the held call", || {
        g.d.tt.model_requests().len() == sent + 3
    })
    .await;
    let live = g.d.tt.model_requests().pop().expect("the held request");
    let records = g.d.messages(&chat.id);
    assert_eq!(made(&records).iter().filter(|m| m.contains('…')).count(), 6);

    let new = first_request(&g, &chat.id, "u52n", |_| {}).await;
    let old = first_request(&g, &chat.id, "u52o", |home| aged(home, &chat.id)).await;
    assert_eq!(
        String::from_utf8_lossy(&new.raw),
        String::from_utf8_lossy(&old.raw)
    );
    for r in [&live, &new, &old] {
        let args: Vec<&Value> = r.body["contents"]
            .as_array()
            .expect("contents")
            .iter()
            .flat_map(|c| c["parts"].as_array().into_iter().flatten())
            .map(|p| &p["functionCall"]["args"])
            .filter(|a| a["label"].is_string())
            .collect();
        assert_eq!(args, [&own], "the call's own arguments");
    }
    let was = live.body["contents"].as_array().expect("contents");
    let now = new.body["contents"].as_array().expect("contents");
    let before = was.len() - 1;
    assert_eq!(now[..before], was[..before], "the history as it was sent");
    hold.add_permits(1);
    tokio::time::timeout(Duration::from_secs(60), g.rest(&mut c, &chat))
        .await
        .expect("the run ends");
    body(&g.d.tt.requests(), &g.d.messages(&chat.id));
}
