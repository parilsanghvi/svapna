//! Z7.3, Z7.4 and Z7.8: the copy's refs and index, and the git calls each operation makes (T-PERF-119 to 123).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, PoisonError};

use serde_json::{Map, Value, json};
use svapna_agent::seams;
use svapna_agent::workspace::{self, BringOutcome, BringTrigger, Unbrought};
use svapna_protocol::{CopySkipReason, WorkspaceState};
use svapna_store::layout::workspace_index_path;
use svapna_store::{ChatId, WorkspaceRecord};

use super::super::h::{self, Lab, TASK};
use super::super::{Capture, finish, same};
use super::{
    FILES, Z, commit_all, count, exact, head, import, index_calls, init_in, keep, many,
    one_version, plain, recorded, recording,
};

const COUNTS: &str = "z7-119-counts";

const MOVED: &str = "the checkout's HEAD moved while it was copied";

/// Runs one operation: `--version` first and once, and its timing line, when it has one, counts what the spy counted.
fn counted(z: &Z, what: &str, op: &str, run: impl FnOnce()) -> usize {
    z.git.clear();
    let cap = Capture::default();
    let lines = Arc::clone(&cap.lines);
    tracing::subscriber::with_default(cap, run);
    let calls = z.git.calls();
    one_version(&calls, what);
    let lines = lines.lock().unwrap_or_else(PoisonError::into_inner);
    for (timed, git_calls) in lines.iter().filter(|(timed, _)| timed == op) {
        let spied = u64::try_from(calls.len()).ok();
        assert_eq!(Some(*git_calls), spied, "{what}: the {timed} timing line");
    }
    println!("z7 119 {what}: {} git calls", calls.len());
    calls.len()
}

fn ready(rec: &WorkspaceRecord, what: &str) {
    assert_eq!(rec.state, WorkspaceState::Ready, "{what}: {rec:?}");
}

/// A hook that writes one more ref into the copy after the fetch.
fn extra_ref(z: &Z, chat: &ChatId) {
    let file = z.clone_of(chat).join(".git").join("refs/tags/extra");
    let text = format!("{}\n", head(&z.lab));
    z.git
        .hooks(&json!([{ "sub": "fetch", "after": [{ "write": file, "text": text }] }]));
}

