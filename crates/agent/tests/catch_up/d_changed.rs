//! What counts as the user's change: T-CU-22 to 25.

use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_agent::seams::CatchUpStep;
use svapna_agent::workspace::{self, BringTrigger, CatchUpLimits};

use crate::b_branch::{X, empty_world};
use crate::c::*;
use crate::local::{brief, reads};

/// The checks every call in the folder must pass: a read, with the settings that keep it one.
fn only_reads(w: &W, spy: &Spy, what: &str) {
    let calls: Vec<Value> = spy
        .calls()
        .into_iter()
        .filter(|c| reads(c, &w.lab.repo))
        .collect();
    assert!(!calls.is_empty(), "{what}");
    let known = [
        "cat-file",
        "check-attr",
        "check-ignore",
        "config",
        "hash-object",
        "ls-files",
        "ls-tree",
        "rev-parse",
        "show-ref",
        "status",
        "symbolic-ref",
        "var",
    ];
    for call in &calls {
        let sub = call["sub"].as_str().expect("sub");
        let said = brief(std::slice::from_ref(call));
        assert!(known.contains(&sub), "{what}: {said:?}");
        let args: Vec<&str> = call["args"]
            .as_array()
            .expect("args")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(!args.contains(&"-w"), "{what}: {said:?}");
        assert!(args.contains(&"core.fsmonitor=false"), "{what}: {said:?}");
        assert_eq!(
            call["env"]["GIT_OPTIONAL_LOCKS"],
            json!("0"),
            "{what}: {said:?}"
        );
    }
}

/// T-CU-22: the folder is only read, and nothing planted there runs (L1).
#[test]
fn t22_only_read() {
    let (w, tip) = done1("cu22");
    w.user_edits();
    w.lab.plant_checkout_hooks();
    let monitor = w.lab.markers.join("monitor.sh");
    std::fs::write(&monitor, w.lab.marker_script("fsmonitor")).expect("monitor");
    let monitor = p(&monitor).replace('\\', "/");
    let config = w.co(".git/config");
    let mut text = std::fs::read_to_string(&config).expect("config");
    text.push_str(&format!(
        "[core]\n\tfsmonitor = \"{monitor}\"\n[alias]\n\tstatus = \"!sh '{monitor}'\"\n"
    ));
    std::fs::write(&config, text).expect("config");
    let lock = lock_all(&w.co("src/a.txt"));
    let (up, spy) = w.catch_spied(&json!({}));
    drop(lock);
    w.is_skip(&up, "locked", None, &["src/a.txt"]);
    only_reads(&w, &spy, "a skip");
    let (up, spy) = w.catch_spied(&json!({}));
    let base = w.taken(&up, Some(&tip), &user_want());
    only_reads(&w, &spy, "a take");
    put(&w.lab.repo, ".git/HEAD", "ref: refs/heads/feature-x\n");
    let id = w.lab.hg(&w.lab.repo, &["rev-parse", "main"]);
    put(&w.lab.repo, ".git/refs/heads/feature-x", id + "\n");
    let (up, spy) = w.catch_spied(&json!({}));
    w.is_elsewhere(&up, "on X");
    only_reads(&w, &spy, "elsewhere");
    put(&w.lab.repo, ".git/HEAD", "ref: refs/heads/main\n");
    let start = w.open(T2);
    assert_eq!(start, base);
    put(&w.clone, "sub/d.txt", "again\n");
    w.close(T2, "abandoned", &start);
    put(&w.lab.repo, "late.txt", "late\n");
    let (up, spy) = w.catch_spied(&json!({}));
    w.is_skip(&up, "waiting", None, &[]);
    only_reads(&w, &spy, "a waiting look");
    w.lab.no_marker();
}

