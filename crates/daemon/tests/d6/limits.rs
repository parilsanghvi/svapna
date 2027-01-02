//! What a daily limit does to dreams as a window hears of it: `/dream now`, the status, and a limit changed on the page (T-USE-41 to 43, 46).

use serde_json::{Value, json};
use svapna_protocol::ProviderId;
use svapna_store::ModelCall;

use crate::cl::SONNET;
use crate::claude::{on_claude, yes_to_claude};
use crate::claude4::released;
use crate::w::*;

const BOTH: [ProviderId; 2] = ProviderId::ALL;

/// A yes for this provider, whose models dream, and these daily limits.
fn limited(provider: ProviderId, dreams: &str, limits: &str) -> How {
    let (model, yes) = match provider {
        ProviderId::Gemini => ("gemini-helium", YES.to_owned()),
        ProviderId::Claude => (SONNET, yes_to_claude()),
    };
    let name = provider.as_str();
    let limits = if limits.is_empty() {
        String::new()
    } else {
        format!("[daily_limits]\n{name}_{limits}\n")
    };
    let config = format!(
        "[models]\ndream = \"{model}\"\ndreamSkeptic = \"{model}\"\n\n[dreams]\n{yes}{dreams}\n{limits}"
    );
    released(Some(config), &on_claude().0)
}

/// Calls of chats that ended now.
fn others(dd: &Dd, provider: ProviderId, calls: u64, tokens: u64) {
    let row = ModelCall {
        provider: provider.into(),
        model: "m1".to_owned(),
        calls,
        attempts: calls,
        input_tokens: Some(tokens),
        output_tokens: Some(0),
        cached_input_tokens: None,
        cache_write_tokens: None,
        tokens_complete: true,
        role: "wake".to_owned(),
        owner: "task-1".to_owned(),
        chat_id: None,
        tier: None,
    };
    dd.d()
        .daemon
        .store()
        .record_model_call(&row)
        .expect("a row");
}

async fn press(dd: &mut Dd) -> Value {
    dd.a.call("dream.now", json!({})).await["result"].clone()
}

fn refused(why: &str, provider: Option<ProviderId>) -> Value {
    let mut answer = json!({ "started": false, "why": why });
    if let Some(provider) = provider {
        answer["provider"] = json!(provider.as_str());
    }
    answer
}

/// T-USE-42: each refusal names the provider, and comes in its place among the others.
#[tokio::test(flavor = "multi_thread")]
async fn use42_refusals() {
    for provider in BOTH {
        let own = Some(provider);
        let rows = [
            ("calls = 500", "", 450, false, refused("dailyLimit", own)),
            (
                "calls = 500",
                "nightly_tokens = 0\n",
                450,
                false,
                refused("dailyLimit", own),
            ),
            (
                "calls = 500",
                "nightly_tokens = 0\n",
                449,
                false,
                refused("capUsed", None),
            ),
            ("calls = 500", "", 450, true, refused("memoryHeld", None)),
            ("calls = 4", "", 4, false, refused("limitTooSmall", own)),
            ("calls = 0", "", 0, false, refused("limitUnreadable", own)),
        ];
        for (limits, dreams, used, is_held, want) in rows {
            let off = Off::new("use42", "22 15:00");
            off.pc.types("22 14:00", "22 23:00");
            let mut dd = off.start(&limited(provider, dreams, limits)).await;
            others(&dd, provider, used, 0);
            if is_held {
                dd.memory_held().await;
            }
            assert_eq!(press(&mut dd).await, want, "{limits} {dreams}");
            dd.to("22 16:00").await;
            assert_eq!((dd.tf.all().len(), dd.runs().len()), (0, 0), "{limits}");
            dd.stop().await;
        }
    }
}

/// T-USE-42 and 46: a file whose limits can't be read refuses before everything else.
#[tokio::test(flavor = "multi_thread")]
async fn use42_a_file_that_cant_be_read() {
    for (config, is_held) in [
        (format!("daily_limits = 5\n{}", config(YES)), false),
        ("[models\n".to_owned(), false),
        ("[models\n".to_owned(), true),
    ] {
        let off = Off::new("use42f", "22 15:00");
        off.pc.types("22 14:00", "22 23:00");
        let how = How {
            config: Some(config.clone()),
            ..How::default()
        };
        let mut dd = off.start(&how).await;
        if is_held {
            dd.memory_held().await;
        }
        let want = refused("limitUnreadable", Some(ProviderId::Gemini));
        assert_eq!(press(&mut dd).await, want, "{config}");
        dd.to("23 23:30").await;
        assert_eq!(dd.tf.all().len(), 0, "{config}");
        dd.stop().await;
    }
}

