//! Our paid runs use the sign-in and no key, and the token goes to Anthropic only (T-C6-31, 33).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_provider::claude::ENDPOINT;
use svapna_provider::sign_in::{SIGNED_IN, SignInParts};
use svapna_provider::{
    Endpoint, Event, HttpRequest, KeyEntry, KeyStore as _, KeyStoreError, MemoryKeyStore,
    Provider as _, ProviderError, ProviderId, Providers, TokioClock, TransportError,
};

use crate::cl::{MESSAGES, Reply, counted, plain, says};
use crate::door::{Ant, FREE, Folder, S, ant_exe, ask, at_home};
use crate::p13::{self, H, last, leak, looked, pass, respond, text_of};
use crate::rig::{R, claude_key, entry, simple};

const CHILD: &str = "C6SIGN_CHILD";

/// This test again, alone, with these variables.
fn child(name: &str, vars: &[(&str, String)]) -> Output {
    let exe = std::env::current_exe().expect("this test");
    let mut again = Command::new(exe);
    again.args([name, "--exact", "--nocapture", "--test-threads=1"]);
    again.env(CHILD, "1");
    again.env_remove("SVAPNA_TEST_ANT");
    again.env_remove("SVAPNA_TEST_SIGN_IN");
    again.envs(vars.iter().map(|(name, value)| (*name, value)));
    again.output().expect("a child")
}

fn passed(ran: &Output) {
    let said = String::from_utf8_lossy(&ran.stdout);
    let is_ok = ran.status.success() && said.contains("1 passed");
    assert!(is_ok, "{said}\n{}", String::from_utf8_lossy(&ran.stderr));
}

/// The names in a folder, for a folder nothing may write to.
fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).expect("the folder").flatten();
    let names = entries.map(|entry| entry.file_name().to_string_lossy().into_owned());
    names.collect()
}

/// Every other sign-in and key of this machine stays out: the child has them all in its environment.
#[tokio::test(start_paused = true)]
async fn c6_t31_what_ant_is_started_with() {
    if std::env::var(CHILD).is_err() {
        let users = Folder::new("users-own");
        let ours = Folder::new("ours");
        std::fs::write(users.0.join("plan.json"), "{}").expect("a trap");
        let path = |folder: &Folder| folder.0.display().to_string();
        passed(&child(
            "keyless::c6_t31_what_ant_is_started_with",
            &[
                ("ANTHROPIC_API_KEY", claude_key()),
                ("anthropic_auth_token", claude_key()),
                ("ANTHROPIC_PROFILE", "another".to_owned()),
                ("ANTHROPIC_BASE_URL", "https://other.test".to_owned()),
                ("ANTHROPIC_CONFIG_DIR", path(&users)),
                ("CLAUDE_CONFIG_DIR", path(&users)),
                ("Claude_Code_Token", "x".to_owned()),
                ("SVAPNA_TEST_ANT", ant_exe().display().to_string()),
                ("SVAPNA_TEST_SIGN_IN", path(&ours)),
            ],
        ));
        assert_eq!(names(&users.0), ["plan.json"], "the user's own folder");
        assert!(names(&ours.0).is_empty(), "nothing is written before a run");
        return;
    }
    let ours = PathBuf::from(std::env::var_os("SVAPNA_TEST_SIGN_IN").expect("the folder"));
    let ant = Ant::new(&json!([]), &at_home(), 0);
    let folder = ant.folder.0.clone();
    let s = S::over(ant, [], [says("Here.")], |door| {
        let parts = SignInParts::from_environment(Arc::new(TokioClock::new()));
        let parts = parts.expect("both are set");
        assert_eq!((parts.ant.as_path(), &parts.folder), (ant_exe(), &ours));
        SignInParts {
            folder: folder.clone(),
            transport: Arc::new(door),
            ..parts
        }
    });
    assert_eq!(text_of(&s.ask().await), "Here.");
    let started = s.ant.started();
    let args: Vec<Vec<&str>> = started
        .iter()
        .map(|one| one.args.iter().map(String::as_str).collect())
        .collect();
    let print = [
        "auth",
        "print-credentials",
        "--access-token",
        "--profile",
        "svapna",
    ];
    assert_eq!(
        args,
        [&print[..], &["auth", "status", "--profile", "svapna"]]
    );
    for one in started {
        let want = json!({ "ANTHROPIC_CONFIG_DIR": folder.display().to_string() });
        assert_eq!(one.env, want, "{:?}", one.args);
    }
    s.check();
}

