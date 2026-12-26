//! "Undo last night" over the pipe (T-D10a-29 to 34).

use serde_json::{Value, json};
use svapna_memory::DeleteReason;

use crate::cast::*;
use crate::n::*;
use crate::nodes::PA;
use crate::x::*;

/// The undo of this run at this commit.
fn of(run: &str, base: &str) -> Value {
    json!({ "run": run, "base": base })
}

fn why(stays: &Value, node: &str) -> Value {
    let mut all = stays.as_array().expect("a list").iter();
    let one = all.find(|one| one["id"] == node);
    one.unwrap_or_else(|| panic!("no {node}: {stays}"))["why"].clone()
}

/// T-D10a-30, and the golden message of T-D10a-31.
#[tokio::test(flavor = "multi_thread")]
async fn t30_a_night_with_every_row() {
    let (mut s, run) = Story::full("t30").await;
    let parent = format!("{}^", s.live());
    let old = s.dd.lab().hg(&[
        "show",
        &format!("{parent}:{}", crate::build::full(&live(FADE))),
    ]);
    for gone in [NEW, WAIT, HOLD] {
        let at = if gone == NEW { live(gone) } else { bench(gone) };
        assert!(s.text(&at).is_some(), "{gone}");
    }
    assert_eq!(s.reason(FADE), "reason = [\"faded\"]");
    assert!(s.items("pending").contains_key(ITEM));
    let note =
        s.dd.home()
            .join("dreams")
            .join("runs")
            .join(&run)
            .join("note.json");
    std::fs::remove_file(note).expect("the note");

    let before = s.snap();
    let shown = s.preview().await;
    assert_eq!(shown, s.preview().await);
    assert_eq!(s.snap(), before, "a preview changes nothing");
    assert_eq!(
        (&shown["run"], &shown["base"]),
        (&json!(run), &json!(s.live()))
    );
    let sorted = |list: &Value| {
        let mut all: Vec<String> = ids(list).into_iter().map(str::to_owned).collect();
        all.sort();
        all
    };
    assert_eq!(sorted(&shown["goes"]), [WAIT, NEW, HOLD], "{shown}");
    let back = json!([{ "id": FADE, "title": "Short branch names" }]);
    assert_eq!(shown["back"], back);
    assert_eq!(sorted(&shown["stays"]), [KID, PTR, ROOTP], "{shown}");
    let stays = [(PTR, "hidden"), (ROOTP, "moved"), (KID, "moved")];
    for (node, word) in stays {
        assert_eq!(why(&shown["stays"], node), word, "{node}");
    }

    let (hidden, tests) = (s.text(&bench(PTR)), s.text(&live(TESTS)));
    let params = of(&run, &s.live());
    let done = ok(&mut s.dd.a, "dream.undo", params).await;
    assert_eq!(done, json!({ "commit": s.live() }));
    for node in [NEW, WAIT, HOLD] {
        assert_eq!(s.reason(node), "reason = [\"undone\"]", "{node}");
        let stone = s.text(&stone(node)).expect("a tombstone");
        for key in ["v = 2", "title = ", "summary = ", "kind = "] {
            assert!(stone.contains(key), "{key}: {stone}");
        }
        assert!(s.text(&live(node)).is_none() && s.text(&bench(node)).is_none());
    }
    let now = s.text(&live(FADE)).expect("FADE");
    assert_eq!(now.trim_end(), old.trim_end(), "byte for byte");
    assert!(s.text(&stone(FADE)).is_none());
    let files = s.files();
    let opens = |at: &str| -> Vec<String> {
        let links = files.node(at).links.into_iter();
        links.map(|link| link.to.to_string()).collect()
    };
    assert_eq!(opens(&live(IDX)).last().map(String::as_str), Some(FADE));
    assert!(opens(&live(IDX)).iter().any(|to| to == KID));
    assert_eq!(opens(&live(FADE)), [KID]);
    assert!(opens(&live(PIDX)).iter().any(|to| to == ROOTP));
    assert!(!opens("PA/root").iter().any(|to| to == ROOTP));
    assert_eq!((s.text(&bench(PTR)), s.text(&live(TESTS))), (hidden, tests));

    let message = format!(
        "svapna memory: undo\n\nSvapna-Actor: user\nSvapna-Action: undo\nSvapna-Undo-Run: {run}\nSvapna-Project: {PA}\n{}",
        [WAIT, IDX, FADE, NEW, HOLD]
            .map(|node| format!("Svapna-Node: {node}"))
            .join("\n")
    );
    assert_eq!(s.message(), message, "T-D10a-31");

    let key = |line: &Value| line["key"].as_str().expect("a key").to_owned();
    let by_undo: Vec<Value> = ledger(s.dd.home())
        .into_iter()
        .filter(|line| key(line).ends_with(&format!(":undo:{run}")))
        .collect();
    assert_eq!(by_undo.len(), 2, "{by_undo:?}");
    assert!(by_undo.iter().all(|line| line["by"] == "user"));
    let set = s.events("scoreSet");
    let set = set
        .iter()
        .find(|line| key(line) == format!("scoreSet:{FADE}:undo:{run}"));
    assert_eq!(set.expect("FADE's score")["event"]["value"], 50_000);
    let ended = s.events("bench");
    let ended = ended
        .iter()
        .find(|line| key(line) == format!("bench:{FADE}:undo:{run}"));
    assert_eq!(ended.expect("FADE's bench")["event"]["state"], "none");
    let undone = s.events("undone");
    assert_eq!(undone.len(), 1);
    assert_eq!(
        (&undone[0]["key"], &undone[0]["by"]),
        (&json!(format!("undone:{run}")), &json!("user"))
    );
    let left = s.events("pendingLeft");
    assert_eq!(
        (
            left.len(),
            &left[0]["event"]["item"],
            &left[0]["event"]["why"]
        ),
        (1, &json!(ITEM), &json!("undone"))
    );
    assert!(s.items("pending").is_empty());
    let kept = s.items("candidates");
    assert!(
        !kept.contains_key(WAIT) && !kept.contains_key(HOLD),
        "{kept:?}"
    );

    s.night(26).await;
    assert!(s.text(&live(FADE)).is_some(), "the next dream leaves it");
    s.dd.stop().await;
}

