//! How long a token is used, and that `ant` is asked one question at a time (T-C6-32).

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use svapna_provider::sign_in::{SignIn, SignInParts};
use svapna_provider::{Event, Secrets, TokioClock};
use tokio::task::JoinSet;

use crate::cl::{Step, events, line, says, stream, text};
use crate::door::{Ant, Door, S, ant_exe, ask, at_home};
use crate::p13::{last, text_of};
use crate::rig::simple;

fn bearer(s: &S, n: usize) -> String {
    format!("Bearer {}", s.ant.token(n))
}

/// The tokens of the paid requests, in order.
fn carried(door: &Door) -> Vec<String> {
    door.paid().into_iter().map(|sent| sent.key).collect()
}

async fn all_at_once(s: &S, count: usize) {
    let mut asks = JoinSet::new();
    for _ in 0..count {
        asks.spawn(ask(s.client.clone(), simple()));
    }
    while let Some(events) = asks.join_next().await {
        assert_eq!(text_of(&events.expect("no panic")), "Here.");
    }
}

async fn wait(seconds: u64) {
    tokio::time::sleep(Duration::from_secs(seconds)).await;
}

#[tokio::test(start_paused = true)]
async fn c6_t32_twenty_requests_ask_once() {
    let ant = Ant::new(&json!([]), &at_home(), 150);
    let s = S::with(ant, [], vec![says("Here."); 20]);
    all_at_once(&s, 20).await;
    assert_eq!(s.ant.asked(), 1);
    assert_eq!(carried(&s.door), vec![bearer(&s, 1); 20]);
    s.check();
}

#[tokio::test(start_paused = true)]
async fn c6_t32_ten_minutes() {
    let s = S::new(vec![says("Here."); 4]);
    s.ask().await;
    wait(599).await;
    s.ask().await;
    assert_eq!(s.ant.asked(), 1);
    wait(2).await;
    s.ask().await;
    s.ask().await;
    assert_eq!(s.ant.asked(), 2);
    let tokens = [1, 1, 2, 2].map(|n| bearer(&s, n));
    assert_eq!(carried(&s.door), tokens);
    s.check();
}

/// An answer that began on the old token ends on it.
#[tokio::test(start_paused = true)]
async fn c6_t32_a_streaming_answer_ends_normally() {
    let said = events(&[text("Here.")], "end_turn");
    let rest = said[2..].iter().map(|e| Step::Bytes(line(e).into()));
    let slow = stream(&said[..2]).then([Step::Wait(20)]).then(rest);
    let s = S::new([says("Here."), slow, says("Here.")]);
    s.ask().await;
    wait(590).await;
    let streaming = tokio::spawn(ask(s.client.clone(), simple()));
    wait(11).await;
    assert!(!streaming.is_finished());
    s.ask().await;
    assert_eq!(s.ant.asked(), 2);
    let events = streaming.await.expect("no panic");
    assert!(
        matches!(last(&events), Event::Finished { .. }),
        "{events:?}"
    );
    assert_eq!(text_of(&events), "Here.");
    assert_eq!(carried(&s.door), [1, 1, 2].map(|n| bearer(&s, n)));
    s.check();
}

#[tokio::test(start_paused = true)]
async fn c6_t32_ten_refusals_ask_once() {
    let ant = Ant::new(&json!([]), &at_home(), 150);
    let s = S::with(ant, [], vec![says("Here."); 11]);
    s.ask().await;
    wait(300).await;
    s.door.refuse_together(s.ant.token(1), 10);
    all_at_once(&s, 10).await;
    assert_eq!(s.ant.asked(), 2, "one question for ten refusals");
    let carried = carried(&s.door);
    let on = |n| carried.iter().filter(|key| **key == bearer(&s, n)).count();
    assert_eq!((on(1), on(2)), (11, 10), "each repeated once");
    assert_eq!(s.sign_in.trouble(), None);
    s.check();
}

/// The token lives in memory only, so the next start asks anew.
#[tokio::test(start_paused = true)]
async fn c6_t32_the_token_is_in_no_file() {
    let s = S::new([says("Here.")]);
    s.ask().await;
    for entry in std::fs::read_dir(&s.ant.folder.0).expect("the folder") {
        let path = entry.expect("an entry").path();
        let bytes = std::fs::read(&path).expect("a file");
        let holds = String::from_utf8_lossy(&bytes).contains(&s.ant.token(1));
        assert!(!holds, "{}", path.display());
    }
    let parts = SignInParts {
        ant: ant_exe().to_path_buf(),
        folder: s.ant.folder.0.clone(),
        transport: Arc::new(s.door.clone()),
        clock: Arc::new(TokioClock::new()),
    };
    let again = SignIn::new(parts, Secrets::default());
    assert_eq!(again.ready().await, Ok(()));
    assert_eq!(s.ant.asked(), 2);
}

/// A request the user stops while `ant` runs doesn't let a second `ant` start beside the first.
#[tokio::test(start_paused = true)]
async fn c6_t32_a_dropped_request_and_the_next() {
    let ant = Ant::new(&json!([]), &at_home(), 700);
    let s = S::with(ant, [], [says("Here.")]);
    let dropped = tokio::spawn(ask(s.client.clone(), simple()));
    for _ in 0..2_000 {
        if s.ant.is_running() {
            break;
        }
        tokio::task::yield_now().await;
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(s.ant.is_running(), "ANT never started");
    dropped.abort();
    assert!(dropped.await.is_err(), "the first one had ended already");
    let events = s.ask().await;
    assert_eq!(text_of(&events), "Here.");
    assert_eq!(s.ant.asked(), 2);
    s.check();
}

#[tokio::test(start_paused = true)]
async fn c6_t32_a_late_token_counts_from_its_own_start() {
    let s = S::new(vec![says("Here."); 3]);
    s.ask().await;
    wait(601).await;
    s.ask().await;
    wait(599).await;
    s.ask().await;
    assert_eq!(carried(&s.door), [1, 2, 2].map(|n| bearer(&s, n)));
}
