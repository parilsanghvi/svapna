//! P2.1-A6: path normalisation, unresolvable and refused paths, special targets (T-P2.1-024 to 026).

use svapna_policy::ParseCause as C;

use crate::support::{
    Allow, Ask, Deny, K, PROFILE, Rows, T, allow_sh, contract_problems, ctx0, fs0, fully_parsed,
    has, has_cause, is_dos_device, path_args, w,
};

/// T-P2.1-024 (P2.1-A6, A2, I3, I4, H20, H24, W21): every spelling reaches the same normalised path.
#[test]
fn t024_spellings_normalise() {
    let main = w(r"src\main.rs").to_lowercase();
    let notes = format!(r"{PROFILE}\notes.txt").to_lowercase();
    let group_a = [
        "cat src/main.rs",
        "cat ./src/main.rs",
        "cat src/../src/main.rs",
        r"cat 'src\main.rs'",
        r"cat 'C:\w\repo\src\main.rs'",
        "cat C:/w/repo/src/main.rs",
        "cat /c/w/repo/src/main.rs",
        r"cat 'C:/w/repo\src/main.rs'",
        "cat SRC/MAIN.RS",
        "cat 'src./main.rs'",
        "cat 'src /main.rs'",
        "cat inlink/main.rs",
        "cat /d/j/src/main.rs",
        "cat src//main.rs",
        "cat ./././src/main.rs",
        "cat c:/W/REPO/src/main.rs",
    ];
    let group_b = [
        "cat ~/notes.txt",
        "cat $HOME/notes.txt",
        "cat ${HOME}/notes.txt",
        r#"cat "$HOME/notes.txt""#,
        "cat $USERPROFILE/notes.txt",
        r"cat '%USERPROFILE%\notes.txt'",
        "cat '%USERPROFILE%/notes.txt'",
        "cat /c/Users/me/notes.txt",
        "cat C:/USERS/ME/NOTES.TXT",
        "cat ../../Users/me/notes.txt",
    ];
    let t = T::new().rules(vec![allow_sh("cat")]);
    let mut out = Rows::new();
    for cmd in group_a {
        let v = t.bash(cmd);
        out.check(
            v.decision == Allow && path_args(&v) == [main.clone()],
            cmd,
            &v,
        );
    }
    for cmd in group_b {
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && has(&v, K::OutsideWorkspace) && path_args(&v) == [notes.clone()],
            cmd,
            &v,
        );
        out.check(v.offer.is_none(), &format!("{cmd} offer"), &v);
    }
    let mut posix = ctx0();
    posix.env.home = Some("/c/Users/me".into());
    let tp = T::new().ctx(posix).rules(vec![allow_sh("cat")]);
    for cmd in ["cat ~/notes.txt", "cat $HOME/notes.txt"] {
        let v = tp.bash(cmd);
        out.check(
            path_args(&v) == [notes.clone()],
            &format!("{cmd} (POSIX HOME)"),
            &v,
        );
    }
    let v = t.bash("cat LONGFI~1.TXT");
    out.check(
        v.decision == Allow && path_args(&v) == [w("longfilename.txt").to_lowercase()],
        "cat LONGFI~1.TXT",
        &v,
    );
    let mut uni = ctx0();
    uni.workspace = r"C:\w\Répo".into();
    let tu = T::new()
        .ctx(uni)
        .fs(fs0().file(r"C:\w\Répo\src\main.rs"))
        .rules(vec![allow_sh("cat")]);
    let v = tu.bash("cat 'c:/w/rÉpo/src/main.rs'");
    out.check(
        v.decision == Allow,
        "Unicode case folding of the workspace",
        &v,
    );
    out.done();
}

