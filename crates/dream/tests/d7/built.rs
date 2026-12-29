//! D7's days inside D3's `build`, on trees in memory, with no git (T-D7-04, 38, 46, 55).

use std::collections::BTreeMap;

use svapna_dream::scores::{Act, Did, Facts, Memory};
use svapna_dream::{
    BenchState, Built, Change, Decisions, Earlier, Event, Given, Label, Op, OpKey, State, build,
};
use svapna_memory::{
    Action, Author, Change as Edit, CommitId, DeleteReason, Kind, MemoryPath, NodeFile, NodeId,
    PathKind, RedactionValues, Rel, Source, Tombstone,
};

use crate::build::{Files, code_ref, conflicts, full, nth, opens, scope_of};
use crate::house::Home;
use crate::judge::{briefs, check_as};
use crate::lab::all_found;
use crate::mem::{NONE, dreamt, heading};
use crate::nodes::stamp;
use crate::world::*;

const KID: &str = "kdd00001";

/// A home whose memory is files, and whose nights go through `build`.
#[derive(Clone)]
struct Mill {
    home: Home,
    files: Files,
    /// What the checker refuses in every night.
    refused: BTreeMap<OpKey, String>,
    without_memory: bool,
}

pub fn convention(title: &str) -> NodeFile {
    dreamt(title, Kind::ProjectConvention, Source::UserTyped)
}

pub fn pointer() -> NodeFile {
    let node = dreamt("The entry point", Kind::ProjectPointer, Source::Repo);
    NodeFile {
        code_refs: vec![code_ref("src/lib.rs")],
        ..node
    }
}

pub fn at(node: &str) -> String {
    format!("PA/nodes/{node}")
}

pub fn stone(node: &str) -> String {
    format!("PA/tombstones/{node}")
}

pub fn memories(files: &Files) -> BTreeMap<NodeId, Memory> {
    let mut all = BTreeMap::new();
    for (path, bytes) in &files.0 {
        let live = path.kind() == PathKind::Node;
        if !live && path.kind() != PathKind::Bench {
            continue;
        }
        let node = NodeFile::parse(path, bytes).expect("a memory");
        let scope = path.scope().clone();
        let root = MemoryPath::root(scope.clone());
        let root = NodeFile::parse(&root, &files.0[&root]).expect("a root");
        let memory = Memory {
            scope,
            kind: node.kind,
            live,
            in_root: live && root.targets(Rel::Open).any(|to| *to == node.id),
            pinned: node.pinned,
            by_user: node.protected || node.author == Author::User,
            created: node.created.as_str().to_owned(),
        };
        all.insert(node.id.clone(), memory);
    }
    all
}

impl Mill {
    /// The home after `DAY(n)`, with these scores.
    fn after(world: World, n: i64, files: Files, scores: &[(&str, u32)]) -> Self {
        let mut home = Home::after(world, n, scores);
        home.mem = memories(&files);
        Self {
            home,
            files,
            refused: BTreeMap::new(),
            without_memory: false,
        }
    }

    fn with(mut self, change: impl FnOnce(Home) -> Home) -> Self {
        self.home = change(self.home);
        self
    }

    fn user(&mut self, change: impl FnOnce(&mut Files)) {
        self.files = self.files.with(change);
        self.home.mem = memories(&self.files);
    }

    #[track_caller]
    fn night(&mut self, n: i64) -> Built {
        let facts = self.home.ready(on(n, NIGHT), on(n, NIGHT));
        self.build(n, facts)
    }

    #[track_caller]
    fn nights(&mut self, nights: impl IntoIterator<Item = i64>) {
        for n in nights {
            self.night(n);
        }
    }

