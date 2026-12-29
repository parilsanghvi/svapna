//! The changes from the acknowledged config to the file, field by field (O1 H6).

use std::collections::BTreeSet;

use svapna_protocol::{ConfigChange, ConfigChangeKind, ProjectCheck, ProjectConfig};

use super::file::{ATTRIBUTES, lf, wire_name};

fn changed(field: &str, before: String, after: String) -> Option<ConfigChange> {
    (before != after).then(|| ConfigChange {
        field: field.to_owned(),
        check: None,
        attribute: None,
        change: ConfigChangeKind::Changed,
        before: Some(before),
        after: Some(after),
    })
}

/// One entry per glob added or removed, sorted by glob (Z25).
fn glob_changes(field: &str, before: &[String], after: &[String]) -> Vec<ConfigChange> {
    let before: BTreeSet<&String> = before.iter().collect();
    let after: BTreeSet<&String> = after.iter().collect();
    before
        .symmetric_difference(&after)
        .map(|glob| {
            let added = after.contains(*glob);
            ConfigChange {
                field: field.to_owned(),
                check: None,
                attribute: None,
                change: if added {
                    ConfigChangeKind::Added
                } else {
                    ConfigChangeKind::Removed
                },
                before: (!added).then(|| (*glob).clone()),
                after: added.then(|| (*glob).clone()),
            }
        })
        .collect()
}

fn shown(check: &ProjectCheck, attribute: &str) -> String {
    match attribute {
        "command" => check.command.clone(),
        "folder" => check.folder.clone(),
        _ => check.timeout_minutes.to_string(),
    }
}

/// The entries of one check that is in either list or both (Z3).
fn check_changes(
    list: &str,
    before: Option<&ProjectCheck>,
    after: Option<&ProjectCheck>,
) -> Vec<ConfigChange> {
    let change = match (before, after) {
        (None, _) => ConfigChangeKind::Added,
        (_, None) => ConfigChangeKind::Removed,
        _ => ConfigChangeKind::Changed,
    };
    let name = after.or(before).map(|c| c.name.clone());
    ATTRIBUTES
        .into_iter()
        .filter_map(|attribute| {
            let before = before.map(|c| shown(c, attribute));
            let after = after.map(|c| shown(c, attribute));
            (before != after).then(|| ConfigChange {
                field: list.to_owned(),
                check: name.clone(),
                attribute: Some(attribute.to_owned()),
                change,
                before,
                after,
            })
        })
        .collect()
}

fn find<'a>(checks: &'a [ProjectCheck], name: &str) -> Option<&'a ProjectCheck> {
    checks.iter().find(|c| c.name == name)
}

/// The names in `checks` that `other` holds too, in run order, joined by LF (Z14, Z15).
fn shared_order(checks: &[ProjectCheck], other: &[ProjectCheck]) -> String {
    let names: Vec<&str> = checks
        .iter()
        .map(|c| c.name.as_str())
        .filter(|name| find(other, name).is_some())
        .collect();
    names.join("\n")
}

fn list_changes(list: &str, before: &[ProjectCheck], after: &[ProjectCheck]) -> Vec<ConfigChange> {
    let mut out = Vec::new();
    for check in after {
        out.extend(check_changes(list, find(before, &check.name), Some(check)));
    }
    for check in before {
        if find(after, &check.name).is_none() {
            out.extend(check_changes(list, Some(check), None));
        }
    }
    let order = changed(
        list,
        shared_order(before, after),
        shared_order(after, before),
    );
    out.extend(order.map(|c| ConfigChange {
        attribute: Some("order".to_owned()),
        ..c
    }));
    out
}

/// The changes from `before` to `after`, in C3's field order.
pub(super) fn changes(before: &ProjectConfig, after: &ProjectConfig) -> Vec<ConfigChange> {
    let criteria = |c: &ProjectConfig| lf(&c.criteria).trim().to_owned();
    let lists = |c: &ProjectConfig| {
        [
            ("testFiles", c.test_files.clone()),
            ("checkConfig", c.check_config.clone()),
            ("criticalPaths", c.critical_paths.clone()),
            ("copyIgnored", c.copy_ignored.clone()),
        ]
    };
    let scalars = |c: &ProjectConfig| {
        [
            ("install", c.install.clone()),
            ("defaultMode", wire_name(&c.default_mode)),
            ("gateRetries", c.gate_retries.to_string()),
            ("escalation", wire_name(&c.escalation)),
            ("reviewMinimum", wire_name(&c.review_minimum)),
        ]
    };
    let mut out = list_changes("test", &before.test, &after.test);
    out.extend(list_changes(
        "constraint",
        &before.constraint,
        &after.constraint,
    ));
    out.extend(changed("criteria", criteria(before), criteria(after)));
    for ((field, before), (_, after)) in lists(before).iter().zip(&lists(after)) {
        out.extend(glob_changes(field, before, after));
    }
    for ((field, before), (_, after)) in scalars(before).into_iter().zip(scalars(after)) {
        out.extend(changed(field, before, after));
    }
    out
}
