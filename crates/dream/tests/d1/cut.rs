//! The D1 stand-in (DSI): this test binary again, as a process that does a list of things in a home and stops for good at one line of its log, so that the test can end it there.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::{By, Fault, Run, Trace, Trigger};

use crate::h::commit_id;
use crate::lab::*;

const CHILD: &str = "SVAPNA_D1_CUT";
const STOPPED: &str = "@@stopped";
const ENDED: &str = "@@ended";

/// What the stand-in is told; it acts on memory's trusted commit.
#[derive(Default, Clone)]
pub struct Told<'a> {
    /// The words that [`do_it`] and [`pay`] know.
    pub acts: &'a [&'a str],
    /// Where it stops: how a log line starts, and which one of those.
    pub at: &'a str,
    pub nth: usize,
    /// Appends that store only their first bytes.
    pub keep: &'a [(&'a str, usize)],
    /// Operations that work and then say they failed.
    pub report: &'a [&'a str],
}

/// The user's list of T-D1-44.
pub fn user_list() -> Vec<svapna_dream::Change> {
    let (candidates, pending) = (
        svapna_dream::ItemStore::Candidates,
        svapna_dream::ItemStore::Pending,
    );
    vec![
        score("user", K3, 1_000),
        remove_item(candidates, pa(), C2),
        put_item(pending, pa(), "w0000009", "w0000009"),
    ]
}

impl Home {
    /// Does these acts in a process of its own, and ends it at the line that starts with `at`.
    pub fn cut(&self, acts: &[&str], at: &str) {
        self.cut_as(&Told {
            acts,
            at,
            nth: 1,
            ..Told::default()
        });
    }

