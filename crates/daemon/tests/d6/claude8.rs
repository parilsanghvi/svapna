//! Dreams on Claude in the daemon: when the build allows them, the arguing side without a yes, the card, the note and the usual night (T-C8-02, 08 to 10, 26 to 28, 30 and 32).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_provider::clock::BoxFuture;
use svapna_store::{ModelCall, Store};

use crate::cl::{self, COUNT, Cl, MESSAGES, OPUS, Reply, SONNET};
use crate::claude::{claude_key, models, not_released, on_claude, updated, yes_to_claude};
use crate::claude4::{
    Claude, agrees, both, file, is_applied, needs_yes, pick, released, settings, shown, yes_to_both,
};
use crate::lab::{Home, MARK};
use crate::nodes::PA;
use crate::reads::{ends, off};
use crate::rec::{ENDED, Nights, Pc, STARTED, end_record, tk};
use crate::w::*;

const HELIUM: &str = "gemini-helium";
const HYDROGEN: &str = "gemini-4-hydrogen";

/// Claude, whose answer to question `n`, from 0, the case decides.
#[derive(Clone)]
struct Told {
    cl: Cl,
    asked: Arc<AtomicUsize>,
    say: fn(usize) -> Reply,
}

impl Transport for Told {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        self.cl.push(if request.path == COUNT {
            cl::counted(1_000)
        } else {
            (self.say)(self.asked.fetch_add(1, Ordering::SeqCst))
        });
        self.cl.send(request)
    }
}

pub fn told(say: fn(usize) -> Reply) -> (Claude, Cl) {
    let key = claude_key();
    let cl = Cl::new(&key, []);
    let told = Told {
        cl: cl.clone(),
        asked: Arc::default(),
        say,
    };
    (Some((Arc::new(told), key)), cl)
}

fn names(dream: &str, skeptic: &str, yes: &str) -> String {
    format!("[models]\ndream = \"{dream}\"\ndreamSkeptic = \"{skeptic}\"\n\n[dreams]\n{yes}")
}

/// Every dream so far, by day or by night, came to its end.
fn have_ended(dd: &Dd) {
    let runs = dd.runs();
    assert!(!runs.is_empty(), "no dream");
    assert!(
        runs.iter().all(|run| run["ended"]["why"] == "applied"),
        "{runs:?}"
    );
}

/// How often Claude was asked each question of the script.
fn paid(cl: &Cl) -> BTreeMap<String, usize> {
    let mut all = BTreeMap::new();
    for seen in cl.seen().into_iter().filter(|seen| seen.path == MESSAGES) {
        let text = seen.text();
        let after = text.split_once("key=").expect("a question of the script").1;
        let key = after.split(' ').next().expect("a name").to_owned();
        *all.entry(key).or_default() += 1;
    }
    all
}

async fn why(dd: &mut Dd) -> Value {
    let status = dd.a.call("dream.status", json!({})).await;
    status["result"]["why"].clone()
}

/// Whether the repository holds a run of Claude's that passed on today's logic, read here and not by the build.
fn has_passed() -> bool {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("golden");
    let Ok(text) = std::fs::read_to_string(golden.join("recording-claude/recording.jsonl")) else {
        return false;
    };
    let head: Value =
        serde_json::from_str(text.lines().next().unwrap_or_default()).unwrap_or_default();
    let made = &head["made"];
    let results = std::fs::read_dir(golden.join("results-claude"));
    let is_beside = results.into_iter().flatten().flatten().any(|file| {
        let bytes = std::fs::read(file.path()).unwrap_or_default();
        let result: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        result["exitCode"] == 0 && result["made"] == *made
    });
    is_beside && made["logic"] == svapna_dream::logic() && made["dream"] == SONNET
}

