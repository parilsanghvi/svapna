//! Which tasks and which commits count, and what history that no longer fits gives (T-D2-24, 25, 37 to 39, 42, 45 to 47 and 50).

use std::path::Path;

use serde_json::{Value, json};
use svapna_dream::Label::{Corrected, PassedFirst};
use svapna_dream::{CorrectedBy, finalize};
use svapna_store::layout::workspace_path;

use crate::h::{files_below, junction, put, slash};
use crate::lab::MARK;
use crate::rec::*;
use crate::repo::*;

/// A row whose work was reverted.
fn reverted(name: &str) -> Row {
    Row::new(name, &p0(), &p1()).user(&p0())
}

/// T-D2-24: only a task with a commit that was brought back to a known place is asked about.
#[test]
fn t24_which_tasks_are_looked_at() {
    let without = |name: &'static str, field: &'static str| {
        reverted(name).record(move |record| {
            record.as_object_mut().expect("object").remove(field);
        })
    };
    let null = |name: &'static str, field: &'static str| {
        reverted(name).record(move |record| record[field] = Value::Null)
    };
    let rows = vec![
        reverted("a").want(UNDONE),
        reverted("b").edit(|row| {
            row.jobs[0].how = "agent0";
            row.jobs[0].brought = None;
        }),
        reverted("c").edit(|row| row.jobs[0].brought = None),
        without("d", "headCommit"),
        null("d null", "headCommit"),
        null("e", "branch"),
        reverted("i")
            .edit(|row| row.jobs[0].how = "abandoned")
            .want(UNDONE),
    ];
    let bench = Bench::model("d24", rows);
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    bench.check(&looked);
    assert_eq!(
        git.forms(),
        ["G1", "G2", "G3", "G4", "G1", "G2", "G3", "G4"],
        "only a and i"
    );
}

/// A look by the model, and what it asked.
fn asked(bench: &Bench, now: &str) -> (svapna_dream::Looked, Vec<&'static str>) {
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(now), &git, &Never);
    let forms = git.forms();
    (looked, forms)
}

/// T-D2-24 f, g, h: two tasks of one bring-back are each asked about, a task with a label isn't, and one without gets a look every night.
#[test]
fn t24_together_and_again() {
    let at = |four: &str, six: &str| Tree::of(PRICE, price(four, six));
    let row = Row::new("f", &p0(), &at(H4[1], H6[0]))
        .then(&at(H4[1], H6[0]), &p1(), "2026-12-14T09:30:00Z")
        .edit(|row| {
            row.jobs[0].brought = None;
            row.jobs[1].brought = Some(("2026-12-14T09:30:05Z".to_owned(), 0));
        })
        .record(|record| {
            record["taskIds"] = json!([Bench::task(0, 0), Bench::task(0, 1)]);
        })
        .user(&at(H4[0], H6[1]));
    let mut bench = Bench::model("d24f", vec![row]);
    let (looked, forms) = asked(&bench, NOW);
    let undone = [(Bench::task(0, 0), CorrectedBy::Undone)];
    assert_eq!(looked.evidence.undone, undone);
    assert_eq!(looked.evidence.looked.len(), 2);
    assert_eq!(forms.len(), 8);
    let facts = bench.facts(NOW);
    let night = finalize(
        &bench.state,
        &facts,
        &looked.evidence,
        &all_read(&facts),
        &*bench.pc.clock,
    );
    bench.pc.nights.apply(&night);
    let days = bench.state.days.clone();
    bench.state = bench.pc.nights.state();
    assert_eq!(bench.state.labels.len(), 2);
    let labelled = std::mem::take(&mut bench.state.labels);
    let mut waits = labelled.clone();
    bench.state.labels = labelled;
    bench.state.days.extend(days);
    let (_, forms) = asked(&bench, NOW);
    assert_eq!(forms, [""; 0], "a final label needs no look");
    waits.remove(&Bench::task(0, 0));
    bench.state.labels = waits;
    let (again, _) = asked(&bench, "2026-12-19T22:00:00Z");
    assert_eq!(again.evidence, looked_again(&looked.evidence));
}

