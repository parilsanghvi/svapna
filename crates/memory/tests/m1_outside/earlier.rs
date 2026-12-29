//! What earlier sections' cases ask of an acknowledge, a revert, `gc` and a recheck (T-M1-15 to 19, 35, 58, 80, 86 to 88, 118, 123, 156, 157, 160, 172, 182).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use svapna_memory::{
    Action, CommitId, LiveRef, MemoryError, MemoryReader, NotNow, Scope, Seams, StateName, Step,
    UnavailableReason, Unreadable,
};
use svapna_store::git::{FoundKind, GuardCheck};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::tools::*;

type Act = (
    &'static str,
    bool,
    fn(&Repo, Shown) -> Result<(), MemoryError>,
);

const ACTS: [Act; 3] = [
    ("acknowledge", true, |mem, shown| {
        mem.accept_as(shown).map(drop)
    }),
    ("revert", true, |mem, (live, last)| {
        mem.repo.revert(live, last)
    }),
    ("gc", false, |mem, _| mem.repo.gc()),
];

type Plant = fn(&Lab);
type Want = fn(&Lab) -> UnavailableReason;

/// Every kind of planted item, with what svapna says of it.
const PLANTS: [(&str, Plant, Want); 17] = [
    (
        "commondir",
        |l| put(&l.planted(), "x"),
        |l| found(l, "commondir", FoundKind::Extra),
    ),
    (
        "alternates",
        |l| in_repo(l, "objects/info/alternates"),
        |l| found(l, "objects/info/alternates", FoundKind::Extra),
    ),
    (
        "http-alternates",
        |l| in_repo(l, "objects/info/http-alternates"),
        |l| found(l, "objects/info/http-alternates", FoundKind::Extra),
    ),
    (
        "grafts",
        |l| in_repo(l, "info/grafts"),
        |l| found(l, "info/grafts", FoundKind::Extra),
    ),
    (
        "attributes",
        |l| in_repo(l, "info/attributes"),
        |l| found(l, "info/attributes", FoundKind::Extra),
    ),
    (
        "shallow",
        |l| in_repo(l, "shallow"),
        |l| found(l, "shallow", FoundKind::Extra),
    ),
    (
        "config.worktree",
        |l| in_repo(l, "config.worktree"),
        |l| found(l, "config.worktree", FoundKind::Extra),
    ),
    (
        "worktrees",
        |l| in_repo(l, "worktrees/x/HEAD"),
        |l| found(l, "worktrees", FoundKind::Extra),
    ),
    (
        "modules",
        |l| in_repo(l, "modules/x/config"),
        |l| found(l, "modules", FoundKind::Extra),
    ),
    (
        "hooks",
        |l| in_repo(l, "hooks/post-update"),
        |l| found(l, "hooks", FoundKind::Extra),
    ),
    (
        "replace",
        |l| in_repo(l, &format!("refs/replace/{H1}")),
        |l| found(l, "refs/replace", FoundKind::Extra),
    ),
    (
        "a linked folder",
        |l| {
            std::fs::create_dir_all(l.victim()).expect("a folder");
            junction(&l.repo().join("refs/heads/x"), &l.victim());
        },
        |l| found(l, "refs/heads/x", FoundKind::Link),
    ),
    (
        "a hard link",
        |l| {
            let object = l.loose(l.id_at(l.mem.commit, ZERO));
            std::fs::create_dir_all(l.victim()).expect("a folder");
            std::fs::hard_link(object, l.victim().join("linked")).expect("a hard link");
        },
        |l| found_at(l, &l.loose(l.id_at(l.mem.commit, ZERO)), FoundKind::Shared),
    ),
    (
        "another HEAD",
        |l| {
            std::fs::write(l.repo().join("HEAD"), "ref: refs/heads/other\n").expect("HEAD");
        },
        |_| guard(GuardCheck::Head),
    ),
    (
        "no HEAD",
        |l| {
            std::fs::remove_file(l.repo().join("HEAD")).expect("HEAD");
        },
        |_| guard(GuardCheck::Head),
    ),
    (
        "memory-tmp a link",
        |l| {
            wait_until("the sessions end", || {
                std::fs::remove_dir_all(l.tmp()).is_ok()
            });
            std::fs::create_dir_all(l.victim()).expect("a folder");
            junction(&l.tmp(), &l.victim());
        },
        |_| guard(GuardCheck::Folders),
    ),
    (
        "memory.git a link",
        |l| {
            std::fs::create_dir_all(l.victim()).expect("a folder");
            let away = l.victim().join("repo.git");
            wait_until("the sessions end", || {
                std::fs::rename(l.repo(), &away).is_ok()
            });
            junction(&l.repo(), &away);
        },
        |_| guard(GuardCheck::Folders),
    ),
];

