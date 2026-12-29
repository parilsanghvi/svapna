//! The system prompt (PV1 to PV4, PN2, CP1): T-PV-01 to 04, 16 [S], T-CB-26 [S].

use svapna_agent::prompt::{SYSTEM_PROMPT_SOURCE, class_lines, system_prompt};
use svapna_judge::ClassTable;

/// The prompt as it stood on c9b01d4 (BASE).
const BASE: &str = include_str!("../fixtures/prompt_v4/system-v3.md");

const PV2: &str = "- Put calls that don't depend on each other in the same turn: read the files you need together, create several new files in one turn, and run a check alongside other work. Calls in one turn run in the order you give them. Keep a turn to a size you can finish in one answer; split a very large batch over two turns.";
const PV3: &str = "- Call `finish_task` once what the user asked for is done, including when you have answered their question. You can make it the last call of the same turn as your final check: it runs only if every earlier call in that turn succeeded, and otherwise it isn't run and you carry on.";
/// PV3 and the bullet after it as P2.5 AO5 has them (prompt v9).
const PV3_NOW: &str = "- Call `finish_task` once what the user asked for is done. You can make it the last call of the same turn as your final check: it runs only if every earlier call in that turn succeeded, and otherwise it isn't run and you carry on.";
const ANSWER: &str = "- If the user only asked a question or for an explanation and you changed no files, write the whole answer as a message in the chat and don't call `finish_task`: svapna finishes the task itself. If you also changed files, write the answer as a message before you call `finish_task`; both can be in the same turn. The user sees your messages, never your thinking, and the `summary` is no place for an answer.";
const CP1: &str = "- After a task is finished, file contents and long results from earlier tasks are shortened. Read a file again before you edit it or rely on it.";
const LOOK: &str = "- Look before you act.";
/// A3 T2's lines, after the Permissions bullet that ends with DENIED (prompt v5).
const DENIED: &str = "let the user decide.";
const T2_FIRST: &str = "- Some actions may be blocked, or may wait for the user, because of what they could do. These are the kinds of action that are checked:";
const T2_LAST: &str = "- A blocked action stays blocked for the rest of the task. Don't try it again or work around it; ask the user in the chat instead.";
const FINISHING: &str = "Finishing a task:";

fn version(text: &str) -> u32 {
    text.lines()
        .next()
        .and_then(|l| l.strip_prefix("version: "))
        .and_then(|v| v.parse().ok())
        .expect("version line")
}

/// The lines of the "Finishing a task" section's bullets, from `text`.
fn finishing(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|l| *l != FINISHING)
        .skip(1)
        .take_while(|l| l.starts_with("- "))
        .collect()
}

/// M3 RS11's bullet starts so (prompt v7).
const MEMORY: &str = "- These instructions may include a Memory section:";

/// The prompt with v9's two changes, v8's version, v7's bullet and O0-P's D1, D2 and new section taken out again.
fn before_v6() -> String {
    let (head, rest) = SYSTEM_PROMPT_SOURCE
        .split_once("Checks and review:\n")
        .expect("the section");
    let (_, tail) = rest.split_once("\n\n").expect("its end");
    let kept = format!("{head}{tail}");
    let kept = kept
        .lines()
        .filter(|l| !l.starts_with(MEMORY) && *l != ANSWER)
        .map(|l| if l == PV3_NOW { PV3 } else { l });
    format!("{}\n", kept.collect::<Vec<_>>().join("\n"))
        .replacen("version: 9\n", "version: 5\n", 1)
        .replacen(
            "svapna then runs the project's checks, if it has any, and commits the task's changes",
            "svapna then commits the task's changes",
            1,
        )
}

/// T-PV-01 (PV1, H1, P1.4 C2): `version:` is BASE's plus one for each later revision, the file LF with no BOM, and the loader returns it.
#[test]
fn t01_version_and_bytes() {
    let nv = version(BASE) + 6;
    assert_eq!(
        nv, 9,
        "H1: 4 on c9b01d4; A3 T2 raised it to 5, O0-P to 6, M3 to 7, A5 D24 to 8 and P2.5 AO5 to 9"
    );
    assert_eq!(SYSTEM_PROMPT_SOURCE.lines().next(), Some("version: 9"));
    assert!(!SYSTEM_PROMPT_SOURCE.contains('\r'));
    assert!(SYSTEM_PROMPT_SOURCE.ends_with('\n'));
    assert!(!SYSTEM_PROMPT_SOURCE.starts_with('\u{feff}'));
    assert_eq!(system_prompt().expect("prompt").version, nv);
}

/// T-PV-02, T-CB-26 (PV1, PV4, CP1): the prompt is BASE with the version raised, PV2 added after "Look before you act.", the first "Finishing a task" bullet replaced by PV3 and CP1 added at the end of that section, and A3 T2's lines after the denial bullet; every other byte is BASE's, v6's, v7's and v9's own changes undone and the class lines read from the shipped table (T-O0P-02 checks v6 to v9).
#[test]
fn t02_only_the_changed_lines() {
    let base_first = finishing(BASE)[0];
    let base_last = *finishing(BASE).last().expect("bullets");
    let mut want = Vec::new();
    for (i, line) in BASE.lines().enumerate() {
        if i == 0 {
            want.push("version: 5".to_owned());
        } else if line == base_first {
            want.push(PV3.to_owned());
        } else {
            want.push(line.to_owned());
        }
        if line == base_last {
            want.push(CP1.to_owned());
        }
        if line.starts_with(LOOK) {
            want.push(PV2.to_owned());
        }
        if line.ends_with(DENIED) {
            want.push(T2_FIRST.to_owned());
            let classes = class_lines(ClassTable::shipped());
            want.extend(classes.lines().map(str::to_owned));
            want.push(T2_LAST.to_owned());
        }
    }
    let want = format!("{}\n", want.join("\n"));
    assert_eq!(before_v6(), want);
}

/// T-PV-03, 04, T-CB-26 (PV2, PV3, PV4, CP1): each new bullet once and in its place; BASE's first "Finishing a task" bullet and "on its own" are gone; the other bullets keep their order.
#[test]
fn t03_t04_bullets_in_place() {
    let lines: Vec<&str> = SYSTEM_PROMPT_SOURCE.lines().collect();
    for text in [PV2, PV3_NOW, ANSWER, CP1] {
        assert_eq!(SYSTEM_PROMPT_SOURCE.matches(text).count(), 1, "{text}");
    }
    let look = lines
        .iter()
        .position(|l| l.starts_with(LOOK))
        .expect("look");
    assert_eq!(lines[look + 1], PV2);
    let now = finishing(SYSTEM_PROMPT_SOURCE);
    let base = finishing(BASE);
    assert_eq!(now[..2], [PV3_NOW, ANSWER]);
    assert_eq!(now.last().copied(), Some(CP1));
    assert_eq!(
        now[2..now.len() - 1],
        base[1..],
        "PV4: the other bullets as before"
    );
    assert!(!SYSTEM_PROMPT_SOURCE.contains(base[0]));
    assert!(!SYSTEM_PROMPT_SOURCE.contains("on its own"));
}

/// T-PV-16 [S] (PN2): no added line invites one maximal turn.
#[test]
fn t16_no_batch_everything() {
    for added in [PV2, PV3_NOW, ANSWER, CP1] {
        let lower = added.to_lowercase();
        for phrase in [
            "all calls",
            "every call",
            "all your calls",
            "as many calls as",
        ] {
            assert!(!lower.contains(phrase), "{phrase}");
        }
    }
}
