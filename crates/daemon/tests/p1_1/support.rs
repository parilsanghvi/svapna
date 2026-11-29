//! Shared fixtures for the P1.1 integration tests: the harness described in
//! docs/specs/p1.1-protocol-tests.md ("Harness and conventions"). Every
//! daemon runs with its own temp `SVAPNA_HOME`; nothing here touches the real
//! `%USERPROFILE%\.svapna` or a real running daemon.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

/// The daemon binary under test.
pub const DAEMON_EXE: &str = env!("CARGO_BIN_EXE_svapna-daemon");
/// The daemon's semver (the workspace version).
pub const SEMVER: &str = env!("CARGO_PKG_VERSION");
/// The build id of this tree, from the shared build-id helper (K2).
pub const BUILD_ID: &str = env!("SVAPNA_BUILD_ID");
/// The protocol version.
pub const PROTO: u32 = svapna_protocol::PROTOCOL_VERSION;
/// 16 MiB (W2, K12).
pub const MIB16: usize = 16 * 1024 * 1024;

/// A `provider` value the daemon rejects with -32602 before it touches the
/// key store (P1.3 V17). Since P1.3 the daemon stores keys for real, and
/// these tests spawn the real daemon binary, whose key store is the Windows
/// Credential Manager; every `provider.setKey` sent here must therefore be
/// one the daemon refuses before storage (P1.3 D2). Successful `setKey`
/// calls are tested in the P1.3 tests with the in-process test daemon and
/// an in-memory key store.
pub const NOT_A_PROVIDER: &str = "p1-1-test-not-a-provider";

/// This build as a `clientVersion` / `daemonVersion` JSON object.
pub fn this_version() -> Value {
    json!({ "semver": SEMVER, "buildId": BUILD_ID })
}

/// A JSON version object.
pub fn version(semver: &str, build_id: &str) -> Value {
    json!({ "semver": semver, "buildId": build_id })
}

