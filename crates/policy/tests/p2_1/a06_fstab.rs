//! P2.1-A6: a hand-edited Git Bash `fstab` (T-P2.1-082, 10 Dec, #114).

use svapna_policy::ParseCause as C;
use svapna_policy::{Action, Context, Mode, MountTable, RuleSet, ShellKind};

use crate::support::{
    Allow, Ask, Deny, GIT_ROOT, K, Rows, T, allow_sh, allow_write, ctx_mounts, ctx0, deny_read,
    fs_mnt, fully_parsed, g, has, has_cause, path_args, w, write_targets,
};

/// The rules T-P2.1-082 uses unless a part says otherwise.
fn mnt_rules() -> Vec<svapna_policy::Rule> {
    ["cat", "ls", "echo", "rm", "cd"]
        .iter()
        .map(|c| allow_sh(c))
        .collect()
}

/// CTX-CYG: `none /mnt cygdrive …`.
fn ctx_cyg() -> Context {
    ctx_mounts(false, &["/mnt", "/tmp"])
}

/// CTX-NOFSTAB: no `fstab`, so the runtime's `/cygdrive`.
fn ctx_nofstab() -> Context {
    ctx_mounts(false, &[])
}

/// CTX-EXTRA: the shipped table plus `/work` and `/opt/tools`.
fn ctx_extra() -> Context {
    ctx_mounts(true, &["/work", "/opt/tools"])
}

/// CTX-UNREAD: the whole table unknown, as B3 hands it over for an unreadable file.
fn ctx_unread() -> Context {
    ctx_mounts(false, &["/"])
}

