//! The local check (G2, N1 to N3, W3): T-P2.2-116 to 118, 120 (delete), 121 to 127.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::workspace::{
    PrepareRequest, Prepared, Unbrought, WorkspaceEnv, check_unbrought, init_repo, prepare,
    prepare_clone,
};
use svapna_agent::{CancelToken, ProjectConfigView};
use svapna_protocol::{ProjectConfig, ProjectConfigState, ReadOnlyReason, WorkspaceState};
use svapna_store::git::nested::check_nested;
use svapna_store::git::run::{At, Call, Cancel, Git, GitFail};
use svapna_store::{ChatId, WorkspaceRecord};

use crate::c_git::lab_prepare;
use crate::h::*;
use crate::local::*;

const MESSAGE: &str =
    "This project's git data leads somewhere svapna doesn't follow, so this chat can only read.";
const REASON: &str = "this project's git data leads somewhere svapna doesn't follow";

fn no_clone(lab: &Lab) {
    let mut left = std::fs::read_dir(&lab.svwt).into_iter().flatten();
    assert!(left.next().is_none(), "a clone folder was left");
}

fn assert_not_local(rec: &WorkspaceRecord, what: &str) {
    assert_eq!(rec.state, WorkspaceState::ReadOnly, "{what}: {rec:?}");
    assert_eq!(rec.reason, Some(ReadOnlyReason::NotLocal), "{what}");
    assert_eq!(rec.message.as_deref(), Some(MESSAGE), "{what}");
    assert!(rec.path.is_none(), "{what}: {rec:?}");
}

fn start(lab: &Lab, folder: &Path) -> (WorkspaceRecord, Vec<Value>) {
    let spy = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let rec = lab_prepare(lab, &env, &lab.chat_on(folder), folder);
    (rec, spy.calls())
}

fn copying() -> ProjectConfigView {
    let config = ProjectConfig {
        copy_ignored: vec![".env.local".to_owned(), "local-only".to_owned()],
        ..ProjectConfig::default()
    };
    ProjectConfigView {
        state: ProjectConfigState::Ok,
        exists: true,
        hash: Some("00".repeat(32)),
        acknowledged: Some(config.clone()),
        current: Some(config),
    }
}

fn start_copying(lab: &Lab, env: &WorkspaceEnv) -> WorkspaceRecord {
    let request = PrepareRequest {
        folder: &lab.repo,
        attempts: 0,
        cancel: &CancelToken::new(),
        config: Some(&copying),
        install: None,
    };
    match prepare_clone(env, &lab.store, &lab.chat(), &request, &mut |_| {}) {
        Prepared::Done(rec) => *rec,
        Prepared::Cancelled => panic!("cancelled"),
    }
}

/// T-P2.2-116, 117: a checkout that stops being local during a chat start gets no later call and no fetch; no workspace is left (G2, W3).
#[test]
fn t116_t117_chat_start() {
    let lab = Lab::new("t116a");
    let _ = lab.r1();
    lab.u();
    let dry = lab.spy(&json!({}));
    let rec = start_copying(&lab, &lab.env_with_git(Some(dry.exe.clone())));
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let ignored = rec.report.and_then(|r| r.ignored);
    assert!(ignored.is_some_and(|i| i.copied > 0), "nothing was copied");
    let calls = dry.calls();
    let fetches = calls.iter().filter(|c| c["sub"] == "fetch").count();
    assert_eq!(fetches, 1, "{:?}", brief(&calls));
    remove_clones(&lab);
    let mut states = Vec::new();
    let tried = stops_after_each(&lab, &calls, &mut |spy, what| {
        let rec = start_copying(&lab, &lab.env_with_git(Some(spy.exe.clone())));
        assert!(
            matches!(rec.state, WorkspaceState::ReadOnly | WorkspaceState::Failed),
            "{what}: {rec:?}"
        );
        assert!(
            rec.message
                .as_deref()
                .is_some_and(|m| m.contains(REASON) || m == MESSAGE),
            "{what}: {rec:?}"
        );
        no_clone(&lab);
        states.push(rec.state);
    });
    println!("{tried} of {} calls: {states:?}", calls.len());
    assert!(tried >= 10, "{:?}", brief(&calls));
}

