//! Ignore rules as git applies them (R2, R1, A8): T-P1.4-159 to 163.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::fixture::{Root, git};
use crate::support::{context, listed, matches, obj};

const MARKER: &str = "SEEN-BY-SEARCH";
const SEED: u64 = 0x5eed_2212;
const TREES: u64 = 80;

fn git_bytes(dir: &Path, excludes: &Path, args: &[&str], input: &[u8]) -> Vec<u8> {
    let mut child = Command::new("git")
        .arg("-c")
        .arg(format!("core.excludesFile={}", excludes.display()))
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("git");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(input).expect("paths");
    drop(stdin);
    let out = child.wait_with_output().expect("git");
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.code().is_some_and(|c| c < 2), "{args:?}: {text}");
    out.stdout
}

fn names(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8(bytes.to_vec()).expect("utf-8");
    text.split_terminator('\0').map(str::to_owned).collect()
}

/// The files `git status` calls untracked.
fn untracked(repo: &Path, excludes: &Path) -> BTreeSet<String> {
    let args = [
        "status",
        "--porcelain",
        "-z",
        "--ignored",
        "--untracked-files=all",
    ];
    names(&git_bytes(repo, excludes, &args, b""))
        .iter()
        .filter_map(|l| l.strip_prefix("?? "))
        .map(str::to_owned)
        .collect()
}

fn ignored(repo: &Path, excludes: &Path, files: &BTreeSet<String>) -> BTreeSet<String> {
    let input: String = files.iter().map(|f| format!("{f}\0")).collect();
    let args = ["check-ignore", "-z", "--stdin", "--no-index"];
    names(&git_bytes(repo, excludes, &args, input.as_bytes()))
        .into_iter()
        .collect()
}

struct Folder {
    path: PathBuf,
    home: Root,
    excludes: Option<PathBuf>,
}

impl Folder {
    fn new(path: PathBuf, excludes: Option<&Path>) -> Self {
        Self {
            path,
            home: Root::new("ignore-home"),
            excludes: excludes.map(Path::to_owned),
        }
    }

    fn run(&self, name: &str, args: &Value) -> svapna_agent::tools::ToolRun {
        let ctx = context(&self.path, &self.home.path, self.excludes.clone());
        svapna_agent::tools::run(&ctx, name, &obj(args))
    }

    fn list(&self, args: &Value) -> BTreeSet<String> {
        listed(&self.run("list", args))
            .into_iter()
            .filter(|l| !l.ends_with('/'))
            .collect()
    }

    fn files(&self) -> BTreeSet<String> {
        self.list(&json!({ "maxEntries": 5000 }))
    }

    fn found(&self, all: bool) -> BTreeSet<String> {
        let args = json!({ "pattern": MARKER, "maxMatches": 5000, "includeIgnored": all });
        matches(&self.run("search", &args))
            .iter()
            .filter_map(|l| l.rsplit_once(MARKER))
            .filter_map(|(at, _)| at.rsplitn(3, ':').nth(2))
            .map(str::to_owned)
            .collect()
    }
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 11) % n as u64).expect("small")
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

const FILES: [&str; 18] = [
    "a.txt",
    "b.log",
    "keep.log",
    "UPPER.LOG",
    "note #1.md",
    "#hash",
    "!bang",
    "[x].txt",
    "x.txt",
    "\u{e9}t\u{e9}.txt",
    ".dot",
    "with space.o",
    "out.o",
    "Data",
    "a.b.c",
    "{b}.txt",
    "build.txt",
    "src",
];
const FOLDERS: [&str; 10] = [
    "lib",
    "build",
    "Obj",
    "a b",
    "[d]",
    ".cfg",
    "\u{434}\u{43e}\u{43a}",
    "out",
    "deep.d",
    "log",
];

type Tree = BTreeMap<String, String>;

fn add_files(rng: &mut Rng, at: &str, depth: usize, tree: &mut Tree) {
    let mut taken = BTreeSet::new();
    for _ in 0..2 + rng.below(4) {
        let name = rng.pick(&FILES);
        if taken.insert(name.to_lowercase()) {
            tree.insert(format!("{at}{name}"), format!("{MARKER}\n"));
        }
    }
    if depth == 4 {
        return;
    }
    for _ in 0..=rng.below(3) {
        let name = rng.pick(&FOLDERS);
        if taken.insert(name.to_lowercase()) {
            add_files(rng, &format!("{at}{name}/"), depth + 1, tree);
        }
    }
}

fn escaped(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if "[]{}*?\\".contains(c) || (i == 0 && "#!".contains(c)) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn swapped(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            'a'..='z' => c.to_ascii_uppercase(),
            _ => c.to_ascii_lowercase(),
        })
        .collect()
}

