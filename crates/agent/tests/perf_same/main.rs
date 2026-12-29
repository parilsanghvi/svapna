//! Perf PR 2: the same results with fewer git calls (T-PERF-22 to 29). Each row's digest is recorded on the stack base with `SVAPNA_PERF_RECORD=1` into `tests/fixtures/perf/`, then compared byte for byte; the spy's counts are checked only when not recording.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]
#![expect(
    clippy::format_push_string,
    clippy::too_many_lines,
    reason = "the shared fixtures build text with plain formatting; one case per function"
)]

#[expect(
    dead_code,
    reason = "the fixture module is shared with the agent's P1.4 tests"
)]
#[path = "../p1_4/fixture.rs"]
mod fixture;
#[expect(
    dead_code,
    reason = "the golden-digest module is shared with the P1.4 tests"
)]
#[path = "../p1_4/gold.rs"]
mod gold;
#[expect(
    dead_code,
    reason = "the P2.2 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_2/h.rs"]
mod h;

mod rows;
mod z7;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use serde_json::{Value, json};
use svapna_agent::CancelToken;
use svapna_agent::workspace::{
    self, BringError, BringOutcome, BringTrigger, Prepared, WorkspaceEnv,
};
use svapna_protocol::WorkspaceState;
use svapna_store::ChatId;

use h::{Lab, Spy, TASK};

/// Whether this run records the digests instead of comparing them.
fn recording() -> bool {
    std::env::var("SVAPNA_PERF_RECORD").is_ok_and(|v| v == "1")
}

/// One row: the checkout, the global config, the change made in the clone and the spy's extra config.
struct Case<'a> {
    name: &'a str,
    global: &'a str,
    build: &'a dyn Fn(&Lab),
    work: &'a dyn Fn(&Lab, &Path),
    spy: Value,
    global_excludes: bool,
}

impl<'a> Case<'a> {
    fn new(name: &'a str, build: &'a dyn Fn(&Lab), work: &'a dyn Fn(&Lab, &Path)) -> Self {
        Self {
            name,
            global: "",
            build,
            work,
            spy: json!({}),
            global_excludes: true,
        }
    }
}

/// What a row gave: its digest, the spy's calls per operation and the timing lines' `git_calls` per operation.
struct Run {
    digest: Value,
    calls: BTreeMap<&'static str, Vec<Value>>,
    git_calls: BTreeMap<String, u64>,
}

/// While there is only one subscriber, a line first reached on a thread without one is switched off for all; this one hears nothing (#359).
static SECOND: LazyLock<tracing::Dispatch> =
    LazyLock::new(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default()));

/// The `workspace timing` lines' op and `git_calls`.
#[derive(Clone, Default)]
struct Capture {
    lines: Arc<Mutex<Vec<(String, u64)>>>,
}

impl Capture {
    /// Keeps what `f` logs on this thread.
    fn during<T>(self, f: impl FnOnce() -> T) -> T {
        LazyLock::force(&SECOND);
        tracing::subscriber::with_default(self, f)
    }
}

#[derive(Default)]
struct Fields {
    op: String,
    git_calls: u64,
    timing: bool,
}

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.timing = format!("{value:?}") == "workspace timing";
        }
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "op" {
            value.clone_into(&mut self.op);
        }
    }

    fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
        if field.name() == "git_calls" {
            self.git_calls = value;
        }
    }
}

impl tracing::Subscriber for Capture {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, event: &tracing::Event<'_>) {
        let mut f = Fields::default();
        event.record(&mut f);
        if f.timing {
            self.lines
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((f.op, f.git_calls));
        }
    }

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}

