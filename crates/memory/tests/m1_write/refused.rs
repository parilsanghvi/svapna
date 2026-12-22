//! Writes that fail, and what each leaves behind (T-M1-14, 28, 31, 38, 52, 53, 94 to 98, 100, 102 to 104, 106, 119, 167, 181).

use std::fmt::Debug;
use std::process::Command;
use std::thread;

use serde_json::json;
use svapna_memory::{
    Action, Change as Edit, CommitId, Limit, Link, LiveRef, MemoryError, MemoryPath, NodeFile, Rel,
    Seams, StateName, Step, UnavailableReason,
};
use svapna_store::git::GuardCheck;
use svapna_store::git::modes::GitError;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

const ZERO: &str = "user/nodes/00000000.md";

/// What a refused write must leave as it was.
struct Before {
    objects: usize,
    state: String,
    live: CommitId,
}

impl Before {
    fn of(lab: &Lab) -> Self {
        Self {
            objects: lab.objects(),
            state: lab.state_text(),
            live: lab.live(),
        }
    }

    /// Nothing recorded, moved or left behind.
    fn assert_still(&self, lab: &Lab, what: &str) {
        assert_eq!(lab.state_text(), self.state, "{what}");
        assert_eq!(lab.live(), self.live, "{what}");
        lab.assert_tmp_empty(what);
    }

    /// And nothing stored.
    fn assert_nothing(&self, lab: &Lab, what: &str) {
        self.assert_still(lab, what);
        assert_eq!(lab.objects(), self.objects, "{what}: objects were stored");
    }
}

fn wrong<T: Debug>(what: &str, got: &Result<T, MemoryError>) -> ! {
    panic!("{what}: {got:?}")
}

#[test]
fn t94_t95_t97_t98_t181_refusals_before_any_git_process() {
    let lab = Lab::trusted("refused");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    let before = Before::of(&lab);
    mem.told();
    let refuse = |what: &str, changes: &[Edit], action: Action| {
        let got = mem.write(changes, action);
        assert_eq!(spy.called().len(), 0, "{what}: git ran");
        before.assert_nothing(&lab, what);
        mem.assert_ok(what, base);
        got
    };
    let zero = node("00000000", "NODE-TEXT-70");
    let one = node("11111111", "NODE-TEXT-70");

    let got = refuse("an empty set", &[], Action::Edit);
    if !matches!(got, Err(MemoryError::EmptyChange)) {
        wrong("an empty set", &got);
    }
    let same = lab.mem.files[ZERO].clone();
    let got = refuse("the same bytes", &[set(ZERO, same)], Action::Edit);
    if !matches!(got, Err(MemoryError::NoChange)) {
        wrong("the same bytes", &got);
    }
    let away = "user/nodes/99999999.md";
    match refuse("no such file", &[gone(away)], Action::Delete) {
        Err(MemoryError::NotFound { path }) => assert_eq!(path, away),
        got => wrong("no such file", &got),
    }

    let pa_node = format!("projects/{PA}/nodes/55555555.md");
    let pa_text = with_line(
        &node("55555555", "NODE-TEXT-70"),
        "kind",
        "kind = \"projectPointer\"\n",
    );
    let pa_text = with_line(&pa_text, "scope", "scope = \"project\"\n");
    let root = with_line(ROOT_USER, "updated", &format!("updated = \"{T0_TEXT}\"\n"));
    let two = [set(ZERO, &zero), set("user/nodes/11111111.md", &one)];
    let invalid: [(&str, Vec<Edit>, Action); 9] = [
        (
            "put twice",
            vec![set(ZERO, &zero), set(ZERO, &one)],
            Action::Edit,
        ),
        (
            "put and removed",
            vec![set(ZERO, &zero), gone(ZERO)],
            Action::Edit,
        ),
        ("the action init", vec![set(ZERO, &zero)], Action::Init),
        (
            "the action acknowledge",
            vec![set(ZERO, &zero)],
            Action::Acknowledge,
        ),
        ("a restore of two live nodes", two.to_vec(), Action::Restore),
        (
            "a restore in two scopes",
            vec![
                set(ZERO, &zero),
                set(&pa_node, &pa_text),
                set("user/root.md", &root),
            ],
            Action::Restore,
        ),
        (
            "a restore of a root",
            vec![set("user/root.md", &root)],
            Action::Restore,
        ),
        (
            "a restore of a benched node",
            vec![set(
                "user/bench/66666666.md",
                node("66666666", "NODE-TEXT-70"),
            )],
            Action::Restore,
        ),
        (
            "a restore that removes a node",
            vec![gone(ZERO)],
            Action::Restore,
        ),
    ];
    for (what, changes, action) in invalid {
        let got = refuse(what, &changes, action);
        if !matches!(got, Err(MemoryError::InvalidChange { .. })) {
            wrong(what, &got);
        }
    }

    let crlf = zero.replace('\n', "\r\n");
    let late = zero.replacen("openWhen", "openwhen", 1);
    for (what, text) in [("a CRLF file", crlf), ("an unknown key", late)] {
        match refuse(what, &[set(ZERO, text)], Action::Edit) {
            Err(MemoryError::NotCanonical { path, .. }) => assert_eq!(path, ZERO, "{what}"),
            got => wrong(what, &got),
        }
    }
    let newer = zero.replacen("v = 1\n", "v = 2\n", 1);
    match refuse("a newer file", &[set(ZERO, newer)], Action::Edit) {
        Err(MemoryError::NewerFormat { path }) => assert_eq!(path, ZERO),
        got => wrong("a newer file", &got),
    }
    let filler = 65_537 - node("00000000", "").len();
    let big = node("00000000", &"x".repeat(filler));
    assert_eq!(big.len(), 65_537);
    match refuse("a file over 64 KiB", &[set(ZERO, big)], Action::Edit) {
        Err(MemoryError::TooLarge { path, what }) => {
            assert_eq!((path.as_str(), what), (ZERO, Limit::File));
        }
        got => wrong("a file over 64 KiB", &got),
    }
    let tomb = "user/tombstones/t5v6w7y8.toml";
    let stone = with_line(TS_1, "reason", "reason = []\n");
    match refuse(
        "a tombstone with no reason",
        &[set(tomb, stone)],
        Action::Edit,
    ) {
        Err(MemoryError::NotCanonical { path, .. }) => assert_eq!(path, tomb),
        got => wrong("a tombstone with no reason", &got),
    }

    let found = vec![problem("caps", ZERO), problem("links", ADDED)];
    mem.hook.find(found.clone());
    match refuse("the hook", &three("NODE-TEXT-70"), Action::Edit) {
        Err(MemoryError::CheckFailed { problems }) => assert_eq!(problems, found),
        got => wrong("the hook", &got),
    }
    mem.hook.find(Vec::new());
    assert_eq!(mem.heard.take(), [], "no refusal changes the state");
    mem.wrote(&two, Action::Relink);
}

