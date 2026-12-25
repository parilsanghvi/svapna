//! The take: T-CU-35 and 37 to 40.

use serde_json::json;
use svapna_agent::workspace::{self, BringError, CatchUpLimits, WorkspaceError};
use svapna_protocol::WorkspaceState;

use crate::a_when::waiting;
use crate::b_branch::X;
use crate::c::*;
use crate::h::junction;

const A: &[&str] = &["src/a.txt"];

fn changed<'a>(paths: &'a [&'a str]) -> Want<'a> {
    Want {
        changed: paths,
        ..Want::default()
    }
}

/// T-CU-35: the folder's version wins over leftovers, and the rest of the copy stays (T1, T4, T6, Q17).
#[test]
fn t35_the_folder_wins() {
    let (w, tip) = done1("cu35");
    let c = w.clone.clone();
    put(&c, "src/a.txt", "a leftover of svapna\n");
    put(&c, "thing", "an untracked file\n");
    put(&c, "place/inside.txt", "an untracked folder\n");
    put(&c, "other.txt", "stays\n");
    put(&c, "build/out.bin", "stays too\n");
    put(&c, "app.log", "ignored in the copy\n");
    let r = w.lab.repo.clone();
    put(&r, "src/a.txt", "by the user\n");
    put(&r, "thing", "the user's\n");
    put(&r, "place", "a file here\n");
    put(&r, "app.log", "tracked by the user\n");
    w.user(&["add", "-f", "app.log"]);
    let want = Want {
        added: &["app.log", "place", "thing"],
        changed: A,
        beside: &["build/out.bin", "other.txt"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    for path in ["src/a.txt", "thing", "place", "app.log"] {
        assert_eq!(read(&c.join(path)), read(&w.co(path)), "{path}");
    }
    assert_eq!(read(&c.join("other.txt")), b"stays\n");
    assert_eq!(read(&c.join("build/out.bin")), b"stays too\n");
    assert_eq!(w.in_copy(&base, "other.txt"), None);
}

/// T-CU-37 a, b, c, g: what an agent can leave in the copy runs nothing and changes nothing of the commit (T3).
#[test]
fn t37_what_an_agent_left() {
    let (w, tip) = done1("cu37");
    let c = w.clone.clone();
    for name in crate::h::HOOKS {
        put(&c.join(".git/hooks"), name, w.lab.marker_script(name));
    }
    let run = w.lab.markers.join("run.sh");
    std::fs::write(&run, w.lab.marker_script("a planted program")).expect("run");
    let run = format!("sh '{}'", p(&run).replace('\\', "/"));
    for (key, value) in [
        ("core.fsmonitor", run.as_str()),
        ("filter.evil.clean", &run),
        ("filter.evil.smudge", &run),
        ("commit.gpgsign", "true"),
    ] {
        w.lab.hg(&c, &["config", key, value]);
    }
    put(&c, ".git/info/attributes", "* filter=evil\n");
    std::fs::create_dir(c.join("thing")).expect("thing");
    w.lab.hg(&c.join("thing"), &["init", "-q"]);
    put(&c, "thing/in.txt", "nested\n");
    let tree = w.lab.hg(&c, &["rev-parse", &format!("{tip}^{{tree}}")]);
    let own = w.lab.hg(
        &c,
        &["commit-tree", &tree, "-p", &tip, "-m", "svapna caught up"],
    );
    w.lab.hg(&c, &["update-ref", "refs/svapna/caught-up", &own]);
    let _ = std::fs::remove_file(w.lab.hits());
    put(&w.lab.repo, "thing", "the user's\n");
    put(&w.lab.repo, "src/a.txt", "u\n");
    let want = Want {
        added: &["thing"],
        changed: A,
        ..Want::default()
    };
    let up = w.catch();
    w.lab.no_marker();
    let base = w.taken(&up, Some(&tip), &want);
    let text = w.lab.commit_text(&c, &base);
    assert!(
        text.contains("author Paril Test <paril@example.test>"),
        "{text}"
    );
}

/// T-CU-37 c, d: staged files and commits of the agent's own never become the start.
#[test]
fn t37_d_commits_of_the_agent() {
    let (w, tip) = done1("cu37d");
    let c = w.clone.clone();
    put(&c, "mine.txt", "the agent's\n");
    w.lab.hg(&c, &["add", "mine.txt"]);
    w.lab.hg(&c, &["commit", "-q", "-m", "own work"]);
    put(&c, "staged.txt", "staged\n");
    w.lab.hg(&c, &["add", "staged.txt"]);
    w.lab.hg(&c, &["checkout", "-q", "--detach"]);
    put(&w.lab.repo, "src/a.txt", "u\n");
    let want = Want {
        changed: A,
        beside: &["mine.txt", "staged.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
    let branch = w.lab.hg(&c, &["symbolic-ref", "HEAD"]);
    let own = workspace::branch_name(&w.chat);
    assert_eq!(branch, format!("refs/heads/{own}"));
}

/// T-CU-37 e: the user's global signing and hooks don't touch svapna's commit.
#[test]
fn t37_e_global_settings() {
    let (w, tip) = done1("cu37e");
    let hooks = w.lab.base().join("global-hooks");
    for name in crate::h::HOOKS {
        put(&hooks, name, w.lab.marker_script(name));
    }
    let global = w.lab.base().join("signing.gitconfig");
    let folder = p(&hooks).replace('\\', "/");
    let text = format!("[commit]\n\tgpgsign = true\n[core]\n\thooksPath = \"{folder}\"\n");
    std::fs::write(&global, text).expect("global");
    put(&w.lab.repo, "src/a.txt", "u\n");
    let env = json!({ "env": { "GIT_CONFIG_GLOBAL": p(&global) } });
    let (up, _) = w.catch_spied(&env);
    w.lab.no_marker();
    w.taken(&up, Some(&tip), &changed(A));
}

fn is_damaged(w: &W, what: &str) {
    let before = w.folder();
    let why = w
        .catch_raw(&w.lab.env, CatchUpLimits::default(), None)
        .expect_err("refused");
    assert!(
        matches!(why, BringError::Workspace(WorkspaceError::Damaged { .. })),
        "{what}: {why:?}"
    );
    let state = w.lab.record(&w.chat).state;
    assert_eq!(state, WorkspaceState::Damaged, "{what}");
    w.same_folder(&before, what);
}

/// T-CU-37 f, 49 g: a `.git` that was replaced, or without the base commit, is never written to (K3, G4).
#[test]
fn t37_f_t49_g_a_copy_not_to_trust() {
    let (w, _) = done1("cu37f");
    put(&w.lab.repo, "src/a.txt", "u\n");
    let elsewhere = w.out.join("git");
    std::fs::rename(w.clone.join(".git"), &elsewhere).expect("away");
    junction(&w.clone.join(".git"), &elsewhere);
    let before = w.out_snap();
    is_damaged(&w, "a junction");
    assert_eq!(w.out_snap(), before);
    std::fs::remove_dir(w.clone.join(".git")).expect("the junction itself");

    let (w, tip) = done1("cu49g");
    put(&w.lab.repo, "src/a.txt", "u\n");
    let base = w.taken(&w.catch(), Some(&tip), &changed(A));
    remove_object(&w, &base);
    put(&w.lab.repo, "src/a.txt", "u2\n");
    is_damaged(&w, "no base");
}

/// Deletes a loose object of the copy.
pub fn remove_object(w: &W, id: &str) {
    let path = format!(".git/objects/{}/{}", &id[..2], &id[2..]);
    remove_all(&w.clone.join(path));
}

fn copy_exclude(w: &W) -> String {
    let text = read(&w.clone.join(".git/info/exclude"));
    String::from_utf8(text).expect("text")
}

/// T-CU-38 a to e: the copy's ignore rules follow the folder's, with no record and no flag (T5, Q17).
#[test]
fn t38_the_rules_follow() {
    let (w, _) = done1("cu38");
    let records = (w.tasks(), w.messages());
    put(&w.lab.repo, ".git/info/exclude", "local/\n");
    let folder = w.folder();
    let up = w.catch();
    assert!(up.events.is_empty(), "{:?}", up.events);
    w.same_folder(&folder, "the rules");
    assert_eq!((w.tasks(), w.messages()), records);
    let text = copy_exclude(&w);
    let (global, own) = (text.find("*.swp"), text.find("local/"));
    assert!(global.is_some() && global < own, "{text}");
    std::fs::write(&w.lab.excludes, "*.tmp2\n").expect("global");
    w.catch();
    let text = copy_exclude(&w);
    assert!(text.contains("*.tmp2") && !text.contains("*.swp"), "{text}");
    put(&w.clone, "local/x.txt", "ignored in the copy too\n");
    let start = w.open(T2);
    put(&w.clone, "src/a.txt", a_task());
    let r = workspace::commit_task(
        &w.lab.env,
        &w.lab.store,
        &w.chat,
        Some(&start),
        T2,
        "task",
        None,
    )
    .expect("commit");
    assert!(r.flags.is_empty(), "{:?}", r.flags);
    assert_eq!(r.changed.len(), 1, "{:?}", r.changed);

    let w = world("cu38e");
    waiting(&w);
    put(&w.lab.repo, ".git/info/exclude", "local/\n");
    assert!(w.catch().events.is_empty());
    assert!(copy_exclude(&w).contains("local/"), "with waiting work");
}

/// T-CU-38 f: a look that doesn't end leaves them.
#[test]
fn t38_f_a_look_that_does_not_end() {
    let (w, _) = done1("cu38f");
    let old = copy_exclude(&w);
    put(&w.lab.repo, ".git/info/exclude", "local/\n");
    put(&w.lab.repo, "src/a.txt", "u\n");
    let lock = lock_all(&w.co("src/a.txt"));
    let up = w.catch_moving();
    drop(lock);
    w.is_skip(&up, "locked", None, A);
    assert_eq!(copy_exclude(&w), old);
    w.goes_to_new(X);
    w.elsewhere("on X");
    assert_eq!(copy_exclude(&w), old);
}

/// T-CU-39: ignored files of the copy in the way of the user's (T6).
#[test]
fn t39_in_the_way() {
    let (w, tip) = done1("cu39a");
    put(&w.clone, "build/out.bin", "kept\n");
    put(&w.lab.repo, "build", "a file\n");
    put(&w.lab.repo, "src/a.txt", "u\n");
    w.skips("inTheWay", None, &["build"]);
    assert_eq!(read(&w.clone.join("build/out.bin")), b"kept\n");
    assert!(w.recs("catchUpStarted").is_empty());
    rm(&w.clone.join("build/out.bin"));
    w.catches_nothing("an empty ignored folder is in the way too");
    std::fs::remove_dir(w.clone.join("build")).expect("build");
    let want = Want {
        added: &["build"],
        changed: A,
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);

    let (w, _) = done1("cu39b");
    put(&w.clone, "x.log", "kept\n");
    put(&w.lab.repo, "x.log/inside.txt", "a folder here\n");
    w.user(&["add", "-f", "x.log/inside.txt"]);
    w.skips("inTheWay", None, &["x.log"]);
    assert_eq!(read(&w.clone.join("x.log")), b"kept\n");
}

const NAMES: [&str; 11] = [
    "a b/c d.txt",
    "ünï cødé.md",
    "日本.txt",
    "-rf.txt",
    "--path=x.txt",
    "it's.txt",
    "'q'.txt",
    "[ab].txt",
    "%TEMP%.txt",
    "!x.txt",
    "#y.txt",
];

/// T-CU-40 a: awkward names and a long path; a name with brackets touches no other file.
#[test]
fn t40_a_awkward_names() {
    let w = world_with("cu40a", |lab| {
        lab.hg(&lab.repo, &["config", "core.longpaths", "true"]);
        for n in NAMES.iter().step_by(2) {
            lab.put(n, "start\n");
        }
        lab.put("a.txt", "untouched\n");
    });
    let tip = first_task(&w);
    let base = w.lab.repo.display().to_string().len();
    let deep: String = (0..=((300 - base) / 11))
        .map(|i| format!("folder{i:04}/"))
        .collect();
    let long = format!("{deep}f.txt");
    let mut added: Vec<&str> = NAMES.iter().copied().skip(1).step_by(2).collect();
    added.push(&long);
    added.sort_unstable();
    let mut edited: Vec<&str> = NAMES.iter().copied().step_by(2).collect();
    edited.sort_unstable();
    for n in added.iter().chain(&edited) {
        put(&w.lab.repo, n, format!("user {n}\n"));
    }
    let want = Want {
        added: &added,
        changed: &edited,
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&tip), &want);
    for n in added.iter().chain(&edited) {
        assert_eq!(read(&w.clone.join(n)), format!("user {n}\n").as_bytes());
    }
    assert_eq!(read(&w.clone.join("a.txt")), b"untouched\n");
}

/// T-CU-40 b, c: a file becomes a folder, a folder a file, and a whole folder goes.
#[test]
fn t40_b_c_files_and_folders() {
    let (w, tip) = done1("cu40b");
    let r = w.lab.repo.clone();
    rm(&w.co("README.md"));
    put(&r, "README.md/one.txt", "1\n");
    put(&r, "README.md/two.txt", "2\n");
    rm(&w.co("sub/d.txt"));
    std::fs::remove_dir(w.co("sub")).expect("sub");
    put(&r, "sub", "a file\n");
    rm(&w.co("img/logo.png"));
    let want = Want {
        added: &["README.md/one.txt", "README.md/two.txt", "sub"],
        deleted: &["README.md", "img/logo.png", "sub/d.txt"],
        ..Want::default()
    };
    let base = w.taken(&w.catch(), Some(&tip), &want);
    assert!(!w.clone.join("img").exists(), "an empty folder goes");
    w.user(&["reset", "-q", "--hard"]);
    let want = Want {
        added: &["README.md", "img/logo.png", "sub/d.txt"],
        deleted: &["README.md/one.txt", "README.md/two.txt", "sub"],
        ..Want::default()
    };
    remove_all(&w.co("README.md"));
    let _ = std::fs::remove_file(w.co("sub"));
    w.user(&["reset", "-q", "--hard"]);
    w.taken(&w.catch(), Some(&base), &want);
}

/// T-CU-40 d, e: the chat's start folder stays when the folder has it no more, and a file can't take its place (T7, Q17).
#[test]
fn t40_d_e_the_start_folder() {
    let w = world("cu40d");
    let chat = w.lab.chat_on(&w.co("sub"));
    let rec = w.lab.prepare(&chat, &w.co("sub"));
    assert_eq!(rec.start_folder.as_deref(), Some("sub"));
    let clone = rec.path.expect("a clone").into();
    let w = W { chat, clone, ..w };
    let on = w.next_start().expect("a start");
    rm(&w.co("sub/d.txt"));
    std::fs::remove_dir(w.co("sub")).expect("sub");
    let want = Want {
        deleted: &["sub/d.txt"],
        ..Want::default()
    };
    w.taken(&w.catch(), Some(&on), &want);
    assert!(w.clone.join("sub").is_dir());
    put(&w.lab.repo, "sub", "a file\n");
    w.skips("inTheWay", None, &["sub"]);
    assert!(w.clone.join("sub").is_dir());
}
