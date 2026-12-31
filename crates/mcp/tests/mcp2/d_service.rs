//! How svapna talks to a service, and where its key goes: T-MCP2-16 to 22 and 46.

use std::io::Read as _;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use serde_json::{Value, json};
use svapna_mcp::{CallFailure, Fault};
use svapna_protocol::ToolServerFaultKind as Kind;
use svapna_provider::KeyStoreError;

use crate::fs::{
    Era, Flag, Fs, Reply, Seen, Step, answer, error, event, good, moved, page, stream, text_answer,
    text_page, tool_list,
};
use crate::h::*;
use crate::h1::{KEY, pa, program, service, service_with, value};
use crate::ks::Op;

/// The requests that hold the key anywhere but in this header.
fn elsewhere(seen: &[Seen], header: &str) -> Vec<String> {
    let start = format!("{}:", header.to_lowercase());
    seen.iter()
        .filter(|s| {
            let others = s.head.lines().filter(|line| {
                let line = line.to_lowercase();
                !line.starts_with(&start)
            });
            others
                .chain([s.body.to_string().as_str()])
                .any(|part| part.contains(KEY))
        })
        .map(|s| format!("{} {}", s.verb, s.method()))
        .collect()
}

/// T-MCP2-16, 46: every request is a right one with the key in the user's header alone, and a call is one request, answered plainly or as a stream.
#[tokio::test]
async fn t16_one_call() {
    let bearer = format!("Bearer {KEY}");
    for (header, want) in [("X-Api-Key", KEY), ("Authorization", bearer.as_str())] {
        let w = World::new("t16");
        let fs = Fs::new();
        let server = service_with("GitHub", &fs.url(), header, Some(value(KEY)));
        let id = w.add(&server);
        let chat = w.chat("ch1", &json!({}));
        let plain = w.call(&chat, &id, json!({ "number": 1 })).await;
        assert_eq!(text(plain), "issue 1");
        assert_eq!(fs.sent(), 1);
        fs.on("tools/call", |seen| {
            let progress = |n: u32| {
                event(&json!({
                    "jsonrpc": "2.0", "method": "notifications/progress",
                    "params": { "progressToken": "p", "progress": n, "message": "half-way" },
                }))
            };
            let result = json!({ "content": [{ "type": "text", "text": "streamed" }] });
            vec![
                stream(),
                progress(1),
                progress(2),
                event(&good(seen, result)),
            ]
        });
        let streamed = w.call(&chat, &id, json!({ "number": 2 })).await;
        assert_eq!(text(streamed), "streamed");
        assert_eq!(fs.sent(), 2);
        fs.assert_well_asked();
        let seen = fs.seen();
        for request in &seen {
            let method = request.method();
            assert_eq!(request.header(header), Some(want), "{method}");
        }
        assert_eq!(elsewhere(&seen, header), Vec::<String>::new());
        w.swept(KEY, &[]);
    }
}

/// T-MCP2-46: without a key there is no such header, and without a readable one no request.
#[tokio::test]
async fn t46_no_key_or_no_readable_one() {
    let w = World::new("t46");
    let (open, shut) = (Fs::new(), Fs::new());
    let chat = w.chat("ch1", &json!({}));
    let id = w.add(&service("Open", &open.url(), None));
    let _ = text(w.call(&chat, &id, json!({})).await);
    let headers = open
        .seen()
        .iter()
        .any(|s| s.header("authorization").is_some());
    assert!(!headers, "a header without a key");

    let id = w.add(&service("Shut", &shut.url(), Some(KEY)));
    w.ks.fail_from(Op::Read, 1, KeyStoreError::Unavailable);
    let locked = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(locked, (Kind::KeyUnavailable, false));
    w.ks.heal();
    for name in w.ks.names() {
        w.ks.tamper(&name, None);
    }
    let gone = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(gone, (Kind::EnterKeyAgain, false));
    shut.assert_untouched("a key that can't be read");
}

/// T-MCP2-17: services of every age that share a version with svapna work, and a call goes out once.
#[tokio::test]
async fn t17_older_services() {
    let w = World::new("t17");
    let eras = [
        Era::New,
        Era::ListsOld,
        Era::OldEmpty,
        Era::OldError,
        Era::OldSession,
    ];
    for era in eras {
        let fs = Fs::of(era);
        let id = w.add(&service(&format!("{era:?}"), &fs.url(), Some(KEY)));
        let chat = w.chat(&format!("{era:?}"), &json!({}));
        let answer = w.call(&chat, &id, json!({ "number": 3 })).await;
        assert_eq!(text(answer), "issue 3", "{era:?}");
        assert_eq!(fs.sent(), 1, "{era:?}");
        fs.assert_well_asked();
    }
}

