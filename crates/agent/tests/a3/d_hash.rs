//! The harness git call that hashes a script (S3), seen by a spy in git's place: T-A3-57.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};
use svapna_agent::auto::scripts::Hasher as _;
use svapna_agent::workspace::scripts::ScriptGit;

use crate::lab::Lab;

/// T-A3-57 [L]: the hash call runs in svapna home on the named clone, with the baseline's attributes, G1's options and variables and no others; attributes the agent wrote, staged or put in `.git/info` change nothing.
#[test]
fn t57_the_hash_call() {
    let lab = Lab::new("a3-t57");
    lab.r1();
    lab.put(".gitattributes", "* text=auto\n");
    lab.hg(&lab.repo, &["add", ".gitattributes"]);
    lab.hg(&lab.repo, &["commit", "-q", "-m", "attributes"]);
    let (chat, record, clone) = lab.ready();
    let base = record.baseline_commit.expect("a baseline");
    lab.hg(&clone, &["config", "core.autocrlf", "false"]);
    std::fs::write(clone.join(".gitattributes"), "* -text\n").expect("attributes");
    lab.hg(&clone, &["add", ".gitattributes"]);
    let info = clone.join(".git").join("info").join("attributes");
    std::fs::create_dir_all(info.parent().expect("info")).expect("info");
    std::fs::write(&info, "* -text\n").expect("info attributes");

    let spy = lab.spy(&json!({}));
    let env = lab.env_with_git(Some(spy.exe.clone()));
    let git = ScriptGit::open(&env, &lab.store, &chat, None).expect("the chat's clone");
    let hash = git.filtered("new dir/w.sh", b"echo w\r\n");
    let lf = lab.hg_stdin(
        &lab.repo,
        &["hash-object", "--no-filters", "--stdin"],
        b"echo w\n",
    );
    assert_eq!(hash, Some(lf), "the baseline's `text=auto` applies");
    assert!(!info.exists(), "G5 took the agent's attributes away");

    let calls: Vec<Value> = spy
        .calls()
        .into_iter()
        .filter(|c| c["sub"] == "hash-object")
        .collect();
    let [call] = calls.as_slice() else {
        panic!("one hash call: {calls:#?}")
    };
    let real = |p: &Path| std::fs::canonicalize(p).expect("a folder");
    let cwd = call["cwd"].as_str().expect("cwd");
    assert_eq!(real(Path::new(cwd)), real(&lab.home));
    let args: Vec<&str> = call["args"]
        .as_array()
        .expect("args")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let end = [
        format!("--git-dir={}", clone.join(".git").display()),
        format!("--work-tree={}", clone.display()),
        format!("--attr-source={base}"),
        "hash-object".to_owned(),
        "--path=new dir/w.sh".to_owned(),
        "--stdin".to_owned(),
    ];
    assert!(
        args.ends_with(&end.each_ref().map(String::as_str)),
        "{args:#?}"
    );
    let options: Vec<&str> = args
        .windows(2)
        .filter(|pair| pair[0] == "-c")
        .map(|pair| pair[1])
        .collect();
    let hooks = svapna_store::layout::no_hooks_dir(&lab.home);
    let hooks = format!("core.hooksPath={}", hooks.display());
    assert_eq!(
        options,
        [
            "core.fsmonitor=false",
            "gc.auto=0",
            "maintenance.auto=false",
            "core.symlinks=false",
            "core.logAllRefUpdates=false",
            "core.commitGraph=false",
            hooks.as_str(),
            "core.excludesFile=NUL",
            "core.attributesFile=NUL",
        ]
    );
    let got: BTreeMap<String, Value> =
        serde_json::from_value(call["env"].clone()).expect("variables");
    let want = [
        ("GIT_ATTR_NOSYSTEM", "1"),
        ("GIT_CONFIG_GLOBAL", "NUL"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_NO_LAZY_FETCH", "1"),
        ("GIT_NO_REPLACE_OBJECTS", "1"),
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("LC_ALL", "C"),
    ];
    let want: BTreeMap<String, Value> = want
        .map(|(name, value)| (name.to_owned(), json!(value)))
        .into();
    assert_eq!(got, want);
}
