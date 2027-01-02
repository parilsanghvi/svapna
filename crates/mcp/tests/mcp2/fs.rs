//! FS, the made-up service: a few lines of HTTP on this PC that keep every request, refuse a wrong one, and answer as the test says.

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const JSON: &str = "application/json";
const PATIENCE: Duration = Duration::from_secs(60);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Something the test lets happen.
#[derive(Clone, Default)]
pub struct Flag(Arc<AtomicBool>);

impl Flag {
    pub fn set(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// One request as it came.
#[derive(Debug, Clone)]
pub struct Seen {
    pub verb: String,
    pub path: String,
    /// The request without its body.
    pub head: String,
    /// Null when it isn't JSON.
    pub body: Value,
    /// The body as it came.
    pub raw: String,
    pub at: Instant,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().skip(1).find_map(|line| {
            let (own, value) = line.split_once(':')?;
            own.eq_ignore_ascii_case(name).then_some(value.trim())
        })
    }

    pub fn method(&self) -> &str {
        self.body["method"].as_str().unwrap_or_default()
    }

    pub fn input(&self) -> &Value {
        &self.body["params"]["arguments"]
    }

    fn is_new(&self) -> bool {
        self.header("mcp-protocol-version") == Some("2026-07-28")
    }
}

/// One step of an answer.
#[derive(Clone)]
pub enum Step {
    Send(Vec<u8>),
    Wait(Duration),
    Until(Flag),
    /// Sends the same again and again until svapna hangs up.
    Forever(Vec<u8>),
}

pub type Reply = Vec<Step>;

type Rule = Arc<dyn Fn(&Seen) -> Reply + Send + Sync>;

/// Which versions of MCP the service speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Era {
    New,
    /// Refuses 2026-07-28 and lists 2025-11-25.
    ListsOld,
    OldEmpty,
    OldError,
    OldSession,
    /// Refuses 2026-07-28 and lists a version that doesn't exist.
    NoneShared,
    /// Knows no first question of 2026, and answers the old one with this version.
    Old(&'static str),
    /// Refuses 2026-07-28 and lists this version only.
    Lists(&'static str),
    /// Knows only the form of 2024 with two addresses.
    TwoAddresses,
}

struct Plan {
    era: Era,
    tools: Value,
    rules: HashMap<String, Rule>,
}

struct Inner {
    seen: Mutex<Vec<Seen>>,
    wrong: Mutex<Vec<String>>,
    plan: Mutex<Plan>,
    closing: AtomicBool,
}

pub struct Fs {
    pub address: SocketAddr,
    inner: Arc<Inner>,
    door: Mutex<Option<JoinHandle<()>>>,
}

impl Drop for Fs {
    fn drop(&mut self) {
        self.close();
    }
}

pub fn plain_tool(name: &str) -> Value {
    json!({
        "name": name, "description": format!("The tool {name}."),
        "inputSchema": { "type": "object", "properties": { "number": { "type": "integer" } } },
    })
}

impl Fs {
    pub fn new() -> Self {
        Self::at("127.0.0.1:0").expect("a free port")
    }

    pub fn of(era: Era) -> Self {
        let fs = Self::new();
        lock(&fs.inner.plan).era = era;
        fs
    }

    pub fn at(address: &str) -> std::io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        let address = listener.local_addr()?;
        let names = ["read_issue", "post_comment", "delete_repo"];
        let inner = Arc::new(Inner {
            seen: Mutex::default(),
            wrong: Mutex::default(),
            plan: Mutex::new(Plan {
                era: Era::New,
                tools: names.iter().map(|name| plain_tool(name)).collect(),
                rules: HashMap::new(),
            }),
            closing: AtomicBool::new(false),
        });
        let own = Arc::clone(&inner);
        let door = std::thread::spawn(move || {
            for stream in listener.incoming() {
                if own.closing.load(Ordering::SeqCst) {
                    break;
                }
                if let Ok(stream) = stream {
                    let inner = Arc::clone(&own);
                    std::thread::spawn(move || serve(stream, &inner));
                }
            }
        });
        Ok(Self {
            address,
            inner,
            door: Mutex::new(Some(door)),
        })
    }

    /// Stops listening: from now on nothing answers at the address.
    pub fn close(&self) {
        self.inner.closing.store(true, Ordering::SeqCst);
        if let Some(door) = lock(&self.door).take() {
            let _ = TcpStream::connect(self.address);
            let _ = door.join();
        }
    }

    pub fn url(&self) -> String {
        self.url_of("/mcp")
    }

    pub fn url_of(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    pub fn tools(&self, tools: Value) {
        lock(&self.inner.plan).tools = tools;
    }

    /// Answers `method` with `rule` from now on; `*` stands for every request without a rule of its own.
    pub fn on(&self, method: &str, rule: impl Fn(&Seen) -> Reply + Send + Sync + 'static) {
        lock(&self.inner.plan)
            .rules
            .insert(method.to_owned(), Arc::new(rule));
    }

    /// Answers as usual again.
    pub fn as_usual(&self) {
        lock(&self.inner.plan).rules.clear();
    }

    pub fn seen(&self) -> Vec<Seen> {
        lock(&self.inner.seen).clone()
    }

    pub fn count(&self, method: &str) -> usize {
        let seen = lock(&self.inner.seen);
        seen.iter().filter(|s| s.method() == method).count()
    }

    /// SENT: the calls that reached FS.
    pub fn sent(&self) -> usize {
        self.count("tools/call")
    }

    /// What svapna sent against the specification.
    #[track_caller]
    pub fn assert_well_asked(&self) {
        let wrong = lock(&self.inner.wrong).clone();
        assert!(wrong.is_empty(), "wrong requests: {wrong:?}");
    }

    #[track_caller]
    pub fn assert_untouched(&self, what: &str) {
        let seen = self.seen();
        let lines: Vec<String> = seen
            .iter()
            .map(|s| format!("{} {} {}", s.verb, s.path, s.method()))
            .collect();
        assert!(lines.is_empty(), "{what}: the other address got {lines:?}");
    }
}

/// An answer with a length, after which the connection closes.
pub fn page(status: u16, headers: &[(&str, &str)], kind: &str, body: &str) -> Reply {
    let mut head = format!("HTTP/1.1 {status} Test\r\n");
    for (name, value) in headers {
        head += &format!("{name}: {value}\r\n");
    }
    let rest = format!(
        "content-type: {kind}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    vec![Step::Send(
        [head, rest, body.to_owned()].concat().into_bytes(),
    )]
}

pub fn text_page(status: u16, body: &str) -> Reply {
    page(status, &[], "text/plain", body)
}

pub fn moved(status: u16, to: &str) -> Reply {
    page(status, &[("location", to)], "text/plain", "")
}

/// The JSON of a good answer to this request.
pub fn good(seen: &Seen, mut result: Value) -> Value {
    if seen.is_new() && result["resultType"].is_null() {
        result["resultType"] = json!("complete");
    }
    json!({ "jsonrpc": "2.0", "id": seen.body["id"], "result": result })
}

pub fn answer(seen: &Seen, result: Value) -> Reply {
    page(200, &[], JSON, &good(seen, result).to_string())
}

pub fn text_answer(seen: &Seen, text: &str) -> Reply {
    answer(
        seen,
        json!({ "content": [{ "type": "text", "text": text }] }),
    )
}

pub fn error(seen: &Seen, status: u16, code: i64, message: &str, data: &Value) -> Reply {
    let id = &seen.body["id"];
    let error = json!({ "code": code, "message": message, "data": data });
    let body = json!({ "jsonrpc": "2.0", "id": id, "error": error });
    page(status, &[], JSON, &body.to_string())
}

/// The start of a stream of events.
pub fn stream() -> Step {
    let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
    Step::Send(head.as_bytes().to_vec())
}

pub fn event(message: &Value) -> Step {
    Step::Send(format!("data: {message}\n\n").into_bytes())
}

/// A tool list as FS usually gives it.
pub fn tool_list(tools: &Value) -> Value {
    // A long life here would let the library answer from its own memory.
    json!({ "tools": tools, "ttlMs": 3_600_000, "cacheScope": "private" })
}

fn read(stream: &mut TcpStream) -> Option<Seen> {
    let (mut bytes, mut chunk) = (Vec::new(), [0; 16_384]);
    let end = loop {
        if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        let read = stream.read(&mut chunk).ok().filter(|n| *n > 0)?;
        bytes.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&bytes[..end]).into_owned();
    let mut words = head.lines().next()?.split(' ').map(str::to_owned);
    let (verb, path) = (words.next()?, words.next()?);
    let mut seen = Seen {
        verb,
        path,
        head,
        body: Value::Null,
        raw: String::new(),
        at: Instant::now(),
    };
    let length = seen.header("content-length").map(str::parse::<usize>);
    let length = length.and_then(Result::ok).unwrap_or(0);
    while bytes.len() < end + length {
        let read = stream.read(&mut chunk).ok().filter(|n| *n > 0)?;
        bytes.extend_from_slice(&chunk[..read]);
    }
    let body = &bytes[end..end + length];
    seen.body = serde_json::from_slice(body).unwrap_or(Value::Null);
    seen.raw = String::from_utf8_lossy(body).into_owned();
    Some(seen)
}

/// What is wrong with a request by the specification of 28 July 2026, transports part.
fn fault_of(seen: &Seen) -> Option<String> {
    let method = seen.body["method"].as_str()?;
    if !seen.is_new() {
        return None;
    }
    let version = &seen.body["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"];
    if seen.body["id"] != Value::Null && version != "2026-07-28" {
        return Some(format!("{method}: the body names the version {version}"));
    }
    if seen.header("mcp-method") != Some(method) {
        return Some(format!("{method}: Mcp-Method is wrong or missing"));
    }
    let name = seen.body["params"]["name"].as_str();
    if method == "tools/call" && seen.header("mcp-name") != name {
        return Some(format!("{method}: Mcp-Name is wrong or missing"));
    }
    let accept = seen.header("accept").unwrap_or_default();
    if !accept.contains(JSON) || !accept.contains("text/event-stream") {
        return Some(format!("{method}: Accept is {accept}"));
    }
    None
}

fn serve(mut stream: TcpStream, inner: &Inner) {
    let _ = stream.set_read_timeout(Some(PATIENCE));
    let Some(seen) = read(&mut stream) else {
        return;
    };
    lock(&inner.seen).push(seen.clone());
    let (era, tools, rule) = {
        let plan = lock(&inner.plan);
        let rule = plan.rules.get(seen.method()).or(plan.rules.get("*"));
        (plan.era, plan.tools.clone(), rule.cloned())
    };
    let reply = if let Some(wrong) = fault_of(&seen) {
        let reply = error(&seen, 400, -32020, &wrong, &Value::Null);
        lock(&inner.wrong).push(wrong);
        reply
    } else if let Some(rule) = rule {
        rule(&seen)
    } else {
        usual(&seen, era, &tools)
    };
    for step in reply {
        let sent = match step {
            Step::Send(bytes) => stream.write_all(&bytes),
            Step::Wait(time) => {
                std::thread::sleep(time);
                Ok(())
            }
            Step::Until(flag) => {
                let deadline = Instant::now() + PATIENCE;
                while !flag.is_set() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Ok(())
            }
            Step::Forever(bytes) => {
                while stream.write_all(&bytes).is_ok() {
                    std::thread::sleep(Duration::from_millis(20));
                }
                return;
            }
        };
        if sent.is_err() {
            return;
        }
    }
    let _ = stream.shutdown(Shutdown::Write);
    // Read on to the end, or Windows may throw away what was just sent.
    let _ = std::io::copy(&mut stream, &mut std::io::sink());
}

/// What FS answers when the test says nothing else.
pub fn usual(seen: &Seen, era: Era, tools: &Value) -> Reply {
    if seen.verb != "POST" || era == Era::TwoAddresses {
        return text_page(405, "");
    }
    let refused = |supported: &str| {
        let data = json!({ "supported": [supported], "requested": "2026-07-28" });
        error(seen, 400, -32022, "Unsupported protocol version", &data)
    };
    match (seen.method(), era) {
        ("server/discover", Era::New) => answer(
            seen,
            json!({
                "supportedVersions": ["2026-07-28"], "capabilities": { "tools": {} },
                "ttlMs": 0, "cacheScope": "private",
            }),
        ),
        ("server/discover", Era::ListsOld) => refused("2025-11-25"),
        ("server/discover", Era::Lists(version)) => refused(version),
        ("server/discover", Era::NoneShared) => refused("2099-01-01"),
        ("server/discover", Era::OldEmpty) => text_page(400, ""),
        ("server/discover", _) => {
            let message = "Bad Request: Server not initialized";
            error(seen, 400, -32000, message, &Value::Null)
        }
        ("initialize", _) => {
            let version = match era {
                Era::Old(version) | Era::Lists(version) => version,
                _ => "2025-11-25",
            };
            let result = json!({
                "protocolVersion": version, "capabilities": { "tools": {} },
                "serverInfo": { "name": "fs", "version": "1" },
            });
            let session = [("mcp-session-id", "session-1")];
            let headers = if era == Era::OldSession {
                &session[..]
            } else {
                &[]
            };
            page(200, headers, JSON, &good(seen, result).to_string())
        }
        (_, Era::OldSession) if seen.header("mcp-session-id") != Some("session-1") => {
            error(seen, 400, -32000, "no session", &Value::Null)
        }
        ("tools/list", _) => answer(seen, tool_list(tools)),
        ("tools/call", _) => {
            let text = format!("issue {}", seen.input()["number"]);
            text_answer(seen, &text)
        }
        _ => page(202, &[], "text/plain", ""),
    }
}
