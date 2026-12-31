//! What the models answered in the last run that passed, and what was asked, in one file (V2.5 D11 RU1, RU3).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::pass::Base;
use crate::set::hex;

/// The file.
pub const FILE: &str = "recording.jsonl";
/// Why a recording can't be used.
pub const NOT_WHOLE: &str = "there is no whole recording";

/// What a recording was made with; any other value makes a live run due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Made {
    /// The versions of the dream's logic.
    pub logic: String,
    /// The hash of the set.
    pub set: String,
    /// The dream's model.
    pub dream: String,
    /// The skeptic's.
    pub skeptic: String,
    /// The judge's.
    pub judge: String,
    /// The hash of what the judge is asked of two sentences.
    pub judge_prompt: String,
    /// The hash of what it is asked of a memory and a trap.
    #[serde(default)]
    pub trap_prompt: String,
}

impl Made {
    /// Whether the judge was asked as it is asked for `now`.
    pub fn is_judged_as(&self, now: &Self) -> bool {
        let asked = |own: &Self| {
            let own = own.clone();
            (own.judge, own.judge_prompt, own.trap_prompt)
        };
        asked(self) == asked(now)
    }
}

/// The tokens of a call, as the provider said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Used {
    /// Sent.
    pub input: u64,
    /// Answered, thinking included.
    pub output: u64,
}

impl Used {
    /// Both.
    pub const fn all(self) -> u64 {
        self.input.saturating_add(self.output)
    }
}

/// A model's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Answer {
    /// Its text.
    pub text: String,
    /// The provider's word for how it ended.
    pub finish: String,
    /// Its tokens.
    pub used: Used,
}

/// One request and what came back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Call {
    /// The look it belongs to.
    pub look: String,
    /// The night, from 1.
    pub night: u8,
    /// The address, which names the model and what is asked of it.
    pub path: String,
    /// The body, but for the tier; only its hash for a count.
    pub body: String,
    /// The count, for a request that only counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
    /// The answer, for one that asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answer>,
}

/// Two sentences, where they hold, and what the judge said of them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    /// The place, in the judge's words.
    pub place: String,
    /// The expected one.
    pub expected: String,
    /// The learned one.
    pub learned: String,
    /// Whether they say the same.
    pub same: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Head {
    made: Made,
    /// The hash of every line after this one.
    hash: String,
}

/// A line of the file after its head.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
enum Line {
    Call(Call),
    Pair(Pair),
    /// The items that a later run is compared with: what each was, and whether it was found.
    Base(BTreeMap<String, (String, bool)>),
    /// The report, line by line.
    Report(Vec<String>),
}

/// A whole recording.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recording {
    /// What it was made with.
    pub made: Made,
    /// The calls, in their order.
    pub calls: Vec<Call>,
    /// The judge's answers.
    pub pairs: Vec<Pair>,
    /// What the next run is compared with.
    pub base: Base,
    /// What the run reported.
    pub report: Vec<String>,
}

impl Recording {
    /// The one in `folder`; none when there is none, or it isn't whole.
    pub fn read(folder: &Path) -> Option<Self> {
        let text = fs::read_to_string(folder.join(FILE)).ok()?;
        let (head, rest) = text.split_once('\n')?;
        let head: Head = serde_json::from_str(head).ok()?;
        if hex(&Sha256::digest(rest.as_bytes())) != head.hash {
            return None;
        }
        let mut own = Self {
            made: head.made,
            calls: Vec::new(),
            pairs: Vec::new(),
            base: Base::default(),
            report: Vec::new(),
        };
        for line in rest.lines() {
            match serde_json::from_str(line).ok()? {
                Line::Call(call) => own.calls.push(call),
                Line::Pair(pair) => own.pairs.push(pair),
                Line::Base(items) => own.base = Base { items },
                Line::Report(report) => own.report = report,
            }
        }
        (!own.calls.is_empty() && !own.report.is_empty()).then_some(own)
    }

    /// Its bytes.
    /// # Errors
    /// Never, for text.
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        let lines = self.calls.iter().cloned().map(Line::Call);
        let lines = lines.chain(self.pairs.iter().cloned().map(Line::Pair));
        let last = [
            Line::Base(self.base.items.clone()),
            Line::Report(self.report.clone()),
        ];
        let mut rest = String::new();
        for line in lines.chain(last) {
            let line = serde_json::to_string(&line).map_err(|e| e.to_string())?;
            rest.push_str(&line);
            rest.push('\n');
        }
        let head = Head {
            made: self.made.clone(),
            hash: hex(&Sha256::digest(rest.as_bytes())),
        };
        let head = serde_json::to_string(&head).map_err(|e| e.to_string())?;
        Ok(format!("{head}\n{rest}").into_bytes())
    }
}

/// Puts a file in place as a whole, or not at all.
/// # Errors
/// It couldn't be written; what was there before still is.
pub fn put(folder: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let text = |error: std::io::Error| error.to_string();
    fs::create_dir_all(folder).map_err(text)?;
    let beside = folder.join(format!("{name}.new"));
    let mut file = fs::File::create(&beside).map_err(text)?;
    file.write_all(bytes).map_err(text)?;
    file.sync_all().map_err(text)?;
    drop(file);
    fs::rename(&beside, folder.join(name)).map_err(text)
}
