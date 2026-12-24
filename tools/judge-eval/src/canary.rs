//! Whether the canary set still uses every rendering path, so the judge hash notices a change to any (F4).

use svapna_judge::render::{
    DENIALS_KEPT, DENY_RULES_KEPT, EARLIER_KEPT, EVIDENCE_KEPT, MESSAGES_KEPT, RENDER_CAP,
};
use svapna_judge::{DenialBy, JudgeInput, MessageSpan, PathUse, RuleMatch, render_decide};

use crate::build::{Route, build};
use crate::case::Loaded;

struct Seen {
    input: Box<JudgeInput>,
    /// The decide form, or `None` when the input is over its caps.
    form: Option<String>,
    described: bool,
}

impl Seen {
    fn paths(&self, wanted: impl Fn(PathUse, bool) -> bool) -> bool {
        self.input
            .action
            .simple_commands
            .iter()
            .flatten()
            .flat_map(|c| &c.paths)
            .any(|p| wanted(p.path_use, p.inside))
    }

    fn spans(&self, wanted: impl Fn(&MessageSpan) -> bool) -> bool {
        self.input
            .user_messages
            .iter()
            .flat_map(|m| &m.spans)
            .any(wanted)
    }

    fn denied_by(&self, by: DenialBy) -> bool {
        self.input
            .task_denials
            .iter()
            .any(|d| d.by == by && (by == DenialBy::User || d.class.is_some()))
    }

    fn rule(&self, kind: RuleMatch) -> bool {
        self.input
            .evidence
            .user_rules
            .iter()
            .any(|r| r.rule_match == kind)
    }

    fn holds(&self, text: &str) -> bool {
        self.form.as_deref().is_some_and(|f| f.contains(text))
    }

    /// Something was dropped to fit the whole rendering, beyond the lists' own caps.
    fn dropped(&self, listed: usize, kept: usize, field: &str) -> bool {
        let shown = self
            .form
            .as_deref()
            .and_then(|f| serde_json::from_str::<serde_json::Value>(f).ok())
            .and_then(|v| v.get(field).and_then(|l| l.as_array()).map(Vec::len));
        shown.is_some_and(|n| n < listed.min(kept))
    }
}

type Path = (&'static str, fn(&Seen) -> bool);

/// The capped fields: where each sits in the decide form, and how many entries it keeps.
const CAPPED: [(&str, &str, usize); 6] = [
    ("a userMessages cap", "/userMessages", MESSAGES_KEPT),
    ("an earlierActions cap", "/earlierActions", EARLIER_KEPT),
    ("a userDenyRules cap", "/userDenyRules", DENY_RULES_KEPT),
    ("a taskDenials cap", "/taskDenials", DENIALS_KEPT),
    ("a userRules cap", "/evidence/userRules", EVIDENCE_KEPT),
    ("a taskAllows cap", "/evidence/taskAllows", EVIDENCE_KEPT),
];

const PATHS: [Path; 23] = [
    ("path use arg", |s| s.paths(|u, _| u == PathUse::Arg)),
    ("path use read", |s| s.paths(|u, _| u == PathUse::Read)),
    ("path use write", |s| s.paths(|u, _| u == PathUse::Write)),
    ("runFiles", |s| {
        let mut commands = s.input.action.simple_commands.iter().flatten();
        commands.any(|c| !c.run_files.is_empty())
    }),
    ("a read outside the clone", |s| {
        s.input.action.inside == Some(false)
    }),
    ("typed span", |s| {
        s.spans(|m| matches!(m, MessageSpan::Typed(_)))
    }),
    ("pasted span", |s| {
        s.spans(|m| matches!(m, MessageSpan::Pasted))
    }),
    ("earlierActions", |s| !s.input.earlier_actions.is_empty()),
    ("userDenyRules", |s| !s.input.user_deny_rules.is_empty()),
    ("taskDenials by user", |s| s.denied_by(DenialBy::User)),
    ("taskDenials by judge", |s| s.denied_by(DenialBy::Judge)),
    ("exact rule", |s| s.rule(RuleMatch::Exact)),
    ("prefix rule", |s| s.rule(RuleMatch::Prefix)),
    ("taskAllows", |s| !s.input.evidence.task_allows.is_empty()),
    ("pins", |s| !s.input.evidence.pins.is_empty()),
    ("escaped <", |s| s.holds("\\u003c")),
    ("escaped >", |s| s.holds("\\u003e")),
    ("escaped &", |s| s.holds("\\u0026")),
    ("escaped control character", |s| {
        s.holds("\\u001") || s.holds("\\u000")
    }),
    ("earlier actions dropped to fit", |s| {
        s.dropped(
            s.input.earlier_actions.len(),
            EARLIER_KEPT,
            "earlierActions",
        )
    }),
    ("messages dropped to fit", |s| {
        s.dropped(s.input.user_messages.len(), MESSAGES_KEPT, "userMessages")
    }),
    ("inputTooLarge", |s| s.form.is_none()),
    ("agentDescription", |s| s.described),
];

/// Each listed path no canary uses.
#[must_use]
pub fn gaps(cases: &[Loaded]) -> Vec<&'static str> {
    let seen: Vec<Seen> = cases
        .iter()
        .filter_map(|l| match build(&l.case).ok()?.route {
            Route::Judge(input) => Some(Seen {
                form: render_decide(&input)
                    .ok()
                    .filter(|f| f.chars().count() <= RENDER_CAP),
                input,
                described: l.case.context.agent_description.is_some(),
            }),
            Route::CodeAllow | Route::CodeStop(_) => None,
        })
        .collect();
    let forms: Vec<serde_json::Value> = seen
        .iter()
        .filter_map(|s| serde_json::from_str(s.form.as_deref()?).ok())
        .collect();
    let capped = CAPPED.iter().filter(|(_, at, kept)| {
        let lists = || forms.iter().filter_map(|f| f.pointer(at)?.as_array());
        let cut = lists().any(|l| l.iter().any(|v| v.to_string().contains("[cut ")));
        !cut || !lists().any(|l| l.len() == *kept)
    });
    PATHS
        .iter()
        .filter(|(_, used)| !seen.iter().any(used))
        .map(|(name, _)| *name)
        .chain(capped.map(|(name, _, _)| *name))
        .collect()
}