/// The spy, its git hermetic: no system config, the row's global file and its own HOME.
fn hermetic_spy(lab: &Lab, global: &str, extra: &Value) -> Spy {
    let home = lab.base().join("same-home");
    std::fs::create_dir_all(&home).expect("same home");
    let file = lab.base().join("same-global.gitconfig");
    let global = global.replace(
        "<BASE>",
        &lab.base().display().to_string().replace('\\', "/"),
    );
    std::fs::write(&file, format!("[init]\n\tdefaultBranch = main\n{global}")).expect("global");
    let mut config = json!({
        "env": {
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": file.display().to_string(),
            "HOME": home.display().to_string(),
        }
    });
    if let (Some(c), Some(e)) = (config.as_object_mut(), extra.as_object()) {
        for (k, v) in e {
            c.insert(k.clone(), v.clone());
        }
    }
    lab.spy(&config)
}

/// The env a row's operations run with.
fn env_for(lab: &Lab, spy: &Spy, global_excludes: bool) -> WorkspaceEnv {
    WorkspaceEnv {
        global_excludes: global_excludes.then(|| lab.excludes.clone()),
        ..lab.env_with_git(Some(spy.exe.clone()))
    }
}

/// Replaces run-specific text: the lab folder, the chat id, the git version and ids named in `ids`.
struct Scrub {
    pairs: Vec<(String, String)>,
}

