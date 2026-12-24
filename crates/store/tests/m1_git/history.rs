//! The nightly look's own entry: five questions by type, each in Checkout mode's guards (T-D2-25, 43, 44, 46, 47, 48 and 62 of d2-task-labels-tests.md).

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::OnceLock;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::json;
use svapna_store::git::GuardCheck;
use svapna_store::git::history::{BranchName, History, Oid, RepoPath, RepoPaths};
use svapna_store::git::modes::{GitError, GlobalConfig, GuardedCall, GuardedGit, STDOUT_CAP};
use svapna_store::git::run::Cancel;

use crate::checkout::{PLANTS, fixture, ghosts};
use crate::fx::{ALL, Fx, MISSING, MORE, Plant};
use crate::h::{
    Files, Flag, Lab, Spy, assert_guard, assert_guarded, files_below, no_start, put, slash, snap,
    wait_gone, wait_until,
};

type Answer = Result<Option<Vec<u8>>, GitError>;

/// Long enough for any answer here.
const LONG: Duration = Duration::from_secs(10);

/// GE3's PATCH, from the spec.
const PATCH: &str = "-p -U0 --inter-hunk-context=0 --full-index --no-renames --no-ext-diff --no-textconv --no-color --diff-algorithm=myers --no-indent-heuristic --ignore-submodules=all --text -ONUL --src-prefix=a/ --dst-prefix=b/";
/// What G4 and G5 have before and after their count, from the spec.
const LOG: &str = "log --first-parent --diff-merges=first-parent --no-show-signature";
const LOG_END: &str = "--no-follow --encoding=UTF-8";
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

fn oid(text: &str) -> Oid {
    Oid::parse(text).unwrap_or_else(|| panic!("no id: {text}"))
}

fn branch(name: &str) -> BranchName {
    BranchName::parse(name).unwrap_or_else(|| panic!("no branch: {name}"))
}

fn paths(all: &[&str]) -> RepoPaths {
    let all = all
        .iter()
        .map(|path| RepoPath::parse(path).expect("a path"));
    RepoPaths::new(all.collect()).expect("within the limits")
}

/// The things the five questions are asked about.
struct About {
    start: Oid,
    commit: Oid,
    branch: BranchName,
    paths: RepoPaths,
}

impl About {
    fn new(start: &str, commit: &str, on: &str, named: &[&str]) -> Self {
        Self {
            start: oid(start),
            commit: oid(commit),
            branch: branch(on),
            paths: paths(named),
        }
    }

    /// G1 to G5.
    fn five(&self) -> [History<'_>; 5] {
        [
            History::Change {
                from: Some(&self.start),
                to: &self.commit,
            },
            History::Tip(&self.branch),
            History::IsBehind {
                commit: &self.start,
                tip: &self.commit,
            },
            History::Since {
                head: &self.start,
                tip: &self.commit,
                paths: &self.paths,
            },
            History::One(&self.commit),
        ]
    }
}

fn ask(git: &GuardedGit, repo: &Path, question: &History<'_>) -> Answer {
    git.history(repo, question, LONG, None)
}

/// The five answers as text; `None` becomes `no`.
fn answers(git: &GuardedGit, repo: &Path, about: &About) -> Vec<String> {
    let text = |question: &History<'_>| match ask(git, repo, question) {
        Ok(Some(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
        Ok(None) => "no".to_owned(),
        Err(e) => panic!("{question:?}: {e:?}"),
    };
    about.five().iter().map(text).collect()
}

/// A checkout whose second commit appends one line to `src/lib.rs`, built once and copied.
fn plain(lab: &Lab) -> (PathBuf, About) {
    static BUILT: OnceLock<(Files, String, String)> = OnceLock::new();
    let (files, first, second) = BUILT.get_or_init(|| {
        let fx = fixture(lab);
        let ck = fx.clean("built");
        let first = fx.hg(&ck.path, &["rev-parse", "HEAD~1"]);
        (files_below(&ck.path), first, ck.head)
    });
    let ck = lab.dir.join("ck");
    for (rel, bytes) in files {
        put(&ck.join(rel), bytes);
    }
    let about = About::new(first, second, "main", &["src/lib.rs"]);
    (ck.join(".git"), about)
}

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(str::to_owned).collect()
}

