//! Who has a chat open (UC3): U2-90.

use std::time::{Duration, Instant};

use crate::a_goes::soon_goes;
use crate::u::*;

/// U2-90: the connection that made a chat has it open until it subscribes elsewhere, unsubscribes or drops, so another window's delete leaves it.
#[tokio::test]
async fn u90_the_maker_has_it_open() {
    let l = L::new("u90");
    let mut maker = l.d.client().await;
    let mut other = l.d.client().await;

    let chat = read_only(&l, &mut maker).await;
    assert_eq!(leave(&mut other, &chat).await, stays(), "made, no more");
    assert_eq!(leave(&mut maker, &chat).await["deleted"], true, "its own");

    let hold = Hold::new(&l.w.repo, 30);
    let (chat, _) = new_chat(&mut maker, &l.w.repo).await;
    assert_eq!(leave(&mut other, &chat).await, stays(), "copying");
    hold.release();
    assert_eq!(settled(&l.d, &chat).await, "ready");

    let first = read_only(&l, &mut maker).await;
    let second = read_only(&l, &mut maker).await;
    went_well(&subscribe(&mut maker, &second).await);
    for chat in [&first, &second] {
        assert_eq!(leave(&mut other, chat).await, stays(), "one of two");
    }
    went_well(&subscribe(&mut maker, &first).await);
    went_well(&subscribe(&mut maker, &second).await);
    assert_eq!(leave(&mut other, &first).await, stays(), "typed text in it");

    went_well(&on_chat(&mut maker, "chat.unsubscribe", &first).await);
    assert_eq!(leave(&mut other, &first).await["deleted"], true);
    let never = read_only(&l, &mut maker).await;
    went_well(&on_chat(&mut maker, "chat.unsubscribe", &never).await);
    assert_eq!(leave(&mut other, &never).await["deleted"], true);
}

/// U2-90: a maker that dropped, or a daemon that restarted, holds nothing, though the window comes back.
#[tokio::test]
async fn u90_after_a_drop() {
    let l = L::new("u90d");
    let mut maker = l.d.client().await;
    let mut other = l.d.client().await;
    let chat = read_only(&l, &mut maker).await;
    let kept = read_only(&l, &mut other).await;
    maker.close();
    let mut back = l.d.client().await;
    soon_goes(&mut other, &chat).await;
    assert_eq!(leave(&mut back, &kept).await, stays(), "the other's own");
    drop((back, other));
    let l = l.restart(&Opts::default()).await;
    let mut back = l.d.client().await;
    let mut other = l.d.client().await;
    assert!(is_listed(&mut back, &kept).await);
    assert_eq!(leave(&mut other, &kept).await["deleted"], true);
}

/// U2-90: a delete sent the moment a new chat is listed, as its `chat.create` is being answered, leaves it, and the maker can open it.
#[tokio::test]
async fn u90_as_it_is_made() {
    let l = L::new("u90m");
    let mut maker = l.d.client().await;
    let mut other = l.d.client().await;
    for round in 0..100 {
        let before: Vec<String> = chat_dirs(&l.d);
        let make = new_chat(&mut maker, &l.w.plain);
        let pounce = async {
            let end = Instant::now() + Duration::from_secs(30);
            loop {
                let chats = listed(&mut other).await;
                let new = chats
                    .iter()
                    .filter_map(|i| i["chatId"].as_str())
                    .find(|id| !before.iter().any(|b| b == id));
                if let Some(id) = new {
                    return leave(&mut other, id).await;
                }
                assert!(Instant::now() < end, "round {round}: never listed");
            }
        };
        let ((chat, _), left) = tokio::join!(make, pounce);
        assert_eq!(left, stays(), "round {round}");
        went_well(&subscribe(&mut maker, &chat).await);
        assert!(is_listed(&mut maker, &chat).await, "round {round}");
        assert_eq!(settled(&l.d, &chat).await, "readOnly");
        assert_eq!(leave(&mut maker, &chat).await["deleted"], true);
    }
}