/// The first task alone, looked at two days later.
fn looked_again(first: &svapna_dream::Evidence) -> svapna_dream::Evidence {
    let mut again = looked(&Bench::task(0, 0), "2026-12-19T22:00:00Z");
    again.undone.clone_from(&first.undone);
    again
}

/// T-D2-25: the questions of a look, in this order and no others: the clone first, then the checkout, the whole commit only for lines that may have moved.
#[test]
fn t25_exactly_these_calls() {
    let disc = Tree::of("a.txt", "a\n");
    let made = disc.with(DISCOUNT, DISC);
    let mixed = p0()
        .with("a.png", b"\0one")
        .with("src/a.py", "def a():\n    b()\n");
    let mixed_after = p1()
        .with("a.png", b"\0two")
        .with("src/a.py", "def a():\n  b()\n");
    let only = p0().with("a.png", b"\0one");
    let mut empty = Row::new("empty clone", &p0(), &p0())
        .user(&Tree::of("b.txt", "b\n"))
        .want(UNDONE);
    empty.jobs[0].before = None;
    empty.commits[0].tree = Tree::of("b.txt", "b\n");
    let rows = vec![
        reverted("changed").want(UNDONE),
        Row::new("new", &disc, &made).user(&disc).want(UNDONE),
        Row::new("paths", &mixed, &mixed_after)
            .user(&mixed)
            .want(UNDONE),
        Row::new("nothing left", &only, &only.with("a.png", b"\0two")).user(&only),
        empty,
    ];
    let bench = Bench::real("d25", rows);
    let before = bench.repos();
    let git = bench.guarded();
    let git = Asking::new(&git);
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    bench.check(&looked);
    assert!(before == bench.repos(), "a repo changed");
    let mut want = Vec::new();
    for n in 0..5 {
        let [start, commit] = &bench.own[n][0];
        let ids = start.iter().chain(commit).cloned().collect::<Vec<_>>();
        want.push(("G1", bench.clone(), ids));
        if n == 3 {
            continue;
        }
        let user = &bench.ids[n];
        let (head, tip) = (user[0].clone(), user[2].clone());
        let path = if n == 1 { DISCOUNT } else { PRICE };
        let co = bench.checkout(n);
        want.push(("G2", co.clone(), vec![Bench::branch(n)]));
        want.push(("G3", co.clone(), vec![head.clone(), tip.clone()]));
        want.push(("G4", co.clone(), vec![head, tip.clone(), path.to_owned()]));
        if n == 1 || n == 4 {
            want.push(("G5", co, vec![tip]));
        }
    }
    let asked = git.asked.borrow();
    let got: Vec<_> = asked
        .iter()
        .map(|a| (a.form, a.of.clone(), a.with.clone()))
        .collect();
    assert_eq!(got, want);
    assert!(asked.iter().all(|a| a.limit.as_secs() == 10), "{asked:?}");
}

/// T-D2-37: the commit date decides, from the bring-back until the window closes.
#[test]
fn t37_the_time_of_a_commit() {
    let at = |name: &str, times: [&str; 2]| {
        let row = Row::new(name, &p0(), &p1()).user(&p0());
        row.edit(|row| row.last().at = times.map(str::to_owned))
    };
    judge(
        "d37",
        vec![
            at("a", ["2026-12-14T08:00:00Z"; 2]),
            at("the second before", ["2026-12-14T09:00:04Z"; 2]),
            at("the same second", ["2026-12-14T09:00:05Z"; 2]).want(UNDONE),
            at("b", [BEFORE_WC; 2]).want(UNDONE),
            at("c", [WC; 2]),
            at("d", ["2026-12-18T10:00:00Z", "2026-12-15T10:00:00Z"]),
            at("e", ["2026-12-15T10:00:00Z", "2026-12-10T10:00:00Z"]).want(UNDONE),
            at("f", ["2026-12-10T10:00:00Z"; 2]),
        ],
    );
}

