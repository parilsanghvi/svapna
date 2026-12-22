//! Starting a run: T-O7-04 (the daemon's half), 05, 06, 07, 08, 14 and 67.

use std::path::Path;
use std::time::Duration;

use serde_json::{Value, json};

use crate::h::*;

/// What a refused start must leave as it was.
struct Before {
    chats: usize,
    dirs: usize,
    projects: Vec<String>,
    requests: usize,
}

impl Before {
    async fn take(l: &L, c: &mut Client) -> Self {
        Self {
            chats: listed(c).await.len(),
            dirs: chat_dirs(&l.d).len(),
            projects: project_files(&l.d),
            requests: l.requests(),
        }
    }

    #[track_caller]
    fn same(&self, l: &L, chats: usize, row: &str) {
        assert_eq!(chats, self.chats, "{row}: chat.list");
        assert_eq!(chat_dirs(&l.d).len(), self.dirs, "{row}: chat folders");
        assert_eq!(project_files(&l.d), self.projects, "{row}: project files");
        assert_eq!(l.requests(), self.requests, "{row}: model requests");
    }
}

async fn refused_row(l: &L, c: &mut Client, folder: &Path, want: &str, row: &str) -> Value {
    let before = Before::take(l, c).await;
    let r = start(c, folder).await;
    assert_eq!(refused(&r), want, "{row}: {r}");
    let chats = listed(c).await.len();
    before.same(l, chats, row);
    r
}

fn commit_all(dir: &Path) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "more"]);
}

/// A repo beside R whose path a known project held, replaced by another repo: resolution asks (P1.4 M1).
async fn asking(l: &L, c: &mut Client, name: &str) -> std::path::PathBuf {
    let dir = repo_beside(&l.w, name);
    let (chat, _) = new_chat(c, &dir).await;
    settled(&l.d, &chat).await;
    std::fs::rename(&dir, l.w.base.join(format!("{name}-old"))).expect("move away");
    put(&dir, "OTHER.md", "another root\n");
    git(&dir, &["init", "-q"]);
    commit_all(&dir);
    dir
}

/// T-O7-05: `onboarding.start` answers `{ chatId, projectId }` at once with the chat `preparing`, kind `onboarding` and mode `ask` and no record; the run starts once the clone is ready (G1, G3, G4, P1).
#[tokio::test]
async fn t05_start_creates_then_launches() {
    let l = L::new("t05");
    let mut c = l.d.ready().await;
    l.d.tt.push(pr(&pv()));
    let hold = Hold::new(&l.w.repo, 30);
    let (chat, project) = ob(&mut c, &l.w.repo).await;
    let i = info(&mut c, &chat).await;
    assert_eq!(
        (
            &i["kind"],
            &i["mode"],
            &i["workspaceState"],
            &i["projectId"]
        ),
        (
            &json!("onboarding"),
            &json!("ask"),
            &json!("preparing"),
            &json!(project)
        ),
        "{i}"
    );
    assert!(l.d.messages(&chat).is_empty());
    assert_eq!(l.requests(), 0, "no call while the clone is made");
    hold.release();
    assert_eq!(settled(&l.d, &chat).await, "ready");
    ended(&l.d, &chat).await;
    assert_eq!(l.requests(), 1);
    assert_eq!(of(&l.d.messages(&chat), "onboardingProposal").len(), 1);
    let (plain, same) = new_chat(&mut c, &l.w.repo).await;
    assert_eq!(
        same, project,
        "the folder resolves as chat.create resolves it"
    );
    assert_eq!(info(&mut c, &plain).await["kind"], "chat");
}

/// The meta's fields that don't move with the chat's records: all but `state`, `lastSeq` and `lastActivityAt` (P1.5 M1, P2.6).
fn fixed(meta: &Value) -> Value {
    let mut v = meta.clone();
    let o = v.as_object_mut().expect("object");
    for k in ["state", "lastSeq", "lastActivityAt"] {
        o.remove(k);
    }
    v
}

