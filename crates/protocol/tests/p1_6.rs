//! P1.6 protocol cases (I9 and the new wire names), written by the test agent from p1.6-app-tests.md (T-P1.6-88).

use serde_json::{Value, json};
use svapna_protocol::{
    ChatInfo, ChatQueueChangedParams, ChatQueueResult, ChatStateChangedParams, InvalidParamsReason,
    PROTOCOL_VERSION, QueueNotice, ResumeCause, SubscriptionEndedReason, method,
};

fn wire<T: serde::Serialize>(v: &T) -> Value {
    serde_json::to_value(v).expect("serialise")
}

/// T-P1.6-88 (I9, I4 to I8, Q, C11, C15, C30): protocol 3 and every new wire name.
#[test]
fn t88_protocol_three_and_names() {
    // P1.6 I9 raised it to 3; P2.2 PR1 to 4; P2.4 PR1 to 5; P2.5 PR1 to 6.
    assert_eq!(
        PROTOCOL_VERSION, 29,
        "P2.8 raised it to 7, the handoff note to 8, A3 PR3 to 9, O1 P7 to 10, M4 WT5 to 11, UI-2 to 12, issue 302 to 13, the task answer to 14, #304 to 15, V2.5 D3 to 16, the catch-up to 17, V2.5 D9 and D6 to 18, V2.5 D5 to 19, V2.5 D10a to 20, V2.5 D10b to 21, V2.6 MCP5 to 22, b2 to 23, #307 to 24, b4 to 25, b7 to 26, b5 to 27 and 28, V2.6 MCP6 to 29"
    );
    let methods = [
        (method::USAGE_TOTALS, "usage.totals"),
        (method::CHAT_TOOL_RESULT, "chat.toolResult"),
        (method::PROVIDER_HAS_KEY, "provider.hasKey"),
        (method::CHAT_STATE_CHANGED, "chat.stateChanged"),
        (method::CHAT_QUEUE, "chat.queue"),
        (method::CHAT_UNQUEUE, "chat.unqueue"),
        (method::CHAT_QUEUE_CHANGED, "chat.queueChanged"),
    ];
    for (got, want) in methods {
        assert_eq!(got, want);
    }
    assert_eq!(wire(&InvalidParamsReason::NotQueued), json!("notQueued"));
    assert_eq!(
        wire(&InvalidParamsReason::NotToolResult),
        json!("notToolResult")
    );
    assert_eq!(
        wire(&SubscriptionEndedReason::SlowConsumer),
        json!("slowConsumer")
    );
    assert_eq!(
        wire(&SubscriptionEndedReason::SlowClient),
        json!("slowClient")
    );
    assert_eq!(wire(&ResumeCause::ProviderError), json!("providerError"));
    assert_eq!(wire(&ResumeCause::Restart), json!("restart"));
    assert_eq!(
        wire(&QueueNotice::QueueUnreadable),
        json!("queueUnreadable")
    );
    let q = ChatQueueResult {
        queue_id: "q".to_owned(),
        delivered: false,
    };
    assert_eq!(wire(&q), json!({ "queueId": "q", "delivered": false }));
    let s: ChatStateChangedParams =
        serde_json::from_value(json!({ "chatId": "c", "state": "interrupted", "lastSeq": 4 }))
            .expect("state");
    assert_eq!(
        wire(&s),
        json!({ "chatId": "c", "state": "interrupted", "lastSeq": 4, "pendingAsk": false }),
        "P2.4 A2 adds pendingAsk, false when absent"
    );
    let qc: ChatQueueChangedParams =
        serde_json::from_value(json!({ "chatId": "c", "pending": [], "returned": [] }))
            .expect("queue");
    assert_eq!(
        wire(&qc),
        json!({ "chatId": "c", "pending": [], "returned": [] }),
        "no notice field unless set"
    );
}

/// T-P1.6-205, 207 wire half (sidebar Wire): the new fields are optional both ways, named `title`, `lastActivityAt`, `projectPath`, so an older daemon's shapes still parse and nothing is sent when unset.
#[test]
fn t205_t207_sidebar_fields_optional() {
    let older = json!({ "chatId": "c", "projectId": "p", "folder": "C:/w", "state": "idle", "createdAt": "2026-12-10T10:00:00.000Z", "lastSeq": 0 });
    let info: ChatInfo = serde_json::from_value(older).expect("older ChatInfo");
    assert_eq!(
        (&info.title, &info.last_activity_at, &info.project_path),
        (&None, &None, &None)
    );
    let out = wire(&info);
    for key in ["title", "lastActivityAt", "projectPath"] {
        assert!(out.get(key).is_none(), "{key} sent when unset: {out}");
    }
    let mut newer = out;
    newer["title"] = json!("fix it");
    newer["lastActivityAt"] = json!("2026-12-10T11:00:00.000Z");
    newer["projectPath"] = json!("C:/w");
    let info: ChatInfo = serde_json::from_value(newer.clone()).expect("newer ChatInfo");
    assert_eq!(info.title.as_deref(), Some("fix it"));
    assert_eq!(wire(&info), newer);
    let s: ChatStateChangedParams = serde_json::from_value(
        json!({ "chatId": "c", "state": "running", "lastSeq": 4, "lastActivityAt": "2026-12-10T11:00:00.000Z" }),
    )
    .expect("state");
    assert_eq!(
        s.last_activity_at.as_deref(),
        Some("2026-12-10T11:00:00.000Z")
    );
    assert_eq!(
        wire(&s)["lastActivityAt"],
        json!("2026-12-10T11:00:00.000Z")
    );
    assert_eq!(
        PROTOCOL_VERSION, 29,
        "optional fields, no protocol bump of their own; 28 since b5, 29 since V2.6 MCP6"
    );
}
