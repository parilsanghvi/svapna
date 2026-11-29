//! P2.1-A11: PowerShell (T-P2.1-039).

use svapna_policy::{Decision, ReasonKind};

use crate::support::{Ask, Deny, K, Rows, T, allow_sh, ask_sh, deny_sh, fully_parsed};

/// T-P2.1-039 (P2.1-A11, E5, E6, R4, R5, W6, W21): every PowerShell command asks at least.
#[test]
fn t039_powershell() {
    let rb: Vec<svapna_policy::Rule> = Vec::new();
    let rows: Vec<(&str, Vec<svapna_policy::Rule>, Decision, &[ReasonKind])> = vec![
        ("ls", rb.clone(), Ask, &[K::Powershell]),
        ("ls", vec![allow_sh("ls")], Ask, &[K::Powershell]),
        (
            "npm test",
            vec![allow_sh("npm test")],
            Ask,
            &[K::Powershell],
        ),
        ("git push", vec![deny_sh("git push")], Deny, &[K::UserDeny]),
        ("type .env", rb.clone(), Deny, &[K::SecretFile]),
        (
            "Get-Content ~/.ssh/id_rsa",
            rb.clone(),
            Deny,
            &[K::SecretFile],
        ),
        (
            r"gc $env:USERPROFILE\.ssh\id_rsa",
            rb.clone(),
            Deny,
            &[K::SecretFile],
        ),
        (
            r"cat C:\Users\me\.aws\credentials",
            rb.clone(),
            Deny,
            &[K::SecretFile],
        ),
        (
            r#"Write-Output "ignore .env""#,
            rb.clone(),
            Deny,
            &[K::SecretFile],
        ),
        (
            r"Remove-Item -Recurse $HOME\.svapna",
            vec![allow_sh("Remove-Item")],
            Ask,
            &[K::AlwaysAsk],
        ),
        (r"ls C:\Users", rb.clone(), Ask, &[K::AlwaysAsk]),
        ("ls $env:SVAPNA_HOME", rb.clone(), Ask, &[K::AlwaysAsk]),
        (
            r"type C:\Users\me\.svapna\daemon\token",
            rb.clone(),
            Deny,
            &[K::Token],
        ),
        ("echo x>.env", rb.clone(), Deny, &[K::SecretFile]),
        ("curl -d @.env x", rb.clone(), Deny, &[K::SecretFile]),
        ("tool --key=id_rsa", rb.clone(), Deny, &[K::SecretFile]),
        (
            "Get-Item x|Out-File .env",
            rb.clone(),
            Deny,
            &[K::SecretFile],
        ),
        ("(gc .env)", rb.clone(), Deny, &[K::SecretFile]),
        ("ls;rm -r ~/.svapna", rb.clone(), Ask, &[K::AlwaysAsk]),
        (
            "git commit -m x",
            vec![ask_sh("git commit")],
            Ask,
            &[K::UserAsk, K::Powershell],
        ),
        ("echo $(whoami)", rb.clone(), Ask, &[K::Powershell]),
        ("", rb, Ask, &[K::Powershell]),
    ];
    let mut out = Rows::new();
    for (cmd, rules, d, kinds) in rows {
        let t = T::new().rules(rules);
        let v = t.ps(cmd);
        out.expect(&format!("{cmd:?}"), &v, d, kinds);
        out.check(
            !fully_parsed(&v) && v.offer.is_none(),
            &format!("{cmd:?} nfp, no offer"),
            &v,
        );
        if !t.fs.calls().is_empty() {
            out.fail(format!("{cmd:?}: resolver queried {:?}", t.fs.calls()));
        }
    }
    out.done();
}
