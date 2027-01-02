//! FA, a made-up sign-in server that is strict to the standard; SITE, a service that lets only FA's tokens in; and BROWSER, which stands for the user's. All on this PC, with secrets that are plainly made up.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value, json};
use svapna_mcp::sha256_hex;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

use crate::fs::{Era, Flag, Fs, Reply, Seen, Step, page, plain_tool, text_page, usual};

const JSON: &str = "application/json";
const AS_DETAILS: &str = "/.well-known/oauth-authorization-server";
const SITE_DETAILS: &str = "/.well-known/oauth-protected-resource";
/// Longer than anything here takes.
pub const GUARD: Duration = Duration::from_secs(10);

const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL_SAFE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub type Fields = Vec<(String, String)>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn made_up(kind: &str, n: usize) -> String {
    format!("TESTONLY-{kind}{n}-kZqWvTnBxLmPdRsYhGfJcDwE")
}

/// AT1, AT2 and so on: the access tokens of an FA in order.
pub fn at(n: usize) -> String {
    made_up("AT", n)
}

/// RT1, RT2 and so on: its renewal tokens.
pub fn rt(n: usize) -> String {
    made_up("RT", n)
}

fn decoded(text: &str) -> String {
    let (mut out, mut bytes) = (Vec::new(), text.bytes());
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'+' => b' ',
            b'%' => {
                let hex: String = bytes.by_ref().take(2).map(char::from).collect();
                u8::from_str_radix(&hex, 16).unwrap_or(b'?')
            }
            byte => byte,
        });
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A text as it stands in an address or a form.
pub fn encoded(text: &str) -> String {
    let each = text.bytes().map(|b| {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            char::from(b).to_string()
        } else {
            format!("%{b:02X}")
        }
    });
    each.collect::<Vec<String>>().concat()
}

/// The fields of a form, or of an address after its "?".
pub fn fields_of(text: &str) -> Fields {
    let pairs = text.split('&').filter(|pair| !pair.is_empty());
    let split = pairs.map(|pair| pair.split_once('=').unwrap_or((pair, "")));
    split.map(|(k, v)| (decoded(k), decoded(v))).collect()
}

/// The value of a field that is there exactly once.
pub fn field<'a>(fields: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let mut found = fields.iter().filter(|(own, _)| own == name);
    let value = found.next()?;
    found.next().is_none().then_some(value.1.as_str())
}

/// The value of a field of a link, which must be there once.
#[track_caller]
pub fn link_field(link: &str, name: &str) -> String {
    let (_, query) = link.split_once('?').expect("a link with fields");
    let value = field(&fields_of(query), name).map(str::to_owned);
    value.unwrap_or_else(|| panic!("the link has no single {name}"))
}

fn base64(bytes: &[u8], letters: &[u8; 64], pads: bool) -> String {
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let mut word = [0; 4];
        word[1..=three.len()].copy_from_slice(three);
        let word = u32::from_be_bytes(word);
        for n in 0..4 {
            let six = usize::try_from((word >> (18 - 6 * n)) & 63).expect("six bits");
            if n <= three.len() {
                out.push(char::from(letters[six]));
            } else if pads {
                out.push('=');
            }
        }
    }
    out
}

/// What the link must say for this PKCE secret.
fn challenge_of(verifier: &str) -> String {
    let hex = sha256_hex(verifier.as_bytes());
    let digest = (0..32).map(|n| u8::from_str_radix(&hex[2 * n..2 * n + 2], 16).expect("hex"));
    base64(&digest.collect::<Vec<u8>>(), URL_SAFE, false)
}

/// What FA can be asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Door {
    Details,
    Register,
    Exchange,
    Renewal,
    Goodbye,
}

fn door_of(seen: &Seen) -> Door {
    match seen.path.as_str() {
        "/register" => Door::Register,
        "/token" if seen.raw.contains("grant_type=refresh_token") => Door::Renewal,
        "/token" => Door::Exchange,
        "/revoke" => Door::Goodbye,
        _ => Door::Details,
    }
}