/// Answers a GET as the servers of 2024 do: with the address for calls.
fn offer_endpoint(fs: &Fs, address: &str) {
    let endpoint = format!("event: endpoint\ndata: {address}\n\n");
    fs.on("", move |_| {
        let wait = Step::Wait(Duration::from_secs(1));
        vec![stream(), Step::Send(endpoint.clone().into_bytes()), wait]
    });
}

/// T-MCP2-17: a service without a common version is too old, with both sides' versions when they are known.
#[tokio::test]
async fn t17_too_old_a_service() {
    let w = World::new("t17b");
    let chat = w.chat("ch1", &json!({}));
    for era in [Era::NoneShared, Era::TwoAddresses] {
        let fs = Fs::of(era);
        if era == Era::TwoAddresses {
            offer_endpoint(&fs, "/messages");
        }
        let id = w.add(&service(&format!("{era:?}"), &fs.url(), Some(KEY)));
        let e = w.call(&chat, &id, json!({})).await.expect_err("too old");
        let sentence = e.fault.sentence("GitHub");
        assert_eq!(e.fault.kind(), Kind::TooOld, "{era:?}: {sentence}");
        assert!(!e.may_have_run);
        let theirs = sentence.contains("2099-01-01");
        assert_eq!(theirs, era == Era::NoneShared, "{sentence}");
        assert!(sentence.contains("2026-07-28"), "{sentence}");
        assert_eq!(fs.sent(), 0);
    }
}

/// T-MCP2-17: the same for programs; one that stays silent waits for the library's 10 seconds.
#[tokio::test]
async fn t17_older_programs() {
    let w = World::new("t17c");
    let exe = fp_exe().display().to_string();
    for era in ["old", "listsOld", "oldSilent"] {
        let id = w.add(&program(era, &exe, vec![], &[]));
        let chat = w.chat(era, &json!({ "era": era }));
        let answer = w.call(&chat, &id, json!({ "number": 3 })).await;
        assert_eq!(text(answer), "issue 3", "{era}");
        assert_eq!(chat.sent(), 1, "{era}");
    }
    let id = w.add(&program("noneShared", &exe, vec![], &[]));
    let chat = w.chat("noneShared", &json!({ "era": "noneShared" }));
    let e = w.call(&chat, &id, json!({})).await.expect_err("too old");
    let sentence = e.fault.sentence("Tickets");
    assert_eq!(e.fault.kind(), Kind::TooOld);
    assert!(sentence.contains("2099-01-01") && sentence.contains("2026-07-28"));
}

const MOVES: [u16; 4] = [301, 302, 307, 308];

/// T-MCP2-18 a, b, d, g: a redirect elsewhere is followed by nothing, and names the address in the server's words.
#[tokio::test]
async fn t18_moved_elsewhere() {
    let w = World::new("t18");
    let chat = w.chat("ch1", &json!({}));
    let other = Fs::new();
    let port = other.address.port();
    let rows = [
        ("another name", format!("http://localhost:{port}/mcp")),
        ("another port", other.url()),
        (
            "a name that starts alike",
            format!("http://127.0.0.1.example.test:{port}/mcp"),
        ),
        ("the key in it", format!("{}?token={KEY}&a=1", other.url())),
    ];
    for (n, (row, to)) in rows.into_iter().enumerate() {
        for status in MOVES {
            let fs = Fs::new();
            let target = to.clone();
            fs.on("*", move |_| moved(status, &target));
            let name = format!("Row {n} {status}");
            let id = w.add(&service_with(
                &name,
                &fs.url(),
                "X-Api-Key",
                Some(value(KEY)),
            ));
            let e = w.call(&chat, &id, json!({})).await.expect_err(row);
            let want = to.split('?').next().expect("an address").to_owned();
            assert_eq!(
                e.fault.server_text(),
                Some(want.as_str()),
                "{row} {status}: {e:?}"
            );
            assert_eq!(
                e,
                CallFailure::unsent(Fault::MovedTo {
                    address: want.clone()
                })
            );
            assert!(!e.fault.sentence("GitHub").contains(&want), "{row}");
            assert_eq!(fs.seen().len(), 1, "{row} {status}");
        }
    }
    other.assert_untouched("a redirect");
    w.swept(KEY, &[]);
}

