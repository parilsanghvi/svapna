//! What a trial goes by: its own yes, its own cap and nights, and its own key (T-D6-64 to 68, 72 and 74).

use serde_json::{Value, json};
use svapna_daemon_lib::DreamChoice;
use svapna_store::RunId;

use crate::h::{Lines, put};
use crate::lab::{T0, dropped_text};
use crate::support::canary_key;
use crate::tf::A;
use crate::trial::{copy_of, file, off, on, real, trial};
use crate::w::*;

/// A trial beside a config whose own yes and cap would let a dream work.
fn beside() -> How {
    How {
        config: Some(config(YES)),
        ..trial()
    }
}

/// A home without the trial's file.
fn bare(label: &str) -> Off {
    Off::new(label, "22 21:55")
}

fn toml(off: &Off) -> std::path::PathBuf {
    off.home.lab.home.join("dream-trial.toml")
}

#[tokio::test(flavor = "multi_thread")]
async fn t64_no_yes_of_its_own() {
    let no = YES.replace("enabled = true", "enabled = false");
    let other = YES.replace("gemini", "another");
    let whole = format!("[dreams]\n{YES}");
    let cut = whole.replace("[dreams]", "[dreams");
    let mut latin = whole.clone().into_bytes();
    latin.extend(b"# \xe9\xff\n");
    let rows: Vec<(&str, Option<Vec<u8>>, &str)> = vec![
        ("a", None, "notAnswered"),
        ("b", Some(Vec::new()), "notAnswered"),
        (
            "c",
            Some(b"[dreams]\nnightly_tokens = 40000\n".to_vec()),
            "notAnswered",
        ),
        ("d", Some(format!("[dreams]\n{no}").into_bytes()), "off"),
        (
            "e",
            Some(b"[dreams]\nenabled = true\n".to_vec()),
            "notAnswered",
        ),
        (
            "f",
            Some(format!("[dreams]\n{other}").into_bytes()),
            "providerNotAgreed",
        ),
        ("g", Some(cut.into_bytes()), "notAnswered"),
        ("h", Some(latin), "notAnswered"),
        (
            "i",
            Some(whole.replace("= true", "= \"true\"").into_bytes()),
            "notAnswered",
        ),
        ("no table", Some(YES.as_bytes().to_vec()), "notAnswered"),
        ("j", Some(b"a folder".to_vec()), "notAnswered"),
    ];
    for (row, text, want) in rows {
        let off = bare("t64");
        off.tf.allow(false);
        match text {
            Some(_) if row == "j" => std::fs::create_dir(toml(&off)).expect("a folder"),
            Some(text) => put(&toml(&off), text),
            None => {}
        }
        let mut dd = off.start(&beside()).await;
        let before = real(dd.home());
        assert_eq!(dd.now().await, want, "{row}");
        dd.a.call("window.open", json!({})).await;
        dd.to("24 12:00").await;
        assert_eq!(dd.tf.all().len(), 0, "{row}: not even a count");
        assert_eq!((dd.runs().len(), dd.nights().len()), (0, 0), "{row}");
        assert_eq!(real(dd.home()), before, "{row}");
        dd.stop().await;
    }
}

/// Rows k and l: a cap of 0, or a damaged one, keeps the night without a call.
#[tokio::test(flavor = "multi_thread")]
async fn t64_k_and_l_a_night_without_a_call() {
    for cap in ["\"many\"", "0", "-1"] {
        let off = bare("t64k");
        file(&off, &format!("{YES}nightly_tokens = {cap}\n"));
        let mut dd = off.start(&beside()).await;
        dd.to("22 22:30").await;
        assert_eq!((dd.nights().len(), dd.tf.all().len()), (1, 0), "{cap}");
        assert_eq!(dd.now().await, "capUsed", "{cap}");
        dd.stop().await;
    }
}

