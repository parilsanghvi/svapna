//! P2.1-A13: grammar edge cases (T-P2.1-042 to 049).

use std::time::{Duration, Instant};

use svapna_policy::ParseCause as C;

use crate::support::{
    Allow, Ask, Deny, K, Rows, T, allow_sh, fully_parsed, has, has_cause, path_args, w,
    write_targets,
};

/// The P8 bound: 100 ms on Paril's PC, five times that on CI.
pub fn p8_bound() -> Duration {
    if std::env::var_os("CI").is_some() {
        Duration::from_millis(500)
    } else {
        Duration::from_millis(100)
    }
}

/// T-P2.1-042 (P2.1-A13, P4 heredoc guard, A3, E6, W8, W13, W21): heredocs.
#[test]
fn t042_heredocs() {
    let t = T::new().rules(vec![allow_sh("cat"), allow_sh("python")]);
    let mut out = Rows::new();
    let v = t.bash("cat <<EOF > f\nhello\nEOF");
    out.check(
        fully_parsed(&v)
            && v.decision == Ask
            && write_targets(&v) == [w("f").to_lowercase()]
            && path_args(&v).is_empty(),
        "cat <<EOF > f",
        &v,
    );
    for cmd in [
        "cat <<EOF\nhello\nEOF",
        "cat <<'EOF' > /dev/null\n/etc/passwd ../../x C:\\Users\\me\\notes.txt\nEOF",
        "cat <<\"EOF\"\n../../x\nEOF",
        "cat <<E\\OF\n../../x\nEOF",
        "cat <<-EOF\n\t../../x\n\tEOF",
    ] {
        let v = t.bash(cmd);
        out.check(
            fully_parsed(&v) && v.decision == Allow && !has(&v, K::OutsideWorkspace),
            cmd,
            &v,
        );
    }
    for cmd in [
        "cat <<EOF\n$(x)\nEOF",
        "cat <<EOF\n`id`\nEOF",
        "cat <<'EOF'\n$(x)\nEOF",
        "python <<EOF\nprint(1)\nEOF",
        "cat <<EOF\nhello",
    ] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::NotFullyParsed]);
    }
    let v = t.bash("cat <<'EOF' > notes.txt\nsee .env\nEOF");
    out.expect("heredoc body names .env", &v, Deny, &[K::SecretFile]);
    let v = t.bash("cat <<'EOF'\n~/.svapna\nEOF");
    out.expect("heredoc body names svapna home", &v, Ask, &[K::AlwaysAsk]);
    let v = t.bash("cat <<EOF\n$HOME\nEOF");
    out.check(
        fully_parsed(&v) && v.decision == Ask && has(&v, K::AlwaysAsk),
        "unquoted heredoc with $HOME: fully parsed (W21), the raw token reads as an ancestor of H (R5)",
        &v,
    );
    out.done();
}

/// T-P2.1-043 (P2.1-A13, A3, W12, W13): here-strings are data, not paths.
#[test]
fn t043_here_strings() {
    let t = T::new().rules(vec![allow_sh("cat"), allow_sh("grep")]);
    let mut out = Rows::new();
    let v = t.bash("cat <<< hello");
    out.check(
        v.decision == Allow && path_args(&v).is_empty(),
        "cat <<< hello",
        &v,
    );
    let v = t.bash("cat <<< .env");
    out.expect("cat <<< .env", &v, Deny, &[K::SecretFile]);
    let v = t.bash("grep x <<< ~/notes.txt");
    out.check(
        v.decision == Allow
            && !has(&v, K::OutsideWorkspace)
            && path_args(&v).iter().all(|p| !p.contains("notes")),
        "grep x <<< ~/notes.txt",
        &v,
    );
    let v = t.bash("cat <<< ~/.svapna");
    out.expect("cat <<< ~/.svapna", &v, Ask, &[K::AlwaysAsk]);
    for cmd in [r#"cat <<< "$(id)""#, r#"cat <<< "$X""#] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::NotFullyParsed]);
    }
    out.done();
}