    #[track_caller]
    fn build(&mut self, n: i64, facts: Facts) -> Built {
        let at = utc(on(n, NIGHT));
        let used = |node: &NodeId| self.files.0.keys().any(|path| path.id() == node);
        let ids = [("user", 'v'), ("PA", 'x')].map(|(scope, letter)| {
            let ids = (1..).map(|k| id(&format!("n{letter}{k:06}")));
            (
                scope_of(scope),
                ids.filter(|node| !used(node)).take(10).collect(),
            )
        });
        let decisions = Decisions {
            base: CommitId::parse(&"0a".repeat(32)).expect("a commit"),
            at: stamp(&at),
            day: day(n),
            dream_logic: "1".to_owned(),
            index_ids: ids.into(),
            events: Vec::new(),
            tied: Vec::new(),
            list: Vec::new(),
            taken: BTreeMap::new(),
            facts: Some(facts),
        };
        let state = State {
            ledger: self.home.state.clone(),
            ..State::default()
        };
        let refs = all_found(&self.files);
        let given = Given {
            values: &RedactionValues::default(),
            refs: Some(&refs),
            refused: &self.refused,
            without_memory: self.without_memory,
            earlier: Earlier::None,
            before_fresh: &BTreeMap::new(),
            knows: &|key| self.home.keys.contains(key),
            around: None,
        };
        let built = build(&state, &self.files.view(), &decisions, &given).expect("a night");
        assert_eq!(built.faults, [], "NIGHT({n})");
        let before = self.files.clone();
        for edit in &built.files {
            match edit {
                Edit::Put { path, bytes } => {
                    self.files.0.insert(path.clone(), bytes.clone());
                }
                Edit::Remove { path } => drop(self.files.0.remove(path)),
            }
        }
        if before != self.files {
            let action = Some(Action::Dream);
            let found = check_as(&self.files, Some(&before), &[], Some(&refs), action);
            assert_eq!(briefs(&found), NONE, "NIGHT({n}): what the checker says");
        }
        for (key, event) in lines(&built) {
            if !self.home.keys.contains(&key) {
                self.home.write(n, &at, &key, event);
            }
        }
        self.home.mem = memories(&self.files);
        built
    }

    fn opens(&self, at: &str) -> Vec<String> {
        let node = self.files.node(at);
        node.targets(Rel::Open).map(ToString::to_string).collect()
    }

    fn is_there(&self, node: &str) -> bool {
        self.files.0.contains_key(&full(&at(node)))
    }

    fn is_in_root(&self, node: &str) -> bool {
        self.opens("PA/root").contains(&node.to_owned())
    }

    /// The deleted memory's tombstone says this and nothing else.
    fn is_faded(&self, node: &str) -> bool {
        let path = full(&stone(node));
        let stone = Tombstone::parse(&path, &self.files.0[&path]).expect("a tombstone");
        stone.reason == [DeleteReason::Faded]
    }
}

fn lines(built: &Built) -> Vec<(String, Event)> {
    let line = |change: &Change| match change {
        Change::Event { key, event } => (key.clone(), event.clone()),
        other => panic!("a night of scores has no items: {other:?}"),
    };
    built.changes.iter().map(line).collect()
}

fn keys(built: &Built) -> Vec<String> {
    lines(built).into_iter().map(|(key, _)| key).collect()
}

/// PA whose root opens IDX, which opens these conventions.
fn under_the_index(ids: &[&str]) -> Files {
    let mut files = Files::default();
    files.root("user", []);
    files.root("PA", [IDX]);
    let entries = opens(ids.iter().copied());
    files.add(&at(IDX), heading(Kind::ProjectConvention, false, entries));
    for node in ids {
        files.add(&at(node), convention(node));
    }
    files
}

/// The same, with PREF in the root too.
fn beside_the_index(ids: &[&str]) -> Files {
    under_the_index(ids).with(|files| {
        files.add(&at(PREF), convention("Another"));
        files.join("PA/root", opens([PREF]));
    })
}

