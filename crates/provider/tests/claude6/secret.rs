//! The token is a secret like a key, also after another took its place (T-C6-36).

use std::time::Duration;

use svapna_protocol::Secret;

use crate::cl::{answer, error, error_event, says, start, stream, text, usage};
use crate::door::S;
use crate::p13::{Capture, leak};

/// What Claude could send back with a token in it, each in a place a reader sees.
fn echoes(token: &str) -> Vec<crate::cl::Reply> {
    let message = format!("the token {token} was not taken");
    let said = [
        start(crate::cl::OPUS, &usage(10, 0, 0, 1)),
        error_event("invalid_request_error", &message),
    ];
    vec![
        error(400, "invalid_request_error", &message),
        error(404, "not_found_error", &message),
        error(403, "permission_error", &message),
        error(400, &message, &message),
        stream(&said),
    ]
}

#[tokio::test(start_paused = true)]
async fn c6_t36_no_error_and_no_log_shows_a_token() {
    let logs = Capture::install();
    let s = S::new([says("Here.")]);
    s.ask().await;
    let mut shown = Vec::new();
    let mut hears = async |token: &str| {
        for reply in echoes(token) {
            s.cl.push(reply);
            let events = s.ask().await;
            shown.push(format!("{events:?}"));
        }
    };
    let first = s.ant.token(1);
    hears(&first).await;
    tokio::time::sleep(Duration::from_secs(601)).await;
    let second = s.ant.token(2);
    hears(&second).await;
    // The older one stays hidden for as long as the program runs.
    hears(&first).await;
    assert_eq!(s.ant.asked(), 2);
    assert_eq!(s.cl.left(), 0);
    let shown = shown.concat();
    assert!(shown.contains("was not taken"), "the text itself is shown");
    let logs = logs.text();
    let whole = format!(
        "{shown} {logs} {:?} {:?} {:?}",
        s.sign_in, s.client, s.secrets
    );
    for token in [&first, &second] {
        assert_eq!(leak(&whole, token), None);
    }
    let keys = s.secrets.keys();
    for token in [first, second] {
        assert!(
            keys.contains(&Secret::new(token)),
            "commands lose it by this list"
        );
    }
    s.check();
}

/// An answer is Claude's own text; the token in it is hidden where svapna shows or stores it, by the same list.
#[tokio::test(start_paused = true)]
async fn c6_t36_a_token_is_on_the_list_before_it_is_sent() {
    let s = S::new([answer(&[text("Here.")], "end_turn")]);
    assert_eq!(s.secrets.keys(), [] as [svapna_protocol::Secret; 0]);
    s.sign_in.ready().await.expect("signed in");
    assert!(s.door.paid().is_empty());
    let keys = s.secrets.keys();
    assert!(keys.contains(&Secret::new(s.ant.token(1))));
    s.ask().await;
}
