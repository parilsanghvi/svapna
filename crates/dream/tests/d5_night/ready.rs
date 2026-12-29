//! What going on the bench writes, and each condition of going live (T-D5-42, 43, 45).

use std::collections::BTreeSet;

use svapna_dream::grouping::Standing;
use svapna_dream::{BenchState, Noted, approved_hash};
use svapna_memory::{Action, DeleteReason, NodeFile, Rel};

use crate::build::{Files, code_ref, evidence, link};
use crate::eve::*;
use crate::rig::A;
use crate::say::*;

const LIVE: &str = "PA/nodes/p8d2r7wc";

fn dreamt_by(n: usize) -> String {
    format!("TK3 d{n} typed; TK4 d{n} typed @15:00")
}

fn with_tabs(files: &mut Files) {
    plant(files, "PA/p8d2r7wc", dreamt("PA", "TABS"));
}

#[tokio::test(start_paused = true)]
async fn t42_what_going_on_the_bench_writes() {
    let mut eve = Eve::with("d5n42", with_tabs);
    eve.mind.against = vec![("LOGS", "TABS")];
    let seen = [
        heard(&PNPM, &two(0)),
        heard(&LOGS, &dreamt_by(0)),
        heard(&SHORT, "TK5 d0 typed; TK6 d0 typed @15:00"),
    ];
    let tonight = eve.ask(&at(0, "22:05"), 0, &seen).await;
    eve.refuse(&[Refused::Of("PA", "SHORT")]);
    eve.changed.insert("p8d2r7wc".to_owned());
    eve.user(Action::Edit, |files| edit(files, LIVE));
    let done = eve.end(tonight);
    eve.refuse(&[]);
    assert_eq!(done.asked(), "GASVASVASV");
    assert_eq!(eve.memory(), ["PA bench PNPM", "PA root TABS"]);
    assert_eq!(eve.candidates(), ["PA open LOGS", "PA open(accept) SHORT"]);
    assert_eq!(waits_for(&done), ["refused"]);

    let node = eve.file("PA", "PNPM");
    let own = eve.path("PA", "PNPM");
    let files = eve.files();
    assert!(own.starts_with("PA/bench/"), "{own}");
    assert_eq!(node.links, []);
    for (path, bytes) in &files.0 {
        if matches!(
            path.kind(),
            svapna_memory::PathKind::Node | svapna_memory::PathKind::Root
        ) {
            let other = NodeFile::parse(path, bytes).expect("a node");
            assert!(other.links.iter().all(|link| link.to != node.id), "{path}");
        }
    }
    let known = eve.node(&node.id);
    assert!(is_on_probation(&known), "{known:?}");
    assert_eq!(
        known.bench.map(|bench| (bench.state, bench.since)),
        Some((BenchState::Probation, date(0)))
    );
    assert_eq!(known.score, None);
    assert_eq!(known.approved, Some(approved_hash(&node)));
    let key = format!("approved:{}", node.id);
    assert_eq!(eve.keys(&key), [key]);
    assert_eq!(done.noted.get(node.id.as_str()), Some(&Noted::Benched(3)));

    let done = eve.night(1, &[]).await;
    assert_eq!(done.asked(), "ASV", "LOGS only");
    let case = &done.of("A")[0].text;
    assert!(case.contains("| title: TABS mine\n"), "{case}");
    assert_eq!(
        eve.memory(),
        [
            "PA bench LOGS",
            "PA bench PNPM",
            "PA bench SHORT",
            "PA root TABS"
        ]
    );
}

