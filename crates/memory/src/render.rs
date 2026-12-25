//! The text of a memory as the model is sent it, which is also what the checker measures (M2 OUT, M3 RS5, MO3).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use svapna_store::ProjectId;

use crate::check::{Record, TreeView};
use crate::error::MemoryError;
use crate::ids::NodeId;
use crate::layout::{MemoryPath, PathKind, Scope};
use crate::node::{NodeFile, Rel};
use crate::text::{TextKind, escape, escape_line};

const OPEN_NEXT: &str = "Open next:";
const CONFLICTS: &str = "May conflict with:";
/// How much of a code ref's commit is shown.
const SHOWN_COMMIT: usize = 12;

/// A node without its body, and the sizes the body gave (CK8).
#[derive(Clone)]
pub struct Header {
    /// The node, its body left out.
    pub node: NodeFile,
    /// How many bytes its body has.
    pub body_len: usize,
    lengths: Lengths,
}

/// The sizes a node's own text gives; its links don't change them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lengths {
    /// Its entry line.
    pub entry: usize,
    /// Its open output without the two lists.
    bare: usize,
}

impl Lengths {
    /// The sizes of a node with its body.
    #[must_use]
    pub fn of(node: &NodeFile) -> Self {
        Self {
            entry: render_entry(node).len(),
            bare: open_text(node, "", "").len(),
        }
    }

    /// The length of [`render_open`] with entry lines of these sizes in its two lists.
    #[must_use]
    pub fn open(self, opens: usize, conflicts: usize) -> usize {
        self.bare + section_len(OPEN_NEXT, opens) + section_len(CONFLICTS, conflicts)
    }
}

impl Header {
    pub(crate) fn of(mut node: NodeFile) -> Self {
        let lengths = Lengths::of(&node);
        let body_len = std::mem::take(&mut node.body).len();
        Self {
            node,
            body_len,
            lengths,
        }
    }
}

/// One scope's `nodes/`, and which of them name a node with `conflicts`.
#[derive(Default)]
pub(crate) struct Layer {
    nodes: HashMap<NodeId, Arc<Header>>,
    named_by: BTreeMap<NodeId, BTreeSet<NodeId>>,
}

impl Layer {
    pub(crate) fn add(&mut self, header: Arc<Header>) {
        let id = &header.node.id;
        for to in header.node.targets(Rel::Conflicts) {
            let namers = self.named_by.entry(to.clone()).or_default();
            namers.insert(id.clone());
        }
        self.nodes.insert(id.clone(), header);
    }

    pub(crate) fn get(&self, id: &NodeId) -> Option<&Arc<Header>> {
        self.nodes.get(id)
    }

    /// Each node some node here names with `conflicts`, and the size of those nodes' entry lines.
    pub(crate) fn named(&self) -> impl Iterator<Item = (&NodeId, usize)> {
        self.named_by.iter().map(|(id, namers)| {
            let lines = namers.iter().filter_map(|namer| self.get(namer));
            (id, lines.map(|header| header.lengths.entry).sum())
        })
    }
}

/// The nodes one task can see: the user's and at most one project's (OUT5).
pub struct MemoryView {
    user: Arc<Layer>,
    project: Option<Layer>,
}

impl MemoryView {
    /// Reads every node of `tree` that a task in `project`, or in none, can see.
    #[expect(clippy::missing_errors_doc, reason = "only the tree's own read errors")]
    pub fn build(tree: &dyn TreeView, project: Option<&ProjectId>) -> Result<Self, MemoryError> {
        let user = read_layer(tree, &Scope::User)?;
        let project = project.map(|id| read_layer(tree, &Scope::Project(id.clone())));
        Ok(Self::of(Arc::new(user), project.transpose()?))
    }

    pub(crate) fn of(user: Arc<Layer>, project: Option<Layer>) -> Self {
        Self { user, project }
    }

    fn layers(&self) -> impl Iterator<Item = &Layer> {
        self.project.iter().chain([&*self.user])
    }

    fn get(&self, id: &NodeId) -> Option<&Arc<Header>> {
        self.layers().find_map(|layer| layer.get(id))
    }