/// T-D2-25, 62: each question is GE3's form word for word, in Checkout mode's guards and without grafts, and says what git says.
#[test]
fn t62_the_five_forms() {
    let lab = Lab::new("h62");
    let (repo, about) = plain(&lab);
    let before = snap(&repo);
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let said = answers(&git, &repo, &about);
    let (first, second) = (about.start.as_str(), about.commit.as_str());
    let want = [
        format!("diff-tree -r {PATCH} {first} {second}"),
        "rev-parse --verify -q --end-of-options refs/heads/main^{commit}".to_owned(),
        format!("merge-base --is-ancestor {first} {second}"),
        format!(
            "{LOG} --max-count=501 --format=%x00%H%x20%ct {PATCH} {LOG_END} {first}..{second} -- src/lib.rs"
        ),
        format!("{LOG} --max-count=1 --format=%x00%H%x20%ct {PATCH} {LOG_END} {second}"),
    ];
    let calls = spy.calls();
    assert_eq!(calls.len(), 5);
    for (call, want) in calls.iter().zip(&want) {
        let graft = [("GIT_GRAFT_FILE", "NUL")];
        let quiet = ["advice.graftFileDeprecated=false"];
        assert_guarded(&lab, call, &repo, GlobalConfig::Off, &quiet, &graft);
        let at = call.args.iter().position(|a| *a == call.sub).expect("sub");
        assert_eq!(call.args[at..], words(want));
    }
    let head = "diff --git a/src/lib.rs b/src/lib.rs\nindex ";
    let hunk = "\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,0 +2 @@";
    let line = "\n+pub fn beta() -> u32 { 2 }\n";
    for n in [0, 3, 4] {
        assert!(
            said[n].contains(hunk) && said[n].ends_with(line),
            "{n}: {}",
            said[n]
        );
    }
    assert!(said[0].starts_with(head), "{}", said[0]);
    let first_line = format!("\0{second} 1767225600\n\n{head}");
    assert!(said[3].starts_with(&first_line), "{:?}", said[3]);
    assert_eq!(said[3], said[4]);
    assert_eq!(
        (said[1].as_str(), said[2].as_str()),
        (format!("{second}\n").as_str(), "")
    );
    assert_eq!(snap(&repo), before, "the checkout is unchanged");
}

/// T-D2-25: without a start, the change is compared with the empty tree, by the length of the repo's ids.
#[test]
fn t25_a_task_from_an_empty_clone() {
    let lab = Lab::new("h25");
    let (repo, about) = plain(&lab);
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let all = History::Change {
        from: None,
        to: &about.start,
    };
    let said = ask(&git, &repo, &all).expect("an answer").expect("bytes");
    let said = String::from_utf8(said).expect("text");
    assert_eq!(
        said.matches("\nnew file mode 100644\n").count(),
        7,
        "{said}"
    );
    let args = &spy.calls()[0].args;
    assert_eq!(args[args.len() - 2..], [EMPTY_TREE, about.start.as_str()]);
    let long = oid(&lab.mem.commit);
    let all = History::Change {
        from: None,
        to: &long,
    };
    let said = ask(&git, &lab.repo(), &all)
        .expect("an answer")
        .expect("bytes");
    let said = String::from_utf8(said).expect("text");
    assert_eq!(said.matches("\n+NODE-TEXT-").count(), 3, "{said}");
}

/// T-D2-46, 62: what a caller fills in is an id, a branch name and paths, or there is no question.
#[test]
fn t62_what_a_caller_fills_in() {
    let hex = "0123456789abcdef".repeat(5);
    for (len, ok) in [
        (0, false),
        (39, false),
        (40, true),
        (41, false),
        (63, false),
        (64, true),
        (65, false),
    ] {
        assert_eq!(Oid::parse(&hex[..len]).is_some(), ok, "{len} digits");
    }
    for odd in [
        MISSING.to_uppercase(),
        format!("-{}", &MISSING[1..]),
        format!("{}g", &MISSING[1..]),
        format!("{}\n", &MISSING[1..]),
        "é".repeat(20),
    ] {
        assert_eq!(Oid::parse(&odd), None, "{odd}");
    }
    for no in [
        "", ".", "..", "/a", "a/", "a//b", "../a", "a/../b", "a/./b", "C:/a", "a\\b", "a\0b",
    ] {
        assert_eq!(RepoPath::parse(no), None, "{no:?}");
    }
    for yes in [
        "a",
        "src/price.ts",
        "docs/naïve café.md",
        ".gitignore",
        "a..b",
        "-x",
        "[a].ts",
    ] {
        assert_eq!(RepoPath::parse(yes).expect(yes).as_str(), yes);
    }
    let named = |n: usize, len: usize| -> Vec<RepoPath> {
        let name = |n: usize| format!("{n:0>len$}");
        let all = (0..n).map(|n| RepoPath::parse(&name(n)).expect("a path"));
        all.collect()
    };
    assert_eq!(
        RepoPaths::new(Vec::new()),
        None,
        "git would read every path"
    );
    assert!(RepoPaths::new(named(100, 3)).is_some());
    assert_eq!(RepoPaths::new(named(101, 3)), None);
    assert!(RepoPaths::new(named(64, 128)).is_some(), "8,192 bytes");
    let mut more = named(64, 128);
    more.push(RepoPath::parse("x").expect("a path"));
    assert_eq!(RepoPaths::new(more), None, "8,193 bytes");
    let wide = |n: usize| vec![RepoPath::parse(&"é".repeat(n)).expect("a path")];
    assert!(RepoPaths::new(wide(4_096)).is_some());
    assert_eq!(RepoPaths::new(wide(4_097)), None, "bytes, not letters");
}

