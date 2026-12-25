//! What changed in the folder after a chat's install: T-CU-25 a and b, and 41, from catch-up-tests.md.

use serde_json::{Value, json};

use crate::d_commits::{task, text, with_lock};
use crate::h::*;
use crate::h25::{calls, finish, trecs};
use crate::i::*;

fn takes(d: &D, chat: &str) -> Vec<Value> {
    trecs(d, chat, "caughtUp")
}

/// T-CU-25 a, b: what the install wrote is neither the user's change nor put back, until the user edits the same file; it never runs again.
#[tokio::test]
async fn cu25_after_an_install() {
    let w = with_lock("cu25");
    let s = Scripts::new(&w.base);
    let d = daemon(&w, "cu25", &Opts::default());
    let mut c = d.ready().await;
    let first = Chat::new(&mut c, &w.repo).await;
    let install = installing(&[], &s.script("pass", PASS));
    accept(&d, &mut c, &first.project, &install).await;
    let chat = Chat::new(&mut c, &w.repo).await;
    let (id, clone) = (chat.id.clone(), chat.clone());
    task(&d, &mut c, &id, &[finish("nothing")]).await;
    assert_eq!(takes(&d, &id), Vec::<Value>::new(), "nothing by the user");
    put(&w.repo, "src/app.js", "line 1\nby the user\n");
    task(&d, &mut c, &id, &[finish("nothing")]).await;
    let took = takes(&d, &id);
    assert_eq!(took.len(), 1);
    assert_eq!(took[0]["changed"], json!(["src/app.js"]), "{}", took[0]);
    assert_eq!(took[0]["added"], json!([]), "{}", took[0]);
    assert_eq!(took[0]["deleted"], json!([]), "{}", took[0]);
    assert_eq!(text(&clone, "package-lock.json"), "LOCK2\n");
    assert_eq!(text(&clone, "gen.txt"), "gen\n");
    put(&w.repo, "package-lock.json", "by the user\n");
    task(&d, &mut c, &id, &[finish("nothing")]).await;
    let took = takes(&d, &id);
    assert_eq!(took[1]["changed"], json!(["package-lock.json"]));
    assert_eq!(text(&clone, "package-lock.json"), "by the user\n");
    assert_eq!(s.starts(), ["pass"], "the install ran once");
    let now = chat.record(&d);
    assert_eq!(now["installCommit"], chat.note["installCommit"]);
    assert_eq!(now["install"], chat.note["install"]);
}

/// T-CU-41: in Auto a script the user changed or added since the chat's start isn't known, one untouched since then still is.
#[tokio::test]
async fn cu41_the_known_scripts() {
    use crate::ha3::{A, World, ack, set_mode};
    let w = World::new("cu41");
    let a = A::start(&w, "cu41", &crate::ha3::Opts::default());
    let mut c = a.ready().await;
    let chat = Chat::new(&mut c, &w.repo).await;
    ack(&mut c, &chat.project).await;
    let r = set_mode(&mut c, &chat.id, "auto").await;
    assert_eq!(r["result"], json!({}), "{r}");
    put(&w.repo, "build.sh", "echo by the user\n");
    put(&w.repo, "scripts/new.sh", "echo new\n");
    for (command, known) in [
        ("bash scripts/check.sh", true),
        ("bash build.sh", false),
        ("bash scripts/new.sh", false),
    ] {
        let before = a.fj.calls();
        a.fj.out(crate::ha3::ask("machineState"));
        crate::ha3::script(&a, vec![crate::ha3::rs(command)]);
        let prompt = crate::ha3::to_prompt(&a, &mut c, &chat.id).await;
        crate::ha3::answered(&mut c, &chat.id, &prompt, "deny").await;
        crate::ha3::finish(&a, &mut c, &chat.id).await;
        assert_eq!(a.fj.calls() > before, known, "{command}: {prompt}");
        if !known {
            let reasons = prompt["reasons"].as_array().expect("reasons");
            assert!(reasons.contains(&json!("unpinnedRun")), "{command}");
            a.fj.clear_steps();
        }
        a.tt.push(calls(&[finish("done")]));
        crate::ha3::run(&a, &mut c, &chat.id, crate::ha3::never).await;
    }
    assert_eq!(takes(&a, &chat.id).len(), 1);
    let copied = text(&chat.clone(), "scripts/new.sh");
    assert_eq!(copied.trim_end(), "echo new");
}
