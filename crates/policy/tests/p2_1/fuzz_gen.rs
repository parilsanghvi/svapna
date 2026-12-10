//! The seeded generators of the P2.1 fuzz and property cases (T-P2.1-050 to 054), shared with the A1 golden corpus (d).

use svapna_policy::{
    Decision, EntryKind, Mode, PathFacts, Rule, RulePattern, RuleSource, ToolClass,
};

use crate::support::{Fs, allow_sh, fs0, new_id, w};

/// xorshift64*: a small seeded generator, so every run of a seed is the same.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % (n.max(1) as u64)).unwrap_or(0)
    }

    pub fn pick<'a, X>(&mut self, items: &'a [X]) -> &'a X {
        &items[self.below(items.len())]
    }

    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

pub const TOKENS: [&str; 72] = [
    "ls",
    "cat",
    "npm",
    "test",
    "git",
    "push",
    "rm",
    "-rf",
    "x",
    "src/main.rs",
    "../x",
    ".env",
    "id_rsa",
    "~/.svapna",
    "$HOME",
    "$X",
    "$(id)",
    "`id`",
    "'a b'",
    "\"q\"",
    "$'\\x41'",
    ";",
    "&&",
    "||",
    "|",
    "&",
    "(",
    ")",
    "{",
    "}",
    ">",
    "2>&1",
    "<",
    "<<<",
    "<<EOF\nhi\nEOF\n",
    "#",
    "\n",
    "\\\n",
    "*",
    "?",
    "[a]",
    "{a,b}",
    "cd",
    "src",
    "bash",
    "-c",
    "python",
    "eval",
    "env",
    "X=1",
    "export",
    "time",
    "nice",
    "timeout",
    "5",
    "command",
    "/c/Users/me",
    "C:\\x",
    "//host/s",
    "NUL",
    "con",
    "a:b",
    "\u{202e}",
    "\u{7}",
    "\r",
    "\u{e9}",
    " ",
    "case",
    "in",
    "esac",
    "for",
    "do",
];

/// A command from the token dictionary.
pub fn gen_command(rng: &mut Rng, max: usize) -> String {
    let n = rng.below(max) + 1;
    let mut s = String::new();
    for _ in 0..n {
        s.push_str(rng.pick(&TOKENS));
        if rng.chance(80) {
            s.push(' ');
        }
    }
    s
}

/// The rules every fuzz target starts from, so allow is reachable.
pub fn reachable_rules() -> Vec<Rule> {
    [
        "ls", "cat", "npm", "git", "bash", "python", "echo", "rm", "cd",
    ]
    .iter()
    .map(|c| allow_sh(c))
    .collect()
}

pub const GLOBS: [&str; 12] = [
    "*.rs",
    "src/**",
    "/.env",
    "**",
    "[",
    "/a/[*]",
    "~/x",
    "C:/x/**",
    "..",
    "",
    "/.env.local",
    "build/",
];

pub fn gen_rule(rng: &mut Rng) -> Rule {
    let verdict = *rng.pick(&[Decision::Allow, Decision::Ask, Decision::Deny]);
    let id = if rng.chance(90) {
        new_id()
    } else {
        "not-a-uuid".to_owned()
    };
    let (class, pattern) = if rng.chance(50) {
        (
            ToolClass::Shell,
            RulePattern::Shell {
                command: (*rng.pick(&["ls", "cat", "git", "npm", "rm", "", "./build.sh"]))
                    .to_owned(),
                args: (0..rng.below(3))
                    .map(|_| (*rng.pick(&["test", "push", "-rf", "x"])).to_owned())
                    .collect(),
                exact: rng.chance(30),
            },
        )
    } else {
        let class = rng
            .pick(&[
                ToolClass::Read,
                ToolClass::Write,
                ToolClass::Unknown("exec".into()),
            ])
            .clone();
        (
            class,
            RulePattern::Path {
                glob: (*rng.pick(&GLOBS)).to_owned(),
            },
        )
    };
    Rule {
        id,
        class,
        pattern,
        verdict,
        source: if rng.chance(95) {
            RuleSource::User
        } else {
            RuleSource::Builtin
        },
    }
}

pub fn gen_fs(rng: &mut Rng) -> Fs {
    let mut fs = fs0();
    for i in 0..rng.below(6) {
        let p = w(&format!("f{i}"));
        let finals = [
            Some("rel\\path".to_owned()),
            Some(r"\\h\s\x".to_owned()),
            Some(format!(r"{}\..\y", crate::support::W)),
            Some(p.clone()),
            Some(format!(r"D:\{}", "a".repeat(rng.below(40_000)))),
            None,
        ];
        let facts = PathFacts {
            kind: *rng.pick(&[EntryKind::File, EntryKind::Folder, EntryKind::Missing]),
            is_link: rng.chance(30),
            final_path: rng.pick(&finals).clone(),
            remote_link: rng.chance(10),
            hard_links: u32::try_from(rng.below(3)).unwrap_or(1),
        };
        fs = fs.fixed(&p, facts);
        if rng.chance(20) {
            fs = fs.err(&w(&format!("e{i}")));
        }
    }
    fs
}

/// One T-P2.1-050 input: up to 199 random bytes, read as lossy UTF-8.
pub fn gen_bytes_command(rng: &mut Rng) -> String {
    let len = rng.below(200);
    let bytes: Vec<u8> = (0..len)
        .map(|_| u8::try_from(rng.next() & 0xff).unwrap_or(0))
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// One T-P2.1-052 input.
pub struct Structured {
    pub rules: Vec<Rule>,
    pub fs: Fs,
    pub mode: Mode,
    pub command: String,
    pub with_secret: bool,
    pub path: String,
}

/// One T-P2.1-052 input, drawn in the order the fuzz loop always drew it.
pub fn gen_structured(rng: &mut Rng) -> Structured {
    let secrets = [".env", "id_rsa", "x.pem", ".ssh/x", "credentials.json"];
    let rules: Vec<Rule> = (0..rng.below(5)).map(|_| gen_rule(rng)).collect();
    let fs = gen_fs(rng);
    let mode = *rng.pick(&[Mode::Ask, Mode::AcceptEdits]);
    let mut command = if rng.chance(20) {
        format!("cat f{} ", rng.below(6))
    } else {
        gen_command(rng, 10)
    };
    let with_secret = rng.chance(20);
    if with_secret {
        command = format!("{command} {} ", rng.pick(&secrets));
    }
    let path = w(&format!("f{}", rng.below(6)));
    Structured {
        rules,
        fs,
        mode,
        command,
        with_secret,
        path,
    }
}

/// One T-P2.1-053 input: a path string and the glob of its `read` deny rule.
pub fn gen_path_case(rng: &mut Rng) -> (String, &'static str) {
    let parts = [
        "a",
        "src",
        "..",
        ".",
        "~",
        "$HOME",
        "%USERPROFILE%",
        "/c/",
        "C:",
        "c:",
        "x.",
        "y ",
        "\\",
        "/",
        "//",
        "NUL",
        "con.txt",
        "a:b",
        ".env",
        "\u{e9}",
    ];
    let n = rng.below(12) + 1;
    let mut p = String::new();
    for _ in 0..n {
        p.push_str(rng.pick(&parts));
        if rng.chance(60) {
            p.push(*rng.pick(&['\\', '/']));
        }
    }
    if rng.chance(5) {
        p.push_str(&"long".repeat(rng.below(10_000)));
    }
    (p, rng.pick(&GLOBS))
}
