//! How svapna reads heredoc text, words glued to a closed stream, braces, more git forms, commands that set a name and `name=~`, in Ask, Accept edits and Auto: a form it can't be sure of asks and no remembered rule covers it, while its everyday neighbours keep their rule.

use svapna_policy::{Decision, Mode, Reason};

use crate::forms::{GIT, NAME, UNKNOWN, check, run, setup, starts};
use crate::harness::{Fsv, P, Rows, S, id};

const HEREDOC: &str = "STOP heredocSubstitution";
const SUBSTITUTION: &str = "STOP commandSubstitution";
const ALWAYS: [Mode; 3] = [Mode::Ask, Mode::AcceptEdits, Mode::Auto];

/// Each command asks or is denied in every mode, also with its rules, without an offer.
fn never_passes(table: &[(&str, &[&str])]) {
    let mut rows = Rows::new();
    for (rules, texts) in table {
        for text in *texts {
            for mode in ALWAYS {
                let v = setup(rules, mode, P::T).raw(text).v;
                let asked = v.decision == Decision::Ask && v.hard_stop == (mode == Mode::Auto);
                if !(asked || v.decision == Decision::Deny) || v.offer.is_some() {
                    rows.fail(format!("{text:?} in {mode:?}: {v:?}"));
                }
            }
        }
    }
    rows.done();
}

/// One heredoc with this text, its end word bare.
fn heredoc(text: &str) -> String {
    format!("cat <<EOF\n{text}\nEOF")
}

fn heredocs(want: &str, texts: &[&str]) {
    let mut rows = Rows::new();
    for text in texts {
        check(&mut rows, "cat", want, &heredoc(text));
    }
    rows.done();
}

#[test]
fn heredoc_text_with_an_expansion_asks() {
    heredocs(
        HEREDOC,
        &[
            "${x:=y}",
            "${x=y}",
            "${x:-y}",
            "${x:+y}",
            "${x:?y}",
            "${x-y}",
            "${x?y}",
            "${#x}",
            "${x%/*}",
            "${x#*/}",
            "${x/a/b}",
            "${x:1:2}",
            "${x^^}",
            "${x,,}",
            "${x@P}",
            "${!x}",
            "${!x*}",
            "${a[0]}",
            "${a[x=5]}",
            "${x:y=1}",
            "$[1+1]",
            "$[x=7]",
            "$((1+1))",
            "$((x=7))",
            "$(id)",
            "`id`",
            "${1}",
            "${10}",
            "${?}",
            "${#}",
            "${@}",
            "${}",
            "${x",
            "${a.b}",
            "${x }",
            "${ id; }",
            "${| id; }",
            "'${x:=y}'",
            "\"${x:=y}\"",
            "# ${x:=y}",
            "a\nb $name ${x:=y}\nc",
            "${name} ${x:=y}",
            "$name$[1]",
        ],
    );
}

#[test]
fn heredoc_lines_and_backslashes_are_read_as_bash_joins_them() {
    heredocs(
        HEREDOC,
        &[
            "$\\\n(id)",
            "$\\\n{x:=y}",
            "$\\\n[x=7]",
            "$\\\n((x=7))",
            "${\\\nx:=y}",
            "${x\\\n:=y}",
            "$\\\n\\\n{x:=y}",
            "\\\\${x:=y}",
            "\\\\$[x=7]",
            "\\\\\\\\${x:=y}",
            "\\$${x:=y}",
            "\\\\\\\n${x:=y}",
        ],
    );
    heredocs(
        "RULE",
        &[
            "\\${x:=y}",
            "\\$[x=7]",
            "\\\\\\${x:=y}",
            "\\$name",
            "\\\\$name",
            "docker run \\\n  -it $name",
            "a\\\nb",
            "a\\\\",
            "a\\\nb\nc",
            "a\\\nEOF2",
            "EO\\\nFF",
        ],
    );
    heredocs(HEREDOC, &["\\$(id)", "\\$((1+1))", "\\`id\\`"]);
}

/// bash joins a line that ends in a backslash with the next before it looks for the end word, and svapna sees the same commands.
#[test]
fn a_joined_line_moves_a_heredocs_end() {
    let mut rows = Rows::new();
    for (text, want) in [
        ("cat <<EOF\na\\\nEOF\nb\nEOF", vec!["cat"]),
        ("cat <<EOF\na\\\\\\\nEOF\nb\nEOF", vec!["cat"]),
        ("cat <<-EOF\n\ta\\\n\tEOF\nb\nEOF", vec!["cat"]),
        ("cat <<EOF\na\\\\\nEOF\nb", vec!["cat", "b"]),
        ("cat <<'EOF'\na\\\nEOF\nb", vec!["cat", "b"]),
        ("cat <<EOF\n\\\nEOF\nb", vec!["cat", "b"]),
        ("cat <<EOF\na\nEO\\\nF\nb", vec!["cat", "b"]),
        ("cat <<EOF\nE\\\nO\\\nF\nb", vec!["cat", "b"]),
        (
            "cat <<EOF\na\\\nEOF\ncat <<X\nEOF\nb\nX",
            vec!["cat", "b", "X"],
        ),
    ] {
        let shell = setup("", Mode::Ask, P::T).raw(text).v.shell;
        let commands = shell.into_iter().flat_map(|s| s.commands);
        let got: Vec<String> = commands.map(|c| c.words.join(" ")).collect();
        if got != want {
            rows.fail(format!("{text:?}: {got:?}, expected {want:?}"));
        }
    }
    rows.done();
    run(&[("cat", "STOP parseError", &["cat <<EOF\na\\\nEOF"])]);
}

#[test]
fn plain_heredoc_text_keeps_its_rule() {
    heredocs(
        "RULE",
        &[
            "$name ${name}",
            "$name-x ${name}y $name.z ${_a1}",
            "\"$name\" '${name}'",
            "{$name} {\"a\":\"${name}\"}",
            "$name[x=7] $name(a)",
            "costs $5 and $10",
            "$5.00",
            "a $ b",
            "end $",
            "$",
            "^foo$",
            "$.a $, $) $% $/ $= $: $~ $^ $+ $] $}",
            "$'x' $\"x\"",
            "$$ $? $# $@ $* $- $! $_",
            "{ \"a\": [1, 2], \"b\": {} }",
            "a {x,y} *.rs !x",
            "",
        ],
    );
    run(&[
        (
            "cat",
            "RULE",
            &[
                "cat <<'EOF'\n${x:=y} $[x=7]\nEOF",
                "cat <<\"EOF\"\n${x:=y}\nEOF",
                "cat <<\\EOF\n${x:=y}\nEOF",
                "cat <<E'O'F\n${x:=y}\nEOF",
                "cat <<-'EOF'\n\t${x:=y}\n\tEOF",
                "cat <<'EOF'\n$\\\n{x:=y}\nEOF",
                "cat <<'EOF'\na\\\nEOF",
                "for i in 1 2; do cat <<EOF\n$name\nEOF\ndone",
                "cat <<A <<B\n$name\nA\n${name}\nB",
                "cat <<-EOF\n\t$name\n\tEOF",
            ],
        ),
        (
            "cat",
            SUBSTITUTION,
            &[
                "cat <<'EOF'\n$(id)\nEOF",
                "cat <<'EOF'\n$((1+1))\nEOF",
                "cat <<'EOF'\n`id`\nEOF",
            ],
        ),
        (
            "git commit",
            "RULE",
            &["git commit -F - <<'EOF'\nFix ${x:-y} and $[1]\nEOF"],
        ),
        ("", "INSIDE", &["> src/out.txt <<EOF\n$name\nEOF"]),
        ("", "RULE", &["cat <<EOF > src/out.txt\na $name\nEOF"]),
        ("cat", "DENY", &["cat <<EOF\n.env\nEOF"]),
    ]);
}

#[test]
fn an_unsure_heredoc_asks_wherever_it_stands() {
    run(&[
        (
            "cat",
            HEREDOC,
            &[
                "cat <<-EOF\n\t${x:=y}\n\tEOF",
                "cat <<'A' <<B\n${x:=y}\nA\n${x:=y}\nB",
                "cat <<A <<'B'\n${x:=y}\nA\nz\nB",
                "cat 3<<EOF\n${x:=y}\nEOF",
                "cat <<EOF > src/out.txt\n${x:=y}\nEOF",
                "(cat <<EOF\n${x:=y}\nEOF\n)",
                "{ cat <<EOF\n${x:=y}\nEOF\n}",
                "for i in 1 2; do cat <<EOF\n${x:=y}\nEOF\ndone",
                "case a in a) cat <<EOF\n${x:=y}\nEOF\n;; esac",
                "time cat <<EOF\n${x:=y}\nEOF",
                "f() { cat <<EOF\n${x:=y}\nEOF\n}; f",
            ],
        ),
        (
            "cat, npm test",
            HEREDOC,
            &[
                "cat <<EOF | npm test\n${x:=y}\nEOF",
                "cat <<EOF && npm test\n${x:=y}\nEOF",
            ],
        ),
        (
            "cat, true",
            HEREDOC,
            &["if true; then cat <<EOF\n${x:=y}\nEOF\nfi"],
        ),
        (
            "npm test",
            HEREDOC,
            &["for i in 1 2; do npm test; done <<EOF\n${x:=y}\nEOF"],
        ),
        (":", HEREDOC, &[": <<EOF\n${x:=y}\nEOF"]),
        ("", HEREDOC, &["> src/out.txt <<EOF\n${x:=y}\nEOF"]),
        ("cat", "DENY", &["cat .env <<EOF\n${x:=y}\nEOF"]),
    ]);
}