/// Claude is offered for dreams exactly when a committed run of it passed; a name in config.toml doesn't get around that.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t32_the_shipped_build_goes_by_the_golden_run() {
    let (claude, cl) = on_claude();
    let config = names(OPUS, SONNET, &yes_to_both());
    let how = How {
        models: None,
        ..released(Some(config), &claude)
    };
    let mut dd = Off::new("c8t32", "22 12:00").start(&how).await;
    let list = dd.a.call("chat.list", json!({})).await;
    let offered = &list["result"]["models"]["dreams"]["offered"];
    if has_passed() {
        assert_eq!(*offered, json!([HELIUM, SONNET]), "{list}");
        dd.stop().await;
        return;
    }
    assert_eq!(*offered, json!([HELIUM]), "{list}");
    let answer = pick(&mut dd.a, SONNET).await;
    assert_eq!(answer["error"]["data"]["reason"], "notReleased", "{answer}");
    assert_eq!(dd.now().await, "notReady");
    dd.to("23 12:00").await;
    assert!(cl.seen().is_empty() && dd.tf.all().is_empty());
    dd.stop().await;
}

/// The third question never gets its answer, all others do.
fn stuck(n: usize) -> Reply {
    if n == 2 {
        Reply::Silent
    } else {
        cl::says(&format!("{MARK} answer"))
    }
}

/// An update in the middle of a dream takes the pass away: it waits and says why, the yes and the answers stay, and the next build goes on.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t32_a_build_that_no_longer_dreams_on_claude() {
    let (claude, cl) = told(stuck);
    let config = format!("[dreams]\n{}", yes_to_claude());
    let good = released(Some(config.clone()), &claude);
    let off = Off::new("c8t32m", "22 22:50");
    updated(&off);
    let dd = off.start(&good).await;
    dd.script
        .calls(&["r1", "r2", "r3"], &["g1"], &[["a1", "s1", "v1"]]);
    dd.to("22 23:01").await;
    until("the third question", || paid(&cl).len() == 3).await;
    let older = How {
        models: Some(not_released()),
        ..good.clone()
    };
    let mut dd = dd.restart(&older).await;
    let before = cl.seen().len();
    dd.to("22 23:30").await;
    assert_eq!(why(&mut dd).await, "notReady");
    assert_eq!(dd.now().await, "notReady");
    dd.to("24 12:00").await;
    assert_eq!(cl.seen().len(), before, "Claude was asked");
    assert!(dd.tf.all().is_empty(), "Gemini was asked in its place");
    assert!(dd.runs()[0]["ended"].is_null(), "{:?}", dd.runs());
    let now = settings(&mut dd.a).await;
    assert_eq!(
        (&now["agreed"], &now["ask"]),
        (&json!(["claude"]), &json!(false))
    );
    assert_eq!(file(&dd), config);

    let mut dd = dd.restart(&good).await;
    assert_eq!(settings(&mut dd.a).await["ask"], false, "no new card");
    dd.to("24 21:59").await;
    is_applied(&dd);
    let paid = paid(&cl);
    assert_eq!((paid["r1"], paid["r2"], paid["r3"]), (1, 1, 2), "{paid:?}");
    assert!(dd.tf.all().is_empty());
    dd.stop().await;
}

/// The yes covers the dream model alone: dreams don't wait, the other provider gets nothing, and the card still asks (X4).
#[tokio::test(flavor = "multi_thread")]
async fn c8_t28_the_arguing_side_without_a_yes() {
    let (claude, cl) = on_claude();
    let config = names(SONNET, HELIUM, &yes_to_claude());
    let off = Off::new("c8t28", "22 22:50");
    off.tf.allow(false);
    let mut dd = off.start(&released(Some(config), &claude)).await;
    let now = settings(&mut dd.a).await;
    assert_eq!(now["ask"], true);
    assert_eq!(now["providers"], json!(["claude", "gemini"]));
    dd.to("22 23:59").await;
    is_applied(&dd);
    assert!(dd.tf.all().is_empty(), "Gemini was asked");
    assert_eq!(models(&cl), vec![SONNET; 5]);
    assert_eq!(paid(&cl)["s1"], 1);
    dd.stop().await;

    let (claude, cl) = on_claude();
    let config = names(HELIUM, SONNET, YES);
    let off = Off::new("c8t28m", "22 22:50");
    let mut dd = off.start(&released(Some(config), &claude)).await;
    assert_eq!(settings(&mut dd.a).await["ask"], true);
    dd.to("22 23:59").await;
    is_applied(&dd);
    assert!(cl.seen().is_empty(), "Claude was asked");
    assert_eq!(dd.tf.keys(), ["r1", "g1", "a1", "s1", "v1"]);
    dd.stop().await;
}

