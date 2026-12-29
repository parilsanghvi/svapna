//! A memory node's file: a TOML header between `+++` lines, then a Markdown body, in one canonical form (M1 F).

use std::fmt::Write as _;
use std::time::SystemTime;

use svapna_store::{ChatId, ProjectId};

use crate::error::{Limit, MemoryError};
use crate::header::{
    Date, Fields, Format, Header, Timestamp, first_difference, is_newer, list, quoted, scan,
};
use crate::ids::{Hash, NodeId};
use crate::layout::{MemoryPath, PathKind, ScopeKind};

/// The most a node or tombstone file may hold (F1, E5).
pub const MAX_FILE: usize = 64 * 1024;

const FENCE: &str = "+++\n";

words! {
    /// What a node is about (F4, Q5).
    Kind {
        /// It groups other nodes.
        Index = "index",
        /// How the user likes to work.
        UserPreference = "userPreference",
        /// How things are done in a project.
        ProjectConvention = "projectConvention",
        /// Where something is in a project.
        ProjectPointer = "projectPointer",
        /// How the user works (V2.5 D3 FM2).
        Behavior = "behavior",
        /// Something the agent got wrong (V2.5 D3 FM2).
        AiFailure = "aiFailure",
    }
}

words! {
    /// How a node relates to one it links (Q7).
    Rel {
        /// The target appears as an entry when this node is opened.
        Open = "open",
        /// The two may contradict each other.
        Conflicts = "conflicts",
    }
}

words! {
    /// Where a piece of evidence came from (F5).
    Source {
        /// The user typed it.
        UserTyped = "userTyped",
        /// The user pasted it.
        UserPasted = "userPasted",
        /// A file in the project.
        Repo = "repo",
        /// A tool's output.
        ToolOutput = "toolOutput",
        /// The user's short answer to the agent (V2.5 D3 FM3).
        UserReply = "userReply",
        /// Something svapna recorded (V2.5 D3 FM3).
        HarnessFact = "harnessFact",
    }
}

/// A link to another node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The node it points at.
    pub to: NodeId,
    /// How the two relate.
    pub rel: Rel,
}

/// A place in the project's code; only its types are checked here (F6).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CodeRef {
    /// Relative to the project's root, `/` separated.
    pub path: String,
    /// A name inside the file.
    pub symbol: Option<String>,
    /// Absent for a ref made on a detached HEAD.
    pub branch: Option<String>,
    /// The commit it was true at.
    pub commit: String,
}

/// What a learning rests on (F5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    /// The day it was seen.
    pub date: Date,
    /// A hash of the text it came from.
    pub hash: Hash,
    /// Where it came from.
    pub source: Source,
    /// The project it was seen in.
    pub project: ProjectId,
    /// A short quote.
    pub snippet: String,
    /// What the agent had asked; only and always on a `userReply` (V2.5 D3 FM3).
    pub question: Option<String>,
}

impl Evidence {
    /// The hash of the words of one span of a message; it holds nothing of them (V2.5 D3 FM3).
    #[must_use]
    pub fn hash_of_words(chat: &ChatId, seq: u64, span: usize) -> Hash {
        Hash::of(&[format!("{}:{seq}:{span}", chat.as_str()).as_bytes()])
    }

    /// The hash of what svapna recorded of a task (V2.5 D3 FM3).
    #[must_use]
    pub fn hash_of_fact(chat: &ChatId, task: &str) -> Hash {
        Hash::of(&[format!("{}:{task}:fact", chat.as_str()).as_bytes()])
    }

    /// The hash of an item of a project's preferences box (V2.5 D3 FM3).
    #[must_use]
    pub fn hash_of_item(project: &ProjectId, item: &str) -> Hash {
        Hash::of(&[format!("{}:preferences:{item}", project.as_str()).as_bytes()])
    }

    fn is_new(&self) -> bool {
        matches!(self.source, Source::UserReply | Source::HarnessFact)
    }
}

/// Who wrote a node; only a dream names its model and logic (F4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Author {
    /// The user.
    User,
    /// A dream.
    Dream {
        /// The model it ran on; an index with `holds` has none, since its text is fixed (V2.5 D3 FM5).
        model: Option<String>,
        /// The version of its logic.
        dream_logic: String,
    },
}

