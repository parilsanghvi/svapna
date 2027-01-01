//! The right workspace, known for free before anything is paid (T-C6-34).

use serde_json::json;
use svapna_provider::sign_in::Trouble;
use svapna_provider::{AuthCause, Event, ProviderError};

use crate::cl::says;
use crate::door::{Ant, FREE, Free, HOME, S, at_home};
use crate::p13::{last, text_of};

const REJECTED: Event = Event::Error(ProviderError::AuthFailed {
    cause: AuthCause::KeyRejected,
});

fn status(lines: &str) -> Ant {
    Ant::new(&json!([]), lines, 0)
}

#[tokio::test(start_paused = true)]
async fn c6_t34_the_free_request() {
    let s = S::new(vec![says("Here."); 5]);
    for _ in 0..5 {
        assert_eq!(text_of(&s.ask().await), "Here.");
    }
    let sent = s.door.sent();
    let first = &sent[0];
    assert_eq!((&*first.method, &*first.path), ("GET", FREE));
    let beta = ("anthropic-beta".to_owned(), "oauth-2025-04-20".to_owned());
    assert_eq!(first.headers, [beta]);
    assert_eq!(first.body, [] as [u8; 0]);
    assert_eq!(sent.len(), 6, "asked once a run");
    for paid in &sent[1..] {
        assert_eq!(paid.method, "POST");
        let is_beta = |(_, value): &(String, String)| value.contains("oauth");
        assert!(!paid.headers.iter().any(is_beta), "{:?}", paid.headers);
    }
    let known = s.ant.started();
    let asked = known.iter().filter(|one| one.args[1] == "status").count();
    assert_eq!(asked, 1);
    s.check();
}

/// Every row but the right one stops with one sentence, before anything is paid.
#[tokio::test(start_paused = true)]
async fn c6_t34_any_other_answer_stops_the_run() {
    use Trouble::{NotChecked, OtherWorkspace, Refused};
    let named = |name: &str| format!("Workspace: {HOME} ({name})\n");
    let rows = [
        (
            "another one",
            named("billing"),
            Free::In(HOME),
            OtherWorkspace,
        ),
        (
            "only begins so",
            named("svapna-old"),
            Free::In(HOME),
            OtherWorkspace,
        ),
        (
            "two words",
            named("svapna 2"),
            Free::In(HOME),
            OtherWorkspace,
        ),
        (
            "another case",
            named("Svapna"),
            Free::In(HOME),
            OtherWorkspace,
        ),
        (
            "ours is the other one of two",
            format!("wrkspc_02 (svapna)\n{HOME} (billing)\n"),
            Free::In(HOME),
            OtherWorkspace,
        ),
        ("no header", at_home(), Free::NoHeader, NotChecked),
        ("an empty header", at_home(), Free::In(""), NotChecked),
        ("not known", at_home(), Free::In("wrkspc_09"), NotChecked),
        (
            "a longer id is known",
            at_home(),
            Free::In("wrkspc_01"),
            NotChecked,
        ),
        (
            "nothing is known",
            String::new(),
            Free::In(HOME),
            NotChecked,
        ),
        ("401", at_home(), Free::Status(401), Refused),
        ("403", at_home(), Free::Status(403), Refused),
        ("529", at_home(), Free::Status(529), NotChecked),
        ("a redirect", at_home(), Free::Status(302), NotChecked),
        ("no connection", at_home(), Free::NoConnection, NotChecked),
    ];
    for (row, lines, free, want) in rows {
        let s = S::with(status(&lines), [free, free], []);
        assert_eq!(s.sign_in.ready().await, Err(want), "{row}");
        assert_eq!(last(&s.ask().await), &REJECTED, "{row}");
        assert!(s.door.paid().is_empty(), "{row}: a paid request");
        assert_eq!(s.sign_in.trouble(), Some(want), "{row}");
        let said = want.to_string();
        assert_eq!(said.lines().count(), 1, "{row}");
        if want == OtherWorkspace {
            assert!(said.contains("\"svapna\""), "{said}");
        }
        assert!(!said.contains("billing") && !said.contains(HOME), "{said}");
        s.check();
    }
}

#[tokio::test(start_paused = true)]
async fn c6_t34_quotes_around_the_name() {
    let s = S::with(status(&format!("  {HOME} (\"svapna\")")), [], []);
    assert_eq!(s.sign_in.ready().await, Ok(()));
}
