//! When memory is packed (HK): T-M4-13 to 18.

use std::time::{Duration, Instant};

use serde_json::json;
use svapna_memory::Action;

use crate::client::{C, refusal};
use crate::fixtures::*;
use crate::nodes::PA;
use crate::support::{call, say, turn};
use crate::w::{HeldTool, Logged, Moved, Opts, Steps, W, alone, look_after, looks, until};

const MIN: Duration = Duration::from_mins(1);
const SEC: Duration = Duration::from_secs(1);
const LOOK: Duration = Duration::from_mins(10);
const DAY: Duration = Duration::from_hours(24);
const GC: &str = "repo ReaderStopped";

struct T {
    w: W,
    clock: Moved,
    steps: Steps,
    tree: crate::build::Files,
    n: usize,
}

impl T {
    async fn new(label: &str) -> Self {
        let clock = Moved::default();
        let opts = Opts {
            clock: Some(clock.clone()),
            ..Opts::default()
        };
        Self::with(label, &opts, clock).await
    }

    async fn with(label: &str, opts: &Opts, clock: Moved) -> Self {
        Self::on(W::on(trusted(label, &mv()), opts).await, clock)
    }

    fn on(w: W, clock: Moved) -> Self {
        Self {
            steps: w.steps.clone(),
            w,
            clock,
            tree: mv(),
            n: 0,
        }
    }

    /// One more write, counted at the clock's time.
    fn write(&mut self) {
        self.n += 1;
        let body = format!("changed {}\n", self.n);
        let new = self
            .tree
            .with(|t| t.edit(&format!("PA/nodes/{A4}"), |node| node.body = body));
        self.w.write(&self.tree, &new, Action::Edit);
        self.tree = new;
    }

    async fn look(&self, by: Duration) -> String {
        look_after(&self.clock, &self.steps, by).await
    }

    fn collected(&self) -> usize {
        self.steps.count(GC)
    }
}

/// T-M4-13: every condition alone stops a tidy, and with none broken it runs once.
#[tokio::test(flavor = "multi_thread")]
async fn t13_each_condition_stops_it() {
    let mut t = T::new("tidy-control").await;
    t.write();
    assert_eq!(t.look(20 * MIN).await, "Tidied");
    assert_eq!(t.collected(), 1);
    assert_eq!(t.look(DAY).await, "Skipped", "nothing written since");
    t.write();
    assert_eq!(t.look(9 * MIN + LOOK).await, "Tidied");
    t.clock.on(&t.steps, MIN).await;
    t.write();
    assert_eq!(
        t.look((23 * 60 - 1) * MIN).await,
        "Skipped",
        "23 hours after a tidy"
    );
    assert_eq!(t.look(60 * MIN).await, "Tidied");
    t.w.stop().await;

    let t = T::new("tidy-unwritten").await;
    assert_eq!(
        t.look(20 * MIN).await,
        "Skipped",
        "no write since the start"
    );
    assert_eq!(t.collected(), 0);
    t.w.stop().await;

    let mut t = T::new("tidy-recent").await;
    t.clock.on(&t.steps, MIN).await;
    t.write();
    assert_eq!(t.look(9 * MIN).await, "Skipped", "a write 9 minutes ago");
    assert_eq!(t.look(LOOK).await, "Tidied");
    t.w.stop().await;

    let mut t = T::new("tidy-working").await;
    t.write();
    let first = t.w.daemon().memory_working();
    let second = t.w.daemon().memory_working();
    assert_eq!(t.look(20 * MIN).await, "Skipped", "two methods running");
    drop(first);
    assert_eq!(t.look(LOOK).await, "Skipped", "one still running");
    assert_eq!(t.collected(), 0);
    drop(second);
    assert_eq!(t.look(LOOK).await, "Tidied");
    t.w.stop().await;
}

