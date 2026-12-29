//! Memory mode's calls as git sees them (T-M1-09 to 13).

use serde_json::json;
use svapna_store::git::FoundKind;
use svapna_store::git::modes::{Access, GC_TIMEOUT, GuardedCall};
use svapna_store::git::run::WRITE_TIMEOUT;
use svapna_store::git::session::SessionKind;

use crate::h::{
    Lab, PROTOCOLS, assert_found, assert_gm, begin, feed, in_helper, overrides, put, slash,
};
use crate::session::object;

/// The commit of the fixture's tree with the message `first`, svapna's identity and T0's date, worked out by hand from git's object format.
const GOLD_COMMIT: &str = "e6845ce7388365d18ed0ac27737bd8227832019dfd061cefe9d5660bcbc743b2";

/// T-M1-09: the six calls of a write, a history read, a session and `gc`, each with Memory mode's whole form and only that, on the inner binary (G4, R10, A18).
#[test]
fn t09_every_memory_call_has_the_whole_form() {
    let lab = Lab::new("t09");
    let spy = lab.spy(true);
    spy.set_all("read_stdin", &json!(true));
    let git = lab.runner_at(Some(spy.located()));
    let op = begin(&git);
    let folder = lab.tmp().join("w1");
    let index = folder.join("index");
    put(&folder.join("b0"), "NODE-TEXT-NEW\n");
    let base = lab.mem.commit.as_str();
    let write = |args: &[&str], stdin: Option<String>, index| {
        let mut call = GuardedCall::new(args).timeout(WRITE_TIMEOUT);
        if let Some(text) = stdin {
            call = call.stdin(text);
        }
        if let Some(index) = index {
            call = call.index(index);
        }
        git.memory(Access::Exclusive(&op), call)
            .unwrap_or_else(|e| panic!("{args:?}: {e:?}"))
            .text()
    };
    let with_index = Some(index.as_path());
    let blob = write(
        &["hash-object", "-w", "--no-filters", "--stdin-paths"],
        Some(format!("{}\n", slash(&folder.join("b0")))),
        None,
    );
    assert_eq!(
        blob,
        lab.hg_in(&["hash-object", "--stdin"], b"NODE-TEXT-NEW\n")
    );
    write(&["read-tree", base], None, with_index);
    let info = format!("100644 {blob}\tnew.md\n0 {}\tnode0.md\n", "0".repeat(64));
    write(&["update-index", "--index-info"], Some(info), with_index);
    let tree = write(&["write-tree"], None, with_index);
    let commit = write(
        &["commit-tree", &tree, "-p", base],
        Some("a write\n".to_owned()),
        None,
    );
    write(
        &["update-ref", "--no-deref", "refs/heads/live", &commit, base],
        None,
        None,
    );
    let listed = lab.hg(&["ls-tree", "--name-only", "refs/heads/live"]);
    assert_eq!(listed, "new.md\nnode1.md\nnode2.md");
    let head = lab.hg(&["cat-file", "-p", "refs/heads/live"]);
    let who = "svapna <svapna@localhost.invalid> 1797588000 +0000";
    assert_eq!(
        head,
        format!("tree {tree}\nparent {base}\nauthor {who}\ncommitter {who}\n\na write")
    );
    let history = git
        .memory(
            Access::Shared,
            GuardedCall::new(["rev-list", "refs/heads/live"]),
        )
        .expect("rev-list");
    assert_eq!(history.text(), format!("{commit}\n{base}"));
    git.memory(
        Access::Exclusive(&op),
        GuardedCall::new([
            "-c",
            "gc.writeCommitGraph=false",
            "gc",
            "--prune=2.weeks.ago",
        ])
        .timeout(GC_TIMEOUT),
    )
    .expect("gc");
    let calls = spy.calls();
    assert_eq!(
        calls.iter().map(|c| c.sub.as_str()).collect::<Vec<_>>(),
        [
            "hash-object",
            "read-tree",
            "update-index",
            "write-tree",
            "commit-tree",
            "update-ref",
            "rev-list",
            "gc"
        ]
    );
    for call in &calls {
        assert_eq!(call.name, "inner");
        let index = ["read-tree", "update-index", "write-tree"]
            .contains(&call.sub.as_str())
            .then_some(index.as_path());
        if call.sub != "gc" {
            assert_gm(&lab, call, index);
        }
    }
    let gc = &calls[7];
    let shared = overrides(&calls[0]);
    let pairs = overrides(gc);
    assert_eq!(
        pairs[..shared.len()],
        shared,
        "gc adds its own setting last"
    );
    assert_eq!(pairs[shared.len()..], ["gc.writeCommitGraph=false"]);
    assert_eq!(gc.env, calls[0].env);
    let given: Vec<bool> = calls
        .iter()
        .map(|c| c.stdin.as_deref().is_some_and(|s| !s.is_empty()))
        .collect();
    assert_eq!(
        given,
        [true, false, true, false, true, false, false, false],
        "stdin is closed unless the call has bytes for it"
    );
}

