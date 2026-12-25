//! What a look may take, what a failing answer leaves, and when a look was made (T-D2-41 j to l, 45, 48, 49, 64, 75, 76 and 78).

use std::cell::Cell;
use std::time::Duration;

use serde_json::json;
use svapna_dream::Label::{Corrected, PassedFirst};
use svapna_dream::{Label, Looked, finalize};
use svapna_store::git::modes::GitError;
use svapna_store::git::run::Cancel;

use crate::h::log_lines;
use crate::lab::{MARK, time};
use crate::rec::*;
use crate::repo::*;

fn reverted(name: impl Into<String>) -> Row {
    Row::new(name, &p0(), &p1()).user(&p0())
}

fn broken() -> GitError {
    GitError::Exit {
        code: Some(128),
        stderr_head: format!("fatal: {MARK}"),
    }
}

fn labels(bench: &Bench, now: &str, looked: &Looked) -> Vec<Option<Label>> {
    let found = bench.found(now, looked);
    found.iter().flatten().map(|found| found.label).collect()
}

/// The later task undid the same lines, wrote `path` by its record, was brought back at `hour`, and can't be read.
fn unreadable_later(name: &str, path: &'static str, hour: &str) -> Bench {
    let row = reverted(name).edit(|row| {
        row.commits.pop();
    });
    let other = p1().with("src/other.ts", "other\n");
    let row = row.then(&p1(), &other, "2026-12-15T08:00:00Z");
    let row = row.record(move |record| record["paths"] = json!([path]));
    let at = format!("2026-12-15T{hour}:00:00Z");
    let row = row.edit(|row| row.job().brought = Some((at, 1)));
    let row = row.user(&p0());
    let is_reason = path == PRICE && hour == "09";
    Bench::model(name, vec![if is_reason { row } else { row.want(UNDONE) }])
}

fn check_unreadable(bench: &Bench) {
    let later = bench.own[0][1][1].clone().expect("a commit");
    let git = Asking::new(bench.git())
        .failing(|_, asked| (asked.form == "G1" && asked.with[1] == later).then(|| Err(broken())));
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    bench.check(&looked);
}

/// T-D2-41 j, k: a later task that can't be read may have undone the work itself, but only in a file it wrote.
#[test]
fn t41_a_later_task_that_cannot_be_read() {
    check_unreadable(&unreadable_later("d41j", PRICE, "09"));
    check_unreadable(&unreadable_later("d41k", "src/other.ts", "09"));
}

/// T-D2-41 l: the same, brought back only after the user's commit.
#[test]
fn t41_l_one_that_came_too_late() {
    check_unreadable(&unreadable_later("d41l", PRICE, "12"));
}

/// T-D2-48 a, b, c: 500 commits on the task's paths are read, 501 aren't, and those on other files don't count.
#[test]
fn t48_five_hundred_commits() {
    let filled = |name: &str, commits: usize, path: &str| {
        let mut row = Row::new(name, &p0(), &p1());
        for n in 0..commits {
            let old = p1().0.get(path).cloned().unwrap_or_default();
            let text = format!("{}// {n}\n", String::from_utf8(old).expect("text"));
            row = row.user_at("2026-12-15T10:00:00Z", &p1().with(path, text));
        }
        row.user_at("2026-12-15T11:00:00Z", &p0())
    };
    let rows = vec![
        filled("a", 498, PRICE).want(UNDONE),
        filled("b", 499, PRICE),
        filled("c", 600, "b.txt").want(UNDONE),
    ];
    judge("d48", rows);
}

/// T-D2-48 g, h, i, heavy: an answer of more than 16 MiB, text or `--text` of a picture, is no signal, and the next task is looked at.
#[test]
fn heavy_t48_too_much_text() {
    let line = "a line of a file that is much too long to be read\n";
    let much = line.repeat(17 * 1024 * 1024 / line.len() + 1);
    let mut picture = b"\x89PNG\r\n\x1a\n\0".to_vec();
    picture.extend_from_slice(much.as_bytes());
    let made = Tree::of("a.txt", "a\n");
    let disc = made.with(DISCOUNT, DISC);
    let rows = vec![
        Row::new("g", &p0(), &p1())
            .user(&p1().with(PRICE, &much))
            .user(&p0()),
        Row::new("h", &made, &disc).user(&made.with("b.txt", &much)),
        Row::new("i", &made, &disc).user(&made.with("b.png", &picture)),
        Row::new("control", &made, &disc)
            .user(&made.with("b.txt", line))
            .want(UNDONE),
        reverted("next").want(UNDONE),
    ];
    let bench = Bench::real("d48h", rows);
    let (looked, lines) = log_lines(|| bench.look(NOW));
    bench.check(&looked);
    assert!(lines.concat().contains("GitFailed: 3"), "{lines:?}");
}

