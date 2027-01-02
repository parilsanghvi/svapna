//! Finished and held tasks: D-CHANGES of the test cases (T-B4-40 to 53).

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;
use svapna_store::ChatId;

use crate::l::*;
use crate::x::*;

const APP: &str = "src/app.rs";
const LIMIT: usize = 262_144;
const TOO_LARGE: usize = 10 * 1024 * 1024;
const ODD: [&str; 5] = ["-p", "[x].txt", "a b.txt", "a.txt", "\u{e9} \u{fc}.txt"];

/// The tasks of the first chat, each by what its commit holds.
struct Tasks {
    five: String,
    again: String,
    root: String,
    big: String,
    odd: String,
    edge: String,
    none: String,
}

fn numbered(n: usize) -> String {
    (0..n).map(|i| format!("line {i}\n")).collect()
}

/// A text over the size limit, with `word` as its second line.
fn large(word: &str) -> String {
    format!("first\n{word}\n{}", "0123456789abcde\n".repeat(700_000))
}

fn name_of(i: usize) -> String {
    format!("f/{i:03}.txt")
}

/// Six real tasks and one without a change, whose commits are then replaced; the last real one stays.
async fn finished_tasks(l: L) -> (L, Tasks) {
    for n in 0..7 {
        l.done(&[a(&format!("docs/n{n}.md"))]).await;
    }
    l.closing(vec![calls(&[finish("nothing to do")])]).await;
    let real = closed_tasks(&l);
    assert_eq!(real.len(), 8, "{real:?}");
    let (ids, own): (Vec<String>, Vec<String>) = real.into_iter().unzip();
    let clone = l.chat().clone.clone();
    let l = l
        .cut(|home, _| {
            let base = gout(&clone, &["rev-parse", &format!("{}^", own[0])]);
            let put = |own: &str, parent: Option<&str>, set: &[Entry], gone: &[&str]| {
                let id = made(&clone, own, parent, set, gone);
                instead(home, &clone, own, &id);
                id
            };
            let five = put(
                &own[0],
                Some(&base),
                &[
                    f("added.txt", "one\ntwo\n"),
                    ("120000", "docs/x.md".to_owned(), b"../README.md".to_vec()),
                    ("100644", "logo.bin".to_owned(), b"\x89PNG\0x".to_vec()),
                    f(APP, "v2\nsecond\nthird\n"),
                ],
                &["README.md"],
            );
            put(&own[1], Some(&five), &[f(APP, "v2\nthird\n")], &[]);
            put(&own[2], None, &[f("a.txt", "a\n"), f("b/c.txt", "")], &[]);
            let old: Vec<Entry> = (0..200)
                .map(|i| f(&name_of(i), "old\n"))
                .chain([f("large.txt", &large("old"))])
                .collect();
            let before = made(&clone, &own[3], Some(&base), &old, &[]);
            let now: Vec<Entry> = (0..298)
                .map(|i| f(&name_of(i), "new\n"))
                .chain([
                    f("large.txt", &large("new")),
                    f("long.txt", &numbered(40_000)),
                ])
                .collect();
            put(&own[3], Some(&before), &now, &[]);
            let odd: Vec<Entry> = ODD
                .iter()
                .map(|path| f(path, &format!("{path}\n")))
                .collect();
            put(&own[4], Some(&base), &odd, &[]);
            let before = made(
                &clone,
                &own[5],
                Some(&base),
                &[
                    f("attribute.rs", "a\nb\n"),
                    f("crlf.txt", "a\r\nb\r\n"),
                    f("end.txt", "a\nb"),
                    f("mode.sh", "x\n"),
                ],
                &[],
            );
            put(
                &own[5],
                Some(&before),
                &[
                    f("attribute.rs", "a\nc\n"),
                    f("crlf.txt", "a\r\nc\r\n"),
                    f("end.txt", "a\nc"),
                    ("100755", "mode.sh".to_owned(), b"x\n".to_vec()),
                    f("signs.txt", "++ x\n-- y\n@@ -1 +1 @@\n"),
                    f("ZqMark.txt", "ZqMark\n"),
                ],
                &[],
            );
        })
        .await;
    let task = |n: usize| ids[n].clone();
    let tasks = Tasks {
        five: task(0),
        again: task(1),
        root: task(2),
        big: task(3),
        odd: task(4),
        edge: task(5),
        none: task(7),
    };
    (l, tasks)
}

