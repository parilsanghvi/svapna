//! Objects that are missing, replaced or damaged, and a reader that dies (T-M1-61, 62, 64 to 66, 68, 157, 160, 172).

use std::time::Duration;

use svapna_memory::{
    CommitId, Hash, LiveRef, MemoryError, RepoState, Scope, UnavailableReason, Unreadable,
};

use crate::h::*;
use crate::nodes::*;

const NODE: &str = "user/nodes/00000000.md";
const CORRUPT: UnavailableReason = UnavailableReason::CorruptObject;

fn read(mem: &Memory, commit: CommitId, at: &str) -> Result<Vec<u8>, MemoryError> {
    mem.reader.read_blob(commit, &path(at), far())
}

fn assert_unreadable<T: std::fmt::Debug>(what: &str, got: Result<T, MemoryError>, at: &str) {
    match got {
        Err(MemoryError::Unreadable { what: found }) => {
            assert_eq!(found, Unreadable::Path(at.to_owned()), "{what}");
        }
        other => panic!("{what}: expected unreadable, got {other:?}"),
    }
}

/// A commit on `live` from outside that changes one node and adds another.
fn oc_good(lab: &Lab) -> CommitId {
    let changes = vec![
        put_file(NODE, node("00000000", "changed outside")),
        put_file("user/nodes/33333333.md", node("33333333", "added outside")),
    ];
    lab.import(&[NewCommit::new(From::At(lab.mem.commit), "outside", changes)])[0]
}

/// Text that doesn't compress, so that git has sent some of it before it meets damage further on.
fn noise(seed: u64) -> Vec<u8> {
    let mut rng = Rng::new(seed);
    (0..60_000)
        .map(|_| b' ' + u8::try_from(rng.below(95)).expect("small"))
        .collect()
}

#[test]
fn t61_a_replaced_object_in_the_trusted_commit() {
    let lab = Lab::new("replaced-blob");
    let live = lab.mem.commit;
    let blob = lab.id_at(live, NODE);
    let same_size = lab.mem.files[NODE].replace("zero", "ZERO");
    let other = lab.object("blob", same_size.as_bytes());
    lab.put_in_place_of(blob, other);
    let shown = lab.hg(&["cat-file", "-p", &format!("{live}:{NODE}")]);
    assert!(shown.contains("ZERO"), "git itself gives the other bytes");
    let mem = lab.memory(live);
    let got = mem
        .reader
        .read_node(live, Scope::User, id("00000000"), far());
    assert_unavailable_error("a replaced blob", got, &CORRUPT);
    mem.assert_unavailable("a replaced blob", &CORRUPT);
    let got = read(&mem, live, "user/root.md");
    assert_unavailable_error("a later read", got, &CORRUPT);

    for at in ["user/nodes", "user", ""] {
        let lab = Lab::new("replaced-tree");
        let other = oc_good(&lab);
        lab.put_in_place_of(lab.id_at(live, at), lab.id_at(other, at));
        let shown = lab.hg(&["cat-file", "-p", &format!("{live}:{NODE}")]);
        assert!(shown.contains("changed outside"), "{at:?}");
        let mem = lab.memory(live);
        assert_unavailable_error(at, read(&mem, live, NODE), &CORRUPT);
        let mem = lab.memory(live);
        let got = mem.reader.read_tree(live, far());
        assert_unavailable_error(at, got, &CORRUPT);
        mem.assert_unavailable(at, &CORRUPT);
    }
}

#[test]
fn t62_a_replaced_object_in_an_outside_commit() {
    let lab = Lab::new("replaced-outside");
    let live = lab.mem.commit;
    let out = oc_good(&lab);
    let blob = lab.id_at(out, "user/nodes/33333333.md");
    let good = lab.id_at(live, "user/nodes/11111111.md");
    lab.put_in_place_of(blob, good);
    let mem = lab.held(out);
    let added = "user/nodes/33333333.md";
    assert_unreadable("a replaced blob", read(&mem, out, added), added);
    assert_eq!(mem.state.get(), lab.holding(out));
    let kept = read(&mem, live, NODE).expect("the trusted commit still reads");
    assert_eq!(kept, lab.mem.files[NODE].as_bytes());

    let tree = lab.id_at(out, "user/nodes");
    lab.put_in_place_of(tree, lab.id_at(live, "user/nodes"));
    let mem = lab.held(out);
    let got = mem.reader.read_tree(out, far());
    assert_unreadable("a replaced tree", got, "user/nodes");
    lab.put_in_place_of(out.0, live.0);
    let got = mem.reader.read_tree(out, far());
    match got {
        Err(MemoryError::Unreadable { what }) => assert_eq!(what, Unreadable::Commit(out)),
        other => panic!("a replaced commit: {other:?}"),
    }
    assert_eq!(mem.state.get(), lab.holding(out));
    assert_eq!(mem.reader.trusted_commit(far()).expect("held"), Some(live));
}