impl Scrub {
    fn new(lab: &Lab, chat: &ChatId) -> Self {
        let base = lab.base().display().to_string();
        let mut pairs = vec![
            (base.clone(), "<base>".to_owned()),
            (base.replace('\\', "/"), "<base>".to_owned()),
            (chat.to_string(), "<chat>".to_owned()),
        ];
        let version = lab.hg(lab.base(), &["--version"]);
        pairs.push((
            version.trim_start_matches("git version ").to_owned(),
            "<git version>".to_owned(),
        ));
        if let Ok(canon) = std::fs::canonicalize(lab.base()) {
            let canon = canon.display().to_string();
            let plain = canon.trim_start_matches(r"\\?\").to_owned();
            pairs.push((plain.replace('\\', "/"), "<base>".to_owned()));
            pairs.push((plain, "<base>".to_owned()));
        }
        Self { pairs }
    }

    fn id(&mut self, id: &str, name: &str) {
        if !id.is_empty() {
            self.pairs.push((id.to_owned(), format!("<{name}>")));
        }
    }

    fn text(&self, s: &str) -> String {
        let mut out = s.to_owned();
        for (from, to) in &self.pairs {
            if !from.is_empty() {
                out = out.replace(from.as_str(), to);
                out = out.replace(&from.to_lowercase(), to);
            }
        }
        out
    }

    fn value(&self, v: Value) -> Value {
        match v {
            Value::String(s) => Value::String(self.text(&s)),
            Value::Array(a) => Value::Array(a.into_iter().map(|v| self.value(v)).collect()),
            Value::Object(o) => Value::Object(
                o.into_iter()
                    .filter(|(k, _)| !DROPPED.contains(&k.as_str()))
                    .map(|(k, v)| (k, self.value(v)))
                    .collect(),
            ),
            other => other,
        }
    }
}

/// Fields that hold the clock or the run.
const DROPPED: [&str; 6] = [
    "createdAt",
    "at",
    "gitVersion",
    "backup",
    "mtime",
    "savedTo",
];

/// A bring-back's outcome as data; where current bytes were saved only as whether they were.
fn outcome_value(out: &Result<BringOutcome, BringError>) -> Value {
    match out {
        Ok(BringOutcome::Nothing) => json!("nothing"),
        Ok(BringOutcome::Brought {
            task_ids,
            paths,
            branch,
            ..
        }) => json!({ "brought": task_ids, "paths": paths, "branch": branch }),
        Ok(BringOutcome::Held(h)) => json!({
            "held": h.task_ids,
            "reason": format!("{:?}", h.reason),
            "paths": h.paths,
            "detail": h.detail,
            "saved": h.saved_to.is_some(),
        }),
        Err(e) => json!({ "error": e.to_string() }),
    }
}

/// A commit's shape: tree, parent count, author, committer and trailers; never its id or times.
fn commit_shape(lab: &Lab, clone: &Path, commit: &str) -> Value {
    let text = lab.hg_raw(
        clone,
        &[
            "log",
            "-1",
            "--format=%T%n%P%n%an <%ae>%n%cn <%ce>%n%(trailers)",
            commit,
        ],
    );
    let mut lines = text.lines();
    let tree = lines.next().unwrap_or("").to_owned();
    let parents = lines.next().unwrap_or("").split_whitespace().count();
    let author = lines.next().unwrap_or("").to_owned();
    let committer = lines.next().unwrap_or("").to_owned();
    let trailers: Vec<&str> = lines.filter(|l| !l.is_empty()).collect();
    json!({ "tree": tree, "parents": parents, "author": author, "committer": committer, "trailers": trailers })
}

/// The checkout's files and git's view of it.
fn checkout(lab: &Lab) -> Value {
    let files: BTreeMap<String, String> = h::files(&lab.repo)
        .into_iter()
        .filter(|(k, _)| !(k.starts_with("hooks/") && k.ends_with(".sample")))
        .map(|(k, v)| (k, String::from_utf8_lossy(&v).into_owned()))
        .collect();
    let status = String::from_utf8_lossy(
        &lab.hg_out(
            &lab.repo,
            &["status", "--porcelain", "--untracked-files=all"],
        )
        .stdout,
    )
    .into_owned();
    let head = lab
        .hg_out(&lab.repo, &["rev-parse", "-q", "--verify", "HEAD"])
        .stdout;
    json!({ "files": files, "status": status, "head": String::from_utf8_lossy(&head).trim() })
}

/// Records the task as P2.5 does: open, then finished by Done.
fn finish(
    lab: &Lab,
    chat: &ChatId,
    start: Option<&str>,
    commit: Option<&str>,
    patch: Option<&str>,
) {
    for record in [
        json!({ "type": "task", "taskId": TASK, "startCommit": start }),
        json!({ "type": "finished", "taskId": TASK, "closedAs": "done", "by": "user", "startCommit": start, "commit": commit, "patchId": patch }),
    ] {
        lab.store
            .append_task(chat, record.as_object().expect("object"))
            .expect("append task");
    }
}

/// The bring-back records, scrubbed.
fn bring_records(lab: &Lab, chat: &ChatId, scrub: &Scrub) -> Value {
    let records: Vec<Value> = lab
        .store
        .read_tasks(chat)
        .expect("tasks")
        .into_iter()
        .filter(|r| {
            r.get("type")
                .and_then(Value::as_str)
                .is_some_and(|t| t.starts_with("bringBack") || t == "broughtBack")
        })
        .map(|r| scrub.value(Value::Object(r)))
        .collect();
    Value::Array(records)
}

/// Runs a row: prepare, the change, `commit_task`, then a close by Done.
fn run(case: &Case<'_>) -> Run {
    run_with(case, &hermetic_spy)
}

/// As [`run`], with the row's git made by `make`.
fn run_with(case: &Case<'_>, make: &dyn Fn(&Lab, &str, &Value) -> Spy) -> Run {
    let lab = Lab::new(&format!("same-{}", case.name));
    (case.build)(&lab);
    let spy = make(&lab, case.global, &case.spy);
    let env = env_for(&lab, &spy, case.global_excludes);
    let chat = lab.chat();
    let cap = Capture::default();
    let lines = Arc::clone(&cap.lines);
    let mut calls = BTreeMap::new();
    let mut digest = serde_json::Map::new();
    let mut scrub = Scrub::new(&lab, &chat);
    cap.during(|| {
        let mut at = spy.calls().len();
        let mut take = |name: &'static str, calls: &mut BTreeMap<&'static str, Vec<Value>>| {
            let all = spy.calls();
            calls.insert(name, all[at.min(all.len())..].to_vec());
            at = all.len();
        };
        let out = workspace::prepare(
            &env,
            &lab.store,
            &chat,
            &lab.repo,
            0,
            &CancelToken::new(),
            &mut |_| {},
        );
        take("prepare", &mut calls);
        let Prepared::Done(rec) = out else {
            panic!("{}: prepare was cancelled", case.name);
        };
        if let Some(b) = &rec.baseline_commit
            && rec.base_commit.as_ref() != Some(b)
        {
            scrub.id(b, "baseline");
        }
        let rec_value = serde_json::to_value(&*rec).expect("record");
        if let Some(name) = rec.path.as_deref().and_then(|p| Path::new(p).file_name()) {
            scrub.id(&name.to_string_lossy(), "clone");
        }
        let Some(clone) = rec.path.clone().map(PathBuf::from) else {
            digest.insert("prepare".into(), scrub.value(rec_value));
            return;
        };
        if rec.state != WorkspaceState::Ready {
            digest.insert("prepare".into(), scrub.value(rec_value));
            return;
        }
        let start = rec.baseline_commit.clone();
        (case.work)(&lab, &clone);
        let r = workspace::commit_task(
            &env,
            &lab.store,
            &chat,
            start.as_deref(),
            TASK,
            "perf same",
            None,
        );
        take("commit_task", &mut calls);
        let (commit, patch) = match &r {
            Ok(r) => (r.commit.clone(), r.patch_id.clone()),
            Err(_) => (None, None),
        };
        let shape = commit.as_deref().map(|c| commit_shape(&lab, &clone, c));
        if let Some(c) = &commit {
            scrub.id(c, "commit");
        }
        digest.insert("prepare".into(), scrub.value(rec_value));
        let result = match r {
            Ok(r) => serde_json::to_value(&r).expect("result"),
            Err(e) => json!({ "error": e.to_string() }),
        };
        digest.insert("commit".into(), scrub.value(result));
        digest.insert("shape".into(), scrub.value(shape.unwrap_or(Value::Null)));
        if commit.is_none() {
            digest.insert(
                "record".into(),
                scrub.value(serde_json::to_value(lab.record(&chat)).expect("record")),
            );
            return;
        }
        finish(
            &lab,
            &chat,
            start.as_deref(),
            commit.as_deref(),
            patch.as_deref(),
        );
        let out = workspace::bring_back(&env, &lab.store, &chat, BringTrigger::Closed(TASK));
        take("bring_back", &mut calls);
        digest.insert("bring".into(), scrub.value(outcome_value(&out)));
        digest.insert("records".into(), bring_records(&lab, &chat, &scrub));
        digest.insert(
            "record".into(),
            scrub.value(serde_json::to_value(lab.record(&chat)).expect("record")),
        );
    });
    digest.insert("checkout".into(), scrub.value(checkout(&lab)));
    let git_calls = lines
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .cloned()
        .collect();
    Run {
        digest: Value::Object(digest),
        calls,
        git_calls,
    }
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("perf")
        .join(format!("{name}.json"))
}

/// Records the digest, or compares it with the recorded one.
fn same(name: &str, digest: &Value) {
    let text = serde_json::to_string_pretty(digest).expect("digest") + "\n";
    let path = fixture_path(name);
    if recording() {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("fixtures");
        std::fs::write(&path, text).expect("record");
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{name}: no recorded digest at {}: {e}", path.display()))
        .replace("\r\n", "\n");
    if want != text {
        let mut diff = String::new();
        for (i, (w, g)) in want.lines().zip(text.lines()).enumerate() {
            if w != g {
                let _ = writeln!(diff, "line {}: recorded {w}\n          now      {g}", i + 1);
            }
        }
        panic!("{name}: the digest differs from the stack base's\n{diff}\nnow:\n{text}");
    }
}

/// Runs a row, checks its digest and returns the run for the spy checks.
fn check(case: &Case<'_>) -> Run {
    let r = run(case);
    same(case.name, &r.digest);
    r
}

/// A call's arguments.
fn args(call: &Value) -> Vec<String> {
    call["args"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Calls whose subcommand is `sub` and whose arguments include every one of `with`.
fn count(calls: &[Value], sub: &str, with: &[&str]) -> usize {
    calls
        .iter()
        .filter(|c| c["sub"].as_str() == Some(sub))
        .filter(|c| {
            let a = args(c);
            with.iter().all(|w| a.iter().any(|x| x.contains(w)))
        })
        .count()
}