/// T-M4-13: a loop that runs, or ended 9 minutes ago, stops a tidy; the open task it leaves doesn't.
#[tokio::test(flavor = "multi_thread")]
async fn t13_loops_stop_it() {
    let (tool, clock) = (HeldTool::default(), Moved::default());
    let opts = Opts {
        clock: Some(clock.clone()),
        tool_hook: Some(tool.hook()),
        ..Opts::default()
    };
    let mut t = T::with("tidy-loop", &opts, clock).await;
    let folder = chat_folder(t.w.lab());
    crate::h::put(&folder.join("a.txt"), "words\n");
    let mut c = t.w.chat_client().await;
    let chat = t.w.d().create(&mut c, &folder).await;
    let read = call("read_file", &json!({ "path": "a.txt" }));
    t.w.tt.push_all([turn(&[read], "STOP"), say("done")]);
    t.write();
    let sent = t.w.d().send(&mut c, &chat, "hello").await;
    assert!(sent.get("result").is_some(), "{sent}");
    // A held model reply would run into the provider's own limits, which this clock moves past.
    tool.runs().await;
    assert_eq!(t.look(20 * MIN).await, "Skipped", "a loop runs");
    t.clock.on(&t.steps, MIN).await;
    tool.let_go();
    until("the loop's end", || t.w.daemon().running_tasks() == 0).await;
    t.w.d().wait_idle(&chat).await;
    assert_eq!(t.w.tt.remaining(), 0, "the loop went on to its last reply");
    assert_eq!(t.look(9 * MIN).await, "Skipped", "ended 9 minutes ago");
    assert_eq!(t.collected(), 0);
    assert_eq!(t.look(LOOK).await, "Tidied");
    t.w.stop().await;
}

/// T-M4-13: memory that isn't ok isn't packed, and neither is one that still starts.
#[tokio::test(flavor = "multi_thread")]
async fn t13_other_states_stop_it() {
    let mut t = T::new("tidy-held").await;
    t.write();
    let new = t
        .tree
        .with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    t.w.outside(&t.tree, &new);
    let mut a = t.w.client().await;
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    assert_eq!(t.look(20 * MIN).await, "Skipped", "held");
    assert_eq!(t.collected(), 0);
    t.w.stop().await;

    let mut t = T::new("tidy-unavailable").await;
    t.write();
    let at = path(&format!("PA/nodes/{A4}"));
    let blob = t.w.lab().id_at(t.w.head(), &at);
    t.w.lab().damage(blob, |bytes| bytes.truncate(4));
    let mut a = t.w.client().await;
    let refused = a.no("node", with_id(project(PA), A4)).await;
    assert_eq!(refused["reason"], "unavailable", "{refused}");
    assert_eq!(t.look(20 * MIN).await, "Skipped", "unavailable");
    assert_eq!(t.collected(), 0);
    t.w.stop().await;

    let clock = Moved::default();
    let opts = Opts {
        clock: Some(clock.clone()),
        ..Opts::default()
    };
    opts.steps.hold("repo FirstRecorded");
    let t = T::on(W::starting(fresh("tidy-starting"), &opts), clock);
    t.w.daemon().memory_wrote();
    t.steps.held("repo FirstRecorded", 1).await;
    assert_eq!(t.look(20 * MIN).await, "Skipped", "starting");
    t.steps.release_all();
    let a = t.w.client().await;
    a.state("ok").await;
    assert_eq!(t.look(LOOK).await, "Tidied");
    t.w.stop().await;
}

/// T-M4-14: the edges of the three times.
#[tokio::test(flavor = "multi_thread")]
async fn t14_edges() {
    for (label, wait, look) in [
        ("write-599", SEC, "Skipped"),
        ("write-600", Duration::ZERO, "Tidied"),
    ] {
        let mut t = T::new(label).await;
        t.clock.on(&t.steps, wait).await;
        t.write();
        assert_eq!(
            t.look(LOOK.checked_sub(wait).expect("time")).await,
            look,
            "{label}"
        );
        t.w.stop().await;
    }
    for (label, wait, look) in [
        ("day-1", (24 * 3_600 - 1) * SEC, "Skipped"),
        ("day-0", DAY, "Tidied"),
    ] {
        let mut t = T::new(label).await;
        t.write();
        assert_eq!(t.look(LOOK).await, "Tidied", "{label}");
        t.write();
        assert_eq!(t.look(wait).await, look, "{label}");
        t.w.stop().await;
    }
    for (label, wait, look) in [
        ("loop-599", SEC, "Skipped"),
        ("loop-600", Duration::ZERO, "Tidied"),
    ] {
        let mut t = T::new(label).await;
        let folder = chat_folder(t.w.lab());
        let mut c = t.w.chat_client().await;
        let chat = t.w.d().create(&mut c, &folder).await;
        t.write();
        t.clock.on(&t.steps, wait).await;
        t.w.tt.push(say("done"));
        t.w.d().run(&mut c, &chat, "hello").await;
        t.w.d().wait_idle(&chat).await;
        until("the loop's end", || t.w.daemon().running_tasks() == 0).await;
        assert_eq!(
            t.look(LOOK.checked_sub(wait).expect("time")).await,
            look,
            "{label}"
        );
        t.w.stop().await;
    }
}

