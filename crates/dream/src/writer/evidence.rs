//! Which evidence stays in a memory's file (V2.5 D3 OPS2).

use svapna_memory::{Evidence, Format, Kind, NodeFile, Source, limits};

/// The node with these items added; the same when it has them all, or keeps none of the new ones.
pub(crate) fn with_evidence(node: &NodeFile, items: &[Evidence]) -> NodeFile {
    let mut all = node.evidence.clone();
    for item in items {
        if all.iter().any(|known| known.hash == item.hash) {
            continue;
        }
        if item.source == Source::UserReply {
            all.retain(|known| known.source != Source::UserReply);
        }
        all.push(item.clone());
    }
    while all.len() > limits::EVIDENCE {
        let goes = (0..all.len()).filter(|at| !is_needed(node.kind, &all, *at));
        let Some(oldest) = goes.min_by(|a, b| all[*a].date.as_str().cmp(all[*b].date.as_str()))
        else {
            break;
        };
        all.remove(oldest);
    }
    if all == node.evidence {
        return node.clone();
    }
    NodeFile {
        format: Format::Two,
        evidence: all,
        ..node.clone()
    }
}

/// Whether the item is the last one typed, or the last one its kind needs (CK2).
fn is_needed(kind: Kind, all: &[Evidence], at: usize) -> bool {
    let last_of = |sources: &[Source]| {
        let fits = |item: &&Evidence| sources.contains(&item.source);
        sources.contains(&all[at].source) && all.iter().filter(fits).count() == 1
    };
    last_of(&[Source::UserTyped])
        || match kind {
            Kind::ProjectPointer => last_of(&[Source::Repo]),
            Kind::AiFailure => last_of(&[Source::HarnessFact, Source::UserTyped]),
            _ => false,
        }
}
