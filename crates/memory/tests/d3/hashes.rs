//! What an evidence hash is made of (T-D3-04).

use svapna_memory::{Evidence, NodeFile, Source};
use svapna_store::ChatId;

use crate::build::{full, project_id};
use crate::gold::{CH1, CH2, TK1, nodes};
use crate::mem::from;
use crate::nodes::{PA, sha256};

#[test]
fn t04_the_hash_holds_nothing_of_the_text() {
    let chat = ChatId::parse(CH1).expect("a chat id");
    let other = ChatId::parse(CH2).expect("a chat id");
    let said = |seq, span, snippet: &str| Evidence {
        hash: Evidence::hash_of_words(&chat, seq, span),
        snippet: snippet.to_owned(),
        ..from(Source::UserReply)
    };
    let (a, b) = (said(24, 0, "yes"), said(30, 0, "yes"));
    let (c, d) = (said(24, 0, "no"), said(24, 1, "yes"));
    assert_eq!(a.hash, c.hash, "the words don't count");
    assert_ne!(a.hash, b.hash, "another message");
    assert_ne!(a.hash, d.hash, "another span");
    assert_ne!(a.hash, Evidence::hash_of_words(&other, 24, 0), "a chat");

    let fact = |snippet: &str| Evidence {
        hash: Evidence::hash_of_fact(&chat, TK1),
        snippet: snippet.to_owned(),
        ..from(Source::HarnessFact)
    };
    let (e, f) = (fact("exit code 1"), fact("exit code 2"));
    assert_eq!(e.hash, f.hash);
    let g = Evidence {
        hash: Evidence::hash_of_item(&project_id("PA"), "item-7"),
        ..from(Source::UserTyped)
    };

    for (hash, of) in [
        (a.hash, format!("{CH1}:24:0")),
        (b.hash, format!("{CH1}:30:0")),
        (d.hash, format!("{CH1}:24:1")),
        (e.hash, format!("{CH1}:{TK1}:fact")),
        (g.hash, format!("{PA}:preferences:item-7")),
    ] {
        assert_eq!(hash, sha256(of.as_bytes()), "{of}");
    }
    for item in [a, b, c, d, e, f, g] {
        for text in [item.snippet.clone(), format!("{}\n", item.snippet)] {
            assert_ne!(item.hash, sha256(text.as_bytes()), "{text:?}");
        }
    }
}

#[test]
fn t04_the_golden_files_hold_these_hashes() {
    let chat = ChatId::parse(CH1).expect("a chat id");
    let [g1, g2, ..] = nodes();
    let read = |at: &str, text: &str| NodeFile::parse(&full(at), text.as_bytes()).expect("gold");
    let first = read("user/nodes/vb000001", crate::gold::G1);
    assert_eq!(
        first.evidence[0].hash,
        Evidence::hash_of_words(&chat, 12, 0)
    );
    assert_eq!(first, g1);
    let fact = read("PA/nodes/pf000001", crate::gold::G2);
    assert_eq!(fact.evidence[0].hash, Evidence::hash_of_fact(&chat, TK1));
    assert_eq!(fact, g2);
}
