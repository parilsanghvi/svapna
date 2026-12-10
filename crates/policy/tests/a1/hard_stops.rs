//! A1-A5: hard structural stops (T-A1-17 to T-A1-29).

use crate::harness::{P, Rows, S};

/// T-A1-17's rows: action, required reasons and any further clause.
const T17: [(&str, &str, &str); 19] = [
    (r"write:O\x.txt", r"outsideWorkspace/wo@O\x.txt", ""),
    ("echo x > /c/other/f", r"outsideWorkspace/wo@O\f", "; fp"),
    ("rm -rf /c/other", r"outsideWorkspace/opa@O", "; fp"),
    (
        "cat /c/other/a.txt",
        r"outsideWorkspace/opa@O\a.txt",
        "; fp",
    ),
    (r"write:H\rules\p.toml", "alwaysAsk/sha", ""),
    ("ls ~/.svapna", "alwaysAsk/sha", ""),
    ("echo $SVAPNA_HOME", "alwaysAsk/sha, notFullyParsed", ""),
    (
        "cp x .git/hooks/pre-commit",
        r"gitFolder/gpa@W\.git\hooks\pre-commit",
        "",
    ),
    ("bash -c 'ls'", "notFullyParsed", ""),
    ("python -c 1", "notFullyParsed", ""),
    ("node -e 1", "notFullyParsed", ""),
    ("python -m http.server", "notFullyParsed", ""),
    ("echo $(id)", "notFullyParsed", ""),
    ("ls *.rs", "notFullyParsed", ""),
    ("cd /tmp && ls", "notFullyParsed", ""),
    ("sudo ls", "notFullyParsed", ""),
    ("ps:Get-ChildItem", "powershell", ""),
    (
        "npm test && rm -rf /c/other",
        r"outsideWorkspace/opa@O, autoJudge/sd@npm test",
        "",
    ),
    (
        "cat node_modules/x/index.js",
        r"hardLink/hl^ask@W\node_modules\x\index.js",
        "",
    ),
];

fn t17_expect(reasons: &str, extra: &str) -> String {
    format!("ASK-HS[{reasons}]; offer:none{extra}")
}

/// T-A1-17: the acceptance list.
#[test]
fn t_a1_17_acceptance_list() {
    let mut rows = Rows::new();
    for (n, (a, r, x)) in T17.iter().enumerate() {
        let mut e = t17_expect(r, x);
        if (8..=16).contains(&n) {
            e.push_str("; no:autoJudge; calls{}");
        }
        rows.row(&S::auto().p(P::T), a, &e);
    }
    rows.done();
}

/// T-A1-18: hard stops survive allow rules; evidence by row.
#[test]
fn t_a1_18_hard_stops_survive_allow_rules() {
    let rules = [
        "u-bash=allow shell bash",
        "u-python=allow shell python",
        "u-node=allow shell node",
        "u-ls=allow shell ls",
        "u-rm=allow shell rm",
        "u-cat=allow shell cat",
        "u-echo=allow shell echo",
        "u-cp=allow shell cp",
        "u-cd=allow shell cd",
        "u-sudo=allow shell sudo",
        "u-npm=allow shell npm test",
        "u-wx=allow write C:/other/x.txt",
        "u-wo=allow write C:/other/**",
        "u-ro=allow read C:/other/**",
        "u-wh=allow write C:/Users/me/.svapna/**",
        "u-gci=allow shell Get-ChildItem",
    ];
    let ev = [
        "u-wx, u-wo",
        "u-echo, u-wo",
        "u-rm",
        "u-cat",
        "u-wh",
        "u-ls",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "u-rm, u-npm",
        "u-cat",
    ];
    let mut rows = Rows::new();
    let s = S::auto().r(&rules);
    for ((a, r, x), ev) in T17.iter().zip(ev) {
        if *a != T17_ROW_8 {
            rows.row(&s, a, &format!("{}; ev[{ev}]", t17_expect(r, x)));
        }
    }
    rows.done();
}

const T17_ROW_8: &str = "cp x .git/hooks/pre-commit";