/// The files of a commit whose size couldn't be had.
fn unsized_files(mem: &Memory, commit: CommitId) -> Vec<String> {
    let tree = mem.reader.read_tree(commit, far()).expect("the tree");
    let files = tree.files.iter().filter(|(_, entry)| entry.size.is_none());
    files.map(|(path, _)| path.to_string()).collect()
}

/// T-M1-62 (MR36): what an outside commit's tree says of files that can't be read.
#[test]
fn t62_files_missing_from_an_outside_commit() {
    let lab = Lab::new("missing-outside");
    let live = lab.mem.commit;
    let at = |n: u32| format!("user/nodes/{}.md", n.to_string().repeat(8));
    let changes = (4..8)
        .map(|n| put_file(&at(n), node(&n.to_string().repeat(8), "outside")))
        .collect();
    let out = lab.import(&[NewCommit::new(From::At(live), "outside", changes)])[0];
    let ids = [4, 5, 6, 7].map(|n| lab.id_at(out, &at(n)));
    for id in &ids[..2] {
        std::fs::remove_file(lab.loose(*id)).expect("delete");
    }
    lab.damage(ids[2], |bytes| bytes[..2].fill(0));
    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(out), spy.located());
    let gone = [at(4), at(5), at(6)];
    let (listed, lines) = log_lines(|| unsized_files(&mem, out));
    assert_eq!(listed, gone);
    assert!(!lines.concat().contains("NODE-TEXT"), "{lines:?}");
    let mut pids = Vec::new();
    for id in ids {
        pids.extend(asked_by(&spy, id));
    }
    pids.sort_unstable();
    pids.dedup();
    assert_eq!(pids.len(), 2, "one restart serves them all");
    let tree = mem.reader.read_tree(out, far()).expect("again");
    let missing: Vec<Hash> = gone.iter().map(|at| tree.files[&path(at)].id).collect();
    assert_eq!(missing, ids[..3]);
    for at in &gone {
        assert_unreadable("a listed file", read(&mem, out, at), at);
    }
    let there = read(&mem, out, &at(7)).expect("the other one reads");
    assert_eq!(there, node("77777777", "outside").as_bytes());
    assert_eq!(mem.state.get(), lab.holding(out));
    assert_eq!(unsized_files(&mem, live), Vec::<String>::new());

    mem.state.set(RepoState::Ok { live: out });
    let got = mem.reader.read_tree(out, far());
    assert_unavailable_error("the same commit, trusted now", got, &CORRUPT);
    mem.assert_unavailable("the same commit, trusted now", &CORRUPT);
}

/// T-M1-62 (MR36): a file that is only missing once has its size.
#[test]
fn t62_a_file_missing_once_from_an_outside_commit() {
    let lab = Lab::new("missing-once-outside");
    let out = oc_good(&lab);
    let blob = lab.id_at(out, NODE);
    let spy = lab.spy();
    spy.rule("missing_once", blob.to_string().into());
    let mem = lab.memory_on(lab.holding(out), spy.located());
    assert_eq!(unsized_files(&mem, out), Vec::<String>::new());
    let pids = asked_by(&spy, blob);
    assert_ne!(pids[0], pids[1], "a new session answered");
    assert_eq!(mem.state.get(), lab.holding(out));
}

#[test]
fn t64_missing_for_a_trusted_object() {
    for what in ["deleted", "a damaged zlib header"] {
        let lab = Lab::new("missing");
        let live = lab.mem.commit;
        let blob = lab.id_at(live, NODE);
        if what == "deleted" {
            std::fs::remove_file(lab.loose(blob)).expect("delete");
        } else {
            lab.damage(blob, |bytes| bytes[..2].fill(0));
        }
        let spy = lab.spy();
        let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
        assert_unavailable_error(what, read(&mem, live, NODE), &CORRUPT);
        mem.assert_unavailable(what, &CORRUPT);
        let pids: Vec<u64> = asked_by(&spy, blob);
        assert_eq!(pids.len(), 2, "{what}: asked twice");
        assert_ne!(pids[0], pids[1], "{what}: the second time a new session");
        let mem = lab.memory(live);
        assert_unavailable_error(what, mem.reader.read_tree(live, far()), &CORRUPT);
        mem.assert_unavailable(what, &CORRUPT);
    }
    let lab = Lab::new("missing-once");
    let live = lab.mem.commit;
    let blob = lab.id_at(live, NODE);
    let spy = lab.spy();
    spy.rule("missing_once", blob.to_string().into());
    let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
    let bytes = read(&mem, live, NODE).expect("the second session has it");
    assert_eq!(bytes, lab.mem.files[NODE].as_bytes());
    let pids = asked_by(&spy, blob);
    assert_ne!(pids[0], pids[1], "a new session answered");
    assert_eq!(mem.state.get(), RepoState::Ok { live });
}