/// Rows n and o.
#[tokio::test(flavor = "multi_thread")]
async fn t64_n_and_o_read_once_and_only_dreams() {
    let off = bare("t64n");
    off.tf.allow(false);
    let how = beside();
    let mut dd = off.start(&how).await;
    let text = format!("[dreams]\n{YES}\n[models]\ndream = \"gemini-other\"\n");
    put(&toml(dd.off()), text);
    dd.to("22 22:30").await;
    assert_eq!(dd.now().await, "notAnswered");
    assert_eq!(dd.tf.all().len(), 0, "a yes that came after the start");
    dd.tf.allow(true);
    let dd = dd.restart(&on(&how)).await;
    dd.to("22 23:30").await;
    assert_eq!(dd.nights().len(), 1);
    let paths: Vec<String> = dd.tf.all().into_iter().map(|seen| seen.path).collect();
    assert_ne!(paths.len(), 0);
    assert!(
        !paths.iter().any(|path| path.contains("gemini-other")),
        "{paths:?}"
    );
    assert!(paths[0].contains("gemini-helium"), "{paths:?}");
    dd.stop().await;
}

fn choose(dd: &Dd, choice: &DreamChoice) {
    dd.d().daemon.choose(choice).expect("a choice");
}

fn stored(dd: &Dd) -> String {
    std::fs::read_to_string(dd.off().config_file()).expect("the config")
}

async fn cap(dd: &mut Dd) -> u64 {
    let status = dd.a.call("dream.status", json!({})).await;
    status["result"]["cap"].as_u64().expect("a cap")
}

/// Rows a to c: more than a no is stored, and doesn't reach the trial.
#[tokio::test(flavor = "multi_thread")]
async fn t65_a_to_c_what_stays_outside() {
    let mut dd = off("t65a", "22 21:55").start(&trial()).await;
    let own = std::fs::read(toml(dd.off())).expect("the trial's file");
    for tokens in [5_000_000, 1_000] {
        choose(&dd, &DreamChoice::NightlyTokens(tokens));
        assert!(stored(&dd).contains(&format!("nightly_tokens = {tokens}")));
        assert_eq!(cap(&mut dd).await, TRIAL_CAP);
    }
    choose(&dd, &DreamChoice::DreamModel("gemini-other".to_owned()));
    assert!(stored(&dd).contains("gemini-other"));
    dd.keep_awake(true);
    assert!(stored(&dd).contains("keep_awake = true"));
    dd.to("22 22:30").await;
    assert_eq!(dd.nights().len(), 1);
    assert_eq!(dd.tf.cost(N22), 58_000);
    let other = |seen: &crate::tf::Seen| seen.path.contains("gemini-other");
    assert!(!dd.tf.all().iter().any(other), "a model set in the app");
    assert_eq!(dd.pc.log(), [""; 0], "PW");
    assert_eq!(std::fs::read(toml(dd.off())).expect("it"), own);
    dd.stop().await;
}

/// Row d.
#[tokio::test(flavor = "multi_thread")]
async fn t65_d_the_pc_may_sleep_again() {
    let off = bare("t65d");
    file(&off, &format!("{YES}keep_awake = true\n"));
    let own = std::fs::read(toml(&off)).expect("the trial's file");
    let dd = off.start(&trial()).await;
    dd.to("22 22:06").await;
    assert_eq!(dd.pc.held(), 1, "the trial's own setting counts");
    dd.keep_awake(false);
    assert_eq!(dd.pc.held(), 0);
    assert!(stored(&dd).contains("keep_awake = false"));
    dd.to("22 22:30").await;
    assert_eq!((dd.pc.held(), dd.nights().len()), (0, 1));
    assert_eq!(std::fs::read(toml(dd.off())).expect("it"), own);
    dd.stop().await;
}

