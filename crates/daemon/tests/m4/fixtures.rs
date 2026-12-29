//! The memories, project records and secrets the cases start from.

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use serde_json::{Value, json};
use svapna_memory::{CommitId, Kind, MemoryPath, NodeFile};

use crate::build::{Files, PC, code_ref, conflicts, n, named_ref, opens};
use crate::h::{
    Change, From, Lab, NewCommit, Template, Texts, fixture_env, put, put_file, real_git,
};
use crate::nodes::{PA, PB, ROOT_USER};

/// A project with a record and no folder in any tree.
pub const PE: &str = "e5f6a7b8-2c3d-4e5f-8a9b-0c1d2e3f4a5b";
/// A project nothing knows.
pub const PZ: &str = "d6e7f8a9-3b4c-4d5e-9f0a-1b2c3d4e5f6a";

pub const U1: &str = "k3m9q2xa";
pub const U2: &str = "p8d2r7wc";
pub const U3: &str = "t5v6w7y8";
pub const A1: &str = "b4c5d6e7";
pub const A2: &str = "f8g9h0j1";
pub const A3: &str = "m2n3p4q5";
pub const A4: &str = "n5p6q7r8";
pub const TS: &str = "zzzzzzzz";
pub const B1: &str = "q7r8s9t0";
pub const C1: &str = "v3w4x5y6";

/// A memory whose text fields each hold text no other has.
pub fn m(title: &str, kind: Kind, links: Vec<svapna_memory::Link>) -> NodeFile {
    let word = title.replace(' ', "-").to_lowercase();
    NodeFile {
        kind,
        summary: format!("NODE-TEXT-{word}-summary"),
        open_when: format!("NODE-TEXT-{word}-when"),
        links,
        body: format!("NODE-TEXT-{word}-body\n"),
        ..n(title)
    }
}

/// The standard memory (MV).
pub fn mv() -> Files {
    let mut t = Files::default();
    t.root("user", [U1, U2]);
    let like = Kind::UserPreference;
    t.add(
        &format!("user/nodes/{U1}"),
        m("Small commits", like, opens([U3])),
    );
    t.add(
        &format!("user/nodes/{U2}"),
        m("Plain words", like, Vec::new()),
    );
    let style = m("Commit message style", like, conflicts([U2]));
    t.add(&format!("user/nodes/{U3}"), style);
    t.root("PA", [A1, A2, U1]);
    let how = Kind::ProjectConvention;
    t.add(
        &format!("PA/nodes/{A1}"),
        m("Testing", Kind::Index, opens([A3, A4])),
    );
    let mut flag = m("Snapshot flag", how, opens([A3]));
    flag.links.extend(conflicts([U2]));
    flag.code_refs = vec![
        code_ref("src/snap.rs"),
        named_ref("src/lib.rs", "snapshot", "main"),
    ];
    t.add(&format!("PA/nodes/{A2}"), flag);
    let helpers = m("Snapshot helpers", Kind::ProjectPointer, opens([A1]));
    t.add(&format!("PA/nodes/{A3}"), helpers);
    let ci = m("CI refuses snapshots", how, Vec::new());
    t.add(&format!("PA/nodes/{A4}"), ci);
    let gone = m("Old advice", how, Vec::new());
    let gone = svapna_memory::Tombstone::for_node(&gone, crate::build::deleted());
    t.tomb(&format!("PA/tombstones/{TS}"), gone);
    t.root("PB", [B1, U1]);
    t.add(
        &format!("PB/nodes/{B1}"),
        m("Release steps", how, opens([U1])),
    );
    t.root("PC", [C1]);
    t.add(&format!("PC/nodes/{C1}"), m("Left behind", how, Vec::new()));
    t
}

/// A project for deletes (MO), with a memory whose removal would strand three others.
pub fn mo() -> Files {
    let how = Kind::ProjectConvention;
    mv().with(|t| {
        for id in [A1, A2, A3, A4] {
            t.gone(&format!("PA/nodes/{id}"));
        }
        t.root("PA", ["h1h2h3h4", "j9k0k1k2"]);
        let mut top = m(
            "Top",
            Kind::Index,
            opens(["h5h6h7h8", "k4k5k6k7", "j5j6j7j8"]),
        );
        top.links.extend(conflicts(["j1j2j3j4"]));
        t.add("PA/nodes/h1h2h3h4", top);
        for (id, title, links) in [
            ("h5h6h7h8", "First", opens(["j1j2j3j4", "h1h2h3h4"])),
            ("j1j2j3j4", "Third", opens(["h5h6h7h8"])),
            ("j5j6j7j8", "Second", Vec::new()),
            ("j9k0k1k2", "Keeper", opens(["k4k5k6k7"])),
            ("k4k5k6k7", "Kept", Vec::new()),
        ] {
            t.add(&format!("PA/nodes/{id}"), m(title, how, links));
        }
    })
}