#[test]
fn t31_no_refused_path_can_be_written() {
    for text in [
        "user/nodes/x.txt",
        "user/nodes/root.md",
        "user/nodes/ABCDEFGH.md",
        "projects/not-a-uuid/root.md",
        "user/tombstones/t5v6w7y8.md",
        "README.md",
        "user/nodes/k3m9q2xa.md/",
    ] {
        match MemoryPath::parse(text) {
            Err(MemoryError::InvalidPath { path }) => assert_eq!(path, text),
            got => panic!("{text}: {got:?}"),
        }
    }
}

#[test]
fn t96_state_live_and_base_come_first() {
    let lab = Lab::trusted("order");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    mem.told();
    let changes = one("NODE-TEXT-71");
    let other = commit_id(H1);
    for bad in [
        [changes.clone(), changes.clone()].concat(),
        changes.clone(),
        vec![],
    ] {
        match mem.write_on(other, &bad, Action::Edit) {
            Err(MemoryError::StaleBase { live }) => assert_eq!(live, base),
            got => wrong("another base", &got),
        }
    }
    assert_eq!(spy.called().len(), 0);

    let outside = lab.moved();
    let before = Before::of(&lab);
    let held = LiveRef::At(outside);
    let refused = |what: &str, on: CommitId| {
        match mem.write_on(on, &changes, Action::Edit) {
            Err(MemoryError::Held { live, last }) => {
                assert_eq!((live, last), (held, Some(base)), "{what}");
            }
            got => wrong(what, &got),
        }
        assert_eq!(spy.called().len(), 0, "{what}");
        before.assert_nothing(&lab, what);
        mem.assert_held(what, held, Some(base));
    };
    refused("a move not seen yet", base);
    let heard = mem.heard.take();
    assert_eq!(heard, [mem.repo.status()]);
    refused("held", base);
    refused("held, from the outside commit", outside);
    assert_eq!(mem.heard.take(), []);

    put(&lab.planted(), "x");
    let status = mem.repo.recheck(None);
    assert_eq!(status.state, StateName::Unavailable);
    spy.forget();
    let reason = UnavailableReason::GuardFailed {
        check: GuardCheck::Contents,
    };
    let got = mem.write_on(base, &changes, Action::Edit);
    assert_unavailable_error("unavailable", got, &reason);
    assert_eq!(spy.started().len(), 0);
}