/// T-B4-40, 46 (DM1, DM2): each task's own change, its counts as its diffs, and the limits of both.
async fn t40_t46_finished(l: &L, w: &mut Ask, t: &Tasks) {
    let five = [
        "deleted README.md +0 -1",
        "added added.txt +2 -0",
        "typeChanged docs/x.md",
        "added logo.bin",
        "modified src/app.rs +3 -1",
    ];
    assert_eq!(w.rows(&t.five).await, five);
    assert_eq!(w.files(&t.five).await["total"], 5);
    assert_eq!(w.rows(&t.again).await, ["modified src/app.rs +0 -1"]);
    assert_eq!(
        w.rows(&t.root).await,
        ["added a.txt +1 -0", "added b/c.txt +0 -0"],
        "a first commit, against nothing"
    );
    assert_eq!(
        w.diff(&t.five, APP).await,
        json!({
            "path": APP, "status": "modified", "binary": false, "secret": false, "cut": false,
            "text": w.diff(&t.five, APP).await["text"],
        })
    );
    assert_eq!(
        hunks(&w.diff(&t.five, APP).await),
        "@@ -1 +1,3 @@\n-v1\n+v2\n+second\n+third\n"
    );
    assert_eq!(
        hunks(&w.diff(&t.again, APP).await),
        "@@ -1,3 +1,2 @@\n v2\n-second\n third\n"
    );
    let gone = w.diff(&t.five, "README.md").await;
    assert_eq!(hunks(&gone), "@@ -1 +0,0 @@\n-v1\n");
    let logo = w.diff(&t.five, "logo.bin").await;
    assert_eq!((&logo["binary"], logo.get("text")), (&json!(true), None));
    let link = word(&w.diff(&t.five, "docs/x.md").await["text"]);
    assert!(
        link.contains("new file mode 120000") && link.contains("+../README.md"),
        "{link}"
    );

    let large = w.diff(&t.big, "large.txt").await;
    assert!(hunks(&large).starts_with("@@ -1,5 +1,5 @@\n first\n-old\n+new\n"));
    assert_eq!(large["cut"], false);
    let long = w.diff(&t.big, "long.txt").await;
    assert_eq!(long["cut"], true);
    assert_eq!(word(&long["text"]).len(), LIMIT);

    let same = (w.files(&t.five).await, w.diff(&t.five, APP).await);
    let clone = &l.chat().clone;
    std::fs::write(clone.join(APP), "later\n").expect("write");
    std::fs::remove_file(clone.join("docs/n0.md")).expect("remove");
    l.user(APP, "the user's own\n");
    assert_eq!(
        (w.files(&t.five).await, w.diff(&t.five, APP).await),
        same,
        "the work tree and the user's folder don't matter"
    );
    std::fs::write(clone.join(APP), "v1\n").expect("write");
    std::fs::write(clone.join("docs/n0.md"), "new\n").expect("write");
    l.user(APP, "v1\n");
}

/// T-B4-40 e (DM1): what the lines are, and no attribute of the work tree hides the counts of a text.
async fn t40_edges(l: &L, w: &mut Ask, t: &Tasks) {
    let want = [
        "added ZqMark.txt +1 -0",
        "modified attribute.rs +1 -1",
        "modified crlf.txt +1 -1",
        "modified end.txt +1 -1",
        "modified mode.sh +0 -0",
        "added signs.txt +3 -0",
    ];
    assert_eq!(w.rows(&t.edge).await, want);
    for row in want {
        let path = row.split(' ').nth(1).expect("a path");
        let text = hunks(&w.diff(&t.edge, path).await);
        let count = |sign: char| text.lines().filter(|line| line.starts_with(sign)).count();
        assert!(
            row.ends_with(&format!("+{} -{}", count('+'), count('-'))),
            "{row}: {text}"
        );
    }
    let mode = word(&w.diff(&t.edge, "mode.sh").await["text"]);
    assert!(
        mode.ends_with("\nold mode 100644\nnew mode 100755\n"),
        "{mode}"
    );
    let attributes = l.chat().clone.join(".gitattributes");
    std::fs::write(&attributes, "*.rs -diff\n").expect("write");
    let rows = w.rows(&t.edge).await;
    std::fs::remove_file(&attributes).expect("remove");
    assert_eq!(rows, want, "with `*.rs -diff` in the work tree");
}

