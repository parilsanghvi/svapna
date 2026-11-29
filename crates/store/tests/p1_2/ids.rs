//! Ids and provider names that become paths (T-P1.2-88 to 91; A12, D1, D4,
//! S19).

use serde_json::json;
use svapna_store::{ChatId, IdKind, ProjectId, Provider};

use super::jsonl::PROJECT;
use super::support::{Home, TempDir, capture, logged, snapshot, write};

const V7: &str = "019ad000-0000-7000-8000-000000000abc";

fn bad_uuids() -> Vec<String> {
    let mut v: Vec<String> = [
        "",
        ".",
        "..",
        "../x",
        "..\\x",
        "a/b",
        "a\\b",
        "C:\\x",
        "\\\\server\\share\\x",
        "\\\\?\\C:\\x",
        "CON",
        "NUL",
        "aux.json",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    v.push(V7.to_uppercase());
    v.push(format!("{{{V7}}}"));
    v.push(format!("urn:uuid:{V7}"));
    v.push(format!(" {V7}"));
    v.push(format!("{V7} "));
    v.push(format!("{V7}."));
    v.push(format!("{V7}:stream"));
    v.push(format!("{V7}\0"));
    v.push(V7.replace('-', "\u{2010}"));
    v.push(V7.replace('0', "\u{ff10}"));
    v.push("a".repeat(300));
    v.push(format!("{V7}\\..\\.."));
    v.push(V7.replace('-', ""));
    v
}

/// T-P1.2-88 and T-P1.2-89 (a): bad chat and project ids are refused before
/// any path is built, and nothing on disk changes (A12, D4).
#[test]
fn t88_t89_bad_ids_rejected() {
    let home = Home::new("t88");
    home.store
        .create_chat(&ProjectId::parse(PROJECT).expect("id"), "C:\\x")
        .expect("chat");
    let sibling = TempDir::new("t88-sibling");
    write(&sibling.join("canary.txt"), "canary");
    let before = (snapshot(home.root()), snapshot(&sibling.path));
    for bad in bad_uuids() {
        let e = ChatId::parse(&bad).expect_err(&bad);
        assert_eq!(e.kind, IdKind::Chat, "{bad:?}");
        let e = ProjectId::parse(&bad).expect_err(&bad);
        assert_eq!(e.kind, IdKind::Project, "{bad:?}");
        assert_eq!(
            e.to_string(),
            "invalid project id",
            "the error echoes input"
        );
    }
    assert_eq!((snapshot(home.root()), snapshot(&sibling.path)), before);
    assert!(ChatId::parse(V7).is_ok());
}

/// T-P1.2-90: provider names come from the allow-list only (A12, D4).
#[test]
fn t90_bad_provider_names() {
    for bad in [
        "",
        "Gemini",
        "GEMINI",
        "gemini ",
        "gemini.",
        "gemini.json",
        "../gemini",
        "gemini/../x",
        "..\\usage\\gemini",
        "gemini:ads",
        "fake\0",
        "con",
        "openai",
        " fake",
    ] {
        let e = Provider::parse(bad).expect_err(bad);
        assert_eq!(e.kind, IdKind::Provider, "{bad:?}");
    }
    assert_eq!(Provider::parse("gemini"), Ok(Provider::Gemini));
    assert_eq!(Provider::parse("fake"), Ok(Provider::Fake));
}

fn hand_made_chat(home: &Home, id: &str) {
    let dir = home.root().join("chats").join(id);
    write(
        &dir.join("meta.json"),
        serde_json::to_vec(&json!({
            "v": 1, "chatId": id, "projectId": PROJECT, "folder": "C:\\x",
            "createdAt": "2026-11-29T10:00:00.000Z", "state": "idle", "lastSeq": 1
        }))
        .expect("json"),
    );
    write(&dir.join("messages.jsonl"), "{\"v\":1,\"seq\":1}\n");
}

/// T-P1.2-91: lowercase UUIDs of any version load and delete; folders under
/// `chats\` that are not ids are skipped with a warning and never touched
/// (S19).
#[test]
fn t91_other_versions_and_foreign_folders() {
    let home = Home::new("t91");
    let v4 = "3f2b8c1e-9a4d-4e6f-8b2a-1c3d5e7f9a0b";
    let nil = "00000000-0000-0000-0000-000000000000";
    for id in [v4, nil] {
        hand_made_chat(&home, id);
    }
    write(
        &home.root().join("chats").join("notes").join("x.txt"),
        "mine",
    );
    write(&home.root().join("chats").join("README.txt"), "readme");
    let upper = V7.to_uppercase();
    write(
        &home.root().join("chats").join(&upper).join("meta.json"),
        "{}",
    );
    let foreign = [
        snapshot(&home.root().join("chats").join("notes")),
        snapshot(&home.root().join("chats").join(&upper)),
    ];
    let (listed, events) = capture(|| home.store.list_chats().expect("list"));
    let listed: Vec<&str> = listed.iter().map(ChatId::as_str).collect();
    assert_eq!(listed, vec![nil, v4]);
    assert!(
        logged(&events, &["notes"]),
        "no warning for chats\\notes: {events:?}"
    );
    assert!(
        logged(&events, &[&upper]),
        "no warning for the uppercase folder: {events:?}"
    );
    for id in [v4, nil] {
        let id = ChatId::parse(id).expect("any lowercase uuid");
        assert_eq!(home.store.load_chat(&id).expect("load").messages.len(), 1);
        home.store.delete_chat(&id).expect("delete");
    }
    assert_eq!(
        [
            snapshot(&home.root().join("chats").join("notes")),
            snapshot(&home.root().join("chats").join(&upper)),
        ],
        foreign
    );
    assert!(home.root().join("chats").join("README.txt").is_file());
}
