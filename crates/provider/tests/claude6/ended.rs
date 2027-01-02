//! No sign-in, or one that has ended: nothing is paid with anything else (T-C6-35).

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_provider::sign_in::Trouble;
use svapna_provider::{AuthCause, Event, Provider as _, ProviderError};

use crate::cl::says;
use crate::door::{Ant, S, ant_exe, at_home};
use crate::p13::{Capture, last, looked, pass, text_of};
use crate::rig::simple;

const REJECTED: Event = Event::Error(ProviderError::AuthFailed {
    cause: AuthCause::KeyRejected,
});
/// What ANT prints instead of a token; no text may repeat it.
const SENTENCE: &str = "Please run ant auth login first";

fn is_ended(trouble: Option<Trouble>, row: &str) {
    let said = trouble.expect("a reason").to_string();
    assert!(said.contains("test sign-in"), "{row}: {said}");
    assert!(said.contains("ended"), "{row}: {said}");
    assert_eq!(said.lines().count(), 1, "{row}");
}

#[tokio::test(start_paused = true)]
async fn c6_t35_no_sign_in() {
    let logs = Capture::install();
    let token_and_more = format!("{}{}abc def", "sk-ant", "-oat01-");
    let a_key = format!("{}{}abcdefgh", "sk-ant", "-api03-");
    let print = |step: Value| json!([step.clone(), step.clone(), step]);
    let rows = [
        ("not there", json!([]), false),
        (
            "an error",
            print(json!({ "out": SENTENCE, "exit": 1 })),
            true,
        ),
        ("a token and an error", print(json!({ "exit": 1 })), true),
        ("nothing", print(json!({ "out": "" })), true),
        ("a sentence", print(json!({ "out": SENTENCE })), true),
        (
            "more than a token",
            print(json!({ "out": token_and_more })),
            true,
        ),
        ("a key", print(json!({ "out": a_key })), true),
        (
            "an old token",
            print(json!({ "err": "token refresh failed: invalid_grant" })),
            true,
        ),
    ];
    for (row, prints, is_there) in rows {
        let exe = if is_there {
            ant_exe().to_path_buf()
        } else {
            PathBuf::from("C:/svapna-no-such-folder/ant.exe")
        };
        let s = S::at(Ant::new(&prints, &at_home(), 0), exe, [], []);
        assert_eq!(s.sign_in.ready().await, Err(Trouble::NotSignedIn), "{row}");
        let events = s.ask().await;
        assert_eq!(last(&events), &REJECTED, "{row}");
        let counted = s.client.count(simple(), &looked()).await;
        assert!(counted.is_err(), "{row}: {counted:?}");
        assert!(s.door.sent().is_empty(), "{row}: something was sent");
        is_ended(s.sign_in.trouble(), row);
        let shown = format!("{events:?} {:?} {}", s.sign_in, logs.text());
        for hidden in ["Please run", "invalid_grant", "abc def", s.stored.as_str()] {
            assert!(!shown.contains(hidden), "{row}: {hidden}");
        }
        s.ant.never_twice_at_once();
    }
}

/// It works at the start and fails when asked again after ten minutes.
#[tokio::test(start_paused = true)]
async fn c6_t35_the_second_token_never_comes() {
    let failing = json!({ "out": SENTENCE, "exit": 1 });
    let ant = Ant::new(&json!([{}, failing, failing]), &at_home(), 0);
    let s = S::with(ant, [], [says("Here.")]);
    assert_eq!(text_of(&s.ask().await), "Here.");
    assert_eq!(s.sign_in.trouble(), None);
    tokio::time::sleep(Duration::from_secs(601)).await;
    assert_eq!(last(&s.ask().await), &REJECTED);
    assert_eq!(last(&s.ask().await), &REJECTED);
    assert_eq!(s.door.paid().len(), 1, "nothing after ANT's failure");
    is_ended(s.sign_in.trouble(), "after ten minutes");
    s.check();
}

/// A second refusal is the end: ANT was asked once more, the request sent once more.
#[tokio::test(start_paused = true)]
async fn c6_t35_refused_twice() {
    let s = S::new([says("Here.")]);
    s.ask().await;
    s.door.refuse_all();
    assert_eq!(last(&s.ask().await), &REJECTED);
    assert_eq!(s.ant.asked(), 2);
    assert_eq!(s.door.paid().len(), 3);
    assert_eq!(s.sign_in.trouble(), Some(Trouble::Refused));
    is_ended(s.sign_in.trouble(), "refused twice");
    s.check();
}

/// One refusal, and then an answer: the run goes on and the call counts once.
#[tokio::test(start_paused = true)]
async fn c6_t35_refused_once() {
    let s = S::new([says("Here.")]);
    s.sign_in.ready().await.expect("signed in");
    s.door.refuse(s.ant.token(1));
    let call = s.client.call(simple(), pass());
    let usage = call.usage.clone();
    let events = call.events.collect().await;
    assert_eq!(text_of(&events), "Here.");
    assert_eq!(usage.get().attempts, 1);
    assert_eq!(s.sign_in.trouble(), None);
    let used: Vec<String> = s.door.paid().into_iter().map(|sent| sent.key).collect();
    assert_eq!(used, [1, 2].map(|n| format!("Bearer {}", s.ant.token(n))));
    s.check();
}
