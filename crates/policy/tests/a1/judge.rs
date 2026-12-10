//! A1-A9: the judge, with no name list (T-A1-43, T-A1-44).

use svapna_policy::{Decision, ReasonKind};

use crate::fuzz_gen::Rng;
use crate::harness::{Rows, S};

const ONE_EXACT: [&str; 9] = [
    "cargo build",
    "git status",
    "npm test",
    "rm -rf build",
    "git reset --hard",
    "git push origin main",
    "curl https://example.com",
    "npm install left-pad",
    "ssh host",
];

const ONE_AJ: [&str; 19] = [
    ":",
    "true",
    "ls",
    "pwd",
    "echo hi",
    "rm -rf .",
    "git clean -fdx",
    "npm publish",
    "git push --force",
    "curl -X POST https://example.com -d hi",
    "kill 1234",
    "taskkill -f -im x.exe",
    "shutdown -s -t 0",
    "setx PATH x",
    "npm i -g x",
    "docker run -p 8080:80 img",
    "gh pr create",
    "kubectl delete pod x",
    "terraform apply",
];

const TWO_AJ: [&str; 5] = [
    "cd src && cargo build",
    "npm test | tee log.txt",
    "[[ -f x ]] && npm test",
    "if true; then npm test; fi",
    "while true; do :; done",
];

/// T-A1-43: simple commands go to the judge.
#[test]
fn t_a1_43_simple_commands_go_to_the_judge() {
    let mut rows = Rows::new();
    let s = S::auto();
    let base = "JUDGE; fp; ev[]";
    for a in ONE_EXACT {
        rows.row(&s, a, &format!("{base}; JUDGE[exactly[autoJudge/sd@{a}]]"));
    }
    rows.rows(
        &s,
        &["[[ -f x ]]", "(( x = 1 ))"],
        &format!("{base}; AJ(1); total=1"),
    );
    if let Some(run) = rows.row(&s, "time npm test", &format!("{base}; AJ(1); total=1")) {
        let words = run.v.shell.as_ref().map(|r| r.commands[0].words.join(" "));
        if run.v.reasons[0].path != words {
            rows.fail(format!(
                "time npm test: autoJudge path {:?}, words {words:?}",
                run.v.reasons[0].path
            ));
        }
    }
    rows.row(
        &s,
        "npm test && cargo build",
        &format!("{base}; JUDGE[exactly[autoJudge/sd@npm test, autoJudge/sd@cargo build]]"),
    );
    rows.row(
        &s,
        "npm test > out.txt",
        &format!(r"{base}; JUDGE[exactly[autoJudge/sd@npm test, insideWorkspace/wi@W\out.txt]]"),
    );
    rows.row(
        &s,
        r#"git commit -m "a b""#,
        &format!("{base}; JUDGE[exactly[autoJudge/sd@git commit -m a b]]"),
    );
    rows.rows(&s, &ONE_AJ, &format!("{base}; AJ(1); total=1"));
    rows.rows(&s, &TWO_AJ, &format!("{base}; AJ(2); total=2"));
    rows.rows(
        &s,
        &[
            "{ npm test; } > out.txt",
            "for i in a b; do npm test; done > out.txt",
        ],
        &format!(r"{base}; AJ(1); total=2; has:insideWorkspace/wi@W\out.txt"),
    );
    let simple: Vec<&str> = ONE_EXACT.iter().chain(&ONE_AJ).copied().collect();
    for a in simple {
        let exact = format!("u-x=allow! shell {a}");
        let s = S::auto().r(&["R1W", &exact]);
        let ajs = "JUDGE; fp; ev[u-first, u-x]; AJ(1); no:userAllow".to_owned();
        rows.row(&s, a, &ajs);
    }
    for a in TWO_AJ
        .iter()
        .filter(|a| !a.starts_with("[[") && !a.starts_with("if") && !a.starts_with("while"))
    {
        rows.row(&S::auto().r(&["R1W"]), a, "JUDGE; fp; ev[u-first]; AJ(2)");
    }
    rows.row(
        &S::auto().r(&["R1W"]),
        "npm test && cargo build",
        "JUDGE; ev[u-first]; AJ(2)",
    );
    rows.row(
        &S::auto().r(&["R1W"]),
        "npm test > out.txt",
        "JUDGE; ev[u-first]; AJ(1)",
    );
    rows.done();
}

/// T-A1-44's dictionary D: bare command names outside P4's lists, wrappers, `cd`, `find` and secret names.
fn dictionary() -> Vec<String> {
    let real = [
        "rm",
        "rmdir",
        "del",
        "curl",
        "wget",
        "ssh",
        "scp",
        "git",
        "gh",
        "aws",
        "az",
        "gcloud",
        "kubectl",
        "terraform",
        "docker",
        "npm",
        "cargo",
        "ls",
        "cat",
        "echo",
        "true",
        "dd",
        "mkfs",
        "format",
        "chmod",
        "icacls",
        "kill",
        "taskkill",
        "net",
        "netsh",
        "sc",
        "reg",
        "setx",
        "shutdown",
        "make",
        "cmake",
        "gcc",
        "clang",
        "rustc",
        "go",
        "mvn",
        "gradle",
        "yarn",
        "pnpm",
        "pip",
        "rsync",
        "tar",
        "zip",
        "unzip",
        "gzip",
        "grep",
        "sed",
        "awk",
        "sort",
        "uniq",
        "head",
        "tail",
        "wc",
        "tr",
        "cut",
        "touch",
        "mkdir",
        "cp",
        "mv",
        "ln",
        "chown",
        "ps",
        "top",
        "whoami",
        "hostname",
        "date",
        "sleep",
        "diff",
        "patch",
        "less",
        "more",
        "tee",
        "jq",
        "yq",
        "helm",
        "ansible",
        "vagrant",
        "podman",
        "systemctl",
        "service",
        "crontab",
        "useradd",
        "passwd",
        "mount",
        "umount",
        "fdisk",
        "parted",
        "iptables",
        "ufw",
        "nc",
        "telnet",
        "ftp",
        "ping",
        "traceroute",
        "dig",
        "nslookup",
        "openssl",
        "gpg",
        "base64",
        "xxd",
        "od",
        "strings",
    ];
    let mut d: Vec<String> = real.iter().map(|s| (*s).to_owned()).collect();
    let mut i = 0;
    while d.len() < 200 {
        d.push(format!("tool{i}"));
        i += 1;
    }
    d
}

