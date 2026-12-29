//! A file or folder that Windows refuses for a moment while the guards look at it: tried again, each time anew, and logged when it stays refused (T-M1-212 to 217).

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::time::{Duration, Instant};

use svapna_store::git::modes::{Access, GitError, GitMode, GuardedCall, GuardedGit};
use svapna_store::git::{FoundKind, GuardCheck};
use svapna_winsys::fsinfo::entry_info;
use svapna_winsys::fswrite::delete_opened;

use crate::found::icacls;
use crate::h::{
    Lab, assert_unread, files_below, junction, no_start, put, snap, wait_until, warnings,
};

/// Between two tries (Z37).
const WAIT: Duration = Duration::from_millis(50);
/// How long after a check has begun its entry is free again: before the first try that follows.
const MOMENT: Duration = Duration::from_millis(30);
/// A slow machine can miss the moment, and one check that met it is enough.
const TRIES: usize = 20;

const EVERYONE: &str = "*S-1-1-0";
const LIST_OR_READ: &str = "RD";
const LOOK: &str = "RA";
const DELETE: u32 = 0x0001_0000;
const SHARE_ALL: u32 = 7;

const ACCESS_DENIED: i32 = 5;
const SHARING_VIOLATION: i32 = 32;
const LOCK_VIOLATION: i32 = 33;

/// How the log tells of a refusal that stayed.
const UNREAD: &str = "couldn't read";
/// What no log line may hold.
const MARK: &str = "FILE-CONTENT";

type Checked = Result<(), GitError>;

fn deny(path: &Path, right: &str) {
    icacls(path, &["/deny", &format!("{EVERYONE}:({right})")]);
}

fn allow(path: &Path) {
    icacls(path, &["/remove:d", EVERYONE]);
}

/// A rule that stands until this is dropped.
struct Denied(PathBuf);

impl Denied {
    fn new(path: &Path, right: &str) -> Self {
        deny(path, right);
        Self(path.to_path_buf())
    }
}

impl Drop for Denied {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            allow(&self.0);
        }
    }
}

/// An entry of `memory.git`; the folder itself when `rel` is empty.
fn inside(lab: &Lab, rel: &str) -> PathBuf {
    if rel.is_empty() {
        lab.repo()
    } else {
        lab.repo().join(rel.replace('/', "\\"))
    }
}

/// Windows' code for a list of this folder or a read of this file.
fn refusal(path: &Path) -> Option<i32> {
    let got = if path.is_dir() {
        std::fs::read_dir(path).map(drop)
    } else {
        File::open(path).map(drop)
    };
    got.err().and_then(|e| e.raw_os_error())
}

/// The code for a look at the entry alone.
fn look_refusal(path: &Path) -> Option<i32> {
    entry_info(path).err().and_then(|e| e.raw_os_error())
}

/// Renames once nothing holds the entry.
fn moved(from: &Path, to: &Path) {
    let what = format!("{} can be moved", from.display());
    wait_until(&what, || std::fs::rename(from, to).is_ok());
}

fn copy(from: &Path, to: &Path) {
    if from.is_dir() {
        std::fs::create_dir_all(to).expect("a folder");
        for (rel, bytes) in files_below(from) {
            put(&to.join(rel), bytes);
        }
    } else {
        std::fs::copy(from, to).expect("a copy");
    }
}

/// An entry of `memory.git`, and what stands in its place when a refusal of it ends.
struct Swap {
    lab: Lab,
    git: GuardedGit,
    at: PathBuf,
    kept: PathBuf,
    next: PathBuf,
}

/// What one check said, how long it took, and what it logged.
struct Once {
    got: Checked,
    took: Duration,
    lines: Vec<String>,
}

impl Once {
    fn is_logged(&self) -> bool {
        self.lines.iter().any(|line| line.contains(UNREAD))
    }