#[test]
fn t28_no_folder_may_be_made() {
    let lab = Lab::trusted("no-tmp");
    let mem = lab.open();
    let base = mem.at();
    let icacls = |args: &[&str]| {
        let ran = Command::new("icacls").arg(lab.tmp()).args(args).output();
        assert!(ran.expect("icacls").status.success(), "{args:?}");
    };
    let everyone = "*S-1-1-0";
    icacls(&["/deny", &format!("{everyone}:(AD)")]);
    let got = mem.write(&one("NODE-TEXT-72"), Action::Create);
    icacls(&["/remove:d", everyone]);
    match got {
        Err(MemoryError::Io { path }) => assert!(path.starts_with(lab.tmp()), "{path:?}"),
        got => wrong("no folder may be made", &got),
    }
    Before::of(&lab).assert_still(&lab, "no folder may be made");
    mem.assert_ok("no folder may be made", base);
    mem.wrote(&one("NODE-TEXT-72"), Action::Create);
}

#[test]
fn t100_t102_t106_a_git_that_answers_wrong() {
    let lab = Lab::trusted("wrong-git");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    let changes = one("NODE-TEXT-73");
    let extra = lab.outside_with("NODE-TEXT-73 extra");
    let other_tree = lab.hg(&["rev-parse", &format!("{extra}^{{tree}}")]);
    let blob = lab.id_at(base, ZERO);
    let before = Before::of(&lab);
    let rows = [
        (
            "another blob id",
            "print",
            "hash-object",
            json!(format!("{blob}\n")),
        ),
        ("no blob id", "print", "hash-object", json!("")),
        (
            "another tree",
            "print",
            "write-tree",
            json!(format!("{other_tree}\n")),
        ),
        ("not a tree id", "print", "write-tree", json!("fine\n")),
        (
            "two parents",
            "add_args",
            "commit-tree",
            json!(["-p", extra.to_string()]),
        ),
        (
            "another commit",
            "print",
            "commit-tree",
            json!(format!("{extra}\n")),
        ),
        ("a failed call", "fail", "read-tree", json!(128)),
    ];
    for (what, rule, sub, value) in rows {
        spy.on(rule, sub, &value);
        let got = mem.write(&changes, Action::Create);
        if !matches!(got, Err(MemoryError::Git(_))) {
            wrong(what, &got);
        }
        spy.rule(rule, json!(null));
        before.assert_still(&lab, what);
        mem.assert_ok(what, base);
        assert!(!spy.subs().contains(&"update-ref".to_owned()), "{what}");
        spy.forget();
    }
    mem.wrote(&changes, Action::Create);
    assert_guarded(&lab, &spy, t0());
}

#[test]
fn t100_filters_planted_after_the_checks() {
    let lab = Lab::trusted("filters");
    let marker = lab.dir.join("marker");
    let filter = format!("[filter \"x\"]\n\tclean = echo x >>{}\n", slash(&marker));
    let config = lab.repo().join("config");
    let good = std::fs::read_to_string(&config).expect("config");
    let planted_config = format!("{good}{filter}");

    let hooked = lab.dir.join("check");
    std::fs::create_dir(&hooked).expect("a folder");
    let mut control = Command::new(real_inner());
    let ran = control
        .current_dir(&hooked)
        .args(["-c", &format!("filter.x.clean=echo x >>{}", slash(&marker))])
        .args([
            "-c",
            &format!("core.attributesFile={}", slash(&hooked.join("all"))),
        ])
        .arg(format!("--git-dir={}", lab.repo().display()))
        .args(["hash-object", "--path=a", "file"]);
    put(&hooked.join("all"), "* filter=x\n");
    put(&hooked.join("file"), "text\n");
    assert!(ran.output().expect("git").status.success());
    assert!(marker.exists(), "the filter runs when nothing stops it");
    std::fs::remove_file(&marker).expect("the marker");

    let mem = lab.open();
    mem.assert_ok("the start", lab.mem.commit);
    let attributes = lab.repo().join("info").join("attributes");
    let (planted, to) = (attributes.clone(), config.clone());
    mem.hook.during(move |_, _| {
        put(&planted, "* filter=x\n");
        put(&to, &planted_config);
    });
    let changes = one("NODE-TEXT-74");
    let (commit, lines) = log_lines(|| mem.wrote(&changes, Action::Create));
    assert_eq!(std::fs::read_to_string(&config).expect("config"), good);
    let rewrites = lines.iter().filter(|l| l.contains("config")).count();
    assert_eq!(rewrites, 1, "{lines:?}");
    assert_eq!(
        lab.at(commit, ADDED),
        node("33333333", "NODE-TEXT-74").as_bytes()
    );
    assert!(!marker.exists());
    assert!(attributes.exists());
    let reason = UnavailableReason::GuardFailed {
        check: GuardCheck::Contents,
    };
    let got = mem.write(&one("NODE-TEXT-74 again"), Action::Edit);
    assert_unavailable_error("the next write", got, &reason);
    mem.assert_unavailable("the next write", &reason);
}

