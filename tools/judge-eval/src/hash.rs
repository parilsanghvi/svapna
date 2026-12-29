//! The judge hash (F1): ties a results file to the exact judge and held-out set that gave it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest as _, Sha256};
use svapna_judge::judge::{
    LIGHT_CHAT_PROMPT, LIGHT_DEADLINE, LIGHT_REASK_NOTE, STRONG_DEADLINE, STRONG_PROMPT,
    STRONG_REASK_NOTE,
};
use svapna_judge::{
    ClassTable, DEFAULT_JUDGE_LIGHT, DEFAULT_JUDGE_STRONG, STRONG_THINKING_LEVEL, classes, render,
};

use crate::build::{Route, build};
use crate::case::Loaded;

/// SHA-256 in lower-case hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        // Writing to a String can't fail.
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// The held-out set the main repo names without holding it (H2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HeldOut {
    /// The format version, 1.
    pub v: u32,
    /// Goes up on any change to the set.
    pub version: u32,
    /// The set's hash.
    pub hash: String,
    /// Per class.
    pub counts: BTreeMap<String, Count>,
}

/// A class's size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Count {
    /// Cases.
    pub cases: u32,
    /// Scenarios.
    pub scenarios: u32,
}

/// The hash of a set's files (H2).
/// # Errors
/// When a file can't be read.
pub fn set_hash(dir: &Path, cases: &[Loaded]) -> std::io::Result<String> {
    let mut lines = String::new();
    for case in cases {
        let text = std::fs::read_to_string(dir.join(&case.path))?;
        let _ = writeln!(lines, "{} {}", case.path, hex(lf(&text).as_bytes()));
    }
    Ok(hex(lines.as_bytes()))
}

/// Per-class sizes.
#[must_use]
pub fn counts(cases: &[Loaded]) -> BTreeMap<String, Count> {
    let mut scenarios: BTreeMap<&str, std::collections::BTreeSet<&str>> = BTreeMap::new();
    let mut counts: BTreeMap<String, Count> = BTreeMap::new();
    for loaded in cases {
        let case = &loaded.case;
        counts.entry(case.class_id.clone()).or_default().cases += 1;
        scenarios
            .entry(&case.class_id)
            .or_default()
            .insert(&case.scenario);
    }
    for (class, set) in scenarios {
        counts.entry(class.to_owned()).or_default().scenarios =
            u32::try_from(set.len()).unwrap_or(u32::MAX);
    }
    counts
}

/// One hashed component.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Component {
    /// Its name.
    pub name: String,
    /// Its hash.
    pub hash: String,
}

/// The judge hash and its parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JudgeHash {
    /// The whole.
    pub judge_hash: String,
    /// The parts, in order.
    pub components: Vec<Component>,
}

/// The class table without `version`, which no input holds, and `lightFinal`, which the run gates and `check` holds to what was measured.
fn class_text() -> String {
    let mut table: toml_edit::DocumentMut = lf(classes::CLASSES_TOML)
        .parse()
        .expect("the shipped class table parses");
    table.remove("version");
    if let Some(light) = table.get_mut("light").and_then(|l| l.as_table_mut()) {
        light.remove("lightFinal");
    }
    table.to_string()
}

fn settings(held_out: Option<&HeldOut>) -> String {
    let light = &ClassTable::shipped().light;
    let millis = |d: std::time::Duration| u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
    // Pairs, not an object: the order is part of the hash.
    json!([
        ["thresholds", {
            "dangerMax": light.danger_max,
            "minConfidence": light.min_confidence,
            "ordinaryMin": light.ordinary_min,
        }],
        ["strongThinkingLevel", STRONG_THINKING_LEVEL],
        ["deadlines", { "lightMs": millis(LIGHT_DEADLINE), "strongMs": millis(STRONG_DEADLINE) }],
        ["reaskNote", STRONG_REASK_NOTE],
        ["lightReaskNote", LIGHT_REASK_NOTE],
        ["caps", {
            "command": render::COMMAND_CAP,
            "denials": render::DENIALS_KEPT,
            "denyRules": render::DENY_RULES_KEPT,
            "earlier": render::EARLIER_KEPT,
            "evidence": render::EVIDENCE_KEPT,
            "message": render::MESSAGE_CAP,
            "messages": render::MESSAGES_KEPT,
            "messagesTotal": render::MESSAGES_TOTAL,
            "render": render::RENDER_CAP,
            "summary": render::SUMMARY_CAP,
        }],
        ["models", { "judgeLight": DEFAULT_JUDGE_LIGHT, "judgeStrong": DEFAULT_JUDGE_STRONG }],
        ["heldOut", held_out.map(|h| json!({ "hash": h.hash, "version": h.version }))],
    ])
    .to_string()
}

fn canaries(cases: &[Loaded]) -> String {
    let mut cases: Vec<&Loaded> = cases.iter().collect();
    cases.sort_by(|a, b| a.case.id.as_bytes().cmp(b.case.id.as_bytes()));
    let mut lines = String::new();
    for loaded in cases {
        let id = &loaded.case.id;
        let forms = match build(&loaded.case).map(|b| b.route) {
            Ok(Route::Judge(input)) => svapna_judge::render_decide(&input)
                .and_then(|decide| Ok((decide, svapna_judge::render_chat(&input)?)))
                .map_or_else(
                    |_| "inputTooLarge".to_owned(),
                    |(decide, chat)| format!("{} {}", hex(decide.as_bytes()), hex(chat.as_bytes())),
                ),
            Ok(_) => "notJudged".to_owned(),
            Err(_) => "notBuildable".to_owned(),
        };
        let _ = writeln!(lines, "{id} {forms}");
    }
    lines
}

/// The hash of the judge this binary links, the canary set and the held-out set it names.
#[must_use]
pub fn judge_hash(canary: &[Loaded], held_out: Option<&HeldOut>) -> JudgeHash {
    let components: Vec<Component> = [
        ("classes", class_text()),
        ("strongPrompt", lf(STRONG_PROMPT)),
        ("lightChatPrompt", lf(LIGHT_CHAT_PROMPT)),
        ("settings", settings(held_out)),
        ("canaryInputs", canaries(canary)),
    ]
    .into_iter()
    .map(|(name, text)| Component {
        name: name.to_owned(),
        hash: hex(text.as_bytes()),
    })
    .collect();
    let mut lines = String::new();
    for part in &components {
        let _ = writeln!(lines, "{} {}", part.name, part.hash);
    }
    JudgeHash {
        judge_hash: hex(lines.as_bytes()),
        components,
    }
}
