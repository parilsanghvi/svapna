//! Fakes and helpers for the P2.1 cases: the fake resolver FR, the contexts, rule builders and the shared assertions.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;

use serde_json::{Value, json};

use svapna_policy::{
    Action, Context, Decision, Engine, EngineOptions, EntryKind, EnvVars, Input, KnownRun, Mode,
    MountTable, ParseCause, PathFacts, ReasonKind, ResolveError, Resolver, Rule, RuleDraft,
    RulePattern, RuleSet, RuleSource, ShellKind, ToolClass, Verdict,
};

pub const W: &str = r"C:\w\repo";
pub const H: &str = r"C:\Users\me\.svapna";
pub const PROFILE: &str = r"C:\Users\me";
pub const TEMP: &str = r"C:\Users\me\AppData\Local\Temp";
pub const GIT_ROOT: &str = r"C:\Program Files\Git";

/// A path under the workspace, written with back slashes.
pub fn w(rel: &str) -> String {
    if rel.is_empty() {
        W.to_owned()
    } else {
        format!(r"{W}\{rel}")
    }
}

/// A path under svapna home.
pub fn h(rel: &str) -> String {
    format!(r"{H}\{rel}")
}

#[derive(Debug, Clone)]
struct Entry {
    shown: String,
    kind: EntryKind,
    target: Option<String>,
    is_link: bool,
    remote: bool,
    links: u32,
    err: bool,
}

/// The comparison key of a Windows path: lower case, back slashes, no trailing separator below a root.
fn key(path: &str) -> String {
    let mut k = path.replace('/', "\\").to_lowercase();
    while k.len() > 3 && k.ends_with('\\') {
        k.pop();
    }
    if k.len() == 2 && k.ends_with(':') {
        k.push('\\');
    }
    k
}

/// Every prefix of a key, longest first, with the remainder after it.
fn prefixes(k: &str) -> Vec<(String, String)> {
    let parts: Vec<&str> = k.trim_end_matches('\\').split('\\').collect();
    let mut out = Vec::new();
    for n in (1..=parts.len()).rev() {
        let head = if n == 1 {
            format!("{}\\", parts[0])
        } else {
            parts[..n].join("\\")
        };
        out.push((head, parts[n..].join("\\")));
    }
    out
}

/// FR, the fake resolver (I2): a table of facts, with links answered by substitution and every query recorded.
#[derive(Debug, Default)]
pub struct Fs {
    entries: BTreeMap<String, Entry>,
    fixed: BTreeMap<String, PathFacts>,
    calls: RefCell<Vec<String>>,
}

impl Fs {
    /// Facts answered as given for one exact path, however odd (N5).
    pub fn fixed(mut self, path: &str, facts: PathFacts) -> Self {
        self.fixed.insert(key(path), facts);
        self
    }

    pub fn empty() -> Self {
        Self::default()
    }

    fn put(&mut self, path: &str, e: Entry) {
        let k = key(path);
        for (parent, _) in prefixes(&k).into_iter().skip(1) {
            self.entries.entry(parent.clone()).or_insert_with(|| Entry {
                shown: parent.clone(),
                kind: EntryKind::Folder,
                target: None,
                is_link: false,
                remote: false,
                links: 1,
                err: false,
            });
        }
        self.entries.insert(k, e);
    }

    fn plain(path: &str, kind: EntryKind) -> Entry {
        Entry {
            shown: path.to_owned(),
            kind,
            target: None,
            is_link: false,
            remote: false,
            links: 1,
            err: false,
        }
    }

    pub fn file(mut self, path: &str) -> Self {
        self.put(path, Self::plain(path, EntryKind::File));
        self
    }

    pub fn folder(mut self, path: &str) -> Self {
        self.put(path, Self::plain(path, EntryKind::Folder));
        self
    }

