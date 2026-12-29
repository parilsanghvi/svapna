//! NIGHT-D in a process of its own, which is ended for good at one line of its log (T-D3-37, 48).

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use crate::h::commit_id;
use crate::home::Home;
use crate::rig::{Place, at};
use crate::user::row_of;

const CHILD: &str = "SVAPNA_D3_NIGHT_CUT";
const STOPPED: &str = "@@stopped";
const ENDED: &str = "@@ended";

/// Where the process stops, and what happens before.
#[derive(Clone, Copy)]
pub struct Cut {
    /// How a log line starts, and which one of those.
    pub at: &'static str,
    pub nth: u64,
    /// The user's act of this row, once the first night is built.
    pub user: Option<&'static str>,
    /// The checker refuses the promotion in the first round.
    pub refused: bool,
    /// Only this many bytes of the ledger's lines are stored.
    pub half: Option<usize>,
}

impl Cut {
    pub const fn at(at: &'static str) -> Self {
        Self {
            at,
            nth: 1,
            user: None,
            refused: false,
            half: None,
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

impl Place {
    /// Commits the night in another process, which ends there; svapna isn't running afterwards.
    pub fn cut(&mut self, cut: &Cut) {
        self.close();
        let told = json!({
            "dir": self.home.lab.dir,
            "base": self.base.to_string(),
            "now": self.home.fc.text(),
            "at": cut.at,
            "nth": cut.nth,
            "user": cut.user,
            "refused": cut.refused,
            "half": cut.half,
        });
        let child = Command::new(std::env::current_exe().expect("this binary"))
            .args([
                "--exact",
                "stop::stand_in",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD, told.to_string())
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
                let _ = child.0.kill();
                let mut errors = String::new();
                let mut stderr = child.0.stderr.take().expect("stderr");
                let _ = stderr.read_to_string(&mut errors);
                panic!("it never came to `{}`: {all}{errors}", cut.at);
            }
        }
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
    let mut place = ManuallyDrop::new(Place::in_another(home, base));
    place.open();
    place.begin_plain();
    assert!(place.run().resumed(), "the run the test began");
    if told["refused"] == true {
        place.refuse(vec![vec![("scripted", at("PA/nodes/pc000004"))]]);
    }
    let seam = &place.w().seam;
    if let Some(row) = told["user"].as_str() {
        let (hand, row) = (place.hand(), row_of(row));
        let done = AtomicU64::new(0);
        seam.on("built", move || {
            if done.fetch_add(1, Ordering::SeqCst) == 0 {
                hand.all(row.acts);
            }
        });
    }
    if let Some(half) = told["half"].as_u64() {
        let half = usize::try_from(half).expect("small");
        seam.keep("append ledger.jsonl", half);
    }
    let nth = told["nth"].as_u64().expect("a number");
    let seen = AtomicU64::new(0);
    seam.on(&text("at"), move || {
        if seen.fetch_add(1, Ordering::SeqCst) + 1 == nth {
            say(STOPPED);
            std::thread::sleep(Duration::from_secs(120));
        }
    });
    let end = place.commit_again();
    say(&format!("{end:?}"));
    say(ENDED);
}
