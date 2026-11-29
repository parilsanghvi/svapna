//! Project identity with real temporary git repos (T-P1.2-20 project part,
//! 61 to 78, 81 to 85, 87, 89 (c, d), 104, 107 to 110, 123; A10, A11, A16,
//! P1 to P4, R3-4, S15 to S18, S24 to S26, S30 to S32).
#![expect(
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "short fixture names (a, p, x, y) mirror the case descriptions"
)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_store::layout::{folders_path, project_path, projects_dir};
use svapna_store::{
    AnswerError, Ask, GitStatus, Project, ProjectId, ProjectResolver, Resolution, ResolveError,
    Store, StoreError, canonical_path,
};

use super::support::{
    Home, TempDir, capture, commit, git, json_file, logged, read, repo, resolver, roots, s,
    snapshot, toplevel, write,
};

fn pid(r: Resolution) -> ProjectId {
    match r {
        Resolution::Project { project_id, .. } => project_id,
        Resolution::Ask { ask, .. } => panic!("unexpected ask: {ask:?}"),
    }
}

fn ask(r: Resolution) -> Ask {
    match r {
        Resolution::Ask { ask, .. } => ask,
        Resolution::Project { project_id, .. } => panic!("expected an ask, got {project_id}"),
    }
}

fn resolve(r: &ProjectResolver, p: &Path) -> Resolution {
    r.resolve(&s(p))
        .unwrap_or_else(|e| panic!("resolve {}: {e:?}", p.display()))
}

fn load(store: &Store, id: &ProjectId) -> Project {
    store.load_project(id).expect("project")
}

fn project_ids(store: &Store) -> Vec<ProjectId> {
    store
        .list_projects()
        .expect("projects")
        .into_iter()
        .map(|p| p.project_id)
        .collect()
}

fn candidate_ids(a: &Ask) -> BTreeSet<String> {
    a.candidates
        .iter()
        .map(|c| c.project_id.as_str().to_owned())
        .collect()
}

fn set(ids: &[&ProjectId]) -> BTreeSet<String> {
    ids.iter().map(|i| i.as_str().to_owned()).collect()
}

/// A fresh home, a folder for repos, and a resolver.
struct World {
    home: Home,
    repos: TempDir,
    r: ProjectResolver,
}

impl World {
    fn new(label: &str) -> Self {
        let home = Home::new(label);
        let repos = TempDir::new(&format!("{label}-repos"));
        let r = resolver(&home.store);
        Self { home, repos, r }
    }

    fn store(&self) -> &Arc<Store> {
        &self.home.store
    }

    /// A daemon restart: new store and resolver (pending asks are lost).
    fn restart(&mut self) {
        self.home.reopen();
        self.r = resolver(&self.home.store);
    }

    fn repo(&self, name: &str, commits: &[&str]) -> PathBuf {
        let p = self.repos.join(name);
        repo(&p, commits);
        p
    }
}

/// Replaces the repo at `p` with a new one whose root differs.
fn replace_repo(p: &Path, commits: &[&str]) {
    super::support::remove_tree(p);
    repo(p, commits);
}

/// T-P1.2-61: the same repo picked twice, and after a restart, gets the same
/// id; one project file with the repo's roots and top level (A10, P1, P2).
#[test]
fn t61_same_repo_twice() {
    let mut w = World::new("t61");
    let a = w.repo("repoA", &["a1", "a2", "a3"]);
    let first = pid(resolve(&w.r, &a));
    assert_eq!(pid(resolve(&w.r, &a)), first);
    w.restart();
    assert_eq!(pid(resolve(&w.r, &a)), first);
    assert_eq!(project_ids(w.store()), vec![first.clone()]);
    let p = load(w.store(), &first);
    assert_eq!(p.root_commits, roots(&a));
    assert_eq!(canonical_path(&p.last_known_path), canonical_path(&s(&a)));
}

/// T-P1.2-62: a subfolder resolves to the repo's project, and
/// `lastKnownPath` is git's top level with backslashes (P1, S31).
#[test]
fn t62_subfolder() {
    let w = World::new("t62");
    let a = w.repo("repoA", &["a1"]);
    let deep = a.join("src").join("deep");
    std::fs::create_dir_all(&deep).expect("deep");
    let id = pid(resolve(&w.r, &a));
    assert_eq!(pid(resolve(&w.r, &deep)), id);
    assert_eq!(load(w.store(), &id).last_known_path, toplevel(&a));
}

/// T-P1.2-63: a moved repo keeps its id and `lastKnownPath` follows it (A10,
/// P2).
#[test]
fn t63_moved_repo() {
    let w = World::new("t63");
    let one = w.repo("one", &["a1"]);
    let id = pid(resolve(&w.r, &one));
    let two = w.repos.join("two");
    std::fs::rename(&one, &two).expect("move");
    assert_eq!(pid(resolve(&w.r, &two)), id);
    assert_eq!(load(w.store(), &id).last_known_path, toplevel(&two));
    assert_eq!(project_ids(w.store()).len(), 1);
}

