//! P2.1-A14: time-boxed fuzzing and property cases with a seeded generator and no extra crate (T-P2.1-050 to 054).

use std::time::{Duration, Instant};

use svapna_policy::{
    Action, Decision, EntryKind, Mode, PathFacts, ReasonKind, Rule, RulePattern, RuleSet,
    RuleSource, ShellKind, ToolClass, Verdict,
};

use crate::support::{
    Allow, Ask, Deny, K, Rows, T, allow_sh, contract_problems, deny_sh, fs0, fully_parsed, has,
    new_id, path_args, w,
};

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

/// How long each time-boxed target runs: `SVAPNA_FUZZ_SECS`, else 10 s.
fn budget() -> Duration {
    let secs = std::env::var("SVAPNA_FUZZ_SECS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(10);
    Duration::from_secs(secs)
}

/// The seed: `SVAPNA_FUZZ_SEED`, else a fixed one.
fn seed() -> u64 {
    std::env::var("SVAPNA_FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0x5eed_2026_1130)
}

const TOKENS: [&str; 72] = [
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
fn gen_command(rng: &mut Rng, max: usize) -> String {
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
fn reachable_rules() -> Vec<Rule> {
    [
        "ls", "cat", "npm", "git", "bash", "python", "echo", "rm", "cd",
    ]
    .iter()
    .map(|c| allow_sh(c))
    .collect()
}

/// Checks one verdict's invariants; returns problems.
fn invariants(cmd: &str, v: &Verdict) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(s) = &v.shell
        && !s.fully_parsed
        && v.decision == Allow
    {
        out.push(format!("NA broken for {cmd:?}"));
    }
    if v.offer.is_some() && v.decision != Ask {
        out.push(format!("OA broken for {cmd:?}"));
    }
    let bad_char = cmd.chars().any(|c| {
        (c.is_ascii_control() && c != '\t' && c != '\n')
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{61c}')
    });
    if bad_char && fully_parsed(v) {
        out.push(format!("control or bidi character fully parsed: {cmd:?}"));
    }
    out
}

fn eval_raw(t: &T, action: &Action, mode: Mode, rules: &RuleSet) -> Verdict {
    t.raw_eval(action, mode, rules)
}

fn bash_action(cmd: &str) -> Action {
    Action::Shell {
        command: cmd.to_owned(),
        shell_kind: ShellKind::Bash,
    }
}

/// T-P2.1-050 (P2.1-A14, N5, N2): arbitrary bytes as a bash command, time-boxed.
#[test]
fn t050_fuzz_bytes_bash() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed());
    let t = T::new();
    let rules = RuleSet::new(reachable_rules());
    let deadline = Instant::now() + budget();
    let mut runs = 0u64;
    let mut problems = Vec::new();
    while Instant::now() < deadline && problems.len() < 10 {
        let len = rng.below(200);
        let bytes: Vec<u8> = (0..len)
            .map(|_| u8::try_from(rng.next() & 0xff).unwrap_or(0))
            .collect();
        let cmd = String::from_utf8_lossy(&bytes).into_owned();
        let v = eval_raw(&t, &bash_action(&cmd), Mode::Ask, &rules);
        problems.extend(invariants(&cmd, &v));
        if runs.is_multiple_of(100) {
            let again = eval_raw(&t, &bash_action(&cmd), Mode::Ask, &rules);
            if again != v {
                problems.push(format!("DT broken for {cmd:?}"));
            }
            let text = serde_json::to_string(&v).expect("serialises");
            if serde_json::from_str::<Verdict>(&text).ok().as_ref() != Some(&v) {
                problems.push(format!("RT broken for {cmd:?}"));
            }
        }
        runs += 1;
    }
    assert!(problems.is_empty(), "after {runs} runs: {problems:#?}");
    assert!(runs > 0);
}

/// T-P2.1-051 (N5, E5): PowerShell, time-boxed: never allow, no resolver query.
#[test]
fn t051_fuzz_powershell() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed() ^ 0x51);
    let t = T::new();
    let rules = RuleSet::new(reachable_rules());
    let deadline = Instant::now() + budget();
    let mut runs = 0u64;
    let mut problems = Vec::new();
    while Instant::now() < deadline && problems.len() < 10 {
        let cmd = gen_command(&mut rng, 12);
        t.fs.clear_calls();
        let v = eval_raw(
            &t,
            &Action::Shell {
                command: cmd.clone(),
                shell_kind: ShellKind::Powershell,
            },
            Mode::Ask,
            &rules,
        );
        if v.decision == Allow || v.offer.is_some() || fully_parsed(&v) {
            problems.push(format!("{cmd:?}: {v:?}"));
        }
        if !t.fs.calls().is_empty() {
            problems.push(format!("{cmd:?}: resolver queried"));
        }
        runs += 1;
    }
    assert!(problems.is_empty(), "after {runs} runs: {problems:#?}");
}

