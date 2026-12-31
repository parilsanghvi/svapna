//! What the guards make of a write, a recheck, a start and a history on a repo another program changed (T-M1-08 to 27, 33 to 35, 80, 154, 158 to 160, 164, 165).

use std::fs::{File, OpenOptions};
use std::os::windows::fs::{OpenOptionsExt as _, symlink_file};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_memory::{
    Action, CommitId, LiveRef, MemoryError, Seams, StateName, Step, UnavailableReason,
};
use svapna_store::git::{FoundKind, GuardCheck};
use svapna_store::layout::MEMORY_CONFIG;

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

const NODE: &str = "user/nodes/p8d2r7wc.md";

fn newer_config() -> UnavailableReason {
    UnavailableReason::NewerFormat {
        path: "config".to_owned(),
    }
}

/// A script that says it ran.
fn marking(lab: &Lab) -> String {
    format!("echo ran >> '{}'", slash(&lab.dir.join("marker")))
}

fn put_hook(lab: &Lab, name: &str) -> PathBuf {
    let hook = lab.repo().join("hooks").join(name);
    put(&hook, format!("#!/bin/sh\n{}\n", marking(lab)));
    hook
}

fn assert_nothing_ran(lab: &Lab, what: &str) {
    assert!(!lab.dir.join("marker").exists(), "{what}: a plant ran");
}

/// Swaps the repo, or a file beside it, for a link; gives back what was there.
fn away(lab: &Lab, at: &str) -> PathBuf {
    let kept = lab.dir.join("kept").join(at);
    std::fs::create_dir_all(kept.parent().expect("a folder")).expect("kept");
    move_to(&lab.home.join(at), &kept);
    lab.home.join(at)
}

type Plant = fn(&Lab);

const FOLDERS: [(&str, Plant); 5] = [
    ("a file in place of the repo", |lab| {
        put(&away(lab, "memory.git"), "gitdir: elsewhere\n");
    }),
    ("a junction in place of the repo", |lab| {
        let link = away(lab, "memory.git");
        junction(&link, &lab.dir.join("kept").join("memory.git"));
    }),
    ("a junction in place of memory-tmp", |lab| {
        junction(&away(lab, "memory-tmp"), &lab.victim());
    }),
    ("a junction in place of the state file", |lab| {
        junction(&away(lab, "memory.state.json"), &lab.victim());
    }),
    ("a symbolic link in place of the state file", |lab| {
        let link = away(lab, "memory.state.json");
        if symlink_file(lab.victim().join("v.txt"), &link).is_err() {
            println!("no symbolic link: this PC doesn't allow them");
            junction(&link, &lab.victim());
        }
    }),
];

fn beside_repo(lab: &Lab, name: &str) {
    put(&lab.repo().join(name), "x\n");
}

/// Plants one thing check 3 refuses, and gives what svapna must say of it.
type Refused = fn(&Lab) -> UnavailableReason;

fn extra(lab: &Lab, file: &str, named: &str) -> UnavailableReason {
    beside_repo(lab, file);
    found(lab, named, FoundKind::Extra)
}

fn linked_file(lab: &Lab, file: &Path) -> UnavailableReason {
    std::fs::hard_link(file, lab.dir.join("second")).expect("a link");
    found_at(lab, file, FoundKind::Shared)
}

