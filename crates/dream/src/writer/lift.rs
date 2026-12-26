//! A memory off the bench by the user's own act (V2.5 D10a SM6).

use std::time::SystemTime;

use svapna_memory::{Change, MemoryError, NodeFile, NodeId, Rel, Scope, Timestamp, TreeView};

use super::draft::Draft;
use super::place::{Placer, open};
use crate::debate::LOGIC;

/// Takes a memory off the bench and puts `node`, its new text, live under its kind's index; `spare` is the id of an index that has to be made.
/// # Errors
/// Any [`MemoryError`] of the tree, or of a file that would be over its cap.
pub fn lift(
    tree: &dyn TreeView,
    scope: &Scope,
    node: NodeFile,
    spare: NodeId,
    at: SystemTime,
) -> Result<Vec<Change>, MemoryError> {
    let base = Draft::read(tree)?;
    let mut draft = base.clone();
    let at = Timestamp::at(at);
    let (id, kind) = (node.id.clone(), node.kind);
    draft.take_bench(scope, &id);
    draft.put_live(scope, node);
    let mut placer = Placer {
        ids: vec![spare],
        dream_logic: LOGIC,
        at: &at,
    };
    let mut tried = draft.clone();
    if placer.under_index(&mut tried, scope, &id, kind).is_ok() {
        draft = tried;
    } else {
        // Memory's own check then says what is full.
        placer.make_root(&mut draft, scope);
        draft.relink(scope, &NodeId::root(), |links| {
            if !links
                .iter()
                .any(|link| link.rel == Rel::Open && link.to == id)
            {
                links.push(open(&id));
            }
        });
    }
    draft.finish(&base, &at)
}