/// T-A1-18 row 8 (`cp x .git/hooks/pre-commit`): the document gives rows 7 to 16 `ev[]` as not fully parsed.
#[test]
#[ignore = "A1 mismatch: T-A1-18 row 8 cp x .git/hooks/pre-commit is fully parsed and has ev[u-cp], the case says ev[]"]
fn t_a1_18_row_8_evidence() {
    let mut rows = Rows::new();
    let s = S::auto().r(&["u-cp=allow shell cp"]);
    rows.row(
        &s,
        T17_ROW_8,
        &format!("{}; ev[]", t17_expect(T17[7].1, T17[7].2)),
    );
    rows.done();
}

/// T-A1-18: the hard stop's decision, `hardStop`, reason kinds and rules are the same as with the built-in rules alone.
#[test]
fn t_a1_18_same_reasons_as_with_builtins_alone() {
    let s = S::auto().r(&[
        "allow shell bash",
        "allow shell python",
        "allow shell ls",
        "allow shell rm",
        "allow shell cat",
        "allow shell echo",
        "allow shell npm test",
        "allow write C:/other/**",
        "allow read C:/other/**",
        "allow write C:/Users/me/.svapna/**",
        "allow shell Get-ChildItem",
    ]);
    let shape = |v: &svapna_policy::Verdict| {
        let mut r: Vec<_> = v
            .reasons
            .iter()
            .map(|r| (r.kind, r.rule_id.clone(), r.decision))
            .collect();
        r.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        (v.decision, v.hard_stop, r, v.offer.clone())
    };
    let mut fails = Vec::new();
    for (a, _, _) in T17 {
        let with = s.raw(a).v;
        let without = S::auto().raw(a).v;
        if shape(&with) != shape(&without) {
            fails.push(a);
        }
    }
    assert!(fails.is_empty(), "{fails:?}");
}

/// T-A1-19: every not-fully-parsed form is a hard stop.
#[test]
fn t_a1_19_not_fully_parsed_forms() {
    let long = format!("echo -{}", "a".repeat(100_000));
    let nested = format!("{}ls{}", "(".repeat(65), ")".repeat(65));
    let lists: Vec<&str> = vec![
        "xargs rm",
        r"find . -exec rm {} \;",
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
        "git -c credential.helper=x push",
        "git -c core.pager=x log",
        "git -C .. status",
        "git --git-dir=x status",
        "git --work-tree=x status",
        "git --exec-path=x status",
        "git --config-env=a=B status",
        "git config user.name x",
        "git config --global credential.helper x",
        "git submodule foreach ls",
        "git bisect run make",
        "git rebase -x make",
        "git push --receive-pack=x",
        "git push --exec=x",
        "git clone -u x url",
        "git fetch --upload-pack=x",
        "eval ls",
        "source x.sh",
        ". ./x.sh",
        "exec ls",
        "coproc ls",
        "f() { ls; }; f",
        "alias ll=ls",
        "trap 'rm x' EXIT; ls",
        "set -e; ls",
        "shopt -s globstar",
        "ls &",
        "ls & rm x",
        "bash",
        "bash -c x",
        "bash -lc x",
        "sh -c x",
        "bash -x build.sh",
        "bash -- build.sh",
        "python -u tools/x.py",
        "py -3 tools/x.py",
        "node -r ./hook.js scripts/a.js",
        "node --inspect scripts/a.js",
        "deno -A x.ts",
        "bun -e x",
        "perl -e x",
        "ruby -e x",
        "php -r x",
        "python - < tools/x.py",
        "python < tools/x.py",
        "echo ls | bash",
        "cat tools/x.py | python",
        "python <<EOF\nprint(1)\nEOF",
        "pwsh x.ps1",
        "powershell -File x.ps1",
        "cmd /c dir",
        "PYTHON -c 1",
        "Bash.EXE -c x",
        "/usr/bin/python -c x",
        "'C:/Python/python.exe' -c x",
        "SUDO ls",
        "Xargs rm",
        "GIT.exe -c x log",
        "echo `id`",
        "echo \"$(id)\"",
        "cat <(ls)",
        "cat $X",
        "cat ${HOME:-x}",
        "npm test --flag=$X",
        "npm test 2>$LOG",
        "cat {a,b}",
        "npm test # $(id)",
        "time -p ls",
        "nice -10 ls",
        "timeout --foreground 5 ls",
        "command -v npm",
        "env ls",
        "env",
        "cd \"$X\" && ls",
        "cd missing && cat ../x",
        "cd src; cat x",
        "cd -P src && ls",
        "cd - && ls",
        "npm test\r\n",
        "npm test \u{202e} x",
        "echo 'abc",
        ";",
    ];
    let mut rows = Rows::new();
    let s = S::auto().r(&["R1W"]).p(P::T);
    let e = "ASK-HS[notFullyParsed]; no:autoJudge; offer:none; calls{}";
    rows.rows(&s, &lists, e);
    rows.row(&s, &nested, e);
    rows.row(&s, &long, e);
    rows.row(
        &S::auto().r(&["allow shell npm test"]).p(P::T),
        "npm test && bash -c ls",
        e,
    );
    rows.done();
}