/// T-B4-41 (DM1): a hundred at a time.
async fn t41_hundreds(w: &mut Ask, t: &Tasks) {
    let mut all = Vec::new();
    for (from, n) in [(0, 100), (100, 100), (200, 100), (250, 50), (299, 1)] {
        let r = w.list(&t.big, json!(from)).await["result"].clone();
        assert_eq!(r["total"], 300, "{from}");
        assert_eq!(paths(&r).len(), n, "{from}");
        if from % 100 == 0 {
            all.extend(paths(&r));
        }
        if from == 0 {
            assert_eq!(rows(&r)[0], "modified f/000.txt +1 -1");
        }
        if from == 200 {
            assert_eq!(rows(&r)[98], "modified large.txt", "no counts");
            assert_eq!(rows(&r)[99], "added long.txt +40000 -0");
        }
        if from == 250 {
            assert_eq!(paths(&r), all[250..]);
        }
    }
    let mut sorted = all.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted, all, "each path once, in git's order");
    assert_eq!(all.len(), 300);
    for from in [300_u32, 1_000_000, u32::MAX] {
        let r = w.list(&t.big, json!(from)).await;
        assert_eq!(r["result"], json!({ "files": [], "total": 300 }), "{from}");
    }
    for from in [json!(-1), json!(1.5), json!("1"), json!(null)] {
        let r = w.list(&t.big, from.clone()).await;
        assert_eq!(code(&r), Some(-32602), "{from}: {r}");
    }
}

/// T-B4-42 (DM2): a path exactly as the change lists it, and only its own diff.
async fn t42_paths(w: &mut Ask, t: &Tasks) {
    for path in ODD {
        let diff = w.diff(&t.odd, path).await;
        assert_eq!(hunks(&diff), format!("@@ -0,0 +1 @@\n+{path}\n"));
        assert_eq!(diff["path"], path);
    }
    for path in [
        "",
        ".",
        "*",
        ":(glob)*",
        ":/",
        "--output=x",
        "./a.txt",
        "A.TXT",
        "a.txt ",
        "b\\c.txt",
        "../a.txt",
        "C:/a.txt",
        "README.md",
        APP,
        "added.txt",
        ".env",
    ] {
        for reveal in [None, Some(json!(true))] {
            refused(&w.diff_as(&t.odd, path, reveal).await, "unknownPath");
        }
    }
}

/// T-B4-45 (DM4): what has no stored change.
async fn t45_no_change(l: &L, w: &mut Ask, t: &Tasks) {
    for task in [t.none.as_str(), NOBODY, "", "x"] {
        refused(&w.list(task, json!(0)).await, "noChange");
        refused(&w.diff_as(task, APP, None).await, "noChange");
    }
    l.at(1);
    let mine = std::mem::replace(&mut w.chat, l.id().to_owned());
    l.at(0);
    refused(&w.list(&t.five, json!(0)).await, "noChange");
    NOBODY.clone_into(&mut w.chat);
    refused(&w.list(&t.five, json!(0)).await, "unknownChat");
    refused(&w.diff_as(&t.five, APP, None).await, "unknownChat");
    w.chat = mine;
}

/// T-B4-49, and a running task's own row of T-B4-45 (DM3, DM4): both answer beside a running task and write nothing.
async fn t49_beside_a_task(l: &L, w: &mut Ask, t: &Tasks) {
    let same = (w.files(&t.five).await, w.diff(&t.five, APP).await);
    let hold = gate();
    let mut run = l.listen().await;
    let sent = l.g.d.tt.model_requests().len();
    let reply = say("held").with_step(0, Step::Gate(hold.clone()));
    l.g.d.tt.push(reply);
    l.g.d.send(&mut run, l.id(), "go").await;
    eventually("the held call", || l.g.d.tt.model_requests().len() > sent).await;
    let before = (l.messages(), l.tasks());
    assert_eq!((w.files(&t.five).await, w.diff(&t.five, APP).await), same);
    let running = l.g.task_id(l.chat());
    refused(&w.list(&running, json!(0)).await, "noChange");
    assert_eq!((l.messages(), l.tasks()), before, "nothing is recorded");
    hold.add_permits(1);
    l.g.d.collect(&mut run, l.id()).await;
    l.g.d.wait_idle(l.id()).await;
}