/// T-D2-38: a merge counts as one change against its first parent, at its own time.
#[test]
fn t38_merges() {
    let other = |tree: &Tree| tree.with("other.txt", "other\n");
    let (p0, p1) = (p0(), p1());
    let line4 = Tree::of(PRICE, price(H4[0], H6[1]));
    // C0, U1, the side branch's commit, main's own, and the merge.
    let merged = |name: &str, side: &Tree, at: &str, tree: &Tree| {
        let row = Row::new(name, &p0, &p1)
            .user(side)
            .user(&other(&p1))
            .user_at(at, tree);
        row.edit(|row| {
            row.commits[3].from = Some(1);
            row.commits[4].from = Some(3);
            row.commits[4].merged = Some(2);
        })
    };
    let day = "2026-12-16T10:00:00Z";
    let beside = p1.with("side.txt", "side\n");
    let mut long = Row::new("f", &p0, &p1);
    for n in 0..30 {
        let tree = if n == 10 { &line4 } else { &p1 };
        long = long.user(&tree.with("side.txt", format!("{n}\n")));
    }
    let long = long.user_at(day, &p1.with("side.txt", "29\n")).edit(|row| {
        row.commits[32].from = Some(1);
        row.commits[32].merged = Some(31);
    });
    judge(
        "d38",
        vec![
            merged("a", &p0, day, &other(&p0)).want(UNDONE),
            merged("b", &p0, day, &other(&p0)).edit(|row| row.tip = Some(3)),
            merged("c", &p0, WC, &other(&p0)),
            merged("d", &beside, day, &other(&line4.with("side.txt", "side\n"))).want(OLD_LINES),
            merged("e", &beside, day, &other(&beside)),
            long,
        ],
    );
}

/// T-D2-39 a to f, and 42 b to d: history that was rewritten or lies elsewhere says nothing, and that is still a look.
#[test]
fn t39_history_that_no_longer_fits() {
    let (p0, p1) = (p0(), p1());
    let first = p0.with("first.txt", "first\n");
    let rebased = reverted("a")
        .user(&first)
        .user(&first.with(PRICE, &p1.0[PRICE]))
        .user(&first);
    let squash = reverted("c squash").user(&p0.with("other.txt", "other\n"));
    let info = "log.warn(\"empty order\", order.id);";
    let fixed = o1().swap(ORDER, info, "log.warn(\"empty order\", order.number);");
    let mut bench = Bench::real(
        "d39",
        vec![
            rebased.edit(|row| row.commits[3].from = None),
            Row::new("b", &first, &p1).edit(|row| {
                row.commits[1].tree = p0.clone();
                row.jobs[0].before = Some(p0.clone());
                row.jobs[0].brought = Some((BROUGHT.to_owned(), 1));
                row.tip = Some(0);
            }),
            reverted("c").edit(|row| row.tip = Some(0)),
            squash.edit(|row| row.commits[3].from = Some(0)),
            reverted("d"),
            reverted("e").edit(|row| row.tip = Some(1)),
            reverted("f").edit(|row| row.tip = Some(1)),
            Row::new("42 b", &p0, &p1).edit(|row| {
                row.last().tree = Tree::of(PRICE, price(H4[0], H6[1]));
            }),
            Row::new("42 d", &o0(), &o1()).user(&fixed),
        ],
    );
    let refs = bench.checkout(0).join(".git/refs");
    std::fs::remove_file(refs.join("heads/row/4")).expect("the branch");
    let revert = bench.ids[5][2].clone();
    bench.point(5, "new", &revert);
    put(&refs.join("tags/row/6"), format!("{}\n", bench.ids[6][2]));
    put(
        &bench.checkout(6).join(".git/HEAD"),
        format!("{}\n", bench.ids[6][2]),
    );
    bench.check(&bench.look(NOW));
}

/// T-D2-39 g, h: a shallow clone counts as far as it reaches.
#[test]
fn t39_a_shallow_clone() {
    let rows = vec![
        reverted("depth 1"),
        reverted("depth 2"),
        reverted("depth 3").want(UNDONE),
    ];
    let bench = Bench::real("d39g", rows);
    for depth in [1, 2, 3] {
        let row = depth - 1;
        let to = bench.checkout(0).with_file_name(format!("shallow{depth}"));
        std::fs::create_dir_all(&to).expect("mkdir");
        let (from, into) = (
            address(&bench.checkout(0).join(".git")),
            slash(&to.join(".git")),
        );
        let (deep, branch) = (depth.to_string(), Bench::branch(row));
        let args = [
            "clone", "-q", "--bare", "--depth", &deep, "--branch", &branch, &from, &into,
        ];
        hg(&to, &args);
        assert!(
            to.join(".git/shallow").is_file(),
            "the control: it is shallow"
        );
        bench.place(&bench.chats[row][0], &bench.clone(), &to);
    }
    bench.check(&bench.look(NOW));
}