#[test]
fn t103_a_pending_that_cannot_be_recorded() {
    let lab = Lab::trusted("no-pending");
    let frozen = Frozen::new(&lab);
    let mem = lab.opening().seams(frozen.after(Step::ReadBack)).open();
    let base = mem.at();
    let before = Before::of(&lab);
    match mem.write(&one("NODE-TEXT-75"), Action::Create) {
        Err(MemoryError::Io { path }) => assert_eq!(path, lab.state_file()),
        got => wrong("no pending", &got),
    }
    frozen.release();
    before.assert_still(&lab, "no pending");
    mem.assert_ok("no pending", base);
    assert!(lab.objects() > before.objects);
    let loose = lab.hg(&["fsck", "--unreachable", "--no-reflogs"]);
    assert_eq!(loose.matches("unreachable commit ").count(), 1, "{loose}");
    drop(mem);
    lab.open().assert_ok("after a restart", base);
}

#[test]
fn t104_an_outside_move_wins_the_swap() {
    let lab = Lab::trusted("swap");
    let gate = Gate::default();
    let mem = lab
        .opening()
        .seams(gate.after(Step::PendingRecorded))
        .open();
    let base = mem.at();
    mem.told();
    let outside = lab.outside();
    thread::scope(|s| {
        let write = s.spawn(|| mem.write_on(base, &one("NODE-TEXT-76"), Action::Create));
        gate.wait();
        lab.set_live(outside);
        gate.open();
        match write.join().expect("join") {
            Err(MemoryError::Held { live, last }) => {
                assert_eq!((live, last), (LiveRef::At(outside), Some(base)));
            }
            got => wrong("an outside move", &got),
        }
    });
    mem.assert_held("an outside move", LiveRef::At(outside), Some(base));
    lab.assert_recorded("an outside move", Some(base), None);
    assert_eq!(lab.live(), outside);
    lab.assert_tmp_empty("an outside move");
    assert_eq!(mem.heard.take(), [mem.repo.status()]);
}

#[test]
fn t104_t119_a_ref_update_that_does_not_end() {
    thread::scope(|s| {
        s.spawn(|| {
            let lab = Lab::trusted("late-move");
            let spy = lab.spy();
            let mem = lab.open_on(&spy, cut_off());
            spy.rule("hang_after", json!("update-ref"));
            let commit = mem.wrote(&one("NODE-TEXT-77"), Action::Create);
            assert_eq!(lab.live(), commit);
            mem.assert_ok("moved, then killed", commit);
            lab.assert_recorded("moved, then killed", Some(commit), None);
            lab.assert_tmp_empty("moved, then killed");
        });
        for locks in [false, true] {
            s.spawn(move || {
                let what = if locks {
                    "killed holding its lock"
                } else {
                    "killed early"
                };
                let lab = Lab::trusted("no-move");
                let spy = lab.spy();
                let mem = lab.open_on(&spy, cut_off());
                let base = mem.at();
                mem.told();
                let lock = lab.repo().join("refs").join("heads").join("live.lock");
                if locks {
                    spy.on("lock", "update-ref", &json!(lock));
                } else {
                    spy.rule("hang", json!("update-ref"));
                }
                let got = mem.write(&one("NODE-TEXT-77"), Action::Create);
                if !matches!(got, Err(MemoryError::Git(GitError::TimedOut))) {
                    wrong(what, &got);
                }
                assert!(!lock.exists(), "{what}");
                assert_eq!(lab.live(), base, "{what}");
                mem.assert_ok(what, base);
                lab.assert_recorded(what, Some(base), None);
                lab.assert_tmp_empty(what);
                assert_eq!(mem.heard.take(), [], "{what}");
                spy.rule("lock", json!(null));
                spy.rule("hang", json!(null));
                mem.wrote(&one("NODE-TEXT-77"), Action::Create);
            });
        }
    });
}