/// T-D2-48 d, e, f, l, m: 100 paths and 8,192 bytes of names are asked about, one more of either isn't.
#[test]
fn t48_a_hundred_paths() {
    let word =
        |n: usize, new: bool| format!("the {} text of file {n}\n", if new { "new" } else { "old" });
    let text = |count: usize, new: bool, name: &dyn Fn(usize) -> String| {
        (0..count).fold(Tree::default(), |tree, n| tree.with(&name(n), word(n, new)))
    };
    let short = |n: usize| format!("src/{n}.txt");
    let long = |n: usize| format!("{n:0>124}.txt");
    let row = |name: &str, before: Tree, after: Tree| Row::new(name, &before, &after).user(&before);
    let binary = |count: usize| {
        let one = |new: bool| {
            let tree = Tree::of("a.txt", word(0, new));
            (1..count).fold(tree, |tree, n| {
                tree.with(&format!("{n}.png"), format!("\0{new}"))
            })
        };
        (one(false), one(true))
    };
    let (of_100, of_101) = (binary(100), binary(101));
    let rows = vec![
        row("d", text(100, false, &short), text(100, true, &short)).want(UNDONE),
        row("e", text(101, false, &short), text(101, true, &short)),
        row("f", text(64, false, &long), text(64, true, &long)).want(UNDONE),
        row(
            "f more",
            text(64, false, &long).with("x", "the old text of x\n"),
            text(64, true, &long).with("x", "the new text of x\n"),
        ),
        row("l", of_101.0, of_101.1),
        row("m", of_100.0, of_100.1).want(UNDONE),
    ];
    let bench = Bench::real("d48p", rows);
    let git = bench.guarded();
    let git = Asking::new(&git);
    bench.check(&bench.look_with(&bench.facts(NOW), &git, &Never));
    let all = ["G1", "G2", "G3", "G4"];
    let want = [&all[..], &all[..1], &all, &all[..1], &all[..1], &all].concat();
    assert_eq!(git.forms(), want);
    let asked = git.asked.borrow();
    let last = asked.last().expect("a question");
    assert_eq!(last.with[2..], ["a.txt"], "only the text file");
}

/// T-D2-48 g, h, j, k, 45: whichever question fails, hangs, answers too much or oddly, the task gets its records' label, and the next one is looked at.
#[test]
fn t48_a_failing_answer() {
    let made = Tree::of("a.txt", "a\n");
    let one = Row::new("fails", &made, &made.with(DISCOUNT, DISC)).user(&made);
    let bench = Bench::model("d48f", vec![one, reverted("next").want(UNDONE)]);
    let errors: [(&str, fn() -> GitError); 5] = [
        ("TimedOut: 1", || GitError::TimedOut),
        ("GitFailed: 1", broken),
        ("GitFailed: 1", || GitError::OutputTooLarge),
        ("OddAnswer: 1", || GitError::NotAllowed),
        ("BranchGone: 1", || GitError::NotAllowed),
    ];
    let facts = bench.facts(NOW);
    let all = bench.look_with(&facts, bench.git(), &Never);
    assert_eq!(all.evidence.undone.len(), 2, "the control");
    for form in ["G1", "G2", "G3", "G4", "G5"] {
        for (n, (why, error)) in errors.iter().enumerate() {
            let odd = |form: &str| match form {
                "G1" => b"no patch\n".to_vec(),
                "G2" => b"abc\n".to_vec(),
                _ => b"\0short 12\n".to_vec(),
            };
            let answer = |form: &str| match n {
                3 => Ok(Some(odd(form))),
                4 => Ok(None),
                _ => Err(error()),
            };
            let why = match (n, form) {
                (3, "G3") => continue,
                (4, "G3") => "NotBehind: 1",
                (4, "G2") => why,
                (4, _) => "OddAnswer: 1",
                _ => why,
            };
            let first = Cell::new(true);
            let git = Asking::new(bench.git()).failing(|_, asked| {
                let now = asked.form == form && first.get();
                first.set(first.get() && !now);
                now.then(|| answer(form))
            });
            let (looked, lines) = log_lines(|| bench.look_with(&facts, &git, &Never));
            let what = format!("{form} {why}");
            assert!(lines.concat().contains(why), "{what}: {lines:?}");
            assert!(!lines.concat().contains(MARK), "{what}: {lines:?}");
            bench.check(&looked);
        }
    }
}