/// The processes asked for this object, in order.
fn asked_by(spy: &Spy, id: Hash) -> Vec<u64> {
    let id = id.to_string();
    spy.asks()
        .iter()
        .filter(|a| a.id == id)
        .map(|a| a.pid)
        .collect()
}

#[test]
fn t65_a_session_that_dies_inside_an_object() {
    for what in ["the middle", "the last bytes"] {
        let lab = Lab::new("dies");
        let live = lab.mem.commit;
        let at = "user/nodes/44444444.md";
        let out = lab.import(&[NewCommit::new(
            From::At(live),
            "a large file",
            vec![put_file(at, noise(65))],
        )])[0];
        let blob = lab.id_at(out, at);
        let flip = |bytes: &mut Vec<u8>| {
            let end = bytes.len();
            let from = if what == "the middle" {
                end / 2
            } else {
                end - 4
            };
            for b in &mut bytes[from..from + 4] {
                *b = !*b;
            }
        };
        lab.damage(blob, flip);

        let mem = lab.memory(out);
        assert_unavailable_error(what, read(&mem, out, at), &CORRUPT);
        mem.assert_unavailable(what, &CORRUPT);

        let mem = lab.held(out);
        assert_unreadable(what, read(&mem, out, at), at);
        assert_eq!(mem.state.get(), lab.holding(out), "{what}");
        assert_eq!(mem.reader.starts(), 3, "{what}: one restart, then no more");
        let kept = read(&mem, live, NODE).expect("the trusted commit still reads");
        assert_eq!(kept, lab.mem.files[NODE].as_bytes());
        end_process(mem.reader.process_ids()[0]);
        let kept = read(&mem, live, NODE).expect("only its own deaths count");
        assert_eq!(kept, lab.mem.files[NODE].as_bytes());

        for n in 0..5 {
            let starts = mem.reader.starts();
            assert_unreadable(what, read(&mem, out, at), at);
            let more = mem.reader.starts() - starts;
            assert!(more <= 2, "{what}, read {n}: {more} starts");
            assert_eq!(mem.state.get(), lab.holding(out), "{what}");
        }
        read(&mem, live, NODE).expect("the trusted commit still reads");
    }
}

#[test]
fn t66_an_object_of_another_type() {
    let lab = Lab::new("wrong-type");
    let live = lab.mem.commit;
    let nodes = lab.id_at(live, "user/nodes");
    let folder = lab.raw_tree(&[("100644", b"00000000.md", nodes)]);
    let user = lab.raw_tree(&[("40000", b"nodes", folder)]);
    let root = lab.raw_tree(&[("40000", b"user", user)]);
    let bad = lab.raw_commit(root, &[live], b"a tree as a file");
    for whole in [false, true] {
        let get = |mem: &Memory| {
            if whole {
                mem.reader.read_tree(bad, far()).map(drop)
            } else {
                read(mem, bad, NODE).map(drop)
            }
        };
        let mem = lab.memory(bad);
        assert_unavailable_error("trusted", get(&mem), &CORRUPT);
        let mem = lab.held(bad);
        if whole {
            assert_eq!(unsized_files(&mem, bad), [NODE]);
        } else {
            assert_unreadable("outside", get(&mem), NODE);
        }
        assert_eq!(mem.state.get(), lab.holding(bad));
    }
    let blob = lab.id_at(live, NODE);
    put(&lab.live_file(), format!("{blob}\n"));
    let mem = lab.memory(live);
    let read = mem.reader.read_live(far()).expect("read");
    assert_eq!(read, LiveRef::Foreign);
}

