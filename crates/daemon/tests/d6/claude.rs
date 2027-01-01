//! Dreams once chats may run on Claude: which models they use, and that they wait for the build that lets Claude dream (T-C3-19 and 23).

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use serde_json::json;
use svapna_daemon_lib::provider::{HttpRequest, HttpResponse, Transport, TransportError};
use svapna_daemon_lib::{DreamChoice, ModelSeams};
use svapna_provider::clock::BoxFuture;

use crate::cl::{COUNT, Cl, SONNET, counted, says};
use crate::claude4::{released, settings, shown};
use crate::claude8::{NOTHING, told};
use crate::h::put;
use crate::lab::MARK;
use crate::reads::{ends, off};
use crate::tf::A;
use crate::w::*;

const HELIUM: &str = "gemini-helium";
const HYDROGEN: &str = "gemini-4-hydrogen";

/// The yes of a week ago, to Claude.
pub fn yes_to_claude() -> String {
    YES.replace("gemini", "claude")
}

/// CL, with an answer ready for whatever a dream asks.
#[derive(Clone)]
struct Ready(Cl);

impl Transport for Ready {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        self.0.push(if request.path == COUNT {
            counted(1_000)
        } else {
            says(&format!("{MARK} answer"))
        });
        self.0.send(request)
    }
}

pub fn claude_key() -> String {
    let tail = crate::support::canary_key().replace('_', "0");
    format!("{}{}{tail}", "sk-ant", "-api03-")
}

/// A daemon's Claude side and its stand-in.
pub fn on_claude() -> (Option<(Arc<dyn Transport>, String)>, Cl) {
    let key = claude_key();
    let cl = Cl::new(&key, []);
    (Some((Arc::new(Ready(cl.clone())), key)), cl)
}

pub fn models(cl: &Cl) -> Vec<String> {
    let bodies = cl.seen().into_iter().filter(|seen| seen.path != COUNT);
    let models = bodies.map(|seen| seen.json()["model"].as_str().map(str::to_owned));
    models.map(|model| model.expect("a model")).collect()
}

/// The models of each request since the first `from`: those that read and write, and the arguing side.
fn sides(dd: &Dd, from: usize) -> (Vec<String>, Vec<String>) {
    let requests = dd.tf.requests().split_off(from);
    assert!(!requests.is_empty(), "no dream");
    let side = |argues: bool| {
        let own = requests.iter().filter(|r| r.key.starts_with('s') == argues);
        let names = own.map(|r| {
            let name = r.path.strip_prefix("/v1/models/").expect("a model");
            name.split(':').next().unwrap_or(name).to_owned()
        });
        let mut names: Vec<String> = names.collect();
        names.dedup();
        names
    };
    (side(false), side(true))
}

fn pair(dream: &str, skeptic: &str) -> (Vec<String>, Vec<String>) {
    (vec![dream.to_owned()], vec![skeptic.to_owned()])
}

/// A home that this version has started on before, without a yes; on any other one a yes of before keeps dreams on Gemini's models.
pub fn updated(off: &Off) {
    let state = json!({ "v": 1, "chats": HELIUM });
    let file = off.home.lab.home.join("models.state.json");
    put(&file, state.to_string());
}

/// A build in which Claude hasn't passed, whatever golden result the repository holds.
pub const fn not_released() -> ModelSeams {
    ModelSeams {
        checks_on_claude: None,
        dreams_on_claude: Some(false),
        measured: None,
    }
}

/// The nights with a dream, all else in its favour.
const NIGHTS: [&str; 3] = ["21 23:30", "22 23:30", "23 23:30"];