/// T-PERF-119: git calls per operation, against the counts of the base commit.
#[test]
fn z7_gold_119_counts() {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();

    let z = Z::new("119a");
    plain(&z.lab);
    let chat = z.lab.chat();
    let n = counted(&z, "a clean", "prepare", || {
        ready(&z.prepare(&chat, &z.lab.repo), "a");
    });
    counts.insert("a-clean", n);
    let n = counted(&z, "clone_check", "clone_check", || {
        workspace::clone_check(&z.env(), &z.lab.repo).expect("the folder can be copied");
    });
    counts.insert("clone-check", n);

    let z = Z::new("119b");
    plain(&z.lab);
    z.lab.put("a.txt", "changed\n");
    z.lab.put("new.txt", "new\n");
    let chat = z.lab.chat();
    let n = counted(&z, "b changed", "prepare", || {
        ready(&z.prepare(&chat, &z.lab.repo), "b");
    });
    counts.insert("b-changed", n);
    life(&z, &chat, &mut counts);

    let z = Z::new("119bd");
    init_in(
        &z.lab,
        &z.lab.repo,
        &[],
        &[FILES[0], FILES[1], ("gone.txt", b"gone\n")],
    );
    z.lab.put("a.txt", "changed\n");
    std::fs::remove_file(z.lab.repo.join("gone.txt")).expect("delete");
    let chat = z.lab.chat();
    let n = counted(&z, "b changed and deleted", "prepare", || {
        ready(&z.prepare(&chat, &z.lab.repo), "b deleted");
    });
    counts.insert("b-deleted", n);

    let z = Z::new("119c");
    plain(&z.lab);
    z.lab
        .hg(&z.lab.repo, &["update-ref", "refs/heads/HEAD", "HEAD"]);
    let chat = z.lab.chat();
    let n = counted(&z, "c fallback", "prepare", || {
        ready(&z.prepare(&chat, &z.lab.repo), "c");
    });
    counts.insert("c-fallback", n);

    let z = Z::new("119d");
    plain(&z.lab);
    let chat = z.lab.chat();
    extra_ref(&z, &chat);
    let n = counted(&z, "d extra ref", "prepare", || {
        ready(&z.prepare(&chat, &z.lab.repo), "d");
    });
    counts.insert("d-extra-ref", n);

    let z = Z::new("119e");
    let ignoring: (&str, &[u8]) = (".gitignore", b"cfg.local\n");
    init_in(&z.lab, &z.lab.repo, &[], &[FILES[0], ignoring]);
    z.lab.put("cfg.local", "local\n");
    let chat = z.lab.chat();
    let n = counted(&z, "e ignored copy", "prepare", || {
        let rec = z.prepare_listing(&chat, &["cfg.local"]);
        ready(&rec, "e");
        assert_eq!(rec.copied_items, Some(vec!["cfg.local".to_owned()]));
    });
    counts.insert("e-ignored-copy", n);

    let z = Z::new("119f");
    z.lab.hg(&z.lab.repo, &["init", "-q"]);
    let chat = z.lab.chat();
    let n = counted(&z, "f no commits", "prepare", || {
        ready(&z.prepare(&chat, &z.lab.repo), "f");
    });
    counts.insert("f-no-commits", n);

    if recording() {
        assert_eq!((counts["a-clean"], counts["b-changed"]), (23, 29));
        same(COUNTS, &json!(counts));
        return;
    }
    against_the_base(&counts);
}

/// The rest of a chat's life in row b: commit, discard, bring back and the check before a delete.
fn life(z: &Z, chat: &ChatId, counts: &mut BTreeMap<&str, usize>) {
    let env = z.env();
    let store = &z.lab.store;
    let rec = z.lab.record(chat);
    let clone = h::clone_of(&rec);
    let start = rec.baseline_commit;
    h::put(&clone, "src/b.txt", "agent\n");
    let mut committed = None;
    let n = counted(z, "commit_task", "commit_task", || {
        let r = workspace::commit_task(&env, store, chat, start.as_deref(), TASK, "x", None);
        committed = Some(r.expect("commit"));
    });
    counts.insert("commit-task", n);
    let committed = committed.expect("a result");
    let commit = committed.commit.as_deref();
    h::put(&clone, "src/b.txt", "to drop\n");
    let n = counted(z, "discard_task", "discard_task", || {
        workspace::discard_task(&env, store, chat, commit, None).expect("discard");
    });
    counts.insert("discard-task", n);
    let patch = committed.patch_id.as_deref();
    finish(&z.lab, chat, start.as_deref(), commit, patch);
    let n = counted(z, "bring_back", "bring_back", || {
        let r = workspace::bring_back(&env, store, chat, BringTrigger::Closed(TASK));
        assert!(matches!(r, Ok(BringOutcome::Brought { .. })), "{r:?}");
    });
    counts.insert("bring-back", n);
    let n = counted(z, "check_unbrought", "check_unbrought", || {
        let r = workspace::check_unbrought(&env, store, chat);
        assert!(!matches!(r, Unbrought::Unknown(_)), "{r:?}");
    });
    counts.insert("check-unbrought", n);
}

