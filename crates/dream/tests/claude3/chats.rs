//! What a dream reads of a chat on Claude, and a part of a chat that Claude declines to read.

use std::sync::Arc;

use serde_json::json;
use svapna_dream::EndReason;
use svapna_provider::{
    Call, CallRequest, Counted, Decide, DecideRequest, Event, EventStream, ModelCapabilities,
    Provider, ProviderError,
};
use svapna_store::{Looked, Pass};
use tokio::sync::mpsc;

use crate::reading::{A, PNPM, RULE, Rig, claims, learned, lesson};
use crate::talk::Script;

/// Gemini's client underneath; what Google blocks, this one declines.
struct Declining(Arc<dyn Provider>);

impl Provider for Declining {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        self.0.capabilities(model)
    }

    fn call(&self, request: CallRequest, pass: Pass) -> Call {
        let Call { mut events, usage } = self.0.call(request, pass);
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

    fn decide(&self, request: DecideRequest, pass: Pass) -> Decide {
        self.0.decide(request, pass)
    }

    fn count(&self, request: CallRequest, looked: &Looked) -> Counted {
        self.0.count(request, looked)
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

/// An answer of the agent's in these parts, and how it ended.
fn answered(script: Script, id: &str, parts: &[&str], end: &str) -> Script {
    let started =
        json!({ "type": "messageStarted", "messageId": id, "model": "claude-sonnet-5-6" });
    let parts = parts.iter().enumerate();
    let script = parts.fold(script.raw(started), |script, (index, text)| {
        script.raw(json!({ "type": "partEnd", "messageId": id, "partIndex": index, "text": text }))
    });
    script.raw(json!({ "type": "messageEnded", "messageId": id, "finishReason": end }))
}

/// What Claude had said before it declined is in no question of a dream; everything around it is, and so is an answer that was only cut off.
#[tokio::test(start_paused = true)]
async fn t34_a_dream_reads_nothing_of_a_declined_answer() {
    for declined in [&["GONE-1"][..], &["GONE-1", "GONE-2"]] {
        let rig = Rig::new("c3d34");
        let script = Script::new().typed(&format!("alpha: {RULE}."));
        let script = answered(script, "first", &["I looked first."], "end_turn");
        let script = script.typed("Now the second thing.");
        let script = answered(script, "declined", declined, "declined");
        let script = script.typed("Try it another way.");
        let script = answered(script, "cut", &["I was halfway"], "interruptedByUser");
        let script = answered(
            script.typed("Go on."),
            "last",
            &["I used pnpm."],
            "end_turn",
        );
        rig.chat("alpha", 0, &script.close());
        rig.at(0);
        rig.sc.wild(|_| A::Ok(learned("m1", PNPM)));
        let tonight = rig.read().await;
        assert_eq!(claims(&tonight.read), [PNPM]);
        let sent = rig.sc.take();
        assert!(!sent.is_empty());
        for one in sent {
            let body = one.body.to_string();
            assert!(!body.contains("GONE"), "{declined:?}: {body}");
            for kept in [
                "I looked first.",
                "Now the second thing.",
                "Try it another way.",
                "I was halfway",
                "I used pnpm.",
            ] {
                assert!(body.contains(kept), "{kept}: {body}");
            }
        }
        tonight.run.drop_run(EndReason::Cancelled).expect("drop");
    }
}
