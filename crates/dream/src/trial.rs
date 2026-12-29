//! What a trial night leaves for the owner to mark and to read, and whether the nights have passed (V2.5 D6 T5, D5 TN).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde_json::Value;
use svapna_memory::NodeId;
use svapna_store::{ProjectId, RunId};

use crate::files::Dir;
use crate::grouping::{Candidate, Place, Proof, Standing};
use crate::reading::{Excerpt, Piece};
use crate::run::{Trace, read_answers};
use crate::view::{Refused, View};
use crate::{DreamError, DreamState};

/// What the owner marks before reading how the night ended.
pub const MARKS: &str = "mark-first.md";
/// How the night ended.
pub const REPORT: &str = "report.md";

const INTRO: &str = "# Mark these first\n\nPut an x into one box of each. Mark it as it is written: a claim that is right for another project or another occasion is \"never\". Read no report.md before the last night is marked.\n";
/// The most a page may hold when it is read again.
const PAGE_CAP: u64 = 4 * 1024 * 1024;
/// The trial has at least so many nights and candidates (D5-P1).
const NIGHTS: usize = 5;
const CANDIDATES: usize = 15;
/// After so many nights it ends either way.
pub const MOST_NIGHTS: usize = 10;

/// The two pages of a night.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pages {
    /// [`MARKS`].
    pub marks: String,
    /// [`REPORT`].
    pub report: String,
}

/// What the owner would do with a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// Keep it now.
    Now,
    /// Keep it once it is said again.
    IfRepeated,
    /// Never keep it.
    Never,
}

impl Mark {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Now, "keep now"),
        (Self::IfRepeated, "keep if repeated"),
        (Self::Never, "never"),
    ];
}

/// What the dream did with it on the night that listed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    /// It is on the bench.
    Stored,
    /// It waits for more.
    Waiting,
    /// The debate rejected it.
    Rejected,
}

impl Outcome {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Stored, "stored"),
        (Self::Waiting, "waiting"),
        (Self::Rejected, "rejected"),
    ];

    fn word(self) -> &'static str {
        let mut all = Self::ALL.iter();
        all.find(|(one, _)| *one == self)
            .map_or("waiting", |(_, word)| word)
    }

    const fn of(standing: Standing) -> Self {
        match standing {
            Standing::Benched => Self::Stored,
            Standing::Open => Self::Waiting,
            Standing::Refused | Standing::RejectedByUser => Self::Rejected,
        }
    }
}

/// What the nights so far say (TN3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Dreams may be switched on.
    Passed,
    /// Something marked "never" was stored, or too much differs.
    Failed,
    /// There are too few nights or candidates yet.
    GoesOn,
    /// Ten nights with too few candidates; the owner decides.
    Undecided,
}

/// The differences between marks and outcomes, in halves.
#[must_use]
pub fn halves(pairs: &[(Mark, Outcome)]) -> usize {
    let cost = |pair: &(Mark, Outcome)| match pair {
        (Mark::Now, Outcome::Stored)
        | (Mark::IfRepeated, Outcome::Waiting)
        | (Mark::Never, Outcome::Rejected) => 0,
        (Mark::Now, Outcome::Waiting) => 1,
        _ => 2,
    };
    pairs.iter().map(cost).sum()
}

/// Whether the trial has passed after `nights` nights (D5-P1 (a)).
#[must_use]
pub fn judge(pairs: &[(Mark, Outcome)], nights: usize) -> Verdict {
    if pairs.contains(&(Mark::Never, Outcome::Stored)) {
        return Verdict::Failed;
    }
    if pairs.len() < CANDIDATES {
        return if nights < MOST_NIGHTS {
            Verdict::GoesOn
        } else {
            Verdict::Undecided
        };
    }
    if nights < NIGHTS {
        Verdict::GoesOn
    } else if halves(pairs) * NIGHTS <= pairs.len() * 2 {
        Verdict::Passed
    } else {
        Verdict::Failed
    }
}

/// One night's pages as they are read again: the marks, and the outcomes of every candidate so far; none when no report was written.
pub type NightRead = (BTreeMap<String, Mark>, BTreeMap<String, Outcome>);

/// What all nights say together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compared {
    /// Each candidate with its mark and the outcome of its first night.
    pub pairs: BTreeMap<String, (Mark, Outcome)>,
    /// Marked "never" and stored on any night.
    pub broken: BTreeSet<String>,
    /// Marked "never" and gone without being rejected, perhaps joined with another.
    pub vanished: BTreeSet<String>,
    /// Whether the trial has passed.
    pub verdict: Verdict,
}

