//! Shared harness for the daemon's P1.3 tests: the in-process test daemon
//! (`test_support::TestDaemon`, V18) with its own temp `SVAPNA_HOME`, a
//! recording in-memory key store (D2) and the fake transport, plus a raw
//! pipe client. Nothing here spawns the real daemon binary or touches the
//! Windows Credential Manager.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{
    FakeExchange, FakeTransport, Fixture, GeminiOptions, Jitter, KeyEntry, KeyStore, KeyStoreError,
    MemoryKeyStore, TokioClock,
};
use svapna_daemon_lib::test_support::{TestDaemon, TestParts};
use svapna_protocol::Secret;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};

pub const PROTO: u32 = svapna_protocol::PROTOCOL_VERSION;

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A unique temp folder, deleted on drop (best effort).
pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "svapna-p13-{}-{n}-{}-{label}",
            std::process::id(),
            uuid_like()
        ));
        std::fs::create_dir_all(&path).expect("temp dir");
        Self { path }
    }
}

fn uuid_like() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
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

/// An in-memory key store that records every entry it is asked about.
#[derive(Clone, Default)]
pub struct Recording {
    inner: MemoryKeyStore,
    seen: Arc<Mutex<Vec<KeyEntry>>>,
}

impl Recording {
    pub fn seen(&self) -> Vec<KeyEntry> {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn stored(&self, entry: &KeyEntry) -> Option<String> {
        self.inner
            .get(entry)
            .expect("get")
            .map(|s| s.expose().to_owned())
    }

    pub fn remove(&self, entry: &KeyEntry) {
        self.inner.delete(entry).expect("delete");
    }

    fn note(&self, entry: &KeyEntry) {
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(entry.clone());
    }
}

impl KeyStore for Recording {
    fn get(&self, entry: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        self.note(entry);
        self.inner.get(entry)
    }

    fn set(&self, entry: &KeyEntry, key: &Secret) -> Result<(), KeyStoreError> {
        self.note(entry);
        self.inner.set(entry, key)
    }

    fn delete(&self, entry: &KeyEntry) -> Result<(), KeyStoreError> {
        self.note(entry);
        self.inner.delete(entry)
    }
}

/// No jitter: back-offs without a server delay are immediate.
pub struct NoJitter;

impl Jitter for NoJitter {
    fn sample(&self, _max_seconds: f64) -> f64 {
        0.0
    }
}

/// A test daemon with its parts.
pub struct D {
    pub daemon: TestDaemon,
    pub keys: Recording,
    pub fake: FakeTransport,
    pub home: TempDir,
}

impl D {
    pub fn start(label: &str, script: Vec<FakeExchange>) -> Self {
        let home = TempDir::new(label);
        let keys = Recording::default();
        let fake = FakeTransport::with_script(script);
        let daemon = TestDaemon::start(
            &home.path,
            TestParts {
                keys: Arc::new(keys.clone()),
                transport: Arc::new(fake.clone()),
                clock: Arc::new(TokioClock::new()),
                jitter: Arc::new(NoJitter),
                options: GeminiOptions::default(),
                // P1.5 W6, W15 (test fix, P1.5 test agent).
                resume_gate: None,
                tool_hook: None,
            },
        )
        .expect("start the test daemon");
        Self {
            daemon,
            keys,
            fake,
            home,
        }
    }

    pub fn token(&self) -> String {
        std::fs::read_to_string(self.home.path.join("daemon").join("token"))
            .expect("token")
            .trim()
            .to_owned()
    }

    pub async fn raw(&self) -> Raw {
        Raw::open(&pipe_name(&self.home.path)).await
    }

