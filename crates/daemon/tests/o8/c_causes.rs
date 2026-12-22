//! Lasting causes and an Auto default (F4, S26, N3, A3 D1, D3): T-O8-14 to 19, 25.

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;

use crate::h::*;

fn is_degraded(n: &Value) -> bool {
    n["method"] == "chat.autoDegraded"
}

/// The causes of each `chat.autoDegraded` among the notes.
fn degraded(notes: &[Value]) -> Vec<Value> {
    let ours = notes.iter().filter(|n| is_degraded(n));
    ours.map(|n| n["params"]["causes"].clone()).collect()
}

/// T-O8-14 to 17, 25 (F4, D1, D3, O8-A2): each lasting cause leaves the chat in Auto; its causes are told once, in D1's order, after `chat.create` answers; prompts are degraded and nothing is judged.
#[tokio::test]
async fn t14_each_cause() {
    let w = world("t14");
    let folder = plain(&w);
    let up = Opts {
        elevated: Some(true),
        ..Opts::default()
    };
    let shell = || Opts {
        shell: Some(powershell_only()),
        ..Opts::default()
    };
    let both = Opts {
        elevated: Some(true),
        ..shell()
    };
    let all = json!(["elevated", "powershellOnly", "noClone"]);
    let rows = [
        ("elevated", up, &w.repo, json!(["elevated"])),
        ("shell", shell(), &w.repo, json!(["powershellOnly"])),
        ("noclone", Opts::default(), &folder, json!(["noClone"])),
        ("all", both, &folder, all),
    ];
    for (label, opts, folder, causes) in rows {
        let a = A::start(&w, &format!("o8-t14-{label}"), &Opts::default());
        let mut c = a.client().await;
        let (old, p) = new_chat(&mut c, folder).await;
        let _ = clone_of(&a, &old).await;
        set_default(&a, &mut c, &p, "auto").await;
        ack_current(&mut c, &p).await;
        drop(c);
        let a = a.restart(&w, &opts).await;
        let mut c = a.ready().await;
        let mut other = a.client().await;
        c.notes.clear();
        let (chat, _) = new_chat(&mut c, folder).await;
        let early = c.notes.iter().any(|n| n["params"]["chatId"] == *chat);
        assert!(!early, "{label}: {:?}", c.notes);
        assert_eq!(stored(&a, &chat, "modeChanged").len(), 1, "{label}");
        assert!(logged(&chat).is_empty(), "{label}");
        for client in [&mut c, &mut other] {
            let notes = notes_until(client, &chat, is_degraded).await;
            assert_eq!(degraded(&notes), std::slice::from_ref(&causes), "{label}");
        }
        let _ = clone_of(&a, &chat).await;
        let (one, _) = info(&mut c, &chat).await;
        assert_eq!(one["mode"], "auto", "{label}");
        assert_eq!(one["autoDegraded"], causes, "{label}");
        let again = degraded(&notes_now(&mut c).await);
        assert_eq!(again, Vec::<Value>::new(), "{label}");
        // Outside git a command gets the init offer instead of a prompt (P2.4 N2), so that chat reads a file elsewhere.
        let away = json!({ "path": w.repo.join("README.md").display().to_string() });
        let call = if folder == &w.repo {
            rs("git push")
        } else {
            crate::h::one("read_file", &away)
        };
        script(&a, vec![call]);
        let prompt = to_prompt(&a, &mut c, &chat).await;
        let stop = json!({ "kind": "degraded", "causes": causes });
        assert_eq!(prompt["stop"], stop, "{label}");
        answered(&mut c, &chat, &prompt, "deny").await;
        let _ = finish(&a, &mut c, &chat).await;
        assert_eq!(a.fj.calls(), 0, "{label}");
        let calls = a.engine_calls();
        let ask = svapna_policy::Mode::Ask;
        assert!(calls.iter().any(|e| e.mode == ask), "{label}");
    }
}