/// T-CU-22: the folder's lock is free while the commit is made and the copy is moved.
#[test]
fn t22_the_lock_is_free_after_the_look() {
    let (mut w, tip) = done1("cu22l");
    let (first, clone) = (w.chat.clone(), w.clone.clone());
    let (chat, _, own) = w.lab.ready();
    (w.chat, w.clone) = (chat, own);
    w.next(T2, "done", |c| {
        put(c, "from-b.txt", "b\n");
    });
    let other = std::mem::replace(&mut w.chat, first);
    w.clone = clone;
    w.user_edits();
    for step in [CatchUpStep::Looked, CatchUpStep::Started] {
        let (env, home, other) = (w.lab.env.clone(), w.lab.home.clone(), other.clone());
        let mut left = Some((env, home, other));
        let at = step.clone();
        let hook = on_step(move |now| {
            if *now != at {
                return;
            }
            let Some((env, home, other)) = left.take() else {
                return;
            };
            let (done, is_done) = mpsc::channel();
            std::thread::spawn(move || {
                let store = svapna_store::Store::open(&home);
                let o = workspace::bring_back(&env, &store, &other, BringTrigger::Click);
                let _ = done.send(o.map_err(|e| e.to_string()));
            });
            let o = is_done.recv_timeout(Duration::from_secs(60));
            o.expect("the lock is held").expect("the other chat");
        });
        let up = w.catch_moving();
        drop(hook);
        assert_eq!(json!(up.events[0])["type"], json!("caughtUp"), "{step:?}");
        put(&w.lab.repo, "again.txt", "again\n");
    }
    assert!(w.co("from-b.txt").is_file(), "the other chat's work is in");
    assert_ne!(w.lab.hg(&w.clone, &["rev-parse", "HEAD"]), tip);
}

/// T-CU-23 a: USER.
#[test]
fn t23_a_the_users_edits() {
    let (w, tip) = done1("cu23a");
    w.user_edits();
    let base = w.taken(&w.catch(), Some(&tip), &user_want());
    assert_eq!(w.next_start(), Some(base));
    w.mirrors(&[], &[], "after USER");
    w.catches_nothing("again");
}

/// One row: the user's edits after DONE1, and the lists that must follow; none at all is NOTHING.
fn t23_row(row: &str, user: impl FnOnce(&W), want: &Want<'_>) {
    let (w, tip) = done1(&format!("cu23{row}"));
    user(&w);
    if want.added.len() + want.changed.len() + want.deleted.len() == 0 {
        w.catches_nothing(row);
        return;
    }
    w.taken(&w.catch(), Some(&tip), want);
}

fn commit_all(w: &W) {
    w.user(&["add", "-A"]);
    w.user(&["commit", "-q", "-m", "u"]);
}

const NONE: Want<'static> = Want {
    added: &[],
    changed: &[],
    deleted: &[],
    left: &[],
    beside: &[],
};
const A: Want<'static> = Want {
    changed: &["src/a.txt"],
    ..NONE
};