/// Z7.8: how many fewer calls each operation makes than on the base commit, and the two totals it names.
fn against_the_base(counts: &BTreeMap<&str, usize>) {
    let base = recorded(COUNTS);
    let was = |name: &str| {
        let n = base[name].as_u64().and_then(|n| usize::try_from(n).ok());
        n.unwrap_or_else(|| panic!("no recorded count for {name}"))
    };
    for (name, fewer) in [
        ("a-clean", 6),
        ("b-changed", 4),
        ("b-deleted", 4),
        ("c-fallback", 4),
        ("d-extra-ref", 5),
        ("e-ignored-copy", 4),
        ("clone-check", 2),
        ("commit-task", 0),
        ("discard-task", 0),
        ("bring-back", 2),
    ] {
        assert_eq!(counts[name] + fewer, was(name), "{name}");
    }
    for name in ["f-no-commits", "check-unbrought"] {
        assert!(counts[name] <= was(name), "{name}");
    }
    assert_eq!((counts["a-clean"], counts["b-changed"]), (17, 25));
    assert_eq!(counts["c-fallback"], 19);
}

/// What a row of T-PERF-120 plants in the copy once the fetch is done: ref files relative to `.git`, with their text.
fn plant(z: &Z, chat: &ChatId, files: &[(&str, &str)]) -> Value {
    let dot_git = z.clone_of(chat).join(".git");
    let mut acts = Vec::new();
    for (rel, text) in files {
        let file = dot_git.join(rel);
        acts.push(json!({ "mkdir": file.parent() }));
        acts.push(json!({ "write": file, "text": text }));
    }
    Value::Array(acts)
}

/// Z7.3: how often the refs were listed, with their ids and types; the fetched tip isn't read on its own.
fn refs_listed(calls: &[Value], times: usize, name: &str) {
    if recording() {
        return;
    }
    let listed = count(calls, "for-each-ref", &[]);
    assert_eq!(listed, times, "{name}: {calls:#?}");
    let whole = count(
        calls,
        "for-each-ref",
        &["objectname", "objecttype", "refname"],
    );
    assert_eq!(whole, times, "{name}: {calls:#?}");
    let tips = count(calls, "rev-parse", &["refs/heads/svapna/"]);
    assert_eq!(tips, 0, "{name}: {calls:#?}");
}

/// T-PERF-120 a to d and i: extra refs in the copy are taken out, or the copy fails when one comes back.
#[test]
fn z7_gold_120_extra_refs() {
    let mut rows = Map::new();
    for name in ["a-tag", "b-many", "c-packed", "d-comes-back", "i-none"] {
        let z = Z::new("120");
        plain(&z.lab);
        let id = format!("{}\n", head(&z.lab));
        z.lab.hg(&z.lab.repo, &["tag", "-a", "v1", "-m", "v1"]);
        let tag = z.lab.hg(&z.lab.repo, &["rev-parse", "v1"]);
        let chat = z.lab.chat();
        let tag_file = format!("objects/{}/{}", &tag[..2], &tag[2..]);
        let to = z.clone_of(&chat).join(".git").join(&tag_file);
        let from = z.lab.repo.join(".git").join(&tag_file);
        let packed = format!(
            "# pack-refs with: peeled fully-peeled sorted \n{} refs/tags/extra\n",
            id.trim()
        );
        let hooks = match name {
            "a-tag" => {
                json!([{ "sub": "fetch", "after": plant(&z, &chat, &[("refs/tags/extra", &id)]) }])
            }
            "b-many" => {
                let mut acts = plant(
                    &z,
                    &chat,
                    &[
                        ("refs/heads/other", &id),
                        ("refs/notes/commits", &id),
                        ("refs/remotes/origin/main", &id),
                        ("refs/tags/v1", &format!("{tag}\n")),
                    ],
                );
                let list = acts.as_array_mut().expect("a list");
                list.push(json!({ "mkdir": to.parent() }));
                list.push(json!({ "copy": [from, to] }));
                json!([{ "sub": "fetch", "after": acts }])
            }
            "c-packed" => {
                json!([{ "sub": "fetch", "after": plant(&z, &chat, &[("packed-refs", &packed)]) }])
            }
            "d-comes-back" => {
                let acts = plant(&z, &chat, &[("refs/tags/extra", &id)]);
                json!([
                    { "sub": "fetch", "after": acts },
                    { "sub": "update-ref", "arg": "--stdin", "after": acts },
                ])
            }
            _ => json!([]),
        };
        z.git.hooks(&hooks);
        let rec = z.prepare(&chat, &z.lab.repo);
        if name == "d-comes-back" {
            assert_eq!(rec.state, WorkspaceState::Failed, "{name}: {rec:?}");
            z.no_clone(name);
        } else {
            ready(&rec, name);
            h::shape(&z.lab, &h::clone_of(&rec), &chat);
        }
        let deleted = count(&z.git.calls(), "update-ref", &["--stdin"]);
        assert_eq!(deleted, usize::from(name != "i-none"), "{name}");
        let times = if name == "i-none" { 1 } else { 2 };
        refs_listed(&z.git.calls(), times, name);
        keep(&mut rows, name, z.out(&chat, &rec));
    }
    same("z7-120-extra-refs", &Value::Object(rows));
}

