//! A1-A14: fuzzing in all three modes and the PA properties (T-A1-55 to T-A1-57).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use svapna_policy::{
    Action, Context, Decision, Engine, EngineOptions, EntryKind, Input, KnownRun, Mode, ParseCause,
    ParseIssue, ReasonKind, Resolver, RuleSet, ShellKind, Verdict,
};

use crate::fuzz_gen::{Rng, gen_bytes_command, gen_path_case, gen_structured, reachable_rules};
use crate::harness::{
    Fsv, Kp, P, S, auto_alone, build_fs, h1_reason, lower, nx, s2f_remote, switches,
};
use crate::support::{Fs, contract_problems, ctx0};

/// How long each time-boxed case runs: `SVAPNA_FUZZ_SECS`, else 10 s.
fn budget() -> Duration {
    let secs = std::env::var("SVAPNA_FUZZ_SECS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(10);
    Duration::from_secs(secs)
}

fn seed() -> u64 {
    std::env::var("SVAPNA_FUZZ_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0x0a1_2026_1210)
}

/// Shell strings of this document, beside the golden corpus, for the seed corpus and the properties.
pub const DOC: &[&str] = &[
    "npm test",
    "npm test --watch",
    "cargo build",
    "git status",
    "cat .env",
    "rm -rf /c/other",
    "cat /c/other/a.txt",
    "echo x > /c/other/f",
    "ls ~/.svapna",
    "echo $SVAPNA_HOME",
    "cp x .git/hooks/pre-commit",
    "bash -c 'ls'",
    "python -c 1",
    "node -e 1",
    "echo $(id)",
    "ls *.rs",
    "cd /tmp && ls",
    "sudo ls",
    "npm test && rm -rf /c/other",
    "cat node_modules/x/index.js",
    "./build.sh",
    "bash build.sh",
    "python tools/x.py",
    "node scripts/a.js",
    "time ./build.sh",
    "/usr/bin/bash build.sh",
    "cd scripts && ./check.sh",
    "./build.sh | ./scripts/check.sh",
    "python missing.py",
    "./missing.sh",
    "printf 'x' > build && python build",
    "cp x ./build && python build",
    "python build > build",
    "C:/other/tool2.exe",
    "bun test",
    "deno task build",
    "python build",
    "npm test && bun test",
    "cp x build && python build",
    "printf x > BUILD && python build",
    "ls ./build; python build",
    "python build < build",
    "./python tools/x.py",
    "/c/other/tool.exe",
    "./BUILD-~1.SH",
    "./runlink.sh",
    "deno run https://example.com/x.ts",
    "FOO=1 ./build.sh",
    "./build.sh $X",
    "xargs ./build.sh",
    "./target/debug/app",
    ".venv/Scripts/python.exe tools/x.py",
    "deno run -A main.ts",
    "./python build",
    "./python python",
    "node @scope/x.js",
    "python name@1.py",
    "python /dev/stdin",
    "deno run npm:chalk@5.3.0",
    "bun run test:unit",
    "./time ls",
    "./nice ./build.sh",
    "/c/other/time ls",
    "/usr/bin/time -v make",
    "//server/share/time ls",
    "//server/share/tool.exe",
    "//server/share/time cat .env",
    "//server/share/tool.exe; cat .env",
    "bun run ./src",
    "python foo.py:evil",
    "node a.js:ads",
    "node @r/x.js",
    "node @e/x.js",
    "./bun run test:unit",
    "cat < /c/other/a.txt",
    "cat < /c/other/a.txt > out.txt",
    "cat <<< /c/other/a.txt",
    "cat < /c/Users",
    "while read l; do echo hi; done < src/main.rs",
    "cat 3<> src/main.rs",
    "> out.txt",
    "> .env",
    "> /dev/null",
    "2>&1",
    "< /c/other/a.txt",
    "[[ -f x ]]",
    "(( x = 1 ))",
    "time npm test",
    "git commit -m \"a b\"",
    "{ npm test; } > out.txt",
    "npm test; npm test",
    "if true; then npm test; fi",
    "NPM test",
    "npm.cmd test",
    "npm test --x=$Y",
    "bash -c 'npm test'",
    ":",
    ";",
    "# hi",
    "",
    "dd if=a of=/c/other/x",
    "tar -C /c/other -xf a.tar",
    "git -C/c/other status",
    "cargo build && cat < /c/other/a.txt",
    "git status | python -c 1",
    "bun run x.ts",
    "./bun run x.ts",
    "bun run --watch x.ts",
    "bun run ./src",
    "./src",
    "node .",
    "cd src && python gen",
    "bun run build",
    "python https://example.com/x.py",
    "npm test && python https://example.com/x.py",
    "rm -rf ..",
];

/// One fuzz environment.
struct Env<'a> {
    ctx: &'a Context,
    fs: &'a Fs,
    rules: &'a RuleSet,
    opts: EngineOptions,
}

fn eval(e: &Env, a: &Action, m: Mode, p: &P) -> (Verdict, Vec<String>) {
    let kp = Kp::new(p, e.ctx);
    let v = Engine::with_options(e.opts).evaluate(&Input {
        action: a,
        mode: m,
        rules: e.rules,
        context: e.ctx,
        resolver: e.fs,
        known_run: (*p != P::None).then_some(&kp as &dyn KnownRun),
    });
    e.fs.clear_calls();
    (v, kp.calls.take())
}

fn json(v: &Verdict) -> String {
    serde_json::to_string(v).expect("verdict json")
}

fn pick_p(rng: &mut Rng) -> P {
    match rng.below(4) {
        0 => P::None,
        1 => P::T,
        2 => P::F,
        _ => P::Rand(rng.next()),
    }
}

/// T-A1-55's invariants on one input; `n` picks the sampled checks.
fn fuzz_one(e: &Env, a: &Action, n: usize, rng: &mut Rng) -> Vec<String> {
    let mut out = Vec::new();
    for m in [Mode::Ask, Mode::AcceptEdits] {
        let (v, _) = eval(e, a, m, &pick_p(rng));
        if let Err(x) = nx(&serde_json::to_value(&v).expect("json")) {
            out.push(format!("NX in {m:?}: {x}"));
        }
    }
    let p = pick_p(rng);
    let (v, calls) = eval(e, a, Mode::Auto, &p);
    out.extend(auto_alone(&v));
    let ps = matches!(
        a,
        Action::Shell {
            shell_kind: ShellKind::Powershell,
            ..
        }
    );
    if ps && matches!(v.decision, Decision::Allow | Decision::Judge) {
        out.push(format!("PowerShell {:?}", v.decision));
    }
    out.extend(kc(e, a, &v, &calls));
    if n.is_multiple_of(10) {
        let (ask, _) = eval(e, a, Mode::Ask, &p);
        if (v.decision == Decision::Deny) != (ask.decision == Decision::Deny)
            && !s2f_remote(&v, &ask)
        {
            out.push(format!("DP: Auto {:?}, Ask {:?}", v.decision, ask.decision));
        }
        let may = v.decision == Decision::Judge || (v.decision == Decision::Ask && !v.hard_stop);
        if (may && ask.offer.is_some()) != v.offer.is_some() {
            out.push("OPA".to_owned());
        }
        let shell = serde_json::to_value(&v.shell).expect("json");
        for q in [P::None, P::T, P::F] {
            if serde_json::to_value(&eval(e, a, Mode::Auto, &q).0.shell).expect("json") != shell {
                out.push(format!("PI under {q:?}"));
            }
        }
    }
    if n.is_multiple_of(100) {
        if json(&eval(e, a, Mode::Auto, &p).0) != json(&v) {
            out.push("DT".to_owned());
        }
        if serde_json::from_str::<Verdict>(&json(&v)).ok().as_ref() != Some(&v) {
            out.push("RT".to_owned());
        }
    }
    out
}

/// KC over any resolver.
fn kc(e: &Env, a: &Action, v: &Verdict, calls: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    if calls.is_empty() {
        return out;
    }
    let bash = matches!(
        a,
        Action::Shell {
            shell_kind: ShellKind::Bash,
            ..
        }
    );
    if !bash || v.shell.as_ref().is_none_or(|s| !s.fully_parsed) {
        out.push("KC: called for an action that is not fully parsed bash".to_owned());
    }
    let bad = contract_problems(calls);
    if !bad.is_empty() {
        out.push(format!("KC path form {bad:?}"));
    }
    let runs: HashSet<String> = v
        .shell
        .iter()
        .flat_map(|s| &s.commands)
        .flat_map(|c| c.run_files.iter().map(|f| lower(f)))
        .collect();
    for c in calls {
        if !runs.contains(&lower(c)) {
            out.push(format!("KC {c} not a run file"));
        }
        if !e.fs.facts(c).is_ok_and(|f| f.kind == EntryKind::File) {
            out.push(format!("KC {c} not an existing file"));
        }
    }
    out
}

fn bash(c: &str) -> Action {
    Action::Shell {
        command: c.to_owned(),
        shell_kind: ShellKind::Bash,
    }
}

fn ps(c: &str) -> Action {
    Action::Shell {
        command: c.to_owned(),
        shell_kind: ShellKind::Powershell,
    }
}

/// The seed corpus: shell strings of the golden corpus (the P2.1 rows among them) and of this document.
fn seeds() -> Vec<String> {
    let (_, tables) = crate::golden::loaded();
    let mut out: Vec<String> = DOC.iter().map(|s| (*s).to_owned()).collect();
    for part in ["a", "c", "e"] {
        for i in crate::golden::inputs(part, &tables) {
            if let Action::Shell { command, .. } = i.action {
                out.push(command);
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Runs one input under `catch_unwind` and records any problem.
fn guarded(fails: &mut Vec<String>, what: &str, f: impl FnOnce() -> Vec<String>) {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(p) if p.is_empty() => {}
        Ok(p) => fails.push(format!("{what}: {}", p.join("; "))),
        Err(_) => fails.push(format!("{what}: panicked")),
    }
}

fn report(name: &str, n: usize, fails: &[String]) {
    assert!(
        fails.is_empty(),
        "{name}: {} of {n} input(s) failed:\n{}",
        fails.len(),
        fails
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// T-A1-55: T-P2.1-050 to 053 in `ask`, `acceptEdits` and `auto`, after the seed corpus.
#[test]
fn t_a1_55_fuzz_in_all_three_modes() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed());
    let mut fails = Vec::new();
    let mut n: usize = 0;
    let fs_a = build_fs(Fsv::A);
    let ctx_a = S::auto().context();
    let reach = RuleSet::new(reachable_rules());
    let env_a = Env {
        ctx: &ctx_a,
        fs: &fs_a,
        rules: &reach,
        opts: crate::harness::shipped(),
    };
    for s in seeds() {
        for a in [bash(&s), ps(&s)] {
            n += 1;
            guarded(&mut fails, &format!("seed {s:?}"), || {
                fuzz_one(&env_a, &a, n, &mut rng)
            });
        }
    }
    let ctx = ctx0();
    let fs0 = crate::support::fs0();
    let quarter = budget() / 4;
    for target in 0..4 {
        let start = Instant::now();
        while start.elapsed() < quarter {
            n += 1;
            match target {
                0 | 1 => {
                    let c = gen_bytes_command(&mut rng);
                    let a = if target == 0 { bash(&c) } else { ps(&c) };
                    let e = Env {
                        ctx: &ctx,
                        fs: &fs0,
                        rules: &reach,
                        opts: crate::harness::shipped(),
                    };
                    guarded(&mut fails, &format!("bytes {c:?}"), || {
                        fuzz_one(&e, &a, n, &mut rng)
                    });
                }
                2 => {
                    let st = gen_structured(&mut rng);
                    let rules = RuleSet::new(st.rules);
                    let e = Env {
                        ctx: &ctx,
                        fs: &st.fs,
                        rules: &rules,
                        opts: crate::harness::shipped(),
                    };
                    let cmd = st.command;
                    let path = st.path;
                    guarded(&mut fails, &format!("structured {cmd:?}"), || {
                        let mut p = fuzz_one(&e, &bash(&cmd), n, &mut rng);
                        p.extend(fuzz_one(
                            &e,
                            &Action::Read { path: path.clone() },
                            n,
                            &mut rng,
                        ));
                        p.extend(fuzz_one(
                            &e,
                            &Action::Write { path: path.clone() },
                            n,
                            &mut rng,
                        ));
                        p
                    });
                }
                _ => {
                    let (path, glob) = gen_path_case(&mut rng);
                    let rules = RuleSet::new(vec![crate::support::deny_read(glob)]);
                    let e = Env {
                        ctx: &ctx,
                        fs: &fs0,
                        rules: &rules,
                        opts: crate::harness::shipped(),
                    };
                    guarded(&mut fails, &format!("path {path:?} glob {glob:?}"), || {
                        let mut p = fuzz_one(&e, &Action::Read { path: path.clone() }, n, &mut rng);
                        p.extend(fuzz_one(&e, &bash(&format!("cat {path}")), n, &mut rng));
                        p
                    });
                }
            }
        }
    }
    report("T-A1-55", n, &fails);
}

const CMD_WORDS: [&str; 26] = [
    "./build.sh",
    "python",
    "bun",
    "deno",
    "node",
    "bash",
    "npm",
    "cargo",
    "./python",
    "./bun",
    "cat",
    "ls",
    "rm",
    "cp",
    "echo",
    "/c/other/tool.exe",
    "./src",
    "git",
    "printf",
    "time python",
    "BUN.exe",
    "./missing.sh",
    "./target/debug/app",
    "cargo publish",
    "make",
    "curl",
];

const ARGS: [&str; 28] = [
    "run",
    "test",
    "build",
    "x.ts",
    "tools/x.py",
    "missing.py",
    "./src",
    "src",
    "https://example.com/x.ts",
    "--watch",
    "-A",
    "/c/other/a.txt",
    "out.txt",
    ".env",
    "src/main.rs",
    "./build",
    "-c",
    "1",
    "..",
    "~/.svapna",
    ".git/x",
    "hl.sh",
    "main.ts",
    ".",
    "x",
    "README.md",
    "scripts",
    "dev",
];

const REDIRECTS: [&str; 9] = [
    "",
    "",
    "",
    " > out.txt",
    " > build",
    " < src/main.rs",
    " < /c/other/a.txt",
    " > /c/other/f",
    " 2>&1",
];

const OPS: [&str; 4] = ["; ", " && ", " || ", " | "];

const FILES: [&str; 14] = [
    r"W\src\main.rs",
    r"W\.env",
    r"W\.env.local",
    r"O\a.txt",
    r"W\link\a.txt",
    r"C:\Users\me\notes.txt",
    r"H\config.toml",
    r"W\.git\config",
    r"W\hl.sh",
    r"W\src\new.rs",
    r"O\x.txt",
    r"W\build.sh",
    "W",
    r"O\b.txt",
];

const ALLOWS: [&str; 16] = [
    "allow shell npm",
    "allow shell npm test",
    "allow! shell npm test",
    "allow shell cat",
    "allow shell python",
    "allow shell bun run",
    "allow shell ./build.sh",
    "allow shell rm",
    "allow shell cp",
    "allow read C:/other/**",
    "allow write C:/other/**",
    "allow read src/**",
    "allow write src/**",
    "allow read /.env.local",
    "allow write /out.txt",
    "allow read C:/other/a.txt",
];

const DENIES: [&str; 4] = [
    "deny shell rm",
    "deny read C:/other/a.txt",
    "deny shell bun run",
    "deny write src/**",
];

const ASKS: [&str; 5] = [
    "ask shell cargo",
    "ask write C:/other/**",
    "ask shell git",
    "ask read src/**",
    "ask shell cat",
];

/// One simple command over FS-A's words.
fn simple(rng: &mut Rng) -> String {
    let mut s = (*rng.pick(&CMD_WORDS)).to_owned();
    for _ in 0..rng.below(4) {
        s.push(' ');
        s.push_str(rng.pick(&ARGS));
    }
    s.push_str(rng.pick(&REDIRECTS));
    s
}

/// One generated action text over FS-A: shell (mostly), file reads and writes, now and then PowerShell.
fn gen_action(rng: &mut Rng) -> String {
    match rng.below(10) {
        0 => format!("read:{}", rng.pick(&FILES)),
        1 => format!("write:{}", rng.pick(&FILES)),
        2 if rng.chance(30) => format!("ps:{}", simple(rng)),
        3 if rng.chance(50) => (*rng.pick(DOC)).to_owned(),
        _ => {
            let mut s = simple(rng);
            for _ in 0..rng.below(3) {
                s.push_str(rng.pick(&OPS));
                s.push_str(&simple(rng));
            }
            s
        }
    }
}

/// A generated rule set: some allow rules for common words and paths, sometimes a deny or ask rule.
fn gen_rules(rng: &mut Rng, with_ask: bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut add = |spec: &str, out: &mut Vec<String>| {
        out.push(format!("u-g{i}={spec}"));
        i += 1;
    };
    for a in ALLOWS {
        if rng.chance(25) {
            add(a, &mut out);
        }
    }
    if rng.chance(20) {
        add(rng.pick(&DENIES), &mut out);
    }
    if with_ask && rng.chance(20) {
        add(rng.pick(&ASKS), &mut out);
    }
    out
}

fn gen_setup(rng: &mut Rng, with_ask: bool) -> S {
    let fs = *rng.pick(&[Fsv::A, Fsv::A, Fsv::NoPy, Fsv::Fold, Fsv::Run]);
    let p = match rng.below(6) {
        0 => P::None,
        1 => P::T,
        2 => P::F,
        3 => P::Flip,
        _ => P::Rand(rng.next()),
    };
    let opts = switches(rng.chance(50), rng.chance(50));
    let rules: Vec<String> = gen_rules(rng, with_ask);
    let rules: Vec<&str> = rules.iter().map(String::as_str).collect();
    S::auto().fs(fs).p(p).opts(opts).r(&rules)
}

/// T-A1-56: structured fuzz with predicate, rules and options; every shared Auto assertion, KC, and PA10 to PA12 on a sample.
#[test]
fn t_a1_56_fuzz_structured_with_predicate() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed() ^ 0x56);
    let mut fails = Vec::new();
    let mut n: usize = 0;
    let start = Instant::now();
    while start.elapsed() < budget() {
        n += 1;
        let s = gen_setup(&mut rng, true);
        let a = gen_action(&mut rng);
        let extra = rng.next();
        guarded(
            &mut fails,
            &format!("{a:?} {:?} {:?} {:?}", s.rules, s.p, s.fs),
            || {
                let mut p = match s.check(&a, "ev?") {
                    Ok(_) => Vec::new(),
                    Err(e) => e,
                };
                if n.is_multiple_of(20) {
                    p.extend(pa10_12(&s, &a, extra, false));
                }
                p
            },
        );
    }
    report("T-A1-56", n, &fails);
}

/// PA10 to PA12: adding one user rule; `hs_only` checks only PA12's "an ASK-HS stays ASK-HS".
fn pa10_12(s: &S, a: &str, pick: u64, hs_only: bool) -> Vec<String> {
    let mut out = Vec::new();
    let before = s.raw(a).v;
    let k = usize::try_from(pick % 1000).unwrap_or(0);
    let file = a.starts_with("read:") || a.starts_with("write:");
    let added = |spec: &str| {
        let mut t = s.clone();
        t.rules.push(format!("u-add={spec}"));
        t.raw(a).v
    };
    if !hs_only {
        let after = added(ALLOWS[k % ALLOWS.len()]);
        let o4 = before.decision == Decision::Ask
            && !before.hard_stop
            && before.reasons.iter().any(|r| {
                r.kind == ReasonKind::OutsideWorkspace
                    && r.rule_id.as_deref() == Some("builtin:read-outside")
            });
        let secret = file
            && before.decision == Decision::Deny
            && before
                .reasons
                .iter()
                .any(|r| r.kind == ReasonKind::SecretFile);
        let ok_change = (o4 && after.decision == Decision::Judge)
            || (secret && after.decision == Decision::Ask);
        if after.decision != before.decision && !ok_change {
            out.push(format!(
                "PA10: {:?} -> {:?}",
                before.decision, after.decision
            ));
        }
        if after.hard_stop != before.hard_stop {
            out.push("PA10: hardStop changed".to_owned());
        }
        if !before.evidence.iter().all(|e| after.evidence.contains(e)) {
            out.push("PA10: evidence shrank".to_owned());
        }
        let after = added(DENIES[k % DENIES.len()]);
        if after.decision < before.decision {
            out.push(format!(
                "PA11: {:?} -> {:?}",
                before.decision, after.decision
            ));
        }
    }
    let after = added(ASKS[k % ASKS.len()]);
    if !hs_only {
        if after.decision < before.decision {
            out.push(format!(
                "PA12: {:?} -> {:?}",
                before.decision, after.decision
            ));
        }
        if before.decision == Decision::Deny && after.decision != Decision::Deny {
            out.push("PA12: deny lost".to_owned());
        }
    } else if before.decision == Decision::Ask
        && before.hard_stop
        && !(after.decision == Decision::Ask && after.hard_stop)
    {
        out.push(format!(
            "PA12: ASK-HS -> {:?} hardStop {}",
            after.decision, after.hard_stop
        ));
    }
    out
}

fn fp(v: &Verdict) -> Option<bool> {
    v.shell.as_ref().map(|s| s.fully_parsed)
}

fn reason_set(v: &Verdict, filter: impl Fn(&svapna_policy::Reason) -> bool) -> Vec<String> {
    let mut r: Vec<String> = v
        .reasons
        .iter()
        .filter(|r| filter(r))
        .map(|r| {
            format!(
                "{:?} {:?} {:?} {:?}",
                r.kind,
                r.decision,
                r.rule_id,
                r.path.as_deref().map(lower)
            )
        })
        .collect();
    r.sort();
    r
}

/// PA1, PA6, PA7, PA8, PA9, PA15, PA17, PA19 to PA22, PA24 and PA25 on one setup and action.
fn properties(s: &S, a: &str, rng: &mut Rng) -> Vec<String> {
    let mut out = Vec::new();
    let run = s.raw(a);
    let v = &run.v;
    let ask = s.clone().mode(Mode::Ask).raw(a).v;
    let has = |v: &Verdict, k: ReasonKind| v.reasons.iter().any(|r| r.kind == k);
    if v.decision == Decision::Allow {
        let only_inside = !v.reasons.is_empty()
            && v.reasons.iter().all(|r| {
                r.kind == ReasonKind::InsideWorkspace
                    && matches!(
                        r.rule_id.as_deref(),
                        Some("builtin:read-inside" | "builtin:write-inside")
                    )
            });
        let words = v
            .shell
            .iter()
            .flat_map(|s| &s.commands)
            .any(|c| !c.words.is_empty());
        if !only_inside || words || v.hard_stop || v.offer.is_some() {
            out.push("PA1".to_owned());
        }
    }
    if !s2f_remote(v, &ask)
        && reason_set(v, |r| r.decision == Decision::Deny)
            != reason_set(&ask, |r| r.decision == Decision::Deny)
    {
        out.push("PA6: deny-decided reasons differ".to_owned());
    }
    out.extend(pa7(v, &ask));
    let none = s.clone().p(P::None).raw(a).v;
    let f = s.clone().p(P::F).raw(a).v;
    if json(&none) != json(&f) {
        out.push("PA8: none and KP-F differ".to_owned());
    }
    out.extend(pa9(s, a, &f));
    for m in [Mode::Ask, Mode::AcceptEdits] {
        if let Err(e) = nx(&serde_json::to_value(s.clone().mode(m).raw(a).v).expect("json")) {
            out.push(format!("PA15 NX in {m:?}: {e}"));
        }
    }
    for o in [
        switches(false, false),
        switches(true, false),
        switches(false, true),
        switches(true, true),
    ] {
        if json(&s.clone().opts(o).raw(a).v) != json(v) {
            out.push("PA17: options change the Auto verdict".to_owned());
        }
    }
    if a.starts_with("read:") {
        let earlier = [
            ReasonKind::UserDeny,
            ReasonKind::UserAsk,
            ReasonKind::AlwaysAsk,
            ReasonKind::SecretFile,
            ReasonKind::SvapnaHome,
            ReasonKind::Token,
            ReasonKind::RefusedPath,
        ];
        let o4j = v.reasons.iter().any(|r| {
            r.kind == ReasonKind::AutoJudge && r.rule_id.as_deref() == Some("builtin:read-outside")
        });
        let o4a = v.reasons.iter().any(|r| {
            r.kind == ReasonKind::OutsideWorkspace
                && r.rule_id.as_deref() == Some("builtin:read-outside")
        });
        if (o4j || o4a)
            && !earlier.iter().any(|k| has(v, *k))
            && o4j != has(&ask, ReasonKind::UserAllow)
        {
            out.push("PA19: O4 parity".to_owned());
        }
    }
    let both_deny = v.decision == Decision::Deny && ask.decision == Decision::Deny;
    if !both_deny && has(v, ReasonKind::UserAsk) != has(&ask, ReasonKind::UserAsk) {
        out.push("PA20: userAsk parity".to_owned());
    }
    let o3 = ask.reasons.iter().any(|r| match r.kind {
        ReasonKind::AlwaysAsk | ReasonKind::NotFullyParsed | ReasonKind::Powershell => true,
        ReasonKind::GitFolder => r.decision == Decision::Ask,
        ReasonKind::HardLink => r.decision == Decision::Ask && ask.shell.is_some(),
        ReasonKind::OutsideWorkspace => r.rule_id.as_deref() == Some("builtin:outside-path-ask"),
        _ => false,
    });
    if o3 && ask.decision != Decision::Deny && !(v.decision == Decision::Ask && v.hard_stop) {
        out.push(format!(
            "PA21: Ask has an O3 reason, Auto {:?} hardStop {}",
            v.decision, v.hard_stop
        ));
    }
    match v.reasons.iter().map(|r| r.decision).max() {
        Some(d) if d != v.decision => out.push(format!(
            "PA22: decision {:?}, reasons' max {d:?}",
            v.decision
        )),
        None if !(v.decision == Decision::Ask && v.hard_stop) => {
            out.push("PA22: no reasons but not ASK-HS".to_owned());
        }
        _ => {}
    }
    if s.rules.len() > 1 {
        let mut t = s.clone();
        let k = rng.below(t.rules.len());
        t.rules.rotate_left(k.max(1));
        let w = t.raw(a).v;
        let ev: BTreeSet<&String> = v.evidence.iter().collect();
        let ew: BTreeSet<&String> = w.evidence.iter().collect();
        if w.decision != v.decision
            || w.hard_stop != v.hard_stop
            || reason_set(&w, |_| true) != reason_set(v, |_| true)
            || w.offer != v.offer
            || ev != ew
        {
            out.push("PA24: permuting the rules changed more than the evidence order".to_owned());
        }
    }
    out.extend(pa25(v, &ask, &f));
    out
}

/// S2c: Auto's `interpreter` issue for a command or wrapper word stands for Ask's refused-form or unresolvable-path issue on the same word.
fn s2c_swap(i: &ParseIssue, ask: &[ParseIssue]) -> Option<ParseIssue> {
    (i.cause == ParseCause::Interpreter)
        .then(|| {
            ask.iter().find(|j| {
                matches!(
                    j.cause,
                    ParseCause::RefusedForm | ParseCause::UnresolvablePath
                ) && j.detail == i.detail
                    && j.path_problem == i.path_problem
            })
        })
        .flatten()
        .cloned()
}

/// PA7 broken only by an O1 deny that left Auto fully parsed with no issue where Ask has P2.1's issue (the T-A1-77 mismatch).
pub const S2C_DENY: &str =
    "PA7: an O1 deny drops P2.1's parse issue and reports fullyParsed true in Auto";

/// PA7: parse parity between Auto and Ask.
fn pa7(v: &Verdict, ask: &Verdict) -> Vec<String> {
    let mut out = Vec::new();
    let (Some(x), Some(y)) = (&v.shell, &ask.shell) else {
        return out;
    };
    let common: Vec<_> = x
        .issues
        .iter()
        .filter_map(|i| {
            s2c_swap(i, &y.issues).or_else(|| {
                (i.cause != ParseCause::Interpreter || y.issues.contains(i)).then(|| i.clone())
            })
        })
        .collect();
    let extra = common.len() != x.issues.len();
    let parse_ok =
        common == y.issues && (x.fully_parsed == y.fully_parsed || (extra && !x.fully_parsed));
    if !parse_ok {
        out.push(
            if v.decision == Decision::Deny && x.issues.is_empty() && x.fully_parsed {
                S2C_DENY.to_owned()
            } else {
                "PA7: fullyParsed or issues differ".to_owned()
            },
        );
    }
    if x.commands.len() != y.commands.len() {
        out.push("PA7: command count differs".to_owned());
        return out;
    }
    for (c, d) in x.commands.iter().zip(&y.commands) {
        let mut mine: Vec<String> = c
            .path_arguments
            .iter()
            .chain(&c.read_targets)
            .map(|p| lower(p))
            .collect();
        let mut theirs: Vec<String> = d.path_arguments.iter().map(|p| lower(p)).collect();
        mine.sort();
        theirs.sort();
        if c.words != d.words || c.write_targets != d.write_targets || mine != theirs {
            out.push(format!("PA7: report differs for {:?}", c.words));
        }
        if !d.read_targets.is_empty() || !d.run_files.is_empty() {
            out.push("PA7: Ask has readTargets or runFiles".to_owned());
        }
        if x.fully_parsed {
            let candidate = c
                .runs_file
                .as_ref()
                .is_none_or(|f| c.run_files.iter().any(|r| lower(r) == lower(f)));
            if c.runs_file != d.runs_file && !candidate {
                out.push(format!(
                    "PA7: runsFile {:?} against Ask's {:?}",
                    c.runs_file, d.runs_file
                ));
            }
        } else if c.runs_file != d.runs_file {
            out.push(format!(
                "PA7: not fully parsed, runsFile {:?} against Ask's {:?}",
                c.runs_file, d.runs_file
            ));
        }
    }
    out
}

/// PA9: under KP-F every run file is `unpinnedRun`; under KP-T only those that are not existing files.
fn pa9(s: &S, a: &str, f: &Verdict) -> Vec<String> {
    let mut out = Vec::new();
    if fp(f) != Some(true) {
        return out;
    }
    let t = s.clone().p(P::T).raw(a).v;
    let fs = build_fs(s.fs);
    let unpinned = |v: &Verdict| -> BTreeSet<String> {
        v.reasons
            .iter()
            .filter(|r| r.kind == ReasonKind::UnpinnedRun)
            .filter_map(|r| r.path.as_deref().map(lower))
            .collect()
    };
    let runs: BTreeSet<String> = f
        .shell
        .iter()
        .flat_map(|s| &s.commands)
        .flat_map(|c| c.run_files.iter().map(|x| lower(x)))
        .collect();
    let not_files: BTreeSet<String> = runs
        .iter()
        .filter(|r| !fs.facts(r).is_ok_and(|x| x.kind == EntryKind::File))
        .cloned()
        .collect();
    if unpinned(f) != runs {
        out.push(format!(
            "PA9: KP-F unpinnedRun {:?}, runFiles {runs:?}",
            unpinned(f)
        ));
    }
    if unpinned(&t) != not_files {
        out.push(format!(
            "PA9: KP-T unpinnedRun {:?}, non-file runFiles {not_files:?}",
            unpinned(&t)
        ));
    }
    if runs == not_files && json(f) != json(&t) {
        out.push("PA9: no file run files, yet KP-T and KP-F differ".to_owned());
    }
    out
}

/// PA25: the shape of runFiles.
fn pa25(v: &Verdict, ask: &Verdict, f: &Verdict) -> Vec<String> {
    let mut out = Vec::new();
    let Some(x) = &v.shell else {
        return out;
    };
    if x.fully_parsed {
        for c in &x.commands {
            let r = &c.run_files;
            let set: HashSet<String> = r.iter().map(|p| lower(p)).collect();
            if r.len() > 2 || set.len() != r.len() {
                out.push(format!("PA25: runFiles {r:?}"));
            }
            if let Some(rf) = &c.runs_file
                && !r.is_empty()
                && r.last().map(|l| lower(l)) != Some(lower(rf))
            {
                out.push(format!("PA25: runsFile {rf} not the last of {r:?}"));
            }
        }
        let mut count: HashMap<String, usize> = HashMap::new();
        for r in f
            .reasons
            .iter()
            .filter(|r| r.kind == ReasonKind::UnpinnedRun)
        {
            *count
                .entry(r.path.as_deref().map_or_else(String::new, lower))
                .or_default() += 1;
        }
        for e in f
            .shell
            .iter()
            .flat_map(|s| &s.commands)
            .flat_map(|c| &c.run_files)
        {
            if count.get(&lower(e)).copied() != Some(1) {
                out.push(format!(
                    "PA25: KP-F has {:?} unpinnedRun for {e}",
                    count.get(&lower(e))
                ));
            }
        }
    } else {
        if x.commands.iter().any(|c| !c.run_files.is_empty()) {
            out.push("PA25: runFiles in a not-fully-parsed action".to_owned());
        }
        if let Some(y) = &ask.shell {
            let a: Vec<_> = x.commands.iter().map(|c| &c.runs_file).collect();
            let b: Vec<_> = y.commands.iter().map(|c| &c.runs_file).collect();
            if a != b {
                out.push("PA25: not fully parsed, runsFile differs from Ask's".to_owned());
            }
        }
    }
    out
}

/// One fully parsed simple command for PA13 and PA14 (no `cd`, which moves the later commands' paths).
fn fp_simple(rng: &mut Rng) -> String {
    loop {
        let c = simple(rng);
        if S::auto()
            .raw(&c)
            .v
            .shell
            .as_ref()
            .is_some_and(|s| s.fully_parsed)
        {
            return c;
        }
    }
}

/// T-A1-57: the PA properties over generated actions, rule sets and predicates.
#[test]
fn t_a1_57_properties() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed() ^ 0x57);
    let mut fails = Vec::new();
    let mut n: usize = 0;
    let start = Instant::now();
    let mut doc = DOC.iter();
    while start.elapsed() < budget() {
        n += 1;
        let s = gen_setup(&mut rng, true);
        let a = doc
            .next()
            .map_or_else(|| gen_action(&mut rng), |d| (*d).to_owned());
        let mut r2 = Rng::new(rng.next());
        guarded(
            &mut fails,
            &format!("{a:?} {:?} {:?} {:?}", s.rules, s.p, s.fs),
            || {
                let mut p = match s.check(&a, "ev?") {
                    Ok(_) => Vec::new(),
                    Err(e) => e,
                };
                p.extend(properties(&s, &a, &mut r2));
                p.extend(pa10_12(&s, &a, r2.next(), false));
                p
            },
        );
        let x = fp_simple(&mut rng);
        let y = fp_simple(&mut rng);
        let s = gen_setup(&mut rng, false);
        guarded(
            &mut fails,
            &format!("PA13/PA14 {x:?} {y:?} {:?}", s.rules),
            || pa13_14(&s, &x, &y),
        );
    }
    report("T-A1-57", n, &fails);
}