#[tokio::test(flavor = "multi_thread")]
async fn t23_the_agreed_dreams_stay_as_they_were() {
    let rows = [
        ("a", String::new(), HELIUM, HELIUM),
        ("b", format!("wake = \"{HYDROGEN}\"\n"), HYDROGEN, HELIUM),
        ("c", format!("dream = \"{HYDROGEN}\"\n"), HYDROGEN, HELIUM),
        (
            "d",
            format!("judgeStrong = \"{HYDROGEN}\"\n"),
            HELIUM,
            HYDROGEN,
        ),
        (
            "d, Claude",
            format!("judgeStrong = \"{SONNET}\"\n"),
            HELIUM,
            HELIUM,
        ),
    ];
    for (row, before, dream, skeptic) in rows {
        let text = format!("[models]\n{before}\n[dreams]\n{YES}");
        let off = Off::new("c3t23", "21 22:20");
        off.tf.always(A::Good(1));
        let config = off.config_file();
        let how = How {
            config: Some(text.clone()),
            ..How::default()
        };
        let dd = off.start(&how).await;
        dd.to(NIGHTS[0]).await;
        assert_eq!(sides(&dd, 0), pair(dream, skeptic), "{row}");
        let now = std::fs::read_to_string(&config).expect("the config");
        assert_eq!(now, text, "{row}: config.toml stays the user's");

        let kept = if before.starts_with("wake") {
            String::new()
        } else {
            before.clone()
        };
        let moved = format!("[models]\nwake = \"claude-opus-5-6\"\n{kept}\n[dreams]\n{YES}");
        let from = dd.tf.requests().len();
        let how = How {
            config: Some(moved),
            ..How::default()
        };
        let dd = dd.restart(&how).await;
        dd.to(NIGHTS[1]).await;
        assert_eq!(sides(&dd, from), pair(dream, skeptic), "{row}, later");
        if row != "b" {
            dd.stop().await;
            continue;
        }
        let by_hand = format!("[models]\ndream = \"{HELIUM}\"\n\n[dreams]\n{YES}");
        let from = dd.tf.requests().len();
        let how = How {
            config: Some(by_hand),
            ..How::default()
        };
        let dd = dd.restart(&how).await;
        dd.to(NIGHTS[2]).await;
        assert_eq!(sides(&dd, from), pair(HELIUM, HELIUM), "a name set by hand");
        dd.stop().await;
    }
}

/// Rows e to g: nobody had said yes, so nothing is kept, and the yes that comes now decides.
#[tokio::test(flavor = "multi_thread")]
async fn t23_without_a_yes_nothing_is_kept() {
    let wake = format!("[models]\nwake = \"{HYDROGEN}\"\n");
    let rows = [
        ("e", Some(wake.clone())),
        ("f", Some(format!("{wake}\n[dreams]\nenabled = false\n"))),
        ("g", None),
    ];
    for (row, config) in rows {
        let off = Off::new("c3t23e", "21 22:20");
        off.tf.always(A::Good(1));
        off.tf.allow(false);
        let how = How {
            config,
            ..How::default()
        };
        let dd = off.start(&how).await;
        let state = dd.home().join("models.state.json");
        let state = std::fs::read_to_string(state).expect("the state");
        assert!(!state.contains("dreams"), "{row}: {state}");
        dd.yes();
        dd.to("22 12:00").await;
        dd.to(NIGHTS[1]).await;
        assert_eq!(sides(&dd, 0), pair(HELIUM, HELIUM), "{row}");
        dd.stop().await;
    }
}

/// Row h and T-C3-19: dreams that would go to Claude wait, are no failed night, and begin once the build allows them.
#[tokio::test(flavor = "multi_thread")]
async fn t19_dreams_wait_for_the_build() {
    let sonnet = format!("[models]\ndream = \"{SONNET}\"\n\n[dreams]\n{YES}");
    let claudes = format!("[dreams]\n{}", yes_to_claude());
    let rows = [
        ("the yes names Claude", claudes.clone(), true),
        ("only Claude's key", claudes.clone(), false),
        ("Sonnet by name, a yes to Gemini", sonnet, true),
    ];
    for (row, config, has_gemini) in rows {
        let (claude, cl) = on_claude();
        let off = Off::new("c3t19", "21 22:20");
        updated(&off);
        off.tf.always(A::Good(1));
        off.tf.allow(false);
        let how = How {
            config: Some(config),
            keyless: !has_gemini,
            claude: claude.clone(),
            models: Some(not_released()),
            ..How::default()
        };
        let mut dd = off.start(&how).await;
        dd.to(NIGHTS[0]).await;
        let status = dd.a.call("dream.status", json!({})).await;
        assert_eq!(status["result"]["why"], "notReady", "{row}: {status}");
        assert_eq!(dd.now().await, "notReady", "{row}");
        dd.to(NIGHTS[1]).await;
        assert!(cl.seen().is_empty(), "{row}: Claude was asked");
        assert!(dd.tf.all().is_empty(), "{row}: Gemini was asked");
        assert!(dd.runs().is_empty(), "{row}: a night was used up");

        let seams = ModelSeams {
            dreams_on_claude: Some(true),
            ..ModelSeams::default()
        };
        let how = How {
            config: Some(claudes.clone()),
            keyless: !has_gemini,
            claude,
            models: Some(seams),
            ..How::default()
        };
        let dd = dd.restart(&how).await;
        dd.to(NIGHTS[2]).await;
        let asked = models(&cl);
        assert!(!asked.is_empty(), "{row}: no dream");
        assert!(
            asked.iter().all(|model| model == SONNET),
            "{row}: {asked:?}"
        );
        assert!(cl.refused().is_empty(), "{row}: {:?}", cl.refused());
        assert!(dd.tf.all().is_empty(), "{row}: Gemini was asked");
        dd.stop().await;
    }
}