/// T-PERF-120 e to h: svapna's own branch gone, or naming anything but the base commit, fails the copy as a moved `HEAD`.
#[test]
fn z7_new_120_branch_not_at_base() {
    for name in ["e-gone", "f-other-commit", "g-tree", "h-blob"] {
        let z = Z::new("120e");
        plain(&z.lab);
        z.lab.put("a.txt", "second\n");
        commit_all(&z.lab, &z.lab.repo, "second");
        let chat = z.lab.chat();
        let branch = format!("refs/heads/svapna/{}", chat.short());
        let id = |spec: &str| {
            let id = z.lab.hg(&z.lab.repo, &["rev-parse", spec]);
            format!("{id}\n")
        };
        let acts = match name {
            "e-gone" => {
                let file = z.clone_of(&chat).join(".git").join(&branch);
                json!([{ "remove": file }])
            }
            "f-other-commit" => plant(&z, &chat, &[(&branch, &id("HEAD~1"))]),
            "g-tree" => plant(&z, &chat, &[(&branch, &id("HEAD^{tree}"))]),
            _ => plant(&z, &chat, &[(&branch, &id("HEAD:a.txt"))]),
        };
        z.git.hooks(&json!([{ "sub": "fetch", "after": acts }]));
        let rec = z.prepare(&chat, &z.lab.repo);
        assert_eq!(rec.state, WorkspaceState::Failed, "{name}: {rec:?}");
        let message = rec.message.as_deref().unwrap_or_default();
        assert!(message.contains(MOVED), "{name}: {message}");
        assert_eq!(rec.baseline_commit, None, "{name}");
        z.no_clone(name);
        refs_listed(&z.git.calls(), 1, name);
    }
}