/// T-D10a-29 a to c, e, f, k and l.
#[tokio::test(flavor = "multi_thread")]
async fn t29_which_night() {
    let mut s = Story::new("t29k").await;
    let none = json!({ "none": "nothingToUndo" });
    assert_eq!(s.preview().await, none, "k");
    let base = s.live();
    let unknown = refused(
        &mut s.dd.a,
        "dream.undo",
        of("01a2ae09-af40-7301-a8c6-2916f13f44fb", &base),
    )
    .await;
    assert_eq!(unknown["reason"], "unknownRun", "l");
    s.plan(25, |deal| deal.promote("PA/pnpm0001", &new_record()));
    let third = s.night(25).await;
    s.dd.to("26 08:00").await;
    assert_eq!(ids(&s.preview().await["goes"]), [NEW], "a");

    s.plan(26, |deal| {
        deal.learn(
            "PA/tests001",
            &[typed(crate::home::CH2, 9, "MARK-T2 snapshots again")],
        );
        deal.score(TESTS, -500);
    });
    let fourth = s.night(26).await;
    assert_eq!(s.preview().await["run"], json!(third), "b");
    s.night(27).await;
    s.dd.to("28 08:00").await;
    assert_eq!(s.preview().await["run"], json!(third), "c");
    let base = s.live();
    let wrong_night = refused(&mut s.dd.a, "dream.undo", of(&fourth, &base)).await;
    assert_eq!(wrong_night["reason"], "notNewest");

    s.plan(28, |deal| {
        deal.bench(
            "PA/cmmt0001",
            wait_file(),
            &wait_record(),
            &[wait_said()],
            3,
        );
    });
    let later = s.night(28).await;
    let before = s.snap();
    let shown = s.preview().await;
    assert_eq!(
        (&shown["run"], ids(&shown["goes"])),
        (&json!(later), vec![WAIT]),
        "e"
    );
    let base = s.live();
    let old = refused(&mut s.dd.a, "dream.undo", of(&third, &base)).await;
    assert_eq!(old["reason"], "notNewest", "e");
    assert_eq!(s.snap(), before, "a refusal writes nothing");
    s.undo().await;
    let before = s.snap();
    let base = s.live();
    let old = refused(&mut s.dd.a, "dream.undo", of(&third, &base)).await;
    assert_eq!(old["reason"], "notNewest", "f");
    assert_eq!(s.preview().await, json!({ "none": "alreadyUndone" }), "f");
    assert_eq!(s.snap(), before);
    s.dd.stop().await;
}