/// One node's values (F4, F5, F8).
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "each is a key of the file")]
pub struct NodeFile {
    /// Its version; every later writer keeps it (V2.5 D3 FM1).
    pub format: Format,
    /// Its id, the same as its file name's.
    pub id: NodeId,
    /// Its title.
    pub title: String,
    /// What it is about.
    pub kind: Kind,
    /// The kind of scope it says it is in.
    pub scope: ScopeKind,
    /// One line on what it holds.
    pub summary: String,
    /// When an agent should open it.
    pub open_when: String,
    /// The nodes it links, in order.
    pub links: Vec<Link>,
    /// The code it points at, in order.
    pub code_refs: Vec<CodeRef>,
    /// The user asked that it is not forgotten.
    pub pinned: bool,
    /// A dream may not rewrite its text.
    pub protected: bool,
    /// Reserved; V2.4 never sets it.
    pub immune: bool,
    /// The user said it outright as a standing rule (V2.5 D3 FM4).
    pub stated: bool,
    /// The kind a dream's index collects (V2.5 D3 FM4).
    pub holds: Option<Kind>,
    /// Who wrote it.
    pub author: Author,
    /// When it was first written.
    pub created: Timestamp,
    /// When it last changed.
    pub updated: Timestamp,
    /// What it rests on, in order.
    pub evidence: Vec<Evidence>,
    /// The Markdown body, empty or ending in one LF.
    pub body: String,
}

impl NodeFile {
    /// Parses the file at `path`, accepting only the form [`NodeFile::to_bytes`] writes (F2, F9).
    /// # Errors
    /// [`MemoryError::InvalidPath`] for a tombstone's path, `TooLarge`, `NewerFormat` or `NotCanonical`.
    pub fn parse(path: &MemoryPath, bytes: &[u8]) -> Result<Self, MemoryError> {
        if path.kind() == PathKind::Tombstone {
            return Err(invalid_path(path));
        }
        parse_canonical(path, bytes, Self::read, Self::render, |node| {
            node.fits(path)
        })
    }

    /// The file's exact bytes.
    /// # Errors
    /// `NotCanonical` for an id that isn't the path's, a body F8 refuses or a root's values that F10 refuses, or `TooLarge`.
    pub fn to_bytes(&self, path: &MemoryPath) -> Result<Vec<u8>, MemoryError> {
        if path.kind() == PathKind::Tombstone {
            return Err(invalid_path(path));
        }
        write_canonical(path, self.fits(path), self.render())
    }

    /// The nodes it links this way, in order.
    pub fn targets(&self, rel: Rel) -> impl Iterator<Item = &NodeId> {
        let links = self.links.iter().filter(move |link| link.rel == rel);
        links.map(|link| &link.to)
    }

    /// F3's and F10's rules on the id and a root's values, and F8's on the body.
    pub(crate) fn fits(&self, path: &MemoryPath) -> bool {
        let root_ok = path.kind() != PathKind::Root || *self == self.as_root(path.scope().kind());
        self.id == *path.id() && body_ok(&self.body) && root_ok && self.fits_format()
    }

    /// FM1 to FM5: the version its values need or allow, and which keys go together.
    fn fits_format(&self) -> bool {
        let new_kind = matches!(self.kind, Kind::Behavior | Kind::AiFailure);
        let new_key = self.stated || self.holds.is_some();
        let needs_two = new_kind || new_key || self.evidence.iter().any(Evidence::is_new);
        let version_ok = match self.format {
            Format::One => !needs_two,
            Format::Two => needs_two || !self.evidence.is_empty(),
        };
        let asked = |item: &Evidence| (item.source == Source::UserReply) == item.question.is_some();
        let model_ok = match &self.author {
            Author::User => true,
            Author::Dream { model, .. } => model.is_some() != self.holds.is_some(),
        };
        let holds_ok = self
            .holds
            .is_none_or(|kind| kind != Kind::Index && self.evidence.is_empty());
        version_ok && self.evidence.iter().all(asked) && model_ok && holds_ok
    }

    /// The root of this scope with this node's links and times (F10).
    fn as_root(&self, scope: ScopeKind) -> Self {
        Self {
            links: self.links.clone(),
            created: self.created.clone(),
            ..Self::root(scope, self.updated.clone())
        }
    }

