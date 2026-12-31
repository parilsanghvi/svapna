//! One key is enough (T-C3-11).

use serde_json::json;
use svapna_protocol::ProviderId;

use crate::a3::{World, ack, always, chat_in, events_of, set_mode};
use crate::cl::{self, SONNET, says};
use crate::h::{HELIUM, How, T, last, model_of, set_key};
use crate::turns::finish;

#[tokio::test]
async fn t11_only_a_claude_key() {
    let w = World::new("c3t11");
    let t = T::start("c3t11", &[ProviderId::Claude], &How::default().on(&w));
    let mut c = t.client().await;
    let chat = chat_in(&t, &mut c, &w, "ask").await;
    let command = |id: &str| {
        let input = json!({ "command": "echo RAN" });
        cl::answer(&[cl::call(id, "run_shell", &input)], "tool_use")
    };
    let writes = |id: &str, path: &str| {
        let input = json!({ "path": path, "content": "// new\n" });
        cl::answer(&[cl::call(id, "write_file", &input)], "tool_use")
    };
    for (task, mode) in ["ask", "ask", "auto"].into_iter().enumerate() {
        if mode == "auto" {
            assert_eq!(ack(&mut c, &chat.project).await["result"], json!({}));
            let set = set_mode(&mut c, &chat.id, mode).await;
            assert_eq!(set["result"], json!({}), "{set}");
        }
        let id = |n: usize| format!("toolu_{task}{n}");
        t.push([
            writes(&id(1), &format!("src/new{task}.rs")),
            command(&id(2)),
            finish(&id(3)),
        ]);
        let events = crate::a3::run(&t, &mut c, &chat.id, always("allowOnce")).await;
        assert_eq!(last(&events, "taskState")["state"], "finished", "{task}");
        let results = events_of(&events, "toolResult");
        assert!(results.iter().all(|r| r["outcome"] == "ok"), "{results:?}");
        assert!(!events_of(&events, "permissionAsked").is_empty(), "{task}");
        let told = events_of(&events, "autoCheckOff").len();
        assert_eq!(told, usize::from(mode == "auto"), "{task}");
        t.wait_idle(&chat.id).await;
    }
    let sonnet = (json!(SONNET), json!("claude"));
    assert_eq!(model_of(&mut c, &chat.id).await, sonnet);
    let dreams = c.call("dream.now", json!({})).await;
    assert_ne!(dreams["result"]["started"], true, "{dreams}");

    set_key(&mut c, ProviderId::Gemini, &t.key).await;
    let (new, _) = crate::a3::new_chat(&mut c, &w.repo).await;
    assert_eq!(
        model_of(&mut c, &new).await,
        sonnet,
        "a second key moves nobody"
    );
    t.push([says("Hello.")]);
    t.say(&mut c, &new, "hello").await;
    assert!(t.tt.requests().is_empty(), "{HELIUM} was never asked");
    t.done();
}
