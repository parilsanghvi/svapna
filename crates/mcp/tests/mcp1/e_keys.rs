//! Keys in the store: every length, a store that fails, replacing and deleting: T-MCP1-13, 14, 15, 17, 37 and 38.

use svapna_protocol::ToolServerKeyState;
use svapna_provider::KeyStoreError;

use crate::env;
use crate::h::*;

/// The most UTF-16 units of one entry (K2).
const PART: usize = 1_200;

/// A key of nine parts, so ten entries and 29 deletions.
const NINE_PARTS: usize = 10_000;

fn fits(w: &W) {
    for (name, text) in w.ks.entries() {
        assert!(text.encode_utf16().count() <= PART, "{name}");
    }
}

/// T-MCP1-13: a key of any length is sent exactly as entered.
#[test]
fn t13_keys_of_every_length() {
    let w = W::new("t13a");
    for len in [
        1, 1_199, 1_200, 1_201, 1_279, 1_280, 1_281, 2_399, 2_400, 2_401, 2_559, 2_560, 2_561,
        NINE_PARTS, 16_384,
    ] {
        let key = long_key(len, 13);
        let id = w.add(&service("S1", SITE, Some(&key)));
        assert_eq!(w.given(&id), bearer(SITE, &key), "{len} characters");
        fits(&w);
        let entries = w.ks.entries();
        assert_eq!(why(w.rename(&id, "Renamed")), "ok");
        assert_eq!(w.ks.entries(), entries, "a rename leaves the key alone");
        assert_eq!(why(w.book.remove(&id)), "ok");
        assert_eq!(w.ks.names(), Vec::<String>::new(), "{len} characters");
    }
}

/// T-MCP1-13: a value isn't cut inside a character, and the longest one of two-unit characters fits.
#[test]
fn t13_values_with_emojis() {
    let w = W::new("t13b");
    let on_the_cut = format!("{}\u{1F511}{}", "a".repeat(1_199), "b".repeat(100));
    let first_odd = format!("a{}", "\u{1F511}".repeat(16_383));
    for text in [on_the_cut, "\u{1F511}".repeat(16_384), first_odd] {
        let id = w.add(&program("P", "npx", Vec::new(), &[("TOKEN", &text)]));
        assert_eq!(w.given(&id), format!("npx | TOKEN={text}"));
        fits(&w);
        assert_eq!(why(w.book.remove(&id)), "ok");
        assert_eq!(w.ks.names(), Vec::<String>::new());
    }
}

/// T-MCP1-14: a key that can't be fully saved changes nothing, whichever write fails.
#[test]
fn t14_a_key_that_cant_be_saved() {
    let w = W::new("t14");
    let old = long_key(NINE_PARTS, 1);
    let id = w.add(&service("S1", SITE, Some(&old)));
    let (list, _, entries) = w.disk();
    for nth in [1, 5, 10] {
        let new = long_key(NINE_PARTS, 2);
        w.ks.fail_at(Op::Write, nth, KeyStoreError::Failed);
        let added = w.book.add(&pa(), &service("S2", SITE, Some(&new)));
        assert_eq!(why(added), "keyNotStored", "write {nth}");
        w.ks.fail_at(Op::Write, nth, KeyStoreError::Failed);
        let edited = w.edit(&id, &service("S1", SITE, Some(&new)));
        assert_eq!(why(edited), "keyNotStored", "write {nth}");
        let now = w.disk();
        assert!(now.0 == list && now.2 == entries, "write {nth}");
        assert_eq!(w.given(&id), bearer(SITE, &old), "write {nth}");
        assert_eq!(w.names_in(&pa()), ["S1"]);
        assert_eq!(w.status().keys_left, 0);
    }
    let w = w.restart();
    assert_eq!(w.given(&id), bearer(SITE, &old));
    assert_eq!(w.ks.entries(), entries);
}

/// T-MCP1-15: replacing and removing leave nothing of the old key, and another server keeps its own.
#[test]
fn t15_nothing_is_left_behind() {
    let w = W::new("t15");
    let long = long_key(NINE_PARTS, 1);
    let short = "TESTONLY-key-9f3kQ2x";
    let id = w.add(&service("S1", SITE, Some(&long)));
    let other = w.add(&service("S2", SITE, Some(KEY2)));
    assert_eq!(why(w.edit(&id, &service("S1", SITE, Some(short)))), "ok");
    assert_eq!(w.given(&id), bearer(SITE, short));
    assert_eq!(w.ks.holding(&long), Vec::<String>::new());
    assert_eq!(why(w.book.remove(&id)), "ok");
    assert_eq!(w.ks.holding(short), Vec::<String>::new());
    assert_eq!(w.ks.names().len(), 2, "KEY2 and its part 0");
    assert_eq!(w.given(&other), bearer(SITE, KEY2));
    assert_eq!(why(w.edit(&other, &service("S2", SITE, None))), "ok");
    assert_eq!(w.given(&other), SITE);
    assert_eq!(w.ks.names(), Vec::<String>::new());
}

/// T-MCP1-17: a key store that can't be read stops the use and nothing else, and it passes by itself.
#[test]
fn t17_the_key_store_cant_be_read() {
    let w = W::new("t17");
    let service_id = w.add(&service("S1", SITE, Some(KEY)));
    let program_id = w.add(&program("S2", "npx", Vec::new(), &[("TOKEN", KEY2)]));
    let before = w.disk();
    for error in [KeyStoreError::Unavailable, KeyStoreError::Failed] {
        w.ks.fail_from(Op::Read, 1, error);
        assert_eq!(w.given(&service_id), "keyUnavailable");
        assert_eq!(w.given(&program_id), "keyUnavailable");
        let key = service_values(&w.view(&service_id)).0.expect("a key");
        assert_eq!(key.state, Some(ToolServerKeyState::Unavailable));
        let (_, kept) = env::shown(&w.view(&program_id)).remove(0);
        assert_eq!(kept.state, Some(ToolServerKeyState::Unavailable));
        w.ks.heal();
        assert_eq!(w.given(&service_id), bearer(SITE, KEY));
        assert_eq!(w.given(&program_id), format!("npx | TOKEN={KEY2}"));
    }
    assert_eq!(w.disk(), before);
}