/// T-B4-50 (DM3): one window's answers come in the order asked, and a failed one doesn't stop the next.
async fn t50_in_order(w: &mut Ask, t: &Tasks) {
    let asked = ["f/000.txt", "nope", "large.txt", "f/001.txt", "f/002.txt"];
    w.c.notes.clear();
    for path in asked {
        let call = w.diff_as(&t.big, path, None);
        if let Ok(early) = tokio::time::timeout(Duration::from_millis(100), call).await {
            w.c.notes.push_back(early);
        }
    }
    let mut got = Vec::new();
    while got.len() < asked.len() {
        let next = w.c.next_note(Duration::from_secs(60)).await;
        let next = next.expect("an answer");
        if next.get("id").is_some() {
            got.push(next);
        }
    }
    let said: Vec<String> = got
        .iter()
        .map(|r| reason(r).map_or_else(|| word(&r["result"]["path"]), str::to_owned))
        .collect();
    assert_eq!(
        said,
        [
            "f/000.txt",
            "unknownPath",
            "large.txt",
            "f/001.txt",
            "f/002.txt"
        ]
    );
}

fn set_state(l: &L, state: WorkspaceState) {
    let store = l.g.d.daemon.store();
    let id = ChatId::parse(l.id()).expect("id");
    let mut r = store.read_workspace(&id).expect("read").expect("record");
    r.state = state;
    store.write_workspace(&id, &r).expect("write");
}

/// T-B4-47, 48 (CV11, DM3, DM4): a copy that can't be used is left exactly as it is.
async fn t48_damaged(l: &L, w: &mut Ask, t: &Tasks) {
    let clone = l.chat().clone.clone();
    let dot_git = clone.join(".git");
    let same = (w.files(&t.five).await, w.diff(&t.five, APP).await);
    let mut other = l.g.d.client().await;
    let config = dot_git.join("config");
    let ours = std::fs::read_to_string(&config).expect("config");
    let theirs = format!("{ours}[diff \"hide\"]\n\ttextconv = cat /dev/null\n");
    for (file, text) in [(&config, theirs.as_str()), (&dot_git.join("shallow"), "")] {
        std::fs::write(file, text).expect("write");
        let before = (all_files(&dot_git), l.messages(), l.tasks());
        for _ in 0..2 {
            refused(&w.list(&t.five, json!(0)).await, "readOnly");
            refused(&w.diff_as(&t.five, APP, None).await, "readOnly");
        }
        assert!(
            (all_files(&dot_git), l.messages(), l.tasks()) == before,
            "nothing is mended"
        );
        assert_eq!(ws_state(&l.g.d, l.id()), "ready", "nothing is marked");
    }
    std::fs::remove_file(dot_git.join("shallow")).expect("remove");
    std::fs::write(&config, &ours).expect("write");
    for state in [WorkspaceState::Failed, WorkspaceState::Damaged] {
        set_state(l, state);
        refused(&w.list(&t.five, json!(0)).await, "readOnly");
        refused(&w.diff_as(&t.five, APP, None).await, "readOnly");
    }
    set_state(l, WorkspaceState::Ready);
    let aside = Aside::new(clone.clone());
    refused(&w.list(&t.five, json!(0)).await, "readOnly");
    refused(&w.diff_as(&t.five, APP, None).await, "readOnly");
    assert!(!clone.exists(), "the folder isn't made again");
    drop(aside);
    while let Some(note) = other.next_note(Duration::from_millis(500)).await {
        assert_ne!(
            note["method"], "chat.workspace",
            "no window is told: {note}"
        );
    }
    assert_eq!((w.files(&t.five).await, w.diff(&t.five, APP).await), same);

    let commit = closed_tasks(l)[5].1.clone();
    let gone = Aside::blob(&clone, &commit, "ZqMark.txt");
    unread(&w.diff_as(&t.edge, "ZqMark.txt", None).await);
    w.diff(&t.edge, "end.txt").await;
    drop(gone);
    let gone = Aside::tree(&clone, &commit);
    unread(&w.list(&t.edge, json!(0)).await);
    unread(&w.diff_as(&t.edge, "end.txt", None).await);
    drop(gone);
}

