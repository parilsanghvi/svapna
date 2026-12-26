//! The whole report, eight weeks of it, and that reading changes nothing (T-D8-21, 23, 25).

use std::path::Path;
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

use svapna_dream::helping::Records;
use svapna_dream::{Change, Committed, DreamError, Night, Reason, Trigger};

use crate::calls::{THERE, TWENTY};
use crate::lab::{Home, Seam};
use crate::led::{Led, PNPM, Report, at, joined, night, read};
use crate::nodes::{PA, PB};

/// The ledger of T-D8-21.
pub fn two_projects() -> Led {
    let mut led = Led::ser(&format!("(PPPPR)*10 |D| {TWENTY} |D user| P*5"));
    for (n, task) in (1..).zip(&mut led.tasks) {
        let more = if (51..=70).contains(&n) { 13 } else { 10 };
        task.calls = Some(more + n % 4);
    }
    for n in THERE {
        led.after(n).shown = vec![PNPM];
    }
    for (day, letter) in (1..).zip("nnnnncnnnnnn".chars()) {
        led.task("PB", at(day, "20:00"), letter).calls = Some(4);
    }
    led
}

#[test]
fn t21_the_whole_report() {
    let led = two_projects();
    let (r1, r2) = (led.run_of(0), led.run_of(1));
    let wanted = format!(
        "\
dreams that changed memory: 2, that promoted something: 2; tasks with a final label: 87

project {PA}
  passed the first time: 56 of 75 (75%)
  not corrected: 73 of 75 (97%)

project {PB}
  passed the first time: no tests to compare
  not corrected: too few to tell (12 tasks)

dream {r1} 2026-12-10T17:10:00Z project {PA}
  passed the first time: before 24 of 30 (80%), after 11 of 20 (55%), drop 25.0, would have fired
    model calls: 11.5 before (30 tasks), 14.5 after (20 tasks)
    its memories: in 9 of 9 tasks that went wrong, in 2 of 11 others
  not corrected: before 30 of 30 (100%), after 18 of 20 (90%), drop 10.0
    model calls: 11.5 before (30 tasks), 14.5 after (20 tasks)
    its memories: in 2 of 2 tasks that went wrong, in 9 of 18 others

dream {r2} 2026-12-14T17:10:00Z project {PA}
  passed the first time: not full: before 30 of 30, after 5 of 20
  not corrected: not full: before 30 of 30, after 5 of 20

dream {r2} 2026-12-14T17:10:00Z project {PB}
  passed the first time: no tests to compare
  not corrected: not full: before 12 of 30, after 0 of 20

in all
  passed the first time: 1 full, 0 cut short, 1 not full
  not corrected: 1 full, 0 cut short, 2 not full
  a drop of 25 points: after a dream 1 of 1, after a day without a promotion 0 of 1
"
    );
    let said = led.report("whole");
    assert_eq!(said.text, wanted);
    let quiet = &said.numbers.quiet_days;
    assert_eq!(quiet.len(), 1);
    let full = quiet[0].rates[0].as_ref().expect("the first rate");
    assert_eq!((full.before.0, full.after.0), (24, 16), "6 Dec");
}

/// The ledger of T-D8-25, as svapna writes it night by night.
pub fn eight_weeks() -> Led {
    let mut led = Led {
        nightly: true,
        ..Led::default()
    };
    let twenty: Vec<char> = TWENTY.chars().filter(|c| *c != ' ').collect();
    for day in 1..=56_usize {
        for hour in 0..5 {
            let after = (day * 5 + hour).checked_sub(155).filter(|n| *n < 20);
            let letter = after.map_or_else(|| if hour == 4 { 'R' } else { 'P' }, |n| twenty[n]);
            let started = at(day, &format!("{}:00", 9 + hour));
            let task = led.task("PA", started, letter);
            if let Some(n) = after {
                task.calls = Some(12);
                if THERE.contains(&(n + 1)) {
                    task.shown = vec![PNPM];
                }
            }
        }
    }
    for day in [10, 11, 12, 14, 20, 30, 40] {
        led.dream(night(day), "D");
    }
    led.edits.push((at(44, "08:30"), vec![PA.to_owned()]));
    led
}

#[test]
fn t25_eight_weeks_from_the_ledger_alone() {
    let led = eight_weeks();
    let said = led.report("eight weeks");
    let sums = "\
in all
  passed the first time: 3 full, 4 cut short (another dream 3, the user 1), 0 not full
  not corrected: 3 full, 4 cut short (another dream 3, the user 1), 0 not full
  a drop of 25 points: after a dream 1 of 3, after a day without a promotion 0 of 5
";
    assert!(said.text.ends_with(sums), "{}", said.text);
    let block = said.block(6);
    assert!(
        block[0].ends_with("drop 25.0, would have fired"),
        "{block:#?}"
    );
    let calls = "    model calls: 10 before (30 tasks), 12 after (20 tasks)";
    let there = "    its memories: in 9 of 9 tasks that went wrong, in 2 of 11 others";
    assert_eq!([&block[1], &block[2]], [calls, there]);
    let first = at(1, "00:00") / 86_400;
    let days = said.numbers.quiet_days.iter();
    let days: Vec<u64> = days
        .map(|day| u64::try_from(day.day).expect("a day") - first)
        .collect();
    assert_eq!(days, [6, 26, 36, 46, 50], "6 and 26 Dec, 5, 15 and 19 Jan");
}