/// Without the first variable there is no sign-in; without the second, the usual folder. Nothing is opened here.
#[test]
fn c6_t31_where_the_sign_in_is_named() {
    let from = || SignInParts::from_environment(Arc::new(TokioClock::new()));
    if std::env::var(CHILD).is_err() {
        let home = Folder::new("home");
        let name = "keyless::c6_t31_where_the_sign_in_is_named";
        let profile = ("USERPROFILE", home.0.display().to_string());
        passed(&child(name, std::slice::from_ref(&profile)));
        let ant = ("SVAPNA_TEST_ANT", "C:/none/ant.exe".to_owned());
        passed(&child(name, &[profile, ant]));
        assert_eq!(names(&home.0), [] as [std::string::String; 0]);
        return;
    }
    if std::env::var_os("SVAPNA_TEST_ANT").is_none() {
        assert!(from().is_none());
        return;
    }
    let home = PathBuf::from(std::env::var_os("USERPROFILE").expect("the made-up home"));
    let parts = from().expect("ant is named");
    assert_eq!(parts.folder, home.join(r".svapna-dev\claude-signin"));
}

/// Apart from the one header, a request is the one a user's key sends.
#[tokio::test(start_paused = true)]
async fn c6_t31_the_same_request_but_for_its_header() {
    let script = || [says("Here."), counted(5)];
    let with_key = R::new(script());
    with_key.run_simple().await;
    with_key.count(simple()).await.expect("a count");
    let s = S::new(script());
    s.ask().await;
    s.client.count(simple(), &looked()).await.expect("a count");
    let seen = |cl: &crate::cl::Cl| -> Vec<_> {
        cl.seen()
            .into_iter()
            .map(|mut seen| {
                seen.headers.retain(|(name, _)| name != "x-api-key");
                (seen.path, seen.headers, seen.body)
            })
            .collect()
    };
    let (theirs, ours) = (seen(&with_key.cl), seen(&s.cl));
    assert_eq!(ours.len(), 2);
    assert_eq!(theirs, ours);
    let sent = s.door.sent();
    assert_eq!((&*sent[0].path, &*sent[1].path), (FREE, MESSAGES));
    for one in &sent {
        assert_eq!(one.key, format!("Bearer {}", s.ant.token(1)));
        let names = ["authorization", "x-api-key"];
        let mut own = one.headers.iter();
        assert!(own.all(|(name, _)| !names.contains(&&*name.to_lowercase())));
    }
    s.check();
}

/// The sign-in counts as Claude's stored key, also when the store is empty; the other keys stay what they are.
#[tokio::test(start_paused = true)]
async fn c6_t31_it_counts_as_the_key() {
    let s = S::new([]);
    let gemini = H::new(Vec::new());
    let empty = MemoryKeyStore::new();
    let client = s.sign_in.client(Arc::new(empty.clone()), entry());
    let providers = Providers::new(gemini.provider.clone()).with_claude_client(client.clone());
    assert_eq!(
        providers.with_keys(),
        [ProviderId::Gemini, ProviderId::Claude]
    );
    let store = client.key_store();
    let other = KeyEntry::new("svapna", "another");
    let new_key = claude_key().into();
    assert_eq!(
        store.set(&entry(), &new_key),
        Err(KeyStoreError::Unavailable)
    );
    assert_eq!(store.delete(&entry()), Err(KeyStoreError::Unavailable));
    assert_eq!(store.set(&other, &new_key), Ok(()));
    assert_eq!(empty.get(&other).expect("the store"), Some(new_key));
    assert_eq!(empty.get(&entry()).expect("the store"), None);
    assert!(
        s.ant.started().is_empty(),
        "asking for a key starts nothing"
    );
    let shown = store.get(&entry()).expect("the store").expect("a key");
    assert_ne!(shown.expose(), s.stored, "the stored key isn't read");
}

