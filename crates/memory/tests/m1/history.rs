//! `history`: its call, its entries and its deadline (T-M1-74 to 76, 185, 186).

use std::sync::Arc;
use std::time::Duration;

use svapna_memory::{
    Action, Actor, CommitId, EntryState, History, HistoryEntry, MemoryPath, RepoState, Scope,
};
use svapna_store::SystemClock;
use svapna_store::git::modes::{Access, GuardedCall, GuardedGit};

use crate::h::*;
use crate::nodes::*;

const NODE: &str = "user/nodes/00000000.md";

/// svapna's message for a change to [`NODE`].
fn message(action: &str) -> String {
    format!(
        "svapna memory: {action}\n\nSvapna-Actor: user\nSvapna-Action: {action}\nSvapna-Project: user\nSvapna-Node: 00000000\n"
    )
}

/// svapna's message for an acknowledge of `tip`, whose range began at `from`.
fn acknowledge(tip: CommitId, from: Option<CommitId>) -> String {
    let from = from.map_or(String::new(), |id| format!("Svapna-Outside-From: {id}\n"));
    format!(
        "svapna memory: acknowledge\n\nSvapna-Actor: user\nSvapna-Action: acknowledge\nSvapna-Project: user\nSvapna-Acknowledged: {tip}\n{from}"
    )
}

/// `n` edits on MR-3, oldest first.
fn edits(lab: &Lab, n: usize) -> Vec<CommitId> {
    let commits: Vec<NewCommit> = (0..n)
        .map(|n| {
            let from = if n == 0 {
                From::At(lab.mem.commit)
            } else {
                From::Last
            };
            let change = put_file(NODE, node("00000000", &format!("version {n}")));
            NewCommit::new(from, message("edit"), vec![change])
        })
        .collect();
    lab.import(&commits)
}

fn history(mem: &Memory, commit: CommitId, max: usize) -> History {
    mem.reader
        .history(commit, &path(NODE), max, far())
        .expect("history")
}

fn commits(read: &History) -> Vec<CommitId> {
    read.entries.iter().map(|e| e.commit).collect()
}

fn newest_first(made: &[CommitId]) -> Vec<CommitId> {
    made.iter().rev().copied().collect()
}

/// The state, and whether it is outside and has a time and trailers.
fn shape(entry: &HistoryEntry) -> (EntryState, bool, bool, bool) {
    let trailers = entry.trailers.is_some();
    (entry.state, entry.outside, entry.time.is_some(), trailers)
}

#[test]
fn t74_the_call_and_its_cap() {
    let lab = Lab::new("history");
    let made = edits(&lab, 250);
    let last = made[249];
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live: last }, spy.located());
    let want: Vec<CommitId> = newest_first(&made)[..200].to_vec();
    for max in [200, 201] {
        let read = history(&mem, last, max);
        assert_eq!((commits(&read), read.cut), (want.clone(), false), "{max}");
        let mut before = None;
        for entry in &read.entries {
            assert_eq!(shape(entry), (EntryState::Present, false, true, true));
            let trailers = entry.trailers.as_ref().expect("trailers");
            assert_eq!(
                (trailers.actor, trailers.action),
                (Actor::User, Action::Edit)
            );
            assert_eq!(trailers.scopes, [Scope::User]);
            assert_eq!(trailers.nodes, [id("00000000")]);
            assert!(before.is_none_or(|t| entry.time < t), "newest first");
            before = Some(entry.time);
        }
    }
    let lists: Vec<Vec<String>> = spy
        .calls()
        .into_iter()
        .filter(|(sub, _)| sub == "rev-list")
        .map(|(_, args)| args)
        .collect();
    let commit = last.to_string();
    let tail = [
        "rev-list",
        "--max-count=200",
        "--end-of-options",
        &commit,
        "--",
        NODE,
    ];
    assert_eq!(lists.len(), 2, "one call each");
    for args in lists {
        assert!(args.ends_with(&tail.map(str::to_owned)), "{args:?}");
    }
    let refused = [
        "--all",
        ":(glob)**",
        "user/nodes/*.md",
        "README.md",
        "user/nodes/../x.md",
    ];
    for text in refused {
        assert!(MemoryPath::parse(text).is_err(), "{text}");
    }
    let git = GuardedGit::new(Some(real_git()), lab.home.clone(), Arc::new(SystemClock));
    let listed = |path: &str| {
        let args = ["rev-list", "--max-count=5", "--end-of-options", &commit];
        let call = GuardedCall::new(args.into_iter().chain(["--", path]));
        let out = git.memory(Access::Shared, call).expect("rev-list");
        out.text().lines().count()
    };
    assert_eq!(listed(NODE), 5);
    for text in refused {
        assert_eq!(listed(text), 0, "{text} is only a name to git");
    }
}

