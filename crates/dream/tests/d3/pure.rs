//! The same input gives the same bytes, room freed tonight is used tonight, and one night has its limits (T-D3-16, 25, 32 to 34).

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use svapna_dream::{Built, Decisions, Given, Op, State, build};
use svapna_memory::{Kind, MemoryError, NodeFile, TreeView};

use crate::build::*;
use crate::lab::*;
use crate::mem::{NONE, heading};
use crate::nodes::{Rng, sha256};
use crate::random::{some_memory, some_night};

const CHILD: &str = "SVAPNA_D3_DIGEST";

/// A digest of everything ten random nights become.
fn digest() -> String {
    let mut all = String::new();
    let mut rng = Rng::new(3_232);
    for _ in 0..10 {
        let mem = some_memory(&mut rng);
        let out = some_night(&mut rng, &mem).just_build();
        write!(all, "{:?}", out.built).expect("a string");
    }
    sha256(all.as_bytes()).to_string()
}

#[test]
fn t32_the_same_in_another_process() {
    if std::env::var_os(CHILD).is_some() {
        println!("digest {}", digest());
        return;
    }
    let name = "pure::t32_the_same_in_another_process";
    let mut child = Command::new(std::env::current_exe().expect("this program"));
    child.args(["--exact", name, "--nocapture"]).env(CHILD, "1");
    let out = child.output().expect("the other process");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let want = format!("digest {}", digest());
    assert!(said.contains(&want), "{want}: {said}");
}

#[test]
fn t32_new_ids_in_order() {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    for (id, kind) in [
        ("c0000001", Kind::ProjectConvention),
        ("e0000001", Kind::AiFailure),
    ] {
        mem.benched(&format!("PA/{id}"), of_kind(id, kind));
    }
    let out = mem.night(["PA/c0000001", "PA/e0000001"].map(promote)).run();
    assert_eq!(out.mem.opens("PA/root"), ["nx000001", "nx000002"]);
    assert!(!out.mem.has("PA/nx000003", "nodes"));
}

/// Its signature holds no repo, clock, provider or path.
#[test]
fn t32_the_signature() {
    type Build = fn(&State, &dyn TreeView, &Decisions, &Given<'_>) -> Result<Built, MemoryError>;
    let _: Build = build;
}

/// No operation names a parent or a path, and none carries a text for a memory that is there.
#[test]
fn t25_the_seven_operations() {
    let new = bench("PA/pc000005", convention("new"));
    match new {
        Op::Bench { scope: _, node: _ }
        | Op::Promote {
            scope: _,
            id: _,
            conflicts: _,
        }
        | Op::AddEvidence {
            scope: _,
            id: _,
            items: _,
        }
        | Op::BenchStale { scope: _, id: _ }
        | Op::Unbench { scope: _, id: _ }
        | Op::Demote { scope: _, id: _ }
        | Op::Delete {
            scope: _,
            id: _,
            reason: _,
        } => {}
    }
}

#[test]
fn t32_the_writer_reaches_nothing() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/writer");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).expect("the writer") {
        let path = entry.expect("a file").path();
        // The commit of what `build` made; d3_night's `door` watches it.
        if path.ends_with("commit.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("utf-8");
        seen += 1;
        for never in [
            "std::fs",
            "std::env",
            "std::process",
            "std::net",
            "SystemTime::now",
            ".elapsed()",
            "Instant",
            "new_id",
            "getrandom",
            "MemoryRepo",
            ".write_run(",
        ] {
            assert!(!text.contains(never), "{}: {never}", path.display());
        }
    }
    assert!(seen > 5, "{seen}");
}

