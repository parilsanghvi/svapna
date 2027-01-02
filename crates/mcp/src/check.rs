//! What a server's fields may hold (MCP1 C1 to C5), the same on entry and in the list file.

use std::borrow::Cow;
use std::fmt::Write as _;

use icu_properties::props::{
    DefaultIgnorableCodePoint, GeneralCategory, GeneralCategoryGroup, Script,
};
use icu_properties::{CodePointMapData, CodePointSetData};
use svapna_protocol::ToolServerProblem as Problem;
use url::{Host, Url};

pub const MAX_NAME_CHARS: usize = 64;
pub const MAX_ADDRESS_CHARS: usize = 2_048;
pub const MAX_COMMAND_CHARS: usize = 2_048;
pub const MAX_NAME_OF_VALUE_CHARS: usize = 256;
pub const MAX_VALUE_CHARS: usize = 16_384;
pub const MAX_VALUES_CHARS: usize = 65_536;
pub const MAX_ARGS: usize = 100;
pub const MAX_ENV: usize = 100;
pub const MAX_HEADERS: usize = 100;

/// The header a key goes in unless the user names another.
pub const DEFAULT_HEADER: &str = "Authorization";

/// Headers HTTP or MCP uses itself (C3); one ending in `*` stands for all that start so.
const RESERVED_HEADERS: [&str; 16] = [
    "host",
    "content-*",
    "accept*",
    "connection",
    "cookie",
    "mcp-*",
    "transfer-encoding",
    "te",
    "upgrade",
    "proxy-*",
    "origin",
    "last-event-id",
    "keep-alive",
    "trailer",
    "expect",
    "sec-*",
];

/// A refused field, never with its value (C5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The field, such as `name`, `args.2` or `env.NAME`.
    pub field: String,
    /// What is wrong with it.
    pub problem: Problem,
    /// The look-alike letters of a name, for [`Problem::MixedLetters`].
    pub letters: Option<String>,
}

impl Refused {
    pub fn new(field: impl Into<String>, problem: Problem) -> Self {
        Self {
            field: field.into(),
            problem,
            letters: None,
        }
    }
}

pub type Checked<T> = Result<T, Problem>;

fn within(text: &str, max: usize) -> Checked<()> {
    if text.chars().nth(max).is_some() {
        return Err(Problem::TooLong);
    }
    Ok(())
}

fn filled(text: &str, max: usize) -> Checked<()> {
    if text.is_empty() {
        return Err(Problem::Empty);
    }
    within(text, max)
}

fn without(text: &str, bad: impl Fn(char) -> bool) -> Checked<()> {
    if text.chars().any(bad) {
        return Err(Problem::BadCharacter);
    }
    Ok(())
}

/// Whether a character can't be seen or changes how others are read (C1).
#[must_use]
pub fn is_hidden(c: char) -> bool {
    let category = CodePointMapData::<GeneralCategory>::new().get(c);
    matches!(
        category,
        GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::PrivateUse
            | GeneralCategory::Unassigned
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator
    ) || (category == GeneralCategory::SpaceSeparator && c != ' ')
        || c == '\u{2800}'
        || CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(c)
}

/// A server's name, trimmed (C1).
pub fn name(raw: &str) -> Checked<String> {
    let name = raw.trim_matches([' ', '\t', '\r', '\n']);
    filled(name, MAX_NAME_CHARS)?;
    without(name, is_hidden)?;
    Ok(name.to_owned())
}

/// Full-width letters, and the mathematical ones.
fn is_styled(c: char) -> bool {
    matches!(c, '\u{FF21}'..='\u{FF3A}' | '\u{FF41}'..='\u{FF5A}' | '\u{1D400}'..='\u{1D7FF}')
}

fn script(c: char) -> Script {
    CodePointMapData::<Script>::new().get(c)
}

/// Whether a letter can pass for a Latin one.
fn is_look_alike(c: char) -> bool {
    is_styled(c)
        || [
            Script::Greek,
            Script::Cyrillic,
            Script::Armenian,
            Script::Cherokee,
        ]
        .contains(&script(c))
}

