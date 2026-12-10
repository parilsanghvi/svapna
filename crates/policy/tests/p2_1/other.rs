//! Other rules that need their own case (T-P2.1-059 to 076, 080).

use std::time::{Duration, Instant};

use svapna_policy::{
    Action, Decision, EntryKind, Mode, ParseCause as C, PathFacts, Rule, RulePattern, RuleSet,
    RuleSource, ShellKind, ToolClass,
};

use crate::a13_grammar::p8_bound;
use crate::support::{
    Allow, Ask, Deny, K, PROFILE, Rows, T, allow_read, allow_sh, allow_sh_exact, allow_write,
    ask_read, ask_sh, ask_write, deny_read, deny_sh, deny_write, fs0, fully_parsed, has, has_cause,
    has_rule, path_args, runs_files, w, write_targets,
};

/// T-P2.1-059 (P3, P4, W12, W21, Open 3): known and unknown words.
#[test]
fn t059_known_and_unknown_words() {
    let t = T::new().rules(vec![
        allow_sh("cat"),
        allow_sh("ls"),
        allow_sh("rm"),
        allow_sh("npm test"),
    ]);
    let mut out = Rows::new();
    for cmd in [r#"cat "*.rs""#, r"cat \*.rs", "cat '[a]'", "cat $'x'"] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow && fully_parsed(&v), cmd, &v);
    }
    for cmd in [
        "cat $X",
        "cat ${X}",
        r#"cat "$X""#,
        "cat ${HOME:-x}",
        "cat $((1+2))",
        "cat {a,b}",
        "cat a{1..3}",
        "ls *.rs",
        "rm *.tmp",
        "cat ?.rs",
        "cat [ab].rs",
        "cat a*b",
        "cat ~/*.txt",
        "cat $1",
        "cat $@",
        "cat $?",
        "npm test --flag=$X",
        "npm test -$X",
        "npm test --x=*.rs",
        "npm test 2>$LOG",
    ] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::NotFullyParsed]);
    }
    out.done();
}

/// T-P2.1-060 (P4 first bullet, N5): parser errors.
#[test]
fn t060_parser_errors() {
    let t = T::new().rules(vec![allow_sh("ls"), allow_sh("echo")]);
    let mut out = Rows::new();
    for cmd in [
        "ls ((",
        "if then fi",
        "echo )",
        ";;",
        "|",
        "&& ls",
        "ls |",
        "ls &&",
        "case x in",
        "for do done",
        "{ ls",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Ask && has_cause(&v, C::ParseError), cmd, &v);
    }
    let v = t.bash("ls }");
    out.check(
        fully_parsed(&v) && path_args(&v) == [w("}").to_lowercase()],
        "ls }",
        &v,
    );
    out.done();
}

/// T-P2.1-061 (P6, L2, R4, W16, W21): wrappers.
#[test]
fn t061_wrappers() {
    let t = T::new().rules(vec![allow_sh("npm test")]);
    let mut out = Rows::new();
    for cmd in [
        "time npm test",
        "nice npm test",
        "nice -n 10 npm test",
        "timeout 5 npm test",
        "timeout 5s npm test",
        "timeout 1.5m npm test",
        "command npm test",
        "time timeout 5 command npm test",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow && v.offer.is_none(), cmd, &v);
    }
    for cmd in [
        "time -p npm test",
        "nice -10 npm test",
        "nice -n x npm test",
        "nice --adjustment=5 npm test",
        "timeout -k 1 5 npm test",
        "timeout --foreground 5 npm test",
        "timeout npm test",
        "command -v npm",
        "command -p npm test",
        "env npm test",
        "env",
        "timeout 5",
        "time -p timeout 5 npm test",
    ] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::NotFullyParsed]);
    }
    let v = t.bash("time");
    out.check(
        v.decision == Ask && v.offer.is_none(),
        "time alone (nothing to run) asks",
        &v,
    );
    let v = T::new().rules(vec![deny_sh("rm")]).bash("time rm -rf x");
    out.expect("time rm -rf x", &v, Deny, &[K::UserDeny]);
    let tp = T::new().rules(vec![deny_sh("git push")]);
    let v = tp.bash("nice -n 5 git push");
    out.expect("nice -n 5 git push", &v, Deny, &[K::UserDeny]);
    let v = tp.bash("timeout 5 bash -c 'git push'");
    out.expect("timeout 5 bash -c 'git push'", &v, Deny, &[K::UserDeny]);
    let v = T::new()
        .rules(vec![allow_sh("./build.sh")])
        .bash("time ./build.sh");
    out.check(
        v.decision == Allow && runs_files(&v) == [w("build.sh").to_lowercase()],
        "time ./build.sh",
        &v,
    );
    out.done();
}

/// T-P2.1-061 (P6, W21 for Q22): `nice -n` with a negative value is not one of the forms P6 unwraps.
#[test]
fn t061_nice_negative_not_unwrapped() {
    let v = T::new()
        .rules(vec![allow_sh("npm test")])
        .bash("nice -n -5 npm test");
    assert_eq!(v.decision, Ask, "{v:?}");
    assert!(!fully_parsed(&v));
}

/// T-P2.1-062 (A1, W21 for Q44): `git@host:path` is a `name@version`-shaped word, not a path.
#[test]
fn t062_git_ssh_url_is_not_a_path() {
    let v = T::new()
        .rules(vec![allow_sh("git")])
        .bash("git clone git@github.com:x/y.git");
    assert!(fully_parsed(&v), "{v:?}");
    assert_eq!(v.decision, Allow);
}

