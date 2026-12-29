//! After a press: what the next task starts from, what the model is told, and where the user's text never goes: T-i304-28, 33 and 34.

use serde_json::{Value, json};

use crate::x::*;

pub const START: &str = "[svapna harness note, not from the user]";

fn start_commit(l: &L, task: &str) -> Value {
    start_of(&l.g.d, l.id(), task).expect("a start commit")
}

/// T-i304-28: after "Keep mine" the next tasks start from the user's version, through a discard, an empty task and a restart, and only their own changes are reviewed and brought back.
#[tokio::test]
async fn t28_the_next_task() {
    for restarted in [false, true] {
        let (l, t1) = one(if restarted { "i28r" } else { "i28" }).await;
        brings(&l, &mine(&l), &[&t1]).await;
        let base = base(&l);
        let l = if restarted { l.restart().await } else { l };
        l.config(|c| c.critical_paths.push(APP.to_owned())).await;
        let dropped = l.leave(&[ed(APP, "mine", "changed")]).await;
        assert_eq!(start_commit(&l, &dropped), base);
        l.act_ok("discard").await;
        assert_eq!(in_copy(&l, APP).as_deref(), Some("mine\n"));
        assert_eq!(copy_head(&l), base.as_str().expect("base"));
        let nothing = l.done(&[]).await;
        assert_eq!(start_commit(&l, &nothing), base);
        let t2 = l.done(&[m(UTIL)]).await;
        assert_eq!(start_commit(&l, &t2), base);
        assert_eq!(l.floor_of(&t2).0, "auto");
        let finished = l.finished(&t2);
        assert_eq!(finished["filesChanged"], json!(1), "{finished}");
        assert!(!finished.to_string().contains(APP), "{finished}");
        assert!(!l.gate_of(&t2).to_string().contains("agentCommitsFolded"));
        assert_eq!(l.cards(), Vec::<Value>::new());
        let event = l.recs("taskBroughtBack").pop().expect("brought back");
        assert_eq!(event["paths"], json!([UTIL]));
        assert_eq!(l.text(APP).as_deref(), Some("mine\n"));
        l.audit().await;
    }
}

/// T-i304-28: a card of the next task starts at the kept commit and leaves the kept file out.
#[tokio::test]
async fn t28_the_next_card() {
    let (l, t1) = one("i28c").await;
    brings(&l, &mine(&l), &[&t1]).await;
    l.done(&[m(LOGIN)]).await;
    let card = l.card();
    assert_eq!(card["baseCommit"], base(&l));
    assert!(!card.to_string().contains(APP), "{card}");
    l.bring().await;
    assert_eq!(l.text(LOGIN).as_deref(), Some("v2\n"));
    assert_eq!(l.text(APP).as_deref(), Some("mine\n"));
    l.audit().await;
}

/// T-i304-28 d: the copy of a chat deleted right after "Keep mine" goes with it, and the folder is left alone.
#[tokio::test]
async fn t28_d_deleted() {
    let (l, t1) = one("i28d").await;
    brings(&l, &mine(&l), &[&t1]).await;
    let before = l.snap();
    let r = l.call("chat.delete", json!({ "chatId": l.id() })).await;
    assert_eq!(r["result"]["cloneDeleted"], json!(true), "{r}");
    assert!(!l.chat().clone.exists());
    assert_eq!(l.snap(), before);
}

pub const OWN: &str = "docs/own.md";

/// The user's folder ignores `OWN` from now on; the private copy doesn't know it.
pub fn ignore_own(l: &L) {
    l.user(".gitignore", "docs/own.md\n");
}

fn taken(paths: &str) -> String {
    format!(
        " When the last task's changes went into the user's folder, the user kept their own version of these files: {paths}. Your copy now has their version. Read them before you rely on what you wrote there."
    )
}

pub fn unseen(paths: &str) -> String {
    format!(
        " The user kept their own version of these files, and you can't see it: {paths}. Don't create or change them again unless the user asks."
    )
}

/// How many text parts of the last model request are exactly `note`, and whether the one before the last user message is, a catch-up's note aside.
pub fn told(l: &L, note: &str) -> (usize, bool) {
    let requests = l.g.d.tt.model_requests();
    let contents = requests.last().expect("a request").body["contents"].clone();
    let texts: Vec<String> = contents
        .as_array()
        .expect("contents")
        .iter()
        .flat_map(|c| c["parts"].as_array().cloned().unwrap_or_default())
        .filter_map(|p| p["text"].as_str().map(str::to_owned))
        .filter(|t| !t.contains("The user's folder changed since"))
        .collect();
    let last = texts.iter().rposition(|t| t == "go").expect("the message");
    (
        texts.iter().filter(|t| *t == note).count(),
        last > 0 && texts[last - 1] == note,
    )
}