/// T-D2-39 i to l: a repo that is gone, is another one, lacks an object or leads elsewhere says nothing.
#[test]
fn t39_a_repo_that_is_not_there() {
    let names = ["i moved", "i another", "j", "k", "l", "l pointer"];
    let rows = names.iter().enumerate().map(|(n, name)| {
        let own = |tree: Tree| tree.with("n.txt", format!("{n}\n"));
        let row = Row::new(*name, &own(p0()), &own(p1())).user(&own(p0()));
        row.edit(|row| row.repo = n)
    });
    let mut bench = Bench::real("d39i", rows.collect());
    let co: Vec<_> = (0..6).map(|n| bench.checkout(n)).collect();
    std::fs::rename(&co[0], co[0].with_file_name("moved")).expect("move");
    std::fs::remove_dir_all(&co[1]).expect("remove");
    let (from, to) = (address(&co[2].join(".git")), slash(&co[1].join(".git")));
    hg(&co[2], &["clone", "-q", "--bare", &from, &to]);
    let (branch, other) = (Bench::branch(1), bench.ids[2][2].clone());
    bench.point(1, &branch, &other);
    let blob = hg(
        &co[2],
        &["rev-parse", &format!("{}:{PRICE}", bench.ids[2][1])],
    );
    let loose = co[2].join(".git/objects").join(&blob[..2]).join(&blob[2..]);
    std::fs::remove_file(loose).expect("the blob");
    let nowhere = co[3].with_file_name("nowhere");
    bench.place(&bench.chats[3][0], &nowhere, &co[3]);
    let borrowed = "//example.invalid/share/objects\n";
    put(&co[4].join(".git/objects/info/alternates"), borrowed);
    let real = co[5].with_file_name("real");
    std::fs::rename(co[5].join(".git"), &real).expect("move");
    put(
        &co[5].join(".git"),
        "gitdir: //example.invalid/share/repo\n",
    );
    let (looked, lines) = crate::h::log_lines(|| bench.look(NOW));
    bench.check(&looked);
    for why in [
        "CheckoutGone: 1",
        "CloneGone: 1",
        "Refused: 2",
        "GitFailed: 2",
    ] {
        let said = lines.iter().any(|line| line.contains(why));
        assert!(said, "{why}: {lines:?}");
    }
}

/// T-D2-39: what an earlier night had seen stays, though the history is rewritten after it.
#[test]
fn t39_what_was_seen_stays() {
    let mut bench = Bench::model("d39s", vec![reverted("a")]);
    let early = "2026-12-15T17:00:00Z";
    let by = |bench: &Bench, now: &str| {
        let facts = bench.facts(now);
        let looked = bench.look_with(&facts, bench.git(), &Never);
        let heard = all_read(&facts);
        finalize(
            &bench.state,
            &facts,
            &looked.evidence,
            &heard,
            &*bench.pc.clock,
        )
    };
    let task = Bench::task(0, 0);
    let first = by(&bench, early);
    assert_eq!(label_of(&first, &task), None);
    bench.pc.nights.apply(&first);
    let days = bench.state.days.clone();
    bench.state = bench.pc.nights.state();
    bench.state.days = days;
    let (branch, tip) = (Bench::branch(0), bench.ids[0][1].clone());
    bench.point(0, &branch, &tip);
    let last = by(&bench, NOW);
    assert_eq!(only_kind(&last, "correction"), [""; 0]);
    assert_eq!(label_of(&last, &task), Some(Corrected));
}