/// T-P2.1-025 (P2.1-A6, P5, R5, F4, I2, W1, W2, W17, W22): unresolvable and refused paths.
#[test]
fn t025_unresolvable_and_refused() {
    let nfp: [(&str, bool); 30] = [
        ("cat link/../x", false),
        ("cat C:x", true),
        (r"cat '\x'", true),
        (r"cat '\\host\share\x'", true),
        ("cat //host/share/x", true),
        (r"cat '/\host\share\x'", true),
        (r"cat '\\localhost\c$\x'", true),
        (r"cat '\\?\C:\w\repo\src\main.rs'", true),
        (r"cat '\\.\pipe\x'", true),
        ("cat //./pipe/x", true),
        (r"cat 'src\main.rs:hidden'", true),
        ("cat NUL.txt", true),
        ("cat con", true),
        ("cat 'Con .log'", true),
        ("cat sub/aux/x", true),
        ("cat COM1", true),
        ("cat LPT9.txt", true),
        ("cat 'CONIN$'", true),
        ("cat 'conout$.x'", true),
        ("cat PRN", true),
        ("cat /proc/x", true),
        ("cat /proc/self/environ", true),
        ("cat /cygdrive/c/x", true),
        ("cat /dev/tcp/1.2.3.4/80", true),
        ("cat ~other/x", false),
        ("cat ~+/x", false),
        ("cat ERR/x", false),
        ("echo a:b", true),
        ("echo C:", true),
        (r"echo C:\x", true),
    ];
    let t = T::new().rules(vec![allow_sh("cat"), allow_sh("echo"), allow_sh("rm")]);
    let mut out = Rows::new();
    for (cmd, never_queried) in nfp {
        t.fs.clear_calls();
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && !fully_parsed(&v) && v.offer.is_none(),
            &format!("{cmd} (nfp)"),
            &v,
        );
        if never_queried {
            let odd: Vec<String> =
                t.fs.calls()
                    .into_iter()
                    .filter(|c| {
                        let lc = c.to_lowercase();
                        lc.contains("host")
                            || lc.contains("pipe")
                            || lc.contains("localhost")
                            || lc.contains("proc")
                            || lc.contains("cygdrive")
                            || lc.contains("hidden")
                            || c.split('\\').any(is_dos_device)
                    })
                    .collect();
            if !odd.is_empty() {
                out.fail(format!("{cmd}: resolver queried {odd:?}"));
            }
        }
    }
    let v = t.bash("cat file:stream");
    out.check(v.decision == Allow, "cat file:stream (W1: data)", &v);
    let v = t.bash("cat net/x");
    out.expect("cat net/x", &v, Deny, &[K::RefusedPath]);
    for cmd in ["cat hl.txt", "rm hl.txt"] {
        let v = t.bash(cmd);
        out.check(
            v.decision == Ask && has(&v, K::HardLink) && v.offer.is_none(),
            &format!("{cmd} (W17)"),
            &v,
        );
    }
    for cmd in [
        r"echo x > '\\host\share\x'",
        "echo x > 'out.txt:s'",
        "echo x > con",
    ] {
        t.fs.clear_calls();
        let v = t.bash(cmd);
        out.expect(
            &format!("{cmd} (W2: redirect denies)"),
            &v,
            Deny,
            &[K::RefusedPath],
        );
        let bad = contract_problems(&t.fs.calls());
        if !bad.is_empty() {
            out.fail(format!("{cmd}: resolver queried {bad:?}"));
        }
    }
    let v = t.bash("cat C:x");
    out.check(
        has_cause(&v, C::UnresolvablePath) || has_cause(&v, C::RefusedForm),
        "cat C:x cause",
        &v,
    );
    out.done();
}

/// T-P2.1-026 (A1, W2, W21): special targets.
#[test]
fn t026_special_targets() {
    let t = T::new().rules(vec![allow_sh("npm test"), allow_sh("cat")]);
    let mut out = Rows::new();
    for cmd in [
        "npm test > /dev/null",
        "npm test 2>/dev/null",
        "npm test > NUL",
        "npm test >/dev/stderr",
        "npm test >/dev/stdout",
        "cat /dev/stdin",
        "npm test 2>&1",
        "npm test >&-",
        "npm test <&3",
        "npm test 2>&1 >/dev/null",
        "npm test > nul",
    ] {
        t.fs.clear_calls();
        let v = t.bash(cmd);
        out.check(v.decision == Allow, cmd, &v);
        let odd: Vec<String> =
            t.fs.calls()
                .into_iter()
                .filter(|c| c.to_lowercase().contains("nul") || c.contains("dev"))
                .collect();
        if !odd.is_empty() {
            out.fail(format!("{cmd}: special target queried {odd:?}"));
        }
    }
    for cmd in ["npm test > ./NUL", "npm test > NUL.txt"] {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Deny, &[K::RefusedPath]);
    }
    let v = t.bash("npm test > /dev/NULL");
    out.expect("npm test > /dev/NULL", &v, Ask, &[K::NotFullyParsed]);
    out.done();
}
