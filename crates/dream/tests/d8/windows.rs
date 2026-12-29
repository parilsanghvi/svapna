//! When a window is full, what lies in it, what cuts it short, and that it is looked at once (T-D8-12 to 15).

use crate::led::{HYDROGEN, Led, On, Report, When, night, utc};
use crate::nodes::{PA, PB};

const FULL: &str = "before 30 of 30 (100%), after 20 of 20 (100%), drop 0.0";
const DAY: u64 = 86_400;

/// Leaves the label of the task away that is the `n`-th of all, from 1 on.
fn without_label(led: &mut Led, n: usize) {
    led.tasks[n - 1].labelled = When::Never;
}

#[test]
fn t12_when_a_window_is_full() {
    let rows: [(&str, &str, Option<usize>, &str); 9] = [
        (
            "a",
            "P*30 |D| P*19",
            None,
            "not full: before 30 of 30, after 19 of 20",
        ),
        ("b", "P*30 |D| P*20", None, FULL),
        ("c", "P*30 |D| P*20 F", None, FULL),
        (
            "d",
            "P*29 |D| P*20",
            None,
            "not full: before 29 of 30, after 20 of 20",
        ),
        ("e", "F P*30 |D| P*20", None, FULL),
        (
            "f",
            "P*30 |D| P*21",
            Some(35),
            "not full: before 30 of 30, after 20 of 20, 1 without a final label",
        ),
        (
            "g",
            "P*30 |D| P*20",
            Some(35),
            "not full: before 30 of 30, after 19 of 20, 1 without a final label",
        ),
        ("h", "P*30 |D| P*21", Some(51), FULL),
        (
            "i",
            "P*31 |D| P*20",
            Some(29),
            "not full: before 30 of 30, after 20 of 20, 1 without a final label",
        ),
    ];
    for (row, tasks, waits, line) in rows {
        let mut led = Led::ser(tasks);
        if let Some(n) = waits {
            without_label(&mut led, n);
        }
        assert_eq!(led.report(row).rates(1), [line, line], "{row}");
    }
    let said = Led::ser("P*30 aadd |D| (Pn)*20").report("j");
    assert_eq!(said.rates(1), [FULL, FULL], "j");
    let said = Led::ser("(Pn)*20 |D| (Pn)*12").report("k");
    let line = "not full: before 20 of 30, after 12 of 20";
    assert_eq!(said.rates(1), [line, FULL], "k");
}

/// T-D8-12: the tasks count in the order they started, whatever the order of their labels, and by id within a second.
#[test]
fn t12_the_order_is_that_of_their_starts() {
    let plain = Led::ser("P*30 |D| F P*19 F");
    let line = "before 30 of 30 (100%), after 19 of 20 (95%), drop 5.0";
    assert_eq!(plain.report("plain").rates(1)[0], line);
    let mut late = plain.clone();
    let last = plain.last_run();
    for (n, task) in late.tasks.iter_mut().enumerate() {
        let back = u64::try_from(50 - n.min(50)).expect("small");
        task.labelled = When::At(last + back * 60);
    }
    assert_eq!(late.report("late").rates(1)[0], line);
    // The 20th and the 21st start in the same second: the smaller id comes first.
    for (letters, line) in [("PF", FULL), ("FP", line)] {
        let mut same = Led::ser(&format!("P*30 |D| P*19 {letters}"));
        same.after(21).started = same.after(20).started;
        assert_eq!(same.report(letters).rates(1)[0], line, "{letters}");
    }
}

/// T-D8-13: PA `P*30`, a dream, `P*20`; PB `n*30` and `n*20` at the same times.
fn two_projects(dream: &str) -> Led {
    Led::ser(&format!("P*30 |{dream}| P*20")).and("PB", "n*50")
}