/// T-D2-45: what a file or a message holds never poses as git's answer, and a real revert after it is still found.
#[test]
fn t45_content_that_poses_as_an_answer() {
    let fake = String::from_utf8(patch(&p1(), &p0(), None)).expect("text");
    let entry = format!("\0{} 1797328800\n\n{fake}", "ab".repeat(20));
    let end = "export const currency = \"EUR\";\n";
    let after = |text: &str| p1().swap(PRICE, end, &format!("{end}{text}"));
    let pad = "x".repeat(9_000);
    let dashes = "-- a/src/other.ts\n";
    let header = "export function x() { // @@ -1,999 +1,999 @@";
    let named = |tree: &Tree| {
        tree.swap(
            PRICE,
            "export const currency",
            &format!("{header}\n  y();\n}}\nexport const currency"),
        )
    };
    let hidden = |tree: &Tree| tree.swap(PRICE, end, &format!("{end}{dashes}"));
    let with = |name: &str, tree: Tree| {
        [
            (format!("{name} alone"), tree.clone(), None),
            (name.to_owned(), tree, Some(())),
        ]
    };
    let mut rows = Vec::new();
    let mut add = |name: &str, before: &Tree, one: &Tree, u2: Tree| {
        for (name, u2, revert) in with(name, u2) {
            let mut row = Row::new(name, &p0(), &p1()).user(&u2);
            row.commits[0].tree = before.clone();
            row.commits[1].tree = one.clone();
            row.last().message = format!("{MARK} undone\n\n{fake}");
            if revert.is_some() {
                let text = std::str::from_utf8(&u2.0[PRICE]).expect("text");
                let text = text.replacen(H4[1], H4[0], 1).replacen(H6[1], H6[0], 1);
                let back = u2.with(PRICE, text);
                row = row.user(&back).want(UNDONE);
            }
            rows.push(row);
        }
    };
    let (p0, p1) = (p0(), p1());
    add("a", &p0, &p1, after(&format!("{pad}\n{entry}")));
    add("a NUL first", &p0, &p1, after(&format!("{entry}\n{pad}\n")));
    let bare = p1.with("src/other.ts", "other\n");
    add(
        "b",
        &hidden(&p0),
        &hidden(&p1),
        bare.with(PRICE, hidden(&p1).0[PRICE].clone())
            .swap(PRICE, dashes, "++ b/src/other.ts\n"),
    );
    add(
        "c",
        &p0,
        &p1,
        after(&format!("one\rtwo\r{}\n", fake.replace('\n', "\r"))),
    );
    add("d", &p0, &p1, after("\\ No newline at end of file\n"));
    add(
        "e",
        &named(&p0),
        &named(&p1),
        named(&p1).swap(PRICE, "  y();", "  z();"),
    );
    add("f", &p0, &p1, after("a line\n"));
    judge("d45", rows);
}

/// T-D2-46: a branch git wouldn't take starts no question, and any other is asked for by its whole name.
#[test]
fn t46_branch_names() {
    let refused = [
        "", "a..b", "x.lock", "a b", "@{1}", "a~1", "a^", "a:b", "a\\b", "/a", "a//b", "a.", ".a",
        "a\nb", "a\0b", "a*", "a?", "a[b",
    ];
    let allowed = ["main", "feature/ünï", "a/b.c", "-x", "fix-@home", "HEAD"];
    let named =
        |name: &'static str| reverted(name).record(move |record| record["branch"] = json!(name));
    let bench = Bench::model("d46", refused.map(named).into());
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    bench.check(&looked);
    assert_eq!(git.forms(), [""; 0]);
    let mut rows: Vec<Row> = allowed.map(|name| named(name).want(UNDONE)).into();
    // Names and messages decide nothing.
    let mut odd = Row::new("undone-wrong", &p0(), &p1()).user(&p1().with("b.txt", "b\n"));
    odd.last().message = "Revert \"svapna\"".to_owned();
    rows.push(odd.record(|record| record["branch"] = json!("undone-wrong")));
    let mut bench = Bench::real("d46a", rows);
    for (n, name) in allowed.iter().chain(&["undone-wrong"]).enumerate() {
        let tip = bench.ids[n][2].clone();
        bench.point(n, name, &tip);
    }
    bench.check(&bench.look(NOW));
}

