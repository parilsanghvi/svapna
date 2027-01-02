//! Which pictures a request holds and the line for each other one (T-PC-23, 28, 29, 33, 34).

use crate::book::{Book, CLAUDE, GEMINI};
use crate::cl::{OPUS, SONNET};

fn earlier(number: u32) -> String {
    format!("[picture {number}, 1920x1080, left out: from an earlier message]")
}

/// T-PC-28 (MG1): svapna's line in its form for one, two, three and five pictures, then the pictures in order, then the text.
#[test]
fn t28_one_line_then_the_pictures() {
    let mut book = Book::default();
    book.opens("one", 1);
    book.goes_on("two", 2);
    book.goes_on("three", 3);
    book.goes_on("five", 5);
    book.goes_on("none", 0);
    for provider in [CLAUDE, GEMINI] {
        let user = book.user(provider, true);
        assert_eq!(user[0], ["[picture 1, added by the user]", "<1>", "one"]);
        assert_eq!(
            user[1],
            ["[pictures 2 and 3, added by the user]", "<2>", "<3>", "two"]
        );
        assert_eq!(user[2][0], "[pictures 4, 5 and 6, added by the user]");
        assert_eq!(
            user[3],
            [
                "[pictures 7, 8, 9, 10 and 11, added by the user]",
                "<7>",
                "<8>",
                "<9>",
                "<10>",
                "<11>",
                "five"
            ]
        );
        assert_eq!(user[4], ["none"]);
    }
}

/// T-PC-28, 23 (MG1, ST8, ST9): the line names only the pictures that are sent, and each other one has a line of its own.
#[test]
fn t28_only_what_is_sent_is_named() {
    let mut book = Book::default();
    book.opens("look", 5);
    book.deletes(2);
    book.gone.insert(4);
    let lines = "[picture 2, left out: deleted by the user]\n[picture 4, left out: it can't be read]\n[pictures 1, 3 and 5, added by the user]";
    assert_eq!(
        book.user(CLAUDE, true),
        [[lines, "<1>", "<3>", "<5>", "look"]]
    );
}

/// T-PC-29 (MG4, CB5, CB6): a picture stays through its task and the next one, and goes at once when the next begins with one of its own; restarts change nothing.
#[test]
fn t29_which_ones_stay() {
    for end in ["finished", "discarded"] {
        let mut book = Book::default();
        book.opens("task 1", 1);
        assert_eq!(book.sent(), [1]);
        book.state(end);

        book.opens("task 2", 0);
        assert_eq!(book.sent(), [1]);
        book.message("queued", 1);
        assert_eq!(book.sent(), [1, 2]);
        book.restarts();
        assert_eq!(book.sent(), [1, 2], "nothing goes within a task");
        book.state(end);

        book.opens("task 3", 0);
        assert_eq!(book.sent(), [2]);
        assert_eq!(
            book.user(CLAUDE, true)[0],
            [earlier(1), "task 1".to_owned()]
        );
        book.state(end);

        book.opens("task 4", 1);
        assert_eq!(book.sent(), [3]);
        book.state(end);

        book.opens("task 5", 1);
        book.restarts();
        assert_eq!(book.sent(), [4]);
        let user = book.user(GEMINI, true);
        let line = |number: u32, text: &str| vec![earlier(number), text.to_owned()];
        assert_eq!(user[0], line(1, "task 1"));
        assert_eq!(user[1], ["task 2"]);
        assert_eq!(user[2], line(2, "queued"));
        assert_eq!(user[4], line(3, "task 4"));
    }
}