fn remove_clones(lab: &Lab) {
    for e in std::fs::read_dir(&lab.svwt).into_iter().flatten().flatten() {
        svapna_agent::workspace::delete_clone_folder(&lab.env, &lab.store, &e.path());
    }
    no_clone(lab);
}

/// T-P2.2-116: a checkout that isn't local from the start gets no call at all (G2, N1).
#[test]
fn t116_from_the_start() {
    let lab = Lab::new("t116b");
    let _ = lab.r1();
    not_local(&lab.repo.join(".git"));
    let before = snap(&lab.repo);
    let sub = lab.repo.join("src");
    for folder in [&lab.repo, &sub] {
        let (rec, calls) = start(&lab, folder);
        assert_not_local(&rec, &folder.display().to_string());
        let read: Vec<Value> = calls.into_iter().filter(|c| reads(c, &lab.repo)).collect();
        assert!(read.is_empty(), "{:?}", brief(&read));
    }
    no_clone(&lab);
    same_snap(&before, &snap(&lab.repo), "the checkout");
}

fn one_brought_task(lab: &Lab) -> (ChatId, PathBuf, String) {
    let (chat, rec, clone) = lab.ready();
    let base = rec.baseline_commit.expect("baseline");
    put(&clone, "g.txt", "task one\n");
    let result = lab.commit(&chat, Some(&base), "one").expect("one");
    lab.record_task(&chat, "t1", Some(&base), &result);
    let commit = result.commit.expect("commit");
    lab.hg(
        &lab.repo,
        &["fetch", "-q", &clone.display().to_string(), "HEAD"],
    );
    lab.hg(&lab.repo, &["cherry-pick", &commit]);
    (chat, clone, commit)
}

fn unfinished(got: &Unbrought, what: &str) {
    assert!(
        matches!(got, Unbrought::Unknown(why) if why.contains(REASON)),
        "{what}: {got:?}"
    );
}

/// T-P2.2-116, 120: the check before a delete stops too, at each call, and answers that it couldn't finish; the clone stays (X2, G2).
#[test]
fn t116_t120_before_a_delete() {
    let lab = Lab::new("t116c");
    let _ = lab.r1();
    let (chat, clone, commit) = one_brought_task(&lab);
    let dry = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(dry.exe.clone()));
    assert_eq!(check_unbrought(&env, &lab.store, &chat), Unbrought::Clear);
    let calls = dry.calls();
    let tried = stops_after_each(&lab, &calls, &mut |spy, what| {
        let env = lab.env_with_git(Some(spy.exe.clone()));
        unfinished(&check_unbrought(&env, &lab.store, &chat), what);
    });
    assert!(tried >= 3, "{:?}", brief(&calls));

    let settings = Restore::settings(&lab.repo);
    not_local(&lab.repo.join(".git"));
    let spy = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    unfinished(&check_unbrought(&env, &lab.store, &chat), "from the start");
    assert!(!spy.calls().iter().any(|c| reads(c, &lab.repo)));
    assert_eq!(lab.hg(&clone, &["rev-parse", "HEAD"]), commit);
    drop(settings);
    assert_eq!(
        check_unbrought(&lab.env, &lab.store, &chat),
        Unbrought::Clear
    );
}

/// T-P2.2-116: `git init` in a plain folder below a repo that isn't local doesn't start (G2, N3).
#[test]
fn t116_init() {
    let lab = Lab::new("t116d");
    let _ = lab.r1();
    let plain = lab.repo.join("newdir");
    std::fs::create_dir_all(&plain).expect("newdir");
    not_local(&lab.repo.join(".git"));
    let spy = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let e = init_repo(&env, &plain).expect_err("git init ran");
    assert!(e.to_string().contains(REASON), "{e}");
    assert!(spy.calls().is_empty() && !plain.join(".git").exists());
}