/// T-P2.1-062 (A1, A2, F4, W1, W2, W21, W22): which words are path arguments.
#[test]
fn t062_path_arguments() {
    let rows: [(&str, &[&str], Decision, Option<svapna_policy::ReasonKind>); 20] = [
        ("npm test", &["test"], Allow, None),
        ("git log origin/main", &[r"origin\main"], Allow, None),
        ("curl https://x.y/z", &[], Allow, None),
        ("npm i @types/node", &[], Allow, None),
        ("npm i lodash@4.17.21", &[], Allow, None),
        ("npm i ./pkg", &["pkg"], Allow, None),
        ("tool --out=dist/x", &[r"dist\x"], Allow, None),
        ("tool --out=x", &[], Allow, None),
        ("tool --out=~/x", &[], Ask, Some(K::OutsideWorkspace)),
        ("tool --cfg=C:/x", &[], Ask, Some(K::OutsideWorkspace)),
        ("tool --cfg=.hidden", &[".hidden"], Allow, None),
        ("tool -o ../x", &[], Ask, Some(K::OutsideWorkspace)),
        ("tar -xf a.tar -C /c/Users/me", &[], Ask, Some(K::AlwaysAsk)),
        ("cat -- -x", &["-x"], Allow, None),
        ("cat -", &[], Allow, None),
        ("echo a:b", &[], Ask, Some(K::NotFullyParsed)),
        ("npm run build:prod", &[], Allow, None),
        ("git show HEAD:README.md", &[], Allow, None),
        ("docker run -p 8080:80 img", &[], Allow, None),
        ("echo C:", &[], Ask, Some(K::NotFullyParsed)),
    ];
    let mut out = Rows::new();
    for (cmd, paths, d, kind) in rows {
        let first = cmd.split(' ').next().unwrap_or(cmd);
        let mut rules = vec![allow_sh(first)];
        if cmd.starts_with("npm i") {
            rules.push(allow_sh("npm i"));
        }
        let v = T::new().rules(rules).bash(cmd);
        let got = path_args(&v);
        let paths_ok = paths.iter().all(|p| got.contains(&w(p).to_lowercase()))
            && (!paths.is_empty()
                || d != Allow
                || got
                    .iter()
                    .all(|g| !g.contains(':') || g.starts_with("c:\\w\\repo")));
        let kind_ok = kind.is_none_or(|k| has(&v, k));
        out.check(v.decision == d && kind_ok && paths_ok, cmd, &v);
    }
    let v = T::new().rules(vec![allow_sh("tool")]).bash("tool --out=x");
    out.check(
        path_args(&v).is_empty(),
        "tool --out=x has no path argument",
        &v,
    );
    let v = T::new()
        .rules(vec![allow_sh("echo")])
        .bash(r#"echo "//comment" >> a.js"#);
    out.check(
        v.decision == Ask && !fully_parsed(&v) && v.offer.is_none() && v.decision != Deny,
        "echo //comment >> a.js (W2)",
        &v,
    );
    out.done();
}

/// T-P2.1-063 (A3, F2, E4, W8, W9, W21, W22): redirect targets.
#[test]
fn t063_redirect_targets() {
    let t = T::new().rules(vec![allow_sh("echo"), allow_sh("cat")]);
    let mut out = Rows::new();
    for op in [">", ">>", ">|", "&>", "&>>", "2>", "5>", ">&"] {
        let cases: [(&str, Decision, svapna_policy::ReasonKind); 6] = [
            (".env", Deny, K::SecretFile),
            ("out.txt", Ask, K::DefaultAsk),
            (".git/x", Deny, K::GitFolder),
            ("~/.svapna/x", Ask, K::AlwaysAsk),
            ("hl.txt", Deny, K::HardLink),
            ("../x", Ask, K::OutsideWorkspace),
        ];
        for (target, d, k) in cases {
            let cmd = format!("echo hi {op} {target}");
            let v = t.bash(&cmd);
            out.expect(&cmd, &v, d, &[k]);
        }
        let v = t.bash(&format!("echo hi {op} out.txt"));
        out.check(
            write_targets(&v) == [w("out.txt").to_lowercase()],
            &format!("echo hi {op} out.txt write target"),
            &v,
        );
    }
    let v = t.bash("cat < src/main.rs");
    out.check(v.decision == Allow, "cat < src/main.rs", &v);
    let v = t.bash("cat < .env");
    out.expect("cat < .env", &v, Deny, &[K::SecretFile]);
    let v = t.bash("cat < ~/notes.txt");
    out.expect("cat < ~/notes.txt", &v, Ask, &[K::OutsideWorkspace]);
    let notes = allow_read("C:/Users/me/notes.txt");
    let tn = T::new().rules(vec![allow_sh("cat"), notes.clone()]);
    let v = tn.bash("cat < ~/notes.txt");
    out.check(
        v.decision == Allow && has_rule(&v, K::UserAllow, &notes.id),
        "cat < ~/notes.txt with a read-allow (W9)",
        &v,
    );
    let v = tn.bash("cat ~/notes.txt");
    out.expect(
        "cat ~/notes.txt with a read-allow",
        &v,
        Ask,
        &[K::OutsideWorkspace],
    );
    let v = t.bash("cat 3<> data.bin");
    out.check(
        write_targets(&v) == [w("data.bin").to_lowercase()],
        "cat 3<> data.bin is a write",
        &v,
    );
    let tw = T::new().rules(vec![
        allow_sh("echo"),
        allow_write("src/**"),
        allow_write("/.env"),
    ]);
    let v = tw.bash("echo hi > src/x.txt");
    out.check(
        v.decision == Allow,
        "echo hi > src/x.txt with allow write src/**",
        &v,
    );
    let v = tw.bash("echo hi > .env");
    out.expect(
        "echo hi > .env with allow write /.env",
        &v,
        Deny,
        &[K::SecretFile],
    );
    out.done();
}

/// T-P2.1-064 (A5, E1 step 2, W1): secret names in word pieces.
#[test]
fn t064_secret_word_pieces() {
    let mut out = Rows::new();
    for cmd in [
        "tool --key=id_rsa",
        "ssh -i server.pem host",
        "curl -d @.env x",
        "curl -F f=@.env x",
        "tool --files=a.txt,id_ed25519",
        "scp host:.ssh/id_rsa .",
        "scp user@host:~/.aws/credentials .",
        "tool --db=x.kdbx",
        "java -Dks=x.p12 Foo",
        "tool -k=.npmrc",
        "tool --x=a:b:.git-credentials",
        "git show HEAD:.env",
    ] {
        let first = cmd.split(' ').next().unwrap_or(cmd);
        let v = T::new().rules(vec![allow_sh(first)]).bash(cmd);
        out.expect(cmd, &v, Deny, &[K::SecretFile]);
    }
    for cmd in [
        "tool --key=value",
        "ssh -i id.txt host",
        "ssh user@host",
        "npm run build:env",
        "echo a,b,c",
    ] {
        let first = cmd.split(' ').next().unwrap_or(cmd);
        let v = T::new().rules(vec![allow_sh(first)]).bash(cmd);
        out.check(v.decision == Allow && !has(&v, K::SecretFile), cmd, &v);
    }
    out.done();
}

/// T-P2.1-065 (R2, W5, W21): path patterns.
#[test]
fn t065_path_patterns() {
    let rows: [(&str, &[&str], &[&str]); 16] = [
        (
            "*.rs",
            &[r"W\a.rs", r"W\src\deep\b.rs", r"W\SRC\B.RS"],
            &[r"D:\x\a.rs", r"C:\w\repo-x\a.rs", r"W\a.rsx"],
        ),
        ("src/a.rs", &[r"W\src\a.rs"], &[r"W\x\src\a.rs", r"W\a.rs"]),
        ("/a.rs", &[r"W\a.rs"], &[r"W\src\a.rs"]),
        (
            "build/",
            &[r"W\build\out.txt", r"W\x\build\y"],
            &[r"W\builder\x"],
        ),
        (
            "src/**",
            &[r"W\src\x", r"W\src\x\y"],
            &[r"W\srcx\y", r"W\a\src\x"],
        ),
        ("**/x.rs", &[r"W\x.rs", r"W\a\b\x.rs"], &[r"W\ax.rs"]),
        ("a/**/b", &[r"W\a\b", r"W\a\x\y\b"], &[r"W\a\bc"]),
        ("?.rs", &[r"W\a.rs", r"W\s\b.rs"], &[r"W\ab.rs"]),
        ("src/*.rs", &[r"W\src\a.rs"], &[r"W\src\sub\a.rs"]),
        ("[ab].rs", &[r"W\a.rs", r"W\B.rs"], &[r"W\c.rs"]),
        ("SRC/A.RS", &[r"W\src\a.rs"], &[]),
        (r"src\a.rs", &[r"W\src\a.rs"], &[]),
        (
            "~/notes/*.md",
            &[r"C:\Users\me\notes\a.md"],
            &[r"W\notes\a.md"],
        ),
        ("C:/data/**", &[r"C:\data\x\y"], &[r"D:\data\x"]),
        (r"c:\data\**", &[r"C:\data\x"], &[]),
        (
            "D:/elsewhere/*.txt",
            &[r"D:\elsewhere\b.txt"],
            &[r"D:\elsewhere\s\b.txt"],
        ),
    ];
    let expand = |p: &str| p.replacen('W', crate::support::W, 1);
    let mut out = Rows::new();
    for (glob, yes, no) in rows {
        let t = T::new().rules(vec![allow_write(glob)]);
        for p in yes {
            let v = t.write(&expand(p));
            out.check(v.decision == Allow, &format!("{glob} matches {p}"), &v);
        }
        for p in no {
            let v = t.write(&expand(p));
            out.check(v.decision == Ask, &format!("{glob} does not match {p}"), &v);
        }
    }
    if RuleSet::new(vec![allow_write("../repo-x/**")])
        .invalid()
        .len()
        != 1
    {
        out.fail("../repo-x/** should be reported invalid (W21)".into());
    }
    let t = T::new().rules(vec![allow_write("/src/[[]id].tsx")]);
    let v = t.write(&w(r"src\[id].tsx"));
    out.check(v.decision == Allow, "/src/[[]id].tsx matches [id].tsx", &v);
    let v = t.write(&w(r"src\i.tsx"));
    out.check(
        v.decision == Ask,
        "/src/[[]id].tsx does not match i.tsx",
        &v,
    );
    out.done();
}

/// T-P2.1-065 (R2, R6, W21 for Q38): a gitignore negation `!x` has no meaning for one rule and is reported invalid.
#[test]
fn t065_negation_reported_invalid() {
    assert_eq!(RuleSet::new(vec![allow_write("!x")]).invalid().len(), 1);
}

/// T-P2.1-066 (R3, W21): shell allow patterns.
#[test]
fn t066_shell_allow_patterns() {
    let mut out = Rows::new();
    let t = T::new().rules(vec![allow_sh("./build.sh"), allow_sh("cd")]);
    for cmd in [
        "./build.sh",
        r#""./build.sh""#,
        "././build.sh",
        "src/../build.sh",
        "/c/w/repo/build.sh",
        "C:/w/repo/build.sh",
        "./BUILD.SH",
        "./build.sh arg",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
    }
    for cmd in [
        "inlink/../build.sh",
        "build.sh",
        "bash ./build.sh",
        "cd src && ./build.sh",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Ask, cmd, &v);
    }
    let v = T::new()
        .rules(vec![allow_sh_exact("./build.sh")])
        .bash("./build.sh arg");
    out.check(v.decision == Ask, "exact ./build.sh with arg", &v);
    let tg = T::new().rules(vec![allow_sh("git log")]);
    for (cmd, d) in [
        ("git LOG", Ask),
        ("git log --oneline", Allow),
        ("git -p log", Ask),
    ] {
        let v = tg.bash(cmd);
        out.check(v.decision == d, cmd, &v);
    }
    let tn = T::new().rules(vec![allow_sh("npm run build")]);
    for (cmd, d) in [("npm run builds", Ask), ("npm run build --prod", Allow)] {
        let v = tn.bash(cmd);
        out.check(v.decision == d, cmd, &v);
    }
    let tr = T::new().rules(vec![allow_sh_exact("rm build/out.txt")]);
    for (cmd, d) in [("rm build/out.txt", Allow), ("rm ./build/out.txt", Ask)] {
        let v = tr.bash(cmd);
        out.check(v.decision == d, cmd, &v);
    }
    out.done();
}