#[derive(Debug, Clone)]
struct App {
    id: String,
    back: String,
    secret: Option<String>,
    way: &'static str,
}

#[derive(Debug, Clone)]
struct Grant {
    app: App,
    challenge: String,
    resource: String,
    rights: Option<String>,
}

type Rule = Arc<dyn Fn(&Seen, Reply) -> Reply + Send + Sync>;
type Instead = Arc<dyn Fn(&Seen) -> Reply + Send + Sync>;
type Change = Arc<dyn Fn(&mut Value) + Send + Sync>;

#[derive(Default)]
struct State {
    base: String,
    /// Fields of its details that are other ones; null for one that is missing.
    changes: Map<String, Value>,
    places: Vec<String>,
    secret: Option<(&'static str, String, u64)>,
    apps: HashMap<String, App>,
    codes: HashMap<String, Grant>,
    renewals: HashMap<String, Grant>,
    owners: HashMap<String, App>,
    good: Vec<String>,
    given: usize,
    asked: usize,
    change: Option<Change>,
    instead: HashMap<Door, Instead>,
    after: HashMap<Door, Rule>,
    wrong: Vec<String>,
}

/// An error as the standard has it.
pub fn refusal(status: u16, error: &str, text: &str) -> Reply {
    let body = json!({ "error": error, "error_description": text });
    page(status, &[], JSON, &body.to_string())
}

pub fn document(value: &Value) -> Reply {
    page(200, &[], JSON, &value.to_string())
}

/// The reply, once the flag is set.
pub fn held(flag: &Flag, reply: Reply) -> Reply {
    [vec![Step::Until(flag.clone())], reply].concat()
}

/// The start of an answer that breaks off in its middle.
pub fn broken() -> Reply {
    let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 400\r\n\r\n";
    vec![Step::Send(format!("{head}{{\"access").into_bytes())]
}

impl State {
    fn details(&self) -> Value {
        let base = &self.base;
        let mut details = json!({
            "issuer": base,
            "authorization_endpoint": format!("{base}/authorize"),
            "token_endpoint": format!("{base}/token"),
            "registration_endpoint": format!("{base}/register"),
            "revocation_endpoint": format!("{base}/revoke"),
            "response_types_supported": ["code"],
            "code_challenge_methods_supported": ["S256"],
            "scopes_supported": ["read", "write", "offline_access"],
        });
        let own = details.as_object_mut().expect("an object");
        for (name, value) in &self.changes {
            if value.is_null() {
                own.remove(name);
            } else {
                own.insert(name.clone(), value.clone());
            }
        }
        details
    }

    fn register(&mut self, seen: &Seen) -> Reply {
        let backs = seen.body["redirect_uris"].as_array();
        let back = match backs.map(Vec::as_slice) {
            Some([Value::String(back)]) => back.clone(),
            _ => return self.refuse("not exactly one callback address"),
        };
        if !back.starts_with("http://localhost:") || !back.ends_with("/callback") {
            return self.refuse("another callback address");
        }
        let id = format!("app-{}", self.apps.len() + 1);
        let mut answer = json!({
            "client_id": id, "client_name": "svapna", "redirect_uris": [back],
            "token_endpoint_auth_method": "none",
        });
        let (mut secret, mut way) = (None, "none");
        if let Some((own_way, own, ends)) = &self.secret {
            answer["token_endpoint_auth_method"] = json!(own_way);
            answer["client_secret"] = json!(own);
            answer["client_secret_expires_at"] = json!(ends);
            (secret, way) = (Some(own.clone()), *own_way);
        }
        let app = App {
            id: id.clone(),
            back,
            secret,
            way,
        };
        self.apps.insert(id, app);
        page(201, &[], JSON, &answer.to_string())
    }

    fn refuse(&mut self, what: &str) -> Reply {
        self.wrong.push(what.to_owned());
        refusal(400, "invalid_request", what)
    }