#[test]
fn t33_room_freed_tonight() {
    let mem = with_new(conventions(19, Some(20)));
    for op in [fade("PA/m0000003"), hide("PA/k0000003")] {
        let out = mem.night([promote(NEW), op]).run();
        assert_eq!(out.applied().len(), 2, "a");
    }

    let root = conventions(0, None).with(|mem| {
        for k in 0..19 {
            let id = nth('d', k);
            let node = if k == 4 { convention(&id) } else { n(&id) };
            mem.live(&format!("PA/{id}"), node, 90_000);
            mem.files.join("PA/root", opens([id.as_str()]));
        }
        mem.benched(NEW, preference("one"));
    });
    let out = root.night([promote(NEW), demote("PA/d0000004")]).run();
    assert_eq!(out.mem.opens("PA/root")[19], "zz000001", "b");
    assert_eq!(out.mem.opens(INDEX), ["d0000004"], "b");

    let mut full = Mem::default();
    full.files.root("user", []);
    full.files.grow("PA", 'g', 500);
    let mut full = with_new(full);
    full.score("g0000499", 1_000);
    full.files.edit("PA/nodes/g0000499", |node| {
        *node = NodeFile {
            links: node.links.clone(),
            ..convention("the last")
        };
    });
    // Its kind has no index yet, so one deletion frees too little.
    let out = full.night([fade("PA/g0000499"), promote(NEW)]).just_build();
    assert_eq!(out.waits(), ["Promote zz000001 scopeFull"], "f, no index");
    full.files.edit("PA/nodes/g0000001", |node| {
        let links = node.links.clone();
        *node = heading(Kind::ProjectConvention, false, links);
        node.links.truncate(18);
    });
    let orphans: Vec<String> = (58..60).map(|k| nth('g', k)).collect();
    let orphans: Vec<&str> = orphans.iter().map(String::as_str).collect();
    full.files.join("PA/nodes/g0000498", opens(orphans));
    let out = full.night([fade("PA/g0000499"), promote(NEW)]).just_build();
    assert_eq!(out.applied().len(), 2, "f");
}

#[test]
fn t33_evidence_for_one_benched_tonight() {
    let ops = [learn("PA/ph000001", [typed(1)]), hide("PA/ph000001")];
    let out = Mem::d().night(ops).run();
    let evidence = out.mem.files.node("PA/bench/ph000001").evidence;
    assert_eq!(evidence.last(), Some(&typed(1)), "c");
    assert_eq!(out.applied().len(), 2, "c");
}

#[test]
fn t33_the_higher_score_first() {
    let mut mem = with_new(conventions(19, Some(19)));
    mem.benched("PA/zz000002", convention("two"));
    for (second, wins) in [(60_000, "zz000002"), (50_000, "zz000001")] {
        let list = vec![
            worth(mem.decide(promote(NEW)), 50_000),
            worth(mem.decide(promote("PA/zz000002")), second),
        ];
        let out = mem.night_of(list).run();
        assert_eq!(out.mem.opens(MORE)[19], wins, "d and e");
        assert_eq!(out.waits().len(), 1, "d and e");
    }
}

/// A memory of three projects and the user, with room for many.
fn wide(count: usize, letter: char) -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", []);
    for scope in ["PA", "PB", "PC"] {
        mem.files.root(scope, []);
    }
    for k in 0..count {
        let scope = ["PA", "PB", "PC"][k % 3];
        let id = nth(letter, k);
        mem.benched(&format!("{scope}/{id}"), convention(&id));
    }
    mem
}

fn scope_at(k: usize) -> &'static str {
    ["PA", "PB", "PC"][k % 3]
}

#[test]
fn t34_fifty_memories() {
    let mut mem = wide(51, 'p');
    let index = heading(Kind::ProjectConvention, false, vec![]);
    mem.files.add("PA/nodes/jx000001", index);
    mem.files.join("PA/root", opens(["jx000001"]));
    let learned: Vec<String> = (0..30).map(|k| nth('w', k)).collect();
    for id in &learned {
        mem.files.add(&format!("PA/nodes/{id}"), convention(id));
    }
    let below = |t: &mut Files, at: &str, ids: &[String]| {
        t.join(at, opens(ids.iter().map(String::as_str)));
    };
    below(&mut mem.files, "PA/root", &learned[..15]);
    below(&mut mem.files, "PA/nodes/w0000000", &learned[15..]);
    for count in [50, 51] {
        let promotions = (0..count).map(|k| promote(&format!("{}/{}", scope_at(k), nth('p', k))));
        let more = learned
            .iter()
            .map(|id| learn(&format!("PA/{id}"), [typed(1)]));
        let ops: Vec<Op> = promotions.chain(more).collect();
        let out = mem.night(ops).run();
        assert_eq!(out.applied().len(), 80, "a and b");
        let waits: &[&str] = if count == 51 {
            &["Promote p0000050 tooMany"]
        } else {
            &[]
        };
        assert_eq!(out.waits(), waits, "a and b");
        assert_eq!(out.told(), NONE, "a and b");
    }
}