/// bash ends `>&-` and `<&-` at the `-`, so text after it is a word of its own.
#[test]
fn a_word_glued_to_a_closed_stream_asks() {
    run(&[
        (
            "npm test",
            UNKNOWN,
            &[
                "npm test >&-x",
                "npm test <&-x",
                "npm test 2>&-x",
                "npm test 3<&-x",
                "npm test 3>&-x",
                "npm test 2>&-1",
                "npm test 2>&--",
                "npm test 2>&--watch",
                "npm test >&-=x",
                "npm test >&-/x",
                "npm test >&-,",
                "npm test >&-\"x\"",
                "npm test >&-'x'",
                "npm test >&-\\x",
                "npm test >&-$'x'",
                "npm test >&-\"\"x",
                "npm test >&-$x",
                "npm test >&-{a,b}",
                "npm test >&-*.rs",
                "npm test >&-~/x",
                "npm test >&-\\\nx",
                "npm test >& -x",
                ">&-npm test",
                "<&-npm test",
                "2>&-npm test",
                ">&-x npm test",
                "npm >&-x test",
                "(npm test >&-x)",
                "{ npm test >&-x; }",
                "for i in 1 2; do npm test >&-x; done",
                "case a in a) npm test >&-x;; esac",
                "time npm test >&-x",
                "timeout 5 npm test >&-x",
                "{ npm test; } >&-x",
            ],
        ),
        (
            "npm test, npm run build",
            UNKNOWN,
            &[
                "npm test >&-x && npm run build",
                "npm run build | npm test >&-x",
            ],
        ),
        (
            "npm test, true",
            UNKNOWN,
            &["if true; then npm test >&-x; fi"],
        ),
        (
            "",
            UNKNOWN,
            &["<&-npm", "2>&-./build.sh", ">&-npm > src/out.txt"],
        ),
        (
            "cat",
            "DENY",
            &[
                "cat 3<&-.env",
                "cat <&-.env",
                "cat >&-.env",
                "cat 2>&-.env",
                "cat <&-\".env\"",
                "cat <&-'.env'",
                r"cat <&-\.env",
                "cat <&-\"\".env",
                "cat <&-sub/.env",
                "cat <&-id_rsa",
                "cat <&-server.pem",
                "(cat <&-.env)",
                "for i in 1; do cat <&-.env; done",
            ],
        ),
        ("cat, npm test", "DENY", &["cat 3<&-.env | npm test"]),
    ]);
    never_passes(&[
        (
            "cat, ls",
            &[
                r"cat <&-$'\x2eenv'",
                "cat <&-{.env,x}",
                "cat <&-/c/other/a.txt",
                "cat <&-../other/a.txt",
                "ls 2>&-/c/Users/me/.svapna",
            ],
        ),
        ("deny rm", &[">&-rm -rf src"]),
        ("deny git push", &["<&-git push"]),
    ]);
}

#[test]
fn ordinary_stream_redirects_keep_their_rule() {
    run(&[
        (
            "npm test",
            "RULE",
            &[
                "npm test 2>&1",
                "npm test >&2",
                "npm test 1>&2",
                "npm test 2>&-",
                "npm test <&-",
                "npm test >&-",
                "npm test 3>&1",
                "npm test 3<&0",
                "npm test 12>&1",
                "npm test 2>/dev/null",
                "npm test > /dev/null 2>&1",
                "npm test &>/dev/null",
                "npm test </dev/null",
                "2>&1 npm test",
                "npm 2>&1 test",
                "npm test 2>&1 --watch",
                "<&- npm test",
                "npm 2>&- test",
                "npm test 2>&1;npm test",
                "npm test 2>&1&&npm test",
                "npm test 2>&1||npm test",
                "npm test 2>&1|npm test",
                "npm test 2>&1\nnpm test",
                "npm test 2>&-;npm test",
                "npm test 2>&-|npm test",
                "(npm test 2>&1)",
                "(npm test >&2)",
                "(npm test 2>&-)",
                "{ npm test 2>&1; }",
                "{ npm test; } 2>&1",
                "for i in 1 2; do npm test 2>&1; done",
                "for i in 1 2; do npm test; done 2>&1",
                "npm test 2>&1 # text",
                "npm test 2>&- # text",
                "npm test 2>&1 x",
                "npm test 2>&- x",
                "npm test 3>&1 1>&2 2>&3 3>&-",
                "npm test >& 2",
                "npm test 2>& 1",
                "npm test >& -",
                "npm test 2>&\"-\"",
                "npm test '2>&1foo'",
                "npm test \"a>&-x\"",
                "npm test 2\\>\\&-foo",
                "npm test # >&-foo",
            ],
        ),
        ("npm test", UNKNOWN, &["npm test 2>&$x"]),
        (
            "cat",
            "RULE",
            &["cat <<'EOF'\na >&-x\nEOF", "cat src/main.rs 2>&1 | cat"],
        ),
        (
            "cat, echo",
            "DENY",
            &[
                "cat .env 2>&1",
                "cat <&- .env",
                "echo x >&.env",
                "echo x >& .env",
                "echo x &>.env",
                "echo x 2>.env",
            ],
        ),
        (
            "npm test",
            "OUTSIDE",
            &["npm test >& /c/other/f", "npm test &>/c/other/f"],
        ),
        (
            "",
            "INSIDE",
            &[
                "2>&1 > src/out.txt",
                "> src/out.txt 2>&-",
                "> src/out.txt 2>&1",
            ],
        ),
    ]);
}

/// Output sent to a file beside a duplicated stream is an ordinary write in the project.
#[test]
fn a_duplicated_stream_beside_a_file_is_fully_read() {
    let mut rows = Rows::new();
    for text in [
        "npm test &>src/out.txt",
        "npm test &>>src/out.txt",
        "npm test > src/out.txt 2>&1",
        "npm test 2>&1 >src/out.txt",
        "npm test 2>&1>src/out.txt",
        "npm test 2>&->src/out.txt",
        "npm test >&src/out.txt",
        "npm test >& src/out.txt",
        "npm test >&1foo",
        "npm test 2>&1foo",
    ] {
        check(&mut rows, "", "RULE", text);
    }
    check(&mut rows, "npm test", "RULE", "npm test 2>&1<src/main.rs");
    rows.done();
}

#[test]
fn a_brace_list_past_another_closing_brace_asks() {
    run(&[
        (
            "echo",
            UNKNOWN,
            &[
                "echo {x},y}",
                "echo a{x},c}",
                "echo a{},c}",
                "echo {x}y,z}",
                "echo x{a}y,z}w",
                "echo {x},}",
                "echo {x},y,z}",
                "echo {x}},y}",
                "echo {x}{y},z}",
                "echo {{x},y}",
                "echo {{},y}",
                "echo {{x}{y},z}",
                "echo {a{b},c}",
                "echo {a:{b},c}",
                "echo {x},y}z}",
                "echo {x},{y}}",
                "echo {x}1,2}",
                "echo }{x},y}",
                "echo {\"x}\",y}",
                "echo {'x}',y}",
                r"echo {x\},y}",
                r"echo {\},y}",
                "echo {x},\"y z\"}",
                "echo HEAD@{1},x}",
                "echo @{u},x}",
                "echo {x}\\\n,y}",
                "echo --a={x},y}",
                "echo a={x},y}",
                "(echo {x},y})",
                "echo {x},y} && echo z",
                "echo z | echo {x},y}",
                "for i in 1 2; do echo {x},y}; done",
                "case a in a) echo {x},y};; esac",
                "time echo {x},y}",
                "f() { echo {x},y}; }; f",
            ],
        ),
        (
            "npm test",
            UNKNOWN,
            &[
                "{npm},x} test",
                "np{x},m} test",
                "npm test {x},--watch}",
                "npm test > {x},y}",
                "npm test < {x},y}",
                "for i in {x},y}; do npm test; done",
            ],
        ),
        ("npm", UNKNOWN, &["npm {x},test}"]),
        ("", UNKNOWN, &["> {x},y}", "> src/{x},y}"]),
        ("echo, true", UNKNOWN, &["if true; then echo {x},y}; fi"]),
        ("!rm {x},src/a.rs}", UNKNOWN, &["rm {x},src/a.rs}"]),
        ("cat", "DENY", &["cat .env {x},y}"]),
    ]);
    never_passes(&[
        (
            "cat, rm",
            &[
                "cat {x},.env}",
                "cat {x},y,.env}",
                "cat {.env,x}}",
                "cat .e{nv},nv}",
                "cat {x},.e}nv",
                "cat id_{x},rsa}",
                "cat {x},sub/.env}",
                "cat {\"x}\",.env}",
                "cat {{x},.env}",
                "cat {x},/c/other/a.txt}",
                "cat {x},~/a.txt}",
                "rm -rf {x},../other}",
            ],
        ),
        ("deny git push", &["git {x},push}"]),
    ]);
}