/// T-D2-46: a branch name git refuses is refused here, and git takes every one that isn't.
#[test]
fn t46_branch_names() {
    let lab = Lab::new("h46");
    for no in [
        "", "a..b", "x.lock", "a.lock/b", "a b", "@{1}", "a@{1}", "a~1", "a^", "a:b", "a\\b", "/a",
        "a/", "a//b", "a.", ".a", "a/.b", "a\nb", "a\0b", "a\tb", "a\u{7f}b", "a*", "a?", "a[b",
        "..", ".",
    ] {
        assert_eq!(BranchName::parse(no), None, "{no:?}");
    }
    for yes in [
        "main",
        "feature/ünï",
        "a/b.c",
        "-x",
        "fix-@home",
        "HEAD",
        "a@",
        "x.lock2",
        "a]b",
        "'q'",
    ] {
        assert!(BranchName::parse(yes).is_some(), "{yes}");
        lab.hg(&["check-ref-format", &format!("refs/heads/{yes}")]);
    }
}

/// T-D2-46, 39: a branch is found by its own name only, whatever tag or other branch is called alike.
#[test]
fn t46_the_branch_and_nothing_else() {
    let lab = Lab::new("h46b");
    let fx = fixture(&lab);
    let (repo, about) = plain(&lab);
    let dir = repo.parent().expect("the checkout");
    let first = about.start.as_str();
    for name in ["feature/ünï", "-x", "fix-@home", "HEAD"] {
        fx.hg(dir, &["update-ref", &format!("refs/heads/{name}"), first]);
    }
    fx.hg(dir, &["tag", "main", first]);
    fx.hg(dir, &["tag", "only-a-tag", first]);
    let git = lab.runner();
    let tip = |name: &str| ask(&git, &repo, &History::Tip(&branch(name))).expect("an answer");
    let id = |id: &str| Some(format!("{id}\n").into_bytes());
    for name in ["feature/ünï", "-x", "fix-@home", "HEAD"] {
        assert_eq!(tip(name), id(first), "{name}");
    }
    assert_eq!(tip("main"), id(about.commit.as_str()), "never the tag");
    for name in ["only-a-tag", "gone", "origin/main", "feature"] {
        assert_eq!(tip(name), None, "{name}");
    }
}

/// What each form gives when git ends with this code and says this.
fn ended(lab: &Lab, code: u8, stderr: &str) -> [&'static str; 5] {
    let (repo, about) = plain(lab);
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let rule = |sub| json!({ "sub": sub, "fake": true, "exit": code, "stderr": stderr });
    spy.rules(&json!(
        ["diff-tree", "rev-parse", "merge-base", "log"].map(rule)
    ));
    let word = |question| match ask(&git, &repo, &question) {
        Ok(Some(_)) => "an answer",
        Ok(None) => "no",
        Err(_) => "failed",
    };
    about.five().map(word)
}

/// T-D2-62: exit code 1 is an answer only where the question can have a no.
#[test]
fn t62_no_is_an_answer_and_a_failure_is_not() {
    let lab = Lab::new("h62n");
    let (repo, about) = plain(&lab);
    let git = lab.runner();
    let missing = oid(MISSING);
    let back = History::IsBehind {
        commit: &about.commit,
        tip: &about.start,
    };
    assert_eq!(ask(&git, &repo, &back).expect("an answer"), None);
    let nowhere = About {
        start: about.start.clone(),
        commit: missing.clone(),
        branch: branch("main"),
        paths: paths(&["src/lib.rs"]),
    };
    let questions = nowhere.five();
    for n in [0, 2, 3, 4] {
        let out = ask(&git, &repo, &questions[n]);
        assert!(matches!(out, Err(GitError::Exit { .. })), "{n}: {out:?}");
    }
    for (code, no) in [(1, "no"), (2, "failed"), (128, "failed")] {
        let got = ended(&Lab::new("h62e"), code, "");
        assert_eq!(got, ["failed", no, no, "failed", "failed"], "{code}");
    }
}