/// T-i304-33 c, d, f: one note says which files the user kept, names quoted, and the model gets it once, in its place, through later tasks and a restart.
#[tokio::test]
async fn t33_told_once() {
    let l = L::new("i33").await;
    let odd = "docs/na\u{ef}ve 'a b'.md";
    let parts = [m(APP), m(UTIL), wr(odd, "new\n"), wr(OWN, "by svapna\n")];
    let user = |l: &L| {
        l.user(APP, "mine\n");
        l.user(OWN, "by the user\n");
        l.user(odd, "mine\n");
        std::fs::remove_file(l.g.w.repo.join(UTIL)).expect("the user deletes");
    };
    let t1 = through_over(&l, &parts, user).await;
    ignore_own(&l);
    let list = mine(&l);
    assert_eq!(list.as_array().map(Vec::len), Some(4), "{list}");
    brings(&l, &list, &[&t1]).await;
    let note = format!(
        "{START}{}{}",
        taken(&format!("\"{odd}\", \"{APP}\", \"{UTIL}\" (deleted)")),
        unseen(&format!("\"{OWN}\""))
    );
    assert_eq!(notes(&l), std::slice::from_ref(&note));
    let kinds: Vec<String> = l.messages().iter().map(|r| word(&r["type"])).collect();
    let end = &kinds[kinds.len() - 2..];
    assert_eq!(end, ["taskBroughtBack", "harnessNote"]);
    l.done(&[m(README)]).await;
    let first = l.g.d.tt.model_requests();
    assert!(
        !first
            .last()
            .expect("request")
            .body
            .to_string()
            .contains("by the user")
    );
    assert_eq!(told(&l, &note), (1, true));
    let l = l.restart().await;
    assert_eq!(notes(&l).len(), 1);
    l.done(&[a("notes.txt")]).await;
    assert_eq!(told(&l, &note), (1, false));
    l.audit().await;
}

/// T-i304-33 a, b, e, g: the note's other forms, and none when nothing was kept.
#[tokio::test]
async fn t33_other_notes() {
    let l = L::new("i33b").await;
    let user = |l: &L| l.user(OWN, "by the user\n");
    let t = through_over(&l, &[wr(OWN, "by svapna\n")], user).await;
    ignore_own(&l);
    brings(&l, &mine(&l), &[&t]).await;
    assert_eq!(
        notes(&l),
        [format!("{START}{}", unseen(&format!("\"{OWN}\"")))]
    );

    let names: Vec<String> = (0..51).map(|n| format!("many/f{n:02}.txt")).collect();
    let user = |l: &L| {
        for name in &names {
            l.user(name, "mine\n");
        }
    };
    let make = sh("mkdir -p many && for n in $(seq -w 0 50); do echo new > many/f$n.txt; done");
    let t = through_over(&l, &[make], user).await;
    brings(&l, &mine(&l), &[&t]).await;
    let quoted: Vec<String> = names[..50].iter().map(|n| format!("\"{n}\"")).collect();
    let paths = format!("{}, and 1 more", quoted.join(", "));
    assert_eq!(notes(&l).pop(), Some(format!("{START}{}", taken(&paths))));

    let t = l.done_over(&[m(APP)], |l| l.user(APP, "mine\n")).await;
    brings(&l, &svapnas(&l), &[&t]).await;
    assert_eq!(notes(&l).len(), 2, "g: none");
    l.audit().await;
}

/// T-i304-34: the user's text reaches no record, log or event, the model gets the kept file only by reading it, and the press asks no model.
#[tokio::test]
async fn t34_the_users_text() {
    let l = L::new("i34").await;
    let (kept, replaced) = ("KEPT-7f3a91", "REPLACED-5c20de");
    let user = |l: &L| {
        l.user(APP, &format!("{kept}\n"));
        l.user(UTIL, &format!("{replaced}\n"));
    };
    let t1 = l.done_over(&[m(APP), m(UTIL)], user).await;
    let asked = l.g.d.tt.requests().len();
    let mut c = l.listen().await;
    let list = choices(&l, |p| if p == APP { "mine" } else { "svapna" });
    let r = press(&l, &list).await;
    assert_eq!(r["result"]["taskIds"], json!([t1]), "{r}");
    let mut sent = r.to_string();
    while let Some(n) = c.next_note(std::time::Duration::from_millis(500)).await {
        sent.push_str(&n.to_string());
    }
    assert!(sent.contains("taskBroughtBack"), "{sent}");
    assert_eq!(l.g.d.tt.requests().len(), asked, "no model call");
    for text in [kept, replaced] {
        assert!(!sent.contains(text), "{text} sent");
        for (path, bytes) in all_files(l.g.d.home()) {
            if path.starts_with(svapna_store::layout::backups_dir(l.g.d.home())) {
                continue;
            }
            assert!(!holds(&bytes, text), "{text} in {}", path.display());
        }
    }
    let ev = l
        .run(vec![calls(&[rd(APP), rd(UTIL)]), say("read them")])
        .await;
    assert_eq!(end_state(&ev)["state"], "finished", "{ev:#?}");
    let requests = l.g.d.tt.model_requests();
    let seen = |text: &str| -> Vec<bool> {
        let new = &requests[requests.len() - 2..];
        new.iter().map(|r| holds(&r.raw, text)).collect()
    };
    assert_eq!(seen(kept), [false, true]);
    assert_eq!(seen(replaced), [false, false]);
}
