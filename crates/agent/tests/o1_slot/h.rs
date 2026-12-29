//! The configs and an independent rendering of X2 and X3.

use svapna_protocol::{ProjectCheck, ProjectConfig};

/// What C1 puts before the slot's text, with O0-P's heading.
pub const HEADING: &str = "\n\n## Project settings\n\n";
/// X3's marker.
pub const MARKER: &str = "[cut: more settings than fit]";

pub fn check(name: &str, command: &str) -> ProjectCheck {
    ProjectCheck {
        name: name.to_owned(),
        command: command.to_owned(),
        folder: ".".to_owned(),
        timeout_minutes: 10,
    }
}

pub fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// V12's estimate of the slot as rendered, heading included (Z9).
pub fn estimate(body: &str) -> u64 {
    u64::try_from((HEADING.len() + body.len()).div_ceil(3)).expect("u64")
}

/// The whole rendering's lines, each with whether it is a section's label (X2).
pub fn lines(c: &ProjectConfig) -> Vec<(String, bool)> {
    let checks = |list: &[ProjectCheck]| -> Vec<String> {
        list.iter()
            .map(|c| ["- ", &c.name, ": ", &c.command].concat())
            .collect()
    };
    let criteria = c.criteria.replace("\r\n", "\n");
    let criteria = match criteria.trim() {
        "" => vec![],
        text => text.split('\n').map(str::to_owned).collect(),
    };
    let globs = c
        .critical_paths
        .iter()
        .map(|g| ["- ", g].concat())
        .collect();
    let mut out = Vec::new();
    for (label, entries) in [
        ("Tests:", checks(&c.test)),
        ("Constraints:", checks(&c.constraint)),
        ("Completion criteria:", criteria),
        ("Critical paths:", globs),
    ] {
        if !entries.is_empty() {
            out.push((label.to_owned(), true));
            out.extend(entries.into_iter().map(|e| (e, false)));
        }
    }
    out
}

fn join(lines: &[(String, bool)]) -> String {
    let texts: Vec<&str> = lines.iter().map(|(t, _)| t.as_str()).collect();
    texts.join("\n")
}

pub fn whole(c: &ProjectConfig) -> String {
    join(&lines(c))
}

/// X3 by trying every cut, longest first; the lines kept and the text.
pub fn cut(c: &ProjectConfig, budget: u64) -> (usize, String) {
    let all = lines(c);
    let text = join(&all);
    if text.is_empty() || estimate(&text) <= budget {
        return (all.len(), text);
    }
    for kept in (0..all.len()).rev() {
        if kept > 0 && all[kept - 1].1 {
            continue;
        }
        let mut some = all[..kept].to_vec();
        some.push((MARKER.to_owned(), false));
        let text = join(&some);
        if estimate(&text) <= budget {
            return (kept, text);
        }
    }
    (0, String::new())
}

/// T-O1-75's config: 20 tests with 280-character commands, 1,000 characters of criteria and 10 critical paths.
pub fn large() -> ProjectConfig {
    ProjectConfig {
        test: (0..20)
            .map(|i| check(&format!("test {i}"), &"c".repeat(280)))
            .collect(),
        criteria: "x".repeat(1_000),
        critical_paths: (0..10).map(|i| format!("src/{i}/**")).collect(),
        ..ProjectConfig::default()
    }
}