fn rule(rng: &mut Rng) -> String {
    let file = escaped(rng.pick(&FILES));
    let folder = escaped(rng.pick(&FOLDERS));
    let other = escaped(rng.pick(&FOLDERS));
    let rule = match rng.below(26) {
        0 | 1 => file,
        2 => format!("/{file}"),
        3 | 4 => format!("{folder}/"),
        5 => folder,
        6 => format!("/{folder}/"),
        7 => format!("{folder}/{file}"),
        8 => format!("{folder}/{other}/"),
        9 => format!("**/{file}"),
        10 => format!("{folder}/**"),
        11 => format!("{folder}/**/{file}"),
        12 => format!("**/{folder}/*"),
        13 => format!("{folder}/*"),
        14 => rng
            .pick(&["*.log", "*.txt", "*.o", "*.[ol]*", "*.*"])
            .to_owned(),
        15 => rng.pick(&["?.txt", "b.lo?", "???", "*/x.txt"]).to_owned(),
        16 => rng
            .pick(&["[ab]*", "[!a]*.txt", "[a-c].*", "[^b]*.log"])
            .to_owned(),
        17 => rng
            .pick(&["/*", "*", "**", "/**/out", "*/", "/*/"])
            .to_owned(),
        18 => format!("{file}   "),
        19 => format!("{file}\\ "),
        20 => format!("# {file}"),
        21 => String::new(),
        22 => rng
            .pick(&[" a.txt", "a.txt\t", "\\a.txt", "a**t", "build.txt/"])
            .to_owned(),
        23 => swapped(&file),
        24 => rng.pick(&["!*/", "!*.txt", "!/build", "!out/"]).to_owned(),
        _ => format!("{folder}/{other}/{file}"),
    };
    if rng.chance(25) && !rule.is_empty() && !rule.starts_with(['!', '#']) {
        format!("!{rule}")
    } else {
        rule
    }
}

fn rules(rng: &mut Rng) -> String {
    let end = if rng.chance(25) { "\r\n" } else { "\n" };
    let count = 1 + rng.below(7);
    let mut text: String = if rng.chance(15) { "\u{feff}" } else { "" }.to_owned();
    let lines: Vec<String> = (0..count).map(|_| rule(rng)).collect();
    text.push_str(&lines.join(end));
    text.push_str(end);
    text.push_str("# ");
    text.push_str(MARKER);
    if rng.chance(70) {
        text.push_str(end);
    }
    text
}

struct Case {
    root: Root,
    repo: PathBuf,
    excludes: PathBuf,
    what: String,
}

