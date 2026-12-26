//! Nothing is sent without a yes or after a no, whatever `config.toml` holds (T-D6-24, 25, 27 and 53, X9 and X12).

use std::time::Duration;

use serde_json::json;
use svapna_daemon_lib::DreamChoice;
use svapna_store::{ConfigWarning, DreamSettings, load_config, parse_rfc3339};

use crate::h::put;
use crate::lab::Home;
use crate::support::Root;
use crate::tf::A;
use crate::w::*;

const PROGRAM: &str = r"C:\Users\A B\AppData\Local\svapna\svapna-daemon.exe";

fn no_yes() -> Vec<(&'static str, Option<String>, &'static str)> {
    let some = |text: &str| Some(config(text));
    let agreed = "agreed = [\"gemini\"]\nagreed_at = \"2026-12-15T09:00:00Z\"\n";
    let on = |value: &str| some(&format!("enabled = {value}\n{agreed}"));
    vec![
        ("a", None, "notAnswered"),
        ("b", some(""), "notAnswered"),
        ("c", on("false"), "off"),
        ("d", on("\"true\""), "notAnswered"),
        ("e", on("1"), "notAnswered"),
        (
            "f",
            Some(format!("[dreams\nenabled = true\n{agreed}")),
            "notAnswered",
        ),
        ("h", some(agreed), "notAnswered"),
        (
            "j",
            some(&YES.replace("gemini", "another")),
            "providerNotAgreed",
        ),
        (
            "x09",
            some("enabled = true\nagreed = \"gemini\"\n"),
            "notAnswered",
        ),
        ("x09b", some("enabled = true\nagreed = []\n"), "notAnswered"),
    ]
}

/// Three quiet days with everything else in favour of a dream.
async fn three_days(dd: &mut Dd, what: &str, want: &str) {
    dd.a.call("window.open", json!({})).await;
    assert_eq!(dd.now().await, want, "{what}");
    dd.to("23 12:00").await;
    dd.pc.plug(false);
    dd.to("23 13:00").await;
    dd.pc.plug(true);
    let live = dd.memory_held().await;
    dd.to("23 14:00").await;
    dd.accept(live).await;
    dd.pc.sleeps_for(Duration::from_hours(5));
    dd.to("25 12:00").await;
    assert_eq!(dd.now().await, want, "{what}");
    assert_eq!(dd.tf.all().len(), 0, "{what}: not even a count");
    assert_eq!(dd.pc.log(), [""; 0], "{what}: PW");
    assert_eq!(dd.pc.writes(), [""; 0], "{what}: the entry");
}

#[tokio::test(flavor = "multi_thread")]
async fn t24_no_yes_no_call() {
    for (what, text, want) in no_yes() {
        for keep_awake in [false, true] {
            if keep_awake && matches!(what, "a" | "f" | "x09" | "x09b") {
                continue;
            }
            let what = format!("{what} {keep_awake}");
            let is_open = what.starts_with('h');
            let home = if is_open {
                Home::begun("t24")
            } else {
                Home::new("t24")
            };
            let off = Off::on(home, "22 20:00");
            off.tf.allow(false);
            let before = off.runs();
            let mut how = How {
                config: text.clone(),
                ..How::default()
            };
            if keep_awake && let Some(config) = &mut how.config {
                config.push_str("keep_awake = true\n");
            }
            if !what.starts_with(['d', 'e', 'j', 'x']) {
                off.pc.install(PROGRAM);
            }
            let mut dd = off.start(&how).await;
            three_days(&mut dd, &what, want).await;
            assert_eq!(dd.runs(), before, "{what}: the runs");
            if !keep_awake {
                let mut dd = dd.restart(&again()).await;
                assert_eq!(dd.now().await, want, "{what}, again");
                dd.to("26 12:00").await;
                assert_eq!(dd.tf.all().len(), 0, "{what}, again");
                dd.stop().await;
                continue;
            }
            dd.stop().await;
        }
    }
}

/// T-D6-24 i: `true` typed into the file is no answer to the question (D10a CO4).
#[tokio::test(flavor = "multi_thread")]
async fn t24_a_true_typed_into_the_file() {
    let off = Off::new("t24i", "22 20:00");
    off.tf.allow(false);
    let mut dd = off.start(&with("enabled = true\n")).await;
    dd.a.call("window.open", json!({})).await;
    dd.to("23 12:00").await;
    assert_eq!(dd.tf.all().len(), 0);
    assert_eq!(dd.now().await, "notAnswered");
    dd.stop().await;
}

