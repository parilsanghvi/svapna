//! Memory trees built in memory, and the spy tree (TV) that logs what is read of them.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use svapna_memory::{
    Author, CodeRef, Date, Evidence, FileEntry, Hash, Kind, Link, MemoryError, MemoryPath,
    NodeFile, PathKind, Record, Rel, Scope, Source, Timestamp, Tombstone, TreeView, Unreadable,
    new_root,
};
use svapna_store::ProjectId;

use crate::h::hash_of;
use crate::nodes::{H1, PA, PB, id, n_min, stamp, t0};

pub const PC: &str = "c7d8e9f0-1a2b-4c3d-8e4f-5a6b7c8d9e0f";
pub const N1: &str = "k3m9q2xa";
pub const N2: &str = "p8d2r7wc";
pub const N3: &str = "t5v6w7y8";
pub const N4: &str = "b4c5d6e7";
pub const N5: &str = "f8g9h0j1";
/// No fixture has it.
pub const NOWHERE: &str = "zzzzzzzz";
pub const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

const PROJECTS: [(&str, &str); 3] = [("PA", PA), ("PB", PB), ("PC", PC)];

pub fn project_id(name: &str) -> ProjectId {
    let known = PROJECTS.iter().find(|(short, _)| *short == name);
    ProjectId::parse(known.map_or(name, |(_, id)| id)).expect("a project id")
}

pub fn scope_of(name: &str) -> Scope {
    if name == "user" {
        Scope::User
    } else {
        Scope::Project(project_id(name))
    }
}

/// The path that `PA/nodes/k3m9q2xa` stands for.
pub fn full(at: &str) -> MemoryPath {
    let (scope, rest) = at.split_once('/').expect("a scope");
    let folder = match scope {
        "user" => "user".to_owned(),
        project => format!("projects/{}", project_id(project)),
    };
    let end = if rest.starts_with("tombstones/") {
        "toml"
    } else {
        "md"
    };
    MemoryPath::parse(&format!("{folder}/{rest}.{end}")).expect("a memory path")
}

/// The other way round; a scope's folder gives its name.
pub fn short(path: &str) -> String {
    let mut path = path.to_owned();
    for (name, id) in PROJECTS {
        path = path.replace(&format!("projects/{id}"), name);
    }
    let bare = path.strip_suffix(".md").or(path.strip_suffix(".toml"));
    bare.unwrap_or(&path).to_owned()
}

/// A node with this title and nothing that can break a rule.
pub fn n(title: &str) -> NodeFile {
    NodeFile {
        title: title.to_owned(),
        kind: Kind::ProjectConvention,
        summary: "NODE-TEXT s".to_owned(),
        open_when: "NODE-TEXT w".to_owned(),
        ..n_min()
    }
}

/// A node whose three fields are these.
pub fn fields(title: &str, summary: &str, open_when: &str) -> NodeFile {
    NodeFile {
        summary: summary.to_owned(),
        open_when: open_when.to_owned(),
        ..n(title)
    }
}

pub fn link(to: &str, rel: Rel) -> Link {
    Link { to: id(to), rel }
}

pub fn opens<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<Link> {
    ids.into_iter().map(|to| link(to, Rel::Open)).collect()
}

pub fn conflicts<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<Link> {
    ids.into_iter().map(|to| link(to, Rel::Conflicts)).collect()
}

pub fn code_ref(path: &str) -> CodeRef {
    CodeRef {
        path: path.to_owned(),
        symbol: None,
        branch: None,
        commit: COMMIT.to_owned(),
    }
}

/// A code ref with a symbol and a branch.
pub fn named_ref(path: &str, symbol: &str, branch: &str) -> CodeRef {
    CodeRef {
        symbol: Some(symbol.to_owned()),
        branch: Some(branch.to_owned()),
        ..code_ref(path)
    }
}

pub fn evidence(project: &str, snippet: &str) -> Evidence {
    Evidence {
        date: Date::parse("2026-12-17").expect("a date"),
        hash: hash_of(H1),
        source: Source::UserTyped,
        project: project_id(project),
        snippet: snippet.to_owned(),
        question: None,
    }
}

pub fn dream() -> Author {
    Author::Dream {
        model: Some("model-a".to_owned()),
        dream_logic: "1".to_owned(),
    }
}

pub fn deleted() -> Timestamp {
    stamp("2026-12-18T10:00:00Z")
}

/// The eight characters of the `n`th generated id of a scope.
pub fn nth(letter: char, n: usize) -> String {
    format!("{letter}{n:07}")
}

/// One change to a tree.
pub type Edit = fn(&mut Files);

/// Every file of a tree, by its path.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Files(pub BTreeMap<MemoryPath, Vec<u8>>);

impl Files {
    /// A changed copy.
    pub fn with(&self, change: impl FnOnce(&mut Self)) -> Self {
        let mut next = self.clone();
        change(&mut next);
        next
    }

    pub fn raw(&mut self, at: &str, bytes: impl Into<Vec<u8>>) {
        self.0.insert(full(at), bytes.into());
    }

    /// Puts a node here with the id and scope the path gives it.
    pub fn add(&mut self, at: &str, node: NodeFile) {
        let scope = full(at).scope().kind();
        self.add_as(at, NodeFile { scope, ..node });
    }

