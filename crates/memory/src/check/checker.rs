//! M2's check hook: which rules a change can break, over which files (M2 CK).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use svapna_policy::is_secret_path;
use svapna_store::ProjectId;

use crate::check::found::{Finding, Found, Rule};
use crate::check::names::Names;
use crate::check::new_refs::to_find;
use crate::check::secrets::Secrets;
use crate::check::{
    CheckHook, Detail, Problem, Record, RedactionValues, RefResult, RefResults, TreeView, content,
};
use crate::ids::{Hash, NodeId};
use crate::layout::{MemoryPath, PathKind, Scope};
use crate::limits;
use crate::limits::OPEN_OUTPUT_BYTES;
use crate::node::{CodeRef, NodeFile, Rel};
use crate::render::{Conflicts, Header, Layer, MemoryView, OpenLen};
use crate::text::{TextKind, check_text};
use crate::tombstone::Tombstone;
use crate::trailers::Action;

/// The checker memory uses (I1). It keeps what a blob alone decides, for the blobs of the last accepted tree and the last one checked.
#[derive(Default)]
pub struct MemoryChecker(Mutex<Kept>);

#[derive(Default)]
struct Kept {
    headers: HashMap<Hash, Arc<Header>>,
    accepted: HashSet<Hash>,
}

impl MemoryChecker {
    /// A checker that has read nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The header of a node's blob, when a check has already read it (CK8).
    #[must_use]
    pub fn header(&self, blob: Hash) -> Option<Arc<Header>> {
        self.kept().headers.get(&blob).cloned()
    }

    /// As the hook's check, but every rule covers the whole tree, whatever changed (test-only, M2-A1).
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn check_whole(
        &self,
        candidate: &dyn TreeView,
        base: Option<&dyn TreeView>,
        values: &RedactionValues,
        refs: Option<&RefResults>,
        action: Option<Action>,
    ) -> Vec<Problem> {
        self.run(candidate, base, values, refs, action, true)
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, blob: Hash, node: NodeFile) -> Arc<Header> {
        if let Some(header) = self.header(blob) {
            return header;
        }
        let header = Arc::new(Header::of(node));
        self.kept().headers.insert(blob, Arc::clone(&header));
        header
    }

    /// The header of a file that parses, from the blobs already read when it is there.
    fn read<'a>(
        &self,
        tree: &dyn TreeView,
        path: &'a MemoryPath,
    ) -> Result<Option<Arc<Header>>, CantRead<'a>> {
        let blob = tree.files().get(path).map(|entry| entry.id);
        let kept = blob.and_then(|blob| self.header(blob));
        if let Some(header) = kept.filter(|header| header.node.fits(path)) {
            return Ok(Some(header));
        }
        let record = tree.record(path).map_err(|_| CantRead(path))?;
        Ok(match (record, blob) {
            (Some(Record::Node(node)), Some(blob)) => Some(self.keep(blob, node)),
            _ => None,
        })
    }

    /// Drops every blob that is in neither the last accepted tree nor this one.
    fn settle(&self, candidate: &dyn TreeView, base: Option<&dyn TreeView>, passed: bool) {
        let blobs = |tree: &dyn TreeView| tree.files().values().map(|f| f.id).collect();
        let now: HashSet<Hash> = blobs(candidate);
        let mut kept = self.kept();
        let Kept { headers, accepted } = &mut *kept;
        if let Some(base) = base {
            *accepted = blobs(base);
        }
        headers.retain(|blob, _| now.contains(blob) || accepted.contains(blob));
        if base.is_none() && passed {
            *accepted = now;
        }
    }

    fn run(
        &self,
        candidate: &dyn TreeView,
        base: Option<&dyn TreeView>,
        values: &RedactionValues,
        refs: Option<&RefResults>,
        action: Option<Action>,
        whole: bool,
    ) -> Vec<Problem> {
        let before = base.map(|tree| Base {
            tree,
            names: Names::of(tree),
        });
        let run = Run {
            by: action,
            ..Run::new(self, candidate, before.as_ref(), values, refs, whole)
        };
        let problems = run
            .finish()
            .unwrap_or_else(|CantRead(path)| vec![Problem::new("unreadable", path.as_str())]);
        self.settle(candidate, base, problems.is_empty());
        log(&problems);
        problems
    }
}

