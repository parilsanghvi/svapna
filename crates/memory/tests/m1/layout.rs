//! Paths in svapna home and in the tree, the ids and refs, and the repo's config (T-M1-29 to 33, 35, 156).

use svapna_memory::layout::{KEPT_REFS, LIVE_REF, REJECTED_REFS, ZERO_ID};
use svapna_memory::{
    CommitId, LiveRef, MemoryError, MemoryPath, NodeId, Oddity, PathKind, RepoState, Scope, Tree,
    Unreadable,
};
use svapna_store::git::modes::{GitMode, GlobalConfig};
use svapna_store::layout::{
    MEMORY_CONFIG, memory_broken_dir, memory_git_dir, memory_init_dir, memory_state_path,
    memory_tmp_dir,
};

use crate::h::*;
use crate::nodes::*;

const CONFIG: &str = include_str!("gold/config.txt");

#[test]
fn t29_paths_in_svapna_home() {
    let lab = Lab::new("paths");
    for home in [lab.home.clone(), lab.dir.join("hôme dir")] {
        assert_eq!(memory_git_dir(&home), home.join("memory.git"));
        assert_eq!(memory_state_path(&home), home.join("memory.state.json"));
        assert_eq!(memory_tmp_dir(&home), home.join("memory-tmp"));
        assert_eq!(
            memory_init_dir(&home, 0xab),
            home.join("memory.git.init-00000000000000ab")
        );
        for (repeat, suffix) in [(1, ""), (2, "-2"), (3, "-3")] {
            let name = format!("memory.broken-20261218T100000Z{suffix}");
            assert_eq!(memory_broken_dir(&home, t0(), repeat), home.join(name));
        }
    }
}

/// Every form L2 allows, for the user and one project.
fn every_form() -> Vec<(String, PathKind)> {
    ["user".to_owned(), format!("projects/{PA}")]
        .iter()
        .flat_map(|scope| {
            [
                (format!("{scope}/root.md"), PathKind::Root),
                (format!("{scope}/nodes/k3m9q2xa.md"), PathKind::Node),
                (format!("{scope}/bench/p8d2r7wc.md"), PathKind::Bench),
                (
                    format!("{scope}/tombstones/t5v6w7y8.toml"),
                    PathKind::Tombstone,
                ),
            ]
        })
        .collect()
}

#[test]
fn t30_every_allowed_path() {
    let lab = Lab::new("allowed");
    let forms = every_form();
    let files: Vec<(&str, &[u8])> = forms
        .iter()
        .map(|(p, _)| (p.as_str(), p.as_bytes()))
        .collect();
    let commit = lab.commit(&[], "every form", &files);
    let empty = lab.commit(&[], "nothing", &[]);
    let mem = lab.held(commit);
    let tree = mem.reader.read_tree(commit, far()).expect("tree");
    assert!(tree.unexpected.is_empty() && tree.outline.is_none());
    let names: Vec<&str> = files.iter().map(|(p, _)| *p).collect();
    let ids = lab.ids(commit, &names);
    assert_eq!(tree.files.len(), forms.len());
    for ((name, kind), id) in forms.iter().zip(ids) {
        let path = path(name);
        let project = name.starts_with("projects/");
        let scope = if project { project_a() } else { Scope::User };
        assert_eq!((path.kind(), path.scope()), (*kind, &scope), "{name}");
        assert_eq!((path.as_str(), path.to_string()), (&**name, name.clone()));
        let entry = tree.files.get(&path).expect(name);
        let size = u64::try_from(name.len()).expect("small");
        assert_eq!((entry.id, entry.size), (id, Some(size)), "{name}");
        let bytes = mem.reader.read_blob(commit, &path, far()).expect(name);
        assert_eq!(bytes, name.as_bytes());
    }
    let tree = mem.reader.read_tree(empty, far()).expect("tree");
    assert_eq!(*tree, Tree::default());
}

fn project_a() -> Scope {
    project(PA)
}