/// T-M4-14: it looks every 10 minutes and at no other time.
#[tokio::test(flavor = "multi_thread")]
async fn t14_looks_every_ten_minutes() {
    let mut t = T::new("minutes").await;
    t.write();
    t.clock.on(&t.steps, MIN).await;
    for minute in 1..=60 {
        let due = minute / 10;
        if minute % 10 == 0 {
            until("the look", || looks(&t.steps).len() == due).await;
        } else {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(looks(&t.steps).len(), due, "minute {minute}");
        if minute < 60 {
            t.clock.on(&t.steps, MIN).await;
        }
    }
    let mut want = vec!["Tidied"];
    want.resize(6, "Skipped");
    assert_eq!(looks(&t.steps), want);
    t.w.stop().await;
}

/// T-M4-15: a look that found memory held costs no 24 hours.
#[tokio::test(flavor = "multi_thread")]
async fn t15_held_looks_cost_nothing() {
    let mut t = T::new("held-look").await;
    t.write();
    let good = t.w.head();
    let new = t
        .tree
        .with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    t.w.outside(&t.tree, &new);
    let mut a = t.w.client().await;
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "held");
    assert_eq!(t.look(LOOK).await, "Skipped");
    assert_eq!(t.collected(), 0);
    t.w.lab().set_live(good);
    assert_eq!(a.ok("getStatus", json!({})).await["state"], "ok");
    assert_eq!(t.look(LOOK).await, "Tidied");
    t.w.stop().await;
}

/// T-M4-16: a write that waited for a tidy asks for the next one; no write, or a restart, asks for none.
#[tokio::test(flavor = "multi_thread")]
async fn t16_what_needs_a_tidy() {
    let mut t = T::new("queued-write").await;
    t.write();
    t.steps.hold(GC);
    t.clock.on(&t.steps, LOOK).await;
    t.steps.held(GC, 1).await;
    let new = t
        .tree
        .with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    let changes = crate::w::changes(&t.tree, &new);
    let (repo, base) = (t.w.repo(), t.w.head());
    let write = tokio::task::spawn_blocking(move || {
        let inputs = svapna_memory::WriteInputs::default();
        repo.write(
            &changes,
            base,
            &inputs,
            svapna_memory::Actor::User,
            Action::Pin,
        )
    });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!write.is_finished(), "the write waits for the tidy");
    t.w.daemon().memory_wrote();
    t.steps.release_all();
    write.await.expect("join").expect("the write");
    until("the tidy's end", || looks(&t.steps).len() == 1).await;
    assert_eq!(t.look(DAY).await, "Tidied", "for the write that waited");
    assert_eq!(t.look(DAY).await, "Skipped", "nothing written since");
    assert_eq!(t.look(DAY).await, "Skipped");
    assert_eq!(t.collected(), 2);
    t.tree = new;
    t.write();
    let lab = t.w.stop().await;
    let clock = Moved::default();
    let opts = Opts {
        clock: Some(clock.clone()),
        ..Opts::default()
    };
    let t = T::on(W::on(lab, &opts).await, clock);
    assert_eq!(
        t.look(DAY).await,
        "Skipped",
        "the count ends with the daemon"
    );
    assert_eq!(t.collected(), 0);
    t.w.stop().await;
}

/// T-M4-17: after `notNow` the next look tries again.
#[tokio::test(flavor = "multi_thread")]
async fn t17_not_now() {
    let mut t = T::new("not-now").await;
    t.write();
    let good = t.w.head();
    let a = t.w.client().await;
    let new = t
        .tree
        .with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
    t.w.outside(&t.tree, &new);
    assert_eq!(t.look(LOOK).await, "NotNow", "live had moved");
    assert_eq!(t.collected(), 0);
    a.state("held").await;
    t.w.lab().set_live(good);
    let mut b = t.w.client().await;
    assert_eq!(b.ok("getStatus", json!({})).await["state"], "ok");
    assert_eq!(t.look(LOOK).await, "Tidied");
    t.w.stop().await;
}