#[test]
fn t75_outside_ranges() {
    let lab = Lab::new("outside-ranges");
    let live = lab.mem.commit;
    let own = edits(&lab, 1)[0];
    let forged = message("edit").replace("00000000", "zzzzzzzz");
    let change = |text: &str| vec![put_file(NODE, node("00000000", text))];
    let tip = lab.import(&[
        NewCommit::new(
            From::At(own),
            vec![b'm'; 1024 * 1024],
            change("a long message"),
        ),
        NewCommit::new(
            From::Last,
            forged,
            change("svapna's own message, from outside"),
        ),
    ]);
    let noted = lab.import(&[
        NewCommit::new(From::At(tip[1]), acknowledge(tip[1], Some(own)), Vec::new()),
        NewCommit::new(From::Last, message("edit"), change("after the acknowledge")),
    ]);
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live: noted[1] }, spy.located());
    let read = history(&mem, noted[1], 200);
    assert_eq!(commits(&read), [noted[1], tip[1], tip[0], own, live]);
    let shapes: Vec<_> = read.entries.iter().map(shape).collect();
    let present = EntryState::Present;
    assert_eq!(
        shapes,
        [
            (present, false, true, true),
            (present, true, true, false),
            (EntryState::Unreadable, true, false, false),
            (present, false, true, true),
            (present, false, true, false),
        ]
    );
    assert!(!spy.read_content(tip[0].0), "1 MiB is over the cap");
    assert!(!format!("{read:?}").contains("zzzzzzzz"));

    let whole = lab.import(&[NewCommit::new(
        From::At(tip[1]),
        acknowledge(tip[1], None),
        change("nothing was trusted before"),
    )])[0];
    let mem = lab.memory(whole);
    let read = history(&mem, whole, 200);
    let outside: Vec<bool> = read.entries.iter().map(|e| e.outside).collect();
    assert_eq!(outside, [false, true, true, true, true]);
}

#[test]
fn t185_each_entry_s_state() {
    let lab = Lab::new("states");
    let live = lab.mem.commit;
    let good = |text: &str| vec![put_file(NODE, node("00000000", text))];
    let gone = || vec![Change::Remove(NODE.to_owned())];
    let file = node("00000000", "x");
    let own = lab.import(&[
        NewCommit::new(From::At(live), message("edit"), good("an edit")),
        NewCommit::new(From::Last, message("delete"), gone()),
        NewCommit::new(From::Last, message("restore"), good("back")),
    ]);
    let odd = lab.import(&[
        NewCommit::new(
            From::At(own[2]),
            "a large file",
            vec![put_file(NODE, vec![b'a'; 65_537])],
        ),
        NewCommit::new(
            From::Last,
            "not canonical",
            vec![put_file(NODE, file.replace("kind = ", "kind  = "))],
        ),
        NewCommit::new(
            From::Last,
            "a newer format",
            vec![put_file(NODE, file.replace("v = 1", "v = 2"))],
        ),
        NewCommit::new(From::Last, "removed", gone()),
    ]);
    let blob = lab.object("blob", file.as_bytes());
    let mut nodes = tree_bytes(&[("100644", b"00000000.md", blob)]);
    for n in 0..2200 {
        let name = format!("x{n:05}{}", "n".repeat(4000));
        nodes.extend(tree_bytes(&[("100644", name.as_bytes(), blob)]));
    }
    assert!(nodes.len() > 8 * 1024 * 1024);
    let nodes = lab.object("tree", &nodes);
    let user = lab.raw_tree(&[("40000", b"nodes", nodes)]);
    let root = lab.raw_tree(&[("40000", b"user", user)]);
    let wide = lab.raw_commit(root, &[odd[3]], b"a wide folder");
    let narrow = vec![
        Change::Remove("user/nodes".to_owned()),
        put_file(NODE, node("00000000", "a long message")),
    ];
    let end = lab.import(&[
        NewCommit::new(From::At(wide), vec![b'm'; 65_536], narrow),
        NewCommit::new(From::Last, "clean", good("clean")),
    ]);
    let noted = lab.import(&[NewCommit::new(
        From::At(end[1]),
        acknowledge(end[1], Some(own[2])),
        Vec::new(),
    )])[0];

    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live: noted }, spy.located());
    let read = history(&mem, noted, 200);
    let (present, removed, unreadable) = (
        EntryState::Present,
        EntryState::Removed,
        EntryState::Unreadable,
    );
    let want = [
        (end[1], (present, true, true, false)),
        (end[0], (unreadable, true, false, false)),
        (wide, (unreadable, true, true, false)),
        (odd[3], (removed, true, true, false)),
        (odd[2], (unreadable, true, true, false)),
        (odd[1], (unreadable, true, true, false)),
        (odd[0], (unreadable, true, true, false)),
        (own[2], (present, false, true, true)),
        (own[1], (removed, false, true, true)),
        (own[0], (present, false, true, true)),
        (live, (present, false, true, false)),
    ];
    let got: Vec<_> = read.entries.iter().map(|e| (e.commit, shape(e))).collect();
    assert_eq!(got, want);
    assert!(!read.cut);
    for (what, id) in [
        ("the file", lab.id_at(odd[0], NODE)),
        ("the folder", nodes),
        ("the commit", end[0].0),
    ] {
        assert!(!spy.read_content(id), "{what} is over its cap");
    }
    let last = mem
        .reader
        .read_node(noted, Scope::User, id("00000000"), far());
    assert_eq!(last.expect("the last version").body, "clean\n");
    assert_eq!(mem.state.get(), RepoState::Ok { live: noted });
}

