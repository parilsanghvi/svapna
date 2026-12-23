//! The fake runner (FR): a small repo in memory behind the resolver's seam, which logs each read and can answer, hold or fail it. RG puts the same log around the real runner.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use svapna_memory::{
    Checkout, CheckoutGit, CheckoutRead, CodeRef, CommitId, RefResult, RefResults, Resolver,
};
use svapna_store::git::modes::{GitError, GuardedGit};
use svapna_store::git::run::{Cancel, Out};

use crate::build::project_id;
use crate::h::{far, wait_until};

pub const ORIGIN_HEAD: &str = "refs/remotes/origin/HEAD";
pub const MAIN: &str = "refs/heads/main";

/// GR4's seven calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    V1,
    V2,
    V3,
    V4,
    V5,
    V6,
    V7,
}

/// Whether this is a full id as git prints it.
pub fn is_id(text: &str) -> bool {
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    matches!(text.len(), 40 | 64) && text.chars().all(hex)
}

/// GV: which form these arguments are, or `None`.
fn form(args: &[&str], stdin: Option<&[u8]>) -> Option<Form> {
    match (args, stdin) {
        (
            [
                "cat-file",
                "-Z",
                "--batch-check=%(objectname) %(objecttype)",
            ],
            Some(names),
        ) if names.ends_with(b"\0") => Some(Form::V1),
        (["grep", "-F", "-w", "-q", "-e", _, id, "--", _], None) if is_id(id) => Some(Form::V2),
        (["symbolic-ref", "-q", ORIGIN_HEAD], None) => Some(Form::V3),
        (["for-each-ref", merged, "--format=%(refname)", "--stdin"], Some(names))
            if names.ends_with(b"\n") =>
        {
            is_id(merged.strip_prefix("--merged=")?).then_some(Form::V4)
        }
        (["symbolic-ref", "-q", "HEAD"], None) => Some(Form::V5),
        (
            [
                "rev-parse",
                "--verify",
                "-q",
                "--end-of-options",
                "HEAD^{commit}",
            ],
            None,
        ) => Some(Form::V6),
        (["for-each-ref", "--format=%(refname)", "--stdin"], Some(names))
            if names.ends_with(b"\n") =>
        {
            Some(Form::V7)
        }
        _ => None,
    }
}

/// One read, as the resolver asked for it.
#[derive(Debug, Clone)]
pub struct Call {
    pub form: Form,
    /// How many of its form came before it, since the log was last taken.
    pub nth: usize,
    pub git_dir: PathBuf,
    pub args: Vec<String>,
    pub stdin: Vec<u8>,
    pub limit: Duration,
    pub at: Instant,
}

impl Call {
    /// The names V1 or the lines V4 or V7 were asked for.
    pub fn names(&self) -> Vec<String> {
        let text = String::from_utf8(self.stdin.clone()).expect("text");
        let end = if self.form == Form::V1 { '\0' } else { '\n' };
        let names = text.strip_suffix(end).expect("an ended name");
        names.split(end).map(str::to_owned).collect()
    }

    /// V2's symbol, commit and path.
    pub fn searched(&self) -> (&str, &str, &str) {
        assert_eq!(self.form, Form::V2);
        (&self.args[5], &self.args[6], &self.args[8])
    }

    /// Whether an argument or stdin holds this.
    pub fn holds(&self, text: &str) -> bool {
        let stdin = String::from_utf8_lossy(&self.stdin);
        self.args.iter().any(|arg| arg.contains(text)) || stdin.contains(text)
    }
}

/// Every read so far.
#[derive(Default)]
struct Log {
    calls: Mutex<Vec<Call>>,
    counts: Mutex<BTreeMap<Form, usize>>,
    odd: Mutex<Vec<String>>,
}

