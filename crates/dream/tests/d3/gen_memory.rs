//! The generator (GEN): random memory in three scopes, random nights, and what a user does in between.

use svapna_dream::{Bench, BenchState, Decision, Op};
use svapna_memory::{Action, DeleteReason, Kind, NodeFile, Tombstone};

use crate::build::*;
use crate::lab::*;
use crate::mem::heading;
use crate::nodes::Rng;

const SCOPES: [&str; 3] = ["user", "PA", "PB"];

fn kinds(scope: &str) -> &'static [Kind] {
    if scope == "user" {
        &[Kind::UserPreference, Kind::Behavior]
    } else {
        &[
            Kind::ProjectConvention,
            Kind::ProjectPointer,
            Kind::AiFailure,
            Kind::UserPreference,
        ]
    }
}

fn a_node(rng: &mut Rng, scope: &str, title: &str) -> NodeFile {
    let kind = *rng.pick(kinds(scope));
    let mut node = of_kind(title, kind);
    if rng.below(4) == 0 {
        node.summary = "s".repeat(1 + rng.below(190));
    }
    if rng.below(4) == 0 {
        node.body = format!("{}\n", "<".repeat(1 + rng.below(700)));
    }
    if rng.below(5) == 0 && matches!(kind, Kind::UserPreference | Kind::Behavior) {
        node.stated = true;
    }
    node.pinned = rng.below(8) == 0;
    node.protected = rng.below(8) == 0;
    if rng.below(5) == 0 && kind != Kind::Behavior && kind != Kind::AiFailure {
        node = NodeFile {
            kind,
            pinned: node.pinned,
            code_refs: node.code_refs,
            ..by_user(title)
        };
    }
    node
}

/// Adds a memory below one that is there and has room for its link.
fn hang(rng: &mut Rng, mem: &mut Mem, scope: &str, id: &str, node: NodeFile) -> bool {
    let index = node.kind == Kind::Index;
    let above: Vec<String> = live(mem, scope)
        .into_iter()
        .chain(["root".to_owned()])
        .collect();
    let parent = if rng.below(3) == 0 {
        "root"
    } else {
        rng.pick(&above)
    };
    let next = mem.with(|mem| {
        let at = format!("{scope}/{id}");
        mem.files.add(&inside(&at, "nodes"), node);
        let parent = if parent == "root" {
            format!("{scope}/root")
        } else {
            format!("{scope}/nodes/{parent}")
        };
        mem.files.join(&parent, opens([id]));
        if !index && rng.below(6) > 0 {
            mem.score(id, u32::try_from(rng.below(100)).expect("small") * 1_000);
        }
        if rng.below(10) == 0 {
            mem.placed(id);
        }
    });
    let fits = is_valid(&next);
    if fits {
        *mem = next;
    }
    fits
}

fn is_valid(mem: &Mem) -> bool {
    crate::judge::found(&mem.files).is_empty()
}

fn ids(mem: &Mem, scope: &str, folder: &str) -> Vec<String> {
    let start = full(&format!("{scope}/{folder}/zzzzzzzz"));
    let same = mem
        .files
        .0
        .keys()
        .filter(|path| path.kind() == start.kind() && path.scope() == start.scope());
    same.map(|path| path.id().to_string()).collect()
}

fn live(mem: &Mem, scope: &str) -> Vec<String> {
    ids(mem, scope, "nodes")
}

/// Up to about 60 memories, some of them on the bench or gone, with indexes and roots near their limits.
pub fn some_memory(rng: &mut Rng) -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    let mut next = 0;
    let mut new_id = |letter: char| {
        next += 1;
        nth(letter, next)
    };
    for scope in SCOPES {
        mem.files.root(scope, []);
        for kind in kinds(scope) {
            if rng.flag() {
                let id = new_id('j');
                hang(rng, &mut mem, scope, &id, heading(*kind, false, vec![]));
                full_index(rng, &mut mem, scope, &id, *kind, &mut new_id);
            }
        }
        if rng.below(4) == 0 {
            full_root(rng, &mut mem, scope, &mut new_id);
        }
        for _ in 0..rng.below(12) {
            let id = new_id('a');
            let node = a_node(rng, scope, &id);
            hang(rng, &mut mem, scope, &id, node);
        }
        for _ in 0..rng.below(4) {
            let id = new_id('b');
            let node = a_node(rng, scope, &id);
            let author = node.author.clone();
            mem.benched(
                &format!("{scope}/{id}"),
                NodeFile {
                    pinned: false,
                    ..node
                },
            );
            // Never a dream's: no approved text and no state.
            if author == svapna_memory::Author::User {
                mem.known(&id).approved = None;
                mem.known(&id).bench = None;
                continue;
            }
            match rng.below(6) {
                0 => mem.bench_state(&id, BenchState::Stale),
                1 => mem.known(&id).bench = None,
                2 => {
                    mem.known(&id).bench = None;
                    mem.known(&id).approved = None;
                }
                _ => {}
            }
        }
        for _ in 0..rng.below(3) {
            let id = new_id('t');
            mem.files.old_tomb(&format!("{scope}/tombstones/{id}"));
        }
        for _ in 0..rng.below(6) {
            more_links(rng, &mut mem, scope);
        }
    }
    let wrong = crate::judge::found(&mem.files);
    assert!(wrong.is_empty(), "the generator's own tree: {wrong:?}");
    mem
}

