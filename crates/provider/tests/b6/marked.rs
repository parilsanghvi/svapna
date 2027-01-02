//! T-USE-13: a place whose call never left the PC is free again, and one whose call did is used.

use std::sync::Arc;
use std::time::Duration;

use svapna_protocol::Secret;
use svapna_provider::{Event, KeyStore as _, MemoryKeyStore, ProviderId};

use crate::cl::Cl;
use crate::rig::*;

/// Rows a and c: no key, or nobody waits for the call.
#[tokio::test(start_paused = true)]
async fn t13_nothing_left_the_pc() {
    for id in BOTH {
        let none = Arc::new(Cl::new("lab", []));
        let rig = Rig::over(id, none, Arc::new(MemoryKeyStore::new()));
        let (place, pass) = rig.take();
        let call = rig.provider.call(rig.request(), pass);
        let events = call.events.collect().await;
        assert!(matches!(events.last(), Some(Event::Error(_))), "{events:?}");
        assert_eq!(rig.used(), (1, 0), "it is held until the place goes");
        drop(place);
        assert_eq!(rig.used(), (0, 0), "{id:?}: no key");

        let rig = Rig::new(id, [Does::Answers]);
        let (place, pass) = rig.take();
        drop(rig.provider.call(rig.request(), pass));
        drop(place);
        assert_eq!(rig.used(), (0, 0), "{id:?}: dropped before it began");
        let (place, pass) = rig.take();
        drop((pass, place));
        assert_eq!(rig.used(), (0, 0), "{id:?}: the place without a call");
    }
}

/// Rows e, f and g: dropped while the provider is asked, in the answer and in a retry wait; and five connections that are never made.
#[tokio::test(start_paused = true)]
async fn t13_something_left_the_pc() {
    for id in BOTH {
        for does in [Does::Hangs, Does::Begins, Does::Busy] {
            let rig = Rig::new(id, [does]);
            let (place, pass) = rig.take();
            let mut call = rig.provider.call(rig.request(), pass);
            let usage = call.usage.clone();
            tokio::select! {
                biased;
                () = async { while call.events.next().await.is_some() {} } => panic!("it ended"),
                () = async {
                    usage.sent().await;
                    tokio::time::sleep(Duration::from_millis(1)).await;
                } => {}
            }
            assert_eq!(usage.get().attempts, 1, "{id:?} {does:?}");
            drop(call);
            assert_eq!(
                rig.used(),
                (1, 0),
                "{id:?} {does:?}: its row may still come"
            );
            drop(place);
            assert_eq!(rig.used(), (1, 1), "{id:?} {does:?}");
            assert!(rig.store.take_place(id.into()).is_err());
        }

        let rig = Rig::new(id, [Does::Refuses; 5]);
        let (place, pass) = rig.take();
        let call = rig.provider.call(rig.request(), pass);
        let _ = call.events.collect().await;
        assert_eq!(call.usage.get().attempts, 5, "{id:?}");
        drop(place);
        assert_eq!(rig.used(), (1, 1), "{id:?}: one call, five attempts");
    }
}

/// Rows h and i: its part of the program falls over before the request and at it.
#[tokio::test(start_paused = true)]
async fn t13_a_panic() {
    for id in BOTH {
        let key = Arc::new(MemoryKeyStore::new());
        let secret = Secret::new("lab".to_owned());
        key.set(&entry(id), &secret).expect("a key");
        let rows = [
            (Rig::over(id, Arc::new(Breaks), Arc::new(NoKeychain)), 0),
            (Rig::over(id, Arc::new(Breaks), key), 1),
        ];
        for (rig, used) in rows {
            let (place, pass) = rig.take();
            let call = rig.provider.call(rig.request(), pass);
            let task = tokio::spawn(async move {
                let _place = place;
                call.events.collect().await
            });
            assert!(task.await.expect_err("it fell over").is_panic());
            assert_eq!(rig.used(), (used, used), "{id:?}");
        }
    }
}

/// Row i as Auto's first check: a decision's place is marked as a call's is.
#[tokio::test(start_paused = true)]
async fn t13_a_first_check() {
    let id = ProviderId::Gemini;
    let rig = Rig::new(id, [Does::Hangs]);
    let (place, pass) = rig.take();
    drop(rig.provider.decide(question(), pass));
    drop(place);
    assert_eq!(rig.used(), (0, 0));
    let (place, pass) = rig.take();
    let decide = rig.provider.decide(question(), pass);
    let wait = Duration::from_secs(1);
    assert!(tokio::time::timeout(wait, decide.future).await.is_err());
    drop(place);
    assert_eq!(rig.used(), (1, 1));
}

/// T-USE-01 j: counting the input is no call, and takes no place.
#[tokio::test(start_paused = true)]
async fn t01_counting_is_no_call() {
    for id in BOTH {
        let rig = Rig::new(id, [Does::Busy; 3]);
        let looked = rig.store.look(id.into()).expect("room");
        for _ in 0..3 {
            let _ = rig.provider.count(rig.request(), &looked).await;
            assert_eq!(rig.used(), (0, 0), "{id:?}");
        }
        assert!(rig.store.take_place(id.into()).is_ok());
    }
}