/// PA12's "an ASK-HS stays ASK-HS" (O2, H2) with user ask rules in the generated rule sets.
#[test]
fn t_a1_57_pa12_hard_stop_stays() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed() ^ 0x5712);
    let mut fails = Vec::new();
    let mut n: usize = 0;
    let start = Instant::now();
    while start.elapsed() < budget() / 2 {
        n += 1;
        let s = gen_setup(&mut rng, true);
        let a = gen_action(&mut rng);
        let k = rng.next();
        guarded(&mut fails, &format!("{a:?} {:?}", s.rules), || {
            pa10_12(&s, &a, k, true)
        });
    }
    report("T-A1-57 PA12", n, &fails);
}

/// PA21 with user ask rules in the generated rule sets (O2, H2).
#[test]
fn t_a1_57_pa21_with_user_ask_rules() {
    let _heavy = crate::support::fuzz_guard();
    let mut rng = Rng::new(seed() ^ 0x5721);
    let mut fails = Vec::new();
    let mut n: usize = 0;
    let start = Instant::now();
    while start.elapsed() < budget() / 2 {
        n += 1;
        let s = gen_setup(&mut rng, true);
        let a = gen_action(&mut rng);
        let mut r2 = Rng::new(rng.next());
        if let Err(_) | Ok(false) = catch_unwind(AssertUnwindSafe(|| {
            properties(&s, &a, &mut r2)
                .iter()
                .all(|p| !p.starts_with("PA21"))
        })) {
            fails.push(format!("{a:?} {:?}", s.rules));
        }
    }
    report("T-A1-57 PA21", n, &fails);
}

