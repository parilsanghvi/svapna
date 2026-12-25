//! The questions for Stage A: work changed by a later task, and work the user kept back (T-D2-51 to 54, and 41 a).

use svapna_dream::Label::{Corrected, NoSignal, PassedFirst};
use svapna_dream::{Question, Why, Words, finalize};

use crate::h::log_lines;
use crate::lab::chat;
use crate::rec::*;
use crate::repo::*;

const LATER: &str = "2026-12-15T08:00:00Z";

fn overlap(row: usize) -> Question {
    Question {
        earlier: Bench::task(row, 0),
        later: Some(Bench::task(row, 1)),
        why: Why::Overlap,
    }
}

fn info(tree: &Tree) -> Tree {
    tree.swap(ORDER, "log.warn", "log.info")
}

/// T-D2-51, 41 a: a later task of the project overlaps when it took out a line with text that the earlier one had put there.
#[test]
fn t51_when_a_later_task_overlaps() {
    let (o0, o1) = (o0(), o1());
    let line = "    log.warn(\"empty order\", order.id);\n";
    let other = |tree: &Tree| tree.with("src/other.ts", format!("start();\n{line}end();\n"));
    let row = |name: &str, two: &Tree, at: &str| Row::new(name, &o0, &o1).then(&o1, two, at);
    let spaced = o1.with(ORDER, order(&INS.replace('\n', "  \n")));
    let mut taken = Row::new("d", &o0, &o1).then(
        &other(&o1),
        &other(&o1).swap("src/other.ts", line, ""),
        LATER,
    );
    taken.commits[1].tree = other(&o1);
    let less = o0.swap(ORDER, "  validate(order);\n", "");
    let rows = vec![
        (row("a", &info(&o1), LATER), true),
        (
            row(
                "b",
                &o1.swap(ORDER, "    return;\n  }\n", "    return;\n  } // empty\n"),
                LATER,
            ),
            false,
        ),
        (
            row(
                "c",
                &o1.swap(ORDER, "return db.find(id);", "return db.get(id);"),
                LATER,
            ),
            false,
        ),
        (taken, false),
        (
            row(
                "e",
                &o1.swap(ORDER, line, &format!("{line}    count();\n")),
                LATER,
            ),
            false,
        ),
        (row("f", &spaced, LATER), false),
        (
            row("g", &info(&o1), LATER).edit(|row| row.job().chat = 1),
            true,
        ),
        (
            row("h", &info(&o1), LATER).edit(|row| (row.job().chat, row.job().project) = (1, 1)),
            false,
        ),
        (
            row("i", &info(&o1), LATER)
                .edit(|row| (row.job().how, row.job().brought) = ("discarded", None)),
            false,
        ),
        (row("j", &info(&o1), BEFORE_WC), true),
        (row("k", &info(&o1), WC), false),
        (
            row("l", &info(&o1), LATER).edit(|row| row.jobs[0].brought = None),
            true,
        ),
        (
            Row::new("m", &o0, &less).then(
                &less,
                &less.swap(ORDER, "db.insert", "db.upsert"),
                LATER,
            ),
            false,
        ),
        (
            Row::new("41 a", &p0(), &p1())
                .then(&p1(), &p0(), LATER)
                .user(&p0()),
            true,
        ),
    ];
    let (rows, want): (Vec<Row>, Vec<bool>) = rows.into_iter().unzip();
    let bench = Bench::model("d51", rows);
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    assert!(looked.evidence.undone.is_empty());
    for (n, (row, want)) in bench.rows.iter().zip(want).enumerate() {
        let all = bench.chats[n]
            .iter()
            .flat_map(|chat| looked.questions.of(chat, 0, u64::MAX));
        let all: Vec<Question> = all.collect();
        let want = if want { vec![overlap(n)] } else { Vec::new() };
        assert_eq!(all, want, "{}", row.name);
        if row.jobs[1].chat == 1 {
            let own = looked.questions.of(&bench.chats[n][0], 0, u64::MAX);
            assert!(
                own.is_empty(),
                "{}: it is asked where the later task was",
                row.name
            );
        }
    }
    let changes: Vec<Vec<String>> = {
        let asked = git.asked.borrow();
        asked
            .iter()
            .filter(|asked| asked.form == "G1")
            .map(|asked| asked.with.clone())
            .collect()
    };
    let mut once = changes.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), changes.len(), "no change is asked for twice");
}

