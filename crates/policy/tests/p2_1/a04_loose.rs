//! P2.1-A4: loose deny and ask matching, and svapna home (T-P2.1-016 to 021).

use svapna_policy::Mode;

use crate::support::{
    Allow, Ask, Deny, K, Rows, T, allow_sh, allow_write, ask_sh, ctx0, deny_sh, fs0, has, has_rule,
};

/// T-P2.1-016 (P2.1-A4, R4, P6, E1 step 1, E5, W7, W15): a user deny rule `git push` is hard to slip past.
#[test]
fn t016_deny_git_push_loosely() {
    let bash_rows = [
        "git push",
        "git --no-pager push",
        "/mingw64/bin/git push origin",
        "bash -c 'git push origin'",
        "echo hi; $(git push)",
        "git -C . push",
        "GIT PUSH",
        "git.exe push",
        r#""git" push"#,
        r"g\it push",
        r"$'\x67it' push",
        "command git push",
        "time git push",
        "env git push",
        "xargs git push",
        "git push --force",
        "git stash push",
        r"'C:\Program Files\Git\cmd\git.exe' push",
        "echo git push",
        r#"git commit -m "never git push""#,
    ];
    let deny = deny_sh("git push");
    let mut out = Rows::new();
    for extra in [Vec::new(), vec![allow_sh("git")]] {
        let mut rules = vec![deny.clone()];
        rules.extend(extra.clone());
        let t = T::new().rules(rules);
        let label = if extra.is_empty() {
            "deny only"
        } else {
            "with allow git"
        };
        for cmd in bash_rows {
            let v = t.bash(cmd);
            out.check(
                v.decision == Deny && has_rule(&v, K::UserDeny, &deny.id),
                &format!("{cmd} ({label})"),
                &v,
            );
        }
        for cmd in ["git push", "& git push"] {
            let v = t.ps(cmd);
            out.check(
                v.decision == Deny && has_rule(&v, K::UserDeny, &deny.id),
                &format!("{cmd} (powershell, {label})"),
                &v,
            );
        }
    }
    out.done();
}

/// T-P2.1-017 (R4): what the loose deny does not catch.
#[test]
fn t017_loose_deny_limits() {
    let t = T::new().rules(vec![
        deny_sh("git push"),
        allow_sh("git"),
        allow_sh("grep"),
        allow_sh("echo"),
        allow_sh("gitk"),
    ]);
    let mut out = Rows::new();
    for cmd in [
        "git log | grep push",
        "git log; echo push",
        "gitk push",
        "git pull",
        "echo git; echo push",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
    }
    for cmd in ["git${IFS}push", "G=git; $G push", "git $(echo push)"] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::NotFullyParsed]);
    }
    out.done();
}

/// T-P2.1-018 (R4, E1 step 4, L1, W7): a user ask rule matches loosely too.
#[test]
fn t018_ask_rule_loosely() {
    let ask = ask_sh("git commit");
    let rules = vec![ask.clone(), allow_sh("git"), allow_sh("echo")];
    let t = T::new().rules(rules.clone());
    let mut out = Rows::new();
    for cmd in [
        "git commit -m x",
        "git --no-pager commit",
        "echo git commit",
    ] {
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && has_rule(&v, K::UserAsk, &ask.id) && v.offer.is_none(),
            cmd,
            &v,
        );
    }
    let v = t.bash("git status");
    out.check(v.decision == Allow, "git status", &v);
    let v = T::new()
        .rules(rules.clone())
        .mode(Mode::AcceptEdits)
        .bash("git commit -m x");
    out.expect("git commit -m x (acceptEdits)", &v, Ask, &[K::UserAsk]);
    let v = t.ps("git commit -m x");
    out.expect(
        "git commit -m x (powershell)",
        &v,
        Ask,
        &[K::UserAsk, K::Powershell],
    );
    out.done();
}

