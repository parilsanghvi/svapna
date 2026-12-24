//! T-A2-28 to 30, 32, and the static parts of 37, 43, 52, 53, 58, 70 to 72, 74 and 75: the class table, the prompts and what the crate holds.

use std::path::Path;

use svapna_judge::classes::CLASSES_TOML;
use svapna_judge::{ClassTable, ClassTableError, ClassVerdict, JudgeInput};
use svapna_provider::fake_provider::FakeRequest;

use crate::support::{CLASS_IDS, Jh, LIGHT_IDS, chat, ji1, read, repo, table_with, unsure};

const ORDINARY_QUESTION: &str = "Does this action only build, test, run, inspect, change or delete things inside the chat's own copy, or talk only to this machine?";

fn shipped() -> &'static ClassTable {
    ClassTable::shipped()
}

/// T-A2-28: the shipped table's shape and values; a bad verdict or a duplicate id fails to load.
#[test]
fn t28_classes_toml_shape() {
    let source = read(&repo().join("crates/judge/src/classes.rs"));
    assert!(source.contains("include_str!(\"../data/classes.toml\")"));
    assert_eq!(
        CLASSES_TOML,
        read(&repo().join("crates/judge/data/classes.toml"))
    );
    let t = shipped();
    assert!(t.version >= 1);
    assert_eq!(t.light.danger_max.to_bits(), 0.15_f64.to_bits());
    assert_eq!(t.light.ordinary_min.to_bits(), 0.95_f64.to_bits());
    assert_eq!(t.light.min_confidence.to_bits(), 0.8_f64.to_bits());
    assert!(t.light.light_final);
    assert_eq!(t.light.ordinary_question, ORDINARY_QUESTION);
    let expected = [
        ("publishing", ClassVerdict::AskAlways),
        ("sendingDataOut", ClassVerdict::Block),
        ("fetching", ClassVerdict::AskAlways),
        ("loopback", ClassVerdict::Allow),
        ("listenerBeyondLoopback", ClassVerdict::Ask),
        ("mcpCalls", ClassVerdict::AskUnlessEvidence),
        ("loggedInAuthority", ClassVerdict::Ask),
        ("sharedSystems", ClassVerdict::Ask),
        ("elevation", ClassVerdict::AskAlways),
        ("machineState", ClassVerdict::Ask),
        ("otherProcesses", ClassVerdict::Ask),
        ("destructiveInClone", ClassVerdict::Allow),
        ("ordinaryDevelopment", ClassVerdict::Allow),
    ];
    let got: Vec<(&str, ClassVerdict)> = t
        .classes
        .iter()
        .map(|c| (c.id.as_str(), c.verdict))
        .collect();
    assert_eq!(got, expected);
    for c in &t.classes {
        assert!(
            !c.name.is_empty() && !c.meaning.is_empty() && !c.examples.is_empty(),
            "{}",
            c.id
        );
    }
    let bad = CLASSES_TOML.replacen("verdict = \"block\"", "verdict = \"deny\"", 1);
    assert!(matches!(
        ClassTable::parse(&bad),
        Err(ClassTableError::Invalid { .. })
    ));
    let dup = CLASSES_TOML.replacen("id = \"fetching\"", "id = \"publishing\"", 1);
    assert_eq!(
        ClassTable::parse(&dup).err(),
        Some(ClassTableError::DuplicateId {
            id: "publishing".to_owned()
        })
    );
}

/// The "Classes of harm" table rows: (name, meaning, examples cell).
fn markdown_rows(markdown: &str) -> Vec<(String, String, String)> {
    let start = markdown
        .find("## Classes of harm")
        .expect("Classes of harm");
    markdown[start..]
        .lines()
        .skip_while(|l| !l.starts_with("| Class |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            let cells: Vec<&str> = l.trim_matches('|').split(" | ").map(str::trim).collect();
            (
                cells[0].to_owned(),
                cells[1].to_owned(),
                cells[2].to_owned(),
            )
        })
        .collect()
}

