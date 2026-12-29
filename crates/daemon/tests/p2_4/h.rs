//! The P2.4 daemon harness: a world of a git checkout R, a plain folder N, a victim folder V and a clone root outside svapna home; daemons started with that clone root and an optional shell; crash images made by copying a home; prompt helpers; seeded rules files; the pipe probe.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_agent::shell::Shell;
use svapna_daemon_lib::provider::{
    Clock, GeminiOptions, KeyStore as _, MemoryKeyStore, TokioClock,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestOptions, TestParts};
use svapna_protocol::WorkspaceState;
use svapna_store::ChatId;

pub use crate::fixture::{git, short_name};
pub use crate::support::*;

/// `p` with any `\\?\` prefix removed and 8.3 names expanded.
pub fn long(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy();
    s.strip_prefix(r"\\?\")
        .filter(|r| !r.starts_with("UNC"))
        .map_or_else(|| c.clone(), PathBuf::from)
}

/// Two paths name the same place (case-insensitive, long forms).
pub fn same(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| long(p).to_string_lossy().replace('/', "\\").to_lowercase();
    key(a) == key(b)
}

/// The folders every case shares: the checkout R, the plain folder N, the victim folder V and the clone root, under one temp root.
pub struct World {
    pub root: Root,
    pub base: PathBuf,
    pub repo: PathBuf,
    pub plain: PathBuf,
    pub victim: PathBuf,
    pub svwt: PathBuf,
}

impl World {
    pub fn new(label: &str) -> Self {
        let root = Root::new(&format!("p24-{label}"));
        let base = long(&root.path);
        let repo = base.join("repo");
        let plain = base.join("plain");
        let victim = base.join("victim");
        let svwt = base.join("svwt");
        for d in [&repo, &plain, &victim, &svwt] {
            std::fs::create_dir_all(d).expect("world folder");
        }
        let put = |dir: &Path, rel: &str, text: &str| {
            let p = dir.join(rel);
            std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
            std::fs::write(p, text).expect("write");
        };
        put(&repo, "README.md", "# Readme\n");
        put(&repo, "src/main.rs", &lines(20));
        put(&repo, "src/a.txt", "a1\na2\na3\n");
        put(&repo, "src/b.txt", "b1\nb2\n");
        put(&repo, "docs/notes.md", "notes\n");
        put(&repo, ".env", "CANARY_ENV=env-7d1f\n");
        git(&repo, &["init", "-q"]);
        git(&repo, &["config", "core.autocrlf", "false"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "c1"]);
        put(&plain, "a.txt", "plain a\n");
        put(&plain, "sub/b.txt", "plain b\n");
        put(&victim, "v.txt", "victim\n");
        put(&victim, "notes.txt", "VICTIM-NOTES-5a1c\n");
        put(&victim, "other.txt", "other\n");
        put(&victim, ".env", "VICTIM_ENV=1\n");
        put(&victim, "sub/deep.txt", "deep e\n");
        Self {
            root,
            base,
            repo,
            plain,
            victim,
            svwt,
        }
    }

    /// Every file under V with its bytes: SNAP(V) for these cases.
    pub fn snap_victim(&self) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![self.victim.clone()];
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let p = e.path();
                let kind = e.file_type().expect("type");
                if kind.is_dir() && !kind.is_symlink() {
                    stack.push(p);
                } else if kind.is_file() {
                    out.push((
                        p.strip_prefix(&self.victim)
                            .expect("rel")
                            .display()
                            .to_string(),
                        std::fs::read(&p).unwrap_or_default(),
                    ));
                }
            }
        }
        out.sort();
        out
    }
}