/// A home with no memory at all, as before svapna's first start.
pub fn fresh(label: &str) -> Lab {
    let lab = Lab::empty(label);
    std::fs::remove_dir(lab.home.join("memory-tmp")).expect("memory-tmp");
    record_projects(&lab);
    lab
}

/// An empty folder for a chat, in a repo of its own: the one above it holds every lab.
pub fn chat_folder(lab: &Lab) -> PathBuf {
    let folder = lab.dir.join("plain");
    std::fs::create_dir_all(&folder).expect("folder");
    let mut init = Command::new(real_git());
    fixture_env(&mut init);
    let made = init
        .args(["init", "-q", "--template="])
        .arg(&folder)
        .output()
        .expect("git init");
    assert!(made.status.success(), "{made:?}");
    assert!(folder.join(".git").is_dir());
    folder
}

pub fn user() -> Value {
    json!({ "scope": { "kind": "user" } })
}

pub fn project(id: &str) -> Value {
    json!({ "scope": { "kind": "project", "projectId": id } })
}

/// A scope's params with an id.
pub fn with_id(mut params: Value, id: &str) -> Value {
    params["id"] = json!(id);
    params
}

fn only_root() -> Texts {
    [("user/root.md".to_owned(), ROOT_USER.to_owned())].into()
}

/// The changes a fixture commit makes to `old` to hold `new`.
pub fn between(old: &Files, new: &Files) -> Vec<Change> {
    let put = new
        .0
        .iter()
        .filter(|(path, bytes)| old.0.get(*path) != Some(*bytes))
        .map(|(path, bytes)| put_file(path.as_str(), bytes));
    let gone = old.0.keys().filter(|path| !new.0.contains_key(*path));
    put.chain(gone.map(|path| Change::Remove(path.to_string())))
        .collect()
}

/// A home whose memory holds this tree in one commit, not yet recorded as trusted.
pub fn unrecorded(label: &str, tree: &Files) -> Lab {
    static BASE: Template = OnceLock::new();
    let mut lab = Lab::copy(label, &BASE, only_root);
    let all = NewCommit::new(From::Nothing, "fixture\n", between(&Files::default(), tree));
    lab.mem.commit = lab.import(&[all])[0];
    lab.set_live(lab.mem.commit);
    record_projects(&lab);
    lab
}

/// The same, trusted.
pub fn trusted(label: &str, tree: &Files) -> Lab {
    let lab = unrecorded(label, tree);
    record(&lab, Some(lab.mem.commit));
    lab
}

/// Writes the state file as svapna would.
pub fn record(lab: &Lab, last: Option<CommitId>) {
    let state = json!({
        "v": 1,
        "last": last.map(|last| last.to_string()),
        "pending": null,
        "at": "2026-12-18T10:00:00Z",
    });
    put(&lab.home.join("memory.state.json"), format!("{state}\n"));
}

pub fn folder_of(project: &str) -> String {
    format!(r"C:\work\{}", &project[..2])
}

/// The record of a project that is no git repo.
pub fn record_project(lab: &Lab, project: &str) {
    record_at(lab, project, &[], &folder_of(project));
}

/// A project's record, with its repo's first commits and its folder.
pub fn record_at(lab: &Lab, project: &str, roots: &[&str], folder: &str) {
    let record = json!({
        "v": 1,
        "projectId": project,
        "rootCommits": roots,
        "lastKnownPath": folder,
        "createdAt": "2026-12-18T09:00:00Z",
    });
    let file = lab.home.join("projects").join(format!("{project}.json"));
    put(&file, record.to_string());
}

/// Records for PA, PB and PE; PC has none.
fn record_projects(lab: &Lab) {
    for project in [PA, PB, PE] {
        record_project(lab, project);
    }
    assert!(
        !lab.home
            .join("projects")
            .join(format!("{PC}.json"))
            .exists()
    );
}

/// Commits `new` on top of `from`, which holds `old`, as someone else would, and puts it on `live`.
pub fn outside(lab: &Lab, from: CommitId, old: &Files, new: &Files) -> CommitId {
    outside_with(lab, from, between(old, new))
}

pub fn outside_with(lab: &Lab, from: CommitId, changes: Vec<Change>) -> CommitId {
    let commit = NewCommit::new(From::At(from), "outside\n", changes);
    let commit = lab.import(&[commit])[0];
    lab.set_live(commit);
    commit
}

/// A file outside the layout, or one the tree builder can't make.
pub fn put_raw(path: &str, bytes: &[u8]) -> Change {
    put_file(path, bytes)
}

/// A memory's path in full.
pub fn path(at: &str) -> String {
    let full: MemoryPath = crate::build::full(at);
    full.to_string()
}

/// A value the secret list holds, put together at run time.
pub fn secret() -> String {
    ["Q7wE9rT2", "yU4iO6pA", "sD8fG1hJ"].concat()
}
