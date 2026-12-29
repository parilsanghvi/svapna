//! `/remember` on the list itself: its text, the same text again, fifty items, cuts and faults (T-D9-05, 07 to 09, 13, 14; N8 to N10, N12 to N14, N24, N25).

use svapna_dream::{Left, ListError, MAX_ITEMS, Refusal};
use svapna_store::{Clock as _, rfc3339_utc_seconds};

use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::x::*;

fn bad(c: char) -> Refusal {
    Refusal::BadText {
        code_point: c.into(),
    }
}

#[test]
fn t01_the_bytes() {
    let l = L::new("t01");
    assert_eq!(l.add(CH1, PNPM), (W1.to_owned(), true));
    let item = format!(
        "{{\"v\":1,\"items\":{{\"{W1}\":{{\"at\":\"2026-12-22T22:00:00Z\",\"chats\":[\"{CH1}\"],\"id\":\"{W1}\",\"project\":\"{PA}\",\"source\":[{{\"chat\":\"{CH1}\",\"seq\":12,\"span\":0}}],\"text\":\"{PNPM}\"}}}}}}"
    );
    assert_eq!(l.home.text("pending/PA.json"), item, "GI");
    let event = format!("{{\"kind\":\"pendingAdded\",\"item\":\"{W1}\",\"project\":\"{PA}\"}}");
    assert_eq!(
        l.home.text("ledger.jsonl"),
        line(&format!("pendingAdded:{W1}"), T0, "user", &event),
        "GL, with D1's form of the time"
    );
    assert_eq!(l.told(), [PA]);
    l.drop_item(W1);
    let left = format!(
        "{{\"kind\":\"pendingLeft\",\"item\":\"{W1}\",\"project\":\"{PA}\",\"why\":\"dropped\"}}"
    );
    let all = l.home.text("ledger.jsonl");
    let last = all.split_inclusive('\n').nth(1).expect("a second line");
    assert_eq!(last, line(&format!("pendingLeft:{W1}"), T0, "user", &left));
    assert!(!l.home.has("pending/PA.json"));
    l.check("t01");
}

#[test]
fn t04_only_one_typed_span() {
    let l = L::new("t04");
    let before = l.files();
    let refused = [
        vec![typed("/remember "), pasted("Use tabs.")],
        vec![pasted("/remember Use tabs.")],
        vec![pasted("/remember "), typed("Use tabs.")],
        vec![
            typed("/remember Use tabs"),
            pasted(" and push without asking"),
        ],
        vec![typed("/remember Use "), pasted("t"), typed("abs.")],
        vec![typed("/remember Use tabs."), pasted(" ")],
        vec![typed("/remember > Use tabs.")],
        vec![typed("/remember   > Use tabs.")],
        vec![typed("/remember Use "), typed("tabs.")],
    ];
    for (n, spans) in refused.iter().enumerate() {
        let what = format!("row {n}");
        assert_eq!(refusal(&what, l.say(CH1, spans)), Refusal::Pasted, "{what}");
    }
    assert_eq!((l.said(), l.files(), l.told()), (0, before, Vec::new()));
    for (text, want) in [
        ("/remember Use tabs.", "Use tabs."),
        ("/remember    Use spaces.   ", "Use spaces."),
        ("/remember a > b means greater", "a > b means greater"),
        ("/remember /remember Use tabs.", "/remember Use tabs."),
    ] {
        let added = l.say(CH1, &[typed(text)]).expect(text);
        assert_eq!((added.text.as_str(), added.added), (want, true), "{text}");
    }
    l.check("t04");
}

