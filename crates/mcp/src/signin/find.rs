//! Where to sign in (V2.6 MCP6 S2 to S6): the service's details, the sign-in server's, svapna's registration there and the link.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use http::{HeaderValue, Request, header};
use rmcp::transport::auth::{
    AuthError, AuthorizationManager, AuthorizationMetadata, AuthorizationMetadataSource as Source,
    InMemoryStateStore, OAuthClientConfig, ProtectedResourceMetadataInvalidReason as BadDetails,
    StateStore as _, WWWAuthenticateParams,
};
use serde_json::Value;
use svapna_protocol::Secret;
use url::Url;

use super::fault::{Danger, SignInFault};
use super::http::{ForLibrary, Http, NoAnswer};
use super::keep::{self, Client, Way, error_of, rights_in};
use super::wait::Port;

/// The longest link (S6).
const MAX_LINK_CHARS: usize = 8_192;
/// The right that lets many services renew.
pub const OFFLINE: &str = "offline_access";
const METHODS: &str = "token_endpoint_auth_methods_supported";

/// The service's and its sign-in server's details, checked.
pub struct Found {
    manager: AuthorizationManager,
    metadata: AuthorizationMetadata,
    http: Arc<Http>,
    pub issuer: String,
    /// The host of the sign-in page.
    pub host: String,
    /// What the library sends, once there is a link.
    pub resource: String,
    /// Whether the user ticked the path as secret.
    hides_path: bool,
    /// The rights the service's own details name.
    pub rights: Vec<String>,
    pub offers_offline: bool,
    /// Whether every answer in the browser names the issuer.
    pub names_issuer: bool,
}

/// A sign-in that waits for the browser.
pub struct Ready {
    pub link: String,
    pub state: String,
    /// The PKCE secret, to blank it out.
    pub verifier: Secret,
    pub client: Client,
}

/// What a document of the service holds of its details.
struct Details {
    resource: String,
    servers: Vec<String>,
    rights: Vec<String>,
}

fn details_in(document: &[u8]) -> Option<Details> {
    let fields: Value = serde_json::from_slice(document).ok()?;
    let texts = |name: &str| -> Vec<String> {
        let list = fields.get(name).and_then(Value::as_array);
        let list = list.into_iter().flatten().filter_map(Value::as_str);
        list.map(str::to_owned).collect()
    };
    Some(Details {
        resource: fields.get("resource")?.as_str()?.to_owned(),
        servers: texts("authorization_servers"),
        rights: texts("scopes_supported"),
    })
}

impl Http {
    /// The service's own, which come before those of any sign-in server.
    fn details(&self) -> Option<Details> {
        self.documents().iter().find_map(|d| details_in(d))
    }

    /// What a request without an answer means for the sign-in.
    fn fault_of_last(&self) -> Option<SignInFault> {
        let last = self.last()?;
        match last.outcome {
            Err(NoAnswer::Refused(why)) => Some(SignInFault::Unsafe(why)),
            Err(NoAnswer::NotReached) => Some(SignInFault::NotReached { host: last.host }),
            Err(NoAnswer::Unusable) => Some(SignInFault::Failed {
                host: last.host,
                text: None,
            }),
            Ok(_) => None,
        }
    }

    fn last_host(&self) -> String {
        self.last().map_or_else(String::new, |last| last.host)
    }

    /// The error in the last answer, if it has one in the standard's form.
    pub fn last_error(&self) -> Option<(String, Option<String>)> {
        let (_, body) = self.last()?.outcome.ok()?;
        error_of(&body)
    }
}

/// The rights a challenge names.
pub fn rights_of_challenge(challenge: &str, server: &Url) -> Vec<String> {
    let params = WWWAuthenticateParams::parse(challenge, server);
    rights_in(&params.scope.unwrap_or_default())
}

/// The rights a 403 wants, when it says that the sign-in lacks them.
pub fn missing_rights(challenge: &str, server: &Url) -> Vec<String> {
    let params = WWWAuthenticateParams::parse(challenge, server);
    if params.is_insufficient_scope() {
        rights_in(&params.scope.unwrap_or_default())
    } else {
        Vec::new()
    }
}

