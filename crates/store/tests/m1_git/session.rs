//! The session form: one git process that answers object ids (T-M1-23, 166).

use std::io;

use serde_json::json;
use svapna_store::git::modes::{Access, GitError, STDERR_CAP};
use svapna_store::git::session::{Session, SessionKind};

use crate::h::{Lab, assert_gm, no_start, put, slash, wait_gone, wait_until};

/// Reads one object through a session; `None` when git says it is missing.
pub fn object(session: &mut Session, id: &str) -> Result<Option<Vec<u8>>, GitError> {
    session.request(id, |r| {
        let mut header = String::new();
        if r.read_line(&mut header)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let header = header.trim_end();
        if header == format!("{id} missing") {
            return Ok(None);
        }
        let size: usize = header
            .strip_prefix(&format!("{id} blob "))
            .and_then(|n| n.parse().ok())
            .ok_or_else(|| io::Error::other(header.to_owned()))?;
        let mut body = vec![0; size + 1];
        r.read_exact(&mut body)?;
        body.pop();
        Ok(Some(body))
    })
}

fn start(lab: &Lab, spy: &crate::h::Spy) -> Session {
    lab.runner_at(Some(spy.located()))
        .session(Access::Shared, SessionKind::Contents)
        .expect("session")
}

/// T-M1-23: a session has Memory mode's form, answers ids and starts no other process (G7).
#[test]
fn t23_the_session_form() {
    let lab = Lab::new("t23");
    let spy = lab.spy(true);
    let git = lab.runner_at(Some(spy.located()));
    let mut session = git
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    no_start("reads", || {
        for n in (0..20).map(|n| n % 3) {
            let read = object(&mut session, &lab.mem.blobs[n]).expect("an answer");
            assert_eq!(read, Some(crate::h::node_text(n).into_bytes()));
        }
        let none = object(&mut session, &"0".repeat(64)).expect("an answer");
        assert_eq!(none, None);
    });
    let calls = spy.calls();
    assert_eq!(calls.len(), 1);
    assert_gm(&lab, &calls[0], None);
    assert_eq!(
        calls[0].args[calls[0].args.len() - 2..],
        ["cat-file", "--batch"]
    );
    let pid = calls[0].pid;
    session.close().expect("close");
    wait_gone(&[pid]);

    let mut sizes = git
        .session(Access::Shared, SessionKind::Sizes)
        .expect("session");
    let id = &lab.mem.blobs[0];
    let line = sizes
        .request(id, |r| {
            let mut line = String::new();
            r.read_line(&mut line).map(|_| line)
        })
        .expect("an answer");
    assert_eq!(
        line,
        format!("{id} blob {}\n", crate::h::node_text(0).len())
    );
    let calls = spy.calls();
    assert_eq!(
        calls[1].args.last().map(String::as_str),
        Some("--batch-check")
    );
    let pid = calls[1].pid;
    drop(sizes);
    wait_gone(&[pid]);
}

/// T-M1-23: a session takes a full object id and nothing else, and goes on after a refusal (G7, E1).
#[test]
fn t23_only_ids_are_asked() {
    let lab = Lab::new("t23i");
    let git = lab.runner();
    let mut session = git
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    let id = lab.mem.blobs[0].clone();
    for ask in [
        "refs/heads/live".to_owned(),
        "HEAD".to_owned(),
        String::new(),
        id[..63].to_owned(),
        format!("{id}0"),
        id.to_uppercase(),
        format!("{}\n", &id[..63]),
        format!("{id}\n{id}"),
        format!("{}^", &id[..63]),
    ] {
        let out = object(&mut session, &ask);
        assert!(matches!(out, Err(GitError::NotAllowed)), "{ask:?}: {out:?}");
    }
    assert!(session.is_open());
    assert!(object(&mut session, &id).expect("an answer").is_some());
}

