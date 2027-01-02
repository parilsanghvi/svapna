//! Where a request can go, and what it may carry (T-C1-05, 06, 07, 23, and 27's headers).

use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use svapna_protocol::Secret;
use svapna_provider::gemini::ENDPOINT;
use svapna_provider::gemini::errors::{Classified, classify_http};
use svapna_provider::gemini::request::{DECISIONS_PATH, count_tokens_path, stream_path};
use svapna_provider::transport::CONNECT_TIMEOUT;
use svapna_provider::{
    AuthCause, CallRequest, Endpoint, Event, FakeExchange, FakeTransport, HttpRequest,
    Provider as _, ProviderError, ReqwestTransport, RetryPolicy, Transport as _, TransportError,
};

use crate::a2::{self, Dh, light_request};
use crate::p13::{H, canary_key, last, looked, percent_all, respond, simple, steps};

fn plain(path: &str) -> HttpRequest {
    HttpRequest {
        method: "POST".to_owned(),
        path: path.to_owned(),
        api_key: Secret::new(canary_key()),
        headers: Vec::new(),
        body: b"{}".to_vec(),
    }
}

#[tokio::test(start_paused = true)]
async fn t05_a_redirect_is_the_end_of_the_request() {
    for to in [
        "https://other.test/x",
        "http://generativelanguage.googleapis.com/v1/models/gemini-helium",
        "https://api.anthropic.com/v1/messages",
        "https://generativelanguage.googleapis.com/v1/other",
    ] {
        for status in [301, 302, 307, 308] {
            let moved = || steps(status, &[("location", to)], vec![]);
            let refused = ProviderError::InvalidRequest {
                message: format!("unexpected HTTP status {status}"),
            };

            let h = H::new(vec![moved(), respond("synthetic-text-answer")]);
            let (events, usage) = h.run_simple().await;
            assert_eq!(last(&events), &Event::Error(refused.clone()), "{to}");
            assert_eq!(h.requests().len(), 1, "{status} {to}");
            let shown = format!("{events:?} {usage:?}");
            assert!(!shown.contains("other.test") && !shown.contains("anthropic"));

            let h = H::new(vec![moved(), respond("synthetic-count-tokens-ok")]);
            let counted = h.provider.count(simple(), &looked()).await;
            assert_eq!(counted, Ok(h.provider.estimate(&simple())), "{to}");
            assert_eq!(h.requests().len(), 1, "{status} {to}: a count");

            let h = Dh::new(vec![moved(), a2::respond("decide-recorded-a0")]);
            let (decided, _, _) = h.decide(light_request(RetryPolicy::Judge, 5)).await;
            assert_eq!(decided, Err(refused), "{to}");
            assert_eq!(h.requests().len(), 1, "{status} {to}: a decision");
        }
    }
}

const STRANGE: [&str; 17] = [
    "//other.test/x",
    "https://other.test/x",
    "/\\other.test/x",
    "\\\\other.test/x",
    "@other.test/x",
    ":pw@other.test/x",
    ".other.test/x",
    ":8443/x",
    "/../x",
    "/v1/../../x",
    "/v1/./x",
    "/x\r\nx-evil: 1",
    "/x\ny",
    "/x\ty",
    "/x#part",
    "x",
    "",
];

#[test]
fn t06_a_path_cannot_change_the_address() {
    for path in STRANGE {
        assert_eq!(ENDPOINT.url(path), Err(TransportError::Build), "{path:?}");
    }
    let model = "gemini-helium";
    for path in [
        stream_path(model),
        count_tokens_path(model),
        DECISIONS_PATH.to_owned(),
        "/v1/messages".to_owned(),
    ] {
        let url = ENDPOINT.url(&path).expect("a plain path");
        assert_eq!(url.as_str(), format!("{}{path}", ENDPOINT.origin));
    }
}

#[test]
fn t06_an_origin_is_https_and_nothing_more() {
    for origin in [
        "http://generativelanguage.googleapis.com",
        "http://127.0.0.1:4000",
        "ftp://a.test",
        "https://a.test/",
        "https://a.test/v1",
        "https://me:pw@a.test",
        "https://a.test?x=1",
        "a.test",
        "",
    ] {
        let endpoint = Endpoint { origin, ..ENDPOINT };
        assert_eq!(endpoint.url("/x"), Err(TransportError::Build), "{origin:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t06_a_strange_model_name_sends_nothing() {
    for path in STRANGE.into_iter().filter(|path| *path != "x") {
        let h = H::new(vec![respond("synthetic-text-answer")]);
        let request = CallRequest {
            model: path.to_owned(),
            ..simple()
        };
        let (events, usage) = h.run(request.clone()).await;
        assert!(
            matches!(
                last(&events),
                Event::Error(ProviderError::InvalidRequest { .. })
            ),
            "{path:?}: {events:?}"
        );
        assert_eq!(usage.attempts, 0, "{path:?}");
        assert!(
            h.provider.count(request, &looked()).await.is_err(),
            "{path:?}"
        );
        assert!(h.requests().is_empty(), "{path:?}");
    }
}

/// A listener on 127.0.0.1 that hangs up on everyone, its address and how many came.
fn hangs_up() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    let came = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&came);
    std::thread::spawn(move || {
        for visitor in listener.incoming() {
            count.fetch_add(1, Ordering::SeqCst);
            drop(visitor);
        }
    });
    (at.to_string(), came)
}