/// T-D2-62: exit code 1 with an error on stderr is a failed call, not a no.
#[test]
fn t62_a_no_says_nothing_more() {
    let got = ended(&Lab::new("h62s"), 1, "error: refs are broken\n");
    assert_eq!(got, ["failed"; 5]);
}

/// T-D2-62: a caller hands over a repo, a question, a limit and a cancel, and nothing else.
#[test]
fn t62_the_signature() {
    let _: for<'a, 'b> fn(
        &GuardedGit,
        &'a Path,
        &'a History<'b>,
        Duration,
        Option<&'a dyn Cancel>,
    ) -> Answer = GuardedGit::history;
}

/// The commit a name stands for, or nothing.
fn commit_at(fx: &Fx, dir: &Path, rev: &str) -> String {
    let out = fx.out(dir, &["rev-parse", "--verify", "-q", rev]);
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Runs every question about a planted repo, and those that would tempt git to fetch.
fn tempt(git: &GuardedGit, repo: &Path, about: &About) {
    let missing = About {
        start: oid(MISSING),
        commit: oid(MISSING),
        branch: about.branch.clone(),
        paths: about.paths.clone(),
    };
    for question in &missing.five() {
        let out = ask(git, repo, question);
        assert!(
            matches!(out, Ok(_) | Err(GitError::Exit { .. })),
            "{question:?}: {out:?}"
        );
    }
    for ghost in ghosts(repo) {
        let out = ask(git, repo, &History::Tip(&branch(&ghost)));
        assert!(
            matches!(out, Ok(None) | Err(GitError::Exit { .. })),
            "{ghost}: {out:?}"
        );
    }
}

/// T-D2-43, 62: with every plant of K2 case 4 and each that a patch could wake, no question runs anything, changes anything, or answers otherwise.
#[test]
fn t43_nothing_planted_runs() {
    let lab = Lab::new("h43");
    let git = lab.runner();
    let fx = fixture(&lab);
    let (repo, about) = plain(&lab);
    let want = answers(&git, &repo, &about);
    let all: Vec<Plant> = ALL.into_iter().chain(MORE).collect();
    let rest: Vec<Plant> = PLANTS.into_iter().filter(|p| !all.contains(p)).collect();
    assert_eq!(rest, [Plant::Include]);
    for (name, plants) in [("all", all), ("include", rest)] {
        let built = fx.build(name, &plants);
        let repo = built.path.join(".git");
        let commit = about.commit.as_str();
        fx.hg(&built.path, &["update-ref", "refs/heads/look", commit]);
        fx.clear();
        let on_look = About::new(about.start.as_str(), commit, "look", &["src/lib.rs"]);
        let before = snap(&built.path);
        assert_eq!(answers(&git, &repo, &on_look), want, "{name}");
        tempt(&git, &repo, &on_look);
        for rev in ["HEAD", "side-sig"] {
            if let Some(id) = Oid::parse(&commit_at(&fx, &built.path, rev)) {
                ask(&git, &repo, &History::One(&id)).expect("a planted commit");
            }
        }
        fx.assert_none(name);
        assert!(snap(&built.path) == before, "{name}: the checkout changed");
    }
}

/// T-D2-43, the control: plain git with the same questions does run a `textconv`, a diff program, a signature check and a fetch.
#[test]
fn t43_the_plants_work_without_the_guards() {
    let lab = Lab::new("h43c");
    let fx = fixture(&lab);
    let hits = |plant: Plant, name: &str, args: &[&str]| {
        let built = fx.build(name, &[plant]);
        fx.out(&built.path, args);
        let hits = fx.hits();
        fx.clear();
        hits
    };
    assert_eq!(hits(Plant::Textconv, "a", &["log", "-p"])[0], "textconv");
    let ext = hits(Plant::ExtDiff, "b", &["log", "-p", "--ext-diff"]);
    assert!(ext.iter().any(|hit| hit.starts_with("extdiff")), "{ext:?}");
    let signed = hits(Plant::Signature, "c", &["log", "-1", "side-sig"]);
    assert_eq!(signed[0], "gpg");
    let fetched = hits(Plant::Ssh, "d", &["log", "-1", MISSING]);
    assert_eq!(fetched[0], "c-ssh");
}

/// T-D2-43: a replace ref is not followed, so the real commit is read.
#[test]
fn t43_a_replace_ref() {
    let lab = Lab::new("h43r");
    let fx = fixture(&lab);
    let (repo, about) = plain(&lab);
    let git = lab.runner();
    let want = answers(&git, &repo, &about);
    let dir = repo.parent().expect("the checkout");
    let blob = |rev: &str| fx.hg(dir, &["rev-parse", &format!("{rev}:src/lib.rs")]);
    fx.hg(dir, &["replace", &blob("HEAD"), &blob("HEAD~1")]);
    fx.hg(
        dir,
        &["replace", about.commit.as_str(), about.start.as_str()],
    );
    let plain = fx.hg(dir, &["log", "-1", "--format=%s", about.commit.as_str()]);
    assert_eq!(plain, "one", "the control: plain git follows it");
    assert_eq!(answers(&git, &repo, &about), want);
}

/// The lab's own git with a question's arguments, one of them changed or left out, and grafts read or not.
fn by_hand(fx: &Fx, repo: &Path, args: &[String], grafts: bool) -> Output {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut cmd = fx.cmd(repo.parent().expect("the checkout"), &args);
    if !grafts {
        cmd.env("GIT_GRAFT_FILE", "NUL");
    }
    cmd.output().expect("git")
}

/// T-D2-43 (N16): `git log` reads the file `mailmap.file` names, whatever its format; one on this computer changes nothing, and one elsewhere stops the call before git starts.
#[test]
fn t43_a_mailmap_elsewhere() {
    let lab = Lab::new("h43m");
    let fx = fixture(&lab);
    let (repo, about) = plain(&lab);
    let git = lab.runner();
    let want = answers(&git, &repo, &about);
    let config = std::fs::read_to_string(repo.join("config")).expect("config");
    let set = |to: &str| {
        put(
            &repo.join("config"),
            format!("{config}[mailmap]\n\tfile = \"{to}\"\n"),
        );
    };

    let folder = lab.dir.join("a-folder");
    std::fs::create_dir(&folder).expect("mkdir");
    set(&slash(&folder));
    let log = words(&format!(
        "{LOG} --max-count=1 --format=%x00%H%x20%ct {}",
        about.commit.as_str()
    ));
    let said = by_hand(&fx, &repo, &log, false);
    let said = String::from_utf8_lossy(&said.stderr).into_owned();
    assert!(
        said.contains("mailmap"),
        "the control: git log opens it: {said:?}"
    );

    let here = lab.dir.join("mailmap");
    put(
        &here,
        "Someone Else <else@example.test> <fixture@example.test>\n",
    );
    set(&slash(&here));
    assert_eq!(answers(&git, &repo, &about), want);
    for elsewhere in [
        "//example.invalid/share/map",
        "\\\\\\\\example.invalid\\\\share\\\\map",
        "//./pipe/map",
    ] {
        set(elsewhere);
        for question in &about.five() {
            let out = no_start(elsewhere, || ask(&git, &repo, question));
            assert_guard(elsewhere, out, GuardCheck::Local);
        }
    }
}

/// T-D2-43, 62: data borrowed from another computer, a git that is too old and one that is missing start no question.
#[test]
fn t62_refused_before_git_starts() {
    let lab = Lab::new("h62g");
    let (repo, about) = plain(&lab);
    let git = lab.runner();
    put(
        &repo.join("objects/info/alternates"),
        "//example.invalid/share/objects\n",
    );
    for question in &about.five() {
        let out = no_start("borrowed", || ask(&git, &repo, question));
        assert_guard("borrowed", out, GuardCheck::Local);
    }
    std::fs::remove_file(repo.join("objects/info/alternates")).expect("remove");
    let out = no_start("no git", || {
        ask(&lab.runner_at(None), &repo, &about.five()[0])
    });
    assert!(matches!(out, Err(GitError::NotFound)), "{out:?}");
    let spy = lab.spy(true);
    spy.set_all("version", &json!("git version 2.45.1.windows.1"));
    let out = ask(&lab.runner_at(Some(spy.located())), &repo, &about.five()[0]);
    assert!(matches!(out, Err(GitError::TooOld)), "{out:?}");
    assert!(spy.calls().is_empty(), "only its version was asked");
}

/// T-D2-62: what the new entry may ask doesn't widen what a caller of `checkout` may.
#[test]
fn t62_checkout_takes_none_of_the_forms() {
    let lab = Lab::new("h62c");
    let git = lab.runner();
    let log = format!("{LOG} --max-count=1 --format=%x00%H%x20%ct {PATCH} {LOG_END} {MISSING}");
    let change = format!("diff-tree -r {PATCH} {MISSING} {MISSING}");
    let behind = format!("merge-base --is-ancestor {MISSING} {MISSING}");
    no_start("a form of the nightly look", || {
        for form in [log, change, behind] {
            let call = GuardedCall::new(words(&form));
            let out = git.checkout(&lab.repo(), GlobalConfig::Off, call);
            assert!(matches!(out, Err(GitError::NotAllowed)), "{form}: {out:?}");
        }
    });
}

/// Two commits in which every setting of T-D2-44 could change git's answer, and a merge after them.
fn settings_repo(fx: &Fx) -> (PathBuf, About) {
    let ck = fx.clean("set");
    let dir = &ck.path;
    let write = |name: &str, text: &str| put(&dir.join(name), text);
    let long: Vec<String> = (1..=30).map(|n| format!("line {n}\n")).collect();
    let long = long.concat();
    let block = "}\n    one();\n}\n}\n    two();\n";
    write("long.ts", &long);
    write("blocks.ts", block);
    write("algo.ts", "e\nc\ne\nb\na\nc\na\n");
    write("old name.md", &long);
    fx.hg(dir, &["add", "-A"]);
    fx.hg(dir, &["commit", "-q", "-m", "three"]);
    let start = fx.hg(dir, &["rev-parse", "HEAD"]);
    let changed = long
        .replace("line 5\n", "Line 5\n")
        .replace("line 9\n", "Line 9\n");
    write("long.ts", &changed.replace("line 20\n", "l\u{e9}ne 20 \n"));
    write("blocks.ts", &format!("}}\n}}\n    one();\n{block}"));
    write("algo.ts", "a\na\ne\ne\na\nb\nd\n");
    std::fs::rename(dir.join("old name.md"), dir.join("new näme.md")).expect("rename");
    fx.hg(dir, &["add", "-A"]);
    fx.hg(dir, &["commit", "-q", "-m", "vierte Änderung"]);
    fx.hg(dir, &["checkout", "-q", "-b", "side", &start]);
    write("side.ts", "side\n");
    fx.hg(dir, &["add", "-A"]);
    fx.hg(dir, &["commit", "-q", "-m", "side"]);
    fx.hg(dir, &["checkout", "-q", "main"]);
    fx.hg(dir, &["merge", "-q", "--no-ff", "-m", "merged", "side"]);
    let head = fx.hg(dir, &["rev-parse", "HEAD"]);
    let named = ["long.ts", "blocks.ts", "algo.ts", "new näme.md", "side.ts"];
    (dir.join(".git"), About::new(&start, &head, "main", &named))
}

/// T-D2-44: none of the user's settings changes a byte of an answer.
#[test]
fn t44_the_users_settings_change_nothing() {
    let lab = Lab::new("h44");
    let fx = fixture(&lab);
    let (repo, about) = settings_repo(&fx);
    let git = lab.runner();
    let want = answers(&git, &repo, &about);
    let dir = repo.parent().expect("the checkout");
    let missing = slash(&lab.dir.join("no-such-order"));
    let program = fx.mark("a-diff-program");
    for (key, value) in [
        ("diff.external", program.as_str()),
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.srcPrefix", "x/"),
        ("diff.algorithm", "patience"),
        ("diff.context", "5"),
        ("diff.interHunkContext", "9"),
        ("diff.renames", "copies"),
        ("diff.relative", "true"),
        ("diff.indentHeuristic", "true"),
        ("diff.wsErrorHighlight", "all"),
        ("diff.colorMoved", "zebra"),
        ("diff.orderFile", missing.as_str()),
        ("diff.suppressBlankEmpty", "true"),
        ("diff.submodule", "log"),
        ("diff.conv.textconv", "tr a-z A-Z <"),
        ("diff.conv.xfuncname", "^(line .*)$"),
        ("core.bigFileThreshold", "1"),
        ("core.abbrev", "7"),
        ("core.logAllRefUpdates", "always"),
        ("color.ui", "always"),
        ("log.showSignature", "true"),
        ("log.follow", "true"),
        ("log.diffMerges", "off"),
        ("log.decorate", "full"),
        ("log.showRoot", "false"),
        ("log.date", "relative"),
        ("format.pretty", "fuller"),
        ("i18n.logOutputEncoding", "utf-16"),
    ] {
        fx.hg(dir, &["config", key, value]);
    }
    put(
        &repo.join("info/attributes"),
        "*.ts -diff\n*.md diff=conv\n",
    );
    let grafted = format!("{} {}\n", about.commit.as_str(), about.start.as_str());
    put(&repo.join("info/grafts"), grafted);
    let hunk_names = |answer: &String| {
        let cut = |line: &str| match line.split_once(" @@") {
            Some((range, _)) if line.starts_with("@@ ") => range.to_owned(),
            _ => line.to_owned(),
        };
        answer.split('\n').map(cut).collect::<Vec<_>>()
    };
    let got = answers(&git, &repo, &about);
    for (n, (got, want)) in got.iter().zip(&want).enumerate() {
        assert_eq!(hunk_names(got), hunk_names(want), "G{}", n + 1);
    }
    fx.assert_none("the settings");
    fx.hg(dir, &["config", "core.quotePath", "false"]);
    let got = answers(&git, &repo, &about);
    assert!(
        want[3].contains("\"b/new n\\303\\244me.md\""),
        "{}",
        want[3]
    );
    assert!(got[3].contains("b/new näme.md"), "{}", got[3]);
}

/// T-D2-44, the control: each argument that keeps a setting out does change git's answer when it is left out.
#[test]
fn t44_each_guard_is_needed() {
    let lab = Lab::new("h44c");
    let fx = fixture(&lab);
    let (repo, about) = settings_repo(&fx);
    let dir = repo.parent().expect("the checkout").to_owned();
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let one_path = paths(&["new näme.md"]);
    let fourth = oid(&fx.hg(&dir, &["rev-parse", "HEAD^1"]));
    let asked = |question: &History<'_>| {
        ask(&git, &repo, question).expect("an answer");
        let call = spy.calls().pop().expect("a call");
        let at = call.args.iter().position(|a| *a == call.sub).expect("sub");
        call.args[at..].to_vec()
    };
    let since = asked(&History::Since {
        head: &about.start,
        tip: &about.commit,
        paths: &about.paths,
    });
    let one = asked(&History::One(&fourth));
    let follow = asked(&History::Since {
        head: &about.start,
        tip: &about.commit,
        paths: &one_path,
    });
    let config = std::fs::read(repo.join("config")).expect("config");
    let missing = slash(&lab.dir.join("no-such-order"));
    let differs = |args: &[String], left_out: &str| {
        let fewer: Vec<String> = args.iter().filter(|a| *a != left_out).cloned().collect();
        assert_eq!(fewer.len() + 1, args.len(), "{left_out}");
        let whole = by_hand(&fx, &repo, args, false);
        assert!(whole.status.success(), "{left_out}: {whole:?}");
        let without = by_hand(&fx, &repo, &fewer, false);
        assert!(
            whole.stdout != without.stdout,
            "{left_out} makes no difference"
        );
    };
    for (setting, args, left_out) in [
        (Some(("diff.orderFile", missing.as_str())), &one, "-ONUL"),
        (Some(("log.follow", "true")), &follow, "--no-follow"),
        (
            Some(("i18n.logOutputEncoding", "utf-16")),
            &one,
            "--encoding=UTF-8",
        ),
        (Some(("diff.context", "5")), &one, "-U0"),
        (
            Some(("diff.interHunkContext", "9")),
            &one,
            "--inter-hunk-context=0",
        ),
        (Some(("diff.renames", "true")), &one, "--no-renames"),
        (Some(("color.ui", "always")), &one, "--no-color"),
        (
            Some(("diff.algorithm", "patience")),
            &one,
            "--diff-algorithm=myers",
        ),
        (Some(("diff.noprefix", "true")), &one, "--src-prefix=a/"),
        (None, &since, "--first-parent"),
        (None, &one, "--no-indent-heuristic"),
        (None, &one, "--full-index"),
    ] {
        if let Some((key, value)) = setting {
            fx.hg(&dir, &["config", key, value]);
        }
        differs(args, left_out);
        put(&repo.join("config"), &config);
    }
    put(
        &repo.join("info/attributes"),
        "*.ts -diff\n*.md diff=conv\n",
    );
    fx.hg(&dir, &["config", "diff.conv.textconv", "tr a-z A-Z <"]);
    differs(&one, "--text");
    differs(&one, "--no-textconv");
    let grafted = format!("{} {}\n", about.commit.as_str(), about.start.as_str());
    put(&repo.join("info/grafts"), grafted);
    let [with, without] = [true, false].map(|on| by_hand(&fx, &repo, &since, on).stdout);
    assert_ne!(with, without, "GIT_GRAFT_FILE makes no difference");
}

