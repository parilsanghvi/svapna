//! The note in the morning: when it is there, its titles, and what needs the user (T-D10a-04 to 07, 47, 59, 60 and 81).

use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::{BenchState, Change, Event};
use svapna_memory::DeleteReason;

use crate::cast::*;
use crate::home::CH2;
use crate::n::*;
use crate::nodes::{PA, id};
use crate::support::canary_key;
use crate::w::*;
use crate::x::*;

async fn notes(dd: &mut Dd) -> Value {
    ok(&mut dd.a, "dream.notes", json!({ "limit": 10 })).await
}

/// The words of what needs the user now, each with its ids.
async fn needs(dd: &mut Dd) -> Vec<(String, Vec<String>, bool)> {
    let shown = notes(dd).await;
    let needs = shown["needsYou"].as_array().expect("needsYou").iter();
    let word = |value: &Value| value.as_str().expect("a word").to_owned();
    needs
        .map(|need| {
            let ids = need["ids"].as_array().expect("ids").iter().map(word);
            (word(&need["what"]), ids.collect(), need["later"] == true)
        })
        .collect()
}

fn need(what: &str, node: &str, later: bool) -> (String, Vec<String>, bool) {
    (what.to_owned(), vec![node.to_owned()], later)
}

#[tokio::test(flavor = "multi_thread")]
async fn t04_there_when_the_night_is() {
    for point in [
        "temp runs/R/note.json",
        "placed runs/R/note.json",
        "placed runs/R/result.json",
        "memory CommitBuilt",
        "memory RefMoved",
        "appended ledger.jsonl",
    ] {
        let mut s = Story::new("t04").await;
        s.plan(25, Deal::full);
        let mut b = s.dd.c().await;
        let listed = ok(&mut b, "dream.runs", json!({ "limit": 10 })).await;
        assert_eq!(listed["runs"][0]["end"], "empty", "{point}");
        let gate = s.dd.seam.gate(point);
        s.dd.fc.advance(Duration::from_mins(20));
        tokio::task::block_in_place(|| gate.wait());
        let since = std::time::Instant::now();
        let runs = s.dd.runs();
        let listed = ok(&mut b, "dream.notes", json!({ "limit": 10 })).await;
        assert_eq!(listed["notes"], json!([]), "{point}");
        assert_eq!(runs.len(), 2, "{point}: the first one and this");
        let run = s.newest();
        let no = refused(&mut b, "dream.run", json!({ "run": run })).await;
        assert_eq!(no["reason"], "unknownRun", "{point}");
        let took = since.elapsed();
        // The gate itself gives up after a minute.
        assert!(took < Duration::from_secs(40), "{point}: {took:?}");
        let image = s.dd.image();
        gate.open();
        s.dd.settle().await;
        let shown = notes(&mut s.dd).await;
        assert_eq!(
            ids(&shown["notes"][0]["learned"]),
            [NEW],
            "{point}: {shown}"
        );
        let read = ok(&mut s.dd.a, "dream.run", json!({ "run": run })).await;
        assert_eq!(read["note"], shown["notes"][0], "{point}");

        let mut s = s.starts_on(image).await;
        s.dd.settle().await;
        let promoted = s.text(&live(NEW)).is_some();
        let shown = notes(&mut s.dd).await;
        let count = shown["notes"].as_array().expect("notes").len();
        assert_eq!(count, usize::from(promoted), "{point}: after a cut");
        s.dd.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn t05_titles_come_from_memory() {
    let title = |shown: &Value| {
        let one = &shown["notes"][0]["learned"][0];
        assert_eq!(one["id"], NEW, "{shown}");
        (one["title"].clone(), one["gone"] == true)
    };
    let (mut s, run) = Story::full("t05").await;
    let file = s.dd.home().join("dreams").join("runs").join(&run);
    let note = std::fs::read_to_string(file.join("note.json")).expect("the note");
    for words in ["Use pnpm", "Short", "Push after", "Where the seeds"] {
        assert!(!note.contains(words), "{words}: {note}");
    }
    assert_eq!(
        title(&notes(&mut s.dd).await),
        (json!("Use pnpm"), false),
        "a"
    );
    s.edit(NEW, "title", json!("pnpm only")).await;
    assert_eq!(
        title(&notes(&mut s.dd).await),
        (json!("pnpm only"), false),
        "b"
    );
    let item = |shown: &Value, node: &str| {
        let mut gone = shown["notes"][0]["gone"].as_array().expect("gone").iter();
        gone.find(|one| one["id"] == node).expect(node).clone()
    };
    let shown = notes(&mut s.dd).await;
    assert_eq!(item(&shown, PTR)["title"], "Where the seeds are", "c");
    let faded = item(&shown, FADE);
    assert_eq!(faded["why"], "faded", "l: {faded}");
    assert_eq!(faded["title"], "Short branch names", "l: {faded}");
    assert!(faded.get("gone").is_none(), "l: {faded}");
    s.remove(NEW).await;
    assert_eq!(title(&notes(&mut s.dd).await), (Value::Null, true), "d");
    s.restore(NEW, IDX).await;
    assert_eq!(
        title(&notes(&mut s.dd).await),
        (json!("pnpm only"), false),
        "e"
    );
    let held = s.held().await;
    assert_eq!(
        title(&notes(&mut s.dd).await),
        (json!("pnpm only"), false),
        "f"
    );
    s.dd.accept(held).await;

    let key = canary_key();
    s.edit(NEW, "title", json!(format!("Use {key}"))).await;
    let stored = json!({ "provider": "gemini", "key": key });
    ok(&mut s.dd.a, "provider.setKey", stored).await;
    let shown = notes(&mut s.dd).await;
    assert_eq!(title(&shown), (Value::Null, false), "h");
    assert!(!shown.to_string().contains(&key), "h");
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t06_five_unseen_nights() {
    let mut s = Setup::base().on("t06", "20 21:45").await;
    let mut runs = Vec::new();
    for date in 20..=25 {
        if date != 22 {
            s.plan(date, |deal| {
                let node = format!("nght00{date}");
                let said = typed(CH2, 9, "MARK-T2 snapshots again");
                let title = format!("Night {date}");
                let file = convention(&title, std::slice::from_ref(&said));
                let record =
                    Claim::new(&node, "convention", "A claim.", std::slice::from_ref(&said));
                deal.bench(
                    &format!("PA/{node}"),
                    file,
                    &record.benched(false),
                    &[said],
                    9,
                );
            });
        }
        let run = s.night(date).await;
        if date != 22 {
            runs.insert(0, run);
        }
    }
    s.dd.to("26 08:00").await;
    let mut b = s.dd.c().await;
    let seen = |shown: &Value| -> Vec<(String, bool)> {
        let notes = shown["notes"].as_array().expect("notes").iter();
        notes
            .map(|note| {
                (
                    note["run"].as_str().expect("a run").to_owned(),
                    note["seen"] == true,
                )
            })
            .collect()
    };
    let all = |seen: bool| -> Vec<(String, bool)> {
        runs.iter().map(|run| (run.clone(), seen)).collect()
    };
    let shown = notes(&mut s.dd).await;
    assert_eq!(seen(&shown), all(false));
    let from: BTreeSet<&str> = shown["notes"]
        .as_array()
        .expect("notes")
        .iter()
        .filter_map(|note| note["from"].as_str())
        .collect();
    assert_eq!(from.len(), 5, "each has its own: {from:?}");
    let newest = json!({ "run": runs[0] });
    for _ in 0..2 {
        assert_eq!(
            ok(&mut s.dd.a, "dream.noteSeen", newest.clone()).await,
            json!({})
        );
    }
    let lines = s.events("noteSeen");
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(
        (&lines[0]["event"]["run"], &lines[0]["by"]),
        (&newest["run"], &json!("user"))
    );
    assert_eq!(seen(&notes(&mut s.dd).await), all(true));
    assert_eq!(pushes(&mut b).await, 1, "a repeat changes nothing");

    s.plan(26, |deal| deal.promote("PA/pnpm0001", &new_record()));
    let run = s.night(26).await;
    let shown = ok(&mut b, "dream.notes", json!({ "limit": 10 })).await;
    let mut want = all(true);
    want.insert(0, (run, false));
    assert_eq!(seen(&shown), want);
    let page = json!({ "limit": 2, "before": runs[1] });
    let page = ok(&mut b, "dream.notes", page).await;
    assert_eq!(seen(&page), all(true)[2..4]);
    assert_eq!(page["left"], 1);
    let no = refused(
        &mut b,
        "dream.noteSeen",
        json!({ "run": "01a2ae09-af40-7301-a8c6-2916f13f44fb" }),
    )
    .await;
    assert_eq!(no["reason"], "unknownRun");
    drop(b);
    s.dd.stop().await;
}

/// T-D10a-06's long list.
#[tokio::test(flavor = "multi_thread")]
async fn t06_two_hundred_and_thirty() {
    let (s, run) = Story::full("t06b").await;
    let image = s.dd.image();
    let folder = image.home.lab.home.join("dreams").join("runs");
    let own = |name: &str| std::fs::read_to_string(folder.join(&run).join(name)).expect(name);
    let files: Vec<(String, String)> = std::fs::read_dir(folder.join(&run))
        .expect("the run")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .map(|name| (own(&name), name))
        .map(|(text, name)| (name, text))
        .collect();
    let ledger = image.home.lab.home.join("dreams").join("ledger.jsonl");
    let lines = std::fs::read_to_string(&ledger).expect("the ledger");
    let of_run: Vec<&str> = lines.lines().filter(|line| line.contains(&run)).collect();
    assert!(of_run.len() < 40);
    for n in 0..229 {
        let other = format!("019f0000-{n:04x}-7000-8000-{n:012x}");
        for (name, text) in &files {
            let at = folder.join(&other);
            std::fs::create_dir_all(&at).expect("a folder");
            std::fs::write(at.join(name), text.replace(&run, &other)).expect("a file");
        }
    }
    let mut s = s.starts_on(image).await;
    let first = ok(&mut s.dd.a, "dream.notes", json!({ "limit": 500 })).await;
    let of = |shown: &Value| -> Vec<String> {
        let notes = shown["notes"].as_array().expect("notes").iter();
        notes
            .map(|note| note["run"].as_str().expect("a run").to_owned())
            .collect()
    };
    assert_eq!((of(&first).len(), &first["left"]), (200, &json!(30)));
    let before = of(&first)[199].clone();
    let rest = json!({ "limit": 500, "before": before });
    let rest = ok(&mut s.dd.a, "dream.notes", rest).await;
    assert_eq!((of(&rest).len(), &rest["left"]), (30, &json!(0)));
    let all: BTreeSet<String> = of(&first).into_iter().chain(of(&rest)).collect();
    assert_eq!(all.len(), 230, "none twice, none missing");
    s.dd.stop().await;
}

/// T-D10a-07: `accept`, `notWorking`, `belowLine` and `conflict`, each until the user has dealt with it.
#[tokio::test(flavor = "multi_thread")]
async fn t07_what_needs_the_user() {
    let mut setup = Setup::base();
    for n in 1..=2 {
        let task = task_of(CH2, n);
        setup.changes.push(Change::Event {
            key: format!("notWorking:{TESTS}:{task}"),
            event: Event::NotWorking {
                node: id(TESTS),
                task,
            },
        });
    }
    setup
        .files
        .join(&live(KID), crate::build::conflicts([ROOTP]));
    let mut s = setup.on("t07", "25 21:45").await;
    let first = needs(&mut s.dd).await;
    assert!(
        first.contains(&need("notWorking", TESTS, false)),
        "{first:?}"
    );
    let conflict = first
        .iter()
        .find(|one| one.0 == "conflict")
        .expect("the conflict");
    let both: BTreeSet<&str> = conflict.1.iter().map(String::as_str).collect();
    assert_eq!(both, [KID, ROOTP].into());
    s.plan(25, Deal::full);
    let run = s.night(25).await;
    s.dd.to("26 08:00").await;
    ok(&mut s.dd.a, "dream.noteSeen", json!({ "run": run })).await;
    let accept = need("accept", HOLD, false);
    assert!(needs(&mut s.dd).await.contains(&accept));
    let mut s = s.restart().await;
    assert!(needs(&mut s.dd).await.contains(&accept), "after a restart");

    let params = json!({ "id": HOLD, "base": s.live() });
    ok(&mut s.dd.a, "dream.accept", params).await;
    assert!(!needs(&mut s.dd).await.iter().any(|one| one.0 == "accept"));
    s.edit(TESTS, "body", json!("The user's words.\n")).await;
    assert!(
        !needs(&mut s.dd)
            .await
            .iter()
            .any(|one| one.0 == "notWorking")
    );
    s.edit(KID, "links", json!([])).await;
    let left = needs(&mut s.dd).await;
    assert_eq!(left, [], "nothing is on it because of an old note alone");
    s.dd.stop().await;
}

/// T-D10a-07: `scopes` stands in the order of `ids`, in the list and in the note.
#[tokio::test(flavor = "multi_thread")]
async fn t07_whose_each_one_is() {
    let mut setup = Setup::base();
    let brief = "brfw0001";
    let said = typed(CH2, 7, "MARK-P1 plain words");
    let words = preference("Brief answers", std::slice::from_ref(&said));
    setup.files.root("user", [brief]);
    setup.files.add(&format!("user/nodes/{brief}"), words);
    setup
        .changes
        .extend([score(brief, 40_000), said.line(brief)]);
    setup
        .files
        .join(&live(KID), crate::build::conflicts([brief]));
    let mut s = setup.on("t07s", "25 21:45").await;
    s.plan(25, Deal::full);
    s.night(25).await;
    s.dd.to("26 08:00").await;
    let find = |needs: &Value, what: &str| {
        let mut all = needs.as_array().expect("needsYou").iter();
        let one = all.find(|one| one["what"] == what);
        one.unwrap_or_else(|| panic!("no {what}: {needs}")).clone()
    };
    let shown = notes(&mut s.dd).await;
    let conflict = find(&shown["needsYou"], "conflict");
    assert_eq!(conflict["ids"], json!([KID, brief]), "{conflict}");
    assert_eq!(conflict["scopes"], json!([PA, "user"]), "{conflict}");
    for needs in [&shown["needsYou"], &shown["notes"][0]["needsYou"]] {
        assert_eq!(find(needs, "accept")["scopes"], json!([PA]), "{shown}");
    }
    let params = json!({ "id": HOLD, "base": s.live() });
    ok(&mut s.dd.a, "dream.reject", params).await;
    let shown = notes(&mut s.dd).await;
    let gone = find(&shown["notes"][0]["needsYou"], "accept");
    assert_eq!(gone["scopes"], json!([null]), "{gone}");
    s.dd.stop().await;
}

/// T-D10a-59 a to g, each a night that benches HOLD.
#[tokio::test(flavor = "multi_thread")]
async fn t59_the_next_day_only() {
    for (row, now, by_hand, from) in [
        ("a", "25 22:40", false, "2026-12-25T23:30:00.000Z"),
        ("b", "26 02:00", false, "2026-12-25T23:30:00.000Z"),
        ("c", "26 04:45", false, "2026-12-25T23:30:00.000Z"),
        ("d", "26 05:00", true, "2026-12-26T23:30:00.000Z"),
        ("g", "26 09:20", true, "2026-12-26T23:30:00.000Z"),
        ("f", "26 23:00", false, "2026-12-26T23:30:00.000Z"),
        ("h", "26 01:00", true, "2026-12-25T23:30:00.000Z"),
    ] {
        let mut s = Setup::base().at_once("t59", now).await;
        s.plan(25, Deal::full);
        if by_hand {
            assert_eq!(s.dd.now().await, "started", "{row}");
            s.dd.settle().await;
        } else {
            let start = s.dd.fc.wall();
            let mut waited = 0;
            while s.dd.runs().is_empty() {
                s.dd.fc.advance(Duration::from_secs(60));
                s.dd.settle().await;
                waited += 1;
                assert!(waited < 30, "{row}: no run since {start:?}");
            }
        }
        let shown = notes(&mut s.dd).await;
        let got = shown["notes"][0]["from"].as_str().expect("from");
        let time = |text: &str| svapna_store::parse_rfc3339(text).expect("a time");
        let ended = crate::fc::label(s.dd.fc.wall());
        assert_eq!(time(got), time(from), "{row}: ended {ended}");
        let accept = need("accept", HOLD, true);
        assert!(needs(&mut s.dd).await.contains(&accept), "{row}");
        let commit = s.dd.home().join("dreams").join("runs");
        for (path, bytes) in crate::support::all_files(&commit) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            assert!(
                !text.contains("\"later\"") && !text.contains("\"from\""),
                "{}",
                path.display()
            );
        }
        let mut s = s.restart().await;
        assert_eq!(
            notes(&mut s.dd).await["notes"][0]["from"],
            got,
            "{row}: after a restart"
        );
        let left = time(from)
            .duration_since(s.dd.fc.wall())
            .unwrap_or_default();
        s.dd.fc.advance(left.saturating_sub(Duration::from_mins(1)));
        s.dd.settle().await;
        assert!(
            needs(&mut s.dd).await.contains(&need("accept", HOLD, true)),
            "{row}: a minute before"
        );
        s.dd.fc.advance(Duration::from_mins(1));
        s.dd.settle().await;
        assert!(
            needs(&mut s.dd)
                .await
                .contains(&need("accept", HOLD, false)),
            "{row}: on time"
        );
        s.dd.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn t60_the_push_at_five() {
    for row in ["a", "off", "held", "none"] {
        let mut s = Story::new("t60").await;
        if row != "none" {
            s.plan(25, Deal::full);
        }
        let mut b = s.dd.c().await;
        s.night(25).await;
        let at_the_end = pushes(&mut b).await;
        let is_applied = usize::from(row != "none");
        assert_eq!(at_the_end, is_applied, "{row}: the run is applied");
        match row {
            "off" => set(&mut s.dd, json!({ "enabled": false })).await,
            "held" => drop(s.dd.memory_held().await),
            _ => {}
        }
        s.dd.to("26 04:59").await;
        let before = pushes(&mut b).await;
        s.dd.to("26 05:00").await;
        let mut want = before + usize::from(row != "none");
        assert_eq!(pushes(&mut b).await, want, "{row}: at five");
        if row != "none" {
            let shown = ok(&mut b, "dream.notes", json!({ "limit": 1 })).await;
            assert!(shown["needsYou"].to_string().contains(HOLD), "{shown}");
            assert!(!shown["needsYou"].to_string().contains("later"), "{shown}");
        }
        s.dd.to("26 21:30").await;
        assert_eq!(
            pushes(&mut b).await,
            want,
            "{row}: nothing for the rest of the day"
        );
        if row == "a" {
            s.plan(26, |deal| deal.delete("PA/tests001", DeleteReason::Faded));
            s.night(26).await;
            want += 1;
            assert_eq!(pushes(&mut b).await, want, "e: the next night");
            s.dd.fc.sleep_through(Duration::from_hours(9));
            s.dd.settle().await;
            assert_eq!(pushes(&mut b).await, want + 1, "c: on waking, once");
        }
        drop(b);
        s.dd.stop().await;
    }
}

/// BASE with this value in TESTS, OWN and the title of the memory on the bench.
fn holding(value: &str) -> Setup {
    let mut setup = Setup::base();
    for node in [TESTS, OWN] {
        let mut file = setup.files.node(&live(node));
        file.body = format!("Use {value} here.\n");
        setup.files.add(&live(node), file);
    }
    let said = wait_said();
    let mut file = wait_file();
    file.title = format!("Log in with {value}");
    setup.files.add(&bench(WAIT), file);
    let file = setup.files.node(&bench(WAIT));
    setup.changes.extend([
        approved(WAIT, &file),
        bench_line(WAIT, BenchState::Probation, "2026-12-20"),
        wait_record().put("PA"),
        said.line(WAIT),
    ]);
    setup
}

#[tokio::test(flavor = "multi_thread")]
async fn t47_a_value_that_became_a_secret() {
    let value = canary_key();
    let mut s = holding(&value).on("t47", "25 21:45").await;
    let secret = |list: &[(String, Vec<String>, bool)]| -> BTreeSet<String> {
        let own = list.iter().filter(|one| one.0 == "secret");
        own.flat_map(|one| one.1.clone()).collect()
    };
    assert_eq!(secret(&needs(&mut s.dd).await), BTreeSet::new());
    let stored = json!({ "provider": "gemini", "key": value });
    ok(&mut s.dd.a, "provider.setKey", stored).await;
    let tree = s.live();
    s.night(25).await;
    let both: BTreeSet<String> = [TESTS, WAIT].map(str::to_owned).into();
    assert_eq!(secret(&needs(&mut s.dd).await), both);
    let shown = notes(&mut s.dd).await;
    let mut about = shown["needsYou"].as_array().expect("needs").iter();
    let about = about.find(|one| one["ids"] == json!([WAIT]) && one["what"] == "secret");
    assert_eq!(about.expect("WAIT")["titles"], json!([null]));
    for method in ["dream.notes", "dream.items", "dream.runs"] {
        let params = if method == "dream.items" {
            json!({})
        } else {
            json!({ "limit": 9 })
        };
        let shown = ok(&mut s.dd.a, method, params).await;
        assert!(!shown.to_string().contains(&value), "{method}");
    }
    let dreams = s.dd.home().join("dreams");
    let held = crate::support::all_files(&dreams).into_iter();
    let held: Vec<_> = held
        .filter(|(_, bytes)| String::from_utf8_lossy(bytes).contains(&value))
        .collect();
    assert!(held.is_empty(), "{held:?}");
    assert_eq!(s.live(), tree, "WAIT isn't promoted");
    s.edit(TESTS, "body", json!("The user's words.\n")).await;
    assert_eq!(secret(&needs(&mut s.dd).await), [WAIT.to_owned()].into());
    s.dd.stop().await;
}

/// T-D10a-81.
#[tokio::test(flavor = "multi_thread")]
async fn t81_right_after_a_fresh_start() {
    let value = canary_key();
    let mut s = holding(&value).on("t81", "25 21:45").await;
    let stored = json!({ "provider": "gemini", "key": value });
    ok(&mut s.dd.a, "provider.setKey", stored).await;
    let image = s.dd.image();
    let file = image.home.lab.home.join("dreams").join("candidates");
    let file = file.join(format!("{}.json", crate::nodes::PA));
    std::fs::write(file, "{\"v\":1,").expect("damage");
    s.how.key = Some(value);
    let mut s = s.starts_on(image).await;
    let started = ok(
        &mut s.dd.a,
        "dream.startFresh",
        json!({ "seen": "damaged" }),
    )
    .await;
    assert_eq!(started, json!({}));
    let list = needs(&mut s.dd).await;
    let secret = need("secret", WAIT, false);
    assert!(
        list.contains(&secret),
        "a value in a title on the bench: {list:?}"
    );
    assert!(list.contains(&need("secret", TESTS, false)), "{list:?}");
    s.dd.stop().await;
}

/// T-D10a-59 j: the commit is made a second before five, and the run is applied after it.
#[tokio::test(flavor = "multi_thread")]
async fn t59_applied_after_five() {
    let mut s = Setup::base().at_once("t59j", "26 04:30").await;
    s.plan(25, Deal::full);
    let fc = s.dd.fc.clone();
    let left = std::sync::Mutex::new(Some(Duration::from_secs(2)));
    s.dd.seam.on("memory RefMoved", move || {
        if let Some(left) = left.lock().expect("the time").take() {
            fc.advance(left);
        }
    });
    s.dd.script.hold("labels");
    let mut waited = 0;
    while !s.dd.script.is_held() {
        s.dd.fc.advance(Duration::from_secs(30));
        tokio::time::sleep(Duration::from_millis(50)).await;
        waited += 1;
        assert!(waited < 58, "no run: {}", s.dd.fc.label());
    }
    let left = crate::fc::at("26 04:59:59").duration_since(s.dd.fc.wall());
    s.dd.fc.advance(left.expect("before five"));
    s.dd.script.release();
    s.dd.settle().await;
    assert_eq!(s.dd.fc.label(), "26 05:00:01");
    let shown = notes(&mut s.dd).await;
    let time = |value: &Value| {
        let text = value.as_str().expect("a time");
        svapna_store::parse_rfc3339(text).expect("a time")
    };
    let note = &shown["notes"][0];
    assert_eq!(time(&note["at"]), crate::fc::at("26 04:59:59"), "{note}");
    assert_eq!(time(&note["from"]), crate::fc::at("26 05:00"), "{note}");
    assert!(
        needs(&mut s.dd)
            .await
            .contains(&need("accept", HOLD, false)),
        "it is shown at once"
    );
    s.dd.stop().await;
}