/// T-D2-45: an answer that breaks off or doesn't fit its own numbers is no answer at all.
#[test]
fn t45_an_answer_that_does_not_fit() {
    let bench = Bench::model("d45o", vec![reverted("a")]);
    let facts = bench.facts(NOW);
    let secs = |at: &str| {
        let since = time(at).duration_since(std::time::UNIX_EPOCH);
        since.expect("after 1970").as_secs()
    };
    let entry = |id: &str, at: &str, from: &Tree, to: &Tree| {
        let first = format!("\0{id} {}\n\n", secs(at)).into_bytes();
        [first, patch(from, to, None)].concat()
    };
    let whole = |form: &str| {
        if form == "G1" {
            return patch(&p0(), &p1(), None);
        }
        let ids = &bench.ids[0];
        let newest = entry(&ids[2], &at_commit(2), &p1(), &p0());
        [newest, entry(&ids[1], U1, &p0(), &p1())].concat()
    };
    let says = |form: &str, answer: &[u8]| {
        let git = Asking::new(bench.git())
            .failing(|_, asked| (asked.form == form).then(|| Ok(Some(answer.to_vec()))));
        let (looked, lines) = log_lines(|| bench.look_with(&facts, &git, &Never));
        assert_eq!(looked.evidence.looked.len(), 1);
        (
            looked.evidence.undone.len(),
            lines.concat().contains("OddAnswer: 1"),
        )
    };
    for form in ["G1", "G4"] {
        let whole = whole(form);
        assert_eq!(says(form, &whole), (1, false), "{form}: the control");
        let text = String::from_utf8(whole.clone()).expect("text");
        for (from, to) in [
            ("@@ -4 +4 @@", "@@ -4,2 +4 @@"),
            ("@@ -4 +4 @@", "@@ -4 +4,2 @@"),
            ("@@ -4 +4 @@", "@@ -4,0 +4 @@"),
            ("@@ -4 +4 @@", "@@ -4,0 +4,2 @@"),
            ("@@ -4 +4 @@", "@@ -4,2 +4,0 @@"),
            ("@@ -4 +4 @@", "@@ -4 +4 @"),
            ("@@ -4 +4 @@", "@@ -4 +4,99999999999999999999 @@"),
            ("--- a/", "--- b/"),
            ("+++ b/src/price.ts", "+++ b/src/other.ts"),
            ("b/src/price.ts\n", "b/src/other.ts\n"),
            ("index 1..2\n", "index 1..2\nsimilarity index 90%\n"),
        ] {
            let odd = text.replacen(from, to, 1);
            assert_ne!(odd, text, "{from}");
            assert_eq!(says(form, odd.as_bytes()), (0, true), "{form}: {to}");
        }
        for cut in 1..whole.len() {
            let in_hunk = matches!(whole[cut], b'-' | b'+') && !whole[cut..].starts_with(b"--- a");
            if whole[cut - 1] != b'\n' || (in_hunk && !whole[cut..].starts_with(b"+++ b")) {
                assert_eq!(says(form, &whole[..cut]), (0, true), "{form} cut at {cut}");
            }
        }
    }
    let id = &bench.ids[0][2];
    let whole = String::from_utf8(whole("G4")).expect("text");
    for (from, to) in [
        (id.clone(), id[1..].to_owned()),
        (id.clone(), id.to_uppercase().replace('0', "A")),
        (format!("{id} "), format!("{id}  ")),
        (format!("{id} 1"), format!("{id} -1")),
        (format!("\0{id}"), format!("\n{id}")),
    ] {
        let odd = whole.replacen(&from, &to, 1);
        assert_eq!(says("G4", odd.as_bytes()), (0, true), "{to:?}");
    }
}

