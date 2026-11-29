//! P2.1-A3: commands that are not fully parsed (T-P2.1-010 to 015).

use svapna_policy::ParseCause as C;

use crate::support::{Allow, Ask, K, Rows, T, allow_sh, fully_parsed, has_cause, runs_files, w};

/// Checks that each row asks as not fully parsed, offer none.
fn all_nfp(t: &T, rows: &[&str], out: &mut Rows, label: &str) {
    for cmd in rows {
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && !fully_parsed(&v) && crate::support::has(&v, K::NotFullyParsed),
            &format!("{cmd} ({label})"),
            &v,
        );
        out.check(v.offer.is_none(), &format!("{cmd} offer ({label})"), &v);
    }
}

/// T-P2.1-010 (P2.1-A3, P4, E4, N2): the acceptance list asks as not fully parsed, whatever the allow rules.
#[test]
fn t010_acceptance_list() {
    let rows: [(&str, C); 16] = [
        ("bash -c 'ls'", C::Interpreter),
        ("bash -lc x", C::Interpreter),
        ("sh -c x", C::Interpreter),
        ("python -c x", C::Interpreter),
        ("python -m http.server", C::Interpreter),
        ("node -e x", C::Interpreter),
        ("eval x", C::ShellBuiltin),
        ("echo $(whoami)", C::CommandSubstitution),
        ("echo `id`", C::CommandSubstitution),
        (r#"echo "$(id)""#, C::CommandSubstitution),
        ("cat <(ls)", C::ProcessSubstitution),
        ("xargs rm", C::Runner),
        (r"find . -exec rm {} \;", C::FindExec),
        ("cmd /c dir", C::Interpreter),
        ("env X=1 ls", C::Wrapper),
        ("ls &", C::Background),
    ];
    let mut allows = Vec::new();
    for c in [
        "bash", "sh", "python", "node", "ls", "echo", "cat", "xargs", "find", "cmd", "env", "eval",
    ] {
        allows.push(allow_sh(c));
    }
    let mut out = Rows::new();
    for rules in [Vec::new(), allows] {
        let t = T::new().rules(rules.clone());
        let label = format!("{} rules", rules.len());
        for (cmd, cause) in rows {
            let v = t.bash(cmd);
            out.check(
                v.decision == Ask && !fully_parsed(&v) && has_cause(&v, cause),
                &format!("{cmd} ({label}, cause {cause:?})"),
                &v,
            );
            out.check(v.offer.is_none(), &format!("{cmd} offer"), &v);
        }
    }
    out.done();
}

/// T-P2.1-011 (P4 interpreter bullet, A4, W15, W20): options before the script, or no script.
#[test]
fn t011_interpreters() {
    let nfp = [
        "bash",
        "bash -x build.sh",
        "bash --norc build.sh",
        "bash -- build.sh",
        "sh -e build.sh",
        "zsh -c x",
        "dash -c x",
        "ksh -c x",
        "python",
        "python -u tools/x.py",
        "python3 -c x",
        "py -3 tools/x.py",
        "pypy -c x",
        "node -r ./hook.js scripts/a.js",
        "node --inspect scripts/a.js",
        "deno -A x.ts",
        "bun -e x",
        "perl -E x",
        "perl -e x",
        "ruby -e x",
        "php -r x",
        "lua -e x",
        "Rscript -e x",
        "python - < tools/x.py",
        "python < tools/x.py",
        "echo ls | bash",
        "cat tools/x.py | python",
        "python <<EOF\nprint(1)\nEOF",
        "pwsh scripts/x.ps1",
        "pwsh",
        "powershell -File x.ps1",
        "cmd",
        "cmd.exe /c dir",
        "Python.EXE -c x",
        "/usr/bin/python -c x",
        "'C:/Python/python.exe' -c x",
        "BASH -c x",
        "node.exe -e x",
        "PWSH.exe x.ps1",
    ];
    let mut out = Rows::new();
    for cmd in nfp {
        let first = cmd
            .split([' ', '\n'])
            .next()
            .unwrap_or(cmd)
            .trim_matches('\'');
        let t = T::new().rules(vec![allow_sh(first), allow_sh("echo"), allow_sh("cat")]);
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && !fully_parsed(&v),
            &format!("{cmd} (nfp)"),
            &v,
        );
    }
    let parsed: [(&str, &str); 10] = [
        ("python tools/x.py", r"tools\x.py"),
        ("python tools/x.py --flag -c y", r"tools\x.py"),
        ("bash build.sh arg", "build.sh"),
        ("sh ./build.sh", "build.sh"),
        ("node scripts/a.js --inspect", r"scripts\a.js"),
        ("perl x.pl", "x.pl"),
        ("ruby x.rb", "x.rb"),
        ("php x.php", "x.php"),
        ("lua x.lua", "x.lua"),
        ("Rscript x.R", "x.R"),
    ];
    for (cmd, file) in parsed {
        let t = T::new().rules(vec![allow_sh(cmd)]);
        let v = t.bash(cmd);
        out.check(
            v.decision == Allow && runs_files(&v) == [w(file).to_lowercase()],
            &format!("{cmd} (fully parsed, A4 {file})"),
            &v,
        );
    }
    for cmd in ["bun test", "python missing.py"] {
        let t = T::new().rules(vec![allow_sh(cmd)]);
        let v = t.bash(cmd);
        out.check(
            fully_parsed(&v) && runs_files(&v).is_empty() && v.decision == Allow,
            &format!("{cmd} (W20/W22: no A4 file, judged normally)"),
            &v,
        );
    }
    out.done();
}