/// One entry L2 refuses, as a file's path; the entry reported, and why.
fn refused_files() -> Vec<(String, String, Oddity)> {
    let upper = PA.to_uppercase();
    let bare = PA.replace('-', "");
    let mut rows: Vec<(String, String, Oddity)> = [
        "user/nodes/x.txt",
        "user/nodes/root.md",
        "user/nodes/ABCDEFGH.md",
        "user/nodes/abcdefgi.md",
        "user/nodes/k3m9q2x.md",
        "user/Root.md",
        "user/root.toml",
        "user/tombstones/t5v6w7y8.md",
        "user/tombstones/root.toml",
        "user/bench/p8d2r7wc.toml",
        "user/bench/root.md",
        "README.md",
        "root.md",
        "projects/root.md",
    ]
    .iter()
    .map(|p| ((*p).to_owned(), (*p).to_owned(), Oddity::Path))
    .collect();
    for (file, entry) in [
        (
            "projects/not-a-uuid/root.md".to_owned(),
            "projects/not-a-uuid".to_owned(),
        ),
        (
            format!("projects/{upper}/root.md"),
            format!("projects/{upper}"),
        ),
        (
            format!("projects/{bare}/root.md"),
            format!("projects/{bare}"),
        ),
        (format!("Projects/{PA}/root.md"), "Projects".to_owned()),
        ("user/Nodes/k3m9q2xa.md".to_owned(), "user/Nodes".to_owned()),
        (
            format!("projects/{PA}/nodes/x/k3m9q2xa.md"),
            format!("projects/{PA}/nodes/x"),
        ),
    ] {
        rows.push((file, entry, Oddity::Path));
    }
    rows.push((
        "user/nodes/k3m9q2xa.md/x".to_owned(),
        "user/nodes/k3m9q2xa.md".to_owned(),
        Oddity::Mode,
    ));
    rows
}

#[test]
fn t31_refused_paths_and_modes_in_an_outside_commit() {
    let lab = Lab::new("refused");
    let good = ("user/nodes/p8d2r7wc.md", N_MIN);
    let commit = |change| {
        NewCommit::new(
            From::Nothing,
            "a row",
            vec![put_file(good.0, good.1), change],
        )
    };
    let mut rows = refused_files();
    let mut commits: Vec<NewCommit> = rows
        .iter()
        .enumerate()
        .map(|(n, (file, _, _))| commit(put_file(file, format!("odd {n}"))))
        .collect();
    let odd = lab.object("blob", b"an entry of another mode");
    let entry = "user/nodes/k3m9q2xa.md";
    for (mode, id) in [
        ("100755", odd),
        ("120000", odd),
        ("160000", lab.mem.commit.0),
    ] {
        commits.push(commit(Change::Entry(
            mode,
            entry.to_owned(),
            id.to_string(),
        )));
        rows.push((format!("{entry} {mode}"), entry.to_owned(), Oddity::Mode));
    }
    let made = lab.import(&commits);

    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(made[0]), spy.located());
    let mut unread = Vec::new();
    for ((what, entry, why), commit) in rows.iter().zip(&made) {
        mem.state.set(lab.holding(*commit));
        let tree = mem.reader.read_tree(*commit, far()).expect(what);
        let found: Vec<(&str, Oddity)> = tree
            .unexpected
            .iter()
            .map(|e| (e.path.as_str(), e.what))
            .collect();
        assert_eq!(found, vec![(entry.as_str(), *why)], "{what}");
        assert_eq!(tree.files.len(), 1, "{what}");
        assert!(tree.files.contains_key(&path(good.0)), "{what}");
        if !what.ends_with("160000") {
            unread.push(lab.id_at(*commit, entry).to_string());
        }
    }
    let empty = lab.object("tree", b"");
    let user = lab.raw_tree(&[("40000", b"nodes", empty)]);
    let root = lab.raw_tree(&[("40000", b"user", user)]);
    let hollow = lab.raw_commit(root, &[], b"an empty folder");
    let tree = mem.reader.read_tree(hollow, far()).expect("tree");
    assert_eq!(
        tree.unexpected
            .iter()
            .map(|e| (e.path.as_str(), e.what))
            .collect::<Vec<_>>(),
        vec![("user/nodes", Oddity::EmptyFolder)]
    );
    for ask in spy.asks() {
        assert!(!unread.contains(&ask.id), "a refused entry was asked for");
    }
}

