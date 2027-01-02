//! What the source says (T-M4-02, 07, 21, 136, 167).

use std::path::{Path, PathBuf};

use svapna_memory::MemoryReader;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every Rust file below a folder of the repo, with its text.
fn sources(folder: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut left = vec![repo().join(folder)];
    while let Some(dir) = left.pop() {
        for entry in std::fs::read_dir(&dir).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                left.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(&path).expect("a source file");
                found.push((path.display().to_string().replace('\\', "/"), text));
            }
        }
    }
    assert!(!found.is_empty(), "{folder}");
    found
}

/// T-M4-02: these tests never name a real key, home, key store or network transport.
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
    for (path, text) in sources("crates/daemon/tests/m4") {
        for word in &never {
            assert!(!text.contains(word.as_str()), "{path}: {word}");
        }
        starts += text.matches(&["TestDaemon", "::start"].concat()).count();
    }
    assert_eq!(
        starts, 1,
        "every daemon here starts with the scripted transport"
    );
}

/// Stands where one of the repo's own methods would be, if the agent's handle had it.
#[derive(Debug, PartialEq, Eq)]
struct Missing;

/// Rust takes a type's own method before a trait's, so each of these answers only while the handle has none.
trait Lacks {
    fn write(&self) -> Missing;
    fn acknowledge(&self) -> Missing;
    fn revert(&self) -> Missing;
    fn check_outside(&self) -> Missing;
    fn start_fresh(&self) -> Missing;
    fn gc(&self) -> Missing;
    fn recheck(&self) -> Missing;
}

impl Lacks for MemoryReader {
    fn write(&self) -> Missing {
        Missing
    }
    fn acknowledge(&self) -> Missing {
        Missing
    }
    fn revert(&self) -> Missing {
        Missing
    }
    fn check_outside(&self) -> Missing {
        Missing
    }
    fn start_fresh(&self) -> Missing {
        Missing
    }
    fn gc(&self) -> Missing {
        Missing
    }
    fn recheck(&self) -> Missing {
        Missing
    }
}

/// T-M4-07: the handle an agent may get reads and nothing more; this stops compiling when it gains a method that writes.
#[tokio::test(flavor = "multi_thread")]
async fn t07_the_reader_changes_nothing() {
    let w = crate::w::W::mv("reader").await;
    let repo = w.repo();
    let reader = repo.reader();
    let status = reader.check_live(crate::h::far()).expect("a control");
    let commit = status.last.expect("a commit");
    let id = crate::nodes::id(crate::fixtures::U1);
    let node = reader.read_node(commit, svapna_memory::Scope::User, id, crate::h::far());
    assert_eq!(node.expect("a control").title, "Small commits");
    for answer in [
        reader.write(),
        reader.acknowledge(),
        reader.revert(),
        reader.check_outside(),
        reader.start_fresh(),
        reader.gc(),
        reader.recheck(),
    ] {
        assert_eq!(answer, Missing);
    }
    drop((reader, repo));
    w.stop().await;
}

/// T-M4-07, 21: the agent's crate knows neither the repo nor any memory method.
#[test]
fn t07_t21_the_agent_knows_no_method() {
    for (path, text) in sources("crates/agent/src") {
        for word in [
            "MemoryRepo",
            "MemoryHub",
            "\"memory.",
            "MEMORY_GET",
            "method::MEMORY",
        ] {
            assert!(!text.contains(word), "{path}: {word}");
        }
    }
}

/// T-M4-21: the methods are named in one place of the daemon, and each of them once.
#[test]
fn t21_one_way_in() {
    let mut named = Vec::new();
    for (path, text) in sources("crates/daemon/src") {
        assert!(!text.contains("\"memory."), "{path}");
        let methods = text.matches("method::MEMORY_").count();
        if methods > 0 {
            named.push((
                path.rsplit("src/").next().expect("a path").to_owned(),
                methods,
            ));
        }
    }
    named.sort();
    let others = named.iter().filter(|(path, _)| path != "memory/serve.rs");
    let serve = named.iter().find(|(path, _)| path == "memory/serve.rs");
    // `memory.cancelCheck` runs on the connection's own loop, so it is named outside the table, twice.
    assert_eq!(serve.map(|(_, count)| *count), Some(27 + 2), "{named:?}");
    let lib = std::fs::read_to_string(repo().join("crates/protocol/src/lib.rs")).expect("lib.rs");
    let all = lib
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub const MEMORY_"));
    let all: Vec<_> = all
        .filter_map(|line| {
            line.split(": &str")
                .next()
                .filter(|_| line.contains("\"memory."))
        })
        .collect();
    assert_eq!(all.len(), 29, "{all:?}");
    let text = sources("crates/daemon/src/memory");
    let (_, text) = text
        .iter()
        .find(|(path, _)| path.ends_with("memory/serve.rs"))
        .expect("it");
    for name in all.iter().filter(|name| **name != "STATUS") {
        assert!(text.contains(&format!("method::MEMORY_{name}")), "{name}");
    }
    for (path, _) in others {
        let text = sources("crates/daemon/src");
        let (_, text) = text
            .iter()
            .find(|(at, _)| at.ends_with(path.as_str()))
            .expect("it");
        for line in text.lines().filter(|line| line.contains("method::MEMORY_")) {
            assert!(line.contains("MEMORY_STATUS"), "{path}: {line}");
        }
    }
}

