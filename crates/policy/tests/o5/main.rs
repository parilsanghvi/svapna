#[path = "../p2_1/support.rs"]
#[expect(
    dead_code,
    unused_imports,
    reason = "the secret helper's cases use a small part of the P2.1 harness"
)]
mod support;

use svapna_policy::{ReasonKind, is_secret_path};

use crate::support::{Fs, T, has, w};

#[test]
fn t43_secret_helper_rows() {
    let secret = [
        ".env",
        ".ENV",
        ".env.production",
        ".envrc",
        "a/b/server.PEM",
        "id_ed25519.pub",
        "x.kdbx",
        ".npmrc",
        "_netrc",
        "credentials.json",
        "credentialsX.json",
        "k.keystore",
        ".ssh/known_hosts",
        "home/.aws/config",
        ".gnupg/x",
        ".env.",
        ".env ",
        ".env.local",
        "keys/server.pem",
        "deploy/.ssh/config",
        "Config/.ENV.",
        "credentials-prod.json",
        ".git-credentials",
        "a/.AWS/x.txt",
        "a\\b\\.env",
    ];
    for path in secret {
        assert!(is_secret_path(path), "{path:?} is secret");
    }
    let plain = [
        "src/env.rs",
        "env",
        "pem",
        "x.pem.txt",
        "keystore.md",
        "ssh/config",
        "docs/pem-format.md",
        "environment.txt",
    ];
    for path in plain {
        assert!(!is_secret_path(path), "{path:?} is not secret");
    }
}

#[test]
fn t43_every_rule_against_every_component() {
    for path in [
        "x.pem/readme.md",
        ".env/config.txt",
        "id_rsa/notes.md",
        "x.kdbx/a.txt",
    ] {
        assert!(is_secret_path(path), "{path:?}");
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn index(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).unwrap_or(1)).unwrap_or(0)
    }
}

fn component(rng: &mut Rng) -> String {
    let names = [
        ".env",
        ".env.local",
        ".envrc",
        ".npmrc",
        ".pypirc",
        ".netrc",
        "_netrc",
        ".git-credentials",
        ".ssh",
        ".aws",
        ".gnupg",
        "server.pem",
        "a.key",
        "b.pfx",
        "c.p12",
        "d.ppk",
        "e.kdbx",
        "f.keystore",
        "id_rsa",
        "id_ed25519.pub",
        "id_ecdsa",
        "credentials.json",
        "credentials-prod.json",
        "env",
        "envy",
        "pem",
        "x.pem.txt",
        "keys",
        "keystore.md",
        "ssh",
        "aws",
        "credentials.yaml",
        "src",
        "main.rs",
        "notes.md",
        "id-rsa",
        ".environment",
        "p12",
    ];
    let mut name = names[rng.index(names.len())].to_owned();
    if rng.index(3) == 0 {
        name = name
            .chars()
            .map(|c| {
                if rng.index(2) == 0 {
                    c.to_ascii_uppercase()
                } else {
                    c
                }
            })
            .collect();
    }
    match rng.index(6) {
        0 => name.push('.'),
        1 => name.push(' '),
        2 => name.push_str(". "),
        _ => {}
    }
    name
}

#[test]
fn t43_helper_agrees_with_the_engine() {
    let cases = std::env::var("SVAPNA_PROPERTY_CASES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2_000);
    let mut rng = Rng(0x0543_5ec7_e7f1_1e55);
    let t = T::new().fs(Fs::empty().folder(&w("")));
    for case in 0..cases {
        let depth = 1 + rng.index(3);
        let parts: Vec<String> = (0..depth).map(|_| component(&mut rng)).collect();
        let path = parts.join("/");
        let engine = has(
            &t.read(&w(&path.replace('/', "\\"))),
            ReasonKind::SecretFile,
        );
        assert_eq!(is_secret_path(&path), engine, "case {case}: {path:?}");
    }
}