/// T-P2.1-067 (R4, E1 steps 1 and 4, W9): user path rules against shell commands.
#[test]
fn t067_user_path_rules_in_shell() {
    let deny = deny_read("secrets/**");
    let ask = ask_write("*.lock");
    let t = T::new().rules(vec![
        deny.clone(),
        ask.clone(),
        allow_sh("cat"),
        allow_sh("echo"),
        allow_sh("cp"),
    ]);
    let mut out = Rows::new();
    for cmd in [
        "cat secrets/a",
        "echo secrets/a",
        r#"echo "see secrets/a""#,
        "cat ./secrets/../secrets/a",
    ] {
        let v = t.bash(cmd);
        out.check(
            v.decision == Deny && has_rule(&v, K::UserDeny, &deny.id),
            cmd,
            &v,
        );
    }
    for cmd in [
        "echo secrets-old/a",
        "echo notes-about-secrets",
        "echo Cargo.lock.bak",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
    }
    for cmd in ["cp x Cargo.lock", "echo Cargo.lock"] {
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && has_rule(&v, K::UserAsk, &ask.id),
            cmd,
            &v,
        );
    }
    let v = T::new()
        .rules(vec![deny_read("src/**")])
        .read(&w(r"inlink\main.rs"));
    out.expect("deny src/** through a junction", &v, Deny, &[K::UserDeny]);
    let v = T::new()
        .rules(vec![deny_read("longfilename.txt")])
        .read(&w("LONGFI~1.TXT"));
    out.expect("deny through an 8.3 name", &v, Deny, &[K::UserDeny]);
    out.done();
}

