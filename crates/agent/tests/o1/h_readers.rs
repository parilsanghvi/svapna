//! What readers and the app are told (I1, I3, I4, P4, Z7, Z8): T-O1-65, 87 and 88.

use std::collections::BTreeSet;

use serde_json::Value;
use svapna_agent::{ProjectConfigCause as C, ProjectConfigError as E};
use svapna_protocol::{ProjectConfig, ProjectConfigState as S};
use svapna_store::ProjectId;

use crate::h::*;

/// T-O1-87 (I3, Z7): one event per write, acknowledge and change found, and none for anything else.
#[test]
fn t87_events() {
    let b = B::new("t87");
    let h0 = b.set_ok(&small());
    let event = &b.events()[0];
    assert_eq!(event.project_id, b.p);
    assert_eq!(event.hash.as_ref(), Some(&h0));
    assert_eq!(b.told(), [(C::Set, S::Ok)]);
    let held = [(C::Read, S::ChangedOutside)];
    b.put(FULL);
    b.view();
    assert_eq!(b.events()[0].hash, Some(sha(FULL.as_bytes())));
    assert_eq!(b.told(), held);
    b.put(format!("{FULL}# more\n"));
    b.view();
    assert_eq!(b.told(), held, "another edit while held");
    b.put(format!("{FULL}# even more\n"));
    b.get();
    assert_eq!(b.told(), held, "found by a get");
    b.put(FULL);
    assert!(matches!(b.set(Some(&h0), &full()), Err(E::Held)));
    assert_eq!(b.told(), held, "found by a refused set");
    b.put(format!("{FULL}# more\n"));
    let ack = b.book.acknowledge(&b.p, Some(&h0));
    assert!(matches!(ack, Err(E::HashMismatch)));
    assert_eq!(b.told(), held, "found by a refused acknowledge");
    b.ack();
    assert_eq!(b.told(), [(C::Acknowledged, S::Ok)]);

    b.set_ok(&full());
    b.ack();
    b.view();
    b.get();
    assert!(matches!(b.set(Some(&h0), &small()), Err(E::HashMismatch)));
    assert_eq!(b.told(), [], "no-ops and a stale set");
    let text = b.text();
    b.put("v = = 1");
    b.view();
    assert_eq!(b.told(), [(C::Read, S::Unreadable)]);
    b.put(text);
    b.view();
    assert_eq!(b.told(), [(C::Read, S::Ok)], "fixed");
}

/// T-O1-87 (Z8): the first load tells a hold or a broken file, and not an `ok`.
#[test]
fn t87_cold_start() {
    let mut b = B::acked("t87-cold", SMALL);
    b.restart();
    b.view();
    b.get();
    assert_eq!(b.told(), []);
    for (text, state) in [(FULL, S::ChangedOutside), ("v = = 1", S::Unreadable)] {
        b.put(text);
        b.restart();
        b.view();
        assert_eq!(b.told(), [(C::Read, state)]);
        b.view();
        b.get();
        assert_eq!(b.told(), []);
    }
}

/// T-O1-65, 21 (P4): each state's status has exactly P4's keys.
#[test]
fn t65_status_keys() {
    let b = B::acked("t65", SMALL);
    let always = [
        "exists",
        "file",
        "hash",
        "projectId",
        "state",
        "unknownKeys",
    ];
    let keys = |extra: &[&str]| {
        let status = serde_json::to_value(b.get().status).expect("json");
        let Value::Object(map) = status else {
            panic!("not an object");
        };
        assert_eq!(map["file"], b.cfg().to_str().expect("utf-8"));
        let got: BTreeSet<String> = map.keys().cloned().collect();
        let want: BTreeSet<String> = always
            .iter()
            .chain(extra)
            .map(|k| (*k).to_owned())
            .collect();
        assert_eq!(got, want);
    };
    keys(&[]);
    b.put(FULL);
    keys(&["changes"]);
    b.put(format!("{SMALL}# c\n"));
    keys(&["changes"]);
    b.put("v = = 1");
    keys(&["problem"]);
    b.remove();
    keys(&["changes"]);
}

/// T-O1-65 (P4, H3): a new connection is told only the projects already read whose state isn't `ok`.
#[test]
fn t65_known_not_ok() {
    let b = B::new("t65-known");
    let ids: Vec<ProjectId> = (0..4)
        .map(|i| ProjectId::parse(&format!("{}{i}", &P[..35])).expect("id"))
        .collect();
    let put = |p: &ProjectId, text: &str| std::fs::write(b.book.file(p), text).expect("write");
    put(&ids[0], FULL);
    put(&ids[1], "v = = 1");
    put(&ids[3], FULL);
    assert_eq!(b.book.known_not_ok(), []);
    for p in &ids[..3] {
        b.book.view(p);
    }
    let mut known = b.book.known_not_ok();
    known.sort_by(|x, y| x.project_id.cmp(&y.project_id));
    let got: Vec<_> = known
        .iter()
        .map(|s| (s.project_id.as_str(), s.state))
        .collect();
    assert_eq!(
        got,
        [
            (ids[0].as_str(), S::ChangedOutside),
            (ids[1].as_str(), S::Unreadable)
        ]
    );
    assert_eq!(known[0], b.book.get(&ids[0]).status);
}

/// T-O1-88 (I4): the book gives readers the two paths, the store's own.
#[test]
fn t88_paths() {
    let b = B::new("t88");
    assert_eq!(b.book.file(&b.p), b.cfg());
    assert_eq!(b.book.state_file(&b.p), b.st());
    let others = [
        format!("rules/{P}.toml"),
        format!("projects/{P}.json"),
        format!("projects/{P2}.config.toml"),
        format!("projects/{P2}.config.state.json"),
    ];
    for other in others {
        let path = b.home.join(other.replace('/', "\\"));
        assert_ne!(path, b.book.file(&b.p));
        assert_ne!(path, b.book.state_file(&b.p));
    }
}

/// T-O1-85 (I1): two projects' configs don't mix.
#[test]
fn t85_two_projects() {
    let b = B::acked("t85-two", SMALL);
    let p2 = ProjectId::parse(P2).expect("id");
    let hash = b.book.set(&p2, None, &full()).expect("set P2");
    assert_eq!(b.book.view(&p2).hash, Some(hash));
    assert_eq!(b.view().current, Some(small()));
    b.remove();
    b.ack();
    assert_eq!(b.view().current, Some(ProjectConfig::default()));
    assert_eq!(b.book.view(&p2).current, Some(full()));
}
