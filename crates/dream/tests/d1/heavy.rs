//! The heavy cases, which run in full mode only: size, a state over the snapshot's cap, and many random nights (T-D1-51, 70, 72 c).

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use svapna_dream::By;

use crate::h::*;
use crate::lab::*;
use crate::nights::random_nights;

fn node_name(n: usize) -> String {
    format!("n{n:07}")
}

/// 100,000 lines over 2,000 nodes: a score each, then changes of it.
fn long_ledger() -> String {
    let mut text = String::new();
    for n in 0..100_000_usize {
        let node = node_name(n % 2_000);
        let (key, event) = if n < 2_000 {
            let set = format!("\"kind\":\"scoreSet\",\"node\":\"{node}\",\"value\":50000");
            (format!("scoreSet:{node}:n{n}"), set)
        } else {
            let add = format!("\"kind\":\"score\",\"node\":\"{node}\",\"delta\":1");
            (format!("score:{node}:n{n}"), add)
        };
        text += &line(
            &key,
            T0,
            "user",
            &format!("{{{event},\"day\":\"{TODAY}\"}}"),
        );
    }
    text
}

/// D1-A11's 5 s and 1 s hold for an optimised build; these bounds are for a test build on a busy runner.
#[test]
fn t70_size() {
    let home = Home::bare("size");
    home.write("ledger.jsonl", long_ledger());
    let w = home.open_no_git();
    w.change(By::User, |_| vec![watermark(CH1, 1)])
        .expect("the snapshot");
    drop(w);
    let (mut change, mut read) = (Duration::MAX, Duration::MAX);
    for n in 2..7 {
        let w = home.open_no_git();
        let start = Instant::now();
        let state = w.read().expect("read");
        read = read.min(start.elapsed());
        assert_eq!(state.ledger.nodes.len(), 2_000);
        assert_eq!(
            state.ledger.nodes[&node_id(&node_name(0))].score,
            Some(50_049)
        );
        drop(w);
        let w = home.open_no_git();
        let start = Instant::now();
        w.change(By::User, |_| vec![watermark(CH1, n)])
            .expect("change");
        change = change.min(start.elapsed());
    }
    println!("T-D1-70: the first change {change:?}, read {read:?}");
    assert!(
        change < Duration::from_secs(30),
        "the first change: {change:?}"
    );
    assert!(read < Duration::from_secs(5), "read: {read:?}");
}

#[test]
fn t72_c_a_state_over_the_snapshots_cap() {
    const SOURCES: usize = 460_000;
    let home = Home::bare("over-the-cap");
    let mut text = line(
        &format!("scoreSet:{K3}:a"),
        T0,
        "user",
        &format!("{{\"kind\":\"scoreSet\",\"node\":\"{K3}\",\"value\":1,\"day\":\"{TODAY}\"}}"),
    );
    for n in 0..SOURCES {
        let event = format!(
            "{{\"kind\":\"source\",\"node\":\"{K3}\",\"chat\":\"{CH1}\",\"task\":\"{TK1}\",\"message\":{n},\"day\":\"{TODAY}\",\"origin\":\"typed\"}}"
        );
        write!(
            text,
            "{}",
            line(&format!("source:{K3}:{CH1}:{n}"), T0, "user", &event)
        )
        .expect("text");
    }
    assert!(
        text.len() > 64 * 1024 * 1024,
        "a ledger over 64 MiB is no error"
    );
    home.write("ledger.jsonl", &text);
    let w = home.open_no_git();
    let (done, lines) = log_lines(|| w.change(By::User, |_| vec![score("b", K3, 7)]));
    done.expect("change");
    let said = lines
        .iter()
        .filter(|line| line.contains("snapshot isn't written"))
        .count();
    assert_eq!(said, 1, "{lines:?}");
    assert!(!home.has("ledger.snapshot.json"));
    let state = w.read().expect("read");
    drop(w);
    let again = home.open_no_git().read().expect("a restart");
    assert_eq!(again, state);
    let node = &again.ledger.nodes[&node_id(K3)];
    assert_eq!((node.score, node.sources.len()), (Some(8), SOURCES));
}

/// 40 nights, or as many as `SVAPNA_D1_NIGHTS` says.
#[test]
fn t51_many_random_nights() {
    let many = std::env::var("SVAPNA_D1_NIGHTS").map_or(40, |n| n.parse().expect("a number"));
    std::thread::scope(|s| {
        for part in 0..4 {
            s.spawn(move || random_nights(1_000 + part * many / 4..1_000 + (part + 1) * many / 4));
        }
    });
}
