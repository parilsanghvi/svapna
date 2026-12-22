//! The rules one file decides alone: sizes, text, scope, link form and code ref form (M2 LK3, LK4, SZ1 to SZ3, TX, SC, SE, CR).

use std::borrow::Cow;
use std::collections::HashSet;

use crate::check::found::{Finding, Found, Rule};
use crate::check::refs::{MAX_BRANCH, MAX_PATH, MAX_SYMBOL, branch_ok, commit_ok, path_ok};
use crate::check::secrets::Secrets;
use crate::check::{Detail, Record};
use crate::layout::{MemoryPath, PathKind, Scope};
use crate::node::{Author, NodeFile, Rel};
use crate::text::{TextKind, check_text};
use crate::tombstone::Tombstone;

const MAX_BODY: usize = 3_000;
const MAX_OPENS: usize = 20;
const MAX_CONFLICTS: usize = 10;
const MAX_EVIDENCE: usize = 5;
pub(super) const MAX_REFS: usize = 10;

/// How a string is checked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    /// One line of at most this many characters that must say something (SZ1, SZ3).
    Said(usize),
    /// The same, with a rule of its own for an empty one.
    Named(usize),
    Body,
    /// A strict form M1 or CR3 checks; only searched for secrets.
    Fixed,
}

/// One string of a file, under its key in the header.
struct Piece<'a> {
    field: &'static str,
    index: Option<usize>,
    class: Class,
    text: Cow<'a, str>,
}

fn piece<'a>(field: &'static str, class: Class, text: impl Into<Cow<'a, str>>) -> Piece<'a> {
    Piece {
        field,
        index: None,
        class,
        text: text.into(),
    }
}

/// A file's strings in the header's key order, the body last (CK2, SE3).
fn pieces(record: &Record) -> Vec<Piece<'_>> {
    match record {
        Record::Node(node) => of_node(node),
        Record::Tombstone(tombstone) => of_tombstone(tombstone),
    }
}

fn of_node(node: &NodeFile) -> Vec<Piece<'_>> {
    let mut all = vec![
        piece("title", Class::Said(80), &node.title),
        piece("summary", Class::Said(200), &node.summary),
        piece("openWhen", Class::Said(160), &node.open_when),
    ];
    for (n, code_ref) in node.code_refs.iter().enumerate() {
        let symbol = code_ref.symbol.as_ref();
        let branch = code_ref.branch.as_ref();
        let of_ref = [
            Some(piece("path", Class::Named(MAX_PATH), &code_ref.path)),
            symbol.map(|symbol| piece("symbol", Class::Said(MAX_SYMBOL), symbol)),
            branch.map(|branch| piece("branch", Class::Named(MAX_BRANCH), branch)),
            Some(piece("commit", Class::Fixed, &code_ref.commit)),
        ];
        all.extend(at(n, of_ref.into_iter().flatten()));
    }
    if let Author::Dream { model, dream_logic } = &node.author {
        all.push(piece("model", Class::Said(80), model));
        all.push(piece("dreamLogic", Class::Said(80), dream_logic));
    }
    for (n, item) in node.evidence.iter().enumerate() {
        let of_item = [
            piece("hash", Class::Fixed, item.hash.to_string()),
            piece("project", Class::Fixed, item.project.as_str()),
            piece("snippet", Class::Said(300), &item.snippet),
        ];
        all.extend(at(n, of_item));
    }
    all.push(piece("body", Class::Body, &node.body));
    all
}

fn of_tombstone(tombstone: &Tombstone) -> Vec<Piece<'_>> {
    let mut all = vec![
        piece("title", Class::Said(80), &tombstone.title),
        piece("digest", Class::Fixed, tombstone.digest.to_string()),
    ];
    for (n, hash) in tombstone.evidence.iter().enumerate() {
        all.extend(at(n, [piece("evidence", Class::Fixed, hash.to_string())]));
    }
    all
}

fn at<'a>(
    n: usize,
    pieces: impl IntoIterator<Item = Piece<'a>>,
) -> impl Iterator<Item = Piece<'a>> {
    pieces.into_iter().map(move |piece| Piece {
        index: Some(n),
        ..piece
    })
}

/// Every rule here but SE; `secret_refs` are the new refs that name a secret file (CR2).
pub(super) fn check<'a>(
    found: &mut Found<'a>,
    path: &'a MemoryPath,
    record: &Record,
    secret_refs: &[usize],
) {
    for piece in pieces(record) {
        check_piece(found, path, &piece);
    }
    match record {
        Record::Node(node) => {
            check_links(found, path, node);
            check_counts(found, path, node);
            check_scope(found, path, node);
            check_refs(found, path, node, secret_refs);
        }
        Record::Tombstone(tombstone) => {
            check_count(
                found,
                path,
                "evidence",
                tombstone.evidence.len(),
                MAX_EVIDENCE,
            );
        }
    }
}

/// SE: `known_project` says whether an id is already a folder's name in the tree (TQ22).
pub(super) fn check_secrets<'a>(
    found: &mut Found<'a>,
    path: &'a MemoryPath,
    record: &Record,
    secrets: &Secrets<'_>,
    known_project: impl Fn(&str) -> bool,
) {
    for piece in pieces(record) {
        if piece.field == "project" && known_project(&piece.text) {
            continue;
        }
        for name in secrets.names_in(&piece.text) {
            found.add(
                Finding::new(Rule::Secrets, "secret", path)
                    .field(piece.field)
                    .index(piece.index)
                    .detail(Detail::Secret(name.to_owned())),
            );
        }
    }
}

