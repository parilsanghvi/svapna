//! Where a memory goes: the root, its kind's index, or nowhere tonight (V2.5 D3 PL, OPS3).

use svapna_memory::{IndexText, Kind, Lengths, Link, NodeFile, NodeId, Rel, Scope, Timestamp};

use super::draft::{Draft, holds};
use super::told::WaitsFor;

/// What placing needs besides the files.
pub(super) struct Placer<'a> {
    /// The ids made beforehand for new indexes; the ones used are taken out.
    pub(super) ids: Vec<NodeId>,
    pub(super) dream_logic: &'a str,
    pub(super) at: &'a Timestamp,
}

pub(super) fn open(to: &NodeId) -> Link {
    Link {
        to: to.clone(),
        rel: Rel::Open,
    }
}

fn is_open(link: &Link, to: &NodeId) -> bool {
    link.rel == Rel::Open && link.to == *to
}

impl Placer<'_> {
    /// Puts an `open` link to `id` at the end of the scope's root, if it has room (PL6).
    pub(super) fn hang_in_root(&self, draft: &mut Draft, scope: &Scope, id: &NodeId) -> bool {
        self.make_root(draft, scope);
        try_links(draft, scope, &NodeId::root(), |links| links.push(open(id)))
    }

    pub(super) fn make_root(&self, draft: &mut Draft, scope: &Scope) {
        if draft.live(scope, &NodeId::root()).is_none() {
            draft.put_live(scope, NodeFile::root(scope.kind(), self.at.clone()));
        }
    }

    /// Puts `id` under its kind's index, which is made when there is none (PL3 to PL5).
    pub(super) fn under_index(
        &mut self,
        draft: &mut Draft,
        scope: &Scope,
        id: &NodeId,
        kind: Kind,
    ) -> Result<(), WaitsFor> {
        let is_index = |of: &NodeId| draft.live(scope, of).and_then(holds) == Some(kind);
        let reached = draft.reached(scope, None);
        let indexes: Vec<_> = reached.into_iter().filter(is_index).collect();
        if indexes
            .iter()
            .any(|index| draft.opens(scope, index).contains(id))
        {
            return Ok(());
        }
        let more = match &indexes[..] {
            [_] => Some(self.new_index(draft, scope, kind, true)?),
            _ => None,
        };
        let reserve = more.as_ref().map(|more| Lengths::of(more).entry);
        for index in &indexes {
            if add_to_index(draft, scope, index, id, kind, reserve) {
                return Ok(());
            }
        }
        match (&indexes[..], more) {
            ([], _) => {
                let first = self.new_index(draft, scope, kind, false)?;
                self.take_id(draft, scope)?;
                let index = first.id.clone();
                draft.put_live(scope, with_link(first, id));
                if self.hang_in_root(draft, scope, &index) {
                    Ok(())
                } else {
                    Err(WaitsFor::RootFull)
                }
            }
            ([only], Some(more)) => {
                self.take_id(draft, scope)?;
                let second = more.id.clone();
                draft.put_live(scope, with_link(more, id));
                if try_links(draft, scope, only, |links| links.push(open(&second))) {
                    Ok(())
                } else {
                    Err(WaitsFor::IndexFull(kind))
                }
            }
            _ => Err(WaitsFor::IndexFull(kind)),
        }
    }

    /// The next index of this kind, not written yet; its id stays free until it is taken (PL2, PL5).
    fn new_index(
        &self,
        draft: &Draft,
        scope: &Scope,
        kind: Kind,
        more: bool,
    ) -> Result<NodeFile, WaitsFor> {
        let id = self.ids.first().ok_or(WaitsFor::NoIds)?;
        let text = IndexText::of(kind, more).ok_or(WaitsFor::NoPlace)?;
        let mut title = text.title.clone();
        let mut number = 2;
        while draft.titled(scope, &title).next().is_some() {
            title = format!("{} {number}", text.title);
            number += 1;
        }
        let logic = self.dream_logic.to_owned();
        Ok(text.node(id.clone(), scope.kind(), title, logic, self.at.clone()))
    }

    fn take_id(&mut self, draft: &Draft, scope: &Scope) -> Result<(), WaitsFor> {
        let (count, most) = draft.count(scope);
        if count >= most {
            return Err(WaitsFor::ScopeFull);
        }
        self.ids.remove(0);
        Ok(())
    }

    /// Puts `new` in the root in the place of the dream's own entry with the lowest score under `score`, which goes under its index (PL7); gives that entry.
    pub(super) fn swap(
        &mut self,
        draft: &mut Draft,
        scope: &Scope,
        new: &NodeId,
        entry: Option<NodeId>,
    ) -> Option<NodeId> {
        let entry = entry?;
        let kind = draft.live(scope, &entry)?.kind;
        let mut tried = draft.clone();
        let ids = self.ids.clone();
        let done = try_links(&mut tried, scope, &NodeId::root(), |links| {
            for link in links.iter_mut().filter(|link| is_open(link, &entry)) {
                *link = open(new);
            }
        }) && self.under_index(&mut tried, scope, &entry, kind).is_ok();
        if done {
            *draft = tried;
            Some(entry)
        } else {
            self.ids = ids;
            None
        }
    }

    /// Gives each live memory that no way leads to a place under its kind's index, or with `anywhere` in any file with room; what finds none goes into the root, and memory's own check then says what is full.
    pub(super) fn place_lost(&mut self, draft: &mut Draft, scope: &Scope, anywhere: bool) {
        let reached = draft.reached(scope, None);
        let live = draft.all_live(scope);
        let lost = live.filter(|node| !node.id.is_root() && !reached.contains(&node.id));
        let lost: Vec<(NodeId, Kind)> = lost.map(|node| (node.id.clone(), node.kind)).collect();
        for (id, kind) in lost {
            // One before it may lead to it.
            let reached = draft.reached(scope, None);
            if reached.contains(&id) {
                continue;
            }
            let mut tried = draft.clone();
            let ids = self.ids.clone();
            let has_place = if kind == Kind::Index {
                self.hang_in_root(&mut tried, scope, &id)
            } else {
                self.under_index(&mut tried, scope, &id, kind).is_ok()
            };
            if has_place {
                *draft = tried;
                continue;
            }
            self.ids = ids;
            if anywhere && reached.iter().any(|parent| hang(draft, scope, parent, &id)) {
                continue;
            }
            self.make_root(draft, scope);
            draft.relink(scope, &NodeId::root(), |links| links.push(open(&id)));
        }
    }

    /// Takes a live memory out: every link to it goes, and the children the root no longer reaches move up (OPS3); gives the file and the children moved.
    pub(super) fn leave(
        &mut self,
        draft: &mut Draft,
        scope: &Scope,
        id: &NodeId,
    ) -> Result<(NodeFile, Vec<NodeId>), WaitsFor> {
        let reached = draft.reached(scope, Some(id));
        let node = draft.take_live(scope, id).ok_or(WaitsFor::NoPlace)?;
        let is_child =
            |to: &&NodeId| *to != id && draft.live(scope, to).is_some() && !reached.contains(to);
        let children: Vec<_> = node.targets(Rel::Open).filter(is_child).cloned().collect();
        let root = NodeId::root();
        let mut at_root = None;
        let mut placed = Vec::new();
        for (from, parent) in draft.linkers(scope, id) {
            let place = draft.live(&from, &parent).and_then(|parent| {
                let opens = parent.links.iter().position(|link| is_open(link, id));
                opens.map(|at| {
                    parent.links[..at]
                        .iter()
                        .filter(|link| link.to != *id)
                        .count()
                })
            });
            draft.relink(&from, &parent, |links| links.retain(|link| link.to != *id));
            let Some(mut place) = place else {
                continue;
            };
            let own = from == *scope;
            if parent == root {
                if own {
                    at_root = Some(place);
                }
                continue;
            }
            if own && !reached.contains(&parent) {
                continue;
            }
            for child in &children {
                if draft.opens(&from, &parent).contains(child) {
                    continue;
                }
                if try_links(draft, &from, &parent, |links| {
                    links.insert(place, open(child));
                }) {
                    place += 1;
                    if own {
                        placed.push(child.clone());
                    }
                }
            }
        }
        for child in children.iter().filter(|child| !placed.contains(child)) {
            let kind = draft
                .live(scope, child)
                .map_or(Kind::Index, |child| child.kind);
            if kind != Kind::Index {
                self.under_index(draft, scope, child, kind)?;
                continue;
            }
            let hangs = try_links(draft, scope, &root, |links| {
                let at = at_root.unwrap_or(links.len()).min(links.len());
                links.insert(at, open(child));
            });
            if !hangs {
                return Err(WaitsFor::RootFull);
            }
            at_root = at_root.map(|at| at + 1);
        }
        Ok((node, children))
    }
}