fn to(origin: String) -> ReqwestTransport {
    ReqwestTransport::new(Endpoint {
        origin: Box::leak(origin.into_boxed_str()),
        ..ENDPOINT
    })
}

#[tokio::test]
async fn t06_no_http_origin_is_ever_called() {
    let (address, came) = hangs_up();
    let sent = to(format!("http://{address}")).send(plain("/v1/x")).await;
    assert_eq!(sent.err(), Some(TransportError::Build));
    let transport = to(format!("https://{address}"));
    for path in ["//other.test/x", "@other.test/x", "/../x"] {
        let sent = transport.send(plain(path)).await;
        assert_eq!(sent.err(), Some(TransportError::Build), "{path}");
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(came.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn t07_the_transport_tries_once() {
    let (address, came) = hangs_up();
    let sent = to(format!("https://{address}")).send(plain("/v1/x")).await;
    let error = sent.expect_err("nobody answers");
    assert_ne!(error, TransportError::Build);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(came.load(Ordering::SeqCst), 1, "one connection, no repeat");

    let free = TcpListener::bind("127.0.0.1:0").expect("a port");
    let nobody = free.local_addr().expect("its address");
    drop(free);
    let sent = to(format!("https://{nobody}")).send(plain("/v1/x")).await;
    assert_eq!(sent.err(), Some(TransportError::Connect));
    assert_eq!(CONNECT_TIMEOUT, Duration::from_secs(30));
}

#[tokio::test(start_paused = true)]
async fn t07_one_failure_is_one_request() {
    for failure in [
        FakeExchange::ConnectError,
        respond("synthetic-503"),
        respond("synthetic-stream-cut"),
    ] {
        let h = H::new(vec![failure, respond("synthetic-text-answer")]);
        let request = CallRequest {
            retry: RetryPolicy::None,
            ..simple()
        };
        let (events, usage) = h.run(request).await;
        assert_eq!(last(&events), &Event::Error(ProviderError::Transient));
        assert_eq!((h.requests().len(), usage.attempts), (1, 1));
    }
}

#[tokio::test(start_paused = true)]
async fn t23_no_request_to_gemini_gained_a_header() {
    let h = H::new(vec![
        respond("synthetic-text-answer"),
        respond("synthetic-count-tokens-ok"),
    ]);
    h.run_simple().await;
    h.provider
        .count(simple(), &looked())
        .await
        .expect("a count");
    let d = Dh::new(vec![a2::respond("decide-recorded-a0")]);
    let (decided, _, _) = d.decide(light_request(RetryPolicy::Judge, 5)).await;
    assert!(decided.is_ok());
    let all = [h.requests(), d.requests()].concat();
    assert_eq!(all.len(), 3);
    for request in all {
        assert!(request.headers.is_empty(), "{request:?}");
        assert_eq!(request.method, "POST");
    }
    assert_eq!(ENDPOINT.headers, []);
    assert_eq!(ENDPOINT.key_header, "x-goog-api-key");
}

fn with(name: &str, value: &str) -> HttpRequest {
    HttpRequest {
        headers: vec![
            ("x-fine".to_owned(), "1".to_owned()),
            (name.to_owned(), value.to_owned()),
        ],
        ..plain("/v1/messages")
    }
}

#[tokio::test(start_paused = true)]
async fn t27_an_added_header_never_carries_a_secret() {
    for (name, value) in [
        ("x-api-key", "x"),
        ("X-Api-Key", "x"),
        ("x-goog-api-key", "x"),
        ("authorization", "Bearer x"),
        ("Authorization", ""),
        ("proxy-authorization", "x"),
        ("cookie", "a=b"),
        ("host", "other.test"),
    ] {
        let net = FakeTransport::with_script([respond("synthetic-text-answer")]);
        let sent = net.send(with(name, value)).await;
        assert_eq!(sent.err(), Some(TransportError::Build), "{name}");
        assert!(net.requests().is_empty(), "{name}");
    }
    let key = canary_key();
    for value in [key.clone(), format!("tag-{key}-1"), percent_all(&key)] {
        let request = HttpRequest {
            api_key: Secret::new(key.clone()),
            ..with("anthropic-beta", &value)
        };
        assert_eq!(request.check(), Err(TransportError::Build), "{value}");
    }
    let net = FakeTransport::with_script([respond("synthetic-text-answer")]);
    let sent = net.send(with("anthropic-beta", "notes-2026-01-01")).await;
    assert_eq!(sent.map(|answer| answer.status), Ok(200));
    let got = net.requests().remove(0).headers;
    assert_eq!(
        got[1],
        ("anthropic-beta".to_owned(), "notes-2026-01-01".to_owned())
    );
}

/// P1.3 V16: a 3xx is no answer, whatever its body says.
#[test]
fn t05_a_redirects_class() {
    let classified = classify_http(302, Some("5"), b"{}", "k");
    assert!(
        matches!(
            classified,
            Classified::Final(ProviderError::InvalidRequest { .. })
        ),
        "{classified:?}"
    );
    let rejected = ProviderError::AuthFailed {
        cause: AuthCause::KeyRejected,
    };
    assert_eq!(
        classify_http(401, None, b"", "k"),
        Classified::Final(rejected)
    );
}