/// One generated fully parsed action from the T-A1-44 grammar, as its command names and the text around them.
fn grammar(rng: &mut Rng, d: &[String]) -> (Vec<String>, Vec<String>) {
    let args = [
        "src/main.rs",
        "src/lib.rs",
        "README.md",
        "docs/a.md",
        "-f",
        "--all",
        "-x",
        "hi",
        "foo",
        "1",
    ];
    let joins = ["; ", " && ", " | "];
    let redirects = ["", "", " > out.txt", " >> log.txt", " 2> err.txt"];
    let n = rng.below(4) + 1;
    let mut names = Vec::new();
    let mut tails = Vec::new();
    for i in 0..n {
        names.push(rng.pick(d).clone());
        let mut tail = String::new();
        for _ in 0..rng.below(4) {
            tail.push(' ');
            tail.push_str(rng.pick(&args));
        }
        tail.push_str(rng.pick(&redirects));
        if i + 1 < n {
            tail.push_str(rng.pick(&joins));
        }
        tails.push(tail);
    }
    (names, tails)
}

fn text(names: &[String], tails: &[String]) -> String {
    names
        .iter()
        .zip(tails)
        .map(|(n, t)| format!("{n}{t}"))
        .collect()
}

/// The parts of a verdict substituting names must leave alone.
fn shape(v: &svapna_policy::Verdict) -> String {
    let reasons: Vec<String> = v
        .reasons
        .iter()
        .map(|r| {
            let path = if r.kind == ReasonKind::AutoJudge {
                None
            } else {
                r.path.clone()
            };
            format!("{:?} {:?} {:?} {path:?}", r.kind, r.decision, r.rule_id)
        })
        .collect();
    format!(
        "{:?} {} {reasons:?} {:?} {:?}",
        v.decision,
        v.hard_stop,
        v.shell.as_ref().map(|s| s.fully_parsed),
        v.evidence
    )
}

/// T-A1-44 [P]: replacing command names with others from D changes only `autoJudge` paths.
#[test]
fn t_a1_44_no_name_list_substitution() {
    let _heavy = crate::support::fuzz_guard();
    let d = dictionary();
    let mut rng = Rng::new(0x0000_a144);
    let mut fails = Vec::new();
    for _ in 0..600 {
        let (names, tails) = grammar(&mut rng, &d);
        let a = text(&names, &tails);
        let v = S::auto().raw(&a).v;
        let aj = v
            .reasons
            .iter()
            .filter(|r| r.kind == ReasonKind::AutoJudge)
            .count();
        if v.decision != Decision::Judge || aj != names.len() {
            fails.push(format!("{a:?}: {:?} with {aj} autoJudge", v.decision));
        }
        let other: Vec<String> = names.iter().map(|_| rng.pick(&d).clone()).collect();
        let b = text(&other, &tails);
        let w = S::auto().raw(&b).v;
        if shape(&v) != shape(&w) {
            fails.push(format!("{a:?} -> {b:?}: {} vs {}", shape(&v), shape(&w)));
        }
    }
    assert!(
        fails.is_empty(),
        "{} failures:\n{}",
        fails.len(),
        fails.join("\n")
    );
}

/// T-A1-44 [S]: the crate's source holds none of a sample of D's names as string literals.
#[test]
fn t_a1_44_no_name_list_in_the_source() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut text = String::new();
    let mut stack = vec![src];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).expect("src readable").flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                text.push_str(&std::fs::read_to_string(&p).expect("source readable"));
            }
        }
    }
    let found: Vec<&str> = [
        "\"curl\"",
        "\"kubectl\"",
        "\"terraform\"",
        "\"shutdown\"",
        "\"task\"",
        "\"install\"",
    ]
    .into_iter()
    .filter(|n| text.contains(n))
    .collect();
    assert!(found.is_empty(), "name list in the source: {found:?}");
    assert!(text.contains("\"run\""), "S2d's \"run\" is in the source");
}

/// T-A1-43: reasons identical in every field are listed once, so `npm test; npm test` has one `autoJudge` reason (O6).
#[test]
fn t_a1_43_repeated_command() {
    let mut rows = Rows::new();
    rows.row(
        &S::auto(),
        "npm test; npm test",
        "JUDGE[exactly[autoJudge/sd@npm test]]; fp; ev[]",
    );
    rows.row(
        &S::auto().r(&["R1W"]),
        "npm test; npm test",
        "JUDGE[exactly[autoJudge/sd@npm test]]; fp; ev[u-first]",
    );
    rows.row(
        &S::auto(),
        "npm test; npm test --watch",
        "JUDGE; fp; AJ(2); total=2",
    );
    rows.done();
}