/// The text from a function's head to its end.
#[track_caller]
fn body_of<'a>(files: &'a [(String, String)], path: &str, head: &str) -> &'a str {
    let (_, text) = files.iter().find(|(at, _)| at.ends_with(path)).expect(path);
    let (_, from) = text.split_once(head).expect(head);
    from.split_once("\n}\n").expect("its end").0
}

/// T-M4-136: a command's list and memory's come from one function, and every list of the daemon from one place, with the tool servers' secrets in it.
#[test]
fn t136_one_function() {
    let agent = sources("crates/agent/src");
    let define = |text: &str| text.matches("fn child_env(").count();
    assert_eq!(agent.iter().map(|(_, text)| define(text)).sum::<usize>(), 1);
    let list = body_of(&agent, "shell/env.rs", "pub fn redaction_values(");
    assert!(list.contains("child_env("), "{list}");

    let daemon = sources("crates/daemon/src");
    let titles = body_of(&daemon, "memory/outside.rs", "pub fn secret_values(");
    assert!(titles.contains("memory_secrets("), "{titles}");
    let all = body_of(&daemon, "src/workspaces.rs", "pub fn memory_secrets(");
    assert!(all.contains("with_servers("), "{all}");
    let both = body_of(&daemon, "src/workspaces.rs", "pub fn with_servers(");
    assert!(both.contains("redaction_values("), "{both}");
    assert!(both.contains(".secrets()?"), "{both}");
    let waiting = daemon
        .iter()
        .find(|(path, _)| path.ends_with("src/pending.rs"));
    assert!(waiting.expect("it").1.contains("with_servers("));
    for (path, text) in &daemon {
        if !path.ends_with("src/workspaces.rs") {
            assert!(
                !text.contains("redaction_values("),
                "{path}: a list of its own"
            );
        }
    }
}

/// T-M4-167: no crate and no setting of its own.
#[test]
fn t167_where_it_lives() {
    let config =
        std::fs::read_to_string(repo().join("crates/store/src/config.rs")).expect("config");
    assert!(!config.contains("\"memory\""), "a memory setting");
    let mut crates: Vec<String> = std::fs::read_dir(repo().join("crates"))
        .expect("crates")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    crates.retain(|name| name.contains("mem"));
    assert_eq!(crates, ["memory"]);
    let counts = repo().join("crates/daemon/src/memory/tasks.rs");
    let counts = std::fs::read_to_string(counts).expect("tasks.rs");
    for word in [
        "static ",
        "Mutex",
        "OnceLock",
        "LazyLock",
        "thread_local",
        "RefCell",
    ] {
        assert!(!counts.contains(word), "kept between calls: {word}");
    }
}

/// T-M4-40: the app's limits are memory's own.
#[test]
fn t40_limits() {
    use svapna_memory::limits;
    use svapna_protocol as wire;
    let rows = [
        ("TITLE_CHARS", wire::MEMORY_MAX_TITLE_CHARS, limits::TITLE),
        (
            "SUMMARY_CHARS",
            wire::MEMORY_MAX_SUMMARY_CHARS,
            limits::SUMMARY,
        ),
        (
            "OPEN_WHEN_CHARS",
            wire::MEMORY_MAX_OPEN_WHEN_CHARS,
            limits::OPEN_WHEN,
        ),
        (
            "BODY_BYTES",
            wire::MEMORY_MAX_BODY_BYTES,
            limits::BODY_BYTES,
        ),
        (
            "SNIPPET_CHARS",
            wire::MEMORY_MAX_SNIPPET_CHARS,
            limits::SNIPPET,
        ),
        (
            "REF_PATH_CHARS",
            wire::MEMORY_MAX_REF_PATH_CHARS,
            limits::REF_PATH,
        ),
        (
            "REF_SYMBOL_CHARS",
            wire::MEMORY_MAX_REF_SYMBOL_CHARS,
            limits::REF_SYMBOL,
        ),
        (
            "REF_BRANCH_CHARS",
            wire::MEMORY_MAX_REF_BRANCH_CHARS,
            limits::REF_BRANCH,
        ),
        ("MODEL_CHARS", wire::MEMORY_MAX_MODEL_CHARS, limits::MODEL),
        (
            "OPEN_LINKS",
            wire::MEMORY_MAX_OPEN_LINKS,
            limits::OPEN_LINKS,
        ),
        (
            "CONFLICT_LINKS",
            wire::MEMORY_MAX_CONFLICT_LINKS,
            limits::CONFLICT_LINKS,
        ),
        ("EVIDENCE", wire::MEMORY_MAX_EVIDENCE, limits::EVIDENCE),
        ("CODE_REFS", wire::MEMORY_MAX_CODE_REFS, limits::CODE_REFS),
    ];
    let app = repo().join("app/src/generated/MemoryConstants.ts");
    let app = std::fs::read_to_string(app).expect("the app's constants");
    assert_eq!(app.matches("export const ").count(), rows.len());
    for (name, sent, own) in rows {
        assert_eq!(sent, own, "{name}");
        let line = format!("export const MEMORY_MAX_{name} = {own};\n");
        assert!(app.contains(&line), "{line}");
    }
}