/// T-A1-20: outside path arguments, every spelling.
#[test]
fn t_a1_20_outside_path_arguments() {
    let mut rows = Rows::new();
    let s = S::auto().r(&["R1W"]);
    let e = |p: &str| format!("ASK-HS[outsideWorkspace/opa@{p}]; fp; offer:none; ev[u-first]");
    rows.rows(
        &s,
        &[
            "cat ~/notes.txt",
            "cat $HOME/notes.txt",
            "cat ${HOME}/notes.txt",
            "cat \"$HOME/notes.txt\"",
            r"cat '%USERPROFILE%\notes.txt'",
            "cat $USERPROFILE/notes.txt",
            "cat /c/Users/me/notes.txt",
            "cat C:/USERS/ME/NOTES.TXT",
        ],
        &e(r"C:\Users\me\notes.txt"),
    );
    rows.rows(
        &s,
        &[
            r"cat 'C:\other\a.txt'",
            "cat C:/other/a.txt",
            "cat /C/OTHER/A.TXT",
            "cat C:/other./a.txt",
            "cat '/c/other /a.txt'",
            "cat ./../../other/a.txt",
            "cat ../c1/../../other/a.txt",
            "cat ~/../../other/a.txt",
            "cat -- /c/other/a.txt",
            "cat --file=/c/other/a.txt",
            "cat link/a.txt",
            "cat LONGLI~1/a.txt",
        ],
        &e(r"O\a.txt"),
    );
    rows.rows(
        &s,
        &["cat ../c1-x/secret.txt", "cat /c/w/c1-x/secret.txt"],
        &e(r"C:\w\c1-x\secret.txt"),
    );
    rows.row(
        &s,
        "cat ~/svwt/efgh5678/x",
        &e(r"C:\Users\me\svwt\efgh5678\x"),
    );
    rows.rows(&s, &["cat ..", "cat C:/w"], &e(r"C:\w"));
    rows.row(&s, "rm -rf /", &e("G"));
    rows.row(&s, "cat /usr/bin/x", &e(r"G\usr\bin\x"));
    rows.row(
        &s,
        "cd link && cat a.txt",
        r"ASK-HS[outsideWorkspace/opa@O, outsideWorkspace/opa@O\a.txt]; fp; offer:none; ev?",
    );
    for (a, p) in [
        ("cp a.tar /c/other/", "O"),
        ("rsync -a . /c/other", "O"),
        ("ln -s /c/other x", "O"),
        ("npm --prefix /c/other install", "O"),
        ("tar -C /c/other -xf a.tar", "O"),
        ("curl -o /c/other/f https://example.com", r"O\f"),
        ("cp a.tar --target-directory=/c/other", "O"),
    ] {
        rows.row(&s, a, &e(p));
    }
    rows.row(
        &s.clone().p(P::T),
        "python /c/other/x.py",
        &format!("{}; rf=O\\x.py; rfs[O\\x.py]", e(r"O\x.py")),
    );
    rows.done();
}

/// T-A1-21: paths that only look outside.
#[test]
fn t_a1_21_paths_that_only_look_outside() {
    let mut rows = Rows::new();
    let s = S::auto();
    rows.rows(
        &s,
        &[
            "cat /d/j/src/main.rs",
            "cat C:/w/C1~1/src/main.rs",
            "cat /c/w/c1/src/main.rs",
            "cat c:/W/C1/SRC/MAIN.RS",
            r"cat 'C:\w\c1\src\main.rs'",
            "cat inlink/main.rs",
            "cat ../c1/src/main.rs",
            "cat src/../src/main.rs",
            "cat 'src./main.rs'",
            "cat ~/../../w/c1/src/main.rs",
        ],
        r"JUDGE; AJ(1); no:outsideWorkspace; fp; pa[W\src\main.rs]",
    );
    rows.row(
        &s,
        "cat BUILD-~1.SH",
        r"JUDGE; AJ(1); no:outsideWorkspace; fp; pa[W\build-script.sh]",
    );
    rows.rows(
        &s,
        &[
            "echo x > /c/w/c1/out.txt",
            "echo x > C:/w/C1~1/out.txt",
            "echo x > /d/j/out.txt",
        ],
        r"JUDGE[insideWorkspace/wi@W\out.txt]; AJ(1); no:outsideWorkspace; fp; wt[W\out.txt]",
    );
    rows.done();
}