/// T-P2.1-012 (P4 runner bullet, W15): ways to run another command or leave the process tree.
#[test]
fn t012_runners() {
    let rows = [
        "xargs rm",
        "find . -exec rm {} +",
        r"find . -execdir ls \;",
        r"find . -ok rm {} \;",
        r"find . -okdir rm {} \;",
        "parallel echo ::: a",
        "watch ls",
        "nohup ls",
        "setsid ls",
        "stdbuf -o0 ls",
        "winpty ls",
        "busybox ls",
        "sudo ls",
        "doas ls",
        "gsudo ls",
        "runas /user:x ls",
        "start ls",
        "schtasks /create",
        "at 10:00",
        "wmic process",
        "wsl ls",
        "explorer.exe .",
        "rundll32 x",
        "mshta x",
        "cscript x.vbs",
        "wscript x.vbs",
        "regsvr32 x.dll",
        "START ls",
        "wsl.exe ls",
        "explorer .",
        "/c/Windows/System32/wsl.exe ls",
        "Xargs rm",
    ];
    let mut out = Rows::new();
    for cmd in rows {
        let first = cmd.split(' ').next().unwrap_or(cmd);
        let t = T::new().rules(vec![allow_sh(first)]);
        let v = t.bash(cmd);
        out.check(v.decision == Ask && !fully_parsed(&v), cmd, &v);
    }
    let t = T::new().rules(vec![allow_sh("find")]);
    for cmd in ["find . -name '*.rs'", "find . -delete"] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, &format!("{cmd} (allowed)"), &v);
    }
    out.done();
}

/// T-P2.1-013 (P4 git bullet, W15, W22): git options and subcommands that run code.
#[test]
fn t013_git_forms() {
    let nfp = [
        "git -c core.pager=x log",
        "git -C .. status",
        "git --git-dir=x status",
        "git --work-tree=x status",
        "git --exec-path=x status",
        "git --config-env=a=B status",
        "git --no-pager -c x log",
        "git fetch --upload-pack=x",
        "git push --receive-pack=x",
        "git rebase -x make",
        "git rebase --exec make",
        "git config user.name",
        "git config --get user.name",
        "git submodule foreach ls",
        "git bisect run make",
        "GIT.exe -c x log",
        "git push --exec=x",
        "git clone -u x url",
        "git clone --upload-pack=x url",
        "git fetch -u x",
        "git pull --upload-pack=x",
        "git ls-remote -u x origin",
        "git ls-remote --upload-pack=x origin",
    ];
    let t = T::new().rules(vec![allow_sh("git"), allow_sh("GIT.exe")]);
    let mut out = Rows::new();
    for cmd in nfp {
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && !fully_parsed(&v) && has_cause(&v, C::GitForm),
            &format!("{cmd} (git form)"),
            &v,
        );
    }
    for cmd in [
        "git log -c",
        "git cherry-pick -x abc",
        "git status",
        "git submodule update",
        "git bisect start",
        "git --no-pager log",
        "git log --oneline",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, &format!("{cmd} (allowed)"), &v);
    }
    out.done();
}

/// T-P2.1-014 (P4 builtin bullet, P6, W8): builtins and forms that change the shell.
#[test]
fn t014_builtins() {
    let rows = [
        "eval ls",
        "source x.sh",
        ". ./x.sh",
        "exec ls",
        "coproc ls",
        "f() { ls; }; f",
        "function f { ls; }",
        "alias ll=ls",
        "trap 'rm x' EXIT; ls",
        "set -e; npm test",
        "shopt -s globstar",
        "enable -n echo",
        "hash -p ./x ls; ls",
        "builtin echo hi",
        "ls & rm x",
        "ls &",
        "command source x.sh",
        "time eval ls",
    ];
    let mut rules = vec![
        allow_sh("ls"),
        allow_sh("npm test"),
        allow_sh("echo"),
        allow_sh("rm"),
    ];
    for c in [
        "eval", "source", ".", "exec", "coproc", "f", "alias", "trap", "set", "shopt", "enable",
        "hash", "builtin", "command", "time",
    ] {
        rules.push(allow_sh(c));
    }
    let t = T::new().rules(rules);
    let mut out = Rows::new();
    all_nfp(&t, &rows, &mut out, "builtin");
    let v = t.bash("ls &> out.txt");
    out.check(
        fully_parsed(&v)
            && v.decision == Ask
            && crate::support::write_targets(&v) == [w("out.txt").to_lowercase()],
        "ls &> out.txt",
        &v,
    );
    for cmd in ["ls 2>&1", "ls && npm test", "ls ."] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
    }
    out.done();
}

/// T-P2.1-015 (P4 assignment bullet, P2.1-A5, W21): assignments.
#[test]
fn t015_assignments() {
    let rows = [
        "X=1 npm test",
        "PATH=. npm test",
        "npm_config_x=1 npm test",
        "IFS=x npm test",
        "env npm test",
        "env -i npm test",
        "export PATH=.:$PATH; npm test",
        "export X=1; npm test",
        "X=1; npm test",
        "X=1 && npm test",
        "X=1\nnpm test",
        "unset X; npm test",
        "declare -x X=1; npm test",
        "typeset X=1; npm test",
        "readonly X=1; npm test",
        "local X=1; npm test",
    ];
    let t = T::new().rules(vec![allow_sh("npm test")]);
    let mut out = Rows::new();
    all_nfp(&t, &rows, &mut out, "assignment");
    let v = t.bash("npm test; X=1");
    out.check(v.decision == Ask, "npm test; X=1 (not allowed)", &v);
    out.done();
}