/// Rows e to g: a no holds at once and a later yes doesn't undo it.
#[tokio::test(flavor = "multi_thread")]
async fn t65_e_to_g_a_no_and_a_yes() {
    let how = trial();
    let mut dd = off("t65e", "22 21:55").start(&how).await;
    let own = std::fs::read(toml(dd.off())).expect("the trial's file");
    dd.to("22 22:06").await;
    assert_eq!(dd.tf.keys(), ["r1"]);
    dd.no();
    assert!(stored(&dd).contains("enabled = false"));
    dd.to("22 23:30").await;
    assert_eq!(dd.tf.keys(), ["r1"], "nothing after the no");
    assert_eq!(dd.now().await, "off");
    dd.yes();
    dd.tf.allow(false);
    assert!(stored(&dd).contains("enabled = true"));
    dd.to("23 23:30").await;
    assert_eq!(dd.tf.all().iter().filter(|seen| !seen.allowed).count(), 0);
    assert_eq!(
        dd.now().await,
        "off",
        "a yes in the app is none for the trial"
    );
    assert_eq!(std::fs::read(toml(dd.off())).expect("it"), own);
    dd.stop().await;

    let off = bare("t65g");
    off.tf.allow(false);
    let mut dd = off.start(&trial()).await;
    dd.yes();
    dd.tf.allow(false);
    dd.to("22 23:30").await;
    assert_eq!(dd.now().await, "notAnswered");
    assert_eq!(dd.tf.all().len(), 0);
    dd.stop().await;
}

/// T-D6-66 a to d.
#[tokio::test(flavor = "multi_thread")]
async fn t66_a_to_d_the_cap_of_a_night() {
    for (row, own, want) in [
        ("a", None, TRIAL_CAP),
        ("b", Some(58_000), 58_000),
        ("c", Some(80_000), TRIAL_CAP),
        ("c, one more", Some(80_001), TRIAL_CAP),
        ("c, the most", Some(5_000_000), TRIAL_CAP),
    ] {
        let off = bare("t66");
        let own = own.map_or(String::new(), |own: u64| {
            format!("nightly_tokens = {own}\n")
        });
        file(&off, &format!("{YES}{own}"));
        let mut dd = off.start(&beside()).await;
        dd.script.calls(
            &["r1", "r2", "r3", "r4"],
            &["g1"],
            &[["a1", "s1", "v1"], ["a2", "s2", "v2"], ["a3", "s3", "v3"]],
        );
        assert_eq!(cap(&mut dd).await, want, "{row}");
        dd.to("22 23:30").await;
        let cost = dd.tf.cost(N22);
        assert!(cost > 0 && cost <= want, "{row}: {cost}");
        for _ in 0..2 {
            dd.now().await;
            dd.to(if *dd.fc.label() < *"22 23:45" {
                "22 23:50"
            } else {
                "23 01:00"
            })
            .await;
        }
        let cost = dd.tf.cost(N22);
        assert!(cost <= want, "{row}: {cost} in one night");
        assert_eq!(dd.now().await, "capUsed", "{row}");
        dd.stop().await;
    }
}

/// T-D6-66 e: the cut call counts in full.
#[tokio::test(flavor = "multi_thread")]
async fn t66_e_a_kill_in_a_call() {
    let how = trial();
    let dd = off("t66e", "22 21:55").start(&how).await;
    dd.script.calls(
        &["r1", "r4"],
        &["g1"],
        &[["a1", "s1", "v1"], ["a2", "s2", "v2"]],
    );
    dd.to("22 22:06").await;
    assert_eq!(dd.tf.in_flight(), 1);
    let dd = dd.killed().await.start(&on(&how)).await;
    dd.to("22 23:30").await;
    assert_eq!(dd.nights().len(), 1);
    let cost = dd.tf.cost(N22);
    assert!(cost > 34_000 && cost <= TRIAL_CAP, "{cost}");
    let off = dd.stop().await;
    let copy = copy_of(&off).open();
    let budget = copy.dreams.budget(&crate::lab::day(N22), TRIAL_CAP);
    assert!(budget.expect("a budget").spent() >= cost);
}

