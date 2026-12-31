//! What the client's sources must hold (the parts of T-C2-01, 02, 14, 41 and 42 that only the source can show).

use std::collections::BTreeSet;
use std::path::Path;

fn src() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The client's own files, each with its name.
fn client() -> Vec<(String, String)> {
    let files = std::fs::read_dir(src().join("claude")).expect("the client");
    let files: Vec<(String, String)> = files
        .flatten()
        .map(|file| {
            let name = file.file_name().to_string_lossy().into_owned();
            (name, read(&file.path()))
        })
        .collect();
    assert!(files.len() >= 6, "{}", files.len());
    files
}

#[test]
fn t01_the_key_goes_out_as_a_sensitive_header_to_one_address() {
    let transport = read(&src().join("transport.rs"));
    let at = |needle: &str| transport.find(needle).unwrap_or_else(|| panic!("{needle}"));
    assert!(at("key.set_sensitive(true);") < at(".header(endpoint.key_header, key)"));
    assert!(transport.contains(".header(reqwest::header::CONTENT_TYPE, \"application/json\")"));
    let all: String = client().into_iter().map(|(_, text)| text).collect();
    assert_eq!(all.matches("https://").count(), 1, "one address");
    assert_eq!(all.matches("ReqwestTransport::new(").count(), 1);
    assert!(all.contains("ReqwestTransport::new(ENDPOINT)"));
}

/// Every word that ends with a date, as versions and betas do.
fn dated(text: &str) -> BTreeSet<&str> {
    let is_date = |word: &str| {
        let end = word.len().checked_sub(10).map(|at| &word.as_bytes()[at..]);
        end.is_some_and(|end| {
            end.iter().enumerate().all(|(n, b)| {
                if n == 4 || n == 7 {
                    *b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
        })
    };
    let words = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
    words.filter(|word| is_date(word)).collect()
}

#[test]
fn t02_no_other_beta_is_in_the_client() {
    let all: String = client().into_iter().map(|(_, text)| text).collect();
    let known = ["2026-10-21", "thinking-display-updates-2026-08-18"];
    assert_eq!(dated(&all), BTreeSet::from(known));
    let planted = format!("{all}\n\"context-9m-2026-01-01\"");
    assert_eq!(dated(&planted).len(), 3, "the check sees one more");
}

#[test]
fn t14_t41_t42_what_the_client_never_does() {
    for (name, text) in client() {
        let text = text.to_lowercase();
        for word in [
            "std::env",
            "env::var",
            "std::fs",
            "std::process",
            "command::new",
            "anthropic_api_key",
            "anthropic_auth_token",
            "anthropic_base_url",
            "authorization",
            "bearer",
            "oauth",
            "fallback",
            "\"temperature\"",
            "\"top_p\"",
            "\"top_k\"",
            "\"disabled\"",
            "\"any\"",
        ] {
            assert!(!text.contains(word), "{name} holds {word}");
        }
    }
}
