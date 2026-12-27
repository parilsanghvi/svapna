//! What a run's memory tools read: the task's pinned commit, as its project sees it (M3 IF4, MO2 to MO6, UH3 to UH8).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use svapna_memory::limits::OPEN_OUTPUT_BYTES;
use svapna_memory::{
    CommitId, FileEntry, MemoryError, MemoryPath, MemoryView, NodeId, PathKind, Record, Scope,
    TextKind, Tree, TreeView, check_text, render_open,
};
use svapna_store::ProjectId;

use super::{
    MemoryRead, MemorySource, Pinned, READ_LIMIT, RunMemory, StartMemory, StartState, UsedScope,
    within,
};
use crate::cancel::CancelToken;

/// How a read for a memory call ended.
pub(crate) enum Answer<T> {
    /// With this.
    Given(T),
    /// Memory can't be read now, whatever the reason (UH3).
    Unavailable,
    /// The user stopped the run first.
    Stopped,
}

/// What opening a memory came to.
pub(crate) enum Opening {
    /// Its text, and the memories its links list.
    Text { text: String, listed: Vec<String> },
    /// None the task can see (MO5).
    Unknown,
    /// One over its size cap (MO6).
    TooLarge,
}

/// The commit a task reads.
#[derive(Clone, Copy)]
enum Pin {
    At(CommitId),
    /// Memory was held with no trusted commit, so it reads as empty (PN2).
    Empty,
    Unreadable,
}

/// A run's view of memory.
pub(crate) struct RunView {
    source: Option<MemorySource>,
    pin: Pin,
    project: ProjectId,
    /// Built at the first memory the run opens, and kept (MO4).
    nodes: Option<Arc<MemoryView>>,
}

impl RunView {
    /// The view of a task with this start record; `None` with none (PN7).
    pub(crate) fn of(
        memory: &RunMemory,
        start: Option<&StartMemory>,
        project: &ProjectId,
    ) -> Option<Box<Self>> {
        let start = start?;
        let pin = match (start.state, &start.commit) {
            (StartState::Unavailable | StartState::NotReady, _) => Pin::Unreadable,
            (StartState::Ok | StartState::Held, None) => Pin::Empty,
            (StartState::Ok | StartState::Held, Some(commit)) => {
                CommitId::parse(commit).map_or(Pin::Unreadable, Pin::At)
            }
        };
        Some(Box::new(Self {
            source: memory.source.clone(),
            pin,
            project: project.clone(),
            nodes: None,
        }))
    }

    /// Runs reads for one call together, until `deadline`.
    async fn read<T: Send + 'static>(
        &self,
        commit: CommitId,
        deadline: Instant,
        cancel: &CancelToken,
        read: impl FnOnce(&Pinned<'_>) -> Result<T, MemoryError> + Send + 'static,
    ) -> Answer<T> {
        let Some(lent) = self.source.as_ref().and_then(|lend| lend()) else {
            tracing::warn!("memory is closed; a memory call goes without it");
            return Answer::Unavailable;
        };
        let project = Scope::Project(self.project.clone());
        let answer = within(deadline, cancel, move || {
            read(&Pinned {
                lent: &lent,
                commit,
                project,
                deadline,
            })
        });
        match answer.await {
            Some(Ok(found)) => Answer::Given(found),
            Some(Err(error)) => {
                tracing::warn!(%commit, %error, "memory could not be read for a memory call");
                Answer::Unavailable
            }
            None if cancel.is_cancelled() => Answer::Stopped,
            None => {
                tracing::warn!(%commit, "memory gave a memory call no answer in time");
                Answer::Unavailable
            }
        }
    }

    /// What `memory_open` gives for an id.
    pub(crate) async fn open(&mut self, id: NodeId, cancel: &CancelToken) -> Answer<Opening> {
        let commit = match self.pin {
            Pin::At(commit) => commit,
            Pin::Empty => return Answer::Given(Opening::Unknown),
            Pin::Unreadable => return Answer::Unavailable,
        };
        let kept = self.nodes.clone();
        let project = self.project.clone();
        let deadline = Instant::now() + READ_LIMIT;
        let read = self.read(commit, deadline, cancel, move |pinned| {
            open(pinned, &id, kept, &project)
        });
        match read.await {
            Answer::Given(None) => Answer::Given(Opening::Unknown),
            Answer::Given(Some((nodes, opening))) => {
                self.nodes = Some(nodes);
                Answer::Given(opening)
            }
            Answer::Unavailable => Answer::Unavailable,
            Answer::Stopped => Answer::Stopped,
        }
    }

    /// Whose memory each id names, `None` for one the task can't see (MA2).
    pub(crate) async fn scopes(
        &self,
        ids: &[String],
        deadline: Instant,
        cancel: &CancelToken,
    ) -> Answer<Vec<Option<UsedScope>>> {
        let commit = match self.pin {
            Pin::At(commit) => commit,
            Pin::Empty => return Answer::Given(vec![None; ids.len()]),
            Pin::Unreadable => return Answer::Unavailable,
        };
        let ids: Vec<_> = ids.iter().map(|id| NodeId::parse(id)).collect();
        self.read(commit, deadline, cancel, move |pinned| {
            let tree = pinned.tree()?;
            let scope_of = |id: Option<NodeId>| pinned.scope_of(&tree, &id?).map(UsedScope::from);
            Ok(ids.into_iter().map(scope_of).collect())
        })
        .await
    }

