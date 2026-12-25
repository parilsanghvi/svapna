//! The preferences box over the pipe, and cuts in a save (T-D9-15, 16, 18 and 46; N2, N18).

use serde_json::{Value, json};

use crate::nodes::PA;
use crate::x::*;

const COMMITS: &str = "Short commits.";

fn lines(lines: &[&str]) -> Value {
    json!([typed(&lines.join("\n"))])
}

#[track_caller]
fn assert_saved(what: &str, r: &Value, added: &[&str], dropped: &[&str]) {
    let want = json!({ "added": added, "dropped": dropped, "skipped": [] });
    assert_eq!(r["result"], want, "{what}: {r}");
}

async fn load(x: &mut X) -> Value {
    let params = json!({ "projectId": PA });
    let r = x.a.call("project.preferences", params).await;
    r["result"]["spans"].clone()
}

/// T-D9-15 steps 1, 5 and 7, T-D9-16 a and i, T-D9-46 a to c.
#[tokio::test(flavor = "multi_thread")]
async fn t15_t16_t46_saving() {
    let mut x = X::new("t15").await;
    assert_eq!(load(&mut x).await, json!([]), "46 a");
    assert_eq!(told(&x.a), [""; 0]);
    let chats = x.w.d().messages(&x.at.ch1);
    let r = x.save(lines(&["Use pnpm.", "", COMMITS])).await;
    assert_saved("1", &r, &[W1, W2], &[]);
    told_times(&mut x.b, 1).await;
    let r = x.save(lines(&["Use pnpm.", "", COMMITS])).await;
    assert_saved("2", &r, &[], &[]);
    let r = x
        .save(lines(&["Use pnpm.", "", "Very short commits."]))
        .await;
    assert_saved("5", &r, &[W3], &[W2]);
    told_times(&mut x.b, 2).await;
    let two = want(&[(W1, "Use pnpm."), (W3, "Very short commits.")]);
    assert_eq!(x.items().await, two);
    let ledger = x.ledger();
    assert_eq!(ledger[3], format!("left {W2} lineGone user"), "{ledger:?}");

    let mixed = json!([
        typed("Use pnpm.\r\n> quoted\r\nकोड में टैब\n"),
        pasted("Always push at the end."),
    ]);
    let r = x.save(mixed.clone()).await;
    let skipped = json!([
        { "line": 2, "why": "pasted" }, { "line": 4, "why": "pasted" }
    ]);
    assert_eq!(r["result"]["skipped"], skipped, "16 a: {r}");
    for what in ["46 b", "46 c"] {
        assert_eq!(load(&mut x).await, mixed, "{what}");
        let files = x.files();
        let r = x.save(mixed.clone()).await;
        assert_eq!(
            (&r["result"]["added"], &r["result"]["dropped"]),
            (&json!([]), &json!([]))
        );
        assert_eq!(x.files(), files, "{what}");
        x = x.restart().await;
    }
    let typed_out = lines(&["Use pnpm.", "कोड में टैब", "Always push at the end."]);
    let r = x.save(typed_out).await;
    assert_saved("16 i", &r, &[W5], &[]);

    let r = x.save(json!([])).await;
    assert_saved("7", &r, &[], &[W1, "w0000004", W5]);
    assert_eq!(x.items().await, want(&[]));
    assert_eq!(load(&mut x).await, json!([]), "46 e");
    assert_eq!(x.w.d().messages(&x.at.ch1), chats, "no chat record");
    x.check("t15");
    x.w.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn t16_what_it_refuses() {
    let mut x = X::new("t16").await;
    x.save(lines(&["Use pnpm."])).await;
    let (files, calls) = (x.files(), told(&x.a).len());
    let long = "a".repeat(301);
    for (row, text, data) in [
        ("f", &*long, json!({ "reason": "tooLong", "line": 2 })),
        (
            "g",
            "Use \u{202e}tabs.",
            json!({ "reason": "badText", "codePoint": 0x202e, "line": 2 }),
        ),
    ] {
        let r = x.save(lines(&["Use bun.", text])).await;
        assert_refused(row, &r, &data);
    }
    let huge = json!([typed("Use bun.\n"), pasted(&"b".repeat(300 * 1024))]);
    let r = x.save(huge).await;
    assert_reason("N18", &r, "tooLong");
    for spans in [
        json!("Use bun."),
        json!([{ "text": "Use bun." }]),
        Value::Null,
    ] {
        let r = x.save(spans).await;
        assert_reason("not spans", &r, "invalidMessage");
    }
    assert_eq!((x.files(), told(&x.a).len()), (files, calls));
    x.w.stop().await;
}

/// T-D9-18 and N2: each cut ends at the old box and items, or at the new ones.
#[tokio::test(flavor = "multi_thread")]
async fn t18_cuts() {
    let mut x = X::new("t18").await;
    x.save(lines(&["Use pnpm.", COMMITS])).await;
    let steps = [
        "temp ~PA.preferences.json",
        "placed ~PA.preferences.json",
        "appended ledger.jsonl",
        "temp pending/PA.json",
        "placed pending/PA.json",
    ];
    x.seam.steps.hold(steps[0]);
    let new = lines(&["Use pnpm.", "Use tabs.", "Ask first."]);
    let params = json!({ "projectId": PA, "spans": new });
    let asked = x.a.ask("project.setPreferences", params).await;
    let mut images = Vec::new();
    for (n, step) in steps.iter().enumerate() {
        x.seam.steps.held(step).await;
        images.push((step, x.image()));
        if let Some(next) = steps.get(n + 1) {
            x.seam.steps.hold(next);
        }
        x.seam.steps.release_one(step);
    }
    assert_saved(
        "the save",
        &x.a.answer(asked).await,
        &[W3, "w0000004"],
        &[W2],
    );
    for (what, image) in images {
        let mut cut = image.start().await;
        let mut texts: Vec<_> = cut.items().await;
        for text in &mut texts {
            *text = text.split_once(' ').expect("a text").1.to_owned();
        }
        let is_old = what.starts_with("temp ~");
        let all: &[&str] = if is_old {
            &["Use pnpm.", COMMITS]
        } else {
            &["Use pnpm.", "Use tabs.", "Ask first."]
        };
        assert_eq!(texts, all, "{what}");
        assert_eq!(cut.items().await[0], format!("{W1} Use pnpm."), "{what}");
        let ledger = cut.ledger();
        let left = ledger.iter().filter(|line| line.starts_with("left "));
        assert_eq!(left.count(), usize::from(!is_old), "{what}: {ledger:?}");
        cut.check(what);
        let files = cut.files();
        let cut = cut.restart().await;
        assert_eq!(cut.files(), files, "{what}: a second start");
        cut.w.stop().await;
    }
    x.w.stop().await;
}

/// T-D9-46 g.
#[tokio::test(flavor = "multi_thread")]
async fn t46_a_damaged_box() {
    let mut x = X::new("t46-g").await;
    x.save(lines(&["Use pnpm."])).await;
    let off = x.stop().await;
    crate::h::put(&off.box_file(), "{\"v\":2,\"new\":true}");
    let mut x = off.start().await;
    let files = x.files();
    let refused = json!({ "reason": "dreamStateUnavailable" });
    let r = x.save(lines(&["Use bun."])).await;
    assert_refused("save", &r, &refused);
    let params = json!({ "projectId": PA });
    let r = x.a.call("project.preferences", params).await;
    assert_refused("load", &r, &refused);
    assert_eq!(x.files(), files);
    assert_eq!(x.items().await, want(&[(W1, "Use pnpm.")]));
    x.w.stop().await;
}