/// T-D8-25's last row: a chat deleted before the label takes one task out of both rates.
#[test]
fn t25_a_chat_deleted_before_the_label() {
    let led = eight_weeks();
    let whole = led.report("whole");
    assert_eq!(whole.project("PA"), counts(&led, None));
    // A task that lies in no window of a dream, on day 52.
    let mut deleted = led.clone();
    deleted.tasks[256].letter = 'w';
    let said = deleted.report("deleted");
    assert_eq!(said.project("PA"), counts(&led, Some(256)));
    let blocks = |report: &Report| (1..=7).map(|n| report.block(n)).collect::<Vec<_>>();
    assert_eq!(blocks(&said), blocks(&whole));
}

fn counts(led: &Led, without: Option<usize>) -> [String; 2] {
    let tasks = led.tasks.iter().enumerate();
    let tasks: Vec<char> = tasks
        .filter(|(n, _)| Some(*n) != without)
        .map(|(_, t)| t.letter)
        .collect();
    let all = tasks.len();
    let passed = tasks.iter().filter(|letter| **letter == 'P').count();
    let corrected = tasks.iter().filter(|letter| **letter == 'C').count();
    [passed, all - corrected].map(|good| {
        let percent = (200 * good + all) / (2 * all);
        format!("{good} of {all} ({percent}%)")
    })
}

// It only reads

fn planted(label: &str) -> (Home, String) {
    let home = Home::bare(label);
    let ledger = two_projects().text();
    let said = Report::in_home(&home, label, &ledger);
    (home, said.text)
}

/// REPORT with every file operation written down; it may only read the ledger.
fn watched(home: &Home) -> Result<String, DreamError> {
    let seam = Seam::new(&home.lab.home);
    let read = Records::read_with(home.lab.home.clone(), &*home.fc, seam.dreams());
    let log = seam.take();
    let only = |line: &String| line.starts_with("read ledger.jsonl ");
    assert!(log.iter().all(only), "{log:?}");
    read.map(|records| records.report())
}

#[test]
fn t23_the_same_bytes_and_nothing_written() {
    let (home, text) = planted("reads");
    let same = |what: &str| {
        let before = home.snap_home();
        for _ in 0..2 {
            assert_eq!(watched(&home).expect(what), text, "{what}");
        }
        assert_eq!(home.snap_home(), before, "{what}");
    };
    same("a");
    assert!(!home.has("ledger.snapshot.json"), "b: none is made");
    home.write(
        "ledger.snapshot.json",
        r#"{"v":1,"len":5,"lines":1,"key":"day:x"}"#,
    );
    same("b, one that doesn't fit");
    home.write("ledger.snapshot.json", "{broken");
    same("b, a broken one");

    let half = &two_projects().text()[..90];
    let whole = home.text("ledger.jsonl");
    home.write("ledger.jsonl", format!("{whole}{half}"));
    same("c");
    assert!(!home.has("ledger.jsonl.torn"), "c");
    home.write("ledger.jsonl", &whole);

    let run = "019b0000-0000-7000-8000-00000000abcd";
    home.write(&format!("runs/{run}/meta.json"), "{broken");
    home.write(&format!("runs/{run}/result.json"), "{broken");
    same("d");

    home.fc.set("2027-12-20T00:00:00Z");
    for project in [PB, PA] {
        let folder = home.lab.home.join("projects").join(project);
        std::fs::create_dir_all(folder).expect("a folder");
    }
    same("h");

    let file = home.file("ledger.jsonl");
    let set = |read_only: bool| {
        let mut rights = file.metadata().expect("the ledger").permissions();
        rights.set_readonly(read_only);
        std::fs::set_permissions(&file, rights).expect("its rights");
    };
    set(true);
    same("f");
    set(false);
}

#[test]
fn t23_another_home_folder() {
    let (_, text) = planted("one name");
    let (_, other) = planted("quite another name");
    assert_eq!(text, other);
}

