//! The failure's texts and its tool line (F1, F4, C6, R10): T-O3-13, 17, 22 and 25.

use serde_json::json;
use svapna_agent::gate::{
    CheckFault, GateEnd, HELD_DISPLAY, StartFault, failed_display, failed_text, rebuilt_failure,
};
use svapna_agent::shell::{CommandRefusal, MAX_COMMAND_LINE, Shell, StartRefusal, check_command};
use svapna_protocol::GateLayerKind::{Constraints, Tests};

const END: &str = "The task is still open. If the cause is in the code, fix it and call finish_task again; if not, tell the user.";

/// T-O3-22 (F1, F2): O0-P's text for each outcome; only a check that ran has an `Output` part.
#[test]
fn t22_the_texts() {
    let rows = [
        (
            Tests,
            CheckFault::Exit(3),
            "failed with exit code 3",
            "Tests",
        ),
        (
            Constraints,
            CheckFault::TimedOut { minutes: 10 },
            "was stopped at its time limit of 10 minutes",
            "Constraints",
        ),
        (
            Tests,
            CheckFault::CouldNotStart(StartFault::Folder("a/\"b\"".to_owned())),
            "could not start: its folder \"a/'b'\" is missing, not a folder, or reached through a link",
            "Tests",
        ),
        (
            Tests,
            CheckFault::CouldNotStart(StartFault::Shell("access denied".to_owned())),
            "could not start: the shell could not be started: access denied",
            "Tests",
        ),
        (
            Tests,
            CheckFault::CouldNotStart(StartFault::TooLong),
            "could not start: its command is too long to run",
            "Tests",
        ),
        (
            Tests,
            CheckFault::CouldNotStart(StartFault::Keys),
            "could not start: svapna couldn't read the keys it holds, so it can't make sure they stay out of the check's environment",
            "Tests",
        ),
    ];
    for (layer, fault, outcome, title) in rows {
        let head = format!("Task not finished: the check \"lint\" under {title} {outcome}. {END}");
        assert_eq!(failed_text(layer, "lint", &fault, None), head);
        assert_eq!(
            failed_text(layer, "lint", &fault, Some("out")),
            format!("{head}\nOutput:\nout")
        );
    }
}

/// T-O3-13, 17 (C6, P2.3 X4, R2, E2): each refusal of the runner is a could-not-start reason, never an exit code.
#[test]
fn t13_refusals() {
    let shell = Shell::detect();
    let long = "x".repeat(MAX_COMMAND_LINE);
    let refusal: CommandRefusal = check_command(&shell, &long).expect_err("X4");
    let io = |kind: std::io::ErrorKind| StartRefusal::Launch(kind.into());
    let rows = [
        (StartRefusal::Command(refusal), StartFault::TooLong),
        (StartRefusal::KeysUnreadable, StartFault::Keys),
        (
            StartRefusal::ShellGone(shell.path.clone()),
            StartFault::Shell("not found".to_owned()),
        ),
        (StartRefusal::Folder, StartFault::Folder("sub".to_owned())),
        (
            io(std::io::ErrorKind::NotFound),
            StartFault::Shell("not found".to_owned()),
        ),
        (
            io(std::io::ErrorKind::PermissionDenied),
            StartFault::Shell("access denied".to_owned()),
        ),
        (
            StartRefusal::Launch(std::io::Error::from_raw_os_error(1455)),
            StartFault::Shell("system error 1455".to_owned()),
        ),
    ];
    for (refusal, want) in rows {
        assert_eq!(StartFault::of(&refusal, "sub"), want);
    }
}

/// T-O3-25 (F4, Z20): the name cut to 60 characters, control and bidi characters as spaces.
#[test]
fn t25_the_tool_line() {
    let line = |name: &str| failed_display(name);
    assert_eq!(line("unit tests"), "checks failed: unit tests");
    let sixty = "n".repeat(60);
    assert_eq!(line(&sixty), format!("checks failed: {sixty}"));
    assert_eq!(
        line(&format!("{sixty}n")),
        format!("checks failed: {sixty}…")
    );
    assert_eq!(line("a\tb\u{202e}c\u{2066}d"), "checks failed: a b c d");
    assert_eq!(
        HELD_DISPLAY,
        "checks waiting: project settings need attention"
    );
}

fn end_of(check: &serde_json::Value) -> GateEnd {
    let record = json!({
        "type": "gateFinished", "taskId": "t", "run": 1, "result": "failed",
        "layers": [{ "layer": "constraints", "state": "failed", "checks": [
            { "name": "first", "result": "passed", "exitCode": 0, "durationMs": 1 },
            check,
        ] }],
        "failed": { "layer": "constraints", "name": "second" },
    });
    GateEnd::of(record.as_object().expect("record")).expect("an end")
}

/// T-O3-56 (R10; Fable, 19 Dec): the rebuilt failure keeps the exit code or the minutes, rounded and at least 1, and says the output isn't shown.
#[test]
fn t56_the_rebuilt_failure() {
    for (check, outcome) in [
        (
            json!({ "name": "second", "result": "failed", "exitCode": -1_073_741_819, "durationMs": 9 }),
            "failed with exit code -1073741819",
        ),
        (
            json!({ "name": "second", "result": "timedOut", "durationMs": 60_012 }),
            "was stopped at its time limit of 1 minutes",
        ),
        (
            json!({ "name": "second", "result": "timedOut", "durationMs": 3_601_000 }),
            "was stopped at its time limit of 60 minutes",
        ),
        (
            json!({ "name": "second", "result": "timedOut", "durationMs": 10 }),
            "was stopped at its time limit of 1 minutes",
        ),
        (
            json!({ "name": "second", "result": "couldNotStart", "durationMs": 0 }),
            "could not start",
        ),
    ] {
        let (text, display) = rebuilt_failure(&end_of(&check)).expect("a failure");
        assert_eq!(
            text,
            format!(
                "Task not finished: the check \"second\" under Constraints {outcome}. {END} svapna restarted before it could pass on the check's output, so it is not shown here."
            )
        );
        assert_eq!(display, "checks failed: second");
    }
}
