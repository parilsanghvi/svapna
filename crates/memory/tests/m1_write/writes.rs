//! Writes that work: what each commits, stores, runs and records (T-M1-91 to 94, 99 to 101, 105, 107 to 111).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use svapna_memory::{
    Action, Actor, Change as Edit, CommitId, MemoryError, NodeFile, RedactionValues, RefResults,
    ScopeKind, Seams, Step, Tombstone, WriteInputs, new_root,
};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

const ZERO: &str = "user/nodes/00000000.md";
const PARENT: &str = "user/nodes/p8d2r7wc.md";

/// Every file of a commit, as the test keeps it.
type Files = BTreeMap<String, Vec<u8>>;

fn mr_3_files(lab: &Lab) -> Files {
    let files = lab.mem.files.iter();
    files
        .map(|(path, text)| (path.clone(), text.clone().into_bytes()))
        .collect()
}

fn apply(files: &mut Files, changes: &[Edit]) {
    for change in changes {
        match change {
            Edit::Put { path, bytes } => {
                files.insert(path.to_string(), bytes.clone());
            }
            Edit::Remove { path } => {
                files.remove(path.as_str()).expect("the file is there");
            }
        }
    }
}

fn message(action: &str, lines: &[&str]) -> String {
    let mut text =
        format!("svapna memory: {action}\n\nSvapna-Actor: user\nSvapna-Action: {action}\n");
    for line in lines {
        text.push_str("Svapna-");
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// A write whose commit must have exactly this parent, tree, message and id.
fn exactly(
    lab: &Lab,
    mem: &OpenRepo,
    files: &mut Files,
    changes: &[Edit],
    action: Action,
    want: &str,
) -> CommitId {
    let base = mem.at();
    let commit = mem.wrote(changes, action);
    apply(files, changes);
    assert_eq!(lab.message(commit), want);
    assert_eq!(commit, own_commit(tree_id(files), Some(base), want, t0()));
    mem.assert_ok(want, commit);
    lab.assert_recorded(want, Some(commit), None);
    lab.assert_tmp_empty(want);
    commit
}

fn put_id(change: &Edit) -> svapna_memory::Hash {
    match change {
        Edit::Put { bytes, .. } => object_id("blob", bytes),
        Edit::Remove { path } => panic!("{path} is removed"),
    }
}

/// The changes that delete the node `11111111`.
fn without_one(lab: &Lab) -> [Edit; 3] {
    let (at, tomb) = ("user/nodes/11111111.md", "user/tombstones/11111111.toml");
    let node = NodeFile::parse(&path(at), lab.mem.files[at].as_bytes()).expect("the node");
    let stone = Tombstone::for_node(&node, stamp(T0_TEXT));
    let stone = stone.to_bytes(&path(tomb)).expect("a tombstone");
    let root = links(ROOT_USER, &["p8d2r7wc", "00000000"]);
    [gone(at), set(tomb, stone), set("user/root.md", root)]
}

#[test]
fn t91_a_create_with_the_scopes_first_root() {
    let lab = Lab::fresh("create");
    let mem = lab.open();
    assert_eq!(mem.at(), first_commit(t0()));
    let root = String::from_utf8(new_root(ScopeKind::User, t0())).expect("text");
    let changes = [
        set("user/root.md", links(&root, &["k3m9q2xa"])),
        set("user/nodes/k3m9q2xa.md", node("k3m9q2xa", "NODE-TEXT-40")),
    ];
    let want = message("create", &["Project: user", "Node: k3m9q2xa"]);
    let mut files = Files::new();
    let commit = exactly(&lab, &mem, &mut files, &changes, Action::Create, &want);
    let tree = lab.tree(commit);
    let paths: Vec<&str> = tree.keys().map(String::as_str).collect();
    assert_eq!(paths, ["user/nodes/k3m9q2xa.md", "user/root.md"]);
    for (path, bytes) in &files {
        assert_eq!(lab.at(commit, path), *bytes, "{path}");
    }
}

#[test]
fn t92_t93_delete_restore_relink_and_group() {
    let lab = Lab::trusted("shapes");
    let mem = lab.open();
    let mut files = mr_3_files(&lab);
    let pa_root = format!("projects/{PA}/root.md");
    let zero = lab.mem.files[ZERO].clone();
    let one = lab.mem.files["user/nodes/11111111.md"].clone();

    let linked = [
        set(PARENT, links(N_MIN, &["00000000"])),
        set(
            &pa_root,
            links(ROOT_PROJECT, &["k3m9q2xa", "zzzzzzzz", "00000000"]),
        ),
    ];
    let pa = format!("Project: {PA}");
    let want = message("relink", &[&pa, "Project: user", "Node: p8d2r7wc"]);
    exactly(&lab, &mem, &mut files, &linked, Action::Relink, &want);

    let tomb = "user/tombstones/00000000.toml";
    let parsed = NodeFile::parse(&path(ZERO), zero.as_bytes()).expect("the node");
    let stone = Tombstone::for_node(&parsed, stamp(T0_TEXT));
    let delete = [
        gone(ZERO),
        set(PARENT, N_MIN),
        set(&pa_root, project_root()),
        set("user/root.md", links(ROOT_USER, &["p8d2r7wc", "11111111"])),
        set(tomb, stone.to_bytes(&path(tomb)).expect("a tombstone")),
    ];
    let lines = [&*pa, "Project: user", "Node: 00000000", "Node: p8d2r7wc"];
    let want = message("delete", &lines);
    let deleted = exactly(&lab, &mem, &mut files, &delete, Action::Delete, &want);
    let kept = mem
        .reader
        .read_tombstones(deleted, &svapna_memory::Scope::User, far());
    let older = Tombstone::parse(&ts_1_path(), old_stone().as_bytes()).expect("a tombstone");
    assert_eq!(kept.expect("tombstones"), [stone, older]);

    let restore = [
        set(ZERO, &zero),
        set(PARENT, links(N_MIN, &["00000000"])),
        gone(tomb),
    ];
    let lines = [
        "Project: user",
        "Node: 00000000",
        "Node: p8d2r7wc",
        "Restore: 00000000",
    ];
    let want = message("restore", &lines);
    exactly(&lab, &mem, &mut files, &restore, Action::Restore, &want);

    let relink = [
        set(ZERO, links(&zero, &["11111111"])),
        set(PARENT, N_MIN),
        set("user/root.md", user_root()),
    ];
    let want = message(
        "relink",
        &["Project: user", "Node: 00000000", "Node: p8d2r7wc"],
    );
    exactly(&lab, &mem, &mut files, &relink, Action::Relink, &want);

    let before = [
        set("user/root.md", links(ROOT_USER, &["p8d2r7wc", "00000000"])),
        set(PARENT, links(N_MIN, &["11111111"])),
    ];
    let want = message("relink", &["Project: user", "Node: p8d2r7wc"]);
    let ungrouped = exactly(&lab, &mem, &mut files, &before, Action::Relink, &want);

    let heading = with_line(
        &node("55555555", "NODE-TEXT-42"),
        "kind",
        "kind = \"index\"\n",
    );
    let group = [
        set(
            "user/nodes/55555555.md",
            links(&heading, &["00000000", "11111111"]),
        ),
        set("user/root.md", links(ROOT_USER, &["p8d2r7wc", "55555555"])),
        set(PARENT, N_MIN),
    ];
    let want = message(
        "relink",
        &["Project: user", "Node: 55555555", "Node: p8d2r7wc"],
    );
    let grouped = exactly(&lab, &mem, &mut files, &group, Action::Relink, &want);
    let changed = lab.hg(&[
        "diff-tree",
        "-r",
        "--name-only",
        &ungrouped.to_string(),
        &grouped.to_string(),
    ]);
    let want = ["user/nodes/55555555.md", PARENT, "user/root.md"];
    assert_eq!(changed.lines().collect::<Vec<_>>(), want);
    assert_eq!(lab.at(grouped, "user/nodes/11111111.md"), one.as_bytes());
    lab.assert_sound("after every shape");
}

#[test]
fn t94_a_thousand_changes_are_one_commit() {
    let lab = Lab::trusted("thousand");
    let mem = lab.open();
    let mut rng = Rng::new(94);
    let alphabet: Vec<char> = "0123456789abcdefghjkmnpqrstvwxyz".chars().collect();
    let mut changes = BTreeMap::new();
    while changes.len() < 1001 {
        let id: String = (0..8).map(|_| *rng.pick(&alphabet)).collect();
        let put = set(&format!("user/bench/{id}.md"), node(&id, "NODE-TEXT-43"));
        changes.insert(id, put);
    }
    let changes: Vec<Edit> = changes.into_values().collect();
    let before = lab.objects();
    match mem.write(&changes, Action::Create) {
        Err(MemoryError::InvalidChange { .. }) => {}
        other => panic!("1,001 changes: {other:?}"),
    }
    assert_eq!(lab.objects(), before);
    let base = mem.at();
    let commit = mem.wrote(&changes[..1000], Action::Create);
    assert_eq!(lab.header(commit)[1], format!("parent {base}"));
    assert_eq!(lab.tree(commit).len(), lab.tree(base).len() + 1000);
    let nodes = lab.message(commit).matches("Svapna-Node: ").count();
    assert_eq!(nodes, 1000);
}

#[test]
fn t99_what_the_hook_sees() {
    let lab = Lab::trusted("hook-sees");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    mem.hook.take();
    let zero = node("00000000", "NODE-TEXT-44 changed");
    let new = node("33333333", "NODE-TEXT-44 new");
    let removed = "user/nodes/11111111.md";
    let [away, stone, root] = without_one(&lab);
    let changes = [set(ZERO, &zero), set(ADDED, &new), away, stone, root];
    let unchanged = lab.id_at(base, PARENT);
    let new_id = object_id("blob", new.as_bytes()).to_string();

    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let git_dir = format!("--git-dir={}", lab.repo().display());
    let problems = Arc::clone(&seen);
    let (want_zero, want_new) = (zero.clone(), new.clone());
    let missing = new_id.clone();
    mem.hook.during(move |candidate, old| {
        let mut wrong = problems.lock().expect("seen");
        let mut check = |what: &str, fine: bool| {
            if !fine {
                wrong.push(what.to_owned());
            }
        };
        for (at, want) in [(ZERO, &want_zero), (ADDED, &want_new)] {
            let at = path(at);
            let bytes = candidate.bytes(&at).expect("a put file");
            check("the put bytes", bytes == want.as_bytes());
            let entry = candidate.files()[&at];
            check("the put id", entry.id == object_id("blob", want.as_bytes()));
            check("the put size", entry.size == Some(want.len() as u64));
            let parsed = NodeFile::parse(&at, want.as_bytes()).expect("a node");
            let record = candidate.record(&at).expect("a record");
            check(
                "the put record",
                record == Some(svapna_memory::Record::Node(parsed)),
            );
        }
        let away = path(removed);
        check("the removed path", !candidate.files().contains_key(&away));
        let read = candidate.bytes(&away);
        check(
            "a read of it",
            matches!(read, Err(MemoryError::NotFound { .. })),
        );
        let old = old.expect("a base");
        check("the base has it", old.files().contains_key(&away));
        check(
            "the base's bytes",
            old.bytes(&path(ZERO)).expect("old") != want_zero.as_bytes(),
        );
        for at in candidate.files().keys() {
            candidate.bytes(at).expect("every file");
            check(
                "every record",
                candidate.record(at).expect("a record").is_some(),
            );
        }
        let mut git = std::process::Command::new(real_inner());
        let found = git.args([&git_dir, "cat-file", "-e", &missing]).output();
        check("nothing stored yet", !found.expect("git").status.success());
    });
    let values = |value: &str| WriteInputs {
        values: RedactionValues::new(vec![("KEY".to_owned(), value.to_owned())]),
        refs: Some(RefResults::default()),
    };
    let commit = mem
        .repo
        .write(&changes, base, &values("first"), Actor::User, Action::Edit)
        .expect("the write");
    assert_eq!(*seen.lock().expect("seen"), Vec::<String>::new());
    assert!(spy.read_content(unchanged), "the hook asked for it");
    let calls = mem.hook.take();
    assert_eq!(calls.len(), 1);
    let before: Vec<String> = lab.tree(base).into_keys().collect();
    let after: Vec<String> = lab.tree(commit).into_keys().collect();
    assert_eq!(calls[0].files, after);
    assert_eq!(calls[0].base.as_ref(), Some(&before));
    assert_eq!(calls[0].values, [("KEY".to_owned(), "first".to_owned())]);
    assert_eq!(calls[0].refs, Some(RefResults::default()));

    mem.hook.during(|_, _| {});
    let late = lab.mem.files[&format!("projects/{PA}/bench/22222222.md")].clone();
    let late = object_id("blob", late.as_bytes()).to_string();
    let reads = || {
        let asks = spy.asks();
        let read = asks.iter().filter(|a| a.form == "--batch" && a.id == late);
        read.count()
    };
    let already = reads();
    assert!(already > 0, "the first write's hook read it");
    let second = [set(ADDED, node("33333333", "NODE-TEXT-44 again"))];
    let inputs = WriteInputs {
        refs: None,
        ..values("second")
    };
    mem.repo
        .write(&second, commit, &inputs, Actor::User, Action::Edit)
        .expect("the second write");
    let calls = mem.hook.take();
    assert_eq!(calls[0].values, [("KEY".to_owned(), "second".to_owned())]);
    assert_eq!(calls[0].refs, None);
    assert_eq!(reads(), already, "a file the hook didn't ask for was read");
    assert_guarded(&lab, &spy, t0());
}

#[test]
fn t100_t101_t108_the_six_calls_of_a_write() {
    let lab = Lab::trusted("six");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    let zero = node("00000000", "NODE-TEXT-45 changed");
    let new = node("33333333", "NODE-TEXT-45 new");
    let removed = "user/nodes/11111111.md";
    let [away, stone, root] = without_one(&lab);
    let (stone_id, root_id) = (put_id(&stone), put_id(&root));
    let changes = [set(ZERO, &zero), away, set(ADDED, &new), stone, root];
    let commit = mem.wrote(&changes, Action::Edit);
    let calls = spy.called();
    let subs: Vec<&str> = calls.iter().map(|c| c.sub.as_str()).collect();
    let want = [
        "hash-object",
        "read-tree",
        "update-index",
        "write-tree",
        "commit-tree",
        "update-ref",
    ];
    assert_eq!(subs, want);
    assert_guarded(&lab, &spy, t0());
    let rest = |n: usize| {
        let call = &calls[n];
        let at = call.args.iter().position(|a| *a == call.sub).expect("sub");
        call.args[at + 1..].to_vec()
    };
    let (zero_id, new_id) = (
        object_id("blob", zero.as_bytes()),
        object_id("blob", new.as_bytes()),
    );

    assert_eq!(rest(0), ["-w", "--no-filters", "--stdin-paths"]);
    let listed: Vec<&str> = calls[0].stdin.lines().collect();
    assert_eq!(listed.len(), 4, "one file for each put");
    let folder = listed[0].split_once('/').expect("a folder").0;
    assert!(listed.iter().all(|l| l.starts_with(folder)), "{listed:?}");
    assert!(
        folder.starts_with("write-") && folder.len() == 22,
        "{folder}"
    );
    assert!(!lab.tmp().join(folder).exists());

    assert_eq!(rest(1), [base.to_string()]);
    let index = &calls[1].env["GIT_INDEX_FILE"];
    assert_eq!(
        *index,
        lab.tmp().join(folder).join("index").display().to_string()
    );
    assert_eq!(rest(2), ["--index-info"]);
    let zeros = "0".repeat(64);
    let info = [
        format!("100644 {zero_id}\t{ZERO}\n0 {zeros}\t{removed}\n"),
        format!("100644 {new_id}\t{ADDED}\n"),
        format!("100644 {stone_id}\tuser/tombstones/11111111.toml\n"),
        format!("100644 {root_id}\tuser/root.md\n"),
    ]
    .concat();
    assert_eq!(calls[2].stdin, info);
    assert_eq!(rest(3), Vec::<String>::new());
    for call in &calls[1..4] {
        assert_eq!(call.env.get("GIT_INDEX_FILE"), Some(index), "{}", call.sub);
    }
    for n in [0, 4, 5] {
        assert!(!calls[n].env.contains_key("GIT_INDEX_FILE"));
    }
    let tree = lab.hg(&["rev-parse", &format!("{commit}^{{tree}}")]);
    assert_eq!(rest(4), [tree, "-p".to_owned(), base.to_string()]);
    let nodes = [
        "Project: user",
        "Node: 00000000",
        "Node: 11111111",
        "Node: 33333333",
    ];
    assert_eq!(calls[4].stdin, message("edit", &nodes));
    for n in [1, 3, 5] {
        assert_eq!(calls[n].stdin, "", "{}", calls[n].sub);
    }
    let moved = ["--no-deref", "refs/heads/live"].map(str::to_owned);
    let moved = [&moved[..], &[commit.to_string(), base.to_string()]].concat();
    assert_eq!(rest(5), moved);
    let stored = lab.tree(commit);
    assert_eq!(stored[ZERO], format!("100644 blob {zero_id}"));
    assert_eq!(stored[ADDED], format!("100644 blob {new_id}"));

    spy.forget();
    mem.hook.stub();
    let only = [gone(ADDED)];
    let commit = mem.wrote(&only, Action::Delete);
    assert_eq!(spy.subs(), want[1..]);
    assert_eq!(spy.called().len(), 5);
    assert!(!lab.tree(commit).contains_key(ADDED));

    spy.forget();
    mem.reader.check_live(far()).expect("check_live");
    mem.reader.read_tree(commit, far()).expect("tree");
    mem.reader
        .read_blob(commit, &path(ZERO), far())
        .expect("blob");
    assert_eq!(spy.called().len(), 0, "a check and reads start nothing");
    assert_eq!(mem.reader.starts(), 2, "the two processes of the start");
}

#[test]
fn t105_what_a_queued_write_waits_for() {
    let lab = Lab::trusted("queued");
    let gate = Gate::default();
    let mem = lab.opening().seams(gate.after(Step::LastRecorded)).open();
    let base = mem.at();
    let queued = Mutex::new(false);
    let (mem, queued) = (&mem, &queued);
    thread::scope(|s| {
        let first = s.spawn(move || mem.write_on(base, &one("NODE-TEXT-46 a"), Action::Create));
        gate.wait();
        let done = commit_id(&lab.hg(&["rev-parse", "refs/heads/live"]));
        lab.assert_recorded("after step 13", Some(done), None);
        let second = s.spawn(move || {
            let made = mem.write_on(done, &one("NODE-TEXT-46 b"), Action::Edit);
            *queued.lock().expect("queued") = true;
            made
        });
        thread::sleep(Duration::from_millis(200));
        assert!(!*queued.lock().expect("queued"), "the lock is still held");
        assert_eq!(lab.live(), done);
        gate.open();
        assert_eq!(first.join().expect("join").expect("the first"), done);
        let second = second.join().expect("join").expect("the second");
        assert_eq!(lab.header(second)[1], format!("parent {done}"));
        mem.assert_ok("after both", second);
    });
}

#[test]
fn t107_two_writes_at_once_are_serialised() {
    let lab = Lab::trusted("race");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    let texts = ["NODE-TEXT-47 a", "NODE-TEXT-47 b"];
    let made: Vec<Result<CommitId, MemoryError>> = thread::scope(|s| {
        let mem = &mem;
        let running: Vec<_> = texts
            .iter()
            .map(|text| s.spawn(move || mem.write_on(base, &one(text), Action::Create)))
            .collect();
        let ended = running.into_iter().map(|t| t.join().expect("join"));
        ended.collect()
    });
    let won: Vec<CommitId> = made
        .iter()
        .filter_map(|m| m.as_ref().ok().copied())
        .collect();
    assert_eq!(won.len(), 1, "{made:?}");
    let lost = made.iter().find_map(|m| m.as_ref().err()).expect("a loser");
    assert!(
        matches!(lost, MemoryError::StaleBase { live } if *live == won[0]),
        "{lost:?}"
    );
    assert_eq!(spy.called().len(), 6, "the loser starts nothing");
    let again = mem.write_on(won[0], &one("NODE-TEXT-47 c"), Action::Edit);
    mem.assert_ok("the retry", again.expect("the retry"));
}

#[test]
fn t109_the_bytes_are_kept_as_given() {
    let lab = Lab::trusted("bytes");
    let mem = lab.open();
    let old = with_line(
        &node("33333333", "NODE-TEXT-48"),
        "updated",
        "updated = \"2026-12-18T09:00:00Z\"\n",
    );
    let old = with_line(&old, "created", "created = \"2026-12-18T09:00:00Z\"\n");
    assert!(old.contains("protected = false\n"));
    let commit = mem.wrote(&[set(ADDED, &old)], Action::Create);
    assert_eq!(lab.at(commit, ADDED), old.as_bytes());
    let root = with_line(ROOT_USER, "protected", "protected = true\n");
    match mem.write(&[set("user/root.md", root)], Action::Edit) {
        Err(MemoryError::NotCanonical { path, .. }) => assert_eq!(path, "user/root.md"),
        other => panic!("a protected root: {other:?}"),
    }
    mem.assert_ok("after the refusal", commit);
}

/// The ids T-M1-110's scenario makes, each also counted by the test from the spec's bytes.
const GOLD: [&str; 7] = [
    "65ccd176da1f5f353bcefea23040d64c42ebc80b91d9bb5a831dac6929501783",
    "6bae0aec2d6db866331bf2a1051bf97a8c3b8fd1c43b11cf91e18563543f2643",
    "5d6c7d0837287537e713cb9dbbe739a371111e47fec3e105e79de0983a42ee88",
    "dcc9235fd99387f86493677973c662b492d6ba2afd1d2fce8bd5cbf50b5b1b89",
    "9f37cf87e8dee4c334d25f481f9d7b06a141db3f78f3385731e7d7526ffd4031",
    "29ca871b4ddcc5babfc3f99bb31d955b71afd87ae6daa10f0694c9d7f6f85221",
    "9b1a8f46c2d7f72d41b99b28cf07658cb67f610a9276b06ebe380a6598ace1e5",
];

#[test]
fn t110_golden_commit_ids() {
    let lab = Lab::fresh("golden");
    let mem = lab.opening().stub().open();
    let root = links(ROOT_USER, &["00000000"]);
    let first = node("00000000", "NODE-TEXT-49 first");
    let tomb = "user/tombstones/00000000.toml";
    let edited = node("00000000", "NODE-TEXT-49 edited");
    let pinned = with_line(&edited, "pinned", "pinned = true\n");
    let parsed = NodeFile::parse(&path(ZERO), pinned.as_bytes()).expect("the node");
    let stone = Tombstone::for_node(&parsed, stamp(T0_TEXT));
    let stone = stone.to_bytes(&path(tomb)).expect("a tombstone");
    let user = "Project: user";
    let zero = "Node: 00000000";
    let steps: [(Action, Vec<Edit>, Vec<&str>); 6] = [
        (
            Action::Create,
            vec![set("user/root.md", &root), set(ZERO, &first)],
            vec![user, zero],
        ),
        (Action::Edit, vec![set(ZERO, &edited)], vec![user, zero]),
        (Action::Pin, vec![set(ZERO, &pinned)], vec![user, zero]),
        (
            Action::Relink,
            vec![set("user/root.md", ROOT_USER)],
            vec![user],
        ),
        (
            Action::Delete,
            vec![gone(ZERO), set(tomb, stone)],
            vec![user, zero],
        ),
        (
            Action::Restore,
            vec![set(ZERO, &pinned), set("user/root.md", &root), gone(tomb)],
            vec![user, zero, "Restore: 00000000"],
        ),
    ];
    let mut made = vec![mem.at()];
    assert_eq!(made[0], first_commit(t0()));
    let mut files = Files::new();
    for (n, (action, changes, lines)) in steps.iter().enumerate() {
        let at = Duration::from_secs(60 * (n as u64 + 1));
        mem.clock.at(at);
        apply(&mut files, changes);
        let want = message(action.as_str(), lines);
        let commit = mem.wrote(changes, *action);
        assert_eq!(lab.message(commit), want);
        let counted = own_commit(tree_id(&files), made.last().copied(), &want, t0() + at);
        assert_eq!(commit, counted, "{want}");
        made.push(commit);
    }
    let made: Vec<String> = made.iter().map(ToString::to_string).collect();
    assert_eq!(made, GOLD);
}

#[test]
fn t111_how_long_a_write_takes() {
    let lab = Lab::trusted("timed");
    let mut rng = Rng::new(111);
    let nodes = (0..500).map(|n| {
        let id = format!("{n:03}{}", ["aaaaa", "bbbbb"][rng.below(2)]);
        put_file(&format!("user/bench/{id}.md"), node(&id, "NODE-TEXT-50"))
    });
    let commit = NewCommit::new(From::At(lab.mem.commit), "500 nodes", nodes.collect());
    let commit = lab.import(&[commit])[0];
    lab.set_live(commit);
    lab.record(Some(commit), None);
    let mem = lab.open();
    let mut medians = Vec::new();
    for run in 0..5 {
        let mut took: Vec<Duration> = (0..10)
            .map(|n| {
                let changes = three(&format!("NODE-TEXT-50 {run} {n}"));
                let base = mem.at();
                let start = Instant::now();
                mem.write_on(base, &changes, Action::Edit).expect("a write");
                start.elapsed()
            })
            .collect();
        took.sort();
        medians.push(took[5]);
    }
    let best = *medians.iter().min().expect("five runs");
    println!("the medians of five runs of ten writes: {medians:?}");
    assert!(best < Duration::from_secs(2), "{medians:?}");
}