/// With one key and no answer yet, the question is about the provider of that key.
#[tokio::test(flavor = "multi_thread")]
async fn t23_a_home_with_only_a_claude_key() {
    let (claude, cl) = on_claude();
    let off = Off::new("c3t23h", "21 22:20");
    off.tf.allow(false);
    let how = How {
        config: None,
        keyless: true,
        claude,
        models: Some(not_released()),
        ..How::default()
    };
    let mut dd = off.start(&how).await;
    assert_eq!(dd.now().await, "notAnswered");
    let yes = DreamChoice::Yes(vec!["claude".to_owned()]);
    dd.d().daemon.choose(&yes).expect("a yes");
    assert_eq!(dd.now().await, "notReady");
    let settings = dd.a.call("dream.settings", json!({})).await;
    let models = &settings["result"]["models"];
    assert_eq!(models["dream"], SONNET, "{settings}");
    assert_eq!(models["dreamSkeptic"], SONNET, "{settings}");
    dd.to(NIGHTS[1]).await;
    assert!(cl.seen().is_empty() && dd.tf.all().is_empty());
    dd.stop().await;
}

/// The models of a dream as svapna shows them (T-C3-15's rows about dreams).
#[tokio::test(flavor = "multi_thread")]
async fn t15_which_models_dream() {
    let agreed_to = |yes: &str| format!("\n[dreams]\n{yes}");
    let opus = "claude-opus-5-6";
    let rows = [
        ("both keys, no yes", String::new(), HELIUM, HELIUM),
        (
            "a chat's model is not theirs",
            format!("[models]\nwake = \"{opus}\"\n"),
            HELIUM,
            HELIUM,
        ),
        (
            "a yes to Claude",
            agreed_to(&yes_to_claude()),
            SONNET,
            SONNET,
        ),
        (
            "Opus by name",
            format!("[models]\ndream = \"{opus}\"\n{}", agreed_to(YES)),
            opus,
            opus,
        ),
    ];
    for (row, config, dream, skeptic) in rows {
        let (claude, cl) = on_claude();
        let off = Off::new("c3t15", "22 12:00");
        updated(&off);
        let how = How {
            config: Some(config),
            claude,
            ..How::default()
        };
        let mut dd = off.start(&how).await;
        let settings = dd.a.call("dream.settings", json!({})).await;
        let models = &settings["result"]["models"];
        assert_eq!(models["dream"], dream, "{row}: {settings}");
        assert_eq!(models["dreamSkeptic"], skeptic, "{row}: {settings}");
        assert!(cl.seen().is_empty(), "{row}");
        dd.stop().await;
    }
}

/// A yes to Claude stays one when only Gemini has a key: nobody else dreams, the note says why (D6 B9), and the chats are read once the key is there.
#[tokio::test(flavor = "multi_thread")]
async fn t15_a_yes_waits_for_its_own_key() {
    let off = off("c3t15k", Some("Go on."));
    updated(&off);
    off.tf.allow(false);
    let (claude, cl) = told(|_| says(NOTHING));
    let with_key = How {
        real_steps: true,
        ..released(Some(format!("[dreams]\n{}", yes_to_claude())), &claude)
    };
    let without = How {
        claude: None,
        ..with_key.clone()
    };
    let mut dd = off.start(&without).await;
    dd.to("22 22:40").await;
    assert_eq!(ends(&dd), ["applied"]);
    let shown = dd.a.call("dream.notes", json!({ "limit": 9 })).await;
    let not_done = &shown["result"]["notes"][0]["notDone"];
    assert_eq!(not_done[0]["why"], "authFailed", "{shown}");
    assert!(dd.tf.all().is_empty(), "Gemini was asked");
    assert!(cl.seen().is_empty());

    let dd = dd.restart(&with_key).await;
    dd.to("23 22:40").await;
    assert_eq!(models(&cl), [SONNET], "the chat of the night before");
    assert_eq!(cl.refused(), [""; 0]);
    assert!(dd.tf.all().is_empty(), "Gemini was asked");
    dd.stop().await;
}