/// T-P2.1-044 (P2.1-A13, P2 compound redirect, A3, W8, W21, W22): case, loops and redirects on compound commands.
#[test]
fn t044_compound_commands() {
    let t = T::new().rules(vec![allow_sh("npm test"), allow_sh("echo")]);
    let mut out = Rows::new();
    for cmd in [
        "case x in a) npm test;; esac",
        "for i in 1 2; do npm test; done",
        "if npm test; then echo a; fi 2> /dev/null",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
    }
    let v = t.bash("while true; do npm test; done");
    out.expect("while true", &v, Ask, &[K::DefaultAsk]);
    let v = t.bash("for i in 1 2; do echo hi; done > out.txt");
    out.check(
        v.decision == Ask && write_targets(&v).contains(&w("out.txt").to_lowercase()),
        "loop > out.txt",
        &v,
    );
    let v = t.bash("for i in 1 2; do echo hi; done > .env");
    out.expect("loop > .env", &v, Deny, &[K::SecretFile]);
    let v = t.bash("{ echo a; } > .git/x");
    out.expect("group > .git/x", &v, Deny, &[K::GitFolder]);
    let v = t.bash("( echo a ) > ~/.svapna/x");
    out.expect("subshell > ~/.svapna/x", &v, Ask, &[K::AlwaysAsk]);
    let v = t.bash("while read l; do echo hi; done < ~/notes.txt");
    out.expect("loop < ~/notes.txt", &v, Ask, &[K::OutsideWorkspace]);
    for cmd in [
        "case ${PATH:=.} in *) npm test;; esac",
        "for i in ${PATH:=.}; do npm test; done",
    ] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::NotFullyParsed]);
    }
    out.done();
}

/// T-P2.1-045 (P2.1-A13, P2, P8 nesting, W21): nesting, arithmetic and test commands.
#[test]
fn t045_nesting_arithmetic_tests() {
    let _heavy = crate::support::fuzz_guard();
    let t = T::new().rules(vec![allow_sh("npm test")]);
    let mut out = Rows::new();
    for cmd in ["( ( ( npm test ) ) )", "{ { npm test; }; }"] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
    }
    let v = t.bash("(( x = 1 ))");
    out.check(
        v.decision == Ask && fully_parsed(&v) && has(&v, K::DefaultAsk),
        "(( x = 1 ))",
        &v,
    );
    for cmd in ["[[ -f x ]] && npm test", "npm test && [[ -n y ]]"] {
        let v = t.bash(cmd);
        out.check(v.decision == Ask, cmd, &v);
    }
    let nest = |n: usize| format!("{}npm test{}", "( ".repeat(n), " )".repeat(n));
    let v = t.bash(&nest(64));
    out.check(v.decision == Allow, "64 nested subshells", &v);
    let v = t.bash(&nest(65));
    out.check(
        v.decision == Ask && has_cause(&v, C::TooDeep),
        "65 nested subshells",
        &v,
    );
    let handle = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let t = T::new().rules(vec![allow_sh("npm test")]);
            let a = t.bash(&"(".repeat(10_000));
            let b = t.bash(&"{ ".repeat(50_000));
            (a.decision, fully_parsed(&a), b.decision, fully_parsed(&b))
        })
        .expect("spawn");
    let (ad, af, bd, bf) = handle
        .join()
        .expect("deep nesting must not overflow the stack");
    if ad != Ask || af || bd != Ask || bf {
        out.fail(format!("deep nesting: {ad:?} {af} {bd:?} {bf}"));
    }
    out.done();
}

