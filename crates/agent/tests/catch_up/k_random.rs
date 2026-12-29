//! Random runs: T-CU-58.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::workspace::{BringOutcome, BringTrigger, CatchUpLimits};

use crate::b_branch::X;
use crate::c::*;

const LOCK: &str = "package-lock.json";
const PATHS: [&str; 6] = [
    LOCK,
    "src/a.txt",
    "src/b.txt",
    "src/c.txt",
    "sub/d.txt",
    "x/new.txt",
];
const HIDDEN: [&str; 2] = [".env", "build/x.o"];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

struct Sim {
    w: W,
    rng: Rng,
    n: u32,
    what: String,
    secrets: Vec<String>,
    install: String,
}

fn id(n: u32) -> String {
    format!("0193a1b2-0000-7000-8000-0000000001{n:02}")
}

impl Sim {
    fn text(&mut self, who: &str) -> String {
        self.n += 1;
        format!("{who} {} {}\n", self.n, crate::fixture::unique())
    }

    /// One edit of a random path; answers it.
    fn edit(&mut self, dir: &Path, who: &str) -> &'static str {
        let path = PATHS[usize::try_from(self.rng.below(6)).expect("small")];
        let text = self.text(who);
        if self.rng.below(4) == 0 && dir.join(path).is_file() {
            rm(&dir.join(path));
        } else {
            put(dir, path, text);
        }
        path
    }

    fn user(&mut self) {
        let repo = self.w.lab.repo.clone();
        for _ in 0..self.rng.below(3) {
            self.edit(&repo, "user");
        }
        if self.rng.below(3) == 0 {
            for path in HIDDEN {
                let text = self.text("hidden");
                put(&repo, path, &text);
                self.secrets.push(text.trim().to_owned());
            }
        }
        if self.rng.below(4) == 0 {
            self.w.user(&["add", "-A", "--", ":!.env"]);
            self.w.user(&["commit", "-q", "--allow-empty", "-m", "u"]);
        }
        if self.rng.below(4) == 0 {
            let to = if self.w.place().branch.as_deref() == Some("main") {
                X
            } else {
                "main"
            };
            self.w
                .user(&["symbolic-ref", "HEAD", &format!("refs/heads/{to}")]);
            self.w.user(&["reset", "-q"]);
        }
    }

    fn chat_is_here(&self) -> bool {
        let moved = self.w.recs("chatMoved").pop();
        let chat = moved.map_or_else(
            || "main".to_owned(),
            |r| r["branch"].as_str().expect("a branch").to_owned(),
        );
        self.w.place().branch == Some(chat)
    }

    fn waits(&self) -> bool {
        let mut waiting = BTreeSet::new();
        for r in self.w.tasks() {
            match r["type"].as_str() {
                Some("finished") if r["commit"].is_string() => {
                    waiting.insert(r["taskId"].as_str().expect("id").to_owned());
                }
                Some("broughtBack") => waiting.clear(),
                _ => {}
            }
        }
        !waiting.is_empty()
    }

    /// One catch-up, at times cut off and repaired; then all that must hold.
    fn catch(&mut self) {
        let (here, waits) = (self.chat_is_here(), self.waits());
        let before = self.w.folder();
        let cut = self.rng.below(3) == 0;
        if cut {
            let left = Cell::new(self.rng.below(8));
            let hook = on_step(move |_| {
                assert!(left.get() != 0, "a planned crash");
                left.set(left.get() - 1);
            });
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.w
                    .catch_raw(&self.w.lab.env, CatchUpLimits::default(), None)
                    .expect("a catch-up");
            }));
            drop(hook);
            if ran.is_err() {
                self.w.repair_take();
                self.w.catch();
            }
        } else {
            self.w.catch();
        }
        let what = self.what.clone();
        let w = &self.w;
        w.same_folder(&before, &what);
        assert!(!w.has_own_ref(), "{what}: a stray ref");
        if here && !waits {
            self.agrees();
        }
        self.hides();
        let mut told = BTreeSet::new();
        for note in w.stored("harnessNote") {
            if let Some(base) = note.get("base").and_then(Value::as_str) {
                assert!(told.insert(base.to_owned()), "{what}: two notes for {base}");
            }
        }
        let events = w.stored("caughtUp").len();
        assert_eq!(events, w.recs("caughtUp").len(), "{what}: one event each");
    }

    /// The copy's commit has the folder's files, but for what the install did.
    fn agrees(&self) {
        let w = &self.w;
        w.mirrors(&[LOCK, ".env"], &[], &self.what);
        let copy = w.in_copy("HEAD", LOCK);
        let folder = w.mine(LOCK);
        if copy != folder {
            assert_eq!(copy.as_ref(), Some(&self.install), "{}", self.what);
            assert_eq!(folder, Some(w.lab.blob_id(b"lock 1\n")), "{}", self.what);
        }
        let head = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
        w.whole_copy(&head, &[], &self.what);
    }

    fn hides(&self) {
        for secret in &self.secrets {
            self.w.no_leak(secret, &self.what);
        }
    }

    /// A bring-back's outcome: nothing of the user's is lost, and nothing is written on another branch.
    fn brings(&self, before: &BTreeMap<String, Vec<u8>>, o: &BringOutcome, here: bool) {
        let (w, what) = (&self.w, &self.what);
        let after = w.work_snap();
        for (path, bytes) in before {
            if after.get(path) != Some(bytes) {
                w.safe(path, bytes, what);
            }
        }
        w.tidy(what);
        if !here || matches!(o, BringOutcome::Held(_)) {
            assert_eq!(&after, before, "{what}: held, or on another branch");
        }
        self.hides();
    }

    fn task(&mut self, n: u32) {
        let id = id(n);
        let start = self.w.open(&id);
        let clone = self.w.clone.clone();
        let mut own = BTreeSet::new();
        for _ in 0..self.rng.below(3) {
            own.insert(self.edit(&clone, "svapna"));
        }
        self.user();
        let how = self.rng.below(5);
        if how == 0 {
            self.w.discard(&id, &start);
            let head = self.w.lab.hg(&self.w.clone, &["rev-parse", "HEAD"]);
            assert_eq!(head, start, "{}: a Discard", self.what);
            return;
        }
        let closed_as = if how == 1 { "abandoned" } else { "done" };
        let tip = self.w.close(&id, closed_as, &start);
        for line in self.w.lab.name_status(&self.w.clone, &start, &tip) {
            assert!(
                own.contains(&line[2..]),
                "{}: {line} isn't the task's",
                self.what
            );
        }
        let (before, here) = (self.w.work_snap(), self.chat_is_here());
        let o = self.w.bring(BringTrigger::Closed(&id));
        self.brings(&before, &o, here);
    }

    /// Bring back now, a clash settled at random.
    fn press(&mut self) {
        let (before, here) = (self.w.work_snap(), self.chat_is_here());
        let mut o = self.w.press(&[]);
        self.brings(&before, &o, here);
        if let BringOutcome::Held(h) = &o
            && h.reason == R::Clash
        {
            let mine = self.rng.below(2) == 0;
            let choices = all(h, if mine { Mine } else { Svapna });
            o = self.w.press(&choices);
            self.brings(&before, &o, here);
        }
    }
}