fn check_piece<'a>(found: &mut Found<'a>, path: &'a MemoryPath, piece: &Piece<'_>) {
    let mut add = |rule, code, detail| {
        found.add(
            Finding::new(rule, code, path)
                .field(piece.field)
                .index(piece.index)
                .detail(detail),
        );
    };
    let text = &*piece.text;
    let (limit, actual, kind) = match piece.class {
        Class::Fixed => return,
        Class::Body => (MAX_BODY, text.len(), TextKind::Body),
        Class::Said(limit) | Class::Named(limit) => (limit, text.chars().count(), TextKind::Line),
    };
    if actual > limit {
        add(Rule::FieldSizes, "tooLong", Detail::Size { limit, actual });
    }
    if matches!(piece.class, Class::Said(_)) && text.trim().is_empty() {
        add(Rule::NotEmpty, "empty", Detail::None);
    }
    if let Err(bad) = check_text(text, kind) {
        add(Rule::Text, "badCharacter", Detail::Character(bad));
    }
}

fn check_links<'a>(found: &mut Found<'a>, path: &'a MemoryPath, node: &NodeFile) {
    let is_root = path.kind() == PathKind::Root;
    let mut seen = HashSet::new();
    for (n, link) in node.links.iter().enumerate() {
        let mut add = |rule, code| {
            let detail = Detail::Target(link.to.clone());
            found.add(Finding::new(rule, code, path).index(n).detail(detail));
        };
        if link.to == node.id && !is_root {
            add(Rule::LinkForm, "selfLink");
        }
        if !seen.insert((&link.to, link.rel)) {
            add(Rule::LinkForm, "duplicateLink");
        }
        if is_root && link.rel != Rel::Open {
            add(Rule::RootLinks, "rootLinkKind");
        }
    }
}

fn check_counts<'a>(found: &mut Found<'a>, path: &'a MemoryPath, node: &NodeFile) {
    for (what, actual, limit) in [
        ("open", node.targets(Rel::Open).count(), MAX_OPENS),
        (
            "conflicts",
            node.targets(Rel::Conflicts).count(),
            MAX_CONFLICTS,
        ),
        ("codeRefs", node.code_refs.len(), MAX_REFS),
        ("evidence", node.evidence.len(), MAX_EVIDENCE),
    ] {
        check_count(found, path, what, actual, limit);
    }
}

fn check_count<'a>(
    found: &mut Found<'a>,
    path: &'a MemoryPath,
    what: &'static str,
    actual: usize,
    limit: usize,
) {
    if actual > limit {
        let detail = Detail::TooMany {
            what,
            limit,
            actual,
        };
        found.add(Finding::new(Rule::NodeCounts, "tooMany", path).detail(detail));
    }
}

fn check_scope<'a>(found: &mut Found<'a>, path: &'a MemoryPath, node: &NodeFile) {
    if node.scope != path.scope().kind() {
        found.add(Finding::new(Rule::Folder, "wrongScope", path));
    }
    let by_dream = matches!(node.author, Author::Dream { .. });
    match path.scope() {
        Scope::Project(home) => {
            for (n, item) in node.evidence.iter().enumerate() {
                if item.project != *home {
                    let foreign = Finding::new(Rule::EvidenceHome, "foreignEvidence", path);
                    found.add(foreign.index(n));
                }
            }
        }
        Scope::User if by_dream => {
            found.add(Finding::new(Rule::UserScope, "userScopeNeedsUser", path));
        }
        Scope::User => {}
    }
    if by_dream && node.evidence.is_empty() {
        found.add(Finding::new(Rule::DreamEvidence, "evidenceMissing", path));
    }
    if node.immune {
        found.add(Finding::new(Rule::Reserved, "reservedField", path).field("immune"));
    }
}

fn check_refs<'a>(
    found: &mut Found<'a>,
    path: &'a MemoryPath,
    node: &NodeFile,
    secret_refs: &[usize],
) {
    if *path.scope() == Scope::User && !node.code_refs.is_empty() {
        found.add(Finding::new(Rule::RefsAllowed, "codeRefOnUserNode", path));
    }
    let mut seen = HashSet::new();
    for (n, code_ref) in node.code_refs.iter().enumerate() {
        let mut add = |rule, code, field| {
            found.add(Finding::new(rule, code, path).field(field).index(n));
        };
        if !path_ok(&code_ref.path) {
            add(Rule::RefPath, "badRefPath", "path");
        }
        if secret_refs.contains(&n) {
            add(Rule::RefPath, "secretRefPath", "path");
        }
        if code_ref.branch.as_deref().is_some_and(|b| !branch_ok(b)) {
            add(Rule::RefCommit, "badRefBranch", "branch");
        }
        if !commit_ok(&code_ref.commit) {
            add(Rule::RefCommit, "badRefCommit", "commit");
        }
        if !seen.insert(code_ref) {
            found.add(Finding::new(Rule::SameRef, "duplicateRef", path).index(n));
        }
    }
}