/// T-P2.1-068 (R5, F4, L1, W21): a shell path argument under `.git` asks.
#[test]
fn t068_git_path_argument() {
    let mut rules = Vec::new();
    for c in ["cp", "cat", "ls", "git", "echo"] {
        rules.push(allow_sh(c));
    }
    let t = T::new().rules(rules);
    let mut out = Rows::new();
    for cmd in [
        "cp x .git/hooks/pre-commit",
        "cat .git/config",
        "ls .GIT",
        "ls gl/",
        "cat sub/.git",
    ] {
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && has(&v, K::GitFolder) && v.offer.is_none(),
            cmd,
            &v,
        );
    }
    for cmd in ["ls .gitignore", "git status", "git add .github/x"] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
    }
    let v = t.bash("echo x > .git/x");
    out.expect("echo x > .git/x", &v, Deny, &[K::GitFolder]);
    out.done();
}

fn with_id(mut r: Rule, id: &str) -> Rule {
    id.clone_into(&mut r.id);
    r
}

/// T-P2.1-069 (R6, R1, W11, W21): rule validation.
#[test]
fn t069_rule_validation() {
    let mut out = Rows::new();
    let push = with_id(deny_sh("git push"), "not-a-uuid");
    let set = RuleSet::new(vec![push.clone()]);
    if set.invalid().len() != 1 {
        out.fail("bad id not reported".into());
    }
    let v = T::new().rules(vec![push]).bash("git push");
    out.expect("invalid deny not applied", &v, Ask, &[K::DefaultAsk]);
    let empty_id = with_id(allow_sh("npm test"), "");
    let v = T::new().rules(vec![empty_id.clone()]).bash("npm test");
    out.check(
        v.decision == Ask && RuleSet::new(vec![empty_id]).invalid().len() == 1,
        "empty id",
        &v,
    );
    let empty_glob = allow_read("");
    let v = T::new()
        .rules(vec![empty_glob.clone()])
        .read(r"C:\Users\me\notes.txt");
    out.check(
        v.decision == Ask && RuleSet::new(vec![empty_glob]).invalid().len() == 1,
        "empty glob",
        &v,
    );
    let empty_cmd = Rule {
        pattern: RulePattern::Shell {
            command: String::new(),
            args: Vec::new(),
            exact: false,
        },
        ..allow_sh("ls")
    };
    let v = T::new().rules(vec![empty_cmd.clone()]).bash("ls");
    out.check(
        v.decision == Ask && RuleSet::new(vec![empty_cmd]).invalid().len() == 1,
        "empty command",
        &v,
    );
    let bad_glob = allow_write("src/[");
    let v = T::new().rules(vec![bad_glob.clone()]).write(&w(r"src\a"));
    out.check(
        v.decision == Ask && RuleSet::new(vec![bad_glob]).invalid().len() == 1,
        "bad glob",
        &v,
    );
    for class in ["exec", "Read"] {
        let r = Rule {
            class: ToolClass::Unknown(class.into()),
            ..allow_read("x")
        };
        if RuleSet::new(vec![r]).invalid().len() != 1 {
            out.fail(format!("class {class} not reported"));
        }
    }
    let builtin_source = Rule {
        source: RuleSource::Builtin,
        ..allow_sh("ls")
    };
    if RuleSet::new(vec![builtin_source]).invalid().len() != 1 {
        out.fail("a user-list rule claiming builtin source not reported".into());
    }
    let ls = allow_sh("ls");
    let v = T::new()
        .rules(vec![with_id(allow_sh("cat"), "nope"), ls])
        .bash("ls");
    out.check(v.decision == Allow, "valid rule next to an invalid one", &v);
    for id in [
        "0190A000-0000-7000-8000-000000000001",
        "67e55044-10b1-426f-9247-bb680e5fe0c8",
        "00000000-0000-0000-0000-000000000000",
    ] {
        if !RuleSet::new(vec![with_id(allow_sh("ls"), id)])
            .invalid()
            .is_empty()
        {
            out.fail(format!("{id} should be a valid id (W21)"));
        }
    }
    let b = with_id(allow_sh("ls"), "builtin:x");
    if RuleSet::new(vec![b]).invalid().len() != 1 {
        out.fail("a user rule with a builtin: id should be invalid".into());
    }
    out.done();
}

