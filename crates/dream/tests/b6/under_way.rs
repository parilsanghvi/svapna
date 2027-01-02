//! T-USE-44 and 45: chats and a dream at the same moment, and dream calls that fail.

use std::sync::{Arc, Mutex};

use svapna_dream::note::NotDoneWhy;
use svapna_provider::ProviderId;
use svapna_store::{Place, Store};

use crate::cl;
use crate::pc::*;
use crate::tf::A;

type Places = Arc<Mutex<Vec<Option<Place>>>>;

/// A chat asks and is still under way.
fn chat(store: &Arc<Store>, provider: ProviderId, places: &Places) -> impl FnOnce() + use<> {
    let (store, places) = (Arc::clone(store), Arc::clone(places));
    move || {
        for _ in 0..2 {
            let taken = store.take_place(provider.into()).ok();
            let place = taken.map(|(place, pass)| {
                pass.mark_sent();
                place
            });
            places.lock().expect("no panic").push(place);
        }
    }
}

fn given(places: &Places) -> Vec<bool> {
    let places = places.lock().expect("no panic");
    places.iter().map(Option::is_some).collect()
}

/// T-USE-44: the last tenth is the chats', and a dream's place counts like any other.
#[tokio::test(start_paused = true)]
async fn t44_chats_while_a_dream_asks() {
    for provider in BOTH {
        let mut pc = Pc::new("use44", provider);
        pc.lim(10, None);
        pc.others(8, 8);
        pc.work = ones(5, BIG);
        let places = Places::default();
        pc.at_request(chat(pc.store(), provider, &places));
        pc.work_on().await;
        assert_eq!(given(&places), [true, false], "{provider:?}");
        assert_eq!((pc.requests(), pc.held()), (1, Some(true)));
    }
}

/// T-USE-44: no place is held while a count is under way.
#[tokio::test(start_paused = true)]
async fn t44_chats_while_a_dream_counts() {
    for provider in BOTH {
        for is_busy in [true, false] {
            let mut pc = Pc::new("use44c", provider);
            pc.lim(10, None);
            pc.others(8, 8);
            pc.work = ones(5, BIG);
            let places = Places::default();
            if is_busy {
                pc.at_count(chat(pc.store(), provider, &places));
            }
            pc.work_on().await;
            assert_eq!(given(&places), vec![true; if is_busy { 2 } else { 0 }]);
            assert_eq!(pc.requests(), usize::from(!is_busy), "{provider:?}");
            assert_eq!(pc.held(), Some(true));
        }
    }
}

/// T-USE-44: calls of chats that are under way count for the nine tenths.
#[tokio::test(start_paused = true)]
async fn t44_calls_under_way_count() {
    for provider in BOTH {
        let mut pc = Pc::new("use44u", provider);
        pc.lim(10, None);
        pc.others(7, 7);
        let places = Places::default();
        chat(pc.store(), provider, &places)();
        assert_eq!(given(&places), [true, true]);
        pc.work = ones(5, BIG);
        pc.work_on().await;
        assert_eq!(pc.sent(provider), (0, 0), "{provider:?}");
        assert_eq!(pc.held(), Some(false));
        places.lock().expect("no panic").clear();
        assert_eq!(pc.held(), Some(false), "they were sent, so they count");
    }
}

/// T-USE-44: two days used up by chats leave the dream out, and the note can say why.
#[tokio::test(start_paused = true)]
async fn t44_a_dream_that_gets_no_room_is_skipped() {
    for provider in BOTH {
        let mut pc = Pc::new("use44s", provider);
        pc.lim(10, None);
        pc.others(10, 10);
        pc.work = ones(5, BIG);
        pc.typed = crate::facts::at("22 23:58");
        pc.until("23 00:05").await;
        assert_eq!(pc.nights, 0);
        pc.others(10, 10);
        pc.until("23 01:00").await;
        assert_eq!((pc.sent(provider), pc.nights), ((0, 0), 1), "{provider:?}");
        assert_eq!(pc.not_done, [NotDoneWhy::DailyLimit { provider }]);
        assert_eq!(pc.facts.ended.last(), Some(&crate::facts::at("23 00:10")));
    }
}

fn dreamt(pc: &Pc) -> (u64, u64) {
    let today = pc.store().used_today(pc.dream.into()).expect("readable");
    (today.used.calls, today.used.tokens)
}

/// T-USE-45: every request that left the PC is a call, and only an answer costs tokens.
#[tokio::test(start_paused = true)]
async fn t45_refused_and_repeated_calls() {
    for (provider, refused) in [(ProviderId::Gemini, 3), (ProviderId::Claude, 2)] {
        let mut pc = Pc::new("use45", provider);
        pc.lim(20, None);
        pc.script((0..3).map(|_| A::Full), (0..2).map(|_| cl::overloaded()));
        pc.work = ones(5, BIG);
        pc.work_on().await;
        assert_eq!((pc.requests(), pc.nights), (4, 1));
        let good = 4 - refused;
        assert_eq!(dreamt(&pc), (4, good * BIG.1), "{provider:?}");
        assert_eq!(pc.two.rig.meter().len(), 4);
        assert_eq!(pc.two.rig.spent(crate::rig::N22), good * BIG.1);
        assert_eq!(pc.not_done, [NotDoneWhy::DailyShare { provider }]);
    }
}

/// T-USE-45: a connection that is never made uses nothing.
#[tokio::test(start_paused = true)]
async fn t45_offline() {
    for provider in BOTH {
        let mut pc = Pc::new("use45o", provider);
        pc.lim(20, None);
        let work = ones(5, BIG);
        let run = pc.two.rig.begin();
        for _ in 0..10 {
            pc.script(
                (0..3).map(|_| A::Offline),
                (0..3).map(|_| cl::Reply::NoConnection),
            );
            let mut caller = pc.two.caller(&run);
            assert_eq!(go(&mut caller, &work).await, Ended::Retry, "{provider:?}");
        }
        assert_eq!(dreamt(&pc), (0, 0));
        assert_eq!(pc.two.rig.meter().len(), 0);
        pc.forget();
        let mut caller = pc.two.caller(&run);
        assert_eq!(go(&mut caller, &work).await, Ended::Done);
        assert_eq!((pc.requests(), dreamt(&pc).0), (4, 4), "{provider:?}");
    }
}
