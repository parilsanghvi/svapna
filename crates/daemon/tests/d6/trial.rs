//! Trial nights work on a copy of memory, and nothing of them reaches the real one (T-D6-54, 55, 69 and 71 to 73).

use std::collections::BTreeMap;
use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_dream::trial::{Outcome, read_outcomes};
use svapna_dream::{By, Change, Event, ItemStore, Night};
use svapna_memory::StateName;

use crate::h::{Lab, junction, put, snap};
use crate::lab::{
    CH1, CH2, Home, MARK, TK1, TK2, benched, edits, node_id, object, only, pa, watermark,
};
use crate::matches::source;
use crate::nodes::PA;
use crate::support::canary_key;
use crate::w::*;

/// `dream-trial.toml` with these lines in its `[dreams]`.
pub fn file(off: &Off, dreams: &str) {
    let text = format!("[dreams]\n{dreams}");
    put(&off.home.lab.home.join("dream-trial.toml"), text);
}

/// A trial with a key of its own, and a config that holds nothing about dreams.
pub fn trial() -> How {
    How {
        config: Some(MODELS.to_owned()),
        switched_on: None,
        trial: Some(canary_key()),
        ..How::default()
    }
}

/// The same daemon after a restart.
pub fn on(how: &How) -> How {
    How {
        config: None,
        ..how.clone()
    }
}

pub fn off(label: &str, now: &str) -> Off {
    let off = Off::new(label, now);
    file(&off, YES);
    off
}

type Snapped = BTreeMap<String, (String, Vec<u8>)>;

/// REAL: everything a trial must leave alone.
pub fn real(home: &Path) -> (Snapped, Snapped, [Option<Vec<u8>>; 2]) {
    let folder = |name: &str| {
        let folder = home.join(name);
        if folder.exists() {
            snap(&folder)
        } else {
            Snapped::new()
        }
    };
    let file = |name: &str| std::fs::read(home.join(name)).ok();
    (
        folder("memory.git"),
        folder("dreams"),
        ["memory.state.json", "config.toml"].map(file),
    )
}

/// The copy as a home that the test may open itself, once no daemon has it.
pub fn copy_of(off: &Off) -> ManuallyDrop<Home> {
    let lab = Lab {
        dir: off.home.lab.dir.clone(),
        home: off.copy(),
        mem: off.home.lab.mem.clone(),
    };
    let home = Home::of(lab);
    home.fc.set(&svapna_store::rfc3339_utc(off.fc.wall()));
    ManuallyDrop::new(home)
}

/// Each finished run's page of this name in the copy, oldest first; empty when it isn't there.
pub fn pages(home: &Path, name: &str) -> Vec<String> {
    let runs = home.join("dream-trial").join("dreams").join("runs");
    let Ok(runs) = std::fs::read_dir(runs) else {
        return Vec::new();
    };
    let mut runs: Vec<PathBuf> = runs.flatten().map(|run| run.path()).collect();
    runs.sort();
    let read = |run: &PathBuf| std::fs::read_to_string(run.join(name)).unwrap_or_default();
    runs.iter().map(read).collect()
}

fn listed(page: &str) -> Vec<&str> {
    page.lines()
        .filter_map(|line| line.strip_prefix("## "))
        .collect()
}

impl Dd {
    pub fn copy(&self) -> PathBuf {
        self.off().copy()
    }

    /// The runs of the trial.
    pub fn nights(&self) -> Vec<Value> {
        runs(&self.copy())
    }