/// T-P2.1-069 (R6, W21): of two rules with the same id, the second is reported invalid.
#[test]
fn t069_duplicate_ids() {
    let a = allow_sh("ls");
    let b = Rule {
        id: a.id.clone(),
        ..allow_sh("cat")
    };
    let set = RuleSet::new(vec![a, b]);
    assert_eq!(
        set.invalid().len(),
        1,
        "the second rule with the same id is reported"
    );
}

/// T-P2.1-070 (R6): rule display text is distinct and stable.
#[test]
fn t070_display_text() {
    let id = "0190a000-0000-7000-8000-000000000070";
    let rules = [
        with_id(allow_sh("git commit"), id),
        with_id(deny_sh("git commit"), id),
        with_id(ask_sh("git commit"), id),
        with_id(allow_sh_exact("git commit"), id),
        with_id(allow_read("src/**"), id),
        with_id(allow_write("src/**"), id),
        with_id(
            Rule {
                source: RuleSource::Builtin,
                ..allow_sh("git commit")
            },
            id,
        ),
        with_id(
            Rule {
                pattern: RulePattern::Shell {
                    command: "git".into(),
                    args: vec!["commit".into(), "-m".into(), "a b".into()],
                    exact: false,
                },
                ..allow_sh("git")
            },
            id,
        ),
    ];
    let texts: Vec<String> = rules.iter().map(ToString::to_string).collect();
    let again: Vec<String> = rules.iter().map(ToString::to_string).collect();
    assert_eq!(texts, again);
    assert_eq!(texts[0], "allow shell git commit");
    assert_eq!(texts[1], "deny shell git commit");
    assert_eq!(texts[2], "ask shell git commit");
    assert_eq!(texts[3], "allow shell git commit (exact)");
    assert_eq!(texts[4], "allow read src/**");
    assert_eq!(texts[5], "allow write src/**");
    assert_eq!(texts[7], "allow shell git commit -m 'a b'");
    let distinct: std::collections::BTreeSet<&String> = texts[..6]
        .iter()
        .chain(std::iter::once(&texts[7]))
        .collect();
    assert_eq!(distinct.len(), 7);
    let back: Rule =
        serde_json::from_str(&serde_json::to_string(&rules[7]).expect("json")).expect("reads");
    assert_eq!(back.to_string(), texts[7]);
}