/// T-B4-51 (DM3): a process that svapna started is refused before its question is looked at.
async fn t51_windows_only(l: &L, t: &Tasks) {
    let mut replies = Vec::new();
    let mut probes = Vec::new();
    for (method, more) in [
        ("task.changes", json!({ "from": 0 })),
        ("task.diff", json!({ "path": APP, "reveal": true })),
    ] {
        let mut params = json!({ "chatId": l.id(), "taskId": t.five });
        for (key, value) in more.as_object().expect("an object") {
            params[key] = value.clone();
        }
        let frame = json!({ "jsonrpc": "2.0", "id": 2, "method": method, "params": params });
        let probe = Probe::new(&l.g.w, &l.g.d, method, &[hello_frame(), frame]);
        replies.push(one("run_shell", &json!({ "command": probe.command() })));
        probes.push((method, probe));
    }
    replies.push(say("ok"));
    l.run(replies).await;
    for (method, probe) in probes {
        let out = probe.output();
        let first = out.lines().find_map(|line| line.strip_prefix("FIRST "));
        let first: Value = serde_json::from_str(first.expect("a first line")).expect("json");
        assert_eq!(first["error"]["code"], -32004, "{method}: {out}");
        assert!(!out.contains("\"result\""), "{method}: {out}");
    }
}

fn stored_trees(l: &L) -> Vec<(bool, Value)> {
    l.recs("gateStarted")
        .iter()
        .map(|r| (r["tree"].is_string(), r["filesChanged"].clone()))
        .collect()
}

const HELD_ROWS: [&str; 3] = [
    "deleted docs/x.md +0 -1",
    "added second.txt +1 -0",
    "modified src/app.rs +1 -1",
];

/// T-B4-43 to 45, 53 (DM1, DM2, DM4): the held task is the tree of its last run of the checks, whatever happens to the files after it.
async fn t43_held(l: L) -> L {
    let fail = l.g.mark("fail");
    std::fs::write(&fail, "").expect("the mark");
    let check = format!(
        "if [ -e second.txt ]; then echo x > made-by-check.txt; fi; [ ! -e {} ]",
        l.g.at("fail")
    );
    l.config(|c| {
        c.gate_retries = 0;
        c.test = vec![ck("unit", &check)];
    })
    .await;
    let mut w = Ask::new(&l).await;
    l.run(vec![calls(&[m(APP), a("first.txt"), finish("one")])])
        .await;
    l.g.d.wait_idle(l.id()).await;
    let task = l.g.task_id(l.chat());
    assert_eq!(l.g.card(l.chat())["filesChanged"], 2);
    assert_eq!(
        w.rows(&task).await,
        ["added first.txt +1 -0", "modified src/app.rs +1 -1"]
    );

    let hold = gate();
    let mut c = l.listen().await;
    let sent = l.g.d.tt.model_requests().len();
    let next = calls(&[sh("rm first.txt docs/x.md"), a("second.txt"), finish("two")]);
    l.g.d.tt.push(next.with_step(0, Step::Gate(hold.clone())));
    let r = l.g.answer_card(&mut c, l.chat(), "tryAgain").await;
    assert_eq!(r["result"], json!({}), "{r}");
    eventually("the held call", || l.g.d.tt.model_requests().len() > sent).await;
    refused(&w.list(&task, json!(0)).await, "noChange");
    refused(&w.diff_as(&task, APP, None).await, "noChange");
    hold.add_permits(1);
    let events = l.g.rest(&mut c, l.chat()).await;
    assert_eq!(end_state(&events)["state"], "waiting", "{events:#?}");
    l.g.d.wait_idle(l.id()).await;

    let clone = l.chat().clone.clone();
    assert!(clone.join("made-by-check.txt").exists(), "the check ran");
    std::fs::write(clone.join(APP), "later\n").expect("write");
    std::fs::remove_file(clone.join("second.txt")).expect("remove");
    std::fs::write(clone.join("third.txt"), "later\n").expect("write");
    held_is(&mut w, &task).await;
    assert_eq!(w.files(&task).await["total"], 3);

    assert_eq!(
        stored_trees(&l),
        [(true, json!(2)), (true, json!(3))],
        "each run has its own"
    );
    let card = events
        .iter()
        .map(|(_, e)| e)
        .find(|e| e["type"] == "gateCard");
    assert_eq!(card.expect("the card")["filesChanged"], 3);
    let tree = word(&l.recs("gateStarted")[1]["tree"]);
    let mut all = l.listen_after(0).await;
    let last = l.last_seq();
    let mut counts = Vec::new();
    loop {
        let next = all.chat_event(l.id(), Duration::from_secs(10)).await;
        let next = next.expect("the replay");
        assert!(!next.to_string().contains(&tree), "the tree's id: {next}");
        let event = &next["event"];
        match event["type"].as_str() {
            Some("gateCard") => counts.push(event["filesChanged"].clone()),
            Some("gateStarted") => assert_eq!(event.get("filesChanged"), None, "{event}"),
            _ => {}
        }
        if next["seq"] == json!(last) {
            break;
        }
    }
    assert_eq!(counts, [2, 3]);

    let gone = Aside::tree(&clone, &tree);
    unread(&w.list(&task, json!(0)).await);
    unread(&w.diff_as(&task, APP, None).await);
    drop(gone);
    drop((w, c, all));

    let l = l.restart().await;
    let mut w = Ask::new(&l).await;
    held_is(&mut w, &task).await;
    drop(w);
    let l = l.cut(forget_last_tree).await;
    let mut w = Ask::new(&l).await;
    assert_eq!(
        stored_trees(&l),
        [(true, json!(2)), (false, Value::Null)],
        "the older run still has its tree"
    );
    refused(&w.list(&task, json!(0)).await, "noChange");
    refused(&w.diff_as(&task, APP, None).await, "noChange");

    let mut c = l.listen().await;
    let r = l.g.answer_card(&mut c, l.chat(), "markDone").await;
    assert!(r["result"]["commit"].is_string(), "{r}");
    l.settled(&task).await;
    assert_eq!(
        paths(&w.files(&task).await),
        ["docs/x.md", "made-by-check.txt", APP, "third.txt"],
        "once it is done, its commit counts"
    );
    l
}