/// T-O7-04 (daemon): `chat.list` and `chat.get` carry the kind; OB's `meta.json` holds `"kind": "onboarding"` and no title, and its fields never change but `state`, `lastSeq` and `lastActivityAt`: after its run, a refused `chat.setMode` and a restart (H1, H9, P2).
#[tokio::test]
async fn t04_kind_on_the_wire_and_kept() {
    let l = L::new("t04");
    let mut c = l.d.ready().await;
    let (plain, _) = new_chat(&mut c, &l.w.repo).await;
    let hold = Hold::new(&l.w.repo, 30);
    l.d.tt.push(pr(&pv()));
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    let meta = l.d.meta(&chat);
    let created = fixed(&meta);
    let plain_meta = l.d.meta(&plain);
    assert_eq!(meta["kind"], "onboarding", "{meta}");
    assert!(plain_meta.get("kind").is_none(), "{plain_meta}");
    let keys = |v: &Value| {
        let mut k: Vec<String> = v.as_object().expect("object").keys().cloned().collect();
        k.retain(|k| k != "kind");
        k.sort();
        k
    };
    assert_eq!(keys(&meta), keys(&plain_meta));
    assert!(meta.get("title").is_none());
    hold.release();
    ended(&l.d, &chat).await;
    for (id, want) in [(&plain, "chat"), (&chat, "onboarding")] {
        assert_eq!(info(&mut c, id).await["kind"], want);
        let got = on_chat(&mut c, "chat.get", id).await;
        assert_eq!(got["result"]["kind"], want, "{got}");
    }
    let i = info(&mut c, &chat).await;
    assert!(i.get("title").is_none(), "{i}");
    assert_eq!(fixed(&l.d.meta(&chat)), created, "after the run");
    assert_eq!(
        refused(&set_mode(&mut c, &chat, "auto").await),
        "onboardingChat"
    );
    assert_eq!(fixed(&l.d.meta(&chat)), created, "after setMode");
    drop(c);
    let l = l.restart(&Opts::default()).await;
    let mut c = l.d.ready().await;
    assert_eq!(info(&mut c, &chat).await["kind"], "onboarding");
    assert_eq!(fixed(&l.d.meta(&chat)), created, "after a restart");
}

/// T-O7-06: no onboarding call without `onboarding.start`: plain chats, a second client, the config methods and a restart make none, nor does Skip's `projectConfig.set` (N1, G7).
#[tokio::test]
async fn t06_no_call_without_start() {
    let l = L::new("t06");
    let mut c = l.d.ready().await;
    let (_, project) = new_chat(&mut c, &l.w.repo).await;
    let mut c2 = l.d.ready().await;
    let _ = listed(&mut c2).await;
    let got = c
        .call("projectConfig.get", json!({ "projectId": project }))
        .await;
    assert_eq!(got["result"]["status"]["exists"], false, "{got}");
    drop((c, c2));
    let l = l.restart(&Opts::default()).await;
    let mut c = l.d.ready().await;
    let _ = new_chat(&mut c, &l.w.repo).await;
    let defaults = config_with(&mut c, &project, &json!({})).await;
    let _ = set_config(&mut c, &project, defaults).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(l.requests(), 0);
    assert!(onboarding_chats(&mut c).await.is_empty());
}

