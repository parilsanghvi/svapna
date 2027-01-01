//! The two stored keys (T-C3-01 to 04).

use serde_json::{Value, json};
use svapna_daemon_lib::provider::KeyStore as _;
use svapna_protocol::ProviderId;

use crate::a3::World;
use crate::h::{BOTH, How, T, claude_key, entry, has_key, remove_key, set_key};
use crate::h24::{Probe, always, hello_frame, one, run_with};
use crate::support::{Client, F0, canary_key, code, reason, say, sweep};

const GEMINI: ProviderId = ProviderId::Gemini;
const CLAUDE: ProviderId = ProviderId::Claude;

/// What the store holds for a home, Gemini's key first.
fn held(t: &T) -> [Option<String>; 2] {
    BOTH.map(|provider| {
        let key = t.ks.inner.get(&entry(t.home(), provider));
        key.expect("the store").map(|key| key.expose().to_owned())
    })
}

async fn told(c: &mut Client) -> [Value; 2] {
    [has_key(c, GEMINI).await, has_key(c, CLAUDE).await]
}

fn says(gemini: bool, claude: bool) -> [Value; 2] {
    [json!({ "hasKey": gemini }), json!({ "hasKey": claude })]
}

#[tokio::test]
async fn t01_two_keys_two_entries() {
    let t = T::start("c3t01", &[], &How::default());
    let mut c = t.client().await;
    assert_eq!(told(&mut c).await, says(false, false));
    let (gemini, first, second) = (canary_key(), claude_key(), claude_key());
    for (provider, key) in [(GEMINI, &gemini), (CLAUDE, &first), (CLAUDE, &second)] {
        let stored = set_key(&mut c, provider, key).await;
        assert_eq!(stored["result"], json!({}), "{stored}");
    }
    assert_eq!(held(&t), [Some(gemini.clone()), Some(second.clone())]);
    assert_eq!(t.ks.inner.len(), 2);
    assert_ne!(entry(t.home(), GEMINI), entry(t.home(), CLAUDE));
    for provider in ["openai", "Claude", "", "claude ", "anthropic"] {
        let params = json!({ "provider": provider, "key": claude_key() });
        for method in ["provider.setKey", "provider.hasKey", "provider.removeKey"] {
            let refused = c.call(method, params.clone()).await;
            assert_eq!(code(&refused), Some(-32602), "{method} {provider:?}");
        }
    }
    assert_eq!(held(&t), [Some(gemini.clone()), Some(second.clone())]);
    drop(c);

    let t = t.restart(&How::default()).await;
    let mut c = t.client().await;
    assert_eq!(told(&mut c).await, says(true, true));
    let other = T::start("c3t01b", &[], &How::default());
    let mut there = other.client().await;
    assert_eq!(told(&mut there).await, says(false, false));
    assert_ne!(entry(t.home(), CLAUDE), entry(other.home(), CLAUDE));
    for key in [&gemini, &first, &second] {
        sweep(t.still_home(), key, &t.tt.requests());
    }
    assert!(t.bodies().is_empty(), "storing a key sends nothing");
}

#[tokio::test]
async fn t02_removing_a_key() {
    for (provider, other) in [(GEMINI, CLAUDE), (CLAUDE, GEMINI)] {
        let t = T::start("c3t02", &BOTH, &How::default());
        let mut c = t.client().await;
        let kept = held(&t)[usize::from(other == CLAUDE)].clone();
        t.ks.keeps.store(true, std::sync::atomic::Ordering::SeqCst);
        let failed = remove_key(&mut c, provider).await;
        assert!(failed.get("error").is_some(), "{failed}");
        assert_eq!(has_key(&mut c, provider).await["hasKey"], true);
        t.ks.keeps.store(false, std::sync::atomic::Ordering::SeqCst);
        for _ in 0..2 {
            let removed = remove_key(&mut c, provider).await;
            assert_eq!(removed["result"], json!({}), "{removed}");
            assert_eq!(has_key(&mut c, provider).await["hasKey"], false);
        }
        assert_eq!(has_key(&mut c, other).await["hasKey"], true);
        assert_eq!(held(&t)[usize::from(other == CLAUDE)], kept);
        assert_eq!(t.ks.inner.len(), 1);
        for key in [&t.key, &t.claude] {
            sweep(t.still_home(), key, &t.tt.requests());
        }
    }
}