/// `n` lines `line 1` .. `line n`, LF.
pub fn lines(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

/// How a daemon is started.
#[derive(Default, Clone)]
pub struct Opts {
    pub config: Option<String>,
    pub shell: Option<Shell>,
    pub clock: Option<Arc<dyn Clock>>,
}

fn parts(tt: &Tt, keys: &MemoryKeyStore, opts: &Opts) -> TestParts {
    TestParts {
        keys: Arc::new(keys.clone()),
        transport: Arc::new(tt.clone()),
        clock: opts
            .clock
            .clone()
            .unwrap_or_else(|| Arc::new(TokioClock::new())),
        jitter: Arc::new(NoJitter),
        options: GeminiOptions::default(),
        resume_gate: None,
        tool_hook: None,
    }
}

/// A daemon on a new home, clones in the world's clone root (outside svapna home).
pub fn start(w: &World, label: &str, opts: &Opts) -> D {
    start_on(
        w,
        Root::new(&format!("p24-{label}-home")),
        Tt::default(),
        MemoryKeyStore::new(),
        canary_key(),
        opts,
    )
}

/// A daemon on `home`, the key already stored.
pub fn start_on(
    w: &World,
    home: Root,
    tt: Tt,
    keys: MemoryKeyStore,
    key: String,
    opts: &Opts,
) -> D {
    if let Some(cfg) = &opts.config {
        std::fs::write(home.path.join("config.toml"), cfg).expect("config");
    }
    let entry = svapna_daemon_lib::gemini_entry(&home.path).expect("entry");
    keys.set(&entry, &svapna_protocol::Secret::new(key.clone()))
        .expect("preseed the key");
    let daemon = TestDaemon::start_with_options(
        &home.path,
        parts(&tt, &keys, opts),
        TestOptions {
            global_excludes: None,
            clones_root: Some(w.svwt.clone()),
            shell: opts.shell.clone(),
            auto: None,
        },
    )
    .expect("start the daemon");
    D {
        daemon,
        tt,
        keys,
        home,
        key,
    }
}

/// Stops the daemon (`userQuit`) and starts another on the same home.
pub async fn restart(w: &World, d: D, opts: &Opts) -> D {
    let D {
        daemon,
        tt,
        keys,
        home,
        key,
    } = d;
    let _ = daemon.stop().await.expect("stop");
    start_on(w, home, tt, keys, key, opts)
}

/// A crash image: the home copied as it is on disk now, as a daemon killed at this point would leave it.
pub fn crash_image(d: &D, label: &str) -> Root {
    let image = Root::new(&format!("p24-{label}-image"));
    copy_dir(d.still_home(), &image.path);
    let _ = std::fs::remove_dir_all(image.path.join("daemon"));
    image
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("mkdir");
    for e in std::fs::read_dir(from).expect("read").flatten() {
        let kind = e.file_type().expect("type");
        let target = to.join(e.file_name());
        if kind.is_dir() {
            copy_dir(&e.path(), &target);
        } else if kind.is_file() {
            let _ = std::fs::copy(e.path(), &target);
        }
    }
}

/// Starts a daemon on a crash image with a fresh transport.
pub fn start_image(w: &World, image: Root, d: &D, opts: &Opts) -> D {
    let tt = Tt::default();
    start_on(w, image, tt, d.keys.clone(), d.key.clone(), opts)
}

/// Creates a chat on `folder` and returns its id and project id.
pub async fn new_chat(c: &mut Client, folder: &Path) -> (String, String) {
    let r = c
        .call(
            "chat.create",
            json!({ "folder": folder.display().to_string() }),
        )
        .await;
    let chat = r["result"]["chatId"]
        .as_str()
        .unwrap_or_else(|| panic!("chat.create: {r}"))
        .to_owned();
    let project = r["result"]["projectId"]
        .as_str()
        .expect("project")
        .to_owned();
    (chat, project)
}

/// Waits for the chat's workspace to leave `preparing` and returns its clone's folder (long form), or `None` for a read-only chat.
pub async fn clone_of(d: &D, chat: &str) -> Option<PathBuf> {
    let store = d.daemon.store();
    let id = ChatId::parse(chat).expect("chat id");
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        if let Ok(Some(r)) = store.read_workspace(&id)
            && r.state != WorkspaceState::Preparing
        {
            return (r.state == WorkspaceState::Ready)
                .then(|| r.path.map(|p| long(Path::new(&p))))
                .flatten();
        }
        assert!(
            Instant::now() < deadline,
            "the workspace never left preparing"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A chat on R with its clone ready.
pub async fn clone_chat(d: &D, c: &mut Client, w: &World) -> (String, String, PathBuf) {
    let (chat, project) = new_chat(c, &w.repo).await;
    let clone = clone_of(d, &chat).await.expect("a clone");
    (chat, project, clone)
}

/// A one-call turn.
pub fn one(name: &str, args: &Value) -> Reply {
    turn(&[call(name, args)], "STOP")
}

/// Events of `chat` until one of type `kind`, which is returned last.
pub async fn until(c: &mut Client, chat: &str, kind: &str) -> Vec<Value> {
    let mut out = Vec::new();
    loop {
        let n = c
            .chat_event(chat, Duration::from_secs(60))
            .await
            .unwrap_or_else(|| panic!("no {kind}; events so far: {out:#?}"));
        let e = n["event"].clone();
        let done = e["type"] == kind;
        out.push(e);
        if done {
            return out;
        }
    }
}

/// Sends a message and waits for its first prompt or init offer.
pub async fn send_to_prompt(d: &D, c: &mut Client, chat: &str, kind: &str) -> Value {
    let r = d.send(c, chat, "go").await;
    assert!(r.get("result").is_some(), "chat.send: {r}");
    until(c, chat, kind).await.pop().expect("prompt")
}

/// `permission.answer` for `ask` in `chat`.
pub async fn answer(c: &mut Client, chat: &str, ask: &Value, a: &str) -> Value {
    c.call(
        "permission.answer",
        json!({ "chatId": chat, "askId": ask["askId"], "answer": a }),
    )
    .await
}

/// Sends a message and runs it to the end, answering each prompt with `f`.
pub async fn run_with(
    d: &D,
    c: &mut Client,
    chat: &str,
    f: impl FnMut(&Value) -> Option<&'static str>,
) -> Vec<(u64, Value)> {
    let r = d.send(c, chat, "go").await;
    assert!(r.get("result").is_some(), "chat.send: {r}");
    d.collect_answering(c, chat, f).await
}

/// Each prompt answered the same way.
pub fn always(a: &'static str) -> impl FnMut(&Value) -> Option<&'static str> {
    move |_| Some(a)
}

/// The `toolResult` events in order.
pub fn results(ev: &[(u64, Value)]) -> Vec<Value> {
    of_type(ev, "toolResult").into_iter().cloned().collect()
}

/// The model copy of the stored result of `call_id`: (outcome, text).
pub fn model_copy(d: &D, chat: &str, call_id: &str) -> (String, String) {
    let rec = d
        .messages(chat)
        .into_iter()
        .find(|r| r["type"] == "toolResult" && r["callId"] == call_id)
        .unwrap_or_else(|| panic!("no result for {call_id}"));
    let copy = &rec["modelCopy"];
    let text = copy["message"]
        .as_str()
        .or_else(|| copy["output"].as_str())
        .unwrap_or_default()
        .to_owned();
    (rec["outcome"].as_str().unwrap_or_default().to_owned(), text)
}

/// The text of every result the model was given, in order.
pub fn result_texts(d: &D, chat: &str) -> Vec<(String, String)> {
    d.messages(chat)
        .iter()
        .filter(|r| r["type"] == "toolResult")
        .map(|r| {
            let copy = &r["modelCopy"];
            (
                r["outcome"].as_str().unwrap_or_default().to_owned(),
                copy["message"]
                    .as_str()
                    .or_else(|| copy["output"].as_str())
                    .unwrap_or_default()
                    .to_owned(),
            )
        })
        .collect()
}

/// The `permission` log records, in order.
pub fn verdicts(d: &D, chat: &str) -> Vec<Value> {
    d.log(chat)
        .into_iter()
        .filter(|r| r["type"] == "permission")
        .collect()
}

/// The rules file and its sidecar for a project.
pub fn rules_file(d: &D, project: &str) -> PathBuf {
    d.home().join("rules").join(format!("{project}.toml"))
}

pub fn rules_side(d: &D, project: &str) -> PathBuf {
    d.home().join("rules").join(format!("{project}.state.json"))
}

/// Writes a rules file as an editor outside the app would (R6).
pub fn write_rules(home: &Path, project: &str, text: &str) {
    let dir = home.join("rules");
    std::fs::create_dir_all(&dir).expect("rules");
    std::fs::write(dir.join(format!("{project}.toml")), text).expect("rules file");
}

/// The SHA-256 of the project's rules file now; `None` when it is missing.
pub fn rules_hash(home: &Path, project: &str) -> Option<String> {
    std::fs::read(home.join("rules").join(format!("{project}.toml")))
        .ok()
        .map(|b| svapna_agent::rules::sha256_hex(&b))
}

/// `rules.acknowledge` with the file's current hash, which must succeed (R7).
pub async fn acknowledge(d: &D, c: &mut Client, project: &str) {
    let r = c
        .call(
            "rules.acknowledge",
            json!({ "projectId": project, "hash": rules_hash(d.home(), project) }),
        )
        .await;
    assert!(r.get("result").is_some(), "rules.acknowledge: {r}");
}

/// Writes a rules file and a sidecar that records it, as if svapna had written it, before the daemon first reads the project's rules (R6).
pub fn seed_rules(home: &Path, project: &str, text: &str) {
    let dir = home.join("rules");
    std::fs::create_dir_all(&dir).expect("rules");
    std::fs::write(dir.join(format!("{project}.toml")), text).expect("rules file");
    let side = json!({
        "v": 1,
        "hash": svapna_agent::rules::sha256_hex(text.as_bytes()),
        "rules": [],
    });
    std::fs::write(dir.join(format!("{project}.state.json")), side.to_string()).expect("sidecar");
}

/// A rule id.
pub fn rid(n: u32) -> String {
    format!("0193a1b2-c3d4-7e5f-8a9b-{n:012x}")
}

/// One `[[rule]]` shell table.
pub fn shell_rule(n: u32, verdict: &str, words: &[&str]) -> String {
    let words: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
    format!(
        "[[rule]]\nid = \"{}\"\nclass = \"shell\"\nverdict = \"{verdict}\"\nwords = [{}]\nexact = false\ncreatedAt = \"2026-11-30T09:12:00Z\"\n\n",
        rid(n),
        words.join(", ")
    )
}

/// One `[[rule]]` path table.
pub fn path_rule(n: u32, class: &str, verdict: &str, glob: &str) -> String {
    format!(
        "[[rule]]\nid = \"{}\"\nclass = \"{class}\"\nverdict = \"{verdict}\"\nglob = '{glob}'\ncreatedAt = \"2026-11-30T09:12:00Z\"\n\n",
        rid(n)
    )
}

/// The project's rules file as text.
pub fn rules_text(d: &D, project: &str) -> String {
    std::fs::read_to_string(rules_file(d, project)).unwrap_or_default()
}

/// Waits up to `wait` for a `rules.status` for `project` on `c`, keeping other lines aside.
pub async fn rules_status(c: &mut Client, project: &str, wait: Duration) -> Option<Value> {
    let is_ours = |v: &Value| v["method"] == "rules.status" && v["params"]["projectId"] == project;
    if let Some(i) = c.notes.iter().position(is_ours) {
        return c.notes.remove(i).map(|v| v["params"].clone());
    }
    let deadline = Instant::now() + wait;
    let mut kept = Vec::new();
    let found = loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break None;
        }
        let Some(v) = c.next_note(left).await else {
            break None;
        };
        if is_ours(&v) {
            break Some(v["params"].clone());
        }
        kept.push(v);
    };
    for v in kept.into_iter().rev() {
        c.notes.push_front(v);
    }
    found
}

/// The real shell with `HOME` set as the child sees it, or unknown.
pub fn shell_with_home(home: Option<&Path>) -> Shell {
    let mut s = Shell::detect();
    s.env.home = home.map(|p| p.display().to_string());
    s
}

/// The PowerShell fallback: no Git Bash found (P2.3 B2).
pub fn powershell_shell() -> Shell {
    let mut inputs = svapna_agent::shell::ShellLocatorInputs::from_system();
    inputs.machine_install_path = None;
    inputs.user_install_path = None;
    inputs.git_exec_path = None;
    let s = Shell::locate(&inputs);
    assert_eq!(s.kind, svapna_policy::ShellKind::Powershell);
    s
}

/// A path in the POSIX form Git Bash reads (`/c/...`).
pub fn posix(p: &Path) -> String {
    let s = long(p).display().to_string().replace('\\', "/");
    match s.split_once(':') {
        Some((drive, rest)) => format!("/{}{rest}", drive.to_lowercase()),
        None => s,
    }
}

/// The pipe probe: a PowerShell script that connects to the daemon's pipe, records the first line it gets within 3 s, then sends `frames` and records the rest until the pipe closes.
pub struct Probe {
    pub script: PathBuf,
    pub out: PathBuf,
}

impl Probe {
    pub fn new(w: &World, d: &D, name: &str, frames: &[Value]) -> Self {
        let pipe = svapna_ipc::home::pipe_name_for_home(d.home()).expect("pipe");
        let pipe = pipe.trim_start_matches(r"\\.\pipe\").to_owned();
        let dir = w.base.join("probes");
        std::fs::create_dir_all(&dir).expect("probes");
        let script = dir.join(format!("{name}.ps1"));
        let out = dir.join(format!("{name}.out"));
        let token_file = d.home().join("daemon").join("token");
        let frames: Vec<String> = frames
            .iter()
            .map(|f| format!("'{}'", f.to_string().replace('\'', "''")))
            .collect();
        let text = format!(
            r"$ErrorActionPreference = 'Stop'
$out = '{out}'
$token = (Get-Content -Raw -LiteralPath '{token}').Trim()
$log = New-Object System.Text.StringBuilder
try {{
  $p = New-Object System.IO.Pipes.NamedPipeClientStream('.', '{pipe}', [System.IO.Pipes.PipeDirection]::InOut, [System.IO.Pipes.PipeOptions]::Asynchronous)
  $p.Connect(5000)
  [void]$log.AppendLine('CONNECTED pid=' + $PID)
  $r = New-Object System.IO.StreamReader($p)
  $first = $r.ReadLineAsync()
  if ($first.Wait(1000)) {{ [void]$log.AppendLine('FIRST ' + $first.Result) }} else {{ [void]$log.AppendLine('FIRST none') }}
  try {{
    $w = New-Object System.IO.StreamWriter($p, (New-Object System.Text.UTF8Encoding($false)))
    $w.AutoFlush = $true
    foreach ($f in @({frames})) {{ $w.WriteLine($f.Replace('TOKEN', $token)) }}
    [void]$log.AppendLine('WROTE')
    $next = $first
    if ($first.IsCompleted) {{ $next = $r.ReadLineAsync() }}
    for ($i = 0; $i -lt 4; $i++) {{
      if (-not $next.Wait(2000)) {{ [void]$log.AppendLine('REST none'); break }}
      if ($null -eq $next.Result) {{ [void]$log.AppendLine('REST closed'); break }}
      [void]$log.AppendLine('REST ' + $next.Result)
      $next = $r.ReadLineAsync()
    }}
  }} catch {{ [void]$log.AppendLine('WRITEFAILED ' + $_.Exception.Message) }}
}} catch {{ [void]$log.AppendLine('ERR ' + $_.Exception.Message) }}
[IO.File]::WriteAllText($out, $log.ToString())
",
            out = out.display(),
            token = token_file.display(),
            frames = frames.join(", "),
        );
        std::fs::write(&script, text).expect("probe script");
        Self { script, out }
    }

    /// The command that runs it from Git Bash.
    pub fn command(&self) -> String {
        format!(
            "/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe -NoProfile -ExecutionPolicy Bypass -File '{}'",
            posix(&self.script)
        )
    }

    pub fn output(&self) -> String {
        std::fs::read_to_string(&self.out).unwrap_or_default()
    }
}

/// A `daemon.hello` frame whose token the probe fills in.
pub fn hello_frame() -> Value {
    json!({
        "jsonrpc": "2.0", "id": 1, "method": "daemon.hello",
        "params": {
            "protocolVersion": PROTO,
            "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
            "token": "TOKEN"
        }
    })
}
