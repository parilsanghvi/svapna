//! Files of which the user kept their own version, in the look (T-D2-80), for a later task (T-D2-81) and in the reading (T-D2-82).

use serde_json::{Value, json};
use svapna_dream::Label::{NoSignal, PassedFirst, ReviewedClean};
use svapna_dream::{Label, Question, Why, finalize};
use svapna_store::git::modes::GitError;

use crate::lab::{TK1, time};
use crate::nodes::PA;
use crate::rec::*;
use crate::repo::*;

const LATER: &str = "2026-12-15T08:00:00Z";
const OTHER: &str = "src/other.ts";

/// The record of a bring-back that left these files out.
fn keep(paths: &'static [&'static str]) -> impl Fn(&mut Value) + 'static {
    move |record| {
        let written = record["paths"].as_array_mut().expect("paths");
        written.retain(|path| !paths.iter().any(|kept| path == kept));
        record["kept"] = json!(paths);
    }
}

fn disc() -> Tree {
    p1().with(DISCOUNT, DISC)
}

/// The user's own file, which has svapna's lines in it too.
fn mine(tree: &Tree) -> Tree {
    tree.with(DISCOUNT, format!("// mine\n{DISC}"))
}

/// TK1 changed the prices and made a file, of which the user kept their own.
fn kept_disc(name: &str, u2: &Tree) -> Row {
    let row = Row::new(name, &p0(), &disc()).record(keep(&[DISCOUNT]));
    row.edit(|row| {
        row.commits[0].tree = mine(&p0());
        row.commits[1].tree = mine(&p1());
    })
    .user(u2)
}

fn many(count: usize) -> [Tree; 2] {
    [false, true].map(|new| {
        let text = |n: usize| {
            format!(
                "the {} text of file {n}\n",
                if new { "second" } else { "first" }
            )
        };
        (0..count).fold(Tree::default(), |tree, n| {
            tree.with(&format!("src/{n}.txt"), text(n))
        })
    })
}

/// One of the files is kept, and every other one is put back.
fn kept_of(name: &str, count: usize) -> Row {
    let [before, after] = many(count);
    let kept = "src/0.txt";
    let own = |tree: &Tree| tree.with(kept, "the user's own text\n");
    let row = Row::new(name, &before, &after).record(keep(&["src/0.txt"]));
    row.edit(|row| {
        row.commits[0].tree = own(&before);
        row.commits[1].tree = own(&after);
    })
    .user(&own(&before))
}

/// T-D2-80 b to k: a kept file says nothing for or against the task, and the rest is judged without it.
#[test]
fn t80_kept_files_are_left_out() {
    let (p0, p1, disc) = (p0(), p1(), disc());
    let line_4 = Tree::of(PRICE, price(H4[0], H6[1]));
    let both = |name: &str| Row::new(name, &p0, &disc).user(&p0).want(UNDONE);
    let second = p1.swap(PRICE, "EUR", "USD");
    judge(
        "d80",
        vec![
            kept_disc("b", &mine(&p0)).want(UNDONE),
            Row::new("c", &p0, &disc)
                .user(&p0.with(DISCOUNT, DISC))
                .want(OLD_LINES),
            kept_disc("d", &p1),
            kept_disc("e", &mine(&line_4)).want(OLD_LINES),
            kept_of("f", 101).want(UNDONE),
            kept_of("g", 102),
            kept_disc("h", &mine(&p0))
                .edit(|row| row.commits[0].tree = mine(&p1))
                .want(UNDONE),
            both("i"),
            both("j, another case").record(keep(&["SRC/price.ts"])),
            both("j, another file").record(keep(&[OTHER])),
            Row::new("k", &p0, &p1)
                .then(&p1, &second, LATER)
                .record(keep(&[PRICE]))
                .user(&p0)
                .want(UNDONE),
        ],
    );
}

/// T-D2-80 a: when every file was kept the task counts as looked at, and the user's repo isn't asked.
#[test]
fn t80_a_nothing_is_left() {
    let row = Row::new("a", &p0(), &p1()).user(&p0()).record(|record| {
        keep(&[PRICE])(record);
        record["nothingWritten"] = json!(true);
    });
    let bench = Bench::model("d80a", vec![row]);
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    assert_eq!(git.forms(), ["G1"]);
    let want = Found {
        by: NONE,
        looked: true,
        label: Some(NoSignal),
    };
    assert_eq!(bench.found(NOW, &looked), [[want]]);
}