    /// Whether the check met the refusal and saw the end of it.
    fn has_waited(&self) -> bool {
        self.took >= WAIT && !self.is_logged()
    }
}

impl Swap {
    fn new(rel: &str, make: impl FnOnce(&Lab, &Path, &Path)) -> Self {
        let lab = Lab::new("refusal");
        let at = inside(&lab, rel);
        if !at.exists() {
            std::fs::create_dir_all(&at).expect("a folder");
        }
        let (kept, next) = (lab.dir.join("kept"), lab.dir.join("next"));
        make(&lab, &at, &next);
        let git = lab.runner();
        git.check_memory(Access::Shared).expect("the control");
        Self {
            lab,
            git,
            at,
            kept,
            next,
        }
    }

    /// Refuses the entry, puts the other in its place once `check` has begun, and undoes both afterwards.
    fn once(&self, check: impl FnOnce(&GuardedGit) -> Checked) -> Once {
        let (at, kept, next) = (&self.at, &self.kept, &self.next);
        deny(at, LIST_OR_READ);
        assert_eq!(refusal(at), Some(ACCESS_DENIED), "the control");
        let go = Barrier::new(2);
        let ((got, took), lines) = std::thread::scope(|all| {
            all.spawn(|| {
                go.wait();
                std::thread::sleep(MOMENT);
                moved(at, kept);
                moved(next, at);
            });
            go.wait();
            warnings(|| {
                let from = Instant::now();
                (check(&self.git), from.elapsed())
            })
        });
        moved(at, next);
        moved(kept, at);
        allow(at);
        Once { got, took, lines }
    }
}

/// T-M1-212: a rule that refuses the entry and is gone at one of the next tries (G5, Z37).
#[test]
fn t212_a_refusal_that_passes() {
    for rel in ["objects/zz", "refs/heads", "hooks", "HEAD", "config"] {
        let swap = Swap::new(rel, |_, at, next| copy(at, next));
        let before = snap(&swap.lab.repo());
        let has_passed = (0..TRIES).any(|_| {
            let once = swap.once(|git| git.check_memory(Access::Shared));
            let is_silent = once.got.is_err() || !once.is_logged();
            assert!(is_silent, "{rel}: {:?}", once.lines);
            once.got.is_ok() && once.has_waited()
        });
        assert!(has_passed, "{rel}: never passed after a refusal");
        assert_eq!(snap(&swap.lab.repo()), before, "{rel}");
    }
}

/// A file that refuses every look until this handle closes, and is gone then.
fn going(lab: &Lab, rel: &str) -> File {
    let at = inside(lab, rel);
    wait_until("the last one is gone", || {
        look_refusal(&at) != Some(ACCESS_DENIED)
    });
    put(&at, MARK);
    let file = OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(SHARE_ALL)
        .open(&at)
        .expect("open to delete");
    delete_opened(&file).expect("delete");
    assert_eq!(look_refusal(&at), Some(ACCESS_DENIED), "the control: {rel}");
    file
}

/// Opened so that nothing else can read it.
fn held(lab: &Lab, rel: &str) -> File {
    let at = inside(lab, rel);
    let mut file = None;
    wait_until("the file is free", || {
        let open = OpenOptions::new().read(true).share_mode(0).open(&at);
        file = open.ok();
        file.is_some()
    });
    assert_eq!(refusal(&at), Some(SHARING_VIOLATION), "the control: {rel}");
    file.expect("a handle")
}

/// Opened as anyone may, with its bytes locked, so that it opens and no other handle can read it.
fn locked(lab: &Lab, rel: &str) -> File {
    let at = inside(lab, rel);
    let file = File::open(&at).expect("the file");
    file.lock().expect("a lock");
    let read = std::fs::read(&at).err().and_then(|e| e.raw_os_error());
    assert_eq!(read, Some(LOCK_VIOLATION), "the control: {rel}");
    file
}