/// T-D2-25: a path means itself, never a pattern, and only its own commits are listed.
#[test]
fn t25_a_path_is_no_pattern() {
    let lab = Lab::new("h25p");
    let fx = fixture(&lab);
    let ck = fx.clean("ck");
    put(&ck.path.join("a.ts"), "a\n");
    fx.hg(&ck.path, &["add", "-A"]);
    fx.hg(&ck.path, &["commit", "-q", "-m", "a.ts"]);
    put(&ck.path.join("[a].ts"), "odd\n");
    fx.hg(&ck.path, &["add", "-A"]);
    fx.hg(&ck.path, &["commit", "-q", "-m", "[a].ts"]);
    let tip = fx.hg(&ck.path, &["rev-parse", "HEAD"]);
    let git = lab.runner();
    let about = About::new(&ck.head, &tip, "main", &["[a].ts"]);
    let said = &answers(&git, &ck.path.join(".git"), &about)[3];
    assert_eq!(said.matches("diff --git ").count(), 1, "{said}");
    assert!(said.contains("+odd\n"), "{said}");
}

/// T-D2-47, 48: each question that hangs is killed at its limit with its tree, and leaves the repo as it was.
#[test]
fn t47_a_hung_question() {
    let lab = Lab::new("h47");
    let (repo, about) = plain(&lab);
    let before = snap(&repo);
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let hang = |sub| json!({ "sub": sub, "hang": true });
    spy.rules(&json!(
        ["diff-tree", "rev-parse", "merge-base", "log"].map(hang)
    ));
    ask(&lab.runner(), &repo, &about.five()[1]).expect("the control");
    for question in &about.five()[..4] {
        times_out(&spy, &git, &repo, question);
    }
    assert_eq!(snap(&repo), before);
}

