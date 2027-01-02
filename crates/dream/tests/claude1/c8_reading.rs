//! Reading a chat on Claude when it declines a part or breaks the answer's format (T-C8-22, 25, 26).

use std::sync::Arc;

use svapna_dream::reading::Read;
use svapna_dream::{Over, Stop};
use svapna_provider::{
    Call, CallRequest, Counted, Decide, DecideRequest, Event, EventStream, FinishKind,
    ModelCapabilities, Provider, ProviderError,
};
use svapna_store::{Looked, Pass};
use tokio::sync::mpsc;

use crate::reading::{A, PNPM, Rig, claims, learned, lesson, lesson_of, long};

/// Gemini's client underneath, with Claude's words: a blocked prompt is declined, and a cut answer broke the format.
struct AsClaude(Arc<dyn Provider>);

fn in_claudes_words(event: Event) -> Event {
    match event {
        Event::Error(ProviderError::Blocked { .. }) => Event::Error(ProviderError::Declined {
            category: None,
            explanation: None,
        }),
        Event::Finished {
            kind: FinishKind::CutOff,
            ..
        } => Event::Error(ProviderError::MalformedAnswer),
        other => other,
    }
}

impl Provider for AsClaude {
    fn capabilities(&self, model: &str) -> ModelCapabilities {
        self.0.capabilities(model)
    }

    fn call(&self, request: CallRequest, pass: Pass) -> Call {
        let Call { mut events, usage } = self.0.call(request, pass);
        let (out, received) = mpsc::unbounded_channel();
        let driver = async move {
            while let Some(event) = events.next().await {
                let _ = out.send(in_claudes_words(event));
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

fn rig(label: &str) -> Rig {
    let mut rig = Rig::new(label);
    rig.provider = Arc::new(AsClaude(Arc::clone(&rig.provider)));
    rig
}

const DECLINED: A = A::Blocked;

fn broken() -> A {
    A::Cut(learned("m1", PNPM).to_string())
}

fn ok() -> A {
    A::Ok(learned("m1", PNPM))
}

/// How many parts failed, and what was learned.
fn came(read: &Read) -> (usize, Vec<&str>) {
    (read.failed.len(), claims(read))
}

/// The part isn't asked for again tonight, in no form and after no restart, and the others go on.
#[tokio::test(start_paused = true)]
async fn c8_t25_a_declined_part_is_asked_once_a_night() {
    let mut rig = rig("c8t25");
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.chat("beta", 10, &lesson("beta"));
    rig.at(0);
    rig.sc.answer([DECLINED, A::Down]);
    let first = rig.read().await;
    assert_eq!(first.stop, Some(Stop::Retry));
    assert_eq!(rig.sc.asked(), ["F alpha", "F beta"], "no short form");
    drop(first);
    rig.restart();
    rig.sc.answer([ok()]);
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F beta"], "after a restart");
    assert_eq!(came(&tonight.read), (1, vec![PNPM]));
    let events = rig.own(&rig.commit(tonight));
    assert_eq!(events, ["failed alpha 1 3 2026-12-22", "mark beta 3"]);
}

/// The chat isn't marked as read past the part before the third night.
#[tokio::test(start_paused = true)]
async fn c8_t25_three_nights_of_a_declined_part() {
    let rig = rig("c8t25n");
    let chat = rig.chat("alpha", 0, &lesson("alpha"));
    for night in 0..2 {
        rig.sc.answer([DECLINED]);
        rig.night(night).await;
        assert_eq!(rig.sc.asked(), ["F alpha"], "night {night}");
        assert_eq!(rig.state().watermarks.get(&chat), None, "night {night}");
    }
    rig.sc.answer([DECLINED]);
    rig.night(2).await;
    assert_eq!(rig.sc.asked(), ["F alpha"]);
    assert_eq!(rig.state().watermarks.get(&chat), Some(&3), "it is skipped");
    rig.night(3).await;
    assert_eq!(rig.sc.asked(), [""; 0]);
}

/// A part declined on one night is read on the next, as after a switch to another provider.
#[tokio::test(start_paused = true)]
async fn c8_t25_another_night_may_read_it() {
    let rig = rig("c8t25m");
    let chat = rig.chat("alpha", 0, &lesson("alpha"));
    rig.sc.answer([DECLINED]);
    rig.night(0).await;
    rig.sc.answer([ok()]);
    rig.night(1).await;
    assert_eq!(rig.sc.asked(), ["F alpha", "F alpha"]);
    assert_eq!(rig.state().watermarks.get(&chat), Some(&3));
}

/// After three in a row nothing more is asked, and what wasn't asked didn't fail.
#[tokio::test(start_paused = true)]
async fn c8_t26_three_declined_chats_in_a_row() {
    let rig = rig("c8t26");
    let names = ["alpha", "beta", "gamma", "delta"];
    let first = [0, 10, 20, 30];
    let chats = [0, 1, 2, 3].map(|n| rig.chat(names[n], first[n], &lesson(names[n])));
    rig.at(0);
    rig.sc.answer([DECLINED, DECLINED, DECLINED]);
    let tonight = rig.read().await;
    assert_eq!(tonight.stop, Some(Stop::Over(Over::Declined)));
    assert_eq!(rig.sc.asked(), ["F alpha", "F beta", "F gamma"]);
    let failed = |n: usize| tonight.read.failed.contains_key(&chats[n]);
    assert_eq!([0, 1, 2, 3].map(failed), [true, true, true, false]);
}

/// X3 and D4 CA2: an answer that broke its format is a bad answer, so the whole part is asked for once more.
#[tokio::test(start_paused = true)]
async fn c8_t22_a_broken_format_gets_one_repeat() {
    for (row, answers, forms, is_read) in [
        (
            "then a good one",
            vec![broken(), ok()],
            ["F alpha"; 2],
            true,
        ),
        ("twice", vec![broken(), broken()], ["F alpha"; 2], false),
        (
            "after bad words",
            vec![A::bad(), broken()],
            ["F alpha"; 2],
            false,
        ),
        (
            "then declined",
            vec![broken(), DECLINED],
            ["F alpha"; 2],
            false,
        ),
    ] {
        let rig = rig("c8t22");
        rig.chat("alpha", 0, &lesson("alpha"));
        rig.at(0);
        // A spare answer for a call that shouldn't come.
        rig.sc.wild(|_| A::nothing());
        rig.sc.answer(answers);
        let tonight = rig.read().await;
        assert_eq!(rig.sc.asked(), forms, "{row}");
        let wanted = if is_read {
            (0, vec![PNPM])
        } else {
            (1, vec![])
        };
        assert_eq!(came(&tonight.read), wanted, "{row}");
    }
}

/// The parts before a declined one are read, and those after it wait.
#[tokio::test(start_paused = true)]
async fn c8_t25_a_declined_part_in_the_middle() {
    let rig = rig("c8t25p");
    let chat = rig.chat("alpha", 0, &long("alpha", 3));
    rig.at(0);
    let mut n = 0;
    rig.sc.wild(move |sent| {
        n += 1;
        if n == 2 { DECLINED } else { lesson_of(sent) }
    });
    let tonight = rig.read().await;
    assert_eq!(rig.sc.asked(), ["F alpha", "F alpha"]);
    assert_eq!(tonight.read.watermarks.get(&chat), Some(&4));
    assert_eq!(tonight.read.failed[&chat].from, 5);
}