/// T-M1-212: a file whose delete is pending, and one that another program holds (G5, Z37).
#[test]
fn t212_a_handle_that_closes() {
    let rows: [(&str, Take); 4] = [
        ("objects/zz/x", going),
        ("commondir", going),
        ("HEAD", held),
        ("config", held),
    ];
    each_passes(&rows);
}

/// T-M1-217 a: a lock on the bytes of a file that ends (G5, Z37).
#[test]
fn t217_a_lock_that_ends() {
    each_passes(&[("HEAD", locked), ("config", locked)]);
}

type Take = fn(&Lab, &str) -> File;

/// Each check meets a refusal that ends, and passes without a word.
#[track_caller]
fn each_passes(rows: &[(&str, Take)]) {
    for &(rel, take) in rows {
        let lab = Lab::new("handle");
        let git = lab.runner();
        let has_passed = (0..TRIES).any(|_| {
            let file = take(&lab, rel);
            let from = Instant::now();
            let (got, lines) = std::thread::scope(|all| {
                all.spawn(move || {
                    std::thread::sleep(MOMENT);
                    drop(file);
                });
                warnings(|| git.check_memory(Access::Shared))
            });
            let is_silent = got.is_err() || !lines.iter().any(|line| line.contains(UNREAD));
            assert!(is_silent, "{rel}: {lines:?}");
            got.is_ok() && from.elapsed() >= WAIT
        });
        assert!(has_passed, "{rel}: never passed after a refusal");
    }
}

/// The check fails with this number and names nothing, after three more tries and with no process started; gives what it logged.
fn assert_stays(row: &str, git: &GuardedGit, check: GuardCheck) -> Vec<String> {
    no_start(row, || {
        let from = Instant::now();
        let (got, lines) = warnings(|| git.check_memory(Access::Shared));
        assert_unread(row, got, check);
        assert!(from.elapsed() >= WAIT * 3, "{row}: three more tries");
        let call = GuardedCall::new(["rev-list", "refs/heads/live"]);
        assert_unread(row, git.memory(Access::Shared, call), check);
        lines
    })
}

/// The path in a log line, as D2 writes it: escaped once by the rule, and once more by the quotes of the log.
fn logged(line: &str) -> String {
    let (_, rest) = line.split_once("file=\"").expect("a path in quotes");
    let (path, _) = rest.split_once("\" ").expect("the end of the path");
    path.replace("\\\\", "\\")
}

/// One line has Windows' code and the path inside `memory.git`, and none has anything of what is outside it or in a file.
fn assert_said(row: &str, lab: &Lab, lines: &[String], code: i32, rel: &str) {
    let mut said = lines.iter().filter(|line| line.contains(UNREAD));
    let line = said.next().unwrap_or_else(|| panic!("{row}: {lines:?}"));
    assert_eq!(said.next(), None, "{row}: one line");
    assert!(line.contains(&format!("code={code} ")), "{row}: {line}");
    assert_eq!(logged(line), rel.replace('/', "\\\\"), "{row}: {line}");
    let above = lab.dir.file_name().expect("a name").to_string_lossy();
    let never = [
        &*above,
        "memory.git",
        "memory-tmp",
        "memory.state",
        ":\\",
        "repositoryformatversion",
        "refs/heads/live",
        MARK,
    ];
    for word in never {
        let has_it = lines.iter().any(|line| line.contains(word));
        assert!(!has_it, "{row}: {word} in {lines:?}");
    }
}

fn ready(label: &str) -> (Lab, GuardedGit) {
    let lab = Lab::new(label);
    let git = lab.runner();
    git.binary(GitMode::Memory).expect("git");
    (lab, git)
}