/// Cancelled from this moment on.
#[derive(Debug)]
struct Late(Instant);

impl Cancel for Late {
    fn is_cancelled(&self) -> bool {
        Instant::now() >= self.0
    }
}

/// Asks with a scaled limit, longer again if the spy was too slow to get as far as hanging.
fn times_out(spy: &Spy, git: &GuardedGit, repo: &Path, question: &History<'_>) {
    let had = spy.sleepers().len();
    for (limit, late) in [(1, 9), (3, 9), (9, 60)] {
        // Cancelled only if the limit isn't kept.
        let late = Late(Instant::now() + Duration::from_secs(late));
        let limit = Duration::from_secs(limit);
        let out = git.history(repo, question, limit, Some(&late));
        assert!(
            matches!(out, Err(GitError::TimedOut)),
            "{question:?}: {out:?}"
        );
        if spy.sleepers().len() > had {
            wait_gone(&spy.wait_hung());
            return;
        }
    }
    panic!("the spy never reached its hang");
}

/// T-D2-48, 49: a cancelled question ends with its tree, and one past the output cap gives nothing.
#[test]
fn t48_cancel_and_cap() {
    let lab = Lab::new("h48");
    let (repo, about) = plain(&lab);
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    spy.rules(&json!([{ "sub": "log", "hang": true }]));
    let stop = Flag::default();
    std::thread::scope(|s| {
        let asked = s.spawn(|| git.history(&repo, &about.five()[3], LONG, Some(&stop)));
        wait_until("the call hangs", || !spy.sleepers().is_empty());
        stop.0.store(true, Ordering::SeqCst);
        let out = asked.join().expect("the asker");
        assert!(matches!(out, Err(GitError::Cancelled)), "{out:?}");
        wait_gone(&spy.wait_hung());
    });
    for (len, fits) in [(STDOUT_CAP, true), (STDOUT_CAP + 1, false)] {
        spy.rules(&json!([{ "sub": "log", "fake": true, "stdout": len }]));
        match ask(&git, &repo, &about.five()[4]) {
            Ok(Some(bytes)) => assert!(fits && bytes.len() == len),
            Err(GitError::OutputTooLarge) => assert!(!fits),
            other => panic!("{len}: {other:?}"),
        }
    }
}

/// T-D2-48, heavy: a question never gets more than 10 seconds, whatever its caller asks for.
#[test]
fn heavy_ten_seconds_at_most() {
    let lab = Lab::new("h48t");
    let (repo, about) = plain(&lab);
    let spy = lab.spy(true);
    spy.rules(&json!([{ "sub": "log", "hang": true }]));
    let git = lab.runner_at(Some(spy.located()));
    let (stop, done) = (Flag::default(), Flag::default());
    std::thread::scope(|s| {
        s.spawn(|| {
            for _ in 0..900 {
                if done.0.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            stop.0.store(true, Ordering::SeqCst);
        });
        let limit = Duration::from_secs(600);
        let out = git.history(&repo, &about.five()[4], limit, Some(&stop));
        done.0.store(true, Ordering::SeqCst);
        assert!(matches!(out, Err(GitError::TimedOut)), "{out:?}");
    });
}