    pub fn link(mut self, path: &str, target: &str) -> Self {
        let mut e = Self::plain(path, EntryKind::Folder);
        e.target = Some(target.to_owned());
        e.is_link = true;
        self.put(path, e);
        self
    }

    /// An 8.3 short name: resolves like a link but is not one.
    pub fn alias(mut self, path: &str, target: &str) -> Self {
        let mut e = Self::plain(path, EntryKind::File);
        e.target = Some(target.to_owned());
        self.put(path, e);
        self
    }

    pub fn remote(mut self, path: &str) -> Self {
        let mut e = Self::plain(path, EntryKind::Folder);
        e.is_link = true;
        e.remote = true;
        self.put(path, e);
        self
    }

    pub fn hard_linked(mut self, path: &str, links: u32) -> Self {
        let mut e = Self::plain(path, EntryKind::File);
        e.links = links;
        self.put(path, e);
        self
    }

    pub fn err(mut self, path: &str) -> Self {
        let mut e = Self::plain(path, EntryKind::Missing);
        e.err = true;
        self.put(path, e);
        self
    }

    /// The whole table as JSON, so a golden corpus can store it (A1).
    pub fn dump(&self) -> Value {
        let entries: serde_json::Map<String, Value> = self
            .entries
            .iter()
            .map(|(k, e)| {
                (
                    k.clone(),
                    json!([
                        e.shown, e.kind, e.target, e.is_link, e.remote, e.links, e.err
                    ]),
                )
            })
            .collect();
        let fixed: serde_json::Map<String, Value> = self
            .fixed
            .iter()
            .map(|(k, f)| (k.clone(), json!(f)))
            .collect();
        json!({ "entries": entries, "fixed": fixed })
    }

    /// The table `dump` wrote, or `None` when the JSON is not one.
    pub fn from_dump(v: &Value) -> Option<Self> {
        let mut fs = Self::default();
        for (k, e) in v.get("entries")?.as_object()? {
            let a = e.as_array()?;
            if a.len() != 7 {
                return None;
            }
            fs.entries.insert(
                k.clone(),
                Entry {
                    shown: a[0].as_str()?.to_owned(),
                    kind: serde_json::from_value(a[1].clone()).ok()?,
                    target: serde_json::from_value(a[2].clone()).ok()?,
                    is_link: a[3].as_bool()?,
                    remote: a[4].as_bool()?,
                    links: u32::try_from(a[5].as_u64()?).ok()?,
                    err: a[6].as_bool()?,
                },
            );
        }
        for (k, f) in v.get("fixed")?.as_object()? {
            fs.fixed
                .insert(k.clone(), serde_json::from_value(f.clone()).ok()?);
        }
        Some(fs)
    }

    /// The queries made so far.
    pub fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    pub fn clear_calls(&self) {
        self.calls.borrow_mut().clear();
    }

    fn lookup(&self, path: &str, depth: u32) -> Result<PathFacts, ResolveError> {
        let k = key(path);
        let pre = prefixes(&k);
        if pre
            .iter()
            .any(|(p, _)| self.entries.get(p).is_some_and(|e| e.err))
        {
            return Err(ResolveError);
        }
        if depth > 16 {
            return Err(ResolveError);
        }
        if let Some(f) = self.fixed.get(&k) {
            return Ok(f.clone());
        }
        for (p, rest) in &pre {
            let Some(e) = self.entries.get(p) else {
                continue;
            };
            if e.remote {
                return Ok(PathFacts {
                    kind: EntryKind::Folder,
                    is_link: rest.is_empty(),
                    final_path: None,
                    remote_link: true,
                    hard_links: 1,
                });
            }
            let Some(target) = &e.target else {
                continue;
            };
            let sub = if rest.is_empty() {
                target.clone()
            } else {
                format!(r"{target}\{rest}")
            };
            let inner = self.lookup(&sub, depth + 1)?;
            let is_link = if rest.is_empty() {
                e.is_link
            } else {
                inner.is_link
            };
            if !inner.exists() {
                return Ok(PathFacts::missing());
            }
            return Ok(PathFacts { is_link, ..inner });
        }
        Ok(match self.entries.get(&k) {
            Some(e) if e.kind != EntryKind::Missing => PathFacts {
                kind: e.kind,
                is_link: false,
                final_path: Some(e.shown.clone()),
                remote_link: false,
                hard_links: e.links,
            },
            _ => PathFacts::missing(),
        })
    }
}

