//! Looking up a tool by words: T-MCP3-06 to 08.

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use svapna_mcp::{Candidate, Tool, answer, rank};

const FIND_LIMIT: usize = 8_000;

/// One lookup of the paid test, with its right tools and the five best by the rules that were tested.
#[derive(Deserialize)]
struct Lookup {
    #[serde(rename = "lookup")]
    words: String,
    right: Vec<String>,
    best: Vec<String>,
}

#[derive(Deserialize)]
struct GitHub {
    tools: Vec<Tool>,
    lookups: Vec<Lookup>,
}

static GITHUB: LazyLock<GitHub> =
    LazyLock::new(|| serde_json::from_str(include_str!("github.json")).expect("the fixture"));

fn of<'a>(server: &'a str, tools: &'a [Tool]) -> Vec<Candidate<'a>> {
    let candidate = |tool| Candidate {
        server,
        tool,
        blocked: false,
    };
    tools.iter().map(candidate).collect()
}

fn tool(name: &str, description: &str, inputs: &Value) -> Tool {
    let own = json!({
        "name": name, "description": description, "version": "",
        "input": { "type": "object", "properties": inputs },
    });
    serde_json::from_value(own).expect("a tool")
}

fn names<'a>(found: &[Candidate<'a>]) -> Vec<&'a str> {
    found.iter().map(|c| c.tool.name.as_str()).collect()
}

/// The tools shown whole, and the other lines.
fn parts(answer: &str) -> (Vec<Value>, Vec<&str>) {
    let (whole, lines): (Vec<&str>, Vec<&str>) =
        answer.lines().partition(|line| line.starts_with('{'));
    let whole = whole.into_iter().map(|line| {
        serde_json::from_str(line).unwrap_or_else(|e| panic!("cut in the middle: {e}: {line}"))
    });
    (whole.collect(), lines)
}

#[track_caller]
fn assert_fits(answer: &str) {
    let size = answer.chars().count();
    assert!(size <= FIND_LIMIT, "{size} characters");
}

