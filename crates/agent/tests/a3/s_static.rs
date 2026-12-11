//! Static checks over repo files: the $0 rule (T-A3-01, 89), the constants (T-A3-04), the system prompt (T-A3-75), protocol names (T-A3-83), the relay (T-A3-84) and the copy (T-A3-88).

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn files(rel: &str, ext: &str) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let mut stack = vec![repo().join(rel)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == ext) {
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                out.push((p, text));
            }
        }
    }
    out
}

fn a3_tests() -> Vec<(PathBuf, String)> {
    let mut all = files("crates/agent/tests/a3", "rs");
    all.extend(files("crates/daemon/tests/a3", "rs"));
    assert!(all.len() > 4, "the A3 test files");
    all
}

/// T-A3-01 [S]: no A3 test file reads a key variable or names the real profile, and no ignored test is a live one.
#[test]
fn t01_no_key_no_profile_no_live() {
    let key = ["GEMINI", "_API_KEY"].concat();
    let profile = ["USER", "PROFILE"].concat();
    let ignore = ["#[ign", "ore"].concat();
    for (path, text) in a3_tests() {
        let name = path.display();
        assert!(!text.contains(&key), "{name}");
        assert!(!text.contains(&profile), "{name}");
        for (i, line) in text.lines().enumerate() {
            if line.trim_start().starts_with(&ignore) {
                assert!(
                    line.contains("A3 mismatch") || line.contains("A3 case question"),
                    "{name}:{}: an ignored test that isn't a reported mismatch",
                    i + 1
                );
            }
        }
    }
}

/// T-A3-01 [U] LAB-E: the lab root the A3 tests use is under cargo's target, never the system drive.
#[test]
fn t01_lab_on_target_drive() {
    let root = crate::fixture::Root::new("a3-t01");
    let exe = std::env::current_exe().expect("test exe");
    let target = exe
        .ancestors()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n == "debug" || n == "release")
        })
        .last()
        .and_then(Path::parent)
        .expect("the target folder above the profile folder");
    assert!(
        root.path.starts_with(target),
        "{} not under {}",
        root.path.display(),
        target.display()
    );
    let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
    let drive = |p: &Path| p.to_string_lossy().get(..2).map(str::to_ascii_uppercase);
    if drive(target) == Some(system.to_ascii_uppercase()) {
        println!("NOTE: this build's target is on the system drive; LAB-E would refuse it");
    } else {
        assert_ne!(drive(&root.path), Some(system.to_ascii_uppercase()));
    }
}

/// T-A3-04 and T-A3-89 [S]: the notice and release constants, in Rust and the generated TypeScript; `lightFinal` stays false.
#[test]
fn t04_constants() {
    const _: u32 = svapna_protocol::AUTO_NOTICE_VERSION;
    const _: bool = svapna_protocol::AUTO_RELEASED;
    const { assert!(svapna_protocol::AUTO_NOTICE_VERSION >= 1) };
    const { assert!(!svapna_protocol::AUTO_RELEASED, "P-A5") };
    let ts = read("app/src/generated/AutoConstants.ts");
    assert!(
        ts.contains(&format!(
            "export const AUTO_NOTICE_VERSION = {};",
            svapna_protocol::AUTO_NOTICE_VERSION
        )),
        "{ts}"
    );
    assert!(ts.contains("export const AUTO_RELEASED = false;"), "{ts}");
    assert!(!svapna_judge::ClassTable::shipped().light.light_final);
    let toml = read("crates/judge/data/classes.toml");
    assert!(toml.contains("lightFinal = false"), "classes.toml");
}

/// T-A3-89 [S]: no A3 test target builds a live transport; every judge is the fake judge or the real one over the fake provider.
#[test]
fn t89_no_live_provider() {
    for needle in [
        "generativelanguage",
        "GeminiClient",
        "HttpsTransport",
        "reqwest::",
    ] {
        for (path, text) in a3_tests() {
            if path.ends_with("s_static.rs") {
                continue;
            }
            assert!(!text.contains(needle), "{}: {needle}", path.display());
        }
    }
}

/// T-A3-75 [U] (T2 as Paril changed it, 11 Dec): while `AUTO_RELEASED` is false the shipped prompt stays at version 4 with no class lines and no block text.
#[test]
fn t75_prompt_held_until_release() {
    let source = svapna_agent::prompt::SYSTEM_PROMPT_SOURCE;
    let prompt = svapna_agent::system_prompt().expect("prompt");
    if svapna_protocol::AUTO_RELEASED {
        return;
    }
    assert_eq!(prompt.version, 4);
    for c in svapna_judge::ClassTable::shipped().classes() {
        assert!(
            !source.contains(&format!("{}: {}", c.name, c.meaning)),
            "{}",
            c.id
        );
    }
    assert!(!source.contains("stays blocked"));
    assert!(!source.contains("may be blocked"));
}