/// T-M1-10: the user's own git config never reaches a Memory-mode call (G4, R1).
#[test]
fn t10_the_users_config_is_not_read() {
    let lab = Lab::new("t10");
    let profile = lab.dir.join("profile");
    let hooks = lab.dir.join("user-hooks");
    lab.put_hook(&hooks, "reference-transaction");
    put(
        &profile.join(".gitconfig"),
        format!(
            "[core]\n\thooksPath = {}\n\tfsmonitor = \"{}\"\n[gc]\n\trecentObjectsHook = \"{}\"\n[protocol \"ext\"]\n\tallow = always\n",
            slash(&hooks),
            lab.mark("fsmonitor"),
            lab.mark("recent-objects"),
        ),
    );
    let home = profile.display().to_string();
    let user_git = |repo: &std::path::Path, args: &[&str]| {
        let out = lab
            .hg_cmd(&lab.dir)
            .env_remove("GIT_CONFIG_GLOBAL")
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home)
            .arg(crate::h::git_dir(repo))
            .args(args)
            .output()
            .expect("git");
        let marks = lab.marks();
        lab.clear_marks();
        (out, marks)
    };
    lab.hg_in(&["hash-object", "-w", "--stdin"], b"loose\n");
    let (_, marks) = user_git(&lab.repo(), &["gc", "--prune=now"]);
    assert!(marks.contains(&"recent-objects".to_owned()), "{marks:?}");
    let plain = lab.dir.join("plain.git");
    for (rel, bytes) in crate::h::files_below(&lab.repo()) {
        put(&plain.join(rel), bytes);
    }
    std::fs::create_dir_all(plain.join("refs")).expect("refs");
    put(
        &plain.join("config"),
        "[core]\n\trepositoryformatversion = 1\n\tbare = true\n[extensions]\n\tobjectformat = sha256\n",
    );
    let (out, marks) = user_git(&plain, &["update-ref", "refs/x/1", &lab.mem.commit]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        marks.contains(&"reference-transaction".to_owned()),
        "{marks:?}"
    );

    let spy = lab.spy(true);
    let ops = json!([
        { "mode": "memory", "args": ["commit-tree", lab.mem.tree, "-m", "x"] },
        { "mode": "memory", "args": ["update-ref", "--no-deref", "refs/svapna/kept/1", lab.mem.commit] },
        { "mode": "memory", "args": ["rev-list", "refs/heads/live"] },
        { "mode": "memory", "args": ["gc", "--prune=now"] },
    ]);
    let env = [
        ("HOME", home.clone()),
        ("USERPROFILE", home.clone()),
        ("XDG_CONFIG_HOME", home),
    ];
    let results = in_helper(&lab, &spy.located(), &ops, &env);
    assert!(results.iter().all(Result::is_ok), "{results:?}");
    let calls = spy.calls();
    let own: Vec<_> = calls
        .iter()
        .filter(|c| c.cwd == lab.tmp().display().to_string())
        .collect();
    assert_eq!(own.len(), 4);
    for call in own {
        assert_gm(&lab, call, None);
    }
    assert_eq!(lab.marks(), Vec::<String>::new());
}

/// T-M1-11: a hook that appears inside an operation doesn't run, and the next operation is refused (G4, G5).
#[test]
fn t11_a_hook_that_appears_mid_operation_does_not_run() {
    let lab = Lab::new("t11");
    let git = lab.runner();
    let op = begin(&git);
    let hooks = lab.repo().join("hooks");
    lab.put_hook(&hooks, "reference-transaction");
    lab.put_hook(&hooks, "post-index-change");
    lab.hg(&[
        "-c",
        &format!("core.hooksPath={}", slash(&hooks)),
        "update-ref",
        "refs/svapna/kept/9",
        &lab.mem.commit,
    ]);
    assert!(!lab.marks().is_empty(), "the fixture's own git runs it");
    lab.clear_marks();
    git.memory(
        Access::Exclusive(&op),
        GuardedCall::new(["update-ref", "refs/svapna/kept/1", &lab.mem.commit]),
    )
    .expect("the operation goes on");
    assert_eq!(lab.marks(), Vec::<String>::new());
    let hooks = [("hooks".to_owned(), FoundKind::Extra)];
    assert_found("the next operation", git.begin(), &lab, &hooks);
    assert!(!lab.home.join("no-hooks").exists());
}