    /// A scope's first root, with no links yet (F10).
    #[must_use]
    pub fn root(scope: ScopeKind, at: Timestamp) -> Self {
        let (title, summary) = match scope {
            ScopeKind::User => ("User memory", "What svapna remembers about you."),
            ScopeKind::Project => (
                "Project memory",
                "What svapna remembers about this project.",
            ),
        };
        Self {
            format: Format::One,
            id: NodeId::root(),
            title: title.to_owned(),
            kind: Kind::Index,
            scope,
            summary: summary.to_owned(),
            open_when: "Always in context.".to_owned(),
            links: Vec::new(),
            code_refs: Vec::new(),
            pinned: false,
            protected: false,
            immune: false,
            stated: false,
            holds: None,
            author: Author::User,
            created: at.clone(),
            updated: at,
            evidence: Vec::new(),
            body: String::new(),
        }
    }

    fn read(text: &str) -> Option<Self> {
        let rest = text.strip_prefix(FENCE)?;
        let (header, body) = match rest.strip_prefix(FENCE) {
            Some(body) => ("", body),
            None => rest.split_once("\n+++\n")?,
        };
        let Header {
            mut fields,
            evidence,
        } = scan(header)?;
        let node = Self {
            format: fields.version()?,
            id: NodeId::parse(&fields.text("id")?)?,
            title: fields.text("title")?,
            kind: Kind::parse(&fields.text("kind")?)?,
            scope: ScopeKind::parse(&fields.text("scope")?)?,
            summary: fields.text("summary")?,
            open_when: fields.text("openWhen")?,
            links: fields.tables("links", read_link)?,
            code_refs: fields.tables("codeRefs", read_code_ref)?,
            pinned: fields.flag("pinned")?,
            protected: fields.flag("protected")?,
            immune: fields.flag("immune")?,
            stated: fields.flag("stated").unwrap_or_default(),
            holds: match fields.text("holds") {
                Some(kind) => Some(Kind::parse(&kind)?),
                None => None,
            },
            author: read_author(&mut fields)?,
            created: Timestamp::parse(&fields.text("created")?)?,
            updated: Timestamp::parse(&fields.text("updated")?)?,
            evidence: evidence
                .into_iter()
                .map(read_evidence)
                .collect::<Option<_>>()?,
            body: body.to_owned(),
        };
        fields.done()?;
        Some(node)
    }

    fn render(&self) -> String {
        let mut out = String::from(FENCE);
        let mut line = |key: &str, value: &str| {
            let _ = writeln!(out, "{key} = {value}");
        };
        line("v", self.format.as_str());
        line("id", &quoted(self.id.as_str()));
        line("title", &quoted(&self.title));
        line("kind", &quoted(self.kind.as_str()));
        line("scope", &quoted(self.scope.as_str()));
        line("summary", &quoted(&self.summary));
        line("openWhen", &quoted(&self.open_when));
        line("links", &list(self.links.iter().map(render_link)));
        line(
            "codeRefs",
            &list(self.code_refs.iter().map(render_code_ref)),
        );
        for (key, flag) in [
            ("pinned", self.pinned),
            ("protected", self.protected),
            ("immune", self.immune),
        ] {
            line(key, if flag { "true" } else { "false" });
        }
        if self.stated {
            line("stated", "true");
        }
        if let Some(kind) = self.holds {
            line("holds", &quoted(kind.as_str()));
        }
        match &self.author {
            Author::User => line("author", "\"user\""),
            Author::Dream { model, dream_logic } => {
                line("author", "\"dream\"");
                if let Some(model) = model {
                    line("model", &quoted(model));
                }
                line("dreamLogic", &quoted(dream_logic));
            }
        }
        line("created", &quoted(self.created.as_str()));
        line("updated", &quoted(self.updated.as_str()));
        for item in &self.evidence {
            let _ = write!(
                out,
                "[[evidence]]\ndate = {}\nhash = {}\nsource = {}\nproject = {}\nsnippet = {}\n",
                quoted(item.date.as_str()),
                quoted(&item.hash.to_string()),
                quoted(item.source.as_str()),
                quoted(item.project.as_str()),
                quoted(&item.snippet),
            );
            if let Some(question) = &item.question {
                let _ = writeln!(out, "question = {}", quoted(question));
            }
        }
        out.push_str(FENCE);
        out.push_str(&self.body);
        out
    }
}