#[test]
fn t68_the_reader_is_started_again_twice_a_minute() {
    let lab = Lab::new("lifecycle");
    let live = lab.mem.commit;
    let seconds = Duration::from_secs;
    let almost = Duration::from_millis(59_999);
    for (deaths, fails) in [
        (&[seconds(0)][..], false),
        (&[seconds(0), seconds(30), almost], true),
        (&[seconds(0), seconds(30), seconds(60)], false),
        (&[seconds(0), seconds(30), seconds(61)], false),
        (&[seconds(0), seconds(30), seconds(60), seconds(89)], true),
    ] {
        let mem = lab.memory(live);
        read(&mem, live, NODE).expect("the first read");
        assert_eq!(mem.reader.starts(), 2);
        for (n, at) in deaths.iter().enumerate() {
            mem.clock.at(*at);
            // Either of the two processes counts.
            let pids = mem.reader.process_ids();
            assert_eq!(pids.len(), 2);
            end_process(pids[n % 2]);
            let got = read(&mem, live, NODE);
            if fails && n + 1 == deaths.len() {
                let reason = UnavailableReason::ReaderFailed;
                assert_unavailable_error(&format!("{deaths:?}"), got, &reason);
                mem.assert_unavailable(&format!("{deaths:?}"), &reason);
            } else {
                let bytes = got.unwrap_or_else(|e| panic!("{deaths:?}, death {n}: {e:?}"));
                assert_eq!(bytes, lab.mem.files[NODE].as_bytes());
                let starts = 3 + u64::try_from(n).expect("small");
                assert_eq!(mem.reader.starts(), starts, "{deaths:?}");
                assert_eq!(mem.state.get(), RepoState::Ok { live });
            }
        }
    }
}

#[test]
fn t172_a_commit_that_is_neither_trusted_nor_outside() {
    let lab = Lab::new("another-commit");
    let live = lab.mem.commit;
    let other = oc_good(&lab);
    let spy = lab.spy();
    spy.rule("missing_once", other.to_string().into());
    let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
    let read_other = read(&mem, other, NODE).expect("a whole one reads");
    assert_eq!(read_other, node("00000000", "changed outside").as_bytes());

    let tag = format!(
        "object {live}\ntype commit\ntag t\ntagger Fixture <fixture@example.test> 1 +0000\n\nx\n"
    );
    let not_commits = [
        ("no such object", commit_id(H2)),
        ("a blob", CommitId(lab.id_at(live, NODE))),
        ("a tree", CommitId(lab.id_at(live, "user"))),
        ("a tag", CommitId(lab.object("tag", tag.as_bytes()))),
    ];
    for state in [RepoState::Ok { live }, lab.holding(other)] {
        mem.state.set(state.clone());
        for (what, commit) in not_commits {
            for got in [
                read(&mem, commit, NODE).map(drop),
                mem.reader.read_tree(commit, far()).map(drop),
                mem.reader.read_tree(commit, far()).map(drop),
                mem.reader.history(commit, &path(NODE), 5, far()).map(drop),
            ] {
                match got {
                    Err(MemoryError::Unreadable { what: found }) => {
                        assert_eq!(found, Unreadable::Commit(commit), "{what}");
                    }
                    other => panic!("{what}: expected unreadable, got {other:?}"),
                }
            }
            assert_eq!(mem.state.get(), state, "{what}");
        }
        read(&mem, live, NODE).expect("the trusted commit still reads");
    }
}

#[test]
fn t172_something_broken_below_such_a_commit() {
    for what in ["no tree", "no file", "a tree as a file", "another commit"] {
        let lab = Lab::new("broken-below");
        let live = lab.mem.commit;
        let other = oc_good(&lab);
        let nodes = lab.id_at(other, "user/nodes");
        let file = lab.id_at(other, NODE);
        match what {
            "no tree" => std::fs::remove_file(lab.loose(nodes)).expect("delete"),
            "no file" => std::fs::remove_file(lab.loose(file)).expect("delete"),
            "a tree as a file" => lab.put_in_place_of(file, nodes),
            _ => lab.put_in_place_of(other.0, live.0),
        }
        let folder = || Unreadable::Path("user/nodes".to_owned());
        let named = || Unreadable::Path(NODE.to_owned());
        let (want, broken) = match what {
            "no tree" => (folder(), nodes),
            "another commit" => (Unreadable::Commit(other), other.0),
            _ => (named(), file),
        };
        let mem = lab.memory(live);
        let before = mem.state.get();
        let (got, lines) = log_lines(|| read(&mem, other, NODE));
        match got {
            Err(MemoryError::Unreadable { what: got }) => assert_eq!(got, want, "{what}"),
            got => panic!("{what}: {got:?}"),
        }
        let mentions =
            |l: &&String| l.contains(&other.to_string()) && l.contains(&broken.to_string());
        assert_eq!(
            lines.iter().filter(mentions).count(),
            1,
            "{what}: {lines:?}"
        );
        assert!(!lines.concat().contains("NODE-TEXT"), "{what}");
        if want == named() {
            assert_eq!(unsized_files(&mem, other), [NODE], "{what}");
        } else {
            match mem.reader.read_tree(other, far()) {
                Err(MemoryError::Unreadable { what: got }) => assert_eq!(got, want, "{what}"),
                got => panic!("{what}: {got:?}"),
            }
        }
        assert_eq!(mem.state.get(), before, "{what}");
        read(&mem, live, NODE).expect("the trusted commit still reads");

        // The same below the trusted commit takes memory away.
        let mem = lab.memory(other);
        assert_unavailable_error(what, read(&mem, other, NODE), &CORRUPT);
        mem.assert_unavailable(what, &CORRUPT);
    }
}