/// Puts an `open` link to `id` at the end of a live file, if it is there and has room.
pub(super) fn hang(draft: &mut Draft, scope: &Scope, parent: &NodeId, id: &NodeId) -> bool {
    try_links(draft, scope, parent, |links| links.push(open(id)))
}

/// Changes a live file's links, unless it is over a limit then.
fn try_links(
    draft: &mut Draft,
    scope: &Scope,
    id: &NodeId,
    change: impl FnOnce(&mut Vec<Link>),
) -> bool {
    let Some(before) = draft.live(scope, id).map(|node| node.links.clone()) else {
        return false;
    };
    draft.relink(scope, id, change);
    let fits = draft.fits(scope, id, None);
    if !fits {
        draft.relink(scope, id, |links| *links = before);
    }
    fits
}

/// Adds a link to an index, before its last one when that leads to the kind's next index; `reserve` is the entry line that must still fit (PL4, PL5).
fn add_to_index(
    draft: &mut Draft,
    scope: &Scope,
    index: &NodeId,
    id: &NodeId,
    kind: Kind,
    reserve: Option<usize>,
) -> bool {
    let last = draft.opens(scope, index).last().cloned();
    let next = last.filter(|last| draft.live(scope, last).and_then(holds) == Some(kind));
    let Some(before) = draft.live(scope, index).map(|node| node.links.clone()) else {
        return false;
    };
    draft.relink(scope, index, |links| {
        let at = next.and_then(|next| links.iter().position(|link| is_open(link, &next)));
        links.insert(at.unwrap_or(links.len()), open(id));
    });
    let fits = draft.fits(scope, index, reserve);
    if !fits {
        draft.relink(scope, index, |links| *links = before);
    }
    fits
}

fn with_link(node: NodeFile, id: &NodeId) -> NodeFile {
    NodeFile {
        links: vec![open(id)],
        ..node
    }
}