async fn held_is(w: &mut Ask, task: &str) {
    assert_eq!(w.rows(task).await, HELD_ROWS);
    assert_eq!(
        hunks(&w.diff(task, APP).await),
        "@@ -1 +1 @@\n-v1\n+v2\n",
        "not the later text"
    );
    assert_eq!(
        hunks(&w.diff(task, "second.txt").await),
        "@@ -0,0 +1 @@\n+new\n"
    );
    for path in ["first.txt", "third.txt", "made-by-check.txt"] {
        refused(&w.diff_as(task, path, None).await, "unknownPath");
    }
}

/// Leaves the last run and the last card as a daemon from before b4 wrote them.
fn forget_last_tree(home: &Path, chat: &str) {
    let path = home.join("chats").join(chat).join("messages.jsonl");
    let mut records = jsonl(&path);
    for kind in ["gateStarted", "gateCard"] {
        let last = records.iter_mut().rfind(|r| r["type"] == kind);
        let last = last
            .and_then(Value::as_object_mut)
            .unwrap_or_else(|| panic!("no {kind}"));
        last.remove("tree");
        last.remove("filesChanged");
    }
    let text: String = records.iter().map(|r| format!("{r}\n")).collect();
    std::fs::write(&path, text).expect("the records");
}

/// D-CHANGES: one daemon, its rows one after another.
#[tokio::test]
async fn t40_to_t53_tasks() {
    assert!(large("x").len() > TOO_LARGE);
    let l = L::new("b4a").await.and_chat().await;
    let (l, t) = finished_tasks(l).await;
    let mut w = Ask::new(&l).await;
    t40_t46_finished(&l, &mut w, &t).await;
    t41_hundreds(&mut w, &t).await;
    t42_paths(&mut w, &t).await;
    t45_no_change(&l, &mut w, &t).await;
    t49_beside_a_task(&l, &mut w, &t).await;
    t50_in_order(&mut w, &t).await;
    t48_damaged(&l, &mut w, &t).await;
    t51_windows_only(&l, &t).await;
    t40_edges(&l, &mut w, &t).await;
    drop(w);
    l.at(1);
    let l = t43_held(l).await;
    l.at(0);
    let mut w = Ask::new(&l).await;
    assert_eq!(w.files(&t.five).await["total"], 5, "after three restarts");
    no_mark_logged();
}