/// T-M1-213, 215: a rule that stays (G5, D2, Z37).
#[test]
fn t213_t215_a_rule_that_stays() {
    let rows = [
        ("objects/zz", GuardCheck::Contents),
        ("refs/heads", GuardCheck::Contents),
        ("hooks", GuardCheck::Contents),
        ("", GuardCheck::Contents),
        ("HEAD", GuardCheck::Head),
        ("config", GuardCheck::Config),
    ];
    for (rel, check) in rows {
        let row = format!("{rel:?}");
        let (lab, git) = ready("stays");
        let at = inside(&lab, rel);
        if !at.exists() {
            std::fs::create_dir_all(&at).expect("a folder");
        }
        let rule = Denied::new(&at, LIST_OR_READ);
        assert_eq!(refusal(&at), Some(ACCESS_DENIED), "{row}: the control");
        let lines = assert_stays(&row, &git, check);
        assert_said(&row, &lab, &lines, ACCESS_DENIED, rel);
        drop(rule);
        let (got, lines) = warnings(|| git.check_memory(Access::Shared));
        got.unwrap_or_else(|e| panic!("{row}, free again: {e:?}"));
        assert_eq!(lines, Vec::<String>::new(), "{row}, free again");
    }
}

/// T-M1-213, 215: check 1's three paths; those beside `memory.git` aren't named (G5, D2, Z37).
#[test]
fn t213_t215_a_look_that_stays_refused_in_check_1() {
    for name in ["memory.git", "memory-tmp", "memory.state.json"] {
        let (lab, git) = ready("look");
        let at = lab.home.join(name);
        if !at.exists() {
            put(&at, MARK);
        }
        let entry = Denied::new(&at, LOOK);
        // Whoever may list the folder may look at what is in it.
        let home = Denied::new(&lab.home, LIST_OR_READ);
        assert_eq!(look_refusal(&at), Some(ACCESS_DENIED), "{name}: control");
        let lines = assert_stays(name, &git, GuardCheck::Folders);
        assert_said(name, &lab, &lines, ACCESS_DENIED, "");
        drop(home);
        drop(entry);
        git.check_memory(Access::Shared)
            .unwrap_or_else(|e| panic!("{name}, free again: {e:?}"));
    }
}

/// T-M1-213, 215: a handle that stays open (G5, D2, Z37).
#[test]
fn t213_t215_a_handle_that_stays() {
    let rows: [(&str, Take, i32, GuardCheck); 4] = [
        ("objects/zz/x", going, ACCESS_DENIED, GuardCheck::Contents),
        ("commondir", going, ACCESS_DENIED, GuardCheck::Contents),
        ("HEAD", held, SHARING_VIOLATION, GuardCheck::Head),
        ("config", held, SHARING_VIOLATION, GuardCheck::Config),
    ];
    each_stays(&rows);
}

/// T-M1-217 b: a lock that stays (G5, D2, Z37).
#[test]
fn t217_a_lock_that_stays() {
    each_stays(&[
        ("HEAD", locked, LOCK_VIOLATION, GuardCheck::Head),
        ("config", locked, LOCK_VIOLATION, GuardCheck::Config),
    ]);
}

#[track_caller]
fn each_stays(rows: &[(&str, Take, i32, GuardCheck)]) {
    for &(rel, take, code, check) in rows {
        let (lab, git) = ready("open");
        let file = take(&lab, rel);
        let lines = assert_stays(rel, &git, check);
        assert_said(rel, &lab, &lines, code, rel);
        drop(file);
        git.check_memory(Access::Shared)
            .unwrap_or_else(|e| panic!("{rel}, free again: {e:?}"));
    }
}

/// T-M1-215: a name that could turn a line round, and a path that is too long for it (D2).
#[test]
fn t215_odd_names_are_escaped_and_long_paths_cut() {
    let deep = ["a"; 5].map(|letter| letter.repeat(240)).join("/");
    for (row, rel) in [
        ("odd", "objects/zz/a\u{202e}b".to_owned()),
        ("long", format!("objects/{deep}")),
    ] {
        let (lab, git) = ready("names");
        let file = going(&lab, &rel);
        let lines = assert_stays(row, &git, GuardCheck::Contents);
        let line = lines.iter().find(|line| line.contains(UNREAD));
        let line = line.unwrap_or_else(|| panic!("{row}: {lines:?}"));
        assert!(!line.contains('\u{202e}'), "{row}: {line:?}");
        let whole = rel.replace('/', "\\\\").replace('\u{202e}', "\\u{202e}");
        let path = logged(line);
        assert_eq!(path, whole[..whole.len().min(1024)], "{row}");
        drop(file);
    }
}