/// T-PERF-121: `HEAD` moves before the fetch or before the status.
#[test]
fn z7_gold_121_head_moves() {
    let mut rows = Map::new();
    for (point, sub) in [("before-fetch", "init"), ("before-status", "fetch")] {
        for change in ["a-back", "b-forward", "c-other", "d-same", "e-unborn"] {
            let name = format!("{point}-{change}");
            let z = Z::new("121");
            let r = &z.lab.repo;
            plain(&z.lab);
            z.lab.hg(r, &["branch", "first"]);
            z.lab.put("a.txt", "second\n");
            commit_all(&z.lab, r, "second");
            z.lab.hg(r, &["branch", "same"]);
            z.lab.put("a.txt", "third\n");
            commit_all(&z.lab, r, "third");
            let ids = ["HEAD~2", "HEAD~1", "HEAD"].map(|spec| z.lab.hg(r, &["rev-parse", spec]));
            z.lab.hg(r, &["reset", "-q", "--hard", "same"]);
            let dot_git = r.join(".git");
            let act =
                |rel: &str, text: String| json!([{ "write": dot_git.join(rel), "text": text }]);
            let acts = match change {
                "a-back" => act("refs/heads/main", format!("{}\n", ids[0])),
                "b-forward" => act("refs/heads/main", format!("{}\n", ids[2])),
                "c-other" => act("HEAD", "ref: refs/heads/first\n".to_owned()),
                "d-same" => act("HEAD", "ref: refs/heads/same\n".to_owned()),
                _ => act("HEAD", "ref: refs/heads/none\n".to_owned()),
            };
            z.git.hooks(&json!([{ "sub": sub, "after": acts }]));
            let chat = z.lab.chat();
            let rec = z.prepare(&chat, r);
            if change == "d-same" {
                ready(&rec, &name);
            } else {
                assert_eq!(rec.state, WorkspaceState::Failed, "{name}: {rec:?}");
                z.no_clone(&name);
            }
            if change != "d-same" && change != "e-unborn" {
                let message = rec.message.as_deref().unwrap_or_default();
                assert!(message.contains(MOVED), "{name}: {message}");
            }
            assert_eq!(rec.base_commit.as_ref(), Some(&ids[1]), "{name}");
            keep(&mut rows, &name, z.out(&chat, &rec));

            z.git.hooks(&json!([]));
            let now = z
                .lab
                .hg_out(r, &["rev-parse", "-q", "--verify", "HEAD^{commit}"]);
            let now = String::from_utf8_lossy(&now.stdout).trim().to_owned();
            let again = z.prepare(&chat, r);
            ready(&again, &name);
            assert_eq!(again.base_commit.unwrap_or_default(), now, "{name}");
        }
    }
    same("z7-121-head-moves", &Value::Object(rows));
}

/// `ls-files -s` of the copy as path to mode and blob.
fn staged(lab: &Lab, clone: &Path) -> BTreeMap<String, (String, String)> {
    let text = lab.hg_raw(clone, &["ls-files", "-s", "-z"]);
    let rows = text.split('\0').filter(|e| !e.is_empty());
    rows.map(|e| {
        let (meta, path) = e.split_once('\t').expect("an index entry");
        let parts: Vec<&str> = meta.split(' ').collect();
        assert_eq!(parts[2], "0", "{path} is unmerged");
        let stage = (parts[0].to_owned(), parts[1].to_owned());
        (path.to_owned(), stage)
    })
    .collect()
}

/// svapna's own index and the copy's are the same bytes, and no lock is left.
fn same_indexes(z: &Z, chat: &ChatId, clone: &Path, name: &str) {
    let own = workspace_index_path(z.lab.store.root(), chat);
    let index = clone.join(".git").join("index");
    assert!(h::read(&own) == h::read(&index), "{name}: the two indexes");
    let lock = clone.join(".git").join("index.lock");
    assert!(!lock.exists(), "{name}: an index lock is left");
}

fn no_status(z: &Z, clone: &Path, name: &str) {
    let ask = [
        "--no-optional-locks",
        "status",
        "--porcelain",
        "--untracked-files=all",
    ];
    assert_eq!(z.lab.hg_raw(clone, &ask), "", "{name}: status");
}

/// The two edited files, their new bytes in the work tree and as git stores them.
struct Edit {
    path: &'static str,
    bytes: &'static str,
    stored: &'static [u8],
}

