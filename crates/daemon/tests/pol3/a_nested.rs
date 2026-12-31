//! The nested repositories a commit left out, named by `taskFinished` (CE3): T-POL3-16.

use std::process::Command;

use serde_json::{Value, json};

use crate::x::*;

/// A git repository of its own inside the private copy.
fn nest(l: &L, rel: &str) {
    let dir = l.chat().clone.join(rel);
    std::fs::create_dir_all(&dir).expect("nest");
    std::fs::write(dir.join("n.txt"), "n\n").expect("n");
    gout(&dir, &["init", "-q"]);
}

/// The task's end names five of `names` at most, each once, and counts the rest.
#[track_caller]
fn named(l: &L, task: &str, names: &[String], at: &str) {
    let ev = l.finished(task);
    let mut shown = words(&ev["nestedLeftOut"]);
    let is_there = ev.get("nestedLeftOut").is_some();
    assert_eq!(is_there, !names.is_empty(), "{at}: {ev}");
    assert_eq!(shown.len(), names.len().min(5), "{at}: {ev}");
    assert!(shown.iter().all(|s| names.contains(s)), "{at}: {ev}");
    shown.sort();
    shown.dedup();
    assert_eq!(shown.len(), names.len().min(5), "{at}: one twice: {ev}");
    let more = (names.len() > 5).then(|| json!(names.len() - 5));
    assert_eq!(ev.get("nestedLeftOutMore"), more.as_ref(), "{at}: {ev}");
    let flagged = words(&ev["flags"]).contains(&"nestedRepoSkipped".to_owned());
    assert_eq!(flagged, !names.is_empty(), "{at}: {ev}");
}

/// T-POL3-16: none, one, five and eight nested repositories, live and replayed after a restart.
#[tokio::test]
async fn t16_by_count() {
    for n in [0, 1, 5, 8] {
        let at = format!("{n} nested");
        let l = L::new(&format!("p16n{n}")).await;
        l.leave(&[m(APP)]).await;
        let names: Vec<String> = if n == 1 {
            vec!["vendor/lib".to_owned()]
        } else {
            (1..=n).map(|i| format!("nest{i}")).collect()
        };
        for name in &names {
            nest(&l, name);
        }
        let task = l.closing(vec![calls(&[finish("did it")])]).await;
        named(&l, &task, &names, &at);
        l.audit().await;
        let l = l.restart().await;
        named(&l, &task, &names, &format!("{at}, after a restart"));
        l.audit().await;
    }
}

/// T-POL3-16: the same when the user ends the task, and a link left out beside it isn't named as a repository.
#[tokio::test]
async fn t16_beside_a_link() {
    for end in ["markDone", "close"] {
        let l = L::new(&format!("p16{end}")).await;
        let task = l.leave(&[m(APP)]).await;
        nest(&l, "vendor/lib");
        let outside = l.g.w.base.join("outside");
        std::fs::create_dir_all(&outside).expect("outside");
        let link = l.chat().clone.join("jn");
        let made = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .output()
            .expect("mklink");
        assert!(made.status.success(), "{made:?}");
        l.act_ok(end).await;
        if end == "markDone" {
            l.settled(&task).await;
        }
        named(&l, &task, &["vendor/lib".to_owned()], end);
        let ev = l.finished(&task);
        assert!(words(&ev["flags"]).contains(&"linkSkipped".to_owned()));
        l.audit().await;
        std::fs::remove_dir(&link).expect("the link");
    }
}

/// T-POL3-85 (CE3): a discarded task's records name none.
#[tokio::test]
async fn t85_a_discard() {
    let l = L::new("p85").await;
    l.leave(&[m(APP)]).await;
    nest(&l, "vendor/lib");
    l.act_ok("discard").await;
    let ends = l.recs("taskDiscarded");
    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].get("nestedLeftOut"), None::<&Value>, "{ends:?}");
    assert_eq!(l.recs("taskFinished"), Vec::<Value>::new());
    l.audit().await;
}