/// A yes from before the first of these nights, which begin on the 10th.
const EARLY: &str = "enabled = true\nagreed = [\"gemini\"]\nagreed_at = \"2026-12-01T09:00:00Z\"\n";

fn spent(dd: &Dd) -> usize {
    let requests = dd.tf.requests();
    let nights = requests.into_iter().map(|seen| seen.night);
    nights.collect::<std::collections::BTreeSet<_>>().len()
}

/// T-D6-67 a to d and g, night by night.
#[tokio::test(flavor = "multi_thread")]
async fn t67_ten_nights() {
    let how = trial();
    let off = Off::new("t67", "10 21:55");
    file(&off, EARLY);
    let mut dd = off.start(&how).await;
    dd.script.calls(&["r4"], &[], &[]);
    for day in 10..=18 {
        dd.to(&format!("{day} 22:30")).await;
        assert_eq!(spent(&dd), day - 9, "the night of the {day}th");
    }
    assert_eq!(dd.now().await, "started", "one more run in the ninth");
    dd.to("18 23:00").await;
    assert_eq!((dd.nights().len(), spent(&dd)), (10, 9));
    dd.script.calls(&[], &[], &[]);
    dd.to("19 22:30").await;
    assert_eq!((dd.nights().len(), spent(&dd)), (11, 9), "it asks nothing");
    dd.script.calls(&["r4"], &[], &[]);
    dd = dd.restart(&on(&how)).await;
    dd.to("20 22:30").await;
    assert_eq!((dd.nights().len(), spent(&dd)), (12, 10), "the tenth");
    let sent = dd.tf.all().len();
    dd.to("21 22:30").await;
    assert_ne!(dd.now().await, "started");
    dd.to("22 12:00").await;
    dd = dd.restart(&on(&how)).await;
    dd.to("23 22:30").await;
    assert_ne!(dd.now().await, "started");
    dd.to("24 12:00").await;
    assert_eq!((dd.nights().len(), dd.tf.all().len()), (12, sent));
    dd.stop().await;
}

/// `count` runs that were called off, one a night from the 1st on, each with one request; every second one has no answer.
fn called_off(off: &Off, count: u32) {
    for n in 1..=count {
        let run = RunId::parse(&format!("019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e{n:02}"));
        let run = run.expect("a run id");
        let at = T0.replace("2026-12-22", &format!("2026-12-{n:02}"));
        let folder = off.copy().join("dreams").join("runs").join(run.as_str());
        put(
            &folder.join("meta.json"),
            dropped_text(&run, &at, &at, "cancelled"),
        );
        let line = json!({
            "v": 1, "key": "spend:1", "chats": [],
            "night": format!("2026-12-{n:02}"), "phase": "read", "reserved": 21_000,
        });
        let done = json!({ "v": 1, "key": "spend:1:done", "chats": [], "cost": 7_000 });
        let done = if n % 2 == 0 {
            format!("{done}\n")
        } else {
            String::new()
        };
        put(&folder.join("debates.jsonl"), format!("{line}\n{done}"));
    }
}

/// A trial with one night of its own, the 22nd, and this many before it that were called off.
async fn after(label: &str, how: &How, count: u32) -> Off {
    let dd = off(label, "22 21:55").start(how).await;
    dd.to("22 22:30").await;
    assert_eq!(dd.nights().len(), 1);
    let off = dd.stop().await;
    called_off(&off, count);
    off
}

/// T-D6-67 e and i.
#[tokio::test(flavor = "multi_thread")]
async fn t67_e_and_i_runs_called_off() {
    let how = trial();
    for (count, may) in [(8, true), (9, false)] {
        let off = after("t67e", &how, count).await;
        let sent = off.tf.all().len();
        let dd = off.start(&on(&how)).await;
        dd.to("23 22:30").await;
        assert_eq!(dd.tf.all().len() > sent, may, "after {count} and one");
        dd.to("24 22:30").await;
        assert_eq!(spent(&dd), if may { 2 } else { 1 }, "after {count} and one");
        dd.stop().await;
    }
}

