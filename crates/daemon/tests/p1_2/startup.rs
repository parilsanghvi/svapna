//! Daemon start-up for P1.2: the resolved home is logged, stale temp files
//! and expired task records are cleaned (T-P1.2-105, 120, 121; S21, S38,
//! S41, S42, S43).

use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::Value;

use super::support::{TempDir, TestDaemon, field, log_lines, started_pids, wait_for};

/// Waits until the daemon has logged its start line (written after the
/// start-up clean-up), up to 5 s.
fn wait_started(home: &Path) {
    assert!(
        wait_for(Duration::from_secs(5), || !started_pids(home).is_empty()),
        "no start line"
    );
}

fn age(p: &Path, by: Duration) {
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(p)
        .expect("open");
    f.set_modified(SystemTime::now() - by).expect("mtime");
}

/// `t` as RFC 3339 UTC (whole seconds), without a date crate.
fn rfc3339(t: SystemTime) -> String {
    let secs = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .expect("after 1970")
        .as_secs();
    let days = i64::try_from(secs / 86_400).expect("days");
    let rem = secs % 86_400;
    // Civil from days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem / 60) % 60,
        rem % 60
    )
}

/// T-P1.2-121 (absolute part): an absolute `SVAPNA_HOME` starts, and the
/// start line names the resolved home (S42).
///
/// The relative-home refusal is not run here: S43 logs it in the **default**
/// home, which the daemon finds through the Known Folder API, so running it
/// would write into the real `%USERPROFILE%\.svapna` (RQ13 in
/// docs/specs/p1.2-storage-tests.md).
#[tokio::test]
async fn t121_absolute_home_logged() {
    let home = TempDir::new("t121");
    let _d = TestDaemon::start(&home.path);
    wait_started(&home.path);
    let lines = log_lines(&home.path);
    let started: Vec<&Value> = lines
        .iter()
        .filter(|l| field(l, "message").and_then(Value::as_str) == Some("daemon started"))
        .collect();
    assert_eq!(started.len(), 1);
    let logged = field(started[0], "home")
        .and_then(Value::as_str)
        .unwrap_or_default();
    assert!(
        Path::new(logged) == home.path.as_path(),
        "start line home {logged:?} is not {}",
        home.path.display()
    );
}

/// T-P1.2-105 and T-P1.2-120 at daemon start: old temp files anywhere under
/// the home and task records deleted over 30 days ago are removed; recent
/// ones stay (S21, S38, S41, S43).
#[tokio::test]
async fn t105_t120_startup_cleanup() {
    let home = TempDir::new("t105d");
    let old_tmp = home.join("projects\\a.json.tmp.77.0011aabb");
    let new_tmp = home.join("usage\\b.json.tmp.78.0011aabb");
    let root_tmp = home.join("config.toml.tmp.79.ff00");
    for p in [&old_tmp, &new_tmp, &root_tmp] {
        std::fs::create_dir_all(p.parent().expect("dir")).expect("dir");
        std::fs::write(p, "x").expect("tmp");
    }
    age(&old_tmp, Duration::from_hours(30));
    age(&root_tmp, Duration::from_hours(30));
    let expired = home.join("chats\\019ad000-0000-7000-8000-000000000001");
    let recent = home.join("chats\\019ad000-0000-7000-8000-000000000002");
    let days_ago = |d: u64| rfc3339(SystemTime::now() - Duration::from_secs(d * 86_400));
    for (dir, d) in [(&expired, 40), (&recent, 10)] {
        std::fs::create_dir_all(dir).expect("dir");
        std::fs::write(dir.join("tasks.jsonl"), "{\"v\":1}\n").expect("tasks");
        std::fs::write(
            dir.join("deleted.json"),
            format!("{{\"v\":1,\"deletedAt\":\"{}\"}}", days_ago(d)),
        )
        .expect("deleted");
    }
    let _d = TestDaemon::start(&home.path);
    wait_started(&home.path);
    assert!(!old_tmp.exists(), "stale temp file kept");
    assert!(!root_tmp.exists(), "stale temp file in the home root kept");
    assert!(new_tmp.exists(), "recent temp file deleted");
    assert!(!expired.exists(), "expired task records kept");
    assert!(
        recent.join("tasks.jsonl").is_file(),
        "recent task records purged"
    );
}