/// Fails if a check ever passes, and unless one that waited out the refusal says what is there now.
fn assert_anew(
    row: &str,
    rel: &str,
    make: impl FnOnce(&Lab, &Path, &Path),
    check: impl Fn(&GuardedGit) -> Checked,
    is_right: impl Fn(&GitError) -> bool,
) {
    let swap = Swap::new(rel, make);
    let victim = snap(&swap.lab.victim);
    let has_said = (0..TRIES).any(|_| {
        let once = swap.once(&check);
        let Err(error) = &once.got else {
            panic!("{row}: passed after {:?}", once.took);
        };
        is_right(error) && once.has_waited()
    });
    assert!(has_said, "{row}: never judged by what is there now");
    assert_eq!(snap(&swap.lab.victim), victim, "{row}: outside the home");
}

fn shared(git: &GuardedGit) -> Checked {
    git.check_memory(Access::Shared)
}

/// The checks of a call that may write `config` again.
fn exclusive(git: &GuardedGit) -> Checked {
    git.check_memory(Access::Exclusive(&git.begin()?))
}

fn is_found(error: &GitError, rel: &str, what: FoundKind) -> bool {
    let inside = Path::new(rel);
    matches!(error, GitError::Guard { check: GuardCheck::Contents, found: Some(found), is_unread: false }
        if found.inside == inside && found.what == what)
}

fn is_check(error: &GitError, wanted: GuardCheck) -> bool {
    matches!(error, GitError::Guard { check, found: None, is_unread: false } if *check == wanted)
}

fn link_out(lab: &Lab, _: &Path, next: &Path) {
    junction(next, &lab.victim);
}

fn with_second_name(lab: &Lab, at: &Path, next: &Path) {
    copy(at, next);
    std::fs::hard_link(next, lab.victim.join("second")).expect("a hard link");
}

/// T-M1-214: a folder that couldn't be listed and is a junction at the next try is never listed through it (G5, N1, Z37).
#[test]
fn t214_a_folder_that_became_a_link() {
    for rel in ["objects/zz", "refs/heads"] {
        assert_anew(rel, rel, link_out, shared, |error| {
            is_found(error, rel, FoundKind::Link)
        });
    }
}

/// T-M1-214: `hooks` that has something in it, or is a junction, at the next try (G5, Z37).
#[test]
fn t214_hooks_that_changed() {
    let with_file = |_: &Lab, _: &Path, next: &Path| put(&next.join("x"), "x");
    assert_anew("a hook", "hooks", with_file, shared, |error| {
        is_found(error, "hooks", FoundKind::Extra)
    });
    assert_anew("a junction", "hooks", link_out, shared, |error| {
        is_found(error, "hooks", FoundKind::Link)
    });
}

/// T-M1-214: `HEAD` and `config` are judged by the file that is there at the next try (G5, Z31, Z37).
#[test]
fn t214_a_file_that_changed() {
    let is_head = |error: &GitError| is_check(error, GuardCheck::Head);
    let is_config = |error: &GitError| is_check(error, GuardCheck::Config);
    let other = |_: &Lab, _: &Path, next: &Path| put(next, "ref: refs/heads/other\n");
    assert_anew("another HEAD", "HEAD", other, shared, is_head);
    let row = "a second name of HEAD";
    assert_anew(row, "HEAD", with_second_name, shared, is_head);
    let row = "config, a junction";
    assert_anew(row, "config", link_out, exclusive, is_config);
    let row = "a second name of config";
    assert_anew(row, "config", with_second_name, exclusive, is_config);
}