    pub fn cut_as(&self, told: &Told<'_>) {
        let words = json!({
            "dir": self.lab.dir,
            "base": self.lab.mem.commit.to_string(),
            "now": self.fc.text(),
            "acts": told.acts,
            "at": told.at,
            "nth": told.nth,
            "keep": told.keep,
            "report": told.report,
        });
        let child = Command::new(std::env::current_exe().expect("this binary"))
            .args([
                "--exact",
                "cut::stand_in",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD, words.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the stand-in");
        let mut child = Ending(child);
        let mut said = BufReader::new(child.0.stdout.take().expect("stdout"));
        let mut all = String::new();
        loop {
            let from = all.len();
            let read = said.read_line(&mut all).expect("a line");
            if all[from..].contains(STOPPED) {
                return;
            }
            if read == 0 || all[from..].contains(ENDED) {
                let mut errors = String::new();
                let stderr = child.0.stderr.take().expect("stderr");
                let _ = child.0.kill();
                let _ = std::io::Read::read_to_string(&mut { stderr }, &mut errors);
                panic!("it never came to `{}`: {all}{errors}", told.at);
            }
        }
    }
}

struct Ending(Child);

impl Drop for Ending {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn say(line: &str) {
    println!("{line}");
    let _ = std::io::stdout().flush();
}

/// Alone it does nothing.
#[test]
fn stand_in() {
    let Ok(told) = std::env::var(CHILD) else {
        return;
    };
    let told: Value = serde_json::from_str(&told).expect("what to do");
    let text = |key: &str| told[key].as_str().expect("text").to_owned();
    let base = commit_id(&text("base"));
    let home = Home::at(&PathBuf::from(text("dir")), base, &text("now"));
    let w = home.open();
    let nth = told["nth"].as_u64().expect("a number");
    let seen = std::sync::atomic::AtomicU64::new(0);
    w.seam.on(&text("at"), move || {
        if seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1 == nth {
            say(STOPPED);
            std::thread::sleep(Duration::from_secs(120));
        }
    });
    for keep in told["keep"].as_array().expect("a list") {
        let bytes = keep[1].as_u64().expect("a number");
        let bytes = usize::try_from(bytes).expect("small");
        w.seam.keep(keep[0].as_str().expect("a line"), bytes);
    }
    for what in told["report"].as_array().expect("a list") {
        let what = what.as_str().expect("a line");
        w.seam.fault(what, || Fault::Report(full()));
    }
    let mut run = None;
    for act in told["acts"].as_array().expect("a list") {
        let act = act.as_str().expect("an act");
        let done = if let Some(half) = act.strip_prefix("pay") {
            let half = half.parse().unwrap_or(0);
            pay(&w, &home.lab.dir.join(PAID), &mut run, half)
        } else {
            do_it(&w, act, &mut run)
        };
        say(&format!("{act}: {done}"));
    }
    say(ENDED);
}

/// Where each paid call of [`pay`] leaves a line.
pub const PAID: &str = "paid.txt";

/// Twenty model answers, each asked for only when it isn't stored yet, and only a part of the `half`-th stored (T-D1-15).
pub fn pay(w: &World, paid: &std::path::Path, run: &mut Option<Run>, half: u32) -> String {
    let run = run.get_or_insert_with(|| w.begin(Trigger::Schedule).expect("begin"));
    for n in 1..=20 {
        let key = format!("call{n}");
        if run
            .stored(Trace::Observations, &key)
            .expect("stored")
            .is_some()
        {
            continue;
        }
        let mut file = std::fs::OpenOptions::new();
        let mut file = file.append(true).create(true).open(paid).expect("paid");
        writeln!(file, "{key}").expect("paid");
        if n == half {
            w.seam.keep("append runs/R/observations.jsonl", 30);
        }
        let stored = run.append(Trace::Observations, &key, &[chat(CH1)], answer(&key));
        stored.expect("the answer");
    }
    "paid".to_owned()
}

fn do_it(w: &World, act: &str, run: &mut Option<Run>) -> String {
    let night_by = |run: &mut Option<Run>, memory| {
        let run = run.get_or_insert_with(|| w.begin(Trigger::Schedule).expect("begin"));
        format!("{:?}", run.commit(w.at(), |_| Ok(night(memory))))
    };
    let held = |run: &mut Option<Run>, trace, key: &str, text: &str| {
        let run = run.get_or_insert_with(|| w.begin(Trigger::Schedule).expect("begin"));
        format!("{:?}", run.append(trace, key, &[chat(CH1)], answer(text)))
    };
    match act {
        "seed" => format!("{:?}", w.change(By::User, |_| seed())),
        "begin" => {
            *run = Some(w.begin(Trigger::Schedule).expect("begin"));
            "begun".to_owned()
        }
        "o1" => held(run, Trace::Observations, "o1", "o1"),
        "o2" => held(run, Trace::Observations, "o2", "o2"),
        "d1" => held(run, Trace::Debates, "d1", "d1"),
        "d2" => held(run, Trace::Debates, "o1", "of the debate"),
        "again" => held(run, Trace::Observations, "o1", "other words"),
        "half" => {
            w.seam.keep("append runs/R/observations.jsonl", 30);
            held(run, Trace::Observations, "o3", "o3")
        }
        "night-m" => night_by(run, true),
        "night-0" => night_by(run, false),
        "stale-m" | "stale-0" => {
            let base = w.at();
            w.user_edit("the user's own");
            let run = w.begin(Trigger::Schedule).expect("begin");
            format!("{:?}", run.commit(base, |_| Ok(night(act == "stale-m"))))
        }
        "checked-m" => {
            w.hook
                .find(vec![crate::own::problem("NODE", "user/root.md")]);
            night_by(run, true)
        }
        "recover" => format!("{:?}", w.recover()),
        "change" => format!("{:?}", w.change(By::User, |_| user_list())),
        "fresh" => {
            let svapna_dream::Status::Unavailable { reason } = w.status() else {
                return "nothing to start fresh from".to_owned();
            };
            format!("{:?}", w.start_fresh(&reason))
        }
        other => panic!("unknown act {other}"),
    }
}