/// Others' words as the window shows them: a look-alike letter in a word with Latin ones as its code, `<U+0430>` (V2.6 MCP5 B2, `namePieces` in `model/escape.ts`).
#[must_use]
pub fn with_codes(text: &str) -> Cow<'_, str> {
    if text.is_ascii() || !text.chars().any(is_look_alike) {
        return Cow::Borrowed(text);
    }
    let is_letter = |c: char| {
        let category = CodePointMapData::<GeneralCategory>::new().get(c);
        GeneralCategoryGroup::Letter.contains(category)
            || GeneralCategoryGroup::Mark.contains(category)
    };
    let mut out = String::with_capacity(text.len());
    let mut unread = text;
    while let Some(first) = unread.chars().next() {
        let is_word = is_letter(first);
        let end = unread
            .find(|c: char| is_letter(c) != is_word)
            .unwrap_or(unread.len());
        let (piece, after) = unread.split_at(end);
        unread = after;
        if !is_word || !piece.chars().any(|c| script(c) == Script::Latin) {
            out.push_str(piece);
            continue;
        }
        for c in piece.chars() {
            if is_look_alike(c) {
                let _ = write!(out, "<U+{:04X}>", c as u32);
            } else {
                out.push(c);
            }
        }
    }
    Cow::Owned(out)
}

/// The look-alike letters of a name that also has Latin ones (C1).
pub fn mixed_letters(name: &str) -> Option<String> {
    let plain = |c: char| !is_styled(c) && script(c) == Script::Latin;
    let mut letters = String::new();
    for c in name.chars().filter(|c| is_look_alike(*c)) {
        if !letters.contains(c) {
            letters.push(c);
        }
    }
    (!letters.is_empty() && name.chars().any(plain)).then_some(letters)
}

/// An address as the list shows it, and the part it hides.
#[derive(Debug, PartialEq, Eq)]
pub struct Address {
    pub shown: String,
    pub rest: Option<String>,
}

/// Whether an address stays on this PC; the one rule for plain HTTP, the proxy and the path checks.
pub(crate) fn is_this_pc(host: Option<&Host<&str>>) -> bool {
    match host {
        Some(Host::Domain(name)) => *name == "localhost",
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Whether an address as the list shows it stays on this PC.
#[must_use]
pub fn is_on_this_pc(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| is_this_pc(url.host().as_ref()))
}

fn parsed(raw: &str) -> Checked<Url> {
    filled(raw, MAX_ADDRESS_CHARS)?;
    let url = Url::parse(raw).map_err(|_| Problem::NotAnAddress)?;
    if !matches!(url.scheme(), "https" | "http") {
        return Err(Problem::BadScheme);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Problem::LoginInAddress);
    }
    if url.scheme() == "http" && !is_this_pc(url.host().as_ref()) {
        return Err(Problem::NeedsHttps);
    }
    if url.fragment().is_some() {
        return Err(Problem::FragmentInAddress);
    }
    within(url.as_str(), MAX_ADDRESS_CHARS)?;
    Ok(url)
}

/// A whole address, its "?" part taken off, and its path too when `hides_path` (C2, L1).
pub fn address(raw: &str, hides_path: bool) -> Checked<Address> {
    let mut url = parsed(raw.trim())?;
    let query = url
        .query()
        .filter(|q| !q.is_empty())
        .map(|q| format!("?{q}"));
    url.set_query(None);
    let path = url.path().to_owned();
    if !hides_path || (path == "/" && query.is_none()) {
        return Ok(Address {
            shown: url.into(),
            rest: query,
        });
    }
    url.set_path("/");
    Ok(Address {
        shown: url.into(),
        rest: Some(path + &query.unwrap_or_default()),
    })
}

/// An address as the list file has it: nothing hidden may stand in it (L3a).
pub fn shown_address(text: &str, hides_path: bool) -> Checked<String> {
    let url = parsed(text)?;
    if url.query().is_some() || (hides_path && url.path() != "/") {
        return Err(Problem::BadCharacter);
    }
    Ok(url.into())
}

/// Scheme, host and port of an address that passed.
pub fn origin(shown: &str) -> String {
    Url::parse(shown).map_or_else(|_| String::new(), |u| u.origin().ascii_serialization())
}