/// T-MCP3-06: the five best of GitHub's tools are those the paid test had, and the right tool is among them as often.
#[test]
fn t06_github() {
    let tools = of("GitHub", &GITHUB.tools);
    assert_eq!((tools.len(), GITHUB.lookups.len()), (158, 31));
    let (mut wrong, mut with_inputs, mut in_answer) = (Vec::new(), 0, 0);
    for row in &GITHUB.lookups {
        let found = names(&rank(&tools, &row.words));
        let best = &found[..found.len().min(5)];
        if *best != row.best {
            wrong.push(format!("{}: {best:?}, not {:?}", row.words, row.best));
        }
        let text = answer(&tools, &row.words).expect("an answer");
        assert_fits(&text);
        let (whole, lines) = parts(&text);
        let is_right = |name: &str| row.right.iter().any(|right| right == name);
        let shown = whole.iter().any(|tool| {
            assert!(tool["input"]["properties"].is_object(), "{tool}");
            is_right(tool["tool"].as_str().expect("a name"))
        });
        with_inputs += u32::from(shown);
        let listed = lines.iter().any(|line| {
            line.split_once(": ")
                .is_some_and(|(name, _)| is_right(name))
        });
        in_answer += u32::from(shown || listed);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // The paid test had 28 and 30 of 31, with whole descriptions of the inputs.
    assert!(with_inputs >= 28, "{with_inputs} came with their inputs");
    assert!(in_answer >= 30, "{in_answer} were in the answer");
}

/// T-MCP3-06: every tool is the first for its own name, however it is written.
#[test]
fn t06_an_exact_name_comes_first() {
    let tools = of("GitHub", &GITHUB.tools);
    for tool in &GITHUB.tools {
        for query in [
            tool.name.clone(),
            format!("  {} ", tool.name.to_uppercase()),
        ] {
            let found = rank(&tools, &query);
            assert_eq!(names(&found[..1]), [tool.name.as_str()], "{query}");
        }
    }
}

/// T-MCP3-07: a word no tool has, nothing at all and words that say nothing find nothing; no query is a pattern, and none takes long.
#[test]
fn t07_odd_queries() {
    let tools = of("GitHub", &GITHUB.tools);
    for query in [
        "zebraquill",
        "",
        "   ",
        "the a of",
        ".*",
        "(((",
        "%",
        "\u{0}",
    ] {
        assert_eq!(answer(&tools, query), None, "{query:?}");
    }
    let long = "issue ".repeat(20_000);
    let began = Instant::now();
    let text = answer(&tools, &long).expect("an answer");
    assert_fits(&text);
    assert!(began.elapsed() < Duration::from_secs(20));
    assert_eq!(answer(&[], "issue"), None);
}

/// T-MCP3-07: 200 tools with long descriptions give five whole tools and at most fifteen lines, never a cut one.
#[test]
fn t07_long_descriptions() {
    let inputs = json!({ "number": { "type": "integer", "description": "Its number." } });
    let tools: Vec<Tool> = (0..200)
        .map(|n| tool(&format!("issue_{n}"), &"issue text ".repeat(910), &inputs))
        .collect();
    let text = answer(&of("GitHub", &tools), "issue").expect("an answer");
    assert_fits(&text);
    let (whole, lines) = parts(&text);
    assert_eq!(whole.len(), 5, "{text}");
    for tool in &whole {
        assert_eq!(tool["server"], "GitHub");
        assert_eq!(tool["input"]["properties"], inputs);
    }
    assert!(lines[0].contains("195"), "{}", lines[0]);
    assert!((11..=16).contains(&lines.len()), "{} lines", lines.len());
}

/// T-MCP3-07: when the inputs are too long, their texts go and their names and kinds stay.
#[test]
fn t07_long_inputs() {
    let text_of_input = "WORDS about it. ".repeat(40);
    let mut inputs = serde_json::Map::new();
    for name in ["description", "properties", "number", "state", "label"] {
        inputs.insert(
            name.to_owned(),
            json!({ "type": "string", "enum": ["a", "b"], "description": text_of_input }),
        );
    }
    let inputs = Value::from(inputs);
    let tools: Vec<Tool> = (0..5)
        .map(|n| tool(&format!("issue_{n}"), "An issue.", &inputs))
        .collect();
    let text = answer(&of("GitHub", &tools), "issue").expect("an answer");
    assert_fits(&text);
    let (whole, _) = parts(&text);
    assert_eq!(whole.len(), 5, "{text}");
    let last = &whole[4]["input"]["properties"];
    for name in ["description", "properties", "number", "state", "label"] {
        let want = json!({ "type": "string", "enum": ["a", "b"] });
        assert_eq!(last[name], want, "{name}: {last}");
    }
}

/// T-MCP3-08: each tool stands with its server, whole and as a line; a blocked one is named as blocked (F4).
#[test]
fn t08_two_servers() {
    let own: Vec<Tool> = (0..4)
        .map(|n| tool(&format!("issue_{n}"), "An issue.", &json!({})))
        .collect();
    let mut all = of("Work", &own);
    all.extend(of("Private", &own));
    all[1].blocked = true;
    let text = answer(&all, "issue").expect("an answer");
    let (whole, lines) = parts(&text);
    let server = |name: &str| {
        let shown = whole.iter().filter(|tool| tool["server"] == name).count();
        let own = format!("({name})");
        shown + lines.iter().filter(|line| line.contains(&own)).count()
    };
    assert_eq!((server("Work"), server("Private")), (4, 4), "{text}");
    let blocked: Vec<&str> = text.lines().filter(|l| l.contains("blocked")).collect();
    assert_eq!(blocked.len(), 1, "{text}");
}

/// T-MCP3-21, S2: a lookup holds no control character of a server.
#[test]
fn t21_no_control_characters() {
    let tools: Vec<Tool> = (0..12)
        .map(|n| {
            let odd = "An issue \u{1b}[31min red\u{7}, \u{9b}and more.";
            tool(&format!("issue_{n}"), odd, &json!({}))
        })
        .collect();
    let text = answer(&of("GitHub", &tools), "issue").expect("an answer");
    let odd = text.chars().find(|c| c.is_control() && *c != '\n');
    assert_eq!(odd, None, "{text:?}");
}