fn runner(lab: &Lab, exe: &Path) -> Git {
    let hooks = lab.base().join("no-hooks");
    std::fs::create_dir_all(&hooks).expect("no-hooks");
    Git::new(exe.to_owned(), lab.home.clone(), hooks, None)
}

/// T-P2.2-116: each of the runner's checkout forms is checked before its call; a call elsewhere isn't (G2).
#[test]
fn t116_each_form() {
    let lab = Lab::new("t116e");
    let _ = lab.r1();
    let git_dir = lab.repo.join(".git");
    let tree = lab.base().join("tree");
    std::fs::create_dir_all(&tree).expect("tree");
    let forms = [
        ("in the checkout", At::Checkout(&lab.repo)),
        ("neutral", At::CheckoutNeutral(&lab.repo)),
        (
            "another work tree",
            At::CheckoutRepo {
                git_dir: &git_dir,
                work_tree: &tree,
            },
        ),
    ];
    let spy = lab.spy(&json!({}));
    let git = runner(&lab, &spy.exe);
    let call = || Call::new(["rev-parse", "--git-dir"]);
    for (what, at) in forms {
        let out = git
            .run(at, call())
            .unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(out.ok, "{what}");
    }
    assert_eq!(spy.calls().len(), 3);
    git.check_local(&lab.repo).expect("local");
    not_local(&git_dir);
    for (what, at) in forms {
        let e = git.run(at, call()).expect_err(what);
        assert!(matches!(e, GitFail::NotLocal), "{what}: {e:?}");
    }
    let e = git.check_local(&lab.repo).expect_err("not local");
    assert!(matches!(e, GitFail::NotLocal), "{e:?}");
    assert_eq!(spy.calls().len(), 3, "{:?}", brief(&spy.calls()));
    git.run(At::Nowhere, Call::new(["--version"]))
        .expect("a call elsewhere");
}

/// T-P2.2-117: a checkout that changes between its last call and the fetch stops the fetch (G2, W3).
#[test]
fn t117_right_before_the_fetch() {
    let lab = Lab::new("t117");
    let _ = lab.r1();
    let (rec, calls) = start(&lab, &lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready);
    remove_clones(&lab);
    let fetch = calls
        .iter()
        .position(|c| c["sub"] == "fetch")
        .expect("a fetch");
    assert!(!reads(&calls[fetch - 1], &lab.repo), "{:?}", brief(&calls));
    let spy = after_call(&lab, &calls, fetch - 1, &stop_action(&lab.repo));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let rec = lab_prepare(&lab, &env, &lab.chat(), &lab.repo);
    assert_ne!(rec.state, WorkspaceState::Ready);
    assert!(!spy.calls().iter().any(|c| c["sub"] == "fetch"));
    assert_eq!(spy.calls().len(), fetch, "{:?}", brief(&spy.calls()));
    no_clone(&lab);
}

/// T-P2.2-118: every git folder from the picked folder up to the drive root counts at a chat start (G2).
#[test]
fn t118_every_level_up_counts() {
    for (what, bad, empty, local) in [
        ("two levels up", "outer", false, false),
        ("one level up", "outer/mid", false, false),
        ("above an empty .git", "outer/mid/repo", true, false),
        ("beside", "outer/mid/beside", false, true),
    ] {
        let lab = Lab::new("t118");
        let picked = lab.base().join("outer/mid/repo");
        std::fs::create_dir_all(picked.join("src")).expect("folders");
        lab.hg(&picked, &["init", "-q"]);
        put(&picked, "src/a.txt", "a\n");
        lab.hg(&picked, &["add", "-A"]);
        lab.hg(&picked, &["commit", "-q", "-m", "one"]);
        let other = lab.base().join(bad);
        std::fs::create_dir_all(&other).expect("folders");
        lab.hg(&other, &["init", "-q"]);
        not_local(&other.join(".git"));
        let folder = if empty {
            std::fs::create_dir_all(picked.join("src/.git")).expect("empty .git");
            picked.join("src")
        } else {
            picked.clone()
        };
        let (rec, calls) = start(&lab, &folder);
        if local {
            assert_eq!(rec.state, WorkspaceState::Ready, "{what}: {rec:?}");
        } else {
            assert_not_local(&rec, what);
            assert!(!calls.iter().any(|c| reads(c, &picked)), "{what}");
            no_clone(&lab);
        }
    }
}