#[test]
fn words_with_braces_that_stay_one_word_keep_their_rule() {
    run(&[
        (
            "echo",
            "RULE",
            &[
                "echo {}",
                "echo {x}",
                "echo a{x}b",
                "echo {}/x",
                "echo {x}{y}",
                "echo {{x}}",
                "echo --a={x}",
                "echo a}b",
                "echo a}",
                "echo a,b}",
                "echo x},y}",
                "echo {a",
                "echo {a,b",
                "echo {x},y",
                "echo {x},{y}",
                r"echo {a,b\}",
                "echo {},y}",
                "echo {}x,y}",
                "echo {},}",
                "echo {x}..c}",
                "echo {1}..3}",
                "echo '{a,b}'",
                "echo \"{x},y}\"",
                r"echo \{x},y}",
                r"echo {x}\,y}",
                "echo {x}\",\"y}",
                "echo '{\"a\":{\"b\":1},\"c\":2}'",
                "{ echo a; }",
                "{ echo a,b; }",
                "for i in 1 2; do { echo a; }; done",
                "echo { a, b }",
                "echo {x} ,y}",
                "echo a # {x},y}",
            ],
        ),
        (
            "git show",
            "RULE",
            &[
                "git show HEAD@{1}",
                "git show stash@{0}",
                "git show @{u}",
                "git show main@{upstream}",
                "git show @{-1}",
                "git show HEAD^{commit}",
                "git show v1^{}",
                "git show HEAD@{2}..HEAD@{1}",
                "git show stash@{0} stash@{1}",
                "git show 'stash@{0}'",
            ],
        ),
        (
            "docker ps",
            "RULE",
            &[
                "docker ps --format {{.Names}}",
                "docker ps --format {{.Names}},{{.Id}}",
                "docker ps --format '{{.Names}}'",
            ],
        ),
        ("cat", "RULE", &["cat <<EOF\n{x},y}\nEOF"]),
        (
            "echo",
            UNKNOWN,
            &[
                "echo {a,b}",
                "echo {a,b}}",
                "echo {1..3}",
                "echo {a,{b,c}}",
                "echo {\"a\":1,\"b\":2}",
                "echo {{a,b}",
                "echo {,}",
                "echo ${name},y}",
                "echo {$name},y}",
            ],
        ),
    ]);
}

/// Up to 64 open braces in one word are followed; one more asks.
#[test]
fn a_word_with_too_many_open_braces_asks() {
    let mut rows = Rows::new();
    let word = |n: usize| format!("echo {}", "{x".repeat(n));
    check(&mut rows, "echo", "RULE", &word(64));
    check(&mut rows, "echo", UNKNOWN, &word(65));
    let closed = |n: usize| format!("echo {}x{},y}}", "{".repeat(n), "}".repeat(n));
    check(&mut rows, "echo", UNKNOWN, &closed(64));
    check(&mut rows, "echo", UNKNOWN, &closed(1));
    rows.done();
}

const URL: &str = "https://example.invalid/r.git";

#[test]
fn a_clone_with_a_setting_or_a_template_asks() {
    let mut rows = Rows::new();
    for option in ["--template", "--config"].iter().flat_map(|o| starts(o)) {
        for text in [
            format!("git clone {option}=a.b=c {URL}"),
            format!("git clone {option} a.b=c {URL}"),
        ] {
            check(&mut rows, "git clone", GIT, &text);
        }
    }
    for options in [
        "-c a.b=c",
        "-ca.b=c",
        "-qc a.b=c",
        "-qca.b=c",
        "-vlc a.b=c",
        "--depth 1 -c a.b=c",
        "-j2 -c a.b=c",
        "\"-c\" a.b=c",
        "--temp\"late\"=x",
        r"$'\x2dc' a.b=c",
        "--template=",
        "--template=./src",
        "-ux",
        "-qux",
        "-qu x",
        "-nqu x",
        "-sux",
    ] {
        check(
            &mut rows,
            "git clone",
            GIT,
            &format!("git clone {options} {URL}"),
        );
    }
    for (rules, text) in [
        ("git clone", format!("git clone {URL} src/new -c a.b=c")),
        ("git clone", format!("git clone {URL} --template=x")),
        ("git clone", format!("GIT clone --te=x {URL}")),
        (
            "git --no-pager clone",
            format!("git --no-pager clone -c a.b=c {URL}"),
        ),
        ("!git clone -c a.b=c x", "git clone -c a.b=c x".to_owned()),
    ] {
        check(&mut rows, rules, GIT, &text);
    }
    check(
        &mut rows,
        "deny git clone",
        "DENY",
        &format!("git clone -c a.b=c {URL}"),
    );
    rows.done();
}

#[test]
fn ordinary_clones_keep_their_rule() {
    let mut rows = Rows::new();
    for options in [
        "",
        "--depth 1",
        "--recursive",
        "--no-checkout",
        "-q",
        "--no-tags",
        "--tags",
        "--mirror",
        "-b feature/x",
        "--branch feature/x",
        "--branch=src",
        "-b src",
        "-bfix/cat",
        "-oc",
        "-o up",
        "-j8",
    ] {
        check(
            &mut rows,
            "git clone",
            "RULE",
            &format!("git clone {options} {URL}"),
        );
    }
    for to in ["src/new", "src", "./src/new"] {
        check(
            &mut rows,
            "git clone",
            "RULE",
            &format!("git clone {URL} {to}"),
        );
    }
    check(
        &mut rows,
        "git clone",
        "OUTSIDE",
        &format!("git clone {URL} ../new"),
    );
    check(
        &mut rows,
        "git clone",
        "DENY",
        &format!("git clone {URL} .env"),
    );
    rows.done();
    run(&[
        (
            "git clone",
            "RULE",
            &["git clone ./src src/k", "git clone src k"],
        ),
        ("git commit", "RULE", &["git commit -c HEAD"]),
        ("git switch", "RULE", &["git switch -c feature/x"]),
        ("git branch", "RULE", &["git branch -c a b"]),
        ("git log", "RULE", &["git log -c", "git log filter-branch"]),
    ]);
}

#[test]
fn more_git_forms_that_run_a_program_ask() {
    let mut rows = Rows::new();
    for option in starts("--extcmd") {
        for text in [
            format!("git difftool {option}=x"),
            format!("git difftool {option} x"),
        ] {
            check(&mut rows, "git difftool", GIT, &text);
        }
    }
    rows.done();
    run(&[
        (
            "git difftool",
            GIT,
            &[
                "git difftool -x x",
                "git difftool -xx",
                "git difftool -y -x x",
                "git difftool -yx x",
                "git difftool -yxx",
                "git difftool -dx x",
                "git difftool -dyxx",
                "git difftool -gx x",
                "git difftool HEAD -xx",
                "git difftool -y HEAD --extcmd=x",
                "git difftool HEAD src/main.rs -x x",
                "time git difftool -yxx",
            ],
        ),
        (
            "git rebase",
            GIT,
            &[
                "git rebase -xx main",
                "git rebase -ix x main",
                "git rebase -ixx main",
                "git rebase -qxx main",
                "git rebase -vix x main",
                "git rebase main -xx",
                "git rebase -x\"npm test\" main",
            ],
        ),
        (
            "git fetch",
            GIT,
            &["git fetch -ux origin", "git fetch -qu x origin"],
        ),
        (
            "git pull",
            GIT,
            &["git pull -ux origin", "git pull -qu x origin"],
        ),
        (
            "git ls-remote",
            GIT,
            &["git ls-remote -ux origin", "git ls-remote -qu x origin"],
        ),
        (
            "git filter-branch",
            GIT,
            &[
                "git filter-branch",
                "git filter-branch -f HEAD",
                "git filter-branch --tree-filter x HEAD",
                "git filter-branch --setup x HEAD",
                "git filter-branch --subdirectory-filter src HEAD",
                "git FILTER-BRANCH -f HEAD",
                "(git filter-branch)",
            ],
        ),
        ("git --no-pager", GIT, &["git --no-pager filter-branch"]),
        (
            "git difftool",
            "RULE",
            &[
                "git difftool",
                "git difftool HEAD",
                "git difftool -y HEAD src/main.rs",
                "git difftool -t vimdiff",
                "git difftool -tx",
                "git difftool --tool=x",
                "git difftool --tool-help",
                "git difftool --exit-code",
                "git difftool -d",
                "git difftool x",
            ],
        ),
        (
            "git rebase",
            "RULE",
            &[
                "git rebase -i main",
                "git rebase --onto x main",
                "git rebase main x",
                "git rebase -Xours main",
                "git rebase -iq main",
                "git rebase --continue",
            ],
        ),
        (
            "git commit",
            "RULE",
            &[
                "git commit -m filter-branch",
                "git commit --template=src/main.rs",
            ],
        ),
        ("git branch", "RULE", &["git branch filter-branch"]),
        ("git diff", "RULE", &["git diff --ext-diff"]),
        ("git cherry-pick", "RULE", &["git cherry-pick -x HEAD"]),
        ("echo", "RULE", &["echo git filter-branch"]),
        ("npm test", "RULE", &["npm test --template=x -c a"]),
    ]);
}