/// T-MCP1-37: a deletion that fails is told, also to a new window, and is made up for at the next start.
#[test]
fn t37_a_key_that_stays() {
    for nth in [1, 15, 29, 0] {
        let w = W::new("t37a");
        let id = w.add(&service("S1", SITE, Some(&long_key(NINE_PARTS, 1))));
        if nth == 0 {
            w.ks.fail_from(Op::Delete, 1, KeyStoreError::Failed);
        } else {
            w.ks.fail_at(Op::Delete, nth, KeyStoreError::Failed);
        }
        let _ = w.told();
        assert_eq!(why(w.book.remove(&id)), "ok", "deletion {nth}");
        assert_eq!(w.told().last().expect("told").keys_left, 1);
        let greeting = w.book.greeting().expect("something to know");
        assert_eq!(greeting.keys_left, 1);
        assert!(w.find(&id).is_none());

        w.ks.heal();
        let w = w.restart();
        assert_eq!(w.ks.names(), Vec::<String>::new(), "deletion {nth}");
        assert_eq!(w.status().keys_left, 0);
        assert_eq!(w.book.greeting(), None);
        let settled = w.disk();
        assert_eq!(w.restart().disk(), settled);
    }
}

/// S1 has KEY2, KEY couldn't be deleted, and the list from before is back; started anew.
fn old_list_back(label: &str) -> (W, String) {
    let w = W::new(label);
    let id = w.add(&service("S1", SITE, Some(KEY)));
    let old = w.text();
    w.ks.fail_from(Op::Delete, 1, KeyStoreError::Failed);
    assert_eq!(why(w.edit(&id, &service("S1", SITE, Some(KEY2)))), "ok");
    w.put(&old);
    w.ks.heal();
    (w.restart(), id)
}

/// T-MCP1-37: a value waiting for its deletion stays while the file names it.
#[test]
fn t37_a_left_key_the_file_names() {
    let (w, id) = old_list_back("t37b");
    assert_eq!(w.given(&id), bearer(SITE, KEY2), "the accepted list counts");
    assert_eq!(w.ks.holding(KEY).len(), 1, "the file names it");
    assert_eq!(why(w.book.put_back(&w.hash())), "ok");
    let w = w.restart();
    assert_eq!(w.given(&id), bearer(SITE, KEY2));
    assert_eq!(w.ks.holding(KEY), Vec::<String>::new());

    let (w, id) = old_list_back("t37c");
    assert_eq!(why(w.book.accept_change(&w.hash())), "ok");
    assert_eq!(w.given(&id), bearer(SITE, KEY));
    assert_eq!(w.ks.holding(KEY2), Vec::<String>::new());
    let w = w.restart();
    assert_eq!(w.given(&id), bearer(SITE, KEY));
    w.ks.fail_from(Op::Delete, 1, KeyStoreError::Failed);
    assert_eq!(why(w.book.remove(&id)), "ok");
    assert_eq!(w.status().keys_left, 1, "one key is left, counted once");
}

/// T-MCP1-38: a read that fails passes by itself; a part that is gone or another one needs the key again.
#[test]
fn t38_try_later_or_enter_again() {
    let w = W::new("t38");
    let long = long_key(NINE_PARTS, 1);
    let id = w.add(&service("S1", SITE, Some(&long)));
    let other = w.add(&service("S2", SITE, Some(KEY2)));
    let state = |w: &W| service_values(&w.view(&id)).0.expect("a key").state;
    for nth in [1, 5, 10] {
        w.ks.fail_at(Op::Read, nth, KeyStoreError::Unavailable);
        assert_eq!(w.given(&id), "keyUnavailable", "read {nth}");
        w.ks.fail_at(Op::Read, nth, KeyStoreError::Unavailable);
        assert_eq!(state(&w), Some(ToolServerKeyState::Unavailable));
        assert_eq!(w.given(&id), bearer(SITE, &long), "read {nth}");
    }
    w.ks.fail_at(Op::Read, 5, KeyStoreError::BadValue);
    assert_eq!(w.given(&id), "enterKeyAgain key", "a part that isn't text");

    let server = format!("-{id}-");
    for (part, is_gone) in [0, 5, 9].into_iter().flat_map(|p| [(p, true), (p, false)]) {
        let ending = format!("-{part}");
        let entries = w.ks.entries();
        let (name, text) = entries
            .iter()
            .find(|(name, _)| name.contains(&server) && name.ends_with(&ending))
            .expect("the part");
        let mut other_text = text[..text.len() - 1].to_owned();
        other_text.push(if text.ends_with('x') { 'y' } else { 'x' });
        w.ks.tamper(name, (!is_gone).then_some(other_text.as_str()));
        assert_eq!(w.given(&id), "enterKeyAgain key", "part {part}");
        assert_eq!(state(&w), Some(ToolServerKeyState::EnterAgain));
        assert_eq!(w.given(&other), bearer(SITE, KEY2), "part {part}");
        let anew = service("S1", SITE, Some(&long));
        assert_eq!(why(w.edit(&id, &anew)), "ok");
        assert_eq!(w.given(&id), bearer(SITE, &long), "part {part}");
        assert_eq!(state(&w), Some(ToolServerKeyState::Saved));
    }
}
