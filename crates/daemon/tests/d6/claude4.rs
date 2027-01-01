//! Another model for dreams at any time, always with a yes for its provider (T-C4-27, 31, 32 and 43), and two writers of one config.toml.

use std::sync::Arc;

use serde_json::{Value, json};
use svapna_daemon_lib::ModelSeams;
use svapna_daemon_lib::provider::Transport;
use svapna_store::load_config;

use crate::c::C;
use crate::cl::{Cl, SONNET};
use crate::claude::{models, on_claude};
use crate::h::put;
use crate::w::*;

const HELIUM: &str = "gemini-helium";
const HYDROGEN: &str = "gemini-4-hydrogen";

/// A user's own file: two names for dreams and a comment on each.
fn mine(yes: &str) -> String {
    format!(
        "# mine\n[models]\n# reads\ndream = \"{HYDROGEN}\" # the big one\n# argues\ndreamSkeptic = \"{HELIUM}\"\nsomebody = \"else\"\n\n[dreams]\n{yes}"
    )
}

pub fn yes_to_both() -> String {
    YES.replace("\"gemini\"", "\"gemini\", \"claude\"")
}

pub type Claude = Option<(Arc<dyn Transport>, String)>;

/// A build that lets Claude dream, with both keys.
pub fn released(config: Option<String>, claude: &Claude) -> How {
    let seams = ModelSeams {
        dreams_on_claude: Some(true),
        ..ModelSeams::default()
    };
    How {
        config,
        claude: claude.clone(),
        models: Some(seams),
        ..How::default()
    }
}

pub fn file(dd: &Dd) -> String {
    std::fs::read_to_string(dd.off().config_file()).expect("the config")
}

pub async fn pick(c: &mut C, model: &str) -> Value {
    let params = json!({ "job": "dreams", "model": model });
    c.call("models.set", params).await
}

pub fn needs_yes(answer: &Value) {
    assert_eq!(answer["error"]["data"]["reason"], "needsYes", "{answer}");
}

/// The yes of the card that names Claude and the picked model.
pub async fn agrees(dd: &mut Dd) -> Value {
    let yes =
        json!({ "enabled": true, "providers": ["claude"], "keepAwake": false, "model": SONNET });
    dd.a.call("dream.consent", yes).await
}

pub async fn settings(c: &mut C) -> Value {
    c.call("dream.settings", json!({})).await["result"].clone()
}

/// The two models of dreams as svapna shows them, which its list of chats agrees with.
pub async fn shown(c: &mut C) -> (String, String) {
    let models = settings(c).await["models"].clone();
    let list = c.call("chat.list", json!({})).await;
    let picked = &list["result"]["models"]["dreams"]["picked"];
    assert_eq!(*picked, models["dream"], "{list}");
    let name = |role: &str| models[role].as_str().expect("a model").to_owned();
    (name("dream"), name("dreamSkeptic"))
}

pub fn both(dream: &str, skeptic: &str) -> (String, String) {
    (dream.to_owned(), skeptic.to_owned())
}

/// A dream of six questions whose second one is being asked.
async fn under_way(label: &str, config: String, claude: &Claude) -> Dd {
    let off = Off::new(label, "22 22:50");
    let dd = off.start(&released(Some(config), claude)).await;
    dd.script
        .calls(&["r1", "r2"], &["g1"], &[["a1", "s1", "v1"]]);
    dd.to("22 23:03").await;
    assert_eq!(dd.tf.keys(), ["r1", "r2"]);
    dd
}

pub fn is_applied(dd: &Dd) {
    let runs = dd.runs();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0]["ended"]["why"], "applied", "{runs:?}");
}

/// How many of the meter's rows name each of the two models.
fn rows(dd: &Dd) -> [usize; 2] {
    let files = crate::support::all_files(&svapna_store::layout::meter_dir(dd.home()));
    let texts = files.into_iter().map(|(_, bytes)| bytes);
    let texts: Vec<String> = texts
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect();
    let rows: Vec<Value> = texts
        .iter()
        .flat_map(|text| text.lines())
        .map(|line| serde_json::from_str(line).expect("a row"))
        .collect();
    [HELIUM, SONNET].map(|model| rows.iter().filter(|row| row["model"] == model).count())
}

/// Claude got these many questions, all on one model and at full price.
fn asked_claude(cl: &Cl, questions: usize) {
    assert!(cl.refused().is_empty(), "{:?}", cl.refused());
    assert_eq!(models(cl), vec![SONNET; questions]);
    for seen in cl.seen() {
        let tier = &seen.json()["service_tier"];
        assert!(tier.is_null() || tier == "standard_only", "{tier}");
    }
}

