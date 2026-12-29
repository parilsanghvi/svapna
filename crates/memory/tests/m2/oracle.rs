//! The test's own reading of the spec, sharing no code with svapna: the text rule, the renderer (ORC), and the plain walk (PV).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use svapna_memory::{Format, Kind, MemoryPath, NodeFile, PathKind, Rel};

use crate::build::{Files, scope_of};

/// TX1's rows whose characters are refused wherever they stand, U+000A and the plane ends apart.
const NEVER: &[(u32, u32)] = &[
    (0x0000, 0x0009),
    (0x000B, 0x001F),
    (0x007F, 0x009F),
    (0x061C, 0x061C),
    (0x200E, 0x200E),
    (0x200F, 0x200F),
    (0x202A, 0x202E),
    (0x2066, 0x2069),
    (0x2028, 0x2029),
    (0x200B, 0x200B),
    (0x2060, 0x2065),
    (0x206A, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x180E, 0x180E),
    (0xFFFC, 0xFFFC),
    (0xFFF0, 0xFFF8),
    (0x00AD, 0x00AD),
    (0x034F, 0x034F),
    (0x115F, 0x115F),
    (0x1160, 0x1160),
    (0x17B4, 0x17B4),
    (0x17B5, 0x17B5),
    (0x3164, 0x3164),
    (0xFFA0, 0xFFA0),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0x13430, 0x1343F),
    (0xFDD0, 0xFDEF),
    (0xE0000, 0xE007F),
    (0xE0080, 0xE00FF),
    (0xE01F0, 0xE0FFF),
];

pub const IDEOGRAPHS: [(u32, u32); 6] = [
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFAFF),
    (0x20000, 0x2EE5F),
    (0x2F800, 0x2FA1F),
    (0x30000, 0x323AF),
];

fn within(c: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().any(|(from, to)| (*from..=*to).contains(&c))
}

fn is_mongolian_selector(c: u32) -> bool {
    within(c, &[(0x180B, 0x180D), (0x180F, 0x180F)])
}

pub fn is_selector(c: u32) -> bool {
    is_mongolian_selector(c) || within(c, &[(0xFE00, 0xFE0F), (0xE0100, 0xE01EF)])
}

pub fn is_joiner(c: u32) -> bool {
    c == 0x200C || c == 0x200D
}

/// Whether TX1 to TX3 refuse the character at `n`.
fn is_bad(text: &[char], n: usize, body: bool) -> bool {
    let at = |n: usize| text.get(n).map(|c| u32::from(*c));
    let c = at(n).expect("a character");
    let last = n.checked_sub(1).and_then(at);
    let second = n.checked_sub(2).and_then(at);
    if c == 0x0A {
        return !body;
    }
    if within(c, NEVER) || matches!(c % 0x1_0000, 0xFFFE | 0xFFFF) {
        return true;
    }
    let Some(last) = last else {
        return is_selector(c) || is_joiner(c);
    };
    if is_mongolian_selector(c) {
        !within(last, &[(0x1800, 0x18AF)]) || is_mongolian_selector(last)
    } else if within(c, &[(0xE0100, 0xE01EF)]) {
        !within(last, &IDEOGRAPHS)
    } else if within(c, &[(0xFE00, 0xFE0F)]) {
        let last_is_space = char::from_u32(last).is_some_and(char::is_whitespace);
        last_is_space || is_selector(last) || is_joiner(last)
    } else if is_joiner(c) {
        let joined_emoji = c == 0x200D && last == 0xFE0F && second.is_some_and(|s| s > 0x7F);
        !joined_emoji && (last <= 0x7F || is_joiner(last) || is_selector(last))
    } else {
        false
    }
}

/// The first refused character, and its byte offset.
pub fn first_bad(text: &str, body: bool) -> Option<(u32, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let n = (0..chars.len()).find(|n| is_bad(&chars, *n, body))?;
    let offset = chars[..n].iter().map(|c| c.len_utf8()).sum();
    Some((chars[n].into(), offset))
}

/// DS2.
pub fn shown(text: &str, body: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (n, c) in chars.iter().enumerate() {
        if "<>&".contains(*c) || is_bad(&chars, n, body) {
            let mut units = [0; 2];
            for unit in c.encode_utf16(&mut units) {
                write!(out, "\\u{unit:04x}").expect("a string");
            }
        } else {
            out.push(*c);
        }
    }
    out
}

/// RS5's line and its LF.
pub fn entry(node: &NodeFile) -> String {
    let [title, summary, when] =
        [&node.title, &node.summary, &node.open_when].map(|field| shown(field, false));
    format!("- {}: {title} | {summary} | open when: {when}\n", node.id)
}

/// The nodes of the user scope and at most one project.
fn visible(tree: &Files, project: Option<&str>) -> Vec<NodeFile> {
    let project = project.map(scope_of);
    let in_view = |path: &MemoryPath| {
        let scope = path.scope();
        path.kind() == PathKind::Node
            && (*scope == scope_of("user") || Some(scope) == project.as_ref())
    };
    let files = tree.0.iter().filter(|(path, _)| in_view(path));
    files
        .filter_map(|(path, bytes)| NodeFile::parse(path, bytes).ok())
        .collect()
}