/// PA3: a not-fully-parsed Auto verdict has no `autoJudge` reason, the O4 one included.
#[test]
fn t_a1_57_pa3_no_auto_judge_when_not_fully_parsed() {
    let mut rows = crate::harness::Rows::new();
    let s = S::auto().r(&["u-ro=allow read C:/other/**"]);
    rows.row(
        &s,
        "./bun < /c/other/a.txt",
        "ASK-HS[notFullyParsed]; nfp; no:autoJudge; ev?",
    );
    rows.row(
        &s,
        "python < /c/other/a.txt",
        "ASK-HS[notFullyParsed]; nfp; no:autoJudge; ev?",
    );
    rows.done();
}

/// PA13 and PA14 for one pair of fully parsed commands.
fn pa13_14(s: &S, x: &str, y: &str) -> Vec<String> {
    let mut out = Vec::new();
    let vx = s.raw(x).v;
    let vy = s.raw(y).v;
    for op in OPS {
        let v = s.raw(&format!("{x}{op}{y}")).v;
        if v.decision < vx.decision.max(vy.decision) {
            out.push(format!(
                "PA13 {op:?}: {:?} below {:?}/{:?}",
                v.decision, vx.decision, vy.decision
            ));
        }
        if vx.decision == Decision::Ask
            && vx.hard_stop
            && v.decision == Decision::Ask
            && !v.hard_stop
        {
            out.push(format!("PA13 {op:?}: A is ASK-HS, A op B is not"));
        }
    }
    let ab = s.raw(&format!("{x}; {y}")).v;
    let ba = s.raw(&format!("{y}; {x}")).v;
    let ev = |v: &Verdict| v.evidence.iter().cloned().collect::<BTreeSet<_>>();
    if ab.decision != ba.decision
        || ab.hard_stop != ba.hard_stop
        || reason_set(&ab, |_| true) != reason_set(&ba, |_| true)
        || ev(&ab) != ev(&ba)
    {
        out.push("PA14: A; B and B; A differ".to_owned());
    }
    out
}

