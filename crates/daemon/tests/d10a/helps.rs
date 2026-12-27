//! Whether dreams help: what the daemon answers is what the program prints (T-D8-26, T-D8-28 b and c, and T-D10a-62).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::home::Home;
use crate::led::{Led, On, at, night, said};
use crate::w::{How, Off, until};
use crate::x::*;

/// The daemon's answer in the words that REPORT's table has.
fn words(answer: &Value) -> String {
    let share = |of: &Value| format!("{}/{} {}%", of["n"], of["of"], of["percent"]);
    let mut out = String::new();
    for window in answer["windows"].as_array().expect("windows") {
        let rates = ["passedFirst", "notCorrected"].map(|rate| {
            let rate = &window[rate];
            match rate["none"].as_str() {
                Some(none) => {
                    assert_eq!(rate, &json!({ "none": none }));
                    none.to_owned()
                }
                None => format!("{} then {}", share(&rate["before"]), share(&rate["after"])),
            }
        });
        let of = |name: &str| window[name].as_str().expect("a text").to_owned();
        let (run, at, project) = (of("run"), of("at"), of("projectId"));
        out.push_str(&format!("{run} {at} {project}: {}\n", rates.join(" | ")));
    }
    let part = |of: &Value| format!("{} of {}", of["n"], of["of"]);
    let drops = &answer["drops"];
    let drops = if drops.is_null() {
        "none".to_owned()
    } else {
        format!(
            "{}, {}",
            part(&drops["afterDream"]),
            part(&drops["quietDays"])
        )
    };
    let [compared, cut, filling] = ["compared", "cut", "filling"].map(|name| &answer[name]);
    out + &format!("compared {compared}, cut {cut}, filling {filling}, drops {drops}\n")
}

/// `n` dreams with a full window each, and a project without one.
fn many(n: usize) -> Led {
    let mut led = Led::ser(&format!("P*30 {}", "|D| P*20".repeat(n)));
    led.change_after(1..6, |task| task.letter = 'R');
    led = led.and("PB", "P*30 R*5 P*95");
    led.nightly = true;
    led
}

/// The ledger of T-D8-21.
fn two_projects() -> Led {
    let mut led = Led::ser("(PPPPR)*10 |D| PRPRC PPRRP RPCPR PPRPP |D user| P*5");
    for (day, letter) in (1..).zip("nnnnncnnnnnn".chars()) {
        led.task("PB", at(day, "20:00"), letter);
    }
    led
}

/// The ledger of T-D8-25.
fn eight_weeks() -> Led {
    let mut led = Led {
        nightly: true,
        ..Led::default()
    };
    let twenty: Vec<char> = "PRPRCPPRRPRPCPRPPRPP".chars().collect();
    for day in 1..=56_usize {
        for hour in 0..5 {
            let after = (day * 5 + hour).checked_sub(155).filter(|n| *n < 20);
            let usual = if hour == 4 { 'R' } else { 'P' };
            let letter = after.map_or(usual, |n| twenty[n]);
            led.task("PA", at(day, &format!("{}:00", 9 + hour)), letter);
        }
    }
    for day in [10, 11, 12, 14, 20, 30, 40] {
        led.dream(night(day), "D");
    }
    led.edits
        .push((at(44, "08:30"), vec![crate::nodes::PA.to_owned()]));
    led
}