const PLACES: [&str; 8] = [
    "plain/nested",
    "node_modules/pkg",
    "build/out",
    "a/b/c/d/e/f",
    ".hidden/nested",
    "with space/nested",
    "\u{e9}t\u{e9}/\u{6587}\u{4ef6}",
    "src",
];

/// T-P2.2-121: a nested repo that can't be confirmed stops the start before the first call that lists the working tree, wherever it is (N1, N2).
#[test]
fn t121_nested_not_local() {
    let lab = Lab::new("t121a");
    let _ = lab.r1();
    for n in 0..300 {
        std::fs::create_dir_all(lab.repo.join(format!("many/{n}"))).expect("folders");
    }
    let stopped = |what: &str| {
        let (rec, calls) = start(&lab, &lab.repo);
        assert_not_local(&rec, what);
        let listed: Vec<Value> = calls.into_iter().filter(lists_tree).collect();
        assert!(listed.is_empty(), "{what}: {:?}", brief(&listed));
        no_clone(&lab);
    };
    let (rec, calls) = start(&lab, &lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    assert!(calls.iter().any(lists_tree));
    remove_clones(&lab);
    for place in PLACES.into_iter().chain(["many/299"]) {
        let folder = lab.repo.join(place);
        junk(&folder);
        stopped(place);
        std::fs::remove_file(folder.join(".git")).expect("remove");
    }
    let hidden = lab.repo.join("plain/nested");
    junk(&hidden);
    attributes(&hidden.join(".git"), "+h");
    stopped("a hidden pointer");
    attributes(&hidden.join(".git"), "-h");
    std::fs::remove_file(hidden.join(".git")).expect("remove");
    lab.hg(&hidden, &["init", "-q"]);
    not_local(&hidden.join(".git"));
    stopped("a real git folder");
}

fn attributes(path: &Path, change: &str) {
    let out = std::process::Command::new(r"C:\Windows\System32\attrib.exe")
        .arg(change)
        .arg(path)
        .output()
        .expect("attrib");
    assert!(out.status.success(), "{out:?}");
}

/// T-P2.2-121: good nested repos in the same places give a normal clone (N1, C2).
#[test]
fn t121_nested_good() {
    let lab = Lab::new("t121b");
    let _ = lab.r1();
    for place in PLACES.into_iter().filter(|p| *p != "src") {
        let folder = lab.repo.join(place);
        std::fs::create_dir_all(&folder).expect("folder");
        lab.hg(&folder, &["init", "-q"]);
        put(&folder, "n.txt", "n\n");
        lab.hg(&folder, &["add", "-A"]);
        lab.hg(&folder, &["commit", "-q", "-m", "n"]);
    }
    let (_, rec, clone) = lab.ready();
    let report = rec.report.expect("report");
    let skipped: Vec<&str> = report.skipped.iter().map(|s| s.path.as_str()).collect();
    for place in ["plain/nested", "a/b/c/d/e/f", ".hidden/nested"] {
        assert!(!clone.join(place).join("n.txt").exists(), "{place}");
        assert!(
            skipped.iter().any(|p| p.trim_end_matches('/') == place),
            "{place}: {skipped:?}"
        );
    }
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(120)
}

fn walk(top: &Path) -> Result<(), GitFail> {
    check_nested(top, None, soon())
}

/// Removes a folder link when the test ends, never what it leads to.
struct Link(PathBuf);

impl Link {
    fn new(link: PathBuf, target: &Path) -> Self {
        std::fs::create_dir_all(link.parent().expect("parent")).expect("parent");
        junction(&link, target);
        Self(link)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

/// T-P2.2-122: where each folder link leads, and a repo directly behind it, are checked; the walk never goes through one (N2).
#[test]
fn t122_folder_links() {
    let lab = Lab::new("t122");
    let base = lab.base().to_owned();
    let out = |rel: &str| {
        let p = base.join("elsewhere").join(rel);
        std::fs::create_dir_all(&p).expect("folder");
        p
    };
    let good = out("good");
    lab.hg(&good, &["init", "-q"]);
    let bad = out("bad");
    junk(&bad);
    let real = out("real");
    lab.hg(&real, &["init", "-q"]);
    not_local(&real.join(".git"));
    let above = out("above");
    junk(&out("above/deeper"));
    let wide = out("wide");
    for n in 0..2000 {
        junk(&out(&format!("wide/{n}")));
    }
    let gone = out("gone");
    let parent = lab.repo.join("links");
    for (what, target, ok) in [
        ("a plain folder", &out("plain"), true),
        ("a good repo", &good, true),
        ("a missing folder", &gone, true),
        ("its own parent", &parent, true),
        ("a repo that can't be confirmed", &bad, false),
        ("a repo with settings that can't be", &real, false),
        ("one step above one", &above, true),
        ("2,000 folders, one in each", &wide, true),
    ] {
        let link = Link::new(parent.join("link"), target);
        if *target == gone {
            std::fs::remove_dir(&gone).expect("remove the target");
        }
        let got = walk(&lab.repo);
        match got {
            Ok(()) => assert!(ok, "{what}: passed"),
            Err(e) => assert!(!ok && matches!(e, GitFail::NotLocal), "{what}: {e:?}"),
        }
        drop(link);
        assert!(!parent.join("link").exists());
    }
    walk(&lab.repo).expect("no links left");

    let (one, two) = (lab.repo.join("links/one"), lab.repo.join("links/two"));
    std::fs::create_dir_all(&two).expect("two");
    let first = Link::new(one.clone(), &two);
    std::fs::remove_dir(&two).expect("two");
    let second = Link::new(two, &one);
    let got = walk(&lab.repo);
    drop((first, second));
    assert!(matches!(got, Err(GitFail::NotLocal)), "{got:?}");

    let hop = Link::new(base.join("elsewhere/hop"), &bad);
    let far = Link::new(lab.repo.join("links/far"), &hop.0);
    let got = walk(&lab.repo);
    drop((far, hop));
    assert!(
        matches!(got, Err(GitFail::NotLocal)),
        "a link to a link: {got:?}"
    );
    let inner = Link::new(out("holds").join("inner"), &bad);
    let outer = Link::new(lab.repo.join("links/outer"), &base.join("elsewhere/holds"));
    let got = walk(&lab.repo);
    drop((outer, inner));
    got.expect("a second link, one step behind the first");
}

/// T-P2.2-122: symbolic links in the same places are never followed (N2).
#[test]
fn t122_symbolic_links() {
    let lab = Lab::new("t122s");
    let bad = lab.base().join("bad");
    junk(&bad);
    put(&lab.repo, "a.txt", "a\n");
    let file = symlink_file(&lab.repo.join("file"), &bad.join(".git"));
    let dir = symlink_dir(&lab.repo.join("dir"), lab.base());
    if !file || !dir {
        skip("T-P2.2-122", "symbolic links need Developer Mode");
        return;
    }
    walk(&lab.repo).expect("symbolic links pass");
}

/// T-P2.2-122, 125: a chat start with folder links to a plain folder, a good repo and a missing one makes its clone (N2).
#[test]
fn t122_a_start_with_links() {
    let lab = Lab::new("t122c");
    let _ = lab.r1();
    let outside = lab.base().join("outside");
    std::fs::create_dir_all(outside.join("good")).expect("outside");
    lab.hg(&outside.join("good"), &["init", "-q"]);
    let links = [
        Link::new(lab.repo.join("plain-link"), &lab.victim),
        Link::new(
            lab.repo.join("node_modules/good-link"),
            &outside.join("good"),
        ),
    ];
    let (rec, _) = start(&lab, &lab.repo);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let bad = outside.join("bad");
    junk(&bad);
    let stop = Link::new(lab.repo.join("node_modules/bad-link"), &bad);
    let (rec, calls) = start(&lab, &lab.repo);
    drop(stop);
    drop(links);
    assert_not_local(&rec, "a link to a repo that can't be confirmed");
    assert!(!calls.iter().any(lists_tree));
}

/// Acts at the nth look and gives up at the `cancel_at`th.
struct Looks<F: Fn(usize)> {
    seen: AtomicUsize,
    cancel_at: usize,
    act: F,
}

impl<F: Fn(usize)> std::fmt::Debug for Looks<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "looks {}", self.seen.load(Ordering::SeqCst))
    }
}