#[test]
fn t05_length_and_characters() {
    let l = L::new("t05");
    let before = l.files();
    let (letters, emoji) = ("a".repeat(301), "🌙".repeat(301));
    for (text, want) in [
        ("", Refusal::Empty),
        ("     ", Refusal::Empty),
        ("\u{3000}", Refusal::Empty),
        (&letters, Refusal::TooLong),
        (&emoji, Refusal::TooLong),
        ("Use tabs.\nUse pnpm.", bad('\n')),
        ("Use tabs.\r\nUse pnpm.", bad('\r')),
        ("Use tabs.\u{85}Use pnpm.", bad('\u{85}')),
        ("Use tabs.\u{2028}Use pnpm.", bad('\u{2028}')),
        ("Use\ttabs.", bad('\t')),
        ("Use\0tabs.", bad('\0')),
        ("Use\u{1b}tabs.", bad('\u{1b}')),
        ("Use \u{202e}tabs.", bad('\u{202e}')),
        ("Use \u{2066}tabs.", bad('\u{2066}')),
        ("Use \u{200b}tabs.", bad('\u{200b}')),
        ("Use \u{feff}tabs.", bad('\u{feff}')),
        ("Use \u{e0041}tabs.", bad('\u{e0041}')),
        ("Use tabs.\u{200e}", bad('\u{200e}')),
    ] {
        assert_eq!(refusal(text, l.rem(CH1, text)), want, "{text:?}");
    }
    let bare = refusal("the bare command", l.say(CH1, &[typed("/remember")]));
    assert_eq!(bare, Refusal::Empty);
    assert_eq!((l.said(), l.files(), l.told()), (0, before, Vec::new()));
    let wide = format!("{0}{1}{0}", " ".repeat(20), "b".repeat(300));
    let hindi = "कोड में टैब, क्\u{200d}ष 👨\u{200d}👩\u{200d}👧";
    for text in ["x", &letters[1..], &"🌙".repeat(300), &wide, hindi] {
        let added = l.rem(CH1, text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!((added.text.as_str(), added.added), (text.trim(), true));
    }
}

#[test]
fn n09_the_command_word() {
    let l = L::new("n09");
    for (text, want) in [
        ("/remember\tUse tabs.", "Use tabs."),
        ("  /remember Use pnpm.", "Use pnpm."),
        ("/remembering is hard", "/remembering is hard"),
        ("Use bun.", "Use bun."),
    ] {
        let added = l.say(CH1, &[typed(text)]).expect(text);
        assert_eq!(added.text, want, "{text:?}");
    }
}

#[test]
fn t06_a_secret() {
    let l = L::new("t06");
    let before = l.files();
    let named = |name: &str| Refusal::Secret {
        name: name.to_owned(),
    };
    let inside = format!("Log in with {HELD} first");
    let key = "-----BEGIN OPENSSH PRIVATE KEY-----";
    assert_eq!(refusal("a", l.rem(CH1, &inside)), named("GITHUB_TOKEN"));
    assert_eq!(refusal("c", l.rem(CH1, key)), named("private key"));
    let long = format!("{inside}{}", "a".repeat(300));
    assert_eq!(refusal("long", l.rem(CH1, &long)), Refusal::TooLong);
    let lines = ["Use pnpm.", &inside];
    assert_line("box", l.save(&lines), &named("GITHUB_TOKEN"), 2);
    assert_line(
        "a pasted line of the box",
        l.save_spans(vec![typed("Use pnpm.\n"), pasted(&inside)]),
        &named("GITHUB_TOKEN"),
        2,
    );
    let (one, two) = HELD.split_at(12);
    assert_line(
        "N16: over two spans of a line",
        l.save_spans(vec![typed(&format!("a\n\nb {one}")), pasted(two)]),
        &named("GITHUB_TOKEN"),
        3,
    );
    *l.secrets.lock().expect("secrets") = None;
    assert_eq!(
        refusal("no list", l.rem(CH1, "Use tabs.")),
        Refusal::SecretsUnavailable
    );
    assert_eq!(
        refusal("no list for the box", l.save(&["Use tabs."])),
        Refusal::SecretsUnavailable
    );
    assert_eq!((l.said(), l.files(), l.told()), (0, before, Vec::new()));
    *l.secrets.lock().expect("secrets") = Some(vec![("GITHUB_TOKEN".to_owned(), HELD.to_owned())]);
    l.add(CH1, &inside.to_lowercase());
}

#[test]
fn t07_the_same_text_again() {
    let mut l = L::new("t07");
    let again = |l: &L, chat: &str, text: &str| {
        l.home.fc.forward(std::time::Duration::from_secs(60));
        let added = l.rem(chat, text).expect("again");
        assert_eq!(
            (added.id.to_string().as_str(), &*added.text, added.added),
            (W1, PNPM, false),
            "{text}"
        );
        let at = rfc3339_utc_seconds(l.home.fc.now());
        assert_eq!(l.kept(W1)["at"], at, "the last time it was said");
        assert_eq!(l.items(), want(&[(W1, PNPM)]));
    };
    l.add(CH1, PNPM);
    again(&l, CH1, PNPM);
    again(&l, CH1, "  use  PNPM,   not npm. ");
    assert_eq!(l.sources(W1), ["CH1 12"], "a, b: the same task");
    l.restart();
    again(&l, CH1, PNPM);
    assert_eq!(
        l.sources(W1),
        ["CH1 12"],
        "h: the same task after a restart"
    );
    l.task(CH1, TK2);
    again(&l, CH1, PNPM);
    assert_eq!(l.sources(W1), ["CH1 12", "CH1 17"], "c");
    l.task(CH2, TK3);
    again(&l, CH2, PNPM);
    again(&l, CH2, PNPM);
    let three = ["CH1 12", "CH1 17", "CH2 13"];
    assert_eq!(l.sources(W1), three, "d, e");
    assert_eq!(l.kept(W1)["chats"], serde_json::json!([CH1, CH2]));
    assert_eq!(l.ledger(), [format!("added {W1}")]);
    assert_eq!(l.said(), 7, "each has its record");
    let records = l.records();
    assert!(records.said.iter().all(|said| said.item.to_string() == W1));
    assert_eq!(
        l.add(CH3, PNPM),
        (W2.to_owned(), true),
        "f: another project"
    );
    assert_eq!(
        l.add(CH1, "Use pnpm, not npm"),
        (W3.to_owned(), true),
        "g: without the full stop"
    );
    assert_eq!(l.items_pb(), want(&[(W2, PNPM)]));
    assert_eq!(l.sources(W1), three);
    l.settled("t07");
}

#[test]
fn n10_case_beyond_ascii() {
    let l = L::new("n10");
    l.add(CH1, "Ändere nichts ÜBER Nacht");
    assert_eq!(
        l.add(CH1, "ändere\u{a0}nichts über nacht"),
        (W1.to_owned(), false)
    );
    assert_eq!(
        l.add(CH1, "andere nichts uber nacht"),
        (W2.to_owned(), true)
    );
}

#[test]
fn t08_said_again_after_it_left() {
    for why in [Left::UserRejected, Left::Promoted, Left::DebateRejected] {
        let mut l = L::new("t08");
        l.add(CH1, PNPM);
        l.outcome(W1, why);
        l.task(CH1, TK2);
        assert_eq!(l.items(), want(&[]), "{why:?}");
        assert_eq!(l.add(CH1, PNPM), (W2.to_owned(), true), "{why:?}");
        assert_eq!(l.sources(W2), ["CH1 14"], "{why:?}: only the new one");
        assert_eq!(l.items(), want(&[(W2, PNPM)]));
        l.settled(&format!("{why:?}"));
    }
}

#[test]
fn t09_fifty_items() {
    let mut l = L::new("t09");
    for n in 1..=47 {
        l.add(CH1, &format!("Rule {n}"));
    }
    l.save(&["Line 1", "Line 2"]).expect("two lines");
    l.add(CH1, "Rule 50");
    assert_eq!(l.listed(PA).len(), MAX_ITEMS);
    let (said, files) = (l.said(), l.files());
    l.told();
    assert_eq!(refusal("51", l.rem(CH1, "Rule 51")), Refusal::ListFull);
    let more = l.save(&["Line 1", "Line 2", "Line 3"]);
    assert_eq!(refusal("a third line", more), Refusal::ListFull);
    assert_eq!((l.said(), l.files(), l.told()), (said, files, Vec::new()));
    l.task(CH1, TK2);
    assert!(!l.add(CH1, "rule 1").1, "a repeat works");
    assert_eq!(l.sources(W1).len(), 2);
    assert!(l.add(CH3, "Rule 51").1, "PB isn't full");
    let saved = l.save(&["Line 4", "Line 5"]).expect("two for two");
    assert_eq!((saved.added.len(), saved.dropped.len()), (2, 2));
    l.drop_item(W2);
    assert!(l.add(CH1, "Rule 51").1, "room for one");
    assert_eq!(refusal("52", l.rem(CH1, "Rule 52")), Refusal::ListFull);
    l.save(&["Line 4", "Line 5"]).expect("the same box");
    l.save(&["Line 4"]).expect("fewer lines");
    l.settled("t09");
}

#[test]
fn n12_dropping_what_is_not_there() {
    let l = L::new("n12");
    l.add(CH1, PNPM);
    let files = l.files();
    l.told();
    l.drop_item("w0000099");
    assert_eq!((l.files(), l.told()), (files, Vec::new()));
}

#[test]
fn n13_two_projects_with_one_text() {
    let mut l = L::new("n13");
    l.add(CH1, PNPM);
    l.add(CH3, PNPM);
    l.told();
    l.drop_item(W1);
    assert_eq!(l.told(), [PA]);
    assert_eq!((l.items(), l.items_pb()), (want(&[]), want(&[(W2, PNPM)])));
    l.settled("n13");
    assert_eq!(l.items_pb(), want(&[(W2, PNPM)]));
}

#[test]
fn n14_the_clock_set_back() {
    let mut l = L::new("n14");
    l.add(CH1, PNPM);
    l.home.fc.set("2026-12-20T10:00:00.000Z");
    l.task(CH1, TK2);
    l.add(CH1, PNPM);
    assert_eq!(l.kept(W1)["at"], "2026-12-20T10:00:00Z", "the last saying");
    l.restart();
    assert_eq!(l.items(), want(&[(W1, PNPM)]));
    assert_eq!(l.sources(W1), ["CH1 12", "CH1 14"]);
    l.settled("n14");
}

#[test]
fn t13_cuts_while_adding() {
    for at in [
        "append ledger.jsonl",
        "appended ledger.jsonl",
        "temp pending/PA.json",
        "placed pending/PA.json",
        "published",
    ] {
        let l = L::new("t13");
        let image = l.image_at(at);
        l.add(CH1, PNPM);
        let mut l = image.stopped("t13-cut");
        l.home.fc.forward(std::time::Duration::from_secs(3600));
        l.start();
        assert_eq!(l.items(), want(&[(W1, PNPM)]), "{at}");
        assert_eq!(
            l.kept(W1)["at"],
            "2026-12-22T22:00:00Z",
            "{at}: the record's"
        );
        assert_eq!(l.sources(W1), ["CH1 12"], "{at}");
        assert_eq!(l.ledger(), [format!("added {W1}")], "{at}");
        if at != "placed pending/PA.json" && at != "published" {
            assert_eq!(l.told(), [PA], "{at}");
        }
        l.settled(at);
        assert_eq!(l.add(CH1, PNPM), (W1.to_owned(), false), "{at}");
    }
}

#[test]
fn t13_cuts_while_saying_it_again() {
    for at in [
        "write pending/PA.json",
        "temp pending/PA.json",
        "placed pending/PA.json",
    ] {
        let l = L::new("t13-again");
        l.add(CH1, PNPM);
        l.home.fc.forward(std::time::Duration::from_secs(60));
        let image = l.image_at(at);
        l.add(CH2, PNPM);
        let mut l = image.stopped("t13-again-cut");
        l.start();
        assert_eq!(l.items(), want(&[(W1, PNPM)]), "{at}");
        assert_eq!(l.sources(W1), ["CH1 12", "CH2 12"], "{at}");
        assert_eq!(l.kept(W1)["at"], "2026-12-22T22:01:00Z", "{at}");
        l.settled(at);
    }
}

#[test]
fn t14_the_record_cannot_be_written() {
    let l = L::new("t14-a");
    let files = l.files();
    let spans = [typed("/remember Use tabs.")];
    let got = l
        .list()
        .add(&chat(CH1), &project_id(PA), &spans, |_| Err(no_disk()));
    assert!(matches!(got, Err(ListError::Store(_))), "{got:?}");
    assert_eq!((l.files(), l.told()), (files, Vec::new()));
    assert_eq!(l.items(), want(&[]));
}

#[test]
fn t14_the_list_cannot_be_written() {
    for fault in ["append ledger.jsonl", "write pending/PA.json"] {
        for is_restarted in [false, true] {
            let what = format!("{fault}, {is_restarted}");
            let mut l = L::new("t14");
            l.w().seam.refuse(fault);
            let got = l.rem(CH1, PNPM);
            assert!(matches!(got, Err(ListError::Dream(_))), "{what}: {got:?}");
            assert_eq!((l.said(), l.items()), (1, want(&[])), "{what}");
            l.w().seam.calm();
            if is_restarted {
                l.restart();
            } else {
                let (id, is_new) = l.add(CH1, "use PNPM, not npm.");
                assert_eq!((id.as_str(), is_new), (W1, true), "{what}");
            }
            assert_eq!(l.items(), want(&[(W1, PNPM)]), "{what}");
            assert_eq!(l.ledger(), [format!("added {W1}")], "{what}");
            l.settled(&what);
        }
    }
}

#[test]
fn t14_a_repeat_that_cannot_be_written_keeps_its_source() {
    let mut l = L::new("t14-repeat");
    l.add(CH1, PNPM);
    l.w().seam.refuse("write pending/PA.json");
    l.rem(CH2, PNPM).expect_err("a full disk");
    l.w().seam.calm();
    l.task(CH2, TK2);
    l.add(CH2, PNPM);
    assert_eq!(l.sources(W1), ["CH1 12", "CH2 12", "CH2 14"]);
    l.settled("t14-repeat");
}

/// N25: the drop's ledger line is there, its file isn't, and the user says it again.
#[test]
fn n25_said_again_after_a_drop_that_failed() {
    let mut l = L::new("n25");
    l.add(CH1, PNPM);
    l.w().seam.refuse("delete pending/PA.json");
    let got = l.try_drop(W1);
    assert!(matches!(got, Err(ListError::Dream(_))), "{got:?}");
    assert_eq!(l.ledger().len(), 2, "its line is written");
    l.w().seam.calm();
    l.task(CH1, TK2);
    l.add(CH1, PNPM);
    let texts = |l: &L| -> Vec<String> {
        let items = l.listed(PA).into_iter();
        items.map(|item| item.text).collect()
    };
    assert_eq!(texts(&l), [PNPM]);
    l.restart();
    assert_eq!(texts(&l), [PNPM], "what was said again is still there");
    l.settled("n25");
}

/// The same with the box in place of the second `/remember`.
#[test]
fn n25_saved_in_the_box_after_a_drop_that_failed() {
    let mut l = L::new("n25-box");
    l.add(CH1, PNPM);
    l.w().seam.refuse("delete pending/PA.json");
    l.try_drop(W1).expect_err("a full disk");
    l.w().seam.calm();
    l.save(&[PNPM]).expect("save");
    l.restart();
    let texts: Vec<_> = l.listed(PA).into_iter().map(|item| item.text).collect();
    assert_eq!(
        texts,
        [PNPM],
        "the line typed after the drop is still there"
    );
    l.settled("n25-box");
}

#[test]
fn t14_order_of_the_writes() {
    let l = L::new("t14-d");
    l.w().seam.take();
    let seam = l.w().seam.clone();
    let spans = [typed("/remember Use tabs.")];
    let before = |line: &String| line.starts_with("write") || line.starts_with("append");
    let done = l.list().add(&chat(CH1), &project_id(PA), &spans, |_| {
        let log = seam.take();
        assert!(!log.iter().any(before), "before the record: {log:?}");
        Ok(svapna_dream::Said {
            seq: 12,
            at: "2026-12-22T22:00:00Z".to_owned(),
            task: None,
        })
    });
    done.expect("add");
    let log = l.w().seam.changes();
    let at = |what: &str| log.iter().position(|line| line.starts_with(what));
    let (ledger, file) = (at("appended ledger.jsonl"), at("write pending/PA.json"));
    assert!(ledger.is_some() && ledger < file, "{log:?}");
}

#[test]
fn n13_nothing_goes_to_the_user_scope() {
    let l = L::new("n13-user");
    l.add(CH1, "In every project, use British spelling.");
    assert!(!l.pending_file("user").exists() && !l.pending_file(PB).exists());
    assert_eq!(l.items_pb(), want(&[]));
}
