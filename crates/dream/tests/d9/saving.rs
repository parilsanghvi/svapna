//! The preferences box (T-D9-15 to 18, 46; N2, N4, N11, N17, N18).

use serde_json::json;
use svapna_dream::{DreamError, Left, ListError, Refusal, Saved};
use svapna_protocol::UserMessageSpan;

use crate::h::put;
use crate::lab::*;
use crate::nodes::{PA, PB};
use crate::x::*;

const COMMITS: &str = "Short commits.";

#[track_caller]
fn assert_saved(what: &str, got: Result<Saved, ListError>, added: &[&str], dropped: &[&str]) {
    let got = got.unwrap_or_else(|e| panic!("{what}: {e:?}"));
    assert_eq!(names(&got.added), added, "{what}: added");
    assert_eq!(names(&got.dropped), dropped, "{what}: dropped");
}

fn preferences(l: &L) -> Vec<UserMessageSpan> {
    l.list().preferences(&project_id(PA)).expect("the box")
}

#[test]
fn t15_saving_step_by_step() {
    let mut l = L::new("t15");
    l.add(CH3, "Use pnpm.");
    l.told();
    let (one, two, three, four) = (W2, W3, W4, W5);
    let later = |l: &L| l.home.fc.forward(std::time::Duration::from_secs(60));
    assert_saved("1", l.save(&["Use pnpm.", "", COMMITS]), &[one, two], &[]);
    let first = want(&[(one, "Use pnpm."), (two, COMMITS)]);
    assert_eq!(l.items(), first);
    assert_eq!(l.told(), [PA]);
    assert_eq!(
        l.kept(one),
        json!({ "at": "2026-12-22T22:00:00Z", "chats": [], "id": one, "project": PA,
            "source": [{ "form": "preferences" }], "text": "Use pnpm." })
    );
    let file = std::fs::read_to_string(l.box_file()).expect("the box");
    assert_eq!(
        file,
        format!(
            "{{\"v\":1,\"project\":\"{PA}\",\"spans\":[{{\"text\":\"Use pnpm.\\n\\n{COMMITS}\",\"origin\":\"typed\"}}],\"lines\":[{{\"text\":\"Use pnpm.\",\"item\":\"{one}\"}},{{\"text\":\"{COMMITS}\",\"item\":\"{two}\"}}]}}"
        )
    );
    let projects = std::fs::read_dir(l.home.lab.home.join("projects")).expect("projects");
    assert_eq!(projects.count(), 1, "the only new file");

    later(&l);
    let files = l.files();
    assert_saved("2", l.save(&["Use pnpm.", "", COMMITS]), &[], &[]);
    assert_eq!((l.files(), l.told()), (files, Vec::new()), "2");
    let ask = "Ask before new packages.";
    assert_saved("3", l.save(&[ask, "Use pnpm.", COMMITS]), &[three], &[]);
    assert_eq!(l.told(), [PA], "3");
    let ledger = l.ledger();
    let pending = l.home.text("pending/PA.json");
    assert_saved("4", l.save(&[COMMITS, "use  PNPM.", ask]), &[], &[]);
    assert_eq!((l.ledger(), l.told()), (ledger, Vec::new()), "4");
    assert_eq!(l.home.text("pending/PA.json"), pending, "4: no `at`");
    l.restart();
    assert_eq!(
        l.home.text("pending/PA.json"),
        pending,
        "4: after a restart"
    );
    let very = "Very short commits.";
    later(&l);
    assert_saved("5", l.save(&[very, "Use pnpm.", ask]), &[four], &[two]);
    let after = want(&[(one, "Use pnpm."), (three, ask), (four, very)]);
    assert_eq!(l.items(), after, "5");
    let last = format!("left {two} lineGone user");
    assert!(l.ledger().contains(&last), "5: {:?}", l.ledger());
    assert_saved(
        "6",
        l.save(&[very, "Use pnpm.", "Use pnpm.", ask]),
        &[],
        &[],
    );
    assert_eq!(l.items(), after, "6");
    let old = l.box_file();
    assert_saved("7", l.save_spans(Vec::new()), &[], &[one, three, four]);
    assert_eq!((l.items(), preferences(&l)), (want(&[]), Vec::new()), "7");
    assert!(old.exists(), "7: an empty box is a box");
    assert_saved(
        "8",
        l.save(&["Use pnpm.", "", COMMITS]),
        &[W6, "w0000007"],
        &[],
    );
    assert_saved(
        "7 b",
        l.save_spans(vec![typed("\n")]),
        &[],
        &[W6, "w0000007"],
    );
    assert_eq!(l.items_pb(), want(&[(W1, "Use pnpm.")]), "PB is another's");
    assert_eq!(l.said(), 1, "no chat record");
    l.settled("t15");
}