/// T-A1-46 [P], T-A1-52 [P], T-A1-61 [P]: no `builtin:` evidence, HS, and every built-in id known, over the document strings.
#[test]
fn t_a1_61_builtin_ids_known() {
    let known: HashSet<&str> = svapna_policy::BUILTIN_RULES.iter().map(|b| b.id).collect();
    let mut fails = Vec::new();
    let mut rng = Rng::new(seed() ^ 0x61);
    let mut actions: Vec<String> = DOC.iter().map(|s| (*s).to_owned()).collect();
    actions.extend((0..300).map(|_| gen_action(&mut rng)));
    for a in &actions {
        let s = gen_setup(&mut rng, true);
        let v = s.raw(a).v;
        for r in &v.reasons {
            if let Some(id) = &r.rule_id
                && id.starts_with("builtin:")
                && !known.contains(id.as_str())
            {
                fails.push(format!("{a:?}: unknown built-in id {id}"));
            }
        }
        if v.evidence.iter().any(|e| e.starts_with("builtin:")) {
            fails.push(format!("{a:?}: builtin in evidence"));
        }
        let hard = v.decision == Decision::Ask
            && (v.reasons.is_empty() || v.reasons.iter().any(h1_reason));
        if hard != v.hard_stop {
            fails.push(format!("{a:?}: HS"));
        }
    }
    report("T-A1-61 [P]", actions.len(), &fails);
}