/// T-M1-12: a missing object starts no other program, with svapna's hold on `config` and with the per-scheme settings alone (G4, G5).
#[test]
fn t12_a_missing_object_fetches_nothing() {
    let lab = Lab::new("t12");
    let sh = crate::h::real_git()
        .ancestors()
        .map(|a| a.join("usr").join("bin").join("sh.exe"))
        .find(|p| p.is_file())
        .expect("Git for Windows' sh.exe");
    let marker = lab.dir.join("markers").join("hits.log");
    assert_eq!(lab.marks(), Vec::<String>::new());
    let remote = format!(
        "[remote \"o\"]\n\turl = \"ext::{} -c echo% fetched% >>% {}\"\n\tpromisor = true\n[extensions]\n\tpartialClone = o\n[protocol \"ext\"]\n\tallow = always\n",
        slash(&sh).replace(' ', "% "),
        slash(&marker),
    );
    let gone = lab.mem.blobs[1].clone();
    std::fs::remove_file(lab.object(&gone)).expect("remove the blob");

    let spy = lab.spy(true);
    let without = json!(["GIT_NO_LAZY_FETCH", "GIT_ALLOW_PROTOCOL"]);
    spy.rules(&json!([{
        "sub": "cat-file",
        "before": [{ "op": "append", "path": lab.config(), "text": remote }],
        "env_remove": without,
    }]));
    let before = std::fs::read(lab.config()).expect("config");
    let git = lab.runner_at(Some(spy.located()));
    let mut session = git
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    assert_eq!(object(&mut session, &gone).expect("an answer"), None);
    drop(session);
    assert_eq!(spy.acts(), [(false, Some(32))], "the append is refused");
    assert_eq!(std::fs::read(lab.config()).expect("config"), before);
    assert_eq!(lab.marks(), Vec::<String>::new());

    let copy = lab.dir.join("copy.git");
    for (rel, bytes) in crate::h::files_below(&lab.repo()) {
        put(&copy.join(rel), bytes);
    }
    let mut config = String::from_utf8(before).expect("text");
    config.push_str(&remote);
    put(&copy.join("config"), config);
    let call = spy.calls().remove(0);
    assert_gm(&lab, &call, None);
    let replay = |args: Vec<String>| {
        let mut cmd = lab.hg_cmd(&lab.dir);
        for (k, v) in &call.env {
            cmd.env(k, v);
        }
        cmd.env_remove("GIT_NO_LAZY_FETCH")
            .env_remove("GIT_ALLOW_PROTOCOL")
            .args(args);
        feed(&mut cmd, format!("{gone}\n").as_bytes());
        let hits = lab.marks();
        lab.clear_marks();
        hits
    };
    let args: Vec<String> = call
        .args
        .iter()
        .map(|a| {
            if a.starts_with("--git-dir=") {
                crate::h::git_dir(&copy)
            } else {
                a.clone()
            }
        })
        .collect();
    let mut unguarded = args.clone();
    while let Some(at) = unguarded
        .iter()
        .position(|a| PROTOCOLS.contains(&a.as_str()))
    {
        unguarded.drain(at - 1..=at);
    }
    let control = replay(unguarded);
    assert!(control.contains(&"fetched".to_owned()), "{control:?}");
    assert_eq!(replay(args), Vec::<String>::new());
}

/// T-M1-13: a commit's id comes from the clock and not from the machine's time zone (G4, W8).
#[test]
fn t13_commit_ids_do_not_depend_on_the_time_zone() {
    let lab = Lab::new("t13");
    let ops = json!([{ "mode": "memory", "args": ["commit-tree", lab.mem.tree, "-m", "first"] }]);
    for zone in ["UTC", "JST-9", "PST8PDT"] {
        let made = in_helper(
            &lab,
            &crate::h::real_git(),
            &ops,
            &[("TZ", zone.to_owned())],
        );
        let id = made[0].as_ref().expect("commit-tree").trim();
        assert_eq!(id, GOLD_COMMIT, "{zone}");
    }
}