fn snap(home: &Path) -> BTreeMap<String, Vec<u8>> {
    let files = crate::support::all_files(&home.join("dreams")).into_iter();
    files
        .map(|(path, bytes)| (path.display().to_string(), bytes))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn t26_what_the_user_gets_is_what_the_program_prints() {
    let mut midnight = Led::ser("P*50");
    midnight.dream(at(7, "00:30"), "D");
    let mut both = Led::ser("P*30 |D| P*12 |D| P*3");
    both.tasks[0].on = On::None;
    let rows = [
        (Led::ser("P*30 |D| PPPPPPPRCFPPPPPPPRCF"), 1, 1, 0, 0),
        (Led::ser("P*30 |D| P*19"), 0, 0, 0, 1),
        (Led::ser("(Pn)*20 |D| (Pn)*12"), 1, 1, 0, 0),
        (Led::ser("P*30 |D| (Pn)*10 |D| P*20"), 2, 2, 0, 0),
        (Led::ser("P*30 |D user| P*20").and("PB", "n*50"), 2, 1, 0, 0),
        (Led::ser("P*30 |D| P*12 |D| P*20"), 1, 1, 1, 0),
        (Led::ser("P*24 R*6 |D| R*9 P*11"), 1, 1, 0, 0),
        (two_projects(), 1, 1, 0, 2),
        (eight_weeks(), 3, 3, 4, 0),
        (midnight, 1, 1, 0, 0),
        (both, 0, 0, 1, 1),
        (many(4), 4, 4, 0, 0),
        (many(9), 9, 9, 0, 0),
        (many(10), 10, 10, 0, 0),
        (many(11), 10, 11, 0, 0),
    ];
    for (row, (led, windows, compared, cut, filling)) in rows.into_iter().enumerate() {
        let want = said(&led.report(&format!("row {row}")).table);
        let home = Home::new("t26");
        home.write("ledger.jsonl", led.text());
        let how = with_file(Some("[dreams]\nenabled = false\n"));
        let mut dd = Off::on(home, "22 12:00").start(&how).await;
        let before = snap(dd.home());
        let got = ok(&mut dd.a, "dream.report", json!({})).await;
        assert_eq!(words(&got), want, "row {row}");
        assert_eq!(got["windows"].as_array().map(Vec::len), Some(windows));
        let sums = ["compared", "cut", "filling"].map(|name| got[name].as_u64().expect("a sum"));
        assert_eq!(sums, [compared, cut, filling], "row {row}");
        assert_eq!(got["drops"].is_null(), !(12..=14).contains(&row), "{got}");
        assert_eq!(snap(dd.home()), before, "row {row}: nothing changes");
        assert_eq!(dd.tf.all().len(), 0);
        dd.stop().await;
    }
}

/// T-D8-28 b and c.
#[tokio::test(flavor = "multi_thread")]
async fn t28_the_question_waits_for_nothing() {
    let home = Home::new("t28");
    home.write("ledger.jsonl", two_projects().text());
    let mut dd = Off::on(home, "22 21:00").start(&How::default()).await;
    let first = ok(&mut dd.a, "dream.report", json!({})).await;
    assert_eq!(first["compared"], 1);
    let soon = Duration::from_secs(20);
    dd.to("22 21:59:59").await;
    dd.script.hold("build");
    dd.fc.advance(Duration::from_mins(20));
    until("the build", || {
        dd.fc.advance(Duration::from_secs(5));
        dd.script.is_held()
    })
    .await;
    let asked = ok(&mut dd.a, "dream.report", json!({}));
    let now = tokio::time::timeout(soon, asked).await.expect("at once");
    assert_eq!(now, first, "a dream holds the run lock");
    let gate = dd.seam.gate("placed runs/R/result.json");
    dd.script.release();
    tokio::task::block_in_place(|| gate.wait());
    let asked = ok(&mut dd.a, "dream.report", json!({}));
    let now = tokio::time::timeout(soon, asked).await.expect("at once");
    assert_eq!(now, first, "inside its commit");
    gate.open();
    dd.settle().await;

    let first = ok(&mut dd.a, "dream.report", json!({})).await;
    let dreams = dd.home().join("dreams");
    let ledger = dreams.join("ledger.jsonl");
    let whole = std::fs::read_to_string(&ledger).expect("the ledger");
    std::fs::write(&ledger, format!("{whole}{{\"v\":1,\"key\":\"se")).expect("a torn line");
    let _ = std::fs::remove_file(dreams.join("ledger.snapshot.json"));
    let before = snap(dd.home());
    assert_eq!(ok(&mut dd.a, "dream.report", json!({})).await, first, "c");
    assert_eq!(snap(dd.home()), before, "c: nothing is made or repaired");
    std::fs::write(&ledger, whole).expect("whole again");
    dd.stop().await;
}