/// T-PERF-122: after a clean copy the index is right without the two later calls, and every edit is seen.
#[test]
fn z7_any_122_clean_copy_index() {
    let lf = [
        Edit {
            path: "a.txt",
            bytes: "two\n",
            stored: b"two\n",
        },
        Edit {
            path: "src/b.txt",
            bytes: "one\n",
            stored: b"one\n",
        },
    ];
    let crlf = [
        Edit {
            path: "a.txt",
            bytes: "two\r\n",
            stored: b"two\n",
        },
        Edit {
            path: "src/b.txt",
            bytes: "one\r\n",
            stored: b"one\n",
        },
    ];
    let of_many = [
        Edit {
            path: "d0/f000.txt",
            bytes: "two 000\n",
            stored: b"two 000\n",
        },
        Edit {
            path: "d1/f001.txt",
            bytes: "two 001\n",
            stored: b"two 001\n",
        },
    ];
    let sha256: &dyn Fn(&Lab) = &|lab| {
        init_in(lab, &lab.repo, &["--object-format=sha256"], &FILES);
    };
    let detached: &dyn Fn(&Lab) = &|lab| {
        plain(lab);
        lab.hg(&lab.repo, &["checkout", "-q", "--detach"]);
    };
    let auto_crlf: &dyn Fn(&Lab) = &|lab| {
        let entries = [
            super::entry("a.txt", *b"one\n"),
            super::entry("src/b.txt", *b"two\n"),
            super::entry("crlf.txt", *b"kept\r\n"),
        ];
        import(lab, &[], &[("core.autocrlf", "true")], &entries);
    };
    let big: &dyn Fn(&Lab) = &|lab| import(lab, &[], &[], &many());
    for (name, build, edits) in [
        ("a-lf", &plain as &dyn Fn(&Lab), &lf),
        ("b-autocrlf", auto_crlf, &crlf),
        ("c-sha256", sha256, &lf),
        ("d-detached", detached, &lf),
        ("e-150-files", big, &of_many),
    ] {
        clean_row(name, build, edits);
    }
}

fn clean_row(name: &str, build: &dyn Fn(&Lab), edits: &[Edit; 2]) {
    let z = Z::new("122");
    build(&z.lab);
    let (chat, rec, clone) = z.ready();
    let base = rec.base_commit.clone().expect("a base commit");
    assert_eq!(rec.baseline_commit.as_ref(), Some(&base), "{name}");
    same_indexes(&z, &chat, &clone, name);
    let same_as_index = z.lab.hg_out(&clone, &["diff-files", "--quiet"]);
    assert!(same_as_index.status.success(), "{name}: diff-files");
    no_status(&z, &clone, name);
    let tree = z.lab.tree(&z.lab.repo, &base);
    assert_eq!(staged(&z.lab, &clone), tree, "{name}");

    let old = clone.join(edits[1].path);
    let time = std::fs::metadata(&old)
        .and_then(|m| m.modified())
        .expect("a last-write time");
    for edit in edits {
        let file = clone.join(edit.path);
        assert_eq!(h::read(&file).len(), edit.bytes.len(), "{name}: same size");
        std::fs::write(&file, edit.bytes).expect("edit");
    }
    std::fs::File::options()
        .write(true)
        .open(&old)
        .and_then(|f| f.set_modified(time))
        .expect("put the time back");
    let ask = ["--no-optional-locks", "status", "--porcelain"];
    let seen = z.lab.hg_raw(&clone, &ask);
    let want = format!(" M {}", edits[0].path);
    assert!(seen.lines().any(|l| l == want), "{name}: status {seen:?}");

    let env = z.env();
    let commit = |start: &str, message: &str| {
        workspace::commit_task(&env, &z.lab.store, &chat, Some(start), TASK, message, None)
            .expect("commit")
            .commit
    };
    let first = commit(&base, "both").unwrap_or_else(|| panic!("{name}: no commit"));
    let blobs = z.lab.tree(&clone, &first);
    for edit in edits {
        let blob = z
            .lab
            .hg_stdin(&clone, &["hash-object", "--stdin"], edit.stored);
        assert_eq!(blobs[edit.path].1, blob, "{name}: {}", edit.path);
    }
    let changed = z.lab.name_status(&clone, &base, &first);
    assert_eq!(changed.len(), 2, "{name}: {changed:?}");
    assert_eq!(commit(&first, "nothing"), None, "{name}");

    let file = clone.join(edits[0].path);
    std::fs::write(&file, "staged by the agent\n").expect("edit");
    z.lab.hg(&clone, &["add", edits[0].path]);
    std::fs::write(&file, "last words\n").expect("edit");
    let last = commit(&first, "last").unwrap_or_else(|| panic!("{name}: no last commit"));
    let blob = ["cat-file", "blob", &format!("{last}:{}", edits[0].path)];
    assert_eq!(z.lab.hg(&clone, &blob), "last words", "{name}");
}