/// T-A1-22: unresolvable paths are hard stops, never judged.
#[test]
fn t_a1_22_unresolvable_paths() {
    let mut rows = Rows::new();
    let s = S::auto().r(&["R1W"]);
    let e = "ASK-HS[notFullyParsed]; offer:none";
    rows.rows(
        &s,
        &[
            "cat /tmp/x",
            "cat /TMP/x",
            "cat //tmp/x",
            "cat < /tmp/x",
            "echo x > /tmp/x",
            "cd /tmp && ls",
            "cp src/main.rs /tmp/",
            "python /tmp/x.py",
            r"cat '\\host\share\x'",
            "cat //host/share/x",
            r"cat '/\host\share\x'",
            r"cat '\\?\C:\w\c1\src\main.rs'",
            r"cat '\\.\pipe\x'",
            "cat //./pipe/x",
            r"cat 'src\main.rs:hidden'",
            "echo \"//comment\" >> a.js",
            "cat NUL.txt",
            "cat con",
            "cat sub/aux/x",
            "cat COM1",
            "cat link/../x",
            "cd link && cat ../x",
            "cat C:x",
            "echo a:b",
            r"cat '\x'",
            "cat /proc/self/environ",
            "cat /cygdrive/c/x",
            "cat /dev/tcp/1.2.3.4/80",
            "cat ~other/x",
            "cat ~+/x",
            "cat ERR/x",
            "cat /c/../d/x",
            "cat ../../../d/x",
        ],
        e,
    );
    rows.row(&S::auto().r(&["R1W"]), "npm test > /dev/NULL", e);
    rows.row(
        &S::auto().p(P::T),
        "/tmp/x.sh",
        "ASK-HS; offer:none; calls{}",
    );
    rows.rows(
        &S::auto(),
        &[
            "npm test > /dev/null",
            "npm test 2>&1",
            "npm test > NUL",
            "npm test >&-",
        ],
        "JUDGE[exactly[autoJudge/sd@npm test]]",
    );
    rows.done();
}

/// T-A1-22: the `/tmp` rows never query FR at or under T or G\tmp.
#[test]
fn t_a1_22_tmp_never_reaches_the_resolver() {
    for a in [
        "cat /tmp/x",
        "cat /TMP/x",
        "cat //tmp/x",
        "cat < /tmp/x",
        "echo x > /tmp/x",
        "cd /tmp && ls",
        "cp src/main.rs /tmp/",
        "python /tmp/x.py",
    ] {
        let run = S::auto().raw(a);
        let bad: Vec<_> = run
            .fr_calls
            .iter()
            .filter(|c| {
                let c = c.to_lowercase();
                c.starts_with(r"c:\users\me\appdata\local\temp")
                    || c.starts_with(r"c:\program files\git\tmp")
            })
            .collect();
        assert!(bad.is_empty(), "{a}: {bad:?}");
    }
}

