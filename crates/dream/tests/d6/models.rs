//! T-D6-37 and 43: which model is asked, and a skeptic whose model is out.

use serde_json::json;
use svapna_dream::{Asked, Models, Over, Pause, Stop};

use crate::rig::*;
use crate::tf::*;

const SKEPTIC_OK: A = A::Ok(4_500, 3_500);

/// The user never agreed to its provider (D10a CO5).
const NO_YES: Asked = Asked::Stop(Stop::Paused(Pause::Provider));

fn asked_models(rig: &Rig) -> Vec<String> {
    let all = rig.tf.all().into_iter();
    all.map(|seen| format!("{} {}", seen.key, seen.model))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn t37_each_role_asks_its_own_model() {
    for (dream, skeptic) in [("m1", "m1"), ("m1", "j1"), ("d1", "m1"), ("d1", "k1")] {
        let mut rig = Rig::new("t37");
        rig.models = Models {
            dream: dream.to_owned(),
            skeptic: skeptic.to_owned(),
        };
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        rig.go(&mut caller, &["r1", "a1", "s1", "v1"]).await;
        let want = [("r1", dream), ("a1", dream), ("s1", skeptic), ("v1", dream)]
            .map(|(key, model)| format!("{key} {model}"));
        let twice: Vec<String> = want
            .iter()
            .flat_map(|one| [one.clone(), one.clone()])
            .collect();
        assert_eq!(asked_models(&rig), twice, "each count and its request");
        for (row, (key, model)) in rig.meter().iter().zip([
            ("dream", dream),
            ("dream", dream),
            ("dreamSkeptic", skeptic),
            ("dream", dream),
        ]) {
            assert_eq!((&row["role"], &row["model"]), (&json!(key), &json!(model)));
        }
        assert!(!rig.standing.skeptic_replaced(run.id()));
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t37_h_a_provider_that_isnt_agreed_gets_nothing() {
    let rig = Rig::new("t37h");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.checks.not_agreed(SKEPTIC);
    rig.go(&mut caller, &["a1"]).await;
    for key in ["s1", "s2"] {
        assert_eq!(ask(&mut caller, &call(key).0).await, NO_YES, "{key}");
    }
    rig.go(&mut caller, &["v1"]).await;
    assert!(
        rig.tf.all().iter().all(|seen| seen.model == DREAM),
        "{:?}",
        asked_models(&rig)
    );
    assert_eq!(rig.tf.requests().len(), 2);
    assert!(!rig.standing.skeptic_replaced(run.id()));
    let roles: Vec<_> = rig
        .meter()
        .into_iter()
        .map(|row| row["role"].clone())
        .collect();
    assert_eq!(roles, ["dream", "dream"]);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t37_h_a_yes_withdrawn_during_the_count() {
    let rig = Rig::new("t37during");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let checks = rig.checks.clone();
    rig.tf.at_count(move || checks.not_agreed(SKEPTIC));
    assert_eq!(ask(&mut caller, &call("s1").0).await, NO_YES);
    assert_eq!(
        asked_models(&rig),
        [format!("s1 {SKEPTIC}")],
        "its count, and no request to anyone"
    );
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t37_a_dream_model_that_isnt_agreed_pauses_the_run() {
    let rig = Rig::new("t37none");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    rig.checks.not_agreed(DREAM);
    for key in ["r1", "a1"] {
        let asked = ask(&mut caller, &call(key).0).await;
        assert_eq!(asked, NO_YES, "{key}");
    }
    assert_eq!(rig.tf.all().len(), 0);
    rig.finish();
}

#[tokio::test(start_paused = true)]
async fn t43_the_skeptics_model_is_out() {
    for out in [DAY, BAD_KEY, NO_MODEL] {
        let what = format!("{out:?}");
        let rig = Rig::new("t43");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        rig.go(&mut caller, &["a1"]).await;
        let asked = rig.with(&mut caller, "s1", [out, SKEPTIC_OK]).await;
        assert!(
            good(&asked),
            "{what}: no debate ends without a skeptic: {asked:?}"
        );
        rig.go(&mut caller, &["v1", "a2", "s2", "v2"]).await;
        let sent = rig.tf.requests();
        let models: Vec<_> = sent.iter().map(|seen| seen.model.as_str()).collect();
        assert_eq!(
            models,
            [DREAM, SKEPTIC, DREAM, DREAM, DREAM, DREAM, DREAM],
            "{what}"
        );
        let text = |n: usize| {
            let body: serde_json::Value = serde_json::from_slice(&sent[n].body).expect("json");
            body["contents"].clone()
        };
        assert_eq!(text(1), text(2), "{what}: the same question");
        assert_eq!(
            (rig.tf.counts(), rig.lines(&run).len()),
            (7, 14),
            "{what}: a count each"
        );
        let meter = rig.meter();
        assert_eq!(
            (&meter[2]["role"], &meter[2]["model"]),
            (&json!("dreamSkeptic"), &json!(DREAM))
        );
        assert_eq!(caller.over(), None, "{what}: the night isn't ended");
        assert!(
            rig.standing.skeptic_replaced(run.id()),
            "{what}: for the note"
        );
        rig.assert_spent(&what, N22, 52_000);
        rig.go(&mut rig.caller(&run), &["s3"]).await;
        assert_eq!(
            rig.tf.requests()[7].model,
            DREAM,
            "{what}: after a pause, too"
        );
        run.drop_run(svapna_dream::EndReason::Cancelled)
            .expect("drop");
        drop(run);
        let run = rig.begin();
        rig.go(&mut rig.caller(&run), &["s4"]).await;
        assert_eq!(
            rig.tf.requests()[8].model,
            SKEPTIC,
            "{what}: the next run tries it first"
        );
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t43_a_count_the_skeptics_model_refuses() {
    for status in [401, 404] {
        let rig = Rig::new("t43count");
        let run = rig.begin();
        let mut caller = rig.caller(&run);
        rig.tf.count([N::Status(status)]);
        rig.go(&mut caller, &["s1"]).await;
        assert_eq!(rig.tf.requests()[0].model, DREAM, "{status}");
        rig.finish();
    }
}

#[tokio::test(start_paused = true)]
async fn t43_both_models_are_out_or_the_skeptics_fails() {
    let rig = Rig::new("t43both");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let asked = rig.with(&mut caller, "s1", [DAY, DAY]).await;
    assert_eq!(asked, Asked::Stop(Stop::Over(Over::Quota)));
    assert_eq!((rig.ends(&run).len(), rig.spent(N22)), (0, 0));
    rig.finish();

    let rig = Rig::new("t43fails");
    let run = rig.begin();
    let mut caller = rig.caller(&run);
    let errors = [
        A::Fails(500, None),
        A::Fails(500, None),
        A::Fails(500, None),
    ];
    assert_eq!(
        rig.with(&mut caller, "s1", errors).await,
        Asked::Stop(Stop::Retry)
    );
    assert!(rig.tf.all().iter().all(|seen| seen.model == SKEPTIC));
    assert!(!rig.standing.skeptic_replaced(run.id()));
    rig.finish();
}
