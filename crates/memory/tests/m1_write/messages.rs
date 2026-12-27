//! What svapna's commits and its log say, and what a history of its own commits reads (T-M1-30, 56, 57, 141 to 143, 157, 172, 181, 185).

use std::collections::BTreeSet;

use svapna_memory::{
    Action, Actor, Change as Edit, CommitId, EntryState, Hash, LiveRef, MemoryError, NodeFile,
    RefResult, RefResults, Scope, StateName, Tombstone, Unreadable, WriteInputs,
};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;

const ZERO: &str = "user/nodes/00000000.md";
const ZERO_TOMB: &str = "user/tombstones/00000000.toml";
const ONE: &str = "user/nodes/11111111.md";
const ONE_TOMB: &str = "user/tombstones/11111111.toml";
const PARENT: &str = "user/nodes/p8d2r7wc.md";

fn zero(text: &str) -> Edit {
    set(ZERO, node("00000000", text))
}

/// A node's tombstone.
fn stone(at: &str, text: &str) -> Vec<u8> {
    let kind = at.replace("tombstones", "nodes").replace(".toml", ".md");
    let node = NodeFile::parse(&path(&kind), text.as_bytes()).expect("the node");
    let stone = Tombstone::for_node(&node, stamp(T0_TEXT));
    stone.to_bytes(&path(at)).expect("the tombstone")
}

/// Removes a node from its folder and from the root, which goes on naming these, and leaves its tombstone.
fn buried(lab: &Lab, at: &str, tomb: &str, left: &[&str]) -> [Edit; 3] {
    [
        gone(at),
        set(tomb, stone(tomb, &lab.mem.files[at])),
        set("user/root.md", links(ROOT_USER, left)),
    ]
}

fn root(at: &str, text: &str) -> Edit {
    let later = T0_TEXT.replace(":00Z", ":01Z");
    set(
        at,
        with_line(text, "updated", &format!("updated = \"{later}\"\n")),
    )
}

#[test]
fn t141_the_message_of_each_action() {
    let lab = Lab::fresh("words");
    let mem = lab.open();
    let init = "svapna memory: init\n\nSvapna-Actor: svapna\nSvapna-Action: init\n";
    assert_eq!(lab.message(mem.at()), init);

    let lab = Lab::trusted("words");
    let mem = lab.open();
    let delete = buried(&lab, ZERO, ZERO_TOMB, &["p8d2r7wc", "11111111"]);
    let restore = [
        zero("NODE-TEXT-95 c"),
        gone(ZERO_TOMB),
        set("user/root.md", user_root()),
    ];
    let pinned = with_line(&node("11111111", "x"), "pinned", "pinned = true\n");
    let rows: [(Action, &[Edit], &str); 6] = [
        (
            Action::Create,
            &one("NODE-TEXT-95 a"),
            "svapna memory: create\n\nSvapna-Actor: user\nSvapna-Action: create\nSvapna-Project: user\nSvapna-Node: 33333333\n",
        ),
        (
            Action::Edit,
            &one("NODE-TEXT-95 b"),
            "svapna memory: edit\n\nSvapna-Actor: user\nSvapna-Action: edit\nSvapna-Project: user\nSvapna-Node: 33333333\n",
        ),
        (
            Action::Delete,
            &delete,
            "svapna memory: delete\n\nSvapna-Actor: user\nSvapna-Action: delete\nSvapna-Project: user\nSvapna-Node: 00000000\n",
        ),
        (
            Action::Restore,
            &restore,
            "svapna memory: restore\n\nSvapna-Actor: user\nSvapna-Action: restore\nSvapna-Project: user\nSvapna-Node: 00000000\nSvapna-Restore: 00000000\n",
        ),
        (
            Action::Pin,
            &[set(ONE, pinned)],
            "svapna memory: pin\n\nSvapna-Actor: user\nSvapna-Action: pin\nSvapna-Project: user\nSvapna-Node: 11111111\n",
        ),
        (
            Action::Relink,
            &[root("user/root.md", &user_root())],
            "svapna memory: relink\n\nSvapna-Actor: user\nSvapna-Action: relink\nSvapna-Project: user\n",
        ),
    ];
    for (action, changes, want) in rows {
        let commit = mem.wrote(changes, action);
        assert_eq!(lab.message(commit), want);
    }
}