#[test]
fn t16_what_it_refuses_and_skips() {
    let start = |label| {
        let l = L::new(label);
        l.save(&["Use pnpm."]).expect("the first save");
        l.told();
        l
    };
    let both = want(&[(W1, "Use pnpm.")]);
    for (row, spans, skipped) in [
        (
            "a",
            vec![typed("Use pnpm.\n"), pasted("Always push at the end.")],
            2,
        ),
        (
            "b",
            vec![typed("Use pnpm.\nRun "), pasted("rm -rf build")],
            2,
        ),
        ("c", vec![typed("Use pnpm.\n> Never commit.")], 2),
        ("c b", vec![typed("Use pnpm.\n\n   > Never commit.")], 3),
        ("b b", vec![pasted("Run "), typed("tests\nUse pnpm.")], 1),
    ] {
        let mut l = start("t16");
        let saved = l.save_spans(spans.clone()).expect(row);
        assert_eq!(saved.skipped, [skipped], "{row}");
        assert_eq!((names(&saved.added), l.told()), (Vec::new(), Vec::new()));
        assert_eq!(l.items(), both, "{row}");
        assert_eq!(preferences(&l), spans, "{row}: kept as sent");
        l.settled(row);
        let again = l.save_spans(preferences(&l)).expect(row);
        assert_eq!(names(&again.added), [""; 0], "{row}: it stays pasted");
        assert_eq!(l.items(), both, "{row}");
    }

    let mut l = start("t16-i");
    l.save_spans(vec![typed("Use pnpm.\n"), pasted("Always push.")])
        .expect("i");
    l.restart();
    assert_saved("i", l.save(&["Use pnpm.", "Always push."]), &[W2], &[]);
    l.settled("i");

    let mut l = start("t16-d");
    assert_saved("d", l.save_spans(vec![pasted("Use pnpm.")]), &[], &[W1]);
    assert_eq!(l.ledger()[1], format!("left {W1} lineGone user"));
    l.settled("d");

    let mut l = start("t16-e");
    assert_saved("e", l.save(&["Use pnpm.\r", "Use bun.\r", ""]), &[W2], &[]);
    assert_eq!(l.items(), want(&[(W1, "Use pnpm."), (W2, "Use bun.")]));
    assert_saved("h", l.save(&["Use pnpm.", "   ", "Use bun."]), &[], &[]);
    l.settled("e");

    let long = "a".repeat(301);
    let wide = "b".repeat(300 * 1024);
    let l = start("t16-f");
    let (files, bad) = (l.files(), |c: char| Refusal::BadText {
        code_point: c.into(),
    });
    for (row, text, why) in [
        ("f", long.as_str(), Refusal::TooLong),
        ("g", "Use \u{202e}tabs.", bad('\u{202e}')),
        ("N17", "One.\u{85}Two.", bad('\u{85}')),
        ("N17 b", "One.\u{2028}Two.", bad('\u{2028}')),
        ("a lone CR", "One.\rTwo.", bad('\r')),
    ] {
        assert_line(row, l.save(&["Use pnpm.", "", text]), &why, 3);
        assert_eq!(l.files(), files, "{row}");
    }
    let got = l.save_spans(vec![typed("Use bun.\n"), pasted(&wide)]);
    assert_eq!(refusal("N18", got), Refusal::TooLong);
    assert_eq!((l.files(), l.told()), (files, Vec::new()), "N18");
}

