//! Files that can't be used (C8, P4): T-O1-09, 21 to 25, 28 and 29.

use std::time::{Duration, Instant};

use svapna_protocol::{ConfigProblemKind as K, ProjectConfig, ProjectConfigState as S};

use crate::h::*;

/// T-O1-09 (C3, C8, P4): `v` must be the integer 1; a file with no keys is `version`, not `empty`.
#[test]
fn t09_version() {
    let b = B::new("t09");
    for text in [
        "gateRetries = 2\n",
        "v = 2\n",
        "v = 0\n",
        "v = -1\n",
        "v = \"1\"\n",
        "v = 1.0\n",
        "v = true\n",
        "v = [1]\n",
        "# only a comment\n",
        "\n",
    ] {
        let got = b.parse(text).expect_err(text);
        assert_eq!(got, problem(K::Version, None), "{text:?}");
    }
}

/// T-O1-21 (P4, Z10, Z18): the first problem named, over contents.
#[test]
fn t21_problem_order() {
    let b = B::new("t21");
    let big = vec![0xff_u8; MIB + 1];
    let got = b.parse(&big).expect_err("too large");
    assert_eq!(got, problem(K::TooLarge, None));
    for (bytes, kind) in [
        (&b"\xffv = = 1"[..], K::NotUtf8),
        (&b"\xef\xbb\xbf"[..], K::Empty),
        (&b"v = 2\nx = = 1\n"[..], K::Syntax),
        (&b"v = 2\ngateRetries = 11\n"[..], K::Version),
    ] {
        assert_eq!(b.parse(bytes).expect_err("row"), problem(kind, None));
    }
    let checks = |list: &str, rows: &[&str]| -> String {
        rows.iter().map(|r| format!("[[{list}]]\n{r}\n")).collect()
    };
    let ok = |n: usize| format!("name = \"n{n}\"\ncommand = \"c\"");
    let long = format!("command = \"{}\"", "x".repeat(501));
    let many: Vec<String> = (0..21)
        .map(|i| match i {
            2 => format!("name = \"n2\"\n{long}"),
            _ => ok(i),
        })
        .collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let rows: Vec<(String, &str)> = vec![
        (
            "gateRetries = 11\nreviewMinimum = 5\n".to_owned(),
            "gateRetries",
        ),
        (
            format!("reviewMinimum = 5\n{}", checks("test", &["name = \"a\""])),
            "test[0].command",
        ),
        (
            "testFiles = [\"\"]\ncriteria = \"a\\rb\"\n".to_owned(),
            "criteria",
        ),
        (checks("test", &many), "test"),
        (
            checks(
                "test",
                &[
                    "name = \"a\"\ncommand = \"c\"\ntimeoutMinutes = 0",
                    "name = \"\"\ncommand = \"c\"",
                ],
            ),
            "test[0].timeoutMinutes",
        ),
        (
            checks("test", &[&format!("folder = \"..\"\nname = \"a\"\n{long}")]),
            "test[0].command",
        ),
        (
            checks(
                "test",
                &[
                    "name = \"a\"\ncommand = \"c\"",
                    "name = \"b\"\ncommand = \"c\"",
                    "name = \"a\"\ncommand = \"c\"\ntimeoutMinutes = 0",
                ],
            ),
            "test[2].name",
        ),
        (
            format!(
                "{}{}",
                checks("constraint", &["name = \"\"\ncommand = \"c\""]),
                checks(
                    "test",
                    &[
                        &ok(0),
                        &ok(1),
                        &ok(2),
                        &format!("{}\nfolder = \"..\"", ok(3))
                    ]
                )
            ),
            "test[3].folder",
        ),
    ];
    for (text, field) in rows {
        let got = b.parse(format!("v = 1\n{text}")).expect_err(&text);
        assert_eq!(got, problem(K::InvalidValue, Some(field)), "{text}");
    }
}

