//! The dream commit's message, written and read, and who may write one (T-D1-61).

use std::collections::BTreeMap;

use svapna_memory::{
    Action, Actor, Change as Edit, CommitId, MemoryError, Scope, Seams, Trailers, WriteInputs,
};

use crate::h::*;
use crate::nodes::*;
use crate::own::*;
use crate::runs::*;
use crate::tools::Repo;

const ONE_PROJECT: &str = "svapna memory: dream

Svapna-Actor: dream
Svapna-Action: dream
Svapna-Dream-Run: 019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e01
Svapna-Project: 3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c
Svapna-Node: k3m9q2xa
Svapna-Node: t5v6w7y8
";

const EVERY_SCOPE: &str = "svapna memory: dream

Svapna-Actor: dream
Svapna-Action: dream
Svapna-Dream-Run: 019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e01
Svapna-Project: 3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c
Svapna-Project: a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d
Svapna-Project: user
Svapna-Node: 00000000
Svapna-Node: 22222222
Svapna-Node: 55555555
Svapna-Node: 66666666
";

const BY_A_DREAM: &str = "svapna memory: edit

Svapna-Actor: dream
Svapna-Action: edit
Svapna-Project: user
Svapna-Node: 33333333
";

fn in_project(id: &str) -> String {
    with_line(&node(id, "NODE-TEXT-D1"), "scope", "scope = \"project\"\n")
}

/// Fails unless the run's write makes exactly this commit.
fn exactly(
    lab: &Lab,
    mem: &Repo,
    files: &mut BTreeMap<String, Vec<u8>>,
    changes: &[Edit],
    want: &str,
) {
    let base = mem.at();
    let commit = mem.ran(changes);
    for change in changes {
        match change {
            Edit::Put { path, bytes } => files.insert(path.to_string(), bytes.clone()),
            Edit::Remove { path } => files.remove(path.as_str()),
        };
    }
    assert_eq!(lab.message(commit), want);
    assert_eq!(commit, own_commit(tree_id(files), Some(base), want, t0()));
    mem.assert_ok(want, commit);
    lab.assert_recorded(want, Some(commit), None);
}

#[test]
fn t61_golden_messages() {
    let lab = Lab::trusted("golden");
    let mem = lab.opening().stub().open();
    let files = lab.mem.files.iter();
    let mut files = files
        .map(|(path, text)| (path.clone(), text.clone().into_bytes()))
        .collect();
    let pa = |at: &str| format!("projects/{PA}/{at}.md");
    let pb = |at: &str| format!("projects/{PB}/{at}.md");
    let changes = [
        set(&pa("nodes/t5v6w7y8"), in_project("t5v6w7y8")),
        set(&pa("nodes/k3m9q2xa"), in_project("k3m9q2xa")),
    ];
    exactly(&lab, &mem, &mut files, &changes, ONE_PROJECT);
    let changes = [
        set("user/nodes/00000000.md", node("00000000", "NODE-TEXT-D1")),
        gone("user/tombstones/t5v6w7y8.toml"),
        set(&pb("nodes/66666666"), in_project("66666666")),
        set(&pb("nodes/55555555"), in_project("55555555")),
        set(&pb("root"), ROOT_PROJECT),
        gone(&pa("bench/22222222")),
    ];
    exactly(&lab, &mem, &mut files, &changes, EVERY_SCOPE);
}

#[test]
fn t61_what_a_dreams_message_says_when_read() {
    let read = Trailers::parse(ONE_PROJECT.as_bytes()).expect("a dream's message");
    assert_eq!((read.actor, read.action), (Actor::Dream, Action::Dream));
    assert_eq!(read.dream_run, Some(run_id(R)));
    assert_eq!(read.scopes, [project(PA)]);
    assert_eq!(read.nodes, [id("k3m9q2xa"), id("t5v6w7y8")]);
    assert_eq!(read.message(), ONE_PROJECT);
    let read = Trailers::parse(EVERY_SCOPE.as_bytes()).expect("a dream's message");
    assert_eq!(read.scopes, [project(PA), project(PB), Scope::User]);
    assert_eq!(read.message(), EVERY_SCOPE);
    let read = Trailers::parse(BY_A_DREAM.as_bytes()).expect("a dream's edit");
    assert_eq!((read.actor, read.dream_run), (Actor::Dream, None));
    let old = Trailers::parse(INIT.as_bytes()).expect("the first message");
    assert_eq!(old.dream_run, None);
}

