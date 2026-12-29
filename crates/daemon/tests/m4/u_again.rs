//! svapna's own check of memory after Windows refused one of its files (OP15): T-M4-171.

use std::fs::File;
use std::os::windows::fs::OpenOptionsExt as _;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_memory::StateName;

use crate::client::C;
use crate::fixtures::*;
use crate::h::{Lab, junction, put, remove_folder};
use crate::h24::one;
use crate::support::cut_off;
use crate::w::{Logged, Moved, Opts, W, alone, until};

const SEC: Duration = Duration::from_secs(1);
const MIN: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);
/// How late a check may come: the loop looks now and then.
const LATE: Duration = Duration::from_secs(45);
const CHECKED: &str = "memory was checked again by itself";

struct Again {
    w: W,
    clock: Moved,
    log: Logged,
}

impl Again {
    async fn new(lab: Lab, log: &Logged) -> Self {
        Self::with(lab, log, Opts::default()).await
    }

    async fn with(lab: Lab, log: &Logged, opts: Opts) -> Self {
        let clock = Moved::default();
        let opts = Opts {
            clock: Some(clock.clone()),
            ..opts
        };
        Self {
            w: W::on(lab, &opts).await,
            clock,
            log: log.clone(),
        }
    }

    fn checks(&self) -> usize {
        self.log.lines(CHECKED).len()
    }

    /// No other program can read this file of the repo until the handle goes.
    async fn refuse(&self, name: &str) -> File {
        let at = self.w.lab().repo().join(name);
        let held = std::sync::Mutex::new(None);
        until("nobody reads the file", || {
            let mut options = File::options();
            let file = options.read(true).share_mode(0).open(&at).ok();
            let mut held = held.lock().expect("a handle");
            *held = file;
            held.is_some()
        })
        .await;
        let file = held.into_inner().expect("a handle");
        file.expect("the file")
    }

    /// The same, and memory has met it.
    async fn refused(&self, a: &mut C) -> File {
        let held = self.refuse("HEAD").await;
        let status = a.ok("recheck", json!({})).await;
        assert_eq!(status["state"], "unavailable", "{status}");
        assert_eq!(status["reason"]["kind"], "guardFailed", "{status}");
        held
    }

    /// How long until svapna's next own check, in steps of ten seconds.
    async fn next(&self, most: Duration) -> Option<Duration> {
        let before = self.checks();
        let mut waited = Duration::ZERO;
        while waited < most {
            self.clock.tick(10 * SEC).await;
            waited += 10 * SEC;
            if self.checks() > before {
                assert_eq!(self.checks(), before + 1, "one at a time");
                return Some(waited);
            }
        }
        None
    }

    #[track_caller]
    fn is_about(got: Option<Duration>, want: Duration) {
        let got = got.unwrap_or_else(|| panic!("no check after {want:?}"));
        assert!((want..=want + LATE).contains(&got), "{got:?} for {want:?}");
    }

    /// Two days without a check.
    async fn is_quiet(&self, row: &str) {
        let before = self.checks();
        assert_eq!(self.next(20 * MIN).await, None, "{row}");
        for _ in 0..48 {
            self.clock.tick(HOUR).await;
        }
        self.clock.tick(DAY).await;
        assert_eq!(self.checks(), before, "{row}");
    }

    fn state(&self) -> StateName {
        self.w.repo().status().state
    }
}

/// Rows a and h, and the count that starts anew.
#[tokio::test(flavor = "multi_thread")]
async fn t171_a_h_three_times_and_no_more() {
    if !alone("u_again::t171_a_h_three_times_and_no_more", &[]) {
        return;
    }
    let log = Logged::start();
    let t = Again::new(trusted("again-a", &mv()), &log).await;
    let mut a = t.w.client().await;
    let live = t.w.live();
    let held = t.refused(&mut a).await;
    for wait in [MIN, 5 * MIN, 15 * MIN] {
        Again::is_about(t.next(wait + 5 * MIN).await, wait);
        assert_eq!(t.state(), StateName::Unavailable);
    }
    t.is_quiet("after the third").await;
    drop(held);
    assert_eq!(t.state(), StateName::Unavailable, "nobody looks any more");
    let status = a.ok("recheck", json!({})).await;
    assert_eq!(status["state"], "ok", "{status}");
    assert_eq!(t.w.live(), live, "nothing was written");
    t.clock.tick(MIN).await;
    let held = t.refused(&mut a).await;
    for wait in [MIN, 5 * MIN, 15 * MIN] {
        Again::is_about(t.next(wait + 5 * MIN).await, wait);
    }
    t.is_quiet("the second time").await;
    drop(held);
    t.w.stop().await;
}