impl Log {
    fn add(&self, read: &CheckoutRead<'_>) -> Option<Call> {
        let Some(form) = form(read.args, read.stdin) else {
            let mut odd = self.odd.lock().expect("odd");
            odd.push(format!("{:?} {:?}", read.args, read.stdin));
            return None;
        };
        if read.limit > Duration::from_secs(10) || read.limit.is_zero() {
            let mut odd = self.odd.lock().expect("odd");
            odd.push(format!("{form:?} was given {:?}", read.limit));
        }
        let mut calls = self.calls.lock().expect("calls");
        let mut counts = self.counts.lock().expect("counts");
        let count = counts.entry(form).or_default();
        let nth = *count;
        *count += 1;
        let call = Call {
            form,
            nth,
            git_dir: read.git_dir.to_owned(),
            args: read.args.iter().map(|arg| (*arg).to_owned()).collect(),
            stdin: read.stdin.unwrap_or_default().to_vec(),
            limit: read.limit,
            at: Instant::now(),
        };
        calls.push(call.clone());
        Some(call)
    }

    fn all(&self) -> Vec<Call> {
        let odd = self.odd.lock().expect("odd");
        assert!(odd.is_empty(), "not a form of GR4: {odd:?}");
        self.calls.lock().expect("calls").clone()
    }

    fn take(&self) -> Vec<Call> {
        let all = self.all();
        self.counts.lock().expect("counts").clear();
        self.calls.lock().expect("calls").clear();
        all
    }
}

pub fn forms(calls: &[Call]) -> Vec<Form> {
    calls.iter().map(|call| call.form).collect()
}

/// What a commit has at a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thing {
    /// A file of these words.
    File(String),
    Folder,
}

pub fn file(words: &str) -> Thing {
    Thing::File(words.to_owned())
}

/// The commit id this number stands for.
pub fn c(n: u32) -> String {
    format!("c{n:039x}")
}

/// A file's blob id, which follows from its content alone.
pub fn blob_id(words: &str) -> String {
    let mix = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    let hash = words.bytes().fold(0xcbf2_9ce4_8422_2325, mix);
    format!("b0b{hash:037x}")
}

/// The repo the fake answers from.
#[derive(Debug, Clone, Default)]
pub struct World {
    pub commits: BTreeMap<String, BTreeMap<String, Thing>>,
    /// Each ref and the commit it names, which need not be there.
    pub refs: BTreeMap<String, String>,
    pub origin_head: Option<String>,
    /// The refs merged into the default branch.
    pub merged: BTreeSet<String>,
    pub head: Option<String>,
}

impl World {
    pub fn commit(&mut self, id: &str, files: &[(&str, Thing)]) {
        let own = |(path, thing): &(&str, Thing)| ((*path).to_owned(), thing.clone());
        self.commits
            .insert(id.to_owned(), files.iter().map(own).collect());
    }

    pub fn set(&mut self, name: &str, commit: &str) {
        self.refs.insert(name.to_owned(), commit.to_owned());
    }

    pub fn put(&mut self, commit: &str, path: &str, thing: Thing) {
        let files = self.commits.get_mut(commit).expect("a commit");
        files.insert(path.to_owned(), thing);
    }

    fn look_up(&self, name: &str) -> Option<String> {
        if let Some(name) = name.strip_suffix("^{commit}") {
            let id = self.refs.get(name).map(String::as_str);
            let id = id.or_else(|| self.described(name)).unwrap_or(name);
            return self
                .commits
                .contains_key(id)
                .then(|| format!("{id} commit"));
        }
        let (commit, path) = name.split_once(':')?;
        Some(match self.commits.get(commit)?.get(path)? {
            Thing::File(words) => format!("{} blob", blob_id(words)),
            Thing::Folder => format!("{} tree", c(0xf01d)),
        })
    }

    /// The one commit git takes a missing ref of `git describe`'s form for.
    fn described(&self, name: &str) -> Option<&str> {
        let (_, hex) = name.rsplit_once("-g")?;
        let hex = hex.to_ascii_lowercase();
        let mut ids = self.commits.keys().filter(|id| id.starts_with(&hex));
        let id = ids.next().filter(|_| hex.len() >= 4)?;
        ids.next().is_none().then_some(id)
    }