fn in_repo(lab: &Lab, name: &str) {
    put(&lab.repo().join(name), "x");
}

#[test]
fn t15_to_t19_every_planted_item_stops_every_operation() {
    std::thread::scope(|s| {
        for (name, held, act) in ACTS {
            for part in 0..3 {
                s.spawn(move || {
                    for (planted, plant, want) in PLANTS.iter().skip(part).step_by(3) {
                        stopped(&format!("{name}, {planted}"), held, act, *plant, *want);
                    }
                });
            }
        }
    });
}

fn stopped(
    what: &str,
    held: bool,
    act: fn(&Repo, Shown) -> Result<(), MemoryError>,
    plant: Plant,
    want: Want,
) {
    let lab = Lab::trusted("planted");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    if held {
        let outside = good(&lab);
        lab.set_live(outside);
        mem.sees(what, outside, last);
    }
    let shown = mem.shown();
    let reason = want(&lab);
    // A session's file must not be open when the repo is moved away.
    if reason == guard(GuardCheck::Folders) {
        mem.reader.stop();
    }
    plant(&lab);
    let victim = snap(&lab.victim());
    let state = lab.state_text();
    spy.forget();
    assert_unavailable_error(what, act(&mem, shown), &reason);
    mem.assert_unavailable(what, &reason);
    assert!(mem.repo.status().can_start_fresh, "{what}");
    assert_eq!(spy.subs(), Vec::<String>::new(), "{what}");
    assert!(snap(&lab.victim()) == victim, "{what}: outside the home");
    assert_eq!(lab.state_text(), state, "{what}");
    let _ = mem.repo.recheck(None);
    mem.assert_unavailable(what, &reason);
    assert_eq!(spy.subs(), Vec::<String>::new(), "{what}: a recheck");
}

#[test]
fn t15_a_config_changed_part_way() {
    let lab = Lab::trusted("config-mid");
    let last = lab.mem.commit;
    let outside = good(&lab);
    lab.set_live(outside);
    let config = lab.repo().join("config");
    let good_bytes = std::fs::read(&config).expect("config");
    let at = config.clone();
    let mem = lab
        .opening()
        .seams(after(Step::PendingRecorded, move || {
            let mut bytes = std::fs::read(&at).expect("config");
            bytes.extend(b"[user]\n\tname = other\n");
            std::fs::write(&at, bytes).expect("config");
        }))
        .begin();
    let (made, lines) = log_lines(|| mem.accept().expect("an acknowledge"));
    mem.assert_ok("healed", made);
    assert_eq!(std::fs::read(&config).expect("config"), good_bytes);
    let healed = lines.iter().filter(|l| l.contains("was written again"));
    assert_eq!(healed.count(), 1, "{lines:?}");
    assert_ne!(made, last);
}