impl<F: Fn(usize)> Cancel for Looks<F> {
    fn is_cancelled(&self) -> bool {
        let n = self.seen.fetch_add(1, Ordering::SeqCst) + 1;
        (self.act)(n);
        n >= self.cancel_at
    }
}

fn looks<F: Fn(usize)>(cancel_at: usize, act: F) -> Looks<F> {
    Looks {
        seen: AtomicUsize::new(0),
        cancel_at,
        act,
    }
}

fn many_folders(top: &Path) {
    for a in 0..40 {
        for b in 0..99 {
            std::fs::create_dir_all(top.join(format!("t{a}/f{b}"))).expect("folders");
        }
    }
}

/// T-P2.2-123: a cancel, before or during, ends the walk at once, and an ended limit is never taken for local (N2, G1).
#[test]
fn t123_cancel_and_limit() {
    let lab = Lab::new("t123a");
    many_folders(&lab.repo);
    let token = CancelToken::new();
    token.cancel();
    let got = check_nested(&lab.repo, Some(&token), soon());
    assert!(matches!(got, Err(GitFail::Cancelled)), "{got:?}");
    let stop = looks(500, |_| {});
    let start = Instant::now();
    let got = check_nested(&lab.repo, Some(&stop), soon());
    assert!(matches!(got, Err(GitFail::Cancelled)), "{got:?}");
    assert!(start.elapsed() < Duration::from_secs(20));
    let seen = stop.seen.load(Ordering::SeqCst);
    assert!(seen < 520, "{seen} looks for a cancel at 500");
    let got = check_nested(&lab.repo, None, Instant::now());
    assert!(matches!(got, Err(GitFail::Timeout)), "{got:?}");
    let soon_over = looks(usize::MAX, |n| {
        if n == 100 {
            std::thread::sleep(Duration::from_millis(1500));
        }
    });
    let limit = Instant::now() + Duration::from_secs(1);
    let got = check_nested(&lab.repo, Some(&soon_over), limit);
    println!("the limit during the walk: {got:?}");
    assert!(!matches!(got, Err(GitFail::NotLocal | GitFail::Cancelled)));
}

