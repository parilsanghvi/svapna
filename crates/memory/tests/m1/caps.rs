//! E5's caps, each at its edge and one past it (T-M1-71 to 73, 176, and 206's cap).

use std::collections::BTreeMap;

use svapna_memory::{
    CommitId, Hash, Limit, LiveRef, MemoryError, MemoryPath, Oddity, RepoState, Tree, TreeView,
};

use crate::h::*;
use crate::nodes::*;

const MAX_COMMIT: usize = 65_536;
const MAX_TREE: usize = 8 * 1024 * 1024;
const MAX_TOTAL: usize = 64 * 1024 * 1024;
const HUGE: u64 = 256 * 1024 * 1024;

/// A tree object of exactly `size` bytes, whose long names L2 doesn't have.
fn wide_tree(size: usize, id: Hash) -> Vec<u8> {
    const NAME: usize = 4000;
    let entry = |n: usize, len: usize| {
        let name = format!("{n:05}{}", "n".repeat(len - 5));
        tree_bytes(&[("100644", name.as_bytes(), id)])
    };
    let whole = entry(0, NAME).len();
    let count = size / whole - 1;
    let mut out: Vec<u8> = (0..count).flat_map(|n| entry(n, NAME)).collect();
    let left = size - out.len();
    let first = left / 2;
    for (n, len) in [(count, first), (count + 1, left - first)] {
        out.extend(entry(n, len - (whole - NAME)));
    }
    assert_eq!(out.len(), size);
    out
}

/// The outline: its folder, cap and number of entries.
fn outline(tree: &Tree) -> Option<(&str, Limit, usize)> {
    let outline = tree.outline.as_ref()?;
    Some((outline.path.as_str(), outline.what, outline.entries))
}

fn assert_too_large<T: std::fmt::Debug>(got: Result<T, MemoryError>, at: &str, cap: Limit) {
    match got {
        Err(MemoryError::TooLarge { path, what }) => assert_eq!((path.as_str(), what), (at, cap)),
        other => panic!("{at}: expected tooLarge, got {other:?}"),
    }
}

/// Stores 256 MiB of zeros as a blob, through a sparse file.
fn huge(lab: &Lab) -> Hash {
    let file = lab.dir.join("huge.bin");
    std::fs::File::create(&file)
        .and_then(|f| f.set_len(HUGE))
        .expect("a sparse file");
    let args = ["hash-object", "-w", "--no-filters", &slash(&file)];
    let id = hash_of(&lab.hg(&args));
    std::fs::remove_file(file).expect("delete");
    id
}

#[test]
fn t71_commits_and_trees() {
    let lab = Lab::new("object-caps");
    let live = lab.mem.commit;
    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(live), spy.located());
    let root = lab.id_at(live, "");
    let bare = commit_bytes(root, &[live], b"").len();
    let [exact, over] = [MAX_COMMIT, MAX_COMMIT + 1]
        .map(|size| lab.raw_commit(root, &[live], &vec![b'm'; size - bare]));
    mem.state.set(lab.holding(exact));
    let tree = mem.reader.read_tree(exact, far()).expect("65,536 bytes");
    assert_eq!(
        (tree.files.len(), outline(&tree)),
        (lab.mem.files.len(), None)
    );
    mem.state.set(lab.holding(over));
    let tree = mem.reader.read_tree(over, far()).expect("an outline");
    let id = over.to_string();
    assert_eq!(outline(&tree), Some((id.as_str(), Limit::Commit, 0)));
    assert_too_large(tree.whole(), &id, Limit::Commit);
    let got = mem.reader.read_blob(over, &n_min_path(), far());
    assert_too_large(got, &id, Limit::Commit);
    assert!(!spy.read_content(over.0));

    let blob = lab.id_at(live, "user/root.md");
    let trees = [MAX_TREE, MAX_TREE + 1].map(|size| lab.object("tree", &wide_tree(size, blob)));
    let [exact, over] = trees.map(|tree| lab.raw_commit(tree, &[live], b"a wide root"));
    mem.state.set(lab.holding(exact));
    let tree = mem.reader.read_tree(exact, far()).expect("8 MiB");
    assert_eq!(outline(&tree), None);
    assert!(tree.files.is_empty() && tree.unexpected.len() > 2000);
    assert!(
        tree.unexpected.iter().all(|e| e.path.len() < 2000),
        "names are cut"
    );
    mem.state.set(lab.holding(over));
    let tree = mem.reader.read_tree(over, far()).expect("an outline");
    assert_eq!(outline(&tree), Some(("", Limit::Tree, 0)));
    assert!(spy.read_content(trees[0]) && !spy.read_content(trees[1]));
    let got = mem.reader.read_blob(over, &n_min_path(), far());
    assert_too_large(got, "", Limit::Tree);
    assert_eq!(mem.state.get(), lab.holding(over));
}