fn one_run(seed: u64) {
    let w = world_with(&format!("cu58x{seed}"), |lab| {
        lab.put(LOCK, "lock 1\n");
    });
    w.user(&["branch", X]);
    put(&w.clone, LOCK, "lock by the install\n");
    w.lab
        .hg(&w.clone, &["commit", "-q", "-am", "svapna install"]);
    std::fs::copy(w.clone.join(".git/index"), w.own_index()).expect("svapna's index");
    let mut record = w.lab.record(&w.chat);
    record.install_commit = Some(w.lab.hg(&w.clone, &["rev-parse", "HEAD"]));
    let stored = w.lab.store.write_workspace(&w.chat, &record);
    stored.expect("the install");
    let install = w.lab.blob_id(b"lock by the install\n");
    let out = w.out_snap();
    let mut sim = Sim {
        w,
        rng: Rng(seed),
        n: 0,
        what: format!("seed {seed}"),
        secrets: Vec::new(),
        install,
    };
    for step in 0..6 {
        sim.what = format!("seed {seed}, step {step}");
        sim.user();
        if sim.rng.below(4) == 0 && !sim.chat_is_here() {
            sim.w.moves_here();
        }
        if sim.waits() && sim.rng.below(2) == 0 {
            sim.press();
        }
        sim.catch();
        sim.task(step);
    }
    assert_eq!(sim.w.out_snap(), out, "seed {seed}: outside");
    let kinds = json!(sim.w.kinds()).to_string();
    assert!(!kinds.contains("\"failed\""), "seed {seed}: {kinds}");
}

rows! { one_run:
    t58_random_1(1);
    t58_random_2(2);
    t58_random_3(3);
    t58_random_4(4);
    t58_random_5(5);
    t58_random_6(6);
    t58_random_7(7);
    t58_random_8(8);
    t58_random_9(9);
    t58_random_10(10);
    t58_random_11(11);
    t58_random_12(12);
    t58_random_13(13);
    t58_random_14(14);
    t58_random_15(15);
    t58_random_16(16);
    t58_random_17(17);
    t58_random_18(18);
    t58_random_19(19);
    t58_random_20(20);
}

/// T-CU-58 in the full suite: many more seeds.
#[test]
#[ignore = "minutes; run in the full suite"]
fn t58_random_many() {
    for seed in 100..160 {
        one_run(seed);
    }
}