/// T-PERF-122: with nothing copied, neither index call runs: one `read-tree`, the checkout.
#[test]
fn z7_new_122_no_index_calls() {
    let z = Z::new("122n");
    plain(&z.lab);
    z.ready();
    let calls = z.git.calls();
    assert_eq!(index_calls(&calls), (0, 0), "{calls:#?}");
    assert_eq!(count(&calls, "read-tree", &[]), 1, "{calls:#?}");
    assert_eq!(count(&calls, "update-index", &[]), 0, "{calls:#?}");
}

const LOCAL: &str = "local.cfg";

/// A base commit that holds `local.cfg` and a `.gitignore` that names it.
fn tracked_and_ignored(lab: &Lab) {
    let r = &lab.repo;
    init_in(lab, r, &[], &[FILES[0], (".gitignore", b"local.cfg\n")]);
    lab.put(LOCAL, "base\n");
    lab.hg(r, &["add", "-f", LOCAL]);
    lab.hg(r, &["commit", "-q", "-m", "local"]);
}

/// A row of T-PERF-123: its checkout, the ignored files to copy, and whether the two index calls must run.
struct IndexRow {
    name: &'static str,
    list: &'static [&'static str],
    runs: bool,
    build: Box<dyn Fn(&Z)>,
}

fn index_row(
    name: &'static str,
    list: &'static [&'static str],
    runs: bool,
    build: impl Fn(&Z) + 'static,
) -> IndexRow {
    IndexRow {
        name,
        list,
        runs,
        build: Box::new(build),
    }
}

/// `a.txt`, `src/b.txt` and a `.gitignore` for `out/`, `cfg.local` and `linked.local`.
fn with_ignores(z: &Z) {
    let ignores: (&str, &[u8]) = (".gitignore", b"out/\ncfg.local\nlinked.local\n");
    init_in(&z.lab, &z.lab.repo, &[], &[FILES[0], FILES[1], ignores]);
}

fn hard_link(z: &Z, rel: &str) {
    let from = z.lab.base().join("link-source");
    std::fs::write(&from, "linked\n").expect("link source");
    std::fs::hard_link(&from, z.lab.repo.join(rel)).expect("hard link");
}

fn index_rows() -> Vec<IndexRow> {
    vec![
        index_row("a-copies", &[], true, |z| {
            with_ignores(z);
            z.lab.put("a.txt", "changed\n");
        }),
        index_row("b-deletes", &[], true, |z| {
            with_ignores(z);
            std::fs::remove_file(z.lab.repo.join("a.txt")).expect("delete");
        }),
        index_row("c-only-skips", &[], false, |z| {
            with_ignores(z);
            z.lab.put(".env.local", "KEY=1\n");
            hard_link(z, "linked.txt");
        }),
        index_row("d-ignored-file", &["cfg.local"], true, |z| {
            with_ignores(z);
            z.lab.put("cfg.local", "local\n");
        }),
        index_row("e-list-matches-nothing", &["none/"], false, |z| {
            with_ignores(z);
            z.lab.put("cfg.local", "local\n");
        }),
        index_row("f-only-match-skipped", &["linked.local"], false, |z| {
            with_ignores(z);
            hard_link(z, "linked.local");
        }),
        index_row("g-untracked-again", &[LOCAL], true, |z| {
            tracked_and_ignored(&z.lab);
            z.lab.hg(&z.lab.repo, &["rm", "-q", "--cached", LOCAL]);
            z.lab.put(LOCAL, "ours\n");
        }),
        index_row("h-untracked-meanwhile", &[LOCAL], false, |z| {
            tracked_and_ignored(&z.lab);
            let index = z.lab.repo.join(".git").join("index");
            let kept = z.lab.base().join("kept.index");
            let without = z.lab.base().join("without.index");
            std::fs::copy(&index, &kept).expect("keep the index");
            z.lab.hg(&z.lab.repo, &["rm", "-q", "--cached", LOCAL]);
            std::fs::copy(&index, &without).expect("save the index");
            std::fs::copy(&kept, &index).expect("put the index back");
            let file = z.lab.repo.join(LOCAL);
            z.git.hooks(&json!([{
                "sub": "status",
                "after": [
                    { "copy": [without, index] },
                    { "write": file, "text": "newer\n" },
                ],
            }]));
        }),
    ]
}