#[test]
fn t34_the_order_and_the_next_night() {
    let mut mem = wide(40, 'p');
    let faded: Vec<String> = (0..10).map(|k| nth('f', k)).collect();
    for id in &faded {
        mem.live(&format!("PA/{id}"), convention(id), 1_000);
        mem.files.join("PA/root", opens([id.as_str()]));
    }
    let hidden: Vec<String> = (0..20).map(|k| nth('h', k)).collect();
    mem.files.add("PB/nodes/jx000001", n("The parent"));
    mem.files.join("PB/root", opens(["jx000001"]));
    for id in &hidden {
        mem.live(&format!("PB/{id}"), convention(id), 1_000);
        mem.files.join("PB/nodes/jx000001", opens([id.as_str()]));
    }
    let promotions = (0..40).map(|k| promote(&format!("{}/{}", scope_at(k), nth('p', k))));
    let new = (0..10).map(|k| {
        let id = nth('y', k);
        bench(&format!("PC/{id}"), convention(&id))
    });
    let deletes = faded.iter().map(|id| fade(&format!("PA/{id}")));
    let hiding = hidden.iter().map(|id| hide(&format!("PB/{id}")));
    let ops: Vec<Op> = new.chain(promotions).chain(hiding).chain(deletes).collect();
    let out = mem.night(ops).run();
    let count =
        |list: &[String], what: &str| list.iter().filter(|line| line.starts_with(what)).count();
    let applied = out.applied();
    let got = ["Delete", "BenchStale", "Promote", "Bench "].map(|w| count(&applied, w));
    assert_eq!(got, [10, 20, 20, 0], "c");
    let waits = out.waits();
    assert_eq!(
        (count(&waits, "Promote"), count(&waits, "Bench ")),
        (20, 10)
    );
    assert!(applied.contains(&"Promote p0000019".to_owned()), "by id");
    let next = out.mem.restart();
    let next = next.night_of(next.kept()).run();
    assert_eq!(next.applied().len(), 30, "f");
    assert_eq!(next.mem.kept(), [], "f");
}

/// A user memory that this many project files link to, and two more memories of the user.
fn linked_by(count: usize) -> Mem {
    let mut mem = Mem::default();
    mem.files.root("user", ["d0000000", "e0000000"]);
    mem.live("user/d0000000", preference("goes"), 1_000);
    mem.live("user/e0000000", preference("stays"), 50_000);
    mem.benched("user/zz000001", preference("new"));
    for scope in ["PA", "PB", "PC"] {
        mem.files.grow(
            scope,
            scope.to_lowercase().chars().nth(1).expect("a letter"),
            400,
        );
    }
    let mut left = count;
    for scope in ["PA", "PB", "PC"] {
        let letter = scope.to_lowercase().chars().nth(1).expect("a letter");
        for k in (30..400).take(left.min(370)) {
            let at = format!("{scope}/nodes/{}", nth(letter, k));
            mem.files.join(&at, opens(["d0000000"]));
            left -= 1;
        }
    }
    assert_eq!(left, 0);
    mem
}

#[test]
fn t34_a_thousand_files() {
    // The memory, its tombstone and the user's root come on top of the files that link to it.
    let ops = || {
        let more = learn("user/e0000000", [typed(1)]);
        [fade("user/d0000000"), more, promote("user/zz000001")]
    };
    let out = linked_by(1_010).night(ops()).just_build();
    assert_eq!(out.waits(), ["Delete d0000000 tooManyFiles"], "d");
    assert_eq!(out.told(), ["waits d0000000 tooManyFiles"], "d");
    assert!(out.mem.has("user/d0000000", "nodes"), "d: not a part");

    let out = linked_by(996).night(ops()).just_build();
    assert_eq!(out.built.files.len(), 1_000, "e");
    let applied = ["Delete d0000000", "AddEvidence e0000000"];
    assert_eq!(out.applied(), applied, "e");
    assert_eq!(out.waits(), ["Promote zz000001 tooManyFiles"], "e");

    let out = linked_by(997).night([fade("user/d0000000")]).just_build();
    assert_eq!(out.built.files.len(), 1_000, "at the limit");
    let out = linked_by(998).night([fade("user/d0000000")]).just_build();
    assert_eq!(out.waits(), ["Delete d0000000 tooManyFiles"], "one over");
}
