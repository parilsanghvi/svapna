//! P2.1-A10: Always allow (T-P2.1-035 to 038).

use svapna_policy::{Mode, RuleSet, ToolClass, builtin};

use crate::support::{
    Allow, Ask, Fs, K, PROFILE, Rows, T, allow_sh, ask_sh, deny_read, fs_t, has, new_id,
    path_offer, shell_offer, w,
};

fn s(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

/// The workspace with only `src\main.rs` and `src\lib.rs`, so no other first or second argument exists (W3).
fn fs_min() -> Fs {
    Fs::empty()
        .folder(r"C:\")
        .folder(crate::support::W)
        .file(&w(r"src\main.rs"))
        .file(&w(r"src\lib.rs"))
}

/// T-P2.1-035 (L2, A10): a runner's second argument doesn't make the rule exact; only the first argument does (W3).
#[test]
#[ignore = "P2.1 code deviation (L2, P2.1-A10): when the second word after a runner subcommand exists (W\\build), `npm run build` is offered as an exact rule; L2 gives the non-exact `npm run build`"]
fn t035_runner_second_argument_not_exact() {
    let v = T::new().bash("npm run build");
    assert_eq!(
        shell_offer(&v),
        Some(("npm".into(), s(&["run", "build"]), false)),
        "{v:?}"
    );
}

/// T-P2.1-035 (P2.1-A10, L1, L2, N4, W3, W10, W18): offered shell rules, and how far they reach.
#[test]
fn t035_offered_shell_rules() {
    let rows: [(&str, &str, &[&str], bool); 21] = [
        ("npm test", "npm", &["test"], false),
        ("npm test --watch", "npm", &["test"], false),
        ("npm run build", "npm", &["run", "build"], false),
        (
            "npm run-script build",
            "npm",
            &["run-script", "build"],
            false,
        ),
        ("pnpm exec tsc", "pnpm", &["exec", "tsc"], false),
        ("yarn dlx create-x", "yarn", &["dlx", "create-x"], false),
        ("npm x foo", "npm", &["x", "foo"], false),
        ("cargo build", "cargo", &["build"], false),
        ("cargo build --release", "cargo", &["build"], false),
        ("make", "make", &[], true),
        ("ls", "ls", &[], true),
        ("rm build/out.txt", "rm", &["build/out.txt"], true),
        ("cat src/main.rs", "cat", &["src/main.rs"], true),
        ("rm src", "rm", &["src"], true),
        ("ls src", "ls", &["src"], true),
        ("npm.cmd test", "npm.cmd", &["test"], false),
        ("NPM test", "NPM", &["test"], false),
        ("git status", "git", &["status"], false),
        ("find . -name x", "find", &[".", "-name", "x"], true),
        ("cd src", "cd", &["src"], true),
        ("npm run", "npm", &["run"], true),
    ];
    let mut out = Rows::new();
    for mode in [Mode::Ask, Mode::AcceptEdits] {
        let t = T::new().mode(mode).fs(fs_min());
        for (cmd, name, args, exact) in rows {
            let v = t.bash(cmd);
            out.check(
                v.decision == Ask
                    && has(&v, K::DefaultAsk)
                    && shell_offer(&v) == Some((name.to_owned(), s(args), exact)),
                &format!("{cmd} ({mode:?})"),
                &v,
            );
        }
    }
    let v = T::new().fs(fs_t()).bash("npm test");
    out.check(
        shell_offer(&v) == Some(("npm".into(), s(&["test"]), true)),
        "npm test on FS-T (W3: exact)",
        &v,
    );
    for (cmd, name, args) in [
        ("rm x", "rm", &["x"][..]),
        ("cargo build", "cargo", &["build"][..]),
    ] {
        let v = T::new().bash(cmd);
        out.check(
            shell_offer(&v) == Some((name.to_owned(), s(args), true)),
            &format!("{cmd} on FS0, where the first argument exists (W3: exact)"),
            &v,
        );
    }
    let breadth: [(&str, &[&str]); 6] = [
        (
            "rm build/out.txt",
            &[
                "rm build/out.txt -rf",
                "rm build/out.txt src",
                "rm -rf build/out.txt",
            ],
        ),
        ("make", &["make all"]),
        ("npm test", &["npm testing", "npm run test"]),
        ("npm run build", &["npm run lint"]),
        ("cat src/main.rs", &["cat src/main.rs src/lib.rs"]),
        ("cd src", &["cd src/x"]),
    ];
    for (cmd, wider) in breadth {
        let t = T::new();
        let v = t.bash(cmd);
        let Some(offer) = v.offer.clone() else {
            out.fail(format!("{cmd}: no offer"));
            continue;
        };
        let rule = offer.into_rule(new_id());
        let tw = T::new().rules(vec![rule]);
        for other in wider {
            let v = tw.bash(other);
            out.check(
                v.decision != Allow,
                &format!("{other} after the {cmd} offer"),
                &v,
            );
        }
    }
    let rule = T::new()
        .bash("cat src/main.rs")
        .offer
        .expect("offer")
        .into_rule(new_id());
    let v = T::new().rules(vec![rule]).bash("cat src/main.rs .env");
    out.check(
        v.decision == svapna_policy::Decision::Deny,
        "cat src/main.rs .env",
        &v,
    );
    out.done();
}

/// T-P2.1-036 (P2.1-A10, L1, L2, P6, E5, W17, W18): not offered.
#[test]
fn t036_not_offered() {
    let rows = [
        "./scripts/check.sh",
        "npm test > out.txt",
        "npm test | tee x",
        "FOO=1 npm test",
        "git --no-pager status",
        "npm -v",
        "python tools/x.py",
        "node scripts/a.js",
        "bash build.sh",
        "npx tsc",
        "pnpx x",
        "bunx x",
        "uvx x",
        "pipx run x",
        "dotnet build",
        "java -jar x.jar",
        "java Foo",
        "npm test ../outside",
        "cat ~/notes.txt",
        "bash -c ls",
        "cat ~/.svapna/x",
        "cat .git/config",
        "ls C:/Users",
        "time npm test",
        "command npm test",
        "nice npm test",
        "timeout 5 npm test",
        "npm test 2>&1",
        "npm test > /dev/null",
        "(npm test)",
        "{ npm test; }",
        "! npm test",
        "npm test; npm test",
        "[[ -f x ]]",
        "xargs ls",
        "cat hl.txt",
        "git -C .. status",
    ];
    let t = T::new();
    let mut out = Rows::new();
    for cmd in rows {
        let v = t.bash(cmd);
        out.check(v.decision == Ask && v.offer.is_none(), cmd, &v);
    }
    let v = T::new()
        .rules(vec![ask_sh("git commit")])
        .bash("git commit -m x");
    out.check(
        v.offer.is_none(),
        "git commit -m x with a user ask rule",
        &v,
    );
    let v = t.ps("npm test");
    out.check(v.offer.is_none(), "npm test under powershell", &v);
    out.done();
}

/// T-P2.1-037 (P2.1-A10, L3, N4, W5): file offers and their reach.
#[test]
fn t037_file_offers() {
    let mut out = Rows::new();
    let v = T::new().write(&w(r"src\a.rs"));
    out.check(
        path_offer(&v) == Some((ToolClass::Write, "/src/a.rs".into())),
        "(a) write src/a.rs offer",
        &v,
    );
    let rule = v.offer.clone().expect("offer").into_rule(new_id());
    let t = T::new().rules(vec![rule]);
    for (p, allowed) in [
        (w(r"src\a.rs"), true),
        (w(r"src\A.RS"), true),
        (w(r"src\a.rsx"), false),
        (w(r"x\src\a.rs"), false),
        (w(r"src\b.rs"), false),
    ] {
        let v = t.write(&p);
        out.check(
            (v.decision == Allow) == allowed,
            &format!("(a) write {p}"),
            &v,
        );
    }
    let notes = format!(r"{PROFILE}\notes.txt");
    let v = T::new().read(&notes);
    let rule = v.offer.clone().expect("read offer").into_rule(new_id());
    let t = T::new().rules(vec![rule]);
    for (p, allowed) in [
        (notes.clone(), true),
        (format!(r"{PROFILE}\notes.txt.bak"), false),
        (format!(r"{PROFILE}\x\notes.txt"), false),
    ] {
        let v = t.read(&p);
        out.check(
            (v.decision == Allow) == allowed,
            &format!("(b) read {p}"),
            &v,
        );
    }
    let v = T::new().write(&w(r"src\[id].tsx"));
    out.check(
        path_offer(&v) == Some((ToolClass::Write, "/src/[[]id].tsx".into())),
        "(c) write src/[id].tsx offer",
        &v,
    );
    let rule = v.offer.clone().expect("bracket offer").into_rule(new_id());
    let t = T::new().rules(vec![rule]);
    for (p, allowed) in [
        (w(r"src\[id].tsx"), true),
        (w(r"src\i.tsx"), false),
        (w(r"src\d.tsx"), false),
    ] {
        let v = t.write(&p);
        out.check(
            (v.decision == Allow) == allowed,
            &format!("(c) write {p}"),
            &v,
        );
    }
    out.done();
}

/// T-P2.1-037 (a) (L3, N4): the single-file rule Always allow writes covers that one file, not paths below it.
#[test]
#[ignore = "P2.1 code bug (L3 'for that one file', N4): the offered rule /src/a.rs also allows writing src\\a.rs\\x (a glob that matches a path matches everything below it)"]
fn t037_single_file_rule_covers_nothing_below() {
    let v = T::new().write(&w(r"src\a.rs"));
    let rule = v.offer.expect("offer").into_rule(new_id());
    let v = T::new().rules(vec![rule]).write(&w(r"src\a.rs\x"));
    assert_ne!(v.decision, Allow, "{v:?}");
}

/// T-P2.1-038 (P2.1-A10, L4, R1, W18): Undo gives back the rule set exactly.
#[test]
fn t038_undo() {
    let u1 = allow_sh("git status");
    let u2 = deny_read("src/secret/**");
    let before = RuleSet::new(vec![u1.clone(), u2.clone()]);
    let offer = T::new().bash("npm test").offer.expect("offer");
    let u3 = offer.into_rule(new_id());
    let with = before.with(u3.clone());
    assert_eq!(with.rules().len(), 3);
    let after = with.without(&u3.id);
    assert_eq!(after.rules(), before.rules());
    let t = T::new().rules(after.rules().to_vec());
    let v = t.bash("npm test");
    let original = T::new()
        .rules(vec![u1.clone(), u2.clone()])
        .bash("npm test");
    assert_eq!(v, original);
    assert_eq!(
        before
            .without("0190a000-0000-7000-8000-ffffffffffff")
            .rules(),
        before.rules()
    );
    let b = before.without(builtin::SECRET_FILES);
    assert_eq!(b.rules(), before.rules());
    let still = T::new().rules(b.rules().to_vec()).read(&w(".env"));
    assert_eq!(still.decision, svapna_policy::Decision::Deny);
}