#[test]
fn t35_t58_nothing_but_the_repo_and_the_same_sessions() {
    let lab = Lab::trusted("tidy");
    let last = lab.mem.commit;
    let beside = lab.dir.join("project");
    put(&beside.join("src/main.rs"), "fn main() {}\n");
    let project = snap(&beside);
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let starts = mem.reader.starts();
    let outside = rewritten(&lab, "outside");
    lab.set_live(outside);
    mem.sees("held", outside, last);
    let made = mem.accept().expect("an acknowledge");
    mem.reader.read_tree(made, far()).expect("a read");
    lab.set_live(outside);
    mem.sees("held", outside, made);
    mem.put_back().expect("a revert");
    mem.reader
        .history(made, &path(ZERO), 20, far())
        .expect("history");
    assert_eq!(mem.reader.starts(), starts, "the sessions it had");
    let mut pids = BTreeSet::new();
    for ask in spy.asks() {
        assert_eq!(hash_of(&ask.id).to_string(), ask.id, "asked by id alone");
        pids.insert(ask.pid);
    }
    assert_eq!(pids.len(), 2, "two sessions in all");
    mem.repo.gc().expect("gc");
    assert_eq!(snap(&beside), project);
    let names = |dir: &Path| -> Vec<String> {
        let entries = std::fs::read_dir(dir).expect("list").flatten();
        let mut names: Vec<_> = entries
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let home = names(&lab.home);
    assert_eq!(home, ["memory-tmp", "memory.git", "memory.state.json"]);
    assert!(!names(&lab.repo()).contains(&"index".to_owned()));
    let work = [
        "--work-tree",
        "checkout",
        "switch",
        "restore",
        "reset",
        "worktree",
    ];
    for call in spy.called() {
        assert!(
            !call.args.iter().any(|a| work.contains(&a.as_str())),
            "{call:?}"
        );
    }
}

#[test]
fn t80_a_live_nobody_can_read() {
    let lab = Lab::trusted("shut");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let refused = |held: bool| {
        let shown = mem.shown();
        let status = mem.repo.status();
        let before = Before::of(&lab);
        spy.forget();
        for (what, _, act) in ACTS.iter().filter(|(_, needs, _)| *needs == held) {
            let shut = shut(&lab.live_file());
            let start = Instant::now();
            assert_io(what, &act(&mem, shown), &lab.live_file());
            assert!(
                start.elapsed() >= Duration::from_millis(150),
                "{what}: tried again"
            );
            assert_io(what, &mem.check_as(shown), &lab.live_file());
            drop(shut);
            assert_eq!(mem.repo.status(), status, "{what}");
            before.assert_same(&lab, what);
        }
        assert_eq!(spy.subs(), Vec::<String>::new());
    };
    refused(false);
    let outside = good(&lab);
    lab.set_live(outside);
    mem.sees("held", outside, last);
    refused(true);
    let made = mem.accept().expect("an acknowledge");
    mem.assert_ok("readable again", made);
}

#[test]
fn t86_t87_states_and_the_listener() {
    let lab = Lab::trusted("states");
    let last = lab.mem.commit;
    let outside = good(&lab);
    let mem = lab.begin();
    mem.heard.take();
    let once = |what: &str| {
        assert_eq!(mem.heard.take(), [mem.repo.status()], "{what}");
    };
    lab.set_live(outside);
    mem.sees("held", outside, last);
    once("held");
    assert_eq!(mem.at(), last);
    let read = mem
        .reader
        .read_node(last, Scope::User, id("00000000"), far());
    read.expect("the trusted commit is still served");
    mem.put_back().expect("a revert");
    mem.assert_ok("put back", last);
    once("put back");
    lab.set_live(outside);
    mem.look();
    once("held again");
    put(&lab.planted(), "x");
    let reason = lab.refused();
    assert_unavailable_error("held, planted", mem.accept(), &reason);
    once("unavailable");
    std::fs::remove_file(lab.planted()).expect("delete");
    let _ = mem.repo.recheck(None);
    mem.assert_held("held, not ok", LiveRef::At(outside), Some(last));
    once("held after a recheck");
    mem.look();
    assert_eq!(mem.heard.take(), [], "no change");
    mem.accept().expect("an acknowledge");
    once("accepted");
}

#[test]
fn t88_while_unavailable() {
    let lab = Lab::trusted("unavailable");
    let last = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.begin_on(&spy, Seams::default());
    let shown = mem.shown();
    break_it(&lab, &mem);
    std::fs::remove_file(lab.planted()).expect("delete");
    let reason = lab.refused();
    let before = Before::of(&lab);
    spy.forget();
    mem.heard.take();
    assert_unavailable_error("acknowledge", mem.accept_as(shown), &reason);
    assert_unavailable_error("revert", mem.repo.revert(shown.0, shown.1), &reason);
    assert_unavailable_error("check", mem.check_as(shown), &reason);
    let wrote = mem.write_on(last, &one("NODE-TEXT-50"), Action::Create);
    assert_unavailable_error("write", wrote, &reason);
    assert_eq!(mem.look(), mem.repo.status());
    let read = mem.reader.read_tree(last, far());
    assert_unavailable_error("read_tree", read, &reason);
    let history = mem.reader.history(last, &path(ZERO), 5, far());
    assert_unavailable_error("history", history, &reason);
    let refused = NotNow::State(StateName::Unavailable);
    assert_refused_now("gc", &mem.repo.gc(), refused);
    assert_eq!(spy.started().len(), 0);
    assert_eq!(mem.heard.take(), []);
    before.assert_same(&lab, "unavailable");
    assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
    assert!(!spy.started().is_empty());
}

#[test]
fn t118_mr30_mr37_what_a_killed_gc_leaves_at_the_start() {
    let lab = Lab::trusted("packed-new");
    let last = lab.mem.commit;
    let new = lab.repo().join("packed-refs.new");
    let kept = lab.repo().join("refs/svapna/kept/1.lock");
    let starting = lab.repo().join("gc.pid.lock");
    let plant = || {
        put(&new, "half");
        put(&kept, "");
        put(&starting, "");
    };
    plant();
    let mem = lab.begin();
    mem.assert_ok("cleared", last);
    assert_no_locks(&lab, "cleared at the start");
    mem.repo.gc().expect("gc after the start");
    plant();
    let (_, lines) = log_lines(|| mem.repo.recheck(None));
    mem.assert_ok("cleared", last);
    assert_no_locks(&lab, "cleared");
    let cleared = lines.iter().filter(|l| l.contains("stale git locks"));
    assert_eq!(cleared.count(), 1, "{lines:?}");
    lab.hg(&["pack-refs", "--all"]);
    mem.repo.gc().expect("gc");
    drop(mem);

    put(&new, "half");
    put(&lab.planted(), "x");
    let mem = lab.begin();
    mem.assert_unavailable("planted", &lab.refused());
    assert_eq!(std::fs::read(&new).expect("left in place"), b"half");
}

#[test]
fn t123_mr26_entries_memory_does_not_have_at_the_start() {
    let lab = Lab::trusted("start-paths");
    let blob = lab.id_at(lab.mem.commit, ZERO).to_string();
    let paths = [
        ("120000", "user/nodes/33333333.md"),
        ("100755", "user/nodes/44444444.md"),
        ("100644", "user/notes.txt"),
    ];
    let changes = paths
        .iter()
        .map(|(mode, path)| Change::Entry(mode, (*path).to_owned(), blob.clone()))
        .collect();
    let trusted = with(&lab, changes);
    lab.set_live(trusted);
    lab.record(Some(trusted), None);
    let hook = Arc::new(Hook::default());
    hook.find(vec![problem("caps", ZERO)]);
    let mem = lab.opening().hook(&hook).begin();
    let status = mem.repo.status();
    let Some(UnavailableReason::StartCheckFailed { problems }) = status.reason else {
        panic!("{status:?}");
    };
    let got: Vec<_> = problems.iter().map(|p| (p.code, p.path.as_str())).collect();
    let mut want: Vec<_> = paths
        .iter()
        .map(|(_, path)| ("invalidPath", *path))
        .collect();
    want.push(("caps", ZERO));
    assert_eq!(got, want);
    let calls = hook.take();
    assert_eq!(calls.len(), 1, "once");
    assert!(!calls[0].files.contains(&"user/notes.txt".to_owned()));
}

#[test]
fn t172_mr23_a_broken_object_below_a_reverted_commit() {
    let lab = Lab::trusted("reverted");
    let last = lab.mem.commit;
    let outside = good(&lab);
    let mem = lab.begin();
    lab.set_live(outside);
    mem.look();
    mem.put_back().expect("a revert");
    let blob = lab.id_at(outside, OUTSIDE);
    lab.put_in_place_of(blob, lab.id_at(last, ZERO));
    mem.heard.take();
    let (got, lines) = log_lines(|| mem.reader.read_blob(outside, &path(OUTSIDE), far()));
    match got {
        Err(MemoryError::Unreadable { what }) => {
            assert_eq!(what, Unreadable::Path(OUTSIDE.to_owned()));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(lines.len(), 1, "{lines:?}");
    let names = [outside.to_string(), blob.to_string()];
    assert!(names.iter().all(|n| lines[0].contains(n)), "{lines:?}");
    assert!(!lines[0].contains("NODE-TEXT"), "{lines:?}");
    mem.assert_ok("still", last);
    assert_eq!(mem.heard.take(), []);
    mem.wrote(&one("NODE-TEXT-51"), Action::Create);
}

#[test]
fn t157_one_line_for_each() {
    let lab = Lab::trusted("lines");
    let last = lab.mem.commit;
    let mem = lab.begin();
    let mut all = Vec::new();
    let mut one_line = |what: &str, lines: Vec<String>, words: &str, names: &[String]| {
        let own: Vec<&String> = lines.iter().filter(|l| l.contains(words)).collect();
        assert_eq!(own.len(), 1, "{what}: {lines:?}");
        for name in names {
            assert!(own[0].contains(name), "{what}: {name}: {lines:?}");
        }
        let states = lines.iter().filter(|l| l.contains("state changed")).count();
        assert!(lines.len() <= 1 + states, "{what}: {lines:?}");
        all.extend(lines);
    };
    let outside = good(&lab);
    lab.set_live(outside);
    let (_, lines) = log_lines(|| mem.look());
    one_line("held", lines, "state changed", &["held".to_owned()]);
    mem.hook.find(vec![problem("caps", OUTSIDE)]);
    let (got, lines) = log_lines(|| mem.accept());
    got.expect_err("refused");
    let live = outside.to_string();
    one_line(
        "a refusal",
        lines,
        "wasn't accepted",
        std::slice::from_ref(&live),
    );
    mem.hook.find(vec![]);
    let ((), lines) = log_lines(|| mem.put_back().expect("a revert"));
    let names = [live.clone(), last.to_string()];
    one_line("a revert", lines, "was put back", &names);
    lab.set_live(outside);
    mem.look();
    let (made, lines) = log_lines(|| mem.accept().expect("an acknowledge"));
    one_line(
        "an acknowledge",
        lines,
        "was accepted",
        &[live, made.to_string()],
    );
    let ((), lines) = log_lines(|| mem.repo.gc().expect("gc"));
    one_line("gc", lines, "housekeeping ran", &[]);
    assert!(!all.concat().contains("NODE-TEXT"), "{all:?}");
}

/// One random change to a file of the repo, or to the state file.
fn hurt(rng: &mut Rng, lab: &Lab) -> String {
    let mut files: Vec<_> = files_below(&lab.repo())
        .into_iter()
        .map(|(rel, bytes)| (lab.repo().join(rel), bytes))
        .collect();
    files.push((
        lab.state_file(),
        std::fs::read(lab.state_file()).expect("state"),
    ));
    files.sort();
    let (file, mut bytes) = files.swap_remove(rng.below(files.len()));
    let what = *rng.pick(&["cut short", "one byte changed", "deleted", "now a folder"]);
    std::fs::remove_file(&file).expect("delete");
    match what {
        "deleted" => {}
        "now a folder" => std::fs::create_dir(&file).expect("a folder"),
        _ if bytes.is_empty() => put(&file, bytes),
        "cut short" => {
            bytes.truncate(rng.below(bytes.len()));
            put(&file, bytes);
        }
        _ => {
            let at = rng.below(bytes.len());
            bytes[at] ^= 1 << rng.below(8);
            put(&file, bytes);
        }
    }
    format!("{} {what}", file.display())
}

fn damage_run(seed: u64) {
    let mut rng = Rng::new(seed);
    for n in 0..12 {
        let lab = Lab::trusted("damage");
        let last = lab.mem.commit;
        let outside = good(&lab);
        if n % 3 != 0 {
            lab.set_live(outside);
        }
        let known = |commit: CommitId| commit == last || commit == outside;
        let what = format!("seed {seed}, {n}: {}", hurt(&mut rng, &lab));
        let mem = lab.begin();
        let _ = mem.reader.check_live(far());
        if let Ok(Some(trusted)) = mem.reader.trusted_commit(far()) {
            assert!(known(trusted), "{what}: {trusted}");
            if let Ok(bytes) = mem.reader.read_blob(trusted, &path(ZERO), far()) {
                assert_eq!(bytes, lab.mem.files[ZERO].as_bytes(), "{what}");
            }
        }
        let status = mem.repo.status();
        let offered = status.state == StateName::Held && status.last.is_some();
        if n % 2 == 0 {
            let _ = mem.accept();
        }
        let before = mem.repo.status();
        let back = mem.put_back();
        if offered && before == status {
            let stopped = matches!(
                back,
                Err(MemoryError::Unavailable { .. } | MemoryError::Io { .. } | MemoryError::Git(_))
            );
            assert!(back.is_ok() || stopped, "{what}: {back:?}");
            if back.is_ok() {
                mem.assert_ok(&what, last);
            }
        }
        let _ = mem.repo.gc();
        let base = mem.repo.status().last.unwrap_or(last);
        let _ = mem.write_on(base, &one("NODE-TEXT-52"), Action::Create);
        let status = mem.repo.recheck(None);
        if status.can_start_fresh {
            mem.repo
                .start_fresh()
                .unwrap_or_else(|e| panic!("{what}: {e:?}"));
            mem.assert_ok(&what, lab.live());
        }
    }
}

#[test]
fn t160_random_damage_a() {
    damage_run(2601);
}

#[test]
fn t160_random_damage_b() {
    damage_run(2602);
}

#[test]
fn t160_random_damage_c() {
    damage_run(2603);
}

#[test]
fn t182_one_reader_through_every_operation() {
    let lab = Lab::trusted("one-reader");
    let last = lab.mem.commit;
    let mem = lab.begin();
    let reader: Arc<MemoryReader> = Arc::clone(&mem.reader);
    let reads = |what: &str| {
        let at = reader
            .trusted_commit(far())
            .expect("a commit")
            .expect("one");
        assert_eq!(Some(at), mem.repo.status().last, "{what}");
        reader.read_tree(at, far()).expect(what).files.len()
    };
    let files = lab.mem.files.len();
    assert_eq!(reads("open"), files);
    let outside = good(&lab);
    lab.set_live(outside);
    mem.sees("held", outside, last);
    assert_eq!(reads("held"), files);
    mem.accept().expect("an acknowledge");
    assert_eq!(reads("acknowledge"), files + 1);
    mem.repo.gc().expect("gc");
    assert_eq!(reads("gc"), files + 1);
    let _ = mem.repo.recheck(None);
    assert_eq!(reads("recheck"), files + 1);
    break_it(&lab, &mem);
    let got = reader.read_tree(last, far());
    assert_unavailable_error("unavailable", got, &lab.refused());
    mem.repo.start_fresh().expect("fresh");
    assert_eq!(reads("start_fresh"), 0);
}