/// T-USE-43: once a request was measured, the answer says what it needs and what a fifth of the limit is.
#[tokio::test(flavor = "multi_thread")]
async fn use43_the_size_it_needs() {
    let off = Off::new("use43", "22 15:00");
    off.pc.types("22 14:00", "22 23:00");
    let mut dd = off
        .start(&limited(ProviderId::Gemini, "", "tokens = 100_000"))
        .await;
    assert_eq!(press(&mut dd).await, json!({ "started": true }));
    until("the count", || !dd.tf.all().is_empty()).await;
    dd.to("22 15:30").await;
    assert_eq!(dd.tf.requests().len(), 0, "it was only measured");
    let again = press(&mut dd).await;
    let size = json!({ "needed": 34_000, "share": 20_000 });
    let want =
        json!({ "started": false, "why": "limitTooSmall", "provider": "gemini", "size": size });
    assert_eq!(again, want);
    dd.stop().await;
}

/// T-USE-41: a night that waits for midnight says so, and goes on then.
#[tokio::test(flavor = "multi_thread")]
async fn use41_the_status_while_it_waits() {
    let mut dd = Dd::with(
        "use41",
        "22 21:55",
        &limited(ProviderId::Gemini, "", "calls = 50"),
    )
    .await;
    others(&dd, ProviderId::Gemini, 45, 0);
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "waiting dailyLimit 0");
    let status = dd.a.call("dream.status", json!({})).await["result"].clone();
    assert_eq!(status["provider"], "gemini");
    dd.to("22 23:59").await;
    assert_eq!(dd.tf.all().len(), 0);
    assert!(
        told(&dd.a).contains(&"waiting dailyLimit 0".to_owned()),
        "the window heard it by itself"
    );
    dd.to("23 00:30").await;
    assert_eq!(dd.tf.keys(), ["r1", "g1", "a1", "s1", "v1"]);
    let status = dd.a.call("dream.status", json!({})).await["result"].clone();
    assert_eq!(
        (&status["state"], status.get("provider")),
        (&json!("idle"), None)
    );
    dd.stop().await;
}

/// T-USE-41 and 18: a limit that is raised on the page lets the waiting night go on at once.
#[tokio::test(flavor = "multi_thread")]
async fn use41_a_higher_limit() {
    let mut dd = Dd::with(
        "use41h",
        "22 21:55",
        &limited(ProviderId::Gemini, "", "calls = 50"),
    )
    .await;
    others(&dd, ProviderId::Gemini, 45, 0);
    dd.to("22 22:30").await;
    assert_eq!(dd.status().await, "waiting dailyLimit 0");
    let change = json!({ "provider": "gemini", "unit": "calls", "value": 500 });
    let saved =
        dd.a.call("usage.setLimits", json!({ "changes": [change] }))
            .await;
    assert_eq!(saved["result"], json!({}), "{saved}");
    until("the first question", || dd.tf.sent().len() == 1).await;
    dd.to("22 22:59").await;
    assert_eq!(dd.tf.keys(), ["r1", "g1", "a1", "s1", "v1"]);
    dd.stop().await;
}

/// T-USE-64: a trial's calls are rows like any other, and the user's limit holds for them and stays as it is.
#[tokio::test(flavor = "multi_thread")]
async fn use64_a_trial_night() {
    let off = crate::trial::off("use64", "22 21:55");
    let text = format!("{MODELS}\n[daily_limits]\ngemini_calls = 15\n");
    let how = How {
        config: Some(text.clone()),
        ..crate::trial::trial()
    };
    let mut dd = off.start(&how).await;
    dd.to("22 23:30").await;
    assert_eq!(
        dd.tf.keys(),
        ["r1", "g1"],
        "two thirds of a fifth of fifteen"
    );
    assert_eq!(
        std::fs::read_to_string(dd.off().config_file()).expect("the config"),
        text
    );
    let page = dd.a.call("usage.get", json!({})).await["result"].clone();
    let gemini = &page["providers"][0];
    assert_eq!(gemini["used"]["calls"], 2);
    let today = &gemini["periods"]["today"];
    assert_eq!(
        (&today[0]["role"], &today[0]["calls"]),
        (&json!("dream"), &json!(2))
    );
    let store = dd.d().daemon.store();
    others(&dd, ProviderId::Gemini, 12, 0);
    assert!(
        store.look(svapna_store::Provider::Gemini).is_ok(),
        "fourteen used"
    );
    others(&dd, ProviderId::Gemini, 1, 0);
    assert!(store.look(svapna_store::Provider::Gemini).is_err());
    dd.stop().await;
}
