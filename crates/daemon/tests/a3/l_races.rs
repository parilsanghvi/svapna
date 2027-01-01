//! What another program does between the engine's look at a script, the open and the run, and a workspace that changes under a run: T-A3-15, 56, 57, 63, 68.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;

use crate::b_degraded::{ASKO, force_state};
use crate::g_scripts::{AO, CHANGED, commit, known, scripts};
use crate::h::*;

type Act = Box<dyn FnOnce(&Path) + Send>;

/// Changes a file once, right before the predicate opens it (SEAM-HOLD-S).
#[derive(Clone, Default)]
struct Race(Arc<Mutex<Option<(&'static str, Act)>>>);

impl Race {
    fn slot(&self) -> std::sync::MutexGuard<'_, Option<(&'static str, Act)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn opts(&self) -> Opts {
        let race = self.clone();
        Opts {
            before_open: Some(Arc::new(move |path: &Path| race.reached(path))),
            ..Opts::default()
        }
    }

    fn reached(&self, path: &Path) {
        let taken = self.slot().take_if(|(name, _)| path.ends_with(name));
        if let Some((_, act)) = taken {
            act(path);
        }
    }

    fn arm(&self, name: &'static str, act: impl FnOnce(&Path) + Send + 'static) {
        *self.slot() = Some((name, Box::new(act)));
    }

    /// No case passes without its race.
    #[track_caller]
    fn happened(&self) {
        assert!(self.slot().is_none(), "the race never happened");
    }
}

async fn auto_on(label: &str, files: &[(&str, &[u8])], opts: &Opts) -> (World, A, Client, Chat) {
    let w = World::new(label);
    commit(&w, files);
    let a = A::start(&w, label, opts);
    let mut c = a.ready().await;
    let ca = chat_in(&a, &mut c, &w, "auto").await;
    (w, a, c, ca)
}

/// Whether this machine lets a test make a symbolic link (P1.4 G10).
fn links(w: &World) -> bool {
    let can = w.root.symlink_file("probe-link", "nowhere");
    if !can {
        println!("SKIPPED: needs Developer Mode or elevation for a symbolic link (P1.4 G10)");
    }
    can
}

fn relink(path: &Path, target: &Path) {
    std::fs::remove_file(path).expect("remove the script");
    std::os::windows::fs::symlink_file(target, path).expect("a symbolic link");
}

fn no_pins(a: &A, chat: &str) {
    let answer = stored(a, chat, "permissionAnswered")
        .pop()
        .expect("answered");
    assert!(answer.get("pins").is_none(), "{answer}");
}

/// T-A3-56 [L]: a script that is known, but deleted between the engine's look and the open, is not known.
#[tokio::test]
async fn t56_deleted_before_the_open() {
    let race = Race::default();
    let (_w, a, mut c, ca) = auto_on("t56r", &[], &race.opts()).await;
    race.arm("build.sh", |path| {
        std::fs::remove_file(path).expect("delete");
    });
    assert!(!known(&a, &mut c, &ca.id, "./build.sh").await);
    race.happened();
    std::fs::write(ca.clone.join("build.sh"), "echo build-ran\n").expect("put back");
    assert!(known(&a, &mut c, &ca.id, "./build.sh").await);
    a.fj.done();
}

/// T-A3-57 [L]: a rewrite tried right after the open fails with a sharing violation, and the script is known by its own bytes.
#[tokio::test]
async fn t57_a_rewrite_after_the_open_fails() {
    let (_w, a, mut c, ca) = auto_on("t57r", &[], &Opts::default()).await;
    let errors: Arc<Mutex<Vec<Option<i32>>>> = Arc::default();
    let seen = Arc::clone(&errors);
    let checked_out = std::fs::read(ca.clone.join("build.sh")).expect("the script");
    let hook = svapna_agent::seams::on_held(
        &ca.clone,
        Box::new(move |path| {
            let wrote = std::fs::write(path, "echo planted\n");
            let error = wrote.err().and_then(|e| e.raw_os_error());
            seen.lock().expect("errors").push(error);
        }),
    );
    assert!(known(&a, &mut c, &ca.id, "./build.sh").await);
    drop(hook);
    let errors = errors.lock().expect("errors").clone();
    assert!(!errors.is_empty(), "the script was never held");
    assert!(errors.iter().all(|e| *e == Some(32)), "{errors:?}");
    let now = std::fs::read(ca.clone.join("build.sh")).expect("the script");
    assert_eq!(now, checked_out);
    a.fj.done();
}

/// T-A3-63 [L] DM: a script found to be a symbolic link at the open is shown as `link` and nothing more; allowed once it runs unheld and unpinned, and it asks again.
#[tokio::test]
async fn t63_a_link_at_the_open() {
    let race = Race::default();
    let files: [(&str, &[u8]); 2] = [
        ("real.sh", b"echo real-ran\n"),
        ("ln.sh", b"echo plain-ran\n"),
    ];
    let (w, a, mut c, ca) = auto_on("t63r", &files, &race.opts()).await;
    if !links(&w) {
        return;
    }
    let real = ca.clone.join("real.sh");
    let link = ca.clone.join("ln.sh");
    for round in 0..2 {
        let target = real.clone();
        race.arm("ln.sh", move |path| relink(path, &target));
        script(&a, vec![rs("./ln.sh")]);
        let p = to_prompt(&a, &mut c, &ca.id).await;
        race.happened();
        assert_eq!(p["stop"]["kind"], "structural", "round {round}: {p}");
        assert_eq!(p["reasons"], json!(["unpinnedRun"]), "round {round}");
        assert_eq!(p["offers"], json!(AO), "round {round}");
        let views = scripts(&p);
        assert_eq!(views.len(), 1, "{p}");
        let view = views[0].as_object().expect("a view");
        assert_eq!(view.len(), 2, "only path and unheld: {p}");
        assert_eq!(view["unheld"], "link");
        let path = view["path"].as_str().expect("path");
        assert!(path.ends_with("ln.sh"), "{path}");
        answered(&mut c, &ca.id, &p, "allowOnce").await;
        let _ = finish(&a, &mut c, &ca.id).await;
        let (outcome, text) = results(&a, &ca.id).pop().expect("a result");
        assert_eq!(outcome, "ok", "round {round}: {text}");
        assert!(text.contains("real-ran"), "round {round}: {text}");
        no_pins(&a, &ca.id);
        std::fs::remove_file(&link).expect("remove the link");
        std::fs::write(&link, "echo plain-ran\n").expect("put back");
    }
    assert_eq!(a.fj.calls(), 0);
    a.fj.done();
}

/// T-A3-68 [L] DM: shown as a link, then a file with two links; shown held, then a link, before the answer or at its open: each ends as a changed target, and nothing runs or is pinned.
#[tokio::test]
async fn t68_links_between_prompt_and_answer() {
    let race = Race::default();
    let files: [(&str, &[u8]); 2] = [("real.sh", b"echo real-ran\n"), ("ln.sh", b"echo ln\n")];
    let (w, a, mut c, ca) = auto_on("t68r", &files, &race.opts()).await;
    if !links(&w) {
        return;
    }
    let real = ca.clone.join("real.sh");
    let link = ca.clone.join("ln.sh");
    let new = ca.clone.join("new.sh");
    let marker = ca.clone.join("ran-68");
    let text = "touch ran-68\n";
    for case in [
        "link to multiLink",
        "held to link",
        "held to link at the open",
    ] {
        let from_link = case == "link to multiLink";
        let command = if from_link {
            let target = real.clone();
            race.arm("ln.sh", move |path| relink(path, &target));
            "./ln.sh"
        } else {
            let _ = std::fs::remove_file(&new);
            std::fs::write(&new, text).expect("a new script");
            "./new.sh"
        };
        script(&a, vec![rs(command)]);
        let p = to_prompt(&a, &mut c, &ca.id).await;
        let shown = scripts(&p)[0].clone();
        if from_link {
            race.happened();
            assert_eq!(shown["unheld"], "link", "{case}: {p}");
            std::fs::remove_file(&link).expect("remove the link");
            std::fs::write(&link, text).expect("a regular file");
            std::fs::hard_link(&link, w.other.join("ln-2.sh")).expect("a second link");
        } else {
            assert!(shown["hash"].is_string(), "{case}: {p}");
            if case == "held to link" {
                relink(&new, &real);
            } else {
                let target = real.clone();
                race.arm("new.sh", move |path| relink(path, &target));
            }
        }
        answered(&mut c, &ca.id, &p, "allowOnce").await;
        let _ = finish(&a, &mut c, &ca.id).await;
        race.happened();
        let got = results(&a, &ca.id).pop().expect("a result");
        assert_eq!(got, ("error".to_owned(), CHANGED.to_owned()), "{case}");
        no_pins(&a, &ca.id);
        assert!(!marker.exists(), "{case}: nothing ran");
    }
    assert_eq!(a.fj.calls(), 0);
    a.fj.done();
}

/// T-A3-15 [D]: a workspace that stops being ready during a run makes the next command a `degraded` prompt with Ask's offers, and no judge call.
#[tokio::test]
async fn t15_no_clone_during_a_run() {
    let (_w, a, mut c, ca) = auto_on("t15r", &[], &Opts::default()).await;
    for (i, state) in [
        WorkspaceState::ReadOnly,
        WorkspaceState::Failed,
        WorkspaceState::Damaged,
    ]
    .into_iter()
    .enumerate()
    {
        a.fj.out(ask("machineState"));
        a.tt.push_all([
            rs(&format!("echo before-{i}")),
            rs(&format!("echo after-{i}")),
            cut_off("part"),
        ]);
        let p = to_prompt(&a, &mut c, &ca.id).await;
        assert_eq!(p["stop"]["kind"], "judge", "{state:?}: {p}");
        force_state(&a, &ca.id, state);
        answered(&mut c, &ca.id, &p, "deny").await;
        let p = next_prompt(&mut c, &ca.id).await;
        no_clone(&p);
        force_state(&a, &ca.id, WorkspaceState::Ready);
        answered(&mut c, &ca.id, &p, "deny").await;
        let _ = finish(&a, &mut c, &ca.id).await;
        assert_eq!(a.fj.calls(), i + 1, "{state:?}: only the first command");
    }
    assert!(stored(&a, &ca.id, "autoVerdict").is_empty());
    a.fj.done();
}

fn no_clone(p: &Value) {
    assert_eq!(
        p["stop"],
        json!({ "kind": "degraded", "causes": ["noClone"] }),
        "{p}"
    );
    assert_eq!(p["offers"], json!(ASKO), "{p}");
}

/// T-A3-15 [D]: a run that starts with no ready workspace, a clone still in the making or a folder without git, is judged as Ask, with no judge call.
#[tokio::test]
async fn t15_no_clone_from_the_start() {
    let (w, a, mut c, ca) = auto_on("t15s", &[], &Opts::default()).await;
    let plain = w.root.dir("plain");
    std::fs::write(plain.join("a.txt"), "a\n").expect("a file");
    let (cp, project) = new_chat(&mut c, &plain).await;
    assert_eq!(clone_of(&a, &cp).await, None);
    assert_eq!(ack(&mut c, &project).await["result"], json!({}));
    let r = set_mode(&mut c, &cp, "auto").await;
    assert_eq!(r["result"], json!({}));
    let outside = json!({ "path": w.other.join("a.txt").display().to_string() });
    force_state(&a, &ca.id, WorkspaceState::Preparing);
    for chat in [&ca.id, &cp] {
        a.tt.push_all([one("read_file", &outside), cut_off("part")]);
        let p = to_prompt(&a, &mut c, chat).await;
        no_clone(&p);
        if *chat == ca.id {
            force_state(&a, &ca.id, WorkspaceState::Ready);
        }
        answered(&mut c, chat, &p, "deny").await;
        let _ = finish(&a, &mut c, chat).await;
    }
    assert_eq!(a.fj.calls(), 0, "FJ-0");
    a.fj.done();
}