/// The other way round dreams wait: a dream model without a yes isn't replaced by the arguing side's.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t28_a_dream_model_without_a_yes() {
    let rows = [
        (SONNET, HELIUM, YES.to_owned()),
        (HELIUM, SONNET, yes_to_claude()),
    ];
    for (dream, skeptic, yes) in rows {
        let (claude, cl) = on_claude();
        let off = Off::new("c8t28w", "22 22:50");
        off.tf.allow(false);
        let config = names(dream, skeptic, &yes);
        let mut dd = off.start(&released(Some(config), &claude)).await;
        dd.to("23 12:00").await;
        assert_eq!(dd.now().await, "providerNotAgreed", "{dream}");
        assert!(cl.seen().is_empty() && dd.tf.all().is_empty(), "{dream}");
        assert!(dd.runs().is_empty(), "{dream}: a night was used up");
        dd.stop().await;
    }
}

/// On a card that config.toml caused, "Stay with Gemini" is a pick: the name is written, the arguing side's goes, and dreams go on (Q65).
#[tokio::test(flavor = "multi_thread")]
async fn c8_t09_stay_with_gemini_on_a_card_from_the_file() {
    let (claude, cl) = on_claude();
    let config = names(SONNET, HYDROGEN, YES);
    let mut dd = Off::new("c8t09", "22 22:50")
        .start(&released(Some(config.clone()), &claude))
        .await;
    assert_eq!(settings(&mut dd.a).await["ask"], true);
    dd.to("23 12:00").await;
    assert_eq!(
        file(&dd),
        config,
        "a card that is only closed changes nothing"
    );
    assert!(dd.tf.all().is_empty() && cl.seen().is_empty());
    let answer = pick(&mut dd.a, HELIUM).await;
    assert_eq!(answer["result"], json!({}), "{answer}");
    let now = file(&dd);
    assert!(now.contains(&format!("dream = \"{HELIUM}\"")), "{now}");
    assert!(!now.contains("dreamSkeptic"), "{now}");
    let now = settings(&mut dd.a).await;
    assert_eq!(
        (&now["ask"], &now["agreed"]),
        (&json!(false), &json!(["gemini"]))
    );
    dd.to("23 23:59").await;
    have_ended(&dd);
    assert_eq!(dd.tf.keys()[..5], ["r1", "g1", "a1", "s1", "v1"]);
    assert!(cl.seen().is_empty());
    dd.stop().await;
}

/// The yes on a card counts for what that card showed, whatever another window picked since.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t08_an_old_card_that_is_answered() {
    for config in [format!("[dreams]\n{YES}"), names(HELIUM, HYDROGEN, YES)] {
        let (claude, cl) = on_claude();
        let mut dd = Off::new("c8t08", "22 12:00")
            .start(&released(Some(config), &claude))
            .await;
        let mut b = dd.c().await;
        needs_yes(&pick(&mut dd.a, SONNET).await);
        let answer = pick(&mut b, HELIUM).await;
        assert_eq!(answer["result"], json!({}), "{answer}");
        let answer = agrees(&mut dd).await;
        assert_eq!(answer["result"], json!({}), "{answer}");
        for window in [&mut dd.a, &mut b] {
            assert_eq!(shown(window).await, both(SONNET, SONNET));
        }
        assert!(!file(&dd).contains("dreamSkeptic"), "{}", file(&dd));
        dd.to("22 23:59").await;
        have_ended(&dd);
        assert!(dd.tf.all().is_empty(), "Gemini was asked");
        let asked = models(&cl);
        assert_eq!(asked, vec![SONNET; asked.len()]);
        dd.stop().await;
    }
}