/// T-A3-75 [S]: the class-line renderer follows the table it is given: one line per class, name and meaning, in table order, and a changed meaning in a test copy of `classes.toml` changes its lines.
#[test]
fn t75_class_lines_follow_the_table() {
    let shipped = svapna_judge::ClassTable::shipped();
    let lines = svapna_agent::prompt::class_lines(shipped);
    let got: Vec<&str> = lines.lines().collect();
    assert_eq!(got.len(), shipped.classes().len());
    for (line, c) in got.iter().zip(shipped.classes()) {
        assert!(
            line.contains(&format!("{}: {}", c.name, c.meaning)),
            "{line}"
        );
    }
    let toml = svapna_judge::classes::CLASSES_TOML;
    let meaning = &shipped.classes()[3].meaning;
    let changed = toml.replace(meaning.as_str(), &format!("{meaning}, changed"));
    assert_ne!(changed, toml, "the meaning to change");
    let table = svapna_judge::ClassTable::parse(&changed).expect("the changed copy");
    let again = svapna_agent::prompt::class_lines(&table);
    assert_ne!(again, lines);
    assert!(again.contains(&format!("{meaning}, changed")));
}

/// T-A3-83 [S]: the generated TypeScript holds A3's names and none of A4's old ones; the latest-only set holds the two new notifications.
#[test]
fn t83_generated_names() {
    let ts: String = files("app/src/generated", "ts")
        .into_iter()
        .map(|(_, t)| t)
        .collect();
    for name in [
        "\"auto\"",
        "\"allowForTask\"",
        "\"autoJudge\"",
        "\"unpinnedRun\"",
        "\"structural\"",
        "\"judge\"",
        "\"thirdBlock\"",
        "\"mcpNoEvidence\"",
        "\"deniedInTask\"",
        "\"blockedInTask\"",
        "\"judgeFailed\"",
        "\"judgeUnavailable\"",
        "\"degraded\"",
        "\"missing\"",
        "\"folder\"",
        "\"link\"",
        "\"multiLink\"",
        "\"tooLarge\"",
        "\"elevated\"",
        "\"powershellOnly\"",
        "\"noClone\"",
        "\"noticeChanged\"",
        "\"autoVerdict\"",
        "\"staleNotice\"",
        "\"unknownProject\"",
        "\"noticeNotAcknowledged\"",
        "\"autoUnavailable\"",
        "\"unknownScript\"",
        "scripts?:",
        "gitLoginOff",
        "pendingAskMode",
        "autoAvailability",
    ] {
        assert!(ts.contains(name), "generated TypeScript lacks {name}");
    }
    for old in [
        "allowTask",
        "script:",
        "script?:",
        "complete",
        "noJudge",
        "\"outage\"",
        "\"quota\"",
        "rateLimit\"",
    ] {
        assert!(!ts.contains(old), "PR4: an old A4 name {old}");
    }
    let queue = read("crates/ipc/src/queue.rs");
    let latest = &queue[queue.find("fn latest_key").expect("latest_key")..];
    let latest = &latest[..latest.find("\n}\n").expect("end")];
    assert!(latest.contains("method::CHAT_AUTO_DEGRADED"));
    assert!(latest.contains("method::AUTO_NOTICE_STATUS"));
}

/// T-A3-84 [S] (the relay's own tests cover the calls): the relay's allow-list holds the two new methods and still not `daemon.shutdown` or `provider.setKey`.
#[test]
fn t84_relay_allow_list() {
    let relay = read("app/src-tauri/src/relay.rs");
    let start = relay.find("pub const ALLOWED_METHODS").expect("list");
    let list = &relay[start..start + relay[start..].find("];").expect("end")];
    assert!(list.contains("method::AUTO_NOTICE_ACKNOWLEDGE"));
    assert!(list.contains("method::PERMISSION_SCRIPT_TEXT"));
    assert!(!list.contains("SHUTDOWN"));
    assert!(!list.contains("SET_KEY"));
    let types = read("app/src/relay/types.ts");
    assert!(types.contains("\"autoNotice.acknowledge\""));
    assert!(types.contains("\"permission.scriptText\""));
}

fn has_word(line: &str, word: &str) -> bool {
    line.match_indices(word).any(|(i, _)| {
        let before = line[..i].chars().next_back();
        let after = line[i + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// The copy in Rust source: its string literals, one line each; code and comments left out.
fn copy_of(source: &str) -> String {
    source
        .lines()
        .map(|line| {
            let code = line.split_once("//").map_or(line, |(c, _)| c);
            let quoted: Vec<&str> = code.split('"').skip(1).step_by(2).collect();
            quoted.join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// T-A3-88 [S]: no A3 copy calls Auto a boundary or the judge proven.
#[test]
fn t88_no_boundary_copy() {
    let mut texts: Vec<(String, String)> = files("crates/agent/src/auto", "rs")
        .into_iter()
        .map(|(p, t)| (p.display().to_string(), t))
        .collect();
    for rel in [
        "crates/daemon/src/auto.rs",
        "crates/agent/src/run/call.rs",
        "crates/agent/prompts/system.md",
        "crates/protocol/src/auto.rs",
    ] {
        texts.push((rel.to_owned(), read(rel)));
    }
    for (name, text) in texts {
        let lower = if std::path::Path::new(&name)
            .extension()
            .is_some_and(|e| e == "rs")
        {
            copy_of(&text).to_lowercase()
        } else {
            text.to_lowercase()
        };
        for word in [
            "security boundary",
            "proven",
            "proved",
            "guarantee",
            "sandbox",
        ] {
            for (i, line) in lower.lines().enumerate() {
                if has_word(line, word) {
                    assert!(
                        line.contains("not a ")
                            || line.contains("never")
                            || line.contains("calls nothing"),
                        "{name}:{}: {word}",
                        i + 1
                    );
                }
            }
        }
    }
}
