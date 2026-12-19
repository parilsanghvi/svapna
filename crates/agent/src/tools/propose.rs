//! `propose_project_config` (O7 T): an onboarding run's one ending; the proposal is checked and stored, and nothing is written from it.

use std::collections::HashSet;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};
use svapna_protocol::{
    ConfigProblemKind, MAX_CHECK_NAME_CHARS, MAX_CHECKS, MAX_COMMAND_CHARS, MAX_GLOB_CHARS,
    MAX_GLOBS, MAX_INSTALL_CHARS, ProjectCheck, ProjectConfig, ProjectConfigProposal,
    ProposedCheck,
};

use super::text::{plural, to_u64};
use crate::project_config::new_file_problem;

/// The arguments of `propose_project_config` (T2, T3).
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(
    description = "Proposes how svapna should check work on this project, and ends this run. The user sees the proposal, edits it and decides what to keep; nothing is saved or run from it. Every field is optional: leave out what you found no evidence for. Each command is one line for the shell named in the first note, run from the root of the repository."
)]
pub struct ProposeArgs {
    /// Commands that test the project, such as its test suite.
    #[schemars(length(max = MAX_CHECKS))]
    pub test: Option<Vec<CheckArgs>>,
    /// Other commands that must pass, such as a linter, a type check, a format check or a build.
    #[schemars(length(max = MAX_CHECKS))]
    pub constraint: Option<Vec<CheckArgs>>,
    /// Globs, relative to the root of the repository, for the project's test files.
    #[schemars(length(max = MAX_GLOBS), inner(length(min = 1, max = MAX_GLOB_CHARS)))]
    pub test_files: Option<Vec<String>>,
    /// Globs for the files that configure the checks, such as a test runner's or a linter's config.
    #[schemars(length(max = MAX_GLOBS), inner(length(min = 1, max = MAX_GLOB_CHARS)))]
    pub check_config: Option<Vec<String>>,
    /// Globs for the paths whose changes the user should always look at, such as migrations, sign-in or deployment.
    #[schemars(length(max = MAX_GLOBS), inner(length(min = 1, max = MAX_GLOB_CHARS)))]
    pub critical_paths: Option<Vec<String>>,
    /// The one command that installs the project's dependencies.
    #[schemars(length(min = 1, max = MAX_INSTALL_CHARS))]
    pub install: Option<String>,
    /// Globs for files git ignores that the checks need in a fresh copy of the repository.
    #[schemars(length(max = MAX_GLOBS), inner(length(min = 1, max = MAX_GLOB_CHARS)))]
    pub copy_ignored: Option<Vec<String>>,
}

/// One proposed check.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct CheckArgs {
    /// A short name on one line, used by no other check in either list.
    #[schemars(length(min = 1, max = MAX_CHECK_NAME_CHARS))]
    pub name: String,
    /// The command, on one line.
    #[schemars(length(min = 1, max = MAX_COMMAND_CHARS))]
    pub command: String,
}

const CHECK_LISTS: [&str; 2] = ["test", "constraint"];
const GLOB_LISTS: [&str; 4] = ["testFiles", "checkConfig", "criticalPaths", "copyIgnored"];
const INSTALL: &str = "install";

/// The characters no proposal value may hold (T4); categories Cc, Cf, Zl and Zp are those of Unicode 16.0.
const REFUSED_CHARS: [(u32, u32); 36] = [
    (0x0000, 0x001F),
    (0x007F, 0x009F),
    (0x00A0, 0x00A0),
    (0x00AD, 0x00AD),
    (0x034F, 0x034F),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x115F, 0x1160),
    (0x1680, 0x1680),
    (0x180E, 0x180E),
    (0x2000, 0x200F),
    (0x2028, 0x202F),
    (0x205F, 0x2064),
    (0x2066, 0x206F),
    (0x2800, 0x2800),
    (0x3000, 0x3000),
    (0x3164, 0x3164),
    (0xE000, 0xF8FF),
    (0xFDD0, 0xFDEF),
    (0xFE00, 0xFE0F),
    (0xFEFF, 0xFEFF),
    (0xFFA0, 0xFFA0),
    (0xFFF9, 0xFFFB),
    (0x1_10BD, 0x1_10BD),
    (0x1_10CD, 0x1_10CD),
    (0x1_3430, 0x1_343F),
    (0x1_BCA0, 0x1_BCA3),
    (0x1_D173, 0x1_D17A),
    (0xE_0000, 0xE_007F),
    (0xE_0100, 0xE_01EF),
    (0xF_0000, 0xF_FFFD),
    (0x10_0000, 0x10_FFFD),
];