/// The entries the keychain was asked for since the last time.
fn read_since(how: &How) -> Vec<String> {
    let mut reads = how.reads.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::take(&mut *reads)
}

/// Without a yes no look reads the keychain. A look would read the entry of every provider, while a task on Gemini that runs no command reads Gemini's alone, so Claude's entry tells the two apart.
#[tokio::test(flavor = "multi_thread")]
async fn t49_without_a_yes_no_look_reads_the_keys() {
    for (row, config) in [
        ("no answer", None),
        ("a no", Some("[dreams]\nenabled = false\n".to_owned())),
    ] {
        let (claude, cl) = on_claude();
        let off = Off::new("c3t49", "22 21:50");
        off.tf.allow(false);
        let how = released(config, &claude);
        let mut dd = off.start(&how).await;
        let chat = dd.chat().await;
        dd.settle().await;
        assert!(!read_since(&how).is_empty(), "{row}: nothing is counted");

        let looks = dd.pc.looks();
        dd.to("22 23:30").await;
        dd.pc.plug(false);
        dd.to("23 12:00").await;
        dd.pc.plug(true);
        dd.pc.sleeps_for(Duration::from_hours(1));
        dd.to("23 23:30").await;
        assert!(dd.pc.looks() >= looks + 9, "{row}: too few looks");
        assert_eq!(read_since(&how), [""; 0], "{row}: a look read the keys");

        let task = dd.stream(chat).await;
        dd.to("23 23:40").await;
        dd.end(task).await;
        dd.to("23 23:59").await;
        let own = read_since(&how);
        assert!(!own.is_empty(), "{row}: the task needs its key");
        let is_geminis = |entry: &String| entry.starts_with("gemini-");
        assert!(own.iter().all(is_geminis), "{row}: a look in it: {own:?}");
        assert!(cl.seen().is_empty() && dd.tf.all().is_empty(), "{row}");
        dd.stop().await;
    }
}

/// Before any yes the card and the menu name the provider that the keys of this moment give, however often svapna looked in between.
#[tokio::test(flavor = "multi_thread")]
async fn t49_a_window_hears_of_the_keys_of_now() {
    let (claude, _) = on_claude();
    let own = claude.clone().expect("Claude's side").1;
    let how = How {
        keyless: true,
        ..released(None, &claude)
    };
    let off = Off::new("c3t49w", "22 12:00");
    off.tf.allow(false);
    let mut dd = off.start(&how).await;
    let geminis = crate::support::canary_key();
    let steps = [
        (None, "claude", true),
        (Some(("gemini", Some(&geminis))), "gemini", true),
        (Some(("gemini", None)), "claude", true),
        (Some(("claude", None)), "gemini", false),
        (Some(("claude", Some(&own))), "claude", true),
    ];
    for (n, (change, provider, asks)) in steps.into_iter().enumerate() {
        if let Some((of, key)) = change {
            let (method, params) = match key {
                Some(key) => ("provider.setKey", json!({ "provider": of, "key": key })),
                None => ("provider.removeKey", json!({ "provider": of })),
            };
            let changed = dd.a.call(method, params).await;
            assert_eq!(changed["result"], json!({}), "{n}: {changed}");
        }
        let model = if provider == "claude" { SONNET } else { HELIUM };
        let now = shown(&mut dd.a).await;
        assert_eq!(now, (model.to_owned(), model.to_owned()), "{n}");
        let now = settings(&mut dd.a).await;
        assert_eq!(now["providers"], json!([provider]), "{n}: {now}");
        assert_eq!(now["ask"], asks, "{n}: {now}");
        dd.settle().await;
    }
    dd.stop().await;
}