/// T-P1.2-64: a second clone shares the project; `lastKnownPath` follows the
/// latest pick (A10, P2).
#[test]
fn t64_second_clone() {
    let w = World::new("t64");
    let a = w.repo("repoA", &["a1", "a2"]);
    let id = pid(resolve(&w.r, &a));
    let b = w.repos.join("clone");
    git(
        &w.repos.path,
        &["clone", "-q", "--no-hardlinks", &s(&a), &s(&b)],
    );
    assert_eq!(pid(resolve(&w.r, &b)), id);
    assert_eq!(load(w.store(), &id).last_known_path, toplevel(&b));
    assert_eq!(pid(resolve(&w.r, &a)), id);
    assert_eq!(load(w.store(), &id).last_known_path, toplevel(&a));
}

/// T-P1.2-65: a repo replaced at a known path produces an ask naming the
/// folder and the old project; nothing changes until it is answered (A10,
/// P2, P3, S17).
#[test]
fn t65_replaced_repo_asks() {
    let w = World::new("t65");
    let p = w.repo("P", &["a1"]);
    let x = pid(resolve(&w.r, &p));
    replace_repo(&p, &["b1"]);
    let before = snapshot(&projects_dir(w.home.root()));
    let a = ask(resolve(&w.r, &p));
    assert_eq!(a.folder, s(&p));
    assert_eq!(candidate_ids(&a), set(&[&x]));
    assert_eq!(snapshot(&projects_dir(w.home.root())), before);
    // S17: the same pick gives the same ask.
    assert_eq!(ask(resolve(&w.r, &p)).ask_id, a.ask_id);
}

/// The T-P1.2-66 setup: X for repoA at P1, Y for repoB at P2, then a clone of
/// repoA moved into P2.
fn disagreement(w: &World) -> (PathBuf, ProjectId, ProjectId, Ask) {
    let p1 = w.repo("P1", &["a1", "a2"]);
    let p2 = w.repo("P2", &["b1"]);
    let x = pid(resolve(&w.r, &p1));
    let y = pid(resolve(&w.r, &p2));
    std::fs::rename(&p2, w.repos.join("B-away")).expect("move B away");
    git(
        &w.repos.path,
        &["clone", "-q", "--no-hardlinks", &s(&p1), &s(&p2)],
    );
    let a = ask(resolve(&w.r, &p2));
    (p2, x, y, a)
}

/// T-P1.2-66: a commit match and a path match on different projects produce
/// an ask listing both (A10, P2, P3, S25).
#[test]
fn t66_commit_vs_path_asks() {
    let w = World::new("t66");
    let (p2, x, y, a) = disagreement(&w);
    assert_eq!(a.folder, s(&p2));
    assert_eq!(candidate_ids(&a), set(&[&x, &y]));
}

/// T-P1.2-67: answering an ask (P3, P4, S25, S32).
#[test]
fn t67_answering() {
    // (a) "same as X" in the commit-vs-path case.
    let w = World::new("t67a");
    let (p2, x, y, a) = disagreement(&w);
    let y_file = read(&project_path(w.home.root(), &y));
    let other = ProjectId::parse("019ad000-0000-7000-8000-00000000beef").expect("id");
    // (c) a valid id that is not a candidate; (f) malformed choices.
    for bad in [other.as_str(), "NEW", "../x", ""] {
        let e = w.r.answer(&a.ask_id, bad).expect_err(bad);
        assert!(matches!(e, AnswerError::InvalidChoice), "{bad}: {e:?}");
    }
    assert!(
        w.r.pending_asks().iter().any(|p| p.ask_id == a.ask_id),
        "ask dropped by a bad answer"
    );
    assert_eq!(w.r.answer(&a.ask_id, x.as_str()).expect("answer X"), x);
    let px = load(w.store(), &x);
    assert!(roots(&p2).is_subset(&px.root_commits));
    assert_eq!(
        canonical_path(&px.last_known_path),
        canonical_path(&s(&p2)),
        "S32: lastKnownPath did not move"
    );
    assert_eq!(
        read(&project_path(w.home.root(), &y)),
        y_file,
        "S32: another candidate changed"
    );
    let folders = json_file(&folders_path(w.home.root()));
    assert_eq!(folders["v"], json!(1));
    let entries = folders["folders"].as_object().expect("folders map");
    assert!(
        entries
            .values()
            .any(|e| e["projectId"] == json!(x.as_str())),
        "{folders}"
    );
    // (d) answered twice; (e) unknown ask.
    assert!(matches!(
        w.r.answer(&a.ask_id, x.as_str()),
        Err(AnswerError::UnknownAsk)
    ));
    assert!(matches!(
        w.r.answer("019ad000-0000-7000-8000-000000000000", "new"),
        Err(AnswerError::UnknownAsk)
    ));
    assert!(matches!(
        w.r.answer("../../x", "new"),
        Err(AnswerError::UnknownAsk)
    ));
    // The remembered answer suppresses the repeat ask (Y still path-matches).
    assert_eq!(pid(resolve(&w.r, &p2)), x);

    // (b) "new" in the replaced-repo case.
    let w = World::new("t67b");
    let p = w.repo("P", &["a1"]);
    let x = pid(resolve(&w.r, &p));
    replace_repo(&p, &["b1"]);
    let a = ask(resolve(&w.r, &p));
    let n = w.r.answer(&a.ask_id, "new").expect("new");
    assert_ne!(n, x);
    assert!(svapna_store::is_lowercase_uuid(n.as_str()) && n.as_str().as_bytes()[14] == b'7');
    assert_eq!(load(w.store(), &n).root_commits, roots(&p));
    assert_eq!(pid(resolve(&w.r, &p)), n);
}