    fn exchange(&mut self, seen: &Seen) -> Reply {
        let form = fields_of(&seen.raw);
        let code = field(&form, "code").unwrap_or_default();
        let Some(grant) = self.codes.remove(code) else {
            return refusal(400, "invalid_grant", "no such code");
        };
        let verifier = field(&form, "code_verifier").unwrap_or_default();
        let wrong = [
            (
                "the kind",
                field(&form, "grant_type") == Some("authorization_code"),
            ),
            (
                "the callback address",
                field(&form, "redirect_uri") == Some(grant.app.back.as_str()),
            ),
            (
                "the resource",
                field(&form, "resource") == Some(grant.resource.as_str()),
            ),
            ("the PKCE secret", challenge_of(verifier) == grant.challenge),
            ("the client", knows(&grant.app, seen, &form)),
        ];
        if let Some((what, _)) = wrong.iter().find(|(_, fits)| !fits) {
            return self.refuse(&format!("at the exchange: {what}"));
        }
        self.tokens(&grant, None)
    }

    fn renew(&mut self, seen: &Seen) -> Reply {
        let form = fields_of(&seen.raw);
        let token = field(&form, "refresh_token").unwrap_or_default();
        let Some(grant) = self.renewals.remove(token) else {
            return refusal(400, "invalid_grant", "this one was used or never given");
        };
        let fits = field(&form, "resource") == Some(grant.resource.as_str())
            && field(&form, "scope").is_none()
            && knows(&grant.app, seen, &form);
        if !fits {
            return self.refuse("at a renewal: the resource, the rights or the client");
        }
        self.tokens(&grant, Some(token))
    }

    /// The next two tokens, in the answer as the test changes it.
    fn tokens(&mut self, grant: &Grant, old: Option<&str>) -> Reply {
        self.given += 1;
        let mut answer = json!({
            "access_token": at(self.given), "refresh_token": rt(self.given),
            "token_type": "Bearer", "expires_in": 3_600,
        });
        if let Some(rights) = &grant.rights {
            answer["scope"] = json!(rights);
        }
        if let Some(change) = &self.change {
            change(&mut answer);
            let fields = answer.as_object_mut().expect("an object");
            fields.retain(|_, value| !value.is_null());
        }
        if let Some(access) = answer["access_token"].as_str() {
            self.good.push(access.to_owned());
            self.owners.insert(access.to_owned(), grant.app.clone());
        }
        let renewal = answer["refresh_token"].as_str().filter(|t| !t.is_empty());
        if let Some(renewal) = renewal.or(old) {
            self.renewals.insert(renewal.to_owned(), grant.clone());
            self.owners.insert(renewal.to_owned(), grant.app.clone());
        }
        document(&answer)
    }

    fn goodbye(&mut self, seen: &Seen) -> Reply {
        let form = fields_of(&seen.raw);
        let token = field(&form, "token").unwrap_or_default();
        let owner = self.owners.get(token).cloned();
        if !owner.is_some_and(|app| knows(&app, seen, &form)) {
            return self.refuse("at a sign-out: the token or the client");
        }
        text_page(200, "")
    }