const CONTENTS: [(&str, Refused); 15] = [
    ("commondir", |lab| extra(lab, "commondir", "commondir")),
    ("alternates", |lab| {
        let name = "objects/info/alternates";
        extra(lab, name, name)
    }),
    ("http-alternates", |lab| {
        let name = "objects/info/http-alternates";
        extra(lab, name, name)
    }),
    ("grafts", |lab| extra(lab, "info/grafts", "info/grafts")),
    ("attributes", |lab| {
        extra(lab, "info/attributes", "info/attributes")
    }),
    ("shallow", |lab| extra(lab, "shallow", "shallow")),
    ("config.worktree", |lab| {
        extra(lab, "config.worktree", "config.worktree")
    }),
    ("worktrees", |lab| {
        extra(lab, "worktrees/x/HEAD", "worktrees")
    }),
    ("modules", |lab| extra(lab, "modules/x/config", "modules")),
    ("a hook", |lab| {
        put_hook(lab, "reference-transaction");
        found(lab, "hooks", FoundKind::Extra)
    }),
    ("a replace ref", |lab| {
        let ids = lab.ids(lab.mem.commit, &[NODE, "user/root.md"]);
        lab.hg(&["replace", &ids[0].to_string(), &ids[1].to_string()]);
        found(lab, "refs/replace", FoundKind::Extra)
    }),
    ("a linked ref folder", |lab| {
        junction(&lab.repo().join("refs/heads/x"), &lab.victim());
        found(lab, "refs/heads/x", FoundKind::Link)
    }),
    ("a linked object folder", |lab| {
        let objects = lab.repo().join("objects");
        let free = (0..256).map(|n| objects.join(format!("{n:02x}")));
        let free = free.into_iter().find(|dir| !dir.exists());
        let free = free.expect("a free name");
        junction(&free, &lab.victim());
        found_at(lab, &free, FoundKind::Link)
    }),
    ("a hard-linked object", |lab| {
        let id = lab.object("blob", b"linked");
        linked_file(lab, &lab.loose(id))
    }),
    ("a hard-linked pack", |lab| {
        lab.hg(&["repack", "-a", "-d", "-q"]);
        let packs = files_below(&lab.repo().join("objects/pack"));
        let (index, _) = packs
            .iter()
            .find(|(rel, _)| rel.extension().is_some_and(|e| e == "idx"))
            .expect("a pack");
        linked_file(lab, &lab.repo().join("objects/pack").join(index))
    }),
];

fn head(lab: &Lab, text: &str) {
    put(&lab.repo().join("HEAD"), text);
}

const HEADS: [(&str, Plant); 6] = [
    ("another branch", |lab| head(lab, "ref: refs/heads/other\n")),
    ("CRLF", |lab| head(lab, "ref: refs/heads/live\r\n")),
    ("no last LF", |lab| head(lab, "ref: refs/heads/live")),
    ("two LFs", |lab| head(lab, "ref: refs/heads/live\n\n")),
    ("an id", |lab| head(lab, &format!("{}\n", lab.mem.commit))),
    ("no HEAD", |lab| {
        std::fs::remove_file(lab.repo().join("HEAD")).expect("HEAD");
    }),
];

fn config(lab: &Lab, text: &str) {
    put(&lab.repo().join("config"), text);
}

fn versioned(version: &str) -> String {
    let own = "repositoryformatversion = 1";
    let text = MEMORY_CONFIG.replace(own, &format!("repositoryformatversion = {version}"));
    assert_ne!(text, MEMORY_CONFIG);
    text
}

const NEWER: [(&str, Plant); 5] = [
    ("version 2", |lab| config(lab, &versioned("2"))),
    ("version 99", |lab| config(lab, &versioned("99"))),
    ("worktreeConfig", |lab| {
        let more = "[extensions]\n\tworktreeConfig = true\n";
        config(lab, &format!("{MEMORY_CONFIG}{more}"));
    }),
    ("refStorage", |lab| {
        let more = "[extensions]\n\trefStorage = reftable\n";
        config(lab, &format!("{MEMORY_CONFIG}{more}"));
    }),
    ("sha1", |lab| {
        config(
            lab,
            &MEMORY_CONFIG.replace("objectformat = sha256", "objectformat = sha1"),
        );
    }),
];

const NO_CONFIG: [(&str, Plant); 1] = [("no config", |lab| {
    std::fs::remove_file(lab.repo().join("config")).expect("config");
})];

/// Ends the reader's processes, which hold the folder they work in.
fn end_sessions(mem: &OpenRepo) {
    mem.reader.process_ids().into_iter().for_each(end_process);
}

/// Rows that all give one reason, which names nothing found.
fn always(reason: &UnavailableReason) -> impl Fn(Plant, &Lab) -> UnavailableReason + Copy + '_ {
    move |plant, lab| {
        plant(lab);
        reason.clone()
    }
}

