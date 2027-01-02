//! A provider that declines a grouping or a role of a debate: paid once a night, also over a restart (T-C8-25, 26).

use std::sync::Arc;

use svapna_dream::reading::Observation;
use svapna_dream::{Over, Stop};
use svapna_provider::{
    Call, CallRequest, Counted, Decide, DecideRequest, Event, EventStream, FinishKind,
    ModelCapabilities, Provider, ProviderError,
};
use svapna_store::{Looked, Pass};
use tokio::sync::mpsc;

use crate::cast::*;
use crate::rig::*;
use crate::say::*;

/// Gemini's client underneath; an answer cut at its limit stands for one that Claude declined.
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
                    Event::Finished {
                        kind: FinishKind::CutOff,
                        ..
                    } => Event::Error(ProviderError::Declined {
                        category: None,
                        explanation: None,
                    }),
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

/// A third preference, so that a third debate is due.
const TABS: Fix = Fix {
    claim: "Use tabs.",
    ..PNPM
};

fn declining(label: &str) -> Rig {
    let mut rig = Rig::new(label);
    rig.provider = Arc::new(Declining(Arc::clone(&rig.provider)));
    rig
}

fn no() -> A {
    A::Cut("half an ans".to_owned())
}

fn read() -> [Observation; 2] {
    ["TK1 d0 typed", "TK2 d0 typed @15:00"].map(|one| seen(&PNPM, one))
}

/// Without one of the roles there is no verdict: the candidate waits, and tonight nobody asks again.
#[tokio::test(start_paused = true)]
async fn c8_t25_a_declined_role() {
    let now = at(0, "22:05");
    for (n, asked) in ["GA", "GAS", "GASV"].into_iter().enumerate() {
        let mut rig = declining("c8t25d");
        rig.sc.answer([A::Same]);
        rig.sc
            .answer(three(&memory(&PNPM), &val("accept")).into_iter().take(n));
        rig.sc.answer([no()]);
        let (run, out) = rig.try_debates(&now, 0, &read()).await;
        assert_eq!((&*out.asked(), out.stop), (asked, None));
        assert!(out.debated.outcomes.is_empty(), "{asked}: a verdict");
        drop(run);
        rig.restart();
        rig.sc.maybe(no());
        let (run, out) = rig.try_debates(&now, 0, &read()).await;
        assert!(run.resumed(), "{asked}");
        assert_eq!(out.asked(), "", "{asked}: asked again after a restart");
        rig.end(run, out);
        assert_eq!(stands(&rig.one(&PNPM)), "open failed 1", "{asked}");

        rig.sc.answer(three(&memory(&PNPM), &val("accept")));
        let out = rig.debates(1, &[]).await;
        assert_eq!(out.asked(), "ASV", "{asked}: the next night");
        assert_eq!(stands(&rig.one(&PNPM)), "open(accept)", "{asked}");
    }
}

/// The new ones wait for another night, and the declined question isn't repeated in this one.
#[tokio::test(start_paused = true)]
async fn c8_t25_a_declined_grouping() {
    let rig = declining("c8t25g");
    rig.sc.answer([no()]);
    let out = rig.night(0, &read()).await;
    assert_eq!((&*out.asked(), out.stop), ("G", None), "no second try");
    let waiting = rig.all();
    assert_ne!(waiting, [] as [std::string::String; 0]);
    assert!(
        waiting.iter().all(|line| line.ends_with(" failed 1")),
        "{waiting:?}"
    );
}

/// DN2: the declined grouping is paid once, also when the steps begin again in the same night.
#[tokio::test(start_paused = true)]
async fn c8_t25_a_declined_grouping_after_a_restart() {
    let now = at(0, "22:05");
    let mut rig = declining("c8t25r");
    rig.sc.answer([no()]);
    let (run, out) = rig.try_night(&now, 0, &read()).await;
    assert_eq!(out.asked(), "G");
    drop(run);
    rig.restart();
    rig.sc.maybe(no());
    let (run, out) = rig.try_night(&now, 0, &read()).await;
    assert!(run.resumed());
    assert_eq!(out.asked(), "", "it is asked and paid for again");
    rig.end(run, out);
    let waiting = rig.all();
    let has_failed = |line: &String| line.ends_with(" failed 1");
    assert!(
        !waiting.is_empty() && waiting.iter().all(has_failed),
        "{waiting:?}"
    );
    rig.sc.answer([A::Same]);
    let out = rig.night(1, &[]).await;
    assert_eq!(out.asked(), "G", "the next night asks about both together");
    assert_eq!(rig.one(&PNPM).proofs.len(), 2, "{:?}", rig.all());
}

/// Three in a row, a grouping among them, end the model steps; the candidates that weren't debated didn't fail.
#[tokio::test(start_paused = true)]
async fn c8_t26_three_in_a_row() {
    let rig = declining("c8t26");
    let all = [(C1, &PNPM), (C2, &SHIP), (W, &TABS)];
    rig.put(all.map(|(id, fix)| put(&cand(id, fix, TWO))));
    let more = seen(&SHORT, "TK4 d0 typed");
    rig.sc.answer([no(), no(), no()]);
    let out = rig.debates(0, &[more]).await;
    assert_eq!(out.asked(), "GAA");
    assert_eq!(out.stop, Some(Stop::Over(Over::Declined)));
    let failed = all
        .iter()
        .filter(|(_, fix)| stands(&rig.one(fix)).contains("failed"));
    assert_eq!(failed.count(), 2, "{:?}", rig.all());
}