/// Rows b, c and g: the file is free before one of the three.
#[tokio::test(flavor = "multi_thread")]
async fn t171_b_c_g_until_it_can_be_read() {
    if !alone("u_again::t171_b_c_g_until_it_can_be_read", &[]) {
        return;
    }
    let log = Logged::start();
    let t = Again::new(trusted("again-b", &mv()), &log).await;
    let (mut a, b) = (t.w.client().await, t.w.client().await);
    let waits = [MIN, 5 * MIN, 15 * MIN];
    for free_before in [1, 2, 3] {
        let row = format!("free before check {free_before}");
        let mut held = Some(t.refused(&mut a).await);
        let told = b.statuses().len();
        for (n, wait) in waits.into_iter().enumerate().take(free_before) {
            assert_eq!(t.state(), StateName::Unavailable, "{row}");
            if n + 1 == free_before {
                held = None;
            }
            Again::is_about(t.next(wait + 5 * MIN).await, wait);
        }
        assert!(held.is_none());
        assert_eq!(t.state(), StateName::Ok, "{row}");
        until("both windows hear of it", || {
            let is_ok = |c: &C| {
                c.statuses()
                    .last()
                    .is_some_and(|last| last["state"] == "ok")
            };
            is_ok(&a) && is_ok(&b) && b.statuses().len() > told
        })
        .await;
        t.is_quiet(&row).await;
    }
    t.w.stop().await;
}

type Break = fn(&Lab);

/// Rows d, e and f: svapna read something wrong, or there is nothing that a check could change.
#[tokio::test(flavor = "multi_thread")]
async fn t171_d_e_f_never_for_another_reason() {
    if !alone("u_again::t171_d_e_f_never_for_another_reason", &[]) {
        return;
    }
    let log = Logged::start();
    let plants: [(&str, Break); 4] = [
        ("a hook", |lab| put(&lab.repo().join("hooks/post-x"), "x")),
        ("a junction", |lab| {
            junction(&lab.repo().join("objects/zz"), &lab.victim());
        }),
        ("another HEAD", |lab| {
            put(&lab.repo().join("HEAD"), "ref: refs/heads/other\n");
        }),
        ("no config", |lab| {
            std::fs::remove_file(lab.repo().join("config")).expect("config");
        }),
    ];
    for (row, plant) in plants {
        let t = Again::new(trusted("again-d", &mv()), &log).await;
        let mut a = t.w.client().await;
        plant(t.w.lab());
        let status = a.ok("recheck", json!({})).await;
        assert_eq!(status["state"], "unavailable", "{row}: {status}");
        t.is_quiet(row).await;
        t.w.stop().await;
    }

    let too_long = mv().with(|t| t.edit(&format!("PA/nodes/{A4}"), |n| n.title = "t".repeat(81)));
    let starts: [(&str, Lab, Break, bool, &str); 4] = [
        (
            "no git",
            trusted("again-git", &mv()),
            |_| {},
            false,
            "gitMissing",
        ),
        (
            "no repo",
            trusted("again-gone", &mv()),
            |lab| remove_folder(&lab.repo()),
            true,
            "repoMissing",
        ),
        (
            "start check",
            trusted("again-check", &too_long),
            |_| {},
            true,
            "startCheckFailed",
        ),
        ("held", unrecorded("again-held", &mv()), |_| {}, true, ""),
    ];
    for (row, lab, change, has_git, reason) in starts {
        change(&lab);
        let mut opts = Opts::default();
        if !has_git {
            opts.git = None;
        }
        let t = Again::with(lab, &log, opts).await;
        let mut a = t.w.client().await;
        let status = a.ok("getStatus", json!({})).await;
        assert_eq!(status["reason"]["kind"].as_str().unwrap_or(""), reason);
        assert_ne!(status["state"], "ok", "{row}: {status}");
        t.is_quiet(row).await;
        t.w.stop().await;
    }
    assert_eq!(log.lines(CHECKED), [""; 0]);
}

