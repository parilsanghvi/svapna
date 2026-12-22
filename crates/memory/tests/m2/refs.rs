//! The form of code refs (T-M2-55 to 60).

use svapna_memory::{CodeRef, MemoryError, MemoryPath, NodeFile};
use svapna_policy::is_secret_path;

use crate::build::*;
use crate::judge::*;
use crate::nodes::{ROOT_PROJECT, Rng, with_line};
use crate::valid::*;

const NONE: [&str; 0] = [];
const A2_AT: &str = "PA/nodes/aaaaaaa2";

fn having(refs: Vec<CodeRef>) -> Files {
    base().with(|t| t.edit(A2_AT, |node| node.code_refs = refs))
}

#[test]
fn t55_where_code_refs_may_be() {
    let user = |at: &str| {
        base().with(|t| {
            t.add(
                at,
                NodeFile {
                    code_refs: vec![code_ref("src/a.ts")],
                    ..n("With")
                },
            );
        })
    };
    let want = ["user/nodes/vvvvvvv2 codeRefOnUserNode"];
    assert_eq!(found(&user("user/nodes/vvvvvvv2")), want);
    let want = ["user/bench/hhhhhhh3 codeRefOnUserNode"];
    assert_eq!(found(&user("user/bench/hhhhhhh3")), want);
    assert_valid(&having(vec![code_ref("src/a.ts")]));
    let line = format!("codeRefs = [{{ path = \"src/a.ts\", commit = \"{COMMIT}\" }}]\n");
    let root = with_line(ROOT_PROJECT, "codeRefs", &line);
    let refused = NodeFile::parse(&MemoryPath::root(scope_of("PA")), root.as_bytes());
    assert!(
        matches!(refused, Err(MemoryError::NotCanonical { .. })),
        "{refused:?}"
    );
}

/// CR2's form, read by the test.
fn path_is_good(path: &str) -> bool {
    let mut parts = path.split('/');
    let bad_part = |part: &str| {
        part.is_empty() || part == "." || part == ".." || part.eq_ignore_ascii_case(".git")
    };
    !parts.any(bad_part) && !path.chars().any(|c| c == '\\' || c == ':')
}

#[test]
fn t56_paths() {
    for path in [
        "",
        "/a",
        "a/",
        "a//b",
        ".",
        "..",
        "./a",
        "a/./b",
        "a/../b",
        "../a",
        "a/..",
        ".git",
        ".git/config",
        ".GIT/config",
        "a/.Git/hooks/x",
        "a\\b",
        "\\\\server\\share\\x",
        "//server/share",
        "C:/x",
        "C:x",
        "a:b",
        "\\\\?\\C:\\x",
        ":(top)a",
        ":!a",
        "a.ts::$DATA",
    ] {
        let want = [format!("{A2_AT} badRefPath path #0")];
        assert_eq!(found(&having(vec![code_ref(path)])), want, "{path:?}");
        assert!(!path_is_good(path));
    }
    for path in [
        "a",
        ".github/x.yml",
        "..a/b",
        "a..b",
        ".gitignore",
        "a/.gitmodules",
        "-x.ts",
        "--output=x",
        "*",
        "app/[id]/route.ts",
        "(group)/page.ts",
        "a b.ts",
        "\u{65E5}\u{672C}/\u{8A9E}.ts",
        "NUL",
    ] {
        assert_eq!(found(&having(vec![code_ref(path)])), NONE, "{path:?}");
        assert!(path_is_good(path));
    }
}