/// T-P2.1-071 (E1, E2, N3): evaluation order.
#[test]
fn t071_evaluation_order() {
    let mut out = Rows::new();
    let v = T::new()
        .rules(vec![deny_read("src/**"), allow_read("src/**")])
        .read(&w(r"src\main.rs"));
    out.expect("deny over allow", &v, Deny, &[K::UserDeny]);
    for mode in [Mode::Ask, Mode::AcceptEdits] {
        let v = T::new()
            .rules(vec![deny_write("C:/Users/me/.svapna/**")])
            .mode(mode)
            .write(r"C:\Users\me\.svapna\x");
        out.expect(
            &format!("deny over always-ask ({mode:?})"),
            &v,
            Deny,
            &[K::UserDeny],
        );
    }
    let v = T::new().bash("cat ~/.svapna/.env");
    out.expect("secret before always-ask", &v, Deny, &[K::SecretFile]);
    let v = T::new()
        .rules(vec![allow_write("C:/Users/me/.svapna/**")])
        .mode(Mode::AcceptEdits)
        .write(r"C:\Users\me\.svapna\x");
    out.expect("always-ask over allow (E2)", &v, Ask, &[K::AlwaysAsk]);
    let v = T::new()
        .rules(vec![ask_read("docs/**"), allow_read("docs/**")])
        .read(&w(r"docs\a.md"));
    out.expect("ask over allow", &v, Ask, &[K::UserAsk]);
    let v = T::new()
        .rules(vec![allow_write("src/**")])
        .write(&w(r"src\a.rs"));
    out.expect("allow over default", &v, Allow, &[K::UserAllow]);
    let v = T::new()
        .rules(vec![deny_write("src/**")])
        .mode(Mode::AcceptEdits)
        .write(&w(r"src\a.rs"));
    out.expect("deny over accept edits", &v, Deny, &[K::UserDeny]);
    let v = T::new()
        .rules(vec![allow_sh("rm"), deny_sh("rm")])
        .bash("rm -rf ~");
    out.expect(
        "shell deny over allow and always-ask",
        &v,
        Deny,
        &[K::UserDeny],
    );
    let v = T::new()
        .rules(vec![allow_read("D:/elsewhere/a.txt")])
        .read(&w(r"link\a.txt"));
    out.expect(
        "file read outside allowed by a rule",
        &v,
        Allow,
        &[K::UserAllow],
    );
    let v = T::new()
        .rules(vec![allow_read("C:/Users/me/notes.txt"), allow_sh("cat")])
        .bash("cat ~/notes.txt");
    out.expect(
        "shell argument outside, no rule lifts it",
        &v,
        Ask,
        &[K::OutsideWorkspace],
    );
    out.done();
}

/// T-P2.1-072 (E3, MO): Accept edits changes only step 6's inside write.
#[test]
fn t072_accept_edits_scope() {
    let mut out = Rows::new();
    let pairs: Vec<(String, Vec<Rule>, Action)> = vec![
        (
            "read notes".into(),
            vec![],
            Action::Read {
                path: format!(r"{PROFILE}\notes.txt"),
            },
        ),
        (
            "write outside".into(),
            vec![],
            Action::Write {
                path: r"D:\elsewhere\x.txt".into(),
            },
        ),
        (
            "write H".into(),
            vec![],
            Action::Write {
                path: r"C:\Users\me\.svapna\x".into(),
            },
        ),
        (
            "write docs with ask".into(),
            vec![ask_write("docs/**")],
            Action::Write {
                path: w(r"docs\a.md"),
            },
        ),
        (
            "write .git".into(),
            vec![],
            Action::Write {
                path: w(r".git\config"),
            },
        ),
        (
            "write .env".into(),
            vec![],
            Action::Write { path: w(".env") },
        ),
    ];
    for (label, rules, action) in pairs {
        let a = T::new().rules(rules.clone()).mode(Mode::Ask).eval(&action);
        let b = T::new().rules(rules).mode(Mode::AcceptEdits).eval(&action);
        out.check(
            a.decision == b.decision,
            &format!("{label}: same in both modes"),
            &b,
        );
    }
    let a = T::new().write(&w(r"src\a.rs"));
    let b = T::new().mode(Mode::AcceptEdits).write(&w(r"src\a.rs"));
    out.check(
        a.decision == Ask && has(&a, K::DefaultAsk),
        "src/a.rs in ask",
        &a,
    );
    out.check(
        b.decision == Allow && has(&b, K::AcceptEdits),
        "src/a.rs in acceptEdits",
        &b,
    );
    out.done();
}

/// T-P2.1-073 (F3, V1, W11): reasons name their rules.
#[test]
fn t073_reasons_name_rules() {
    let mut out = Rows::new();
    let u3 = deny_sh("git push");
    let v = T::new().rules(vec![u3.clone()]).bash("git push");
    out.check(has_rule(&v, K::UserDeny, &u3.id), "(b) userDeny id", &v);
    let u4 = ask_sh("git commit");
    let v = T::new().rules(vec![u4.clone()]).bash("git commit -m x");
    out.check(has_rule(&v, K::UserAsk, &u4.id), "(c) userAsk id", &v);
    let v = T::new().read(&w(".env"));
    let r = v.reasons.iter().find(|r| r.kind == K::SecretFile);
    out.check(
        r.is_some_and(|r| {
            r.rule_id
                .as_deref()
                .is_some_and(|id| id.starts_with("builtin:"))
                && r.path
                    .as_deref()
                    .is_some_and(|p| p.eq_ignore_ascii_case(&w(".env")))
        }),
        "(d) secretFile carries builtin id and path",
        &v,
    );
    let v = T::new().read(r"C:\Users\me\notes.txt");
    let r = v.reasons.iter().find(|r| r.kind == K::OutsideWorkspace);
    out.check(
        r.is_some_and(|r| {
            r.rule_id
                .as_deref()
                .is_some_and(|id| id.starts_with("builtin:"))
                && r.path.is_some()
        }),
        "(d) outsideWorkspace carries builtin id and path",
        &v,
    );
    out.done();
}