/// T-P2.2-123: a cancel during a chat start's walk cancels the start within a second (N2, G1).
#[test]
fn t123_cancel_a_start() {
    let lab = Lab::new("t123b");
    let _ = lab.r1();
    let token = CancelToken::new();
    token.cancel();
    let chat = lab.chat();
    let start = Instant::now();
    let got = prepare(
        &lab.env,
        &lab.store,
        &chat,
        &lab.repo,
        0,
        &token,
        &mut |_| {},
    );
    assert!(matches!(got, Prepared::Cancelled));
    assert!(start.elapsed() < Duration::from_secs(5));
    no_clone(&lab);
}

fn icacls(path: &Path, args: &[&str]) {
    let out = std::process::Command::new(r"C:\Windows\System32\icacls.exe")
        .arg(path)
        .args(args)
        .output()
        .expect("icacls");
    assert!(out.status.success(), "{out:?}");
}

struct Unlisted(PathBuf);

impl Unlisted {
    fn new(path: PathBuf) -> Self {
        std::fs::create_dir_all(&path).expect("folder");
        icacls(&path, &["/deny", "*S-1-1-0:(RD)"]);
        assert!(std::fs::read_dir(&path).is_err(), "still listed");
        Self(path)
    }
}

impl Drop for Unlisted {
    fn drop(&mut self) {
        icacls(&self.0, &["/remove:d", "*S-1-1-0"]);
    }
}

