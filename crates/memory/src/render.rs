//! The text of a memory as the model is sent it, which is also what the checker measures (M2 OUT, M3 RS5, MO3).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use svapna_store::ProjectId;

use crate::check::{Record, TreeView};
use crate::error::MemoryError;
use crate::header::Format;
use crate::ids::NodeId;
use crate::layout::{MemoryPath, PathKind, Scope};
use crate::node::{Kind, NodeFile, Rel};
use crate::text::{TextKind, escape, escape_line};

const OPEN_NEXT: &str = "Open next:";
const CONFLICTS: &str = "May conflict with:";
/// The heading when a memory of the user and one of the project conflict (V2.5 D3 WK3).
const MORE_SPECIFIC: &str =
    "May conflict with (for this project, the project memory is the more specific one):";
/// What the agent reads in every `behavior` memory (V2.5 D3 WK2).
const HABIT: &str =
    "This is a habit svapna noticed. Suggest it when it fits; don't act on it by yourself.\n";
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
            bare: open_text(node, "", CONFLICTS, "").len(),
        }
    }

    /// The length of [`render_open`] with entry lines of this size after `Open next:`, and these conflicts.
    #[must_use]
    pub fn open(self, opens: usize, conflicts: Conflicts) -> usize {
        self.bare + section_len(OPEN_NEXT, opens) + conflicts.len()
    }
}

/// The size of a list of conflicts, and which heading it has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Conflicts {
    lines: usize,
    more_specific: bool,
}

impl Conflicts {
    /// The entry line of `other` in the list of `node`.
    #[must_use]
    pub fn between(node: &NodeFile, other: &NodeFile, entry: usize) -> Self {
        Self {
            lines: entry,
            more_specific: is_across(node, other),
        }
    }

    /// Both in one list.
    #[must_use]
    pub fn and(self, more: Self) -> Self {
        Self {
            lines: self.lines + more.lines,
            more_specific: self.more_specific || more.more_specific,
        }
    }

    /// How many bytes the list adds, its heading included.
    #[must_use]
    pub fn len(self) -> usize {
        section_len(conflicts_heading(self.more_specific), self.lines)
    }

    /// Whether there is no list at all.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.lines == 0
    }
}

/// Whether two memories in conflict are the user's and a project's, and a dream's format is in one of them (V2.5 D3 WK3).
fn is_across(one: &NodeFile, other: &NodeFile) -> bool {
    one.scope != other.scope && [one, other].iter().any(|node| node.format == Format::Two)
}

fn conflicts_heading(more_specific: bool) -> &'static str {
    if more_specific {
        MORE_SPECIFIC
    } else {
        CONFLICTS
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

    /// Every node some node here names with `conflicts`.
    pub(crate) fn named(&self) -> impl Iterator<Item = &NodeId> {
        self.named_by.keys()
    }

    /// The nodes here that name `node`, as its open output lists them.
    pub(crate) fn namers(&self, node: &NodeFile) -> Conflicts {
        let namers = self.named_by.get(&node.id).into_iter().flatten();
        let namers = namers.filter_map(|namer| self.get(namer));
        listed(node, namers.map(|header| &**header))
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
            rest: header.lengths.open(opens, Conflicts::default()),
            conflicts: listed(&header.node, self.conflicts(&header.node)),
        }
    }
}

fn listed<'a>(node: &NodeFile, headers: impl Iterator<Item = &'a Header>) -> Conflicts {
    let lines = headers.map(|h| Conflicts::between(node, &h.node, h.lengths.entry));
    lines.fold(Conflicts::default(), Conflicts::and)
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
    conflicts: Conflicts,
}

impl OpenLen {
    pub(crate) fn with_more_conflicts(self, more: Conflicts) -> usize {
        self.rest + self.conflicts.and(more).len()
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
    let more_specific = view.conflicts(node).any(|h| is_across(node, &h.node));
    open_text(
        node,
        &entries(view.opens(node)),
        conflicts_heading(more_specific),
        &entries(view.conflicts(node)),
    )
}

fn open_text(node: &NodeFile, opens: &str, heading: &str, conflicts: &str) -> String {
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
    section(&mut out, heading, conflicts);
    if node.kind == Kind::Behavior {
        out.push_str(HABIT);
    }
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
