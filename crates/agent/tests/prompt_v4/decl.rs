//! The `finish_task` declaration and `notRun` texts (PT1, PT2, PN1, H4): T-PV-06, 07 and 08 (texts), 13.

use serde_json::json;
use svapna_agent::tools::declarations;
use svapna_agent::tools::finish_task::{NOT_RUN_EARLIER_FAILED, NOT_RUN_FINISHING};

/// PT1 as O0-P 3a and P2.5 AO5 replaced it.
const PT1: &str = "Ends the task once the user's request is done. Don't call it for a question or an explanation when you changed no files: write the whole answer as a message instead, and svapna finishes the task itself. When the task changed files, svapna first runs the project's checks, if it has any; if one fails, you get the reason and the task stays open. Then svapna commits the task's changes as one commit. Don't call it to pause or to ask the user something; just reply instead. You can make it the last call of the same turn as your final check; it runs only if every earlier call in that turn succeeded.";

/// T-PV-06 (PT1, H4, P2.5 F1): the description is PT1's text, given once, outside the parameters schema, whose `summary` has AO5's last sentence (`review` is T-O0P-09's).
#[test]
fn t06_finish_task_declaration() {
    let decls = declarations();
    let d = decls
        .iter()
        .find(|d| d.name == "finish_task")
        .expect("finish_task");
    assert_eq!(d.description, PT1);
    assert!(!d.description.contains("on its own"));
    let p = &d.parameters;
    assert!(p.get("description").is_none(), "H4: {p}");
    assert!(p.get("title").is_none(), "{p}");
    assert!(
        !p.to_string().contains("You can make it the last call"),
        "H4"
    );
    assert_eq!(p["required"], json!(["summary"]));
    assert_eq!(p["additionalProperties"], json!(false));
    assert_eq!(
        p["properties"]["summary"],
        json!({
            "type": "string",
            "minLength": 1,
            "maxLength": 2000,
            "description": "A short account of what you did, for the user and the commit message: the first line is the commit's title. Never the only place an answer appears."
        })
    );
}

/// T-PV-13 (PN1): the same tools in the same order as BASE, and b7 PL1's `propose_plan` after them.
#[test]
fn t13_no_new_tool() {
    let names: Vec<String> = declarations().into_iter().map(|d| d.name).collect();
    assert_eq!(
        names,
        [
            "read_file",
            "list",
            "search",
            "edit_file",
            "write_file",
            "run_shell",
            "finish_task",
            "propose_plan"
        ]
    );
}

/// T-PV-07, 08 (PT2): the text after a failed earlier call is PT2's; the "being finished" text is unchanged.
#[test]
fn t07_t08_not_run_texts() {
    assert_eq!(
        NOT_RUN_EARLIER_FAILED,
        "not run: an earlier call in this turn failed. Deal with that first, then call finish_task again."
    );
    assert_eq!(NOT_RUN_FINISHING, "not run: the task was being finished");
}