/// T-C4-31: the question on its way ends where it is, and what was answered isn't asked again.
#[tokio::test(flavor = "multi_thread")]
async fn t31_a_dream_goes_on_on_the_new_model() {
    for restarts in [false, true] {
        let (claude, cl) = on_claude();
        let config = format!("[dreams]\n{}", yes_to_both());
        let mut dd = under_way("c4t31", config, &claude).await;
        let answer = pick(&mut dd.a, SONNET).await;
        assert_eq!(answer["result"], json!({}), "{answer}");
        assert!(cl.seen().is_empty(), "r2 is still on its way");
        if restarts {
            let config = file(&dd);
            dd = dd.restart(&released(Some(config), &claude)).await;
        }
        dd.to("22 23:59").await;
        assert_eq!(dd.tf.keys(), ["r1", "r2"], "{restarts}");
        // A question that the restart cut off has no answer to keep.
        asked_claude(&cl, 4 + usize::from(restarts));
        is_applied(&dd);
        assert_eq!(rows(&dd)[1], 4 + usize::from(restarts));
        assert!(rows(&dd)[0] >= 1);
        assert_eq!(shown(&mut dd.a).await, both(SONNET, SONNET));
        dd.stop().await;
    }
}

/// T-C4-32: until the yes the dream goes on as if nobody had picked anything.
#[tokio::test(flavor = "multi_thread")]
async fn t32_a_dream_without_a_yes_for_the_new_provider() {
    let config =
        format!("[models]\ndream = \"{HELIUM}\"\ndreamSkeptic = \"{HELIUM}\"\n\n[dreams]\n{YES}");
    for row in ["yes", "no answer", "restart"] {
        let (claude, cl) = on_claude();
        let mut dd = under_way("c4t32", config.clone(), &claude).await;
        needs_yes(&pick(&mut dd.a, SONNET).await);
        assert_eq!(file(&dd), config, "{row}");
        if row == "restart" {
            dd = dd.restart(&released(Some(config.clone()), &claude)).await;
        }
        if row == "yes" {
            let answer = agrees(&mut dd).await;
            assert_eq!(answer["result"], json!({}), "{answer}");
        }
        dd.to("22 23:59").await;
        if row == "yes" {
            assert_eq!(dd.tf.keys(), ["r1", "r2"]);
            asked_claude(&cl, 4);
        } else {
            assert!(cl.seen().is_empty(), "{row}: not even a count");
            assert_eq!(settings(&mut dd.a).await["ask"], false, "{row}");
            assert_eq!(shown(&mut dd.a).await, both(HELIUM, HELIUM), "{row}");
        }
        is_applied(&dd);
        dd.stop().await;
    }
}

/// T-C4-32 f: a name written by hand waits for a yes, and the waiting nights are no failed ones.
#[tokio::test(flavor = "multi_thread")]
async fn t32_a_name_by_hand_waits_for_the_yes() {
    let (claude, cl) = on_claude();
    let dd = under_way("c4t32f", format!("[dreams]\n{YES}"), &claude).await;
    let by_hand = format!("[models]\ndream = \"{SONNET}\"\n\n[dreams]\n{YES}");
    let mut dd = dd.restart(&released(Some(by_hand), &claude)).await;
    let mut b = dd.c().await;
    dd.to("24 12:00").await;
    assert_eq!(dd.tf.keys(), ["r1", "r2"], "Gemini isn't asked either");
    assert!(cl.seen().is_empty(), "Claude was asked without a yes");
    for window in [&mut dd.a, &mut b] {
        assert_eq!(settings(window).await["ask"], true);
    }
    assert!(dd.runs()[0]["ended"].is_null(), "{:?}", dd.runs());
    let answer = agrees(&mut dd).await;
    assert_eq!(answer["result"], json!({}), "{answer}");
    dd.to("24 21:59").await;
    assert_eq!(dd.tf.keys(), ["r1", "r2"]);
    asked_claude(&cl, 5);
    is_applied(&dd);
    dd.stop().await;
}