/// Install folders and drive spellings a wrongly mapped path would reach (FS-MNT's "never queried").
fn wrong_prefixes() -> Vec<String> {
    ["mnt", "c", "work", "opt", r"w\"]
        .iter()
        .map(|d| g(d).to_lowercase())
        .chain([r"c:\d\".to_owned(), r"c:\d".to_owned()])
        .collect()
}

/// Checks one row that must ask as not fully parsed, unresolvable, with no offer, no rule lifting it and nothing judged or queried at a wrong mapping.
fn expect_nfp(out: &mut Rows, t: &T, cmd: &str) {
    t.fs.clear_calls();
    let wrong = wrong_prefixes();
    let bad = |p: &String| wrong.iter().any(|x| p.starts_with(x.as_str()));
    let action = Action::Shell {
        command: cmd.to_owned(),
        shell_kind: ShellKind::Bash,
    };
    let rules = RuleSet::new(t.rules.clone());
    for mode in [Mode::Ask, Mode::AcceptEdits] {
        let v = if mode == t.mode {
            t.eval(&action)
        } else {
            t.raw_eval(&action, mode, &rules)
        };
        out.check(
            v.decision == Ask
                && !fully_parsed(&v)
                && has(&v, K::NotFullyParsed)
                && has_cause(&v, C::UnresolvablePath)
                && v.offer.is_none()
                && !has(&v, K::UserAllow)
                && !has(&v, K::UserDeny)
                && !path_args(&v).iter().any(bad)
                && !write_targets(&v).iter().any(bad),
            &format!("{cmd} (10 Dec: nfp, {mode:?})"),
            &v,
        );
    }
    let queried: Vec<String> =
        t.fs.calls()
            .into_iter()
            .filter(|c| bad(&c.to_lowercase()))
            .collect();
    if !queried.is_empty() {
        out.fail(format!("{cmd}: resolver queried {queried:?}"));
    }
}

/// Checks a fully parsed row: its decision, a reason and its exact path arguments.
fn expect_parsed(out: &mut Rows, t: &T, cmd: &str, d: svapna_policy::Decision, paths: &[String]) {
    let v = t.bash(cmd);
    let want: Vec<String> = paths.iter().map(|p| p.to_lowercase()).collect();
    let reason_ok = if d == Allow {
        true
    } else {
        has(&v, K::OutsideWorkspace)
    };
    out.check(
        v.decision == d && fully_parsed(&v) && reason_ok && path_args(&v) == want,
        &format!("{cmd} (10 Dec: fully parsed)"),
        &v,
    );
}

/// T-P2.1-082 (a): the shipped table maps drives at `/` and the rest under the install.
#[test]
fn t082_shipped_table() {
    let t = T::new().fs(fs_mnt()).rules(mnt_rules());
    let mut out = Rows::new();
    expect_parsed(
        &mut out,
        &t,
        "cat /c/w/repo/src/main.rs",
        Allow,
        &[w(r"src\main.rs")],
    );
    expect_parsed(
        &mut out,
        &t,
        "cat /d/elsewhere/a.txt",
        Ask,
        &[r"D:\elsewhere\a.txt".to_owned()],
    );
    expect_parsed(&mut out, &t, "cat /usr/bin/x", Ask, &[g(r"usr\bin\x")]);
    expect_parsed(&mut out, &t, "cat /", Ask, &[GIT_ROOT.to_owned()]);
    out.done();
}

/// T-P2.1-082 (b): with the drive prefix at `/mnt`, `/mnt/…` and `/<letter>/…` both ask, and neither is judged through the install.
#[test]
fn t082_drives_not_at_root() {
    let t = T::new().fs(fs_mnt()).ctx(ctx_cyg()).rules(mnt_rules());
    let mut out = Rows::new();
    for cmd in [
        "cat /mnt/c/w/repo/x",
        "cat /mnt/c/w/repo/src/main.rs",
        "cat /mnt",
        "cat /mnt/",
        "cat /MNT/c/x",
        "echo x > /mnt/c/w/repo/x",
        "cd /mnt/c/w/repo && cat x",
        "cat /c/w/repo/src/main.rs",
        "cat /c/w/repo/x",
        "cat /d/elsewhere/a.txt",
        "echo x > /c/w/repo/x",
        "cat src/main.rs; cat /c/x",
    ] {
        expect_nfp(&mut out, &t, cmd);
    }
    let v = t.bash("cat /c/w/repo/x");
    out.check(
        !path_args(&v).contains(&w("x").to_lowercase()),
        "cat /c/w/repo/x is not judged as W\\x",
        &v,
    );
    expect_parsed(&mut out, &t, "cat src/main.rs", Allow, &[w(r"src\main.rs")]);
    expect_parsed(
        &mut out,
        &t,
        "cat C:/w/repo/src/main.rs",
        Allow,
        &[w(r"src\main.rs")],
    );
    expect_parsed(&mut out, &t, "cat /usr/bin/x", Ask, &[g(r"usr\bin\x")]);
    expect_parsed(&mut out, &t, "cat /mntx/a", Ask, &[g(r"mntx\a")]);

    let x_rule = allow_write("/x");
    let x_id = x_rule.id.clone();
    let mut rules = mnt_rules();
    rules.push(x_rule);
    let tx = T::new().fs(fs_mnt()).ctx(ctx_cyg()).rules(rules);
    expect_nfp(&mut out, &tx, "echo x > /c/w/repo/x");
    expect_nfp(&mut out, &tx, "echo x > /mnt/c/w/repo/x");
    let v = tx.bash("echo x > x");
    out.check(
        v.decision == Allow && crate::support::has_rule(&v, K::UserAllow, &x_id),
        "echo x > x with allow write /x",
        &v,
    );

    let mut rules = mnt_rules();
    rules.push(deny_read("D:/elsewhere/**"));
    let td = T::new().fs(fs_mnt()).ctx(ctx_cyg()).rules(rules);
    expect_nfp(&mut out, &td, "cat /mnt/d/elsewhere/a.txt");
    let v = td.bash("cat D:/elsewhere/a.txt");
    out.check(
        v.decision == Deny && has(&v, K::UserDeny),
        "cat D:/elsewhere/a.txt with deny read D:/elsewhere/**",
        &v,
    );

    let mut home = ctx_cyg();
    home.env.home = Some("/c/Users/me".to_owned());
    let th = T::new().fs(fs_mnt()).ctx(home).rules(mnt_rules());
    expect_nfp(&mut out, &th, "cat ~/notes.txt");
    expect_nfp(&mut out, &th, "cat $HOME/notes.txt");
    out.done();
}

/// T-P2.1-082 (c): with no `fstab` the drives sit at `/cygdrive`, so `/c/…` asks.
#[test]
fn t082_no_fstab() {
    let t = T::new().fs(fs_mnt()).ctx(ctx_nofstab()).rules(mnt_rules());
    let mut out = Rows::new();
    for cmd in ["cat /c/w/repo/src/main.rs", "cat /c/x", "cat /cygdrive/c/x"] {
        expect_nfp(&mut out, &t, cmd);
    }
    expect_parsed(&mut out, &t, "cat /usr/bin/x", Ask, &[g(r"usr\bin\x")]);
    expect_parsed(&mut out, &t, "cat src/main.rs", Allow, &[w(r"src\main.rs")]);
    out.done();
}

/// T-P2.1-082 (d): every named mount point asks at, under or above it (other than `/`); siblings and near misses stay mapped.
#[test]
fn t082_extra_mount_points() {
    let t = T::new().fs(fs_mnt()).ctx(ctx_extra()).rules(mnt_rules());
    let mut out = Rows::new();
    for cmd in [
        "cat /work/x",
        "cat /work",
        "cat /work/",
        "ls /WORK/x",
        "cat /work/sub/x",
        "echo x > /work/x",
        "cd /work && cat x",
        "cat /opt/tools/x",
        "cat /opt",
        "rm -rf /opt",
        "cd /opt && rm -rf tools",
    ] {
        expect_nfp(&mut out, &t, cmd);
    }
    expect_parsed(
        &mut out,
        &t,
        "cat /c/w/repo/src/main.rs",
        Allow,
        &[w(r"src\main.rs")],
    );
    expect_parsed(&mut out, &t, "cat /workx/a", Ask, &[g(r"workx\a")]);
    expect_parsed(&mut out, &t, "cat /opt/other/x", Ask, &[g(r"opt\other\x")]);
    expect_parsed(&mut out, &t, "cat /", Ask, &[GIT_ROOT.to_owned()]);
    expect_parsed(
        &mut out,
        &t,
        "cat C:/work/x",
        Ask,
        &[r"C:\work\x".to_owned()],
    );
    let v = t.bash("rm -rf /");
    out.check(
        v.decision != Allow && fully_parsed(&v) && has(&v, K::OutsideWorkspace),
        "rm -rf / (the one parent that stays mapped)",
        &v,
    );
    out.done();
}

/// T-P2.1-082 (e), non-drive rows: a line mounting `/` makes every POSIX path but the drives unresolvable.
#[test]
fn t082_root_line() {
    let t = T::new()
        .fs(fs_mnt())
        .ctx(ctx_mounts(true, &["/"]))
        .rules(mnt_rules());
    let mut out = Rows::new();
    for cmd in [
        "cat /",
        "cat /usr/bin/x",
        "cat /etc/x",
        "cat /work/x",
        "cat /anything",
    ] {
        expect_nfp(&mut out, &t, cmd);
    }
    out.done();
}

/// T-P2.1-082 (e), drive rows: the spec keeps the drives mapped under a `/` line.
#[test]
fn t082_root_line_keeps_drives() {
    let t = T::new()
        .fs(fs_mnt())
        .ctx(ctx_mounts(true, &["/"]))
        .rules(mnt_rules());
    let mut out = Rows::new();
    expect_parsed(
        &mut out,
        &t,
        "cat /c/w/repo/src/main.rs",
        Allow,
        &[w(r"src\main.rs")],
    );
    expect_parsed(
        &mut out,
        &t,
        "cat /d/elsewhere/a.txt",
        Ask,
        &[r"D:\elsewhere\a.txt".to_owned()],
    );
    out.done();
}

/// T-P2.1-082 (e), (g), PR 144: a drive path is judged on its first component as written, `\` a separator, as bash reads it.
#[test]
fn t082_drive_component_as_written() {
    let root = T::new()
        .fs(fs_mnt())
        .ctx(ctx_mounts(true, &["/"]))
        .rules(mnt_rules());
    let mut out = Rows::new();
    for cmd in ["cat /c./x", "cat '/c /x'", "cat /c../x"] {
        expect_nfp(&mut out, &root, cmd);
    }
    expect_parsed(
        &mut out,
        &root,
        r"cat '/.\c/w/repo/src/main.rs'",
        Allow,
        &[w(r"src\main.rs")],
    );
    let t = T::new().fs(fs_mnt()).rules(mnt_rules());
    for cmd in [
        r"cat '/.\c/w/repo/src/main.rs'",
        r"cat '/c\w\repo\src\main.rs'",
    ] {
        expect_parsed(&mut out, &t, cmd, Allow, &[w(r"src\main.rs")]);
    }
    out.done();
}

/// T-P2.1-082 (f): with the whole table unknown every POSIX path asks; Windows and relative spellings don't.
#[test]
fn t082_whole_table_unknown() {
    let t = T::new().fs(fs_mnt()).ctx(ctx_unread()).rules(mnt_rules());
    let mut out = Rows::new();
    for cmd in [
        "cat /c/w/repo/src/main.rs",
        "cat /usr/bin/x",
        "cat /",
        "cat /mnt/c/x",
        "echo x > /c/w/repo/x",
    ] {
        expect_nfp(&mut out, &t, cmd);
    }
    expect_parsed(&mut out, &t, "cat src/main.rs", Allow, &[w(r"src\main.rs")]);
    expect_parsed(
        &mut out,
        &t,
        "cat C:/w/repo/src/main.rs",
        Allow,
        &[w(r"src\main.rs")],
    );
    expect_parsed(
        &mut out,
        &t,
        r"cat 'C:\w\repo\src\main.rs'",
        Allow,
        &[w(r"src\main.rs")],
    );
    let mut home = ctx_unread();
    home.env.home = Some("/c/Users/me".to_owned());
    let th = T::new().fs(fs_mnt()).ctx(home).rules(mnt_rules());
    expect_nfp(&mut out, &th, "cat ~/notes.txt");
    out.done();
}

/// T-P2.1-082 (g): a POSIX `..` that climbs back to `/` asks, since bash applies it before choosing the root; one that stays under the drive doesn't.
#[test]
fn t082_dotdot_climbs_to_root() {
    let t = T::new().fs(fs_mnt()).rules(mnt_rules());
    let mut out = Rows::new();
    for cmd in [
        "cat /c/../d/elsewhere/a.txt",
        "cat /c/w/../../d/elsewhere/a.txt",
        "cat /c/..",
        "cat /c/../",
        "cat /usr/../c/w/repo/x",
        "echo x > /c/../c/w/repo/x",
    ] {
        expect_nfp(&mut out, &t, cmd);
    }
    expect_parsed(
        &mut out,
        &t,
        "cat /c/w/repo/../repo/src/main.rs",
        Allow,
        &[w(r"src\main.rs")],
    );
    expect_parsed(
        &mut out,
        &t,
        "cat /c/w/./repo/src/main.rs",
        Allow,
        &[w(r"src\main.rs")],
    );
    expect_parsed(
        &mut out,
        &t,
        "cat ../repo/src/main.rs",
        Allow,
        &[w(r"src\main.rs")],
    );
    out.done();
}

/// T-P2.1-082 (g), Q58: a relative `..` that climbs past the drive's root is `/` to bash, whose working folder is POSIX.
#[test]
fn t082_relative_dotdot_past_drive_root() {
    let t = T::new().fs(fs_mnt()).rules(mnt_rules());
    let mut out = Rows::new();
    for cmd in [
        "cat ../../../d/elsewhere/a.txt",
        "echo x > ../../../w/repo/x",
        "cd /c/w && cat ../../d/elsewhere/a.txt",
    ] {
        expect_nfp(&mut out, &t, cmd);
    }
    out.done();
}

/// T-P2.1-082 (h): the wire form defaults to the shipped table's fields, and every context round-trips with the same verdicts.
#[test]
fn t082_wire_form() {
    let mut out = Rows::new();
    let old: MountTable =
        serde_json::from_str(r#"{"gitRoot":"C:\\Program Files\\Git"}"#).expect("old table reads");
    if old != MountTable::shipped(GIT_ROOT) {
        out.fail(format!("a table without the new fields reads as {old:?}"));
    }
    let contexts = [
        ("CTX0", ctx0(), "cat /c/w/repo/src/main.rs"),
        ("CTX-CYG", ctx_cyg(), "cat /mnt/c/w/repo/x"),
        ("CTX-NOFSTAB", ctx_nofstab(), "cat /c/x"),
        ("CTX-EXTRA", ctx_extra(), "cat /opt"),
        ("CTX-ROOTMNT", ctx_mounts(true, &["/"]), "cat /usr/bin/x"),
        ("CTX-UNREAD", ctx_unread(), "cat /c/w/repo/src/main.rs"),
        ("CTX0 (g)", ctx0(), "cat /c/../d/elsewhere/a.txt"),
    ];
    for (name, ctx, cmd) in contexts {
        let text = serde_json::to_string(&ctx).expect("context serialises");
        let back: Context = serde_json::from_str(&text).expect("context reads back");
        if back != ctx {
            out.fail(format!("{name}: round trip changed the context: {text}"));
            continue;
        }
        let rules = mnt_rules();
        let before = T::new()
            .fs(fs_mnt())
            .ctx(ctx)
            .rules(rules.clone())
            .bash(cmd);
        let after = T::new().fs(fs_mnt()).ctx(back).rules(rules).bash(cmd);
        if before != after {
            out.fail(format!("{name}: {cmd} differs after the round trip"));
        }
    }
    out.done();
}
