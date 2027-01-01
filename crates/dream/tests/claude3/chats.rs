//! What a dream reads of a chat on Claude, and a part of a chat that Claude declines to read.

use std::sync::Arc;

use serde_json::json;
use svapna_dream::EndReason;
use svapna_provider::{
    Call, CallRequest, Counted, Decide, DecideRequest, Event, EventStream, ModelCapabilities,
    Provider, ProviderError,
};
use tokio::sync::mpsc;

use crate::reading::{A, PNPM, RULE, Rig, claims, learned, lesson};
use crate::talk::Script;

/// Gemini's client underneath; what Google blocks, this one declines.
struct Declining(Arc<dyn Provider>);

impl Provider for Declining {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        self.0.capabilities(model)
    }

    fn call(&self, request: CallRequest) -> Call {
        let Call { mut events, usage } = self.0.call(request);
        let (out, received) = mpsc::unbounded_channel();
        let driver = async move {
            while let Some(event) = events.next().await {
                let event = match event {
                    Event::Error(ProviderError::Blocked { .. }) => {
                        Event::Error(ProviderError::Declined {
                            category: Some("cyber".to_owned()),
                            explanation: Some("No.".to_owned()),
                        })
                    }
                    other => other,
                };
                let _ = out.send(event);
            }
        };
        Call {
            events: EventStream::new(received, Box::pin(driver)),
            usage,
        }
    }

    fn decide(&self, request: DecideRequest) -> Decide {
        self.0.decide(request)
    }

    fn count(&self, request: CallRequest) -> Counted {
        self.0.count(request)
    }

    fn estimate(&self, request: &CallRequest) -> u64 {
        self.0.estimate(request)
    }

    fn counts_judged(&self, model: &str) -> bool {
        self.0.counts_judged(model)
    }
}

/// The questions about two chats, what was learned, and which parts failed; the first chat is blocked or declined.
async fn read(label: &str, declines: bool) -> (Vec<String>, Vec<String>, String) {
    let mut rig = Rig::new(label);
    if declines {
        rig.provider = Arc::new(Declining(Arc::clone(&rig.provider)));
    }
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.chat("beta", 1, &lesson("beta"));
    rig.at(0);
    rig.sc.wild(|sent| {
        if sent.text.contains("alpha") {
            A::Blocked
        } else {
            A::Ok(learned("m1", PNPM))
        }
    });
    let tonight = rig.read().await;
    assert!(tonight.stop.is_none(), "the dream goes on");
    let known = claims(&tonight.read).into_iter().map(str::to_owned);
    let known = known.collect();
    let failed = tonight.read.failed.len().to_string();
    tonight.run.drop_run(EndReason::Cancelled).expect("drop");
    (rig.sc.asked(), known, failed)
}

#[tokio::test(start_paused = true)]
async fn t40_a_part_that_is_declined_counts_as_one_that_is_blocked() {
    let blocked = read("c3d40a", false).await;
    let declined = read("c3d40b", true).await;
    assert_eq!((&declined.1, &declined.2), (&blocked.1, &blocked.2));
    assert_eq!(declined.1, [PNPM], "the other chat is read");
    let of = |asked: &[String]| asked.iter().filter(|one| one.contains("alpha")).count();
    assert_eq!(of(&blocked.0), 2, "the short form too: {:?}", blocked.0);
    assert_eq!(
        of(&declined.0),
        1,
        "never in another form: {:?}",
        declined.0
    );
}

#[tokio::test(start_paused = true)]
async fn t30_a_dream_reads_no_reasoning_and_no_note() {
    let rig = Rig::new("c3d30");
    let thought = json!({ "type": "thinking", "thinking": "CLTHINK", "signature": "CLSIG" });
    let part = |index: u32, text: &str| json!({ "type": "partEnd", "messageId": "answer", "partIndex": index, "text": text });
    let mut reasoning = part(0, "");
    reasoning["provider"] = thought;
    let note = json!({
        "type": "agentNote", "messageId": "answer", "partIndex": 1, "text": "CLNOTE",
    });
    let script = Script::new()
        .typed(&format!("alpha: {RULE}."))
        .raw(json!({ "type": "messageStarted", "messageId": "answer", "model": "claude-sonnet-5-6" }))
        .raw(reasoning)
        .raw(note)
        .raw(part(2, "I used pnpm."))
        .close();
    rig.chat("alpha", 0, &script);
    rig.at(0);
    rig.sc.wild(|_| A::Ok(learned("m1", PNPM)));
    let tonight = rig.read().await;
    assert_eq!(claims(&tonight.read), [PNPM]);
    let sent = rig.sc.take();
    assert!(!sent.is_empty());
    for one in sent {
        let body = one.body.to_string();
        assert!(body.contains("I used pnpm."), "{body}");
        for word in ["CLTHINK", "CLSIG", "CLNOTE"] {
            assert!(!body.contains(word), "{word}: {body}");
        }
    }
    tonight.run.drop_run(EndReason::Cancelled).expect("drop");
}