#[test]
fn t141_the_trailer_keys_and_action_words() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/src/trailers.rs");
    let code = std::fs::read_to_string(file).expect("the source");
    let after = |start: &str| -> BTreeSet<String> {
        code.split(start)
            .skip(1)
            .map(|rest| {
                let end = rest.find(|c: char| !c.is_ascii_alphabetic() && c != '-');
                rest[..end.unwrap_or(rest.len())].to_owned()
            })
            .filter(|word| !word.is_empty())
            .collect()
    };
    let own =
        |words: &[&str]| -> BTreeSet<String> { words.iter().map(|w| (*w).to_owned()).collect() };
    let written = [
        "Dream-Run",
        "Undo-Run",
        "Chat-Deleted",
        "Project",
        "Node",
        "Restore",
        "Acknowledged",
        "Outside-From",
    ];
    assert_eq!(after("line(\""), own(&written));
    let all = [&written[..], &["Actor", "Action"]].concat();
    assert_eq!(after("Svapna-"), own(&all));
    let block = code.split("    Action {").nth(1).expect("the action words");
    let block = block.split("\n    }").next().unwrap_or(block);
    let words: Vec<&str> = block.split('"').skip(1).step_by(2).collect();
    let want = [
        "init",
        "create",
        "edit",
        "delete",
        "restore",
        "pin",
        "relink",
        "acknowledge",
        "dream",
        "undo",
    ];
    assert_eq!(words, want);
}

#[test]
fn t30_t142_what_the_trailers_name() {
    let lab = Lab::trusted("trailers");
    let mem = lab.opening().stub().open();
    let named = |changes: &[Edit], action: Action| -> Vec<String> {
        let text = lab.message(mem.wrote(changes, action));
        text.lines().skip(4).map(str::to_owned).collect()
    };
    let user = "Svapna-Project: user".to_owned();
    let (pa, pb) = (
        format!("Svapna-Project: {PA}"),
        format!("Svapna-Project: {PB}"),
    );
    let lines = |ids: &[&str]| {
        ids.iter()
            .map(|id| format!("Svapna-Node: {id}"))
            .collect::<Vec<_>>()
    };

    let in_pa = |id: &str| with_line(&node(id, "NODE-TEXT-96"), "scope", "scope = \"project\"\n");
    let all = [
        zero("NODE-TEXT-96"),
        root(&format!("projects/{PB}/root.md"), ROOT_PROJECT),
        set(
            &format!("projects/{PA}/bench/22222222.md"),
            in_pa("22222222"),
        ),
        set(
            &format!("projects/{PA}/nodes/55555555.md"),
            in_pa("55555555"),
        ),
    ];
    let want = [
        vec![pa.clone(), pb, user.clone()],
        lines(&["00000000", "22222222", "55555555"]),
    ];
    assert_eq!(named(&all, Action::Edit), want.concat());

    let moved = [
        gone(ONE),
        set("user/bench/11111111.md", node("11111111", "x")),
    ];
    let want = [vec![user.clone()], lines(&["11111111"])];
    assert_eq!(named(&moved, Action::Edit), want.concat());

    let tomb = format!("projects/{PA}/tombstones/t5v6w7y8.toml");
    let none = [
        root("user/root.md", ROOT_USER),
        root(&format!("projects/{PA}/root.md"), ROOT_PROJECT),
        set(&tomb, TS_1),
    ];
    assert_eq!(named(&none, Action::Edit), [pa, user]);

    let commit = mem.at();
    let tree = mem.reader.read_tree(commit, far()).expect("the tree");
    assert_eq!(tree.unexpected.len(), 0);
    for (at, file) in &tree.files {
        let bytes = lab.at(commit, at.as_str());
        assert_eq!(file.size, Some(bytes.len() as u64), "{at}");
        assert_eq!(file.id, Hash::of_object("blob", &bytes), "{at}");
    }
    let made = [
        format!("projects/{PA}/nodes/55555555.md"),
        "user/bench/11111111.md".to_owned(),
        tomb,
        format!("projects/{PB}/root.md"),
    ];
    for at in made {
        assert!(tree.files.contains_key(&path(&at)), "{at}");
    }
}

