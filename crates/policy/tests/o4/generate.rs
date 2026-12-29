//! Seeded generators of list entries (GG), change paths (GP), clone roots (GRT) and run files (GR).

use svapna_policy::{Change, ChangeStatus, ConfigEdits};

use crate::fuzz_gen::Rng;
use crate::harness::S;
use crate::reference::malformed;

const PARTS: [&str; 11] = [
    "tests",
    "src",
    "auth",
    "fixtures",
    "jest.config",
    "jest.config.ts",
    ".github",
    "workflows",
    "x_test.go",
    "scripts",
    "test.sh",
];

/// T-O4-05's refused forms.
pub const REFUSED: [&str; 37] = [
    "",
    "   ",
    "!x",
    "a/../b",
    "a\\..\\b",
    "..",
    "[a",
    "~",
    "~/x",
    "~\\x",
    "C:/x",
    "C:\\x",
    "d:/x",
    "C:foo",
    "a:b",
    "x:",
    "a/b:c",
    "\\\\srv\\x",
    "//srv/x",
    "//",
    "/",
    "\\",
    "/.",
    " tests/**",
    "tests/** ",
    "\ttests/**",
    "src/[a",
    "../x",
    "!src/**",
    "c:",
    "a\0b",
    "a\u{7}b",
    "a\nb",
    "a\u{1b}b",
    "a\u{7f}b",
    "a\u{85}b",
    "a\u{9f}b",
];

fn recase(rng: &mut Rng, text: &str) -> String {
    let style = rng.below(4);
    text.chars()
        .map(|c| match style {
            0 => c.to_ascii_uppercase(),
            1 if rng.chance(50) => c.to_ascii_uppercase(),
            _ => c,
        })
        .collect()
}

fn sep(rng: &mut Rng) -> char {
    if rng.chance(80) { '/' } else { '\\' }
}

/// One path component; it never ends in a dot or a space.
pub fn name(rng: &mut Rng) -> String {
    if rng.chance(60) {
        let part = *rng.pick(&PARTS);
        return recase(rng, part);
    }
    let pool: Vec<char> = "abABéÉßıİ\u{212a}01-_. ".chars().collect();
    let mut out: String = (0..rng.below(4)).map(|_| *rng.pick(&pool)).collect();
    out.push(*rng.pick(&pool[..pool.len() - 2]));
    out
}

fn pattern_component(rng: &mut Rng) -> String {
    match rng.below(20) {
        0..=2 => "**".to_owned(),
        3 => "*".to_owned(),
        4 => "?".to_owned(),
        5 => {
            (*rng.pick(&["[ab]", "[!a]", "[^ab]*", "[a-c]?", "[[]", "[]a]", "[0-9a]*"])).to_owned()
        }
        6 | 7 => {
            let text = *rng.pick(&[
                "*_test.go",
                "*.go",
                "jest.config.*",
                "*.*",
                "t*s",
                "*s*t*",
                "x?test.go",
            ]);
            recase(rng, text)
        }
        8 | 9 => (*rng.pick(&["a", "B", "é", "É", "a.b", "-"])).to_owned(),
        _ => {
            let part = *rng.pick(&PARTS);
            recase(rng, part)
        }
    }
}

/// The components of a valid pattern, joined, with no leading separator.
pub fn pattern_body(rng: &mut Rng) -> String {
    let mut out = pattern_component(rng);
    for _ in 0..rng.below(4) {
        out.push(sep(rng));
        out.push_str(&pattern_component(rng));
    }
    if rng.chance(15) {
        out.push(sep(rng));
    }
    out
}

/// GG: a valid list entry.
pub fn entry(rng: &mut Rng) -> String {
    let body = pattern_body(rng);
    if rng.chance(15) {
        format!("{}{body}", sep(rng))
    } else {
        body
    }
}

pub fn entries(rng: &mut Rng, max: usize) -> Vec<String> {
    (0..rng.below(max + 1)).map(|_| entry(rng)).collect()
}

/// A list entry that may be a refused form or a random string.
pub fn any_entry(rng: &mut Rng) -> String {
    if rng.chance(90) {
        return entry(rng);
    }
    if rng.chance(50) {
        return (*rng.pick(&REFUSED)).to_owned();
    }
    punctuation(rng)
}

/// A short string over the characters C4's checks look at.
pub fn punctuation(rng: &mut Rng) -> String {
    let pool: Vec<char> = "~:![]./\\ a".chars().collect();
    (0..rng.below(8)).map(|_| *rng.pick(&pool)).collect()
}

/// Components a pattern is likely to match: each wildcard filled in.
pub fn fill(rng: &mut Rng, pattern: &str) -> Vec<String> {
    let mut out = Vec::new();
    for comp in pattern.split(['/', '\\']).filter(|c| !c.is_empty()) {
        if comp == "**" {
            for _ in 0..rng.below(3) {
                out.push(name(rng));
            }
            continue;
        }
        let mut text = String::new();
        let mut chars = comp.chars();
        while let Some(c) = chars.next() {
            match c {
                '*' => text.push_str(rng.pick(&["", "x", "ab", "_t"])),
                '?' => text.push(*rng.pick(&['1', 'a', '_'])),
                '[' => {
                    let _ = chars.by_ref().find(|c| *c == ']');
                    text.push(*rng.pick(&['a', 'b', 'c', '[']));
                }
                c => text.push(c),
            }
        }
        if text.ends_with(['.', ' ']) || text.is_empty() {
            text.push('z');
        }
        out.push(recase(rng, &text));
    }
    if out.is_empty() || rng.chance(20) {
        out.push(name(rng));
    }
    if rng.chance(10) {
        out.insert(0, name(rng));
    }
    out
}