fn case(seed: u64) -> Case {
    let mut rng = Rng(SEED ^ (seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut tree = Tree::new();
    add_files(&mut rng, "", 1, &mut tree);
    let folders: BTreeSet<String> = tree
        .keys()
        .map(|f| f.rfind('/').map_or(String::new(), |i| f[..=i].to_owned()))
        .collect();
    for folder in &folders {
        if folder.is_empty() || rng.chance(35) {
            tree.insert(format!("{folder}.gitignore"), rules(&mut rng));
        }
    }
    let root = Root::new("ignore-tree");
    let repo = root.dir("repo");
    git(&repo, &["init", "-q"]);
    for (rel, text) in &tree {
        root.write(&format!("repo/{rel}"), text);
    }
    let own = rules(&mut rng);
    root.write("repo/.git/info/exclude", &own);
    let global = rules(&mut rng);
    let excludes = root.write("global-ignore", &global);
    let mut what = format!("seed {SEED:#x}, tree {seed}\n");
    for (rel, text) in tree.iter().filter(|(rel, _)| rel.ends_with(".gitignore")) {
        what.push_str(&format!("{rel}: {text:?}\n"));
    }
    what.push_str(&format!("exclude: {own:?}\nglobal: {global:?}\n"));
    what.push_str(&format!("files: {:?}\n", tree.keys().collect::<Vec<_>>()));
    Case {
        root,
        repo,
        excludes,
        what,
    }
}

fn all_files(dir: &Path) -> BTreeSet<String> {
    fn into(top: &Path, dir: &Path, out: &mut BTreeSet<String>) {
        for e in std::fs::read_dir(dir).expect("folder").flatten() {
            let path = e.path();
            if e.file_name() == ".git" {
                continue;
            }
            if path.is_dir() {
                into(top, &path, out);
            } else {
                let rel = path.strip_prefix(top).expect("below").display().to_string();
                out.insert(rel.replace('\\', "/"));
            }
        }
    }
    let mut out = BTreeSet::new();
    into(dir, dir, &mut out);
    out
}

fn difference(what: &str, got: &BTreeSet<String>, want: &BTreeSet<String>) -> Option<String> {
    (got != want).then(|| {
        let extra: Vec<_> = got.difference(want).collect();
        let missing: Vec<_> = want.difference(got).collect();
        format!("{what}: shown but ignored by git {extra:?}, hidden but not ignored {missing:?}")
    })
}

/// T-P1.4-159, 160: on generated trees `list` shows exactly the files git calls untracked, from the top and from a subfolder, and `search` reads those (R2, R1, A8).
#[test]
fn t159_t160_agrees_with_git() {
    println!("seed {SEED:#x}, {TREES} trees");
    let mut wrong = Vec::new();
    let (mut hidden, mut shown) = (0, 0);
    for seed in 0..TREES {
        let c = case(seed);
        let every = all_files(&c.repo);
        let want = untracked(&c.repo, &c.excludes);
        let out: BTreeSet<String> = every.difference(&want).cloned().collect();
        assert_eq!(ignored(&c.repo, &c.excludes, &every), out, "{}", c.what);
        hidden += out.len();
        shown += want.len();
        let folder = Folder::new(c.repo.clone(), Some(&c.excludes));
        let mut diffs = vec![
            difference("list", &folder.files(), &want),
            difference("search", &folder.found(false), &want),
            difference("search all", &folder.found(true), &every),
        ];
        let tops: BTreeSet<&str> = want
            .iter()
            .filter_map(|f| f.rsplit_once('/').map(|(dir, _)| dir))
            .collect();
        for top in tops {
            let below: BTreeSet<String> = want
                .iter()
                .filter(|f| f.starts_with(&format!("{top}/")))
                .cloned()
                .collect();
            let got = folder.list(&json!({ "path": top, "maxEntries": 5000 }));
            diffs.push(difference(&format!("list {top}"), &got, &below));
        }
        let diffs: Vec<String> = diffs.into_iter().flatten().collect();
        if !diffs.is_empty() {
            wrong.push(format!("{}{}", c.what, diffs.join("\n")));
        }
        drop(c.root);
    }
    println!("{shown} files shown, {hidden} hidden");
    assert!(
        shown > 300 && hidden > 300,
        "{shown} shown, {hidden} hidden"
    );
    assert!(
        wrong.is_empty(),
        "{} of {TREES} trees differ\n\n{}",
        wrong.len(),
        wrong.join("\n\n")
    );
}

fn excluding(root: &Root, repo: &str, text: &str) {
    root.write(&format!("{repo}/.git/info/exclude"), text);
}

/// One repo with an ignored file for each kind of rule, and a commit so it can have a worktree.
fn three_rules(root: &Root, name: &str) -> PathBuf {
    let repo = root.dir(name);
    git(&repo, &["init", "-q"]);
    root.write(&format!("{name}/.gitignore"), "*.log\n");
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "one"]);
    excluding(root, name, "*.own\n");
    repo
}

fn fill(root: &Root, name: &str) {
    for rel in ["a.txt", "a.log", "a.own", "a.swp", "sub/b.own", "sub/b.log"] {
        root.write(&format!("{name}/{rel}"), "x\n");
    }
}

/// T-P1.4-161: `info/exclude` applies only where `.git` is a real folder; the other rules apply everywhere (R2).
#[test]
fn t161_the_exclude_file() {
    let mut root = Root::new("t161");
    let excludes = root.write("global", "*.swp\n");
    let show = |path: PathBuf| Folder::new(path, Some(&excludes)).files();
    let without = set(&[".gitignore", "a.txt"]);
    let with = set(&[".gitignore", "a.own", "a.txt", "sub/b.own"]);

    let repo = three_rules(&root, "repo");
    fill(&root, "repo");
    assert_eq!(show(repo.clone()), without, "a: a normal repo");
    assert_eq!(show(repo.join("sub")), set(&[]), "g: its subfolder");

    let tree = root.path.join("tree");
    let at = tree.display().to_string();
    git(&repo, &["worktree", "add", "-q", "--detach", &at]);
    fill(&root, "tree");
    assert!(tree.join(".git").is_file());
    assert_eq!(show(tree.clone()), with, "b: a linked worktree");
    assert_eq!(show(tree.join("sub")), set(&["b.own"]), "g: its subfolder");

    root.dir("linked");
    root.write("linked/.gitignore", "*.log\n");
    fill(&root, "linked");
    let target = repo.join(".git").display().to_string();
    root.junction("linked/.git", &target);
    assert_eq!(show(root.path.join("linked")), with, "c: a linked .git");

    three_rules(&root, "repo/sub/inner");
    excluding(&root, "repo/sub/inner", "*.txt\n");
    fill(&root, "repo/sub/inner");
    let inner = set(&[
        ".gitignore",
        "a.txt",
        "sub/inner/.gitignore",
        "sub/inner/a.own",
        "sub/inner/sub/b.own",
    ]);
    assert_eq!(show(repo.clone()), inner, "d: a nested repo's own rules");

    for (what, text) in [
        ("e: names a repo", format!("gitdir: {target}\n")),
        ("f: junk", "junk\n".to_owned()),
    ] {
        let holder = three_rules(&root, "holder");
        fill(&root, "holder/pointed");
        root.write("holder/pointed/.git", text);
        let got = show(holder.clone());
        let want = set(&[
            ".gitignore",
            "pointed/a.log",
            "pointed/a.own",
            "pointed/a.txt",
            "pointed/sub/b.log",
            "pointed/sub/b.own",
        ]);
        assert_eq!(got, want, "{what}");
        std::fs::remove_dir_all(&holder).expect("remove");
    }
}