#[test]
fn t181_the_restore_trailer() {
    let restored = |ids: &[&str]| -> String {
        ids.iter()
            .map(|id| format!("Svapna-Restore: {id}\n"))
            .collect::<Vec<_>>()
            .concat()
    };
    let nodes = |ids: &[&str]| -> String {
        ids.iter()
            .map(|id| format!("Svapna-Node: {id}\n"))
            .collect::<Vec<_>>()
            .concat()
    };
    let back = set("user/root.md", user_root());
    let one_back = [
        back.clone(),
        zero("back"),
        set(PARENT, node("p8d2r7wc", "x")),
        gone(ZERO_TOMB),
    ];
    let both_back = [
        back,
        set(ONE, node("11111111", "back")),
        gone(ONE_TOMB),
        set(PARENT, node("p8d2r7wc", "x")),
        zero("back"),
        gone(ZERO_TOMB),
    ];
    let live = [zero("older")];
    let with_root = [zero("older"), root("user/root.md", &user_root())];
    let (z, p, o) = ("00000000", "p8d2r7wc", "11111111");
    let rows: [(&str, &[Edit], Action, String); 6] = [
        ("a", &live, Action::Restore, nodes(&[z]) + &restored(&[z])),
        (
            "b",
            &with_root,
            Action::Restore,
            nodes(&[z]) + &restored(&[z]),
        ),
        (
            "c",
            &one_back,
            Action::Restore,
            nodes(&[z, p]) + &restored(&[z]),
        ),
        (
            "d",
            &both_back,
            Action::Restore,
            nodes(&[z, o, p]) + &restored(&[z, o]),
        ),
        ("e", &live, Action::Edit, nodes(&[z])),
        ("f", &one_back, Action::Create, nodes(&[z, p])),
    ];
    for (row, changes, action, ends) in rows {
        let lab = Lab::trusted("restores");
        let mem = lab.open();
        if ["c", "d", "f"].contains(&row) {
            let left = ["p8d2r7wc", "11111111"];
            mem.wrote(&buried(&lab, ZERO, ZERO_TOMB, &left), Action::Delete);
        }
        if row == "d" {
            let left = ["p8d2r7wc"];
            mem.wrote(&buried(&lab, ONE, ONE_TOMB, &left), Action::Delete);
        }
        let commit = mem.wrote(changes, action);
        let word = action.as_str();
        let want = format!(
            "svapna memory: {word}\n\nSvapna-Actor: user\nSvapna-Action: {word}\nSvapna-Project: user\n{ends}"
        );
        assert_eq!(lab.message(commit), want, "{row}");
    }
}

#[test]
fn t56_t57_t185_a_node_deleted_and_brought_back() {
    let lab = Lab::trusted("and-back");
    let mem = lab.open();
    let at = "user/nodes/33333333.md";
    let linked = links(ROOT_USER, &["p8d2r7wc", "00000000", "11111111", "33333333"]);
    let linked = set("user/root.md", linked);
    let text = |text: &str| set(at, node("33333333", text));
    let made = mem.wrote(&[text("NODE-TEXT-97 a"), linked.clone()], Action::Create);
    let edited = mem.wrote(&[text("NODE-TEXT-97 b")], Action::Edit);
    let tomb = "user/tombstones/33333333.toml";
    let stone = stone(tomb, &node("33333333", "NODE-TEXT-97 b"));
    let delete = [
        gone(at),
        set(tomb, &stone),
        set("user/root.md", user_root()),
    ];
    let deleted = mem.wrote(&delete, Action::Delete);

    let r = &mem.reader;
    match r.read_node(deleted, Scope::User, id("33333333"), far()) {
        Err(MemoryError::NotFound { path }) => assert_eq!(path, at),
        got => panic!("{got:?}"),
    }
    let kept = r.read_tombstones(deleted, &Scope::User, far());
    let kept: Vec<_> = kept
        .expect("tombstones")
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(kept, [id("33333333"), id("t5v6w7y8")]);
    let tree = r.read_tree(deleted, far()).expect("the tree");
    assert!(tree.files.contains_key(&path(tomb)));

    let back = [text("NODE-TEXT-97 b"), gone(tomb), linked];
    let restored = mem.wrote(&back, Action::Restore);
    let read = r.history(restored, &path(at), 200, far()).expect("history");
    let got: Vec<_> = read
        .entries
        .iter()
        .map(|e| {
            let trailers = e.trailers.as_ref().expect("trailers");
            assert!(e.time == Some(t0()) && !e.outside, "{e:?}");
            (e.commit, e.state, trailers.action)
        })
        .collect();
    let (present, removed) = (EntryState::Present, EntryState::Removed);
    let want = [
        (restored, present, Action::Restore),
        (deleted, removed, Action::Delete),
        (edited, present, Action::Edit),
        (made, present, Action::Create),
    ];
    assert_eq!(got, want);
}

