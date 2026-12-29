//! End-look tests of the fingerprint (EL-T37), written by the test agent from end-look-tests.md: the function over the model, the system prompt and the tools as sent, never a copy of the repo.

mod fingerprint;
mod recorded;

use fingerprint::{fingerprint, todays};
use serde_json::{Value, json};
use svapna_provider::ToolDeclaration;

const MODEL: &str = "gemini-helium";

fn prompt() -> String {
    svapna_agent::system_prompt()
        .expect("the prompt")
        .text
        .to_owned()
}

fn tools() -> Vec<ToolDeclaration> {
    svapna_agent::tools::declarations()
}

/// Every description inside a tool's schema, the tool's own left out.
fn descriptions(schema: &mut Value) -> Vec<&mut Value> {
    match schema {
        Value::Object(o) => o
            .iter_mut()
            .flat_map(|(k, v)| {
                if k == "description" && v.is_string() {
                    vec![v]
                } else {
                    descriptions(v)
                }
            })
            .collect(),
        Value::Array(a) => a.iter_mut().flat_map(descriptions).collect(),
        _ => Vec::new(),
    }
}

fn crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// EL-T37: today's is a SHA-256 of the default model, the compiled-in prompt and the tools every task gets, the same each time; nothing else goes in, so a harness note or a file of the app can't change it.
#[test]
fn t37_a_todays() {
    let now = todays();
    assert_eq!(now.len(), 64, "{now}");
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    assert!(now.bytes().all(hex), "{now}");
    assert_eq!(now, todays());
    assert_eq!(now, fingerprint(MODEL, &prompt(), &tools()));
}

/// EL-T37: one letter anywhere in the prompt, in a tool's name or description, or in an argument's description makes it another one, and so does each change to the list of tools and the model.
#[test]
fn t37_b_every_change_shows() {
    let now = todays();
    let mut seen = vec![now.clone()];
    let mut bad = Vec::new();
    let mut other = |what: String, f: String| {
        if seen.contains(&f) {
            bad.push(what);
        }
        seen.push(f);
    };
    let (prompt, tools) = (prompt(), tools());
    for at in [0, prompt.len() / 2, prompt.len()] {
        let at = (0..=at)
            .rev()
            .find(|i| prompt.is_char_boundary(*i))
            .expect("a letter");
        let changed = format!("{}~{}", &prompt[..at], &prompt[at..]);
        other(
            format!("the prompt at {at}"),
            fingerprint(MODEL, &changed, &tools),
        );
    }
    let mut arguments = 0;
    for i in 0..tools.len() {
        let name = &tools[i].name;
        let with = |change: &dyn Fn(&mut ToolDeclaration)| {
            let mut all = tools.clone();
            change(&mut all[i]);
            fingerprint(MODEL, &prompt, &all)
        };
        other(format!("{name}'s name"), with(&|t| t.name.push('x')));
        other(
            format!("{name}'s description"),
            with(&|t| t.description.push('.')),
        );
        let count = descriptions(&mut tools[i].parameters.clone()).len();
        arguments += count;
        for n in 0..count {
            let f = with(&|t| {
                let mut all = descriptions(&mut t.parameters);
                let text = all[n].as_str().expect("text").to_owned();
                *all[n] = format!("{text}.").into();
            });
            other(format!("{name}'s argument {n}"), f);
        }
        let mut less = tools.clone();
        less.remove(i);
        other(
            format!("{name} taken out"),
            fingerprint(MODEL, &prompt, &less),
        );
        if i > 0 {
            let mut swapped = tools.clone();
            swapped.swap(i - 1, i);
            other(
                format!("{name} moved up"),
                fingerprint(MODEL, &prompt, &swapped),
            );
        }
    }
    assert!(arguments > 0, "no argument has a description");
    let mut more = tools.clone();
    more.push(ToolDeclaration {
        name: "extra".to_owned(),
        description: String::new(),
        parameters: json!({}),
    });
    other(
        "a tool added".to_owned(),
        fingerprint(MODEL, &prompt, &more),
    );
    for model in ["gemini-4-hydrogen", "", "gemini-helium "] {
        other(
            format!("the model '{model}'"),
            fingerprint(model, &prompt, &tools),
        );
    }
    assert!(bad.is_empty(), "unseen: {bad:?}");
}

/// EL-T37: text that moves from one place to the next is a change too.
#[test]
fn t37_c_text_that_moves() {
    let tool = |name: &str, description: &str| ToolDeclaration {
        name: name.to_owned(),
        description: description.to_owned(),
        parameters: json!({}),
    };
    let rows = [
        fingerprint("ab", "c", &[]),
        fingerprint("a", "bc", &[]),
        fingerprint("a", "b", &[tool("c", "")]),
        fingerprint("a", "b", &[tool("", "c")]),
        fingerprint("a", "b\",[]", &[]),
        fingerprint("a", "b", &[tool("c", ""), tool("", "")]),
    ];
    for (i, f) in rows.iter().enumerate() {
        assert!(!rows[..i].contains(f), "row {i}");
    }
}

/// EL-T37: the same text with CRLF line ends, in the prompt and the tools' descriptions, is the same fingerprint.
#[test]
fn t37_d_line_ends() {
    let (prompt, tools) = (prompt(), tools());
    let now = todays();
    assert!(prompt.contains('\n'));
    assert_eq!(
        fingerprint(MODEL, &crlf(&prompt), &tools),
        now,
        "the prompt"
    );
    let mut all = tools.clone();
    for t in &mut all {
        t.description = crlf(&t.description);
    }
    assert_eq!(fingerprint(MODEL, &prompt, &all), now, "the tools");
}

/// EL-T37: CRLF line ends in an argument's description change nothing either.
#[test]
fn t37_e_line_ends_in_an_argument() {
    let of = |end: &str| {
        let text = format!("The path.{end}From the project's folder.");
        let parameters = json!({ "properties": { "path": { "description": text } } });
        fingerprint(
            MODEL,
            "p",
            &[ToolDeclaration {
                name: "list".to_owned(),
                description: String::new(),
                parameters,
            }],
        )
    };
    assert_eq!(of("\r\n"), of("\n"));
}
