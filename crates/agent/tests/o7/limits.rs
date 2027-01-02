//! T-USE-35: a setup run under the user's own daily limit.

use serde_json::json;
use svapna_policy::ShellKind;
use svapna_store::{LimitChange, LimitUnit, Provider};

use crate::fix::pv;
use crate::scan;
use crate::script::*;
use crate::world::*;

const WORDS: &str = "You've reached your limit of 2 Gemini calls for today. Run the setup again once the count has started over, or change the limit.";

fn limit(w: &W, calls: Option<u64>) {
    let change = LimitChange {
        provider: Provider::Gemini,
        unit: LimitUnit::Calls,
        value: calls,
    };
    w.store.save_daily_limits(&[change]).expect("saved");
}

/// Any shell will do: the setup run has no command here.
fn opts() -> Opts {
    Opts {
        shell: ShellKind::Powershell,
        ..Opts::default()
    }
}

/// It stops before the call that has no room, and with room the next run ends well.
#[tokio::test]
async fn use35_a_setup_run() {
    let w = W::r("use35");
    limit(&w, Some(2));
    let first = w
        .ob_with(vec![one(sr("w0", "lib")), one(sr("w1", "lib"))], opts())
        .await;
    first.stopped("dailyLimit", "stopped", 2);
    assert_eq!(first.error().1, WORDS);
    let stored = scan::of(&first.seen.messages, "error");
    let want = json!({ "provider": "gemini", "unit": "calls", "amount": 2 });
    assert_eq!(stored[0]["limit"], want);
    assert_eq!(first.results().len(), 2, "both reads have their results");

    let second = w.ob_with(Vec::new(), opts()).await;
    second.stopped("dailyLimit", "stopped", 0);
    assert_eq!(second.error().1, WORDS);
    assert!(second.last_notes().is_empty());

    limit(&w, None);
    let third = w
        .ob_with(vec![one(sr("w0", "lib")), one(pr(pv()))], opts())
        .await;
    third.proposed(&pv(), 2);
    assert_eq!(third.seen.meter[0]["role"], "wake");
}