#[test]
fn c6_t33_the_address_is_fixed() {
    let want = Endpoint {
        key_header: "authorization",
        ..ENDPOINT
    };
    assert_eq!(SIGNED_IN, want);
    assert_eq!(SIGNED_IN.origin, "https://api.anthropic.com");
    for path in [FREE, MESSAGES] {
        let url = SIGNED_IN.url(path).expect("a plain path");
        assert_eq!(url.host_str(), Some("api.anthropic.com"));
        assert_eq!(url.scheme(), "https");
    }
    for path in ["//other.test/x", "@other.test/x", "https://other.test"] {
        assert_eq!(SIGNED_IN.url(path), Err(TransportError::Build), "{path}");
    }
}

#[tokio::test(start_paused = true)]
async fn c6_t33_a_redirect_is_the_end() {
    for status in [301, 302, 303, 307, 308] {
        let moved =
            || -> Reply { plain(status, "").headers(&[("location", "https://other.test/x")]) };
        let s = S::new([moved(), moved()]);
        let events = s.ask().await;
        let end = matches!(
            last(&events),
            Event::Error(ProviderError::InvalidRequest { .. })
        );
        assert!(end, "{status}: {events:?}");
        assert!(!format!("{events:?}").contains("other.test"));
        s.client
            .count(simple(), &looked())
            .await
            .expect("the estimate");
        assert_eq!(s.door.paid().len(), 2, "{status}: nothing went on");
        s.check();
    }
}

/// A run that also asks Gemini: its requests carry its own key and no token.
#[tokio::test(start_paused = true)]
async fn c6_t33_geminis_requests_have_no_token() {
    let s = S::new([says("Here.")]);
    let gemini = H::new(vec![respond("synthetic-text-answer")]);
    let providers = Providers::new(gemini.provider.clone()).with_claude_client(s.client.clone());
    for request in [simple(), p13::simple(), simple()] {
        if s.cl.left() == 0 {
            s.cl.push(says("Here."));
        }
        let events = providers.call(request, pass()).events.collect().await;
        assert!(
            matches!(last(&events), Event::Finished { .. }),
            "{events:?}"
        );
    }
    let asked = gemini.requests();
    assert_eq!(asked.len(), 1);
    for request in &asked {
        assert_eq!(request.api_key.expose(), gemini.key);
        let whole = format!(
            "{:?} {}",
            request.headers,
            String::from_utf8_lossy(&request.body)
        );
        assert_eq!(leak(&whole, &s.ant.token(1)), None);
        assert!(!whole.to_lowercase().contains("authorization"));
    }
    for sent in s.door.sent() {
        assert!(!sent.key.contains(&gemini.key));
    }
    s.check();
}

/// No request can carry a token in a header of its own.
#[test]
fn c6_t33_a_second_header_is_refused() {
    let ant = Ant::new(&json!([]), "", 0);
    let bearer = format!("Bearer {}", ant.token(1));
    for (name, value) in [
        ("authorization", bearer.clone()),
        ("x-api-key", ant.token(1)),
        ("x-other", bearer.clone()),
    ] {
        let request = HttpRequest {
            method: "POST".to_owned(),
            path: MESSAGES.to_owned(),
            api_key: bearer.clone().into(),
            headers: vec![(name.to_owned(), value)],
            body: Value::Null.to_string().into_bytes(),
        };
        assert_eq!(request.check(), Err(TransportError::Build), "{name}");
    }
}

/// Two clients of one sign-in share its one question.
#[tokio::test(start_paused = true)]
async fn c6_t31_one_sign_in_for_the_whole_run() {
    let s = S::new([says("Here."), says("Here.")]);
    let second = s.sign_in.client(
        Arc::new(MemoryKeyStore::new()),
        KeyEntry::new("judge-eval", "claude"),
    );
    s.ask().await;
    assert_eq!(text_of(&ask(second, simple()).await), "Here.");
    assert_eq!(s.ant.asked(), 1);
    let free = s
        .door
        .sent()
        .iter()
        .filter(|sent| sent.path == FREE)
        .count();
    assert_eq!(free, 1);
    s.check();
}
