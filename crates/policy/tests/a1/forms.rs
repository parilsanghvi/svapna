//! How svapna reads coded characters, shortened git options, loop names and a shell's `+` options, in Ask, Accept edits and Auto: a form it can't be sure of asks and no remembered rule covers it, while its everyday neighbours keep their rule.

use svapna_policy::{Decision, Mode, Verdict, reads_as_option};

use crate::harness::{Fsv, P, Rows, S};

const ASKING: [Mode; 2] = [Mode::Ask, Mode::AcceptEdits];

/// Rule specs from a comma-separated list: a prefix rule, `!` for an exact one, `deny ` for a deny rule.
fn specs(rules: &str) -> Vec<String> {
    let spec = |(i, r): (usize, &str)| {
        let (verdict, words) = match (r.strip_prefix('!'), r.strip_prefix("deny ")) {
            (Some(w), _) => ("allow!", w),
            (_, Some(w)) => ("deny", w),
            _ => ("allow", r),
        };
        format!("u-{i}={verdict} shell {words}")
    };
    let listed = rules.split(", ").filter(|r| !r.is_empty());
    listed.enumerate().map(spec).collect()
}

/// A setup with these rules, where every run file is known or none is.
pub fn setup(rules: &str, mode: Mode, p: P) -> S {
    let specs = specs(rules);
    let specs: Vec<&str> = specs.iter().map(String::as_str).collect();
    S::auto().fs(Fsv::Plus).mode(mode).p(p).r(&specs)
}

/// Checks one command in the three modes, with and without its rules.
pub fn check(rows: &mut Rows, rules: &str, want: &str, text: &str) {
    let ids: Vec<String> = (0..specs(rules).len()).map(|i| format!("u-{i}")).collect();
    let all = format!("ev[{}]", ids.join(", "));
    let (kind, cause) = want.split_once(' ').unwrap_or((want, ""));
    let sets: &[&str] = if rules.is_empty() || rules.starts_with("deny ") {
        &[rules]
    } else {
        &[rules, ""]
    };
    for given in sets {
        let covered = !given.is_empty();
        let ev = if covered { all.as_str() } else { "ev[]" };
        let (ask, auto) = match kind {
            "STOP" => {
                let end = format!("nfp; cause:{cause}; offer:none");
                (format!("ASK; {end}"), format!("ASK-HS; {end}; ev[]"))
            }
            "RULE" if covered => ("ALLOW; fp".to_owned(), format!("JUDGE; fp; {ev}")),
            "RULE" => ("ASK; fp".to_owned(), format!("JUDGE; fp; {ev}")),
            "INSIDE" => ("ASK; fp".to_owned(), "ALLOW; fp".to_owned()),
            "DENY" => ("DENY".to_owned(), "DENY; ev?".to_owned()),
            "OUTSIDE" => (
                "ASK[outsideWorkspace]; fp; offer:none".to_owned(),
                "ASK-HS[outsideWorkspace]; offer:none; ev?".to_owned(),
            ),
            "HOME" => (
                "ASK[alwaysAsk]; offer:none".to_owned(),
                "ASK-HS[alwaysAsk]; offer:none; ev?".to_owned(),
            ),
            "GITFOLDER" => (
                "ASK[gitFolder]; fp; offer:none".to_owned(),
                "ASK-HS[gitFolder]; fp; offer:none; ev?".to_owned(),
            ),
            other => panic!("unknown expectation {other}"),
        };
        for mode in ASKING {
            rows.row(&setup(given, mode, P::None), text, &ask);
        }
        rows.row(&setup(given, Mode::Auto, P::T), text, &auto);
        if kind == "STOP" {
            rows.row(&setup(given, Mode::Auto, P::F), text, &auto);
        }
    }
}

/// Rows of rules, expectation and commands.
pub type Table<'a> = &'a [(&'a str, &'a str, &'a [&'a str])];

pub fn run(table: Table) {
    let mut rows = Rows::new();
    for (rules, want, texts) in table {
        for text in *texts {
            check(&mut rows, rules, want, text);
        }
    }
    rows.done();
}

pub const UNKNOWN: &str = "STOP unknownWord";

#[test]
fn coded_characters_it_cannot_be_sure_of_ask() {
    run(&[
        (
            "npm test",
            UNKNOWN,
            &[
                r"npm $'\x{74}est'",
                r"npm $'\564est'",
                r"npm $'\u74est'",
                r"npm $'test\u0080'",
                r"npm $'test\U00000080'",
                r"npm $'test\U00000000zz'",
                r"npm $'test\0zz'",
                r"npm $'test\x00zz'",
                r"npm $'te\000zz'st",
                r"npm $'test\c@zz'",
                r"npm $'test\u0000zz'",
                r"npm $'test\400zz'",
                r"npm $'test\x{0}zz'",
                r"$'\x{6e}pm' test",
                r"$'npm\0x' test",
                r"npm test $'\x{2d}-watch'",
                r"npm test $'\x2d-'$'\x{77}atch'",
                r"npm test pre$'\u00c1'post",
                r"npm test --name=$'\400'",
                r"(npm test $'\x{41}')",
                r"for i in $'\x{41}'; do npm test; done",
                r"case $'\x{61}' in a) npm test;; esac",
                r"case a in $'\x{61}') npm test;; esac",
                r"[[ $'\x{61}' == a ]] && npm test",
                r"time npm test $'\x{41}'",
                r"npm test > $'src/\x{6e}ew.txt'",
            ],
        ),
        (
            "echo",
            UNKNOWN,
            &[
                r"echo $'\x{41'",
                r"echo $'\x{}'",
                r"echo $'\x{141}'",
                r"echo $'\x{4g}'",
                r"echo $'\x{g}'",
                r"echo $'\400'",
                r"echo $'\777'",
                r"echo $'\200'",
                r"echo $'\377'",
                r"echo $'\x80'",
                r"echo $'\xff'",
                r"echo $'\xc3\xa9'",
                r"echo $'\303\251'",
                r"echo $'\u00e9'",
                r"echo $'\u80'",
                r"echo $'\uffff'",
                r"echo $'\u41\u00e9'",
                r"echo $'\u'",
                r"echo $'\U'",
                r"echo $'\u0'",
                r"echo $'\ug'",
                r"echo $'\u{41}'",
                r"echo $'\U110000'",
                r"echo $'\cA'",
                r"echo $'\c'",
                r"echo $'\c?'",
                r"echo $'\c\\x'",
                r"echo $'\c\'x'",
                r"echo $'\0'",
                r"echo $'\08'",
                r"echo $'\x'",
                r"echo $'\xg1'",
                r"echo $'\x41\x80\x41'",
            ],
        ),
        ("npm", UNKNOWN, &[r"npm $'\0' test"]),
        (
            "npm run build, echo",
            UNKNOWN,
            &[r"npm run build && echo $'\x{41}'"],
        ),
        (
            "npm test, tee",
            UNKNOWN,
            &[r"npm test | tee $'src/\x{6f}ut.txt'"],
        ),
        (
            "cat",
            UNKNOWN,
            &[
                "cat <<$'E\\x{4f}F'\nx\n$E\\x{4f}F",
                r"cat <<< $'\x{41}'",
                r"cat < $'src/\x{61}.rs'",
                r"cat $'src/\x{61}.rs'",
            ],
        ),
        ("git commit", UNKNOWN, &[r"git commit -m $'caf\xc3\xa9'"]),
        ("!rm build/out.txt", UNKNOWN, &[r"rm $'build/out.\564xt'"]),
        (
            "!cd src, npm test",
            UNKNOWN,
            &[r"cd $'s\x{72}c' && npm test"],
        ),
        ("./build.sh", UNKNOWN, &[r"./$'build\x{2e}sh'"]),
        ("bash", UNKNOWN, &[r"bash $'build\x{2e}sh'"]),
        (
            "",
            UNKNOWN,
            &[r"> $'src/\x{6e}ew.rs'", r"> $'src/new.rs\0/../../x'"],
        ),
    ]);
}

