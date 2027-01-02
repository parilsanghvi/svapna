//! What is kept of a sign-in (V2.6 MCP6 K3) and what an answer with a token must be (S9); where it is kept is the list's matter.

use std::collections::HashSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use svapna_protocol::{Secret, ToolServerSignIn, ToolServerSignInState as State};

use crate::check::MAX_VALUE_CHARS;
use crate::server::sha256_hex;

const KEPT_VERSION: u64 = 1;
/// A token is renewed once less than this is left, or less than half its life (U2).
const MARGIN_MS: u64 = 30_000;
/// The most rights a window gets, and the most characters of one.
const MAX_RIGHTS_SHOWN: usize = 100;
const MAX_RIGHT_CHARS: usize = 256;

/// The two places of one sign-in, as the entry names them (K1).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Places {
    pub first: String,
    pub second: String,
}

impl Places {
    /// Writes go to both in turn, so the number says which one it is (K4).
    pub fn at(&self, number: u64) -> &str {
        if number % 2 == 1 {
            &self.first
        } else {
            &self.second
        }
    }

    pub fn both(&self) -> [&str; 2] {
        [&self.first, &self.second]
    }
}

/// How the client names itself when it asks for a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    /// Only its id.
    Id,
    /// Id and secret in a header.
    Header,
    /// Id and secret in the body.
    Body,
}

/// svapna as the sign-in server knows it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Client {
    pub id: String,
    pub secret: Option<Secret>,
    /// When the secret ends, in milliseconds since 1970.
    pub secret_ends: Option<u64>,
    pub way: Way,
    pub port: u16,
}

/// The tokens of one answer.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    pub access: Secret,
    /// When it ends and when to renew it, in milliseconds since 1970.
    pub ends: Option<u64>,
    pub renew_at: Option<u64>,
    pub renewal: Option<Secret>,
}

/// A sign-in as it lies in the key store.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    v: u64,
    pub number: u64,
    /// The hash of the whole address it is for (K5).
    pub address: String,
    pub issuer: String,
    /// The host of the sign-in page.
    pub host: String,
    pub token_url: String,
    pub revoke_url: Option<String>,
    pub resource: String,
    /// `None` once the sign-in server has forgotten it.
    pub client: Option<Client>,
    /// `None` once the sign-in has ended.
    pub tokens: Option<Tokens>,
    pub asked: Vec<String>,
    pub granted: Vec<String>,
    pub signed_in_at: String,
}

/// What is known of a sign-in before its first token.
pub struct Start {
    pub address: String,
    pub issuer: String,
    pub host: String,
    pub token_url: String,
    pub revoke_url: Option<String>,
    pub resource: String,
    pub client: Client,
    pub asked: Vec<String>,
}

/// Milliseconds since 1970.
pub fn millis(time: SystemTime) -> u64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

impl Kept {
    pub fn new(start: Start, answer: Answer, signed_in_at: String) -> Self {
        let granted = answer.rights.unwrap_or_else(|| start.asked.clone());
        Self {
            v: KEPT_VERSION,
            number: 1,
            address: sha256_hex(start.address.as_bytes()),
            issuer: start.issuer,
            host: start.host,
            token_url: start.token_url,
            revoke_url: start.revoke_url,
            resource: start.resource,
            client: Some(start.client),
            tokens: Some(answer.tokens),
            asked: start.asked,
            granted,
            signed_in_at,
        }
    }

    /// With the tokens of a renewal; what the answer leaves out stays (U4).
    pub fn renewed(&self, mut answer: Answer) -> Self {
        let old = self.tokens.as_ref().and_then(|t| t.renewal.clone());
        answer.tokens.renewal = answer.tokens.renewal.or(old);
        Self {
            tokens: Some(answer.tokens),
            granted: answer.rights.unwrap_or_else(|| self.granted.clone()),
            ..self.clone()
        }
    }

    /// The sign-in after its end (U8); what stays says so.
    pub fn ended(&self, forgets_client: bool) -> Self {
        Self {
            tokens: None,
            client: self.client.clone().filter(|_| !forgets_client),
            ..self.clone()
        }
    }

    /// The value as it is written; `None` when it is over the limit (K3).
    pub fn text(&self) -> Option<Secret> {
        let text = serde_json::to_string(self).ok()?;
        (text.chars().count() <= MAX_VALUE_CHARS).then(|| Secret::new(text))
    }

    pub fn read(text: &Secret) -> Option<Self> {
        let kept: Self = serde_json::from_str(text.expose()).ok()?;
        (kept.v == KEPT_VERSION).then_some(kept)
    }