/// T-P1.2-68: an answered ask is not asked again, also in another spelling
/// and after a restart, until the folder's roots change (A16, S16, S25).
#[test]
fn t68_answer_remembered_until_roots_change() {
    let mut w = World::new("t68");
    let (p2, x, _y, a) = disagreement(&w);
    w.r.answer(&a.ask_id, x.as_str()).expect("answer");
    assert_eq!(pid(resolve(&w.r, &p2)), x);
    let upper = PathBuf::from(s(&p2).to_uppercase());
    assert_eq!(pid(resolve(&w.r, &upper)), x);
    w.restart();
    assert_eq!(pid(resolve(&w.r, &p2)), x);
    // A third repo at the folder, overlapping neither: asked again.
    replace_repo(&p2, &["c1"]);
    let again = ask(resolve(&w.r, &p2));
    assert!(candidate_ids(&again).contains(x.as_str()));
}

/// T-P1.2-69: a new repo gets a new id and a complete project file (A10,
/// D2, P2, R1, S22).
#[test]
fn t69_new_repo_new_id() {
    let w = World::new("t69");
    let a = w.repo("A", &["a1"]);
    let b = w.repo("B", &["b1"]);
    let ia = pid(resolve(&w.r, &a));
    let ib = pid(resolve(&w.r, &b));
    assert_ne!(ia, ib);
    for (id, dir) in [(&ia, &a), (&ib, &b)] {
        let f = json_file(&project_path(w.home.root(), id));
        assert_eq!(f["v"], json!(1));
        assert_eq!(f["projectId"], json!(id.as_str()));
        let file_roots: BTreeSet<String> =
            serde_json::from_value(f["rootCommits"].clone()).expect("roots");
        assert_eq!(file_roots, roots(dir));
        assert_eq!(f["lastKnownPath"], json!(toplevel(dir)));
        assert!(super::support::is_rfc3339_utc(
            f["createdAt"].as_str().unwrap_or_default()
        ));
    }
}

/// T-P1.2-70: a non-git folder is keyed by its own path (A10, P1, P2).
#[test]
fn t70_non_git_by_path() {
    let w = World::new("t70");
    let n = w.repos.dir("N");
    let r1 = resolve(&w.r, &n);
    assert!(
        matches!(
            r1,
            Resolution::Project {
                git: GitStatus::Ok,
                ..
            }
        ),
        "{r1:?}"
    );
    let id = pid(r1);
    assert_eq!(pid(resolve(&w.r, &n)), id);
    assert!(load(w.store(), &id).root_commits.is_empty());
    let sub = w.repos.dir("N\\sub");
    assert_ne!(pid(resolve(&w.r, &sub)), id);
    let m = w.repos.join("M");
    std::fs::rename(&n, &m).expect("move");
    assert_ne!(pid(resolve(&w.r, &m)), id);
}

fn file_url(p: &Path) -> String {
    format!("file:///{}", s(p).replace('\\', "/"))
}

/// T-P1.2-71 and T-P1.2-72: a shallow clone is keyed by path with no roots;
/// unshallowed, its roots bind to that project (A16, R3-4, S15).
#[test]
fn t71_t72_shallow_clone() {
    let w = World::new("t71");
    let a = w.repo("repoA", &["a1", "a2", "a3"]);
    let sdir = w.repos.join("S");
    git(
        &w.repos.path,
        &["clone", "-q", "--depth", "1", &file_url(&a), &s(&sdir)],
    );
    assert_eq!(
        git(&sdir, &["rev-parse", "--is-shallow-repository"]),
        "true"
    );
    let id = pid(resolve(&w.r, &sdir));
    assert_eq!(pid(resolve(&w.r, &sdir)), id);
    assert!(
        load(w.store(), &id).root_commits.is_empty(),
        "a shallow clone stored a root"
    );
    git(&sdir, &["fetch", "-q", "--unshallow"]);
    assert_eq!(
        pid(resolve(&w.r, &sdir)),
        id,
        "S15: id changed when roots appeared"
    );
    assert_eq!(load(w.store(), &id).root_commits, roots(&a));
}

/// T-P1.2-71 (b): a shallow clone of a known repo is its own path-keyed
/// project, never a commit match through its boundary commit.
#[test]
fn t71b_shallow_clone_of_known_repo() {
    let w = World::new("t71b");
    let a = w.repo("repoA", &["a1", "a2", "a3"]);
    let x = pid(resolve(&w.r, &a));
    let sdir = w.repos.join("S");
    git(
        &w.repos.path,
        &["clone", "-q", "--depth", "1", &file_url(&a), &s(&sdir)],
    );
    let id = pid(resolve(&w.r, &sdir));
    assert_ne!(id, x);
    assert!(load(w.store(), &id).root_commits.is_empty());
}