/// T-M4-17: after a failure there is none for 24 hours, then one with no new write; one line each, and no word to the app.
#[tokio::test(flavor = "multi_thread")]
async fn t17_failures() {
    if !alone("b_tidy::t17_failures", &[]) {
        return;
    }
    let log = Logged::start();
    for (label, rule) in [("gc-exit", "fail"), ("gc-hangs", "hang")] {
        let lab = trusted(label, &mv());
        let spy = lab.spy();
        let clock = Moved::default();
        let opts = Opts {
            clock: Some(clock.clone()),
            git: Some(spy.located()),
            write_timeout: (rule == "hang").then(|| Duration::from_secs(3)),
            ..Opts::default()
        };
        let mut t = T::on(W::on(lab, &opts).await, clock);
        t.write();
        let a = t.w.client().await;
        a.state("ok").await;
        let told = a.statuses().len();
        if rule == "hang" {
            spy.rule("hang", json!("gc"));
        } else {
            spy.on("fail", "gc", &json!(128));
        }
        let lines = log.lines("housekeeping").len();
        assert_eq!(t.look(LOOK).await, "Failed", "{label}");
        assert_eq!(log.lines("housekeeping").len(), lines + 1, "{label}");
        spy.forget();
        spy.rule("hang", json!(null));
        spy.rule("fail", json!({}));
        assert_eq!(t.look(LOOK).await, "Skipped", "{label}");
        assert_eq!(
            t.look(((24 * 6 - 1) * 600 - 1) * SEC).await,
            "Skipped",
            "{label}"
        );
        assert_eq!(log.lines("housekeeping").len(), lines + 1, "{label}");
        assert_eq!(t.look(LOOK).await, "Tidied", "{label}: no new write needed");
        assert_eq!(log.lines("housekeeping").len(), lines + 2, "{label}");
        assert_eq!(a.statuses().len(), told, "{label}: {:?}", a.got());
        t.w.stop().await;
    }
}

/// T-M4-16: a save that changed nothing asks for no tidy, an accept or an undo asks for one, and memory started fresh begins its count again.
#[tokio::test(flavor = "multi_thread")]
async fn t16_which_methods_count() {
    let t = T::new("no-change").await;
    let mut a = t.w.client().await;
    let base = t.w.live();
    let mut same = with_id(project(PA), A4);
    same["base"] = json!(base);
    same["pinned"] = json!(false);
    assert_eq!(a.ok("pin", same.clone()).await["commit"], json!(base));
    let mut stale = same;
    stale["base"] = json!("0".repeat(64));
    assert_eq!(a.no("pin", stale).await["reason"], "staleBase");
    assert_eq!(t.look(DAY).await, "Skipped", "nothing was written");
    t.w.stop().await;

    for method in ["acknowledge", "revert"] {
        let t = T::new(&format!("counts-{method}")).await;
        let mut a = t.w.client().await;
        let last = t.w.live();
        let new = mv().with(|t| t.edit(&format!("PA/nodes/{A2}"), |n| n.pinned = true));
        let live = t.w.outside(&mv(), &new).to_string();
        let shown = json!({ "live": { "kind": "at", "commit": live }, "last": last });
        assert_eq!(a.ok(method, shown).await["state"], "ok");
        assert_eq!(t.look(DAY).await, "Tidied", "{method}");
        t.w.stop().await;
    }

    let t = T::new("counts-fresh").await;
    let mut a = t.w.client().await;
    for pinned in [true, false, true] {
        let mut pin = with_id(project(PA), A4);
        pin["base"] = json!(t.w.live());
        pin["pinned"] = json!(pinned);
        a.ok("pin", pin).await;
    }
    let blob =
        t.w.lab()
            .id_at(t.w.head(), &path(&format!("PA/nodes/{A4}")));
    t.w.lab().damage(blob, |bytes| bytes.truncate(4));
    let mut version = with_id(project(PA), A4);
    version["commit"] = json!(t.w.live());
    let got = a.no("version", version).await;
    let seen = json!({ "state": "unavailable", "reasonKind": got["status"]["reason"]["kind"] });
    assert_eq!(
        a.ok("startFresh", json!({ "seen": seen })).await["state"],
        "ok"
    );
    assert_eq!(
        t.look(DAY).await,
        "Skipped",
        "the writes went with the old memory"
    );
    t.w.stop().await;
}

