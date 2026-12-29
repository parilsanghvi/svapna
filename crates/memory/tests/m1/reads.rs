//! What each read asks git for and what it gives (T-M1-58, 59, 67, 69, 70).

use std::collections::{BTreeMap, BTreeSet};

use svapna_memory::{CommitId, Hash, Limit, MemoryError, Oddity, RepoState, Scope};

use crate::h::*;
use crate::nodes::*;

#[test]
fn t58_the_reader_asks_by_id_only() {
    let lab = Lab::new("ids-only");
    let live = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
    let r = &mem.reader;
    let mut commits = vec![live];
    let edits: Vec<NewCommit> = (0..5)
        .map(|n| {
            let from = if n == 0 { From::At(live) } else { From::Last };
            let text = node("00000000", &format!("edit {n}"));
            NewCommit::new(from, "edit", vec![put_file("user/nodes/00000000.md", text)])
        })
        .collect();
    commits.extend(lab.import(&edits));
    for commit in &commits {
        mem.state.set(RepoState::Ok { live: *commit });
        for id_text in ["00000000", "11111111", "p8d2r7wc", "root"] {
            r.read_node(*commit, Scope::User, id(id_text), far())
                .expect("node");
        }
        r.read_tree(*commit, far()).expect("tree");
        lab.set_live(*commit);
        r.read_live(far()).expect("live");
    }
    let last = commits[5];
    let read = r.history(last, &path("user/nodes/00000000.md"), 200, far());
    assert_eq!(read.expect("history").entries.len(), 6);
    let asks = spy.asks();
    assert!(asks.len() > 100, "only {} requests", asks.len());
    for ask in &asks {
        let hex = ask
            .id
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        assert!(hex && ask.id.len() == 64, "{ask:?}");
    }
    let sessions: BTreeSet<(&str, u64)> = asks.iter().map(|a| (a.form.as_str(), a.pid)).collect();
    let forms: Vec<&str> = sessions.iter().map(|(form, _)| *form).collect();
    assert_eq!(forms, ["--batch", "--batch-check"], "one process each");
    assert_eq!(r.starts(), 2);
}

/// The objects one `read_node` asks for.
fn asked_by_read_node(mem: &Memory, spy: &Spy, commit: CommitId) -> BTreeSet<String> {
    let before = spy.asks().len();
    mem.reader
        .read_node(commit, Scope::User, id("00000000"), far())
        .expect("node");
    let asks = &spy.asks()[before..];
    asks.iter().map(|a| a.id.clone()).collect()
}

#[test]
fn t59_trees_are_kept_per_commit() {
    let lab = Lab::new("kept-trees");
    let live = lab.mem.commit;
    let other = lab.import(&[NewCommit::new(
        From::At(live),
        "edit",
        vec![put_file(
            "user/nodes/00000000.md",
            node("00000000", "changed"),
        )],
    )])[0];
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
    let blob = lab.id_at(live, "user/nodes/00000000.md").to_string();
    mem.reader.read_tree(live, far()).expect("tree");
    let asked = |commit| asked_by_read_node(&mem, &spy, commit);
    assert_eq!(asked(live), BTreeSet::from([blob]), "after read_tree");
    let trees = lab.ids(other, &["", "user", "user/nodes", "user/nodes/00000000.md"]);
    let mut want: BTreeSet<String> = trees.iter().map(Hash::to_string).collect();
    want.insert(other.to_string());
    assert!(asked(other).is_superset(&want), "a new commit's trees");
}

#[test]
fn t59_a_second_read_node_asks_for_the_blob_only() {
    let lab = Lab::new("second-read");
    let live = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
    asked_by_read_node(&mem, &spy, live);
    let blob = lab.id_at(live, "user/nodes/00000000.md").to_string();
    let again = asked_by_read_node(&mem, &spy, live);
    assert_eq!(again, BTreeSet::from([blob]));
}

#[test]
fn t67_the_hash_of_an_object() {
    let empty_blob = "473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813";
    let empty_tree = "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321";
    assert_eq!(Hash::of_object("blob", b"").to_string(), empty_blob);
    assert_eq!(Hash::of_object("tree", b"").to_string(), empty_tree);
    let lab = Lab::new("hash");
    for text in ["x\n", N_FULL] {
        let git = lab.hg_in(&["hash-object", "--stdin"], text.as_bytes());
        assert_eq!(Hash::of_object("blob", text.as_bytes()).to_string(), git);
    }
}