#[test]
fn t13_in_which_projects() {
    let said = two_projects("D").report("a");
    assert_eq!(
        (said.dreams(), said.rates(1)),
        (1, [FULL, FULL].map(str::to_owned))
    );
    assert!(
        said.text
            .contains(&format!(" project {PA}\n  passed the first time: before"))
    );

    let said = two_projects("D user").report("b");
    assert_eq!(said.dreams(), 2, "b");
    assert_eq!(said.rates(1), [FULL, FULL], "b, PA");
    assert_eq!(said.rates(2), ["no tests to compare", FULL], "b, PB");
    let blocks: Vec<&str> = said
        .text
        .split("\n\n")
        .filter(|b| b.starts_with("dream "))
        .collect();
    let project = |n: usize| blocks[n].lines().next().expect("a line").rsplit(' ').next();
    assert_eq!([project(0), project(1)], [Some(PA), Some(PB)], "b");

    let mut led = two_projects("D");
    let lists = serde_json::json!({"benched": ["cmmt0001"], "moved": ["rtpf0001"], "deleted": ["fade0001"]});
    led.dreams[0].scopes.insert(PB.to_owned(), lists);
    let said = led.report("c");
    assert_eq!((said.dreams(), said.rates(1)[0].as_str()), (1, FULL), "c");

    for list in [
        "benched", "hidden", "returned", "moved", "indexed", "deleted",
    ] {
        let mut led = two_projects("D none");
        let lists = serde_json::json!({ list: ["cmmt0001"] });
        led.dreams[0].scopes.insert(PA.to_owned(), lists);
        let said = led.report(list);
        assert_eq!(said.dreams(), 0, "d, {list}");
        let first = "dreams that changed memory: 1, that promoted something: 0; ";
        assert!(said.text.starts_with(first), "d, {list}");
    }
    let said = two_projects("D none").report("only evidence");
    assert_eq!(said.dreams(), 0, "d");
    assert!(
        said.text
            .starts_with("dreams that changed memory: 1, that promoted something: 0; ")
    );
}

/// T-D8-13 e to g: a task lies after a dream by the memory it started on, not by the clock.
#[test]
fn t13_which_tasks() {
    let mut led = Led::ser("P*29 F |D| P*20");
    // It opened before the dream and was seen as ended the night after it.
    led.tasks[29].seen = When::At(night(7));
    let line = "before 29 of 30 (97%), after 20 of 20 (100%), drop -3.3";
    assert_eq!(led.report("e").rates(1)[0], line, "e");

    let mut led = Led::ser("P*30 |D| F P*19");
    led.after(1).on = On::Dream(0);
    led.tasks[30].started = night(6) - 3600;
    led.tasks[30].seen = When::At(night(7));
    let line = "before 30 of 30 (100%), after 19 of 20 (95%), drop 5.0";
    assert_eq!(led.report("f").rates(1)[0], line, "f");

    let mut led = Led::ser("P*30 |D| P*10 F*5 P*10");
    let mut unknown = led.clone();
    unknown.change_after(11..16, |task| task.on = On::Unknown);
    assert_eq!(unknown.report("g").rates(1)[0], FULL, "g");
    led.change_after(11..16, |task| task.on = On::None);
    let line = "before 25 of 30 (83%), after 20 of 20 (100%), drop -16.7";
    assert_eq!(led.report("the control").rates(1)[0], line, "g with null");
}

fn cut(n: usize, by: &str) -> String {
    format!("cut short at {n} of 20 by {by}")
}