/// Ten tasks ended on these days of December, in projects not worked on since, each with a question that takes 9 seconds.
fn slow(label: &str, ended: &[u32]) -> Bench {
    let row = |day: &u32| {
        let at = |hour: &str| format!("2026-12-{day:02}T{hour}:00:00Z");
        reverted(day.to_string()).want(UNDONE).edit(|row| {
            row.busy = false;
            row.jobs[0].ended = at("09");
            row.jobs[0].brought = Some((at("09"), 0));
            row.commits[1].at = [at("10"), at("10")];
            row.commits[2].at = [at("11"), at("11")];
        })
    };
    Bench::model(label, ended.iter().map(row).collect())
}

/// The days whose task was looked at, in the order of its first question.
fn order(bench: &Bench, git: &Asking<'_>) -> Vec<String> {
    let asked = git.asked.borrow();
    let firsts = asked.iter().filter(|asked| asked.form == "G1");
    let row = |id: &String| {
        let own = |own: &Vec<[Option<String>; 2]>| own[0][1].as_ref() == Some(id);
        bench.own.iter().position(own).expect("a row")
    };
    firsts
        .map(|asked| bench.rows[row(&asked.with[1])].name.clone())
        .collect()
}

/// T-D2-49: closed windows first, then the oldest, and at five minutes the rest waits for the next night.
#[test]
fn t49_five_minutes_for_the_run() {
    const LATE: &str = "2026-12-22T22:00:00Z";
    let bench = slow("d49", &[13, 6, 16, 10, 5, 12, 15, 7, 11, 14]);
    let clock = bench.pc.clock.clone();
    let git = Asking::new(bench.git())
        .failing(|_, asked| {
            (asked.limit < Duration::from_secs(9)).then_some(Err(GitError::TimedOut))
        })
        .after(|asked| clock.forward(asked.limit.min(Duration::from_secs(9))));
    let looked = bench.look_with(&bench.facts(LATE), &git, &Never);
    assert_eq!(
        order(&bench, &git),
        ["5", "6", "7", "10", "11", "12", "13", "14", "15"]
    );
    let spent = |at: &str| {
        let row = bench
            .rows
            .iter()
            .position(|row| row.name == at)
            .expect("a row");
        let at = looked.evidence.looked.get(&Bench::task(row, 0));
        at.map(|at| at.duration_since(time(LATE)).expect("later").as_secs())
    };
    let times = ["5", "6", "7", "10", "14", "15", "16"].map(spent);
    let some = [0, 36, 72, 108, 252].map(Some);
    assert_eq!(times[..5], some);
    assert_eq!(
        times[5..],
        [None, None],
        "cut in the middle, and never begun"
    );
    let asked = git.asked.borrow();
    let limits: Vec<u64> = asked.iter().map(|asked| asked.limit.as_secs()).collect();
    assert_eq!(limits.len(), 34);
    assert_eq!(
        (limits[32], limits[33]),
        (10, 3),
        "what was left of the run"
    );
    let found = bench.found(LATE, &looked);
    for (row, found) in bench.rows.iter().zip(found) {
        let day: u32 = row.name.parse().expect("a day");
        let label = (day < 8).then_some(Corrected);
        assert_eq!(
            (found[0].by, found[0].label),
            (if day < 15 { UNDONE } else { NONE }, label),
            "{day}"
        );
    }
}