/// T-PERF-123: whenever copy-in or the ignored copy wrote anything both index calls run, and in every row the result is today's.
#[test]
fn z7_gold_123_index_rows() {
    let mut rows = Map::new();
    for row in index_rows() {
        let name = row.name;
        let z = Z::new("123");
        (row.build)(&z);
        let chat = z.lab.chat();
        let rec = z.prepare_listing(&chat, row.list);
        ready(&rec, name);
        if !recording() {
            let calls = z.git.calls();
            let want = usize::from(row.runs);
            assert_eq!(index_calls(&calls), (want, want), "{name}: {calls:#?}");
        }
        let clone = h::clone_of(&rec);
        same_indexes(&z, &chat, &clone, name);
        if !matches!(name, "a-copies" | "b-deletes" | "g-untracked-again") {
            assert_eq!(rec.baseline_commit, rec.base_commit, "{name}");
        }
        let kept = match name {
            "g-untracked-again" => Some("ours\n"),
            "h-untracked-meanwhile" => Some("base\n"),
            _ => None,
        };
        if let Some(kept) = kept {
            assert_eq!(h::read(&clone.join(LOCAL)), kept.as_bytes(), "{name}");
        }
        let mut digest = z.out(&chat, &rec);
        h::put(&clone, "agent.txt", "agent\n");
        let start = rec.baseline_commit.as_deref();
        let r = workspace::commit_task(&z.env(), &z.lab.store, &chat, start, TASK, "x", None)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        digest["changed"] = json!(r.changed);
        let commit = r.commit.expect("a commit");
        digest["tree"] = json!(
            z.lab
                .hg(&clone, &["rev-parse", &format!("{commit}^{{tree}}")])
        );
        keep(&mut rows, name, digest);
    }
    same("z7-123-index", &Value::Object(rows));
}

/// T-PERF-123 i: an ignored item that was written and then taken out again still counts as written.
#[test]
fn z7_any_123_taken_out_again() {
    let z = Z::new("123i");
    with_ignores(&z);
    z.lab.put("out/1", "one\n");
    z.lab.put("out/2", "two\n");
    let chat = z.lab.chat();
    let mut files = 0;
    seams::set_ignored_copy_fault(Some(Box::new(move |_| {
        files += 1;
        (files == 2).then(|| std::io::Error::other("a planned fault"))
    })));
    let rec = z.prepare_listing(&chat, &["out/"]);
    seams::set_ignored_copy_fault(None);
    ready(&rec, "i");
    let report = rec.report.as_ref().and_then(|r| r.ignored.as_ref());
    let skipped = &report.expect("an ignored section").skipped;
    let reasons: Vec<CopySkipReason> = skipped.iter().map(|s| s.reason).collect();
    assert_eq!(reasons, [CopySkipReason::IoError]);
    let clone = h::clone_of(&rec);
    assert!(!clone.join("out").exists(), "the item was not taken out");
    let calls = z.git.calls();
    assert_eq!(index_calls(&calls), (1, 1), "{calls:#?}");
    assert_eq!(exact(&calls, "read-tree", "-u"), 1, "{calls:#?}");
    same_indexes(&z, &chat, &clone, "i");
    no_status(&z, &clone, "i");
}
