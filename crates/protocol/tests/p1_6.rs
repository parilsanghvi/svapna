//! P1.6 protocol cases (I9 and the new wire names), written by the test agent from p1.6-app-tests.md (T-P1.6-88).

use serde_json::{Value, json};
use svapna_protocol::{
    ChatQueueChangedParams, ChatQueueResult, ChatStateChangedParams, InvalidParamsReason,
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
        PROTOCOL_VERSION, 8,
        "P2.8 raised it to 7, the handoff note to 8"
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