/// T-P1.2-73: an empty repo is keyed by path; its first commit binds the
/// root; a move is then followed (A10, A16, R3-4, S24, P4).
#[test]
fn t73_empty_repo_then_first_commit() {
    let w = World::new("t73");
    let e = w.repo("E", &[]);
    let id = pid(resolve(&w.r, &e));
    assert_eq!(pid(resolve(&w.r, &e)), id);
    assert!(load(w.store(), &id).root_commits.is_empty());
    commit(&e, "first");
    assert_eq!(pid(resolve(&w.r, &e)), id);
    assert_eq!(load(w.store(), &id).root_commits, roots(&e));
    let e2 = w.repos.join("E2");
    std::fs::rename(&e, &e2).expect("move");
    assert_eq!(pid(resolve(&w.r, &e2)), id);
}

/// Makes an orphan branch `name` with one commit, then goes back to `main`.
fn orphan_branch(dir: &Path, name: &str, commit_name: &str) {
    git(dir, &["checkout", "-q", "--orphan", name]);
    git(dir, &["rm", "-rq", "--cached", "."]);
    commit(dir, commit_name);
    git(dir, &["checkout", "-q", "-f", "main"]);
}

/// T-P1.2-74: roots come from HEAD and every local branch; switching
/// branches or an unborn HEAD does not change the project (S24).
#[test]
fn t74_branches_and_unborn_head() {
    let w = World::new("t74");
    let a = w.repo("repoA", &["a1", "a2"]);
    orphan_branch(&a, "pages", "p1");
    git(&a, &["checkout", "-q", "-f", "pages"]);
    let id = pid(resolve(&w.r, &a));
    git(&a, &["checkout", "-q", "-f", "main"]);
    assert_eq!(pid(resolve(&w.r, &a)), id);
    assert_eq!(load(w.store(), &id).root_commits, roots(&a));
    assert_eq!(roots(&a).len(), 2);
    git(&a, &["checkout", "-q", "--orphan", "unborn"]);
    assert_eq!(
        pid(resolve(&w.r, &a)),
        id,
        "unborn HEAD with other branches"
    );
    git(&a, &["checkout", "-q", "-f", "main"]);
    let c = w.repos.join("clone");
    git(
        &w.repos.path,
        &["clone", "-q", "--no-hardlinks", &s(&a), &s(&c)],
    );
    assert_eq!(pid(resolve(&w.r, &c)), id, "a clone with only main local");
}

/// T-P1.2-75: several roots are stored and a match on any of them counts (P1,
/// R3-4, S24).
#[test]
fn t75_several_roots() {
    let w = World::new("t75");
    let ab = w.repo("AB", &["a1"]);
    orphan_branch(&ab, "other", "o1");
    git(
        &ab,
        &[
            "merge",
            "-q",
            "--allow-unrelated-histories",
            "-m",
            "merge",
            "other",
        ],
    );
    git(&ab, &["branch", "-q", "-D", "other"]);
    let both = roots(&ab);
    assert_eq!(both.len(), 2);
    let id = pid(resolve(&w.r, &ab));
    assert_eq!(load(w.store(), &id).root_commits, both);
    // A repo holding only the second root's history.
    let second = git(&ab, &["rev-list", "--max-parents=0", "HEAD"])
        .lines()
        .map(str::trim)
        .find(|l| git(&ab, &["log", "-1", "--format=%s", l]) == "o1")
        .expect("o1 root")
        .to_owned();
    git(&ab, &["branch", "-q", "o1-only", &second]);
    let only = w.repos.join("only-other");
    git(
        &w.repos.path,
        &[
            "clone",
            "-q",
            "--no-hardlinks",
            "--single-branch",
            "--branch",
            "o1-only",
            &s(&ab),
            &s(&only),
        ],
    );
    assert_eq!(roots(&only), BTreeSet::from([second]));
    assert_eq!(pid(resolve(&w.r, &only)), id);
    assert_eq!(load(w.store(), &id).last_known_path, toplevel(&only));
}

fn short_name(p: &Path) -> Option<String> {
    let v = super::support::powershell_out(&format!(
        "(New-Object -ComObject Scripting.FileSystemObject).GetFolder('{}').ShortPath",
        s(p).replace('\'', "''")
    ));
    (!v.is_empty() && !v.eq_ignore_ascii_case(&s(p))).then_some(v)
}

fn junction(link: &Path, target: &Path) {
    let st = std::process::Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J", &s(link), &s(target)])
        .output()
        .expect("mklink");
    assert!(st.status.success(), "mklink /J failed");
}

/// T-P1.2-76: paths that differ in case or spelling match; `lastKnownPath` is
/// git's top level for a repo and the folder as picked otherwise (A10, P1,
/// S18, S31).
#[test]
fn t76_spellings_match() {
    let w = World::new("t76");
    let a = w.repo("RepoA", &["a1"]);
    let plain = w.repos.dir("PlainÜnï");
    for dir in [&a, &plain] {
        let id = pid(resolve(&w.r, dir));
        let base = s(dir);
        let parent = s(dir.parent().expect("parent"));
        let name = dir
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let mut spellings = vec![
            base.to_lowercase(),
            base.to_uppercase(),
            format!("{base}\\"),
            base.replace('\\', "/"),
            format!("{parent}\\.\\{name}"),
            format!("{parent}\\x\\..\\{name}"),
            format!("\\\\?\\{base}"),
        ];
        if let Some(short) = short_name(dir) {
            spellings.push(short);
        }
        let link = w.repos.join(&format!("link-{name}"));
        junction(&link, dir);
        spellings.push(s(&link));
        for sp in &spellings {
            assert_eq!(pid(resolve(&w.r, Path::new(sp))), id, "spelling {sp}");
            let lkp = load(w.store(), &id).last_known_path;
            if dir == &a {
                assert_eq!(canonical_path(&lkp), canonical_path(&base), "{sp}");
            } else {
                assert_eq!(
                    lkp, *sp,
                    "non-git lastKnownPath is not the folder as picked"
                );
            }
        }
        assert!(w.r.pending_asks().is_empty(), "a spelling raised an ask");
        let _ = std::fs::remove_dir(&link);
    }
    assert_eq!(project_ids(w.store()).len(), 2);
}