/// T-P2.2-123: a folder that can't be listed is passed over, and a folder deleted during the walk is no reason to stop (N2).
#[test]
fn t123_unlisted_and_deleted() {
    let lab = Lab::new("t123c");
    std::fs::create_dir_all(lab.repo.join("other")).expect("other");
    let locked = Unlisted::new(lab.repo.join("locked"));
    walk(&lab.repo).expect("passed over");
    junk(&lab.repo.join("other"));
    let got = walk(&lab.repo);
    assert!(matches!(got, Err(GitFail::NotLocal)), "{got:?}");
    drop(locked);
    std::fs::remove_file(lab.repo.join("other/.git")).expect("remove");
    walk(&lab.repo).expect("listed again");

    let top = lab.base().join("shrinks");
    for n in 0..50 {
        std::fs::create_dir_all(top.join(format!("f{n}"))).expect("folders");
    }
    let shrink = looks(usize::MAX, |n| {
        if n == 1 {
            return;
        }
        for k in 0..50 {
            let _ = std::fs::remove_dir(top.join(format!("f{k}")));
        }
    });
    check_nested(&top, Some(&shrink), soon()).expect("deleted during the walk");
    assert!(shrink.seen.load(Ordering::SeqCst) > 1);
}

/// T-P2.2-123: a chat start in a checkout with a folder that can't be listed makes its clone (N2).
#[test]
fn t123_a_start_with_an_unlisted_folder() {
    let lab = Lab::new("t123d");
    let _ = lab.r1();
    let locked = Unlisted::new(lab.repo.join("node_modules/locked"));
    let (rec, _) = start(&lab, &lab.repo);
    drop(locked);
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
}

/// T-P2.2-124: the walk is made once per check: a later change counts at the next check, not in this one (N2).
#[test]
fn t124_one_walk_per_check() {
    let lab = Lab::new("t124");
    let _ = lab.r1();
    let nested = lab.repo.join("node_modules/pkg");
    std::fs::create_dir_all(&nested).expect("nested");
    let (_, calls) = start(&lab, &lab.repo);
    let first = calls.iter().position(lists_tree).expect("a listing call");
    let later = calls[first + 1..].iter().filter(|c| lists_tree(c)).count();
    assert!(later > 0, "{:?}", brief(&calls));
    let write = json!([{ "write": nested.join(".git"), "text": "junk\n" }]);
    let spy = after_call(&lab, &calls, first, &write);
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let rec = lab_prepare(&lab, &env, &lab.chat(), &lab.repo);
    assert!(nested.join(".git").is_file(), "the change was made");
    assert_eq!(rec.state, WorkspaceState::Ready, "{rec:?}");
    let (rec, _) = start(&lab, &lab.repo);
    assert_not_local(&rec, "the next check");
}