    /// The same, keeping the scope the node names.
    pub fn add_as(&mut self, at: &str, node: NodeFile) {
        let path = full(at);
        let id = path.id().clone();
        let bytes = NodeFile { id, ..node }.to_bytes(&path).expect("a node");
        self.0.insert(path, bytes);
    }

    /// A scope's root with these entries.
    pub fn root<'a>(&mut self, scope: &str, open: impl IntoIterator<Item = &'a str>) {
        let path = MemoryPath::root(scope_of(scope));
        let bytes = new_root(path.scope().kind(), t0());
        let mut root = NodeFile::parse(&path, &bytes).expect("a root");
        root.links = opens(open);
        self.add(&format!("{scope}/root"), root);
    }

    pub fn node(&self, at: &str) -> NodeFile {
        let path = full(at);
        NodeFile::parse(&path, &self.0[&path]).expect("a node")
    }

    pub fn edit(&mut self, at: &str, change: impl FnOnce(&mut NodeFile)) {
        let mut node = self.node(at);
        change(&mut node);
        self.add_as(at, node);
    }

    /// Adds these links to a node or root.
    pub fn join(&mut self, at: &str, links: Vec<Link>) {
        self.edit(at, |node| node.links.extend(links));
    }

    /// Takes every link to this id out of the tree.
    pub fn unlink(&mut self, to: &str) {
        for path in self.0.keys().cloned().collect::<Vec<_>>() {
            if path.kind() != PathKind::Tombstone {
                let at = short(path.as_str());
                if self.node(&at).links.iter().any(|l| l.to == id(to)) {
                    self.edit(&at, |node| node.links.retain(|l| l.to != id(to)));
                }
            }
        }
    }

    pub fn gone(&mut self, at: &str) {
        self.0.remove(&full(at)).expect("a file to remove");
    }

    /// Puts a tombstone here with the id the path gives it.
    pub fn tomb(&mut self, at: &str, tombstone: Tombstone) {
        let path = full(at);
        let id = path.id().clone();
        let bytes = Tombstone { id, ..tombstone }.to_bytes(&path);
        self.0.insert(path, bytes.expect("a tombstone"));
    }

    /// Puts the tombstone of a node that is nowhere in the tree.
    pub fn old_tomb(&mut self, at: &str) {
        self.tomb(at, Tombstone::for_node(&n("NODE-TEXT gone"), deleted()));
    }

    /// Deletes a node as the user does, its tombstone in its place; links to it stay.
    pub fn bury(&mut self, at: &str) {
        let node = self.node(at);
        self.gone(at);
        let (scope, rest) = at.split_once('/').expect("a scope");
        let (_, id) = rest.split_once('/').expect("an id");
        let at = format!("{scope}/tombstones/{id}");
        self.tomb(&at, Tombstone::for_node(&node, deleted()));
    }

    /// Adds `count` small nodes to a scope, 20 below each, all reachable, and its root.
    pub fn grow(&mut self, scope: &str, letter: char, count: usize) {
        let ids: Vec<String> = (0..count).map(|k| nth(letter, k)).collect();
        let below = |from: usize| ids.iter().skip(from).take(20).map(String::as_str);
        self.root(scope, below(0));
        for (k, id) in ids.iter().enumerate() {
            let links = opens(below(20 * (k + 1)));
            let node = fields(id, "s", "w");
            self.add(&format!("{scope}/nodes/{id}"), NodeFile { links, ..node });
        }
    }

    pub fn view(&self) -> Tv {
        Tv::new(self)
    }
}

/// The spy tree (TV): it logs every content read, and can fail one.
pub struct Tv {
    files: BTreeMap<MemoryPath, FileEntry>,
    bytes: BTreeMap<MemoryPath, Vec<u8>>,
    reads: Arc<Mutex<Vec<String>>>,
    fails: Option<MemoryPath>,
}

impl Tv {
    pub fn new(files: &Files) -> Self {
        Self {
            files: files
                .0
                .iter()
                .map(|(path, bytes)| {
                    let entry = FileEntry {
                        id: Hash::of_object("blob", bytes),
                        size: Some(bytes.len() as u64),
                    };
                    (path.clone(), entry)
                })
                .collect(),
            bytes: files.0.clone(),
            reads: Arc::default(),
            fails: None,
        }
    }

    pub fn failing(mut self, at: &str) -> Self {
        self.fails = Some(full(at));
        self
    }

    pub fn blob(&self, at: &str) -> Hash {
        self.files[&full(at)].id
    }

    /// Every file read since the last time this was asked, in short form.
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.reads.lock().expect("reads"))
    }
}

impl TreeView for Tv {
    fn files(&self) -> &BTreeMap<MemoryPath, FileEntry> {
        &self.files
    }

    fn bytes(&self, path: &MemoryPath) -> Result<Vec<u8>, MemoryError> {
        self.reads.lock().expect("reads").push(short(path.as_str()));
        if self.fails.as_ref() == Some(path) {
            let what = Unreadable::Path(path.to_string());
            return Err(MemoryError::Unreadable { what });
        }
        let bytes = self.bytes.get(path);
        bytes.cloned().ok_or_else(|| MemoryError::NotFound {
            path: path.to_string(),
        })
    }

    fn record(&self, path: &MemoryPath) -> Result<Option<Record>, MemoryError> {
        Ok(Record::parse(path, &self.bytes(path)?).ok())
    }
}