/// L2's grammar, written from the spec.
fn allowed(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let uuid = |s: &str| {
        s.len() == 36
            && s.char_indices().all(|(n, c)| match n {
                8 | 13 | 18 | 23 => c == '-',
                _ => matches!(c, '0'..='9' | 'a'..='f'),
            })
    };
    let rest = match parts.as_slice() {
        ["user", rest @ ..] => rest,
        ["projects", pid, rest @ ..] if uuid(pid) => rest,
        _ => return false,
    };
    let id = |file: &str, end: &str| {
        file.strip_suffix(end).is_some_and(|stem| {
            stem.len() == 8
                && stem
                    .chars()
                    .all(|c| matches!(c, '0'..='9' | 'a'..='z') && !"ilou".contains(c))
        })
    };
    match rest {
        ["root.md"] => true,
        ["nodes" | "bench", file] => id(file, ".md"),
        ["tombstones", file] => id(file, ".toml"),
        _ => false,
    }
}

#[test]
fn t31_paths_match_the_grammar() {
    for (file, _) in every_form() {
        assert!(allowed(&file) && MemoryPath::parse(&file).is_ok(), "{file}");
    }
    for (file, _, _) in refused_files() {
        match MemoryPath::parse(&file) {
            Err(MemoryError::InvalidPath { path }) => assert_eq!(path, file),
            other => panic!("{file}: {other:?}"),
        }
    }
    let upper = PA.to_uppercase();
    let parts = [
        "user",
        "projects",
        PA,
        PB,
        &upper,
        "nodes",
        "bench",
        "tombstones",
        "root.md",
        "k3m9q2xa.md",
        "k3m9q2xa.toml",
        "k3m9q2xi.md",
        "root.toml",
        "",
        ".",
        "..",
        "User",
    ];
    let mut rng = Rng::new(31);
    let mut accepted = 0;
    for _ in 0..20_000 {
        let n = 1 + rng.below(5);
        let mut path: Vec<&str> = (0..n).map(|_| *rng.pick(&parts)).collect();
        if rng.flag() {
            path.splice(
                0..0,
                if rng.flag() {
                    vec!["user"]
                } else {
                    vec!["projects", PA]
                },
            );
        }
        let mut text = path.join("/");
        if rng.below(4) == 0 && !text.is_empty() {
            let at = rng.below(text.len());
            text.insert(at, *rng.pick(&['/', '\\', 'a', 'A', ' ', '\0', '.', '0']));
        }
        let ours = MemoryPath::parse(&text).is_ok();
        assert_eq!(ours, allowed(&text), "{text:?}");
        accepted += usize::from(ours);
    }
    assert!(accepted > 100, "only {accepted} paths were allowed");
    for _ in 0..1000 {
        let n = rng.below(40);
        let text = String::from_utf8_lossy(&rng.bytes(n)).into_owned();
        assert_eq!(MemoryPath::parse(&text).is_ok(), allowed(&text), "{text:?}");
    }
}

#[test]
fn t32_refs_and_the_zero_id() {
    assert_eq!(LIVE_REF, "refs/heads/live");
    assert_eq!(KEPT_REFS, "refs/svapna/kept/");
    assert_eq!(REJECTED_REFS, "refs/svapna/rejected/");
    assert_eq!(ZERO_ID, "0".repeat(64));
}

#[test]
fn t33_a_changed_config_is_written_again_before_a_read() {
    assert_eq!(MEMORY_CONFIG, CONFIG);
    let lab = Lab::new("config");
    let live = lab.mem.commit;
    let config = lab.repo().join("config");
    let changed = format!("{CONFIG}[user]\n\tname = x\n");
    let mem = lab.memory(live);
    let at = path("user/nodes/p8d2r7wc.md");
    for what in ["read_blob", "read_live", "history"] {
        mem.reader.stop();
        put(&config, &changed);
        let ((), lines) = log_lines(|| match what {
            "read_blob" => {
                let bytes = mem.reader.read_blob(live, &at, far()).expect(what);
                assert_eq!(bytes, N_MIN.as_bytes());
            }
            "read_live" => {
                let read = mem.reader.read_live(far()).expect(what);
                assert_eq!(read, LiveRef::At(live));
            }
            _ => {
                mem.reader.read_tree(live, far()).expect("tree");
                put(&config, &changed);
                let read = mem.reader.history(live, &at, 5, far()).expect(what);
                assert_eq!(read.entries.len(), 1);
            }
        });
        let now = std::fs::read_to_string(&config).expect("config");
        assert_eq!(now, CONFIG, "{what}");
        let rewrites = lines.iter().filter(|l| l.contains("config")).count();
        assert_eq!(
            rewrites,
            if what == "history" { 2 } else { 1 },
            "{what}: {lines:?}"
        );
    }
    assert_eq!(mem.state.get(), RepoState::Ok { live });
}