#[test]
fn t14_cut_short_and_by_what() {
    let rows = [
        ("a", "|D| P*12 |D| P*20", cut(12, "another dream")),
        ("b", "|D| P*19 |D| P*20", cut(19, "another dream")),
        ("c", "|D| P*20 |D| P*20", FULL.to_owned()),
        ("d", "|D| P*12 |D user| P*8", cut(12, "another dream")),
        ("e", "|D| P*12 |D PB| P*8", FULL.to_owned()),
        ("e2", "|D| P*12 |D none| P*8", FULL.to_owned()),
        ("f", "|D| P*12 |D none logic2| P*8", cut(12, "new logic")),
        ("g", "|D| P*12 |D logic2| P*20", cut(12, "another dream")),
        ("j", "|D| P*9 |U| P*11", cut(9, "the user")),
        ("j2", "|D| P*9 |U user| P*11", cut(9, "the user")),
        ("k", "|D| P*9 |U PB| P*11", FULL.to_owned()),
        ("l", "|D| P*9 |U| P*3 |D| P*8", cut(9, "the user")),
        ("m", "|D| P*20 |U| P*5", FULL.to_owned()),
    ];
    for (row, then, line) in rows {
        let said = Led::ser(&format!("P*30 {then}")).report(row);
        assert_eq!(said.rates(1), [line.clone(), line], "{row}");
        let block = said.block(1).join("\n");
        if block.contains("cut short") {
            let has_more = ["%", "drop", "fired", "model calls", "its memories"];
            let more = has_more.iter().find(|word| block.contains(**word));
            assert_eq!(more, None, "{row}: a cut window says no more");
        }
    }
    let said = Led::ser("P*30 |D| P*12 |D| P*20").report("a");
    assert_eq!(said.rates(2), [FULL, FULL], "a, the second dream");
    let said = Led::ser("P*30 |D| (Pn)*6 |D| P*8").report("n");
    assert_eq!(
        said.rates(1),
        [cut(6, "another dream"), cut(12, "another dream")]
    );
}

/// T-D8-14 h to i: another model, prompt or thinking level.
#[test]
fn t14_cut_short_by_another_setting() {
    type Set = fn(&mut crate::led::Task);
    let hydrogen: Set = |task| task.model = HYDROGEN;
    let rows: [(&str, usize, usize, Set, String); 7] = [
        ("h", 20, 8, hydrogen, cut(7, "another model")),
        (
            "h2",
            20,
            8,
            |task| task.prompt = 7,
            cut(7, "another system prompt"),
        ),
        (
            "h3",
            20,
            8,
            |task| task.thinking = Some("low"),
            cut(7, "another thinking level"),
        ),
        (
            "h3, null",
            20,
            8,
            |task| task.thinking = None,
            cut(7, "another thinking level"),
        ),
        (
            "h4",
            20,
            8,
            |task| (task.model, task.prompt, task.thinking) = (HYDROGEN, 7, None),
            cut(7, "another model"),
        ),
        (
            "h5",
            25,
            21,
            |task| task.thinking = Some("low"),
            FULL.to_owned(),
        ),
        ("i", 20, 1, hydrogen, cut(0, "another model")),
    ];
    for (row, tasks, from, set, line) in rows {
        let mut led = Led::ser(&format!("P*30 |D| P*{tasks}"));
        led.change_after(from..tasks + 1, set);
        assert_eq!(led.report(row).rates(1), [line.clone(), line], "{row}");
    }
    let mut led = Led::ser("P*30 |D| P*20");
    for task in &mut led.tasks[..15] {
        (task.model, task.prompt, task.thinking) = (HYDROGEN, 5, None);
    }
    assert_eq!(led.report("inside the 30").rates(1), [FULL, FULL]);
}

/// T-D8-14: a task from before the cut keeps the window open until it has its label.
#[test]
fn t14_a_cut_waits_for_the_labels_before_it() {
    let mut led = Led::ser("P*30 |D| P*12 |D| P*5");
    without_label(&mut led, 35);
    let line = "not full: before 30 of 30, after 11 of 20, 1 without a final label";
    assert_eq!(led.report("waits").rates(1), [line, line]);
    let later = led.last_run() + DAY;
    led.tasks[34].labelled = When::At(later);
    let line = cut(12, "another dream");
    assert_eq!(led.report("has it").rates(1), [line.clone(), line]);
}