/// T-D6-24 g: the file can't be read at the start.
#[tokio::test(flavor = "multi_thread")]
async fn t24_an_unreadable_file() {
    let off = Off::new("t24g", "22 20:00");
    off.tf.allow(false);
    put(&off.config_file(), config(YES));
    let locked = lock(&off.config_file());
    let mut dd = off.start(&again()).await;
    drop(locked);
    dd.a.call("window.open", json!({})).await;
    dd.to("23 12:00").await;
    assert_eq!(
        (dd.now().await.as_str(), dd.tf.all().len()),
        ("notAnswered", 0)
    );
    dd.stop().await;
}

/// X9: a damaged time of the yes is an old yes, so a window is enough by day.
#[tokio::test(flavor = "multi_thread")]
async fn x09_a_damaged_time() {
    for time in ["", "agreed_at = \"yesterday\"\n", "agreed_at = 5\n"] {
        let off = Off::new("x09", "23 09:00");
        off.pc.types("23 08:00", "23 21:00");
        let text = format!("enabled = true\nagreed = [\"gemini\"]\n{time}");
        let mut dd = off.start(&with(&text)).await;
        dd.a.call("window.open", json!({})).await;
        until("the run", || dd.tf.sent().len() == 1).await;
        dd.stop().await;
    }
}

fn read(text: &str) -> (svapna_store::Config, Vec<String>) {
    let dir = Root::new("d6-config");
    let file = dir.path.join("config.toml");
    put(&file, text);
    let loaded = load_config(&file);
    let warnings = loaded.warnings.iter().map(|warning| match warning {
        ConfigWarning::InvalidValue { key } => key.clone(),
        other => panic!("{text}: {other:?}"),
    });
    let warnings = warnings.collect();
    (loaded.config, warnings)
}

#[test]
fn t25_the_values_in_the_file() {
    let (config, warnings) = read("");
    assert_eq!(
        (config.dreams(), warnings.len()),
        (&DreamSettings::default(), 0)
    );
    let settings = DreamSettings::default();
    assert_eq!(settings.nightly_tokens, 150_000);
    assert_eq!((settings.enabled, settings.keep_awake), (None, false));
    let of = |lines: &str| {
        let (config, warnings) = read(&format!("[dreams]\n{lines}\n"));
        (config.dreams().clone(), warnings)
    };
    for good in [0, 1, 5_000_000] {
        let (got, warnings) = of(&format!("nightly_tokens = {good}"));
        assert_eq!((got.nightly_tokens, warnings.len()), (good, 0));
    }
    for bad in ["5000001", "-1", "1.5", "\"150000\"", "true"] {
        let (got, warnings) = of(&format!("nightly_tokens = {bad}"));
        assert_eq!(got.nightly_tokens, 0, "{bad}");
        assert_eq!(warnings, ["dreams.nightly_tokens"], "{bad}");
    }
    for (text, want, good) in [
        ("true", true, true),
        ("false", false, true),
        ("\"true\"", false, false),
        ("1", false, false),
        ("\"yes\"", false, false),
    ] {
        let (got, warnings) = of(&format!("keep_awake = {text}"));
        assert_eq!(
            (got.keep_awake, warnings.is_empty()),
            (want, good),
            "{text}"
        );
    }
    for bad in ["\"true\"", "1", "[true]"] {
        let (got, warnings) = of(&format!("enabled = {bad}"));
        assert_eq!(got.enabled, None, "{bad}");
        assert_eq!(warnings, ["dreams.enabled"], "{bad}");
    }
    for (agreed, names, good) in [
        ("", 0, true),
        ("agreed = []", 0, true),
        ("agreed = \"gemini\"", 0, false),
        ("agreed = [\"gemini\", 5]", 0, false),
        ("agreed = [\"gemini\"]", 1, true),
    ] {
        for lines in [
            format!("enabled = true\n{agreed}"),
            format!("{agreed}\nenabled = true"),
        ] {
            let (got, warnings) = of(&lines);
            let want = (names == 1).then_some(true);
            assert_eq!((got.enabled, got.agreed.len()), (want, names), "{lines}");
            assert_eq!(warnings.is_empty(), good, "{lines}: {warnings:?}");
        }
        let (got, _) = of(&format!("enabled = false\n{agreed}"));
        assert_eq!(got.enabled, Some(false), "a no stays one: {agreed}");
    }
    let (got, _) = of("agreed = [\"gemini\", 5]");
    assert_eq!(got.agreed, [""; 0], "a list with a hole is none");
    let (got, _) = of(YES);
    assert_eq!(got.agreed_at, parse_rfc3339("2026-12-15T09:00:00Z"));
}