#[test]
fn t42_the_approved_hash() {
    let node = NodeFile {
        scope: svapna_memory::ScopeKind::Project,
        ..dreamt("PA", "PNPM")
    };
    let own = approved_hash(&node);
    let with = |change: fn(&mut NodeFile)| {
        let mut node = node.clone();
        change(&mut node);
        approved_hash(&node)
    };
    let others = [
        with(|node| node.title.push('x')),
        with(|node| node.summary.push('x')),
        with(|node| node.open_when.push('x')),
        with(|node| node.body.push('x')),
        with(|node| node.kind = svapna_memory::Kind::ProjectConvention),
        with(|node| node.scope = svapna_memory::ScopeKind::User),
        with(|node| node.stated = true),
        with(|node| node.code_refs.push(code_ref("src/a.ts"))),
        own,
    ];
    let count = others.len();
    let all: BTreeSet<String> = others.iter().map(ToString::to_string).collect();
    assert_eq!(all.len(), count);
    let same = [
        with(|node| node.evidence.push(evidence("PB", "more words"))),
        with(|node| node.links.push(link("zzzzzzzz", Rel::Conflicts))),
        with(|node| node.updated = crate::nodes::stamp("2027-01-01T10:00:00Z")),
    ];
    assert_eq!(same, [own; 3]);
}

/// T-D5-43: a memory that the call showed is rejected before the commit; or only edited.
#[tokio::test(start_paused = true)]
async fn t43_the_user_rejects_something_meanwhile() {
    let beside = |files: &mut Files| plant(files, "PA/t5v6w7y8", dreamt("PA", "TABS"));
    let at_5 = "PA/nodes/t5v6w7y8";
    for is_rejected in [true, false] {
        let mut eve = Eve::with("d5n43", beside);
        eve.mind.missed = vec!["TABS"];
        let seen = [heard(&PNPM, &two(0)), heard(&FOLDER, &dreamt_by(0))];
        let tonight = eve.ask(&at(0, "22:05"), 0, &seen).await;
        if is_rejected {
            let reject = |files: &mut Files| {
                take_out(files, at_5, DeleteReason::UserRejected, &stamp(0, "22:06"));
            };
            eve.user(Action::Delete, reject);
        } else {
            eve.changed.insert("t5v6w7y8".to_owned());
            eve.user(Action::Edit, |files| edit(files, at_5));
        }
        let done = eve.end(tonight);
        assert_eq!(done.asked(), "GASVASV");
        if !is_rejected {
            assert_eq!(
                eve.memory(),
                ["PA bench FOLDER", "PA bench PNPM", "PA root TABS"]
            );
            continue;
        }
        assert_eq!(eve.memory(), ["PA gone TABS userRejected"]);
        assert_eq!(
            eve.candidates(),
            ["PA open(accept) FOLDER", "PA open(accept) PNPM"]
        );

        // The rejected one says what FOLDER says.
        let texts = dreamt("PA", "TABS");
        let line = format!("{}: {}", texts.title, texts.summary);
        eve.mind.missed.clear();
        eve.mind.same.insert(line, "FOLDER");
        let done = eve.night(1, &[]).await;
        assert!(
            done.asked().chars().all(|who| who == 'G'),
            "{}",
            done.asked()
        );
        let lines: Vec<_> = done.sent.iter().flat_map(crate::rig::Sent::lines).collect();
        let is_shown = |mark: &str, what: &str| {
            lines
                .iter()
                .any(|line| line.mark == mark && line.what == what)
        };
        assert!(
            is_shown("new", "PNPM") && is_shown("new", "FOLDER"),
            "{lines:?}"
        );
        assert!(is_shown("rejected", "TABS: Indent with tabs."), "{lines:?}");
        assert_eq!(eve.place("PA", "PNPM"), "bench");
        let folder = eve.candidate("PA", "FOLDER");
        assert_eq!(folder.state, Standing::Open);
        let before = folder.rejected_before.expect("a rejection");
        assert_eq!(before.id.as_str(), "t5v6w7y8");
    }
}

// T-D5-45: PNPM is benched on NIGHT(0) and due on NIGHT(4), with day 3 as its day.

const AT: (&str, &str) = ("PA", "PNPM");

async fn due(label: &str, change: impl FnOnce(&mut Files)) -> Eve {
    let mut eve = Eve::with(label, change);
    eve.two(0, &PNPM).await;
    eve.quiet(1, 3).await;
    eve
}

#[track_caller]
fn stands(eve: &Eve, place: &str) {
    assert_eq!(eve.place(AT.0, AT.1), place);
}