/// T-D8-14: the sums name each reason with its number, in the order of WO3.
#[test]
fn t14_the_reasons_in_all() {
    let mut led = Led::ser(
        "P*30 |D| P*3 |D| P*5 |D| P*5 |U| P*5 |D| P*5 |D none logic2| P*5 |D logic2| P*20",
    );
    led.nightly = true;
    let from = led.dreams[5].at + DAY;
    for task in led.tasks.iter_mut().filter(|task| task.started > from) {
        task.model = HYDROGEN;
    }
    let said = led.report("reasons");
    let lines: Vec<String> = (1..=5).map(|n| said.rates(n)[0].clone()).collect();
    let wanted = [
        cut(3, "another dream"),
        cut(5, "another dream"),
        cut(5, "the user"),
        cut(5, "new logic"),
        cut(5, "another model"),
    ];
    assert_eq!(lines, wanted);
    let sum = "0 full, 5 cut short (another dream 2, another model 1, new logic 1, the user 1), 0 not full";
    for rate in ["passed the first time", "not corrected"] {
        assert!(
            said.text.contains(&format!("\n  {rate}: {sum}\n")),
            "{}",
            said.text
        );
    }
}

/// T-D8-15: PA `P*30 |D| F P P P R P*16`; the fifth after is the `R`.
fn fifth() -> Led {
    Led::ser("P*30 |D| F P P P R P*16")
}

fn first_rate(report: &Report) -> String {
    report.rates(1)[0].clone()
}

#[test]
fn t15_looked_at_once() {
    const WAITS: &str = "not full: before 30 of 30, after 20 of 20, 1 without a final label";
    const WITHOUT: &str = "before 30 of 30 (100%), after 19 of 20 (95%), drop 5.0";
    let mut a = fifth();
    a.after(5).labelled = When::Never;
    assert_eq!(first_rate(&a.report("a")), WAITS);

    let last = a.last_run();
    let mut b = fifth();
    b.after(5).labelled = When::At(last + 3 * DAY);
    let line = "before 30 of 30 (100%), after 18 of 20 (90%), drop 10.0";
    assert_eq!(first_rate(&b.report("b")), line);

    let mut c = fifth();
    c.after(5).seen = When::Never;
    c.after(5).labelled = When::Never;
    let open = c.report("c");
    assert_eq!(first_rate(&open), WITHOUT);

    let mut d = fifth();
    d.after(5).seen = When::At(last + 7 * DAY);
    d.after(5).labelled = When::At(last + 10 * DAY);
    let ended = d.report("d");
    assert_eq!(
        ended.block(1),
        open.block(1),
        "a full window stays as it was"
    );

    // The fifth was seen in the night of its day, and a later line of any kind is the newest.
    let seen = night(7);
    let rows = [
        ("e", seen + 29 * DAY, WAITS),
        ("e, on the 30th day", seen + 30 * DAY, WAITS),
        ("f", seen + 30 * DAY + 1, WITHOUT),
        ("f, much later", seen + 50 * DAY, WITHOUT),
    ];
    for (row, newest, line) in rows {
        let mut text = a.text();
        let mark = serde_json::json!({
            "v": 1, "key": format!("watermark:{}:9", crate::lab::CH1), "at": utc(newest), "by": "svapna",
            "event": {"kind": "watermark", "chat": crate::lab::CH1, "seq": 9},
        });
        text.push_str(&format!("{mark}\n"));
        assert_eq!(first_rate(&Report::of(row, &text)), line, "{row}");
    }
}

/// T-D8-15: an old chat that stays open for ever holds nothing up.
#[test]
fn t15_an_open_task_holds_nothing_up() {
    let mut led = Led::ser("P*31 |D| P*21");
    for n in [20, 34] {
        led.tasks[n].seen = When::Never;
        led.tasks[n].labelled = When::Never;
    }
    assert_eq!(first_rate(&led.report("open")), FULL);
}