fn find_fault(http: &Http, e: &AuthError) -> SignInFault {
    if let Some(fault) = http.fault_of_last() {
        return fault;
    }
    let host = http.last_host();
    match e {
        AuthError::ProtectedResourceMetadataInvalid { reason, .. } => match **reason {
            BadDetails::NotAMetadataDocument => SignInFault::Failed { host, text: None },
            _ => SignInFault::Unsafe(Danger::Resource),
        },
        // The older way takes only the service's own address (S2a).
        AuthError::AuthorizationServerMismatch { .. }
        | AuthError::AuthorizationServerMissingIssuer { .. }
            if http.details().is_none() =>
        {
            SignInFault::NoSignIn
        }
        AuthError::AuthorizationServerMismatch { .. }
        | AuthError::AuthorizationServerMissingIssuer { .. } => SignInFault::Unsafe(Danger::Issuer),
        AuthError::AuthorizationServersUnavailable { .. } => {
            // The library passes over addresses it doesn't take, so svapna looks why.
            let servers = http.details().map_or_else(Vec::new, |d| d.servers);
            let refused = servers.iter().find_map(|s| http.check(s).err());
            if refused.is_none() && http.found_nothing_more() {
                return SignInFault::NoSignIn;
            }
            refused.map_or(
                SignInFault::Failed { host, text: None },
                SignInFault::Unsafe,
            )
        }
        _ => SignInFault::Failed { host, text: None },
    }
}

/// Finds where to sign in to the server at `address`, which answered with `challenge`; nothing is registered yet.
pub async fn find(
    address: &str,
    hides_path: bool,
    challenge: Option<&str>,
    http: &Arc<Http>,
) -> Result<Found, SignInFault> {
    // Without the "?" part, which may be a secret and would go to the sign-in server.
    let mut base = Url::parse(address).map_err(|_| SignInFault::NoSignIn)?;
    base.set_query(None);
    let details_at = challenge
        .and_then(|challenge| WWWAuthenticateParams::parse(challenge, &base).resource_metadata_url);
    if let Some(at) = &details_at {
        http.check(at.as_str()).map_err(SignInFault::Unsafe)?;
    }
    let client = Arc::new(ForLibrary(Arc::clone(http)));
    let manager = AuthorizationManager::new_with_oauth_http_client(base.clone(), client)
        .await
        .map_err(|e| find_fault(http, &e))?;
    let resolved = manager
        .resolve_metadata_from_challenge(challenge)
        .await
        .map_err(|e| find_fault(http, &e))?;
    let metadata = resolved.metadata;
    let details = http.details();
    let is_promised = details_at.is_some() && details.is_none();
    let (resource, rights) = match (resolved.source, details) {
        (Source::ProtectedResourceMetadata, Some(details)) => (details.resource, details.rights),
        // The service describes another one at its own address.
        (_, Some(details)) if !details.servers.is_empty() => {
            return Err(SignInFault::Unsafe(Danger::Resource));
        }
        // The older way: only a sign-in server at the very same address (S2a).
        (Source::AuthorizationServerMetadata, _) => {
            let issuer = metadata.issuer.as_deref().unwrap_or_default();
            if !same_issuer(issuer, &base.origin().ascii_serialization()) {
                return Err(SignInFault::NoSignIn);
            }
            (base.to_string(), Vec::new())
        }
        _ => {
            return Err(if is_promised {
                let host = base.host_str().unwrap_or_default().to_owned();
                SignInFault::Failed { host, text: None }
            } else {
                SignInFault::NoSignIn
            });
        }
    };
    let named = Url::parse(&resource).map_err(|_| SignInFault::Unsafe(Danger::Resource))?;
    if named.query().is_some() {
        return Err(SignInFault::Unsafe(Danger::Resource));
    }
    if hides_path && named.path() != "/" {
        return Err(SignInFault::NoSignIn);
    }
    checked(http, manager, metadata, (resource, hides_path), rights)
}

/// A slash after a bare host makes no difference; anything else does (S2, S9).
fn same_issuer(a: &str, b: &str) -> bool {
    let bare = |issuer: &str| -> String {
        let cut = issuer.strip_suffix('/').unwrap_or(issuer);
        let is_bare = cut
            .split_once("://")
            .is_some_and(|(_, host)| !host.contains(['/', '?', '#']));
        if is_bare { cut } else { issuer }.to_owned()
    };
    bare(a) == bare(b)
}