    /// V1's whole answer.
    pub fn answers(&self, call: &Call) -> Vec<String> {
        let line = |name: String| self.look_up(&name).unwrap_or(format!("{name} missing"));
        call.names().into_iter().map(line).collect()
    }

    fn answer(&self, call: &Call) -> Result<Out, GitError> {
        match call.form {
            Form::V1 => ended(&self.answers(call)),
            Form::V2 => {
                let (symbol, commit, path) = call.searched();
                let found = match self.commits.get(commit).and_then(|files| files.get(path)) {
                    Some(Thing::File(words)) => words.split(' ').any(|word| word == symbol),
                    _ => false,
                };
                if found { said("") } else { exit(1, "") }
            }
            Form::V3 => line_or_1(self.origin_head.as_deref()),
            Form::V4 => {
                let mut text = String::new();
                for name in call.names() {
                    if self.merged.contains(&name) {
                        let _ = writeln!(text, "{name}");
                    }
                }
                said(text)
            }
            Form::V5 => line_or_1(self.head.as_deref()),
            Form::V6 => {
                let head = self.head.as_ref().and_then(|name| self.refs.get(name));
                line_or_1(head.map(String::as_str))
            }
            Form::V7 => {
                let asked = call.names();
                let below = |name: &String, asked: &String| {
                    let rest = name.strip_prefix(asked.as_str());
                    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                };
                let mut text = String::new();
                for name in self.refs.keys() {
                    if asked.iter().any(|asked| below(name, asked)) {
                        let _ = writeln!(text, "{name}");
                    }
                }
                said(text)
            }
        }
    }
}

pub type Answer = Result<Out, GitError>;

/// Exit 0 with this on stdout.
#[expect(clippy::unnecessary_wraps, reason = "a script's answer is a Result")]
pub fn said(stdout: impl Into<Vec<u8>>) -> Answer {
    Ok(Out {
        ok: true,
        code: Some(0),
        stdout: stdout.into(),
        stderr: String::new(),
    })
}

/// These lines as V1 ends them.
pub fn ended(lines: &[String]) -> Answer {
    said(
        lines
            .iter()
            .fold(String::new(), |all, line| all + line + "\0"),
    )
}

pub fn exit(code: i32, stderr: &str) -> Answer {
    Err(GitError::Exit {
        code: Some(code),
        stderr_head: stderr.to_owned(),
    })
}

fn line_or_1(line: Option<&str>) -> Answer {
    line.map_or_else(|| exit(1, ""), |line| said(format!("{line}\n")))
}

/// Answers a read in the world's place, or leaves it to the world.
type Script = Arc<dyn Fn(&Call, &dyn Cancel) -> Option<Answer> + Send + Sync>;

#[derive(Default)]
pub struct Fake {
    world: Mutex<World>,
    script: Mutex<Option<Script>>,
    log: Log,
}

impl Fake {
    pub fn new(world: World) -> Arc<Self> {
        Arc::new(Self {
            world: Mutex::new(world),
            ..Self::default()
        })
    }

    pub fn change(&self, change: impl FnOnce(&mut World)) {
        change(&mut self.world.lock().expect("world"));
    }

    pub fn script(
        &self,
        script: impl Fn(&Call, &dyn Cancel) -> Option<Answer> + Send + Sync + 'static,
    ) {
        *self.script.lock().expect("script") = Some(Arc::new(script));
    }

    pub fn unscript(&self) {
        *self.script.lock().expect("script") = None;
    }

    /// Every read since the last time this was asked.
    pub fn take(&self) -> Vec<Call> {
        self.log.take()
    }

    pub fn calls(&self) -> Vec<Call> {
        self.log.all()
    }