#[test]
fn t56_random_paths() {
    let from = [
        "a", ".", "..", "/", "\\", ":", ".git", ".GIT", "git", "\u{E9}", " ", "-", "/", "a", "/",
    ];
    let mut rng = Rng::new(0x5601);
    let (mut good, mut bad) = (0, 0);
    for case in 0..1_000 {
        let path = rng.list(5, |rng| *rng.pick(&from)).concat();
        let t = s_min().with(|t| {
            t.edit("PA/nodes/k3m9q2xa", |node| {
                node.code_refs = vec![code_ref(&path)];
            });
        });
        let want: &[&str] = if path_is_good(&path) {
            good += 1;
            &[]
        } else {
            bad += 1;
            &["PA/nodes/k3m9q2xa badRefPath path #0"]
        };
        assert_eq!(found(&t), want, "case {case}: {path:?}");
    }
    assert!(good > 100 && bad > 100, "{good} {bad}");
}

#[test]
fn t57_commits() {
    let hex = |count: usize| "0123456789abcdef".repeat(5)[..count].to_owned();
    let with = |commit: String| {
        having(vec![CodeRef {
            commit,
            ..code_ref("src/a.ts")
        }])
    };
    let mut refused: Vec<String> = [12, 39, 41, 63, 65].map(hex).into();
    refused.extend([
        hex(40).to_uppercase(),
        hex(40).replace('f', "g"),
        "HEAD".to_owned(),
        "main".to_owned(),
        "--all".to_owned(),
        format!("-{}", hex(39)),
        format!("{}^", hex(40)),
        format!("{}^", hex(39)),
    ]);
    for commit in refused {
        let want = [format!("{A2_AT} badRefCommit commit #0")];
        assert_eq!(found(&with(commit.clone())), want, "{commit}");
    }
    for count in [40, 64] {
        assert_valid(&with(hex(count)));
    }
}

#[test]
fn t57_branches() {
    let with = |branch: Option<&str>| {
        having(vec![CodeRef {
            branch: branch.map(str::to_owned),
            ..code_ref("src/a.ts")
        }])
    };
    let bad = format!("{A2_AT} badRefBranch branch #0");
    for branch in [
        "",
        "a//b",
        "/a",
        "a/",
        ".a",
        "a/.b",
        "a.lock",
        "a.lock/b",
        "a..b",
        "a@{1}",
        "@{u}",
        "a b",
        "a\u{A0}b",
        "a\u{3000}b",
        "a~b",
        "a^b",
        "a:b",
        "a?b",
        "a*b",
        "a[b",
        "a\\b",
        "a.",
        "@",
        "-x",
        "--exec=x",
    ] {
        assert_eq!(
            found(&with(Some(branch))),
            std::slice::from_ref(&bad),
            "{branch:?}"
        );
    }
    for (branch, code) in [("a\u{1}b", "0001"), ("a\u{7F}b", "007F")] {
        let text = format!("{A2_AT} badCharacter branch #0 U+{code}@1");
        assert_eq!(found(&with(Some(branch))), [text, bad.clone()]);
    }
    for branch in [
        "main",
        "feat/x",
        "a.b",
        "a@b",
        "x-",
        "feat/-x",
        "a.locked",
        "\u{6A5F}\u{80FD}/\u{4E00}",
    ] {
        assert_eq!(found(&with(Some(branch))), NONE, "{branch}");
    }
    assert_valid(&with(None));
}

#[test]
fn t58_no_duplicate_refs() {
    let whole = named_ref("src/a.ts", "run", "main");
    let twice = having(vec![whole.clone(), whole.clone()]);
    assert_eq!(found(&twice), [format!("{A2_AT} duplicateRef #1")]);
    for other in [
        CodeRef {
            symbol: None,
            ..whole.clone()
        },
        CodeRef {
            branch: Some("next".to_owned()),
            ..whole.clone()
        },
        CodeRef {
            branch: None,
            ..whole.clone()
        },
        CodeRef {
            commit: "ab".repeat(20),
            ..whole.clone()
        },
        CodeRef {
            path: "src/A.ts".to_owned(),
            ..whole.clone()
        },
    ] {
        assert_valid(&having(vec![whole.clone(), other]));
    }
    let on_two = having(vec![whole.clone()]).with(|t| {
        t.edit("PA/nodes/aaaaaaa1", |node| node.code_refs = vec![whole]);
    });
    assert_valid(&on_two);
}

