//! What the code can't even ask for (T-D4-57, the part that is read and not run).

use std::fs;
use std::path::Path;

use svapna_dream::reading::{Chat, Checked, Input, Unusable, check};
use svapna_memory::RedactionValues;

type Exists<'a> = &'a dyn Fn(&str) -> bool;
type Check =
    fn(&str, &Input, &Chat, &RedactionValues, Exists<'_>, &str) -> Result<Checked, Unusable>;

fn source(name: &str) -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/reading");
    fs::read_to_string(folder.join(name)).expect("a source file")
}

/// Whether a line has a static item, and not only the lifetime of that name.
fn has_static(line: &str) -> bool {
    let line = line.replace("'static", "");
    let mut words = line.split(|c: char| !c.is_alphanumeric() && c != '_');
    words.any(|word| word == "static")
}

#[test]
fn t57_what_a_static_item_is() {
    for line in [
        "static X: u8 = 0;",
        "static mut X: u8 = 0;",
        "pub static X: &'static str = \"\";",
        "    pub(super) static X: Mutex<u8> = Mutex::new(0);",
        "thread_local!(static X: u8 = 0);",
        "static",
    ] {
        assert!(has_static(line), "{line}");
    }
    for line in [
        "pub(super) const fn rule(self) -> &'static str {",
        "fn f<T: 'static>(statics: T) {}",
    ] {
        assert!(!has_static(line), "{line}");
    }
}

#[test]
fn t57_the_checks_reach_nothing() {
    let _: Check = check;
    let pure = [
        "answer.rs",
        "check.rs",
        "commands.rs",
        "excerpt.rs",
        "lines.rs",
        "paths.rs",
        "quote.rs",
        "render.rs",
        "reply.rs",
    ];
    let never = [
        "std::fs",
        "std::net",
        "std::env",
        "std::process",
        "::now()",
        "Clock",
        "Store",
        "winsys",
        "thread",
    ];
    for name in pure {
        let text = source(name);
        for word in never {
            let mut lines = text.lines().filter(|line| !line.contains("//"));
            assert!(!lines.any(|line| line.contains(word)), "{name}: {word}");
        }
        for line in text.lines().filter(|line| !line.contains("//")) {
            assert!(!has_static(line), "{name}: {line}");
        }
    }
    for name in ["part.rs", "chat.rs"] {
        let text = source(name);
        for word in [
            "std::fs",
            "std::net",
            "std::env",
            "std::process",
            "SystemTime::now",
        ] {
            assert!(!text.contains(word), "{name}: {word}");
        }
    }
}

#[test]
fn t57_the_answer_has_no_word_on_origins() {
    let text = source("answer.rs");
    let code = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"));
    for line in code {
        for word in ["origin", "scope", "source", "snippet"] {
            assert!(!line.contains(word), "{line}");
        }
    }
}