    /// The title of a memory the task can see, `None` when it can't be read before `deadline` or a Stop, or the app couldn't show it as a line (MA2, DV2).
    pub(crate) async fn title(
        &self,
        id: &str,
        scope: UsedScope,
        deadline: Instant,
        cancel: &CancelToken,
    ) -> Option<String> {
        let (Pin::At(commit), Some(id)) = (self.pin, NodeId::parse(id)) else {
            return None;
        };
        let read = self.read(commit, deadline, cancel, move |pinned| {
            let scope = match scope {
                UsedScope::User => &Scope::User,
                UsedScope::Project => &pinned.project,
            };
            Ok(pinned.node(scope, &id)?.map(|node| node.title))
        });
        let Answer::Given(title) = read.await else {
            return None;
        };
        title.filter(|title| check_text(title, TextKind::Line).is_ok())
    }
}

/// Reads one memory and its links' entry lines; `None` when the task can't see it. Blocking.
fn open(
    pinned: &Pinned<'_>,
    id: &NodeId,
    kept: Option<Arc<MemoryView>>,
    project: &ProjectId,
) -> Result<Option<(Arc<MemoryView>, Opening)>, MemoryError> {
    let tree = pinned.tree()?;
    let hidden = &pinned.lent.hidden;
    let scope = pinned.scope_of(&tree, id);
    let Some(scope) = scope.filter(|_| !hidden.contains(id)) else {
        return Ok(None);
    };
    let Some(node) = pinned.node(scope, id)? else {
        return Ok(None);
    };
    // A view built before may still list what is hidden now.
    let kept = kept.filter(|_| hidden.is_empty());
    let nodes = if let Some(nodes) = kept {
        nodes
    } else {
        let files = PinnedTree {
            pinned,
            tree: &tree,
            shown: (!hidden.is_empty()).then(|| {
                let files = tree.files.iter();
                let files = files.filter(|(path, _)| !hidden.contains(path.id()));
                files.map(|(path, file)| (path.clone(), *file)).collect()
            }),
        };
        Arc::new(MemoryView::build(&files, Some(project))?)
    };
    let text = render_open(&nodes, &node);
    if text.len() > OPEN_OUTPUT_BYTES {
        tracing::warn!(commit = %pinned.commit, %id, bytes = text.len(), "a memory is over its size cap; it isn't opened");
        return Ok(Some((nodes, Opening::TooLarge)));
    }
    let listed = nodes.listed(&node).map(ToString::to_string).collect();
    Ok(Some((nodes, Opening::Text { text, listed })))
}

impl Pinned<'_> {
    /// Every file of the commit.
    pub(super) fn tree(&self) -> Result<Arc<Tree>, MemoryError> {
        self.lent.reading(MemoryRead::Tree);
        let tree = self.lent.reader.read_tree(self.commit, self.deadline)?;
        tree.whole()?;
        Ok(tree)
    }

    /// The scopes the task can see, its project's first (MO2).
    fn scopes(&self) -> [&Scope; 2] {
        [&self.project, &Scope::User]
    }

    /// The scope whose `nodes/` has this id (MA2).
    fn scope_of(&self, tree: &Tree, id: &NodeId) -> Option<&Scope> {
        if id.is_root() {
            return None;
        }
        self.scopes().into_iter().find(|scope| {
            let path = MemoryPath::node((*scope).clone(), id.clone());
            tree.files.contains_key(&path)
        })
    }

    /// Whether the commit has any memory the task can see (TD1).
    pub(super) fn has_nodes(&self, tree: &Tree) -> bool {
        tree.files
            .keys()
            .any(|path| path.kind() == PathKind::Node && self.scopes().contains(&path.scope()))
    }
}

/// The pinned commit as the view's builder reads it.
struct PinnedTree<'a> {
    pinned: &'a Pinned<'a>,
    tree: &'a Tree,
    /// Its files without the hidden memories, when there are any.
    shown: Option<BTreeMap<MemoryPath, FileEntry>>,
}

impl TreeView for PinnedTree<'_> {
    fn files(&self) -> &BTreeMap<MemoryPath, FileEntry> {
        self.shown.as_ref().unwrap_or(&self.tree.files)
    }

    fn bytes(&self, path: &MemoryPath) -> Result<Vec<u8>, MemoryError> {
        let Pinned {
            lent,
            commit,
            deadline,
            ..
        } = self.pinned;
        lent.reading(MemoryRead::Node(path.scope(), path.id()));
        lent.reader.read_blob(*commit, path, *deadline)
    }

    fn record(&self, path: &MemoryPath) -> Result<Option<Record>, MemoryError> {
        Ok(Record::parse(path, &self.bytes(path)?).ok())
    }
}