/// A name that may be a secret file or an outside path asks or is denied in every mode, also with rules for it.
#[test]
fn unsure_secret_and_outside_names_never_pass() {
    let mut rows = Rows::new();
    let texts = [
        r"cat $'\456env'",
        r"cat $'\x{2e}env'",
        r"cat $'.env\0zzz'",
        r"cat $'.en\0zzz'v",
        r"cat $'id_\x{72}sa'",
        r"cat $'\457c/other/a.txt'",
        r"rm -rf $'\x{2e}./other'",
    ];
    let rules = [
        "allow shell cat",
        "allow shell rm",
        "allow read C:/other/**",
    ];
    for text in texts {
        for mode in [Mode::Ask, Mode::AcceptEdits, Mode::Auto] {
            let v = S::auto().mode(mode).p(P::T).r(&rules).raw(text).v;
            let denied = v.decision == Decision::Deny;
            let asked = v.decision == Decision::Ask
                && v.hard_stop == (mode == Mode::Auto)
                && v.offer.is_none()
                && v.shell.as_ref().is_some_and(|s| !s.fully_parsed);
            if !denied && !asked {
                rows.fail(format!("{text:?} in {mode:?}: {v:?}"));
            }
        }
    }
    rows.done();
    run(&[
        ("cat", "DENY", &[r"cat .env $'\x{41}'"]),
        ("deny git push", UNKNOWN, &[r"$'\x{67}it' push"]),
        ("deny git push", UNKNOWN, &[r"git $'\u00f0ush' origin"]),
    ]);
}

