//! A night whose chats, claims and memories hold the key of a tool server: T-432-07 and 08 and the daemon's half of T-434-01 and 04 of i426-repairs-tests.md.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use serde_json::{Value, json};

use crate::cast::{bench, live};
use crate::n::{has_pa, ledger};
use crate::nodes::PA;
use crate::real::{
    DUE, a_claim_of_both, a_claim_of_each, due_as, held_after, is_there, real, some_chats,
    some_chats_with, started, traces,
};
use crate::tf::A;
use crate::w::*;
use crate::withheld::{VAL, learns};
use crate::x::*;

const HIDDEN: &str = "[redacted:svapna key]";

fn more() -> String {
    format!(" with {VAL}")
}

/// PA's candidates and claims by id.
fn claims(dd: &Dd) -> BTreeMap<String, Value> {
    let file = dd.home().join("dreams").join("candidates");
    let text = std::fs::read_to_string(file.join(format!("{PA}.json"))).expect("the claims");
    let file: Value = serde_json::from_str(&text).expect("JSON");
    let items = file["items"].as_object().cloned().unwrap_or_default();
    items.into_iter().collect()
}

/// Nothing that left svapna and nothing a night wrote of its own holds the key.
#[track_caller]
fn is_hidden(dd: &Dd) {
    for body in dd.tf.bodies() {
        assert!(!body.contains(VAL), "{body}");
    }
    assert!(!traces(dd).contains(VAL), "in a trace");
    let told = format!("{:?}{:?}", ledger(dd.home()), dd.a.got());
    assert!(!told.contains(VAL), "in the ledger, an answer or an event");
}

/// The chats are read and their claims sorted with a marker in its place; what they lead to is never debated.
#[tokio::test(flavor = "multi_thread")]
async fn t432_07_reading_and_grouping() {
    let (off, chats) = some_chats_with::<2>("t432-07", &more());
    a_claim_of_each(&off, &chats, &more());
    has_pa(&off);
    off.tf.always(A::Good(60));
    let mut dd = off.start(&real()).await;
    learns(&mut dd).await;
    dd.to("22 23:59").await;
    is_hidden(&dd);
    let (seen, bodies) = (dd.tf.all(), dd.tf.bodies());
    let of = |key: &str| {
        let all = seen.iter().zip(&bodies);
        let own = all.filter(|(seen, _)| seen.key == key && !seen.count);
        own.map(|(_, body)| body).collect::<Vec<_>>()
    };
    let (read, sorted) = (of("n1"), of("g2"));
    assert_eq!((read.len(), sorted.len()), (2, 1), "{:?}", dd.tf.sent());
    assert!(read.iter().all(|body| body.contains(HIDDEN)), "{read:?}");
    assert!(sorted[0].contains("MARK-CLAIM0") && sorted[0].contains("MARK-CLAIM1"));
    assert_eq!(sorted[0].matches(HIDDEN).count(), 2, "{}", sorted[0]);
    let claims = claims(&dd);
    assert_eq!(claims.len(), 1, "{claims:?}");
    let one = claims.values().next().expect("a claim");
    assert_eq!(one["state"], "refused", "{one}");
    let claim = one["claim"].as_str().expect("its text");
    assert!(claim.ends_with(&more()), "as it was said: {claim}");
    dd.stop().await;
}

/// T-432-08: the value of a program's variable is hidden under the variable's own name, in what is read and in what is sorted.
#[tokio::test(flavor = "multi_thread")]
async fn t432_08_a_variable_by_its_name() {
    let (off, chats) = some_chats_with::<2>("t432-08", &more());
    a_claim_of_each(&off, &chats, &more());
    has_pa(&off);
    off.tf.always(A::Good(60));
    let mut dd = off.start(&real()).await;
    let setup = json!({
        "kind": "program", "command": "npx", "args": [],
        "env": [{ "name": "NODE_ENV", "value": { "secret": { "value": VAL } } }],
    });
    let server = json!({ "name": "Builds", "allProjects": false, "setup": setup });
    let params = json!({ "projectId": PA, "server": server });
    ok(&mut dd.a, "toolServers.add", params).await;
    dd.to("22 23:59").await;
    is_hidden(&dd);
    let bodies = dd.tf.bodies();
    for step in ["n1", "g2"] {
        let seen = dd.tf.all().into_iter().zip(&bodies);
        let own = seen.filter(|(seen, _)| seen.key == step && !seen.count);
        let own: Vec<&String> = own.map(|(_, body)| body).collect();
        assert!(!own.is_empty(), "{step}: {:?}", dd.tf.sent());
        for body in own {
            assert!(body.contains("[redacted:NODE_ENV]"), "{step}: {body}");
            assert!(!body.contains(HIDDEN), "{step}: {body}");
        }
    }
    dd.stop().await;
}

/// A claim from before is refused without one question.
#[tokio::test(flavor = "multi_thread")]
async fn t432_07_a_debate() {
    for is_secret in [true, false] {
        let (off, chats) = some_chats::<2>("t432-07b");
        a_claim_of_both(&off, &chats, &more());
        has_pa(&off);
        off.tf.always(A::Good(60));
        let mut dd = off.start(&real()).await;
        if is_secret {
            learns(&mut dd).await;
        }
        dd.to("22 23:59").await;
        assert_eq!(dd.tf.times("n1"), 2, "{:?}", dd.tf.sent());
        assert_eq!(dd.tf.times("d1"), if is_secret { 0 } else { 3 });
        let one = &claims(&dd)["c0000001"];
        assert_eq!(one["state"], "refused", "{one}");
        if is_secret {
            is_hidden(&dd);
        }
        dd.stop().await;
    }
}

/// One that is due doesn't go live with the key in its title.
#[tokio::test(flavor = "multi_thread")]
async fn t432_07_what_is_due() {
    for is_secret in [true, false] {
        let title = format!("Log in with {VAL}");
        let mut dd = started(due_as(&title), "t432-07c", "25 21:55").await;
        if is_secret {
            learns(&mut dd).await;
        }
        dd.to("26 04:00").await;
        assert_eq!(is_there(&dd, &live(DUE)), !is_secret, "{:?}", dd.runs());
        assert_eq!(is_there(&dd, &bench(DUE)), is_secret);
        dd.stop().await;
    }
}

/// While the list can't be made, nothing is sent to be sorted and nothing is lost; afterwards the sorting goes on.
#[tokio::test(flavor = "multi_thread")]
async fn t434_04_no_list_no_grouping() {
    let (off, chats) = some_chats::<2>("t434-04");
    a_claim_of_each(&off, &chats, &more());
    has_pa(&off);
    off.tf.always(A::Good(60));
    let how = real();
    let mut dd = off.start(&how).await;
    learns(&mut dd).await;
    let before = claims(&dd);
    let gate = held_after(&dd, 2, "22 23:30").await;
    how.locked.store(true, Ordering::SeqCst);
    let sent = dd.tf.all().len();
    gate.open();
    dd.to("22 23:30").await;
    assert_eq!(dd.tf.all().len(), sent, "{:?}", dd.tf.sent());
    assert_eq!(claims(&dd), before, "no claim is gone or failed");
    how.locked.store(false, Ordering::SeqCst);
    assert_eq!(dd.now().await, "started");
    until_by(&dd, "23 03:00", "the sorting", || {
        dd.tf.times("g2") == 1 && dd.tf.in_flight() == 0
    })
    .await;
    is_hidden(&dd);
    let asked = dd.tf.bodies().pop().expect("a body");
    assert!(asked.contains("MARK-CLAIM0") && asked.contains("MARK-CLAIM1"));
    dd.stop().await;
}