    fn usual(&mut self, door: Door, seen: &Seen) -> Reply {
        match door {
            Door::Details if self.places.contains(&seen.path) => document(&self.details()),
            Door::Details => text_page(404, ""),
            Door::Register => self.register(seen),
            Door::Exchange => self.exchange(seen),
            Door::Renewal => self.renew(seen),
            Door::Goodbye => self.goodbye(seen),
        }
    }
}

/// Whether a request names its app in the way the app was told.
fn knows(app: &App, seen: &Seen, form: &[(String, String)]) -> bool {
    let (id, secret) = (field(form, "client_id"), field(form, "client_secret"));
    let basic = seen.header("authorization");
    let own = app.secret.as_deref();
    match app.way {
        "client_secret_basic" => {
            let pair = format!("{}:{}", app.id, encoded(own.unwrap_or_default()));
            let want = format!("Basic {}", base64(pair.as_bytes(), STANDARD, true));
            basic == Some(want.as_str()) && secret.is_none()
        }
        "client_secret_post" => basic.is_none() && id == Some(app.id.as_str()) && secret == own,
        _ => basic.is_none() && id == Some(app.id.as_str()) && secret.is_none(),
    }
}

fn answer(state: &Mutex<State>, seen: &Seen) -> Reply {
    let door = door_of(seen);
    let instead = lock(state).instead.get(&door).cloned();
    if let Some(instead) = instead {
        return instead(seen);
    }
    let (reply, after) = {
        let mut state = lock(state);
        (state.usual(door, seen), state.after.get(&door).cloned())
    };
    match after {
        Some(after) => after(seen, reply),
        None => reply,
    }
}

pub struct Fa {
    pub door: Fs,
    state: Arc<Mutex<State>>,
}

impl Fa {
    pub fn new() -> Self {
        let door = Fs::new();
        let state = Arc::new(Mutex::new(State {
            base: door.url_of(""),
            places: vec![AS_DETAILS.to_owned()],
            ..State::default()
        }));
        let own = Arc::clone(&state);
        door.on("", move |seen| answer(&own, seen));
        Self { door, state }
    }

    pub fn base(&self) -> String {
        self.door.url_of("")
    }

    /// One field of its details; null takes it away.
    pub fn says(&self, name: &str, value: Value) {
        lock(&self.state).changes.insert(name.to_owned(), value);
    }

    pub fn details(&self) -> Value {
        lock(&self.state).details()
    }

    /// The paths at which its details lie.
    pub fn lies_at(&self, paths: &[&str]) {
        lock(&self.state).places = paths.iter().map(|p| (*p).to_owned()).collect();
    }

    /// Gives every new app a secret, to be sent this way until then.
    pub fn gives_secret(&self, way: &'static str, secret: &str, ends: u64) {
        lock(&self.state).secret = Some((way, secret.to_owned(), ends));
    }

    /// Changes each answer with tokens from now on; null takes a field away.
    pub fn gives(&self, change: impl Fn(&mut Value) + Send + Sync + 'static) {
        lock(&self.state).change = Some(Arc::new(change));
    }

    /// Answers so without doing anything.
    pub fn instead(&self, door: Door, rule: impl Fn(&Seen) -> Reply + Send + Sync + 'static) {
        lock(&self.state).instead.insert(door, Arc::new(rule));
    }

    /// Does what it was asked, and then answers so.
    pub fn after(&self, door: Door, rule: impl Fn(&Seen, Reply) -> Reply + Send + Sync + 'static) {
        lock(&self.state).after.insert(door, Arc::new(rule));
    }

    /// Does as it was asked at this door, and answers once the flag is set.
    pub fn holds(&self, door: Door) -> Flag {
        let flag = Flag::default();
        let own = flag.clone();
        self.after(door, move |_, reply| held(&own, reply));
        flag
    }

    pub fn as_usual(&self, door: Door) {
        let mut state = lock(&self.state);
        state.instead.remove(&door);
        state.after.remove(&door);
        state.change = None;
    }

    /// No access token is good any more; the renewal tokens are.
    pub fn spoils(&self) {
        lock(&self.state).good.clear();
    }

    pub fn seen(&self, door: Door) -> Vec<Seen> {
        let mut seen = self.door.seen();
        seen.retain(|one| door_of(one) == door);
        seen
    }

    pub fn count(&self, door: Door) -> usize {
        self.seen(door).len()
    }

    /// The fields of the last request at this door.
    #[track_caller]
    pub fn last(&self, door: Door) -> Fields {
        let last = self.seen(door).pop();
        fields_of(&last.unwrap_or_else(|| panic!("nothing at {door:?}")).raw)
    }