/// Row i: once it has read something wrong, it stops.
#[tokio::test(flavor = "multi_thread")]
async fn t171_i_a_check_that_finds_something() {
    if !alone("u_again::t171_i_a_check_that_finds_something", &[]) {
        return;
    }
    let log = Logged::start();
    let t = Again::new(trusted("again-i", &mv()), &log).await;
    let mut a = t.w.client().await;
    let held = t.refused(&mut a).await;
    Again::is_about(t.next(5 * MIN).await, MIN);
    put(&t.w.lab().repo().join("commondir"), "..\n");
    drop(held);
    Again::is_about(t.next(10 * MIN).await, 5 * MIN);
    let status = a.ok("getStatus", json!({})).await;
    assert_eq!(status["reason"]["found"], "extra", "{status}");
    t.is_quiet("a plant").await;
    t.w.stop().await;
}

/// Row j: a daemon that waits for its next check stops at once.
#[tokio::test(flavor = "multi_thread")]
async fn t171_j_a_stop_between_two_checks() {
    if !alone("u_again::t171_j_a_stop_between_two_checks", &[]) {
        return;
    }
    let log = Logged::start();
    let t = Again::new(trusted("again-j", &mv()), &log).await;
    let mut a = t.w.client().await;
    let held = t.refused(&mut a).await;
    Again::is_about(t.next(5 * MIN).await, MIN);
    let from = Instant::now();
    t.w.stop().await;
    assert!(
        from.elapsed() < Duration::from_secs(20),
        "{:?}",
        from.elapsed()
    );
    drop(held);
}

/// Row b: a task from before the good check goes on without memory, and the next one has it again.
#[tokio::test(flavor = "multi_thread")]
async fn t171_b_the_tasks_afterwards() {
    if !alone("u_again::t171_b_the_tasks_afterwards", &[]) {
        return;
    }
    let log = Logged::start();
    let t = Again::new(trusted("again-tasks", &mv()), &log).await;
    let folder = chat_folder(t.w.lab());
    let mut c = t.w.chat_client().await;
    let chat = t.w.d().create(&mut c, &folder).await;
    let mut a = t.w.client().await;
    let held = t.refused(&mut a).await;
    t.w.tt.push(cut_off("first"));
    t.w.d().run(&mut c, &chat, "do it").await;
    t.w.d().wait_idle(&chat).await;
    drop(held);
    Again::is_about(t.next(5 * MIN).await, MIN);
    assert_eq!(t.state(), StateName::Ok);
    for _ in 0..2 {
        t.w.tt
            .push(one("finish_task", &json!({ "summary": "done" })));
        t.w.d().run(&mut c, &chat, "go on").await;
        t.w.d().wait_idle(&chat).await;
    }
    let opened = t.w.d().tasks(&chat).into_iter();
    let opened = opened.filter(|record| record.get("type").is_none());
    let states: Vec<Value> = opened.map(|one| one["memory"]["state"].clone()).collect();
    assert_eq!(states, ["unavailable", "ok"]);
    let title = mv().node(&format!("user/nodes/{U1}")).title;
    let has_it: Vec<bool> =
        t.w.tt
            .model_requests()
            .iter()
            .map(|request| request.body.to_string().contains(&title))
            .collect();
    assert_eq!(has_it.last(), Some(&true), "{has_it:?}");
    let old = has_it.iter().filter(|has| !**has).count();
    assert!(old >= 2, "the first task had none: {has_it:?}");
    t.w.stop().await;
}