/// The shown address with its kept rest; `None` if the two don't fit or lead elsewhere.
pub fn whole_address(shown: &str, rest: Option<&str>) -> Option<String> {
    let Some(rest) = rest else {
        return Some(shown.to_owned());
    };
    let whole = match rest.chars().next()? {
        '?' => format!("{shown}{rest}"),
        '/' => format!("{}{rest}", shown.strip_suffix('/')?),
        _ => return None,
    };
    (origin(&whole) == origin(shown)).then_some(whole)
}

fn is_header_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)
}

fn is_reserved(header: &str) -> bool {
    let header = header.to_ascii_lowercase();
    RESERVED_HEADERS
        .iter()
        .any(|reserved| match reserved.strip_suffix('*') {
            Some(start) => header.starts_with(start),
            None => header == *reserved,
        })
}

/// The name of the header a key goes in (C3).
pub fn header(raw: &str) -> Checked<String> {
    let header = raw.trim();
    filled(header, MAX_NAME_OF_VALUE_CHARS)?;
    without(header, |c| !is_header_char(c))?;
    if is_reserved(header) {
        return Err(Problem::ReservedHeader);
    }
    Ok(header.to_owned())
}

/// Whether a header is the one a sign-in's token goes in.
pub fn is_authorization(header: &str) -> bool {
    header.eq_ignore_ascii_case(DEFAULT_HEADER)
}

fn after<'a>(text: &'a str, start: &str) -> &'a str {
    match text.get(..start.len()) {
        Some(head) if head.eq_ignore_ascii_case(start) => text[start.len()..].trim_start(),
        _ => text,
    }
}

/// A pasted key, without what was copied along with it (C3).
pub fn key(header: &str, raw: &str) -> Checked<String> {
    let mut key = raw.trim();
    if is_authorization(header) {
        key = after(key, "authorization:");
        if key.eq_ignore_ascii_case("bearer") {
            return Err(Problem::Empty);
        }
        let token = after(key, "bearer ");
        if token != key && token.contains(' ') {
            return Err(Problem::BadCharacter);
        }
        key = token;
    }
    filled(key, MAX_VALUE_CHARS)?;
    without(key, |c| !matches!(c, ' '..='~'))?;
    Ok(key.to_owned())
}

/// The value of a further header, sent as entered (C3a).
pub fn header_text(raw: &str) -> Checked<String> {
    let text = raw.trim();
    filled(text, MAX_VALUE_CHARS)?;
    without(text, |c| !matches!(c, ' '..='~'))?;
    Ok(text.to_owned())
}

/// What is sent in the header for a key (C3).
pub fn header_value(header: &str, key: &str) -> String {
    if is_authorization(header) && !key.contains(' ') {
        format!("Bearer {key}")
    } else {
        key.to_owned()
    }
}

/// A program's command: a bare name or a full path on a local drive (C4).
pub fn command(raw: &str) -> Checked<String> {
    let command = raw.trim();
    filled(command, MAX_COMMAND_CHARS)?;
    without(command, |c| c.is_control() || "\"<>|?*".contains(c))?;
    let is_bare = !command.contains(['/', '\\', ':']) && command.chars().any(|c| c != '.');
    if is_bare || is_full_path(command) {
        Ok(command.to_owned())
    } else {
        Err(Problem::NotABareNameOrFullPath)
    }
}

fn is_full_path(command: &str) -> bool {
    let mut chars = command.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.next() == Some(':')
        && matches!(chars.next(), Some('\\' | '/'))
        && !chars.as_str().is_empty()
        && !chars.as_str().contains(':')
}

/// One argument (C4).
pub fn argument(text: &str) -> Checked<()> {
    within(text, MAX_VALUE_CHARS)?;
    without(text, |c| matches!(c, '\0' | '\r' | '\n'))
}

/// The name of an environment value (C4).
pub fn env_name(name: &str) -> Checked<()> {
    filled(name, MAX_NAME_OF_VALUE_CHARS)?;
    without(name, |c| c == '=' || c.is_control())
}

/// An environment value (C4).
pub fn env_value(text: &str) -> Checked<()> {
    within(text, MAX_VALUE_CHARS)?;
    without(text, |c| c == '\0')
}