/// T-O8-16 (F4, D1): a failed or damaged workspace is `noClone`, and the chat stays in Auto.
#[tokio::test]
async fn t16_no_workspace() {
    let w = world("t16");
    let a = A::start(&w, "o8-t16", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &w.repo).await;
    set_default(&a, &mut c, &p, "auto").await;
    ack_current(&mut c, &p).await;
    for state in [WorkspaceState::Failed, WorkspaceState::Damaged] {
        let (chat, _) = new_chat(&mut c, &w.repo).await;
        let _ = clone_of(&a, &chat).await;
        let store = a.daemon.store();
        let id = svapna_store::ChatId::parse(&chat).expect("id");
        let mut r = store.read_workspace(&id).expect("read").expect("record");
        r.state = state;
        store.write_workspace(&id, &r).expect("write");
        let (one, _) = info(&mut c, &chat).await;
        assert_eq!(one["mode"], "auto", "{state:?}");
        assert_eq!(one["autoDegraded"], json!(["noClone"]), "{state:?}");
    }
}

/// T-O8-18 (F4, A3 D1): while a large repo is being cloned, an elevated daemon tells no cause, in Auto or in Ask; it tells it once the clone is ready.
#[tokio::test]
async fn t18_preparing_has_no_cause() {
    let w = world("t18");
    for d in 0..40 {
        let dir = w.repo.join(format!("many/{d}"));
        std::fs::create_dir_all(&dir).expect("many");
        for f in 0..75 {
            std::fs::write(dir.join(format!("{f}.txt")), format!("{d} {f}\n")).expect("file");
        }
    }
    git(&w.repo, &["add", "-A"]);
    git(&w.repo, &["commit", "-q", "-m", "many"]);
    let up = Opts {
        elevated: Some(true),
        ..Opts::default()
    };
    let a = A::start(&w, "o8-t18", &up);
    let mut c = a.client().await;
    let (old, p) = new_chat(&mut c, &w.repo).await;
    let _ = clone_of(&a, &old).await;
    ack_current(&mut c, &p).await;
    for mode in ["ask", "auto"] {
        set_default(&a, &mut c, &p, mode).await;
        c.notes.clear();
        let (chat, _) = new_chat(&mut c, &w.repo).await;
        let (one, _) = info(&mut c, &chat).await;
        assert_eq!(one["workspaceState"], "preparing", "{mode}");
        assert_eq!(one["mode"], mode);
        assert_eq!(one["autoDegraded"], json!([]), "{mode}");
        let notes = notes_until(&mut c, &chat, is_degraded).await;
        assert_eq!(degraded(&notes), [json!(["elevated"])], "{mode}");
        let (one, _) = info(&mut c, &chat).await;
        assert_eq!(one["workspaceState"], "ready", "{mode}");
        assert_eq!(one["autoDegraded"], json!(["elevated"]), "{mode}");
    }
}

/// T-O8-18, 19 (F3 before F4, D3, D4): with no cause nothing is ever sent; a cause doesn't rescue an unacknowledged notice.
#[tokio::test]
async fn t19_no_rescue() {
    let w = world("t19");
    let a = A::start(&w, "o8-t19", &Opts::default());
    let mut c = a.client().await;
    let (_, p) = new_chat(&mut c, &w.repo).await;
    set_default(&a, &mut c, &p, "auto").await;
    ack_current(&mut c, &p).await;
    let (chat, _) = new_chat(&mut c, &w.repo).await;
    let ready = |n: &Value| n["params"]["state"] == "ready";
    let mut notes = notes_until(&mut c, &chat, ready).await;
    notes.extend(notes_now(&mut c).await);
    assert!(degraded(&notes).is_empty(), "{notes:?}");
    assert_eq!(info(&mut c, &chat).await.0["autoDegraded"], json!([]));
    drop(c);

    seed_ack(&a, &p, None);
    let up = Opts {
        elevated: Some(true),
        ..Opts::default()
    };
    let a = a.restart(&w, &up).await;
    let mut c = a.ready().await;
    let why = Some(("auto", "noticeNotAcknowledged"));
    let chat = starts(&a, &mut c, &w.repo, "ask", why, "elevated").await;
    let _ = notes_until(&mut c, &chat, is_degraded).await;
    let causes = &info(&mut c, &chat).await.0["autoDegraded"];
    assert_eq!(*causes, json!(["elevated"]));
    script(&a, vec![rs("git push")]);
    let prompt = to_prompt(&a, &mut c, &chat).await;
    assert!(prompt.get("stop").is_none_or(Value::is_null), "{prompt}");
    answered(&mut c, &chat, &prompt, "deny").await;
    let _ = finish(&a, &mut c, &chat).await;
}