    pub fn ends(&self) -> Vec<Value> {
        let all = self.nights().into_iter();
        all.map(|run| run["ended"]["why"].clone()).collect()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn t54_f_g_and_h_one_copy_for_all_nights() {
    let how = trial();
    let dd = off("t54f", "22 21:55").start(&how).await;
    let before = real(dd.home());
    assert!(!dd.copy().exists(), "no copy before a night starts");
    dd.script.commits(Night {
        memory: Some(edits(vec![benched("bbbbbbb9")])),
        ..Night::default()
    });
    dd.to("22 22:30").await;
    assert_eq!(dd.tf.sent().len(), 5, "{:?}", dd.tf.sent());
    assert_eq!(dd.ends(), ["applied"]);
    let live = |home: &Path| {
        let live = home.join("memory.git/refs/heads/live");
        std::fs::read_to_string(live).expect("a commit")
    };
    let first = live(&dd.copy());
    assert_ne!(
        first,
        live(dd.home()),
        "the night's commit is in the copy alone"
    );
    dd.to("23 22:30").await;
    assert_eq!(dd.ends(), ["applied"; 2]);
    assert_eq!(live(&dd.copy()), first, "no new copy");
    assert!(!dd.home().join("dream-trial.new").exists());
    assert_eq!(real(dd.home()), before);

    let mut off = dd.stop().await;
    let copied = snap(&off.copy());
    off.tf.allow(false);
    let sent = off.tf.all().len();
    let without = How {
        trial: None,
        switched_on: None,
        ..on(&how)
    };
    let mut dd = off.start(&without).await;
    assert_eq!(dd.now().await, "off");
    dd.to("25 12:00").await;
    assert_eq!(dd.tf.all().len(), sent);
    off = dd.drop_daemon().await;
    assert!(snap(&off.copy()) == copied, "the folder stays as it is");
    assert_eq!(real(&off.home.lab.home), before);

    off.tf.allow(true);
    let dd = off.start(&on(&how)).await;
    dd.to("25 22:30").await;
    assert_eq!(
        dd.ends().len(),
        4,
        "the night of the 24th is made up at noon"
    );
    assert_eq!(live(&dd.copy()), first, "the same folder");
    assert_eq!(real(dd.home()), before);
    dd.stop().await;
}

/// Rows b and i: a copy that a kill left half made is never used, and never stays in the way.
#[tokio::test(flavor = "multi_thread")]
async fn t54_b_and_i_a_half_copy() {
    let how = trial();
    let off = off("t54b", "22 21:55");
    let half = off.home.lab.home.join("dream-trial.new");
    put(
        &half.join("memory.git").join("HEAD"),
        "ref: refs/heads/live\n",
    );
    put(&half.join("memory.state.json"), "{");
    let dd = off.start(&how).await;
    let before = real(dd.home());
    assert!(!half.exists() && !dd.copy().exists());
    let off = dd.stop().await;

    put(
        &half.join("memory.git").join("HEAD"),
        "ref: refs/heads/live\n",
    );
    let held = lock(&half.join("memory.git").join("HEAD"));
    let mut dd = off.start(&on(&how)).await;
    for _ in 0..2 {
        dd = dd.restart(&on(&how)).await;
        dd.to(if dd.fc.label().starts_with("22 21") {
            "22 22:30"
        } else {
            "22 22:50"
        })
        .await;
        assert!(!dd.copy().exists(), "a half copy was taken");
        assert_eq!((dd.tf.all().len(), dd.runs().len()), (0, 0));
        assert_eq!(real(dd.home()), before);
    }
    drop(held);
    dd.to("23 12:00").await;
    assert_eq!(dd.nights().len(), 1, "it is tried again by itself");
    assert_eq!(dd.tf.sent().len(), 5);
    assert!(!half.exists());
    assert_eq!(real(dd.home()), before);
    let off = dd.stop().await;
    let copy = copy_of(&off).open();
    assert_eq!(copy.mem.status().state, StateName::Ok);
}

/// Rows c, d and e.
#[tokio::test(flavor = "multi_thread")]
async fn t54_c_to_e_whose_memory_counts() {
    let how = trial();
    let mut dd = off("t54c", "22 21:50").start(&how).await;
    let live = dd.memory_held().await;
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "waiting memory 0");
    assert_eq!(dd.now().await, "memoryHeld");
    assert!(!dd.copy().exists() && !dd.home().join("dream-trial.new").exists());
    assert_eq!(dd.tf.all().len(), 0);
    dd.accept(live).await;
    dd.to("22 23:00").await;
    assert_eq!(dd.ends(), ["applied"], "both come once it is ok");

    dd.memory_held().await;
    let before = real(dd.home());
    dd.to("23 22:30").await;
    assert_eq!(dd.ends(), ["applied"; 2], "the copy's own memory counts");
    assert_eq!(real(dd.home()), before);

    let off = dd.stop().await;
    copy_of(&off).lab.moved();
    let mut dd = off.start(&on(&how)).await;
    let before = real(dd.home());
    let sent = dd.tf.all().len();
    dd.to("24 22:30").await;
    assert_eq!(dd.status().await, "waiting memory 0");
    assert_eq!(dd.now().await, "memoryHeld");
    assert_eq!((dd.nights().len(), dd.tf.all().len()), (2, sent));
    assert_eq!(real(dd.home()), before);
    dd.stop().await;
}

/// T-D6-71: whatever is wrong with the copy, no night works on the real home.
#[tokio::test(flavor = "multi_thread")]
async fn t71_nothing_falls_back() {
    for what in [
        "a file",
        "no memory",
        "no state file",
        "a damaged state file",
        "a link",
    ] {
        let how = trial();
        let mut off = off("t71", "22 21:55");
        if what == "a file" {
            put(&off.copy(), "mine");
        } else if what == "a link" {
            let elsewhere = off.home.lab.dir.join("elsewhere");
            std::fs::create_dir_all(&elsewhere).expect("a folder");
            junction(&off.copy(), &elsewhere);
        } else {
            let dd = off.start(&how).await;
            dd.to("22 22:30").await;
            assert_eq!(dd.nights().len(), 1, "{what}");
            off = dd.stop().await;
            let state = off.copy().join("memory.state.json");
            match what {
                "no memory" => crate::h::remove_folder(&off.copy().join("memory.git")),
                "no state file" => std::fs::remove_file(&state).expect("the state"),
                _ => put(&state, "{"),
            }
        }
        let mut dd = off.start(&on(&how)).await;
        let before = real(dd.home());
        let now = dd.now().await;
        assert_ne!(now, "off", "{what}");
        dd.to("23 22:30").await;
        let mut dd = dd.restart(&on(&how)).await;
        dd.now().await;
        dd.to("24 22:30").await;
        assert_eq!(dd.runs().len(), 0, "{what}: a run in the real home");
        assert_eq!(real(dd.home()), before, "{what}");
        let task = dd.task().await;
        dd.end(task).await;
        dd.drop_daemon().await;
    }
}

/// A claim that rests on what was said in these chats.
fn claim(chats: &[(&str, &str)]) -> Value {
    let marks = format!("{MARK} tokens=2000 key=d2 end.");
    let days = [("2026-12-20", "first"), ("2026-12-21", "second")];
    let proofs = chats.iter().zip(days).map(|((chat, task), (day, words))| {
        let mut proof = source(task, 5, day, words);
        proof["place"]["chat"] = json!(chat);
        proof
    });
    let proofs: Vec<Value> = proofs.collect();
    let ids: Vec<&str> = chats.iter().map(|(chat, _)| *chat).collect();
    json!({
        "id": "c0000001", "chats": ids, "state": "open", "project": PA, "kind": "preference",
        "claim": marks, "path": null, "appliesWhen": marks, "made": "2026-12-21T16:35:00.000Z",
        "fresh": "2026-12-21", "unseen": false, "failed": null,
        "compared": "2026-12-21T16:35:00.000Z", "proofs": proofs, "contradicts": [],
        "against": [], "debated": null, "text": null, "rejectedBefore": null, "rejected": null,
        "item": null,
    })
}

fn stores(id: &str, item: Value) -> Change {
    let mut item = object(item);
    item.insert("id".to_owned(), json!(id));
    Change::Put {
        store: ItemStore::Candidates,
        scope: pa(),
        id: node_id(id),
        item,
    }
}

/// The meter's tokens of all dream calls.
fn metered(home: &Path) -> (usize, u64) {
    let files = crate::support::all_files(&svapna_store::layout::meter_dir(home));
    let texts = files.into_iter().map(|(_, bytes)| bytes);
    let texts: Vec<String> = texts
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .collect();
    let rows = texts.iter().flat_map(|text| text.lines());
    let rows = rows.map(|line| serde_json::from_str::<Value>(line).expect("a row"));
    let rows: Vec<Value> = rows
        .filter(|row| {
            row["role"]
                .as_str()
                .is_some_and(|role| role.starts_with("dream"))
        })
        .collect();
    let of = |name: &str| {
        rows.iter()
            .filter_map(|row| row[name].as_u64())
            .sum::<u64>()
    };
    (rows.len(), of("inputTokens") + of("outputTokens"))
}

/// T-D6-55 and D6-A11, with T-D6-73 b in the daemon: three nights, a chat that is deleted between them, and a report that couldn't be written.
#[tokio::test(flavor = "multi_thread")]
async fn t55_three_nights() {
    let how = trial();
    let mut dd = off("t55", "22 21:50").start(&how).await;
    let system = |dd: &Dd| {
        let last = dd.tf.tt.model_requests().pop().expect("a task's request");
        last.body["systemInstruction"].clone()
    };
    let task = dd.task().await;
    let before_trial = system(&dd);
    let ch1 = task.chat.clone();
    dd.end(task).await;
    let before = real(dd.home());
    let mut own = dd.c().await;

    dd.script.commits(only(vec![
        stores("c0000001", claim(&[(&ch1, TK1)])),
        watermark(&ch1, 9),
    ]));
    dd.to("22 22:30").await;
    assert_eq!(dd.ends(), ["applied"]);
    assert_eq!(real(dd.home()), before, "after the first night");

    dd.to("23 12:00").await;
    let r = dd.a.call("chat.delete", json!({ "chatId": ch1 })).await;
    assert!(r.get("result").is_some(), "{r}");
    dd.settle().await;
    let before = real(dd.home());
    dd.script
        .commits(only(vec![stores("c0000002", claim(&[(CH1, TK1)]))]));
    dd.seam.refuse("write ~dream-trial/dreams/runs/R/report.md");
    dd.to("23 22:30").await;
    dd.seam.calm();
    assert_eq!(
        dd.ends(),
        ["applied"; 2],
        "a night doesn't fail for its pages"
    );

    dd.script.commits(only(vec![stores(
        "c0000001",
        claim(&[(&ch1, TK1), (CH2, TK2)]),
    )]));
    dd.to("24 22:30").await;
    assert_eq!(dd.ends(), ["applied"; 3]);
    assert_eq!(real(dd.home()), before, "after three nights");

    let marks = pages(dd.home(), "mark-first.md");
    let marks: Vec<Vec<&str>> = marks.iter().map(|page| listed(page)).collect();
    assert_eq!(marks, [vec!["c0000001"], vec!["c0000002"], vec![]]);
    let reports = pages(dd.home(), "report.md");
    assert_eq!(reports[1], "");
    let last = read_outcomes(&reports[2]);
    let both = ["c0000001", "c0000002"].map(|id| (id.to_owned(), Outcome::Waiting));
    assert_eq!(last, both.into(), "what the second report couldn't say");

    assert_eq!(metered(dd.home()).0, 15, "a row for each request");
    assert_eq!(metered(dd.home()).1, 3 * 58_000);
    let task = dd.task().await;
    assert_eq!(system(&dd), before_trial, "what the agent is told");
    dd.end(task).await;
    let window = own.call("dream.runs", json!({ "limit": 9 })).await;
    assert_eq!(window["result"]["runs"], json!([]), "{window}");
    let window = own.call("dream.items", json!({})).await;
    assert!(!window.to_string().contains("c000000"), "{window}");
    let window = own.call("dream.notes", json!({ "limit": 9 })).await;
    assert_eq!(window["result"]["notes"], json!([]), "{window}");

    let off = dd.stop().await;
    let copy = copy_of(&off).open();
    let state = copy.dreams.read().expect("the copy's state");
    let one = &state.candidates[&pa()][&node_id("c0000001")];
    assert_eq!(one["proofs"].as_array().map(Vec::len), Some(2));
    assert!(
        json!(one).to_string().contains(&ch1),
        "the deleted chat's words stay"
    );
    for night in ["2026-12-22", "2026-12-23", "2026-12-24"] {
        let budget = copy.dreams.budget(&crate::lab::day(night), TRIAL_CAP);
        assert_eq!(budget.expect("a budget").spent(), 58_000, "{night}");
        assert_eq!(off.tf.cost(night), 58_000, "{night}");
    }
}

/// T-D6-55 with a real dream: it debates, writes and promotes in the copy, night after night, and the real memory never moves.
#[tokio::test(flavor = "multi_thread")]
async fn t55_a_real_dream_on_the_copy() {
    let how = How {
        real_steps: true,
        ..trial()
    };
    let off = off("t55r", "22 21:55");
    let project = json!({
        "v": 1, "projectId": PA, "rootCommits": [], "lastKnownPath": "C:\\work\\demo-shop",
        "createdAt": "2026-12-01T09:00:00.000Z",
    });
    let place = off.home.lab.home.join("projects");
    put(&place.join(format!("{PA}.json")), project.to_string());
    let dd = off.start(&how).await;
    let before = real(dd.home());
    dd.to("22 22:30").await;
    assert_eq!((dd.nights().len(), dd.tf.all().len()), (1, 0));

    let off = dd.stop().await;
    let copy = copy_of(&off).open();
    let days = (20..=27).map(|day| {
        let day = format!("2026-12-{day}");
        Change::Event {
            key: format!("day:{PA}:{day}"),
            event: Event::Day {
                project: crate::rec::prj(PA),
                day: crate::lab::day(&day),
            },
        }
    });
    let one = stores("c0000001", claim(&[(CH1, TK1), (CH1, TK2)]));
    let changes: Vec<Change> = days.chain([one]).collect();
    copy.dreams.change(By::User, |_| changes).expect("a claim");
    drop(copy);

    let dd = off.start(&on(&how)).await;
    dd.to("23 22:30").await;
    assert_eq!(dd.tf.keys(), ["d2"; 3], "the debate");
    assert_eq!(real(dd.home()), before, "after the debate");
    let marks = pages(dd.home(), "mark-first.md");
    let marks: Vec<Vec<&str>> = marks.iter().map(|page| listed(page)).collect();
    assert_eq!(marks, [vec![], vec!["c0000001"]]);
    let report = pages(dd.home(), "report.md").pop().expect("a report");
    let stored = [("c0000001".to_owned(), Outcome::Stored)];
    assert_eq!(read_outcomes(&report), stored.clone().into());
    for role in ["advocate", "skeptic", "validator"] {
        assert!(
            report.contains(&format!("### c0000001, {role}\n")),
            "{report}"
        );
    }
    assert_eq!(report.matches("Tokens: 2000 in, 500 out, ").count(), 3);
    assert_eq!(metered(dd.home()), (3, 7_500));

    dd.to("27 22:30").await;
    assert_eq!(real(dd.home()), before, "after it went live");
    let last = pages(dd.home(), "report.md").pop().expect("a report");
    assert_eq!(read_outcomes(&last), stored.into());
    let off = dd.stop().await;
    let copy = copy_of(&off);
    let own = copy.lab.hg(&["log", "--format=%B", "refs/heads/live"]);
    assert_eq!(own.matches("Svapna-Dream-Run: ").count(), 2, "{own}");
    let files = copy
        .lab
        .hg(&["ls-tree", "-r", "--name-only", "refs/heads/live"]);
    assert!(
        files.contains(&format!("projects/{PA}/nodes/c0000001.md")),
        "{files}"
    );
    let real = off.home.lab.hg(&["log", "--format=%B", "refs/heads/live"]);
    assert!(!real.contains("Svapna-Dream-Run: "), "{real}");
}

/// T-D6-57 [S]: no screen, setting or text for users knows of the trial, and its variables are read in one place, for which only the daemon's `main` asks.
#[test]
fn t57_where_the_trials_names_stand() {
    const TRIAL: &str = "crates/daemon/src/dreams/trial.rs";
    const NAMES: [&str; 3] = ["GEMINI_API_KEY", "SVAPNA_DREAM_TRIAL", "dream-trial"];
    // The test sign-in's function has the same name (Claude C6 R8).
    const SIGN_INS: [&str; 2] = [
        "SignInParts::from_environment(",
        "pub fn from_environment(clock: ",
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let crates = std::fs::read_dir(root.join("crates")).expect("the crates");
    let crates = crates.flatten().map(|one| one.path().join("src"));
    let app = ["app/src", "app/src-tauri/src"].map(|name| root.join(name));
    let (mut named, mut readers) = (Vec::new(), Vec::new());
    for folder in crates.chain(app).filter(|folder| folder.is_dir()) {
        for (path, bytes) in crate::support::all_files(&folder) {
            let text = String::from_utf8_lossy(&bytes);
            let own = path.strip_prefix(&root).expect("a file of the product");
            let own = own.to_string_lossy().replace('\\', "/");
            for name in NAMES {
                named.extend(text.contains(name).then(|| format!("{own} {name}")));
            }
            let sign_ins = SIGN_INS.map(|one| text.matches(one).count());
            let calls = text.matches("from_environment").count() - sign_ins.iter().sum::<usize>();
            readers.extend((calls > 0).then_some((own, calls)));
        }
    }
    named.sort();
    assert_eq!(named, NAMES.map(|name| format!("{TRIAL} {name}")));
    readers.sort();
    let once = |file: &str| (file.to_owned(), 1);
    let main = once("crates/daemon/src/main.rs");
    assert_eq!(readers, [once(TRIAL), main], "its definition and one call");
    let text = std::fs::read_to_string(root.join(TRIAL));
    let text = text.expect("the source");
    assert_eq!(text.matches("GEMINI_API_KEY").count(), 1);
    assert_eq!(text.matches("var(KEY_VARIABLE)").count(), 1);
    assert_eq!(text.matches("KEY_VARIABLE").count(), 2, "and its name");
}