#[test]
fn t25_the_models() {
    let (plain, _) = read("");
    let main = plain.model_for("dream").to_owned();
    for (key, role) in [("dream", "dream"), ("dreamSkeptic", "dreamSkeptic")] {
        for bad in ["5", "\"\"", "\"a b\""] {
            let (config, warnings) = read(&format!("[models]\n{key} = {bad}\n"));
            assert_eq!(config.role_model(role), None, "{key} = {bad}");
            assert_eq!(warnings, [format!("models.{key}")], "{key} = {bad}");
            assert_eq!(config.model_for("dream"), main);
        }
        let (config, warnings) = read(&format!("[models]\n{key} = \"gemini-x\"\n"));
        assert_eq!(config.role_model(role), Some("gemini-x"));
        assert_eq!(warnings.len(), 0);
    }
}

/// T-D6-25's last line: a choice changes its own keys and no other byte.
#[tokio::test(flavor = "multi_thread")]
async fn t25_the_rest_of_the_file_stays() {
    let mine = "# mine\n[models]   # odd  spaces\ndream = \"gemini-helium\"\n\n[dreams] # here\nstrange = 5\nenabled = false # why\n# last\n[other]\nx = [1,  2]\n";
    let how = How {
        config: Some(mine.to_owned()),
        ..How::default()
    };
    let dd = Off::new("t25", "22 12:00").start(&how).await;
    let file = || std::fs::read_to_string(dd.off().config_file()).expect("the config");
    dd.yes();
    let yes = file();
    assert!(yes.contains("enabled = true # why"), "{yes}");
    dd.keep_awake(true);
    dd.keep_awake(false);
    dd.no();
    let left = file();
    let own = ["agreed", "agreed_at", "keep_awake"];
    let lines = left.lines().filter(|line| {
        let key = line.split(" =").next().unwrap_or_default();
        !own.contains(&key)
    });
    let lines: Vec<&str> = lines.collect();
    assert_eq!(lines, mine.lines().collect::<Vec<_>>(), "{left}");
    // Between its two choices svapna may have kept the PC awake for the run that is due (S3, O5).
    let awake = dd.pc.log();
    let last = awake.last();
    assert!(
        last.is_none_or(|last| last.ends_with("dropped")),
        "{awake:?}"
    );
    dd.tf.check(CAP);
    dd.drop_daemon().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t27_a_no_in_the_middle_of_a_call() {
    let off = Off::new("t27", "22 22:50");
    off.pc.install(PROGRAM);
    let mut dd = off.start(&awake()).await;
    dd.script
        .calls(&["r1", "r2"], &["g1"], &[["a1", "s1", "v1"]]);
    let b = dd.c().await;
    dd.to("22 23:03").await;
    assert_eq!(dd.tf.sent().len(), 2);
    assert!(dd.pc.entry().is_some());
    dd.no();
    let file = std::fs::read_to_string(dd.off().config_file()).expect("the config");
    assert!(file.contains("enabled = false"), "{file}");
    assert_eq!(dd.pc.entry(), None);
    dd.to("22 23:04").await;
    assert_eq!(dd.pc.held(), 0, "PW");
    assert_eq!(dd.status().await, "paused off 57000");
    let (runs, files) = (dd.runs(), dd.off().home.snap());
    assert_eq!((runs.len(), runs[0]["ended"].is_null()), (1, true));
    until("both windows", || {
        let is_last = |c| {
            told(c)
                .last()
                .is_some_and(|line| line == "paused off 57000")
        };
        is_last(&dd.a) && is_last(&b)
    })
    .await;
    dd.to("25 23:00").await;
    assert_eq!(dd.tf.sent(), ["r1 22 23:00:00", "r2 22 23:02:00"]);
    let kept = dd.off().home.snap();
    assert!(kept == files, "the run is as it was");
    dd.stop().await;
}

/// The rows of T-D6-27: when the no comes, there is no request after it.
#[tokio::test(flavor = "multi_thread")]
async fn t27_whenever_it_comes() {
    for row in ["count", "wait", "quiet", "failed", "pause", "build", "wish"] {
        let mut dd = if row == "wish" {
            let dd = Dd::n21_done("t27w", &How::default()).await;
            dd.pc.types("22 14:00", "22 21:00");
            dd.to("22 15:00").await;
            dd
        } else {
            Dd::new("t27r", "22 22:50").await
        };
        let expect = match row {
            "count" => {
                dd.tf.count_takes(60);
                dd.to("22 23:00:30").await;
                assert_eq!(dd.tf.all().len(), 1, "a count is in flight");
                "paused off 0"
            }
            "wait" => {
                dd.tf.always(A::Status(503));
                dd.to("22 23:00:10").await;
                assert_ne!(dd.tf.sent().len(), 0);
                "paused off 0"
            }
            "quiet" => {
                dd.to("22 22:55").await;
                "idle 0"
            }
            "failed" => {
                dd.tf.always(A::Status(500));
                dd.to("22 23:30").await;
                assert!(dd.status().await.starts_with("waiting retry 0"));
                "idle 0"
            }
            "pause" => {
                dd.pc.types("22 23:01", "22 23:20");
                dd.to("22 23:10").await;
                assert_eq!(dd.status().await, "paused input 27000");
                "paused off 27000"
            }
            "build" => {
                dd.script.calls(&[], &[], &[]);
                dd.script.hold("build");
                dd.to("22 22:59:59").await;
                dd.fc.advance(Duration::from_secs(1));
                until("the build", || dd.script.is_held()).await;
                "idle 0"
            }
            _ => {
                assert_eq!(dd.now().await, "started");
                dd.to("22 15:01").await;
                "paused off 27000"
            }
        };
        dd.no();
        let sent = dd.tf.sent().len();
        dd.script.release();
        dd.to("24 12:00").await;
        assert_eq!(dd.tf.sent().len(), sent, "{row}");
        if row == "build" {
            assert_eq!(
                dd.runs()[0]["ended"]["why"],
                "applied",
                "P3: the commit goes on"
            );
            assert_eq!(dd.script.built(), 1);
        }
        let status = dd.status().await;
        let word = |line: &str| line.split(' ').next().map(str::to_owned);
        assert_eq!(word(&status), word(expect), "{row}: {status}");
        assert_eq!(dd.now().await, "off", "{row}");
        dd.stop().await;
    }
}

/// T-D6-27 h and X12: a no that can't be stored holds until the next start, and one that was stored for ever.
#[tokio::test(flavor = "multi_thread")]
async fn t27_a_no_that_cant_be_stored() {
    let mut dd = Dd::new("t27h", "22 22:50").await;
    dd.to("22 23:01").await;
    let locked = lock(&dd.off().config_file());
    assert!(dd.d().daemon.choose(&DreamChoice::No).is_err());
    drop(locked);
    dd.tf.allow(false);
    dd.to("23 12:00").await;
    assert_eq!((dd.tf.sent().len(), dd.now().await.as_str()), (1, "off"));
    dd.tf.allow(true);
    let dd = dd.restart(&again()).await;
    dd.to("23 12:11").await;
    assert_eq!(
        dd.tf.sent()[1..],
        ["g1 23 12:10:00"],
        "the file still says yes"
    );
    dd.no();
    let mut dd = dd.restart(&again()).await;
    dd.to("24 12:00").await;
    assert_eq!((dd.tf.sent().len(), dd.now().await.as_str()), (2, "off"));
    dd.stop().await;
}

/// T-D6-53: with the shipped constant nothing dreams, the yes is kept, and the repair still works.
#[tokio::test(flavor = "multi_thread")]
async fn t53_before_the_switch_on() {
    let home = Home::begun("t53");
    home.decide(false);
    let off = Off::on(home, "23 04:00");
    off.pc.install(PROGRAM);
    let how = How {
        switched_on: None,
        ..awake()
    };
    let mut dd = off.start(&how).await;
    dd.a.call("window.open", json!({})).await;
    let applied = || dd.runs()[0]["ended"]["why"] == "applied";
    until("the repair", applied).await;
    dd.tf.allow(false);
    let how = How {
        switched_on: None,
        ..again()
    };
    for (day, night) in [("24 12:00", 1), ("25 12:00", 2), ("26 12:00", 3)] {
        assert_eq!(dd.now().await, "off", "night {night}");
        dd.d()
            .daemon
            .choose(&DreamChoice::Yes(vec!["gemini".to_owned()]))
            .expect("a yes");
        dd.to(day).await;
        assert_eq!(dd.status().await, "idle 0");
        dd = dd.restart(&how).await;
    }
    let file = std::fs::read_to_string(dd.off().config_file()).expect("the config");
    assert!(file.contains("enabled = true"), "{file}");
    assert_eq!((dd.tf.all().len(), dd.runs().len()), (0, 1));
    assert_eq!((dd.pc.log().len(), dd.pc.writes().len()), (0, 0));
    dd.tf.allow(true);
    let dd = dd.restart(&again()).await;
    for (at, runs) in [("26 13:00", 2), ("26 23:00", 3), ("27 23:00", 4)] {
        dd.to(at).await;
        assert_eq!(dd.runs().len(), runs, "switched on: {at}");
    }
    assert!(dd.pc.entry().is_some());
    dd.stop().await;
}