/// T-P1.4-162: a `.gitignore` that is a link counts as absent, with no error; a real one behind a folder link above the repo counts (R2).
#[test]
fn t162_a_linked_gitignore() {
    let mut root = Root::new("t162");
    let repo = root.dir("repo");
    git(&repo, &["init", "-q"]);
    root.write("repo/a.log", "x\n");
    root.write("repo/sub/b.log", "x\n");
    root.write("rules/.gitignore", "*.log\n");
    let show = |path: PathBuf| {
        let run = Folder::new(path, None).run("list", &json!({}));
        assert!(!run.model_text.contains("could not"), "{}", run.model_text);
        listed(&run)
            .into_iter()
            .filter(|l| Path::new(l).extension().is_some_and(|e| e == "log"))
            .collect::<Vec<_>>()
    };
    let every = ["a.log", "sub/b.log"];
    let rules = root.path.join("rules").display().to_string();
    let link = root.junction("repo/.gitignore", &rules);
    assert_eq!(show(repo.clone()), every, "a folder link");
    std::fs::remove_dir(&link).expect("remove the link");
    root.dir("repo/.gitignore");
    assert_eq!(show(repo.clone()), every, "a real folder");
    std::fs::remove_dir(repo.join(".gitignore")).expect("remove");

    root.write("repo/.gitignore", "a.log\n");
    let way = root.junction("way", &root.path.display().to_string());
    assert_eq!(show(way.join("repo")), ["sub/b.log"], "a real one");
    std::fs::remove_file(repo.join(".gitignore")).expect("remove");

    let outside = format!("{rules}\\.gitignore");
    let inside = root
        .write("repo/more-rules", "*.log\n")
        .display()
        .to_string();
    let gone = root.path.join("gone").display().to_string();
    for (what, target) in [("outside", outside), ("inside", inside), ("gone", gone)] {
        if !root.symlink_file("repo/.gitignore", &target) {
            eprintln!("SKIPPED T-P1.4-162 file links: they need Developer Mode or elevation");
            return;
        }
        assert_eq!(show(repo.clone()), every, "a file link: {what}");
        std::fs::remove_file(repo.join(".gitignore")).expect("remove");
    }
}

/// T-P1.4-163: inside a repo the rules come from its own top folder down; outside one, from `.gitignore` files alone (R2).
#[test]
fn t163_nested_repos_and_parents() {
    let root = Root::new("t163");
    let excludes = root.write("global", "*.swp\n");
    let show = |rel: &str| Folder::new(root.path.join(rel), Some(&excludes)).files();
    git(&root.dir("outer"), &["init", "-q"]);
    root.write("outer/.gitignore", "*.log\nmid/inner/named.txt\n");
    git(&root.dir("outer/mid/inner"), &["init", "-q"]);
    root.write("outer/mid/inner/.gitignore", "*.tmp\n");
    for rel in ["a.log", "a.tmp", "named.txt"] {
        root.write(&format!("outer/mid/inner/{rel}"), "x\n");
        root.write(&format!("outer/mid/{rel}"), "x\n");
    }
    let inner = [".gitignore", "a.log", "named.txt"];
    assert_eq!(show("outer/mid/inner"), set(&inner), "the nested repo");
    let from_outer = set(&[
        ".gitignore",
        "mid/a.tmp",
        "mid/named.txt",
        "mid/inner/.gitignore",
        "mid/inner/a.log",
        "mid/inner/named.txt",
    ]);
    assert_eq!(show("outer"), from_outer, "from the outer repo");

    root.write("plain/.gitignore", "*.log\n");
    root.write("plain/sub/.gitignore", "*.tmp\n");
    root.write("plain/sub/.git-not/info/exclude", "*.own\n");
    for rel in ["a.log", "a.tmp", "a.own", "a.swp"] {
        root.write(&format!("plain/sub/{rel}"), "x\n");
    }
    let plain = [".git-not/info/exclude", ".gitignore", "a.own", "a.swp"];
    assert_eq!(show("plain/sub"), set(&plain), "outside a repo");
    git(&root.path.join("plain/sub"), &["init", "-q"]);
    let repo = [".git-not/info/exclude", ".gitignore", "a.log", "a.own"];
    assert_eq!(show("plain/sub"), set(&repo), "a repo below a plain folder");
}