#[test]
fn t76_history_while_held() {
    let lab = Lab::new("history-held");
    let own = edits(&lab, 2);
    let change = put_file(NODE, node("00000000", "outside"));
    let out = lab.import(&[NewCommit::new(From::At(own[1]), "outside", vec![change])])[0];
    lab.set_live(out);
    let mut lab = lab;
    lab.mem.commit = own[1];
    let mem = lab.held(out);
    let trusted = mem.reader.trusted_commit(far()).expect("held");
    assert_eq!(trusted, Some(own[1]));
    let read = history(&mem, own[1], 200);
    assert_eq!(commits(&read)[..2], [own[1], own[0]]);
    assert!(!commits(&read).contains(&out));
    assert!(read.entries.iter().all(|e| !e.outside));
    let read = history(&mem, out, 200);
    assert!(
        read.entries
            .iter()
            .all(|e| e.outside && e.trailers.is_none())
    );
}

#[test]
fn t186_a_history_cut_by_its_deadline() {
    let lab = Lab::new("history-cut");
    let mut made = vec![lab.mem.commit];
    made.extend(edits(&lab, 9));
    let all = newest_first(&made);
    let last = all[0];
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live: last }, spy.located());
    let assert_whole = |what: &str| {
        let read = history(&mem, last, 200);
        assert_eq!((commits(&read), read.cut), (all.clone(), false), "{what}");
    };
    assert_whole("before");
    let get = |ms| mem.reader.history(last, &path(NODE), 200, within(ms));

    // A slow machine may not reach the held answer in time, so it gets longer.
    let blob = lab.id_at(all[3], NODE);
    let cut = [2000, 4000, 8000].into_iter().find_map(|ms| {
        let hold = spy.hold(blob);
        let read = get(ms);
        let reached = hold.reached();
        hold.release();
        reached.then_some(read)
    });
    let read = cut.expect("the fourth version was never asked for");
    let read = read.expect("the first three");
    assert_eq!((commits(&read), read.cut), (all[..3].to_vec(), true));
    let present = (EntryState::Present, false, true, true);
    assert!(read.entries.iter().all(|e| shape(e) == present));
    assert_whole("after a cut");

    let hold = spy.hold(last.0);
    assert_not_now("the first commit is held", &get(700));
    hold.release();
    assert_whole("after a held commit");

    spy.rule("hang", "rev-list".into());
    let start = std::time::Instant::now();
    assert_not_now("the list never comes", &get(700));
    assert!(start.elapsed() < Duration::from_secs(30));
    spy.rule("hang", serde_json::Value::Null);
    assert_whole("after a list that hung");

    let read = history(&mem, last, 5);
    assert_eq!((commits(&read), read.cut), (all[..5].to_vec(), false));
    assert_eq!(mem.reader.starts(), 2, "no give-up ended a process");
    assert_eq!(mem.state.get(), RepoState::Ok { live: last });
}
