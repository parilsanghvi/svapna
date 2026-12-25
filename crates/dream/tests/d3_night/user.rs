//! The user at work in memory, through svapna's own write, and the rows of T-D3-36.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use svapna_memory::{
    Action, Actor, Change, CommitId, DeleteReason, MemoryError, MemoryRepo, Tombstone,
    TreeView as _, WriteInputs,
};

use crate::build::{Files, deleted, opens};
use crate::h::far;
use crate::home::World;
use crate::lab::convention;

/// What one act does to the files.
pub type Does = fn(&mut Files);

#[derive(Clone)]
pub struct Hand {
    mem: Arc<MemoryRepo>,
    /// Whether the user is writing just now.
    pub writes: Arc<AtomicBool>,
}

/// The changes that make `new` of `old`.
pub fn diff(old: &Files, new: &Files) -> Vec<Change> {
    let is_new = |(path, bytes): &(_, &Vec<u8>)| old.0.get(*path) != Some(*bytes);
    let put = new
        .0
        .iter()
        .filter(is_new)
        .map(|(path, bytes)| Change::Put {
            path: path.clone(),
            bytes: bytes.clone(),
        });
    let gone = old.0.keys().filter(|path| !new.0.contains_key(*path));
    let gone = gone.map(|path| Change::Remove { path: path.clone() });
    put.chain(gone).collect()
}

impl Hand {
    pub fn of(w: &World, writes: Arc<AtomicBool>) -> Self {
        let mem = Arc::clone(&w.mem);
        Self { mem, writes }
    }

    pub fn at(&self) -> CommitId {
        self.mem.status().last.expect("a trusted commit")
    }

    pub fn files(&self) -> Files {
        let reader = self.mem.reader();
        let tree = reader.tree_view(self.at(), far());
        let tree = tree.expect("the tree");
        let paths = tree.files().keys();
        let files = paths.map(|path| (path.clone(), tree.bytes(path).expect("a file")));
        Files(files.collect())
    }

    /// One write on the memory of now, which must work.
    pub fn does(&self, action: Action, change: impl FnOnce(&mut Files)) -> CommitId {
        let old = self.files();
        let new = old.with(change);
        let made = self.try_on(self.at(), &diff(&old, &new), action);
        made.unwrap_or_else(|e| panic!("the user's {action:?}: {e}"))
    }

    pub fn try_on(
        &self,
        base: CommitId,
        changes: &[Change],
        action: Action,
    ) -> Result<CommitId, MemoryError> {
        self.writes.store(true, Ordering::SeqCst);
        let inputs = WriteInputs::default();
        let made = self.mem.write(changes, base, &inputs, Actor::User, action);
        self.writes.store(false, Ordering::SeqCst);
        made
    }

    pub fn all(&self, acts: &[(Action, Does)]) {
        for (action, does) in acts {
            self.does(*action, does);
        }
    }
}

/// A text edit in the app: the file is the user's from then on (UE1).
pub fn edit(t: &mut Files, at: &str) {
    t.edit(at, |node| {
        node.title.push_str(" mine");
        node.body.push_str("The user's own line.\n");
        node.protected = true;
    });
}

/// Puts a live memory of this scope at the top of its root, and nowhere else.
pub fn to_the_top(t: &mut Files, scope: &str, id: &str) {
    t.unlink(id);
    t.edit(&format!("{scope}/root"), |root| {
        root.links.splice(0..0, opens([id]));
    });
}

/// Deletes a memory as the app does: its links go, its tombstone comes.
pub fn take_out(t: &mut Files, at: &str, reason: DeleteReason) {
    let node = t.node(at);
    let stone = match reason {
        DeleteReason::UserDeleted => Tombstone::for_node(&node, deleted()),
        reason => Tombstone::because(&node, deleted(), vec![reason]),
    };
    t.gone(at);
    let stone_at = at.replace("/nodes/", "/tombstones/");
    t.tomb(&stone_at.replace("/bench/", "/tombstones/"), stone);
    t.unlink(node.id.as_str());
}

/// Puts a deleted memory back into `nodes/`, open from its root.
pub fn restore(t: &mut Files, scope: &str, id: &str, node: svapna_memory::NodeFile) {
    t.gone(&format!("{scope}/tombstones/{id}"));
    let node = svapna_memory::NodeFile {
        protected: true,
        links: Vec::new(),
        ..node
    };
    t.add(&format!("{scope}/nodes/{id}"), node);
    t.join(&format!("{scope}/root"), opens([id]));
}

