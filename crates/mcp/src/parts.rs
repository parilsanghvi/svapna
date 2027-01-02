//! What of a kept value is secret: the whole, and the parts of it that are secret alone (MCP3 S3).

use svapna_protocol::Secret;

use crate::server::Place;

/// The shortest value that is looked for elsewhere, as for a command's own list (P2.3 E3).
pub(crate) const MIN_CHARS: usize = 8;

/// The name that a refusal gives: the variable's or the header's own, else the one of every key that svapna holds (M2 SE1).
pub(crate) fn name(place: Place<'_>) -> &str {
    match place {
        Place::Env(name) | Place::Header(name) => name,
        Place::Key | Place::Rest | Place::Argument | Place::SignIn => "svapna key",
    }
}

/// What a word of a name ends in, apart from a number or an S, when a plain word behind it is a secret too.
const SECRET_ENDINGS: [&str; 13] = [
    "AUTH",
    "AUTHORIZATION",
    "COOKIE",
    "CREDENTIAL",
    "KEY",
    "PASS",
    "PASSCODE",
    "PASSPHRASE",
    "PASSWD",
    "PASSWORD",
    "PWD",
    "SECRET",
    "TOKEN",
];

/// A piece of a value, and whether it counts as a plain word too.
type Piece = (bool, String);

/// What is known of a value before its pieces are looked at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Known {
    /// It is a key or a login, whatever the names in it.
    Secret,
    /// A name outside it says that it is a secret or that it isn't, for the pieces without a name of their own.
    Outer(bool),
}

impl Known {
    /// Whether a piece with this name counts as a plain word too.
    fn is_sure(self, name: Option<&str>) -> bool {
        match self {
            Self::Secret => true,
            Self::Outer(is_secret) => name.map_or(is_secret, says_secret),
        }
    }
}

/// The whole value and its parts that are long enough to look for; a name before `=`, the first word of a header, and a plain word under an ordinary name aren't secret. `name` is what the value goes by: of an argument, the one before it.
pub(crate) fn of(kept: &Secret, place: Place<'_>, name: &str) -> Vec<Secret> {
    let text = kept.expose().trim();
    let known = match place {
        Place::Key => Known::Secret,
        _ => Known::Outer(says_secret(name)),
    };
    let mut parts = vec![(known.is_sure(None), text.to_owned())];
    match place {
        Place::Env(_) => {
            if is_login(text) {
                parts.extend(of_header(text, known));
            }
        }
        // Its tokens are taken out of it one by one.
        Place::SignIn => {}
        Place::Key | Place::Header(_) => parts.extend(of_header(text, known)),
        Place::Rest => parts.extend(text.split(['/', '?', '&', '#']).map(|p| value_of(p, known))),
        Place::Argument => {
            let (before, password) = text.split_once(':').unwrap_or((text, ""));
            let outer = before.rsplit('=').nth(1).unwrap_or(name);
            if says_secret(outer) && !password.starts_with([' ', '/', '\\']) {
                parts.push((true, password.to_owned()));
            }
            if let Some((name, rest)) = text.split_once('=') {
                parts.extend(pieces(name, rest));
            }
            if let Some((name, header)) = header_in(text) {
                let known = Known::Outer(says_secret(name));
                parts.push((known.is_sure(None), header.to_owned()));
                parts.extend(of_header(header, known));
            }
        }
    }
    let counts = |(is_sure, part): &Piece| {
        part.chars().count() >= MIN_CHARS && (*is_sure || !is_plain(part))
    };
    let parts = parts.into_iter().filter(counts);
    parts.map(|(_, part)| Secret::new(part)).collect()
}

/// What follows each `=` of an argument, whole and up to the next one, by the name before it; the name of a variable that an option hands on isn't one.
fn pieces(name: &str, rest: &str) -> Vec<Piece> {
    let mut parts = Vec::new();
    let (mut name, mut rest) = (name, rest);
    while let Some((part, after)) = rest.split_once('=') {
        let is_sure = ends_secret(name);
        parts.push((is_sure, rest.to_owned()));
        if is_sure || after.trim_matches('=').is_empty() {
            parts.push((is_sure, part.to_owned()));
        }
        (name, rest) = (part, after);
    }
    parts.push((ends_secret(name), rest.to_owned()));
    parts
}

/// Whether it is one word of small letters, also with a slash around it.
fn is_plain(part: &str) -> bool {
    part.trim_matches('/').chars().all(char::is_lowercase)
}

fn says_secret(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    let mut words = name.split(|c: char| !c.is_ascii_alphanumeric());
    words.any(|word| {
        let word = word.trim_end_matches(|c: char| c.is_ascii_digit());
        let one = word.strip_suffix('S').unwrap_or(word);
        let mut endings = SECRET_ENDINGS.iter();
        endings.any(|ending| word.ends_with(ending) || one.ends_with(ending))
    })
}

/// The same of the last name in a text, as of `lang` in `Cookie: lang`.
fn ends_secret(text: &str) -> bool {
    let last = text.rsplit([' ', ';', ',', ':']).next();
    says_secret(last.unwrap_or_default())
}

/// Whether the first word says that a login follows.
fn is_login(text: &str) -> bool {
    let first = text.split(' ').next().unwrap_or_default();
    ["bearer", "basic", "token"].contains(&first.to_ascii_lowercase().as_str())
}

/// The name and the value of an argument like `Name: value` or `--header=Name:value`.
fn header_in(argument: &str) -> Option<(&str, &str)> {
    let (name, value) = argument.split_once(':')?;
    let name = name.rsplit('=').next()?;
    let is_name = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    (is_name && !value.starts_with(['/', '\\'])).then(|| (name, value.trim()))
}

/// What follows the first word of a header, and each word, without a first word that only says what kind it is.
fn of_header(text: &str, known: Known) -> Vec<Piece> {
    let known = if is_login(text) { Known::Secret } else { known };
    let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
    let mut parts = vec![(known.is_sure(None), rest.trim().to_owned())];
    let is_kind = !rest.is_empty() && first.chars().all(|c| c.is_alphabetic() || c == '-');
    let words = if is_kind { rest } else { text };
    parts.extend(
        words
            .split([' ', ';', ','])
            .map(|word| value_of(word, known)),
    );
    if first.eq_ignore_ascii_case("basic") {
        parts.extend(login(rest).into_iter().map(|part| (true, part)));
    }
    parts
}

/// The value of `name=value`, without quotes, else the whole.
fn value_of(text: &str, known: Known) -> Piece {
    let (name, value) = match text.split_once('=') {
        Some((name, value)) if !value.trim_matches('=').is_empty() => (Some(name), value),
        _ => (None, text),
    };
    (known.is_sure(name), value.trim_matches('"').to_owned())
}

/// What a `Basic` header holds: the password, and a user name that looks like a key.
fn login(encoded: &str) -> Vec<String> {
    let pair = decoded(encoded.trim()).and_then(|bytes| String::from_utf8(bytes).ok());
    let Some(pair) = pair else {
        return Vec::new();
    };
    let Some((user, password)) = pair.split_once(':') else {
        return vec![pair];
    };
    let mut parts = vec![password.to_owned()];
    if user.chars().any(char::is_alphabetic) && user.chars().any(|c| c.is_ascii_digit()) {
        parts.push(user.to_owned());
    }
    parts
}

/// Base64 of either alphabet, padded or not.
fn decoded(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (mut held, mut bits) = (0_u32, 0_u32);
    for byte in text.trim_end_matches('=').bytes() {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        held = (held << 6 | u32::from(six)) & 0xffff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(((held >> bits) & 0xff) as u8);
        }
    }
    Some(bytes)
}