/// T-P2.2-125: a `.gitattributes` that is a link, or behind one, counts as absent; a real one and the git folder's own count (G2, N1 `filters`).
#[test]
fn t125_linked_attributes() {
    const LFS: &str = "*.bin filter=lfs\n";
    let lab = Lab::new("t125");
    let _ = lab.r1();
    let outside = lab.base().join("outside");
    put(&outside, ".gitattributes", LFS);
    put(&outside, "plain.txt", "p\n");
    let state = |what: &str, want: Option<ReadOnlyReason>| {
        let (rec, _) = start(&lab, &lab.repo);
        assert_eq!(rec.reason, want, "{what}: {rec:?}");
        assert_eq!(rec.state == WorkspaceState::Ready, want.is_none(), "{what}");
    };
    let real = put(&lab.repo, "sub/.gitattributes", LFS);
    state("a real one", Some(ReadOnlyReason::Filters));
    std::fs::remove_file(real).expect("remove");
    let own = put(&lab.repo, ".git/info/attributes", LFS);
    state("the git folder's own", Some(ReadOnlyReason::Filters));
    std::fs::remove_file(own).expect("remove");
    let link = Link::new(lab.repo.join("behind"), &outside);
    state("behind a folder link", None);
    drop(link);
    let link = Link::new(lab.repo.join("sub/.gitattributes"), &outside);
    state("a folder link of that name", None);
    drop(link);
    put(&lab.repo, "kept/.gitattributes", "*.txt text\n");
    put(&lab.repo, "kept/a.txt", "a\n");
    lab.hg(&lab.repo, &["add", "kept"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "attributes"]);
    std::fs::remove_dir_all(lab.repo.join("kept")).expect("remove");
    let link = Link::new(lab.repo.join("kept"), &outside);
    state("a tracked one, now behind a folder link", None);
    drop(link);
    let link = lab.repo.join(".gitattributes");
    if symlink_file(&link, &outside.join(".gitattributes")) {
        state("a file link", None);
    } else {
        skip("T-P2.2-125 file link", "file links need Developer Mode");
    }
}

/// T-P2.2-126: git is initialised beside a nested repo that can't be confirmed, and the checks then stop before the working tree is listed (N3, N1).
#[test]
fn t126_init_beside_a_nested_repo() {
    let lab = Lab::new("t126");
    lab.put("a.txt", "a\n");
    junk(&lab.repo.join("vendor/pkg"));
    init_repo(&lab.env, &lab.repo).expect("init");
    let (rec, calls) = start(&lab, &lab.repo);
    assert_not_local(&rec, "after init");
    assert!(!calls.iter().any(lists_tree), "{:?}", brief(&calls));
    no_clone(&lab);
}

fn best_of_5(mut run: impl FnMut()) -> Duration {
    (0..5)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed()
        })
        .min()
        .expect("five runs")
}

/// T-P2.2-127: the checks of one chat start and the walk of 4,000 folders stay quick (N2).
#[test]
fn t127_time() {
    let lab = Lab::new("t127");
    let _ = lab.r1();
    let (_, calls) = start(&lab, &lab.repo);
    let per_start = calls.iter().filter(|c| reads(c, &lab.repo)).count();
    assert!(per_start > 5, "{:?}", brief(&calls));
    let git = runner(&lab, &git_exe());
    let mut checks = || {
        for _ in 0..per_start {
            git.check_local(&lab.repo).expect("local");
        }
    };
    let plain = best_of_5(&mut checks);
    for n in 0..50 {
        let to = lab.base().join(format!("w{n}")).display().to_string();
        lab.hg(&lab.repo, &["worktree", "add", "-q", "--detach", &to]);
    }
    let worktrees = best_of_5(&mut checks);
    let wide = lab.base().join("wide");
    many_folders(&wide);
    let walked = best_of_5(|| walk(&wide).expect("local"));
    println!(
        "{per_start} checks: {plain:?}, with 50 worktrees {worktrees:?}; the walk of 4,000 folders: {walked:?}"
    );
    assert!(plain < Duration::from_secs(2), "{plain:?}");
    assert!(worktrees < Duration::from_secs(2), "{worktrees:?}");
    assert!(walked < Duration::from_secs(10), "{walked:?}");
}