/// T-D6-67 f and h: the tenth night's run goes on that night, and not in the next.
#[tokio::test(flavor = "multi_thread")]
async fn t67_f_and_h_the_tenth_night() {
    for is_over in [false, true] {
        let how = trial();
        let off = after("t67f", &how, 8).await;
        off.pc
            .types("23 22:06", if is_over { "24 21:58" } else { "23 23:00" });
        let dd = off.start(&on(&how)).await;
        dd.to("23 22:20").await;
        let before = dd.tf.requests().len();
        assert_eq!(before, 8, "the tenth night begins, and pauses");
        let dd = dd.restart(&on(&how)).await;
        dd.to("23 23:30").await;
        if is_over {
            dd.to("26 12:00").await;
            assert_eq!(dd.tf.requests().len(), before, "it isn't resumed");
        } else {
            assert_eq!(dd.tf.requests().len(), 10, "it finishes");
            assert!(dd.ends().iter().all(|why| !why.is_null()));
        }
        dd.stop().await;
    }
}

/// T-D6-67 j: the tenth night's run is at work when that night ends, and asks nothing in an eleventh.
#[tokio::test(flavor = "multi_thread")]
async fn t67_j_the_tenth_night_ends_in_the_middle() {
    let how = trial();
    let off = after("t67x", &how, 8).await;
    off.pc.types("23 21:59", "24 21:48");
    let dd = off.start(&on(&how)).await;
    dd.to("24 23:30").await;
    let nights: Vec<String> = dd
        .tf
        .requests()
        .into_iter()
        .map(|seen| seen.night)
        .collect();
    assert!(nights.contains(&"2026-12-23".to_owned()), "{nights:?}");
    assert!(
        !nights.contains(&"2026-12-24".to_owned()),
        "an eleventh: {nights:?}"
    );
    dd.stop().await;
}

/// T-D6-67 k: nights that can't be counted now are no fresh start of the count, and once they can be it goes by them.
#[tokio::test(flavor = "multi_thread")]
async fn t67_k_a_night_that_cant_be_read() {
    for (count, may) in [(8, true), (9, false)] {
        let how = trial();
        let off = after("t67r", &how, count).await;
        let runs = std::fs::read_dir(off.copy().join("dreams").join("runs")).expect("runs");
        let run = runs.flatten().map(|run| run.path()).min().expect("a run");
        let held = lock(&run.join("debates.jsonl"));
        let sent = off.tf.all().len();
        let mut dd = off.start(&on(&how)).await;
        dd.to("23 22:30").await;
        assert_eq!(dd.tf.all().len(), sent, "{count}: nobody can count");
        assert_ne!(dd.now().await, "started", "{count}");
        drop(held);
        dd.to("23 23:30").await;
        assert_eq!(dd.tf.all().len() > sent, may, "{count}: it can be read");
        dd.stop().await;
    }
}

/// T-D6-68 a, d, e and f; `check` holds every request against its key.
#[tokio::test(flavor = "multi_thread")]
async fn t68_two_keys_that_never_meet() {
    let how = trial();
    let mut dd = off("t68a", "22 21:50").start(&how).await;
    let task = dd.task().await;
    dd.end(task).await;
    let own = dd.d().key.clone();
    assert!(dd.tf.tt.requests().iter().all(|asked| asked.key == own));
    dd.to("22 22:06").await;
    let new = canary_key();
    let set = json!({ "provider": "gemini", "key": new });
    let r = dd.a.call("provider.setKey", set).await;
    assert_eq!(r["result"], json!({}), "{r}");
    dd.to("22 22:30").await;
    assert_eq!(dd.tf.requests().len(), 5);
    let task = dd.task().await;
    dd.end(task).await;
    let last = dd.tf.tt.requests().pop().expect("a task's request");
    assert_eq!(last.key, new);
    dd.stop().await;

    let how = How {
        keyless: true,
        ..trial()
    };
    let dd = off("t68d", "22 21:55").start(&how).await;
    dd.to("22 22:30").await;
    assert_eq!(dd.tf.requests().len(), 5, "without a key of the app's");
    dd.stop().await;

    let mut dd = off("t68e", "22 21:55").start(&trial()).await;
    dd.tf.always(A::Status(403));
    dd.to("22 23:30").await;
    assert!(!dd.tf.requests().is_empty());
    dd.now().await;
    dd.to("23 12:00").await;
    dd.stop().await;
}

