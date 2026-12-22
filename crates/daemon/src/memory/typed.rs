//! The text the user types, as memory stores it (M4 NT, WT4).

use svapna_memory::{CodeRef, Kind, Link};

/// What starts and ends a file's header.
const FENCE: &str = "+++\n";
const SOFT_HYPHEN: char = '\u{AD}';

/// What the user typed for one memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// Its title.
    pub title: String,
    /// What it is about.
    pub kind: Kind,
    /// One line on what it holds.
    pub summary: String,
    /// When an agent should open it.
    pub open_when: String,
    /// All its links, in order.
    pub links: Vec<Link>,
    /// All its code refs, in order.
    pub code_refs: Vec<CodeRef>,
    /// Whether it is pinned.
    pub pinned: bool,
    /// Its body.
    pub body: String,
}

impl Draft {
    /// The draft with its text cleaned; `None` when its body can't be told from a header (NT6).
    #[must_use]
    pub fn clean(self) -> Option<Self> {
        let clean_ref = |code_ref: CodeRef| CodeRef {
            symbol: code_ref.symbol.map(|symbol| without_hyphens(&symbol)),
            ..code_ref
        };
        Some(Self {
            title: clean_line(&self.title),
            summary: clean_line(&self.summary),
            open_when: clean_line(&self.open_when),
            body: clean_body(&self.body)?,
            code_refs: self.code_refs.into_iter().map(clean_ref).collect(),
            ..self
        })
    }
}

fn without_hyphens(text: &str) -> String {
    text.replace(SOFT_HYPHEN, "")
}

/// A one-line field with no soft hyphens and no tabs (NT3).
#[must_use]
pub fn clean_line(text: &str) -> String {
    without_hyphens(text).replace('\t', " ")
}

/// A body with svapna's line breaks and no soft hyphens or tabs; `None` when it starts as a header does (NT1 to NT3).
#[must_use]
pub fn clean_body(text: &str) -> Option<String> {
    let text = without_hyphens(text)
        .replace('\t', "    ")
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let kept = text.trim_end_matches('\n');
    if kept.is_empty() {
        return Some(String::new());
    }
    let body = format!("{kept}\n");
    (!body.starts_with(FENCE)).then_some(body)
}