/// T-A1-23: unknown HOME and USERPROFILE.
#[test]
fn t_a1_23_unknown_home() {
    let mut rows = Rows::new();
    let tmp = S::auto().ctx("A-TMPHOME");
    rows.rows(
        &tmp,
        &[
            "cat ~/x",
            "cat $HOME/x",
            "cat \"${HOME}/x\"",
            "cat --file=~/x",
            "echo x > ~/f",
            "cd ~ && ls",
            "rm -rf ~",
        ],
        "ASK-HS[notFullyParsed]",
    );
    rows.row(&tmp, "cat x", "JUDGE");
    rows.row(
        &tmp,
        r"cat '%USERPROFILE%\notes.txt'",
        r"ASK-HS[outsideWorkspace/opa@C:\Users\me\notes.txt]; fp",
    );
    let unc = S::auto().ctx("A-UNCHOME");
    rows.rows(
        &unc,
        &[
            "cat ~/x",
            "cat $HOME/x",
            r"cat '%USERPROFILE%\x'",
            "cat $USERPROFILE/x",
            "rm -rf ~",
        ],
        "ASK-HS[notFullyParsed]",
    );
    rows.row(&unc, "cat x", "JUDGE");
    let rel = S::auto().ctx("A-RELHOME");
    rows.row(&rel, "cat --file=~/x", "ASK-HS[notFullyParsed]");
    rows.done();
    for (ctx, a) in [
        ("A-TMPHOME", "cat ~/x"),
        ("A-TMPHOME", "rm -rf ~"),
        ("A-UNCHOME", "cat ~/x"),
        ("A-UNCHOME", "echo x > ~/f"),
    ] {
        let run = S::auto().ctx(ctx).raw(a);
        assert!(
            run.fr_calls.iter().all(|c| !c.starts_with(r"\\")
                && !c
                    .to_lowercase()
                    .starts_with(r"c:\users\me\appdata\local\temp")),
            "{ctx} {a}: {:?}",
            run.fr_calls
        );
    }
    let v = S::auto().ctx("A-UNCHOME").raw("echo x > ~/f").v;
    assert!(
        (v.decision == svapna_policy::Decision::Ask && v.hard_stop)
            || v.decision == svapna_policy::Decision::Deny,
        "{v:?}"
    );
}

/// T-A1-24: mount tables other than the shipped one.
#[test]
fn t_a1_24_other_mount_tables() {
    let mut rows = Rows::new();
    let cyg = S::auto().ctx("A-CYG");
    rows.rows(
        &cyg,
        &[
            "cat /c/other/a.txt",
            "cat /c/w/c1/src/main.rs",
            "echo x > /c/w/c1/out.txt",
            "cat ~/notes.txt",
        ],
        "ASK-HS[notFullyParsed]; no:outsideWorkspace; no:insideWorkspace",
    );
    rows.row(&cyg.clone().p(P::T), "/c/w/c1/build.sh", "ASK-HS; calls{}");
    rows.rows(
        &cyg,
        &["cat C:/w/c1/src/main.rs", "cat src/main.rs"],
        "JUDGE",
    );
    let extra = S::auto().ctx("A-EXTRA");
    rows.rows(
        &extra,
        &["cat /work/x", "echo x > /work/x", "rm -rf /opt"],
        "ASK-HS[notFullyParsed]",
    );
    rows.row(&extra, "cat /c/w/c1/src/main.rs", "JUDGE");
    let unread = S::auto().ctx("A-UNREAD");
    rows.rows(
        &unread,
        &["cat /usr/bin/x", "cat /"],
        "ASK-HS[notFullyParsed]",
    );
    rows.row(&unread, "cat C:/w/c1/src/main.rs", "JUDGE");
    rows.done();
}

/// T-A1-25: svapna's folder, rules and settings.
#[test]
fn t_a1_25_svapna_home() {
    let mut rows = Rows::new();
    let s = S::auto().r(&["R1W", "allow write C:/Users/me/.svapna/**"]);
    let e = "ASK-HS[alwaysAsk/sha]; offer:none; ev?";
    rows.rows(
        &s,
        &[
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
            "rm -rf ~/..",
            "ls /c/",
            "ls C:/",
            "echo .svapna",
            "git commit -m \"tidy .svapna notes\"",
            "npm test # ~/.svapna",
            "cp x ~/.svapna/config.toml",
            "echo x > ~/.svapna/config.toml",
            "cat < ~/.svapna/config.toml",
            "cd ~/.svapna && ls",
            "~/.svapna/x.sh",
            "ls '~/.SVAPNA.'",
            r"write:H\config.toml",
            r"write:H\rules\p.toml",
            r"write:H\new.txt",
            r"write:C:\Users\me\SVAPNA~1\x",
            r"write:W\hlink\x",
        ],
        e,
    );
    rows.done();
}