/// T-D2-51: with no task to look at, G1 alone finds an overlap.
#[test]
fn t51_only_the_tasks_own_changes_are_read() {
    let row = Row::new("l", &o0(), &o1()).then(&o1(), &info(&o1()), LATER);
    let row = row.edit(|row| {
        for job in &mut row.jobs {
            job.brought = None;
        }
    });
    let bench = Bench::model("d51l", vec![row]);
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    assert_eq!(git.forms(), ["G1", "G1"]);
    assert_eq!(
        looked.questions.of(&bench.chats[0][0], 0, u64::MAX),
        [overlap(0)]
    );
}

/// T-D2-52: the question comes with the later task's part of the chat, and the user's words there correct the earlier task until it has its label.
#[test]
fn t52_from_question_to_answer() {
    let row = Row::new("a", &o0(), &o1()).then(&o1(), &info(&o1()), LATER);
    let bench = Bench::model("d52", vec![row]);
    let facts = bench.facts(NOW);
    let looked = bench.look_with(&facts, bench.git(), &Never);
    let tasks = facts.chats[0].tasks.as_ref().expect("tasks");
    let (first, last) = (tasks[1].first_seq, tasks[1].last_seq.expect("an end"));
    let ch1 = &bench.chats[0][0];
    let of = |from: u64, to: u64| looked.questions.of(ch1, from, to);
    assert_eq!(of(first, last), [overlap(0)]);
    assert_eq!(of(first - 1, first), [overlap(0)]);
    assert_eq!(of(last, last + 9), [overlap(0)]);
    assert_eq!(of(0, first - 1), []);
    assert_eq!(of(last + 1, last + 9), []);
    assert_eq!(looked.questions.of(&chat(crate::lab::CH3), first, last), []);
    let task = Bench::task(0, 0);
    let mut heard = all_read(&facts);
    let night = |heard: &svapna_dream::Heard, state: &svapna_dream::LedgerState| {
        finalize(state, &facts, &looked.evidence, heard, &*bench.pc.clock)
    };
    let silent = night(&heard, &bench.state);
    assert_eq!(label_of(&silent, &task), Some(PassedFirst));
    heard.words.push(Words {
        task: task.clone(),
        chat: ch1.clone(),
        message: first,
    });
    let spoken = night(&heard, &bench.state);
    assert_eq!(label_of(&spoken, &task), Some(Corrected));
    let want = format!("correction {} words", name_of_task(&task));
    assert_eq!(only_kind(&spoken, "correction"), [want]);
    bench.pc.nights.apply(&silent);
    let after = bench.pc.nights.state();
    assert_eq!(only_kind(&night(&heard, &after), "correction"), [""; 0]);
}

/// T-D2-53: a Keep asks about what the user writes from then on, until the window closes or the work is brought back after all.
#[test]
fn t53_kept_then_words() {
    let [kept, second] = ["2026-12-14T09:10:00Z", "2026-12-15T10:00:00Z"];
    for (name, records, asked) in [
        ("K", vec![("K", kept)], [false, true, true, false]),
        (
            "e",
            vec![("K", kept), ("R", second), ("B", second)],
            [false; 4],
        ),
        ("f", vec![("K", kept), ("R", second)], [false; 4]),
        (
            "g",
            vec![
                ("K", kept),
                ("R", second),
                ("B", second),
                ("K", "2026-12-15T11:00:00Z"),
            ],
            [false, false, true, false],
        ),
    ] {
        let pc = Pc::new(&format!("d53{name}"));
        let ch1 = pc.chat(crate::nodes::PA);
        pc.task(&ch1, crate::lab::TK1, STARTED, ENDED, "agent", "P");
        let ch2 = pc.chat(crate::nodes::PA);
        let times = [
            "2026-12-14T09:05:00Z",
            "2026-12-14T09:20:00Z",
            "2026-12-16T10:00:00Z",
            "2026-12-18T06:00:00Z",
        ];
        let said = times.map(|at| pc.say(&ch1, at));
        let more = pc.say(&ch1, "2026-12-18T06:01:00Z");
        for at in times {
            pc.say(&ch2, at);
        }
        for (what, at) in records {
            pc.record(&ch1, after_record(what, &[crate::lab::TK1], at));
        }
        pc.fillers(crate::nodes::PA, 0);
        let facts = pc.facts("2026-12-18T22:00:00Z");
        let state = pc.nights.state();
        let store = pc.reopened();
        let model = Model::default();
        let looked = svapna_dream::look(&store, &state, &facts, &model, &*pc.clock, &Never);
        let question = Question {
            earlier: crate::lab::TK1.to_owned(),
            later: None,
            why: Why::Kept,
        };
        let of = |chat, from, to| looked.questions.of(chat, from, to);
        for (seq, asked) in said.into_iter().zip(asked) {
            let want = if asked {
                vec![question.clone()]
            } else {
                Vec::new()
            };
            assert_eq!(of(&ch1, seq, seq), want, "{name}, message {seq}");
        }
        assert_eq!(of(&ch1, more, more), [], "{name}");
        let one = usize::from(asked.contains(&true));
        assert_eq!(
            of(&ch1, 0, u64::MAX).len(),
            one,
            "{name}: one for several messages"
        );
        assert_eq!(of(&ch2, 0, u64::MAX), [], "{name}");
        if name == "K" {
            let mut heard = all_read(&facts);
            let label = |heard: &svapna_dream::Heard| {
                label_of(
                    &finalize(&state, &facts, &looked.evidence, heard, &*pc.clock),
                    crate::lab::TK1,
                )
            };
            assert_eq!(label(&heard), Some(NoSignal));
            heard.words.push(Words {
                task: crate::lab::TK1.to_owned(),
                chat: ch1.clone(),
                message: said[1],
            });
            assert_eq!(label(&heard), Some(Corrected));
        }
    }
}