/// T-O1-22 (C8, H1, Z10): exactly 1 MiB reads; one byte more, 64 MiB and a sparse 4 GiB are `tooLarge` with no hash.
#[test]
fn t22_size_cap() {
    let b = B::new("t22");
    let text = padded(FULL, MIB);
    assert_eq!(b.reads(&text), full());
    assert_eq!(b.get().status.hash, Some(sha(text.as_bytes())));
    let too_large = || {
        let got = b.get();
        assert_eq!(got.status.problem, Some(problem(K::TooLarge, None)));
        assert_eq!(got.status.state, S::Unreadable);
        assert_eq!(got.status.hash, None);
        assert!(got.status.exists);
        assert_eq!(got.config, None);
    };
    b.put(padded(FULL, MIB + 1));
    too_large();
    b.put(vec![b'#'; 64 * MIB]);
    too_large();
    b.put("v = 1\n");
    let out = std::process::Command::new(r"C:\Windows\System32\fsutil.exe")
        .args(["sparse", "setflag"])
        .arg(b.cfg())
        .output()
        .expect("fsutil");
    if !out.status.success() {
        println!("SKIPPED t22's 4 GiB row: this volume has no sparse files");
        return;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .open(b.cfg())
        .and_then(|f| f.set_len(4 << 30))
        .expect("4 GiB");
    too_large();
}

/// T-O1-23, 29 (C8, P4, H1): not UTF-8, empty and bad TOML, each with the hash of its bytes.
#[test]
fn t23_bytes_and_syntax() {
    let b = B::new("t23");
    let mut in_comment = FULL.as_bytes().to_vec();
    let at = FULL.find('#').expect("a comment");
    in_comment.insert(at + 1, 0xff);
    let utf16: Vec<u8> = std::iter::once(0xfeff_u16)
        .chain(FULL.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    let rows: Vec<(Vec<u8>, K)> = vec![
        (in_comment, K::NotUtf8),
        (utf16, K::NotUtf8),
        (b"v = 1\n# \xc0\xaf\n".to_vec(), K::NotUtf8),
        (b"v = 1\n# \xed\xa0\x80\n".to_vec(), K::NotUtf8),
        (Vec::new(), K::Empty),
        (b"\xef\xbb\xbf".to_vec(), K::Empty),
        (b"v = 1\ncriteria = \"x".to_vec(), K::Syntax),
        (b"v = 1\nv = 1".to_vec(), K::Syntax),
        (
            b"v = 1\n[[test]]\nname = \"a\"\nname = \"b\"\ncommand = \"c\"\n".to_vec(),
            K::Syntax,
        ),
        (b"v = 1\ntest = []\n[[test]]\n".to_vec(), K::Syntax),
    ];
    for (bytes, kind) in rows {
        assert_eq!(b.parse(&bytes).expect_err("row"), problem(kind, None));
        assert_eq!(b.get().status.hash, Some(sha(&bytes)), "{kind:?}");
    }
}

/// T-O1-24, 21 (C8, H1, H3, P1.2 R6, Z10): a lock let go within 2 s reads; a longer one is `locked` before anything about the content, told once, and the next read recovers.
#[test]
fn t24_locked() {
    let b = B::acked("t24", FULL);
    let held = hold(&b.cfg(), 0);
    std::thread::scope(|s| {
        s.spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            drop(held);
        });
        let got = b.get();
        assert_eq!(got.status.state, S::Ok);
        assert_eq!(got.status.hash, Some(sha(FULL.as_bytes())));
    });
    assert_eq!(b.told(), []);
    let held = hold(&b.cfg(), 0);
    let start = Instant::now();
    let got = b.get();
    let took = start.elapsed();
    assert!(
        took >= Duration::from_millis(1900) && took < Duration::from_secs(20),
        "{took:?}"
    );
    assert_eq!(got.status.problem, Some(problem(K::Locked, None)));
    assert_eq!(got.status.hash, None);
    assert!(got.status.exists);
    assert_eq!(got.config, None);
    assert_eq!(b.told().len(), 1);
    drop(held);
    let view = b.view();
    assert_eq!(view.state, S::Ok);
    assert_eq!(view.hash, Some(sha(FULL.as_bytes())));
    assert_eq!(b.told().len(), 1);
    b.put(vec![b'x'; 2 * MIB]);
    let held = hold(&b.cfg(), 0);
    let got = b.get().status.problem;
    assert_eq!(
        got,
        Some(problem(K::Locked, None)),
        "a lock comes before the size"
    );
    drop(held);
}

/// T-O1-25, 21 (C8, P4, Z10): a directory at the path and a denied read are `io` and exist; taking the directory away is "no file".
#[test]
fn t25_io_errors() {
    for recorded in [false, true] {
        let b = if recorded {
            let b = B::acked("t25r", SMALL);
            b.remove();
            b
        } else {
            B::new("t25")
        };
        std::fs::create_dir(b.cfg()).expect("a folder in the file's place");
        let got = b.get();
        assert_eq!(got.status.problem, Some(problem(K::Io, None)));
        assert_eq!(got.status.hash, None);
        assert!(got.status.exists, "something is at the path");
        assert_eq!(got.config, None);
        std::fs::remove_dir(b.cfg()).expect("remove the folder");
        let view = b.view();
        assert!(!view.exists);
        assert_eq!(view.hash, None);
        let want = if recorded { S::ChangedOutside } else { S::Ok };
        assert_eq!(view.state, want);
    }
    let b = B::acked("t25d", FULL);
    let deny = Deny::new(&b.cfg(), &["(RD)"]);
    let got = b.get();
    assert_eq!(got.status.problem, Some(problem(K::Io, None)));
    assert!(got.status.exists);
    assert_eq!((got.status.hash, got.config), (None, None));
    drop(deny);
    assert_eq!(b.view().state, S::Ok);
}

/// T-O1-28, 29 (C8, N2, H5, H1): an unusable file gives no current values, and the recorded ones stay as they were.
#[test]
fn t28_never_falls_back() {
    for recorded in [false, true] {
        let b = if recorded {
            B::acked("t28r", SMALL)
        } else {
            B::new("t28")
        };
        let acknowledged = recorded.then(small);
        for (bytes, hashed) in [
            (b"v = 2\n".to_vec(), true),
            (b"v = 1\ngateRetries = \"2\"\n".to_vec(), true),
            (b"v = 1\ngateRetries = 11\n".to_vec(), true),
            (b"v = 1\ncriteria = \"x".to_vec(), true),
            (b"\xff".to_vec(), true),
            (Vec::new(), true),
            (vec![b'#'; MIB + 1], false),
        ] {
            b.put(&bytes);
            let view = b.view();
            assert_eq!(view.state, S::Unreadable);
            assert!(view.exists);
            assert_eq!(view.hash, hashed.then(|| sha(&bytes)));
            assert_eq!(view.current, None);
            assert_eq!(view.acknowledged, acknowledged);
            assert_ne!(view.acknowledged, Some(ProjectConfig::default()));
            assert_eq!(b.get().config, None);
        }
    }
}
