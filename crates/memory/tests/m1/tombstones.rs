//! Tombstones: their format, how one is made, and reading them (T-M1-55, 57).

use svapna_memory::{MemoryError, MemoryPath, NodeFile, Tombstone};

use crate::h::{Lab, far};
use crate::nodes::*;

#[test]
fn t55_the_format() {
    let path = ts_1_path();
    assert_round_trip("TS-1", &path, TS_1.as_bytes());
    let (summary, body) = ts_1_text();
    let node = NodeFile {
        id: id("t5v6w7y8"),
        title: ts_1().title,
        summary: summary.to_owned(),
        body: body.to_owned(),
        evidence: n_full().evidence,
        ..n_min()
    };
    let made = Tombstone::for_node(&node, stamp("2026-12-18T10:00:00Z"));
    assert_eq!(
        made.to_bytes(&path).expect("written"),
        TS_1.as_bytes(),
        "a node's tombstone is the gold one"
    );
    let full = n_full();
    let made = Tombstone::for_node(&full, stamp("2026-12-18T10:00:00Z"));
    let text = format!("{}\n{}", full.summary, full.body);
    assert_eq!(
        (made.id.as_str(), made.digest),
        ("k3m9q2xa", sha256(text.as_bytes()))
    );
    let at = MemoryPath::tombstone(project(PA), full.id).expect("a tombstone path");
    let bytes = made.to_bytes(&at).expect("written");
    assert_round_trip("N-FULL's tombstone", &at, &bytes);

    for (key, line) in [
        ("digest", format!("digest = \"{H1}\"")),
        ("evidence", "evidence = []".to_owned()),
    ] {
        let file = with_line(TS_1, key, &format!("{line}\n"));
        assert_round_trip(&line, &path, file.as_bytes());
    }
    for (key, line) in [
        ("digest", format!("digest = \"{}\"", &H1[..63])),
        ("digest", format!("digest = \"{}\"", H2.to_uppercase())),
        ("evidence", format!("evidence = \"{H1}\"")),
        ("evidence", "evidence = [\"x\"]".to_owned()),
        ("deleted", "deleted = \"2026-12-18T10:00:00.5Z\"".to_owned()),
        ("reason", "reason = []".to_owned()),
        (
            "reason",
            "reason = [\"userDeleted\", \"userDeleted\"]".to_owned(),
        ),
        ("reason", "reason = [\"dreamDeleted\"]".to_owned()),
        ("reason", "reason = \"userDeleted\"".to_owned()),
        (
            "reason",
            "reason = [\"userDeleted\"]\nfoo = \"x\"".to_owned(),
        ),
        ("title", "title = \"a\rb\"".to_owned()),
    ] {
        let file = with_line(TS_1, key, &format!("{line}\n"));
        assert_refused(&line, &path, file.as_bytes());
    }
    for key in [
        "v", "id", "title", "digest", "evidence", "deleted", "reason",
    ] {
        let file = with_line(TS_1, key, "");
        assert_refused_at(key, &path, file.as_bytes(), None);
    }
    let (id_line, rest) = (
        "id = \"t5v6w7y8\"\n",
        &TS_1["v = 1\nid = \"t5v6w7y8\"\n".len()..],
    );
    let (title, rest) = rest.split_once('\n').expect("the title");
    let swapped = format!("v = 1\n{title}\n{id_line}{rest}");
    let at = TS_1.find("id = ");
    assert_refused_at("keys out of order", &path, swapped.as_bytes(), at);
    let evidence = &N_DREAM[N_DREAM.find("[[evidence]]").expect("evidence")..];
    let evidence = &evidence[..evidence.find("+++").expect("the end")];
    let file = format!("{TS_1}{evidence}");
    assert_refused("an evidence table", &path, file.as_bytes());

    let node = n_min_path();
    let wrong = [
        Tombstone::parse(&node, TS_1.as_bytes()).map(drop),
        NodeFile::parse(&path, N_MIN.as_bytes()).map(drop),
    ];
    for result in wrong {
        assert!(matches!(result, Err(MemoryError::InvalidPath { .. })));
    }
}

#[test]
fn t57_tombstones_are_not_nodes() {
    let lab = Lab::new("tombstones");
    let mem = lab.memory(lab.mem.commit);
    let at = lab.mem.commit;
    let user = svapna_memory::Scope::User;
    let gone = mem
        .reader
        .read_node(at, user.clone(), id("t5v6w7y8"), far());
    match gone {
        Err(MemoryError::NotFound { path }) => assert_eq!(path, "user/nodes/t5v6w7y8.md"),
        other => panic!("a tombstone was read as a node: {other:?}"),
    }
    let read = mem.reader.read_tombstones(at, &user, far()).expect("read");
    assert_eq!(read, vec![ts_1()]);
    let read = mem.reader.read_tombstones(at, &project(PA), far());
    assert_eq!(read.expect("read"), Vec::new());
    let tree = mem.reader.read_tree(at, far()).expect("tree");
    let entry = tree.files.get(&ts_1_path()).expect("the file");
    assert_eq!(entry.size, u64::try_from(TS_1.len()).expect("small"));
    assert_eq!(tree.unexpected.len(), 0);
}