/// T-P2.1-046 (P2.1-A13, P4, E6, W14, W21): comments, line continuations and line endings.
#[test]
fn t046_comments_and_line_endings() {
    let t = T::new().rules(vec![allow_sh("npm test")]);
    let mut out = Rows::new();
    for cmd in ["npm test # run tests", "npm \\\ntest", "npm te\\\nst"] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, &format!("{cmd:?}"), &v);
    }
    let v = t.bash("npm test # $(id)");
    out.expect("comment with $(", &v, Ask, &[K::NotFullyParsed]);
    let v = t.bash("npm test # see ~/.svapna");
    out.expect("comment with svapna home", &v, Ask, &[K::AlwaysAsk]);
    let v = t.bash("# only a comment");
    out.check(v.decision == Ask && v.offer.is_none(), "comment only", &v);
    for cmd in [
        "npm test\r\n",
        "npm test\r\nnpm run build\r\n",
        "npm test # note\r",
    ] {
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && has_cause(&v, C::ControlCharacter),
            &format!("{cmd:?} (W14)"),
            &v,
        );
    }
    out.done();
}

/// T-P2.1-047 (P2.1-A13, P4 first bullet, P3, W14): Unicode and control characters.
#[test]
fn t047_unicode_and_controls() {
    let t = T::new().rules(vec![
        allow_sh("echo"),
        allow_sh("cat"),
        allow_sh("npm test"),
    ]);
    let mut out = Rows::new();
    for cmd in [
        "echo h\u{e9}llo",
        "cat '\u{30d5}\u{30a1}\u{30a4}\u{30eb}.txt'",
        "echo \u{1f642}",
        "npm\ttest",
    ] {
        let v = t.bash(cmd);
        out.check(v.decision == Allow, &format!("{cmd:?}"), &v);
    }
    let bidi = [
        '\u{202e}', '\u{202a}', '\u{202d}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        '\u{200e}', '\u{200f}', '\u{61c}',
    ];
    for c in bidi {
        for cmd in [
            format!("echo a{c}b"),
            format!("echo 'a{c}b'"),
            format!("npm test # {c}"),
        ] {
            let v = t.bash(&cmd);
            out.check(
                v.decision == Ask && has_cause(&v, C::BidiControl),
                &format!("{cmd:?} bidi U+{:04X}", u32::from(c)),
                &v,
            );
        }
    }
    let controls = [
        '\u{0}', '\u{7}', '\u{8}', '\u{b}', '\u{c}', '\u{1b}', '\u{7f}', '\r',
    ];
    for c in controls {
        for cmd in [
            format!("echo a{c}b"),
            format!("echo 'a{c}b'"),
            format!("npm test # {c}"),
        ] {
            let v = t.bash(&cmd);
            out.check(
                v.decision == Ask && has_cause(&v, C::ControlCharacter),
                &format!("{cmd:?} control U+{:04X}", u32::from(c)),
                &v,
            );
        }
    }
    let v = t.bash("npm test\u{200b}");
    out.check(
        v.decision == Ask && fully_parsed(&v),
        "zero-width space",
        &v,
    );
    out.done();
}