#[test]
fn a_push_to_a_folder_asks() {
    run(&[
        (
            "git push",
            GIT,
            &[
                "git push ./src main",
                "git push src main",
                "git push ./src",
                "git push . main:x",
                "git push /c/w/c1/src main",
                r"git push 'C:\w\c1\src' main",
                "git push C:/w/c1/src main",
                "git push sub/../src main",
                "git push ./new.git main",
                "git push src/new.git main",
                "git push file:///c/w/c1/src main",
                "git push file:///c/other/r.git main",
                "git push file://localhost/c/other/r.git main",
                "git push \"file:///C:/other/r.git\" main",
                "git push --repo=src",
                "git push --repo src",
                "git push --repo=./src",
                "git push --repo=file:///c/other/r.git",
                "git push -u src main",
                "git push -fu ./src main",
                "git push --force ./src main",
                "git push -o x ./src main",
                "git push --push-option x ./src main",
                "git push --all ./src",
                "git push -- ./src main",
                "git push \"./src\" main",
                r"git push $'\x2e/src' main",
                "git push sr\"c\" main",
                "git.exe push ./src main",
                "(git push ./src main)",
                "timeout 5 git push ./src main",
                "for i in 1 2; do git push ./src main; done",
                "case a in a) git push ./src main;; esac",
            ],
        ),
        ("git -P push", GIT, &["git -P push ./src main"]),
        (
            "/mingw64/bin/git push",
            GIT,
            &["/mingw64/bin/git push ./src main"],
        ),
        ("git", GIT, &["git push ./src main"]),
        ("!git push ./src main", GIT, &["git push ./src main"]),
        (
            "npm test, git push",
            GIT,
            &[
                "npm test && git push ./src main",
                "git push ./src main | npm test",
            ],
        ),
        (
            "!cd src, git push",
            GIT,
            &["cd src && git push ../sub main"],
        ),
        ("deny git push", "DENY", &["git push ./src main"]),
        ("git push", "DENY", &["git push origin .env"]),
        (
            "git push",
            "OUTSIDE",
            &[
                "git push ../other main",
                "git push /c/other main",
                "git push ~/r.git main",
            ],
        ),
        ("git push", "HOME", &["git push ~/.svapna main"]),
    ]);
}

#[test]
fn a_push_to_a_remote_keeps_its_rule() {
    run(&[
        (
            "git push",
            "RULE",
            &[
                "git push",
                "git push origin",
                "git push origin main",
                "git push -u origin main",
                "git push -qu origin main",
                "git push -fu origin main",
                "git push -uf origin main",
                "git push --force-with-lease origin main",
                "git push -u origin HEAD",
                "git push --tags",
                "git push --all origin",
                "git push origin feature/login",
                "git push origin src",
                "git push origin main:src",
                "git push origin --delete feature/x",
                "git push -o ci.skip origin main",
                "git push -o src origin main",
                "git push --push-option src origin main",
                "git push --repo=origin",
                "git push new main",
                "git push new.git main",
                "git push https://example.invalid/r.git main",
                "git push ssh://git@example.invalid/r.git main",
                "git push git@example.invalid:me/r.git main",
                "git push example:src main",
            ],
        ),
        (
            "git fetch",
            "RULE",
            &[
                "git fetch",
                "git fetch ./src",
                "git fetch src main",
                "git fetch .",
                "git fetch origin feature/login",
                "git fetch origin src",
                "git fetch --depth 1 origin main",
                "git fetch -j4 origin",
                "git fetch -pt origin",
                "git fetch --all --prune",
            ],
        ),
        (
            "git pull",
            "RULE",
            &[
                "git pull",
                "git pull ./src main",
                "git pull --rebase origin feature/login",
                "git pull -r origin main",
                "git pull -s ours origin main",
                "git pull --ff-only",
            ],
        ),
        (
            "git ls-remote",
            "RULE",
            &[
                "git ls-remote",
                "git ls-remote ./src",
                "git ls-remote --heads origin feature/x",
                "git ls-remote -th origin",
            ],
        ),
        ("git add", "RULE", &["git add ./src"]),
        ("git checkout", "RULE", &["git checkout src"]),
        ("git commit", "RULE", &["git commit -m \"git push ./src\""]),
        (
            "git status, git add, git commit, git push",
            "RULE",
            &["git status && git add src && git commit -m x && git push -u origin main"],
        ),
    ]);
}

/// Every command that sets a name `N`, and the rule that covers it.
const SETTERS: [(&str, &str); 15] = [
    ("read", "read N"),
    ("read", "read -r N"),
    ("read", "read -p hi N"),
    ("read", "read -a N"),
    ("read", "read y N"),
    ("printf", "printf -v N y"),
    ("printf", "printf -vN y"),
    ("printf", "printf \"-v\" N y"),
    ("mapfile", "mapfile N"),
    ("mapfile", "mapfile -t N"),
    ("readarray", "readarray -t N"),
    ("getopts", "getopts ab N"),
    ("let", "let N=1"),
    ("let", "let \"N = 1\""),
    ("wait", "wait -n -p N"),
];

#[test]
fn a_command_that_sets_a_capital_name_asks() {
    let mut rows = Rows::new();
    for (rule, setter) in SETTERS {
        for name in ["PATH", "Path", "myVar", "_X1"] {
            let set = setter.replace('N', name);
            check(&mut rows, rule, NAME, &set);
        }
        let set = setter.replace('N', "PATH");
        for text in [
            format!("{set}; npm test"),
            format!("npm test && {set}"),
            format!("{{ {set}; }}; npm test"),
            format!("({set}; npm test)"),
            format!("if {set}; then npm test; fi"),
            format!("while {set}; do npm test; done"),
            format!("for i in 1 2; do npm test; {set}; done"),
            format!("command {set}; npm test"),
            format!("time {set}; npm test"),
            format!("\\{set}; npm test"),
        ] {
            check(&mut rows, &format!("npm test, {rule}"), NAME, &text);
        }
    }
    rows.done();
    run(&[
        (
            "read",
            NAME,
            &[
                "\"read\" PATH",
                r"$'\x72ead' PATH",
                "read PATH < src/main.rs",
                "read PATH <<< ./bin",
                "read PATH <<EOF\na\nEOF",
            ],
        ),
        ("read", "STOP shellBuiltin", &["builtin read PATH"]),
        ("read", "DENY", &["read PATH; cat .env"]),
    ]);
}

#[test]
fn a_command_that_sets_a_small_name_keeps_its_rule() {
    let mut rows = Rows::new();
    for (rule, setter) in SETTERS {
        let set = setter.replace('N', "x");
        check(&mut rows, rule, "RULE", &set);
        for text in [
            format!("npm test; {set}"),
            format!("npm test && {set}"),
            format!("for i in 1 2; do npm test; {set}; done"),
            format!("for ((i=0;i<3;i++)); do npm test; {set}; done"),
        ] {
            check(&mut rows, &format!("npm test, {rule}"), "RULE", &text);
        }
        for text in [
            format!("{set}; npm test"),
            format!("if {set}; then npm test; fi"),
            format!("while {set}; do npm test; done"),
        ] {
            check(&mut rows, &format!("{rule}, npm test"), "RULE", &text);
        }
    }
    rows.done();
    run(&[
        ("read", "RULE", &["read", "read -r"]),
        ("mapfile", "RULE", &["mapfile"]),
        (
            "read, echo",
            "RULE",
            &[
                "while read l; do echo hi; done",
                "while read -r l; do echo hi; done < src/main.rs",
            ],
        ),
        (
            "printf, npm test",
            "RULE",
            &[
                "printf 'Text'; npm test",
                r"printf '%s\n' A B; npm test",
                "printf '%s' -v PATH; npm test",
                "printf -- -v PATH; npm test",
                "for i in 1 2; do printf 'A'; npm test; done",
            ],
        ),
        (
            "echo, npm test",
            "RULE",
            &[
                "echo read PATH; npm test",
                "echo let PATH=1; npm test",
                "echo printf -v PATH; npm test",
                "echo x # read PATH\nnpm test",
            ],
        ),
        ("npm run", "RULE", &["npm run read PATH"]),
        ("git commit", "RULE", &["git commit -m \"read PATH\""]),
        ("wait", "RULE", &["wait", "wait -n"]),
        ("test", "RULE", &["test -v x", "test -f PATH"]),
    ]);
}

/// bash reads a loop header's name again after the body, so a name the body sets asks.
#[test]
fn a_setter_of_a_loop_headers_name_asks() {
    let mut rows = Rows::new();
    for (rule, setter) in SETTERS {
        let set = setter.replace('N', "i");
        for text in [
            format!("for ((i=0;i<1;i++)); do {set}; done"),
            format!("{set}; for ((i=0;i<1;i++)); do {set}; done"),
            format!("for ((j=0;j<1;j++)); do for ((i=0;i<1;i++)); do {set}; done; done"),
        ] {
            check(&mut rows, rule, UNKNOWN, &text);
        }
    }
    rows.done();
    run(&[(
        "read, npm test",
        UNKNOWN,
        &[
            "for ((i=0;i<1;i++)); do npm test; done; for ((j=0;j<1;j++)); do read j; done",
            "for ((i=0;i<1;i++)); do read y i; npm test; done",
        ],
    )]);
}