#[test]
fn t71_files() {
    let lab = Lab::new("file-caps");
    let live = lab.mem.commit;
    let huge = huge(&lab);
    let paths = ["33333333", "44444444", "55555555"].map(|id| format!("user/nodes/{id}.md"));
    let entry = |path: &str| Change::Entry("100644", path.to_owned(), huge.to_string());
    let changes = vec![
        put_file(&paths[0], vec![b'a'; 65_536]),
        put_file(&paths[1], vec![b'a'; 65_537]),
        entry(&paths[2]),
        entry("junk.bin"),
    ];
    let out = lab.import(&[NewCommit::new(From::At(live), "outside", changes)])[0];
    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(out), spy.located());
    let tree = mem.reader.read_tree(out, far()).expect("tree");
    let sizes = paths.each_ref().map(|p| tree.files[&path(p)].size);
    assert_eq!(
        (sizes, outline(&tree)),
        ([65_536, 65_537, HUGE].map(Some), None)
    );
    let read = mem.reader.read_blob(out, &path(&paths[0]), far());
    assert_eq!(read.expect("65,536 bytes").len(), 65_536);
    for at in &paths[1..] {
        let got = mem.reader.read_blob(out, &path(at), far());
        assert_too_large(got.map(|b| b.len()), at, Limit::File);
        assert!(!spy.read_content(tree.files[&path(at)].id), "{at}");
    }
    assert_eq!(mem.state.get(), lab.holding(out));
}

#[test]
fn t72_entries_and_depth() {
    let lab = Lab::new("entries");
    let live = lab.mem.commit;
    let file = lab.id_at(live, "user/nodes/p8d2r7wc.md");
    let nodes = lab.raw_tree(&[("100644", b"p8d2r7wc.md", file)]);
    let user = lab.raw_tree(&[("40000", b"nodes", nodes)]);
    // The root also holds `user`, which holds `nodes`, which holds one file.
    let commit = |entries: usize| {
        let names: Vec<String> = (0..entries - 3).map(|n| format!("j{n:06}")).collect();
        let mut root: Vec<(&str, &[u8], Hash)> = names
            .iter()
            .map(|name| ("100644", name.as_bytes(), file))
            .collect();
        root.push(("40000", b"user", user));
        lab.raw_commit(lab.raw_tree(&root), &[live], b"many entries")
    };
    let (exact, over) = (commit(100_000), commit(100_001));
    let mem = lab.held(exact);
    let tree = mem.reader.read_tree(exact, far()).expect("100,000");
    assert_eq!((outline(&tree), tree.files.len()), (None, 1));
    assert_eq!(tree.unexpected.len(), 99_997);
    mem.state.set(lab.holding(over));
    let tree = mem.reader.read_tree(over, far()).expect("an outline");
    let want = ("user/nodes", Limit::Entries, 100_000);
    assert_eq!(outline(&tree), Some(want));
    assert_too_large(tree.whole(), "user/nodes", Limit::Entries);
    let got = mem.reader.new_id(over, far());
    assert_too_large(got, "user/nodes", Limit::Entries);
    let view = mem.reader.tree_view(over, far());
    let view = view.map(|view| view.files().len());
    assert_too_large(view, "user/nodes", Limit::Entries);

    let mut deep = file;
    for n in 0..50 {
        let mode = if n == 0 { "100644" } else { "40000" };
        deep = lab.raw_tree(&[(mode, b"a", deep)]);
    }
    let nodes = lab.raw_tree(&[("40000", b"a", deep)]);
    let scope = lab.raw_tree(&[("40000", b"nodes", nodes)]);
    let projects = lab.raw_tree(&[("40000", PA.as_bytes(), scope)]);
    let root = lab.raw_tree(&[("40000", b"projects", projects)]);
    let deep = lab.raw_commit(root, &[live], b"a deep tree");
    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(deep), spy.located());
    let tree = mem.reader.read_tree(deep, far()).expect("tree");
    let odd: Vec<(&str, Oddity)> = tree
        .unexpected
        .iter()
        .map(|e| (e.path.as_str(), e.what))
        .collect();
    assert_eq!(odd, [(&*format!("projects/{PA}/nodes/a"), Oddity::Path)]);
    let asked: Vec<String> = spy
        .asks()
        .into_iter()
        .filter(|a| a.form == "--batch")
        .map(|a| a.id)
        .collect();
    let want = [deep.0, root, projects, scope, nodes].map(|id| id.to_string());
    assert_eq!(asked, want);
}