#[test]
fn t56_a_tombstone_removed_with_no_node() {
    let lab = Lab::trusted("no-node");
    let mem = lab.opening().stub().open();
    let commit = mem.wrote(&[gone("user/tombstones/t5v6w7y8.toml")], Action::Restore);
    let want = "svapna memory: restore\n\nSvapna-Actor: user\nSvapna-Action: restore\nSvapna-Project: user\n";
    assert_eq!(lab.message(commit), want);
}

/// A node with this marker in every field that holds text.
fn marked(marker: &str) -> String {
    let mut text = full();
    for key in ["title", "summary", "openWhen"] {
        text = with_line(&text, key, &format!("{key} = \"{marker} {key}\"\n"));
    }
    format!("{text}{marker} body\n")
}

#[test]
fn t143_no_node_text_in_a_message_or_the_log() {
    let mut rng = Rng::new(143);
    for _ in 0..3 {
        let marker = format!("MARK{:016x}", rng.next());
        let at = format!("projects/{PA}/nodes/k3m9q2xa.md");
        let tomb = format!("projects/{PA}/tombstones/k3m9q2xa.toml");
        let lab = Lab::trusted("marked");
        let mem = lab.open();
        let text = marked(&marker);
        let words = |text: &str| full().lines().any(|l| l.len() > 24 && text.contains(l));
        let parsed = NodeFile::parse(&path(&at), text.as_bytes()).expect("canonical");
        let stone = Tombstone::for_node(&parsed, stamp(T0_TEXT));
        let stone = stone.to_bytes(&path(&tomb)).expect("a tombstone");
        let root = format!("projects/{PA}/root.md");
        let unlinked = links(ROOT_PROJECT, &["zzzzzzzz"]);
        let Scope::Project(owner) = project(PA) else {
            unreachable!("PA is a project");
        };
        let mut refs = RefResults::default();
        for code_ref in &parsed.code_refs {
            refs.insert(owner.clone(), code_ref.clone(), RefResult::Present);
        }
        let inputs = WriteInputs {
            refs: Some(refs),
            ..WriteInputs::default()
        };
        let adds_refs = |changes: &[Edit], action| {
            let wrote = mem
                .repo
                .write(changes, mem.at(), &inputs, Actor::User, action);
            wrote.expect("the write")
        };
        let (commits, lines) = log_lines(|| {
            let commits = vec![
                adds_refs(&[set(&at, &text)], Action::Edit),
                mem.wrote(
                    &[gone(&at), set(&tomb, &stone), set(&root, &unlinked)],
                    Action::Delete,
                ),
                adds_refs(
                    &[set(&at, &text), gone(&tomb), set(&root, project_root())],
                    Action::Restore,
                ),
                mem.wrote(&[set(&at, format!("{text}more\n"))], Action::Pin),
                mem.wrote(&[set(&at, &text)], Action::Relink),
            ];
            let bad = text.replace("kind = ", "kind  = ");
            let error = mem
                .write(&[set(&at, bad)], Action::Edit)
                .expect_err("refused");
            assert!(!format!("{error} {error:?}").contains(&marker));
            mem.hook.find(vec![problem("caps", &at)]);
            let error = mem
                .write(&[gone(&at)], Action::Delete)
                .expect_err("refused");
            assert!(!format!("{error} {error:?}").contains(&marker));
            mem.hook.find(Vec::new());
            assert_eq!(mem.repo.recheck(None).state, StateName::Ok);
            commits
        });
        assert!(lines.len() >= 7, "{lines:?}");
        for text in commits.iter().map(|c| lab.message(*c)).chain(lines) {
            assert!(!text.contains(&marker) && !words(&text), "{text}");
        }
    }
}