#[test]
fn an_index_in_a_name_asks() {
    run(&[
        (
            "printf",
            UNKNOWN,
            &[
                "printf -v 'a[$(id)]' x",
                "printf -va['$(id)'] x",
                "printf -v 'a[x]' y",
                "printf -v 'a[0]' y",
            ],
        ),
        (
            "read",
            UNKNOWN,
            &["read 'a[$(id)]'", "read 'a[b]'", "read x 'a[0]'"],
        ),
        (
            "let",
            UNKNOWN,
            &["let 'x=a[$(id)]'", "let 'a[$(id)]=1'", "let 'x=a[b]'"],
        ),
        ("mapfile", UNKNOWN, &["mapfile 'a[0]'"]),
        ("getopts", UNKNOWN, &["getopts ab 'a[0]'"]),
        ("wait", UNKNOWN, &["wait -n -p 'a[0]'"]),
        ("unset", UNKNOWN, &["unset 'a[$(id)]'", "unset -v 'a[0]'"]),
        ("export", UNKNOWN, &["export 'a[0]=1'"]),
        (
            "declare",
            UNKNOWN,
            &["declare 'a[0]=1'", "declare -i 'x=a[0]'"],
        ),
        ("typeset", UNKNOWN, &["typeset 'a[0]=1'"]),
        ("readonly", UNKNOWN, &["readonly 'a[0]=1'"]),
        (
            "test",
            UNKNOWN,
            &["test -v 'a[$(id)]'", "test -v 'a[0]'", "test ! -v 'a[0]'"],
        ),
        ("[", UNKNOWN, &["[ -v 'a[0]' ]"]),
        ("echo", "RULE", &["echo 'a[0]'", "echo -v 'a[0]'"]),
        ("test", "RULE", &["test -n 'a[0]'"]),
        ("unset", "RULE", &["unset x", "unset PATH"]),
        ("export", "RULE", &["export X=1"]),
    ]);
}

#[test]
fn a_callback_of_mapfile_asks() {
    run(&[
        (
            "mapfile",
            UNKNOWN,
            &[
                "mapfile -C 'npm test' -c 1 x",
                "mapfile -C'npm test' x",
                "mapfile -tC 'npm test' x",
                "mapfile -t -C x y",
                "command mapfile -C x",
            ],
        ),
        ("readarray", UNKNOWN, &["readarray -c1 -C 'npm test' x"]),
        ("mapfile", "RULE", &["mapfile -dC x", "mapfile -n 1 -t x"]),
    ]);
}

#[test]
fn a_name_before_a_redirect_asks() {
    run(&[
        (
            ":, npm test",
            NAME,
            &[
                ": {x}<src/main.rs; npm test",
                ": {x}>&1; npm test",
                ": {x}<&0; npm test",
                ": {x}>&-; npm test",
                ": {x}<<<a; npm test",
                ": {x}<<EOF\na\nEOF\nnpm test",
                ": {x}>/dev/null; npm test",
                ": {x}> /dev/null; npm test",
                ": {x}\\\n>/dev/null; npm test",
                ": {_x1}>/dev/null; npm test",
                ": {PATH}>/dev/null; npm test",
                ": a {x}>/dev/null b; npm test",
                ": é {x}>/dev/null; npm test",
                ": {y}<src/main.rs {x}>/dev/null; npm test",
            ],
        ),
        (
            "npm test",
            NAME,
            &[
                "npm test {x}>/dev/null",
                "npm test {x}<src/main.rs",
                "{x}>/dev/null npm test",
                "{ npm test; } {x}>/dev/null",
                "for i in 1 2; do npm test; done {x}>/dev/null",
                "for i in 1 2; do npm test {x}>/dev/null; done",
                "(npm test) {x}>/dev/null",
                "(npm test {x}>/dev/null)",
                "npm test {x}>src/out.txt",
                "npm test {x}>>src/out.txt",
                "npm test {x}>|src/out.txt",
                "npm test {x}<>src/out.txt",
            ],
        ),
        (":", UNKNOWN, &[": {a[0]}>/dev/null"]),
        (":", NAME, &[": {x}>/dev/null", ": {a[0]}>/dev/null"]),
        (
            "",
            NAME,
            &["{x}>src/out.txt", "{x}<src/main.rs", "> src/out.txt {x}<&0"],
        ),
        ("npm test", "DENY", &["npm test {x}<.env"]),
        (
            "echo, npm test",
            "RULE",
            &[
                "echo {x} > /dev/null; npm test",
                "echo '{x}'>/dev/null; npm test",
                "echo \"{x}\">/dev/null; npm test",
                r"echo \{x}>/dev/null; npm test",
                "echo a{x}>/dev/null; npm test",
                "echo {1}>/dev/null; npm test",
                "echo {}>/dev/null; npm test",
                "echo {x}2>/dev/null; npm test",
                "echo {x}&>/dev/null; npm test",
                "echo {x}; npm test >/dev/null",
                "echo x # {x}>f\nnpm test",
            ],
        ),
        (
            "npm test",
            "RULE",
            &[
                "{ npm test; }>/dev/null",
                "for i in 1 2; do npm test > /dev/null; done",
            ],
        ),
        ("cat", "RULE", &["cat <<EOF\na {x}>f\nEOF"]),
    ]);
}

#[test]
fn the_rule_for_exported_names_stays() {
    run(&[
        (
            "npm test, export",
            "STOP stateBeforeCommand",
            &[
                "export X=1; npm test",
                "for i in 1 2; do export X=1; npm test; done",
            ],
        ),
        (
            "npm test, export",
            "RULE",
            &["npm test; export X=1", "npm test && export X=1"],
        ),
    ]);
}

#[test]
fn a_home_path_behind_a_name_is_outside() {
    run(&[
        (
            "dd",
            "OUTSIDE",
            &[
                "dd if=~/x of=src/out.txt",
                "dd if=src/main.rs of=~/x",
                "dd of=~/x",
                "dd if=~/a/b/c",
                "dd of=~/\"x\"",
                r"dd of=~/x\ y",
                "dd of=~/'a b'/c",
                "(dd of=~/x)",
                "for i in 1 2; do dd of=~/x; done",
                "time dd of=~/x",
                "timeout 5 dd of=~/x",
                "case a in a) dd of=~/x;; esac",
                "dd of=~/x > /dev/null",
            ],
        ),
        (
            "!dd if=~/x of=src/out.txt",
            "OUTSIDE",
            &["dd if=~/x of=src/out.txt"],
        ),
        (
            "make",
            "OUTSIDE",
            &[
                "make DESTDIR=~/x",
                "make _a=~/x",
                "make a1=~/x",
                "make A=~/x",
                "make a=~/x b=c",
            ],
        ),
        (
            "make",
            "STOP refusedForm",
            &[
                "make P=src:~/x",
                "make P=~/x:src",
                "make P=:~/x",
                "make P=a::~/x",
                r"make P='a\':~/x",
                r#"make P="a\"b":~/x"#,
            ],
        ),
        (
            "make",
            UNKNOWN,
            &[
                "make P=a:~nobody",
                "make P=a:b:~nobody",
                "make P='a:b':~nobody",
                r#"make P=a\"b:~nobody"#,
            ],
        ),
        ("export", "OUTSIDE", &["export X=~/x"]),
        (
            "npm test, dd",
            "OUTSIDE",
            &["npm test && dd of=~/x", "npm test | dd of=~/x"],
        ),
        ("!cd src, dd", "OUTSIDE", &["cd src && dd of=~/x"]),
        (
            "dd",
            "HOME",
            &[
                "dd of=~",
                "dd of=~/",
                "dd of=~/.svapna/x",
                "dd of=~/./.svapna",
            ],
        ),
        (
            "dd",
            "DENY",
            &[
                "dd if=~/.ssh/id_rsa",
                "dd if=~/.env",
                "dd if=~/.aws/credentials",
            ],
        ),
        ("deny dd", "DENY", &["dd of=~/x"]),
        (
            "dd",
            UNKNOWN,
            &[
                "dd of=~+/x",
                "dd of=~-/x",
                "dd of=~root/x",
                "dd of=~other",
                "dd of=~~/x",
                "dd of=~$x/y",
                "dd of=~/$x",
                "dd of=~/{a,b}",
                "dd of=~/*",
            ],
        ),
    ]);
    never_passes(&[(
        "make",
        &[
            "make a=b:~/x",
            "make a=:~/x",
            "make a=~/x:/y",
            "make a=src:~/x:src",
            "make a=b:c:~/x",
            "make a=\"b\":~/x",
            "make a=b:~",
        ],
    )]);
}

#[test]
fn a_tilde_bash_leaves_alone_keeps_its_rule() {
    run(&[
        (
            "make",
            "RULE",
            &[
                "make a-b=~/x",
                "make a.b=~/x",
                "make 1a=~/x",
                "make a/b=~/x",
                "make a==~/x",
                "make a=b=~/x",
                "make a,~/x",
                "make a@~/x",
                "make a=x~",
                "make a=x~/y",
                "make a=b~",
                "make a=1~2",
                "make CC=gcc",
                "make a=",
                "make a=./src",
                "make P='a:~nobody'",
                "make P=\"a:~nobody\"",
                "make P=\"a:\"~nobody",
                r"make P=a\:~nobody",
                r#"make P="a\":~nobody""#,
            ],
        ),
        (
            "dd",
            "RULE",
            &[
                "dd 'of'=~/x",
                r"dd of\=~/x",
                "dd if=src/main.rs of=src/out.txt",
            ],
        ),
        (
            "npm test",
            "OUTSIDE",
            &["npm test --opt=~/x", "npm test ~/x"],
        ),
        (
            "git diff",
            "RULE",
            &["git diff HEAD~1", "git diff a~1..b~2"],
        ),
    ]);
}