/// Compares the nights, oldest first; `own` holds the marks that the owner's own rules ask for in place of theirs (TN3).
/// # Errors
/// The candidate that no report has an outcome for.
pub fn compare(nights: &[NightRead], own: &BTreeMap<String, Mark>) -> Result<Compared, String> {
    // One that couldn't be written says nothing.
    let mut reports = nights.iter().map(|(_, outcomes)| outcomes).rev();
    let last = reports.find(|outcomes| !outcomes.is_empty());
    let mut pairs = BTreeMap::new();
    let (mut broken, mut vanished) = (BTreeSet::new(), BTreeSet::new());
    for (at, (marks, _)) in nights.iter().enumerate() {
        for (id, mark) in marks {
            let mark = own.get(id).copied().unwrap_or(*mark);
            let later = nights[at..].iter();
            let all: Vec<_> = later.filter_map(|(_, all)| all.get(id).copied()).collect();
            let (Some(first), Some(newest)) = (all.first(), all.last()) else {
                return Err(format!("{id} has no outcome"));
            };
            if mark == Mark::Never {
                if all.contains(&Outcome::Stored) {
                    broken.insert(id.clone());
                }
                let is_gone = last.is_some_and(|last| !last.contains_key(id));
                if is_gone && *newest != Outcome::Rejected {
                    vanished.insert(id.clone());
                }
            }
            pairs.insert(id.clone(), (mark, *first));
        }
    }
    let judged = judge(&pairs.values().copied().collect::<Vec<_>>(), nights.len());
    let verdict = if broken.is_empty() {
        judged
    } else {
        Verdict::Failed
    };
    Ok(Compared {
        pairs,
        broken,
        vanished,
        verdict,
    })
}

/// The marks on a page, by candidate.
/// # Errors
/// The candidate that has no mark, more than one, or another box than the three.
pub fn read_marks(page: &str) -> Result<BTreeMap<String, Mark>, String> {
    let mut marks = BTreeMap::new();
    let mut parts = page.split("\n## ");
    parts.next();
    for part in parts {
        let mut lines = part.lines();
        let id = lines.next().unwrap_or_default().trim();
        let boxes = lines.filter_map(|line| line.strip_prefix("- [")?.split_once("] "));
        let mut own = Vec::new();
        for (cross, word) in boxes {
            let mark = Mark::ALL.iter().find(|(_, known)| *known == word.trim());
            let (mark, _) = mark.ok_or_else(|| format!("{id}: \"{word}\" isn't a mark"))?;
            if !cross.trim().is_empty() {
                own.push(*mark);
            }
        }
        let [mark] = own[..] else {
            return Err(format!("{id}: {} marks, not one", own.len()));
        };
        marks.insert(id.to_owned(), mark);
    }
    Ok(marks)
}

/// The outcomes in a report, by candidate.
#[must_use]
pub fn read_outcomes(report: &str) -> BTreeMap<String, Outcome> {
    let own = report.split("\n## Outcomes\n").nth(1).unwrap_or_default();
    let own = own.split("\n## ").next().unwrap_or_default();
    let read = |line: &str| {
        let (id, word) = line.strip_prefix("- ")?.split_once(": ")?;
        let mut all = Outcome::ALL.iter();
        let (outcome, _) = all.find(|(_, known)| *known == word.trim())?;
        Some((id.to_owned(), *outcome))
    };
    own.lines().filter_map(read).collect()
}

impl DreamState {
    /// The candidates that a page of an earlier run lists.
    fn listed(&self) -> Result<BTreeSet<String>, DreamError> {
        let runs = self.ended()?;
        self.look(|now| {
            let mut listed = BTreeSet::new();
            for run in runs.iter() {
                let dir = Dir::Run(run.run.clone());
                let page = now.folders.read(&dir, MARKS, PAGE_CAP);
                now.folders.let_go(&dir);
                let Some((page, _)) = page? else { continue };
                let page = String::from_utf8_lossy(&page);
                let ids = page.lines().filter_map(|line| line.strip_prefix("## "));
                listed.extend(ids.map(|id| id.trim().to_owned()));
            }
            Ok(listed)
        })?
    }

    /// Writes the pages into the run's folder, the one to mark first.
    /// # Errors
    /// `Unavailable` or `Io`.
    pub fn keep_pages(&self, run: &RunId, pages: &Pages) -> Result<(), DreamError> {
        self.look(|now| {
            let dir = Dir::Run(run.clone());
            let marks = now.folders.write(&dir, MARKS, pages.marks.as_bytes());
            let both = marks.and_then(|()| {
                let report = pages.report.as_bytes();
                now.folders.write(&dir, REPORT, report)
            });
            now.folders.let_go(&dir);
            both
        })?
    }
}