/// T-D2-80: git is never asked about a kept file, and one record holds for every task it names.
#[test]
fn t80_two_tasks_in_one_record() {
    let made = p0().with(DISCOUNT, DISC);
    let row = Row::new("both", &p0(), &made).then(&made, &disc(), "2026-12-14T09:30:00Z");
    let row = row.record(|record| {
        keep(&[DISCOUNT])(record);
        record["taskIds"] = json!([Bench::task(0, 0), Bench::task(0, 1)]);
    });
    let row = row.edit(|row| {
        row.jobs[0].brought = None;
        row.job().brought = Some(("2026-12-14T09:30:05Z".to_owned(), 0));
        row.commits[0].tree = mine(&p0());
        row.commits[1].tree = mine(&p1());
    });
    let bench = Bench::model("d80two", vec![row.user(&p0())]);
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    let found = bench.found(NOW, &looked);
    let by: Vec<_> = found[0]
        .iter()
        .map(|found| (found.by, found.looked))
        .collect();
    assert_eq!(by, [(NONE, true), (UNDONE, true)]);
    let asked = git.asked.borrow();
    let since: Vec<&[String]> = asked
        .iter()
        .filter(|asked| asked.form == "G4")
        .map(|asked| &asked.with[2..])
        .collect();
    assert_eq!(since, [[PRICE]]);
}

/// TK2 put the old prices back in svapna's copy and made a file; the user kept `kept` of it, then committed the old prices.
fn later_kept(name: &str, kept: &'static [&'static str]) -> Row {
    let two = p0().with(OTHER, "other();\n");
    let row = Row::new(name, &p0(), &p1()).then(&p1(), &two, LATER);
    row.record(keep(kept)).user(&p0())
}

/// T-D2-81 a, b, c, f: a later task's change that never reached the user explains nothing of their commit.
#[test]
fn t81_a_later_task_whose_file_was_kept() {
    let with = |price: &Tree, orders: Tree| price.with(ORDER, &orders.0[ORDER]);
    let (before, after) = (with(&p0(), o0()), with(&p1(), o1()));
    let upsert = |tree: &Tree| tree.swap(ORDER, "db.insert", "db.upsert");
    let one_reached = Row::new("f", &before, &after)
        .then(&after, &upsert(&with(&p0(), o1())), LATER)
        .record(keep(&[PRICE]));
    judge(
        "d81",
        vec![
            later_kept("a", &[]),
            later_kept("b", &[PRICE]).want(UNDONE),
            later_kept("c", &[OTHER]),
            one_reached
                .user(&upsert(&after))
                .user(&upsert(&before))
                .want(UNDONE),
        ],
    );
}

/// T-D2-81 d, e: the same when the later task's change can't be read.
#[test]
fn t81_a_later_task_that_cannot_be_read() {
    for row in [
        later_kept("d", &[PRICE]).want(UNDONE),
        later_kept("e", &[OTHER]),
    ] {
        let bench = Bench::model("d81no", vec![row]);
        let later = bench.own[0][1][1].clone().expect("a commit");
        let git = Asking::new(bench.git()).failing(|_, asked| {
            let broken = GitError::Exit {
                code: Some(128),
                stderr_head: "fatal".to_owned(),
            };
            (asked.form == "G1" && asked.with[1] == later).then_some(Err(broken))
        });
        bench.check(&bench.look_with(&bench.facts(NOW), &git, &Never));
    }
}

/// T-D2-81: only what the earlier task lost to a Keep mine takes the question away.
#[test]
fn t81_the_question_about_both() {
    let first_kept = Row::new("the first", &p0(), &p1()).record(keep(&[PRICE]));
    let first_kept = first_kept.then(&p1(), &p0(), LATER);
    let rows = vec![
        later_kept("the later", &[PRICE]),
        first_kept.record(|_| ()),
        later_kept("neither", &[]),
    ];
    let bench = Bench::model("d81ask", rows);
    let looked = bench.look(NOW);
    for (n, asked) in [true, false, true].into_iter().enumerate() {
        let got = looked.questions.of(&bench.chats[n][0], 0, u64::MAX);
        let want = Question {
            earlier: Bench::task(n, 0),
            later: Some(Bench::task(n, 1)),
            why: Why::Overlap,
        };
        let want = if asked { vec![want] } else { Vec::new() };
        assert_eq!(got, want, "{}", bench.rows[n].name);
    }
}

const HASH: &str = "5d41402abc4b2a76b9719d911017c592aaaaaaaa";