/// T-D2-47, 42 a: a checkout in full use, with edits, a stash, a stale index, a lock and a linked worktree, is byte for byte the same after a look, and nothing in it is read as a commit.
#[test]
fn t47_the_users_repo_is_untouched() {
    let ignored = p1().with(".gitignore", "*.log\n").with("b.txt", "b\n");
    let before = ignored.with(PRICE, &p0().0[PRICE]);
    let bench = Bench::real("d47", vec![Row::new("a", &before, &ignored)]);
    let co = bench.checkout(0);
    let branch = Bench::branch(0);
    hg(
        &co,
        &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")],
    );
    hg(&co, &["reset", "-q", "--hard"]);
    put(&co.join("b.txt"), "stashed\n");
    hg(&co, &["stash", "-q"]);
    hg(&co, &["pack-refs", "--all"]);
    hg(&co, &["branch", "loose"]);
    hg(
        &co,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            &slash(&co.with_file_name("linked")),
        ],
    );
    put(&co.join(PRICE), &p0().0[PRICE]);
    put(&co.join("untracked.txt"), "u\n");
    put(&co.join("a.log"), "ignored\n");
    let text = std::fs::read(co.join("b.txt")).expect("read");
    put(&co.join("b.txt"), text);
    put(&co.join(".git/index.lock"), "");
    junction(&co.join("linked-folder"), &bench.clone());
    let files = || {
        let mut all = files_below(&co.join(".git"));
        all.extend(files_below(&bench.clone()));
        all.sort();
        all
    };
    let kept = files();
    let real = bench.guarded();
    let real = Asking::new(&real);
    let looked = bench.look_with(&bench.facts(NOW), &real, &Never);
    bench.check(&looked);
    assert_eq!(real.forms(), ["G1", "G2", "G3", "G4"]);
    std::fs::remove_file(bench.clone().join(".git/refs/heads/job/0/0")).expect("a ref");
    let missing = bench.clone().join(".git/objects");
    std::fs::rename(&missing, missing.with_file_name("away")).expect("move");
    let gone = files();
    let looked = bench.look_with(&bench.facts(NOW), &bench.guarded(), &Never);
    bench.check(&looked);
    assert!(gone == files(), "after a failing call");
    std::fs::rename(missing.with_file_name("away"), &missing).expect("back");
    let now = files();
    assert_eq!(kept.len(), now.len() + 1);
    assert!(
        now.iter().all(|file| kept.contains(file)),
        "the look changed a file"
    );
    std::fs::remove_dir(co.join("linked-folder")).expect("the junction");
}

/// T-D2-50: a revert is recorded once, on the night after it, and stays though the user puts the work back.
#[test]
fn t50_night_after_night() {
    let mut bench = Bench::model(
        "d50",
        vec![reverted("a").user_at("2026-12-16T10:00:00Z", &p1())],
    );
    let task = Bench::task(0, 0);
    let worked = std::mem::take(&mut bench.state.days);
    let project = worked.keys().next().expect("a project").clone();
    for (day, tip, want) in [
        (14, 1, None),
        (15, 2, Some("undone")),
        (16, 3, None),
        (17, 3, None),
        (18, 3, None),
    ] {
        let now = if day == 18 {
            NOW.to_owned()
        } else {
            format!("2026-12-{day}T17:00:00Z")
        };
        let (branch, id) = (Bench::branch(0), bench.ids[0][tip].clone());
        bench.point(0, &branch, &id);
        bench.state = bench.pc.nights.state();
        let over = &worked[&project].0;
        let over = over
            .iter()
            .filter(|over| over.as_str() < format!("2026-12-{day}").as_str());
        let known = bench.state.days.entry(project.clone()).or_default();
        known.0.extend(over.cloned());
        let facts = bench.facts(&now);
        let looked = bench.look_with(&facts, bench.git(), &Never);
        let heard = all_read(&facts);
        let night = finalize(
            &bench.state,
            &facts,
            &looked.evidence,
            &heard,
            &*bench.pc.clock,
        );
        let corrected = only_kind(&night, "correction");
        let name = name_of_task(&task);
        let want: Vec<String> = want
            .iter()
            .map(|by| format!("correction {name} {by}"))
            .collect();
        assert_eq!(corrected, want, "{day} Dec");
        assert_eq!(label_of(&night, &task).is_some(), day == 18, "{day} Dec");
        if day == 18 {
            assert_eq!(label_of(&night, &task), Some(Corrected));
        }
        bench.pc.nights.apply(&night);
        if day < 18 {
            let state = bench.pc.nights.state();
            let label = svapna_dream::provisional(&state, &facts, &*bench.pc.clock, &task);
            let want = if day == 14 { PassedFirst } else { Corrected };
            assert_eq!(label.expect("a label").label, want, "{day} Dec");
        }
    }
}