/// T-D2-49: a closed task that wasn't reached has no label until the night that reaches it.
#[test]
fn t49_a_closed_task_not_reached() {
    let bench = slow("d49n", &[1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let clock = bench.pc.clock.clone();
    let slowly = |now: &str| {
        let git = Asking::new(bench.git()).after(|_| clock.forward(Duration::from_secs(9)));
        bench.look_with(&bench.facts(now), &git, &Never)
    };
    let (first, second) = ("2026-12-25T22:00:00Z", "2026-12-26T22:00:00Z");
    let looked = slowly(first);
    let mut want = vec![Some(Corrected); 8];
    want.push(None);
    assert_eq!(labels(&bench, first, &looked), want);
    let mut bench = bench;
    let facts = bench.facts(first);
    let night = finalize(
        &bench.state,
        &facts,
        &looked.evidence,
        &all_read(&facts),
        &*bench.pc.clock,
    );
    bench.pc.nights.apply(&night);
    bench.state = bench.pc.nights.state();
    let git = Asking::new(bench.git());
    let looked = bench.look_with(&bench.facts(second), &git, &Never);
    assert_eq!(order(&bench, &git), ["9"]);
    assert_eq!(labels(&bench, second, &looked)[8], Some(Corrected));
}

/// Cancelled once told so.
#[derive(Debug, Default)]
struct Stop(Cell<bool>);

impl Cancel for Stop {
    fn is_cancelled(&self) -> bool {
        self.0.get()
    }
}

/// T-D2-49, 63: after a cancel, whole tasks count and the one it fell in doesn't, whether git's answer was still whole or not.
#[test]
fn t49_cancelled_in_the_middle() {
    let rows = ["one", "two", "three"].map(|name| reverted(name).want(UNDONE));
    let bench = Bench::model("d49c", rows.into());
    let facts = bench.facts(NOW);
    for (at, cut) in (0..12).flat_map(|at| [(at, true), (at, false)]) {
        let stop = Stop::default();
        let git = Asking::new(bench.git())
            .failing(|n, _| (cut && n == at).then_some(Err(GitError::Cancelled)))
            .after(|_| ());
        let asked = Cell::new(0);
        let git = git.after(|_| {
            stop.0.set(stop.0.get() || asked.get() == at);
            asked.set(asked.get() + 1);
        });
        let looked = bench.look_with(&facts, &git, &stop);
        // A fourth answer that is whole ends its task.
        let done = if !cut && at % 4 == 3 {
            at / 4 + 1
        } else {
            at / 4
        };
        assert_eq!(looked.evidence.looked.len(), done, "at {at}, cut: {cut}");
        assert_eq!(looked.evidence.undone.len(), done, "at {at}, cut: {cut}");
        assert_eq!(git.forms().len(), at + 1);
        let want: Vec<_> = (0..3).map(|n| (n < done).then_some(Corrected)).collect();
        assert_eq!(labels(&bench, NOW, &looked), want, "at {at}, cut: {cut}");
    }
}

/// T-D2-49 (N14): a question that takes its own ten seconds is no signal, one cut by the end of the run leaves the task waiting.
#[test]
fn t49_whose_time_ran_out() {
    let bench = Bench::model("d49t", vec![reverted("a")]);
    for (before, left, counts) in [
        (0, 10, true),
        (290, 10, true),
        (291, 9, false),
        (299, 1, false),
    ] {
        let clock = bench.pc.clock.clone();
        let git = Asking::new(bench.git())
            .failing(|n, _| (n == 1).then_some(Err(GitError::TimedOut)))
            .after(|asked| {
                if asked.form == "G1" {
                    clock.forward(Duration::from_secs(before));
                }
            });
        let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
        assert_eq!(git.asked.borrow()[1].limit, Duration::from_secs(left));
        assert_eq!(
            looked.evidence.looked.len(),
            usize::from(counts),
            "{before}"
        );
        let label = counts.then_some(PassedFirst);
        assert_eq!(labels(&bench, NOW, &looked), [label], "{before}");
    }
    let clock = bench.pc.clock.clone();
    let git = Asking::new(bench.git()).after(|_| clock.forward(Duration::from_secs(300)));
    let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
    assert_eq!((git.forms().len(), looked.evidence.looked.len()), (1, 0));
}

/// T-D2-75: without a git that can be used the tasks wait, two weeks at most; one that is back finds what there is.
#[test]
fn t75_git_is_missing() {
    let mut plain = reverted("no commit");
    (plain.jobs[0].how, plain.jobs[0].brought) = ("agent0", None);
    let rows = vec![
        reverted("a").want(UNDONE),
        reverted("b").want(UNDONE),
        plain,
    ];
    let bench = Bench::model("d75", rows);
    for (is_missing, name) in [(true, "missing"), (false, "too old")] {
        let gone = |_: usize, _: &Asked| {
            Some(Err(if is_missing {
                GitError::NotFound
            } else {
                GitError::TooOld
            }))
        };
        for (now, waits) in [(NOW, true), (BEFORE_WAITED, true), (WAITED, false)] {
            let git = Asking::new(bench.git()).failing(gone);
            let facts = bench.facts(now);
            let (looked, lines) = log_lines(|| bench.look_with(&facts, &git, &Never));
            assert!(
                lines.concat().contains("GitMissing: 2"),
                "{name}: {lines:?}"
            );
            assert!(looked.evidence.undone.is_empty());
            assert_eq!(
                looked.evidence.looked.len(),
                if waits { 0 } else { 2 },
                "{name}, {now}"
            );
            let brought = (!waits).then_some(PassedFirst);
            let found = labels(&bench, now, &looked);
            assert_eq!(found[..2], [brought, brought], "{name}, {now}");
            assert!(found[2].is_some(), "it needs no look");
        }
    }
    let back = "2026-12-20T22:00:00Z";
    let looked = bench.look_with(&bench.facts(back), bench.git(), &Never);
    assert_eq!(labels(&bench, back, &looked)[..2], [Some(Corrected); 2]);
}

/// T-D2-76: a look counts from its first question, so one begun before the window closed settles nothing.
#[test]
fn t76_the_time_of_a_look() {
    let bench = Bench::model("d76", vec![reverted("a")]);
    let clock = bench.pc.clock.clone();
    for (begun, label) in [("2026-12-17T18:29:58Z", None), (WC, Some(Corrected))] {
        let git = Asking::new(bench.git()).after(|_| clock.forward(Duration::from_secs(1)));
        let looked = bench.look_with(&bench.facts(begun), &git, &Never);
        assert_eq!(git.forms().len(), 4);
        let at = looked.evidence.looked[&Bench::task(0, 0)];
        assert_eq!(at, time(begun));
        // Read again after the look: only the moment of the look holds the label back.
        assert_eq!(labels(&bench, NOW, &looked), [label], "{begun}");
    }
}

/// T-D2-78: evidence that is whole stays, whatever fails after it.
#[test]
fn t78_what_was_found_stays() {
    let at = |four: &str, six: &str| Tree::of(PRICE, price(four, six));
    let both = p1().with(DISCOUNT, DISC);
    let fourth = at(H4[0], H6[1]).with(DISCOUNT, DISC);
    let made = Tree::of("a.txt", "a\n");
    let rows = vec![
        Row::new("a", &p0(), &both)
            .user(&fourth)
            .user(&p0())
            .want(OLD_LINES),
        Row::new("b", &p0(), &both).user(&p0()).want(OLD_LINES),
        Row::new("c", &made, &made.with(DISCOUNT, DISC)).user(&made),
    ];
    let bench = Bench::model("d78", rows);
    for error in [|| GitError::OutputTooLarge, broken, || GitError::TimedOut] {
        let git =
            Asking::new(bench.git()).failing(|_, asked| (asked.form == "G5").then(|| Err(error())));
        let looked = bench.look_with(&bench.facts(NOW), &git, &Never);
        bench.check(&looked);
        assert!(git.forms().contains(&"G5"), "the control");
    }
}

/// T-D2-64: one line for the run, with counts and reasons and nothing of the user's.
#[test]
fn t64_one_line_of_diagnostics() {
    let fourth = Tree::of(PRICE, price(H4[0], H6[1]));
    let made = Tree::of("a.txt", "a\n");
    let disc = made.with(DISCOUNT, DISC);
    let many = |new: bool| {
        (0..101).fold(Tree::default(), |tree, n| {
            tree.with(&format!("{n}.txt"), format!("{new} text {n}\n"))
        })
    };
    let rows = vec![
        reverted("26 a"),
        Row::new("27 a", &p0(), &p1()).user(&fourth),
        Row::new("28 b", &made, &disc).user(&made.with("src/pricing/discount.ts", DISC)),
        reverted("39 a")
            .user(&p0())
            .edit(|row| row.commits[3].from = None),
        reverted("39 d").record(|record| record["branch"] = json!(format!("{MARK}-gone"))),
        Row::new("48 e", &many(false), &many(true)).user(&many(false)),
    ];
    let bench = Bench::model("d64", rows);
    let facts = bench.facts(NOW);
    let (_, lines) = log_lines(|| bench.look_with(&facts, bench.git(), &Never));
    let [line] = &lines[..] else {
        panic!("one line for a look: {lines:?}");
    };
    for part in [
        "looked=6",
        "undone=1",
        "old_lines=1",
        "questions=0",
        "NotBehind: 1",
        "BranchGone: 1",
        "TooManyPaths: 1",
    ] {
        assert!(line.contains(part), "{part}: {line}");
    }
    let task = Bench::task(0, 0);
    let branch = Bench::branch(0);
    for never in [
        MARK,
        "src/",
        ".ts",
        &task,
        &branch,
        "sum",
        bench.ids[0][0].as_str(),
    ] {
        assert!(!line.contains(never), "{never}: {line}");
    }
}