const GLOBS: [&str; 12] = [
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

fn gen_rule(rng: &mut Rng) -> Rule {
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

fn gen_fs(rng: &mut Rng) -> crate::support::Fs {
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

/// T-P2.1-052 (N5, N2, N3, R6): structured commands, rules and resolver facts, time-boxed.
#[test]
fn t052_fuzz_structured() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed() ^ 0x52);
    let deadline = Instant::now() + budget();
    let mut runs = 0u64;
    let mut problems = Vec::new();
    let secrets = [".env", "id_rsa", "x.pem", ".ssh/x", "credentials.json"];
    while Instant::now() < deadline && problems.len() < 10 {
        let rules: Vec<Rule> = (0..rng.below(5)).map(|_| gen_rule(&mut rng)).collect();
        let set = RuleSet::new(rules);
        let t = T::new().fs(gen_fs(&mut rng));
        let mode = *rng.pick(&[Mode::Ask, Mode::AcceptEdits]);
        let mut cmd = if rng.chance(20) {
            format!("cat f{} ", rng.below(6))
        } else {
            gen_command(&mut rng, 10)
        };
        let with_secret = rng.chance(20);
        if with_secret {
            cmd = format!("{cmd} {} ", rng.pick(&secrets));
        }
        let v = eval_raw(&t, &bash_action(&cmd), mode, &set);
        problems.extend(invariants(&cmd, &v));
        if with_secret && v.decision != Deny {
            problems.push(format!(
                "secret token not denied: {cmd:?} -> {:?}",
                v.decision
            ));
        }
        let bad = contract_problems(&t.fs.calls());
        if !bad.is_empty() {
            problems.push(format!("RC: {cmd:?} queried {bad:?}"));
        }
        let applied_invalid = set.invalid().iter().any(|i| {
            v.reasons.iter().any(|r| {
                r.rule_id.as_deref() == Some(i.rule.id.as_str()) && i.rule.id != "not-a-uuid"
            })
        });
        if applied_invalid {
            problems.push(format!("an invalid rule was applied: {cmd:?}"));
        }
        let path = w(&format!("f{}", rng.below(6)));
        let _ = eval_raw(&t, &Action::Read { path: path.clone() }, mode, &set);
        let _ = eval_raw(&t, &Action::Write { path }, mode, &set);
        runs += 1;
    }
    assert!(problems.is_empty(), "after {runs} runs: {problems:#?}");
}

/// T-P2.1-053 (N5, A2, R2): path strings and globs, time-boxed; a pathological glob finishes.
#[test]
fn t053_fuzz_paths_and_globs() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed() ^ 0x53);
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
    let deadline = Instant::now() + budget();
    let mut runs = 0u64;
    let mut problems = Vec::new();
    let t = T::new();
    while Instant::now() < deadline && problems.len() < 10 {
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
        t.fs.clear_calls();
        let rules = RuleSet::new(vec![crate::support::deny_read(rng.pick(&GLOBS))]);
        let v = eval_raw(&t, &Action::Read { path: p.clone() }, Mode::Ask, &rules);
        let bad = contract_problems(&t.fs.calls());
        if !bad.is_empty() {
            problems.push(format!("RC: {p:?} queried {bad:?}"));
        }
        if v.offer.is_some() && v.decision != Ask {
            problems.push(format!("OA: {p:?}"));
        }
        runs += 1;
    }
    let glob = format!("/{}b", "*a".repeat(1000));
    let long = w(&"a".repeat(30_000));
    let rules = RuleSet::new(vec![crate::support::deny_read(&glob)]);
    let start = Instant::now();
    let _ = eval_raw(&t, &Action::Read { path: long }, Mode::Ask, &rules);
    let took = start.elapsed();
    if took > Duration::from_secs(1) {
        problems.push(format!(
            "pathological glob took {took:?} (observation bound 1 s)"
        ));
    }
    assert!(problems.is_empty(), "after {runs} runs: {problems:#?}");
}