#[test]
fn t69_what_read_tree_gives() {
    let lab = Lab::new("read-tree");
    let live = lab.mem.commit;
    let odd = "not a node, never read";
    let out = lab.import(&[NewCommit::new(
        From::At(live),
        "outside",
        vec![
            put_file("README.md", odd),
            put_file("user/nodes/x.txt", format!("{odd} either")),
        ],
    )])[0];
    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(out), spy.located());
    let names: Vec<&str> = lab.mem.files.keys().map(String::as_str).collect();
    let want: BTreeMap<String, (Hash, Option<u64>)> = names
        .iter()
        .zip(lab.ids(live, &names))
        .map(|(name, id)| {
            let size = u64::try_from(lab.mem.files[*name].len()).expect("small");
            ((*name).to_owned(), (id, Some(size)))
        })
        .collect();
    for commit in [live, out] {
        let tree = mem.reader.read_tree(commit, far()).expect("tree");
        let files: BTreeMap<String, (Hash, Option<u64>)> = tree
            .files
            .iter()
            .map(|(path, entry)| (path.to_string(), (entry.id, entry.size)))
            .collect();
        assert_eq!(files, want);
        assert!(tree.outline.is_none() && tree.whole().is_ok());
        let mut odd: Vec<(&str, Oddity)> = tree
            .unexpected
            .iter()
            .map(|e| (e.path.as_str(), e.what))
            .collect();
        odd.sort_by_key(|(path, _)| *path);
        if commit == live {
            assert_eq!(odd, []);
        } else {
            let want = [
                ("README.md", Oddity::Path),
                ("user/nodes/x.txt", Oddity::Path),
            ];
            assert_eq!(odd, want);
        }
    }
    let odd = lab.ids(out, &["README.md", "user/nodes/x.txt"]);
    for ask in spy.asks() {
        assert!(!odd.iter().any(|id| id.to_string() == ask.id), "{ask:?}");
    }
}

#[test]
fn t70_nodes_benches_and_raw_files() {
    let lab = Lab::new("read-files");
    let live = lab.mem.commit;
    let crlf = N_MIN.replace('\n', "\r\n");
    let big = vec![b'a'; 65_537];
    let edge = vec![b'b'; 65_536];
    let out = lab.import(&[NewCommit::new(
        From::At(live),
        "outside",
        vec![
            put_file("user/nodes/p8d2r7wc.md", &crlf),
            put_file("user/nodes/00000000.md", &big),
            put_file("user/nodes/11111111.md", &edge),
        ],
    )])[0];
    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(out), spy.located());
    let r = &mem.reader;
    let pa = || project(PA);
    for (scope, name, want) in [
        (Scope::User, "p8d2r7wc", n_min()),
        (pa(), "k3m9q2xa", n_full()),
        (pa(), "zzzzzzzz", n_dream()),
    ] {
        let read = r.read_node(live, scope, id(name), far()).expect(name);
        assert_eq!(read, want);
    }
    let root = r.read_node(live, pa(), id("root"), far()).expect("root");
    assert_eq!(root.title, "Project memory");
    let bench = r.read_bench(live, pa(), id("22222222"), far());
    assert_eq!(bench.expect("bench").body, "NODE-TEXT-32 benched\n");
    let not_found = |what: &str, result: Result<_, MemoryError>, path: &str| match result {
        Err(MemoryError::NotFound { path: p }) => assert_eq!(p, path, "{what}"),
        other => panic!("{what}: {other:?}"),
    };
    let nodes = format!("projects/{PA}/nodes/22222222.md");
    let as_node = r.read_node(live, pa(), id("22222222"), far());
    not_found("a benched id", as_node, &nodes);
    let as_bench = r.read_bench(live, Scope::User, id("p8d2r7wc"), far());
    not_found("a node's id", as_bench, "user/bench/p8d2r7wc.md");
    let other = r.read_node(live, project(PB), id("root"), far());
    not_found("no such project", other, &format!("projects/{PB}/root.md"));
    let root = r.read_bench(live, pa(), id("root"), far());
    assert!(matches!(root, Err(MemoryError::InvalidPath { .. })));

    let at = n_min_path();
    let raw = r.read_blob(out, &at, far()).expect("raw bytes");
    assert_eq!(raw, crlf.as_bytes());
    match r.read_node(out, Scope::User, id("p8d2r7wc"), far()) {
        Err(MemoryError::NotCanonical { path, .. }) => assert_eq!(path, at.as_str()),
        other => panic!("a CRLF file was read: {other:?}"),
    }
    let at = path("user/nodes/11111111.md");
    assert_eq!(r.read_blob(out, &at, far()).expect("65,536 bytes"), edge);
    let at = path("user/nodes/00000000.md");
    match r.read_blob(out, &at, far()) {
        Err(MemoryError::TooLarge { path, what }) => {
            assert_eq!((path.as_str(), what), (at.as_str(), Limit::File));
        }
        other => panic!("65,537 bytes were read: {:?}", other.map(|b| b.len())),
    }
    assert!(!spy.read_content(lab.id_at(out, at.as_str())));
    assert_eq!(mem.state.get(), lab.holding(out));
}