/// T-MCP2-18 e: a redirect to another path of the same address is followed with method, body and key, and the new path is kept.
#[tokio::test]
async fn t18_moved_within_the_address() {
    for status in MOVES {
        let w = World::new("t18b");
        let chat = w.chat("ch1", &json!({}));
        let fs = Fs::new();
        let start = |seen: &Seen| -> Reply {
            answer(
                seen,
                json!({
                    "supportedVersions": ["2026-07-28"], "capabilities": { "tools": {} },
                    "ttlMs": 0, "cacheScope": "private",
                }),
            )
        };
        fs.on("server/discover", move |seen| {
            if seen.path == "/mcp" {
                moved(status, "/v2/mcp")
            } else {
                start(seen)
            }
        });
        let id = w.add(&service_with(
            "GitHub",
            &fs.url(),
            "X-Api-Key",
            Some(value(KEY)),
        ));
        let _ = text(w.call(&chat, &id, json!({})).await);
        let seen = fs.seen();
        let (first, rest) = seen.split_first().expect("a request");
        assert_eq!(first.path, "/mcp");
        assert_eq!(rest[0].body, first.body, "{status}: the same body");
        for request in rest {
            assert_eq!(
                (request.verb.as_str(), request.path.as_str()),
                ("POST", "/v2/mcp")
            );
            assert_eq!(request.header("x-api-key"), Some(KEY));
        }
        assert_eq!(fs.sent(), 1);
        fs.assert_well_asked();
    }
}

/// T-MCP2-18: a redirected call isn't sent again, a circle ends after three, and a 303 is an error.
#[tokio::test]
async fn t18_not_followed() {
    let w = World::new("t18c");
    let chat = w.chat("ch1", &json!({}));
    let other = Fs::new();
    for (n, to) in ["/v2/mcp".to_owned(), other.url()].into_iter().enumerate() {
        for status in MOVES {
            let fs = Fs::new();
            let target = to.clone();
            fs.on("tools/call", move |_| moved(status, &target));
            let id = w.add(&service(
                &format!("Call {n} {status}"),
                &fs.url(),
                Some(KEY),
            ));
            let called = failed(w.call(&chat, &id, json!({})).await);
            assert_eq!(called, (Kind::MovedTo, true), "{to} {status}");
            assert_eq!(fs.sent(), 1, "{to} {status}");
        }
    }
    let circle = Fs::new();
    circle.on("*", |_| moved(307, "/mcp"));
    let id = w.add(&service("Circle", &circle.url(), Some(KEY)));
    let called = w.call(&chat, &id, json!({})).await;
    assert!(called.is_err(), "a circle");
    let asked = circle.seen().len();
    assert!(asked <= 4, "one request and three redirects: {asked}");

    for (name, method) in [
        ("At the start", "server/discover"),
        ("At a call", "tools/call"),
    ] {
        let fs = Fs::new();
        fs.on(method, |_| moved(303, "/v2/mcp"));
        let id = w.add(&service(name, &fs.url(), Some(KEY)));
        assert!(w.call(&chat, &id, json!({})).await.is_err(), "{name}");
        let paths: Vec<String> = fs.seen().into_iter().map(|s| s.path).collect();
        assert!(!paths.contains(&"/v2/mcp".to_owned()), "{name}: {paths:?}");
        assert_eq!(fs.sent(), usize::from(method == "tools/call"));
    }
    other.assert_untouched("a redirected call");
}

/// T-MCP2-18: a redirect that answers one request doesn't count for another that runs at the same time.
#[tokio::test]
async fn t18_a_redirect_counts_for_its_own_request() {
    let w = World::new("t18d");
    let chat = w.chat("ch1", &json!({}));
    let (fs, other) = (Fs::new(), Fs::new());
    let id = w.add(&service("GitHub", &fs.url(), Some(KEY)));
    let _ = w.names(&chat, &id).await.expect("a list");
    let (both, moved_on) = (Flag::default(), Flag::default());
    let target = other.url();
    let flags = (both.clone(), moved_on.clone());
    fs.on("tools/call", move |seen| {
        let (both, moved_on) = flags.clone();
        let mut reply = vec![Step::Until(if seen.input()["number"] == 1 {
            both
        } else {
            moved_on
        })];
        reply.extend(if seen.input()["number"] == 1 {
            moved(307, &target)
        } else {
            text_answer(seen, "mine")
        });
        reply
    });
    let releasing = async {
        until("both calls reached FS", LONG, || fs.sent() == 2).await;
        both.set();
        tokio::time::sleep(Duration::from_millis(5)).await;
        moved_on.set();
    };
    let (one, two, ()) = tokio::join!(
        w.call(&chat, &id, json!({ "number": 1 })),
        w.call(&chat, &id, json!({ "number": 2 })),
        releasing
    );
    assert_eq!(text(two), "mine");
    assert_eq!(failed(one), (Kind::MovedTo, true));
    other.assert_untouched("two calls at once");
}

