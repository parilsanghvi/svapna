//! The recorder's scrubber and refusal check: P1.3-A15 and F2, V22, V23
//! (T-P1.3-84 to 88). Every identifier is built at run time; none is a
//! literal in this file (F3).

use svapna_provider::fixture::{ALLOWED_HEADERS, allowed_headers, utf8_chunks};
use svapna_provider::scrub::{
    EMAIL_PLACEHOLDER, KEY_PLACEHOLDER, PROJECT_PLACEHOLDER, contains_key, scrub, scrub_chunks,
};

use super::support::canary_key;

fn project_digits() -> String {
    // Twelve digits, not the placeholder.
    format!("{}{}", "1234", "56789012")
}

const QUOTA_METRIC: &str = "generativelanguage.googleapis.com/generate_content_free_tier_requests";
const QUOTA_ID: &str = "GenerateRequestsPerDayPerProjectPerModel-FreeTier";

fn dirty_body(key: &str) -> String {
    let p = project_digits();
    format!(
        concat!(
            "{{\"error\":{{\"code\":429,\"message\":\"Quota exceeded for consumer projects/{p} (owner a.user+x@mail.example.com)\",",
            "\"details\":[{{\"@type\":\"type.googleapis.com/google.rpc.QuotaFailure\",\"violations\":[{{\"quotaMetric\":\"{m}\",\"quotaId\":\"{q}\"}}]}},",
            "{{\"@type\":\"type.googleapis.com/google.rpc.ErrorInfo\",\"metadata\":{{\"consumer\":\"projects/987654321\",\"project_number\":\"{p}\"}}}},",
            "{{\"@type\":\"x\",\"metadata\":{{\"consumer\":\"api_key:{k}\",\"projectNumber\":{p}}}}}]}}}}"
        ),
        p = p,
        m = QUOTA_METRIC,
        q = QUOTA_ID,
        k = key
    )
}

/// T-P1.3-84: every identifier replaced, quota names kept (A15, V23).
#[test]
fn t84_scrubber() {
    let key = canary_key();
    let dirty = dirty_body(&key);
    let clean = scrub(&dirty, &key);
    assert!(!clean.contains(&key));
    assert!(!clean.contains(&project_digits()));
    assert!(!clean.contains("987654321"));
    assert!(!clean.contains("mail.example.com"));
    assert!(clean.contains(EMAIL_PLACEHOLDER), "{clean}");
    assert!(
        clean.contains(&format!("consumer projects/{}", "000000000000")),
        "{clean}"
    );
    assert!(
        clean.contains(&format!("\"consumer\":\"{PROJECT_PLACEHOLDER}\"")),
        "{clean}"
    );
    assert!(clean.contains("\"project_number\":\"0\""), "{clean}");
    assert!(clean.contains("\"projectNumber\":0"), "{clean}");
    assert!(clean.contains(QUOTA_METRIC) && clean.contains(QUOTA_ID));
    let v: serde_json::Value = serde_json::from_str(&clean).expect("still JSON");
    assert_eq!(v["error"]["code"], 429);
    assert!(!contains_key(&clean, &key));
    // Nothing else changes.
    let plain = "{\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"hi\"}]}}]}";
    assert_eq!(scrub(plain, &key), plain);
    // Already clean text is a fixed point.
    assert_eq!(scrub(&clean, &key), clean);
}

/// T-P1.3-85: identifiers straddling chunk boundaries are scrubbed (F1, F2).
#[test]
fn t85_across_chunks() {
    let key = canary_key();
    let body = dirty_body(&key);
    let in_key = body.find(&key).expect("key") + 10;
    let in_project = body.find(&project_digits()).expect("project") + 5;
    let (first, rest) = body.split_at(in_project.min(in_key));
    let (middle, tail) = rest.split_at(in_project.max(in_key) - in_project.min(in_key));
    let chunks = vec![first.to_owned(), middle.to_owned(), tail.to_owned()];
    let scrubbed = scrub_chunks(&chunks, &key);
    assert_eq!(scrubbed.concat(), scrub(&body, &key));
    assert!(!scrubbed.concat().contains(&key));
    assert!(scrubbed.len() <= 3 && !scrubbed.is_empty());
}

/// T-P1.3-86: only allow-listed response headers are kept (V22).
#[test]
fn t86_headers() {
    let headers = vec![
        ("Content-Type".to_owned(), "text/event-stream".to_owned()),
        ("x-goog-api-key".to_owned(), canary_key()),
        ("Set-Cookie".to_owned(), "a=b".to_owned()),
        ("Authorization".to_owned(), "Bearer x".to_owned()),
        ("Retry-After".to_owned(), "7".to_owned()),
        (
            "x-server-project".to_owned(),
            format!("projects/{}", project_digits()),
        ),
    ];
    let kept = allowed_headers(&headers);
    assert_eq!(
        kept,
        vec![
            ("content-type".to_owned(), "text/event-stream".to_owned()),
            ("retry-after".to_owned(), "7".to_owned()),
        ]
    );
    assert!(
        !ALLOWED_HEADERS
            .iter()
            .any(|h| h.contains("auth") || h.contains("key") || h.contains("cookie"))
    );
}

/// T-P1.3-87: JSON-escaped and URL-encoded forms of the key (V23).
#[test]
fn t87_encoded_key_forms() {
    let key = canary_key();
    let json_u = super::support::json_escape_all(&key);
    let url_all = super::support::percent_all(&key);
    // Mixed: only some bytes encoded, including unreserved ones (`-` as
    // `%2D`, `_` as `%5f`), valid though not canonical (finding 2).
    let mixed = key.replace('-', "%2D").replace('_', "%5f");
    let mixed_alpha = format!("%{:02X}{}", key.as_bytes()[0], &key[1..]);
    for form in [
        json_u,
        url_all.clone(),
        url_all.to_lowercase(),
        mixed,
        mixed_alpha,
    ] {
        let text = format!("{{\"message\":\"k={form}\"}}");
        assert!(contains_key(&text, &key), "not seen: {form}");
        let clean = scrub(&text, &key);
        assert!(
            clean.contains(KEY_PLACEHOLDER),
            "not scrubbed: {form} -> {clean}"
        );
        assert!(!contains_key(&clean, &key), "{clean}");
    }
}

/// T-P1.3-88: the refusal check catches the literal key and no false
/// positive (A15, V23).
#[test]
fn t88_refusal_check() {
    let key = canary_key();
    assert!(contains_key(&format!("prefix {key} suffix"), &key));
    assert!(!contains_key("nothing here", &key));
    assert!(
        !contains_key("anything", ""),
        "an empty key matches everything"
    );
    // Finding 2: a partly percent-encoded key is refused too.
    let mixed = key.replace('-', "%2D");
    assert!(
        contains_key(&format!("u={mixed}"), &key),
        "mixed encoding not refused"
    );
}

/// The recorder's UTF-8 chunking keeps every byte and never splits a
/// character (V22).
#[test]
fn t84_utf8_chunks() {
    let text = "café → 😀";
    let bytes = text.as_bytes();
    let raw: Vec<Vec<u8>> = bytes.chunks(1).map(<[u8]>::to_vec).collect();
    let chunks = utf8_chunks(&raw).expect("utf8");
    assert_eq!(chunks.concat(), text);
    assert!(utf8_chunks(&[vec![0xff]]).is_err());
}