/// A yes on a card that config.toml caused records the provider alone, and a second model of it needs no yes of its own.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t08_a_yes_to_names_set_by_hand() {
    let (claude, cl) = on_claude();
    let config = names(SONNET, OPUS, YES);
    let mut dd = Off::new("c8t08c", "22 12:00")
        .start(&released(Some(config.clone()), &claude))
        .await;
    let yes = json!({ "enabled": true, "providers": ["claude"], "keepAwake": false });
    let answer = dd.a.call("dream.consent", yes).await;
    assert_eq!(answer["result"], json!({}), "{answer}");
    let before = |text: &str| text.split("[dreams]").next().map(str::to_owned);
    assert_eq!(before(&file(&dd)), before(&config), "the names stay");
    assert_eq!(settings(&mut dd.a).await["ask"], false);
    dd.to("22 23:59").await;
    have_ended(&dd);
    let asked = models(&cl);
    assert_eq!(asked[..5], [SONNET, SONNET, SONNET, OPUS, SONNET]);
    assert!(dd.tf.all().is_empty());
    dd.stop().await;
}

/// Opus is only for a name in the file, which needs no new yes; the menu doesn't take it.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t10_another_model_of_the_same_provider() {
    let (claude, cl) = on_claude();
    let config = format!("[dreams]\n{}", yes_to_claude());
    let mut dd = Off::new("c8t10", "22 12:00")
        .start(&released(Some(config.clone()), &claude))
        .await;
    let answer = pick(&mut dd.a, OPUS).await;
    assert_eq!(
        answer["error"]["data"]["reason"], "unknownModel",
        "{answer}"
    );
    assert_eq!(file(&dd), config);
    let by_hand = format!("[models]\ndream = \"{OPUS}\"\n\n{config}");
    let mut dd = dd.restart(&released(Some(by_hand), &claude)).await;
    assert_eq!(settings(&mut dd.a).await["ask"], false, "no new yes");
    assert_eq!(shown(&mut dd.a).await, both(OPUS, OPUS));
    dd.to("22 23:59").await;
    have_ended(&dd);
    let asked = models(&cl);
    assert_eq!(asked, vec![OPUS; asked.len()]);
    let answer = pick(&mut dd.a, SONNET).await;
    assert_eq!(answer["result"], json!({}), "{answer}");
    dd.script.calls(&["r2"], &[], &[]);
    dd.to("23 23:59").await;
    assert_eq!(models(&cl).last().map(String::as_str), Some(SONNET));
    dd.stop().await;
}

/// Nothing to learn, in the form a reading is asked for.
pub const NOTHING: &str = r#"{"observations":[],"bad_tasks":[],"answers":[]}"#;

/// A home with this many chats of one closed task each.
fn chats(label: &str, count: usize) -> Off {
    let home = Home::new(label);
    let pc = Pc::on(Nights {
        w: home.open(),
        home,
    });
    for n in 0..count {
        let (chat, task) = (pc.chat(PA), tk(300 + n));
        let first = pc.say_text(&chat, STARTED, &format!("tokens=500 key=n1 end. Chat {n}."));
        pc.open(&chat, &task, STARTED, first);
        let finished = json!({ "type": "taskFinished", "taskId": task });
        let last = pc.append(&chat, ENDED, finished);
        pc.record(&chat, end_record(&task, ENDED, "agent", "P", last));
    }
    let Nights { w, home } = pc.nights;
    drop(w);
    Off::on(home, "22 21:55")
}