/// A commit whose own object and trees come to exactly `total` bytes, with a thousand 60 KiB files among them that are only listed.
fn big_commit(lab: &Lab, total: usize) -> CommitId {
    let file = lab.object("blob", &vec![b'f'; 61_440]);
    let wide = lab.object("tree", &wide_tree(MAX_TREE, file));
    let names: Vec<String> = (0..1000).map(|n| format!("{n:08}.md")).collect();
    let listed: Vec<(&str, &[u8], Hash)> = names
        .iter()
        .map(|name| ("100644", name.as_bytes(), file))
        .collect();
    let mut last = tree_bytes(&listed);
    let scope = |bench: Hash| {
        let entries: [(&str, &[u8], Hash); 3] = [
            ("40000", b"bench", bench),
            ("40000", b"nodes", wide),
            ("40000", b"tombstones", wide),
        ];
        tree_bytes(&entries)
    };
    let pair = |a: (&str, Hash), b: (&str, Hash)| {
        tree_bytes(&[
            ("40000", a.0.as_bytes(), a.1),
            ("40000", b.0.as_bytes(), b.1),
        ])
    };
    let user = scope(wide);
    let two = tree_bytes(&[("40000", b"nodes", wide), ("40000", b"tombstones", wide)]);
    // Seven wide trees, the commit and the small trees; the first project's bench takes the rest.
    let small = user.len()
        + scope(wide).len()
        + two.len()
        + pair((PA, wide), (PB, wide)).len()
        + pair(("projects", wide), ("user", wide)).len()
        + commit_bytes(wide, &[lab.mem.commit], b"big").len();
    let rest = total - 7 * MAX_TREE - small - last.len();
    let mut filler = wide_tree(rest, file);
    // git's order: every listed name starts with a digit, every filler with a later letter.
    for name in filler_names(&mut filler) {
        *name = b'x';
    }
    last.extend(filler);
    let bench = lab.object("tree", &last);
    let first = lab.object("tree", &scope(bench));
    let second = lab.object("tree", &two);
    let user = lab.object("tree", &user);
    let projects = lab.object("tree", &pair((PA, first), (PB, second)));
    let root = lab.object("tree", &pair(("projects", projects), ("user", user)));
    lab.raw_commit(root, &[lab.mem.commit], b"big")
}

/// The first byte of each name in a tree of [`wide_tree`]'s form.
fn filler_names(tree: &mut [u8]) -> Vec<&mut u8> {
    let mut starts = Vec::new();
    let mut at = 0;
    while at < tree.len() {
        starts.push(at + 7);
        let end = tree[at..].iter().position(|b| *b == 0).expect("a name");
        at += end + 33;
    }
    tree.iter_mut()
        .enumerate()
        .filter(|(n, _)| starts.binary_search(n).is_ok())
        .map(|(_, b)| b)
        .collect()
}

/// How many bytes of content the reader asked for.
fn fetched(lab: &Lab, spy: &Spy) -> usize {
    let asks: Vec<String> = spy
        .asks()
        .into_iter()
        .filter(|a| a.form == "--batch")
        .map(|a| a.id)
        .collect();
    let sizes = lab.hg_in(
        &["cat-file", "--batch-check=%(objectsize)"],
        (asks.join("\n") + "\n").as_bytes(),
    );
    sizes
        .lines()
        .map(|n| n.parse::<usize>().expect("a size"))
        .sum()
}

#[test]
fn t72_t176_the_budget_of_an_outside_commit() {
    let lab = Lab::new("budget");
    let [exact, over] = [MAX_TOTAL, MAX_TOTAL + 1].map(|total| big_commit(&lab, total));
    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(exact), spy.located());
    let tree = mem.reader.read_tree(exact, far()).expect("tree");
    assert_eq!((outline(&tree), tree.files.len()), (None, 1000));
    assert!(tree.files.values().all(|f| f.size == Some(61_440)));
    assert_eq!(fetched(&lab, &spy), MAX_TOTAL);

    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(over), spy.located());
    let tree = mem.reader.read_tree(over, far()).expect("an outline");
    let (at, cap, _) = outline(&tree).expect("an outline");
    assert_eq!(cap, Limit::Total);
    let refused = lab.id_at(over, at);
    assert!(!spy.read_content(refused), "{at} was asked for");
    let refused = refused.to_string();
    assert!(spy.asks().iter().any(|a| a.id == refused), "its size was");
    assert!(fetched(&lab, &spy) < MAX_TOTAL);
    assert_too_large(tree.whole(), at, Limit::Total);

    let mem = lab.memory(over);
    let tree = mem.reader.read_tree(over, far()).expect("tree");
    let what = "a trusted commit has no budget";
    assert_eq!((outline(&tree), tree.files.len()), (None, 1000), "{what}");
}