/// A marker script outside the repo: writes `<name>.marker` next to itself.
fn marker_script(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(format!("{name}.bat"));
    write(
        &p,
        format!("@echo off\r\necho ran > \"%~dp0{name}.marker\"\r\n"),
    );
    p
}

/// T-P1.2-77: repo-config execution hooks do not run (P1a, S27, A11).
#[test]
fn t77_repo_config_hooks_do_not_run() {
    let w = World::new("t77");
    let hooks = w.repos.dir("hooks");
    let a = w.repo("repoA", &["a1"]);
    let want = roots(&a);
    let fwd = |p: &Path| s(p).replace('\\', "/");
    let fs = marker_script(&hooks, "fsmonitor");
    git(&a, &["config", "core.fsmonitor", &fwd(&fs)]);
    let id = pid(resolve(&w.r, &a));
    assert_eq!(load(w.store(), &id).root_commits, want);
    git(&a, &["config", "--unset", "core.fsmonitor"]);
    // Through include.path, and the other command hooks.
    let inc = hooks.join("included.gitconfig");
    let fs2 = marker_script(&hooks, "included");
    write(&inc, format!("[core]\n\tfsmonitor = {}\n", fwd(&fs2)));
    git(&a, &["config", "include.path", &fwd(&inc)]);
    for (key, name) in [
        ("core.pager", "pager"),
        ("core.sshCommand", "ssh"),
        ("core.askPass", "askpass"),
    ] {
        let m = marker_script(&hooks, name);
        git(&a, &["config", key, &fwd(&m)]);
    }
    git(&a, &["config", "core.fsmonitor", "true"]);
    assert_eq!(pid(resolve(&w.r, &a)), id);
    let markers: Vec<_> = super::support::names(&hooks)
        .into_iter()
        .filter(|n| n.ends_with(".marker"))
        .collect();
    assert!(markers.is_empty(), "a repo hook ran: {markers:?}");
}

/// T-P1.2-78: hostile folder names are passed as one argument, never through
/// a shell (P1a, S27).
#[test]
fn t78_hostile_folder_names() {
    let w = World::new("t78");
    for name in [
        "a&mkdir pwned&b",
        "x^y",
        "%PATH%",
        "$(calc)",
        "-C",
        "--exec-path=evil",
        "-c core.fsmonitor=evil",
        "sp ace's",
        "Ünïcode",
    ] {
        let d = w.repos.join(name);
        repo(&d, &[&format!("c-{}", name.len())]);
        let id = pid(resolve(&w.r, &d));
        assert_eq!(load(w.store(), &id).root_commits, roots(&d), "{name}");
    }
    for dir in [&w.repos.path, &w.home.dir.path, &std::env::temp_dir()] {
        assert!(
            !dir.join("pwned").exists(),
            "a shell ran in {}",
            dir.display()
        );
    }
}

/// T-P1.2-81: a linked worktree resolves to its main repo's project and never
/// moves `lastKnownPath`; a submodule resolves as its own repo (S26, P4).
#[test]
fn t81_worktree_and_submodule() {
    let w = World::new("t81");
    let r = w.repo("R", &["a1"]);
    let x = pid(resolve(&w.r, &r));
    let lkp = load(w.store(), &x).last_known_path;
    let wt = w.repos.join("W");
    git(&r, &["worktree", "add", "-q", &s(&wt)]);
    assert_eq!(pid(resolve(&w.r, &wt)), x);
    assert_eq!(
        load(w.store(), &x).last_known_path,
        lkp,
        "a worktree moved lastKnownPath"
    );
    assert_eq!(w.r.pending_asks(), vec![]);
    assert_eq!(pid(resolve(&w.r, &r)), x);

    let sub_src = w.repo("subsrc", &["s1"]);
    let sup = w.repo("super", &["p1"]);
    git(
        &sup,
        &[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "-q",
            "add",
            &s(&sub_src),
            "sub",
        ],
    );
    git(&sup, &["commit", "-q", "-m", "add sub"]);
    let sub = sup.join("sub");
    let sup_id = pid(resolve(&w.r, &sup));
    let sub_id = pid(resolve(&w.r, &sub));
    assert_ne!(sub_id, sup_id);
    assert_eq!(load(w.store(), &sub_id).root_commits, roots(&sub));
}