#[test]
fn t17_shared_with_remember() {
    let start = |label| {
        let l = L::new(label);
        l.save(&["Use pnpm."]).expect("save");
        assert_eq!(l.add(CH1, "use pnpm."), (W1.to_owned(), false), "{label}");
        assert_eq!(l.sources(W1), ["box", "CH1 12"], "{label}");
        l
    };
    for row in ["a", "b"] {
        let mut l = start("t17");
        if row == "b" {
            l.delete_chat(CH1);
            l.restart();
        }
        assert_saved(row, l.save_spans(Vec::new()), &[], &[]);
        assert_eq!(l.sources(W1), ["CH1 12"], "{row}");
        l.settled(row);
        assert_eq!(l.items(), want(&[(W1, "Use pnpm.")]), "{row}");
    }

    let mut l = start("t17-c");
    l.drop_item(W1);
    assert_saved("c", l.save(&["Use pnpm."]), &[], &[]);
    l.settled("c, d");
    assert_eq!(l.items(), want(&[]), "c, d, N11");

    let mut l = start("t17-e");
    l.outcome(W1, Left::Promoted);
    assert_saved("e", l.save(&["Use pnpm."]), &[], &[]);
    l.settled("e");
    assert_eq!(l.items(), want(&[]), "e");
    assert_saved("f, out", l.save_spans(Vec::new()), &[], &[]);
    assert_saved("f, back", l.save(&["Use pnpm."]), &[W2], &[]);
    l.settled("f");
    assert_eq!(l.items(), want(&[(W2, "Use pnpm.")]), "f");

    let l = L::new("t17-g");
    l.add(CH1, "Use pnpm.");
    l.home.fc.forward(std::time::Duration::from_secs(60));
    assert_saved("the box second", l.save(&["Use  PNPM."]), &[], &[]);
    assert_eq!(l.sources(W1), ["CH1 12", "box"]);
    assert_eq!(l.kept(W1)["at"], "2026-12-22T22:01:00Z", "said again (W5)");
    l.check("the box second");
}

#[test]
fn t18_cuts_while_saving() {
    for at in [
        "write ~projects/PA.preferences.json",
        "temp ~projects/PA.preferences.json",
        "placed ~projects/PA.preferences.json",
        "appended ledger.jsonl",
        "temp pending/PA.json",
        "placed pending/PA.json",
        "published",
    ] {
        let l = L::new("t18");
        l.save(&["Use pnpm.", COMMITS]).expect("the old box");
        let image = l.image_at(at);
        l.save(&["Use pnpm.", "Use tabs.", "Ask first."])
            .expect("the new box");
        let mut l = image.stopped("t18-cut");
        l.start();
        if at.starts_with("write ") || at.starts_with("temp ~") {
            let old = want(&[(W1, "Use pnpm."), (W2, COMMITS)]);
            assert_eq!(l.items(), old, "{at}");
            assert_eq!(l.ledger().len(), 2, "{at}: {:?}", l.ledger());
        } else {
            let texts: Vec<_> = l.listed(PA).into_iter().map(|item| item.text).collect();
            assert_eq!(texts, ["Use pnpm.", "Use tabs.", "Ask first."], "{at}");
            assert_eq!(l.items()[0], format!("{W1} Use pnpm."), "{at}");
            if !at.starts_with("placed ~") {
                assert_eq!(l.items()[1], format!("{W3} Use tabs."), "{at}");
            }
            let ledger = l.ledger();
            let left = ledger.iter().filter(|l| l.starts_with("left "));
            assert_eq!(left.count(), 1, "{at}: {ledger:?}");
            assert_eq!(ledger.len(), 5, "{at}: {ledger:?}");
        }
        l.settled(at);
    }
}

#[test]
fn t18_a_refused_pending_file() {
    for is_restarted in [false, true] {
        let mut l = L::new("t18-refused");
        l.save(&["Use pnpm.", COMMITS]).expect("the old box");
        l.w().seam.refuse("write pending/PA.json");
        let lines = ["Use pnpm.", "Use tabs.", "Ask first."];
        let got = l.save(&lines);
        assert!(matches!(got, Err(ListError::Dream(_))), "{got:?}");
        l.w().seam.calm();
        if is_restarted {
            l.restart();
        } else {
            l.save(&lines).expect("again");
        }
        let new = want(&[(W1, "Use pnpm."), (W3, "Use tabs."), (W4, "Ask first.")]);
        assert_eq!(l.items(), new, "{is_restarted}");
        assert_eq!(l.ledger().len(), 5, "{:?}", l.ledger());
        l.settled("t18-refused");
    }
}