/// A bring-back's records with every field issue 304 gave them.
fn new_record(what: &str) -> Value {
    let clash = json!({ "path": "src/a.ts", "kind": "changed", "mine": HASH, "theirs": null });
    let fields = match what {
        "B" => json!({
            "headCommit": HASH, "paths": ["src/b.ts"], "kept": ["src/a.ts", ".env", "gone.ts"],
            "keptHidden": [".env"], "keptDeleted": ["gone.ts"], "replaced": ["src/b.ts"],
            "backupDir": "C:\\backups\\files", "backupUntil": "2027-01-13T09:10:05Z", "base": HASH,
        }),
        "clash" => json!({ "reason": "clash", "clashes": [clash], "total": 3, "others": 2 }),
        "pathConflict" => json!({ "reason": "pathConflict", "paths": ["src/a.ts"] }),
        "S" => json!({
            "type": "bringBackStarted", "checkout": "C:\\work\\repo", "backup": "C:\\backups",
            "changes": [], "created": [], "headCommit": HASH, "keptCommit": HASH, "taskCommit": HASH,
            "kept": ["src/a.ts"], "keptHidden": [], "keptDeleted": [], "replaced": [],
            "nothingWritten": true,
            "choices": [{ "path": "src/a.ts", "keep": "mine", "mine": HASH, "theirs": null }],
        }),
        other => panic!("no record is called {other}"),
    };
    let kind = if matches!(what, "B" | "S") { "B" } else { "H" };
    let mut record = after_record(kind, &[TK1], "2026-12-14T09:10:05Z");
    for (name, value) in fields.as_object().expect("fields") {
        record[name] = value.clone();
    }
    record
}

/// TL with TK1 reviewed, pressed and these records after it: its label, and whether anything is asked.
fn read(what: &[&str]) -> (Option<Label>, usize) {
    let (pc, ch1, _) = Pc::tl("d82", "agent", "");
    pc.record(&ch1, after_record("R", &[TK1], "2026-12-14T09:10:00Z"));
    for what in what {
        pc.record(&ch1, new_record(what));
    }
    let facts = pc.facts(NOW);
    assert!(facts.chats.iter().all(|chat| chat.tasks.is_some()));
    let state = pc.nights.state();
    let looked = svapna_dream::look(
        &pc.reopened(),
        &state,
        &facts,
        &Model::default(),
        &*pc.clock,
        &Never,
    );
    let events = pc.night_with(&facts, &all_read(&facts), &looked.evidence);
    let asked = looked.questions.of(&ch1, 0, u64::MAX).len();
    (label_of(&events, TK1), asked)
}

/// T-D2-82 a to d, f: the new records are read, a hold isn't a bring-back, and a kept file isn't the answer Keep.
#[test]
fn t82_the_new_records() {
    for (row, records, want) in [
        ("a, f", &["B"][..], ReviewedClean),
        ("b", &["clash"], NoSignal),
        ("b, then brought back", &["clash", "S", "B"], ReviewedClean),
        ("c", &["pathConflict"], NoSignal),
        ("d", &["S"], NoSignal),
    ] {
        assert_eq!(read(records), (Some(want), 0), "row {row}");
    }
}

/// T-D2-82 e: svapna's note about the kept files is no message of the user, so nobody waits for it to be read.
#[test]
fn t82_the_note_is_not_the_users() {
    let (pc, ch1, _) = Pc::tl("d82note", "agent", "P");
    let said = pc.facts(NOW).chats[0].messages.clone();
    let last = pc.store.last_seq(&ch1).expect("last seq");
    let note = json!({ "type": "harnessNote", "taskId": TK1, "kind": "kept", "text": "[svapna harness note, not from the user]" });
    let seq = pc.append(&ch1, "2026-12-14T09:10:06Z", note);
    assert!(seq > last);
    let facts = pc.facts(NOW);
    assert_eq!(facts.chats[0].messages, said);
    let mut heard = all_read(&facts);
    heard.watermarks.insert(ch1.clone(), last);
    let events = finalize(
        &pc.nights.state(),
        &facts,
        &looked(TK1, NOW),
        &heard,
        &*pc.clock,
    );
    assert_eq!(label_of(&events, TK1), Some(PassedFirst));
    let user = pc.say(&ch1, "2026-12-14T09:11:00Z");
    assert!(user > last && time(NOW) > time(WC));
    let facts = pc.facts(NOW);
    let state = pc.nights.state();
    let events = finalize(&state, &facts, &looked(TK1, NOW), &heard, &*pc.clock);
    assert_eq!(
        label_of(&events, TK1),
        None,
        "the control: a message holds it"
    );
    assert!(facts.chats.iter().all(|chat| chat.project == Some(prj(PA))));
}