#[test]
fn plain_coded_characters_are_read() {
    run(&[
        (
            "grep",
            "RULE",
            &[
                r"grep $'\t' src/main.rs",
                r"grep 'a\x{41}' src/main.rs",
                r#"grep "a\x{41}\400" src/main.rs"#,
            ],
        ),
        ("git commit", "RULE", &[r"git commit -m $'one\ntwo'"]),
        (
            "npm test",
            "RULE",
            &[
                r"npm $'\164est'",
                r"npm $'\x74est'",
                r"$'\x6e\160m' test",
                r"npm $'\u0074est'",
                r"npm $'\U00000074est'",
                r"$'\u006e\U70m' test",
                r"npm test pre$'\u0041'post",
                r"npm test # $'\x{41}'",
            ],
        ),
        (
            "echo",
            "RULE",
            &[
                r"echo $'it\'s'",
                r#"echo $'a\"b\?'"#,
                r"echo $'\x41\x7e\176'",
                r"echo $'\1011'",
                r"echo $'\x411'",
                r"echo $'\x9g'",
                r"echo $'\11x'",
                r"echo $'a\\x{41}'",
                r"echo $'a\\400\\u0041\\0'",
                r"echo $'x{41} u0041 400'",
                r"echo $'\u41'",
                r"echo $'\u1\u007f\U0000007f'",
                r"echo $'\u00411'",
                r"echo $'\u4g'",
                r"echo $'' $'a\\b'",
                r"echo a\$'\x{41}'",
                "echo $'é'",
                r"echo $'\e[0m'",
                r"echo $'\a\b\f\v\r\E'",
                r"echo $'\001\177\x1b'",
                r"echo $'a\8'",
                r"echo $'a\z'",
                r"echo $'a\X41'",
                r"echo $'a\N{DOT}'",
                r"echo $'a\.\/x'",
                "echo $'a\\\nb'",
            ],
        ),
        ("printf", "RULE", &[r"printf 'a\400\u0041\0'"]),
        (
            "cat",
            "RULE",
            &["cat <<'EOF'\n$'\\x{41}'\nEOF", r"cat $'\0056env'"],
        ),
        ("!rm build/out.txt", "RULE", &[r"rm $'build/out.\x74xt'"]),
        (
            "cat",
            "DENY",
            &[
                r"cat $'\x2eenv'",
                r"cat $'\056env'",
                r"cat $'\56\145nv'",
                r"cat $'.\x65nv.local'",
                r"cat sub/$'\x2e'env",
                r"cat $'\u002eenv'",
                r"cat $'\U0000002eenv'",
                r"cat $'.\u65nv'",
            ],
        ),
        ("tool", "DENY", &[r"tool --key=$'id_\162sa'"]),
        ("curl", "DENY", &[r"curl -d @$'\x2eenv' x"]),
        ("ssh", "DENY", &[r"ssh -i $'server.p\x65m' host"]),
        (
            "deny git push",
            "DENY",
            &[
                r"git $'\160ush' origin",
                r"git $'\u0070ush' origin",
                r"git $'\U00000070ush' origin",
                r"$'\u0067it' push",
            ],
        ),
        (
            "",
            "DENY",
            &[
                r"> $'\x2eenv'",
                r"> $'\u002eenv'",
                r"> $'\u002egit/hooks/pre-commit'",
                r"> .git/$'\U00000068ooks'/pre-commit",
            ],
        ),
        (
            "cat",
            "OUTSIDE",
            &[
                r"cat $'/c/other/a.txt'",
                r"cat $'\x2fc/other\57a.txt'",
                r"cat $'C:\\other\\a.txt'",
            ],
        ),
        ("rm", "OUTSIDE", &[r"rm -rf $'\x2e\x2e/other'"]),
        (
            "",
            "OUTSIDE",
            &[r"> $'\x2e\x2e/x.txt'", r"> $'\u002e\u002e/x'"],
        ),
        (
            "ls",
            "HOME",
            &[
                r"ls $'/c/Users/me/\x2esvapna'",
                r"ls $'/c/Users/me/\u002esvapna'",
                r"ls /c/Users/me/.$'\U73vapna'",
            ],
        ),
        (
            "cp",
            "GITFOLDER",
            &[
                "cp src/main.rs .git/hooks/pre-commit",
                r"cp src/main.rs $'\u002egit/hooks/pre-commit'",
            ],
        ),
        (
            "",
            "INSIDE",
            &[r"> $'src/\x6eew.rs'", r"> $'src/\u006eew.rs'"],
        ),
        ("echo", UNKNOWN, &[r#"echo "a$'\x{41}'""#]),
        ("echo", "STOP powershell", &[r"ps:echo $'\x{41}'"]),
    ]);
}

pub const GIT: &str = "STOP gitForm";

/// Every start of a long option from its first letter on.
pub fn starts(full: &str) -> Vec<&str> {
    (3..=full.len()).map(|n| &full[..n]).collect()
}

/// Every start of each option asks on this git command, with its value after `=` and as the next word.
fn starts_ask(rows: &mut Rows, command: &str, options: &[&str], rest: &str) {
    for option in options.iter().flat_map(|o| starts(o)) {
        for text in [
            format!("{command} {option}=x {rest}"),
            format!("{command} {option} x {rest}"),
        ] {
            check(rows, command, GIT, &text);
        }
    }
}

const PROGRAM: [&str; 3] = ["--upload-pack", "--receive-pack", "--exec"];

#[test]
fn shortened_git_program_options_ask() {
    let mut rows = Rows::new();
    for (command, rest) in [
        ("git fetch", "origin"),
        ("git pull", "origin"),
        ("git clone", "https://example.invalid/r.git"),
        ("git push", "origin main"),
        ("git ls-remote", "origin"),
        ("git rebase", "main"),
        ("git archive", "HEAD"),
        ("git send-pack", "origin main"),
        ("git fetch-pack", "origin main"),
        ("git remote", "update"),
        ("git submodule", "update"),
        ("git upload-archive", "origin"),
    ] {
        starts_ask(&mut rows, command, &PROGRAM, rest);
    }
    rows.done();
}

#[test]
fn shortened_git_options_ask_wherever_they_stand() {
    run(&[
        (
            "git fetch",
            GIT,
            &[
                "git fetch origin main --upl=x",
                "git fetch origin --upl x main",
                "git fetch --quiet --prune --upl=x origin",
                "git fetch --all --upl=x",
                r#"git fetch "--upl=x" origin"#,
                "git fetch --u'plo'ad=x origin",
                r#"git fetch --upl="x y" origin"#,
                r"git fetch --up\l=x origin",
                r"git fetch $'--\x75pl=x' origin",
                "git fetch --upl= origin",
                "git fetch --upl",
                "git fetch --upl=./build.sh origin",
                "git.exe fetch --upl=x origin",
                "GIT fetch --upl=x origin",
                "for i in 1 2; do git fetch --upl=x origin; done",
                "git fetch --upload-pack=x origin",
            ],
        ),
        (
            "git push",
            GIT,
            &[
                "git push origin main --exe x",
                "(git push --exe=x origin)",
                "git push origin -- --exec=x",
                "git push origin -- --exe=x",
            ],
        ),
        (
            "git rebase",
            GIT,
            &[
                "git rebase --root --ex x",
                "git rebase -x x main",
                "git rebase --up main",
            ],
        ),
        (
            "git pull",
            GIT,
            &["timeout 5 git pull --upl=x origin", "git pull --e origin"],
        ),
        (
            "git ls-remote",
            GIT,
            &["git ls-remote origin --upl=x", "git ls-remote --re origin"],
        ),
        (
            "git clone",
            GIT,
            &["git clone -u x https://example.invalid/r.git"],
        ),
        (
            "git archive",
            GIT,
            &["git archive --remote=origin --exec=x HEAD"],
        ),
        (
            "!git fetch --upl=x origin",
            GIT,
            &["git fetch --upl=x origin"],
        ),
        ("git", GIT, &["git fetch --upl=x origin"]),
        ("git FETCH", GIT, &["git FETCH --upl=x origin"]),
        ("git remote", GIT, &["git remote update --upl=x"]),
        (
            "git submodule",
            GIT,
            &["git submodule update --init --upl=x"],
        ),
        (
            "git --no-pager fetch",
            GIT,
            &["git --no-pager fetch --upl=x origin"],
        ),
        ("git -P push", GIT, &["git -P push --exe=x origin"]),
        (
            "/mingw64/bin/git fetch",
            GIT,
            &["/mingw64/bin/git fetch --upl=x origin"],
        ),
        (
            "npm test, git fetch",
            GIT,
            &["npm test && git fetch --upl=x origin"],
        ),
        ("deny git fetch", "DENY", &["git fetch --upl=x origin"]),
    ]);
}

#[test]
fn git_grep_opening_a_program_asks() {
    let mut rows = Rows::new();
    for option in starts("--open-files-in-pager") {
        for text in [
            format!("git grep {option}=x foo"),
            format!("git grep {option} foo"),
        ] {
            check(&mut rows, "git grep", GIT, &text);
        }
    }
    rows.done();
    run(&[
        (
            "git grep",
            GIT,
            &[
                "git grep -Ox foo",
                "git grep -O foo",
                "git grep -nOx foo",
                "git grep -inO foo",
                "git grep -3O foo",
                r#"git grep -O"x y" foo"#,
                "git grep -n --op=x -e foo",
                "git grep foo --op=x",
                "git grep foo -- -Ox",
            ],
        ),
        ("git --no-pager grep", GIT, &["git --no-pager grep -Ox foo"]),
    ]);
}

#[test]
fn ordinary_git_options_keep_their_rule() {
    run(&[
        (
            "git fetch",
            "RULE",
            &[
                "git fetch --unshallow",
                "git fetch --update-shallow origin",
                "git fetch --update-head-ok origin",
                "git fetch --uns",
                "git fetch --recurse-submodules --refetch origin",
                "git fetch --prune --tags --depth=1 origin main",
                "git fetch -- origin",
                "git fetch --no-upload-pack origin",
                "git fetch --upload-packs=x origin",
                "git fetch --UPL=x origin",
            ],
        ),
        (
            "git pull",
            "RULE",
            &[
                "git pull --rebase origin main",
                "git pull --reb",
                "git pull --edit --unshallow",
            ],
        ),
        (
            "git push",
            "RULE",
            &[
                "git push --recurse-submodules=check origin main",
                "git push --recu=no origin main",
                "git push -u origin main",
                "git push --set-upstream --repo=origin",
                "git push -- origin main",
                "git push origin +main",
            ],
        ),
        (
            "git clone",
            "RULE",
            &[
                "git clone --recursive --reference-if-able=ref https://example.invalid/r.git",
                "git clone --remote-submodules --reject-shallow https://example.invalid/r.git",
            ],
        ),
        (
            "git ls-remote",
            "RULE",
            &["git ls-remote --refs --exit-code origin"],
        ),
        (
            "git rebase",
            "RULE",
            &[
                "git rebase main",
                "git rebase --empty=drop main",
                "git rebase --update-refs --rebase-merges main",
                "git rebase --no-reschedule-failed-exec --reapply-cherry-picks main",
            ],
        ),
        ("git archive", "RULE", &["git archive --format=tar HEAD"]),
        (
            "git submodule",
            "RULE",
            &["git submodule update --init --recursive --remote --reference ref"],
        ),
        (
            "git remote",
            "RULE",
            &["git remote update --prune", "git remote -v"],
        ),
        (
            "git grep",
            "RULE",
            &[
                "git grep -o foo",
                "git grep -e foo --or -e bar",
                "git grep --only-matching foo",
                "git grep --on foo",
                "git grep -n Ofoo",
                "git grep -eO",
                "git grep -neO",
                "git grep -fO foo",
                "git grep -A3 -B3 -C3 -m3 foo",
                "git grep -mO foo",
                "git grep -AO foo",
                "git grep -BO foo",
                "git grep -CO foo",
                "git grep -- foo",
            ],
        ),
        ("git add", "RULE", &["git add --u"]),
        (
            "git commit",
            "RULE",
            &["git commit --e -m x", r#"git commit -m "--exec and --upl""#],
        ),
        ("git log", "RULE", &["git log --exec"]),
        ("echo", "RULE", &["echo git fetch --upl=x"]),
        ("npm test", "RULE", &["npm test --exe --upl=x"]),
    ]);
}

pub const NAME: &str = "STOP assignment";

#[test]
fn loops_with_a_capital_name_ask() {
    run(&[
        (
            "npm test",
            NAME,
            &[
                "for PATH in ./bin; do npm test; done",
                "for HOME in ./x; do npm test; done",
                "for IFS in a; do npm test; done",
                "for BASH_ENV in ./x; do npm test; done",
                "for F in a b; do npm test; done",
                "for Path in ./bin; do npm test; done",
                "for pATH in ./bin; do npm test; done",
                "for myFile in a; do npm test; done",
                "for file_A in a; do npm test; done",
                "for _X1 in a; do npm test; done",
                "for PATH in ./bin; do :; done; npm test",
                "for PATH in ./bin; do :; done && npm test",
                "for PATH; do npm test; done",
                "for PATH do npm test; done",
                "for PATH in; do npm test; done",
                "for PATH in ./bin\ndo\nnpm test\ndone",
                "for \\\nPATH in ./bin; do npm test; done",
                "for ((PATH=0;PATH<1;PATH++)); do npm test; done",
                "for ((I=0;I<3;I++)); do npm test; done",
                "for ((i=0,PATH=7;i<1;i++)); do npm test; done",
                "for ((i=0;(PATH=7)<1;i++)); do npm test; done",
                "for ((i=0;i<1;i++,PATH=3)); do npm test; done",
                "for ((i=0;i<1;i++,PATH+=3)); do npm test; done",
                "for ((i=(PATH=5);i<6;i++)); do npm test; done",
                "for ((a[PATH=4]=0;a[4]<1;a[4]++)); do npm test; done",
                "for (( PATH = 0 ; PATH < 1 ; PATH++ )) ; do npm test; done",
                "for ((PATH=0;PATH<1;PATH++)) { npm test; }",
                "for ((i=0;i<N;i++)); do npm test; done",
                "for ((i=0;i<maxCount;i++)); do npm test; done",
                "(for PATH in ./bin; do npm test; done)",
                "(for PATH in ./bin; do :; done); npm test",
                "{ for PATH in ./bin; do :; done; }; npm test",
                "f() { for PATH in ./bin; do npm test; done; }; f",
                "case a in a) for PATH in ./bin; do npm test; done;; esac",
                "for i in 1 2; do for PATH in ./bin; do npm test; done; done",
                "for PATH in ./bin; do for i in 1 2; do npm test; done; done",
                "! for PATH in ./bin; do npm test; done",
                "time for PATH in ./bin; do npm test; done",
                "for PATH in ./bin; do npm test; done > src/out.txt",
            ],
        ),
        (
            "git fetch",
            NAME,
            &["for GIT_SSH_COMMAND in ./x; do git fetch; done"],
        ),
        (
            "npm test, true",
            NAME,
            &[
                "if true; then for PATH in ./bin; do npm test; done; fi",
                "if true; then :; else for PATH in ./bin; do npm test; done; fi",
                "while true; do for PATH in ./bin; do npm test; done; done",
                "until for PATH in ./bin; do npm test; done; do true; done",
            ],
        ),
        (
            "npm run build, npm test",
            NAME,
            &[
                "npm run build && for PATH in ./bin; do npm test; done",
                "npm run build || for PATH in ./bin; do npm test; done",
                "npm run build; for PATH in ./bin; do npm test; done",
            ],
        ),
        (
            "npm test, cat",
            NAME,
            &["for PATH in ./bin; do npm test; done | cat"],
        ),
        ("", NAME, &["for PATH in ./bin; do > src/out.txt; done"]),
        ("cat", "DENY", &["for PATH in ./bin; do cat .env; done"]),
        (
            "deny npm test",
            "DENY",
            &["for PATH in ./bin; do npm test; done"],
        ),
    ]);
}

/// Loop forms the parser doesn't read ask as such, whatever the name.
#[test]
fn loops_the_parser_cannot_read_ask() {
    run(&[(
        "npm test",
        "STOP parseError",
        &[
            "select PATH in ./bin; do npm test; break; done",
            "select Path in ./bin; do npm test; break; done",
            "select x in a b; do npm test; break; done",
            "for PATH in ./bin; { npm test; }",
        ],
    )]);
}

#[test]
fn loops_with_a_small_name_keep_their_rule() {
    run(&[
        (
            "npm test",
            "RULE",
            &[
                "for i in 1 2 3; do npm test; done",
                "for file_1 in a b; do npm test; done",
                "for _ in 1 2; do npm test; done",
                "for i in PATH HOME README.md; do npm test; done",
                "for ((i=0;i<3;i++)); do npm test; done",
                "for ((i=0,j=3;i<j;i++,j--)); do npm test; done",
                "for ((i=0;i<0xFF;i++)); do npm test; done",
                "for ((i=0;i<3;i++)) { npm test; }",
                "for ((;;)); do npm test; done",
                "for i; do npm test; done",
                "npm test FOR PATH IN",
                "npm test # for PATH in ./bin",
                "for http_proxy in x; do npm test; done",
                "for path in ./bin; do npm test; done",
            ],
        ),
        (
            "git commit",
            "RULE",
            &[r#"for i in 1 2; do git commit -m "Fix PATH"; done"#],
        ),
        (
            "npm test, true",
            "RULE",
            &["if true; then for i in 1; do npm test; done; fi"],
        ),
        ("true, npm test", "RULE", &["while true; do npm test; done"]),
        (
            "npm test, npm run build",
            "RULE",
            &["(for i in 1 2; do npm test; done) && npm run build"],
        ),
        ("echo", "RULE", &[r#"echo "for PATH in a; do x; done""#]),
        (
            "cat",
            "RULE",
            &["cat <<'EOF'\nfor PATH in x; do y; done\nEOF"],
        ),
        (
            "npm test",
            UNKNOWN,
            &["for file in *.rs; do npm test; done"],
        ),
        ("echo", UNKNOWN, &["for i in 1 2; do echo $i; done"]),
        ("", "INSIDE", &["for i in 1 2; do > src/out.txt; done"]),
    ]);
}

/// bash reads a name's value in a `for ((…))` header as arithmetic again, so each name there starts as a plain number and no other loop sets it.
#[test]
fn a_name_an_arithmetic_header_is_not_sure_of_asks() {
    run(&[
        (
            "npm test",
            UNKNOWN,
            &[
                "for x in a; do for ((i=x;i<1;i++)); do npm test; done; done",
                "for x in a; do for ((i=0;i<x;i++)); do npm test; done; done",
                "for x in a; do for ((i=0;i<1;i+=x)); do npm test; done; done",
                "for x in a; do for ((i=0;i<3;b[x]++)); do npm test; done; done",
                "for x in a; do for ((x=0;x<3;x++)); do npm test; done; done",
                "for x in a; do :; done; for ((i=x;i<1;i++)); do npm test; done",
                "for x in a; do npm test; done && for ((i=x;i<1;i++)); do npm test; done",
                "for i in 1 2; do for ((j=x;j<1;j++)); do npm test; done; for x in a; do npm test; done; done",
                "for x in b; do for y in a; do for ((i=x;i<1;i++)); do npm test; done; done; done",
                "for x in 1 2 a; do for ((i=x;i<1;i++)); do npm test; done; done",
                "for x in 1; do for x in a; do for ((i=x;i<1;i++)); do npm test; done; done; done",
                "for x in y=7; do for ((i=x;i<1;i++)); do npm test; done; done",
                "for x in 'y=7'; do for ((i=x;i<1;i++)); do npm test; done; done",
                "for x in '1 2'; do for ((i=x;i<1;i++)); do npm test; done; done",
                "for x in -1; do for ((i=x;i<1;i++)); do npm test; done; done",
                "for x in 1+1; do for ((i=x;i<1;i++)); do npm test; done; done",
                "for x in ''; do for ((i=x;i<1;i++)); do npm test; done; done",
                "for _x in a; do for ((i=_x;i<1;i++)); do npm test; done; done",
                "for x1 in a; do for ((i=x1;i<1;i++)); do npm test; done; done",
                "(for x in a; do npm test; done); for ((i=x;i<1;i++)); do npm test; done",
                r#"for ((i=0;i<"3";i++)); do npm test; done"#,
                "for ((i=0;i<'3';i++)); do npm test; done",
                r"for ((i=0;i<\3;i++)); do npm test; done",
                r#"for ((i="0";i<3;i++)); do npm test; done"#,
                "for ((i=0;i<$n;i++)); do npm test; done",
                "for ((i=x;i<3;i++)); do npm test; done",
                "for ((i=0;i<xs;i++)); do npm test; done",
                "for ((i=0;i<_;i++)); do npm test; done",
                "for ((_;0;)); do npm test; done",
                "for ((;i<3;i++)); do npm test; done",
                "for ((;;i++)); do npm test; done",
                "for ((;i=0;i++)); do npm test; done",
                "for ((i;i<3;i++)); do npm test; done",
                "for ((i++;i<3;i++)); do npm test; done",
                "for ((a[i]=0;a[0]<3;a[0]++)); do npm test; done",
                "for ((i=0;a[i]<3;i++)); do npm test; done",
                "for ((i=0;i<a[0];i++)); do npm test; done",
                "for ((i=0;i<3;j++)); do npm test; done",
                "for ((i=0,j=i;i<3;i++)); do npm test; done",
                "for ((i=0,j;i<3;i++)); do npm test; done",
                "for ((i=0;j=0,j<3;i++)); do npm test; done",
                "for ((i+=0;i<3;i++)); do npm test; done",
                "for ((i==0;i<3;i++)); do npm test; done",
                "for (((i=0);i<3;i++)); do npm test; done",
                "for ((i=(0);i<3;i++)); do npm test; done",
                "for ((i=-1;i<3;i++)); do npm test; done",
                "for ((i=0x1;i<3;i++)); do npm test; done",
                "for ((i=1+1;i<3;i++)); do npm test; done",
                "for ((i=;i<3;i++)); do npm test; done",
                "for ((i=0;i<3;i+=é)); do npm test; done",
                "for ((i=0 1;i<3;i++)); do npm test; done",
                "for ((i=0;i<1;i++)); do for ((j=i;j<1;j++)); do npm test; done; done",
                "for ((i=0;i<1;i++)); do for ((j=0;j<i;j++)); do npm test; done; done",
                "for ((i=0;i<1;i++)); do npm test; done; for ((;i<3;i++)); do npm test; done",
                "for x in 1 2 3; do for ((i=x;i<3;i++)); do npm test; done; done",
                "for x; do for ((i=x;i<3;i++)); do npm test; done; done",
                "for x in a b; do for ((i=0;i<xs;i++)); do npm test; done; done",
                "for i in 1 2; do for ((i=0;i<3;i++)); do npm test; done; done",
                "for ((i=0;i<3;i++)); do for i in 1 2; do npm test; done; done",
                "for ((i=0;i<3;i++)); do npm test; done; for i in a b; do npm test; done",
                "(for i in a b; do npm test; done); for ((i=0;i<3;i++)); do npm test; done",
                "for i; do for ((i=0;i<3;i++)); do npm test; done; done",
                "for j in 1; do for ((i=0,j=3;i<j;i++)); do npm test; done; done",
            ],
        ),
        (
            "npm test",
            "RULE",
            &[
                "for ((i=10;i>0;i--)); do npm test; done",
                "for ((i=0;i<3;i+=2)); do npm test; done",
                "for (( i = 0 , j = 3 ; i < j ; i++ )); do npm test; done",
                "for ((i=0;;)); do npm test; done",
                "for ((i=0;1;)); do npm test; done",
                "for ((i=0;i<1;i++)); do for ((j=0;j<1;j++)); do npm test; done; done",
                "for ((i=0;i<1;i++)); do for ((i=0;i<1;i++)); do npm test; done; done",
                "for x in a b; do for ((i=0;i<3;i++)); do npm test; done; done",
                "for x in a b; do for ((xs=0;xs<3;xs++)); do npm test; done; done",
                "for x in a b; do npm test; done",
            ],
        ),
    ]);
}

/// A name the first part reads before it sets it asks.
#[test]
fn a_name_read_before_its_number_asks() {
    run(&[(
        "npm test",
        UNKNOWN,
        &[
            "for ((i<3,i=0;i<3;i++)); do npm test; done",
            "for ((i++,i=0;i<3;i++)); do npm test; done",
            "for ((i,i=0;i<3;i++)); do npm test; done",
        ],
    )]);
}

/// A case pattern with a `$` or a backtick is read as a word; a plain glob is fine.
#[test]
fn case_patterns_are_read_as_words() {
    run(&[
        (
            "npm test",
            UNKNOWN,
            &[
                "case a in $x) npm test;; esac",
                r#"case a in "$x") npm test;; esac"#,
                "case a in ${x}) npm test;; esac",
                "case a in b|$x) npm test;; esac",
                "case a in b) npm test;; $x) npm test;; esac",
                "case a in $((1+1))) npm test;; esac",
                r"case a in $'\u00e9') npm test;; esac",
            ],
        ),
        (
            "npm test",
            "STOP commandSubstitution",
            &[
                "case a in $(x)) npm test;; esac",
                "case a in `x`) npm test;; esac",
            ],
        ),
        (
            "npm test",
            "RULE",
            &[
                "case a in *) npm test;; esac",
                "case a in a*|?b) npm test;; esac",
                "case a in [ab]) npm test;; esac",
                "case a in '$x') npm test;; esac",
                r"case a in \$x) npm test;; esac",
                r"case a in $'\x61'|$'\t'|$'\u0061') npm test;; esac",
            ],
        ),
        ("npm test", "HOME", &["case a in $HOME) npm test;; esac"]),
    ]);
}

const SHELL: &str = "STOP interpreter";

/// Commands of a shell with a `+` option, which ask like the same command with `-`.
const PLUS: [(&str, &str); 42] = [
    ("bash", "bash +x build.sh"),
    ("!bash +x build.sh", "bash +x build.sh"),
    ("printf, bash", "printf 'x' > new.sh && bash +x new.sh"),
    ("bash", "bash +x missing"),
    ("bash", "bash +x"),
    ("bash", "bash +x < build.sh"),
    ("printf, bash", "printf 'x' | bash +s"),
    ("bash", "bash +c 'npm test'"),
    ("bash", "bash +e -c 'npm test'"),
    ("bash", "bash -c +e 'npm test'"),
    ("bash", "bash +ec 'npm test'"),
    ("bash", "bash +xc 'npm test'"),
    ("bash", "bash +o posix build.sh"),
    ("bash", "bash +O extglob build.sh"),
    ("bash", "bash +eo posix build.sh"),
    ("bash", "bash +e +u build.sh"),
    ("bash", "bash -e +x build.sh"),
    ("bash", "bash +x -e build.sh"),
    ("bash", "bash +x -- build.sh"),
    ("bash", "bash + build.sh"),
    ("bash", "bash +x ./build.sh arg"),
    ("bash", "bash +x /c/other/a.txt"),
    ("bash", "bash +z build.sh"),
    ("bash", "bash +x.sh"),
    ("bash", r#"bash "+x" build.sh"#),
    ("bash", r"bash \+x build.sh"),
    ("sh", "sh +x build.sh"),
    ("sh", "sh +c 'npm test'"),
    ("dash", "dash +x build.sh"),
    ("dash", "dash +e -c 'npm test'"),
    ("zsh", "zsh +x build.sh"),
    ("zsh", "zsh +o nomatch build.sh"),
    ("ksh", "ksh +x build.sh"),
    ("ksh", "ksh +e -c 'npm test'"),
    ("bash", "bash.exe +x build.sh"),
    ("bash", "BASH +x build.sh"),
    ("/usr/bin/bash", "/usr/bin/bash +x build.sh"),
    ("npm test, bash", "npm test && bash +x build.sh"),
    ("bash", "(bash +x build.sh)"),
    ("bash", "timeout 5 bash +x build.sh"),
    ("bash", "for i in 1; do bash +x build.sh; done"),
    ("bash", "bash +x build.sh > src/out.txt"),
];

/// The verdict as JSON text with every `+` written `-`, without the path arguments, where only a `+` option is listed.
fn minus(v: &Verdict) -> String {
    let mut v = v.clone();
    for c in v.shell.iter_mut().flat_map(|s| &mut s.commands) {
        c.path_arguments.clear();
    }
    let json = serde_json::to_string(&v).expect("a verdict as JSON");
    json.replace('+', "-")
}

#[test]
fn a_shells_plus_options_are_read_as_options() {
    let mut rows = Rows::new();
    for (rules, text) in PLUS {
        check(&mut rows, rules, SHELL, text);
        for mode in [Mode::Ask, Mode::AcceptEdits, Mode::Auto] {
            for p in [P::None, P::T, P::F] {
                let s = setup(rules, mode, p);
                let (plus, dash) = (s.raw(text).v, s.raw(&text.replace('+', "-")).v);
                if minus(&plus) != minus(&dash) {
                    rows.fail(format!(
                        "{text:?} in {mode:?}: {plus:?}, with `-`: {dash:?}"
                    ));
                }
            }
        }
    }
    rows.done();
    run(&[
        (
            "bash",
            SHELL,
            &[
                r"bash $'\x2bx' build.sh",
                "bash -x build.sh",
                "bash -- +x.sh",
            ],
        ),
        ("bash", "DENY", &["bash +x build.sh .env"]),
        ("deny bash", "DENY", &["bash +x build.sh"]),
    ]);
}

#[test]
fn only_a_shell_reads_plus_as_an_option() {
    for (path, word, want) in [
        ("bash", "+x", true),
        ("sh", "+", true),
        ("/usr/bin/BASH.exe", "+o", true),
        ("bash", "-x", true),
        ("bash", "x+", false),
        ("bash", "./+x", false),
        ("python", "+x", false),
        ("python", "-m", true),
        ("node", "+x", false),
        ("run", "+x", false),
    ] {
        assert_eq!(reads_as_option(path, word), want, "{path} {word}");
    }
}

#[test]
fn a_plus_elsewhere_keeps_its_rule() {
    run(&[
        (
            "bash",
            "RULE",
            &[
                "bash build.sh",
                "bash build.sh +x",
                "bash build.sh +c text",
                "bash ./+x.sh",
                "bash build+x.sh",
            ],
        ),
        ("./+x.sh", "RULE", &["./+x.sh"]),
        ("python", "RULE", &["python +x.py"]),
        ("node", "RULE", &["node +x.js"]),
        ("perl", "RULE", &["perl +x.pl"]),
        ("chmod", "RULE", &["chmod +x build.sh"]),
        ("date", "RULE", &["date +%Y"]),
        ("tail", "RULE", &["tail +5 src/main.rs"]),
        ("npm test", "RULE", &["npm test +x"]),
        ("echo", "RULE", &["echo bash +x build.sh"]),
        ("cargo +nightly", "RULE", &["cargo +nightly build"]),
        ("vim", "RULE", &["vim +10 src/main.rs"]),
    ]);
    let mut rows = Rows::new();
    for (text, file) in [
        ("bash build.sh +x", r"W\build.sh"),
        ("bash ./+x.sh", r"W\+x.sh"),
        ("./+x.sh", r"W\+x.sh"),
        ("python +x.py", r"W\+x.py"),
        ("node +x.js", r"W\+x.js"),
        ("perl +x.pl", r"W\+x.pl"),
    ] {
        let want = format!("ASK-HS[exactly[unpinnedRun@{file}]]; fp; rfs[{file}]");
        rows.row(&setup("", Mode::Auto, P::F), text, &want);
    }
    rows.done();
}

#[test]
fn the_forms_ask_together_and_a_long_ordinary_line_keeps_its_rules() {
    run(&[
        ("git fetch", UNKNOWN, &[r"git fetch $'--upl\x{3d}x' origin"]),
        ("bash", UNKNOWN, &[r"bash $'\x{2b}x' build.sh"]),
        (
            "bash, git fetch",
            NAME,
            &[r"for PATH in $'\x{2e}/bin'; do bash +x build.sh; git fetch --upl=x; done"],
        ),
        (
            "npm test, cargo build, git status, npm run build",
            "RULE",
            &["npm test && cargo build && git status && for i in 1 2; do npm run build; done"],
        ),
    ]);
}

/// A heredoc's end with a `$` or a backtick asks, quoted or not; a plain or quoted end keeps the rule.
#[test]
fn a_heredoc_end_with_a_dollar_or_backtick_asks() {
    run(&[
        (
            "cat",
            UNKNOWN,
            &[
                "cat <<$'EOF'\na\nEOF\nnpm test\n$EOF",
                "cat <<$\"EOF\"\na\nEOF\nnpm test\n$EOF",
                "cat <<$'E'OF\na\nEOF\nnpm test\n$EOF",
                "cat <<E$'OF'\na\nEOF\nnpm test\nE$OF",
                "cat <<$'E\\x4fF'\na\nEOF\nnpm test\n$E\\x4fF",
                "cat <<$'EOF'\na\n$EOF",
                "cat <<$x\na\n$x",
                "cat <<\"$x\"\na\n$x",
                "cat <<-$x\na\n$x",
                "cat <<'$x'\na\n$x",
                "cat <<\\$x\na\n$x",
                "cat <<E$\na\nE$",
                "cat <<'`'\na\n`",
                "cat <<'E`'\na\nE`",
                "cat <<A <<'$x'\na\nA\nb\n$x",
                "for i in 1 2; do cat <<'$x'\na\n$x\ndone",
            ],
        ),
        (
            "cat",
            "RULE",
            &[
                "cat <<EOF\na\nEOF",
                "cat <<'EOF'\n$x\nEOF",
                "cat <<\"EOF\"\na\nEOF",
                "cat <<\\EOF\na\nEOF",
                "cat <<E'O'F\na\nEOF",
                "cat <<-EOF\n\ta\n\tEOF",
            ],
        ),
    ]);
}

const PARSE: &str = "STOP parseError";

/// A heredoc sign inside double parentheses asks; a comment after them doesn't.
#[test]
fn a_heredoc_sign_in_double_parentheses_asks() {
    run(&[
        (
            "npm test",
            PARSE,
            &[
                "((1<<2)); npm test",
                "((i=1<<2)) && npm test",
                "((i<<=1)); npm test",
                "(((1<<2)+1)); npm test",
                "for ((i=0;i<1<<2;i++)); do npm test; done",
                "for ((i=0;i<9;i=i<<1)); do npm test; done",
                "for ((i=0;i<(1<<2);i++)); do npm test; done",
                "for ((i=0;i<1;i++)); do ((1<<2)); npm test; done",
            ],
        ),
        (
            "npm test",
            "RULE",
            &[
                "for ((i=0;i<3;i++)); do npm test; done # text",
                "for ((i=0;i<3;i++)) # text\ndo npm test; done",
                "for ((i=0;i<3;i++)); do npm test # text\ndone",
                "# ((\nnpm test",
            ],
        ),
        (
            "npm test, cat",
            "RULE",
            &[
                "for ((i=0;i<3;i++)); do npm test; cat <<EOF\na\nEOF\ndone",
                "(npm test; cat <<EOF\na\nEOF\n)",
                "( (npm test; cat <<EOF\na\nEOF\n) )",
            ],
        ),
        ("npm test", "RULE", &["(npm test # text\n)"]),
        (
            "npm test",
            UNKNOWN,
            &[
                "for ((i=0;i<16#ff;i++)); do npm test; done",
                "for ((i=16#FF;i<1;i++)); do npm test; done",
            ],
        ),
    ]);
}

/// A comment inside double parentheses asks.
#[test]
fn a_comment_in_double_parentheses_asks() {
    run(&[(
        "npm test",
        PARSE,
        &[
            "for ((i=0;i<1;i++ # text\n)); do npm test; done",
            "for ((i=0;i<1;i++ #)); do :; done\n)); do npm test; done",
            "for ((i=0;i<1; # text\ni++)); do npm test; done",
            "for (( # text\ni=0;i<1;i++)); do npm test; done",
            "for ((i=0;\n# text\ni<1;i++)); do npm test; done",
            "((1 # text\n)); npm test",
            "((1 + (2 # text\n))); npm test",
        ],
    )]);
}

/// bash reads `((…))` as arithmetic, also where the text looks like commands.
#[test]
fn double_parentheses_around_commands_ask() {
    let mut rows = Rows::new();
    for (rules, text) in [
        ("npm test", "((npm test; npm test))"),
        ("npm test", "((npm test; npm test 'a b'))"),
        ("npm test", "(((npm test; npm test)))"),
        ("npm test", "{ ((npm test; npm test)); }"),
        ("npm test", "if ((npm test; npm test)); then npm test; fi"),
        ("npm test", "((for i in 1 2; do npm test; done))"),
        ("", "((> src/a.txt; > src/b.txt))"),
    ] {
        for mode in [Mode::Ask, Mode::AcceptEdits, Mode::Auto] {
            let v = setup(rules, mode, P::T).raw(text).v;
            let parsed = v.shell.as_ref().is_none_or(|s| s.fully_parsed);
            if v.decision != Decision::Ask || v.hard_stop != (mode == Mode::Auto) || parsed {
                rows.fail(format!("{text:?} in {mode:?}: {v:?}"));
            }
        }
    }
    rows.done();
    run(&[(
        "npm test",
        "RULE",
        &["( (npm test; npm test) )", "(npm test; (npm test))"],
    )]);
}

#[test]
fn a_shallow_file_takes_the_next_word() {
    run(&[
        (
            "git",
            GIT,
            &[
                "git --shallow-file '' rebase -x y main",
                "git --shallow-file x rebase --exec y main",
                "git --shallow-file x fetch --upl=y origin",
                "git --shallow-file=x fetch --upl=y origin",
                "git --no-pager --shallow-file x push --exe=y origin",
                "git --shallow-file x -c a=b status",
            ],
        ),
        (
            "git --shallow-file",
            GIT,
            &["git --shallow-file '' rebase -x y main"],
        ),
        (
            "git --shallow-file",
            "RULE",
            &[
                "git --shallow-file x status",
                "git --shallow-file x rebase main",
                "git --shallow-file x fetch origin",
                "git --shallow-file rebase log -x",
            ],
        ),
    ]);
}
