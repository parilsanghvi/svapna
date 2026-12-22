//! The chat's kind in `meta.json` (O7 H1, E2, H9): T-O7-04, from o7-onboarding-run-tests.md.

use serde_json::{Value, json};
use svapna_protocol::{ChatKind, SpanOrigin, UserMessageSpan};
use svapna_store::layout::meta_path;
use svapna_store::{ChatId, ChatState, StoreError};

use super::jsonl::{PROJECT, project};
use super::support::{Home, json_file, obj, read_str, write};

/// A new chat's `meta.json` as the store wrote it before O7, with the id to fill in.
fn gold(id: &ChatId, kind: &str) -> String {
    format!(
        "{{\n  \"v\": 1,\n  \"chatId\": \"{id}\",\n  \"projectId\": \"{PROJECT}\",\n  \"folder\": \"C:\\\\work\\\\repo\",\n  \"createdAt\": \"2026-11-29T10:00:00.000Z\",\n  \"state\": \"idle\",\n  \"lastSeq\": 0,\n  \"lastActivityAt\": \"2026-11-29T10:00:00.000Z\"{kind}\n}}\n"
    )
}

fn onboarding(home: &Home) -> ChatId {
    home.store
        .create_chat_of_kind(&project(), "C:\\work\\repo", ChatKind::Onboarding)
        .expect("create chat")
        .chat_id
}

/// T-O7-04 (H1, E2): a plain chat's file keeps its bytes, and an onboarding chat's adds only its kind.
#[test]
fn t04_the_file() {
    let home = Home::new("o7t04");
    let plain = home
        .store
        .create_chat(&project(), "C:\\work\\repo")
        .expect("create chat");
    assert_eq!(plain.kind, ChatKind::Chat);
    assert_eq!(
        read_str(&meta_path(home.root(), &plain.chat_id)),
        gold(&plain.chat_id, "")
    );
    let id = onboarding(&home);
    assert_eq!(
        read_str(&meta_path(home.root(), &id)),
        gold(&id, ",\n  \"kind\": \"onboarding\"")
    );
}

/// T-O7-04 (H1): no kind, or `chat`, is a plain chat; anything else is a damaged meta, left as it is.
#[test]
fn t04_what_loads() {
    let mut home = Home::new("o7t04load");
    let rows = [
        (None, Some(ChatKind::Chat)),
        (Some(json!("chat")), Some(ChatKind::Chat)),
        (Some(json!("onboarding")), Some(ChatKind::Onboarding)),
        (Some(json!("mystery")), None),
        (Some(json!(1)), None),
        (Some(Value::Null), None),
    ];
    for (kind, want) in rows {
        let id = onboarding(&home);
        let path = meta_path(home.root(), &id);
        let mut meta = obj(json_file(&path));
        meta.remove("kind");
        if let Some(kind) = &kind {
            meta.insert("kind".to_owned(), kind.clone());
        }
        let bytes = serde_json::to_vec(&meta).expect("json");
        write(&path, &bytes);
        home.reopen();
        match (want, home.store.load_chat(&id)) {
            (Some(want), Ok(chat)) => assert_eq!(chat.meta.kind, want, "{kind:?}"),
            (None, Err(StoreError::Damaged { file, .. })) => {
                assert_eq!(file, path);
                assert_eq!(read_str(&path).as_bytes(), bytes, "{kind:?}");
            }
            (want, got) => panic!("{kind:?}: wanted {want:?}, got {got:?}"),
        }
        assert!(home.store.list_chats().expect("list").contains(&id));
    }
}

/// T-O7-04 (H1): nothing the store does to a chat later changes its kind.
#[test]
fn t04_the_kind_stays() {
    let mut home = Home::new("o7t04stays");
    let id = onboarding(&home);
    let path = meta_path(home.root(), &id);
    let check = |home: &Home, when: &str| {
        assert_eq!(json_file(&path)["kind"], "onboarding", "{when}");
        let meta = home.store.chat_meta(&id).expect("meta");
        assert_eq!(meta.kind, ChatKind::Onboarding, "{when}");
        assert_eq!(meta.title, None, "{when}");
    };
    let note =
        obj(json!({ "type": "harnessNote", "text": "a listing", "kind": "onboardingListing" }));
    home.store.append_message(&id, &note).expect("a note");
    check(&home, "after a note");
    for state in [ChatState::Running, ChatState::Stopped, ChatState::Idle] {
        home.store.set_chat_state(&id, state).expect("set state");
        check(&home, "after a state");
    }
    home.reopen();
    check(&home, "after a restart");

    let spans = [UserMessageSpan {
        text: "hello".to_owned(),
        origin: SpanOrigin::Typed,
    }];
    home.store
        .record_user_message(&id, &spans)
        .expect("a message");
    assert_eq!(json_file(&path)["kind"], "onboarding");
}