impl CheckHook for MemoryChecker {
    fn check(
        &self,
        candidate: &dyn TreeView,
        base: Option<&dyn TreeView>,
        values: &RedactionValues,
        refs: Option<&RefResults>,
        action: Option<Action>,
    ) -> Vec<Problem> {
        self.run(candidate, base, values, refs, action, false)
    }
}

/// One line for a check that found something, with no text of a node's (D).
fn log(problems: &[Problem]) {
    if problems.is_empty() {
        return;
    }
    let mut codes = BTreeMap::new();
    for problem in problems {
        *codes.entry(problem.code).or_insert(0) += match problem.detail {
            Detail::More(count) => count,
            _ => 1,
        };
    }
    let ids: BTreeSet<_> = problems.iter().filter_map(|p| p.id.as_ref()).collect();
    let ids: Vec<_> = ids.into_iter().map(NodeId::as_str).collect();
    tracing::warn!(
        ?codes,
        ids = ids.join(" "),
        "the memory check found problems"
    );
}

/// A file whose read failed, which ends the check (CK9).
pub(super) struct CantRead<'a>(pub(super) &'a MemoryPath);

/// The tree a change was made from.
pub(super) struct Base<'a> {
    pub(super) tree: &'a dyn TreeView,
    pub(super) names: Names<'a>,
}

/// One check.
pub(super) struct Run<'a> {
    checker: &'a MemoryChecker,
    pub(super) tree: &'a dyn TreeView,
    pub(super) names: Names<'a>,
    base: Option<&'a Base<'a>>,
    /// Every rule covers every file, not only those a change can affect.
    whole: bool,
    /// Which write is checked: more rules cover a dream's own (V2.5 D3 CK5, CK7, CK8), and an undo may put a deleted memory back on the bench (V2.5 D10a UD4).
    by: Option<Action>,
    secrets: Secrets<'a>,
    refs: Option<&'a RefResults>,
    titles: bool,
    /// The nodes read, by path; a file that doesn't parse isn't here.
    pub(super) headers: HashMap<&'a MemoryPath, Arc<Header>>,
    pub(super) tombstones: HashMap<&'a MemoryPath, Tombstone>,
    /// The scopes where a file didn't parse (CK4).
    pub(super) broken: HashSet<Scope>,
    pub(super) found: Found<'a>,
}

impl<'a> Run<'a> {
    fn new(
        checker: &'a MemoryChecker,
        tree: &'a dyn TreeView,
        base: Option<&'a Base<'a>>,
        values: &'a RedactionValues,
        refs: Option<&'a RefResults>,
        whole: bool,
    ) -> Self {
        Self {
            checker,
            tree,
            names: Names::of(tree),
            base,
            whole: whole || base.is_none(),
            by: None,
            secrets: Secrets::new(values),
            refs,
            titles: values.iter().next().is_some(),
            headers: HashMap::new(),
            tombstones: HashMap::new(),
            broken: HashSet::new(),
            found: Found::default(),
        }
    }

    pub(super) fn is_by(&self, action: Action) -> bool {
        self.by == Some(action)
    }

    /// Whether the base doesn't have this file just as it is.
    pub(super) fn is_changed(&self, path: &MemoryPath) -> bool {
        self.base.is_none_or(|base| {
            let now = self.tree.files().get(path);
            now.map(|f| f.id) != base.tree.files().get(path).map(|f| f.id)
        })
    }

    /// The scopes with a file added, changed or removed; all of them for a check of the whole tree.
    fn changed_scopes(&self) -> BTreeSet<Scope> {
        let old = self.base.map(|base| base.tree.files().keys());
        self.tree
            .files()
            .keys()
            .chain(old.into_iter().flatten())
            .filter(|path| self.whole || self.is_changed(path))
            .map(|path| path.scope().clone())
            .collect()
    }

    fn finish(mut self) -> Result<Vec<Problem>, CantRead<'a>> {
        let changed = self.changed_scopes();
        let user_changed = changed.contains(&Scope::User);
        let scopes = self.names.scopes.keys();
        let projects: Vec<Scope> = scopes
            .filter(|scope| ***scope != Scope::User)
            .filter(|scope| user_changed || changed.contains(scope))
            .map(|scope| (*scope).clone())
            .collect();