/// CONV on the bench since DAY(10) with 5.0, and PREF.
fn fading(files: Files) -> Mill {
    let world = World::new(&[CONV, PREF]);
    let mill = Mill::after(world, 10, files, &[(CONV, 5_000), (PREF, 90_000)]);
    mill.with(|home| home.known_bench(CONV, BenchState::Deletion, 10))
}

#[test]
fn t38_the_deletion() {
    let files = under_the_index(&[CONV, PREF]).with(|files| {
        files.edit(&at(CONV), |node| node.links = opens([KID]));
        files.edit(&at(PREF), |node| node.links = conflicts([CONV]));
        files.add(&at(KID), convention("Only CONV opens it"));
    });
    let scores = [(CONV, 5_000), (PREF, 90_000), (KID, 90_000)];
    let mill = Mill::after(World::new(&[CONV, PREF]), 10, files, &scores);
    let mut mill = mill.with(|home| {
        let home = home.known_bench(CONV, BenchState::Deletion, 10);
        home.known_strike(CONV, 1, 1).known_strike(CONV, 2, 2)
    });
    mill.nights(11..=40);
    assert!(mill.is_there(CONV), "its 30th day ends with DAY(40)");
    let built = mill.night(41);
    assert!(!mill.is_there(CONV) && mill.is_faded(CONV));
    assert_eq!(mill.opens(&at(IDX)).len(), 2);
    assert!(mill.opens(&at(IDX)).contains(&KID.to_owned()));
    assert_eq!(mill.files.node(&at(PREF)).links, []);
    let written = keys(&built);
    assert!(
        !written.iter().any(|key| key.contains(CONV)),
        "no line says it is gone"
    );
    let mut told = built.told.iter().map(|told| format!("{told:?}"));
    assert!(told.any(|told| told.starts_with("Faded") && told.contains(CONV)));

    mill.user(|files| {
        files.gone(&stone(CONV));
        let protected = true;
        files.add(
            &at(CONV),
            NodeFile {
                protected,
                ..convention("Back")
            },
        );
        files.join(&at(IDX), opens([CONV]));
    });
    let mut facts = mill.home.ready(on(48, NIGHT), on(48, NIGHT));
    facts.acts.push(Act {
        node: id(CONV),
        commit: commit(77),
        at: utc(on(48, COMMIT)),
        day: day(48),
        did: Did::Restored { buried: true },
    });
    mill.build(48, facts);
    assert_eq!(
        (mill.home.score(CONV), mill.home.bench(CONV)),
        (Some(50_000), None)
    );
    assert_eq!(mill.home.state.nodes[&id(CONV)].strikes.len(), 0);
}

#[test]
fn t38_sixty_on_one_night() {
    let ids: Vec<String> = (0..60).map(|k| nth('d', k)).collect();
    let mut files = beside_the_index(&[]);
    for (k, part) in ids.chunks(20).enumerate() {
        let index = nth('x', k);
        let entries = opens(part.iter().map(String::as_str));
        let mut node = heading(Kind::ProjectConvention, false, entries);
        node.title = format!("Group {k}");
        files.add(&at(&index), node);
        files.join("PA/root", opens([index.as_str()]));
        for node in part {
            files.add(&at(node), convention(node));
        }
    }
    let scores: Vec<(&str, u32)> = ids.iter().map(|node| (node.as_str(), 5_000)).collect();
    let mill = Mill::after(World::new(&[CONV]), 10, files, &scores);
    let mut mill = mill.with(|home| {
        let bench = |home: Home, node: &String| home.known_bench(node, BenchState::Deletion, 10);
        ids.iter().fold(home, bench)
    });
    for (n, left) in [(41, 10), (42, 0)] {
        mill.night(n);
        let there = ids.iter().filter(|node| mill.is_there(node)).count();
        assert_eq!(there, left, "NIGHT({n})");
    }
    assert!(ids.iter().all(|node| mill.is_faded(node)));
}