/// The bytes of a scope's first `root.md`, written at `at` (F10).
#[must_use]
pub fn new_root(scope: ScopeKind, at: SystemTime) -> Vec<u8> {
    NodeFile::root(scope, Timestamp::at(at))
        .render()
        .into_bytes()
}

/// F8's rules on a body.
fn body_ok(body: &str) -> bool {
    let one_end = body.ends_with('\n') && !body.ends_with("\n\n");
    body.is_empty() || (one_end && !body.contains('\r') && !body.starts_with(FENCE))
}

fn read_link(mut fields: Fields) -> Option<Link> {
    let link = Link {
        to: NodeId::parse(&fields.text("to")?)?,
        rel: Rel::parse(&fields.text("rel")?)?,
    };
    fields.done().map(|()| link)
}

fn render_link(link: &Link) -> String {
    format!(
        "{{ to = {}, rel = {} }}",
        quoted(link.to.as_str()),
        quoted(link.rel.as_str())
    )
}

fn read_code_ref(mut fields: Fields) -> Option<CodeRef> {
    let code_ref = CodeRef {
        path: fields.text("path")?,
        symbol: fields.text("symbol"),
        branch: fields.text("branch"),
        commit: fields.text("commit")?,
    };
    fields.done().map(|()| code_ref)
}

fn render_code_ref(code_ref: &CodeRef) -> String {
    let mut out = format!("{{ path = {}", quoted(&code_ref.path));
    for (key, value) in [("symbol", &code_ref.symbol), ("branch", &code_ref.branch)] {
        if let Some(value) = value {
            let _ = write!(out, ", {key} = {}", quoted(value));
        }
    }
    let _ = write!(out, ", commit = {} }}", quoted(&code_ref.commit));
    out
}

fn read_author(fields: &mut Fields) -> Option<Author> {
    match fields.text("author")?.as_str() {
        "user" => Some(Author::User),
        "dream" => Some(Author::Dream {
            model: fields.text("model"),
            dream_logic: fields.text("dreamLogic")?,
        }),
        _ => None,
    }
}

fn read_evidence(mut fields: Fields) -> Option<Evidence> {
    let evidence = Evidence {
        date: Date::parse(&fields.text("date")?)?,
        hash: Hash::parse(&fields.text("hash")?)?,
        source: Source::parse(&fields.text("source")?)?,
        project: ProjectId::parse(&fields.text("project")?).ok()?,
        snippet: fields.text("snippet")?,
        question: fields.text("question"),
    };
    fields.done().map(|()| evidence)
}

fn invalid_path(path: &MemoryPath) -> MemoryError {
    MemoryError::InvalidPath {
        path: path.to_string(),
    }
}

/// F1's and F2's order for any memory file: the size, the version, the parse, the canonical form, then its own rules.
pub(crate) fn parse_canonical<T>(
    path: &MemoryPath,
    bytes: &[u8],
    read: impl Fn(&str) -> Option<T>,
    render: impl Fn(&T) -> String,
    fits: impl Fn(&T) -> bool,
) -> Result<T, MemoryError> {
    let refused = |offset| MemoryError::NotCanonical {
        path: path.to_string(),
        offset,
    };
    if bytes.len() > MAX_FILE {
        return Err(too_large(path));
    }
    if is_newer(bytes) {
        return Err(MemoryError::NewerFormat {
            path: path.to_string(),
        });
    }
    let parsed = std::str::from_utf8(bytes)
        .ok()
        .and_then(read)
        .ok_or_else(|| refused(None))?;
    if let Some(offset) = first_difference(bytes, render(&parsed).as_bytes()) {
        return Err(refused(Some(offset)));
    }
    if fits(&parsed) {
        Ok(parsed)
    } else {
        Err(refused(None))
    }
}

pub(crate) fn write_canonical(
    path: &MemoryPath,
    fits: bool,
    text: String,
) -> Result<Vec<u8>, MemoryError> {
    if !fits {
        return Err(MemoryError::NotCanonical {
            path: path.to_string(),
            offset: None,
        });
    }
    if text.len() > MAX_FILE {
        return Err(too_large(path));
    }
    Ok(text.into_bytes())
}

fn too_large(path: &MemoryPath) -> MemoryError {
    MemoryError::TooLarge {
        path: path.to_string(),
        what: Limit::File,
    }
}