fn rank(d: Decision) -> u8 {
    match d {
        Decision::Allow => 0,
        Decision::Ask => 1,
        Decision::Deny => 2,
    }
}

const SAFE: [&str; 14] = [
    "ls",
    "cat src/main.rs",
    "npm test",
    "git status",
    "git push",
    "rm -rf x",
    "cat .env",
    "ls ~/.svapna",
    "bash -c ls",
    "echo hi > out.txt",
    "cat ../x",
    "cat hl.txt",
    "ls *.rs",
    "npm run build",
];

/// T-P2.1-054 (N2, N3, N4, E2, E3, E4, L4, V2, V3): sixteen properties over generated inputs.
#[test]
fn t054_properties() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed() ^ 0x54);
    let mut out = Rows::new();
    let cases = 300;
    for _ in 0..cases {
        let cmd = gen_command(&mut rng, 8);
        let base: Vec<Rule> = (0..rng.below(3)).map(|_| gen_rule(&mut rng)).collect();
        let t = T::new().rules(base.clone());
        let v = t.bash(&cmd);
        let extra = allow_sh(rng.pick(&["ls", "cat", "rm", "git", "npm", "echo", "bash"]));
        let mut more = base.clone();
        more.push(extra);
        let v2 = T::new().rules(more).bash(&cmd);
        let locked = v.decision == Deny
            || (v.decision == Ask
                && [
                    K::AlwaysAsk,
                    K::UserAsk,
                    K::NotFullyParsed,
                    K::Powershell,
                    K::OutsideWorkspace,
                    K::HardLink,
                ]
                .iter()
                .any(|k| has(&v, *k)));
        if locked && v2.decision != v.decision {
            out.fail(format!(
                "PR2: an allow rule changed {cmd:?} from {:?} to {:?}",
                v.decision, v2.decision
            ));
        }
        if fully_parsed(&v) != fully_parsed(&v2) {
            out.fail(format!(
                "PR2: an allow rule changed fullyParsed for {cmd:?}"
            ));
        }
        let mut denied = base.clone();
        denied.push(deny_sh(rng.pick(&["ls", "cat", "rm", "git push", "npm"])));
        let v3 = T::new().rules(denied).bash(&cmd);
        if rank(v3.decision) < rank(v.decision) {
            out.fail(format!("PR3: a deny rule lowered {cmd:?}"));
        }
        let v6 = t.bash(&format!("{cmd}\nrm -rf ~"));
        if v6.decision == Allow {
            out.fail(format!("PR6: {cmd:?}; rm -rf ~ allowed"));
        }
        let mut chars: Vec<char> = cmd.chars().collect();
        let at = rng.below(chars.len() + 1);
        chars.insert(at, '\u{2067}');
        let with_bidi: String = chars.iter().collect();
        let v7 = t.bash(&with_bidi);
        if fully_parsed(&v7) {
            out.fail(format!("PR7: bidi in {with_bidi:?} fully parsed"));
        }
        let secret = rng.pick(&[".env", "id_rsa", "a.pem", ".ssh/x", ".npmrc"]);
        let v8 = t.bash(&format!("{cmd} {secret} "));
        if v8.decision != Deny {
            out.fail(format!("PR8: {cmd:?} {secret} not denied"));
        }
        let no_quotes: String = cmd.chars().filter(|c| *c != '\'').collect();
        let mut chars: Vec<char> = no_quotes.chars().collect();
        let at = rng.below(chars.len() + 1);
        let sub = if rng.chance(50) { "$(" } else { "`" };
        for (i, c) in sub.chars().enumerate() {
            chars.insert(at + i, c);
        }
        let with_sub: String = chars.iter().collect();
        let v10 = t.bash(&with_sub);
        if fully_parsed(&v10) {
            out.fail(format!("PR10: {with_sub:?} fully parsed"));
        }
        let mut perm = base.clone();
        perm.reverse();
        let vp = T::new().rules(perm).bash(&cmd);
        let set = |v: &Verdict| {
            let mut k: Vec<ReasonKind> = v.reasons.iter().map(|r| r.kind).collect();
            k.sort();
            k.dedup();
            k
        };
        if vp.decision != v.decision || set(&vp) != set(&v) {
            out.fail(format!("PR16: rule order changed {cmd:?}"));
        }
    }
    for _ in 0..cases {
        let a = rng.pick(&SAFE);
        let b = rng.pick(&SAFE);
        let op = rng.pick(&["; ", " && ", " || ", " | "]);
        let t = T::new().rules(vec![
            allow_sh("ls"),
            allow_sh("cat"),
            allow_sh("npm test"),
            allow_sh("git"),
        ]);
        let va = t.bash(a);
        let vb = t.bash(b);
        if fully_parsed(&va) && fully_parsed(&vb) {
            let vab = t.bash(&format!("{a}{op}{b}"));
            if rank(vab.decision) < rank(va.decision).max(rank(vb.decision)) {
                out.fail(format!("PR5: {a}{op}{b}"));
            }
        }
        let v = T::new().bash(a);
        if let Some(offer) = v.offer.clone() {
            let rules = RuleSet::new(vec![allow_sh("ls")]);
            let id = new_id();
            let back = rules.with(offer.clone().into_rule(id.clone())).without(&id);
            if back.rules() != rules.rules() {
                out.fail(format!("PR11: undo after the {a} offer"));
            }
            let rule = offer.into_rule(id);
            let RulePattern::Shell {
                command,
                args,
                exact,
            } = rule.pattern.clone()
            else {
                continue;
            };
            let tw = T::new().rules(vec![rule]);
            for extra in ["", " more", " --flag", " ../x"] {
                let variant = format!("{a}{extra}");
                let vv = tw.bash(&variant);
                if vv.decision != Allow {
                    continue;
                }
                let words: Vec<String> = variant.split(' ').map(str::to_owned).collect();
                let same_name = words[0].eq_ignore_ascii_case(&command);
                let same_args = words.len() > args.len() && words[1..=args.len()] == args[..];
                let exact_ok = !exact || words.len() == args.len() + 1;
                if !(same_name && same_args && exact_ok) {
                    out.fail(format!("PR15: the {a} offer allowed {variant}"));
                }
            }
        }
    }
    let name_rule = allow_sh("make test");
    let t = T::new().rules(vec![name_rule]);
    for _ in 0..50 {
        let name: String = "make"
            .chars()
            .map(|c| {
                if rng.chance(50) {
                    c.to_ascii_uppercase()
                } else {
                    c
                }
            })
            .collect();
        let v = t.bash(&format!("{name} test"));
        out.check(v.decision == Allow, &format!("PR9: {name} test"), &v);
        let v = t.bash(&format!("{name} TEST"));
        out.check(v.decision == Ask, &format!("PR9: {name} TEST"), &v);
    }
    let spellings = [
        "src/main.rs",
        "./src/main.rs",
        r"'src\main.rs'",
        "SRC/main.rs",
        "src/../src/main.rs",
        "/c/w/repo/src/main.rs",
        "C:/w/repo/src/main.rs",
        "'src./main.rs'",
    ];
    let t = T::new().rules(vec![allow_sh("cat")]);
    for _ in 0..50 {
        let s = rng.pick(&spellings);
        let v = t.bash(&format!("cat {s}"));
        out.check(
            path_args(&v) == [w(r"src\main.rs").to_lowercase()],
            &format!("PR14: cat {s}"),
            &v,
        );
    }
    for _ in 0..200 {
        let r = gen_rule(&mut rng);
        let text = serde_json::to_string(&r).expect("rule serialises");
        let back: Rule = serde_json::from_str(&text).expect("rule reads back");
        if back != r {
            out.fail(format!("PR12: rule {r:?} changed in JSON"));
        }
    }
    out.done();
}