/// T-MCP2-18: the same for the stream that an old service with a session offers beside its answers.
#[tokio::test]
async fn t18_a_redirected_stream() {
    let w = World::new("t18e");
    let chat = w.chat("ch1", &json!({}));
    let (fs, other) = (Fs::of(Era::OldSession), Fs::new());
    let asked = Flag::default();
    let (target, stream_asked) = (other.url(), asked.clone());
    fs.on("", move |seen| {
        if seen.verb != "GET" {
            return page(202, &[], "text/plain", "");
        }
        stream_asked.set();
        moved(307, &target)
    });
    fs.on("tools/list", move |seen| {
        let tools = json!([tool("read_issue")]);
        let mut reply = vec![
            Step::Until(asked.clone()),
            Step::Wait(Duration::from_millis(500)),
        ];
        reply.extend(answer(seen, tool_list(&tools)));
        reply
    });
    let id = w.add(&service("GitHub", &fs.url(), Some(KEY)));
    assert_eq!(w.names(&chat, &id).await, Ok(vec!["read_issue".to_owned()]));
    other.assert_untouched("a redirected stream");
}

/// T-MCP2-19: no address in an answer is contacted.
#[tokio::test]
async fn t19_other_addresses_in_answers() {
    let w = World::new("t19");
    let chat = w.chat("ch1", &json!({}));
    let other = Fs::new();

    let login = Fs::new();
    let challenge = format!(
        "Bearer resource_metadata=\"{}\"",
        other.url_of("/.well-known/x")
    );
    login.on("*", move |_| {
        page(401, &[("www-authenticate", &challenge)], "text/plain", "")
    });
    let id = w.add(&service("Login", &login.url(), Some(KEY)));
    let e = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(e, (Kind::NeedsBrowserLogin, false));

    let two = Fs::of(Era::TwoAddresses);
    offer_endpoint(&two, &other.url_of("/messages"));
    let id = w.add(&service("Two", &two.url(), Some(KEY)));
    assert!(w.call(&chat, &id, json!({})).await.is_err());

    let fs = Fs::new();
    let mut linked = tool("read_issue");
    linked["icons"] = json!([{ "src": other.url_of("/icon.png"), "mimeType": "image/png" }]);
    linked["inputSchema"]["properties"]["who"] = json!({ "$ref": other.url_of("/schema.json") });
    fs.tools(json!([linked]));
    let document = other.url_of("/document.txt");
    let link = json!({ "type": "resource_link", "uri": document, "name": "a document" });
    fs.on("tools/call", move |seen| {
        answer(seen, json!({ "content": [link] }))
    });
    let id = w.add(&service("Links", &fs.url(), Some(KEY)));
    assert_eq!(text(w.call(&chat, &id, json!({})).await), document);
    // Time for a request that would go out by itself.
    tokio::time::sleep(Duration::from_millis(500)).await;
    other.assert_untouched("an address in an answer");
}

/// Gives every caller the same thing as its certificate.
#[derive(Debug)]
struct Same(Arc<CertifiedKey>);

impl ResolvesServerCert for Same {
    fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(Arc::clone(&self.0))
    }
}

/// A TLS server whose certificate is none, and what it could read of the first request.
fn unproved() -> (u16, std::thread::JoinHandle<Vec<u8>>) {
    // The fixed start of an Ed25519 key in PKCS #8, then 32 made-up bytes.
    let mut key = vec![
        0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04,
        0x20,
    ];
    key.extend([7; 32]);
    let provider = default_provider();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key));
    let key = provider.key_provider.load_private_key(key).expect("a key");
    let shown = vec![CertificateDer::from(b"no certificate".to_vec())];
    let same = Same(Arc::new(CertifiedKey::new(shown, key)));
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(same));
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let port = listener.local_addr().expect("an address").port();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("a connection");
        let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
        let tls = ServerConnection::new(config).expect("a TLS server");
        let mut stream = StreamOwned::new(tls, stream);
        let mut got = vec![0; 4096];
        let read = stream.read(&mut got).unwrap_or(0);
        got.truncate(read);
        got
    });
    (port, server)
}

