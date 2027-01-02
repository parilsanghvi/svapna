//! Where a remembered tool asks all the same: Auto, a read-only chat, and a path into svapna's folder; T-MCP4-11 to 14 and 17.

use serde_json::{Value, json};

use crate::a3;
use crate::fs::Fs;
use crate::h::service;
use crate::h24;
use crate::r::*;
use crate::s::*;
use crate::support::{reason, say};

pub async fn mode(s: &mut S, mode: &str) {
    let set = a3::set_mode(&mut s.a.c, &s.chat, mode).await;
    assert!(set["result"].is_object(), "{mode}: {set}");
}

/// T-MCP4-11, 12 and 14: in Auto every call asks, with two answers and no word of the judge; in Accept edits a remembered tool runs and another asks; a card keeps the answers it was raised with.
#[tokio::test]
async fn t11_the_modes() {
    let mut s = S::new("m4-t11").await;
    let fs = Fs::new();
    let _ = s.add("GitHub", &fs, None).await;
    let _ = remember(&mut s, "GitHub", "read_issue").await;
    let ready = a3::ack(&mut s.a.c, &s.project).await;
    assert!(ready["result"].is_object(), "{ready}");
    let input = json!({ "number": 1 });
    let rules = rules_text(&s);

    mode(&mut s, "auto").await;
    let before = s.requests().len();
    s.start([call("GitHub", "read_issue", &input), say("ok")])
        .await;
    let card = s.card().await;
    assert_eq!(card["offers"], json!(TWO));
    assert_eq!(card["alwaysAllow"], Value::Null);
    mode(&mut s, "ask").await;
    for more in ["alwaysAllow", "allowForTask"] {
        let said = h24::answer(&mut s.a.c, &s.chat, &card, more).await;
        assert_eq!(reason(&said), Some("notOffered"), "{more}: {said}");
    }
    s.answer(&card, "allowOnce").await;
    let _ = s.end().await;
    assert_eq!(s.requests().len(), before + 2, "somebody else was asked");
    assert_eq!((fs.sent(), rules_text(&s)), (2, rules));

    mode(&mut s, "acceptEdits").await;
    runs(&mut s, "GitHub", "read_issue", &input).await;
    let card = asked(&mut s, "GitHub", "post_comment", &input, "deny").await;
    assert_eq!(card["offers"], json!(THREE));
    mode(&mut s, "ask").await;
    runs(&mut s, "GitHub", "read_issue", &input).await;
    assert_eq!(fs.sent(), 4);

    s.start([call("GitHub", "post_comment", &input), say("ok")])
        .await;
    let card = s.card().await;
    mode(&mut s, "auto").await;
    assert_eq!(always(&mut s, &card).await, json!({ "ruleSaved": true }));
    let _ = s.end().await;
    assert_eq!(fs.sent(), 5, "it runs");
    let card = asked(&mut s, "GitHub", "post_comment", &input, "deny").await;
    assert_eq!(card["offers"], json!(TWO), "in Auto");
    mode(&mut s, "ask").await;
    runs(&mut s, "GitHub", "post_comment", &input).await;
}

/// T-MCP4-13 and T-MCP5-37: in a read-only chat a remembered tool asks each time, with two answers, and the rule stays.
#[tokio::test]
async fn t13_a_read_only_chat() {
    let mut s = S::new("m4-t13").await;
    let fs = Fs::new();
    let mut everywhere = service("GitHub", &fs.url(), None);
    everywhere["allProjects"] = json!(true);
    let _ = s.add_read(&everywhere).await;
    let rule = remember(&mut s, "GitHub", "read_issue").await;
    let (rules, from) = (rules_text(&s), records_dir(&s, &s.project));
    let plain = s.t.w.plain.clone();
    let (chat, project) = h24::new_chat(&mut s.a.c, &plain).await;
    s.chat = chat;
    s.project = project;
    // A normal chat's approval, copied with its record, stands for one made before the folder's chats became read-only.
    let to = records_dir(&s, &s.project);
    std::fs::create_dir_all(&to).expect("the folder");
    let file = format!("{rule}.json");
    std::fs::copy(from.join(&file), to.join(&file)).expect("the record");
    put_rules(&s, &rules);
    accept_rules(&mut s).await;
    let project = json!({ "projectId": s.project });
    let list = s.a.done("rules.list", project).await;
    let own = &list["rules"][0]["outside"];
    assert!(
        own["server"] == "GitHub" && own.get("rests").is_none(),
        "{list}"
    );
    for sent in [2, 3] {
        let input = json!({ "number": sent });
        let card = asked(&mut s, "GitHub", "read_issue", &input, "allowOnce").await;
        assert_eq!(card["offers"], json!(TWO), "{card}");
        let shown = &card["outside"];
        let told = (&shown["why"], &shown["isAllowed"]);
        assert_eq!(told, (&json!(["readOnly"]), &json!(true)), "{card}");
        assert_eq!(fs.sent(), sent);
    }
    assert_eq!(rules_text(&s), rules);
}

/// T-MCP4-17: a path into svapna's folder, a mention of it and a mention of a secret file ask each time, with two answers; a secret file's path is refused.
#[tokio::test]
async fn t17_svapnas_folder() {
    let mut s = S::new("m4-t17").await;
    let fs = Fs::new();
    let _ = s.add("Local", &fs, None).await;
    let _ = remember(&mut s, "Local", "read_issue").await;
    runs(
        &mut s,
        "Local",
        "read_issue",
        &json!({ "path": "src/a.txt" }),
    )
    .await;
    let own = s.t.d.home().join("rules").display().to_string();
    let rows = [
        json!({ "path": own }),
        json!({ "paths": ["src/a.txt", own.to_uppercase()] }),
        json!({ "text": format!("Please look into {own} for me.") }),
        json!({ "text": "cat .env" }),
    ];
    for (at, input) in rows.iter().enumerate() {
        let card = asked(&mut s, "Local", "read_issue", input, "allowOnce").await;
        assert_eq!(card["offers"], json!(TWO), "{input}");
        let paths = card["outside"]["paths"].as_array().map(Vec::len);
        assert_eq!(paths, Some(1), "the card says why: {card}");
        assert_eq!(fs.sent(), at + 3, "{input}");
    }
    let secret = call("Local", "read_issue", &json!({ "path": ".env" }));
    let _ = s.quiet([secret, say("ok")]).await;
    assert!(s.last("error").contains("secret file"));
    assert_eq!(fs.sent(), 6);
}