/// Fills the root to 18 links or more, or to its last bytes.
fn full_root(rng: &mut Rng, mem: &mut Mem, scope: &str, new_id: &mut impl FnMut(char) -> String) {
    let most = 18 + rng.below(3);
    for _ in 0..30 {
        if mem.opens(&format!("{scope}/root")).len() >= most {
            return;
        }
        let id = new_id('r');
        let mut node = a_node(rng, scope, "r");
        node.title.clone_from(&id);
        let next = mem.with(|mem| {
            let at = format!("{scope}/{id}");
            mem.live(
                &at,
                node,
                u32::try_from(rng.below(60)).expect("small") * 1_000,
            );
            mem.files
                .join(&format!("{scope}/root"), opens([id.as_str()]));
        });
        if is_valid(&next) {
            *mem = next;
        }
    }
}

/// Sometimes fills an index to 17 links or more, with its next one.
fn full_index(
    rng: &mut Rng,
    mem: &mut Mem,
    scope: &str,
    index: &str,
    kind: Kind,
    new_id: &mut impl FnMut(char) -> String,
) {
    let at = format!("{scope}/nodes/{index}");
    if rng.below(5) > 0 || !mem.files.0.contains_key(&full(&at)) {
        return;
    }
    let count = 17 + rng.below(3);
    let mut below: Vec<String> = (0..count).map(|_| new_id('c')).collect();
    for id in &below {
        mem.live(&format!("{scope}/{id}"), of_kind(id, kind), 90_000);
    }
    if count == 19 && rng.flag() {
        let id = new_id('j');
        let more: Vec<String> = (0..18 + rng.below(3)).map(|_| new_id('d')).collect();
        for id in &more {
            mem.live(&format!("{scope}/{id}"), of_kind(id, kind), 90_000);
        }
        let links = opens(more.iter().map(String::as_str));
        let node = heading(kind, true, links);
        mem.files.add(&format!("{scope}/nodes/{id}"), node);
        below.push(id);
    }
    mem.files.join(&at, opens(below.iter().map(String::as_str)));
}

/// One more link, `open` or not: cycles, several parents, conflicts.
fn more_links(rng: &mut Rng, mem: &mut Mem, scope: &str) {
    let mut from = live(mem, scope);
    from.extend(ids(mem, scope, "bench"));
    let mut to = live(mem, scope);
    if scope != "user" {
        to.extend(live(mem, "user"));
    }
    if from.is_empty() || to.is_empty() {
        return;
    }
    let (from, to) = (rng.pick(&from).clone(), rng.pick(&to).clone());
    let is_live = live(mem, scope).contains(&from);
    let links = if is_live && rng.flag() {
        opens([to.as_str()])
    } else {
        conflicts([to.as_str()])
    };
    let folder = if is_live { "nodes" } else { "bench" };
    let at = format!("{scope}/{folder}/{from}");
    let next = mem.with(|mem| mem.files.join(&at, links));
    if is_valid(&next) {
        *mem = next;
    }
}

/// Any id of memory, most often of this scope.
fn any_id(rng: &mut Rng, mem: &Mem, scope: &str, folder: &str) -> String {
    let scope = if rng.below(12) == 0 {
        *rng.pick(&SCOPES)
    } else {
        scope
    };
    let folder = if rng.below(12) == 0 {
        *rng.pick(&["nodes", "bench", "tombstones"])
    } else {
        folder
    };
    let all = ids(mem, scope, folder);
    match rng.below(60) {
        0 => "root".to_owned(),
        1 => "zzzzzzzz".to_owned(),
        _ if all.is_empty() => "zzzzzzzz".to_owned(),
        _ => rng.pick(&all).clone(),
    }
}

fn is_index(mem: &Mem, scope: &str, id: &str) -> bool {
    ["nodes", "bench"].iter().any(|folder| {
        let at = format!("{scope}/{folder}/{id}");
        let there = id != "root" && mem.files.0.contains_key(&full(&at));
        there && mem.files.node(&format!("{scope}/{folder}/{id}")).kind == Kind::Index
    })
}