/// T-P1.2-82: a path that does not exist, a file, or a relative path is a
/// typed error and creates nothing (S18).
#[test]
fn t82_bad_picks() {
    let w = World::new("t82");
    let file = w.repos.join("file.txt");
    write(&file, "x");
    let before = snapshot(w.home.root());
    assert!(matches!(
        w.r.resolve(&s(&w.repos.join("nope"))),
        Err(ResolveError::FolderNotFound)
    ));
    assert!(matches!(
        w.r.resolve(&s(&file)),
        Err(ResolveError::NotAFolder)
    ));
    assert!(matches!(
        w.r.resolve("relative\\dir"),
        Err(ResolveError::FolderNotFound)
    ));
    assert_eq!(snapshot(w.home.root()), before);
}

/// T-P1.2-83: several commit matches: exactly one also path-matching is used
/// silently; otherwise an ask lists them all (S25).
#[test]
fn t83_several_commit_matches() {
    let w = World::new("t83");
    let (p2, x, _y, a) = disagreement(&w);
    let z = w.r.answer(&a.ask_id, "new").expect("new");
    assert_eq!(pid(resolve(&w.r, &p2)), z, "(a) the one path match");
    let p3 = w.repos.join("P3");
    git(
        &w.repos.path,
        &["clone", "-q", "--no-hardlinks", &s(&p2), &s(&p3)],
    );
    let b = ask(resolve(&w.r, &p3));
    assert!(candidate_ids(&b).is_superset(&set(&[&x, &z])), "{b:?}");
    w.r.answer(&b.ask_id, z.as_str()).expect("answer z");
    assert_eq!(pid(resolve(&w.r, &p3)), z, "(c) remembered");
}

fn names_of_projects(root: &Path) -> Vec<String> {
    super::support::names(&projects_dir(root))
        .into_iter()
        .filter(|n| n != "folders.json")
        .collect()
}

/// T-P1.2-84: project ids never change, and a chat keeps its project id
/// across moves (P4, D2).
#[test]
fn t84_ids_never_change() {
    let w = World::new("t84");
    let a = w.repo("A", &["a1"]);
    let id = pid(resolve(&w.r, &a));
    let chat = w.store().create_chat(&id, &s(&a)).expect("chat").chat_id;
    let moved = w.repos.join("A-moved");
    std::fs::rename(&a, &moved).expect("move");
    assert_eq!(pid(resolve(&w.r, &moved)), id);
    commit(&moved, "more");
    assert_eq!(pid(resolve(&w.r, &moved)), id);
    assert_eq!(names_of_projects(w.home.root()), vec![format!("{id}.json")]);
    let loaded = Store::open(w.home.root()).load_chat(&chat).expect("chat");
    assert_eq!(loaded.meta.project_id, id);
}

/// T-P1.2-85 (store level): a pending ask is re-sent for the same folder;
/// it does not survive a restart, and the next pick asks again (S17).
#[test]
fn t85_pending_ask_and_restart() {
    let mut w = World::new("t85");
    let p = w.repo("P", &["a1"]);
    pid(resolve(&w.r, &p));
    replace_repo(&p, &["b1"]);
    let a1 = ask(resolve(&w.r, &p));
    assert_eq!(ask(resolve(&w.r, &p)).ask_id, a1.ask_id);
    assert_eq!(w.r.pending_asks().len(), 1);
    w.restart();
    assert!(matches!(
        w.r.answer(&a1.ask_id, "new"),
        Err(AnswerError::UnknownAsk)
    ));
    let a2 = ask(resolve(&w.r, &p));
    assert_ne!(a2.ask_id, a1.ask_id);
}