// ---------------------------------------------------------------------------
// Temp folders

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh, unique temp folder, deleted on drop (best effort).
pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos());
        let path = std::env::temp_dir().join(format!(
            "svapna-p11-{}-{n}-{nanos}-{label}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    pub fn join(&self, rel: &str) -> PathBuf {
        self.path.join(rel)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.path).is_ok() || !self.path.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

pub fn token_path(home: &Path) -> PathBuf {
    home.join("daemon").join("token")
}

pub fn log_path(home: &Path) -> PathBuf {
    home.join("logs").join("daemon.log")
}

pub fn read_token(home: &Path) -> Option<String> {
    std::fs::read_to_string(token_path(home))
        .ok()
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
}

/// Waits until `cond` is true or `limit` passes. Returns whether it held.
pub fn wait_for(limit: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if cond() {
            return true;
        }
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Async version of [`wait_for`].
pub async fn wait_for_async(limit: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    loop {
        if cond() {
            return true;
        }
        if start.elapsed() >= limit {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// ---------------------------------------------------------------------------
// Pipe names

/// The pipe name for `home`, through the product's helper (harness use; S1 is
/// checked independently by T-P1.1-79).
pub fn pipe_for(home: &Path) -> String {
    svapna_ipc::home::pipe_name_for_home(home).expect("pipe name")
}

/// The current user's SID, read independently with whoami.exe.
pub fn whoami_sid() -> String {
    static SID: OnceLock<String> = OnceLock::new();
    SID.get_or_init(|| {
        let out = Command::new(r"C:\Windows\System32\whoami.exe")
            .args(["/user", "/fo", "csv", "/nh"])
            .output()
            .expect("whoami");
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let sid = text
            .trim()
            .rsplit(',')
            .next()
            .expect("whoami csv")
            .trim_matches('"')
            .to_owned();
        assert!(sid.starts_with("S-1-"), "unexpected whoami output: {text}");
        sid
    })
    .clone()
}

/// SHA-256 of `bytes` as lower-case hex, computed independently by
/// PowerShell / .NET.
pub fn sha256_hex_independent(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut hex = String::new();
    for b in bytes {
        let _ = write!(hex, "{b:02x}");
    }
    let script = format!(
        "$h='{hex}'; $b=New-Object byte[] ($h.Length/2); for($i=0;$i -lt $b.Length;$i++){{$b[$i]=[Convert]::ToByte($h.Substring(2*$i,2),16)}}; -join ([Security.Cryptography.SHA256]::Create().ComputeHash($b) | ForEach-Object {{ $_.ToString('x2') }})"
    );
    let out = powershell(&script);
    assert_eq!(out.len(), 64, "unexpected SHA-256 output: {out}");
    out
}

/// The canonical home of K14 / K30, computed independently: create, resolve
/// the final path, strip `\\?\`, trim trailing separators, `to_lowercase`.
pub fn canonical_independent(home: &Path) -> String {
    std::fs::create_dir_all(home).expect("create home");
    let resolved = std::fs::canonicalize(home).expect("canonicalize");
    let s = resolved.to_string_lossy().to_string();
    let s = s.strip_prefix(r"\\?\").map_or(s.clone(), str::to_owned);
    s.trim_end_matches(['\\', '/']).to_lowercase()
}

/// The S1 pipe name computed without the product's code.
pub fn pipe_independent(home: &Path) -> String {
    let canonical = canonical_independent(home);
    let hash = sha256_hex_independent(canonical.as_bytes());
    format!(r"\\.\pipe\svapna-{}-{}", whoami_sid(), &hash[..12])
}

/// Every pipe in the pipe namespace whose name starts with `svapna-`.
pub fn svapna_pipes() -> Vec<String> {
    std::fs::read_dir(r"\\.\pipe\")
        .expect("list pipes")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.to_ascii_lowercase().starts_with("svapna-"))
        .collect()
}

/// True if a pipe with this full name exists (without connecting to it).
pub fn pipe_exists(full_name: &str) -> bool {
    let short = full_name
        .trim_start_matches(r"\\.\pipe\")
        .to_ascii_lowercase();
    svapna_pipes()
        .iter()
        .any(|p| p.to_ascii_lowercase() == short)
}

// ---------------------------------------------------------------------------
// The daemon under test

/// A daemon started with its own `SVAPNA_HOME` (`TestDaemon` in the harness).
pub struct TestDaemon {
    pub home: PathBuf,
    pub child: Child,
    pub pipe: String,
}

impl TestDaemon {
    /// Starts the daemon for `home` and waits for its token file.
    pub fn start(home: &Path) -> Self {
        let child = spawn_daemon(home);
        let pipe = pipe_for(home);
        let mut d = Self {
            home: home.to_path_buf(),
            child,
            pipe,
        };
        let ready = wait_for(Duration::from_secs(10), || {
            read_token(home).is_some() && pipe_exists(&d.pipe)
        });
        assert!(
            ready,
            "daemon did not start (exit {:?}); log:\n{}",
            d.child.try_wait().ok().flatten(),
            log_text(home)
        );
        d
    }

    pub fn token(&self) -> String {
        read_token(&self.home).expect("token file")
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Waits for the process to exit; `None` if it is still running.
    pub fn wait_exit(&mut self, limit: Duration) -> Option<ExitStatus> {
        let start = Instant::now();
        loop {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Some(status);
            }
            if start.elapsed() >= limit {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Opens a raw connection.
    pub async fn raw(&self) -> Raw {
        Raw::open(&self.pipe).await
    }

    /// Opens a raw connection and completes the handshake.
    pub async fn ready(&self) -> Raw {
        let mut raw = self.raw().await;
        let r = raw.hello(&self.token()).await;
        assert!(r.get("result").is_some(), "handshake failed: {r}");
        raw
    }
}

impl Drop for TestDaemon {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

/// Starts the daemon binary for `home` with null stdio.
pub fn spawn_daemon(home: &Path) -> Child {
    spawn_daemon_exe(Path::new(DAEMON_EXE), home)
}

pub fn spawn_daemon_exe(exe: &Path, home: &Path) -> Child {
    Command::new(exe)
        .env("SVAPNA_HOME", home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn daemon")
}

// ---------------------------------------------------------------------------
// The raw client (RawClient in the harness)

/// What a read produced.
#[derive(Debug, PartialEq, Eq)]
pub enum Read {
    Line(String),
    Eof,
    Timeout,
}

/// A raw pipe client that writes arbitrary bytes and reads `\n` lines.
pub struct Raw {
    pub pipe: NamedPipeClient,
    buf: Vec<u8>,
    next_id: i64,
}

impl Raw {
    /// Opens `name`, retrying while all instances are busy (up to 5 s).
    pub async fn open(name: &str) -> Self {
        Self::try_open(name).await.expect("open pipe")
    }

    pub async fn try_open(name: &str) -> io::Result<Self> {
        let start = Instant::now();
        loop {
            match ClientOptions::new().open(name) {
                Ok(pipe) => {
                    return Ok(Self {
                        pipe,
                        buf: Vec::new(),
                        next_id: 1000,
                    });
                }
                Err(e)
                    if e.raw_os_error() == Some(231)
                        && start.elapsed() < Duration::from_secs(5) =>
                {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                Err(e) => return Err(e),
            }
        }
    }

    pub async fn send_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.pipe.write_all(bytes).await?;
        self.pipe.flush().await
    }

    pub async fn send_line(&mut self, line: &str) {
        let mut b = line.as_bytes().to_vec();
        b.push(b'\n');
        self.send_bytes(&b).await.expect("write line");
    }

    pub async fn send_json(&mut self, v: &Value) {
        self.send_line(&v.to_string()).await;
    }

    /// The next line, EOF, or a timeout.
    pub async fn read(&mut self, limit: Duration) -> Read {
        let deadline = tokio::time::Instant::now() + limit;
        loop {
            if let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=pos).collect();
                let text = String::from_utf8_lossy(&line[..line.len() - 1]).to_string();
                // P1.6 I4 pushes usage.totals after every hello; P1.1's cases don't concern it.
                if is_usage_push(&text) {
                    continue;
                }
                return Read::Line(text);
            }
            let mut chunk = vec![0u8; 64 * 1024];
            match tokio::time::timeout_at(deadline, self.pipe.read(&mut chunk)).await {
                Err(_) => return Read::Timeout,
                Ok(Ok(0) | Err(_)) => return Read::Eof,
                Ok(Ok(n)) => self.buf.extend_from_slice(&chunk[..n]),
            }
        }
    }

    /// The next line parsed as JSON; panics on EOF or timeout.
    pub async fn recv(&mut self) -> Value {
        match self.read(Duration::from_secs(10)).await {
            Read::Line(l) => serde_json::from_str(&l).unwrap_or_else(|_| panic!("not JSON: {l}")),
            other => panic!("expected a line, got {other:?}"),
        }
    }

    /// True if the next event within `limit` is EOF (no further line).
    pub async fn eof_within(&mut self, limit: Duration) -> bool {
        self.read(limit).await == Read::Eof
    }

    /// Sends a request with a fresh numeric id and returns the response.
    pub async fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send_json(&request(id, method, params)).await;
        let r = self.recv().await;
        assert_eq!(r["id"], json!(id), "response id mismatch: {r}");
        r
    }

    pub async fn hello(&mut self, token: &str) -> Value {
        self.call("daemon.hello", hello_params(token, PROTO)).await
    }
}

fn is_usage_push(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| {
        v.get("id").is_none() && v.get("method").and_then(Value::as_str) == Some("usage.totals")
    })
}

/// A JSON-RPC request object.
#[expect(clippy::needless_pass_by_value, reason = "callers build params inline")]
pub fn request(id: i64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

pub fn hello_params(token: &str, protocol: u32) -> Value {
    json!({ "protocolVersion": protocol, "clientVersion": this_version(), "token": token })
}

pub fn shutdown_params(reason: &str, client_version: &Value) -> Value {
    json!({ "reason": reason, "clientVersion": client_version })
}

/// The error code of a response, if it is an error.
pub fn code(r: &Value) -> Option<i64> {
    r.get("error")
        .and_then(|e| e.get("code"))
        .and_then(Value::as_i64)
}

// ---------------------------------------------------------------------------
// Logs and processes

pub fn log_text(home: &Path) -> String {
    std::fs::read(log_path(home)).map_or_else(
        |_| String::new(),
        |b| String::from_utf8_lossy(&b).to_string(),
    )
}

/// The log as JSON objects (lines that are not JSON become `{"_raw": ...}`).
pub fn log_lines(home: &Path) -> Vec<Value> {
    log_text(home)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|_| json!({ "_raw": l })))
        .collect()
}

/// A field of a log line, at the top level or under `fields` (K25 layouts).
pub fn field<'a>(line: &'a Value, name: &str) -> Option<&'a Value> {
    line.get(name)
        .or_else(|| line.get("fields").and_then(|f| f.get(name)))
        .filter(|v| !v.is_null())
}

/// The pids of every "daemon started" line in a home's log.
pub fn started_pids(home: &Path) -> Vec<u32> {
    log_lines(home)
        .iter()
        .filter(|l| field(l, "message").and_then(Value::as_str) == Some("daemon started"))
        .filter_map(|l| field(l, "pid").and_then(Value::as_u64))
        .filter_map(|p| u32::try_from(p).ok())
        .collect()
}

/// Runs a PowerShell snippet and returns its trimmed stdout.
pub fn powershell(script: &str) -> String {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .output()
        .expect("powershell");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// True if a process with this pid is running.
pub fn process_alive(pid: u32) -> bool {
    let out = Command::new(r"C:\Windows\System32\tasklist.exe")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
        .expect("tasklist");
    String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
}

/// The image path of a running process.
pub fn process_path(pid: u32) -> Option<String> {
    let p = powershell(&format!(
        "(Get-Process -Id {pid} -ErrorAction SilentlyContinue).Path"
    ));
    (!p.is_empty()).then_some(p)
}

/// The daemons a home's log says were started that are still running from
/// `exe` (the path check guards against a reused pid).
pub fn alive_started_from(home: &Path, exe: &Path) -> Vec<u32> {
    started_pids(home)
        .into_iter()
        .filter(|p| process_alive(*p))
        .filter(|p| process_path(*p).is_some_and(|path| Path::new(&path) == exe))
        .collect()
}

/// The S3 refusals in a home's log: the `reason` of each "daemon not started" line.
pub fn s3_reasons(home: &Path) -> Vec<String> {
    log_lines(home)
        .iter()
        .filter(|l| field(l, "message").and_then(Value::as_str) == Some("daemon not started"))
        .filter_map(|l| {
            field(l, "reason")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// The client process (ClientExe) and the stand-in exe

/// The stand-in test binary (`tests/stand_in.rs`), built by `cargo test`
/// alongside this one.
pub fn stand_in_exe() -> PathBuf {
    let exe = std::env::current_exe().expect("current exe");
    // Test binaries live in target/debug/deps, or with cargo's newer build-dir
    // layout in target/debug/build/<package>/<hash>/out: search near this one.
    let mut roots: Vec<PathBuf> = exe
        .ancestors()
        .skip(1)
        .take(3)
        .map(Path::to_path_buf)
        .collect();
    roots.dedup();
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for root in roots {
        find_stand_in(&root, 2, &mut best);
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p).expect(
        "stand_in test binary not found near this test binary; run `cargo test -p svapna-daemon`",
    )
}

fn find_stand_in(dir: &Path, depth: u32, best: &mut Option<(std::time::SystemTime, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if depth > 0 {
                find_stand_in(&path, depth - 1, best);
            }
        } else if name.starts_with("stand_in-")
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            let modified = entry.metadata().and_then(|m| m.modified()).ok();
            if let Some(m) = modified
                && best.as_ref().is_none_or(|(t, _)| m > *t)
            {
                *best = Some((m, path));
            }
        }
    }
}

/// A folder holding `client.exe` (the stand-in) and, optionally, the real
/// daemon as `svapna-daemon.exe` next to it (K22), plus a temp home.
pub struct ClientLayout {
    pub dir: TempDir,
    pub home: TempDir,
}

impl ClientLayout {
    pub fn new(with_daemon: bool) -> Self {
        let dir = TempDir::new("client");
        std::fs::copy(stand_in_exe(), dir.join("client.exe")).expect("copy client");
        if with_daemon {
            std::fs::copy(DAEMON_EXE, dir.join("svapna-daemon.exe")).expect("copy daemon");
        }
        let home = TempDir::new("home");
        Self { dir, home }
    }

    pub fn client_exe(&self) -> PathBuf {
        self.dir.join("client.exe")
    }

    /// A command that runs the client with this layout's home.
    pub fn command(&self) -> Command {
        let mut c = Command::new(self.client_exe());
        c.env("SVAPNA_HOME", &self.home.path)
            .env("SVAPNA_TEST_RESULT", self.dir.join("result.json"))
            .env_remove("SVAPNA_TEST_CLIENT_VERSION")
            .env_remove("SVAPNA_TEST_DAEMON_ROLE")
            .current_dir(&self.dir.path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        c
    }

    /// Runs the client to completion and returns its result JSON.
    pub fn run(&self, cmd: &mut Command) -> ClientRun {
        let start = Instant::now();
        let _ = std::fs::remove_file(self.dir.join("result.json"));
        let status = cmd.status().expect("run client");
        let elapsed = start.elapsed();
        let text = std::fs::read_to_string(self.dir.join("result.json")).unwrap_or_default();
        let result = serde_json::from_str(&text).unwrap_or(Value::Null);
        ClientRun {
            status,
            result,
            elapsed,
        }
    }

    pub fn run_default(&self) -> ClientRun {
        self.run(&mut self.command())
    }

    /// Runs `cmd` on the blocking pool, so an in-process fake keeps serving.
    pub async fn run_async(&self, mut cmd: Command) -> ClientRun {
        let result_file = self.dir.join("result.json");
        blocking(move || {
            let start = Instant::now();
            let _ = std::fs::remove_file(&result_file);
            let status = cmd.status().expect("run client");
            let elapsed = start.elapsed();
            let text = std::fs::read_to_string(&result_file).unwrap_or_default();
            ClientRun {
                status,
                result: serde_json::from_str(&text).unwrap_or(Value::Null),
                elapsed,
            }
        })
        .await
    }
}

impl Drop for ClientLayout {
    fn drop(&mut self) {
        kill_in_dir(&self.dir.path);
    }
}

/// Force-kills every process whose image lives in `dir`.
pub fn kill_in_dir(dir: &Path) {
    let _ = powershell(&format!(
        "Get-Process | Where-Object {{ $_.Path -and $_.Path.StartsWith('{}', 'OrdinalIgnoreCase') }} | Stop-Process -Force -ErrorAction SilentlyContinue",
        dir.display()
    ));
}

/// Marker files a Decoy left in `dir`.
pub fn decoy_markers(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |it| {
            it.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n.starts_with("decoy-ran."))
                .collect()
        },
    )
}

/// One finished client run.
#[derive(Debug)]
pub struct ClientRun {
    pub status: ExitStatus,
    /// `{"ok": {"daemon": HelloResult, "notice": ...}}` or `{"err": "Variant"}`.
    pub result: Value,
    pub elapsed: Duration,
}

impl ClientRun {
    pub fn ok(&self) -> Option<&Value> {
        self.result.get("ok")
    }

    pub fn err(&self) -> Option<&str> {
        self.result.get("err").and_then(Value::as_str)
    }
}

/// Runs a blocking closure on the blocking pool (so in-process fakes keep
/// being served on the test's runtime).
pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(f).await.expect("blocking task")
}

/// An environment list with `name` removed from PATH-like lookups.
pub fn path_with_first(dir: &Path) -> OsString {
    let mut p = OsString::from(dir.as_os_str());
    p.push(";");
    p.push(std::env::var_os("PATH").unwrap_or_default());
    p
}

/// Reads a PE file's subsystem field.
pub fn pe_subsystem(exe: &Path) -> u16 {
    let bytes = std::fs::read(exe).expect("read exe");
    let pe = u32::from_le_bytes(bytes[0x3c..0x40].try_into().expect("e_lfanew")) as usize;
    assert_eq!(&bytes[pe..pe + 4], b"PE\0\0", "no PE signature");
    // Optional header starts after the 4-byte signature and the 20-byte file header;
    // Subsystem is at offset 68 in both PE32 and PE32+.
    let off = pe + 24 + 68;
    u16::from_le_bytes([bytes[off], bytes[off + 1]])
}

/// Creates a directory junction `link` pointing at `target`.
pub fn make_junction(link: &Path, target: &Path) {
    powershell(&format!(
        "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
        link.display(),
        target.display()
    ));
    assert!(
        link.is_dir(),
        "could not create junction {}",
        link.display()
    );
}