/// With Claude's key alone: the card asks for Claude, and after the yes a night runs from its start to its end.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t02_only_claudes_key() {
    let (claude, cl) = told(|_| cl::says(NOTHING));
    let how = How {
        keyless: true,
        real_steps: true,
        ..released(None, &claude)
    };
    let off = off("c8t02", Some("Go on."));
    off.tf.allow(false);
    let mut dd = off.start(&how).await;
    let now = settings(&mut dd.a).await;
    assert_eq!((&now["ask"], &now["enabled"]), (&json!(true), &Value::Null));
    assert_eq!(now["providers"], json!(["claude"]));
    assert!(cl.seen().is_empty(), "nothing before the yes");
    let yes = json!({ "enabled": true, "providers": ["claude"], "keepAwake": false });
    let answer = dd.a.call("dream.consent", yes).await;
    assert_eq!(answer["result"], json!({}), "{answer}");
    dd.to("23 23:30").await;
    assert_eq!(
        ends(&dd).first(),
        Some(&json!("applied")),
        "{:?}",
        ends(&dd)
    );
    assert_eq!(models(&cl), [SONNET]);
    assert_eq!(cl.refused(), [""; 0]);
    assert!(dd.tf.all().is_empty());
    dd.stop().await;
}

fn declined() -> Reply {
    let usage = cl::usage(1_000, 0, 0, 5);
    let details = json!({ "type": "refusal", "category": "cyber", "explanation": "No." });
    let end = cl::ending("refusal", &details, &usage);
    cl::stream(&[cl::start(SONNET, &usage), end, cl::stop()])
}

fn spend_limit() -> Reply {
    let message = "You have reached your specified API usage limits. You will regain access on 2027-01-01 at 00:00 UTC.";
    cl::error(400, "invalid_request_error", message)
}

fn no_credit() -> Reply {
    let message = "Your credit balance is too low to access the Anthropic API.";
    cl::error(400, "invalid_request_error", message)
}

/// The note says in its own word what ended the model steps, and the chats that weren't asked about are read the next night.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t26_t27_the_notes_word_for_what_ended_the_night() {
    let rows: [(&str, fn(usize) -> Reply, usize); 3] = [
        (
            "declined",
            |n| if n < 3 { declined() } else { cl::says(NOTHING) },
            3,
        ),
        (
            "spendLimit",
            |n| {
                if n < 1 {
                    spend_limit()
                } else {
                    cl::says(NOTHING)
                }
            },
            1,
        ),
        (
            "creditUsedUp",
            |n| {
                if n < 1 {
                    no_credit()
                } else {
                    cl::says(NOTHING)
                }
            },
            1,
        ),
    ];
    for (word, say, asked) in rows {
        let (claude, cl) = told(say);
        let how = How {
            real_steps: true,
            ..released(Some(format!("[dreams]\n{}", yes_to_claude())), &claude)
        };
        let off = chats("c8t26", 4);
        updated(&off);
        off.tf.allow(false);
        let mut dd = off.start(&how).await;
        dd.to("22 22:40").await;
        assert_eq!(models(&cl).len(), asked, "{word}: asked in the first night");
        let shown = dd.a.call("dream.notes", json!({ "limit": 9 })).await;
        let reasons = shown["result"]["notes"][0]["notDone"].clone();
        let reasons: Vec<Value> = reasons.as_array().cloned().unwrap_or_default();
        let own: Vec<&Value> = reasons.iter().map(|one| &one["why"]).collect();
        assert_eq!(own, [&json!(word)], "{shown}");
        dd.to("23 22:40").await;
        assert_eq!(
            models(&cl).len(),
            asked + 4,
            "{word}: all four the next night"
        );
        assert!(dd.tf.all().is_empty(), "{word}: Gemini was asked");
        dd.stop().await;
    }
}

/// One call of a dream; what it used is unknown when Claude refused it.
fn row(model: &str, run: &str, role: &str, output: Option<u64>) -> ModelCall {
    ModelCall {
        provider: svapna_provider::provider_of(model).into(),
        model: model.to_owned(),
        calls: 1,
        attempts: 1,
        input_tokens: output.map(|_| 0),
        output_tokens: output,
        cached_input_tokens: None,
        cache_write_tokens: None,
        tokens_complete: output.is_some(),
        role: role.to_owned(),
        owner: run.to_owned(),
        chat_id: None,
        tier: Some("standard".to_owned()),
    }
}