#[test]
fn t73_an_outside_commit_of_odd_entries() {
    let lab = Lab::new("odd-commit");
    let live = lab.mem.commit;
    let blob = lab.object("blob", b"NODE-TEXT-73, never read\n");
    let folder = lab.raw_tree(&[("100644", b"outside.md", blob)]);
    let huge = huge(&lab);
    let min = lab.id_at(live, "user/nodes/p8d2r7wc.md");
    let nodes = lab.raw_tree(&[
        ("40000", b"..", folder),
        ("100644", b"..\\..\\outside.md", blob),
        ("120000", b"00000000.md", blob),
        ("100755", b"11111111.md", blob),
        ("100644", b"k3m9q2xa.md", huge),
        ("100644", b"p8d2r7wc.md", min),
    ]);
    let user = lab.raw_tree(&[("40000", b"nodes", nodes)]);
    let many: Vec<String> = (0..50_000).map(|n| format!("f{n:06}")).collect();
    let mut root: Vec<(&str, &[u8], Hash)> = vec![
        ("40000", b"..", folder),
        ("100644", b"README.md", blob),
        ("100644", b"a/b.md", blob),
    ];
    root.extend(many.iter().map(|n| ("100644", n.as_bytes(), blob)));
    root.push(("40000", b"user", user));
    let root = lab.raw_tree(&root);
    let short = lab.raw_commit(root, &[live], b"odd entries");
    let long = lab.raw_commit(root, &[live], &vec![b'm'; 1024 * 1024]);
    let spy = lab.spy();
    let mem = lab.memory_on(lab.holding(short), spy.located());
    put(&lab.live_file(), format!("{short}\n"));
    assert_eq!(
        mem.reader.read_live(far()).expect("live"),
        LiveRef::At(short)
    );
    let tree = mem.reader.read_tree(short, far()).expect("tree");
    assert_eq!(outline(&tree), None);
    let files: Vec<&str> = tree.files.keys().map(MemoryPath::as_str).collect();
    let big = "user/nodes/k3m9q2xa.md";
    assert_eq!(files, [big, "user/nodes/p8d2r7wc.md"]);
    let odd: BTreeMap<&str, Oddity> = tree
        .unexpected
        .iter()
        .filter(|e| !e.path.starts_with('f'))
        .map(|e| (e.path.as_str(), e.what))
        .collect();
    let want = BTreeMap::from([
        ("..", Oddity::Path),
        ("README.md", Oddity::Path),
        ("a/b.md", Oddity::Path),
        ("user/nodes/..", Oddity::Path),
        ("user/nodes/..\\..\\outside.md", Oddity::Path),
        ("user/nodes/00000000.md", Oddity::Mode),
        ("user/nodes/11111111.md", Oddity::Mode),
    ]);
    assert_eq!(odd, want);
    assert_eq!(tree.unexpected.len(), 50_007);
    let got = mem.reader.read_blob(short, &path(big), far());
    assert_too_large(got.map(|b| b.len()), big, Limit::File);
    let got = mem
        .reader
        .read_blob(short, &path("user/nodes/00000000.md"), far());
    assert!(
        matches!(got, Err(MemoryError::InvalidPath { .. })),
        "{got:?}"
    );

    mem.state.set(lab.holding(long));
    put(&lab.live_file(), format!("{long}\n"));
    assert_eq!(
        mem.reader.read_live(far()).expect("live"),
        LiveRef::At(long)
    );
    let tree = mem.reader.read_tree(long, far()).expect("an outline");
    let id = long.to_string();
    assert_eq!(outline(&tree), Some((id.as_str(), Limit::Commit, 0)));
    for never in [blob, folder, huge, long.0] {
        assert!(!spy.read_content(never));
    }
    assert_eq!(mem.state.get(), lab.holding(long));
    assert!(matches!(mem.state.get(), RepoState::Held { .. }));
    for (file, _) in files_below(&lab.dir) {
        assert!(!file.ends_with("outside.md"), "{}", file.display());
    }
}
