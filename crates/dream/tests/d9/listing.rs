//! What the list shows, and an item that is dropped (T-D9-19 and 20, the rows without a dream's look).

use svapna_dream::Hidden;

use crate::lab::*;
use crate::nodes::PA;
use crate::x::*;

fn hidden(l: &L) -> Vec<(String, Option<Hidden>)> {
    let items = l.listed(PA).into_iter();
    items.map(|item| (item.text, item.hidden)).collect()
}

#[test]
fn t19_oldest_first_and_the_ten_newest() {
    let l = L::new("t19");
    l.home.fc.set("2026-12-15T05:00:00.000Z");
    l.add(CH1, "Eight days old");
    for n in 1..=11 {
        l.home.fc.set(&format!("2026-12-22T10:{n:02}:00.000Z"));
        l.add(if n % 2 == 0 { CH1 } else { CH2 }, &format!("Rule {n}"));
    }
    l.home.fc.set(T0);
    l.add(CH3, "Another project's");
    l.told();
    l.w().seam.take();
    let got = hidden(&l);
    assert_eq!(got.len(), 12);
    let old = ("Eight days old".to_owned(), Some(Hidden::NotLookedAt));
    assert_eq!(got[0], old);
    for (n, (text, why)) in got.iter().enumerate().skip(1) {
        assert_eq!(text, &format!("Rule {n}"));
        assert_eq!(*why, (n == 1).then_some(Hidden::NoRoom), "{text}");
    }
    l.w().seam.assert_still("a list writes nothing");
    assert_eq!(l.told(), [""; 0]);
}

#[test]
fn t19_items_of_one_save_keep_the_boxes_order() {
    let mut l = L::new("t19-order");
    let lines = ["e", "b", "d", "a", "c"];
    l.save(&lines).expect("save");
    let texts = |l: &L| -> Vec<String> { hidden(l).into_iter().map(|(text, _)| text).collect() };
    assert_eq!(texts(&l), lines);
    l.restart();
    assert_eq!(texts(&l), lines, "after a restart");
    l.save(&["c", "e", "b", "d", "a"]).expect("another order");
    let turned = ["c", "e", "b", "d", "a"];
    assert_eq!(texts(&l), turned);
    l.restart();
    assert_eq!(texts(&l), turned);
}

#[test]
fn t19_which_fit() {
    let long = |c: &str, n: usize| c.repeat(n);
    let row = |items: &[String]| {
        let l = L::new("t27");
        for (n, text) in items.iter().enumerate() {
            l.home.fc.set(&format!("2026-12-22T10:{n:02}:00.000Z"));
            l.add(CH1, text);
        }
        l.home.fc.set(T0);
        let shown = hidden(&l).into_iter().map(|(_, why)| why.is_none());
        shown.collect::<Vec<_>>()
    };
    let four = ["b", "c", "d", "e"].map(|c| long(c, 300));
    let with = |first: &[String]| [first, &four[..]].concat();
    assert_eq!(row(&with(&[long("a", 285)])), [true; 5], "1,500 bytes");
    assert_eq!(
        row(&with(&[long("a", 286)])),
        [false, true, true, true, true],
        "1,501 bytes"
    );
    assert_eq!(
        row(&with(&["Be kind.".to_owned(), long("a", 286)])),
        [true, false, true, true, true, true],
        "one that doesn't fit is passed over"
    );
    let tabs = || "Use tabs.".to_owned();
    assert_eq!(row(&[tabs(), long("&", 249)]), [false, true]);
    assert_eq!(row(&[tabs(), long("&", 250)]), [true, false]);
    assert_eq!(row(&[long("🌙", 300)]), [true]);
}

#[test]
fn t34_through_day_seven() {
    let l = L::new("t34");
    l.add(CH1, "Use tabs.");
    for (now, want) in [
        ("2026-12-30T18:29:59.000Z", None),
        ("2026-12-30T18:30:00.000Z", Some(Hidden::NotLookedAt)),
        ("2027-02-20T18:30:00.000Z", Some(Hidden::NotLookedAt)),
        ("2026-12-19T22:00:00.000Z", None),
    ] {
        l.home.fc.set(now);
        assert_eq!(hidden(&l)[0].1, want, "{now}");
    }
    l.home.fc.set("2026-12-30T18:30:00.000Z");
    l.add(CH1, "Use tabs.");
    assert_eq!(hidden(&l)[0].1, None, "said again");
    assert_eq!(l.ledger().len(), 1);
}

#[test]
fn t20_dropping_a_waiting_item() {
    let mut l = L::new("t20");
    l.add(CH1, "Use tabs.");
    l.add(CH1, PNPM);
    l.told();
    l.drop_item(W1);
    assert_eq!(l.told(), [PA]);
    assert_eq!(l.items(), want(&[(W2, PNPM)]));
    assert_eq!(l.ledger()[2], format!("left {W1} dropped user"));
    assert_eq!(l.said(), 2, "the record stays");
    let files = l.files();
    l.drop_item(W1);
    assert_eq!((l.files(), l.told()), (files, Vec::new()), "twice");
    l.settled("t20");
    assert_eq!(l.items(), want(&[(W2, PNPM)]));
}

#[test]
fn t21_what_left_stays_away() {
    let mut l = L::new("t21-b");
    l.add(CH1, PNPM);
    l.drop_item(W1);
    l.add(CH1, PNPM);
    l.settled("b");
    assert_eq!(l.items(), want(&[(W2, PNPM)]), "b");
    assert_eq!(l.sources(W2), ["CH1 13"], "b: only the new source");

    let l = L::new("t21-c");
    l.add(CH1, PNPM);
    let image = l.image_at("appended ledger.jsonl");
    l.drop_item(W1);
    let mut l = image.stopped("t21-c-cut");
    assert!(l.pending_file(PA).exists(), "c: the cut left it");
    l.start();
    assert_eq!(l.items(), want(&[]), "c");
    assert_eq!(l.ledger().len(), 2, "c: {:?}", l.ledger());
    l.settled("c");

    let mut l = L::new("t21-e");
    l.add(CH1, PNPM);
    l.drop_item(W1);
    l.stop();
    std::fs::remove_file(l.home.d().join("ledger.snapshot.json")).expect("the snapshot");
    l.start();
    assert_eq!(l.items(), want(&[]), "e");
    l.settled("e");
}