/// Messages that are nearly a dream's.
fn nearly() -> Vec<(&'static str, String)> {
    let run = format!("Svapna-Dream-Run: {R}\n");
    let of = |from: &str, to: &str| {
        let changed = ONE_PROJECT.replace(from, to);
        assert_ne!(changed, ONE_PROJECT, "{from:?}");
        changed
    };
    let id = |to: &str| of(R, to);
    let project = format!("Svapna-Project: {PA}\n");
    vec![
        ("by the user", of("Actor: dream", "Actor: user")),
        ("by svapna", of("Actor: dream", "Actor: svapna")),
        (
            "an edit with a run",
            of("memory: dream", "memory: edit").replace("Action: dream", "Action: edit"),
        ),
        (
            "a user's edit with a run",
            of("memory: dream", "memory: edit")
                .replace("Action: dream", "Action: edit")
                .replace("Actor: dream", "Actor: user"),
        ),
        ("another subject", of("memory: dream", "memory: edit")),
        ("no run", of(&run, "")),
        ("two runs", of(&run, &run.repeat(2))),
        (
            "two different runs",
            of(&run, &format!("{run}Svapna-Dream-Run: {R2}\n")),
        ),
        (
            "the run after the project",
            of(&format!("{run}{project}"), &format!("{project}{run}")),
        ),
        (
            "the run before the action",
            of(
                &format!("Svapna-Action: dream\n{run}"),
                &format!("{run}Svapna-Action: dream\n"),
            ),
        ),
        ("an uppercase id", id(&R.to_uppercase())),
        ("a UUIDv4", id("019b4a5c-7e00-4a31-8f0e-2d4c6b8a9e01")),
        (
            "another variant",
            id("019b4a5c-7e00-7a31-cf0e-2d4c6b8a9e01"),
        ),
        ("no hyphens", id(&R.replace('-', ""))),
        ("a space after the id", id(&format!("{R} "))),
        ("no id", id("")),
        ("another key", of("Dream-Run", "Undo-Run")),
    ]
}

#[test]
fn t61_messages_that_do_not_parse() {
    for (what, message) in nearly() {
        assert_eq!(Trailers::parse(message.as_bytes()), None, "{what}");
    }
}

#[test]
fn t61_a_dream_in_a_history() {
    let lab = Lab::trusted("in-history");
    let mem = lab.open();
    let made = mem.ran(&one_dreamt("NODE-TEXT-D1 run"));
    let change = |text: &str| vec![put_file(ADDED, node("33333333", text))];
    let forged = ONE_PROJECT.replace(R, R2);
    let (_, bad) = nearly().swap_remove(0);
    let out = lab.import(&[
        NewCommit::new(From::At(made), forged, change("NODE-TEXT-D1 forged")),
        NewCommit::new(From::Last, bad, change("NODE-TEXT-D1 bad")),
    ]);
    let read = |at: CommitId| {
        let read = mem.reader.history(at, &path(ADDED), 9, far());
        let entries = read.expect("history").entries.into_iter();
        entries
            .map(|e| (e.commit, e.trailers.and_then(|t| t.dream_run), e.outside))
            .collect::<Vec<_>>()
    };
    let own = (made, Some(run_id(R)), false);
    assert_eq!(read(made), std::slice::from_ref(&own));
    lab.set_live(out[1]);
    mem.look();
    let accepted = mem.accept().expect("an acknowledge");
    let want = [(out[1], None, true), (out[0], None, true), own];
    assert_eq!(read(accepted), want, "an outside message isn't read");
}

#[test]
fn t61_only_a_run_may_write_a_dream() {
    let lab = Lab::trusted("only-a-run");
    let spy = lab.spy();
    let mem = lab.open_on(&spy, Seams::default());
    let base = mem.at();
    let (state, objects) = (lab.state_text(), lab.objects());
    let inputs = WriteInputs::default();
    let changes = one("NODE-TEXT-D1");
    for actor in [Actor::User, Actor::Dream, Actor::Svapna] {
        for changes in [&changes[..], &[]] {
            let got = mem.repo.write(changes, base, &inputs, actor, Action::Dream);
            assert!(
                matches!(got, Err(MemoryError::InvalidChange { .. })),
                "{actor:?}: {got:?}"
            );
        }
    }
    assert_eq!(spy.started().len(), 0);
    assert_eq!((lab.state_text(), lab.objects()), (state, objects));
    mem.assert_ok("refused", base);

    let edit = mem
        .repo
        .write(&changes, base, &inputs, Actor::Dream, Action::Edit);
    let edit = edit.expect("a dream's edit");
    assert_eq!(lab.message(edit), BY_A_DREAM);
}