    /// How many reads of this form there were since the last [`Fake::take`].
    pub fn count(&self, form: Form) -> usize {
        self.calls().iter().filter(|call| call.form == form).count()
    }
}

impl CheckoutGit for Fake {
    fn read(&self, read: CheckoutRead<'_>) -> Answer {
        let Some(call) = self.log.add(&read) else {
            return exit(129, "not a form of GR4");
        };
        let script = self.script.lock().expect("script").clone();
        let scripted = script.and_then(|script| script(&call, read.cancel));
        let world = || self.world.lock().expect("world").answer(&call);
        scripted.unwrap_or_else(world)
    }
}

/// The real runner with the fake's log (RG).
pub struct Real {
    git: GuardedGit,
    log: Log,
}

impl Real {
    pub fn new(git: GuardedGit) -> Arc<Self> {
        Arc::new(Self {
            git,
            log: Log::default(),
        })
    }

    pub fn take(&self) -> Vec<Call> {
        self.log.take()
    }
}

impl CheckoutGit for Real {
    fn read(&self, read: CheckoutRead<'_>) -> Answer {
        self.log.add(&read);
        self.git.read(read)
    }
}

/// A cancel the test sets.
#[derive(Debug, Default)]
pub struct Flag(AtomicBool);

impl Flag {
    pub fn set(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Cancel for Flag {
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Holds reads until the test lets them go, as a slow git would.
#[derive(Debug, Default)]
pub struct Gate {
    held: AtomicUsize,
    open: AtomicBool,
    cancelled: AtomicUsize,
}

impl Gate {
    /// Waits here; `Some` when the read was given up or ran out of time.
    pub fn hold(&self, call: &Call, cancel: &dyn Cancel) -> Option<Answer> {
        self.held.fetch_add(1, Ordering::SeqCst);
        while !self.open.load(Ordering::SeqCst) {
            if cancel.is_cancelled() {
                self.cancelled.fetch_add(1, Ordering::SeqCst);
                return Some(Err(GitError::Cancelled));
            }
            if call.at.elapsed() >= call.limit {
                return Some(Err(GitError::TimedOut));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        None
    }

    pub fn open(&self) {
        self.open.store(true, Ordering::SeqCst);
    }

    /// How many reads came here.
    pub fn held(&self) -> usize {
        self.held.load(Ordering::SeqCst)
    }

    pub fn cancelled(&self) -> usize {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn wait_for(&self, count: usize) {
        wait_until("a read is held", || self.held() >= count);
    }
}

/// A read that takes this long, or its whole limit when that is shorter.
pub fn takes(call: &Call, time: Duration) -> Option<Answer> {
    std::thread::sleep(time.min(call.limit));
    (time > call.limit).then_some(Err(GitError::TimedOut))
}

/// A folder with an empty `.git` in it, which is all the resolver looks at itself.
pub fn folder(label: &str) -> (crate::h::Lab, Checkout) {
    let lab = crate::h::Lab::new(label);
    let folder = lab.dir.join("ck");
    std::fs::create_dir_all(folder.join(".git")).expect("a folder");
    (lab, Checkout::At(folder))
}

/// The memory commit the refs came from.
pub fn memory_commit(n: u8) -> CommitId {
    crate::h::commit_id(&format!("{n:064x}"))
}

/// The results at the recorded commit, for refs of PA.
pub fn at_commit(resolver: &Resolver, checkout: &Checkout, refs: &[CodeRef]) -> Vec<RefResult> {
    let cancel = Flag::default();
    let results = resolver.check_at_commit(&project_id("PA"), checkout, refs, far(), &cancel);
    each(&results, refs)
}

/// PA's result of each of these refs.
pub fn each(results: &RefResults, refs: &[CodeRef]) -> Vec<RefResult> {
    let of = |code_ref| {
        let result = results.get(&project_id("PA"), code_ref);
        result.expect("a result for each ref")
    };
    refs.iter().map(of).collect()
}