/// T-D10a-29 d, g, h and j.
#[tokio::test(flavor = "multi_thread")]
async fn t29_for_how_long() {
    for (row, now, want) in [
        ("g", "31 23:59", None),
        ("h", "31 23:59", Some("tooOld")),
        ("j", "23 12:00", None),
    ] {
        let mut s = Setup::base().on("t29t", "24 21:45").await;
        s.plan(24, |deal| deal.promote("PA/pnpm0001", &new_record()));
        let run = s.night(24).await;
        s.plan(25, |deal| {
            deal.hide("PA/ptrz0001");
            deal.demote("PA/rtpf0001");
        });
        s.night(25).await;
        s.dd.fc.set_wall(now);
        if row == "h" {
            s.dd.fc.advance(std::time::Duration::from_mins(1));
        }
        s.dd.settle().await;
        let before = s.snap();
        match want {
            None => {
                let shown = s.undo().await;
                assert_eq!(
                    (&shown["run"], ids(&shown["goes"])),
                    (&json!(run), vec![NEW]),
                    "{row}"
                );
            }
            Some(word) => {
                assert_eq!(s.preview().await, json!({ "none": word }), "{row}");
                let base = s.live();
                let no = refused(&mut s.dd.a, "dream.undo", of(&run, &base)).await;
                assert_eq!(no["reason"], word, "{row}");
                assert_eq!(s.snap(), before, "{row}");
            }
        }
        s.dd.stop().await;
    }
}

/// T-D10a-32: what the user touched since stays as it is, and the rest of the night is undone.
#[tokio::test(flavor = "multi_thread")]
async fn t32_what_the_user_touched() {
    for row in ["a", "b", "b2", "c", "d", "e", "f", "h", "i"] {
        let (mut s, run) = Story::full("t32").await;
        let mut kept = Some(NEW);
        match row {
            "a" => s.edit(NEW, "body", json!("The user's words.\n")).await,
            "b" => s.pin(NEW, true).await,
            "b2" => {
                s.pin(NEW, true).await;
                s.pin(NEW, false).await;
            }
            "c" => s.relocate(NEW, IDX, TESTS).await,
            "d" => drop(s.create(NEW, "Own one").await),
            "e" => {
                let params = json!({ "id": NEW, "base": s.live() });
                ok(&mut s.dd.a, "dream.reject", params).await;
            }
            "f" => {
                s.restore(FADE, IDX).await;
                s.edit(FADE, "body", json!("The user's words.\n")).await;
                kept = Some(FADE);
            }
            "h" => {
                let params = json!({ "id": HOLD, "base": s.live() });
                ok(&mut s.dd.a, "dream.accept", params).await;
                kept = None;
            }
            _ => {
                s.plan(26, |deal| {
                    let said = typed(crate::home::CH1, 5, "go on 5");
                    deal.learn("PA/pnpm0001", &[said]);
                });
                s.night(26).await;
                kept = None;
            }
        }
        let old = kept.and_then(|node| s.text(&live(node)));
        let shown = s.undo().await;
        assert_eq!(shown["run"], json!(run), "{row}");
        let goes = ids(&shown["goes"]);
        assert!(
            goes.contains(&WAIT) && goes.contains(&HOLD),
            "{row}: {shown}"
        );
        assert_eq!(goes.contains(&NEW), kept != Some(NEW), "{row}: {shown}");
        assert_eq!(
            ids(&shown["back"]).contains(&FADE),
            row != "f",
            "{row}: {shown}"
        );
        if row == "e" {
            assert_eq!(s.reason(NEW), "reason = [\"userRejected\"]", "e");
        } else if let Some(node) = kept {
            assert_eq!(why(&shown["stays"], node), "touched", "{row}: {shown}");
            assert_eq!(s.text(&live(node)), old, "{row}: byte for byte");
        }
        s.dd.stop().await;
    }
}

