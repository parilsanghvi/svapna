//! Looking up a tool by words (V2.6 MCP3 F1, F4): the rules of the paid test, with no model and no network.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde_json::{Map, Value, json};

use crate::kept_result::without_controls;
use crate::tools::Tool;

/// The most characters of an answer (F1).
const MAX_ANSWER_CHARS: usize = 8_000;
/// The room kept for the one-line matches.
const LINES_ROOM: usize = 2_400;
/// How many matches are shown whole.
const WHOLE: usize = 5;
/// How many more are shown as one line.
const SHORT: usize = 15;
/// The most characters of a query that count.
const MAX_QUERY_CHARS: usize = 1_000;

const STOP_WORDS: &str = "a an and are as at be by can do for from how i in into is it its me my of on or our please so some that the their them then there this to up use using want was we what when where which who will with you your tool tools";

const ENDINGS: [(&str, &str); 9] = [
    ("ies", "y"),
    ("sses", "ss"),
    ("ings", ""),
    ("ing", ""),
    ("ied", "y"),
    ("ed", ""),
    ("ers", "er"),
    ("es", "e"),
    ("s", ""),
];

/// The base form of a lower-case ASCII word.
fn stem(word: &str) -> String {
    let mut word = word.to_owned();
    for (ending, instead) in ENDINGS {
        let fits = word.len() >= ending.len() + 3
            && word.ends_with(ending)
            && !(ending == "s" && word.ends_with("ss"));
        if fits {
            word.truncate(word.len() - ending.len());
            word.push_str(instead);
            break;
        }
    }
    let bytes = word.as_bytes();
    if let [.., a, b] = bytes
        && bytes.len() > 3
        && a == b
        && !matches!(b, b'l' | b's')
    {
        word.pop();
    }
    if word.len() > 3 && word.ends_with('e') {
        word.pop();
    }
    word
}

/// The words of a text that count, in order; `readIssue` is two words.
fn words(text: &str) -> Vec<String> {
    let mut spaced = String::with_capacity(text.len() + 8);
    let mut before = ' ';
    for c in text.chars() {
        if c.is_ascii_uppercase() && (before.is_ascii_lowercase() || before.is_ascii_digit()) {
            spaced.push(' ');
        }
        spaced.push(c);
        before = c;
    }
    spaced
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty() && !STOP_WORDS.split(' ').any(|stop| stop == *word))
        .map(stem)
        .collect()
}

fn input_words(schema: &Map<String, Value>) -> String {
    let mut out = String::new();
    let inputs = schema.get("properties").and_then(Value::as_object);
    for (name, input) in inputs.into_iter().flatten() {
        let Some(input) = input.as_object() else {
            continue;
        };
        let text = input.get("description").and_then(Value::as_str);
        let _ = write!(out, "{name} {} ", text.unwrap_or_default());
        for value in input
            .get("enum")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            match value {
                Value::String(text) => out.push_str(text),
                other => out.push_str(&other.to_string()),
            }
            out.push(' ');
        }
    }
    out
}

/// One tool with the server it belongs to.
#[derive(Debug, Clone, Copy)]
pub struct Candidate<'a> {
    /// The name the user typed for the server.
    pub server: &'a str,
    /// The tool.
    pub tool: &'a Tool,
    /// Whether a rule blocks it.
    pub blocked: bool,
}

struct Doc {
    weights: HashMap<String, f64>,
    size: f64,
}

fn doc(tool: &Tool) -> Doc {
    let inputs = input_words(&tool.input);
    let mut weights: HashMap<String, f64> = HashMap::new();
    let mut size = 0.0;
    for (text, weight) in [
        (tool.name.as_str(), 3.0),
        (tool.title.as_deref().unwrap_or_default(), 2.0),
        (tool.description.as_deref().unwrap_or_default(), 1.0),
        (inputs.as_str(), 0.4),
    ] {
        for word in words(text) {
            *weights.entry(word).or_default() += weight;
            size += weight;
        }
    }
    Doc { weights, size }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "counts of a few thousand words at most"
)]
const fn count(n: usize) -> f64 {
    n as f64
}