fn some_op(rng: &mut Rng, mem: &Mem, number: u32) -> Op {
    let scope = *rng.pick(&SCOPES);
    let folder = if rng.below(3) == 0 { "bench" } else { "nodes" };
    let id = any_id(rng, mem, scope, folder);
    let benched = any_id(rng, mem, scope, "bench");
    let (at, benched) = (format!("{scope}/{id}"), format!("{scope}/{benched}"));
    match rng.below(9) {
        0 => {
            let reasons = [
                DeleteReason::Faded,
                DeleteReason::Stale,
                DeleteReason::Dropped,
                DeleteReason::Undone,
            ];
            delete(&at, reasons[rng.below(4)])
        }
        1 => hide(&at),
        2 => demote(&at),
        // Evidence for an index has its own case (T-D3-25).
        3 | 4 if is_index(mem, scope, &id) => demote(&at),
        3 | 4 => learn(
            &at,
            (0..=rng.below(3)).map(|k| typed(10 * number + u32::try_from(k).expect("small"))),
        ),
        5 => unbench(&benched),
        6 => {
            let id = nth('y', number as usize);
            let node = a_node(rng, scope, &id);
            let title = if rng.below(10) == 0 { "a0000001" } else { &id };
            let node = NodeFile {
                pinned: false,
                protected: false,
                title: title.to_owned(),
                ..node
            };
            let by_dream = matches!(node.author, svapna_memory::Author::Dream { .. });
            if by_dream {
                bench(&format!("{scope}/{id}"), node)
            } else {
                hide(&at)
            }
        }
        _ => {
            let to: Vec<String> = (0..rng.below(3))
                .map(|_| any_id(rng, mem, scope, "nodes"))
                .collect();
            let own = benched.rsplit('/').next().expect("an id");
            let to: Vec<&str> = to
                .iter()
                .map(String::as_str)
                .filter(|to| *to != "root" && *to != own)
                .collect();
            promote_against(&benched, &to)
        }
    }
}

/// Up to 80 operations with what waits from earlier nights, D7's lines, and what the user did meanwhile.
pub fn some_night(rng: &mut Rng, mem: &Mem) -> Night {
    let mut list: Vec<Decision> = mem.kept();
    let old: Vec<_> = list.iter().map(|decision| decision.op.key()).collect();
    let first = u32::try_from(rng.below(90_000)).expect("small") * 100;
    let most = if rng.below(4) == 0 { 80 } else { 15 };
    let mut seen = old;
    for k in 0..rng.below(most) {
        let op = some_op(rng, mem, first + u32::try_from(k).expect("small"));
        let key = op.key();
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        let mut decision = mem.decide(op);
        if rng.below(6) == 0 {
            let scope = SCOPES[rng.below(3)];
            let id = any_id(rng, mem, scope, "nodes");
            mem.matched(&mut decision, &[id.as_str()]);
        }
        list.push(decision);
    }
    let mut night = mem.night_of(list);
    for scope in SCOPES {
        for id in live(mem, scope) {
            match rng.below(10) {
                0 => night.events.push(score(&id, -125)),
                1 => night.events.push(strike(&id)),
                _ => {}
            }
        }
    }
    for _ in 0..rng.below(3) {
        the_user(rng, &mut night.mem);
    }
    if rng.below(5) == 0 {
        // The checker can only refuse what a first build wrote.
        let first = night.just_build();
        let keys: Vec<_> = first.built.touched.keys().cloned().collect();
        if !keys.is_empty() {
            let key = rng.pick(&keys).clone();
            night.refused.insert(key, "secret".to_owned());
        }
    }
    night.without_memory = rng.below(20) == 0;
    night
}

/// One thing a user does while the night is on, if memory takes it.
pub fn the_user(rng: &mut Rng, mem: &mut Mem) -> Option<Action> {
    let scope = *rng.pick(&SCOPES);
    let all = live(mem, scope);
    if all.is_empty() {
        return None;
    }
    let id = rng.pick(&all).clone();
    let at = format!("{scope}/nodes/{id}");
    let act = rng.below(4);
    let next = mem.with(|mem| match act {
        0 => mem.files.edit(&at, |node| node.pinned = !node.pinned),
        1 => mem.files.edit(&at, |node| {
            node.title.push_str(" mine");
            node.protected = true;
        }),
        2 => {
            let node = mem.files.node(&at);
            mem.files.gone(&at);
            let stone = Tombstone::for_node(&node, deleted());
            mem.files.tomb(&format!("{scope}/tombstones/{id}"), stone);
            mem.files.unlink(&id);
        }
        _ => {
            mem.files
                .join(&format!("{scope}/root"), opens([id.as_str()]));
            mem.placed(&id);
        }
    });
    if next.files == mem.files || !is_valid(&next) {
        return None;
    }
    *mem = next;
    let acts = [Action::Pin, Action::Edit, Action::Delete, Action::Relink];
    Some(acts[act])
}

/// The bench state the ledger has for this memory.
pub fn state_of<'a>(mem: &'a Mem, id: &str) -> Option<&'a Bench> {
    let known = mem.state.ledger.nodes.get(&crate::nodes::id(id))?;
    known.bench.as_ref()
}