/// T-O7-07: G2's refusals, each creating no chat, chat folder, project file or request (G2, P1, P3).
#[tokio::test]
async fn t07_refusals_create_nothing() {
    let l = L::new("t07");
    let mut c = l.d.ready().await;
    let _ = refused_row(&l, &mut c, &l.w.plain, "readOnly", "a").await;
    let (known, _) = new_chat(&mut c, &l.w.victim).await;
    settled(&l.d, &known).await;
    let _ = refused_row(&l, &mut c, &l.w.victim, "readOnly", "b").await;

    let sub = repo_beside(&l.w, "sub");
    let gm = repo_beside(&l.w, "gm");
    put(
        &gm,
        ".gitmodules",
        "[submodule \"x\"]\n\tpath = x\n\turl = ../sub\n",
    );
    commit_all(&gm);
    let _ = refused_row(&l, &mut c, &gm, "readOnly", "c").await;
    let lfs = repo_beside(&l.w, "lfs");
    put(
        &lfs,
        ".gitattributes",
        "*.bin filter=lfs diff=lfs merge=lfs -text\n",
    );
    commit_all(&lfs);
    let _ = refused_row(&l, &mut c, &lfs, "readOnly", "d").await;

    let merging = repo_beside(&l.w, "merging");
    git(&merging, &["checkout", "-q", "-b", "side"]);
    put(&merging, "README.md", "# side\n");
    commit_all(&merging);
    git(&merging, &["checkout", "-q", "-"]);
    put(&merging, "README.md", "# main\n");
    commit_all(&merging);
    let out = std::process::Command::new("git")
        .args(["merge", "side"])
        .current_dir(&merging)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
        .output()
        .expect("git merge");
    assert!(!out.status.success(), "the merge conflicts: {out:?}");
    assert!(merging.join(".git/MERGE_HEAD").exists());
    let _ = refused_row(&l, &mut c, &merging, "readOnly", "e").await;

    let shallow = l.w.base.join("shallow");
    let url = format!("file:///{}", sub.display().to_string().replace('\\', "/"));
    let url = url.replace("file:////?/", "file:///");
    git(
        &l.w.base,
        &["clone", "-q", "--depth", "1", &url, &folder(&shallow)],
    );
    assert!(shallow.join(".git/shallow").exists());
    let _ = refused_row(&l, &mut c, &shallow, "readOnly", "f").await;

    let (plain, _) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &plain).await;
    let inside = clone_dir(&l.d, &plain);
    let _ = refused_row(&l, &mut c, &inside, "readOnly", "g").await;

    let (_, project) = new_chat(&mut c, &repo_beside(&l.w, "cfg")).await;
    let cfg = l.w.base.join("cfg");
    let defaults = config_with(&mut c, &project, &json!({})).await;
    let _ = set_config(&mut c, &project, defaults).await;
    outed(&l.d, &project);
    config_state(&mut c, &project, "changedOutside").await;
    let _ = refused_row(&l, &mut c, &cfg, "configHeld", "i").await;
    bad(&l.d, &project);
    config_state(&mut c, &project, "unreadable").await;
    let _ = refused_row(&l, &mut c, &cfg, "configUnreadable", "j").await;

    let hold = Hold::new(&l.w.repo, 30);
    let (running, _) = ob(&mut c, &l.w.repo).await;
    let _ = refused_row(&l, &mut c, &l.w.repo, "onboardingRunning", "k").await;
    let _ = on_chat(&mut c, "chat.cancel", &running).await;
    hold.release();

    let ask = asking(&l, &mut c, "ask").await;
    let r = refused_row(&l, &mut c, &ask, "projectAskPending", "l").await;
    assert!(r["error"]["data"]["askId"].is_string(), "{r}");
    let missing = l.w.base.join("missing");
    let _ = refused_row(&l, &mut c, &missing, "folderNotFound", "m").await;
}

/// T-O7-08: G2's order: resolution first, then the clone check, then the config's state, then the active check; each refusal creates nothing (G2).
#[tokio::test]
async fn t08_checks_in_order() {
    let l = L::new("t08");
    let mut c = l.d.ready().await;
    let (plain, project) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &plain).await;
    let defaults = config_with(&mut c, &project, &json!({})).await;
    let _ = set_config(&mut c, &project, defaults).await;
    let hold = Hold::new(&l.w.repo, 40);
    let (running, _) = ob(&mut c, &l.w.repo).await;
    outed(&l.d, &project);
    config_state(&mut c, &project, "changedOutside").await;
    let _ = refused_row(&l, &mut c, &l.w.repo, "configHeld", "a").await;
    bad(&l.d, &project);
    config_state(&mut c, &project, "unreadable").await;
    let _ = refused_row(&l, &mut c, &l.w.repo, "configUnreadable", "b").await;
    let _ = on_chat(&mut c, "chat.cancel", &running).await;
    hold.release();

    let gm = repo_beside(&l.w, "gm");
    let (known, gm_project) = new_chat(&mut c, &gm).await;
    settled(&l.d, &known).await;
    let defaults = config_with(&mut c, &gm_project, &json!({})).await;
    let _ = set_config(&mut c, &gm_project, defaults).await;
    put(
        &gm,
        ".gitmodules",
        "[submodule \"x\"]\n\tpath = x\n\turl = ../x\n",
    );
    commit_all(&gm);
    outed(&l.d, &gm_project);
    config_state(&mut c, &gm_project, "changedOutside").await;
    let _ = refused_row(&l, &mut c, &gm, "readOnly", "c").await;

    let ask = asking(&l, &mut c, "ask").await;
    put(
        &ask,
        ".gitmodules",
        "[submodule \"x\"]\n\tpath = x\n\turl = ../x\n",
    );
    commit_all(&ask);
    let _ = refused_row(&l, &mut c, &ask, "projectAskPending", "d").await;
}