fn joined(rng: &mut Rng, comps: &[String]) -> String {
    let mut out = String::new();
    for (i, c) in comps.iter().enumerate() {
        if i > 0 {
            out.push(sep(rng));
        }
        out.push_str(c);
        if rng.chance(3) {
            out.push_str(rng.pick(&[".", " ", ". ."]));
        }
    }
    out
}

/// GP: a path that isn't malformed, often one the lists match.
pub fn path(rng: &mut Rng, lists: &[String]) -> String {
    let comps = if !lists.is_empty() && rng.chance(50) {
        let pattern = rng.pick(lists).clone();
        fill(rng, &pattern)
    } else {
        (0..=rng.below(8)).map(|_| name(rng)).collect()
    };
    joined(rng, &comps)
}

/// A path C4 calls malformed.
pub fn malformed_path(rng: &mut Rng, lists: &[String]) -> String {
    let good = path(rng, lists);
    match rng.below(9) {
        0 => String::new(),
        1 => format!("/{good}"),
        2 => format!("\\{good}"),
        3 => format!("C:/{good}"),
        4 => format!("{good}:s"),
        5 => format!("{good}/../{good}"),
        6 => format!("./{good}"),
        7 => format!("{good}/{}/a", rng.pick(&["", "...", "   ", ". "])),
        _ => format!("{good}\0"),
    }
}

pub fn status(rng: &mut Rng) -> ChangeStatus {
    *rng.pick(&[
        ChangeStatus::Added,
        ChangeStatus::Modified,
        ChangeStatus::Deleted,
        ChangeStatus::TypeChanged,
    ])
}

/// GRT: a clone root in one of its spellings.
fn root(rng: &mut Rng) -> String {
    (*rng.pick(&[
        "C:/w/c1",
        "C:\\w\\c1",
        "c:/W/C1",
        "C:/w/fixtures",
        "D:/r",
        "C:/tests",
    ]))
    .to_owned()
}

/// GR: run files inside the root, beside it, elsewhere, or the root itself.
fn run_files(rng: &mut Rng, root: &str, lists: &[String]) -> Vec<String> {
    (0..rng.below(6))
        .map(|_| {
            let below = path(rng, lists);
            match rng.below(10) {
                0 => format!("C:/w/c10/{below}"),
                1 => format!("D:/w/c1/{below}"),
                2 => format!("C:/other/{below}"),
                3 => root.to_owned(),
                _ => format!("{}{}{below}", recase(rng, root), sep(rng)),
            }
        })
        .collect()
}

/// A whole generated input; with `hostile`, some paths are malformed and some roots and run files are not absolute.
pub fn input(rng: &mut Rng, hostile: bool) -> (S, Vec<Change>) {
    let (tf, cc) = (entries(rng, 5), entries(rng, 3));
    let all: Vec<String> = tf.iter().chain(&cc).cloned().collect();
    let mut root = root(rng);
    let mut runs = run_files(rng, &root, &all);
    let mut paths: Vec<String> = (0..rng.below(31)).map(|_| path(rng, &all)).collect();
    for r in &runs {
        if let Some(below) = r
            .get(root.len() + 1..)
            .filter(|b| !malformed(b) && rng.chance(50))
        {
            paths.push(recase(rng, below));
        }
    }
    if hostile {
        for p in &mut paths {
            if rng.chance(10) {
                *p = malformed_path(rng, &all);
            }
        }
        if rng.chance(5) {
            root = (*rng.pick(&["", "w/c1", "..\\c1", "."])).to_owned();
        }
        if rng.chance(5) {
            runs.push((*rng.pick(&["", "scripts/test.sh", ".\\x.sh"])).to_owned());
        }
    }
    let changes = paths
        .into_iter()
        .map(|path| Change {
            path,
            status: status(rng),
        })
        .collect();
    let edits = ConfigEdits {
        in_app: rng.chance(20),
        agent_write: rng.chance(10),
        outside: rng.chance(10),
    };
    let s = S {
        tf,
        cc,
        root,
        runs,
        edits,
    };
    (s, changes)
}

/// Any string of up to 10,000 characters, mostly short.
pub fn wild(rng: &mut Rng) -> String {
    let len = match rng.below(20) {
        0 => rng.below(10_001),
        1..=3 => rng.below(300),
        _ => rng.below(12),
    };
    (0..len)
        .map(|_| match rng.below(10) {
            0..=3 => *rng.pick(&['/', '\\', '.', ' ', ':', '\0', '~', 'C']),
            4..=7 => char::from(u8::try_from(rng.below(128)).expect("ASCII")),
            _ => u32::try_from(rng.below(0x11_0000))
                .ok()
                .and_then(char::from_u32)
                .unwrap_or('\u{fffd}'),
        })
        .collect()
}

pub fn shuffle<X>(rng: &mut Rng, items: &mut [X]) {
    for i in (1..items.len()).rev() {
        items.swap(i, rng.below(i + 1));
    }
}
