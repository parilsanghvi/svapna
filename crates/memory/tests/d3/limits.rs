//! The limits and text rules of a question and of a tombstone's summary (T-D3-05).

use svapna_memory::Kind;

use crate::build::Files;
use crate::h::log_lines;
use crate::judge::{Values, briefs, check};
use crate::mem::{NONE, mem_d};

const VALUE: &str = "synthValue0123456789abCD";
const REPLY: &str = "PA/nodes/pp000001";
const TOMB: &str = "PA/tombstones/pg000001";

fn asking(question: &str) -> Files {
    mem_d().with(|t| {
        t.edit(REPLY, |node| {
            node.evidence[1].question = Some(question.to_owned());
        });
    })
}

fn telling(summary: &str) -> Files {
    let told = |t: &mut Files| {
        let path = crate::build::full(TOMB);
        let old = svapna_memory::Tombstone::parse(&path, &t.0[&path]).expect("a tombstone");
        let told = Some((summary.to_owned(), Kind::ProjectConvention));
        t.tomb(TOMB, svapna_memory::Tombstone { told, ..old });
    };
    mem_d().with(told)
}

/// The checker's problems, none of which may be logged.
fn found(tree: &Files, known: Values<'_>) -> Vec<String> {
    let (found, lines) = log_lines(|| check(tree, None, known));
    let lines = lines.join("\n");
    assert!(
        !lines.contains(VALUE) && !lines.contains("asked"),
        "{lines}"
    );
    briefs(&found)
}

#[test]
fn t05_the_limits_reach_the_new_texts() {
    type Make = fn(&str) -> Files;
    let rows: [(&str, &str, usize, Make); 2] = [
        (REPLY, "question #1", 300, asking),
        (TOMB, "summary", 200, telling),
    ];
    let marker = format!("{0}BEGIN PRIVATE KEY{0}", "-".repeat(5));
    let known = [("GITHUB_TOKEN", VALUE)];
    for (at, field, limit, make) in rows {
        for letter in ["a", "\u{1F600}"] {
            assert_eq!(found(&make(&letter.repeat(limit)), &[]), NONE, "{at}");
            let over = found(&make(&letter.repeat(limit + 1)), &[]);
            let want = format!("{at} tooLong {field} {}>{limit}", limit + 1);
            assert_eq!(over, [want], "{at}: {letter}");
        }
        assert_eq!(found(&make("   "), &[]), [format!("{at} empty {field}")]);
        assert_eq!(found(&make(""), &[]), [format!("{at} empty {field}")]);
        let bad = [format!("{at} badCharacter {field} U+202E@1")];
        assert_eq!(found(&make("a\u{202E}b"), &[]), bad);
        let text = format!("asked {VALUE}?");
        let secret = [format!("{at} secret {field} GITHUB_TOKEN")];
        assert_eq!(found(&make(&text), &known), secret);
        assert_eq!(found(&make(&text), &[]), NONE);
        let key = [format!("{at} secret {field} private key")];
        assert_eq!(found(&make(&format!("see {marker}")), &[]), key);
    }
}