/// T-MCP2-22: when the certificate proves nothing, no byte of a request is sent.
#[tokio::test]
async fn t22_an_address_that_is_not_proved() {
    let w = World::new("t22");
    let chat = w.chat("ch1", &json!({}));
    let (port, server) = unproved();
    let address = format!("https://127.0.0.1:{port}/mcp");
    let id = w.add(&service("GitHub", &address, Some(KEY)));
    let called = w.call(&chat, &id, json!({})).await;
    assert_eq!(called, Err(CallFailure::unsent(Fault::NotProved)));
    let got = server.join().expect("the server");
    assert!(got.is_empty(), "{} bytes reached it", got.len());
    assert_eq!(w.failure(&id), Some(Kind::NotProved));
    let refreshed = w.con.refresh(&pa(), &id).await;
    assert!(refreshed.is_err(), "there is no way around it");
}

const LOGIN: &str = "Bearer resource_metadata=\"https://login.example.test/x\"";

/// T-MCP2-20: a refused key and a wanted login, when the list is read and at a call; no text repeats the key.
#[tokio::test]
async fn t20_a_wrong_key_or_a_login() {
    let w = World::new("t20");
    let chat = w.chat("ch1", &json!({}));
    let rows: [(&str, u16, Option<&'static str>, Kind); 4] = [
        ("401", 401, Some("Bearer"), Kind::WrongKey),
        ("401 alone", 401, None, Kind::WrongKey),
        ("403", 403, None, Kind::WrongKey),
        ("login", 401, Some(LOGIN), Kind::NeedsBrowserLogin),
    ];
    for (row, status, challenge, want) in rows {
        for method in ["*", "tools/call"] {
            let fs = Fs::new();
            fs.on(method, move |_| {
                let body = format!("The key {KEY} is not good");
                let header = challenge.map(|text| ("www-authenticate", text));
                page(status, header.as_slice(), "text/plain", &body)
            });
            let id = w.add(&service(&format!("{row} {method}"), &fs.url(), Some(KEY)));
            let e = w.call(&chat, &id, json!({})).await.expect_err(row);
            assert_eq!(
                (e.fault.kind(), e.may_have_run),
                (want, false),
                "{row} {method}"
            );
            assert!(e.fault.sentence("GitHub").contains("GitHub"), "{row}");
            let at_the_list = (method == "*").then_some(want);
            assert_eq!(w.failure(&id), at_the_list, "{row} {method}");
            assert_eq!(w.view(&id).server_id, id, "it stays in the list");
            let state = format!("{:?}", w.state(&id));
            w.swept(KEY, &[&words(&e.fault), &state]);
        }
    }
}

type Row = (&'static str, Kind, fn(&Seen) -> Reply);

/// T-MCP2-21: every way a service can be down when its list is read has its own kind, and is one message with the server's name.
#[tokio::test]
async fn t21_a_service_that_is_down() {
    let w = World::new("t21");
    let chat = w.chat("ch1", &json!({}));
    let rows: [Row; 7] = [
        ("500", Kind::ServerError, |_| text_page(500, "oops")),
        ("503", Kind::ServerError, |_| text_page(503, "oops")),
        ("429", Kind::Busy, |_| {
            page(429, &[("retry-after", "1")], "text/plain", "")
        }),
        ("a web page", Kind::NotAToolServer, |_| {
            page(200, &[], "text/html", "<html>Welcome</html>")
        }),
        ("a missing page", Kind::NotAToolServer, |_| {
            page(404, &[], "text/html", "<html>Not found</html>")
        }),
        ("hangs up", Kind::ConnectionBroke, |_| Vec::new()),
        ("an error", Kind::ServerSaid, |seen| {
            error(seen, 200, -32603, "the database is gone", &Value::Null)
        }),
    ];
    for (row, want, reply) in rows {
        let fs = Fs::new();
        fs.on("*", reply);
        let id = w.add(&service(row, &fs.url(), Some(KEY)));
        let e = w.call(&chat, &id, json!({})).await.expect_err(row);
        let sentence = e.fault.sentence("GitHub");
        assert_eq!(
            (e.fault.kind(), e.may_have_run),
            (want, false),
            "{row}: {sentence}"
        );
        assert!(sentence.contains("GitHub"), "{row}: {sentence}");
        assert_eq!(
            sentence.contains("1 second"),
            want == Kind::Busy,
            "{sentence}"
        );
        assert_eq!(fs.sent(), 0, "{row}");
        assert_eq!(w.failure(&id), Some(want), "{row}");
    }
    let gone = Fs::new();
    gone.close();
    let id = w.add(&service("Gone", &gone.url(), Some(KEY)));
    let e = failed(w.call(&chat, &id, json!({})).await);
    assert_eq!(e, (Kind::NotReached, false));
}