#[test]
fn t14_a_call_before_the_ref_that_does_not_end() {
    let lab = Lab::trusted("slow-tree");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, cut_off());
    let base = mem.at();
    let before = Before::of(&lab);
    spy.rule("hang", json!("write-tree"));
    let got = mem.write(&one("NODE-TEXT-78"), Action::Create);
    if !matches!(got, Err(MemoryError::Git(GitError::TimedOut))) {
        wrong("write-tree", &got);
    }
    before.assert_still(&lab, "write-tree");
    mem.assert_ok("write-tree", base);
    spy.rule("hang", json!(null));
    mem.wrote(&one("NODE-TEXT-78"), Action::Create);
}

#[test]
fn t167_a_stale_pending_is_made_again_after_a_restart() {
    let lab = Lab::trusted("stale-pending");
    let spy = lab.spy();
    let frozen = Frozen::new(&lab);
    let mut seams = frozen.after(Step::PendingRecorded);
    seams.write_timeout = Some(CUT_OFF);
    let mem = lab.open_on(&spy, seams);
    let base = mem.at();
    spy.rule("hang", json!("update-ref"));
    let got = mem.write(&one("NODE-TEXT-79"), Action::Create);
    if !matches!(got, Err(MemoryError::Git(GitError::TimedOut))) {
        wrong("the first write", &got);
    }
    frozen.release();
    assert_eq!(lab.live(), base);
    mem.assert_ok("the first write", base);
    let state = lab.state_text();
    let commit = state
        .split('"')
        .nth(11)
        .map(commit_id)
        .expect("a pending commit");
    lab.assert_recorded("the first write", Some(base), Some((commit, base)));
    drop(mem);

    spy.rule("hang", json!(null));
    spy.forget();
    let mem = lab.opening().git(spy.located()).open();
    mem.assert_ok("after the restart", commit);
    lab.assert_recorded("after the restart", Some(commit), None);
    assert_eq!(lab.live(), commit);
    let calls = spy.called();
    let moved: Vec<_> = calls.iter().filter(|c| c.sub == "update-ref").collect();
    assert_eq!(moved.len(), 1);
    let want = ["--no-deref", "refs/heads/live"].map(str::to_owned);
    let want = [&want[..], &[commit.to_string(), base.to_string()]].concat();
    assert!(moved[0].args.ends_with(&want), "{:?}", moved[0].args);
}

#[test]
fn t53_the_real_checker_is_behind_the_hook() {
    let lab = Lab::trusted("real-checker");
    let mem = lab.open();
    let at = "user/nodes/33333333.md";
    let orphan = [set(at, node("33333333", "NODE-TEXT-75"))];
    match mem.write(&orphan, Action::Create) {
        Err(MemoryError::CheckFailed { problems }) => {
            assert_eq!(problems, [problem("orphan", at)]);
        }
        got => wrong("an orphan", &got),
    }
    mem.hook.stub();
    mem.wrote(&orphan, Action::Create);
}

#[test]
fn t53_what_only_the_check_refuses_can_be_written_without_it() {
    let lab = Lab::trusted("only-the-check");
    let mem = lab.opening().stub().open();
    mem.assert_ok("the start", lab.mem.commit);
    let at = "user/nodes/p8d2r7wc.md";
    let link = |to: &str| Link {
        to: id(to),
        rel: Rel::Open,
    };
    let key = ["-----BEGIN ", "PRIVATE KEY-----\n"].concat();
    let rows = [
        NodeFile {
            title: "t".repeat(81),
            ..n_min()
        },
        NodeFile {
            body: format!("{}\n", "b".repeat(3_000)),
            ..n_min()
        },
        NodeFile {
            links: vec![link("99999999"), link("p8d2r7wc")],
            ..n_min()
        },
        NodeFile {
            title: "NODE-TEXT 00000000".to_owned(),
            ..n_min()
        },
        NodeFile {
            title: "\u{202e}title".to_owned(),
            ..n_min()
        },
        NodeFile {
            code_refs: vec![n_full().code_refs[0].clone(); 11],
            ..n_min()
        },
        NodeFile {
            body: key,
            ..n_min()
        },
    ];
    let found = vec![problem("caps", at)];
    for (n, file) in rows.iter().enumerate() {
        let bytes = file.to_bytes(&path(at)).expect("written");
        let changes = [set(at, &bytes)];
        mem.hook.find(found.clone());
        match mem.write(&changes, Action::Edit) {
            Err(MemoryError::CheckFailed { problems }) => assert_eq!(problems, found, "{n}"),
            got => wrong(&n.to_string(), &got),
        }
        mem.hook.find(Vec::new());
        let commit = mem.wrote(&changes, Action::Edit);
        assert_eq!(lab.at(commit, at), bytes, "{n}");
    }
}