/// T-D2-54: twenty questions at most, newest first, and none whose answer would be dropped.
#[test]
fn t54_twenty_questions_at_most() {
    let line = |n: usize, new: bool| {
        format!(
            "the {} line of task {n}\n",
            if new { "second" } else { "first" }
        )
    };
    let tree = |done: usize| {
        let all: String = (0..28).map(|n| line(n, n < done)).collect();
        Tree::of("a.txt", all)
    };
    let end = |n: usize| format!("2026-12-14T09:{n:02}:00Z");
    let mut row = Row::new("a", &tree(0), &tree(1)).edit(|row| row.jobs[0].ended = end(0));
    for n in 1..27 {
        row = row.then(&tree(n), &tree(n + 1), &end(n));
    }
    let all: String = (0..28)
        .map(|n| format!("the third line of task {n}\n"))
        .collect();
    let mut row = row
        .then(&tree(27), &Tree::of("a.txt", all), LATER)
        .edit(|row| {
            for job in &mut row.jobs {
                job.brought = None;
            }
        });
    row.jobs[25].how = "abandoned";
    let mut bench = Bench::model("d54", vec![row]);
    let kept = after_record("K", &[&Bench::task(0, 3)], "2026-12-14T10:00:00Z");
    bench.pc.record(&bench.chats[0][0], kept);
    let facts = bench.facts(NOW);
    let heard = all_read(&facts);
    let mut state = svapna_dream::LedgerState::default();
    std::mem::swap(&mut state, &mut bench.state);
    // The last of the earlier tasks has its label.
    let found = finalize(
        &state,
        &facts,
        &looked(&Bench::task(0, 26), NOW),
        &heard,
        &*bench.pc.clock,
    );
    let mine = |change: &svapna_dream::Change| {
        let name = name_of_task(&Bench::task(0, 26));
        brief(std::slice::from_ref(change))[0]
            .split(' ')
            .any(|word| word == name)
    };
    let own: Vec<_> = found.into_iter().filter(mine).collect();
    bench.pc.nights.apply(&own);
    bench.state = bench.pc.nights.state();
    bench.state.days = state.days;
    assert_eq!(bench.state.labels.len(), 1);
    let looked = bench.look_with(&facts, bench.git(), &Never);
    let tasks = facts.chats[0].tasks.as_ref().expect("tasks");
    let ch1 = &bench.chats[0][0];
    let last = tasks[27].first_seq;
    let (questions, lines) = log_lines(|| looked.questions.of(ch1, last, last));
    assert_eq!(questions.len(), 20);
    // The Keep of the fourth task is newer than any end of a task.
    let mut want = vec![(Bench::task(0, 3), Why::Kept)];
    let overlapped = (6..25).rev().map(|n| (Bench::task(0, n), Why::Overlap));
    want.extend(overlapped);
    let got = questions.iter().map(|q| (q.earlier.clone(), q.why));
    assert_eq!(got.collect::<Vec<_>>(), want);
    assert!(lines.concat().contains("left_out=6"), "{lines:?}");
    assert_eq!(
        looked.questions.of(ch1, last, last),
        questions,
        "the same again"
    );
    assert_eq!(looked.questions.of(ch1, 9_000, 9_001), []);
}