fn noted(eve: &Eve, done: &Done) -> Option<Noted> {
    done.noted.get(eve.id(AT.0, AT.1).as_str()).cloned()
}

#[tokio::test(start_paused = true)]
async fn t45_words_that_still_wait() {
    // a, b and c, d, o
    let rows = [
        ("a", "", 0, "root"),
        ("b", "PA", 3, "bench"),
        ("c", "PA", 2, "bench"),
    ];
    let rows = rows
        .into_iter()
        .chain([("d", "PA", 4, "root"), ("o", "PB", 3, "root")]);
    for (row, project, day, place) in rows {
        let mut eve = due("d5n45w", |_| {}).await;
        if !project.is_empty() {
            eve.unread(project, day);
        }
        let done = eve.night(4, &[]).await;
        assert_eq!(done.asked(), "", "{row}");
        assert_eq!(eve.place("PA", "PNPM"), place, "{row}");
        if place == "root" {
            continue;
        }
        assert!(
            matches!(noted(&eve, &done), Some(Noted::Unheard(_))),
            "{row}"
        );
        // r: of what is still unread, only the days up to its own count.
        eve.unread("PA", 4);
        assert_eq!(eve.night(5, &[]).await.asked(), "", "{row}");
        stands(&eve, "root");
    }
}

#[tokio::test(start_paused = true)]
async fn t45_nobody_knows_since_when() {
    for of in [None, Some(crate::rec::prj(crate::nodes::PA))] {
        let mut eve = due("d5n45u", |_| {}).await;
        eve.unheard = vec![(of, None)];
        eve.quiet(4, 4).await;
        stands(&eve, "bench");
        eve.unheard.clear();
        eve.quiet(5, 5).await;
        stands(&eve, "root");
    }
}

#[tokio::test(start_paused = true)]
async fn t45_e_an_observation_without_a_group() {
    let mut eve = due_until("d5n45e", 2).await;
    eve.rig.sc.on("G", [A::NoBudget]);
    let done = eve.night(3, &[heard(&BUILD, "TK3 d3 fact")]).await;
    assert_eq!(done.asked(), "");
    eve.rig.sc.on("G", [A::NoBudget]);
    let done = eve.night(4, &[]).await;
    assert_eq!(done.asked(), "");
    stands(&eve, "bench");
    let done = eve.night(5, &[]).await;
    assert_eq!(done.asked(), "G");
    stands(&eve, "root");
}

async fn due_until(label: &str, last: usize) -> Eve {
    let mut eve = Eve::new(label);
    eve.two(0, &PNPM).await;
    eve.quiet(1, last).await;
    eve
}

#[tokio::test(start_paused = true)]
async fn t45_h_changed_outside() {
    let mut eve = due("d5n45h", |_| {}).await;
    let own = eve.path("PA", "PNPM");
    let change = |files: &mut Files| {
        files.edit(&own, |node| node.body = "Never use pnpm.\n".to_owned());
    };
    outside(&eve, change);
    let done = eve.night(4, &[]).await;
    assert_eq!(done.asked(), "");
    stands(&eve, "gone dropped");
}

/// A change that svapna didn't make, and that the user accepted as it was.
fn outside(eve: &Eve, change: impl FnOnce(&mut Files)) {
    eve.user(Action::Relink, change);
}

#[tokio::test(start_paused = true)]
async fn t45_i_the_user_edited_it() {
    let mut eve = due("d5n45i", |_| {}).await;
    let own = eve.path("PA", "PNPM");
    eve.user(Action::Edit, |files| edit(files, &own));
    eve.quiet(4, 4).await;
    stands(&eve, "root");
    let node = eve.file("PA", "PNPM");
    assert_eq!(node.title, "Use pnpm, not npm mine");
    assert!(node.protected);
}

