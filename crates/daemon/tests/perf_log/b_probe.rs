//! T-PERF-04: one `project probe timing` line per probe, with its result and the git processes tried (perf Z0.1, Z0.3).

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_store::{ProjectResolver, Store};

use crate::h::Lab;
use crate::l::{self, Mark};

const FIELDS: [&str; 3] = ["duration_ms", "git_calls", "result"];

/// Resolves `folder` and returns the probe's one line and the wall time.
fn probe(resolver: &ProjectResolver, folder: &std::path::Path) -> (Value, u64) {
    let mark = Mark::now();
    let start = Instant::now();
    let _ = resolver.resolve(&folder.display().to_string());
    let wall = l::wall_ms(start);
    let lines = mark.lines(l::PROBE);
    assert_eq!(lines.len(), 1, "one probe line: {lines:#?}");
    let line = lines.into_iter().next().unwrap_or_default();
    l::exact_keys(&line, &FIELDS);
    assert!(l::int(&line, "duration_ms") <= wall, "{line} vs {wall} ms");
    (line, wall)
}

/// T-PERF-04: repo, bare, notRepo, refused, refused by timeout and missing.
#[test]
fn perf04_probe_line() {
    let _g = l::serial();
    let lab = Lab::new("perf04");
    let _ = lab.r1();
    let bare = lab.base().join("bare.git");
    std::fs::create_dir_all(&bare).expect("bare folder");
    lab.hg(&bare, &["init", "-q", "--bare"]);
    let plain = lab.base().join("plain");
    std::fs::create_dir_all(&plain).expect("plain folder");
    let home = lab.base().join("probe-home");
    std::fs::create_dir_all(&home).expect("probe home");
    let store = Arc::new(Store::open(&home));
    let rows: [(&str, &std::path::Path, Value); 4] = [
        ("repo", &lab.repo, json!({})),
        ("bare", &bare, json!({})),
        ("notRepo", &plain, json!({})),
        (
            "refused",
            &lab.repo,
            json!({ "hooks": [{ "sub": "rev-parse", "real": false, "exit": 128 }] }),
        ),
    ];
    for (result, folder, extra) in rows {
        let spy = lab.spy(&extra);
        let resolver = ProjectResolver::new(Arc::clone(&store), Some(spy.exe.clone()));
        let (line, _) = probe(&resolver, folder);
        assert_eq!(line["result"], result, "{line}");
        let n = l::int(&line, "git_calls");
        assert_eq!(
            n,
            u64::try_from(spy.calls().len()).unwrap_or(0),
            "{result}: {line}"
        );
        assert!(n >= 1, "{line}");
    }
    let spy = lab.spy(&json!({ "hang": "rev-parse" }));
    let resolver = ProjectResolver::new(Arc::clone(&store), Some(spy.exe.clone()))
        .with_git_timeout(Duration::from_secs(3));
    let (line, _) = probe(&resolver, &lab.repo);
    assert_eq!(line["result"], "refused", "{line}");
    assert!(l::int(&line, "duration_ms") >= 3_000, "{line}");
    assert_eq!(
        l::int(&line, "git_calls"),
        u64::try_from(spy.calls().len()).unwrap_or(0),
        "{line}"
    );
    let resolver = ProjectResolver::new(Arc::clone(&store), None);
    let (line, _) = probe(&resolver, &lab.repo);
    assert_eq!(line["result"], "missing", "{line}");
    assert_eq!(l::int(&line, "git_calls"), 0, "{line}");
}