/// T-C4-43: a pick alone changes nothing; the yes sets provider and model together.
#[tokio::test(flavor = "multi_thread")]
async fn t43_a_pick_needs_its_yes() {
    for row in ["yes", "restart", "end check", "locked"] {
        let (claude, cl) = on_claude();
        let config = mine(YES);
        let off = Off::new("c4t43", "22 12:00");
        let mut dd = off.start(&released(Some(config.clone()), &claude)).await;
        let old = both(HYDROGEN, HELIUM);
        needs_yes(&pick(&mut dd.a, SONNET).await);
        assert_eq!(file(&dd), config, "{row}");
        assert_eq!(shown(&mut dd.a).await, old, "{row}");
        match row {
            "restart" => {
                dd = dd.restart(&released(Some(config.clone()), &claude)).await;
                assert_eq!(shown(&mut dd.a).await, old, "{row}");
                assert_eq!(settings(&mut dd.a).await["ask"], false, "{row}");
                dd.stop().await;
                continue;
            }
            "end check" => {
                let params = json!({ "job": "endCheck", "model": HELIUM });
                let set = dd.a.call("models.set", params).await;
                assert_eq!(set["result"], json!({}), "{set}");
                let now = file(&dd);
                assert!(now.contains(&format!("completionJudge = \"{HELIUM}\"")));
                let left = now.lines().filter(|line| !line.contains("completionJudge"));
                assert_eq!(
                    left.collect::<Vec<_>>(),
                    config.lines().collect::<Vec<_>>(),
                    "{now}"
                );
                assert_eq!(shown(&mut dd.a).await, old, "{row}");
            }
            _ => {}
        }
        let held = (row == "locked").then(|| held(&dd));
        let answer = agrees(&mut dd).await;
        drop(held);
        if row == "locked" {
            assert!(answer.get("error").is_some(), "{answer}");
            assert_eq!(file(&dd), config);
            assert_eq!(shown(&mut dd.a).await, old);
            dd.to("23 12:00").await;
            assert!(cl.seen().is_empty(), "Claude was asked");
        } else {
            assert_eq!(answer["result"], json!({}), "{answer}");
            let now = file(&dd);
            for line in ["# mine", "# the big one", "somebody = \"else\""] {
                assert!(now.contains(line), "{row}: {line} is gone: {now}");
            }
            assert!(!now.contains("dreamSkeptic"), "{row}: {now}");
            assert_eq!(shown(&mut dd.a).await, both(SONNET, SONNET), "{row}");
            let now = settings(&mut dd.a).await;
            assert_eq!(now["agreed"], json!(["claude", "gemini"]), "{row}");
            assert_eq!(now["ask"], false, "{row}");
        }
        dd.stop().await;
    }
}

/// Keeps everyone else from reading or replacing config.toml until it is dropped.
fn held(dd: &Dd) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    let mut open = std::fs::OpenOptions::new();
    open.read(true).share_mode(0);
    open.open(dd.off().config_file()).expect("the config")
}

/// T-C4-43's other home and T-C4-27's last row: what svapna had kept is let go of with the pick that counts.
#[tokio::test(flavor = "multi_thread")]
async fn t43_the_kept_names() {
    let off = Off::new("c4t43k", "22 12:00");
    let state = off.home.lab.home.join("models.state.json");
    let kept = json!({ "dream": HYDROGEN, "skeptic": HELIUM });
    put(
        &state,
        json!({ "v": 1, "chats": HELIUM, "dreams": kept }).to_string(),
    );
    let (claude, _cl) = on_claude();
    let config = format!("[dreams]\n{YES}");
    let mut dd = off.start(&released(Some(config), &claude)).await;
    let read = || std::fs::read_to_string(&state).expect("the state");
    let before = read();
    needs_yes(&pick(&mut dd.a, SONNET).await);
    assert_eq!(read(), before);
    assert_eq!(shown(&mut dd.a).await, both(HYDROGEN, HELIUM));
    let answer = agrees(&mut dd).await;
    assert_eq!(answer["result"], json!({}), "{answer}");
    assert!(!read().contains("dreams"), "{}", read());
    for model in [HELIUM, SONNET] {
        let answer = pick(&mut dd.a, model).await;
        assert_eq!(answer["result"], json!({}), "{answer}");
        assert_eq!(shown(&mut dd.a).await, both(model, model));
    }
    dd.stop().await;
}

/// J4: a check's model and a setting of dreams, changed at the same moment by two windows, are both in the file.
#[tokio::test(flavor = "multi_thread")]
async fn j4_two_windows_change_two_settings() {
    let mut dd = Off::new("c4j4", "22 12:00").start(&How::default()).await;
    let mut b = dd.c().await;
    let config = dd.off().config_file();
    let mut lost = Vec::new();
    for round in 0..100_u64 {
        let model = (round % 2 == 0).then_some(HELIUM);
        let tokens = 100_000 + round;
        let check = json!({ "job": "endCheck", "model": model });
        let dreams = json!({ "nightlyTokens": tokens });
        let (one, two) = tokio::join!(
            dd.a.call("models.set", check),
            b.call("dream.setSettings", dreams)
        );
        for answer in [one, two] {
            assert_eq!(answer["result"], json!({}), "round {round}: {answer}");
        }
        let now = load_config(&config).config;
        let text = std::fs::read_to_string(&config).expect("the config");
        let has_tokens = text.contains(&format!("nightly_tokens = {tokens}"));
        if now.role_model("completionJudge") != model || !has_tokens {
            lost.push(round);
        }
    }
    assert!(lost.is_empty(), "a write is lost in rounds {lost:?}");
    dd.stop().await;
}