#[test]
fn t04_an_empty_index_goes() {
    let run = |files: Files, placed: bool| {
        let mut mill = Mill::after(World::new(&[PREF, IDX]), 9, files, &[(PREF, 90_000)]);
        if placed {
            mill.home.known_placed(IDX, 5);
        }
        let built = mill.night(10);
        (mill, built)
    };
    let empty = || beside_the_index(&[]);
    let (mill, built) = run(empty(), false);
    assert!(!mill.is_there(IDX) && mill.is_faded(IDX), "a");
    assert!(built.told.is_empty(), "a: {:?}", built.told);
    assert!(
        !keys(&built).iter().any(|key| key.contains(IDX)),
        "a: no score and no bench"
    );

    let edit = |change: fn(&mut NodeFile)| empty().with(|files| files.edit(&at(IDX), change));
    let rows = [
        ("b", edit(|node| node.pinned = true), false),
        ("c", edit(|node| node.protected = true), false),
        ("d", empty(), true),
        ("e", edit(|node| node.author = Author::User), false),
        ("f", edit(|node| node.links = opens([PREF])), false),
    ];
    for (row, files, placed) in rows {
        let (mill, built) = run(files, placed);
        assert!(mill.is_there(IDX) && built.files.is_empty(), "{row}");
    }

    let mut mill = fading(beside_the_index(&[CONV]));
    mill.night(41);
    assert!(!mill.is_there(CONV) && mill.is_there(IDX), "g");
    mill.night(42);
    assert!(!mill.is_there(IDX), "g");
}

#[test]
fn t46_back_under_the_index_of_its_kind() {
    let mut files = under_the_index(&[PREF]);
    files.add(&at(PTR), pointer());
    files.join("PA/root", opens([PTR]));
    let world = World::new(&[PTR, PREF]).code(PTR, &[(3, Some(true)), (12, Some(false))]);
    let mut mill = Mill::after(world, 1, files, &[(PTR, 40_000), (PREF, 90_000)]);
    mill.nights(2..=4);
    assert!(mill.files.0.contains_key(&full(&format!("PA/bench/{PTR}"))));
    mill.nights(5..=12);
    assert!(mill.is_there(PTR) && !mill.is_in_root(PTR));
    let root = mill.opens("PA/root");
    let holds = |index: &&String| mill.opens(&at(index)).contains(&PTR.to_owned());
    assert_eq!(root.iter().filter(holds).count(), 1);
}

/// NIGHT(11) has a fall in the root, one under an index, a second look that finds nothing, a reward and two strikes; NIGHT(10) is over.
fn full_night() -> Mill {
    let mut files = under_the_index(&[CONV, PREF]);
    files.add(&at(RCONV), convention("In the root"));
    files.add(&at(PTR), pointer());
    files.join("PA/root", opens([RCONV, PTR]));
    let world = World::new(&[CONV, PREF, RCONV, PTR])
        .code(PTR, &[(10, Some(true))])
        .task(Task::new(1, 7, Label::PassedFirst).declares(&[PREF]))
        .task(Task::new(2, 7, Label::Failed).blames(PREF))
        .task(Task::new(3, 7, Label::Corrected).blames(PREF));
    let scores = [
        (CONV, 20_000),
        (PREF, 60_000),
        (RCONV, 20_000),
        (PTR, 60_000),
    ];
    let mut mill = Mill::after(world, 9, files, &scores);
    mill.night(10);
    mill
}

/// The lines of NIGHT(11) that no operation carries.
fn whatever_happens() -> [String; 8] {
    [
        format!("bench:{CONV}:deletion:{}", day_text(10)),
        format!("score:{PREF}:reward:{}", tk(1)),
        format!("strike:{PREF}:{}", tk(2)),
        format!("strike:{PREF}:{}", tk(3)),
        format!("score:{PREF}:blame:{}", tk(2)),
        format!("score:{PREF}:blame:{}", tk(3)),
        format!("decay:{PA}:{}", day_text(10)),
        format!("look:{PA}:{}", day_text(10)),
    ]
}