/// T-O7-14: a start on R\src keeps that folder for the chat while the run lists and reads from the clone root; the project's path and a subfolder start the same project; a git folder new to svapna gains exactly one project file (G1, G2, G6).
#[tokio::test]
async fn t14_folder_and_start_folder() {
    let l = L::new("t14");
    let mut c = l.d.ready().await;
    l.d.tt.push_all([rf("src/a.js"), rf("a.js"), pr(&pv())]);
    let src = l.w.repo.join("src");
    let (chat, project) = ob(&mut c, &src).await;
    ended(&l.d, &chat).await;
    assert_eq!(l.d.meta(&chat)["folder"], folder(&src));
    let records = l.d.messages(&chat);
    let notes = of(&records, "harnessNote");
    let listing = notes
        .iter()
        .find(|n| n["kind"] == "onboardingListing")
        .expect("the listing note");
    let text = listing.to_string();
    assert!(
        text.contains("README.md") && text.contains("src/"),
        "{text}"
    );
    let results = of(&records, "toolResult");
    assert_eq!(results.len(), 3, "{results:#?}");
    assert_eq!(results[0]["outcome"], "ok");
    assert!(
        results[0].to_string().contains("SENT-SRC"),
        "{}",
        results[0]
    );
    assert_eq!(results[1]["outcome"], "error", "{}", results[1]);
    let (_, same) = accepted(&mut c, &l.w.repo).await;
    assert_eq!(same, project);

    let new = repo_beside(&l.w, "new");
    let before = project_files(&l.d);
    l.d.tt.push(pr(&pv()));
    let (fresh, fresh_project) = ob(&mut c, &new).await;
    let after = project_files(&l.d);
    let added: Vec<&String> = after.iter().filter(|f| !before.contains(f)).collect();
    assert_eq!(added.len(), 1, "{added:?}");
    assert!(added[0].starts_with(&fresh_project), "{added:?}");
    ended(&l.d, &fresh).await;
}

/// T-O7-67: Skip's `projectConfig.set` on NOCFG writes every default and makes no call; with a file present the same `set` is `hashMismatch`; `onboarding.start` is still accepted after it (W2, C3, G7).
#[tokio::test]
async fn t67_skip() {
    let l = L::new("t67");
    let mut c = l.d.ready().await;
    let (plain, project) = new_chat(&mut c, &l.w.repo).await;
    settled(&l.d, &plain).await;
    let got = c
        .call("projectConfig.get", json!({ "projectId": project }))
        .await;
    assert_eq!(got["result"]["status"]["exists"], false);
    let defaults = got["result"]["config"].clone();
    let skip = json!({ "projectId": project, "baseHash": null, "config": defaults });
    let r = c.call("projectConfig.set", skip.clone()).await;
    assert!(r["result"]["hash"].is_string(), "{r}");
    let after = c
        .call("projectConfig.get", json!({ "projectId": project }))
        .await;
    assert_eq!(after["result"]["status"]["exists"], true);
    assert_eq!(after["result"]["config"], defaults);
    let status = c
        .notes
        .iter()
        .find(|n| n["method"] == "projectConfig.status" && n["params"]["exists"] == true);
    assert!(status.is_some(), "{:#?}", c.notes);
    let bytes = std::fs::read(config_path(&l.d, &project)).expect("file");
    let again = c.call("projectConfig.set", skip).await;
    assert_eq!(refused(&again), "hashMismatch");
    assert_eq!(
        std::fs::read(config_path(&l.d, &project)).expect("file"),
        bytes
    );
    assert_eq!(l.requests(), 0);
    l.d.tt.push(pr(&pv()));
    let (chat, _) = ob(&mut c, &l.w.repo).await;
    ended(&l.d, &chat).await;
}