/// T-D2-26 a, c, g, 28 b and 38 d again, by the user's own git commands.
#[test]
fn t26_by_the_users_own_commands() {
    let base = |tree: &Tree| tree.with("a.txt", "a\n");
    let (price, disc) = (base(&p0()), base(&Tree::default()));
    let names = ["revert", "checkout", "amend", "mv", "merge"];
    let rows = names.iter().enumerate();
    let rows = rows.map(|(n, name)| {
        let row = match *name {
            "mv" => Row::new(*name, &disc, &disc.with(DISCOUNT, DISC)),
            "merge" => Row::new(*name, &price, &base(&p1())).want(OLD_LINES),
            _ => Row::new(*name, &price, &base(&p1())).want(UNDONE),
        };
        row.edit(|row| row.repo = n)
    });
    let bench = Bench::real("d26c", rows.collect());
    for (n, name) in names.iter().enumerate() {
        let co = bench.checkout(n);
        let at = |args: &[&str]| dated(&co, args);
        at(&[
            "symbolic-ref",
            "HEAD",
            &format!("refs/heads/{}", Bench::branch(n)),
        ]);
        at(&["reset", "-q", "--hard"]);
        match *name {
            "revert" => at(&["revert", "--no-edit", "HEAD"]),
            "checkout" => {
                at(&["checkout", &bench.ids[n][0], "--", PRICE]);
                at(&["commit", "-q", "-m", "back"]);
            }
            "amend" => {
                at(&["revert", "--no-edit", "HEAD"]);
                at(&["commit", "-q", "--amend", "-m", "another message"]);
            }
            "mv" => {
                std::fs::create_dir_all(co.join("src/pricing")).expect("mkdir");
                at(&["mv", DISCOUNT, "src/pricing/discount.ts"]);
                at(&["commit", "-q", "-m", "moved"]);
            }
            _ => {
                at(&["checkout", "-q", "-b", "side"]);
                put(&co.join("side.txt"), "side\n");
                at(&["add", "-A"]);
                at(&["commit", "-q", "-m", "side"]);
                at(&["checkout", "-q", &Bench::branch(n)]);
                at(&["merge", "-q", "--no-ff", "--no-commit", "side"]);
                let text = std::fs::read_to_string(co.join(PRICE)).expect("read");
                put(&co.join(PRICE), text.replace(H4[1], H4[0]));
                at(&["commit", "-qam", "merged"]);
            }
        }
    }
    bench.check(&bench.look(NOW));
}

/// The user's git, on the 15th.
fn dated(dir: &Path, args: &[&str]) {
    let date = at_commit(2);
    let mut cmd = std::process::Command::new(crate::h::real_inner());
    crate::h::fixture_env(&mut cmd);
    cmd.env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.test")
        .env("GIT_AUTHOR_DATE", &date)
        .env("GIT_COMMITTER_DATE", &date)
        .env("GIT_EDITOR", "true");
    let out = cmd.arg("-C").arg(dir).args(args).output().expect("git");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// T-D2-24, 39 k: a chat whose workspace record is gone has no repos to ask, and the look still counts.
#[test]
fn t39_no_workspace_record() {
    let bench = Bench::model("d39w", vec![reverted("a")]);
    std::fs::remove_file(workspace_path(bench.pc.root(), &bench.chats[0][0])).expect("the record");
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    bench.check(&looked);
    assert_eq!(git.forms(), [""; 0]);
}