#[test]
fn t157_a_change_to_unavailable_is_one_line_with_no_node_text() {
    let lab = Lab::new("log");
    let live = lab.mem.commit;
    let blob = lab.id_at(live, NODE);
    lab.put_in_place_of(blob, lab.id_at(live, "user/nodes/11111111.md"));
    let mem = lab.memory(live);
    let (errors, lines) = log_lines(|| {
        [NODE, NODE, "user/root.md"].map(|at| read(&mem, live, at).expect_err("refused"))
    });
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].contains("corruptObject"), "{lines:?}");
    for text in lines
        .iter()
        .cloned()
        .chain(errors.map(|e| format!("{e} {e:?}")))
    {
        assert!(!text.contains("NODE-TEXT"), "{text}");
    }
    for bad in [
        N_FULL.replace("kind = ", "kind  = "),
        N_FULL.replace("projectConvention", "NODE-TEXT-99"),
        N_FULL.replace("v = 1", "v = 3"),
    ] {
        let error = parse_any(&n_full_path(), bad.as_bytes()).expect_err("refused");
        let text = format!("{error} {error:?}");
        assert!(!text.contains("NODE-TEXT"), "{text}");
    }
}

/// One random change to a file of the repo.
fn hurt(rng: &mut Rng, lab: &Lab) -> String {
    let mut files = files_below(&lab.repo());
    files.sort();
    let (rel, mut bytes) = files.swap_remove(rng.below(files.len()));
    let file = lab.repo().join(&rel);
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
    let mut failed = 0;
    for n in 0..16 {
        let lab = Lab::new("damage");
        let live = lab.mem.commit;
        let what = format!("{seed}/{n}: {}", hurt(&mut rng, &lab));
        let mem = lab.memory(live);
        let mut errors = 0;
        for (at, text) in &lab.mem.files {
            match read(&mem, live, at) {
                Ok(bytes) => assert!(bytes == text.as_bytes(), "{what}: other bytes of {at}"),
                Err(_) => errors += 1,
            }
        }
        match mem.reader.read_tree(live, far()) {
            Ok(tree) => {
                let names: Vec<String> = tree.files.keys().map(ToString::to_string).collect();
                let want: Vec<&String> = lab.mem.files.keys().collect();
                assert!(names.iter().eq(want), "{what}: other files");
            }
            Err(_) => errors += 1,
        }
        match mem.reader.read_live(far()) {
            Ok(LiveRef::At(commit)) => assert_eq!(commit, live, "{what}"),
            Ok(LiveRef::Absent | LiveRef::Foreign) => {}
            Err(_) => errors += 1,
        }
        match mem.reader.history(live, &path(NODE), 5, far()) {
            Ok(read) => {
                let commits: Vec<CommitId> = read.entries.iter().map(|e| e.commit).collect();
                assert_eq!(commits, [live], "{what}");
            }
            Err(_) => errors += 1,
        }
        match mem.state.get() {
            RepoState::Ok { live: now } => assert_eq!(now, live, "{what}"),
            RepoState::Unavailable { .. } => assert!(errors > 0, "{what}"),
            RepoState::Held { .. } => panic!("{what}: a read made memory held"),
        }
        failed += usize::from(errors > 0);
    }
    assert!(failed > 0, "no damage was noticed in run {seed}");
}

#[test]
fn t160_random_damage_a() {
    damage_run(1601);
}

#[test]
fn t160_random_damage_b() {
    damage_run(1602);
}

#[test]
fn t160_random_damage_c() {
    damage_run(1603);
}