#[test]
fn t157_one_line_for_each_thing_done() {
    let lab = Lab::trusted("lines");
    let mem = lab.open();
    let base = mem.at();
    let count = |lines: &[String], text: &str| lines.iter().filter(|l| l.contains(text)).count();

    let (commit, lines) = log_lines(|| mem.wrote(&one("NODE-TEXT-98"), Action::Create));
    assert_eq!(lines.len(), 1, "{lines:?}");
    for part in [&*base.to_string(), &commit.to_string(), "create"] {
        assert!(lines[0].contains(part), "{lines:?}");
    }
    let (_, lines) = log_lines(|| mem.write(&[], Action::Edit));
    assert_eq!(lines.len(), 1, "{lines:?}");

    let outside = lab.moved();
    let (_, lines) = log_lines(|| mem.reader.check_live(far()));
    assert_eq!(lines.len(), 1, "{lines:?}");
    for part in [&*commit.to_string(), &outside.to_string(), "held"] {
        assert!(lines[0].contains(part), "{lines:?}");
    }

    lab.set_live(commit);
    let next = lab.outside();
    lab.record(Some(commit), Some((next, commit)));
    put(&lab.repo().join("packed-refs.lock"), "");
    put(&lab.repo().join("refs/heads/live.lock"), "");
    let config = lab.repo().join("config");
    put(&config, "[core]\n\trepositoryformatversion = 1\n");
    let (status, lines) = log_lines(|| mem.repo.recheck(None));
    assert_eq!((status.state, status.last), (StateName::Ok, Some(next)));
    assert_eq!(count(&lines, "config was not svapna's"), 1, "{lines:?}");
    assert_eq!(count(&lines, "stale git locks"), 1, "{lines:?}");
    let repairs: Vec<_> = lines
        .iter()
        .filter(|l| l.contains(&next.to_string()))
        .collect();
    assert!(repairs[0].contains("cut memory write"), "{lines:?}");
    assert_eq!(count(&lines, "memory's state changed"), 1, "{lines:?}");

    put(&lab.planted(), "x");
    let (_, lines) = log_lines(|| mem.repo.recheck(None));
    assert_eq!(count(&lines, "memory's state changed"), 1, "{lines:?}");
    let line = lines.iter().find(|l| l.contains("memory's state changed"));
    assert!(
        line.is_some_and(|l| l.contains("unavailable") && l.contains("guardFailed 3")),
        "{lines:?}"
    );

    let left: BTreeSet<String> = std::fs::read_dir(&lab.home)
        .expect("home")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let want = ["memory-tmp", "memory.git", "memory.state.json"];
    assert_eq!(left, want.map(str::to_owned).into());
}

#[test]
fn t172_a_write_after_reads_that_found_nothing() {
    let lab = Lab::trusted("found-nothing");
    let mem = lab.open();
    mem.told();
    let away = commit_id(H2);
    let none = |what: &str| {
        for _ in 0..4 {
            match mem.reader.read_tree(away, far()) {
                Err(MemoryError::Unreadable {
                    what: Unreadable::Commit(id),
                }) => {
                    assert_eq!(id, away, "{what}");
                }
                got => panic!("{what}: {got:?}"),
            }
        }
    };
    none("ok");
    mem.assert_ok("ok", lab.mem.commit);
    assert_eq!(mem.heard.take(), []);
    let commit: CommitId = mem.wrote(&one("NODE-TEXT-99"), Action::Create);
    let read = mem.reader.read_blob(commit, &path(ADDED), far());
    assert_eq!(
        read.expect("the new file"),
        node("33333333", "NODE-TEXT-99").as_bytes()
    );
    let outside = lab.moved();
    assert!(mem.reader.check_live(far()).is_ok());
    mem.heard.take();
    none("held");
    mem.assert_held("held", LiveRef::At(outside), Some(commit));
    assert_eq!(mem.heard.take(), []);
}