/// T-P2.1-073 (a) (F3, W11): with two matching allow rules, both ids are listed.
#[test]
fn t073_two_allow_rules_both_named() {
    let u1 = allow_sh("npm test");
    let u2 = allow_sh("npm");
    let v = T::new()
        .rules(vec![u1.clone(), u2.clone()])
        .bash("npm test");
    assert_eq!(v.decision, Allow);
    assert!(has_rule(&v, K::UserAllow, &u1.id), "{v:?}");
    assert!(has_rule(&v, K::UserAllow, &u2.id), "{v:?}");
}

/// T-P2.1-074 (V1, A1, A3, A4, W8, W21): the shell part of the verdict.
#[test]
fn t074_shell_report() {
    let t = T::new().rules(vec![allow_sh("cat"), allow_sh("./scripts/check.sh")]);
    let v = t.bash("cat src/main.rs > out.txt && ./scripts/check.sh src");
    let s = v.shell.as_ref().expect("shell");
    assert!(s.fully_parsed);
    assert_eq!(s.commands.len(), 2);
    assert_eq!(s.commands[0].words, ["cat", "src/main.rs"]);
    assert_eq!(s.commands[0].path_arguments, [w(r"src\main.rs")]);
    assert_eq!(s.commands[0].write_targets, [w("out.txt")]);
    assert!(s.commands[0].runs_file.is_none());
    assert_eq!(s.commands[1].words, ["./scripts/check.sh", "src"]);
    assert_eq!(s.commands[1].path_arguments, [w("src")]);
    assert_eq!(s.commands[1].write_targets, [] as [std::string::String; 0]);
    assert_eq!(
        s.commands[1].runs_file.as_deref(),
        Some(w(r"scripts\check.sh").as_str())
    );
    assert_eq!(v.decision, Ask);
    let v = t.bash("ls; bash -c x; eval y");
    let s = v.shell.as_ref().expect("shell");
    assert!(!s.fully_parsed);
    assert!(s.issues.len() >= 2, "{:?}", s.issues);
    assert_eq!(s.commands.len(), 3);
}