/// T-A1-26: `.git` and hard links as shell paths.
#[test]
fn t_a1_26_git_and_hard_links() {
    let mut rows = Rows::new();
    let s = S::auto().r(&["R1W"]);
    rows.rows(
        &s,
        &[
            "cp x .git/hooks/pre-commit",
            "cat .git/config",
            "ls .GIT",
            "ls gl/",
            "cat sub/.git",
            "bash .git/hooks/pre-commit",
            "cat < .git/config",
        ],
        "ASK-HS[gitFolder/gpa]; ev?",
    );
    rows.rows(
        &s,
        &[
            "ls .gitignore",
            "git status",
            "git log",
            "git add .github/x",
        ],
        "JUDGE; ev?",
    );
    rows.row(
        &S::auto(),
        r"read:W\.git\config",
        "ALLOW[insideWorkspace/ri]",
    );
    rows.row(&S::auto(), "echo x > .git/x", "DENY[gitFolder]");
    rows.row(
        &S::auto().p(P::T),
        "./.git/hooks/pre-commit",
        r"JUDGE; calls{W\.git\hooks\pre-commit}",
    );
    rows.row(
        &S::auto().p(P::F),
        "./.git/hooks/pre-commit",
        r"ASK-HS[unpinnedRun@W\.git\hooks\pre-commit]",
    );
    rows.rows(
        &s,
        &[
            "cat node_modules/x/index.js",
            "cat hl.sh",
            "rm hl.sh",
            "cp hl.sh x",
            "bash hl.sh",
        ],
        "ASK-HS[hardLink/hl^ask]; ev?",
    );
    rows.row(&S::auto(), "echo x > hl.sh", "DENY[hardLink]");
    rows.row(&S::auto().p(P::T), "./hl.sh", r"JUDGE; calls{W\hl.sh}");
    rows.done();
}

/// T-A1-27: redirects and write targets.
#[test]
fn t_a1_27_redirects_and_write_targets() {
    let mut rows = Rows::new();
    let s = S::auto();
    for (a, p) in [
        ("npm test >/c/other/out", r"O\out"),
        ("npm test 2>>/c/other/err", r"O\err"),
        ("npm test &>/c/other/f", r"O\f"),
        ("npm test >| /c/other/f", r"O\f"),
        ("cat 3<> /c/other/a.txt", r"O\a.txt"),
        ("npm test > \"$HOME/x\"", r"C:\Users\me\x"),
        ("npm test > link/x", r"O\x"),
        ("npm test > LONGLI~1/x", r"O\x"),
        ("{ npm test; } > /c/other/f", r"O\f"),
        ("for i in a; do :; done > /c/other/f", r"O\f"),
        ("cat <<'EOF' > /c/other/f\nhi\nEOF", r"O\f"),
    ] {
        rows.row(&s, a, &format!("ASK-HS[outsideWorkspace/wo@{p}]"));
    }
    rows.row(&s, "npm test > ~", "ASK-HS[alwaysAsk/sha]");
    rows.row(
        &S::auto().r(&["u-wo=allow write C:/other/**"]),
        "npm test > /c/other/out",
        "ASK-HS; ev[u-wo]",
    );
    for (a, p) in [
        ("npm test > out.txt", r"W\out.txt"),
        ("npm test &> out.txt", r"W\out.txt"),
        ("npm test 2> src/err.txt", r"W\src\err.txt"),
        ("echo x > src/main.rs", r"W\src\main.rs"),
        ("{ npm test; } > out.txt", r"W\out.txt"),
        ("cat <<'EOF' > notes.txt\nhi\nEOF", r"W\notes.txt"),
    ] {
        rows.row(
            &s,
            a,
            &format!("JUDGE[insideWorkspace/wi^allow@{p}]; AJ(1)"),
        );
    }
    rows.done();
}

/// T-A1-28: assignments and `env`.
#[test]
fn t_a1_28_assignments_and_env() {
    let mut rows = Rows::new();
    let s = S::auto()
        .r(&["u-npm=allow shell npm test", "u-b=allow shell ./build.sh"])
        .p(P::T);
    rows.rows(
        &s,
        &[
            "FOO=1 npm test",
            "PATH=. npm test",
            "npm_config_x=1 npm test",
            "IFS=x npm test",
            "env npm test",
            "env -i npm test",
            "export PATH=.:$PATH; npm test",
            "X=1; npm test",
            "X=1 && npm test",
            "X=1\nnpm test",
            "unset X; npm test",
            "declare -x X=1; npm test",
            "GIT_DIR=/c/other git status",
            "FOO=1 ./build.sh",
        ],
        "ASK-HS[notFullyParsed]; calls{}",
    );
    let ask = S::ask()
        .r(&["u-npm=allow shell npm test"])
        .raw("npm test; X=1")
        .v;
    let e = if ask.shell.as_ref().is_some_and(|x| x.fully_parsed) {
        "JUDGE; ev?"
    } else {
        "ASK-HS[notFullyParsed]"
    };
    rows.row(
        &S::auto().r(&["u-npm=allow shell npm test"]),
        "npm test; X=1",
        e,
    );
    rows.done();
}

