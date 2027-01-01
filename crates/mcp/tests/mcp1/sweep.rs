//! SWEEP: looks for a value in files, file names and texts, in every form it could have been written in.

use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// A shorter value turns up by chance.
const SHORTEST: usize = 12;

const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL_SAFE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Fails, without showing the value, when `value` is in a file or a file name below one of `folders`, or in one of the named `texts`.
#[track_caller]
pub fn sweep(value: &str, folders: &[&Path], texts: &[(&str, &str)]) {
    let forms = forms(value);
    let mut looked = texts.len();
    let mut found = Vec::new();
    for (name, text) in texts {
        note(&mut found, &forms, name, text.as_bytes());
    }
    for folder in folders {
        for (path, bytes) in files(folder) {
            looked += 1;
            let name = path.strip_prefix(folder).unwrap_or(&path);
            let name = name.to_string_lossy();
            note(&mut found, &forms, "a file's name", name.as_bytes());
            note(&mut found, &forms, &name, &bytes);
        }
    }
    assert!(looked > 0, "SWEEP looked at nothing");
    assert!(found.is_empty(), "the value is in: {found:#?}");
}

/// The form `value` has in `bytes`, if it is there.
pub fn form_in(value: &str, bytes: &[u8]) -> Option<&'static str> {
    let mut found = Vec::new();
    note(&mut found, &forms(value), "", bytes);
    found.first().map(|(_, form)| *form)
}

fn note(
    found: &mut Vec<(String, &'static str)>,
    forms: &[(&'static str, Vec<u8>)],
    place: &str,
    bytes: &[u8],
) {
    let form = forms
        .iter()
        .find(|(_, form)| bytes.windows(form.len()).any(|w| w == form.as_slice()));
    if let Some((form, _)) = form {
        found.push((place.to_owned(), *form));
    }
}

fn forms(value: &str) -> Vec<(&'static str, Vec<u8>)> {
    assert!(value.len() >= SHORTEST, "too short a value for a sweep");
    let wide = |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
    let every = |write: &dyn Fn(&mut String, u8)| -> String {
        let mut out = String::new();
        for byte in value.bytes() {
            write(&mut out, byte);
        }
        out
    };
    let hex = every(&|out, b| write!(out, "{b:02x}").expect("write"));
    let percent = every(&|out, b| write!(out, "%{b:02X}").expect("write"));
    let in_address = every(&|out, b| {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            write!(out, "%{b:02X}").expect("write");
        }
    });
    let mut in_json = String::new();
    let mut quoted = String::new();
    for unit in value.encode_utf16() {
        write!(in_json, "\\u{unit:04x}").expect("write");
    }
    for letter in value.chars() {
        if matches!(letter, '"' | '\\') {
            quoted.push('\\');
        }
        quoted.push(letter);
    }
    let mut all = vec![
        ("UTF-8", value.as_bytes().to_vec()),
        ("small letters", value.to_lowercase().into_bytes()),
        ("quoted", quoted.into_bytes()),
        ("UTF-16", wide(value)),
        ("hex", hex.to_uppercase().into_bytes()),
        ("hex", hex.into_bytes()),
        ("percent", percent.to_lowercase().into_bytes()),
        ("percent", percent.into_bytes()),
        ("percent", in_address.to_lowercase().into_bytes()),
        ("percent", in_address.into_bytes()),
        (
            "JSON escapes",
            in_json.to_uppercase().replace("\\U", "\\u").into_bytes(),
        ),
        ("JSON escapes", in_json.into_bytes()),
    ];
    for shift in 0..3 {
        for letters in [STANDARD, URL_SAFE] {
            all.push(("Base64", base64_inside(value.as_bytes(), shift, letters)));
            all.push((
                "Base64 of UTF-16",
                base64_inside(&wide(value), shift, letters),
            ));
        }
    }
    all
}

/// The letters of a longer text's Base64 that `bytes` alone decide, when they stand `shift` bytes after a multiple of three.
fn base64_inside(bytes: &[u8], shift: usize, letters: &[u8; 64]) -> Vec<u8> {
    let mut padded = vec![0; shift];
    padded.extend_from_slice(bytes);
    let first = (shift * 8).div_ceil(6);
    (first..padded.len() * 8 / 6)
        .map(|n| {
            let (at, bit) = (n * 6 / 8, n * 6 % 8);
            let next = padded.get(at + 1).copied().unwrap_or(0);
            let two = u16::from_be_bytes([padded[at], next]);
            letters[usize::from((two >> (10 - bit)) & 63)]
        })
        .collect()
}

/// Every file below `folder` with its bytes; one that can't be read fails the test, since a sweep that skips it proves nothing.
pub fn files(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(dir) = folders.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => panic!("{}: {e}", dir.display()),
        };
        for entry in entries {
            let entry = entry.expect("a folder entry");
            let path = entry.path();
            let kind = entry.file_type().expect("a file type");
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                folders.push(path);
                continue;
            }
            match std::fs::read(&path) {
                Ok(bytes) => out.push((path, bytes)),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => panic!("{}: {e}", path.display()),
            }
        }
    }
    out
}
