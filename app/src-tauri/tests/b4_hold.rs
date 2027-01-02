//! B4 NT4 (T-B4-78), written by the test agent from b4-changes-view-tests.md: which close of the window is held while its page has notes that weren't sent; no window, no relay. What the page then hears is in `relay.rs`.

use serde_json::json;
use svapna_app_lib::hold::{CloseHold, HoldClose};

/// Rows a, b, c, f: nothing to lose closes at once; else the first close is held, and the second goes through without an answer.
#[test]
fn t_b4_78_only_the_first_close_is_held() {
    let window = CloseHold::default();
    assert!(!window.holds(), "the page never said anything");
    assert!(!window.set(HoldClose::Free));
    assert!(!window.holds(), "nothing to lose");

    assert!(!window.set(HoldClose::Hold));
    assert!(window.holds(), "the first close");
    assert!(!window.holds(), "the second, while the page is silent");
    assert!(!window.holds(), "and each one after it");

    assert!(!window.set(HoldClose::Hold));
    assert!(!window.set(HoldClose::Free));
    assert!(!window.holds(), "the notes went before the close");
}

/// Rows d, e: after "Keep writing" the next close is held again; "Close and delete the notes" closes, and its own close isn't held.
#[test]
fn t_b4_78_the_answers() {
    let window = CloseHold::default();
    for _ in 0..3 {
        assert!(!window.set(HoldClose::Hold), "keep writing");
        assert!(window.holds());
    }
    assert!(window.set(HoldClose::Close), "the window is to close now");
    assert!(!window.holds(), "the close it asked for");
}

/// Row g: each window has its own.
#[test]
fn t_b4_78_one_window_holds_no_other() {
    let (one, other) = (CloseHold::default(), CloseHold::default());
    one.set(HoldClose::Hold);
    assert!(!other.holds());
    assert!(one.holds());
}

/// What the page sends is one of three words; anything else is refused.
#[test]
fn t_b4_78_the_words_on_the_wire() {
    for (word, want) in [
        ("hold", HoldClose::Hold),
        ("free", HoldClose::Free),
        ("close", HoldClose::Close),
    ] {
        let read: HoldClose = serde_json::from_value(json!(word)).expect(word);
        assert_eq!(read, want);
    }
    for odd in [json!("Hold"), json!(""), json!(true), json!(null)] {
        assert!(
            serde_json::from_value::<HoldClose>(odd.clone()).is_err(),
            "{odd}"
        );
    }
}