/// T-M1-23: a request past its 10 seconds ends the session with its tree and gives no part of the answer; a new session reads it (G7).
#[test]
fn t23_a_stalled_request_ends_the_session() {
    let lab = Lab::new("t23s");
    let spy = lab.spy(true);
    let id = &lab.mem.blobs[1];
    spy.rules(&json!([{ "sub": "cat-file", "session": { "stall": id } }]));
    let mut session = start(&lab, &spy);
    object(&mut session, &lab.mem.blobs[0]).expect("an answer");
    let out = object(&mut session, id);
    assert!(matches!(out, Err(GitError::TimedOut)), "{out:?}");
    assert!(!session.is_open());
    wait_gone(&spy.wait_hung());
    let after = no_start("an ended session", || object(&mut session, id));
    assert!(matches!(after, Err(GitError::Io(_))), "{after:?}");
    spy.rules(&json!([]));
    let read = object(&mut start(&lab, &spy), id).expect("an answer");
    assert_eq!(read, Some(crate::h::node_text(1).into_bytes()));
}

/// T-M1-23: a session that dies inside an object gives no part of it (G7).
#[test]
fn t23_a_session_that_dies_mid_object() {
    let lab = Lab::new("t23d");
    let spy = lab.spy(true);
    let id = &lab.mem.blobs[2];
    spy.rules(&json!([{ "sub": "cat-file", "session": { "die": id } }]));
    let mut session = start(&lab, &spy);
    let out = object(&mut session, id);
    assert!(matches!(out, Err(GitError::Io(_))), "{out:?}");
    assert!(!session.is_open());
}

/// T-M1-23: an answer that wasn't read to its end is never taken for the next one (G7).
#[test]
fn t23_a_half_read_answer_ends_the_session() {
    let lab = Lab::new("t23h");
    let mut session = lab
        .runner()
        .session(Access::Shared, SessionKind::Contents)
        .expect("session");
    let header = session
        .request(&lab.mem.blobs[0], |r| {
            let mut line = String::new();
            r.read_line(&mut line).map(|_| line)
        })
        .expect("the header");
    assert!(header.contains(" blob "));
    let next = object(&mut session, &lab.mem.blobs[1]);
    assert!(matches!(next, Err(GitError::Io(_))), "{next:?}");
    assert!(!session.is_open());
}

/// T-M1-166: a session has no total output cap, and only the last 64 KiB of its stderr is kept (G3, G7, Z9).
#[test]
fn t166_no_total_cap() {
    let lab = Lab::new("t166");
    let spy = lab.spy(true);
    let folder = lab.dir.join("blobs");
    let body = |n: usize| {
        let mut b = format!("NODE-TEXT-{n} ").into_bytes();
        b.resize(60 * 1024, b'n');
        b
    };
    let mut paths = String::new();
    for n in 0..320 {
        let path = folder.join(n.to_string());
        put(&path, body(n));
        paths.push_str(&slash(&path));
        paths.push('\n');
    }
    let ids = lab.hg_in(
        &["hash-object", "-w", "--no-filters", "--stdin-paths"],
        paths.as_bytes(),
    );
    let ids: Vec<&str> = ids.lines().collect();
    assert_eq!(ids.len(), 320);
    spy.rules(&json!([{ "sub": "cat-file", "session": { "flood": lab.mem.blobs[0], "die": lab.mem.blobs[2] } }]));
    let mut session = start(&lab, &spy);
    for (n, id) in ids.iter().enumerate() {
        let read = object(&mut session, id).expect("an answer");
        assert!(read == Some(body(n)), "blob {n}");
    }
    assert_eq!(session.stderr_tail().len(), 0);
    for (n, id) in lab.mem.blobs[..2].iter().enumerate() {
        let read = object(&mut session, id).expect("an answer");
        assert_eq!(read, Some(crate::h::node_text(n).into_bytes()));
    }
    wait_until("the last line arrives", || {
        session.stderr_tail().ends_with(b"\nTAIL-MARK\n")
    });
    assert_eq!(session.stderr_tail().len(), STDERR_CAP);
    assert!(object(&mut session, &lab.mem.blobs[2]).is_err());
    assert!(session.stderr_tail().ends_with(b"\nTAIL-MARK\n"));
    assert_eq!(spy.calls().len(), 1, "one process throughout");
}