/// Three ledgers that nobody may guess from: a bad line, a newer one, and a linked file.
fn unreadable(home: &Home) -> [(&'static str, Reason); 2] {
    let path = home.file("ledger.jsonl");
    [
        (
            "{broken}\n",
            Reason::Damaged {
                path: path.clone(),
                line: Some(3),
            },
        ),
        (
            "{\"v\":2,\"key\":\"new:1\",\"at\":\"2026-12-01T00:00:00Z\",\"by\":\"user\",\"event\":{}}\n",
            Reason::NewerFormat { path },
        ),
    ]
}

fn with_line_3(ledger: &str, line: &str) -> String {
    let lines: Vec<&str> = ledger.split_inclusive('\n').collect();
    format!("{}{line}{}", lines[..2].concat(), lines[2..].concat())
}

#[test]
fn t23_no_report_of_a_ledger_that_cannot_be_read() {
    let (home, _) = planted("bad");
    let whole = home.text("ledger.jsonl");
    for (line, why) in unreadable(&home) {
        home.write("ledger.jsonl", with_line_3(&whole, line));
        let before = home.snap_home();
        match watched(&home) {
            Err(DreamError::Unavailable { reason }) => assert_eq!(reason, why),
            other => panic!("{line}: {other:?}"),
        }
        assert_eq!(home.snap_home(), before);
    }
    home.write("ledger.jsonl", &whole);
    let twin = home.lab.home.join("twin.jsonl");
    std::fs::hard_link(home.file("ledger.jsonl"), twin).expect("a hard link");
    match watched(&home) {
        Err(DreamError::Unavailable {
            reason: Reason::GuardFailed { path },
        }) => assert_eq!(path, home.file("ledger.jsonl")),
        other => panic!("a linked ledger: {other:?}"),
    }
}

/// T-D8-23 e: asked right before and right after a run's lines are written, while its commit holds dream state.
#[test]
fn t23_while_a_dream_commits() {
    let home = Home::new("commits");
    let led = two_projects();
    let mut lines = led.lines();
    let last = lines.last().expect("a line")["at"].clone();
    let own = lines
        .iter()
        .position(|line| line["at"] == last)
        .expect("its first");
    let tonight = lines.split_off(own);
    home.write("ledger.jsonl", joined(&lines));
    let before = read(&home).report();

    let w = home.open();
    let heard: Arc<Mutex<Vec<String>>> = Arc::default();
    for point in ["append ledger.jsonl", "appended ledger.jsonl"] {
        let (heard, home, clock) = (
            Arc::clone(&heard),
            home.lab.home.clone(),
            Arc::clone(&home.fc),
        );
        w.seam.on(point, move || {
            let read = Records::read(home.clone(), &*clock).expect("the ledger");
            heard.lock().expect("heard").push(read.report());
        });
    }
    let changes = tonight.iter().map(|line| {
        let event = serde_json::from_value(line["event"].clone()).expect("an event");
        let key = line["key"].as_str().expect("a key").to_owned();
        Change::Event { key, event }
    });
    let changes: Vec<Change> = changes.collect();
    home.fc.set(last.as_str().expect("a time"));
    let run = w.begin(Trigger::Schedule).expect("begin");
    let night = Night {
        changes,
        memory: None,
        note: None,
    };
    let done = run.commit(w.at(), |_| Ok(night)).expect("the commit");
    assert_eq!(done, Committed::Applied);
    let heard = heard.lock().expect("heard").clone();
    assert_eq!(heard, [before, led.report("after").text]);
}

// The program itself

/// Built and started by cargo, as SH1 says.
fn program(home: &Path) -> Output {
    // rustup's cargo, which gives every rustc the repository's toolchain; `CARGO` is the toolchain's own.
    let mut cargo = Command::new("cargo");
    cargo.args([
        "run",
        "--quiet",
        "--locked",
        "--offline",
        "-p",
        "svapna-dream",
    ]);
    cargo.args(["--example", "report", "--"]).arg(home);
    cargo.current_dir(env!("CARGO_MANIFEST_DIR"));
    cargo.output().expect("the program")
}

#[test]
fn t23_the_program() {
    let (home, text) = planted("program");
    let before = home.snap_home();
    for _ in 0..2 {
        let done = program(&home.lab.home);
        let said = String::from_utf8_lossy(&done.stderr).into_owned();
        assert_eq!(done.status.code(), Some(0), "{said}");
        // The program takes the zone of the PC, which no line of this ledger shows but the last.
        let own = String::from_utf8(done.stdout).expect("utf-8");
        let most = |text: &str| {
            text.rsplit_once(", after a day")
                .expect("the last line")
                .0
                .to_owned()
        };
        assert_eq!(most(&own), most(&text));
        assert!(said.is_empty(), "{said}");
    }
    assert_eq!(home.snap_home(), before);

    let whole = home.text("ledger.jsonl");
    for (line, _) in unreadable(&home) {
        home.write("ledger.jsonl", with_line_3(&whole, line));
        let done = program(&home.lab.home);
        let said = String::from_utf8_lossy(&done.stderr).into_owned();
        assert_eq!(done.status.code(), Some(1), "{line}");
        assert!(done.stdout.is_empty(), "{line}");
        // cargo adds a line of its own for an exit code it doesn't expect.
        let own: Vec<&str> = said
            .lines()
            .filter(|l| !l.starts_with("error: process"))
            .collect();
        let own: Vec<&&str> = own.iter().filter(|line| !line.trim().is_empty()).collect();
        assert_eq!(own.len(), 1, "{said}");
        assert!(own[0].contains("ledger.jsonl"), "{said}");
    }
}