/// T-P1.2-87: nothing is written inside the picked folder, for every kind of
/// folder (A11, N1, S27).
#[test]
fn t87_picked_folder_unchanged() {
    let w = World::new("t87");
    let a = w.repo("A", &["a1", "a2"]);
    let shallow = w.repos.join("S");
    git(
        &w.repos.path,
        &["clone", "-q", "--depth", "1", &file_url(&a), &s(&shallow)],
    );
    let empty = w.repo("E", &[]);
    let bare = w.repos.join("bare.git");
    git(&w.repos.path, &["clone", "-q", "--bare", &s(&a), &s(&bare)]);
    let wt = w.repos.join("WT");
    git(&a, &["worktree", "add", "-q", &s(&wt)]);
    let plain = w.repos.dir("plain");
    let fsm = w.repo("FSM", &["f1"]);
    git(&fsm, &["config", "core.fsmonitor", "true"]);
    let before = snapshot(&w.repos.path);
    for d in [&a, &shallow, &empty, &bare, &wt, &plain, &fsm] {
        if let Resolution::Project { project_id, .. } = resolve(&w.r, d) {
            let chat = w
                .store()
                .create_chat(&project_id, &s(d))
                .expect("chat")
                .chat_id;
            let rec = |v| super::support::obj(v);
            w.store()
                .append_message(&chat, &rec(json!({ "n": 1 })))
                .expect("msg");
            w.store()
                .append_task(&chat, &rec(json!({ "t": 1 })))
                .expect("task");
            w.store()
                .append_log(&chat, &rec(json!({ "e": 1 })))
                .expect("log");
        }
    }
    let after = snapshot(&w.repos.path);
    let changed: Vec<_> = after
        .iter()
        .filter(|(k, v)| before.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .chain(before.keys().filter(|k| !after.contains_key(*k)).cloned())
        .collect();
    assert!(
        changed.is_empty(),
        "written inside a picked folder: {changed:?}"
    );
}

/// T-P1.2-89 (c, d): a project file whose inner id differs is damaged and
/// never used; bad `folders.json` entries are ignored one by one (S6, S30).
#[test]
fn t89cd_mismatched_ids_on_disk() {
    let w = World::new("t89c");
    let a = w.repo("A", &["a1"]);
    let id = pid(resolve(&w.r, &a));
    let f = project_path(w.home.root(), &id);
    let mut v = json_file(&f);
    v["projectId"] = json!("019ad000-0000-7000-8000-0000000000aa");
    write(&f, serde_json::to_vec(&v).expect("json"));
    let e = w.r.resolve(&s(&a)).expect_err("damaged");
    assert!(
        matches!(&e, ResolveError::Store(StoreError::Damaged { file, .. }) if file == &f),
        "{e:?}"
    );

    let w = World::new("t89d");
    let (p2, x, _y, a) = disagreement(&w);
    w.r.answer(&a.ask_id, x.as_str()).expect("answer");
    let fp = folders_path(w.home.root());
    let mut v = json_file(&fp);
    let map = v["folders"].as_object_mut().expect("map");
    let good = map.values().next().expect("entry").clone();
    let mut bad1 = good.clone();
    bad1["projectId"] = json!("..\\x");
    let mut bad2 = good;
    bad2["projectId"] = json!("019ad000-0000-7000-8000-00000000cafe");
    map.insert("c:\\elsewhere\\one".to_owned(), bad1);
    map.insert("c:\\elsewhere\\two".to_owned(), bad2);
    write(&fp, serde_json::to_vec(&v).expect("json"));
    assert_eq!(pid(resolve(&w.r, &p2)), x, "the good entry stopped working");
}

type ProjectEdit = Box<dyn Fn(&mut Value)>;

/// T-P1.2-104: a damaged project file fails the resolve with a typed error
/// naming it; it is never rewritten and no new project is made (S6).
#[test]
fn t104_damaged_project_file() {
    let edits: [(&str, ProjectEdit); 3] = [
        (
            "rootCommits string",
            Box::new(|v| v["rootCommits"] = json!("abc")),
        ),
        (
            "projectId not a uuid",
            Box::new(|v| v["projectId"] = json!("nope")),
        ),
        (
            "v missing",
            Box::new(|v| {
                v.as_object_mut().expect("obj").remove("v");
            }),
        ),
    ];
    for (name, edit) in &edits {
        let w = World::new("t104");
        let a = w.repo("A", &["a1"]);
        let id = pid(resolve(&w.r, &a));
        let f = project_path(w.home.root(), &id);
        let mut v = json_file(&f);
        edit(&mut v);
        write(&f, serde_json::to_vec(&v).expect("json"));
        let before = snapshot(&projects_dir(w.home.root()));
        let e = w.r.resolve(&s(&a)).expect_err(name);
        assert!(
            matches!(&e, ResolveError::Store(StoreError::Damaged { file, .. }) if file == &f),
            "{name}: {e:?}"
        );
        assert_eq!(snapshot(&projects_dir(w.home.root())), before, "{name}");
    }
    let w = World::new("t104b");
    let a = w.repo("A", &["a1"]);
    let id = pid(resolve(&w.r, &a));
    let f = project_path(w.home.root(), &id);
    write(&f, "{not json");
    assert!(matches!(
        w.r.resolve(&s(&a)),
        Err(ResolveError::Store(StoreError::Damaged { .. }))
    ));
    // A project file that is missing.
    std::fs::remove_file(&f).expect("rm");
    let e = w.store().load_project(&id).expect_err("missing");
    assert!(
        matches!(&e, StoreError::Damaged { file, .. } if file == &f),
        "{e:?}"
    );
}

/// T-P1.2-20 (project and folders.json part): a project file with a higher
/// `v` is "newer format" and untouched; a `folders.json` with a higher `v` is
/// ignored with a warning (R1, S30).
#[test]
fn t20_project_and_folders_newer_format() {
    let w = World::new("t20p");
    let a = w.repo("A", &["a1"]);
    let id = pid(resolve(&w.r, &a));
    let f = project_path(w.home.root(), &id);
    let mut v = json_file(&f);
    v["v"] = json!(2);
    write(&f, serde_json::to_vec(&v).expect("json"));
    let before = read(&f);
    assert!(matches!(
        w.r.resolve(&s(&a)),
        Err(ResolveError::Store(StoreError::NewerFormat {
            version: 2,
            ..
        }))
    ));
    assert_eq!(read(&f), before);

    let w = World::new("t20f");
    let (p2, x, _y, a) = disagreement(&w);
    w.r.answer(&a.ask_id, x.as_str()).expect("answer");
    let fp = folders_path(w.home.root());
    let mut v = json_file(&fp);
    v["v"] = json!(2);
    write(&fp, serde_json::to_vec(&v).expect("json"));
    let (r, events) = capture(|| w.r.resolve(&s(&p2)));
    let again = ask(r.expect("resolve"));
    assert!(logged(&events, &["folders.json"]), "no warning: {events:?}");
    w.r.answer(&again.ask_id, x.as_str()).expect("answer again");
    assert_eq!(json_file(&fp)["v"], json!(1), "not rewritten fresh");
}

/// T-P1.2-107: a matched project's roots grow to the union and never shrink
/// (S24).
#[test]
fn t107_roots_union() {
    let w = World::new("t107");
    let a = w.repo("A", &["a1"]);
    let id = pid(resolve(&w.r, &a));
    let ra = roots(&a);
    orphan_branch(&a, "extra", "n1");
    let grown = roots(&a);
    assert_eq!(grown.len(), 2);
    assert_eq!(pid(resolve(&w.r, &a)), id);
    assert_eq!(load(w.store(), &id).root_commits, grown);
    git(&a, &["branch", "-q", "-D", "extra"]);
    assert_eq!(roots(&a), ra);
    assert_eq!(pid(resolve(&w.r, &a)), id);
    assert_eq!(load(w.store(), &id).root_commits, grown, "the union shrank");
}

/// T-P1.2-108: tags and remote-tracking refs are not roots (S24).
#[test]
fn t108_tags_and_remotes_are_not_roots() {
    let w = World::new("t108");
    let a = w.repo("A", &["a1"]);
    let b = w.repo("B", &["b1"]);
    let y = pid(resolve(&w.r, &b));
    let c = w.repos.join("C");
    git(
        &w.repos.path,
        &["clone", "-q", "--no-hardlinks", &s(&a), &s(&c)],
    );
    git(&c, &["remote", "add", "b", &s(&b)]);
    git(&c, &["fetch", "-q", "b"]);
    git(&c, &["checkout", "-q", "--orphan", "tmp"]);
    git(&c, &["rm", "-rq", "--cached", "."]);
    commit(&c, "tagged");
    let tagged = git(&c, &["rev-parse", "HEAD"]);
    git(&c, &["tag", "t", &tagged]);
    git(&c, &["checkout", "-q", "-f", "main"]);
    git(&c, &["branch", "-q", "-D", "tmp"]);
    let x = pid(resolve(&w.r, &a));
    assert_eq!(pid(resolve(&w.r, &c)), x);
    assert_ne!(x, y);
    let px = load(w.store(), &x);
    assert_eq!(
        px.root_commits,
        roots(&a),
        "a tag or remote ref root was added"
    );
    assert!(!px.root_commits.contains(&tagged));
}

/// T-P1.2-109: the folder-to-project record: a whole file with `v`, never the
/// source of `lastKnownPath`; a missing file is no error (S25, S16).
#[test]
fn t109_folders_record() {
    let w = World::new("t109");
    let (p2, x, _y, a) = disagreement(&w);
    assert!(!folders_path(w.home.root()).exists());
    w.r.answer(&a.ask_id, x.as_str()).expect("answer");
    let v = json_file(&folders_path(w.home.root()));
    assert_eq!(v["v"], json!(1));
    let (key, entry) = v["folders"]
        .as_object()
        .expect("map")
        .iter()
        .next()
        .expect("entry");
    assert_eq!(canonical_path(key), canonical_path(&s(&p2)));
    assert_eq!(entry["projectId"], json!(x.as_str()));
    let seen: BTreeSet<String> = serde_json::from_value(entry["roots"].clone()).expect("roots");
    assert_eq!(seen, roots(&p2));
    let leftovers: Vec<_> = super::support::names(&projects_dir(w.home.root()))
        .into_iter()
        .filter(|n| n.contains(".tmp."))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    std::fs::remove_file(folders_path(w.home.root())).expect("rm");
    let again = ask(resolve(&w.r, &p2));
    assert!(candidate_ids(&again).contains(x.as_str()));
}

/// T-P1.2-110: a bare repo is keyed by path (S26).
#[test]
fn t110_bare_repo() {
    let w = World::new("t110");
    let a = w.repo("A", &["a1"]);
    let bare = w.repos.join("B.git");
    git(&w.repos.path, &["clone", "-q", "--bare", &s(&a), &s(&bare)]);
    let id = pid(resolve(&w.r, &bare));
    assert_eq!(pid(resolve(&w.r, &bare)), id);
    assert!(load(w.store(), &id).root_commits.is_empty());
    assert_ne!(pid(resolve(&w.r, &a)), id);
}

/// T-P1.2-123: a damaged `folders.json` is ignored with a warning, the ask
/// comes back, and the next answer rewrites it fresh (S30).
#[test]
fn t123_damaged_folders_record() {
    let w = World::new("t123");
    let (p2, x, _y, a) = disagreement(&w);
    w.r.answer(&a.ask_id, x.as_str()).expect("answer");
    let fp = folders_path(w.home.root());
    write(&fp, "{not json");
    let (r, events) = capture(|| w.r.resolve(&s(&p2)));
    let again = ask(r.expect("no error to the client"));
    assert!(logged(&events, &["folders.json"]), "{events:?}");
    w.r.answer(&again.ask_id, x.as_str()).expect("answer");
    let v = json_file(&fp);
    assert_eq!(v["v"], json!(1));
    assert_eq!(v["folders"].as_object().map(serde_json::Map::len), Some(1));
}
