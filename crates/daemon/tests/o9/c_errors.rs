//! Refusals in order, and `rules.remove` from the list and from a prompt (RW2, RW3): T-O9-58 and 60.

use serde_json::{Value, json};

use crate::h::*;

const ASK: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789aa";

fn base() -> String {
    format!(
        "v = 1\n\n{}{}{}",
        shell_rule(1, "allow", &["cargo", "build"]),
        shell_rule(2, "deny", &["git", "push"]),
        path_rule(3, "read", "ask", "docs/**"),
    )
}

/// T-O9-58, 60 (RW2, RW3): unreadable comes before held, and held before a stale hash; nothing is written.
#[tokio::test]
async fn t58_error_order() {
    let (l, mut c) = L::seeded("t58", &base()).await;
    let rule = deny("rm");
    let outside = format!("{}{}", base(), shell_rule(4, "deny", &["rm"]));
    for (text, why, held) in [
        (base(), "hashMismatch", false),
        (outside, "rulesHeld", true),
        (UNREADABLE.to_owned(), "rulesUnreadable", true),
    ] {
        l.put(&text);
        let files = l.files();
        for hash in [json!(STALE), Value::Null] {
            let r = l.add(&mut c, &hash, &rule).await;
            refused(&r, why, "a stale add");
        }
        if held {
            let r = l.add(&mut c, &l.hash(), &rule).await;
            refused(&r, why, "an add on the current hash");
            for n in 1..=3 {
                let r = l.remove(&mut c, &rid(n)).await;
                refused(&r, why, "a remove");
            }
        }
        assert_eq!(l.files(), files, "{why}");
    }
}

/// T-O9-58 (RW2, RW3): an unknown project is `unknownProject` for an add and `unknownRule` for a remove, and gets no file.
#[tokio::test]
async fn t58_unknown_project() {
    let (l, mut c) = L::new("t58d").await;
    for unknown in ["nope", NO_PROJECT] {
        let params = json!({ "projectId": unknown, "baseHash": null, "rule": deny("rm") });
        let r = c.call("rules.add", params).await;
        refused(&r, "unknownProject", unknown);
        let params = json!({ "projectId": unknown, "ruleId": rid(1) });
        let r = c.call("rules.remove", params).await;
        assert_eq!(code(&r), Some(-32602), "{r}");
        let want = (unknown == NO_PROJECT).then_some("unknownRule");
        assert_eq!(reason(&r), want, "{r}");
        assert!(!rules_file(&l.d, unknown).exists());
        assert!(!rules_side(&l.d, unknown).exists());
    }
}

/// T-O9-58 (RW2): with no rules file, only a null `baseHash` is current.
#[tokio::test]
async fn t58_no_file() {
    let (l, mut c) = L::new("t58b").await;
    let r = l.add(&mut c, &json!(STALE), &deny("rm")).await;
    refused(&r, "hashMismatch", "no file");
    assert_eq!(l.files(), (None, None));
    let id = l.added(&mut c, &deny("rm")).await;
    assert!(rules_text(&l.d, &l.p).contains(&id));
    let r = l.add(&mut c, &Value::Null, &deny("mv")).await;
    refused(&r, "hashMismatch", "a file now");
}

/// T-O9-58 (RW3): a remove isn't stale after another connection's add.
#[tokio::test]
async fn t58_remove_is_never_stale() {
    let (l, mut a) = L::seeded("t58c", &base()).await;
    let _ = l.list(&mut a).await;
    let mut b = l.d.client().await;
    let new = l.added(&mut b, &deny("rm")).await;
    l.removed(&mut a, &rid(2)).await;
    let text = rules_text(&l.d, &l.p);
    assert!(!text.contains(&rid(2)) && text.contains(&new), "{text}");
}

/// T-O9-60 (RW3): from the list any verdict goes and no chat records it; a half-given prompt is refused.
#[tokio::test]
async fn t60_list_side_remove() {
    let (l, mut c) = L::seeded("t60", &base()).await;
    let (chat, p) = new_chat(&mut c, &l.w.plain).await;
    assert_eq!(p, l.p);
    let files = l.files();
    for (key, value) in [("chatId", chat.as_str()), ("askId", ASK)] {
        for n in 1..=3 {
            let mut params = json!({ "projectId": p, "ruleId": rid(n) });
            params[key] = json!(value);
            let r = c.call("rules.remove", params).await;
            assert_eq!(code(&r), Some(-32602), "{key}: {r}");
        }
    }
    let r = l.remove(&mut c, &rid(9)).await;
    refused(&r, "unknownRule", "no such rule");
    assert_eq!(l.files(), files);
    for n in [2, 3, 1] {
        l.removed(&mut c, &rid(n)).await;
        assert!(!rules_text(&l.d, &p).contains(&rid(n)));
        let r = l.remove(&mut c, &rid(n)).await;
        refused(&r, "unknownRule", "removed already");
    }
    let chats = std::fs::read_dir(l.d.home().join("chats")).expect("chats");
    for dir in chats.flatten() {
        let records = std::fs::read_to_string(dir.path().join("messages.jsonl"));
        assert!(!records.unwrap_or_default().contains("permissionRuleUndone"));
    }
}

/// T-O9-60 (RW3, P2.4 AU3, A3): on a file that became unreadable, a prompt's Undo still answers `unknownRule` and its Always allow still runs once with `ruleSaved: false`. T-P2.4-54 and 55 cover the rest of Undo.
#[tokio::test]
async fn t60_prompt_answers_unchanged() {
    let (l, mut c, chat) = L::with_clone("t60b").await;
    seed_rules(l.d.home(), &l.p, &base());
    l.d.tt.push_all([
        one("run_shell", &json!({ "command": "echo hi" })),
        say("ok"),
    ]);
    let ask = send_to_prompt(&l.d, &mut c, &chat, "permissionAsked").await;
    assert_ne!(ask["alwaysAllow"], Value::Null, "{ask}");
    l.put(UNREADABLE);
    let files = l.files();
    let r = answer(&mut c, &chat, &ask, "alwaysAllow").await;
    assert_eq!(r["result"], json!({ "ruleSaved": false }), "{r}");
    let _ = l.d.collect(&mut c, &chat).await;
    let params =
        json!({ "projectId": l.p, "ruleId": rid(1), "chatId": chat, "askId": ask["askId"] });
    let r = c.call("rules.remove", params).await;
    refused(&r, "unknownRule", "Undo");
    assert_eq!(l.files(), files);
}