fn checked(
    http: &Arc<Http>,
    mut manager: AuthorizationManager,
    metadata: AuthorizationMetadata,
    (resource, hides_path): (String, bool),
    rights: Vec<String>,
) -> Result<Found, SignInFault> {
    let refused = |text: &str| http.check(text).map_err(SignInFault::Unsafe);
    let issuer = metadata
        .issuer
        .clone()
        .ok_or(SignInFault::Unsafe(Danger::Issuer))?;
    let issuer_url = refused(&issuer)?;
    let page = refused(&metadata.authorization_endpoint)?;
    refused(&metadata.token_endpoint)?;
    if let Some(revoke) = revoke_url(&metadata) {
        refused(&revoke)?;
    }
    let has_s256 = metadata
        .code_challenge_methods_supported
        .as_ref()
        .is_some_and(|methods| methods.iter().any(|m| m == "S256"));
    if !has_s256 {
        return Err(SignInFault::Unsafe(Danger::Pkce));
    }
    let registers = metadata
        .registration_endpoint
        .as_deref()
        .ok_or(SignInFault::NoRegistration { text: None })?;
    refused(registers)?;
    let offers_offline = metadata
        .scopes_supported
        .as_ref()
        .is_some_and(|rights| rights.iter().any(|r| r == OFFLINE));
    let names_issuer = metadata
        .additional_fields
        .get("authorization_response_iss_parameter_supported")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    // Otherwise another service could have its code sent to itself; the library would refuse it only after the user signed in.
    let is_apart = issuer_url.origin() != page.origin();
    if is_apart && !names_issuer {
        return Err(SignInFault::Unsafe(Danger::Pkce));
    }
    manager.set_metadata(metadata.clone());
    Ok(Found {
        manager,
        http: Arc::clone(http),
        issuer,
        host: page.host_str().unwrap_or_default().to_owned(),
        resource,
        hides_path,
        rights,
        offers_offline,
        names_issuer,
        metadata,
    })
}

fn revoke_url(metadata: &AuthorizationMetadata) -> Option<String> {
    let url = metadata.additional_fields.get("revocation_endpoint")?;
    url.as_str().map(str::to_owned)
}

/// The ways of sending a secret that the sign-in server lists.
fn way_for(metadata: &AuthorizationMetadata, named: Option<&str>) -> Way {
    let listed = metadata
        .additional_fields
        .get(METHODS)
        .and_then(Value::as_array);
    let lists =
        |way: &str| listed.is_some_and(|ways| ways.iter().any(|one| one.as_str() == Some(way)));
    match named {
        Some("none") => Way::Id,
        Some("client_secret_post") => Way::Body,
        None if lists("client_secret_post") && !lists("client_secret_basic") => Way::Body,
        _ => Way::Header,
    }
}

impl Found {
    pub fn token_url(&self) -> String {
        self.metadata.token_endpoint.clone()
    }

    pub fn revoke_url(&self) -> Option<String> {
        revoke_url(&self.metadata)
    }

    fn failed(&self, text: Option<String>) -> SignInFault {
        SignInFault::Failed {
            host: self.host.clone(),
            text,
        }
    }

    /// Registers svapna with the port's address (S3).
    async fn register(&mut self, port: &Port, rights: &[&str]) -> Result<Client, SignInFault> {
        let registered = self
            .manager
            .register_client("svapna", &port.callback(), rights)
            .await;
        let Ok(config) = registered else {
            return Err(self.not_registered());
        };
        let body = self.http.last().and_then(|last| last.outcome.ok());
        let fields: Value = body
            .and_then(|(_, body)| serde_json::from_slice(&body).ok())
            .unwrap_or_default();
        let named = fields
            .get("token_endpoint_auth_method")
            .and_then(Value::as_str);
        // Seconds since 1970; 0 stands for a secret without an end.
        let ends = fields.get("client_secret_expires_at");
        let ends = ends.and_then(Value::as_u64).filter(|ends| *ends > 0);
        let way = match config.client_secret {
            None => Way::Id,
            Some(_) => way_for(&self.metadata, named),
        };
        Ok(Client {
            id: config.client_id,
            secret: config.client_secret.map(Secret::new),
            secret_ends: ends.map(|ends| ends.saturating_mul(1_000)),
            way,
            port: port.number(),
        })
    }

    fn not_registered(&self) -> SignInFault {
        if let Some(fault) = self.http.fault_of_last() {
            return fault;
        }
        let outcome = self.http.last().map(|last| last.outcome);
        let Some(Ok((400..=499, body))) = outcome else {
            return self.failed(None);
        };
        let text = if let Some((error, text)) = error_of(&body) {
            words(&error, text)
        } else {
            String::from_utf8_lossy(&body).into_owned()
        };
        // A whole page isn't a reason.
        let is_reason = !text.trim().is_empty() && !text.trim_start().starts_with('<');
        SignInFault::NoRegistration {
            text: is_reason.then_some(text),
        }
    }