#[test]
fn t35_reads_change_nothing() {
    let lab = Lab::new("untouched");
    let live = lab.mem.commit;
    let before = snap(&lab.home);
    let victim = snap(&lab.victim());
    let spy = lab.spy();
    let mem = lab.memory_on(RepoState::Ok { live }, spy.located());
    let r = &mem.reader;
    assert_eq!(r.starts(), 0, "no process before the first read");
    r.read_tree(live, far()).expect("tree");
    r.read_node(live, project_a(), id("k3m9q2xa"), far())
        .expect("node");
    r.read_bench(live, project_a(), id("22222222"), far())
        .expect("bench");
    r.read_tombstones(live, &Scope::User, far())
        .expect("tombstones");
    r.history(live, &n_min_path(), 200, far()).expect("history");
    r.read_live(far()).expect("live");
    r.new_id(live, far()).expect("id");
    r.stop();
    assert_eq!(snap(&lab.home), before);
    assert_eq!(snap(&lab.victim()), victim);
    let calls = spy.calls();
    assert_eq!(calls.len(), 3, "two sessions and one list: {calls:?}");
    let git_dir = format!("--git-dir={}", lab.repo().display());
    for (sub, args) in calls {
        assert!(["cat-file", "rev-list"].contains(&sub.as_str()), "{sub}");
        assert!(args.contains(&git_dir), "{args:?}");
        for word in ["--work-tree", "live", "gc.recentObjectsHook"] {
            assert!(!args.iter().any(|a| a.starts_with(word)), "{args:?}");
        }
    }
}

#[test]
fn t156_types() {
    assert_eq!(
        CommitId::parse(H2).map(|c| c.to_string()),
        Some(H2.to_owned())
    );
    let long = format!("{H2}0");
    for bad in [
        "",
        &H2[1..],
        &long,
        &H2.to_uppercase(),
        &H2.replace('a', "g"),
        "live",
        &format!(" {}", &H2[1..]),
    ] {
        assert!(CommitId::parse(bad).is_none(), "{bad:?}");
    }
    assert!(NodeId::parse("root").is_some_and(|id| id.is_root()));
    assert!(NodeId::parse("k3m9q2xa").is_some_and(|id| !id.is_root()));
    assert!(NodeId::parse("k3m9q2xi").is_none());
    assert_eq!(MemoryPath::bench(Scope::User, NodeId::root()), None);
    assert_eq!(MemoryPath::tombstone(Scope::User, NodeId::root()), None);
    let root = MemoryPath::node(Scope::User, NodeId::root());
    assert_eq!(root.as_str(), "user/root.md");
    let commit = CommitId::parse(H1).expect("an id");
    for live in [LiveRef::At(commit), LiveRef::Absent, LiveRef::Foreign] {
        match live {
            LiveRef::At(id) => assert_eq!(id, commit),
            LiveRef::Absent | LiveRef::Foreign => {}
        }
    }
    for global_config in [GlobalConfig::Off, GlobalConfig::On] {
        match (GitMode::Checkout { global_config }) {
            GitMode::Clone | GitMode::Memory | GitMode::Checkout { .. } => {}
        }
    }
    let unreadable = MemoryError::Unreadable {
        what: Unreadable::Commit(commit),
    };
    let MemoryError::Unreadable { what } = unreadable else {
        panic!("another error");
    };
    assert_eq!(what, Unreadable::Commit(commit));
}