    /// A connection that has completed the handshake.
    pub async fn ready(&self) -> Raw {
        let mut raw = self.raw().await;
        let r = raw.call("daemon.hello", hello_params(&self.token())).await;
        assert!(r.get("result").is_some(), "handshake failed: {r}");
        raw
    }
}

/// The pipe name for a home, through the product's helper (S1 itself is
/// tested in P1.1).
pub fn pipe_name(home: &Path) -> String {
    svapna_ipc::home::pipe_name_for_home(home).expect("pipe name")
}

pub fn hello_params(token: &str) -> Value {
    json!({
        "protocolVersion": PROTO,
        "clientVersion": { "semver": env!("CARGO_PKG_VERSION"), "buildId": env!("SVAPNA_BUILD_ID") },
        "token": token,
    })
}

/// The K1 entry for `home`, with the hash computed independently of the
/// product (P1.1 K14: canonical path, lower-cased, SHA-256 by PowerShell).
pub fn expected_entry(home: &Path) -> KeyEntry {
    let resolved = std::fs::canonicalize(home).expect("canonicalize");
    let s = resolved.to_string_lossy().to_string();
    let s = s.strip_prefix(r"\\?\").map_or(s.clone(), str::to_owned);
    let canonical = s.trim_end_matches(['\\', '/']).to_lowercase();
    let script = format!(
        "$b=[Text.Encoding]::UTF8.GetBytes('{}'); -join ([Security.Cryptography.SHA256]::Create().ComputeHash($b) | ForEach-Object {{ $_.ToString('x2') }})",
        canonical.replace('\'', "''")
    );
    let out = Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .expect("powershell");
    let hash = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    assert_eq!(hash.len(), 64, "sha256: {hash}");
    KeyEntry::new("svapna", &format!("gemini-{}", &hash[..12]))
}

/// The fixtures folder of the provider crate.
pub fn fixture(name: &str) -> FakeExchange {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("provider")
        .join("tests")
        .join("fixtures")
        .join(format!("{name}.json"));
    FakeExchange::from(&Fixture::load(&path).unwrap_or_else(|e| panic!("{name}: {e}")))
}

/// A key-shaped canary assembled at run time (F3).
pub fn canary_key() -> String {
    let n = format!(
        "{:032x}{:08x}",
        uuid_like(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    format!("{}{}{}-_", "AI", "za", &n[..33])
}

/// A raw JSON-RPC pipe client.
pub struct Raw {
    pipe: NamedPipeClient,
    buf: Vec<u8>,
    next_id: i64,
}

impl Raw {
    pub async fn open(name: &str) -> Self {
        let start = Instant::now();
        loop {
            match ClientOptions::new().open(name) {
                Ok(pipe) => {
                    return Self {
                        pipe,
                        buf: Vec::new(),
                        next_id: 1,
                    };
                }
                Err(e) if start.elapsed() < Duration::from_secs(5) => {
                    let _ = e;
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                Err(e) => panic!("open {name}: {e}"),
            }
        }
    }

    pub async fn send_line(&mut self, line: &str) {
        let mut bytes = line.as_bytes().to_vec();
        bytes.push(b'\n');
        self.pipe.write_all(&bytes).await.expect("write");
    }

    /// One response line, or `None` on EOF or after 5 s.
    pub async fn recv(&mut self) -> Option<Value> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(i) = self.buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=i).collect();
                let v: Value = serde_json::from_slice(&line).expect("json line");
                // P1.6 I4 pushes usage.totals after every hello; P1.3's cases don't concern it.
                if v.get("id").is_none() && v["method"] == "usage.totals" {
                    continue;
                }
                return Some(v);
            }
            let mut chunk = [0_u8; 4096];
            let left = deadline.saturating_duration_since(Instant::now());
            match tokio::time::timeout(left, self.pipe.read(&mut chunk)).await {
                Ok(Ok(n)) if n > 0 => self.buf.extend_from_slice(&chunk[..n]),
                _ => return None,
            }
        }
    }

    /// Sends a request and returns its response.
    pub async fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.send_line(&line.to_string()).await;
        let r = self.recv().await.expect("a response");
        assert_eq!(r["id"], json!(id), "{r}");
        r
    }
}

pub fn code(r: &Value) -> Option<i64> {
    r["error"]["code"].as_i64()
}

/// Every file under `dir`, recursively, with its bytes.
pub fn all_files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(bytes) = std::fs::read(&p) {
                out.push((p, bytes));
            }
        }
    }
    out
}

/// The encodings of `key` the sweeps look for (raw, lower-case,
/// percent-encoded, hex, UTF-16LE, JSON `\u`).
pub fn encodings(key: &str) -> Vec<Vec<u8>> {
    use std::fmt::Write as _;
    let mut hex = String::new();
    let mut pct = String::new();
    let mut ju = String::new();
    let mut utf16 = Vec::new();
    for b in key.bytes() {
        let _ = write!(hex, "{b:02x}");
        let _ = write!(pct, "%{b:02X}");
        let _ = write!(ju, "\\u{:04x}", u32::from(b));
        utf16.push(b);
        utf16.push(0);
    }
    vec![
        key.as_bytes().to_vec(),
        key.to_lowercase().into_bytes(),
        hex.to_uppercase().into_bytes(),
        hex.into_bytes(),
        pct.into_bytes(),
        ju.into_bytes(),
        utf16,
    ]
}

/// Whether `haystack` holds `key` in any encoding.
pub fn holds(haystack: &[u8], key: &str) -> bool {
    encodings(key)
        .iter()
        .any(|e| haystack.windows(e.len()).any(|w| w == e.as_slice()))
}