#[tokio::test]
async fn t03_the_agent_cant_touch_keys() {
    let w = World::new("c3t03");
    let t = T::start("c3t03", &BOTH, &How::default().on(&w));
    let mut c = t.client().await;
    let chat = crate::a3::chat_in(&t, &mut c, &w, "ask").await;
    let mut frames = vec![hello_frame()];
    for provider in BOTH {
        for method in ["setKey", "hasKey", "removeKey"] {
            frames.push(json!({
                "jsonrpc": "2.0", "id": frames.len() + 1, "method": format!("provider.{method}"),
                "params": { "provider": provider.as_str(), "key": "not-a-real-key" },
            }));
        }
    }
    let probes = crate::h24::World::new("c3t03p");
    let probe = Probe::new(&probes, &t, "keys", &frames);
    t.tt.push(one("run_shell", &json!({ "command": probe.command() })));
    t.tt.push(say("ok"));
    let before = held(&t);
    run_with(&t, &mut c, &chat.id, always("allowOnce")).await;
    let out = probe.output();
    let first = out.lines().find_map(|line| line.strip_prefix("FIRST "));
    let first: Value = serde_json::from_str(first.expect("an answer")).expect("JSON");
    assert_eq!(first["error"]["code"], -32004, "{out}");
    assert!(first["id"].is_null(), "{out}");
    assert!(!out.contains("\"result\""), "{out}");
    assert_eq!(held(&t), before);
}

/// A key that svapna refuses, with the reason for Gemini and the one for Claude; `None` is P1.3 V17's refusal.
type Wrong = (
    &'static str,
    String,
    Option<&'static str>,
    Option<&'static str>,
);

fn wrong_keys(key: &str) -> Vec<Wrong> {
    let tail = &key[key.len() - 40..];
    let admin = format!("{}{}{tail}", "sk-ant", "-admin01-");
    let login = format!("{}{}{tail}", "sk-ant", "-oat01-");
    let other = format!("{}{tail}", "sk-proj-");
    let not = Some("notAnApiKey");
    let not_claudes = Some("notAClaudeKey");
    vec![
        ("an admin key", admin, not, not),
        ("a login token", login, not, not),
        ("quoted", format!("\"{key}\""), Some(""), not_claudes),
        (
            "upper case",
            key.replacen("sk-ant", "SK-ANT", 1),
            Some(""),
            not_claudes,
        ),
        ("another maker's", other, Some(""), not_claudes),
        ("empty", String::new(), None, None),
        ("too long", key.repeat(12), None, None),
    ]
}

/// The reason `""` stands for a key that is taken: nothing about it says it is another maker's.
#[tokio::test]
async fn t04_a_key_in_the_wrong_place() {
    let t = T::start("c3t04", &BOTH, &How::default());
    let mut c = t.client().await;
    let (gemini, claude) = (canary_key(), claude_key());
    let mut rows = wrong_keys(&claude);
    rows.push(("Claude's", claude.clone(), Some("wrongProvider"), Some("")));
    rows.push(("Gemini's", gemini, Some(""), Some("notAClaudeKey")));
    for (label, key, for_gemini, for_claude) in rows {
        for (provider, want) in [(GEMINI, for_gemini), (CLAUDE, for_claude)] {
            if want == Some("") {
                continue;
            }
            let before = held(&t);
            let answer = set_key(&mut c, provider, &key).await;
            assert_eq!(code(&answer), Some(-32602), "{label} {provider}");
            assert_eq!(reason(&answer), want, "{label} {provider}");
            assert_eq!(held(&t), before, "{label} {provider}: the old key stays");
            let said = answer.to_string();
            assert!(key.is_empty() || !said.contains(&key), "{label}: {said}");
            assert!(!said.contains("Gemini"), "{label}: {said}");
            if !key.is_empty() {
                sweep(t.still_home(), &key, &t.tt.requests());
            }
        }
    }
    let around = format!("  {claude}\r\n");
    let stored = set_key(&mut c, CLAUDE, &around).await;
    assert_eq!(stored["result"], json!({}), "{stored}");
    assert_eq!(held(&t)[1], Some(claude));
}

/// A chat on Claude sends its key in the one header, and Gemini's goes nowhere near it.
#[tokio::test]
async fn t01_each_request_carries_its_own_providers_key() {
    let f = F0::new("c3t01c");
    let t = T::start("c3t01c", &BOTH, &How::wake(crate::cl::SONNET));
    let mut c = t.client().await;
    let chat = t.create(&mut c, &f.repo).await;
    t.push([crate::cl::says("Hello.")]);
    t.say(&mut c, &chat, "hello").await;
    let seen = t.cl.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].header("x-api-key"), Some(t.claude.as_str()));
    let holds = |value: &String| value.contains(&t.key);
    assert!(!seen[0].headers.iter().any(|(_, value)| holds(value)));
    assert!(t.tt.requests().is_empty());
    t.done();
}