rows! { t23_row:
    t23_b_committed("b", |w| {
        put(&w.lab.repo, "src/a.txt", "u\n");
        commit_all(w);
    }, &A);
    t23_c_staged_and_edited_again("c", |w| {
        put(&w.lab.repo, "src/a.txt", "version 1\n");
        w.user(&["add", "src/a.txt"]);
        put(&w.lab.repo, "src/a.txt", "version 2\n");
    }, &A);
    t23_d_staged_as_deleted("d", |w| { w.user(&["rm", "-q", "--cached", "src/a.txt"]); }, &NONE);
    t23_e_committed_then_put_back("e", |w| {
        let old = read(&w.co("src/a.txt"));
        put(&w.lab.repo, "src/a.txt", "u\n");
        commit_all(w);
        put(&w.lab.repo, "src/a.txt", old);
    }, &NONE);
    t23_f_svapnas_own_work("f1", |_| {}, &NONE);
    t23_f_svapnas_own_work_committed("f2", commit_all, &NONE);
    t23_g_svapnas_work_reset("g", |w| { w.user(&["reset", "-q", "--hard"]); },
        &Want { changed: &["sub/d.txt"], ..NONE });
    t23_h_renamed("h", |w| { w.user(&["mv", "src/a.txt", "src/z.txt"]); },
        &Want { added: &["src/z.txt"], deleted: &["src/a.txt"], ..NONE });
    t23_i_only_the_time("i1", |w| {
        let bytes = read(&w.co("src/a.txt"));
        put(&w.lab.repo, "src/a.txt", bytes);
        set_mtime(&w.co("src/a.txt"), std::time::SystemTime::now() + Duration::from_secs(60));
    }, &NONE);
    t23_i_only_the_mode("i2", |w| {
        w.user(&["update-index", "--chmod=+x", "src/a.txt"]);
        w.user(&["commit", "-q", "-m", "mode"]);
    }, &NONE);
    t23_j_the_mode_with_an_edit("j", |w| {
        w.user(&["update-index", "--chmod=+x", "src/a.txt"]);
        w.user(&["commit", "-q", "-m", "mode"]);
        put(&w.lab.repo, "src/a.txt", "u\n");
        put(&w.lab.repo, "src/new.txt", "n\n");
    }, &Want { added: &["src/new.txt"], ..A });
    t23_o_empty_and_binary("o", |w| {
        put(&w.lab.repo, "src/a.txt", "");
        put(&w.lab.repo, "bin.dat", b"\0\r\r\n\xff\0");
    }, &Want { added: &["bin.dat"], ..A });
}

/// T-CU-23 k: the mode is the one HEAD has now, not the base's.
#[test]
fn t23_k_the_mode_of_head() {
    let w = world("cu23k");
    w.user(&["update-index", "--chmod=+x", "src/a.txt"]);
    w.user(&["commit", "-q", "-m", "x"]);
    let w = again(w);
    let on = w.next_start().expect("a start");
    assert_eq!(w.lab.tree(&w.clone, &on)["src/a.txt"].0, "100755");
    w.user(&["update-index", "--chmod=-x", "src/a.txt"]);
    w.user(&["commit", "-q", "-m", "-x"]);
    put(&w.lab.repo, "src/a.txt", "u\n");
    let base = w.taken(&w.catch(), Some(&on), &A);
    assert_eq!(w.lab.tree(&w.clone, &base)["src/a.txt"].0, "100644");
}

/// T-CU-23 l: a first take on a repo with no commit has no parent when nothing came before.
#[test]
fn t23_l_nothing_before() {
    let w = empty_world("cu23l");
    put(&w.lab.repo, "one.txt", "1\n");
    let on = w.next_start();
    let want = Want {
        added: &["one.txt"],
        ..NONE
    };
    w.taken(&w.catch(), on.as_deref(), &want);
}

/// T-CU-23 m: a file the copy never got, since it was locked when the chat began.
#[test]
fn t23_m_locked_at_the_start() {
    let w = world("cu23m");
    put(&w.lab.repo, "notes.txt", "notes\n");
    let lock = lock_all(&w.co("notes.txt"));
    let w = again(w);
    drop(lock);
    let on = w.next_start().expect("a start");
    assert!(!w.clone.join("notes.txt").exists(), "the control");
    let want = Want {
        added: &["notes.txt"],
        ..NONE
    };
    w.taken(&w.catch(), Some(&on), &want);
}

/// T-CU-23 n: a file git leaves out of the folder on purpose isn't gone (Q13).
#[test]
fn t23_n_a_sparse_checkout() {
    let (w, tip) = done1("cu23n");
    w.user(&["checkout", "-q", "sub/d.txt"]);
    put(&w.lab.repo, "sub/d.txt", "pulled\n");
    w.user(&["commit", "-q", "-am", "pulled"]);
    w.user(&["update-index", "--skip-worktree", "sub/d.txt"]);
    rm(&w.co("sub/d.txt"));
    w.catches_nothing("only a file outside");
    put(&w.lab.repo, "src/a.txt", "u\n");
    let base = w.taken(&w.catch(), Some(&tip), &A);
    assert!(w.in_copy(&base, "sub/d.txt").is_some());
}