/// T-P2.1-048 (P2.1-A13, P3, V1, W22): quoting and words.
#[test]
fn t048_quoting_and_words() {
    let t = T::new().rules(vec![allow_sh("echo")]);
    let rows: [(&str, &str); 8] = [
        ("echo 'a b'", "a b"),
        (r#"echo "a b""#, "a b"),
        (r"echo $'a\tb'", "a\tb"),
        (r"echo a\ b", "a b"),
        (r#"echo "a\"b""#, "a\"b"),
        (r#"echo 'a'"b"c"#, "abc"),
        (r#"echo "\$HOME""#, "$HOME"),
        ("echo '$HOME'", "$HOME"),
    ];
    let mut out = Rows::new();
    for (cmd, word) in rows {
        let v = t.bash(cmd);
        let words = v
            .shell
            .as_ref()
            .and_then(|s| s.commands.first())
            .map_or_default(|c| c.words.clone());
        let want = if word == "$HOME" { Ask } else { Allow };
        out.check(
            v.decision == want && words == ["echo".to_owned(), word.to_owned()],
            &format!("{cmd} (the raw token $HOME reads as an ancestor of H, R5)"),
            &v,
        );
    }
    let v = t.bash(r"echo C:\x");
    let words = v
        .shell
        .as_ref()
        .and_then(|s| s.commands.first())
        .map_or_default(|c| c.words.clone());
    out.check(
        words == ["echo", "C:x"] && v.decision == Ask && !fully_parsed(&v),
        r"echo C:\x (W22)",
        &v,
    );
    for cmd in [
        "echo 'abc",
        r#"echo "abc"#,
        "echo $'abc",
        "echo abc\\",
        "echo $(",
        "echo `x",
    ] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Ask, &[K::NotFullyParsed]);
    }
    out.done();
}

/// T-P2.1-048 (P3, A2, V1): a quoted or escaped `$HOME` is a literal word, so its path argument is `W\$HOME`.
#[test]
fn t048_literal_dollar_word_is_not_expanded() {
    let t = T::new().rules(vec![allow_sh("echo")]);
    for cmd in [r#"echo "\$HOME""#, "echo '$HOME'"] {
        let v = t.bash(cmd);
        assert_eq!(path_args(&v), [w("$HOME").to_lowercase()], "{cmd}: {v:?}");
    }
    let t = T::new().rules(vec![allow_sh("cat")]);
    for cmd in [
        r#"cat "~/notes.txt""#,
        "cat '~/notes.txt'",
        r"cat \~/notes.txt",
    ] {
        let v = t.bash(cmd);
        assert_eq!(
            path_args(&v),
            [w(r"~\notes.txt").to_lowercase()],
            "{cmd}: {v:?}"
        );
        assert_eq!(v.decision, Allow, "{cmd}: {v:?}");
    }
    let v = t.bash(r#"cat "$HOME/notes.txt""#);
    assert_eq!(
        path_args(&v),
        [r"c:\users\me\notes.txt".to_owned()],
        "double quotes still expand $HOME: {v:?}"
    );
    let v = T::new().read("~/notes.txt");
    assert!(
        has(&v, K::OutsideWorkspace),
        "a file-tool path still expands ~ (A2): {v:?}"
    );
}

/// T-P2.1-049 (P2.1-A13, P4 length, P8, W21): the length limit.
#[test]
fn t049_length_limit() {
    let _heavy = crate::support::timing_guard();
    let t = T::new().rules(vec![allow_sh("echo")]);
    let mut out = Rows::new();
    let exact = format!("echo -{}", "a".repeat(99_994));
    assert_eq!(exact.chars().count(), 100_000);
    let start = Instant::now();
    let v = t.bash(&exact);
    let took = start.elapsed();
    out.check(
        v.decision == Allow && fully_parsed(&v),
        "100,000 characters",
        &v,
    );
    let over = format!("echo -{}", "a".repeat(99_995));
    let v = t.bash(&over);
    out.check(
        v.decision == Ask && has_cause(&v, C::TooLong),
        "100,001 characters",
        &v,
    );
    let wide = format!("echo -{}", "\u{e9}".repeat(99_994));
    let v = t.bash(&wide);
    out.check(fully_parsed(&v), "100,000 characters of two bytes each", &v);
    let huge = format!("echo {}", "a".repeat(1_000_000));
    let start = Instant::now();
    let v = t.bash(&huge);
    let huge_took = start.elapsed();
    out.check(
        v.decision == Ask && has_cause(&v, C::TooLong),
        "1,000,000 characters",
        &v,
    );
    let bound = p8_bound() * 6;
    if took > bound || huge_took > bound {
        out.fail(format!(
            "time: {took:?} and {huge_took:?} for six evaluations each (bound {bound:?})"
        ));
    }
    out.done();
}

/// T-P2.1-049 (P5, V1): a path argument longer than a Windows path can be is unresolvable, so the action is not fully parsed.
#[test]
fn t049_over_long_path_argument() {
    let t = T::new().rules(vec![allow_sh("echo")]);
    let v = t.bash(&format!("echo {}", "a".repeat(33_000)));
    assert_eq!(v.decision, Ask);
    assert!(
        !fully_parsed(&v),
        "{}",
        crate::support::brief(&v)
            .chars()
            .take(300)
            .collect::<String>()
    );
    assert!(has_cause(&v, C::UnresolvablePath));
}
