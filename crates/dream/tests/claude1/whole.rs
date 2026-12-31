//! T-C1-13 d (N10): a dream reads an answer that ended whole, whatever the provider's word, and no other.

use std::sync::Arc;

use svapna_dream::EndReason;
use svapna_provider::FinishKind;

use crate::other::{Reword, Reworded};
use crate::reading::{A, PNPM, Rig, claims, learned, lesson};

/// What svapna learned from one chat whose part gets these answers, and how many of them it asked for.
async fn read(label: &str, reword: Reword, answers: &[A]) -> (Vec<String>, usize) {
    let mut rig = Rig::new(label);
    rig.provider = Arc::new(Reworded(rig.provider.clone(), reword));
    rig.chat("alpha", 0, &lesson("alpha"));
    rig.at(0);
    rig.sc.answer(answers.iter().cloned());
    let tonight = rig.read().await;
    let asked = rig.sc.asked().len();
    let known = claims(&tonight.read).into_iter().map(str::to_owned);
    let known = known.collect();
    tonight.run.drop_run(EndReason::Cancelled).expect("drop");
    (known, asked)
}

fn good() -> A {
    A::Ok(learned("m1", PNPM))
}

#[tokio::test(start_paused = true)]
async fn t13d_a_whole_answer_counts_whatever_its_word() {
    let rows: [(&str, Reword); 2] = [
        ("c1d1", |kind| ("end_turn", kind)),
        ("c1d2", |kind| ("MAX_TOKENS", kind)),
    ];
    for (label, reword) in rows {
        let (known, asked) = read(label, reword, &[good()]).await;
        assert_eq!((known, asked), (vec![PNPM.to_owned()], 1), "{label}");
    }
}

#[tokio::test(start_paused = true)]
async fn t13d_a_cut_answer_is_not_read_though_its_word_is_stop() {
    let rows: [(&str, Reword); 2] = [
        ("c1d3", |_| ("STOP", FinishKind::CutOff)),
        ("c1d4", |_| ("STOP", FinishKind::Other)),
    ];
    for (label, reword) in rows {
        let (known, asked) = read(label, reword, &[good(), good()]).await;
        assert!(known.is_empty(), "{label}: {known:?}");
        assert_eq!(asked, 2, "{label}: asked once more, then left");
    }
}
