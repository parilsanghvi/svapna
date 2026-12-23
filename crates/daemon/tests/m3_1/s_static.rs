//! What the source says (T-M3-02, 99).

use std::path::Path;

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).expect("a source file")
}

fn krate(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(name)
}

/// T-M3-02: these tests never name a real key, home, key store or network transport, and start every daemon with the scripted one.
#[test]
fn t02_nothing_real() {
    let never = [
        ["GEMINI_API", "_KEY"].concat(),
        ["USER", "PROFILE"].concat(),
        ["Windows", "KeyStore"].concat(),
        ["SVAPNA", "_HOME"].concat(),
        ["Reqwest", "Transport"].concat(),
        ["http", "://"].concat(),
        ["https", "://"].concat(),
    ];
    let mut starts = 0;
    let folder = krate("daemon").join("tests/m3_1");
    for entry in std::fs::read_dir(folder).expect("the folder").flatten() {
        let text = read(&entry.path());
        for word in &never {
            assert!(!text.contains(word.as_str()), "{:?}: {word}", entry.path());
        }
        starts += text.matches(&["TestDaemon", "::start"].concat()).count();
    }
    assert_eq!(starts, 1);
}

/// T-M3-99 (MN2, MN8): the code that reads memory for a run, its tools' included, writes nothing and starts nothing, and only the run fills the section.
#[test]
fn t99_reads_only() {
    let src = krate("agent").join("src");
    let files = [
        "memory.rs",
        "memory/view.rs",
        "memory/used.rs",
        "memory/counts.rs",
        "run/memory_tools.rs",
        "tools/memory_open.rs",
        "tools/memory_applied.rs",
    ];
    let text = files.map(|file| read(&src.join(file))).concat();
    for never in [
        ".write(",
        ".gc(",
        "recheck",
        "start_fresh",
        "acknowledge",
        ".revert(",
        "Command",
        "fs::",
        "net::",
        "GuardedGit",
        "MemoryRepo",
    ] {
        assert!(!text.contains(never), "{never}");
    }
    let mut users = Vec::new();
    let mut left = vec![krate("agent").join("src"), krate("daemon").join("src")];
    while let Some(dir) = left.pop() {
        for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                left.push(path);
            } else if read(&path).contains("root_profile:") {
                users.push(path.file_name().expect("a name").to_owned());
            }
        }
    }
    let tools = svapna_agent::tools::memory_declarations();
    let tools = serde_json::to_value(tools).expect("json").to_string();
    let named = tools.matches("\"name\":\"memory_").count();
    assert_eq!(named, 2, "{tools}");
    users.sort();
    println!("{users:?}");
    assert!(
        users
            .iter()
            .all(|name| name == "context.rs" || name == "run.rs")
    );
}