/// T-M1-217 c: what comes in the place of a locked file is read, and judged.
#[test]
fn t217_another_file_after_a_lock() {
    for (rel, check) in [("HEAD", GuardCheck::Head), ("config", GuardCheck::Config)] {
        let (lab, git) = ready("locked");
        let (at, kept) = (inside(&lab, rel), lab.dir.join("kept"));
        let file = locked(&lab, rel);
        let got = std::thread::scope(|all| {
            all.spawn(|| {
                std::thread::sleep(MOMENT);
                moved(&at, &kept);
                put(&at, MARK);
            });
            git.check_memory(Access::Shared)
        });
        assert!(got.is_err(), "{rel}: what was there before passed");
        drop(file);
        let got = git.check_memory(Access::Shared);
        let is_read = matches!(got, Err(GitError::NeedsExclusive));
        assert!(
            is_read || got.is_err_and(|error| is_check(&error, check)),
            "{rel}"
        );
    }
}

/// Whether a check that failed says that it was no look; `None` for one that asks for the exclusive lock.
fn has_not_looked(row: &str, got: &Checked) -> Option<bool> {
    match got {
        Err(GitError::Guard { is_unread, .. }) => Some(*is_unread),
        Err(GitError::NeedsExclusive) => None,
        other => panic!("{row}: {other:?}"),
    }
}

/// T-M1-216: something wrong in the place of a file that the checks read is no refusal, whatever Windows says when it is opened (issue 349).
#[test]
fn t216_what_is_wrong_is_no_refusal() {
    type Make = fn(&Lab, &Path);
    let rows: [(&str, Make); 5] = [
        ("nothing", |_, _| {}),
        ("a folder", |_, at| {
            std::fs::create_dir(at).expect("a folder");
        }),
        ("a junction", |lab, at| junction(at, &lab.victim)),
        ("other words", |_, at| put(at, MARK)),
        ("a file with two names", |lab, at| {
            put(at, "ref: refs/heads/live\n");
            std::fs::hard_link(at, lab.victim.join("second")).expect("a hard link");
        }),
    ];
    for name in ["HEAD", "config"] {
        for (what, make) in rows {
            let row = format!("{name}: {what}");
            let (lab, git) = ready("wrong");
            let at = inside(&lab, name);
            std::fs::remove_file(&at).expect("remove");
            make(&lab, &at);
            let shared = has_not_looked(&row, &git.check_memory(Access::Shared));
            assert_ne!(shared, Some(true), "{row}");
        }
    }
}

/// T-M1-216: a planted entry beside a refused one is never passed over, and the mark is there only when the refusal ended the check (issue 349).
#[test]
fn t216_a_plant_beside_a_refusal() {
    for (refused, planted) in [
        ("objects/zz", "objects/aa"),
        ("objects/aa", "objects/zz"),
        ("config", "objects/zz"),
        ("objects/zz", "commondir"),
    ] {
        let row = format!("{refused} refused, {planted} planted");
        let (lab, git) = ready("beside");
        let at = inside(&lab, refused);
        if !at.exists() {
            std::fs::create_dir_all(&at).expect("a folder");
        }
        let rule = Denied::new(&at, LIST_OR_READ);
        let plant = inside(&lab, planted);
        junction(&plant, &lab.victim);
        let got = git.check_memory(Access::Shared);
        let has_found = matches!(&got, Err(GitError::Guard { found: Some(_), .. }));
        assert_eq!(has_not_looked(&row, &got), Some(!has_found), "{row}");
        drop(rule);
        let got = git.check_memory(Access::Shared);
        assert_eq!(has_not_looked(&row, &got), Some(false), "{row}, free again");
        std::fs::remove_dir(&plant).expect("remove");
        git.check_memory(Access::Shared).expect("as it was");
    }
}