#[tokio::test(start_paused = true)]
async fn t45_j_only_its_evidence_changed() {
    let mut eve = due("d5n45j", |_| {}).await;
    let own = eve.path("PA", "PNPM");
    let change = |files: &mut Files| {
        files.edit(&own, |node| {
            node.evidence.pop();
        });
    };
    outside(&eve, change);
    eve.quiet(4, 4).await;
    stands(&eve, "root");
}

/// Something else under PNPM's title.
fn namesake(scope: &str) -> NodeFile {
    NodeFile {
        summary: "Something else.".to_owned(),
        body: "Something else.\n".to_owned(),
        ..dreamt(scope, "PNPM")
    }
}

#[tokio::test(start_paused = true)]
async fn t45_k_l_a_title_that_is_taken() {
    let mut eve = due("d5n45k", |_| {}).await;
    eve.user(Action::Create, |files| {
        plant(files, "PA/t5v6w7y8", namesake("PA"));
    });
    for n in [4, 5] {
        let done = eve.night(n, &[]).await;
        assert_eq!(done.asked(), "");
        assert_eq!(waits_for(&done), ["title"]);
        stands(&eve, "bench, root");
    }
    eve.changed.insert("t5v6w7y8".to_owned());
    let rename = |files: &mut Files| {
        files.edit("PA/nodes/t5v6w7y8", |node| {
            node.title = "Another title".to_owned();
            node.protected = true;
        });
    };
    eve.user(Action::Edit, rename);
    eve.quiet(6, 6).await;
    stands(&eve, "root");

    let mut eve = due("d5n45l", |_| {}).await;
    eve.user(Action::Create, |files| {
        plant(files, "user/t5v6w7y8", namesake("user"));
    });
    eve.quiet(4, 4).await;
    stands(&eve, "root");
}

#[tokio::test(start_paused = true)]
async fn t45_n_the_users_own_waits_for_every_project() {
    let mut eve = Eve::new("d5n45n");
    crate::days::for_all(&mut eve, "PNPM");
    let source = "TK1 d0 typed +rule +everywhere";
    eve.night(0, &[heard(&PNPM, source)]).await;
    eve.quiet(1, 3).await;
    eve.unread("PB", 3);
    eve.quiet(4, 4).await;
    assert_eq!(eve.place("user", "PNPM"), "bench");
    eve.unheard.clear();
    eve.quiet(5, 5).await;
    assert_eq!(eve.place("user", "PNPM"), "root");
}

#[tokio::test(start_paused = true)]
async fn t45_p_q_one_that_was_never_compared() {
    for (day, place) in [(3, "bench"), (4, "root")] {
        let mut eve = due("d5n45p", |_| {}).await;
        let source = format!("TK3 d{day} typed");
        let unseen = with(cand("c0000001", &LOGS, &source), |one| one.unseen = true);
        eve.rig.put([put(&unseen)]);
        eve.rig.sc.on("G", [A::NoBudget]);
        assert_eq!(eve.night(4, &[]).await.asked(), "");
        stands(&eve, place);
        assert_eq!(eve.night(5, &[]).await.asked(), "G");
        stands(&eve, "root");
    }
}

#[tokio::test(start_paused = true)]
async fn t45_s_rejected_in_another_place() {
    let mut eve = due("d5n45s", |_| {}).await;
    let put_it = |files: &mut Files| plant(files, "user/t5v6w7y8", dreamt("user", "PNPM"));
    eve.user(Action::Create, put_it);
    let reject = |files: &mut Files| {
        let when = stamp(4, "09:00");
        take_out(
            files,
            "user/nodes/t5v6w7y8",
            DeleteReason::UserRejected,
            &when,
        );
    };
    eve.user(Action::Delete, reject);
    let done = eve.night(4, &[heard(&PNPM, "TK3 d4 typed")]).await;
    assert_eq!(done.asked(), "G");
    stands(&eve, "gone dropped");
    let words = eve.candidate("PA", "PNPM");
    assert_eq!(
        words
            .rejected_before
            .map(|one| one.id.to_string())
            .as_deref(),
        Some("t5v6w7y8")
    );
    assert_eq!(briefs(&words.proofs), "TK3 d4 typed");
}