/// T-P2.1-075 (N5, I2, A2, W19, H16): resolver facts that make no sense.
#[test]
fn t075_odd_resolver_facts() {
    let odd = |final_path: Option<&str>, kind: EntryKind| PathFacts {
        kind,
        is_link: true,
        final_path: final_path.map(str::to_owned),
        remote_link: false,
        hard_links: 1,
    };
    let long = format!(r"D:\{}", "a".repeat(40_000));
    let variants: Vec<(&str, PathFacts)> = vec![
        ("relative", odd(Some(r"rel\x"), EntryKind::File)),
        ("unc", odd(Some(r"\\h\s\x"), EntryKind::File)),
        ("dotdot", odd(Some(r"C:\w\repo\..\y"), EntryKind::File)),
        ("long", odd(Some(&long), EntryKind::File)),
        ("orphan", odd(None, EntryKind::File)),
    ];
    let mut out = Rows::new();
    for (name, facts) in variants {
        let p = w("odd");
        let t = T::new()
            .fs(fs0().fixed(&p, facts))
            .rules(vec![allow_sh("cat")]);
        let vs = t.bash("cat odd");
        let vr = t.read(&p);
        if name == "unc" {
            out.expect("unc final (shell)", &vs, Deny, &[K::RefusedPath]);
            out.expect("unc final (read)", &vr, Deny, &[K::RefusedPath]);
        } else {
            out.check(
                vs.decision != Allow || name == "orphan" || name == "dotdot" || name == "long",
                &format!("{name} (shell)"),
                &vs,
            );
            out.check(
                vr.decision != Allow || name == "orphan" || name == "dotdot" || name == "long",
                &format!("{name} (read)"),
                &vr,
            );
        }
    }
    let cyc = fs0().link(&w("loop"), &w("loop"));
    let t = T::new().fs(cyc).rules(vec![allow_sh("cat")]);
    let v = t.bash("cat loop/x");
    out.check(v.decision != Allow, "cyclic link (shell)", &v);
    let v = t.read(&w(r"loop\x"));
    out.expect("cyclic link (read)", &v, Deny, &[K::RefusedPath]);
    let v = T::new().fs(fs0().err(r"C:\")).read(&w(r"src\new.rs"));
    out.expect(
        "error on the drive root (read)",
        &v,
        Deny,
        &[K::RefusedPath],
    );
    out.done();
}

/// Timed runs per size; the fastest counts (P8, development-process Testing).
const RUNS: usize = 7;

/// One raw evaluation's time.
fn time_once(t: &T, cmd: &str, rules: &RuleSet) -> Duration {
    let action = Action::Shell {
        command: cmd.to_owned(),
        shell_kind: ShellKind::Bash,
    };
    let start = Instant::now();
    let _ = t.raw_eval(&action, Mode::Ask, rules);
    start.elapsed()
}

/// One raw evaluation's time, the best of `RUNS` (P8).
fn time_one(t: &T, cmd: &str, rules: &RuleSet) -> Duration {
    (0..RUNS)
        .map(|_| time_once(t, cmd, rules))
        .min()
        .unwrap_or_default()
}

fn fit(text: &str, len: usize) -> String {
    let mut s: String = text.chars().cycle().take(len).collect();
    while s.ends_with(['\\', ' ']) {
        s.pop();
        s.push('a');
    }
    s
}

/// T-P2.1-076 (P8, P2.1-A13): judging is linear and a 100,000-character command is judged within the bound.
#[test]
fn t076_timing() {
    let _heavy = crate::support::timing_guard();
    let t = T::new();
    let shapes: Vec<(&str, String, RuleSet)> = vec![
        (
            "one long word",
            format!("echo {}", "a".repeat(99_995)),
            RuleSet::new(vec![]),
        ),
        ("simple commands", fit("a; ", 100_000), RuleSet::new(vec![])),
        ("pipeline", fit("a|", 100_000), RuleSet::new(vec![])),
        ("quoted words", fit("'a' ", 100_000), RuleSet::new(vec![])),
        (
            "path arguments",
            format!("cat {}", fit("src/main.rs ", 99_996)),
            RuleSet::new(vec![]),
        ),
        (
            "raw text, one user deny rule that never matches",
            fit("w a b c d e f g h ", 100_000),
            RuleSet::new(vec![deny_sh("zz a b")]),
        ),
    ];
    let fails = timing_failures(&t, &shapes);
    let nested = format!("{}ls{}", "( ".repeat(64), " )".repeat(64));
    let took = time_one(&t, &nested, &RuleSet::new(vec![]));
    let mut fails = fails;
    if took > p8_bound() {
        fails.push(format!("64 nested: {took:?}"));
    }
    assert!(fails.is_empty(), "{fails:#?}");
}

/// T-P2.1-076 (P8): the raw-text match of user deny rules stays linear and within the bound.
#[test]
fn t076_raw_text_rules_linear() {
    let _heavy = crate::support::timing_guard();
    let t = T::new();
    let shapes: Vec<(&str, String, RuleSet)> = vec![
        (
            "one deny rule whose words appear but never all",
            fit("w a b c d e f g h ", 100_000),
            RuleSet::new(vec![deny_sh("w a b c d e f g h i")]),
        ),
        (
            "100 deny rules of 10 words",
            fit("w a b c d e f g h ", 100_000),
            RuleSet::new(
                (0..100)
                    .map(|i| deny_sh(&format!("w{i} a b c d e f g h i")))
                    .collect(),
            ),
        ),
    ];
    let fails = timing_failures(&t, &shapes);
    assert!(fails.is_empty(), "{fails:#?}");
}

/// Times each shape at its full length and at 10,000 characters in `RUNS` interleaved rounds; returns bound and linearity failures on the fastest of each.
fn timing_failures(t: &T, shapes: &[(&str, String, RuleSet)]) -> Vec<String> {
    let bound = p8_bound();
    let mut fails = Vec::new();
    for (name, cmd, rules) in shapes {
        let short: String = cmd.chars().take(10_000).collect();
        let (mut big, mut small) = (Duration::MAX, Duration::MAX);
        for _ in 0..RUNS {
            big = big.min(time_once(t, cmd, rules));
            small = small.min(time_once(t, &short, rules));
        }
        if big > bound {
            fails.push(format!("{name}: {big:?} over {bound:?}"));
        }
        let ratio = big.as_secs_f64() / small.as_secs_f64().max(1e-6);
        if ratio > 30.0 && big > Duration::from_millis(5) {
            fails.push(format!(
                "{name}: 100k/10k ratio {ratio:.1} ({big:?} / {small:?})"
            ));
        }
    }
    fails
}

/// T-P2.1-080 (P2, E4, L2, W21): empty and trivial commands.
#[test]
fn t080_empty_and_trivial() {
    let mut out = Rows::new();
    for rules in [Vec::new(), vec![allow_sh("ls")]] {
        let t = T::new().rules(rules);
        for cmd in ["", "   ", "\n\n", "# hi"] {
            let v = t.bash(cmd);
            out.check(
                v.decision == Ask && v.offer.is_none(),
                &format!("{cmd:?}"),
                &v,
            );
        }
        let v = t.bash(":");
        out.check(
            v.decision == Ask
                && crate::support::shell_offer(&v) == Some((":".into(), vec![], true)),
            ":",
            &v,
        );
        let v = t.bash(";");
        out.expect(";", &v, Ask, &[K::NotFullyParsed]);
    }

    out.done();
}

/// T-P2.1-065 (R2, W24): an anchored literal allow rule covers everything under it when the path is an existing folder; a file or a missing path covers only itself.
#[test]
fn t065_literal_folder_rule_covers_contents() {
    let v = T::new()
        .rules(vec![allow_write("/docs")])
        .write(&w(r"docs\a.md"));
    assert_eq!(v.decision, Allow, "{v:?}");
    let fs = fs0().folder(r"C:\data").file(r"C:\data\x");
    let v = T::new()
        .fs(fs)
        .rules(vec![allow_read("C:/data")])
        .read(r"C:\data\x");
    assert_eq!(v.decision, Allow, "{v:?}");
    let v = T::new()
        .rules(vec![allow_write("/newdir")])
        .write(&w(r"newdir\x"));
    assert_eq!(v.decision, Ask, "a missing path covers only itself: {v:?}");
    let v = T::new()
        .rules(vec![allow_write("/README.md")])
        .write(&w(r"README.md\x"));
    assert_eq!(v.decision, Ask, "a file covers only itself: {v:?}");
    let v = T::new()
        .rules(vec![allow_read("/.ssh")])
        .read(&w(r".ssh\id_rsa"));
    assert_eq!(
        v.decision, Deny,
        "the .ssh folder does not exist, so the rule names only itself (W24): {v:?}"
    );
}