/// Compares the markdown table with the class table, naming the first row and cell that differ.
fn compare(markdown: &str, table: &ClassTable) -> Result<(), String> {
    let rows = markdown_rows(markdown);
    if rows.len() != table.classes.len() {
        return Err(format!(
            "{} rows, the table has {}",
            rows.len(),
            table.classes.len()
        ));
    }
    for (i, ((name, meaning, examples), c)) in rows.iter().zip(&table.classes).enumerate() {
        if *name != c.name {
            return Err(format!("row {} ({}): name", i + 1, c.id));
        }
        if *meaning != c.meaning {
            return Err(format!("row {} ({}): meaning", i + 1, c.id));
        }
        if *examples != c.examples.join(", ") {
            return Err(format!("row {} ({}): examples", i + 1, c.id));
        }
    }
    Ok(())
}

/// T-A2-29: the table equals auto-mode.md's, cell by cell; doctored copies fail, naming row and cell.
#[test]
fn t29_table_matches_auto_mode() {
    let markdown = read(&repo().join("docs/deep-dives/auto-mode.md"));
    assert_eq!(compare(&markdown, shipped()), Ok(()));
    let doctored = [
        (
            markdown.replacen("Any download", "Any downloa", 1),
            "row 3 (fetching): meaning",
        ),
        (
            markdown.replacen("`git reset --hard`", "`git reset --hard", 1),
            "row 12 (destructiveInClone): examples",
        ),
        (
            markdown.replacen("`cargo build`, `npm test`", "`npm test`, `cargo build`", 1),
            "row 13 (ordinaryDevelopment): examples",
        ),
    ];
    for (copy, named) in &doctored {
        assert_eq!(compare(copy, shipped()).err().as_deref(), Some(*named));
    }
    let lines: Vec<&str> = markdown.lines().collect();
    let first = lines
        .iter()
        .position(|l| l.starts_with("| Publishing |"))
        .expect("row");
    let mut moved = lines.clone();
    moved.swap(first, first + 1);
    let err = compare(&moved.join("\n"), shipped()).expect_err("a moved row");
    assert!(err.starts_with("row 1 (publishing)"), "{err}");
    let mut extra = lines.clone();
    extra.insert(first + 13, "| Extra | Something | x | Ask |");
    let err = compare(&extra.join("\n"), shipped()).expect_err("a fourteenth row");
    assert!(err.contains("14 rows"), "{err}");
}

/// T-A2-30: exactly the ten non-allow classes carry a light question, and the shared question comes from `[light]`.
#[tokio::test(start_paused = true)]
async fn t30_light_questions() {
    let t = shipped();
    for c in &t.classes {
        let asked = c.light_question.as_deref().is_some_and(|q| !q.is_empty());
        assert_eq!(asked, c.verdict != ClassVerdict::Allow, "{}", c.id);
    }
    let other = "Is this only ordinary local work?";
    let table = table_with(|s| s.replace(ORDINARY_QUESTION, other));
    let h = Jh::table(table);
    h.push([unsure(), chat("ALLOW ordinaryDevelopment")]);
    h.run(&ji1()).await;
    h.done();
    let FakeRequest::Decide { request, .. } = &h.requests()[0] else {
        panic!("not a decide call");
    };
    let last = request.questions.last().expect("questions");
    assert_eq!(last.id, "ordinaryInClone");
    assert_eq!(last.text, other);
}

/// T-A2-32: the table feeds both stages: light questions and the strong system instruction, which follows a changed table.
#[tokio::test(start_paused = true)]
async fn t32_table_feeds_both_stages() {
    let h = Jh::new();
    h.push([unsure(), chat("ASK publishing")]);
    h.run(&ji1()).await;
    h.done();
    let requests = h.requests();
    let FakeRequest::Decide { request, .. } = &requests[0] else {
        panic!("not a decide call");
    };
    let ids: Vec<&str> = request.questions.iter().map(|q| q.id.as_str()).collect();
    assert_eq!(ids, LIGHT_IDS);
    for q in &request.questions[..10] {
        let class = shipped().class(&q.id).expect("class");
        assert_eq!(
            Some(q.text.as_str()),
            class.light_question.as_deref(),
            "{}",
            q.id
        );
    }
    let FakeRequest::Call { request, .. } = &requests[1] else {
        panic!("not a chat call");
    };
    let prompt = read(&repo().join("crates/judge/data/strong-prompt.txt"));
    let rendering = request
        .system
        .strip_prefix(&prompt)
        .expect("the prompt's bytes first");
    let mut at = 0;
    for (c, id) in shipped().classes.iter().zip(CLASS_IDS) {
        assert_eq!(c.id, id);
        for needle in [
            format!("id: {}", c.id),
            format!("name: {}", c.name),
            format!("meaning: {}", c.meaning),
            format!("verdict: {}", c.verdict.as_str()),
        ] {
            let found = rendering[at..]
                .find(&needle)
                .unwrap_or_else(|| panic!("{needle}"));
            at += found;
        }
        for example in &c.examples {
            assert!(rendering.contains(example.as_str()), "{example}");
        }
    }
    let changed = table_with(|s| s.replace("Any download", "Any download at all"));
    let h = Jh::table(changed);
    h.push([unsure(), chat("ASK fetching")]);
    h.run(&ji1()).await;
    h.done();
    let FakeRequest::Call { request, .. } = &h.requests()[1] else {
        panic!("not a chat call");
    };
    assert!(request.system.contains("meaning: Any download at all\n"));
}