    /// The user says yes at this link; gives the address the browser is sent to.
    #[track_caller]
    pub fn allow(&self, link: &str) -> String {
        let (_, query) = link.split_once('?').expect("a link with fields");
        let asked = fields_of(query);
        let get = |name: &str| link_field(link, name);
        assert_eq!(get("response_type"), "code");
        assert_eq!(get("code_challenge_method"), "S256");
        let mut state = lock(&self.state);
        let app = state.apps.get(&get("client_id")).cloned();
        let app = app.expect("an app that FA knows");
        assert_eq!(get("redirect_uri"), app.back, "the callback address");
        state.asked += 1;
        let code = made_up("CODE", state.asked);
        let grant = Grant {
            app: app.clone(),
            challenge: get("code_challenge"),
            resource: get("resource"),
            rights: field(&asked, "scope").map(str::to_owned),
        };
        state.codes.insert(code.clone(), grant);
        format!("{}?code={code}&state={}", app.back, encoded(&get("state")))
    }

    #[track_caller]
    pub fn assert_strict(&self) {
        let wrong = lock(&self.state).wrong.clone();
        assert!(wrong.is_empty(), "FA refused as wrong: {wrong:?}");
    }
}

/// The callback address of a link with its right state and `rest`, as after an error.
#[track_caller]
pub fn back_with(link: &str, rest: &str) -> String {
    let (back, state) = (link_field(link, "redirect_uri"), link_field(link, "state"));
    format!("{back}?state={}&{rest}", encoded(&state))
}

struct Told {
    /// The texts of its 401, each a header of its own.
    challenges: Vec<String>,
    pages: HashMap<String, Reply>,
    path: String,
}

fn wants_sign_in(told: &Mutex<Told>) -> Reply {
    let texts = lock(told).challenges.clone();
    let headers: Vec<(&str, &str)> = texts
        .iter()
        .map(|text| ("www-authenticate", text.as_str()))
        .collect();
    page(401, &headers, "text/plain", "MARK-401 no")
}

fn lets_in(state: &Mutex<State>, seen: &Seen) -> bool {
    let token = seen.header("authorization").unwrap_or_default();
    let good = lock(state).good.clone();
    good.iter().any(|one| token == format!("Bearer {one}"))
}

pub type Answers = Box<dyn Fn(&Seen) -> Reply + Send + Sync>;

/// A service and the sign-in server it names.
pub struct Site {
    pub fs: Fs,
    pub fa: Fa,
    told: Arc<Mutex<Told>>,
    path: String,
    era: Era,
}

impl Site {
    pub fn new() -> Self {
        Self::of("/mcp", Era::New)
    }

    pub fn at(path: &str) -> Self {
        Self::of(path, Era::New)
    }

    pub fn of(path: &str, era: Era) -> Self {
        let site = Self {
            fs: Fs::new(),
            fa: Fa::new(),
            told: Arc::new(Mutex::new(Told {
                challenges: Vec::new(),
                pages: HashMap::new(),
                path: path.to_owned(),
            })),
            path: path.to_owned(),
            era,
        };
        site.asks_for("read");
        site.describes(|_| {});
        let (told, state) = (Arc::clone(&site.told), Arc::clone(&site.fa.state));
        site.fs.on("", move |seen| {
            if seen.verb != "GET" {
                return text_page(202, "");
            }
            let (own, is_service) = {
                let told = lock(&told);
                (told.pages.get(&seen.path).cloned(), told.path == seen.path)
            };
            match own {
                Some(reply) => reply,
                None if is_service && lets_in(&state, seen) => text_page(405, ""),
                None if is_service => wants_sign_in(&told),
                None => text_page(404, ""),
            }
        });
        site.on("*", site.answers());
        site
    }

    /// What it says to those it lets in.
    pub fn answers(&self) -> Answers {
        let tools = json!([plain_tool("read_issue"), plain_tool("post_comment")]);
        let era = self.era;
        Box::new(move |seen| usual(seen, era, &tools))
    }

    pub fn url(&self) -> String {
        self.fs.url_of(&self.path)
    }

    /// Answers `method` so to those who come with a good token.
    pub fn on(&self, method: &str, rule: impl Fn(&Seen) -> Reply + Send + Sync + 'static) {
        let (told, state) = (Arc::clone(&self.told), Arc::clone(&self.fa.state));
        self.fs.on(method, move |seen| {
            if lets_in(&state, seen) {
                rule(seen)
            } else {
                wants_sign_in(&told)
            }
        });
    }