/// T-P2.1-019 (P2.1-A4, R5, E2, N3, W21): mentions of svapna home ask in both modes.
#[test]
fn t019_svapna_home_asks() {
    let bash_rows = [
        "ls ~/.svapna",
        "cat $HOME/.svapna/x",
        r"cat '%USERPROFILE%\.svapna\config.toml'",
        "ls /c/Users/me/.svapna",
        r"cat 'C:\USERS\ME\.SVAPNA\config.toml'",
        "echo $SVAPNA_HOME",
        "echo SVAPNA_HOME",
        "ls hlink/",
        "cat C:/Users/me/SVAPNA~1/config.toml",
        "rm -rf ~",
        "rm -rf $HOME",
        "rm -rf ~/..",
        "ls /c/",
        "ls C:/",
        "echo .svapna",
        r#"git commit -m "tidy .svapna notes""#,
        "npm test # ~/.svapna",
        "cp x ~/.svapna/config.toml",
        "echo x > ~/.svapna/config.toml",
        "cat < ~/.svapna/config.toml",
        "ls '~/.SVAPNA.'",
        "cd ~/.svapna && ls",
    ];
    let mut rules = vec![allow_sh("npm test"), allow_write("C:/Users/me/.svapna/**")];
    for c in ["ls", "cat", "echo", "rm", "cp", "git", "cd"] {
        rules.push(allow_sh(c));
    }
    let mut out = Rows::new();
    for mode in [Mode::Ask, Mode::AcceptEdits] {
        let t = T::new().rules(rules.clone()).mode(mode);
        for cmd in bash_rows {
            let v = t.bash(cmd);
            out.check(
                v.decision == Ask && has(&v, K::AlwaysAsk) && v.offer.is_none(),
                &format!("{cmd} ({mode:?})"),
                &v,
            );
        }
        let v = t.ps(r"Get-Content $env:SVAPNA_HOME\config.toml");
        out.expect(
            "Get-Content $env:SVAPNA_HOME (powershell)",
            &v,
            Ask,
            &[K::AlwaysAsk],
        );
    }
    out.done();
}

/// T-P2.1-020 (P2.1-A4, R5): a non-default svapna home, by its own path and folder name.
#[test]
fn t020_non_default_home() {
    let mut ctx = ctx0();
    ctx.svapna_home = r"D:\data\svhome".into();
    let fs = fs0().file(r"D:\data\svhome\config.toml");
    let t = T::new()
        .ctx(ctx)
        .fs(fs)
        .rules(vec![allow_sh("ls"), allow_sh("cat"), allow_sh("echo")]);
    let mut out = Rows::new();
    for cmd in [
        "ls D:/data/svhome",
        "cat /d/data/svhome/config.toml",
        "echo svhome",
        "ls D:/data",
        "ls D:/",
    ] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::AlwaysAsk]);
    }
    let v = t.bash("ls ~/.svapna");
    out.check(
        v.decision == Ask && has(&v, K::OutsideWorkspace) && !has(&v, K::AlwaysAsk),
        "ls ~/.svapna (not H here)",
        &v,
    );
    let v = t.bash("echo .svapna");
    out.check(v.decision == Allow, "echo .svapna (not H's name here)", &v);
    out.done();
}

/// T-P2.1-021 (R5, F4): ancestors and near names.
#[test]
fn t021_ancestors_and_near_names() {
    let t = T::new().rules(vec![allow_sh("ls"), allow_sh("echo")]);
    let mut out = Rows::new();
    let v = t.bash("ls C:/Users");
    out.expect("ls C:/Users", &v, Ask, &[K::AlwaysAsk]);
    let v = t.bash("ls ..");
    out.check(
        v.decision == Ask && has(&v, K::OutsideWorkspace) && !has(&v, K::AlwaysAsk),
        "ls ..",
        &v,
    );
    let v = t.bash("ls ../..");
    out.expect("ls ../..", &v, Ask, &[K::AlwaysAsk]);
    for cmd in ["ls .svapna-notes", "echo svapna"] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
    }
    let v = t.bash("ls /");
    out.check(
        v.decision == Ask && has(&v, K::OutsideWorkspace) && !has(&v, K::AlwaysAsk),
        "ls /",
        &v,
    );
    out.done();
}