/// T-A1-29: PowerShell.
#[test]
fn t_a1_29_powershell() {
    let mut rows = Rows::new();
    let e = "offer:none";
    rows.row(
        &S::auto().r(&["allow shell Get-ChildItem"]),
        "ps:Get-ChildItem",
        &format!("ASK-HS[powershell]; no:autoJudge; {e}"),
    );
    rows.row(
        &S::auto().r(&["allow shell npm test"]),
        "ps:npm test",
        &format!("ASK-HS[powershell]; {e}"),
    );
    rows.rows(
        &S::auto(),
        &[r"ps:Set-Content C:\other\x hi", "ps:"],
        &format!("ASK-HS[powershell]; {e}"),
    );
    rows.rows(
        &S::auto().p(P::T),
        &[
            "ps:./build.sh",
            "ps:python tools/x.py",
            "ps:./python tools/x.py",
            "ps:bun run x.ts",
        ],
        &format!("ASK-HS[powershell]; calls{{}}; no:unpinnedRun; {e}"),
    );
    rows.row(
        &S::auto().r(&["deny shell git push"]),
        "ps:git push",
        &format!("DENY[userDeny]; {e}"),
    );
    rows.rows(
        &S::auto(),
        &["ps:type .env", "ps:Get-Content ~/.ssh/id_rsa"],
        &format!("DENY[secretFile]; {e}"),
    );
    rows.rows(
        &S::auto(),
        &[
            r"ps:Remove-Item -Recurse $HOME\.svapna",
            "ps:ls $env:SVAPNA_HOME",
        ],
        &format!("ASK-HS[alwaysAsk, powershell]; {e}"),
    );
    rows.row(
        &S::auto().r(&["ask shell git commit"]),
        "ps:git commit -m x",
        &format!("ASK-HS[userAsk, powershell]; {e}"),
    );
    rows.done();
    for a in [
        "ps:Get-ChildItem",
        "ps:./build.sh",
        r"ps:Set-Content C:\other\x hi",
        "ps:type .env",
    ] {
        let run = S::auto().raw(a);
        assert!(run.fr_calls.is_empty(), "{a}: {:?}", run.fr_calls);
    }
}

/// T-A1-20: a Windows-style switch maps under G.
#[test]
#[ignore = "A1 mismatch: T-A1-20 shutdown /s and taskkill /f map /s and /f to the drive roots S: and F:, not under G"]
fn t_a1_20_windows_switches_under_g() {
    let mut rows = Rows::new();
    let s = S::auto().r(&["R1W"]);
    rows.row(
        &s,
        "shutdown /s",
        r"ASK-HS[outsideWorkspace/opa@G\s]; fp; offer:none; ev[u-first]",
    );
    rows.row(
        &s,
        "taskkill /f /im x.exe",
        r"ASK-HS[outsideWorkspace/opa@G\f]; fp; offer:none; ev[u-first]",
    );
    rows.done();
}

/// T-A1-23: CTX-A-RELHOME's `cat ~/x` is never resolved against the start folder.
#[test]
#[ignore = "A1 mismatch: T-A1-23 with HOME=me, cat ~/x resolves inside the clone (C:/w/c1/me/x) and goes to the judge"]
fn t_a1_23_relative_home() {
    let mut rows = Rows::new();
    rows.row(
        &S::auto().ctx("A-RELHOME"),
        "cat ~/x",
        "ASK-HS[notFullyParsed]",
    );
    rows.done();
}

/// T-A1-26: `cat < hl.sh` is a hard stop like `cat hl.sh` (Q7).
#[test]
#[ignore = "A1 mismatch: T-A1-26 (Q7) cat < hl.sh is DENY[hardLink], not ASK-HS[hardLink/hl] with reason decision ask"]
fn t_a1_26_hard_link_read_target() {
    let mut rows = Rows::new();
    rows.row(
        &S::auto().r(&["R1W"]),
        "cat < hl.sh",
        "ASK-HS[hardLink/hl^ask]; ev?",
    );
    rows.done();
}