    fn visible<'a>(
        &'a self,
        ids: impl IntoIterator<Item = &'a NodeId>,
    ) -> impl Iterator<Item = &'a Header> {
        ids.into_iter().filter_map(|id| self.get(id)).map(|h| &**h)
    }

    fn opens<'a>(&'a self, node: &'a NodeFile) -> impl Iterator<Item = &'a Header> {
        self.visible(node.targets(Rel::Open))
    }

    /// The node's own `conflicts` targets, then the nodes that name it, each once (OUT4).
    fn conflicts<'a>(&'a self, node: &'a NodeFile) -> impl Iterator<Item = &'a Header> {
        let inbound: BTreeSet<_> = self
            .layers()
            .filter_map(|layer| layer.named_by.get(&node.id))
            .flatten()
            .collect();
        let mut seen = HashSet::new();
        let each_once = node
            .targets(Rel::Conflicts)
            .chain(inbound)
            .filter(move |id| seen.insert(*id));
        self.visible(each_once)
    }

    /// The nodes [`render_open`] lists for `node`, in its order, each once (M3 RC1).
    pub fn listed<'a>(&'a self, node: &'a NodeFile) -> impl Iterator<Item = &'a NodeId> {
        let mut seen = HashSet::new();
        self.opens(node)
            .chain(self.conflicts(node))
            .map(|header| &header.node.id)
            .filter(move |id| seen.insert(*id))
    }

    /// The length of [`render_entries`] for these ids.
    pub(crate) fn entries_len<'a>(&'a self, ids: impl IntoIterator<Item = &'a NodeId>) -> usize {
        self.visible(ids).map(|header| header.lengths.entry).sum()
    }

    /// The length of [`render_open`] for a node whose body isn't at hand.
    pub(crate) fn open_len(&self, header: &Header) -> OpenLen {
        let opens = self.opens(&header.node).map(|h| h.lengths.entry).sum();
        OpenLen {
            rest: header.lengths.open(opens, 0),
            conflicts: self.conflicts(&header.node).map(|h| h.lengths.entry).sum(),
        }
    }
}

fn read_layer(tree: &dyn TreeView, scope: &Scope) -> Result<Layer, MemoryError> {
    let mut layer = Layer::default();
    let nodes = |path: &&MemoryPath| path.kind() == PathKind::Node && path.scope() == scope;
    for path in tree.files().keys().filter(nodes) {
        if let Some(Record::Node(node)) = tree.record(path)? {
            layer.add(Arc::new(Header::of(node)));
        }
    }
    Ok(layer)
}

/// The size of an open output, its `conflicts` lines apart, so another view's can be added.
#[derive(Clone, Copy)]
pub(crate) struct OpenLen {
    rest: usize,
    conflicts: usize,
}

impl OpenLen {
    pub(crate) fn with_more_conflicts(self, more: usize) -> usize {
        self.rest + section_len(CONFLICTS, self.conflicts + more)
    }
}

/// A node's entry line, its LF included (M3 RS5).
#[must_use]
pub fn render_entry(node: &NodeFile) -> String {
    format!(
        "- {}: {} | {} | open when: {}\n",
        node.id,
        escape_line(&node.title),
        escape_line(&node.summary),
        escape_line(&node.open_when),
    )
}

/// The entry line of each of these nodes the view can see, in this order (OUT2).
#[must_use]
pub fn render_entries<'a>(
    view: &'a MemoryView,
    ids: impl IntoIterator<Item = &'a NodeId>,
) -> String {
    entries(view.visible(ids))
}

fn entries<'a>(headers: impl Iterator<Item = &'a Header>) -> String {
    headers.map(|header| render_entry(&header.node)).collect()
}

/// What `memory_open` gives for a node, with no LF at its end (M3 MO3).
#[must_use]
pub fn render_open(view: &MemoryView, node: &NodeFile) -> String {
    open_text(
        node,
        &entries(view.opens(node)),
        &entries(view.conflicts(node)),
    )
}

fn open_text(node: &NodeFile, opens: &str, conflicts: &str) -> String {
    let mut out = format!(
        "<memory-node id=\"{}\" kind=\"{}\" scope=\"{}\">\nTitle: {}\nSummary: {}\n",
        node.id,
        node.kind.as_str(),
        node.scope.as_str(),
        escape_line(&node.title),
        escape_line(&node.summary),
    );
    section(&mut out, "Code references:", &code_refs(node));
    section(&mut out, OPEN_NEXT, opens);
    section(&mut out, CONFLICTS, conflicts);
    let body = node.body.strip_suffix('\n').unwrap_or(&node.body);
    if !body.is_empty() {
        section(&mut out, "Body:", &escape(body, TextKind::Body));
        out.push('\n');
    }
    out.push_str("</memory-node>");
    out
}

fn section(out: &mut String, label: &str, lines: &str) {
    if !lines.is_empty() {
        out.extend([label, "\n", lines]);
    }
}

/// The length [`section`] adds.
fn section_len(label: &str, lines: usize) -> usize {
    if lines == 0 {
        0
    } else {
        label.len() + 1 + lines
    }
}

fn code_refs(node: &NodeFile) -> String {
    let mut out = String::new();
    for code_ref in &node.code_refs {
        out.push_str("- ");
        out.push_str(&escape_line(&code_ref.path));
        for (label, value) in [("symbol", &code_ref.symbol), ("branch", &code_ref.branch)] {
            if let Some(value) = value {
                out.extend([" | ", label, ": ", &escape_line(value)]);
            }
        }
        let commit: String = code_ref.commit.chars().take(SHOWN_COMMIT).collect();
        out.extend([" | commit: ", &escape_line(&commit), "\n"]);
    }
    out
}

/// The estimate a token budget is checked with (P1.3 V12).
#[must_use]
pub fn estimate_tokens(bytes: usize) -> u64 {
    u64::try_from(bytes.div_ceil(3)).unwrap_or(u64::MAX)
}