impl Resolver for Fs {
    fn facts(&self, path: &str) -> Result<PathFacts, ResolveError> {
        self.calls.borrow_mut().push(path.to_owned());
        self.lookup(path, 0)
    }
}

/// FS0, the standard facts of the case document.
pub fn fs0() -> Fs {
    Fs::empty()
        .folder(r"C:\")
        .folder(r"D:\")
        .folder(W)
        .folder(&w("src"))
        .folder(&w("tools"))
        .folder(&w("scripts"))
        .folder(&w("build"))
        .folder(&w("docs"))
        .folder(&w("sub"))
        .folder(&w(".git"))
        .folder(&w(r".git\hooks"))
        .folder(r"D:\elsewhere")
        .folder(r"C:\w\repo-x")
        .folder(r"C:\Users\me\.ssh")
        .folder(r"C:\Users\me\.aws")
        .folder(r"C:\Users\me\.aws\proj")
        .folder(H)
        .folder(&h("daemon"))
        .folder(&h(r"work\x"))
        .folder(TEMP)
        .folder(&format!(r"{GIT_ROOT}\usr\bin"))
        .folder(&format!(r"{GIT_ROOT}\mingw64\bin"))
        .file(&w(r"src\main.rs"))
        .file(&w(r"src\lib.rs"))
        .file(&w(r"src\[id].tsx"))
        .file(&w("README.md"))
        .file(&w("build.sh"))
        .file(&w(r"tools\x.py"))
        .file(&w(r"scripts\a.js"))
        .file(&w(r"scripts\check.sh"))
        .file(&w(r"build\out.txt"))
        .file(&w("x"))
        .file(&w(r".git\config"))
        .file(&w(r"sub\.git"))
        .file(&w(".env"))
        .file(&w(".env.local"))
        .file(&w(".env.example"))
        .file(&w(r"sub\.env.local"))
        .file(&w("server.pem"))
        .file(&w("x.pl"))
        .file(&w("x.rb"))
        .file(&w("x.php"))
        .file(&w("x.lua"))
        .file(&w("x.R"))
        .file(&w("credentials-prod.json"))
        .file(&w("longfilename.txt"))
        .file(r"D:\elsewhere\a.txt")
        .file(r"C:\w\repo-x\secret.txt")
        .file(r"C:\Users\me\notes.txt")
        .file(r"C:\Users\me\.ssh\id_rsa")
        .file(r"C:\Users\me\.ssh\config")
        .file(r"C:\Users\me\.aws\credentials")
        .file(r"C:\Users\me\.aws\proj\a.txt")
        .file(&h("config.toml"))
        .file(&h(r"daemon\token"))
        .file(&h(r"work\x\a.txt"))
        .alias(&w("CREDEN~1.JSO"), &w("credentials-prod.json"))
        .alias(&w("LONGFI~1.TXT"), &w("longfilename.txt"))
        .alias(r"C:\Users\me\SVAPNA~1", H)
        .link(&w("link"), r"D:\elsewhere")
        .link(&w("inlink"), &w("src"))
        .link(&w("hlink"), H)
        .link(&w("keys"), r"C:\Users\me\.ssh")
        .link(&w("gl"), &w(".git"))
        .link(r"D:\j", W)
        .link(&w("notes-link.txt"), &w(".env"))
        .link(&w(r"sub2\.env"), &w("README.md"))
        .remote(&w("net"))
        .hard_linked(&w("hl.txt"), 2)
        .err(&w("ERR"))
}

/// FS-T: FS0 plus a folder `W\test` (W3).
pub fn fs_t() -> Fs {
    fs0().folder(&w("test"))
}

/// A path under the temp folder T.
pub fn tmp(rel: &str) -> String {
    format!(r"{TEMP}\{rel}")
}

/// FS-TMP (7 Dec): FS0 plus a workspace, files and a deny target under T, and the install's own `tmp` folder.
pub fn fs_tmp() -> Fs {
    fs0()
        .folder(&tmp("ws"))
        .folder(&tmp("secret"))
        .folder(&format!(r"{GIT_ROOT}\tmp"))
        .file(&tmp("a.txt"))
        .file(&tmp("x"))
        .file(&tmp(r"ws\x"))
        .file(&tmp(r"secret\a"))
}

/// CTX-TMPWS (7 Dec): the workspace and start folder are `T\ws`.
pub fn ctx_tmpws() -> Context {
    Context {
        workspace: tmp("ws"),
        ..ctx0()
    }
}

/// CTX-TMPHOME (7 Dec): `HOME` is the POSIX `/tmp/h`.
pub fn ctx_tmphome() -> Context {
    let mut c = ctx0();
    c.env.home = Some("/tmp/h".to_owned());
    c
}

/// A path under the Git for Windows install folder G.
pub fn g(rel: &str) -> String {
    format!(r"{GIT_ROOT}\{rel}")
}

/// FS-MNT (10 Dec): FS0 plus install folders a wrongly mapped `fstab` spelling would reach, and `C:\work`.
pub fn fs_mnt() -> Fs {
    let mut fs = fs0().folder(r"C:\work").file(r"C:\work\x");
    for d in [
        r"mnt\c\w\repo",
        r"c\w\repo",
        "work",
        r"opt\tools",
        r"opt\other",
        r"w\repo",
    ] {
        fs = fs.folder(&g(d)).file(&g(&format!(r"{d}\x")));
    }
    fs
}

/// CTX0 with this mount table, for the 10 Dec `fstab` contexts.
pub fn ctx_mounts(drives_at_root: bool, unknown: &[&str]) -> Context {
    let mut c = ctx0();
    c.mounts.drives_at_root = drives_at_root;
    c.mounts.unknown = unknown.iter().map(|u| (*u).to_owned()).collect();
    c
}

/// CTX0, the standard context.
pub fn ctx0() -> Context {
    Context {
        workspace: W.to_owned(),
        start_folder: None,
        svapna_home: H.to_owned(),
        user_profile: PROFILE.to_owned(),
        mounts: MountTable::shipped(GIT_ROOT),
        env: EnvVars {
            home: Some(PROFILE.to_owned()),
            user_profile: Some(PROFILE.to_owned()),
        },
    }
}

thread_local! {
    static NEXT_ID: Cell<u64> = const { Cell::new(0x1_0000_0001) };
}

/// A fresh UUIDv7-shaped id for a user rule, counted per test thread so a test's ids are the same in every run (A1 goldens).
pub fn new_id() -> String {
    let n = NEXT_ID.with(|c| {
        let n = c.get();
        c.set(n + 1);
        n
    });
    format!("0190a000-0000-7000-8000-{n:012x}")
}

/// A user shell rule from words split at spaces.
pub fn shell_rule(verdict: Decision, text: &str, exact: bool) -> Rule {
    let mut words = text.split(' ').filter(|w| !w.is_empty()).map(str::to_owned);
    let command = words.next().unwrap_or_default();
    Rule {
        id: new_id(),
        class: ToolClass::Shell,
        pattern: RulePattern::Shell {
            command,
            args: words.collect(),
            exact,
        },
        verdict,
        source: RuleSource::User,
    }
}

pub fn allow_sh(text: &str) -> Rule {
    shell_rule(Decision::Allow, text, false)
}

pub fn allow_sh_exact(text: &str) -> Rule {
    shell_rule(Decision::Allow, text, true)
}

pub fn deny_sh(text: &str) -> Rule {
    shell_rule(Decision::Deny, text, false)
}

pub fn ask_sh(text: &str) -> Rule {
    shell_rule(Decision::Ask, text, false)
}

/// A user path rule.
pub fn path_rule(verdict: Decision, class: ToolClass, glob: &str) -> Rule {
    Rule {
        id: new_id(),
        class,
        pattern: RulePattern::Path {
            glob: glob.to_owned(),
        },
        verdict,
        source: RuleSource::User,
    }
}

pub fn allow_read(glob: &str) -> Rule {
    path_rule(Decision::Allow, ToolClass::Read, glob)
}

pub fn allow_write(glob: &str) -> Rule {
    path_rule(Decision::Allow, ToolClass::Write, glob)
}

pub fn deny_read(glob: &str) -> Rule {
    path_rule(Decision::Deny, ToolClass::Read, glob)
}

pub fn deny_write(glob: &str) -> Rule {
    path_rule(Decision::Deny, ToolClass::Write, glob)
}

pub fn ask_read(glob: &str) -> Rule {
    path_rule(Decision::Ask, ToolClass::Read, glob)
}

pub fn ask_write(glob: &str) -> Rule {
    path_rule(Decision::Ask, ToolClass::Write, glob)
}

/// P2.1's "changed by the agent" predicate as A1's `KnownRun`: the listed paths are not known; records what it is asked.
#[derive(Debug, Default)]
pub struct Changed {
    pub marked: Vec<String>,
    pub asked: RefCell<Vec<String>>,
}

impl KnownRun for Changed {
    fn known(&self, path: &str) -> bool {
        self.asked.borrow_mut().push(path.to_owned());
        !self.marked.iter().any(|m| key(m) == key(path))
    }
}

/// The A1 golden recorder's switch (T-A1-02): only a hand-run record sets it to 1, never `ci.ps1` or the hooks.
pub const RECORD_VAR: &str = "SVAPNA_A1_GOLDEN_RECORD";

/// Whether this run records the A1 goldens.
pub fn recording() -> bool {
    std::env::var(RECORD_VAR).is_ok_and(|v| v == "1")
}

/// Where a recording P2.1 run leaves every evaluation's input for the A1 recorder (corpus (a) of T-A1-03).
pub fn capture_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("a1-golden-capture")
}

/// FNV-1a 64 of a text, as 16 hex digits: a stable id for a stored table.
pub fn fnv(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The time-boxed fuzz cases, whose inputs depend on the clock; corpus (d) replaces them.
const NOT_CAPTURED: [&str; 4] = [
    "a14_fuzz::t050",
    "a14_fuzz::t051",
    "a14_fuzz::t052",
    "a14_fuzz::t053",
];

thread_local! {
    static SEEN: RefCell<(HashSet<String>, HashSet<String>)> = RefCell::new((HashSet::new(), HashSet::new()));
}

/// In a recording run of the P2.1 target, appends this evaluation's input to its test's capture file, once per distinct input.
fn capture(t: &T, action: &Action, rules: &RuleSet) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let on = *ON.get_or_init(|| {
        let on = env!("CARGO_CRATE_NAME") == "p2_1"
            && recording()
            && std::env::var_os("SVAPNA_P21_PROBE").is_none();
        if on {
            let dir = capture_dir();
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("capture folder");
        }
        on
    });
    if !on {
        return;
    }
    let name = std::thread::current()
        .name()
        .unwrap_or("spawned")
        .to_owned();
    if NOT_CAPTURED.iter().any(|p| name.starts_with(p)) {
        return;
    }
    let fs = t.fs.dump().to_string();
    let fs_id = fnv(&fs);
    let row = json!({
        "action": action,
        "rules": rules.rules(),
        "ctx": t.ctx,
        "fs": fs_id,
        "options": [t.options.scripts_rule_in_ask, t.options.scripts_rule_in_accept_edits],
        "changed": t.changed.as_ref().map(|c| c.marked.clone()),
    })
    .to_string();
    let (new_fs, new_row) = SEEN.with(|s| {
        let mut s = s.borrow_mut();
        let new_fs = s.0.insert(fs_id.clone());
        (new_fs, s.1.insert(row.clone()))
    });
    if !new_row {
        return;
    }
    let path = capture_dir().join(format!("{}.jsonl", name.replace("::", "__")));
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .expect("capture file");
    let mut text = String::new();
    if new_fs {
        text.push_str(&json!({ "fsId": fs_id, "fs": Value::String(fs) }).to_string());
        text.push('\n');
    }
    text.push_str(&row);
    text.push('\n');
    f.write_all(text.as_bytes()).expect("capture write");
}

/// One evaluation set-up: rules, mode, context, facts and options, CTX0 and FS0 unless changed.
pub struct T {
    pub rules: Vec<Rule>,
    pub mode: Mode,
    pub ctx: Context,
    pub fs: Fs,
    pub options: EngineOptions,
    pub changed: Option<Changed>,
}

impl Default for T {
    fn default() -> Self {
        Self {
            rules: Vec::new(),
            mode: Mode::Ask,
            ctx: ctx0(),
            fs: fs0(),
            options: EngineOptions::default(),
            changed: None,
        }
    }
}

/// Whether a verdict serialises and reads back unchanged (V2).
fn round_trips(v: &Verdict) -> bool {
    let text = serde_json::to_string(v).expect("verdict serialises");
    serde_json::from_str::<Verdict>(&text).is_ok_and(|back| back == *v)
}

/// The resolver contract (I2, P5): absolute, lexically clean, never UNC, device, stream or DOS device.
pub fn contract_problems(calls: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for c in calls {
        let b = c.as_bytes();
        let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
        let comps: Vec<&str> = c.get(3..).unwrap_or("").split('\\').collect();
        let bad_comp = comps.iter().any(|k| {
            *k == "."
                || *k == ".."
                || (!k.is_empty() && (k.ends_with('.') || k.ends_with(' ')))
                || k.contains(':')
                || is_dos_device(k)
        });
        let bad = !drive || c.contains('/') || (c.len() > 3 && c.ends_with('\\')) || bad_comp;
        if bad {
            out.push(c.clone());
        }
    }
    out
}

/// P1.4 H15's DOS device names.
pub fn is_dos_device(comp: &str) -> bool {
    let base = comp
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches([' ', '.'])
        .to_uppercase();
    matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ((base.starts_with("COM") || base.starts_with("LPT"))
        && base.len() == 4
        && base.as_bytes()[3].is_ascii_digit())
}

impl T {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn rules(mut self, rules: Vec<Rule>) -> Self {
        self.rules = rules;
        self
    }

    pub fn mode(mut self, mode: Mode) -> Self {
        self.mode = mode;
        self
    }

    pub fn ctx(mut self, ctx: Context) -> Self {
        self.ctx = ctx;
        self
    }

    pub fn fs(mut self, fs: Fs) -> Self {
        self.fs = fs;
        self
    }

    pub fn options(mut self, options: EngineOptions) -> Self {
        self.options = options;
        self
    }

    pub fn changed(mut self, marked: &[&str]) -> Self {
        self.changed = Some(Changed {
            marked: marked.iter().map(|m| (*m).to_owned()).collect(),
            asked: RefCell::new(Vec::new()),
        });
        self
    }

    /// Evaluates once, with no shared assertions.
    pub fn raw_eval(&self, action: &Action, mode: Mode, rules: &RuleSet) -> Verdict {
        let engine = Engine::with_options(self.options);
        let changed = self.changed.as_ref().map(|c| c as &dyn KnownRun);
        let v = engine.evaluate(&Input {
            action,
            mode,
            rules,
            context: &self.ctx,
            resolver: &self.fs,
            known_run: changed,
        });
        capture(self, action, rules);
        v
    }

    /// Evaluates with the shared assertions DT, RT, NA, OA, OR, RC and (for shell) MO.
    pub fn eval(&self, action: &Action) -> Verdict {
        let rules = RuleSet::new(self.rules.clone());
        self.fs.clear_calls();
        let v = self.raw_eval(action, self.mode, &rules);
        let calls = self.fs.calls();
        let again = self.raw_eval(action, self.mode, &rules);
        let label = format!("{action:?}");
        assert_eq!(v, again, "DT: {label}");
        assert!(round_trips(&v), "RT: {label}");
        if let Some(s) = &v.shell
            && !s.fully_parsed
        {
            assert_ne!(v.decision, Decision::Allow, "NA: {label}");
        }
        if v.offer.is_some() {
            assert_eq!(v.decision, Decision::Ask, "OA: {label}");
        }
        let bad = contract_problems(&calls);
        assert!(bad.is_empty(), "RC: {label} queried {bad:?}");
        if let Action::Shell { .. } = action {
            let other = match self.mode {
                Mode::Ask => Mode::AcceptEdits,
                Mode::AcceptEdits => Mode::Ask,
                Mode::Auto => Mode::Auto,
            };
            let o = self.raw_eval(action, other, &rules);
            assert_eq!(v, o, "MO: {label}");
        }
        if let Some(offer) = &v.offer {
            let id = new_id();
            let with = rules.with(offer.clone().into_rule(id.clone()));
            let after = self.raw_eval(action, self.mode, &with);
            assert_eq!(after.decision, Decision::Allow, "OR: {label} {offer:?}");
            assert!(
                after
                    .reasons
                    .iter()
                    .any(|r| r.kind == ReasonKind::UserAllow && r.rule_id.as_deref() == Some(&id)),
                "OR: {label} no userAllow of the offered rule"
            );
        }
        v
    }

    pub fn bash(&self, command: &str) -> Verdict {
        self.eval(&Action::Shell {
            command: command.to_owned(),
            shell_kind: ShellKind::Bash,
        })
    }

    pub fn ps(&self, command: &str) -> Verdict {
        self.eval(&Action::Shell {
            command: command.to_owned(),
            shell_kind: ShellKind::Powershell,
        })
    }

    pub fn read(&self, path: &str) -> Verdict {
        self.eval(&Action::Read {
            path: path.to_owned(),
        })
    }

    pub fn write(&self, path: &str) -> Verdict {
        self.eval(&Action::Write {
            path: path.to_owned(),
        })
    }
}

/// Bash under CTX0 and FS0 with these rules.
pub fn bash_with(rules: &[Rule], command: &str) -> Verdict {
    T::new().rules(rules.to_vec()).bash(command)
}

/// Bash under CTX0 and FS0 with the built-in rules alone.
pub fn bash(command: &str) -> Verdict {
    T::new().bash(command)
}

pub fn has(v: &Verdict, kind: ReasonKind) -> bool {
    v.reasons.iter().any(|r| r.kind == kind)
}

pub fn has_rule(v: &Verdict, kind: ReasonKind, id: &str) -> bool {
    v.reasons
        .iter()
        .any(|r| r.kind == kind && r.rule_id.as_deref() == Some(id))
}

pub fn fully_parsed(v: &Verdict) -> bool {
    v.shell.as_ref().is_some_and(|s| s.fully_parsed)
}

pub fn has_cause(v: &Verdict, cause: ParseCause) -> bool {
    v.shell
        .as_ref()
        .is_some_and(|s| s.issues.iter().any(|i| i.cause == cause))
}

/// The offered shell rule as (command, args, exact).
pub fn shell_offer(v: &Verdict) -> Option<(String, Vec<String>, bool)> {
    match &v.offer {
        Some(RuleDraft {
            pattern:
                RulePattern::Shell {
                    command,
                    args,
                    exact,
                },
            ..
        }) => Some((command.clone(), args.clone(), *exact)),
        _ => None,
    }
}

/// The offered path rule as (class, glob).
pub fn path_offer(v: &Verdict) -> Option<(ToolClass, String)> {
    match &v.offer {
        Some(RuleDraft {
            class,
            pattern: RulePattern::Path { glob },
        }) => Some((class.clone(), glob.clone())),
        _ => None,
    }
}

/// Every path argument of every simple command, lower-cased.
pub fn path_args(v: &Verdict) -> Vec<String> {
    v.shell
        .iter()
        .flat_map(|s| s.commands.iter())
        .flat_map(|c| c.path_arguments.iter())
        .map(|p| p.to_lowercase())
        .collect()
}

/// Every write target, lower-cased.
pub fn write_targets(v: &Verdict) -> Vec<String> {
    v.shell
        .iter()
        .flat_map(|s| s.commands.iter())
        .flat_map(|c| c.write_targets.iter())
        .map(|p| p.to_lowercase())
        .collect()
}

/// Every A4 file, lower-cased.
pub fn runs_files(v: &Verdict) -> Vec<String> {
    v.shell
        .iter()
        .flat_map(|s| s.commands.iter())
        .filter_map(|c| c.runs_file.as_ref())
        .map(|p| p.to_lowercase())
        .collect()
}

/// A short summary of a verdict for failure messages.
pub fn brief(v: &Verdict) -> String {
    let mut s = format!("{:?}", v.decision);
    for r in &v.reasons {
        let _ = write!(s, " {:?}({:?})", r.kind, r.path.as_deref().unwrap_or(""));
    }
    if let Some(sh) = &v.shell {
        let _ = write!(s, " fp={}", sh.fully_parsed);
        for i in &sh.issues {
            let _ = write!(
                s,
                " [{:?} {:?}]",
                i.cause,
                i.detail.as_deref().unwrap_or("")
            );
        }
    }
    if let Some(o) = &v.offer {
        let _ = write!(s, " offer={o}");
    }
    s
}

/// Collects row failures so one test reports every failing row.
#[derive(Default)]
pub struct Rows {
    fails: Vec<String>,
}

impl Rows {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check(&mut self, ok: bool, row: &str, v: &Verdict) {
        if !ok {
            self.fails.push(format!("{row}: got {}", brief(v)));
        }
    }

    pub fn fail(&mut self, msg: String) {
        self.fails.push(msg);
    }

    /// The decision is `d` and every kind in `kinds` is among the reasons.
    pub fn expect(&mut self, row: &str, v: &Verdict, d: Decision, kinds: &[ReasonKind]) {
        let ok = v.decision == d && kinds.iter().all(|k| has(v, *k));
        self.check(ok, row, v);
    }

    pub fn done(self) {
        assert!(
            self.fails.is_empty(),
            "{} row(s) failed:\n{}",
            self.fails.len(),
            self.fails.join("\n")
        );
    }
}

pub use svapna_policy::Decision::{Allow, Ask, Deny};
pub use svapna_policy::ReasonKind as K;

/// Timing cases take this for writing and the CPU-heavy cases (fuzz, properties, deep nesting, child processes) for reading, so a timing is never taken while they load the machine.
pub static HEAVY: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// Holds `HEAVY` exclusively for a timing case.
pub fn timing_guard() -> std::sync::RwLockWriteGuard<'static, ()> {
    HEAVY
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Holds `HEAVY` shared for a fuzz case.
pub fn fuzz_guard() -> std::sync::RwLockReadGuard<'static, ()> {
    HEAVY
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