/// The full night without some of its operations, and the next one with all it wants.
fn left_out(change: impl FnOnce(&mut Mill)) -> (Mill, Vec<String>, Vec<String>) {
    let mut mill = full_night();
    change(&mut mill);
    let before = mill.files.clone();
    let first = keys(&mill.night(11));
    assert!(!mill.without_memory || mill.files == before);
    (mill.refused, mill.without_memory) = (BTreeMap::new(), false);
    let second = keys(&mill.night(12));
    for key in whatever_happens() {
        assert!(first.contains(&key), "{key} of {first:#?}");
        assert!(!second.contains(&key), "{key} is there once");
    }
    assert!(
        !mill.is_in_root(RCONV) && !mill.is_there(PTR),
        "it is done in the end"
    );
    (mill, first, second)
}

fn has(keys: &[String], start: &str) -> bool {
    keys.iter().any(|key| key.starts_with(start))
}

#[test]
fn t55_an_operation_that_is_left_out() {
    let refuse =
        |op: Op| move |mill: &mut Mill| drop(mill.refused.insert(op.key(), "scripted".to_owned()));
    let fell = |n| format!("bench:{RCONV}:deletion:{}", day_text(n));
    let hid = |n| format!("bench:{PTR}:stale:{}", day_text(n));
    let (scope, node) = (pa(), id(RCONV));
    let (_, first, second) = left_out(refuse(Op::Demote { scope, id: node }));
    assert!(
        !has(&first, &format!("bench:{RCONV}")) && has(&first, &hid(10)),
        "a"
    );
    assert!(second.contains(&fell(11)), "a: a day later: {second:#?}");
    let (scope, node) = (pa(), id(PTR));
    let (_, first, second) = left_out(refuse(Op::BenchStale { scope, id: node }));
    assert!(
        !has(&first, &format!("bench:{PTR}")) && first.contains(&fell(10)),
        "b"
    );
    assert!(second.contains(&hid(11)), "b: {second:#?}");
    let (_, first, second) = left_out(|mill| mill.without_memory = true);
    for node in [RCONV, PTR] {
        assert!(!has(&first, &format!("bench:{node}")), "f");
        assert!(has(&second, &format!("bench:{node}")), "f");
    }
}

#[test]
fn t55_one_that_stays_hidden_and_one_that_is_not_deleted() {
    let mut files = under_the_index(&[PREF]);
    files.add(&at(PTR), pointer());
    files.join("PA/root", opens([PTR]));
    let world = World::new(&[PTR, PREF]).code(PTR, &[(3, Some(true)), (12, Some(false))]);
    let mut mill = Mill::after(world, 1, files, &[(PTR, 40_000), (PREF, 90_000)]);
    let (scope, node) = (pa(), id(PTR));
    let back = Op::Unbench { scope, id: node }.key();
    mill.refused.insert(back, "scripted".to_owned());
    mill.nights(2..=12);
    let is_back = format!("bench:{PTR}:none");
    assert!(
        !mill.is_there(PTR) && !mill.home.keys.iter().any(|key| key.starts_with(&is_back)),
        "c"
    );
    mill.refused.clear();
    mill.night(13);
    assert!(mill.is_there(PTR) && mill.home.bench(PTR).is_none(), "c");

    let mut mill = fading(under_the_index(&[CONV, PREF]));
    let (scope, node, reason) = (pa(), id(CONV), DeleteReason::Faded);
    let gone = Op::Delete {
        scope,
        id: node,
        reason,
    };
    mill.refused.insert(gone.key(), "scripted".to_owned());
    let written = keys(&mill.night(41));
    assert!(
        mill.is_there(CONV) && !written.iter().any(|key| key.contains(CONV)),
        "d"
    );
    mill.refused.clear();
    mill.night(42);
    assert!(!mill.is_there(CONV), "d");
}