#[test]
fn the_forms_ask_together_and_everyday_lines_keep_their_rules() {
    run(&[
        (
            "git fetch, cat, printf, git show, git push",
            "RULE",
            &[
                "for i in 1 2; do git fetch origin 2>&1 | cat; printf 'done\\n' >&2; done && git show HEAD@{1} && git push -u origin main 2>&1",
            ],
        ),
        (
            "cat, npm test, tail",
            "RULE",
            &[
                "cat <<'EOF'\nread X; ${x:=1}; of=~/y; echo {x},y} >&-foo\nEOF\nnpm test 2>&1 | tail -5",
            ],
        ),
    ]);
    never_passes(&[
        ("cat", &["cat 3<&-{x},.env}"]),
        ("dd", &["dd of={x},~/y}"]),
        (
            "read, git push",
            &["read x <<EOF\n${y:=z}\nEOF\ngit push ./src {x},y}"],
        ),
    ]);
}

/// bash reads the word after `>&` a second time, so a sign that means something to it asks there even in quotes.
#[test]
fn a_quoted_sign_after_a_duplicating_redirect_asks() {
    never_passes(&[
        (
            "",
            &[
                ">&'src/$(id)x'",
                ">&'src/`id`x'",
                ">&'src/$x'",
                ">& 'src/$(id)x'",
                "1>&'src/$(id)x'",
                ">&\"src/\\$(id)x\"",
                r">&$'src/\x24(id)x'",
                ">&'~/x'",
                ">&'.e\"\"nv'",
                r">&'.e\nv'",
                ">&\"'.env'\"",
            ],
        ),
        ("echo", &["echo a >&'src/$(id)x'", "echo a >&'1$(id)'"]),
    ]);
    run(&[
        (
            "cat",
            UNKNOWN,
            &[
                "cat <&'src/$(id)x'",
                "cat <&\"'0'\"",
                "cat <&'~/x'",
                "cat 3<&'$x'",
                "cat >&'src/a*'",
                "cat >&'src/a?'",
                "cat >&'src/[a]'",
                "cat 2>&'src/$x'",
                "cat >&~/'$x'",
                "cat >&~/\"o'x\"",
            ],
        ),
        (
            "cat",
            "OUTSIDE",
            &[
                "cat >& ~/x",
                "cat >&~/x",
                "cat >&~/'x y'",
                "cat >&'/c/Users/me~x'",
            ],
        ),
        ("cat", "RULE", &["cat <&'0'", "cat >&\"2\"", "cat 2>&'1'"]),
        (
            "",
            "INSIDE",
            &[
                ">&'src/out.txt'",
                ">& \"src/out.txt\"",
                ">&src/o~t.txt",
                ">'src/$x'",
                ">'src/a[1]'",
                ">>\"src/o'x\"",
            ],
        ),
    ]);
}

/// The stream closes at the `-`, and the empty quotes behind it are a word.
#[test]
fn an_empty_word_glued_to_a_closed_stream_asks() {
    run(&[(
        "npm test",
        UNKNOWN,
        &["npm test >&-\"\"", "npm test <&-''", "npm test 2>&-\"\" b"],
    )]);
}

/// bash works out a name's value in `let` and `declare -i`, and runs an index that stands in it.
#[test]
fn a_value_worked_out_as_a_number_asks() {
    never_passes(&[
        (
            "read, let",
            &[
                "read x <<< 'a[$(id)]'; let x",
                "read x < src/main.rs; let y=x+1",
            ],
        ),
        ("printf, let", &["printf -v x '%s' 'a[$(id)]'; let x"]),
        ("echo, let", &["echo 'a[$(id)]'; let _"]),
        ("read, declare", &["read x < src/main.rs; declare -i y=x"]),
        ("echo, declare", &["echo 'a[$(id)]'; declare -i _"]),
    ]);
    run(&[
        (
            "let, npm test",
            UNKNOWN,
            &[
                "let x",
                "let y=x",
                "let \"y = x\"",
                "let \"y = PATH\"",
                "let i++",
                "let x+=1",
                "let x!=1",
                "let 'x<1'",
                "let 1 x",
                "let x=1 y=x",
                "let -- x",
                "let y=_",
                "let x=1,y",
                "let \"y = x\"; npm test",
                "npm test; let \"y = x\"",
                "for i in 1 2; do npm test; let y=x; done",
                "for ((i=0;i<3;i++)); do npm test; let y=x; done",
                "if let x; then npm test; fi",
                "command let x",
            ],
        ),
        (
            "declare",
            UNKNOWN,
            &[
                "declare -i x",
                "declare -i y=x",
                "declare -gi x",
                "declare -ix x",
                "declare -x -i x",
                "declare -i x=1 y=x",
                "declare -i x+=1",
            ],
        ),
        ("typeset", UNKNOWN, &["typeset -i y=x"]),
        ("local", UNKNOWN, &["local -i y=x"]),
        (
            "let",
            "RULE",
            &[
                "let 1",
                "let x=1 y=2",
                "let \"y = 1\"",
                "let x=-1",
                "let 'x=(1+2)*3'",
                "let -- x=1",
            ],
        ),
        (
            "let, npm test",
            "RULE",
            &[
                "npm test; let x=1",
                "for ((i=0;i<3;i++)); do npm test; let x=1; done",
            ],
        ),
        (
            "declare",
            "RULE",
            &[
                "declare -i x=1",
                "declare -gi x=1 y=2",
                "declare -i",
                "declare x",
                "declare x=y",
                "declare -r x=y",
                "declare -p x",
                "declare --i=x",
            ],
        ),
        ("export", "RULE", &["export X=i"]),
        ("echo", "RULE", &["echo let x", "echo declare -i x"]),
    ]);
}

/// A word of `let` that starts with `-`, or compares with `==`, reads the name in it too.
#[test]
fn every_word_of_let_that_reads_a_name_asks() {
    run(&[(
        "let, read",
        UNKNOWN,
        &[
            "let x==1",
            "let 'x == 1'",
            "let -x",
            "let --x",
            "let -- -x",
            "let y=1 -x",
            "read x < src/main.rs; let x==1",
            "read x < src/main.rs; let -x",
        ],
    )]);
}

/// `%n` in a format sets the name given for it.
#[test]
fn a_format_that_sets_a_name_counts_its_words_as_names() {
    run(&[
        (
            "printf, npm test",
            NAME,
            &[
                "printf '%n' PATH",
                "printf %n PATH",
                "printf '%s%n' a PATH",
                "printf 'a%nb' PATH",
                "printf '%s\\n%n' a PATH",
                "printf '%5n' PATH",
                "printf '%-5.3ln' PATH",
                "printf '%*n' 3 PATH",
                "printf '%hhn' PATH",
                "printf '%jn' PATH",
                "printf '%zn' PATH",
                "printf '%tn' PATH",
                "printf '%Ln' PATH",
                "printf \"%#+0' n\" PATH",
                "printf -- '%n' PATH",
                "printf -v x '%n' PATH",
                "printf -vx -- '%n' PATH",
                "printf '%d%%%n' 5 PATH",
                "printf '%n' PATH; npm test",
                "npm test; printf '%n' PATH",
            ],
        ),
        (
            "printf",
            UNKNOWN,
            &[
                "printf '%n' 'a[0]'",
                "printf '%s%n' x 'a[$(id)]'",
                "for ((i=0;i<1;i++)); do printf '%n' i; done",
            ],
        ),
        (
            "printf",
            "RULE",
            &[
                "printf '%n' x",
                "printf '%n'",
                "printf 'Number%n' x",
                "printf '%d%%\\n' 5",
                "printf '%d%%\\n' X",
                "printf '%s\\n' x",
                "printf '%s\\n' PATH",
                "printf '%s\\n' 'a[0]'",
                "printf '%sn' PATH",
                "printf '%dn %xn' 1 PATH",
                "printf 'n%s' PATH",
                "printf '%s' '%n' PATH",
                "printf -v x '%s' '%n' PATH",
                "printf '%s %b %q' A B C",
            ],
        ),
        ("echo", "RULE", &["echo '%n' PATH"]),
    ]);
}

/// `%%` is a plain percent sign, so an `n` behind it sets nothing.
#[test]
fn a_plain_percent_sign_before_an_n_keeps_the_rule() {
    run(&[(
        "printf",
        "RULE",
        &[
            "printf '%%n' PATH",
            "printf '%d%% new %s\\n' 5 Name",
            "printf '%d%% not %s' 5 Done",
        ],
    )]);
}