/// T-D10a-32 k.
#[tokio::test(flavor = "multi_thread")]
async fn t32_all_of_it_touched() {
    let mut s = Story::new("t32k").await;
    s.plan(25, |deal| {
        deal.promote("PA/pnpm0001", &new_record());
        deal.delete("PA/fade0001", DeleteReason::Faded);
    });
    let run = s.night(25).await;
    s.pin(NEW, true).await;
    s.restore(FADE, IDX).await;
    let shown = s.preview().await;
    assert_eq!(
        (ids(&shown["goes"]).len(), ids(&shown["back"]).len()),
        (0, 0)
    );
    let stays = ids(&shown["stays"]);
    assert!(stays.contains(&NEW) && stays.contains(&FADE), "{shown}");
    let before = s.snap();
    let base = s.live();
    let no = refused(&mut s.dd.a, "dream.undo", of(&run, &base)).await;
    assert_eq!(no["reason"], "nothingToUndo");
    assert_eq!(s.snap(), before);
    s.dd.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t34_once_for_what_the_user_saw() {
    let (mut s, run) = Story::full("t34").await;
    let live = s.live();
    let early = s.dd.a.call("dream.undo", of(&run, &live)).await;
    assert_eq!(
        early["error"]["data"]["reason"], "staleBase",
        "no preview yet: {early}"
    );
    wrong(&mut s.dd.a, "dream.undo", json!({ "run": run })).await;

    let shown = s.preview().await;
    let mut s = s.restart().await;
    let late = s.dd.a.call("dream.undo", of(&run, &live)).await;
    assert_eq!(late["error"]["data"]["reason"], "staleBase", "g: {late}");

    s.preview().await;
    s.edit(NEW, "body", json!("The user's words.\n")).await;
    let before = s.snap();
    let stale = s.dd.a.call("dream.undo", of(&run, &live)).await;
    assert_eq!(stale["error"]["data"]["reason"], "staleBase", "e: {stale}");
    assert_eq!(s.snap(), before, "e");
    assert_ne!(s.preview().await, shown);

    let mut b = s.dd.c().await;
    let commits = s.commits();
    let params = of(&run, &s.live());
    let one = s.dd.a.ask("dream.undo", params.clone()).await;
    let two = b.ask("dream.undo", params.clone()).await;
    let both = [s.dd.a.answer(one).await, b.answer(two).await];
    let done = both.iter().filter(|r| r.get("result").is_some()).count();
    let no: Vec<&Value> = both.iter().filter(|r| r.get("error").is_some()).collect();
    assert_eq!(
        (done, no.len(), s.commits()),
        (1, 1, commits + 1),
        "b: {both:?}"
    );
    assert_eq!(no[0]["error"]["data"]["reason"], "alreadyUndone", "b");
    drop(b);
    let again = refused(&mut s.dd.a, "dream.undo", params.clone()).await;
    assert_eq!(again["reason"], "alreadyUndone", "a");

    s.restore(WAIT, IDX).await;
    let again = refused(&mut s.dd.a, "dream.undo", params.clone()).await;
    assert_eq!(again["reason"], "alreadyUndone", "f");
    assert!(s.text(&crate::cast::live(WAIT)).is_some(), "f");
    let mut s = s.restart().await;
    let again = refused(&mut s.dd.a, "dream.undo", params.clone()).await;
    assert_eq!(again["reason"], "alreadyUndone", "c");

    let how = s.how.clone();
    let off = s.dd.stop().await;
    let folder = off.home.lab.home.join("dreams");
    let ledger = std::fs::read_to_string(folder.join("ledger.jsonl")).expect("the ledger");
    let kept = ledger
        .lines()
        .filter(|line| !line.contains("\"kind\":\"undone\""));
    let kept: String = kept.map(|line| format!("{line}\n")).collect();
    std::fs::write(folder.join("ledger.jsonl"), kept).expect("the ledger");
    let _ = std::fs::remove_file(folder.join("ledger.snapshot.json"));
    let mut dd = off.start(&how).await;
    let again = refused(&mut dd.a, "dream.undo", params).await;
    assert_eq!(again["reason"], "alreadyUndone", "d");
    dd.stop().await;
}