/// The usual night of Helium, Sonnet and Opus in cents, on a home whose meter holds these calls.
async fn usual(label: &str, rows: &[ModelCall]) -> [[u64; 2]; 3] {
    let off = Off::new(label, "22 12:00");
    let store = Store::with_clock(&off.home.lab.home, Arc::new(off.fc.clone()));
    for row in rows {
        store.record_model_call(row).expect("a row");
        off.fc.advance(Duration::from_secs(1));
    }
    drop(store);
    let mut dd = off.start(&How::default()).await;
    let prices = settings(&mut dd.a).await["prices"].clone();
    dd.stop().await;
    let own = |model: &str| {
        let mut all = prices.as_array().expect("prices").iter();
        let price = all.find(|price| price["model"] == model);
        let price = price.expect("a price");
        ["usualLow", "usualHigh"].map(|name| price[name].as_u64().expect("cents"))
    };
    [HELIUM, SONNET, OPUS].map(own)
}

const SHIPPED: [[u64; 2]; 3] = [[22, 45], [80, 80], [160, 160]];

#[tokio::test(flavor = "multi_thread")]
async fn c8_t30_the_usual_night_out_of_the_meter() {
    let run = |n: usize| format!("run-{n}");
    let on = |model: &str, count: usize| -> Vec<ModelCall> {
        let rows = (0..count).map(|n| row(model, &run(n), "dream", Some(30_000)));
        rows.collect()
    };
    assert_eq!(usual("c8t30a", &[]).await, SHIPPED, "no night yet");
    assert_eq!(usual("c8t30b", &on(SONNET, 2)).await, SHIPPED, "two nights");
    let three = usual("c8t30c", &on(SONNET, 3)).await;
    assert_eq!(three, [[22, 45], [30, 30], [60, 60]], "three on Sonnet");
    // 30,000 tokens out at $7.50 a million are 22.5 cents.
    let gemini = usual("c8t30d", &on(HELIUM, 10)).await;
    assert_eq!(
        gemini,
        [[23, 23], [80, 80], [160, 160]],
        "never at Claude's price"
    );

    let mut mixed = on(SONNET, 3);
    mixed.push(row(OPUS, &run(2), "dreamSkeptic", Some(10_000)));
    mixed.push(row(SONNET, &run(1), "wake", Some(900_000)));
    mixed.push(row(HELIUM, &run(2), "dream", Some(500_000)));
    let mixed = usual("c8t30e", &mixed).await;
    let wanted = [[22, 45], [40, 40], [80, 80]];
    assert_eq!(
        mixed, wanted,
        "both sides of a night, no chat, no other provider"
    );
}

/// P6 speaks of real nights: one in which Claude refused every question cost nothing and says nothing about a usual one.
#[tokio::test(flavor = "multi_thread")]
async fn c8_t30_a_night_without_an_answer_is_no_real_night() {
    let refused = (0..3).map(|n| row(SONNET, &format!("run-{n}"), "dream", None));
    let refused: Vec<ModelCall> = refused.collect();
    let only = usual("c8t30f", &refused).await;
    assert_eq!(only, SHIPPED, "a usual night at $0.00");
    let mut three: Vec<ModelCall> = (3..6)
        .map(|n| row(SONNET, &format!("run-{n}"), "dream", Some(30_000)))
        .collect();
    let later = (6..14).map(|n| row(SONNET, &format!("run-{n}"), "dream", None));
    three.extend(later);
    let wanted = [[22, 45], [30, 30], [60, 60]];
    assert_eq!(
        usual("c8t30h", &three).await,
        wanted,
        "they push no real one out"
    );
    let good = (3..5).map(|n| row(SONNET, &format!("run-{n}"), "dream", Some(30_000)));
    let all: Vec<ModelCall> = refused.into_iter().chain(good).collect();
    assert_eq!(
        usual("c8t30g", &all).await,
        SHIPPED,
        "two real nights are too few"
    );
}
