//! A bounded queue of daemon notifications (P1.6 I2, C2, C3), used by the client library and by the app's relay.

use std::collections::{HashSet, VecDeque};

use serde_json::Value;
use svapna_protocol::{
    JsonRpcVersion, Notification, SubscriptionEndedParams, SubscriptionEndedReason, method,
};

/// How many chat events a queue holds (I2).
pub const NOTIFICATION_BOUND: usize = 4_096;

/// Chat events bounded per I2 and C2 (overflow ends that chat's subscription until it re-subscribes); the state notifications (and `chat.workspace`, P2.2 S2, and `rules.status` and `projectConfig.status` per project, P2.4 R7, O1 P4, and `memory.status`, M4 WT5) latest-only; the rest never dropped.
#[derive(Debug)]
pub struct NotificationQueue {
    items: VecDeque<Notification>,
    events: usize,
    bound: usize,
    dropping: HashSet<String>,
}

impl Default for NotificationQueue {
    fn default() -> Self {
        Self::new(NOTIFICATION_BOUND)
    }
}

fn chat_of(n: &Notification) -> Option<&str> {
    n.params.as_ref()?.get("chatId")?.as_str()
}

fn latest_key(n: &Notification) -> Option<String> {
    match n.method.as_str() {
        method::USAGE_TOTALS | method::MEMORY_STATUS => Some(n.method.clone()),
        method::CHAT_STATE_CHANGED
        | method::CHAT_QUEUE_CHANGED
        | method::CHAT_WORKSPACE
        | method::CHAT_AUTO_DEGRADED => Some(format!("{}:{}", n.method, chat_of(n)?)),
        method::RULES_STATUS
        | method::AUTO_NOTICE_STATUS
        | method::PROJECT_CONFIG_STATUS
        | method::PENDING_CHANGED => Some(format!(
            "{}:{}",
            n.method,
            n.params.as_ref()?.get("projectId")?.as_str()?
        )),
        _ => None,
    }
}

impl NotificationQueue {
    /// An empty queue holding at most `bound` chat events.
    #[must_use]
    pub fn new(bound: usize) -> Self {
        Self {
            items: VecDeque::new(),
            events: 0,
            bound,
            dropping: HashSet::new(),
        }
    }

    /// Queues one notification under I2's rules.
    pub fn push(&mut self, n: Notification) {
        if n.method == method::CHAT_EVENT {
            let Some(chat) = chat_of(&n).map(str::to_owned) else {
                return;
            };
            if self.dropping.contains(&chat) {
                return;
            }
            if self.events >= self.bound {
                let before = self.items.len();
                self.items
                    .retain(|q| !(q.method == method::CHAT_EVENT && chat_of(q) == Some(&chat)));
                self.events -= before - self.items.len();
                self.items.push_back(slow_consumer(&chat));
                self.dropping.insert(chat);
                return;
            }
            self.events += 1;
            self.items.push_back(n);
            return;
        }
        if let Some(key) = latest_key(&n) {
            self.items
                .retain(|q| latest_key(q).as_deref() != Some(key.as_str()));
        }
        self.items.push_back(n);
    }

    /// The oldest queued notification.
    pub fn pop(&mut self) -> Option<Notification> {
        let n = self.items.pop_front()?;
        if n.method == method::CHAT_EVENT {
            self.events -= 1;
        }
        Some(n)
    }

    /// The client subscribes to `chat` again: its events are queued from now on (C2).
    pub fn resubscribed(&mut self, chat: &str) {
        self.dropping.remove(chat);
    }

    /// How many notifications are queued.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether nothing is queued.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// The synthetic notification ending a chat's subscription for a slow consumer (I2, C30).
#[must_use]
pub fn slow_consumer(chat: &str) -> Notification {
    let params = SubscriptionEndedParams {
        chat_id: chat.to_owned(),
        reason: SubscriptionEndedReason::SlowConsumer,
    };
    Notification {
        jsonrpc: JsonRpcVersion::V2,
        method: method::CHAT_SUBSCRIPTION_ENDED.to_owned(),
        params: serde_json::to_value(params).ok().filter(Value::is_object),
    }
}
