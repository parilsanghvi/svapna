//! What of a kept value is secret: the whole, and the parts of it that are secret alone (MCP3 S3).

use svapna_protocol::Secret;

use crate::server::Place;

/// The shortest value that is looked for elsewhere, as for a command's own list (P2.3 E3).
const MIN_CHARS: usize = 8;

/// The name that a refusal gives: the variable's or the header's own, else the one of every key that svapna holds (M2 SE1).
pub(crate) fn name(place: Place<'_>) -> &str {
    match place {
        Place::Env(name) | Place::Header(name) => name,
        Place::Key | Place::Rest | Place::Argument => "svapna key",
    }
}

/// The whole value and its parts that are long enough to look for; a name before `=` and the first word of a header aren't secret.
pub(crate) fn of(kept: &Secret, place: Place<'_>) -> Vec<Secret> {
    let text = kept.expose().trim();
    let mut parts = vec![text.to_owned()];
    match place {
        Place::Env(_) => {
            let first = text.split(' ').next().unwrap_or_default();
            if ["bearer", "basic", "token"].contains(&first.to_ascii_lowercase().as_str()) {
                parts.extend(of_header(text));
            }
        }
        Place::Key | Place::Header(_) => parts.extend(of_header(text)),
        Place::Rest => parts.extend(text.split(['/', '?', '&', '#']).map(value_of)),
        Place::Argument => {
            if let Some((_, rest)) = text.split_once('=') {
                parts.push(rest.to_owned());
                parts.extend(rest.split('=').map(str::to_owned));
            }
            if let Some(header) = header_in(text) {
                parts.push(header.to_owned());
                parts.extend(of_header(header));
            }
        }
    }
    let is_long = |part: &String| part.chars().count() >= MIN_CHARS;
    parts.into_iter().filter(is_long).map(Secret::new).collect()
}

/// The value of an argument like `Name: value` or `--header=Name:value`.
fn header_in(argument: &str) -> Option<&str> {
    let (name, value) = argument.split_once(':')?;
    let name = name.rsplit('=').next()?;
    let is_name = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    (is_name && !value.starts_with(['/', '\\'])).then(|| value.trim())
}

/// What follows the first word of a header, and each word, without a first word that only says what kind it is.
fn of_header(text: &str) -> Vec<String> {
    let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
    let mut parts = vec![rest.trim().to_owned()];
    let is_kind = !rest.is_empty() && first.chars().all(|c| c.is_alphabetic() || c == '-');
    let words = if is_kind { rest } else { text };
    parts.extend(words.split([' ', ';', ',']).map(value_of));
    if first.eq_ignore_ascii_case("basic") {
        parts.extend(login(rest));
    }
    parts
}

/// The value of `name=value`, without quotes, else the whole.
fn value_of(text: &str) -> String {
    let value = match text.split_once('=') {
        Some((_, value)) if !value.trim_matches('=').is_empty() => value,
        _ => text,
    };
    value.trim_matches('"').to_owned()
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