/// T-D6-72: once dreams are switched on, the variable changes nothing but one line in the log.
#[tokio::test(flavor = "multi_thread")]
async fn t72_no_trial_once_dreams_are_on() {
    let how = How {
        switched_on: Some(true),
        ..beside()
    };
    let off = bare("t72");
    put(&off.copy().join("memory.git").join("HEAD"), "old");
    let old = crate::h::snap(&off.copy());
    let mut dd = off.start(&how).await;
    assert_eq!(cap(&mut dd).await, CAP);
    dd.to("22 22:30").await;
    let own = dd.d().key.clone();
    let sent = dd.tf.requests();
    assert_eq!(sent.len(), 5);
    assert!(sent.iter().all(|seen| seen.api == own), "the app's own key");
    assert_eq!(dd.runs().len(), 1, "the real memory");
    let off = dd.stop().await;
    assert_eq!(crate::h::snap(&off.copy()), old);

    let lines = Lines::default();
    let exits = std::sync::Arc::default();
    let daemon = lines.during(|| off.try_start(&on(&how), &exits));
    let told = lines.so_far();
    let told = told.iter().filter(|line| line.contains("no trial"));
    assert_eq!(told.count(), 1, "{:?}", lines.so_far());
    let _ = daemon.expect("a daemon").stop().await;
}

/// `dreamsOff` of `pending.add` and of `project.setPreferences`, each with a text of its own.
async fn dreams_off(dd: &mut Dd, text: &str) -> [Option<Value>; 2] {
    let folder = dd.off().folder("pa").display().to_string();
    let made = dd.a.call("chat.create", json!({ "folder": folder })).await;
    let typed = |text: String| json!([{ "text": text, "origin": "typed" }]);
    let add = json!({
        "chatId": made["result"]["chatId"],
        "spans": typed(format!("/remember {text}")),
    });
    let save = json!({
        "projectId": made["result"]["projectId"],
        "spans": typed(format!("{text} too")),
    });
    let added = dd.a.call("pending.add", add).await;
    assert_eq!(added["result"]["added"], true, "{added}");
    let saved = dd.a.call("project.setPreferences", save).await;
    let new = saved["result"]["added"].as_array().map(Vec::len);
    assert_eq!(new, Some(1), "{saved}");
    [added, saved].map(|r| r["result"].get("dreamsOff").cloned())
}

/// T-D6-74: the yes of a trial is only about the copy, so the waiting list still says that dreams are off.
#[tokio::test(flavor = "multi_thread")]
async fn t74_the_waiting_list_says_dreams_are_off() {
    for (row, how, is_trial) in [
        ("a", trial(), true),
        ("b", beside(), true),
        ("c", How::default(), false),
    ] {
        let off = bare("t74");
        if is_trial {
            file(&off, YES);
        }
        let mut dd = off.start(&how).await;
        let want = is_trial.then_some(json!(true));
        let want = [want.clone(), want];
        assert_eq!(dreams_off(&mut dd, "Use tabs").await, want, "{row}: before");
        dd.to("22 22:30").await;
        let ran = (dd.nights().len(), dd.runs().len());
        assert_eq!(ran, if is_trial { (1, 0) } else { (0, 1) }, "{row}");
        assert_eq!(dreams_off(&mut dd, "Use pnpm").await, want, "{row}: after");
        dd.stop().await;
    }
}
