//! Which code refs of a change have to be found in a checkout before it is written (M2 CR5, CR6).

use std::collections::HashSet;

use svapna_policy::is_secret_path;
use svapna_store::ProjectId;

use crate::check::names::Names;
use crate::check::refs::is_sound;
use crate::check::secrets::Secrets;
use crate::check::{Record, RedactionValues, TreeView};
use crate::layout::{PathKind, Scope};
use crate::limits;
use crate::node::{CodeRef, NodeFile};
use crate::trailers::Action;
use crate::write::Change;

/// The refs `changes` adds to the memory at `base` that have to be there, each once; resolve them, then write (CR6).
#[must_use]
pub fn new_refs(
    changes: &[Change],
    base: &dyn TreeView,
    values: &RedactionValues,
    action: Option<Action>,
) -> Vec<(ProjectId, CodeRef)> {
    let by_dream = action == Some(Action::Dream);
    let names = Names::of(base);
    let secrets = Secrets::new(values);
    let mut seen = HashSet::new();
    let mut all = Vec::new();
    for change in changes {
        let Change::Put { path, bytes } = change else {
            continue;
        };
        let Scope::Project(project) = path.scope() else {
            continue;
        };
        if path.kind() != PathKind::Node {
            continue;
        }
        // A file that doesn't parse is refused by the write itself.
        let Ok(node) = NodeFile::parse(path, bytes) else {
            continue;
        };
        let mut old = HashSet::new();
        for before in names.known_refs(path.id(), by_dream) {
            if let Ok(Some(Record::Node(before))) = base.record(before) {
                old.extend(before.code_refs);
            }
        }
        for (_, code_ref) in to_find(&node, &old, &secrets) {
            let new = (project.clone(), code_ref.clone());
            if seen.insert(new.clone()) {
                all.push(new);
            }
        }
    }
    all
}

/// A project node's refs that aren't in `old` and that no other rule refuses, each with its place.
pub(super) fn to_find<'n>(
    node: &'n NodeFile,
    old: &HashSet<CodeRef>,
    secrets: &Secrets<'_>,
) -> Vec<(usize, &'n CodeRef)> {
    if node.code_refs.len() > limits::CODE_REFS {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let refs = node.code_refs.iter().enumerate();
    refs.filter(|(_, code_ref)| {
        seen.insert(*code_ref)
            && !old.contains(*code_ref)
            && is_sound(code_ref)
            && !is_secret_path(&code_ref.path)
            && !holds_secret(code_ref, secrets)
    })
    .collect()
}

fn holds_secret(code_ref: &CodeRef, secrets: &Secrets<'_>) -> bool {
    let CodeRef {
        path,
        symbol,
        branch,
        commit,
    } = code_ref;
    let texts = [Some(path), symbol.as_ref(), branch.as_ref(), Some(commit)];
    let mut texts = texts.into_iter().flatten();
    texts.any(|text| !secrets.names_in(text).is_empty())
}
