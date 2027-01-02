//! The port on this PC that takes the browser's answer (V2.6 MCP6 S7, S8).

use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use url::form_urlencoded;

use crate::server::sha256_hex;

/// The most connections at once.
const MAX_OPEN: usize = 8;
/// The largest request: a browser sends the cookies of everything on `localhost` along.
const MAX_REQUEST_BYTES: usize = 64 * 1024;
/// How long svapna waits after a connection that couldn't be taken.
const PAUSE: Duration = Duration::from_millis(50);

const PAGE: &str = "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>svapna</title>\n<style>:root{color-scheme:light dark}body{margin:0;min-height:100vh;display:grid;place-items:center;font:16px/1.5 \"Segoe UI\",system-ui,sans-serif}main{max-width:28rem;padding:2rem}h1{font-size:1.25rem;margin:0 0 .5rem}p{margin:0}</style></head>\n<body><main><h1>svapna</h1><p>You can close this tab and go back to svapna.</p></main></body></html>\n";
const PAGE_HEADERS: &str = "Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n";

/// What the browser brought back; the issuer as the answer names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub issuer: Option<String>,
    pub what: What,
}

/// The answer itself.
#[derive(Clone, PartialEq, Eq)]
pub enum What {
    Code(String),
    Error {
        error: String,
        text: Option<String>,
    },
    /// Neither of the two.
    Nothing,
}

impl std::fmt::Debug for What {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Code(_) => "Code",
            Self::Error { .. } => "Error",
            Self::Nothing => "Nothing",
        })
    }
}

/// A port taken on both addresses of this PC.
#[derive(Debug)]
pub struct Port {
    v4: TcpListener,
    /// `None` on a PC without IPv6.
    v6: Option<TcpListener>,
    number: u16,
}

async fn both(number: u16) -> io::Result<Port> {
    let v4 = TcpListener::bind(("127.0.0.1", number)).await?;
    let number = v4.local_addr()?.port();
    let v6 = match TcpListener::bind(("::1", number)).await {
        Ok(v6) => Some(v6),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied
            ) =>
        {
            return Err(e);
        }
        Err(_) => None,
    };
    Ok(Port { v4, v6, number })
}

/// Ends a connection when it is dropped.
struct Open(AbortHandle);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Port {
    /// This one port, if it is free.
    pub async fn this(number: u16) -> Option<Self> {
        both(number).await.ok()
    }

    /// The first free one of `ports`; 0 stands for any.
    pub async fn any(ports: &[u16]) -> Option<Self> {
        for number in ports {
            if let Ok(port) = both(*number).await {
                return Some(port);
            }
        }
        None
    }

    pub const fn number(&self) -> u16 {
        self.number
    }

    /// Where the browser brings its answer.
    pub fn callback(&self) -> String {
        format!("http://localhost:{}/callback", self.number)
    }

    async fn next(&self) -> io::Result<TcpStream> {
        let stream = match &self.v6 {
            None => self.v4.accept().await,
            Some(v6) => tokio::select! {
                taken = self.v4.accept() => taken,
                taken = v6.accept() => taken,
            },
        };
        stream.map(|(stream, _)| stream)
    }

    /// Waits for the answer that carries `state`; each connection has the time `each`.
    pub async fn answer(&self, state: &str, each: Duration) -> Answer {
        let (give, mut given) = mpsc::channel(1);
        let mut open: VecDeque<Open> = VecDeque::new();
        loop {
            let stream = tokio::select! {
                biased;
                answer = given.recv() => match answer {
                    Some(answer) => return answer,
                    None => continue,
                },
                stream = self.next() => stream,
            };
            let Ok(stream) = stream else {
                tokio::time::sleep(PAUSE).await;
                continue;
            };
            open.retain(|one| !one.0.is_finished());
            if open.len() == MAX_OPEN {
                open.pop_front();
            }
            let serving = serve(
                stream,
                self.number,
                sha256_hex(state.as_bytes()),
                give.clone(),
            );
            let serving = tokio::spawn(tokio::time::timeout(each, serving));
            open.push_back(Open(serving.abort_handle()));
        }
    }
}

/// Reads one request and answers it; the answer counts only after the browser has its page.
async fn serve(mut stream: TcpStream, port: u16, state: String, give: mpsc::Sender<Answer>) {
    let Some(head) = head_of(&mut stream).await else {
        return;
    };
    let answer = read(&head, port, &state);
    let page = match &answer {
        Some(_) => format!(
            "HTTP/1.1 200 OK\r\n{PAGE_HEADERS}Content-Length: {}\r\nConnection: close\r\n\r\n{PAGE}",
            PAGE.len()
        ),
        None => {
            "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_owned()
        }
    };
    let _ = stream.write_all(page.as_bytes()).await;
    let _ = stream.shutdown().await;
    if let Some(answer) = answer {
        let _ = give.try_send(answer);
    }
}

/// The request up to its empty line; `None` when it is over the limit or ends early.
async fn head_of(stream: &mut TcpStream) -> Option<String> {
    let mut read = Vec::new();
    let mut piece = [0_u8; 4096];
    loop {
        let count = stream.read(&mut piece).await.ok()?;
        if count == 0 {
            return None;
        }
        let from = read.len().saturating_sub(3);
        read.extend_from_slice(&piece[..count]);
        if let Some(end) = read[from..].windows(4).position(|four| four == b"\r\n\r\n") {
            let end = from + end;
            if end > MAX_REQUEST_BYTES {
                return None;
            }
            read.truncate(end);
            return String::from_utf8(read).ok();
        }
        if read.len() > MAX_REQUEST_BYTES {
            return None;
        }
    }
}

/// The answer in a request, if it is the one svapna waits for; `state` is the hash of what svapna sent, so the comparison tells nothing by its time.
fn read(head: &str, port: u16, state: &str) -> Option<Answer> {
    let mut lines = head.split("\r\n");
    let target = lines
        .next()?
        .strip_prefix("GET ")?
        .strip_suffix(" HTTP/1.1")?;
    let (path, query) = target.split_once('?')?;
    let mut hosts = lines.filter_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("host").then_some(value.trim())
    });
    let is_ours = hosts
        .next()?
        .eq_ignore_ascii_case(&format!("localhost:{port}"));
    if path != "/callback" || !is_ours || hosts.next().is_some() {
        return None;
    }
    let mut fields: [Option<String>; 5] = Default::default();
    for (name, value) in form_urlencoded::parse(query.as_bytes()) {
        let names = ["state", "code", "iss", "error", "error_description"];
        if let Some(at) = names.iter().position(|one| *one == name)
            && fields[at].replace(value.into_owned()).is_some()
        {
            return None;
        }
    }
    let [given, code, issuer, error, text] = fields;
    if sha256_hex(given?.as_bytes()) != state {
        return None;
    }
    let what = match (error, code) {
        (Some(error), _) => What::Error { error, text },
        (None, Some(code)) if !code.is_empty() => What::Code(code),
        _ => What::Nothing,
    };
    Some(Answer { issuer, what })
}