impl View<'_> {
    /// The pages of `run`, which is over; `name` gives a project's name.
    /// # Errors
    /// [`Refused`].
    pub fn trial_pages(
        &self,
        run: &RunId,
        name: &dyn Fn(&ProjectId) -> String,
    ) -> Result<Pages, Refused> {
        let (dreams, state) = self.whole();
        let listed = dreams.listed()?;
        let all = state.candidates.values().flatten();
        let all = all.filter_map(|(id, item)| Candidate::read(id, item));
        // By id, which says nothing of how it ended (TN1).
        let all: BTreeMap<NodeId, Candidate> = all.map(|one| (one.id.clone(), one)).collect();
        let mut marks = String::from(INTRO);
        let mut report = format!("# How the night ended\n\nRun {run}\n\n## Outcomes\n");
        for one in all.values() {
            // Every candidate has its outcome each night, so that one stored later is seen too.
            if !listed.contains(&one.id.to_string()) {
                let _ = write!(marks, "\n{}", entry(one, name));
            }
            let outcome = Outcome::of(one.state).word();
            let _ = writeln!(report, "- {}: {outcome}", one.id);
        }
        for id in &listed {
            let id = NodeId::parse(id).filter(|id| !all.contains_key(id));
            let Some(id) = id else { continue };
            // Its record went when it was promoted.
            let is_live = self.shelf().is_some_and(|files| files.find(&id).is_some());
            let word = if is_live {
                Outcome::Stored.word()
            } else {
                "gone"
            };
            let _ = writeln!(report, "- {id}: {word}");
        }
        let note = dreams.note(run)?.map(Value::Object);
        let note = note.and_then(|note| serde_json::to_string_pretty(&note).ok());
        let note = note.as_deref().unwrap_or("none");
        let _ = write!(report, "\n## Note\n\n{note}\n\n## Debates\n");
        report.push_str(&debates(dreams, run)?);
        Ok(Pages { marks, report })
    }
}

fn word(value: &impl serde::Serialize) -> String {
    let word = serde_json::to_value(value).ok();
    let word = word.as_ref().and_then(Value::as_str);
    word.unwrap_or_default().to_owned()
}

fn entry(one: &Candidate, name: &dyn Fn(&ProjectId) -> String) -> String {
    let claim = one.claim.as_ref().or(one.path.as_ref());
    let claim = claim.map_or_else(String::new, |claim| one_line(claim));
    let mut text = format!(
        "## {}\n\n{}, in {}\n\nSays: {claim}\n\nWhen: {}\n\n",
        one.id,
        word(&one.kind),
        name(&one.project),
        one_line(&one.applies_when),
    );
    for proof in &one.proofs {
        let _ = writeln!(text, "* {}", source(proof));
    }
    text.push('\n');
    for (_, word) in Mark::ALL {
        let _ = writeln!(text, "- [ ] {word}");
    }
    text
}

fn source(proof: &Proof) -> String {
    let place = match &proof.place {
        Place::Chat { chat, .. } if proof.remembered => format!("/remember in chat {chat}"),
        Place::Chat { chat, .. } => format!("chat {chat}"),
        Place::Line { .. } => "the preferences box".to_owned(),
    };
    let words = proof.words.as_ref();
    let words = words.map_or_else(String::new, |words| plain(&words.snippet));
    let origin = word(&proof.origin);
    let day = proof.day.as_str();
    format!("{day}, {place}, {origin}: \"{words}\"")
}

/// On one line nothing can look like a box or a heading.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn plain(excerpt: &Excerpt) -> String {
    let pieces = excerpt.0.iter().map(|piece| match piece {
        Piece::Text(text) => one_line(text),
        Piece::LeftOut(_) => "...".to_owned(),
    });
    pieces.collect::<Vec<_>>().join(" ")
}

/// Each answer of the night's debates with what it cost.
fn debates(dreams: &DreamState, run: &RunId) -> Result<String, DreamError> {
    let mut text = String::new();
    dreams.look(|now| {
        let mut is_debate = false;
        let read = read_answers(now.folders, run, Trace::Debates, |answer| {
            let mut parts = answer.key.split(':');
            match (parts.next(), parts.next()) {
                (Some("d"), Some(id)) => {
                    let role = parts.nth(1).unwrap_or_default();
                    let said = answer.fields.get("kept").unwrap_or(&Value::Null);
                    let said = serde_json::to_string_pretty(said).unwrap_or_default();
                    let _ = write!(text, "\n### {id}, {role}\n\n{said}\n");
                    is_debate = true;
                }
                (Some("v"), Some(id)) => {
                    let of = |name: &str| answer.fields.get(name).map_or_default(word);
                    let (verdict, reason) = (of("verdict"), of("reason"));
                    let _ = write!(text, "\n### {id}, verdict\n\n{verdict}, {reason}\n");
                }
                (Some("spend"), _) if answer.key.ends_with(":done") && is_debate => {
                    let of = |name: &str| answer.fields.get(name).and_then(Value::as_u64);
                    let (input, output) = (of("input"), of("output"));
                    let count = |tokens: Option<u64>| tokens.unwrap_or_default();
                    let tier = answer.fields.get("tier").map_or_default(word);
                    let (input, output) = (count(input), count(output));
                    let _ = write!(text, "\nTokens: {input} in, {output} out, {tier}\n");
                    is_debate = false;
                }
                _ => {}
            }
        });
        now.folders.let_go(&Dir::Run(run.clone()));
        read
    })??;
    Ok(text)
}