    pub fn is_for(&self, whole_address: &str) -> bool {
        self.address == sha256_hex(whole_address.as_bytes())
    }

    /// Whether it can still be used or renewed.
    pub fn is_good(&self, now: u64) -> bool {
        self.tokens.as_ref().is_some_and(|t| {
            (t.renewal.is_some() && self.client.is_some()) || t.ends.is_none_or(|ends| now < ends)
        })
    }

    pub fn can_renew(&self) -> bool {
        self.client.is_some() && self.tokens.as_ref().is_some_and(|t| t.renewal.is_some())
    }

    /// Everything in it that is secret (U9).
    pub fn secrets(&self) -> Vec<Secret> {
        let tokens = self.tokens.iter();
        let tokens = tokens.flat_map(|t| [Some(t.access.clone()), t.renewal.clone()]);
        let client = self.client.iter().map(|client| client.secret.clone());
        tokens.chain(client).flatten().collect()
    }

    /// Its part of what a window sees.
    pub fn view(&self, state: State) -> ToolServerSignIn {
        let rights = self.granted.iter().take(MAX_RIGHTS_SHOWN);
        ToolServerSignIn {
            host: Some(self.host.clone()),
            signed_in_at: Some(self.signed_in_at.clone()),
            renews: self.can_renew(),
            rights: (!self.granted.is_empty()).then(|| rights.map(|r| shown_right(r)).collect()),
            ..view(state)
        }
    }
}

/// A right as a window gets it.
pub fn shown_right(right: &str) -> String {
    right.chars().take(MAX_RIGHT_CHARS).collect()
}

/// A view that says only how it stands.
pub const fn view(state: State) -> ToolServerSignIn {
    ToolServerSignIn {
        state,
        host: None,
        signed_in_at: None,
        renews: false,
        rights: None,
        link: None,
        needs_more: None,
        fault: None,
    }
}

/// An answer with a token that passed the checks.
#[derive(Debug)]
pub struct Answer {
    pub tokens: Tokens,
    /// `None` when the answer names none.
    pub rights: Option<Vec<String>>,
}

/// The rights in a text that names them one after another; what can't be a right is left out.
pub fn rights_in(text: &str) -> Vec<String> {
    let mut once = HashSet::new();
    let mut rights: Vec<String> = Vec::new();
    for right in text.split_ascii_whitespace() {
        let is_right = right
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'"' && b != b'\\');
        if is_right && once.insert(right) {
            rights.push(right.to_owned());
        }
    }
    rights
}

/// Reads an answer of the token address by S9; `None` when it can't be used.
pub fn answer_of(body: &[u8], now: u64) -> Option<Answer> {
    let fields: Value = serde_json::from_slice(body).ok()?;
    let text = |name: &str| fields.get(name).and_then(Value::as_str);
    if fields.get("error").is_some_and(|e| !e.is_null()) {
        return None;
    }
    if !text("token_type")?.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let access = text("access_token")?;
    if access.is_empty() || !access.bytes().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    let life = match fields.get("expires_in") {
        None | Some(Value::Null) => None,
        Some(life) => Some(seconds(life)?),
    };
    let (mut ends, mut renew_at) = (None, None);
    if let Some(life) = life {
        let life = life.saturating_mul(1_000);
        let end = now.saturating_add(life);
        ends = Some(end);
        renew_at = Some(end - MARGIN_MS.min(life / 2));
    }
    Some(Answer {
        tokens: Tokens {
            access: Secret::new(access.to_owned()),
            ends,
            renew_at,
            renewal: text("refresh_token")
                .filter(|t| !t.is_empty())
                .map(|t| Secret::new(t.to_owned())),
        },
        rights: text("scope").map(rights_in).filter(|r| !r.is_empty()),
    })
}

/// A life in whole seconds; some services write it with a fraction.
fn seconds(life: &Value) -> Option<u64> {
    life.as_u64().or_else(|| {
        let life = life.as_f64().filter(|life| *life >= 0.0)?;
        Duration::try_from_secs_f64(life).ok().map(|d| d.as_secs())
    })
}

/// The `error` and `error_description` of an answer.
pub fn error_of(body: &[u8]) -> Option<(String, Option<String>)> {
    let fields: Value = serde_json::from_slice(body).ok()?;
    let text = |name: &str| fields.get(name).and_then(Value::as_str).map(str::to_owned);
    Some((text("error")?, text("error_description")))
}