/// T-PC-29 (MG4): a task that stopped or waited is the same task, so a new picture takes none of the older ones out.
#[test]
fn t29_the_same_task_goes_on() {
    for pause in ["stopped", "waiting"] {
        let mut book = Book::default();
        book.opens("task 1", 1);
        book.state("finished");
        book.opens("task 2", 0);
        book.state(pause);
        book.goes_on("here", 1);
        assert_eq!(book.sent(), [1, 2], "{pause}");
        book.state(pause);
        book.restarts();
        book.goes_on("and here", 1);
        assert_eq!(book.sent(), [1, 2, 3], "{pause}");
        book.state("finished");
        book.opens("task 3", 0);
        assert_eq!(book.sent(), [2, 3], "{pause}");
    }
}

/// T-PC-29, 23 (MG4): of several lines that fit, the first counts: deleted, earlier message, can't be read, can't read pictures.
#[test]
fn t29_the_first_line_that_fits() {
    let mut book = Book::default();
    book.opens("old", 2);
    book.state("finished");
    book.opens("new", 2);
    book.deletes(1);
    book.gone.extend([2, 3]);
    let old = format!("[picture 1, left out: deleted by the user]\n{}", earlier(2));
    let new = |line: &str| format!("[picture 3, left out: it can't be read]\n{line}");
    let blind = "[picture 4, left out: this model can't read pictures]";
    assert_eq!(
        book.user(CLAUDE, false),
        [
            [old.clone(), "old".to_owned()],
            [new(blind), "new".to_owned()]
        ]
    );
    book.deletes(2);
    book.deletes(3);
    let user = book.user(CLAUDE, true);
    let deleted = |n: u32| format!("[picture {n}, left out: deleted by the user]");
    assert_eq!(user[0][0], format!("{}\n{}", deleted(1), deleted(2)));
    let last = format!("{}\n[picture 4, added by the user]", deleted(3));
    assert_eq!(user[1], [last, "<4>".to_owned(), "new".to_owned()]);
}

/// T-PC-33 (MG8): only the model that can't read pictures gets the line, and after the way back the request is as before.
#[test]
fn t33_there_and_back() {
    let mut book = Book::default();
    book.opens("look", 2);
    let before = book.request(CLAUDE, true);
    let line = |n: u32| format!("[picture {n}, left out: this model can't read pictures]");
    assert_eq!(
        book.user(GEMINI, false),
        [[format!("{}\n{}", line(1), line(2)), "look".to_owned()]]
    );
    assert_eq!(book.request(CLAUDE, true), before);
}

/// T-PC-34 (MG9): of a message that Claude declined, no later Claude request holds the text, a picture or its line; Gemini gets all of it.
#[test]
fn t34_a_declined_message() {
    let mut book = Book::default();
    book.opens("LEAKTEXT", 2);
    book.answered(SONNET, "", "declined");
    book.state("stopped");
    book.goes_on("something else", 1);
    for able in [true, false] {
        let user = book.user(CLAUDE, able);
        assert_eq!(user[0], ["[left out: Claude declined this message]"]);
        let sent = format!("{user:?}");
        assert!(!sent.contains("LEAKTEXT"), "{sent}");
        for hidden in ["<1>", "<2>", "picture 1", "pictures 1"] {
            assert!(!sent.contains(hidden), "{hidden}: {sent}");
        }
    }
    let whole = [
        "[pictures 1 and 2, added by the user]",
        "<1>",
        "<2>",
        "LEAKTEXT",
    ];
    assert_eq!(book.user(GEMINI, true)[0], whole);
    book.restarts();
    book.answered(OPUS, "Fine.", "stop");
    book.state("finished");
    book.opens("next", 0);
    assert_eq!(
        book.user(CLAUDE, true)[0],
        ["[left out: Claude declined this message]"]
    );
}

/// T-PC-22 (ST8): what svapna tells the window about a deleted picture is no part of a request.
#[test]
fn t22_the_delete_record_is_not_sent() {
    let mut book = Book::default();
    book.opens("look", 2);
    let count = book.request(CLAUDE, true).len();
    book.deletes(1);
    let after = book.request(CLAUDE, true);
    assert_eq!(after.len(), count);
    assert!(!format!("{after:?}").contains("pictureDeleted"));
}