#[test]
fn t59_new_refs_to_secret_files() {
    let clean = base();
    for path in [
        ".env",
        "config/.ENV.local",
        "deploy/id_rsa.bak",
        ".aws/config",
    ] {
        let next = having(vec![code_ref("src/a.ts"), code_ref(path)]);
        let got = check(&next, Some(&clean), &[]);
        assert_eq!(briefs(&got), [format!("{A2_AT} secretRefPath path #1")]);
        assert!(!format!("{got:?}").contains(path), "{got:?}");
        assert_eq!(found(&next), NONE, "{path} with no base");
    }
    let next = having(vec![code_ref("src/environment.ts")]);
    assert_eq!(against(&clean, &next), NONE);

    let stored = having(vec![code_ref(".env")]);
    let edited = stored.with(|t| {
        t.edit(A2_AT, |node| {
            node.title.push('x');
            node.code_refs.insert(0, code_ref("src/a.ts"));
        });
    });
    assert_eq!(against(&stored, &edited), NONE);
    let again = stored.with(|t| {
        t.edit(A2_AT, |node| node.code_refs[0].commit = "ab".repeat(20));
    });
    let want = [format!("{A2_AT} secretRefPath path #0")];
    assert_eq!(against(&stored, &again), want);
    let restored = clean.with(|t| {
        t.gone("PA/tombstones/ggggggg1");
        let code_refs = vec![code_ref(".env")];
        t.add(
            "PA/nodes/ggggggg1",
            NodeFile {
                code_refs,
                ..n("Back")
            },
        );
        t.join("PA/root", opens([GA]));
    });
    let want = ["PA/nodes/ggggggg1 secretRefPath path #0"];
    assert_eq!(against(&clean, &restored), want);
    let from_bench = clean.with(|t| {
        t.edit("PA/bench/hhhhhhh1", |node| {
            node.code_refs = vec![code_ref(".env")];
        });
    });
    let promoted = from_bench.with(|t| {
        let node = t.node("PA/bench/hhhhhhh1");
        t.gone("PA/bench/hhhhhhh1");
        t.add("PA/nodes/hhhhhhh1", node);
        t.join("PA/root", opens([HA]));
    });
    assert_eq!(against(&from_bench, &promoted), NONE);
}

#[test]
fn t60_the_policys_secret_names() {
    let names = [
        ".env",
        ".env.local",
        ".envrc",
        ".npmrc",
        ".pypirc",
        ".netrc",
        "_netrc",
        ".git-credentials",
        "a.pem",
        "a.key",
        "a.pfx",
        "a.p12",
        "a.ppk",
        "a.kdbx",
        "a.keystore",
        "id_rsa",
        "id_rsa.bak",
        "id_ed25519",
        "id_ecdsa",
        "credentials.json",
        "credentials-prod.json",
        ".ssh/config",
        ".aws/config",
        ".gnupg/a/b",
    ];
    let mixed = |name: &str| -> String {
        let turn = |(n, c): (usize, char)| {
            if n % 2 == 0 {
                c.to_ascii_uppercase()
            } else {
                c
            }
        };
        name.chars().enumerate().map(turn).collect()
    };
    for name in names {
        for name in [name.to_owned(), name.to_uppercase(), mixed(name)] {
            assert!(is_secret_path(&name), "{name}");
            assert!(is_secret_path(&format!("a/b/{name}")), "{name} below");
        }
    }
    for path in [
        "keys.pem/readme.md",
        ".env.",
        ".env ",
        "x/.ssh/known_hosts",
        ".gnupg/a/b",
    ] {
        assert!(is_secret_path(path), "{path:?}");
    }
    for path in [
        "env",
        "my.env.ts",
        "pem",
        "a.pem.txt",
        "ssh/config",
        "credentials.ts",
        "src/credentials/a.json",
        "id_rs",
    ] {
        assert!(!is_secret_path(path), "{path:?}");
    }
}