/// The matches of a query, best first: BM25 over the weighted words, an exact name before all.
#[must_use]
pub fn rank<'a>(candidates: &[Candidate<'a>], query: &str) -> Vec<Candidate<'a>> {
    const K: f64 = 1.2;
    const B: f64 = 0.5;
    let query: String = query.chars().take(MAX_QUERY_CHARS).collect();
    let mut seen = HashSet::new();
    let asked: Vec<String> = words(&query)
        .into_iter()
        .filter(|word| seen.insert(word.clone()))
        .collect();
    let docs: Vec<Doc> = candidates.iter().map(|c| doc(c.tool)).collect();
    let all = count(docs.len());
    let mean = docs.iter().map(|d| d.size).sum::<f64>() / all.max(1.0);
    let rarity: Vec<f64> = asked
        .iter()
        .map(|word| {
            let with = count(docs.iter().filter(|d| d.weights.contains_key(word)).count());
            (1.0 + (all - with + 0.5) / (with + 0.5)).ln()
        })
        .collect();
    let exact = query.trim().to_lowercase();
    let mut scored: Vec<(bool, f64, usize)> = docs
        .iter()
        .enumerate()
        .filter_map(|(at, doc)| {
            let found: Vec<(f64, f64)> = asked
                .iter()
                .zip(&rarity)
                .filter_map(|(word, rarity)| Some((*rarity, *doc.weights.get(word)?)))
                .collect();
            let is_name = candidates[at].tool.name.to_lowercase() == exact;
            if found.is_empty() && !is_name {
                return None;
            }
            let length = K * (1.0 - B + B * doc.size / mean.max(f64::MIN_POSITIVE));
            let sum: f64 = found
                .iter()
                .map(|(rarity, weight)| rarity * weight * (K + 1.0) / (weight + length))
                .sum();
            let share = count(found.len()) / count(asked.len()).max(1.0);
            Some((is_name, sum * (0.5 + 0.5 * share), at))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    scored
        .into_iter()
        .map(|(_, _, at)| candidates[at])
        .collect()
}

/// An input description without its texts, for a tool that is too long to show whole.
fn bare(value: &Value) -> Value {
    match value {
        Value::Object(map) => map
            .iter()
            .filter(|(key, value)| !(key.as_str() == "description" && value.is_string()))
            .map(|(key, value)| {
                let value = match value {
                    Value::Object(inputs) if key == "properties" => inputs
                        .iter()
                        .map(|(name, input)| (name.clone(), bare(input)))
                        .collect(),
                    value => bare(value),
                };
                (key.clone(), value)
            })
            .collect(),
        Value::Array(items) => items.iter().map(bare).collect(),
        value => value.clone(),
    }
}

/// The forms of a match with its inputs, longest first: its description is shortened first, then the texts of its inputs go.
fn forms(found: &Candidate<'_>) -> Vec<String> {
    let input = Value::Object(found.tool.input.clone());
    let short = bare(&input);
    let described = without_controls(found.tool.description.as_deref().unwrap_or_default());
    [(2_000, &input), (300, &input), (300, &short)]
        .into_iter()
        .map(|(most, input)| {
            let mut description: String = described.chars().take(most).collect();
            if description.len() < described.len() {
                description.push_str("...");
            }
            let mut entry = Map::new();
            entry.insert("server".to_owned(), json!(found.server));
            entry.insert("tool".to_owned(), json!(found.tool.name));
            if found.blocked {
                entry.insert("blocked".to_owned(), json!("by a rule of the user"));
            }
            entry.insert("description".to_owned(), json!(description));
            entry.insert("input".to_owned(), input.clone());
            without_controls(&Value::Object(entry).to_string())
        })
        .collect()
}

/// The first matches with their inputs, as many as fit; a long one leaves room for the short forms of the next.
fn whole(ranked: &[Candidate<'_>]) -> Vec<String> {
    let size = |text: &String| text.chars().count() + 1;
    let all: Vec<Vec<String>> = ranked.iter().take(WHOLE).map(forms).collect();
    let sizes = |form: usize| -> Vec<usize> {
        let texts = all.iter().filter_map(|forms| forms.get(form));
        texts.map(size).collect()
    };
    let mut room = MAX_ANSWER_CHARS - LINES_ROOM;
    // No match loses its inputs' texts so that another one can keep a longer description.
    let with_texts = sizes(1);
    let least = if with_texts.iter().sum::<usize>() <= room {
        with_texts
    } else {
        sizes(2)
    };
    let mut out: Vec<String> = Vec::new();
    for (at, forms) in all.into_iter().enumerate() {
        let mut free = room.saturating_sub(least[at]);
        for next in &least[at + 1..] {
            let Some(left) = free.checked_sub(*next) else {
                break;
            };
            free = left;
        }
        let mut most = least[at] + free;
        if most > room {
            // The best match may take the room of the lines too.
            if at > 0 {
                break;
            }
            most = MAX_ANSWER_CHARS;
        }
        let Some(text) = forms.into_iter().find(|text| size(text) <= most) else {
            break;
        };
        room = room.saturating_sub(size(&text));
        out.push(text);
    }
    out
}

fn line(found: &Candidate<'_>, many_servers: bool) -> String {
    let text = found.tool.description.as_deref().unwrap_or_default();
    let text = without_controls(text);
    let mut text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > 120 {
        text = text.chars().take(117).collect::<String>() + "...";
    }
    let server = if many_servers {
        format!(" ({})", found.server)
    } else {
        String::new()
    };
    let blocked = if found.blocked {
        " [blocked by a rule]"
    } else {
        ""
    };
    format!("{}{server}{blocked}: {text}", found.tool.name)
}

/// What a lookup gives the agent: the best matches whole, the next ones as one line each; `None` when nothing matches.
#[must_use]
pub fn answer(candidates: &[Candidate<'_>], query: &str) -> Option<String> {
    let ranked = rank(candidates, query);
    if ranked.is_empty() {
        return None;
    }
    let many_servers = ranked.iter().any(|c| c.server != ranked[0].server);
    let mut out = whole(&ranked);
    let rest = &ranked[out.len()..];
    let mut used: usize = out.iter().map(|text| text.chars().count() + 1).sum();
    if !rest.is_empty() {
        let head = format!(
            "{} more match. The next ones, without their inputs (look up the exact name to see them):",
            rest.len()
        );
        used += head.chars().count() + 1;
        if used <= MAX_ANSWER_CHARS {
            out.push(head);
            for found in rest.iter().take(SHORT) {
                let line = line(found, many_servers);
                used += line.chars().count() + 1;
                if used > MAX_ANSWER_CHARS {
                    break;
                }
                out.push(line);
            }
        }
    }
    Some(out.join("\n"))
}