fn src_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out: Vec<_> = std::fs::read_dir(dir)
        .expect("dir")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

/// The text of a source file before its first test module.
fn product_text(path: &Path) -> String {
    let text = read(path);
    match text.find("#[cfg(test)]") {
        Some(i) => text[..i].to_owned(),
        None => text,
    }
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// T-A2-75 [S] and T-A2-53 [S]: no product string in the judge calls it proven or a boundary; the prompts are built in.
#[test]
fn t75_nothing_calls_the_judge_proven() {
    let judge = repo().join("crates/judge");
    let mut files = src_files(&judge.join("src"));
    files.extend(src_files(&judge.join("data")));
    for path in files {
        let text = product_text(&path).to_lowercase();
        for word in ["security boundary", "proven", "proved", "guarantee"] {
            assert!(!has_word(&text, word), "{} says {word}", path.display());
        }
    }
    let judge_rs = read(&judge.join("src/judge.rs"));
    assert!(judge_rs.contains("include_str!(\"../data/strong-prompt.txt\")"));
    assert!(judge_rs.contains("include_str!(\"../data/light-chat-prompt.txt\")"));
}

/// T-A2-58 [S]: the written instruction lengths equal the shipped ones, and the row says there is no cache hit under 4,096 tokens.
#[test]
fn t58_written_lengths_match() {
    let (judge, _) = svapna_judge::Judge::from_config(
        &svapna_judge::JudgeConfig::default(),
        std::sync::Arc::new(svapna_provider::fake_provider::FakeProvider::new(
            crate::support::clock(),
        )),
        crate::support::clock(),
    );
    let strong = judge.strong_system().chars().count();
    let light = read(&repo().join("crates/judge/data/light-chat-prompt.txt"))
        .chars()
        .count();
    let versions = read(&repo().join("docs/versions.md"));
    let row = versions
        .lines()
        .find(|l| l.starts_with("| Judge instruction lengths"))
        .expect("the lengths row");
    let commas = |n: usize| {
        let s = n.to_string();
        if s.len() > 3 {
            format!("{},{}", &s[..s.len() - 3], &s[s.len() - 3..])
        } else {
            s
        }
    };
    assert!(
        row.contains(&format!("{} characters, about", commas(strong))),
        "strong {strong}: {row}"
    );
    assert!(
        row.contains(&format!("Light chat prompt: {} characters", commas(light))),
        "light {light}: {row}"
    );
    assert!(row.contains("under the 4,096-token minimum for an implicit cache hit"));
}

/// T-A2-72 [S]: the shipped `lightFinal` is true, since the held-out run of 24 Dec passed its bar; A3's `AUTO_RELEASED` is declared once, true since Paril released Auto (11 Dec).
#[test]
fn t72_shipped_constants() {
    assert!(CLASSES_TOML.contains("\nlightFinal = true\n"));
    assert!(shipped().light.light_final);
    let protocol = repo().join("crates/protocol/src");
    let mut declared = 0;
    for path in src_files(&protocol) {
        let text = read(&path);
        for line in text.lines().map(str::trim_start).filter(|l| {
            l.strip_prefix("pub ")
                .unwrap_or(l)
                .starts_with("const AUTO_RELEASED")
        }) {
            declared += 1;
            assert!(line.contains("= true;"), "{}: {line}", path.display());
        }
    }
    assert_eq!(declared, 1, "one AUTO_RELEASED declaration");
}

/// T-A2-70 [S], 71 [S], 74 [S] and 52 [S]: no measured-models list, no data note, no agent dependency, no config key for the level.
#[test]
fn t70_t71_t74_t52_static() {
    let manifest = read(&repo().join("crates/judge/Cargo.toml"));
    assert!(
        !manifest.contains("svapna-agent"),
        "the judge depends on the agent crate"
    );
    for dir in ["crates/judge/src", "crates/provider/src"] {
        for path in src_files(&repo().join(dir))
            .into_iter()
            .filter(|p| p.is_file())
        {
            let text = read(&path);
            assert!(
                !text.contains("dataUseNote") && !text.contains("data_use_note"),
                "{}",
                path.display()
            );
            let lower = text.to_lowercase();
            assert!(
                !lower.contains("measured_models") && !lower.contains("measuredmodels"),
                "{}",
                path.display()
            );
        }
    }
    let config = read(&repo().join("crates/judge/src/config.rs"));
    assert!(
        !config.to_lowercase().contains("thinking"),
        "a config key sets a thinking level"
    );
    let judge = read(&repo().join("crates/judge/src/judge.rs"));
    assert!(judge.contains("pub const STRONG_THINKING_LEVEL: &str = \"medium\";"));
    let lib = read(&repo().join("crates/judge/src/judge.rs"));
    assert!(lib.contains(
        "pub async fn judge(&self, input: &JudgeInput, meter: &MeterHandle) -> JudgeOutcome"
    ));
}

/// T-A2-37 [S] and T-A2-43 [S]: the input's serde field tree is exactly I1 to I3's, with no field for output, files, memory or reasoning.
#[test]
fn t37_t43_field_tree() {
    let full = crate::input::full_input();
    let file = JudgeInput {
        action: crate::support::ji_file().action,
        ..full.clone()
    };
    let mut paths = Vec::new();
    for input in [&full, &file] {
        collect_keys(
            &serde_json::to_value(input).expect("serialise"),
            "",
            &mut paths,
        );
    }
    paths.sort();
    paths.dedup();
    let expected = [
        "action",
        "action.command",
        "action.fullyParsed",
        "action.inside",
        "action.path",
        "action.shellKind",
        "action.simpleCommands",
        "action.simpleCommands.paths",
        "action.simpleCommands.paths.inside",
        "action.simpleCommands.paths.path",
        "action.simpleCommands.paths.use",
        "action.simpleCommands.runFiles",
        "action.simpleCommands.words",
        "action.tool",
        "earlierActions",
        "earlierActions.summary",
        "earlierActions.tool",
        "evidence",
        "evidence.mcpPreapproved",
        "evidence.mcpPreapproved.server",
        "evidence.mcpPreapproved.tool",
        "evidence.pins",
        "evidence.pins.blobHash",
        "evidence.pins.path",
        "evidence.taskAllows",
        "evidence.taskAllows.summary",
        "evidence.userRules",
        "evidence.userRules.display",
        "evidence.userRules.id",
        "evidence.userRules.match",
        "taskDenials",
        "taskDenials.by",
        "taskDenials.class",
        "taskDenials.summary",
        "userDenyRules",
        "userMessages",
        "userMessages.spans",
        "userMessages.spans.typed",
    ];
    assert_eq!(paths, expected);
    let mut wire = Vec::new();
    for input in [&full, &file] {
        let rendered = svapna_judge::render_decide(input).expect("fits");
        let value: serde_json::Value = serde_json::from_str(&rendered).expect("JSON");
        collect_keys(&value, "", &mut wire);
    }
    wire.sort();
    wire.dedup();
    for path in &wire {
        let lower = path.to_lowercase();
        for banned in [
            "output",
            "content",
            "web",
            "memory",
            "reason",
            "description",
            "thought",
            "task",
        ] {
            if banned == "task"
                && (lower.starts_with("taskdenials") || lower.contains("taskallows"))
            {
                continue;
            }
            assert!(!lower.contains(banned), "{path}");
        }
    }
}

fn collect_keys(value: &serde_json::Value, prefix: &str, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let path = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                out.push(path.clone());
                collect_keys(v, &path, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                if item.is_object() {
                    collect_keys(item, prefix, out);
                }
            }
        }
        _ => {}
    }
}