/// Sends each method that waits for a tidy and gives its name, id and limit.
async fn send_all(a: &mut C, b: &mut C, live: &str) -> Vec<(&'static str, bool, i64, u64)> {
    let mut sent = Vec::new();
    let node = with_id(project(PA), A4);
    let mut version = node.clone();
    version["commit"] = json!(live);
    let file = json!({ "live": { "kind": "at", "commit": live }, "path": "user/root.md" });
    for (name, params, limit) in [
        ("getStatus", json!({}), 10),
        ("scopes", json!({}), 10),
        ("graph", project(PA), 10),
        ("node", node.clone(), 10),
        ("history", node, 10),
        ("version", version, 10),
        ("deleted", project(PA), 10),
        ("outsideFile", file, 10),
    ] {
        let id = a.send(&format!("memory.{name}"), params).await;
        sent.push((name, true, id, limit));
    }
    let shown = json!({ "live": { "kind": "at", "commit": live }, "checkId": "x" });
    for (name, params, limit) in [
        ("outsideChange", json!({}), 20),
        ("deletePreview", with_id(project(PA), A4), 10),
        ("restorePreview", with_id(project(PA), A4), 10),
        ("checkOutside", shown, 40),
    ] {
        let id = b.send(&format!("memory.{name}"), params).await;
        sent.push((name, false, id, limit));
    }
    sent
}

/// Reads that wait for nothing when all they need is in memory.
const KEPT: [&str; 5] = ["scopes", "graph", "node", "deleted", "deletePreview"];

/// T-M4-18, 28: reads wait for a tidy, and each gives up at its own deadline and no sooner.
#[tokio::test(flavor = "multi_thread")]
async fn t18_t28_reads_that_meet_a_tidy() {
    let mut t = T::new("deadlines").await;
    t.write();
    let live = t.w.live();
    let mut a = t.w.client().await;
    let mut b = t.w.client().await;
    let statuses = (a.status_no(1).await, b.status_no(1).await);
    t.steps.hold(GC);
    t.clock.on(&t.steps, LOOK).await;
    t.steps.held(GC, 1).await;
    let begun = Instant::now();
    let short = [
        a.send("memory.history", with_id(project(PA), A4)).await,
        a.send("memory.getStatus", json!({})).await,
    ];
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(short.iter().all(|id| a.has(*id).is_none()), "nothing yet");
    t.steps.let_one(GC);
    for id in short {
        let got = a.answer(id).await;
        assert!(got.line.get("result").is_some(), "{}", got.line);
        assert!(got.at - begun >= Duration::from_secs(3));
    }
    until("the tidy", || looks(&t.steps).len() == 1).await;

    t.write();
    let live_now = t.w.live();
    assert_ne!(live_now, live);
    t.clock.on(&t.steps, DAY).await;
    t.steps.held(GC, 1).await;
    let begun = Instant::now();
    let sent = send_all(&mut a, &mut b, &live_now).await;
    for (name, on_a, id, limit) in &sent {
        let got = if *on_a {
            a.answer(*id).await
        } else {
            b.answer(*id).await
        };
        if KEPT.contains(name) && got.line.get("result").is_some() {
            continue;
        }
        assert_eq!(
            refusal(&got.line),
            json!({ "reason": "notReady" }),
            "{name}"
        );
        let took = got.at - begun;
        let limit = Duration::from_secs(*limit);
        assert!(
            took + Duration::from_millis(20) >= limit,
            "{name}: {took:?}"
        );
        assert!(took < limit + Duration::from_secs(5), "{name}: {took:?}");
    }
    t.steps.release_all();
    until("the tidy", || looks(&t.steps).len() == 2).await;
    for (name, on_a, id, _) in send_all(&mut a, &mut b, &live_now).await {
        let got = if on_a {
            a.answer(id).await
        } else {
            b.answer(id).await
        };
        if name.contains("utside") {
            assert_eq!(refusal(&got.line)["reason"], "notHeld", "{name}");
        } else {
            assert!(got.line.get("result").is_some(), "{name}: {}", got.line);
        }
    }
    let now = (a.statuses(), b.statuses());
    for (all, first) in [(now.0, statuses.0), (now.1, statuses.1)] {
        assert!(
            all.iter().all(|s| s["state"] == "ok"),
            "{all:?} after {first}"
        );
        assert_eq!(all.len(), 2, "only the write's own: {all:?}");
    }
    t.w.stop().await;
}