/// T-CU-23 p: a link in HEAD, an ordinary file on disk (Q25): never taken as a link.
#[test]
fn t23_p_a_link_in_head() {
    let (w, tip) = done1("cu23p");
    let blob = w
        .lab
        .hg_stdin(&w.lab.repo, &["hash-object", "-w", "--stdin"], b"src/a.txt");
    let entry = format!("120000,{blob},ln");
    w.user(&["update-index", "--add", "--cacheinfo", &entry]);
    w.user(&["commit", "-q", "-m", "a link"]);
    put(&w.lab.repo, "ln", "src/a.txt");
    w.catches_nothing("a link as a small file");
    put(&w.lab.repo, "ln", "words\n");
    w.catches_nothing("edited, and still a link for git");
    w.user(&["rm", "-q", "--cached", "ln"]);
    w.user(&["add", "ln"]);
    let want = Want {
        added: &["ln"],
        ..NONE
    };
    w.taken(&w.catch(), Some(&tip), &want);
}

/// T-CU-24 a, b: CRLF on disk and LF in the blobs (L5, acceptance 1).
#[test]
fn t24_a_b_autocrlf() {
    let w = crlf_world("cu24a");
    let tip = first_task(&w);
    let text = numbered("a", 10) + "u\n";
    put(&w.lab.repo, "src/a.txt", crlf(&text));
    put(&w.lab.repo, "src/new.txt", "n1\nn2\n");
    rm(&w.co("src/c.txt"));
    put(&w.lab.repo, "src/b.txt", crlf(&numbered("b", 10)));
    let want = Want {
        added: &["src/new.txt"],
        changed: &["src/a.txt"],
        deleted: &["src/c.txt"],
        ..NONE
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    assert_eq!(w.blob(&base, "src/a.txt"), w.lab.blob_id(text.as_bytes()));
    assert_eq!(read(&w.clone.join("src/a.txt")), crlf(&text).as_bytes());
    assert_eq!(read(&w.clone.join("src/new.txt")), b"n1\r\nn2\r\n");
    put(&w.lab.repo, "src/a.txt", &text);
    w.catches_nothing("the other endings only");
}

/// T-CU-24 c, d: with `autocrlf` off the bytes count, and an attributes file brings in no other.
#[test]
fn t24_c_d_the_bytes_and_the_attributes() {
    let (w, tip) = done1("cu24c");
    put(&w.lab.repo, "src/a.txt", crlf(&numbered("a", 10)));
    let base = w.taken(&w.catch(), Some(&tip), &A);
    assert_eq!(read(&w.clone.join("src/a.txt")), read(&w.co("src/a.txt")));
    put(&w.lab.repo, "src/a.txt", numbered("a", 10));
    let base = w.taken(&w.catch(), Some(&base), &A);
    put(&w.lab.repo, ".gitattributes", "*.txt text eol=crlf\n");
    let want = Want {
        added: &[".gitattributes"],
        ..NONE
    };
    w.taken(&w.catch(), Some(&base), &want);
}

/// T-CU-24 e, f: other line-ending settings stop the look, also with no file changed (L3).
#[test]
fn t24_e_f_other_settings() {
    let (w, tip) = done1("cu24e");
    w.user(&["config", "core.autocrlf", "true"]);
    w.skips("lineEndings", None, &[]);
    put(&w.lab.repo, "src/a.txt", "u\n");
    w.catches_nothing("said once");
    w.user(&["config", "core.autocrlf", "false"]);
    w.user(&["config", "core.eol", "crlf"]);
    w.catches_nothing("core.eol, the same reason");
    w.user(&["config", "--unset", "core.eol"]);
    let global = w.lab.base().join("other.gitconfig");
    std::fs::write(&global, "[core]\n\teol = crlf\n").expect("global");
    let kinds = w.kinds().len();
    let (up, _) = w.catch_spied(&json!({ "env": { "GIT_CONFIG_GLOBAL": p(&global) } }));
    assert!(up.events.is_empty() && w.kinds().len() == kinds, "{up:?}");
    w.taken(&w.catch(), Some(&tip), &A);
}

/// A folder and its chat with `autocrlf` and `eol` set nowhere.
pub fn no_settings_world(label: &str, setup: impl FnOnce(&Lab)) -> W {
    let mut lab = Lab::new(&format!("p28-{label}"));
    lab.hg(&lab.repo, &["init", "-q"]);
    lab.put("src/a.txt", "a\n");
    setup(&lab);
    lab.hg(&lab.repo, &["add", "-A"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "c1"]);
    let empty = lab.base().join("empty.gitconfig");
    std::fs::write(&empty, "").expect("global");
    let spy = lab.spy(&json!({ "env": {
        "GIT_CONFIG_GLOBAL": p(&empty), "GIT_CONFIG_NOSYSTEM": "1",
    } }));
    lab.env = lab.env_with_git(Some(spy.exe));
    let (chat, _, clone) = lab.ready();
    let out = lab.victim.clone();
    W {
        lab,
        chat,
        clone,
        out,
    }
}

/// T-CU-24 g: neither setting anywhere, at the start and now.
#[test]
fn t24_g_no_setting() {
    let w = no_settings_world("cu24g", |_| {});
    let on = w.next_start().expect("a start");
    put(&w.lab.repo, "src/a.txt", "u\n");
    w.taken(&w.catch(), Some(&on), &A);
}

const LOCK: &str = "package-lock.json";

/// A chat whose install changed `package-lock.json`, added `gen.txt` and deleted `old.txt`; answers the install commit.
fn installed(label: &str) -> (W, String) {
    let w = world_with(label, |lab| {
        lab.put(LOCK, "lock 1\n");
        lab.put("old.txt", "old\n");
    });
    install(w)
}

fn install(w: W) -> (W, String) {
    put(&w.clone, LOCK, "lock by the install\n");
    put(&w.clone, "gen.txt", "made by the install\n");
    rm(&w.clone.join("old.txt"));
    w.lab.hg(&w.clone, &["add", "-A"]);
    w.lab
        .hg(&w.clone, &["commit", "-q", "-m", "svapna install"]);
    let commit = w.lab.hg(&w.clone, &["rev-parse", "HEAD"]);
    std::fs::copy(w.clone.join(".git/index"), w.own_index()).expect("svapna's index");
    let mut record = w.lab.record(&w.chat);
    record.install_commit = Some(commit.clone());
    w.lab
        .store
        .write_workspace(&w.chat, &record)
        .expect("the install");
    (w, commit)
}

/// T-CU-25: what the install did isn't the user's change (L5, acceptance 12).
fn t25_row(row: &str, user: impl FnOnce(&W), added: &[&str], changed: &[&str], deleted: &[&str]) {
    let (w, commit) = installed(&format!("cu25{row}"));
    user(&w);
    put(&w.lab.repo, "src/a.txt", "u\n");
    let mut changed = [changed, &["src/a.txt"][..]].concat();
    changed.sort_unstable();
    let want = Want {
        added,
        changed: &changed,
        deleted,
        ..NONE
    };
    let base = w.taken(&w.catch(), Some(&commit), &want);
    assert_eq!(w.next_start(), Some(base));
}

rows! { t25_row:
    t25_a_untouched("a", |_| {}, &[], &[], &[]);
    t25_b_the_lock_file_edited("b", |w| drop(put(&w.lab.repo, LOCK, "lock by the user\n")),
        &[], &[LOCK], &[]);
    t25_d_the_lock_file_deleted("d", |w| rm(&w.co(LOCK)), &[], &[], &[LOCK]);
    t25_e_the_same_new_name("e", |w| drop(put(&w.lab.repo, "gen.txt", "by the user\n")),
        &[], &["gen.txt"], &[]);
    t25_f_the_deleted_file_edited("f", |w| drop(put(&w.lab.repo, "old.txt", "by the user\n")),
        &["old.txt"], &[], &[]);
    t25_g_the_same_edit("g", |w| {
        put(&w.lab.repo, LOCK, "lock by the install\n");
        put(&w.lab.repo, "gen.txt", "made by the install\n");
        rm(&w.co("old.txt"));
    }, &[], &[], &[]);
}

/// T-CU-25 h: versions the user hadn't committed when the chat began, committed now.
#[test]
fn t25_h_committed_since() {
    let w = world("cu25h");
    put(&w.lab.repo, LOCK, "lock 1\n");
    put(&w.lab.repo, "old.txt", "old\n");
    let (w, _) = install(again(w));
    commit_all(&w);
    w.catches_nothing("only a commit");
}

/// T-CU-25 a alone: five tasks in a row find nothing, and a bring-back holds no install change.
#[test]
fn t25_a_alone_is_nothing() {
    let (w, commit) = installed("cu25a5");
    for n in 0..5 {
        w.catches_nothing(&format!("task {n}"));
    }
    let tip = w.next(T1, "done", |c| {
        put(c, "src/a.txt", a_task());
    });
    let o = w.bring(BringTrigger::Closed(T1));
    brought(&w, &o, &[T1], &["src/a.txt"], Some("main"), &tip);
    assert_eq!(w.lab.name_status(&w.clone, &commit, &tip), ["M src/a.txt"]);
    w.catches_nothing("after a bring-back");
}

/// T-CU-25 c, i: once the install's version is no longer in the base, the baseline's one is a change again.
#[test]
fn t25_c_i_the_baselines_version_comes_back() {
    let want = Want {
        changed: &[LOCK],
        ..NONE
    };
    let (w, commit) = installed("cu25c");
    put(&w.lab.repo, LOCK, "lock by the user\n");
    let base = w.taken(&w.catch(), Some(&commit), &want);
    put(&w.lab.repo, LOCK, "lock 1\n");
    w.taken(&w.catch(), Some(&base), &want);

    let (w, _) = installed("cu25i");
    let tip = w.next(T1, "done", |c| {
        put(c, LOCK, "lock by svapna\n");
    });
    let h = held(w.bring(BringTrigger::Closed(T1)));
    is_brought(&w.press(&all(&h, Svapna)));
    put(&w.lab.repo, LOCK, "lock 1\n");
    w.taken(&w.catch(), Some(&tip), &want);
}

/// T-CU-33: the limits count candidates and bytes before anything is read (L11, Q19).
#[test]
fn t33_too_much() {
    let (w, tip) = done1("cu33");
    w.goes_to_new(X);
    w.goes_to("main");
    put(&w.lab.repo, "one.txt", "12345");
    put(&w.lab.repo, "two.txt", "12345");
    for n in 0..20 {
        put(&w.lab.repo, &format!("build/{n}.o"), "ignored\n");
    }
    let limits = |files, bytes| CatchUpLimits {
        files,
        bytes,
        ..CatchUpLimits::default()
    };
    for (what, limits) in [("files", limits(2, 1000)), ("bytes", limits(9, 10 + 3))] {
        let hook = on_step(move |step| {
            assert!(!matches!(step, CatchUpStep::Reading(_)), "{what}: opened");
        });
        let spy = w.lab.spy(&json!({}));
        let env = w.lab.env_with_git(Some(spy.exe.clone()));
        let kinds = w.kinds().len();
        let up = w.catch_with(&env, limits);
        drop(hook);
        if kinds == w.kinds().len() {
            assert!(up.events.is_empty(), "{what}: said once");
        } else {
            w.is_skip(&up, "tooMuch", None, &[]);
        }
        let hashed = spy.calls().iter().any(|c| c["sub"] == "hash-object");
        assert!(!hashed, "{what}: a file was hashed");
    }
    put(&w.lab.repo, ".env", vec![b'x'; 5000]);
    let up = w.catch_with(&w.lab.env, limits(4, 10 + 14));
    let want = Want {
        added: &["one.txt", "two.txt"],
        left: &[(".env", "secret")],
        ..NONE
    };
    w.taken(&up, Some(&tip), &want);
}