/// Each plant stops a write, then a recheck, then a start, and a history on a home of its own, with no git process and nothing changed.
fn all_refused<P: Copy + Send + Sync>(
    plants: &[(&'static str, P)],
    plant: impl Fn(P, &Lab) -> UnavailableReason + Copy + Send + Sync,
    moves: bool,
) {
    thread::scope(|s| {
        for (what, row) in plants {
            s.spawn(move || {
                let lab = Lab::trusted("planted");
                let spy = lab.spy();
                let mem = lab.open_on(&spy, Seams::default());
                let base = mem.at();
                if moves {
                    end_sessions(&mem);
                }
                let reason = &plant(*row, &lab);
                let before = (snap(&lab.home), snap(&lab.victim()));
                let same = |step: &str| {
                    let now = (snap(&lab.home), snap(&lab.victim()));
                    assert!(now == before, "{what}: the {step} changed something");
                    assert_eq!(spy.called().len(), 0, "{what}: the {step} ran git");
                    assert_nothing_ran(&lab, what);
                };
                let got = mem.write_on(base, &one("NODE-TEXT-A0"), Action::Create);
                assert_unavailable_error(what, got, reason);
                mem.assert_unavailable(what, reason);
                same("write");
                assert_eq!(
                    mem.repo.recheck(None).reason.as_ref(),
                    Some(reason),
                    "{what}"
                );
                same("recheck");
                drop(mem);
                let mem = lab.opening().git(spy.located()).open();
                mem.assert_unavailable(what, reason);
                same("start");

                let lab = Lab::trusted("planted-read");
                let spy = lab.spy();
                let mem = lab.open_on(&spy, Seams::default());
                let base = mem.at();
                if moves {
                    end_sessions(&mem);
                }
                let reason = &plant(*row, &lab);
                let read = mem.reader.history(base, &path(NODE), 5, far());
                assert_unavailable_error(what, read, reason);
                mem.assert_unavailable(what, reason);
                assert_eq!(spy.called().len(), 0, "{what}: the history ran git");
            });
        }
    });
}

#[test]
fn t16_t154_links_in_place_of_what_is_beside_the_repo() {
    all_refused(&FOLDERS, always(&guard(GuardCheck::Folders)), true);
}

#[test]
fn t17_t154_plants_inside_the_repo() {
    all_refused(&CONTENTS[..8], |plant, lab| plant(lab), false);
}

#[test]
fn t17_t154_more_plants_inside_the_repo() {
    all_refused(&CONTENTS[8..], |plant, lab| plant(lab), false);
}

#[test]
fn t19_t154_another_head() {
    all_refused(&HEADS, always(&guard(GuardCheck::Head)), false);
}

#[test]
fn t21_t154_a_config_of_a_newer_repo_or_none() {
    all_refused(&NEWER, always(&newer_config()), false);
    all_refused(&NO_CONFIG, always(&guard(GuardCheck::Config)), false);
    let lab = Lab::trusted("config-back");
    let mem = lab.open();
    mem.assert_ok("before", lab.mem.commit);
    std::fs::remove_file(lab.repo().join("config")).expect("config");
    let got = mem.write(&one("NODE-TEXT-A1"), Action::Create);
    assert_unavailable_error("no config", got, &guard(GuardCheck::Config));
    config(&lab, MEMORY_CONFIG);
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    mem.wrote(&one("NODE-TEXT-A1"), Action::Create);
}

#[test]
fn t17_empty_folders_pass() {
    let lab = Lab::trusted("empty-folders");
    for name in ["hooks", "refs/replace"] {
        std::fs::create_dir_all(lab.repo().join(name)).expect(name);
    }
    let mem = lab.open();
    mem.wrote(&one("NODE-TEXT-A2"), Action::Create);
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
}

/// Whether a file held open by svapna or git can be changed now.
fn can_change(at: &PathBuf) -> bool {
    OpenOptions::new().append(true).open(at).is_ok()
}

#[test]
fn t20_t33_a_changed_config_is_written_again() {
    let lab = Lab::trusted("config");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let at = lab.repo().join("config");
    let mark = marking(&lab);
    let included = lab.dir.join("included");
    put(&included, format!("[core]\n\tfsmonitor = \"{mark}\"\n"));
    let hooks = lab.dir.join("hooks");
    put(
        &hooks.join("reference-transaction"),
        format!("#!/bin/sh\n{mark}\n"),
    );
    let more = |text: String| format!("{MEMORY_CONFIG}{text}");
    let rows = [
        (
            "fsmonitor",
            more(format!("[core]\n\tfsmonitor = \"{mark}\"\n")),
        ),
        (
            "hooksPath",
            more(format!("[core]\n\thooksPath = {}\n", slash(&hooks))),
        ),
        (
            "a remote",
            more("[remote \"o\"]\n\turl = ext::false\n".to_owned()),
        ),
        (
            "an include",
            more(format!("[include]\n\tpath = {}\n", slash(&included))),
        ),
        (
            "a gc hook",
            more(format!("[gc]\n\trecentObjectsHook = \"{mark}\"\n")),
        ),
        (
            "a protocol",
            more("[protocol \"ext\"]\n\tallow = always\n".to_owned()),
        ),
        (
            "a filter",
            more(format!("[filter \"x\"]\n\tclean = \"{mark}\"\n")),
        ),
        ("CRLF", MEMORY_CONFIG.replace('\n', "\r\n")),
        ("one more LF", more("\n".to_owned())),
        ("version 0", versioned("0")),
        ("an unreadable version", versioned("abc")),
    ];
    let rewrites = |lines: &[String]| {
        lines
            .iter()
            .filter(|l| l.contains("config was not"))
            .count()
    };
    for (n, (what, text)) in rows.iter().enumerate() {
        put(&at, text);
        let changes = one(&format!("NODE-TEXT-A3 {n}"));
        let (commit, lines) = log_lines(|| mem.wrote(&changes, Action::Edit));
        assert_eq!(rewrites(&lines), 1, "{what}: {lines:?}");
        assert_eq!(
            std::fs::read(&at).expect("config"),
            MEMORY_CONFIG.as_bytes(),
            "{what}"
        );
        put(&at, text);
        let (read, lines) = log_lines(|| mem.reader.history(commit, &path(ADDED), 1, far()));
        assert_eq!(read.expect("history").entries.len(), 1, "{what}");
        assert_eq!(rewrites(&lines), 1, "{what}: {lines:?}");
        assert_eq!(
            std::fs::read(&at).expect("config"),
            MEMORY_CONFIG.as_bytes(),
            "{what}"
        );
    }
    let left = std::fs::read_dir(lab.repo()).expect("the repo").flatten();
    let left: Vec<_> = left
        .map(|e| e.file_name())
        .filter(|n| n != "config")
        .collect();
    let odd = left
        .iter()
        .filter(|n| n.to_string_lossy().contains("config"));
    assert_eq!(odd.count(), 0, "{left:?}");
    assert_nothing_ran(&lab, "config");
    assert!(can_change(&at));
}

#[test]
fn t15_a_config_changed_between_two_calls_of_a_write() {
    let lab = Lab::trusted("between");
    let at = lab.repo().join("config");
    let to = at.clone();
    let seams = after(Step::BlobsStored, move || {
        put(&to, format!("{MEMORY_CONFIG}[core]\n\tfsmonitor = false\n"));
    });
    let mem = lab.opening().seams(seams).open();
    let (_, lines) = log_lines(|| mem.wrote(&three("NODE-TEXT-A4"), Action::Edit));
    let rewrites = lines.iter().filter(|l| l.contains("config was not"));
    assert_eq!(rewrites.count(), 1, "{lines:?}");
    assert_eq!(
        std::fs::read(&at).expect("config"),
        MEMORY_CONFIG.as_bytes()
    );
}

#[test]
fn t21_a_config_linked_between_two_calls_of_a_write() {
    for junctioned in [false, true] {
        let lab = Lab::trusted("linked-config");
        let spy = lab.spy();
        put(&lab.victim().join("cfg"), MEMORY_CONFIG);
        let before = snap(&lab.victim()).len();
        let (at, victim) = (lab.repo().join("config"), lab.victim());
        let seams = after(Step::BlobsStored, move || {
            std::fs::remove_file(&at).expect("config");
            if junctioned {
                junction(&at, &victim);
            } else {
                std::fs::hard_link(victim.join("cfg"), &at).expect("a link");
            }
        });
        let mem = lab.open_on(&spy, seams);
        let base = mem.at();
        let got = mem.write(&one("NODE-TEXT-A5"), Action::Create);
        let reason = guard(GuardCheck::Config);
        assert_unavailable_error("a linked config", got, &reason);
        mem.assert_unavailable("a linked config", &reason);
        assert_eq!(spy.subs(), ["hash-object"]);
        assert_eq!(snap(&lab.victim()).len(), before);
        let kept = std::fs::read(lab.victim().join("cfg")).expect("cfg");
        assert_eq!(kept, MEMORY_CONFIG.as_bytes());
        lab.assert_recorded("a linked config", Some(base), None);
        lab.assert_tmp_empty("a linked config");
    }
}

#[test]
fn t22_t164_the_config_while_a_writes_call_runs() {
    let lab = Lab::trusted("held-config");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let at = lab.repo().join("config");
    let go = lab.dir.join("go");
    spy.on("wait", "write-tree", &json!(go));
    let first = thread::scope(|s| {
        let write = s.spawn(|| mem.wrote(&three("NODE-TEXT-A6"), Action::Edit));
        wait_until("the call runs", || lab.dir.join("go.ready").exists());
        assert!(!can_change(&at));
        assert!(std::fs::rename(&at, lab.dir.join("taken")).is_err());
        assert!(std::fs::remove_file(&at).is_err());
        put(&lab.dir.join("other"), "x");
        assert!(std::fs::rename(lab.dir.join("other"), &at).is_err());
        put(&go, "");
        write.join().expect("join")
    });
    assert!(can_change(&at), "let go once the call is over");
    assert_eq!(
        std::fs::read(&at).expect("config"),
        MEMORY_CONFIG.as_bytes()
    );
    assert_guarded(&lab, &spy, t0());

    std::fs::remove_file(&go).expect("go");
    std::fs::remove_file(lab.dir.join("go.ready")).expect("ready");
    let (got, lines) = thread::scope(|s| {
        let write = s.spawn(|| log_lines(|| mem.write(&one("NODE-TEXT-A7"), Action::Create)));
        wait_until("the call runs", || lab.dir.join("go.ready").exists());
        std::fs::hard_link(&at, lab.dir.join("second")).expect("a link");
        put(&go, "");
        write.join().expect("join")
    });
    let reason = guard(GuardCheck::ConfigChangedDuringCall);
    assert_unavailable_error("a link made during the call", got, &reason);
    mem.assert_unavailable("a link made during the call", &reason);
    let told = lines
        .iter()
        .filter(|l| l.contains("changed during a git call"));
    assert_eq!(told.count(), 1, "{lines:?}");
    assert_eq!(lab.live(), first);
}

#[test]
fn t165_a_config_another_program_holds() {
    let lab = Lab::trusted("busy-config");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let at = lab.repo().join("config");
    let lock_config = || -> File {
        let mut options = OpenOptions::new();
        options.write(true).share_mode(1).open(&at).expect("config")
    };
    let held = lock_config();
    let began = Instant::now();
    let got = mem.write(&one("NODE-TEXT-A8"), Action::Create);
    assert!(began.elapsed() >= Duration::from_millis(150));
    let reason = unread(GuardCheck::Config);
    assert_unavailable_error("a busy config", got, &reason);
    assert_eq!(spy.called().len(), 0);
    drop(held);
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);

    let held = lock_config();
    let began = Instant::now();
    thread::scope(|s| {
        s.spawn(move || {
            thread::sleep(Duration::from_millis(60));
            drop(held);
        });
        mem.wrote(&one("NODE-TEXT-A8"), Action::Create);
    });
    assert!(began.elapsed() >= Duration::from_millis(50));
}

#[test]
fn t80_a_live_file_no_one_can_read() {
    let lab = Lab::trusted("busy-live");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    mem.told();
    let state = lab.state_text();
    let mut options = OpenOptions::new();
    let held = options.read(true).share_mode(0).open(lab.live_file());
    let held = held.expect("live");
    match mem.write_on(base, &one("NODE-TEXT-A9"), Action::Create) {
        Err(MemoryError::Io { path }) => assert_eq!(path, lab.live_file()),
        got => panic!("{got:?}"),
    }
    drop(held);
    assert_eq!(spy.called().len(), 0);
    assert_eq!(lab.state_text(), state);
    mem.assert_ok("a busy live", base);
    assert_eq!(mem.heard.take(), []);
    mem.wrote(&one("NODE-TEXT-A9"), Action::Create);
}

#[test]
fn t11_a_hook_that_appears_during_a_write() {
    let lab = Lab::trusted("late-hook");
    let hooks = ["reference-transaction", "post-index-change"];
    let next = lab.outside().to_string();
    let control = put_hook(&lab, hooks[0]);
    let own = format!("core.hooksPath={}", slash(control.parent().expect("hooks")));
    lab.hg(&["-c", &own, "update-ref", "refs/fixture/control", &next]);
    assert!(
        lab.dir.join("marker").exists(),
        "the hook runs when nothing stops it"
    );
    std::fs::remove_file(lab.dir.join("marker")).expect("the marker");
    remove_folder(&lab.repo().join("hooks"));

    let spy = lab.spy();
    let gate = Gate::default();
    let mem = lab.open_on(&spy, gate.after(Step::ReadBack));
    let base = mem.at();
    let commit = thread::scope(|s| {
        let write = s.spawn(|| mem.write_on(base, &one("NODE-TEXT-AA"), Action::Create));
        gate.wait();
        for name in hooks {
            put_hook(&lab, name);
        }
        gate.open();
        write.join().expect("join").expect("the write")
    });
    mem.assert_ok("a late hook", commit);
    assert_nothing_ran(&lab, "a late hook");
    assert_guarded(&lab, &spy, t0());
    let got = mem.write(&one("NODE-TEXT-AB"), Action::Edit);
    assert_unavailable_error(
        "the next write",
        got,
        &found(&lab, "hooks", FoundKind::Extra),
    );
}

#[test]
fn t10_t13_the_users_config_and_time_zone_change_nothing() {
    let zones = ["UTC", "JST-9", "PST8PDT"];
    let made: Vec<CommitId> = thread::scope(|s| {
        let runs = zones.map(|zone| {
            s.spawn(move || {
                let lab = Lab::fresh("zone");
                let profile = lab.dir.join("profile");
                let hooks = profile.join("hooks");
                let mark = marking(&lab);
                put(&hooks.join("reference-transaction"), format!("#!/bin/sh\n{mark}\n"));
                put(
                    &profile.join(".gitconfig"),
                    format!(
                        "[core]\n\thooksPath = {}\n\tfsmonitor = \"{mark}\"\n[protocol \"ext\"]\n\tallow = always\n",
                        slash(&hooks)
                    ),
                );
                let spy = lab.spy();
                spy.rule("env", json!({ "TZ": zone, "HOME": profile, "USERPROFILE": profile }));
                let mem = lab.opening().git(spy.located()).open();
                mem.assert_ok(zone, first_commit(t0()));
                let commit = mem.wrote(&one("NODE-TEXT-AC"), Action::Create);
                assert_nothing_ran(&lab, zone);
                assert_guarded(&lab, &spy, t0());
                commit
            })
        });
        runs.map(|run| run.join().expect("join")).into()
    });
    assert!(made.iter().all(|commit| *commit == made[0]), "{made:?}");
}

#[test]
fn t27_the_versions_memory_starts_on() {
    thread::scope(|s| {
        for (version, enough) in [
            ("git version 2.45.2.windows.1", true),
            ("git version 2.45.2", true),
            ("git version 2.46.0.windows.1", true),
            ("git version 2.100.0", true),
            ("git version 2.45.1.windows.1", false),
            ("git version 2.9.5", false),
        ] {
            s.spawn(move || {
                let lab = Lab::trusted("version");
                let spy = lab.spy();
                spy.rule("version", json!(version));
                let mem = lab.opening().git(spy.located()).open();
                if enough {
                    mem.assert_ok(version, lab.mem.commit);
                } else {
                    mem.assert_unavailable(version, &UnavailableReason::GitTooOld);
                    assert_eq!(spy.called().len(), 0, "{version}");
                }
            });
        }
    });
}

#[test]
fn t18_a_restarted_session_meets_the_guards() {
    let lab = Lab::trusted("restarted");
    let mem = lab.open();
    let live = mem.at();
    let whole = lab.mem.files[NODE].as_bytes().to_vec();
    let read = |at: &str| mem.reader.read_blob(live, &path(at), far());
    assert_eq!(read(NODE).expect("the node"), whole);
    let ids = lab.ids(live, &[NODE, "user/root.md"]);
    lab.hg(&["replace", &ids[0].to_string(), &ids[1].to_string()]);
    assert_eq!(read(NODE).expect("the node"), whole);
    beside_repo(&lab, "objects/info/alternates");
    let other = "user/nodes/11111111.md";
    assert_eq!(
        read(other).expect("a node"),
        lab.mem.files[other].as_bytes()
    );
    end_sessions(&mem);
    let named = |what: &str| found(&lab, what, FoundKind::Extra);
    let either = [named("objects/info/alternates"), named("refs/replace")];
    let reason = match read(NODE) {
        Err(MemoryError::Unavailable { reason }) if either.contains(&reason) => reason,
        got => panic!("a new session: {got:?}"),
    };
    mem.assert_unavailable("a new session", &reason);
}

#[test]
fn t35_t158_t159_nothing_is_checked_out() {
    let lab = Lab::trusted("nothing-out");
    let checkout = lab.dir.join("checkout");
    put(&checkout.join("src").join("a.rs"), "fn a() {}\n");
    let before = snap(&checkout);
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    mem.hook.stub();
    let own = N_FULL.replace("k3m9q2xa", "55555555");
    let changes = [set(&format!("projects/{PA}/nodes/55555555.md"), own)];
    mem.wrote(&changes, Action::Create);
    mem.wrote(&one("NODE-TEXT-AD"), Action::Create);
    mem.wrote(&[gone(ADDED)], Action::Delete);
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    assert_eq!(snap(&checkout), before);
    assert!(!lab.repo().join("index").exists());
    let never = ["checkout", "switch", "restore", "reset", "worktree"];
    for call in spy.called() {
        assert!(!never.contains(&call.sub.as_str()), "{call:?}");
        assert!(!call.args.iter().any(|a| a.starts_with("--work-tree")));
    }
    assert_guarded(&lab, &spy, t0());
    lab.assert_sound("nothing is checked out");
}

/// One random change to a file of the home.
fn hurt(rng: &mut Rng, lab: &Lab) -> String {
    let mut files = files_below(&lab.home);
    files.sort();
    let (rel, mut bytes) = files.swap_remove(rng.below(files.len()));
    let file = lab.home.join(&rel);
    let what = *rng.pick(&["cut short", "one byte changed", "deleted", "now a folder"]);
    std::fs::remove_file(&file).expect("delete");
    match what {
        "cut short" => {
            bytes.truncate(rng.below(bytes.len()));
            put(&file, bytes);
        }
        "one byte changed" => {
            let at = rng.below(bytes.len());
            bytes[at] ^= 1 << rng.below(8);
            put(&file, bytes);
        }
        "deleted" => {}
        _ => std::fs::create_dir(&file).expect("folder"),
    }
    format!("{} {what}", rel.display())
}

fn damage_run(seed: u64) {
    let mut rng = Rng::new(seed);
    let mut noticed = 0;
    for n in 0..8 {
        let lab = Lab::trusted("hurt");
        let live = lab.mem.commit;
        let what = format!("{seed}/{n}: {}", hurt(&mut rng, &lab));
        let mem = lab.open();
        let status = mem.repo.status();
        let trusted = mem.reader.trusted_commit(far());
        match status.state {
            StateName::Ok => assert_eq!(trusted.expect("ok"), Some(live), "{what}"),
            StateName::Held => {
                let trusted = trusted.expect("held");
                assert!(trusted.is_none_or(|id| id == live), "{what}");
                assert!(!matches!(status.live, LiveRef::At(id) if Some(id) == trusted));
            }
            StateName::Unavailable => assert!(trusted.is_err(), "{what}"),
        }
        noticed += usize::from(status.state != StateName::Ok);
        for (at, text) in &lab.mem.files {
            if let Ok(bytes) = mem.reader.read_blob(live, &path(at), far()) {
                assert!(bytes == text.as_bytes(), "{what}: other bytes of {at}");
            }
        }
        let made = mem.write_on(live, &one("NODE-TEXT-AE"), Action::Create);
        if status.state != StateName::Ok {
            assert!(made.is_err(), "{what}");
        }
        if let Ok(commit) = made {
            assert_eq!(lab.live(), commit, "{what}");
            mem.assert_ok(&what, commit);
        }
        let _ = mem.reader.check_live(far());
        let again = mem.repo.recheck(None);
        assert_eq!(again, mem.repo.status(), "{what}");
    }
    assert!(noticed > 0, "no damage was noticed in run {seed}");
}

#[test]
fn t160_random_damage_a() {
    damage_run(1604);
}

#[test]
fn t160_random_damage_b() {
    damage_run(1605);
}

#[test]
fn t160_random_damage_c() {
    damage_run(1606);
}