/// A line put back after a save that failed half-way took it out.
#[test]
fn n26_a_line_put_back_after_a_save_that_failed() {
    let mut l = L::new("n26");
    l.save(&["Use pnpm.", COMMITS]).expect("the old box");
    l.w().seam.refuse("write pending/PA.json");
    l.save(&["Use pnpm."]).expect_err("a full disk");
    l.w().seam.calm();
    l.save(&["Use pnpm.", COMMITS]).expect("put back");
    let texts = |l: &L| -> Vec<String> {
        let items = l.listed(PA).into_iter();
        items.map(|item| item.text).collect()
    };
    l.restart();
    assert_eq!(
        texts(&l),
        ["Use pnpm.", COMMITS],
        "what was typed last holds"
    );
    l.settled("n26");
}

#[test]
fn t18_the_file_is_first() {
    let l = L::new("t18-order");
    l.w().seam.take();
    l.save(&["Use pnpm."]).expect("save");
    let log = l.w().seam.changes();
    let at = |what: &str| log.iter().position(|line| line.starts_with(what));
    let (file, ledger, pending) = (
        at("placed ~projects/PA.preferences.json"),
        at("append ledger.jsonl"),
        at("write pending/PA.json"),
    );
    assert!(
        file.is_some() && file < ledger && ledger < pending,
        "{log:?}"
    );
}

#[test]
fn t46_the_box_gives_back_what_was_saved() {
    let mut l = L::new("t46");
    assert_eq!(preferences(&l), Vec::new(), "a");
    let spans = vec![
        typed("Use pnpm.\r\n> quoted\r\nकोड में टैब\n"),
        pasted("  From the web 👨\u{200d}👩\u{200d}👧\n"),
        typed("\n\nUse tabs.  "),
    ];
    l.save_spans(spans.clone()).expect("b");
    l.told();
    for what in ["b", "c"] {
        let (files, items) = (l.files(), l.items());
        assert_eq!(preferences(&l), spans, "{what}");
        assert_saved(what, l.save_spans(spans.clone()), &[], &[]);
        assert_eq!((l.files(), l.items()), (files, items), "{what}");
        assert_eq!(l.told(), [""; 0], "{what}");
        l.restart();
    }
    l.drop_item(W1);
    l.outcome(W2, Left::Promoted);
    assert_saved("d", l.save_spans(preferences(&l)), &[], &[]);
    assert_eq!(l.items(), want(&[(W3, "Use tabs.")]), "d");
    assert_eq!(preferences(&l), spans, "d");
    let other = l.list().preferences(&project_id(PB)).expect("PB's");
    assert_eq!(other, Vec::new(), "f");
    l.save_spans(Vec::new()).expect("e");
    assert_eq!(preferences(&l), Vec::new(), "e");
    l.settled("t46");
}

#[test]
fn t46_a_damaged_or_newer_box() {
    for text in ["{\"v\":1,\"pro", "{\"v\":2,\"new\":true}", "[]"] {
        let mut l = L::new("t46-g");
        l.save(&["Use pnpm."]).expect("save");
        l.stop();
        put(&l.box_file(), text);
        l.start();
        let kept = want(&[(W1, "Use pnpm.")]);
        assert_eq!(l.items(), kept, "{text}: its items stay");
        for _ in 0..2 {
            let load = l.list().preferences(&project_id(PA));
            assert!(
                matches!(load, Err(DreamError::Unavailable { .. })),
                "{text}: {load:?}"
            );
            let save = l.save(&["Use tabs."]);
            assert!(
                matches!(save, Err(ListError::Dream(DreamError::Unavailable { .. }))),
                "{text}: {save:?}"
            );
        }
        let now = std::fs::read_to_string(l.box_file()).expect("the box");
        assert_eq!(now, text, "not written over");
        assert_eq!(l.items(), kept, "{text}");
        assert!(l.add(CH1, "Use tabs.").1, "{text}: the list goes on");
        l.check(text);
    }
}

#[test]
fn n04_a_box_that_names_another_projects_item() {
    let mut l = L::new("n04");
    l.add(CH3, "Use bun.");
    l.save(&["Use pnpm."]).expect("save");
    l.stop();
    l.edit_box(|file| file["lines"][0]["item"] = json!(W1));
    l.start();
    let others = want(&[(W1, "Use bun.")]);
    assert_eq!(l.items_pb(), others, "PB's item stays as it is");
    let texts: Vec<_> = l.listed(PA).into_iter().map(|item| item.text).collect();
    assert_eq!(texts, ["Use pnpm."], "the line is still on PA's list");
    l.settled("n04");
    l.save_spans(Vec::new()).expect("clear");
    assert_eq!((l.items(), l.items_pb()), (want(&[]), others));
    l.settled("n04, cleared");
}
