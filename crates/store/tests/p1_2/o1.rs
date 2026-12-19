//! O1's files in the store's layout (C1, I4, Y1): T-O1-01, 03 and 88, from o1-project-config-tests.md.

use std::path::Path;

use serde_json::json;
use svapna_store::{ProjectId, Store, layout};

use crate::support;

const IDS: [&str; 3] = [
    "0193a1b2-c3d4-7e5f-8a9b-0123456789ab",
    "0193a1b2-c3d4-7e5f-8a9b-0123456789ac",
    "0193a1b2-c3d4-7e5f-8a9b-0123456789ad",
];

/// T-O1-01, 88 (C1, I4, P1.2 D4): both paths sit beside the project's file, and only a valid id makes one.
#[test]
fn t01_paths() {
    let home = Path::new(r"D:\sh");
    let p = ProjectId::parse(IDS[0]).expect("id");
    let projects = home.join("projects");
    let config = layout::project_config_path(home, &p);
    let state = layout::project_config_state_path(home, &p);
    assert_eq!(config, projects.join(format!("{}.config.toml", IDS[0])));
    assert_eq!(
        state,
        projects.join(format!("{}.config.state.json", IDS[0]))
    );
    for other in [
        projects.join(format!("{}.json", IDS[0])),
        home.join("rules").join(format!("{}.toml", IDS[0])),
        layout::project_config_path(home, &ProjectId::parse(IDS[1]).expect("id")),
    ] {
        assert!(other != config && other != state);
    }
    for bad in [
        IDS[0].to_uppercase(),
        format!("{} ", IDS[0]),
        r"..\x".to_owned(),
        "a/b".to_owned(),
        "con".to_owned(),
        String::new(),
        format!("{}.config", IDS[0]),
        format!("{}0", IDS[0]),
    ] {
        assert!(ProjectId::parse(&bad).is_err(), "{bad:?}");
    }
}

/// T-O1-03 (C1, H2): `list_projects` skips the config and state files, good, damaged or orphaned, without a warning.
#[test]
fn t03_list_projects() {
    let dir = support::TempDir::new("o1-list");
    let projects = dir.path.join("projects");
    std::fs::create_dir_all(&projects).expect("lab");
    let put = |name: String, bytes: &[u8]| {
        std::fs::write(projects.join(name), bytes).expect("write");
    };
    for id in &IDS[..2] {
        let file = json!({
            "v": 1, "projectId": id, "rootCommits": [], "lastKnownPath": r"C:\x", "createdAt": "2026-12-18T09:00:00Z",
        });
        put(format!("{id}.json"), file.to_string().as_bytes());
    }
    let store = Store::open(&dir.path);
    let list = || support::capture(|| store.list_projects().expect("projects"));
    let before = list();
    let ids: Vec<&str> = before.0.iter().map(|p| p.project_id.as_str()).collect();
    assert_eq!(ids, &IDS[..2]);
    assert_eq!(before.1, Vec::<String>::new());
    put(format!("{}.config.toml", IDS[0]), b"v = 1\n");
    put(format!("{}.config.state.json", IDS[0]), b"{\"v\":1}");
    put(format!("{}.config.toml", IDS[1]), b"\xff\x00garbage");
    put(format!("{}.config.state.json", IDS[1]), b"{damaged");
    put(format!("{}.config.toml", IDS[2]), b"v = 1\n");
    put(format!("{}.config.state.json", IDS[2]), b"{}");
    assert_eq!(list(), before);
    put("notes.config.state.json".to_owned(), b"{}");
    let (projects_now, warnings) = list();
    assert_eq!(projects_now, before.0);
    assert_eq!(warnings.len(), 1, "not svapna's: {warnings:?}");
}
