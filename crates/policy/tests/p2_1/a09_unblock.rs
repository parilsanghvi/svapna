//! P2.1-A9: unblocking a secret file (T-P2.1-032 to 034).

use svapna_policy::Mode;

use crate::support::{
    Allow, Deny, K, Rows, T, allow_read, allow_sh, allow_write, ask_read, deny_read, h, has_rule, w,
};

/// T-P2.1-032 (P2.1-A9, E1 step 2, R2, W5, W22): a literal anchored allow rule unblocks exactly one file.
#[test]
fn t032_literal_rule_unblocks_one_file() {
    let rule = allow_read("/.env.local");
    let t = T::new().rules(vec![rule.clone()]);
    let mut out = Rows::new();
    for p in [w(".env.local"), w(".ENV.LOCAL"), w(".env.local.")] {
        let v = t.read(&p);
        out.check(
            v.decision == Allow && has_rule(&v, K::UserAllow, &rule.id),
            &format!("read {p}"),
            &v,
        );
    }
    for p in [
        w(r"sub\.env.local"),
        w(".env"),
        r"D:\other\.env.local".to_owned(),
    ] {
        let v = t.read(&p);
        out.expect(&format!("read {p}"), &v, Deny, &[K::SecretFile]);
    }
    for mode in [Mode::Ask, Mode::AcceptEdits] {
        let v = T::new()
            .rules(vec![rule.clone()])
            .mode(mode)
            .write(&w(".env.local"));
        out.expect(
            &format!("write .env.local ({mode:?})"),
            &v,
            Deny,
            &[K::SecretFile],
        );
    }
    let v = t.bash("cat .env.local");
    out.expect("cat .env.local", &v, Deny, &[K::SecretFile]);
    let v = T::new()
        .rules(vec![rule.clone(), allow_sh("cat")])
        .bash("cat .env.local");
    out.expect("cat .env.local with allow cat", &v, Deny, &[K::SecretFile]);
    let v = T::new().rules(vec![allow_write("/.env")]).write(&w(".env"));
    out.expect("allow write /.env", &v, Allow, &[K::UserAllow]);
    let tl = T::new().rules(vec![allow_read("~/.ssh/config")]);
    let v = tl.read(r"C:\Users\me\.ssh\config");
    out.expect(
        "allow read ~/.ssh/config (W22: anchored)",
        &v,
        Allow,
        &[K::UserAllow],
    );
    let v = tl.read(r"C:\Users\me\.ssh\id_rsa");
    out.expect("id_rsa stays denied", &v, Deny, &[K::SecretFile]);
    let v = T::new()
        .rules(vec![allow_read("C:/Users/me/.aws/credentials")])
        .read(r"C:\Users\me\.aws\credentials");
    out.expect("absolute literal rule", &v, Allow, &[K::UserAllow]);
    let tu = T::new().rules(vec![allow_read(".env.local")]);
    for p in [
        w(".env.local"),
        w(r"sub\.env.local"),
        r"D:\other\.env.local".to_owned(),
    ] {
        let v = tu.read(&p);
        out.expect(
            &format!("unanchored rule, read {p} (W5)"),
            &v,
            Deny,
            &[K::SecretFile],
        );
    }
    out.done();
}

/// T-P2.1-033 (P2.1-A9, E1 step 2, W5): a glob allow rule unblocks nothing; bracket escapes count as literal.
#[test]
fn t033_glob_rule_unblocks_nothing() {
    let mut out = Rows::new();
    let rows = [
        ("*.env", w(".env")),
        ("**/.env.local", w(".env.local")),
        ("/.env*", w(".env.local")),
        ("/.env.[lm]ocal", w(".env.local")),
        ("/.env.loca?", w(".env.local")),
    ];
    for (glob, p) in rows {
        let v = T::new().rules(vec![allow_read(glob)]).read(&p);
        out.expect(
            &format!("allow read {glob}, read {p}"),
            &v,
            Deny,
            &[K::SecretFile],
        );
    }
    let v = T::new().rules(vec![allow_write("**")]).write(&w(".env"));
    out.expect("allow write **", &v, Deny, &[K::SecretFile]);
    let v = T::new()
        .rules(vec![allow_read("/a[[]1].pem")])
        .read(&w("a[1].pem"));
    out.expect("allow read /a[[]1].pem", &v, Allow, &[K::UserAllow]);
    let class = T::new().rules(vec![allow_read("/a[12].pem")]);
    for p in [w("a[1].pem"), w("a1.pem")] {
        let v = class.read(&p);
        out.expect(
            &format!("allow read /a[12].pem, read {p}"),
            &v,
            Deny,
            &[K::SecretFile],
        );
    }
    out.done();
}

/// T-P2.1-034 (P2.1-A9, R5, E1 step 1, N3): never-unblocked rules stay blocked.
#[test]
fn t034_never_unblocked() {
    let mut out = Rows::new();
    let v = T::new()
        .rules(vec![allow_read("C:/Users/me/.svapna/daemon/token")])
        .read(&h(r"daemon\token"));
    out.expect("token read", &v, Deny, &[K::Token]);
    let v = T::new()
        .rules(vec![allow_read("C:/Users/me/.svapna/config.toml")])
        .read(&h("config.toml"));
    out.expect("svapna home read", &v, Deny, &[K::SvapnaHome]);
    for mode in [Mode::Ask, Mode::AcceptEdits] {
        let v = T::new()
            .rules(vec![allow_write("/.git/config")])
            .mode(mode)
            .write(&w(r".git\config"));
        out.expect(&format!(".git write ({mode:?})"), &v, Deny, &[K::GitFolder]);
    }
    let v = T::new()
        .rules(vec![allow_read("/hl.txt")])
        .read(&w("hl.txt"));
    out.expect("hard link read", &v, Deny, &[K::HardLink]);
    let v = T::new()
        .rules(vec![allow_write("C:/Users/me/.svapna/daemon/token")])
        .write(&h(r"daemon\token"));
    out.expect("token write", &v, Deny, &[K::Token]);
    let v = T::new()
        .rules(vec![allow_read("/net/x")])
        .read(&w(r"net\x"));
    out.expect("remote link read", &v, Deny, &[K::RefusedPath]);
    let both = T::new().rules(vec![allow_read("/.env.local"), deny_read("/.env.local")]);
    let v = both.read(&w(".env.local"));
    out.expect("allow plus deny of the same file", &v, Deny, &[K::UserDeny]);
    let asked = T::new().rules(vec![allow_read("/.env.local"), ask_read("/.env.local")]);
    let v = asked.read(&w(".env.local"));
    out.expect(
        "allow plus ask of the same file",
        &v,
        svapna_policy::Decision::Ask,
        &[K::UserAsk],
    );
    out.done();
}