/// Whether `c` is a control, format, invisible, private-use or noncharacter code point, or a space other than U+0020 (T4).
#[must_use]
pub fn is_refused_char(c: char) -> bool {
    let code = u32::from(c);
    code & 0xFFFE == 0xFFFE
        || REFUSED_CHARS
            .iter()
            .any(|(first, last)| (*first..=*last).contains(&code))
}

/// The problems found so far, each as its argument path and the rule it breaks.
#[derive(Default)]
struct Problems(Vec<String>);

impl Problems {
    fn add(&mut self, at: &str, rule: &str) {
        self.0.push(format!("at {at}: {rule}"));
    }

    /// T4's character rule, which is stricter than O1 C5.
    fn refused_chars(&mut self, at: &str, text: &str) {
        let mut seen = Vec::new();
        for c in text.chars().filter(|c| is_refused_char(*c)) {
            if !seen.contains(&c) {
                seen.push(c);
            }
        }
        if !seen.is_empty() {
            let codes: Vec<String> = seen
                .iter()
                .take(5)
                .map(|c| format!("U+{:04X}", u32::from(*c)))
                .collect();
            self.add(
                at,
                &format!(
                    "holds {}; control, invisible and private-use characters, and spaces other than the plain one, are not allowed",
                    codes.join(", ")
                ),
            );
        }
    }

    /// O1's own validation of a config holding one value.
    fn config(&mut self, at: &str, config: &ProjectConfig, rule: &str) {
        if new_file_problem(config).is_some() {
            self.add(at, rule);
        }
    }

    fn list<'a>(&mut self, args: &'a Map<String, Value>, field: &str, max: usize) -> &'a [Value] {
        let Some(value) = args.get(field) else {
            return &[];
        };
        let at = format!("/{field}");
        let Some(items) = value.as_array() else {
            self.add(&at, "must be a list");
            return &[];
        };
        if items.len() > max {
            self.add(&at, &format!("at most {max} entries"));
            return &[];
        }
        items
    }

    fn checks(
        &mut self,
        args: &Map<String, Value>,
        field: &str,
        names: &mut HashSet<String>,
    ) -> Vec<ProposedCheck> {
        let mut out = Vec::new();
        for (i, item) in self.list(args, field, MAX_CHECKS).iter().enumerate() {
            let at = format!("/{field}/{i}");
            let Some(check) = item.as_object() else {
                self.add(&at, "must be an object with name and command");
                continue;
            };
            for key in check
                .keys()
                .filter(|k| !["name", "command"].contains(&k.as_str()))
            {
                self.add(
                    &format!("{at}/{}", shown_key(key)),
                    "not a field of a check",
                );
            }
            let name = self.text(check, &at, "name");
            let command = self.text(check, &at, "command");
            if let Some(name) = &name {
                let at = format!("{at}/name");
                self.config(
                    &at,
                    &config_of_check(name, "x"),
                    &format!("1 to {MAX_CHECK_NAME_CHARS} characters on one line, with no space at either end"),
                );
                if !names.insert(name.clone()) {
                    self.add(&at, "another check has this name");
                }
            }
            if let Some(command) = &command {
                self.config(
                    &format!("{at}/command"),
                    &config_of_check("x", command),
                    &format!("1 to {MAX_COMMAND_CHARS} characters on one line, not only spaces"),
                );
            }
            if let (Some(name), Some(command)) = (name, command) {
                out.push(ProposedCheck { name, command });
            }
        }
        out
    }

    /// A required string of a check.
    fn text(&mut self, check: &Map<String, Value>, at: &str, key: &str) -> Option<String> {
        let at = format!("{at}/{key}");
        let Some(text) = check.get(key).and_then(Value::as_str) else {
            self.add(&at, "must be a string");
            return None;
        };
        self.refused_chars(&at, text);
        Some(text.to_owned())
    }

    fn globs(&mut self, args: &Map<String, Value>, field: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (i, item) in self.list(args, field, MAX_GLOBS).iter().enumerate() {
            let at = format!("/{field}/{i}");
            let Some(glob) = item.as_str() else {
                self.add(&at, "must be a string");
                continue;
            };
            self.refused_chars(&at, glob);
            self.config(
                &at,
                &ProjectConfig {
                    test_files: vec![glob.to_owned()],
                    ..ProjectConfig::default()
                },
                &format!(
                    "must be a glob of 1 to {MAX_GLOB_CHARS} characters for paths inside the repository, with no `..`, no leading `!`, no drive and no space at either end"
                ),
            );
            out.push(glob.to_owned());
        }
        out
    }

    fn install(&mut self, args: &Map<String, Value>) -> Option<String> {
        let value = args.get(INSTALL)?;
        let at = format!("/{INSTALL}");
        let Some(install) = value.as_str() else {
            self.add(&at, "must be a string; leave it out for none");
            return None;
        };
        self.refused_chars(&at, install);
        let rule = format!(
            "1 to {MAX_INSTALL_CHARS} characters on one line, not only spaces; leave it out for none"
        );
        if install.is_empty() {
            self.add(&at, &rule);
        } else {
            let config = ProjectConfig {
                install: install.to_owned(),
                ..ProjectConfig::default()
            };
            self.config(&at, &config, &rule);
        }
        Some(install.to_owned())
    }
}