/// One row of T-D3-36: what the user does, and the operations of NIGHT-D that are left out for it.
pub struct Row {
    pub name: &'static str,
    pub acts: &'static [(Action, Does)],
    pub out: &'static [&'static str],
}

const fn row(
    name: &'static str,
    acts: &'static [(Action, Does)],
    out: &'static [&'static str],
) -> Row {
    Row { name, acts, out }
}

pub const ROWS: [Row; 16] = [
    row(
        "a",
        &[(Action::Edit, |t| edit(t, "PA/nodes/pc000002"))],
        &["AddEvidence pc000002"],
    ),
    row(
        "b",
        &[(Action::Edit, |t| edit(t, "PA/nodes/pc000003"))],
        &["Delete pc000003"],
    ),
    row(
        "c",
        &[(Action::Edit, |t| edit(t, "PA/nodes/ph000001"))],
        &["BenchStale ph000001"],
    ),
    row(
        "d",
        &[(Action::Edit, |t| edit(t, "PA/nodes/pp000001"))],
        &["Demote pp000001"],
    ),
    row(
        "e",
        &[
            (Action::Pin, |t| {
                t.edit("PA/nodes/pc000003", |node| node.pinned = true);
            }),
            (Action::Pin, |t| {
                t.edit("PA/nodes/pp000001", |node| node.pinned = true);
            }),
        ],
        &["Delete pc000003", "Demote pp000001"],
    ),
    row(
        "f",
        &[(Action::Relink, |t| to_the_top(t, "PA", "pc000002"))],
        &[],
    ),
    row(
        "g",
        &[
            (Action::Relink, |t| {
                t.unlink("pp000001");
                t.join("PA/nodes/pc000001", opens(["pp000001"]));
            }),
            (Action::Relink, |t| to_the_top(t, "PA", "pp000001")),
        ],
        &["Demote pp000001"],
    ),
    row(
        "h",
        &[(Action::Edit, |t| edit(t, "PA/nodes/pxc00001"))],
        &[],
    ),
    row(
        "i",
        &[(Action::Delete, |t| {
            take_out(t, "PA/nodes/pxc00001", DeleteReason::UserDeleted);
            t.join("PA/root", opens(["pc000002", "pe000001"]));
        })],
        &[],
    ),
    row(
        "j",
        &[(Action::Delete, |t| {
            take_out(t, "PA/nodes/pc000002", DeleteReason::UserDeleted);
            t.join("PA/nodes/pxc00001", opens(["pc000003", "pc000007"]));
        })],
        &["AddEvidence pc000002"],
    ),
    row(
        "k",
        &[(Action::Delete, |t| {
            take_out(t, "PA/bench/pc000004", DeleteReason::UserRejected);
        })],
        &["Promote pc000004"],
    ),
    row(
        "l",
        &[(Action::Restore, |t| {
            restore(t, "PA", "pg000001", convention("No tabs"));
        })],
        &["Bench pc000005"],
    ),
    row(
        "m",
        &[(Action::Delete, |t| {
            take_out(t, "PA/nodes/pc000001", DeleteReason::UserDeleted);
        })],
        &["Promote pc000004"],
    ),
    row(
        "n",
        &[(Action::Edit, |t| edit(t, "PB/nodes/bc000001"))],
        &[],
    ),
    row(
        "o",
        &[(Action::Create, |t| {
            t.add("PA/nodes/pw000001", crate::lab::by_user("Preferences"));
            t.join("PA/root", opens(["pw000001"]));
        })],
        &[],
    ),
    row(
        "p",
        &[(Action::Relink, |t| to_the_top(t, "PA", "ph000001"))],
        &["BenchStale ph000001"],
    ),
];

pub fn row_of(name: &str) -> &'static Row {
    static ALL: [Row; 16] = ROWS;
    ALL.iter().find(|row| row.name == name).expect("a row")
}

/// NIGHT-D as T-D3-36 has it: matched against memories, and with D7's own events.
pub fn night_of_the_rows() -> crate::lab::Night {
    use crate::lab::{score, strike};
    let mut night = crate::night_d::night_d()
        .matching("PA/pc000004", &["pc000001"])
        .matching("PA/pc000005", &["pg000001"]);
    night.events = vec![
        score("pc000002", -125),
        strike("ph000001"),
        score("pc000006", -125),
    ];
    night
}