    /// Uses a registration, kept or new, and makes the link (S6).
    pub async fn link(
        &mut self,
        kept: Option<Client>,
        port: &Port,
        rights: &[String],
    ) -> Result<Ready, SignInFault> {
        let rights: Vec<&str> = rights.iter().map(String::as_str).collect();
        let client = if let Some(client) = kept {
            client
        } else {
            self.register(port, &rights).await?
        };
        self.configure(&client, port)
            .map_err(|_| self.failed(None))?;
        let states = InMemoryStateStore::new();
        self.manager.set_state_store(states.clone());
        let link = self.manager.get_authorization_url(&rights).await;
        let link = link.map_err(|_| self.failed(None))?;
        let url = self.http.check(&link).map_err(SignInFault::Unsafe)?;
        if link.chars().count() > MAX_LINK_CHARS {
            return Err(self.failed(None));
        }
        // The sign-in page's own address may have fields of these names; svapna's come last.
        let last = |field: &str| {
            let values = url.query_pairs().filter(|(name, _)| name == field);
            let value = values.last().map(|(_, value)| value.into_owned());
            value.ok_or_else(|| self.failed(None))
        };
        let (state, resource) = (last("state")?, last("resource")?);
        // What the library sends counts, also for the renewals (S2b, U4).
        let names_root = Url::parse(&resource).is_ok_and(|named| named.path() == "/");
        if self.hides_path && !names_root {
            return Err(SignInFault::NoSignIn);
        }
        self.resource = resource;
        let noted = states.load(&state).await.ok().flatten();
        let noted = noted.ok_or_else(|| self.failed(None))?;
        Ok(Ready {
            link,
            state,
            verifier: Secret::new(noted.pkce_verifier),
            client,
        })
    }

    /// Tells the library which client it is, and the one way that client was given.
    fn configure(&mut self, client: &Client, port: &Port) -> Result<(), AuthError> {
        let mut metadata = self.metadata.clone();
        let way = match client.way {
            Way::Id => "none",
            Way::Header => "client_secret_basic",
            Way::Body => "client_secret_post",
        };
        let ways = Value::from(vec![way]);
        metadata.additional_fields.insert(METHODS.to_owned(), ways);
        self.manager.set_metadata(metadata);
        let mut config = OAuthClientConfig::new(client.id.clone(), port.callback());
        if let Some(secret) = client.secret.as_ref().filter(|_| client.way != Way::Id) {
            config = config.with_client_secret(secret.expose());
        }
        self.manager.configure_client(config)
    }

    /// The issuer check of the standard's table, for a yes and a no alike (S9).
    pub fn check_issuer(&self, named: Option<&str>) -> Result<(), SignInFault> {
        let fits = match named {
            Some(named) => same_issuer(named, &self.issuer),
            None => !self.names_issuer,
        };
        fits.then_some(())
            .ok_or(SignInFault::Unsafe(Danger::Issuer))
    }

    /// Turns the code into tokens (S9).
    pub async fn exchange(
        &self,
        code: &str,
        state: &str,
        issuer: Option<&str>,
        now: u64,
    ) -> Result<keep::Answer, SignInFault> {
        // It passed svapna's check; the library compares to the letter.
        let issuer = issuer.map(|_| self.issuer.as_str());
        let exchanged = self
            .manager
            .exchange_code_for_token_with_issuer(code, state, issuer)
            .await;
        if let Some(fault) = self.http.fault_of_last() {
            return Err(fault);
        }
        if let Err(e) = exchanged {
            if matches!(
                e,
                AuthError::AuthorizationServerMismatch { .. }
                    | AuthError::AuthorizationServerMissingIssuer { .. }
            ) {
                return Err(SignInFault::Unsafe(Danger::Issuer));
            }
            let said = self.http.last_error();
            return Err(self.failed(said.map(|(error, text)| words(&error, text))));
        }
        let body = self.http.last().and_then(|last| last.outcome.ok());
        body.and_then(|(_, body)| keep::answer_of(&body, now))
            .ok_or_else(|| self.failed(None))
    }
}

/// A service's words about an error, its name first.
pub fn words(error: &str, text: Option<String>) -> String {
    match text.filter(|text| !text.trim().is_empty()) {
        Some(text) => format!("{error}: {text}"),
        None => error.to_owned(),
    }
}

/// A `POST` of form fields, as the token and the sign-out address take it.
pub fn form(url: &str, client: &Client, fields: &[(&str, &str)]) -> Option<Request<Vec<u8>>> {
    let mut body = url::form_urlencoded::Serializer::new(String::new());
    for (name, value) in fields {
        body.append_pair(name, value);
    }
    let secret = client.secret.as_ref().map_or("", Secret::expose);
    let mut request = Request::post(url)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::ACCEPT, "application/json");
    match client.way {
        Way::Id => {
            body.append_pair("client_id", &client.id);
        }
        Way::Body => {
            body.append_pair("client_id", &client.id);
            body.append_pair("client_secret", secret);
        }
        Way::Header => {
            let encoded = |text: &str| -> String {
                url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
            };
            let pair = format!("{}:{}", encoded(&client.id), encoded(secret));
            let mut value =
                HeaderValue::from_str(&format!("Basic {}", STANDARD.encode(pair))).ok()?;
            value.set_sensitive(true);
            request = request.header(header::AUTHORIZATION, value);
        }
    }
    request.body(body.finish().into_bytes()).ok()
}