    /// Lets anyone connect and read the list; only a call wants a sign-in.
    pub fn is_open(&self) {
        self.fs.on("*", self.answers());
        self.on("tools/call", self.answers());
    }

    /// The path at which its details lie when nothing else is said.
    pub fn details_path(&self) -> String {
        format!("{SITE_DETAILS}{}", self.path)
    }

    /// Its 401 names the address of its details, and these rights.
    pub fn asks_for(&self, rights: &str) {
        let address = self.fs.url_of(&self.details_path());
        let text = format!("Bearer resource_metadata=\"{address}\", scope=\"{rights}\"");
        self.challenges(&[&text]);
    }

    pub fn challenges(&self, texts: &[&str]) {
        lock(&self.told).challenges = texts.iter().map(|t| (*t).to_owned()).collect();
    }

    /// Its details as they usually are.
    pub fn details(&self) -> Value {
        json!({ "resource": self.url(), "authorization_servers": [self.fa.base()] })
    }

    /// Changes its details at their usual place.
    pub fn describes(&self, change: impl FnOnce(&mut Value)) {
        let mut details = self.details();
        change(&mut details);
        self.page(&self.details_path(), document(&details));
    }

    pub fn page(&self, path: &str, reply: Reply) {
        lock(&self.told).pages.insert(path.to_owned(), reply);
    }

    /// Takes every page away and says nothing of where details are.
    pub fn is_bare(&self) {
        lock(&self.told).pages.clear();
        self.challenges(&["Bearer"]);
    }

    /// The requests to the service itself, without those for its pages.
    pub fn uses(&self) -> Vec<Seen> {
        let mut seen = self.fs.seen();
        seen.retain(|one| one.verb != "GET");
        seen
    }

    /// The tokens the service got, one for each request; empty for none.
    pub fn tokens(&self) -> Vec<String> {
        let own = |seen: &Seen| seen.header("authorization").unwrap_or_default().to_owned();
        self.uses().iter().map(own).collect()
    }
}

/// Sends these bytes to a port of this PC and gives all that came back.
pub async fn sends(ip: &str, port: u16, request: &[u8]) -> String {
    let asking = async {
        let mut stream = TcpStream::connect((ip, port)).await.expect("the port");
        let _ = stream.write_all(request).await;
        let mut got = Vec::new();
        let _ = stream.read_to_end(&mut got).await;
        String::from_utf8_lossy(&got).into_owned()
    };
    let got = tokio::time::timeout(GUARD, asking).await;
    got.expect("an answer or the end of the connection")
}

/// The port and the rest of a callback address.
#[track_caller]
pub fn split(address: &str) -> (u16, &str) {
    let rest = address.strip_prefix("http://localhost:");
    let (port, _) = rest.and_then(|rest| rest.split_once('/')).expect("a port");
    let path = &address["http://localhost:".len() + port.len()..];
    (port.parse().expect("a number"), path)
}

/// The request a browser makes for this address.
pub fn request_for(address: &str, more: &str) -> String {
    let (port, path) = split(address);
    format!(
        "GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\nUser-Agent: Mozilla/5.0\r\nAccept: text/html\r\nCookie: theme=dark\r\n{more}\r\n"
    )
}

/// BROWSER opens an address on this PC and gives the whole answer.
pub async fn visit(address: &str) -> String {
    let request = request_for(address, "");
    sends("127.0.0.1", split(address).0, request.as_bytes()).await
}

/// Whether nothing holds this port on either address of this PC.
pub fn is_free(port: u16) -> bool {
    use std::io::ErrorKind::{AddrInUse, PermissionDenied};
    ["127.0.0.1", "::1"].iter().all(|ip| {
        let bound = std::net::TcpListener::bind((*ip, port));
        !bound.is_err_and(|e| matches!(e.kind(), AddrInUse | PermissionDenied))
    })
}