/// A push goes to an address that `git remote` set earlier, and `git send-pack` is a push without a remote's name.
#[test]
fn a_remote_in_a_folder_of_the_project_asks() {
    run(&[
        (
            "git remote",
            GIT,
            &[
                "git remote add x ./src",
                "git remote add x src",
                "git remote add x lib",
                "git remote add x .",
                "git remote add x file:///c/other/r.git",
                "git remote add -f x ./src",
                "git remote add -t main x ./src",
                "git remote add x -t main ./src",
                "git remote add --mirror=push x ./src",
                "git remote add -- x ./src",
                "git remote set-url x ./src",
                "git remote set-url --push x ./src",
                "git remote set-url --add x src",
                "git remote set-url x ./src https://example.invalid/r.git",
                "(git remote add x ./src)",
            ],
        ),
        (
            "git -P remote",
            GIT,
            &["git -P remote add x ./src", "git -P remote set-url x lib"],
        ),
        (
            "git --namespace",
            GIT,
            &["git --namespace x remote add y ./src"],
        ),
        (
            "git remote, git push",
            GIT,
            &["git remote add x ./src && git push x main"],
        ),
        (
            "git remote",
            "OUTSIDE",
            &["git remote add x ../other", "git remote add x ~/r.git"],
        ),
        ("deny git remote", "DENY", &["git remote add x ./src"]),
        (
            "git remote",
            "RULE",
            &[
                "git remote",
                "git remote -v",
                "git remote -v show origin",
                "git remote -v show src",
                "git remote -v add src https://example.invalid/r.git",
                "git remote add",
                "git remote add origin https://example.invalid/r.git",
                "git remote add src https://example.invalid/r.git",
                "git remote add -f lib https://example.invalid/r.git",
                "git remote add x git@example.invalid:me/r.git",
                "git remote set-url origin https://example.invalid/r.git",
                "git remote set-url src https://example.invalid/r.git",
                "git remote show src",
                "git remote get-url src",
                "git remote remove src",
                "git remote rename x src",
                "git remote set-head src main",
                "git remote prune src",
            ],
        ),
        ("git add", "RULE", &["git add remote add ./src"]),
        (
            "git send-pack",
            GIT,
            &[
                "git send-pack ./src main",
                "git send-pack src",
                "git send-pack lib main",
                "git send-pack --all ./src",
                "git send-pack --force -- ./src main",
                "git send-pack file:///c/other/r.git main",
            ],
        ),
        (
            "git send-pack",
            "RULE",
            &[
                "git send-pack git@example.invalid:me/r.git main",
                "git send-pack example:src src",
            ],
        ),
    ]);
}

/// git takes options of `git remote` before the word that says what to do.
#[test]
fn a_remote_added_behind_an_option_asks() {
    run(&[(
        "git remote",
        GIT,
        &[
            "git remote -v add x ./src",
            "git remote --verbose add x ./src",
            "git remote -v set-url x ./src",
        ],
    )]);
}

/// `git subtree push` pushes a folder's history to the repository behind its options.
#[test]
fn a_subtree_pushed_to_a_folder_of_the_project_asks() {
    run(&[
        (
            "git subtree",
            GIT,
            &[
                "git subtree push --prefix=docs ./src main",
                "git subtree push --prefix docs ./src main",
                "git subtree push --prefix new ./src main",
                "git subtree push --pref new ./src main",
                "git subtree push -P new ./src main",
                "git subtree push -Pnew ./src main",
                "git subtree push -P new src main",
                "git subtree push -P new lib main",
                "git subtree push -P new file:///c/other/r.git main",
                "git subtree push -q -P new -- ./src main",
                "git subtree push ./src main --prefix=docs",
                "git subtree -P new push ./src main",
                "git subtree --prefix=docs push ./src main",
                "git subtree push --prefix=docs --annotate x ./src main",
                "git subtree push --prefix=docs -b x ./src main",
                "git subtree push --prefix=docs --branch x ./src main",
                "git subtree push --prefix=docs --rejoin -m x ./src main",
                "git subtree push --prefix=docs --message x ./src main",
                "git subtree --annotate push push --prefix=docs ./src main",
                "(git subtree push --prefix=docs ./src main)",
            ],
        ),
        (
            "git -P subtree",
            GIT,
            &["git -P subtree push --prefix=docs ./src main"],
        ),
        (
            "git --namespace",
            GIT,
            &["git --namespace push subtree push --prefix=docs ./src main"],
        ),
        (
            "deny git subtree",
            "DENY",
            &["git subtree push --prefix=docs ./src main"],
        ),
        (
            "git subtree",
            "OUTSIDE",
            &["git subtree push --prefix=docs ../other main"],
        ),
        (
            "git subtree",
            "RULE",
            &[
                "git subtree push --prefix=docs origin main",
                "git subtree push --prefix docs origin main",
                "git subtree push --prefix=docs origin src",
                "git subtree push -P docs origin main",
                "git subtree push -P docs https://example.invalid/r.git main",
                "git subtree -P docs push origin main",
                "git subtree pull --prefix=docs ./src main",
                "git subtree pull --prefix=docs origin main",
                "git subtree pull -P docs https://example.invalid/r.git main",
                "git subtree add --prefix=new ./src main",
                "git subtree merge --prefix=docs main",
                "git subtree split --prefix=docs",
                "git subtree",
            ],
        ),
    ]);
}

/// Of several `--repo` only the last counts.
#[test]
fn the_last_repository_option_counts() {
    run(&[
        (
            "git push",
            GIT,
            &[
                "git push --repo=origin --repo=./src",
                "git push --repo origin --repo ./src",
                "git push --repo=origin -q --rep=lib",
                "git push --repo=./src --repo=origin ./src",
                "git push --repo=./src -o x",
            ],
        ),
        (
            "git push",
            "RULE",
            &[
                "git push --repo=./src --repo=origin",
                "git push --repo ./src --repo origin main",
                "git push --repo=lib --rep=origin",
            ],
        ),
    ]);
}

/// The hooks of a template are copied into the new repository.
#[test]
fn a_new_repository_with_a_template_asks() {
    run(&[
        (
            "git init",
            GIT,
            &[
                "git init --template=src",
                "git init --template src",
                "git init --temp=src docs",
                "git init -q docs --template=src",
                "git init --template=",
            ],
        ),
        (
            "git init",
            "RULE",
            &[
                "git init",
                "git init -b main",
                "git init -q",
                "git init --bare docs",
                "git init docs",
                "git init template",
            ],
        ),
        ("git commit", "RULE", &["git commit --template=src/main.rs"]),
    ]);
}

/// `git init-db` is another name of `git init`.
#[test]
fn a_template_under_the_other_name_of_init_asks() {
    run(&[(
        "git init-db",
        GIT,
        &["git init-db --template=src", "git init-db --template src"],
    )]);
    run(&[(
        "git init-db",
        "RULE",
        &["git init-db", "git init-db -b main", "git init-db docs"],
    )]);
}

/// A word behind `>&` that asks is still checked as a path.
#[test]
fn a_denied_path_behind_a_duplicating_redirect_stays_denied() {
    run(&[
        (
            "cat",
            "DENY",
            &[
                "cat >&'.ssh/$x'",
                "cat <&'.env<'",
                "cat >&'.env>x'",
                "cat >&'.git/hooks/$x'",
                "cat >& \".git/o'x\"",
                "cat >&.env",
                "cat <&'.env'",
            ],
        ),
        ("", "DENY", &[">&'.git/hooks/$x'", ">&'.ssh/<x'"]),
        (
            "cat",
            "DENY",
            &[
                "cat >&'-/../.git/config'",
                "cat >&\"-/../.git/config\"",
                "cat >&'-'/../.git/config",
                r"cat >&\-/../.git/config",
                "cat 2>&'-/../.git/config'",
                "cat <&'-/../.ssh/id_rsa'",
            ],
        ),
        (
            "cat",
            UNKNOWN,
            &["cat >&'-/../src/x'", "cat >&'-x'", "cat >&-/../.git/config"],
        ),
        ("cat", UNKNOWN, &["cat >&'../o$x'", "cat >&'C:/Windows/$x'"]),
    ]);
}

/// A reason found several times in one word is given once for it, and each word, kind and rule keeps its own.
#[test]
fn a_reason_is_given_once_for_each_word() {
    let count = |rules: &[&str], text: &str, wanted: &str, word: &str| {
        let set = S::auto().fs(Fsv::Plus).mode(Mode::Ask).r(rules);
        let reasons = set.raw(text).v.reasons;
        let is_it = |r: &&Reason| {
            r.rule_id.as_deref() == Some(wanted)
                && r.path.as_deref().is_some_and(|p| p.starts_with(word))
        };
        reasons.iter().filter(is_it).count()
    };
    let many = ["~"; 500].join(":");
    let text = format!("make P={many} Q={many}");
    for word in ["P=", "Q="] {
        assert_eq!(count(&[], &text, "builtin:svapna-home-ask", word), 1);
    }
    let rules = [
        "u-a=deny read C:/Users/me/notes/**",
        "u-b=deny read C:/Users/me/**",
        "u-c=ask read C:/Users/me/**",
    ];
    let text = "make P=a:~/notes/x:~/notes/y";
    for rule in ["u-a", "u-b", "u-c"] {
        assert_eq!(count(&rules, text, &id(rule), "P="), 1, "{rule}");
    }
}

