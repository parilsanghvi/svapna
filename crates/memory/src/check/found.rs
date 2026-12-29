//! The problems of one check, in their order and at most 100 of them (M2 CK2).

use std::borrow::Cow;

use crate::check::{Detail, Problem};
use crate::layout::MemoryPath;

/// The most problems one check returns.
const MAX_PROBLEMS: usize = 100;
/// How many are held before the ones past the first 100 are dropped, so a hostile tree can't fill memory.
const MAX_HELD: usize = 4096;

/// The rules in the spec's order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Rule {
    UniqueIds,
    LinkTargets,
    LinkForm,
    RootLinks,
    Orphans,
    UniqueTitles,
    RootKept,
    IdsKept,
    Tombstones,
    FieldSizes,
    NodeCounts,
    NotEmpty,
    ScopeCounts,
    OpenOutput,
    RootSize,
    Text,
    Folder,
    EvidenceHome,
    UserScope,
    DreamEvidence,
    EvidenceKind,
    Stated,
    Holds,
    Reserved,
    Secrets,
    RefsAllowed,
    RefPath,
    RefCommit,
    SameRef,
    RefFound,
    DreamText,
    DreamKept,
    DreamOwn,
}

/// A problem before its node's title is put in.
pub(super) struct Finding<'a> {
    rule: Rule,
    code: &'static str,
    path: Cow<'a, str>,
    field: Option<&'static str>,
    index: Option<usize>,
    detail: Detail,
}

impl<'a> Finding<'a> {
    pub(super) fn new(rule: Rule, code: &'static str, file: &'a MemoryPath) -> Self {
        Self::at(rule, code, Cow::Borrowed(file.as_str()))
    }

    pub(super) fn at(rule: Rule, code: &'static str, path: Cow<'a, str>) -> Self {
        Self {
            rule,
            code,
            path,
            field: None,
            index: None,
            detail: Detail::None,
        }
    }

    pub(super) fn field(self, field: &'static str) -> Self {
        Self {
            field: Some(field),
            ..self
        }
    }

    pub(super) fn index(self, index: impl Into<Option<usize>>) -> Self {
        Self {
            index: index.into(),
            ..self
        }
    }

    pub(super) fn detail(self, detail: Detail) -> Self {
        Self { detail, ..self }
    }
}

/// Within one file and rule, problems keep the order they were added in.
#[derive(Default)]
pub(super) struct Found<'a> {
    first: Vec<Finding<'a>>,
    more: usize,
}

impl<'a> Found<'a> {
    pub(super) fn add(&mut self, finding: Finding<'a>) {
        self.first.push(finding);
        if self.first.len() == MAX_HELD {
            self.cut();
        }
    }

    fn cut(&mut self) {
        self.first
            .sort_by(|a, b| a.path.cmp(&b.path).then(a.rule.cmp(&b.rule)));
        self.more += self.first.len().saturating_sub(MAX_PROBLEMS);
        self.first.truncate(MAX_PROBLEMS);
    }

    pub(super) fn finish(mut self, title: impl Fn(&MemoryPath) -> Option<String>) -> Vec<Problem> {
        self.cut();
        let mut problems: Vec<_> = self
            .first
            .into_iter()
            .map(|finding| Problem {
                // LK1 covers files no other rule reads, so it never gives a title.
                title: MemoryPath::find(&finding.path)
                    .filter(|_| finding.rule != Rule::UniqueIds)
                    .and_then(|path| title(&path)),
                field: finding.field,
                index: finding.index,
                detail: finding.detail,
                ..Problem::new(finding.code, finding.path)
            })
            .collect();
        if self.more > 0 {
            problems.push(Problem {
                detail: Detail::More(self.more),
                ..Problem::new("moreProblems", "")
            });
        }
        problems
    }
}