/// An argument name the model made up, as an error shows it.
fn shown_key(key: &str) -> String {
    super::text::one_line(key, 80)
}

fn check_of(name: &str, command: &str) -> ProjectCheck {
    ProjectCheck {
        name: name.to_owned(),
        command: command.to_owned(),
        folder: svapna_protocol::DEFAULT_FOLDER.to_owned(),
        timeout_minutes: svapna_protocol::DEFAULT_TIMEOUT_MINUTES,
    }
}

fn config_of_check(name: &str, command: &str) -> ProjectConfig {
    ProjectConfig {
        test: vec![check_of(name, command)],
        ..ProjectConfig::default()
    }
}

/// The proposal as a whole config, every other field at its default.
fn config_of(proposal: &ProjectConfigProposal) -> ProjectConfig {
    let checks =
        |list: &[ProposedCheck]| list.iter().map(|c| check_of(&c.name, &c.command)).collect();
    ProjectConfig {
        test: checks(&proposal.test),
        constraint: checks(&proposal.constraint),
        test_files: proposal.test_files.clone(),
        check_config: proposal.check_config.clone(),
        critical_paths: proposal.critical_paths.clone(),
        install: proposal.install.clone().unwrap_or_default(),
        copy_ignored: proposal.copy_ignored.clone(),
        ..ProjectConfig::default()
    }
}

/// Checks every value again, whatever the schema said (T4), and gives the proposal verbatim (T5).
/// # Errors
/// Every problem, each naming its argument path and rule.
pub fn check(args: &Map<String, Value>) -> Result<ProjectConfigProposal, Vec<String>> {
    let mut problems = Problems::default();
    let known =
        |key: &str| key == INSTALL || CHECK_LISTS.contains(&key) || GLOB_LISTS.contains(&key);
    for key in args.keys().filter(|k| !known(k)) {
        problems.add(&format!("/{}", shown_key(key)), "not a field of this tool");
    }
    let mut names = HashSet::new();
    let [test, constraint] = CHECK_LISTS.map(|field| problems.checks(args, field, &mut names));
    let [test_files, check_config, critical_paths, copy_ignored] =
        GLOB_LISTS.map(|field| problems.globs(args, field));
    let proposal = ProjectConfigProposal {
        test,
        constraint,
        test_files,
        check_config,
        critical_paths,
        install: problems.install(args),
        copy_ignored,
    };
    if problems.0.is_empty()
        && let Some(problem) = new_file_problem(&config_of(&proposal))
    {
        let rule = if problem.kind == ConfigProblemKind::TooLarge {
            "the proposal is too large: written as the project's config file it must be at most 1 MiB"
        } else {
            "the project's config can't hold this proposal"
        };
        problems.add(problem.field.as_deref().unwrap_or("/"), rule);
    }
    if problems.0.is_empty() {
        Ok(proposal)
    } else {
        Err(problems.0)
    }
}

/// The `error` result of a proposal that breaks a rule (R9, T4).
#[must_use]
pub fn refused_text(problems: &[String]) -> String {
    format!(
        "The proposal was not accepted: {}. Fix each of these and call propose_project_config again.",
        problems.join("; ")
    )
}

/// The `ok` result (T7).
pub const ACCEPTED: &str =
    "The proposal is shown to the user, who decides what to keep. This run is over.";

/// The tool line of an accepted proposal: what it proposes, globs counted over all four lists (T7).
#[must_use]
pub fn display(proposal: &ProjectConfigProposal) -> String {
    let globs = [
        &proposal.test_files,
        &proposal.check_config,
        &proposal.critical_paths,
        &proposal.copy_ignored,
    ]
    .iter()
    .map(|list| list.len())
    .sum::<usize>();
    let mut parts: Vec<String> = [
        (proposal.test.len(), "test", "tests"),
        (proposal.constraint.len(), "constraint", "constraints"),
        (globs, "glob", "globs"),
    ]
    .into_iter()
    .filter(|(n, _, _)| *n > 0)
    .map(|(n, one, many)| plural(to_u64(n), one, many))
    .collect();
    if proposal.install.is_some() {
        parts.push("an install command".to_owned());
    }
    if parts.is_empty() {
        "proposed nothing".to_owned()
    } else {
        format!("proposed {}", parts.join(", "))
    }
}
