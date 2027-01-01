//! A build that leaves an outdated Claude out of Auto's checks, and the end check that needs no measuring (T-C6-16, 27).

use serde_json::{Value, json};

use crate::a3::{always, never};
use crate::cl::{SONNET, says};
use crate::h::{HELIUM, How, last};
use crate::looks::{ALLOW, Look, asks_because, auto, card, checked_on_claude, gemini_checks, runs};
use crate::pick::{as_it_is, is_refused, jobs, named, picks, set_job, sets, text};
use crate::support::say;

/// The product's build, as far as Sonnet's results file isn't there or is out of date.
fn outdated() -> How {
    How::default()
}

#[tokio::test]
async fn c6_t16_t27_an_update_with_an_old_results_file() {
    if svapna_judge::is_measured(SONNET) {
        // The build's own list has Sonnet, so no seam can take it away.
        return;
    }
    for is_picked in [true, false] {
        let how = How::wake(SONNET).released();
        let (w, t, mut c, chat) = auto("c6t16", how).await;
        if is_picked {
            sets(&mut c, "autoChecks", &json!(SONNET)).await;
        }
        t.push([runs("toolu_1", "echo ONE"), says(ALLOW), says("Done.")]);
        crate::a3::run(&t, &mut c, &chat.id, never).await;
        t.wait_idle(&chat.id).await;
        assert_eq!(checked_on_claude(&t).len(), 1);
        drop(c);

        let t = {
            let how = as_it_is(&t, &outdated().on(&w));
            t.restart(&how).await
        };
        let mut c = t.client().await;
        t.push([runs("toolu_2", "echo TWO"), says("Done.")]);
        let events = crate::a3::run(&t, &mut c, &chat.id, always("deny")).await;
        asks_because(&card(&events), "notMeasured");
        let told = last(&events, "autoCheckOff");
        assert_eq!(
            (&told["cause"], &told["model"]),
            (&json!("notMeasured"), &json!(SONNET))
        );
        t.wait_idle(&chat.id).await;
        let before = text(&t);
        let now = jobs(&mut c).await;
        assert_eq!(now["autoChecks"]["offered"], json!([HELIUM]), "{now}");
        assert_eq!(now["endCheck"]["offered"], json!([HELIUM, SONNET]), "{now}");
        let answer = set_job(&mut c, "autoChecks", &json!(SONNET)).await;
        is_refused(&answer, "notReleased");
        assert_eq!(text(&t), before, "nothing is written");
        let kept = is_picked.then(|| SONNET.to_owned());
        assert_eq!(named(&t, "judgeStrong"), kept, "the user's choice stays");
        sets(&mut c, "endCheck", &json!(SONNET)).await;
        sets(&mut c, "endCheck", &Value::Null).await;
        assert_eq!(checked_on_claude(&t).len(), 1, "no request to Claude");
        assert!(t.tt.requests().is_empty(), "none to Gemini");

        if !is_picked {
            picks(&mut c, &chat.id, HELIUM).await;
            gemini_checks(&t, Look::Sure, ALLOW);
            t.tt.push_all([crate::a3::rs("echo THREE"), say("Done.")]);
            let events = crate::a3::run(&t, &mut c, &chat.id, never).await;
            assert_eq!(last(&events, "toolResult")["outcome"], "ok", "{events:#?}");
            t.wait_idle(&chat.id).await;
            picks(&mut c, &chat.id, SONNET).await;
        }
        drop(c);

        let t = {
            let how = as_it_is(&t, &outdated().released().on(&w));
            t.restart(&how).await
        };
        let mut c = t.client().await;
        t.push([runs("toolu_4", "echo FOUR"), says(ALLOW), says("Done.")]);
        crate::a3::run(&t, &mut c, &chat.id, never).await;
        assert_eq!(
            checked_on_claude(&t).len(),
            2,
            "it works without a new pick"
        );
        let now = jobs(&mut c).await;
        assert_eq!(
            now["autoChecks"]["offered"],
            json!([HELIUM, SONNET]),
            "{now}"
        );
        t.done();
    }
}
