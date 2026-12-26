//! Model calls, and whether the dream's memory was there when a task went wrong (T-D8-18, 19).

use serde_json::json;

use crate::led::{Led, PNPM};
use crate::nodes::PA;

const PLAIN: &str = "before 30 of 30 (100%), after 20 of 20 (100%), drop 0.0";

#[test]
fn t18_the_median() {
    let rows: [(&[u64], &str); 6] = [
        (&[3, 1, 2], "2 after (3 tasks)"),
        (&[4, 1, 3, 2], "2.5 after (4 tasks)"),
        (&[7, 9], "8 after (2 tasks)"),
        (&[0, 0, 5], "0 after (3 tasks)"),
        (&[], "unknown after (0 tasks)"),
        (&[7; 20], "7 after (20 tasks)"),
    ];
    for (calls, wanted) in rows {
        let mut led = Led::ser("P*30 |D| P*20");
        led.change_after(1..21, |task| task.calls = None);
        for (n, calls) in calls.iter().enumerate() {
            led.after(20 - n).calls = Some(*calls);
        }
        let line = format!("    model calls: 10 before (30 tasks), {wanted}");
        let block = led.report(wanted).block(1);
        assert_eq!([&block[1], &block[4]], [&line, &line], "{calls:?}");
    }
}

/// T-D8-18: each rate has the calls of its own window, and more calls alone say nothing.
#[test]
fn t18_calls_never_fire() {
    let mut led = Led::ser("(Pn)*30 |D| (Pn)*20");
    for (n, task) in led.tasks.iter_mut().enumerate() {
        task.calls = Some(if n % 2 == 0 { 10 } else { 40 });
    }
    let block = led.report("own window").block(1);
    assert_eq!(
        block[1],
        "    model calls: 10 before (30 tasks), 10 after (20 tasks)"
    );
    assert_eq!(
        block[4],
        "    model calls: 25 before (30 tasks), 25 after (20 tasks)"
    );

    let mut led = Led::ser("P*30 |D| P*20");
    led.change_after(1..21, |task| task.calls = Some(100));
    let said = led.report("more calls");
    assert_eq!(said.rates(1), [PLAIN, PLAIN]);
    assert_eq!(said.drops().0, "0 of 1");
    for text in ["P*30 |D| P*19", "P*30 |D| P*9 |U| P*11"] {
        let said = Led::ser(text).report(text);
        assert!(!said.text.contains("model calls"), "{text}: {}", said.text);
    }
}

/// The places, from 1 on, of the tasks that had the dream's memory in T-D8-19 a.
pub const THERE: [usize; 11] = [1, 2, 4, 5, 8, 9, 11, 13, 15, 16, 18];
pub const TWENTY: &str = "PRPRC PPRRP RPCPR PPRPP";

type Give = fn(&mut crate::led::Task);

#[test]
fn t19_was_it_there_when_it_went_wrong() {
    let there = [
        "in 9 of 9 tasks that went wrong, in 2 of 11 others",
        "in 2 of 2 tasks that went wrong, in 9 of 18 others",
    ];
    let not = [
        "in 0 of 9 tasks that went wrong, in 0 of 11 others",
        "in 0 of 2 tasks that went wrong, in 0 of 18 others",
    ];
    let rows: [(&str, &str, Give, [&str; 2]); 8] = [
        ("a", "D", |task| task.shown = vec![PNPM], there),
        ("b, opened", "D", |task| task.opened = vec![PNPM], there),
        ("b, declared", "D", |task| task.declared = vec![PNPM], there),
        ("c", "D", |task| task.shown = vec!["cmmt0001"], not),
        ("c2", "D", |task| task.opened = vec!["rtpf0001"], not),
        ("d", "D user", |task| task.shown = vec![PNPM], there),
        (
            "e",
            "D",
            |task| {
                task.shown = vec!["rtpf0001", PNPM];
                task.opened = vec![PNPM];
                task.declared = vec![PNPM];
            },
            there,
        ),
        ("nobody", "D", |_| {}, not),
    ];
    for (row, dream, give, wanted) in rows {
        let mut led = Led::ser(&format!("P*30 |{dream}| {TWENTY}"));
        let own = led.dreams[0].scopes.values_mut().next().expect("a scope");
        *own = json!({"promoted": [PNPM], "benched": ["cmmt0001"], "moved": ["rtpf0001"]});
        for n in THERE {
            give(led.after(n));
        }
        let block = led.report(row).block(1);
        let lines = wanted.map(|line| format!("    its memories: {line}"));
        assert_eq!([&block[2], &block[5]], [&lines[0], &lines[1]], "{row}");

        let gone = json!({ PA: {"deleted": [PNPM]} });
        let at = led.last_run();
        led.dream(at, "D none").scopes = serde_json::from_value(gone).expect("lists");
        assert_eq!(
            led.report("deleted").block(1),
            block,
            "{row}: deleted since"
        );
    }
}