        self.check_ids();
        for scope in projects.iter().chain([&Scope::User]) {
            self.load(scope)?;
        }
        for scope in projects.iter().chain(changed.get(&Scope::User)) {
            self.check_targets(scope);
        }
        for scope in &changed {
            self.check_reach(scope);
            self.check_titles(scope);
            self.check_scope_count(scope);
        }
        if let Some(base) = self.base {
            for scope in &changed {
                self.check_kept(scope, base)?;
                if self.is_by(Action::Dream) {
                    self.check_dream(scope, base)?;
                }
            }
        }
        self.check_sizes(&projects, user_changed);

        let Self {
            found,
            headers,
            tombstones,
            secrets,
            titles,
            ..
        } = self;
        Ok(found.finish(|path| {
            let node = headers.get(path).map(|header| &header.node.title);
            let title = node.or_else(|| tombstones.get(path).map(|t| &t.title))?;
            let shown = titles
                && secrets.names_in(title).is_empty()
                && check_text(title, TextKind::Line).is_ok();
            shown.then(|| title.clone())
        }))
    }

    /// Reads a scope's nodes, and checks each file that can newly break a rule on its own.
    fn load(&mut self, scope: &Scope) -> Result<(), CantRead<'a>> {
        let files = self.names.folder(scope).files.clone();
        for path in files {
            let parsed = if self.whole || self.is_changed(path) {
                self.check_file(path)?
            } else if path.kind() == PathKind::Tombstone {
                true
            } else {
                let header = self.checker.read(self.tree, path)?;
                header.map(|h| self.headers.insert(path, h)).is_some()
            };
            if !parsed {
                self.broken.insert(scope.clone());
            }
        }
        Ok(())
    }

    /// The rules a file decides alone; says whether it parsed.
    fn check_file(&mut self, path: &'a MemoryPath) -> Result<bool, CantRead<'a>> {
        let Some(record) = self.tree.record(path).map_err(|_| CantRead(path))? else {
            return Ok(false);
        };
        let old = match &record {
            Record::Node(node) if !node.code_refs.is_empty() => self.old_refs(path)?,
            _ => None,
        };
        let secret_refs = match (&record, &old) {
            (Record::Node(node), Some(old)) => {
                let refs = node.code_refs.iter().enumerate();
                refs.filter(|(_, r)| !old.contains(r) && is_secret_path(&r.path))
                    .map(|(n, _)| n)
                    .collect()
            }
            _ => Vec::new(),
        };
        content::check(&mut self.found, path, &record, &secret_refs);
        if let (Record::Node(node), Some(old)) = (&record, &old) {
            self.check_new_refs(path, node, old);
        }
        if self.is_changed(path) {
            let known = |id: &str| {
                let id = ProjectId::parse(id).ok().map(Scope::Project);
                id.is_some_and(|scope| self.names.scopes.contains_key(&scope))
            };
            let secrets = content::secrets_of(path, &record, &self.secrets, known);
            // The file's old text is read only once something is found.
            if !secrets.is_empty() && !self.is_relinked(path, &record)? {
                for secret in secrets {
                    self.found.add(secret);
                }
            }
        }
        match record {
            Record::Node(node) => {
                if let Some(entry) = self.tree.files().get(path) {
                    let header = self.checker.keep(entry.id, node);
                    self.headers.insert(path, header);
                }
            }
            Record::Tombstone(tombstone) => {
                self.tombstones.insert(path, tombstone);
            }
        }
        Ok(true)
    }

    /// Whether only the links of a file are new, so that it takes up no text it didn't have (SE2).
    fn is_relinked(&self, path: &'a MemoryPath, record: &Record) -> Result<bool, CantRead<'a>> {
        let base = self.base.map(|base| base.tree);
        let base = base.filter(|tree| tree.files().contains_key(path));
        let (Some(base), Record::Node(node)) = (base, record) else {
            return Ok(false);
        };
        let before = base.record(path).map_err(|_| CantRead(path))?;
        let Some(Record::Node(before)) = before else {
            return Ok(false);
        };
        let relinked = NodeFile {
            links: node.links.clone(),
            updated: node.updated.clone(),
            ..before
        };
        Ok(relinked == *node)
    }

    /// The refs the base has under this id; `None` when no ref of this file can be new (CR5).
    fn old_refs(&self, path: &'a MemoryPath) -> Result<Option<HashSet<CodeRef>>, CantRead<'a>> {
        let Some(base) = self.base.filter(|_| path.kind() == PathKind::Node) else {
            return Ok(None);
        };
        let mut old = HashSet::new();
        for before in base.names.known_refs(path.id(), self.is_by(Action::Dream)) {
            if let Some(header) = self.checker.read(base.tree, before)? {
                old.extend(header.node.code_refs.iter().cloned());
            }
        }
        Ok(Some(old))
    }

    /// CR5: each new ref must be there, by what the caller gathered before the check.
    fn check_new_refs(&mut self, path: &'a MemoryPath, node: &NodeFile, old: &HashSet<CodeRef>) {
        let Scope::Project(project) = path.scope() else {
            return;
        };
        for (n, code_ref) in to_find(node, old, &self.secrets) {
            let result = self.refs.and_then(|refs| refs.get(project, code_ref));
            if result != Some(RefResult::Present) {
                let missing = Finding::new(Rule::RefFound, "codeRefNotFound", path);
                self.found.add(missing.index(n).detail(Detail::Ref(result)));
            }
        }
    }

    fn layer(&self, scope: &Scope) -> Layer {
        let mut layer = Layer::default();
        for path in self.names.folder(scope).nodes() {
            if let Some(header) = self.headers.get(path) {
                layer.add(Arc::clone(header));
            }
        }
        layer
    }

    /// SZ5 and SZ6: every node and root of these projects, and each user node in the views that can have changed.
    fn check_sizes(&mut self, projects: &[Scope], user_changed: bool) {
        let user = Arc::new(self.layer(&Scope::User));
        let alone = MemoryView::of(Arc::clone(&user), None);
        let user_folder = self.names.folder(&Scope::User);
        let user_whole = !self.broken.contains(&Scope::User);
        let mut worst: BTreeMap<&'a MemoryPath, (OpenLen, Conflicts, Option<&ProjectId>)> =
            BTreeMap::new();
        if user_changed && user_whole {
            for path in user_folder.nodes() {
                if let Some(header) = self.headers.get(path) {
                    worst.insert(path, (alone.open_len(header), Conflicts::default(), None));
                }
            }
            self.check_root(&Scope::User, &alone, limits::USER_ROOT_BYTES);
        }
        for scope in projects {
            let Scope::Project(project) = scope else {
                continue;
            };
            if self.broken.contains(scope) {
                continue;
            }
            let layer = self.layer(scope);
            for id in layer.named().filter(|_| user_whole) {
                let path = self.names.folder(&Scope::User).find(PathKind::Node, id);
                if let Some(path) = path
                    && let Some(header) = self.headers.get(path)
                {
                    let most = worst
                        .entry(path)
                        .or_insert_with(|| (alone.open_len(header), Conflicts::default(), None));
                    let more = layer.namers(&header.node);
                    if more.len() > most.1.len() {
                        (most.1, most.2) = (more, Some(project));
                    }
                }
            }
            let view = MemoryView::of(Arc::clone(&user), Some(layer));
            for path in self.names.folder(scope).nodes() {
                if let Some(header) = self.headers.get(path) {
                    let actual = view
                        .open_len(header)
                        .with_more_conflicts(Conflicts::default());
                    self.found.add_open_output(path, Some(project), actual);
                }
            }
            self.check_root(scope, &view, limits::PROJECT_ROOT_BYTES);
        }
        for (path, (alone, more, project)) in worst {
            let actual = alone.with_more_conflicts(more);
            self.found.add_open_output(path, project, actual);
        }
    }

    fn check_root(&mut self, scope: &Scope, view: &MemoryView, limit: usize) {
        let Some(path) = self.names.folder(scope).root() else {
            return;
        };
        let Some(header) = self.headers.get(path) else {
            return;
        };
        let actual = view.entries_len(header.node.targets(Rel::Open));
        if actual > limit {
            let too_large = Finding::new(Rule::RootSize, "rootTooLarge", path);
            self.found
                .add(too_large.detail(Detail::Size { limit, actual }));
        }
    }
}

impl<'a> Found<'a> {
    fn add_open_output(
        &mut self,
        path: &'a MemoryPath,
        project: Option<&ProjectId>,
        actual: usize,
    ) {
        if actual > OPEN_OUTPUT_BYTES {
            let too_large = Finding::new(Rule::OpenOutput, "openOutputTooLarge", path);
            self.add(too_large.detail(Detail::OpenOutput {
                project: project.cloned(),
                limit: OPEN_OUTPUT_BYTES,
                actual,
            }));
        }
    }
}