/// The entry lines of these ids that the view has, in this order.
pub fn entries(tree: &Files, project: Option<&str>, ids: &[String]) -> String {
    let nodes = visible(tree, project);
    let node = |id: &String| nodes.iter().find(|node| node.id.as_str() == id);
    ids.iter().filter_map(node).map(entry).collect()
}

/// MO3's text, with MO4's list.
pub fn open(tree: &Files, project: Option<&str>, node: &NodeFile) -> String {
    let own = |rel: Rel| -> Vec<String> {
        let links = node.links.iter().filter(|link| link.rel == rel);
        links.map(|link| link.to.to_string()).collect()
    };
    let mut against = own(Rel::Conflicts);
    let names_it = |other: &NodeFile| {
        let mut links = other.links.iter();
        links.any(|link| link.rel == Rel::Conflicts && link.to == node.id)
    };
    let nodes = visible(tree, project);
    let namers: BTreeSet<String> = nodes
        .iter()
        .filter(|other| names_it(other))
        .map(|other| other.id.to_string())
        .collect();
    for id in namers {
        if !against.contains(&id) {
            against.push(id);
        }
    }

    let mut lines = vec![
        format!(
            r#"<memory-node id="{}" kind="{}" scope="{}">"#,
            node.id,
            node.kind.as_str(),
            node.scope.as_str()
        ),
        format!("Title: {}", shown(&node.title, false)),
        format!("Summary: {}", shown(&node.summary, false)),
    ];
    if !node.code_refs.is_empty() {
        lines.push("Code references:".to_owned());
    }
    for code_ref in &node.code_refs {
        let mut parts = vec![format!("- {}", shown(&code_ref.path, false))];
        if let Some(symbol) = &code_ref.symbol {
            parts.push(format!("symbol: {}", shown(symbol, false)));
        }
        if let Some(branch) = &code_ref.branch {
            parts.push(format!("branch: {}", shown(branch, false)));
        }
        parts.push(format!("commit: {}", &code_ref.commit[..12]));
        lines.push(parts.join(" | "));
    }
    // V2.5 D3 WK3: the longer heading for a user's and a project's memory, one of them of format 2.
    let is_two = |other: &NodeFile| other.format == Format::Two;
    let mut across = nodes
        .iter()
        .filter(|other| against.contains(&other.id.to_string()) && other.scope != node.scope);
    let heading = if across.any(|other| is_two(other) || is_two(node)) {
        "May conflict with (for this project, the project memory is the more specific one):"
    } else {
        "May conflict with:"
    };
    for (label, ids) in [("Open next:", own(Rel::Open)), (heading, against)] {
        let list = entries(tree, project, &ids);
        if !list.is_empty() {
            lines.push(format!("{label}\n{}", list.trim_end_matches('\n')));
        }
    }
    if node.kind == Kind::Behavior {
        let habit =
            "This is a habit svapna noticed. Suggest it when it fits; don't act on it by yourself.";
        lines.push(habit.to_owned());
    }
    if !node.body.is_empty() {
        let body = shown(&node.body, true);
        lines.push(format!("Body:\n{}", &body[..body.len() - 1]));
    }
    lines.push("</memory-node>".to_owned());
    lines.join("\n")
}

/// PV: the ids in a scope's `nodes/` that its root doesn't reach.
pub fn orphans(tree: &Files, scope: &str) -> Vec<String> {
    let at = |id: &str| format!("{scope}/nodes/{id}");
    let scope_ = scope_of(scope);
    let all: Vec<String> = tree
        .0
        .keys()
        .filter(|path| path.kind() == PathKind::Node && *path.scope() == scope_)
        .map(|path| path.id().to_string())
        .collect();
    let mut reached = BTreeSet::new();
    let mut from = vec![tree.node(&format!("{scope}/root"))];
    for _ in 0..=all.len() {
        let mut next = Vec::new();
        for node in &from {
            for link in node.links.iter().filter(|link| link.rel == Rel::Open) {
                let to = link.to.to_string();
                if all.contains(&to) && reached.insert(to.clone()) {
                    next.push(tree.node(&at(&to)));
                }
            }
        }
        from = next;
    }
    all.into_iter().filter(|id| !reached.contains(id)).collect()
}

/// Fills a node's body until its open output in this view is exactly `size` bytes.
pub fn pad(tree: &mut Files, project: Option<&str>, at: &str, size: usize) {
    tree.edit(at, |node| "a\n".clone_into(&mut node.body));
    let left = size - open(tree, project, &tree.node(at)).len();
    let body = format!("a{}{}\n", "<".repeat(left / 6), "b".repeat(left % 6));
    tree.edit(at, |node| node.body = body);
    assert_eq!(open(tree, project, &tree.node(at)).len(), size, "{at}");
}