#[test]
fn a_quoted_process_substitution_after_a_duplicating_redirect_asks() {
    never_passes(&[
        (
            "",
            &[">&'>(id)'", ">&'<(id)'", ">& \"src/x>(id)\"", "1>&'<(id)x'"],
        ),
        ("cat", &["cat >&'>(id)'", "cat >&'src/x <(id)'"]),
    ]);
}

/// Letters that take no value may stand before the one that names what a command sets.
#[test]
fn a_name_glued_to_an_option_group_asks() {
    run(&[
        (
            "read",
            NAME,
            &["read -aPATH", "read -raPATH", "read -aPATH < src/main.rs"],
        ),
        (
            "wait",
            NAME,
            &["wait -np PATH", "wait -npPATH", "wait -fnp PATH"],
        ),
        (
            "mapfile",
            NAME,
            &["mapfile -tn 1 PATH", "mapfile -O1 -s 1 -u 4 -c5 PATH"],
        ),
    ]);
}

/// Options end at `--` or at the first other word, and an option's value names nothing.
#[test]
fn a_value_of_an_option_names_nothing() {
    run(&[
        (
            "read",
            "RULE",
            &[
                "read -p 'Your Name: ' x",
                "read -p 'a[0] ' x",
                "read -rp PATH x",
                "read -pPATH x",
                "read -d X -n 1 x",
                "read -i X -N 3 -t 1 -u 4 x",
                "read -a x -p A",
                "read -n 1 -p A x",
                "read -N 1 -p A x",
                "read -t 1 -p A x",
                "read -u 4 -p A x",
            ],
        ),
        (
            "read",
            NAME,
            &[
                "read -rp hi PATH",
                "read -d x -p y PATH",
                "read -i x -N 3 -t 1 -u 4 PATH",
                "read -- PATH",
                "read -p -- PATH",
                "read -a x -a PATH",
            ],
        ),
        (
            "mapfile",
            "RULE",
            &[
                "mapfile -d X x",
                "mapfile -d -C x",
                "mapfile -n 1 -d A x",
                "mapfile -O 1 -d A x",
                "mapfile -s 1 -d A x",
                "mapfile -u 4 -d A x",
                "mapfile -c 1 -d A x",
                "mapfile -- x",
            ],
        ),
        ("mapfile", NAME, &["mapfile -- PATH", "mapfile -d x PATH"]),
        ("mapfile", UNKNOWN, &["mapfile -d x -C y z"]),
        (
            "getopts",
            "RULE",
            &[
                "getopts AB:C x",
                "getopts ab x Y",
                "getopts ab x 'a[0]'",
                "getopts -- AB x",
                "while getopts ABC: x; do getopts AB x; done",
            ],
        ),
        (
            "getopts",
            NAME,
            &["getopts AB PATH", "getopts -- ab PATH", "getopts ab PATH x"],
        ),
        (
            "printf",
            NAME,
            &["printf -vx -v PATH y", "printf -v x -vPATH y"],
        ),
        (
            "printf",
            "RULE",
            &[
                "printf -v x PATH",
                "printf -v x '%s[0]'",
                "printf - -v PATH",
            ],
        ),
        ("wait", "RULE", &["wait -np x", "wait -n PATH"]),
    ]);
}

/// `test -v` only looks at a name, so a plain one keeps its rule.
#[test]
fn a_look_at_a_plain_name_keeps_its_rule() {
    run(&[
        (
            "test, npm test",
            "RULE",
            &[
                "test -v CI && npm test",
                "test -v CI -o -v PATH; npm test",
                "test ! -v CI; npm test",
                "test CI = 'a[0]'; npm test",
                "for ((i=0;i<1;i++)); do test -v i; npm test; done",
            ],
        ),
        ("[", "RULE", &["\"[\" -v CI ]", "'[' ! -v PATH ]"]),
        (
            "[",
            UNKNOWN,
            &["\"[\" -v 'a[0]' ]", "'[' x -a -v 'a[$(id)]' ]"],
        ),
        ("[", UNKNOWN, &["[ -v CI ]", "[ -f src/main.rs ]"]),
    ]);
}

/// `let` takes no options, and `test` may look at several names.
#[test]
fn every_word_that_names_something_is_read() {
    run(&[
        ("let", NAME, &["let x=1 PATH=2", "let -- PATH=1"]),
        (
            "let",
            UNKNOWN,
            &["let '-a[0]'", "let 1 '-a[0]'", "let -- '-a[0]'"],
        ),
        ("let", NAME, &["let '-(PATH=1)'"]),
        (
            "test",
            UNKNOWN,
            &["test -v x -a -v 'a[0]'", "test -v x -o -v 'a[0]'"],
        ),
        ("printf", UNKNOWN, &["printf -vx -v 'a[0]' y"]),
    ]);
}

/// The repository word wins over `--repo`, and an option's value is no repository.
#[test]
fn a_push_to_a_folder_behind_any_option_asks() {
    run(&[
        (
            "git push",
            GIT,
            &[
                "git push --repo=origin ./src",
                "git push --repo origin ./src",
                "git push --rep=./src",
                "git push --recurse-submodules check ./src main",
                "git push --recurse-sub check ./src main",
                "git push -qo x ./src main",
                "git push --push-o x ./src main",
            ],
        ),
        (
            "git --namespace",
            GIT,
            &["git --namespace push push ./src main"],
        ),
        (
            "git --shallow-file",
            GIT,
            &["git --shallow-file push push ./src main"],
        ),
        (
            "git push",
            GIT,
            &[
                "git push --repo ./src origin main",
                "git push --repo=./src origin main",
                "git push -- ./src",
                "git push --atomic -- ./src main",
                "git push --repo=origin -- ./src",
                "git push --signed ./src",
                "git push --end-of-options ./src",
                "git push -d ./src main",
                "git push -qo=x ./src main",
                "git push -ox ./src main",
            ],
        ),
        (
            "git --attr-source",
            GIT,
            &["git --attr-source push push ./src main"],
        ),
        (
            "git --super-prefix",
            GIT,
            &["git --super-prefix push push ./src main"],
        ),
        (
            "git push",
            "RULE",
            &[
                "git push -- origin src",
                "git push --repo=origin main",
                "git push --repo origin main",
                "git push -o ./src origin main",
                "git push -qo ./src origin main",
                "git push --push-option=./src origin main",
                "git push --recurse-submodules src origin main",
                "git push --recurse-submodules=check origin main",
            ],
        ),
        (
            "git --namespace",
            "RULE",
            &["git --namespace push status ./src"],
        ),
        ("git stash", "RULE", &["git stash push ./src"]),
        ("git log", "RULE", &["git log push ./src"]),
    ]);
}

/// git also looks for a folder with `.git` behind the name; only `lib.git` is there.
#[test]
fn a_push_to_a_folder_named_without_its_end_asks() {
    run(&[
        (
            "git push",
            GIT,
            &[
                "git push lib main",
                "git push lib",
                "git push lib.git main",
                "git push --repo=lib",
                "git push -- lib main",
            ],
        ),
        (
            "git push",
            "RULE",
            &["git push lib2 main", "git push origin lib"],
        ),
        ("git fetch", "RULE", &["git fetch lib"]),
    ]);
}

/// bash takes the outer braces off when two dots and a quoted comma stand in them.
#[test]
fn braces_around_dots_and_a_quoted_comma_ask() {
    run(&[(
        "echo",
        UNKNOWN,
        &["echo {x}..','}", "echo {a}b..\",\"}", "echo {x}..y','z}"],
    )]);
    run(&[(
        "echo",
        "RULE",
        &[
            "echo HEAD@{1}..HEAD@{2}",
            "echo HEAD@{1}..HEAD@{2} a,b",
            "echo {x}..y,",
            "echo {x}.y,z",
            "echo a,{x}..b",
        ],
    )]);
}

#[test]
fn a_home_path_added_to_a_name_is_outside() {
    run(&[("make", "OUTSIDE", &["make a+=~/x", "make _a1+=~/x"])]);
    run(&[
        ("make", UNKNOWN, &["make a+=b:~nobody"]),
        (
            "make",
            "RULE",
            &["make a++=~/x", "make +=~/x", "make a+b=~/x"],
        ),
    ]);
}

/// Forms bash and git read surely.
#[test]
fn forms_that_are_sure_keep_their_rule() {
    heredocs("RULE", &["\tEOF", "a\n\tEOF\nb"]);
    run(&[
        (
            "npm test, export",
            "RULE",
            &[
                "for i in 1 2; do npm test; export X=1; done",
                "while npm test; do export X=1; done",
                "until npm test; do export X=1; done",
                "for ((i=0;i<2;i++)); do npm test; export X=1; done",
            ],
        ),
        (
            "echo",
            "RULE",
            &[
                "echo {a-b}>/dev/null",
                "echo {a.b}>/dev/null",
                "echo {x}}>/dev/null",
                "echo {x>/dev/null",
            ],
        ),
        ("read", "RULE", &["read -p 'Your name: ' x"]),
        (
            "git difftool",
            "RULE",
            &[
                "git difftool -Sx",
                "git difftool -Gx",
                "git difftool -tx",
                "git difftool -ux",
                "git difftool -gdy",
            ],
        ),
    ]);
}
