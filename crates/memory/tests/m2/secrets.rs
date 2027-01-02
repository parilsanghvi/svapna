//! Redaction values and private keys (T-M2-47 to 54).

use svapna_memory::{CheckHook, CodeRef, MemoryChecker, NodeFile, Tombstone, WriteInputs};

use crate::build::*;
use crate::h::{hash_of, log_lines};
use crate::judge::*;
use crate::nodes::{PA, Rng};
use crate::oracle::pad;
use crate::sizes::{FIELDS, holding, place};
use crate::valid::*;

const NONE: [&str; 0] = [];

/// Synthetic values; none is a key of anything.
pub const RV1: &str = "synthValue0123456789abCD";
const RV2: &str = "ab\"cd\\ef-synthetic2xy";
const RV3: &str = "synthetic line one\r\nsynthetic line two";
pub const RV4: &str = "\u{5408}\u{6210}\u{3055}\u{308C}\u{305F}\u{5024}\u{3067}\u{3059}\u{3001}\u{9375}\u{306A}\u{3057}";
const RV5: &str = "5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e5e";
pub const RV6: &str = "0f1e2d3c-4b5a-4978-8a6b-5c4d3e2f1a0b";
pub const RV7: &str = "7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c7c";

pub fn all_values() -> [(&'static str, &'static str); 7] {
    [
        ("GITHUB_TOKEN", RV1),
        ("DB_PASSWORD", RV2),
        ("svapna key", RV3),
        ("API_KEY", RV4),
        ("DEPLOY_TOKEN", RV5),
        ("TENANT_TOKEN", RV6),
        ("CI_TOKEN", RV7),
    ]
}

/// An opening line of this kind; joined here, so no source file holds one.
pub fn key_line(kind: &str) -> String {
    let dashes = "-".repeat(5);
    format!("{dashes}BEGIN {kind}{dashes}")
}

fn with(tree: &Files, known: Values<'_>) -> Vec<String> {
    briefs(&check(tree, None, known))
}

const A2_AT: &str = "PA/nodes/aaaaaaa2";

fn a2(change: impl FnOnce(&mut NodeFile)) -> Files {
    base().with(|t| t.edit(A2_AT, change))
}

#[test]
fn t47_in_every_free_string() {
    let known = [("GITHUB_TOKEN", RV1)];
    for field in FIELDS {
        let t = holding(field, RV1.to_owned());
        let (at, named) = place(field);
        let want = [format!("{at} secret {named} GITHUB_TOKEN")];
        assert_eq!(with(&t, &known), want, "{field}");
        if field != "gone" {
            assert_eq!(briefs(&check(&t, Some(&base()), &known)), want, "{field}");
        }
        assert_eq!(found(&t), NONE, "{field}");
    }
    let rest = "y".repeat(900);
    for body in [
        format!("{RV1} {rest}\n"),
        format!("{rest} {RV1} {rest}\n"),
        format!("{rest} {RV1}\n"),
    ] {
        let want = [format!("{A2_AT} secret body GITHUB_TOKEN")];
        assert_eq!(with(&a2(|node| node.body = body), &known), want);
    }
    let benched = base().with(|t| {
        t.edit("PA/bench/hhhhhhh1", |node| {
            node.summary = format!("a {RV1}");
        });
    });
    let want = ["PA/bench/hhhhhhh1 secret summary GITHUB_TOKEN"];
    assert_eq!(with(&benched, &known), want);
    let held = a2(|node| node.body = format!("{RV1}\n"));
    let want = [format!("{A2_AT} secret body svapna key")];
    assert_eq!(with(&held, &[("svapna key", RV1)]), want);
}

#[test]
fn t47_in_every_hex_field() {
    let known = [("DEPLOY_TOKEN", RV5), ("CI_TOKEN", RV7)];
    let hash = a2(|node| {
        node.evidence = vec![evidence("PA", "seen")];
        node.evidence[0].hash = hash_of(RV5);
    });
    let commit = a2(|node| {
        node.code_refs = vec![CodeRef {
            commit: RV7.to_owned(),
            ..code_ref("src/a.ts")
        }];
    });
    let tomb = |change: fn(&mut Tombstone)| {
        base().with(|t| {
            let mut gone = Tombstone::for_node(&n("gone"), deleted());
            change(&mut gone);
            t.tomb("PA/tombstones/ggggggg1", gone);
        })
    };
    for (t, want) in [
        (hash, "PA/nodes/aaaaaaa2 secret hash #0 DEPLOY_TOKEN"),
        (commit, "PA/nodes/aaaaaaa2 secret commit #0 CI_TOKEN"),
        (
            tomb(|gone| gone.digest = hash_of(RV5)),
            "PA/tombstones/ggggggg1 secret digest DEPLOY_TOKEN",
        ),
        (
            tomb(|gone| gone.evidence = vec![hash_of(crate::nodes::H1), hash_of(RV5)]),
            "PA/tombstones/ggggggg1 secret evidence #1 DEPLOY_TOKEN",
        ),
    ] {
        assert_eq!(found(&t), NONE);
        assert_eq!(with(&t, &known), [want]);
    }
}

/// The user's second node with evidence of these projects.
pub fn seen_in(projects: &[&str]) -> Files {
    base().with(|t| {
        t.edit("user/nodes/vvvvvvv2", |node| {
            node.evidence = projects.iter().map(|p| evidence(p, "seen")).collect();
        });
    })
}

#[test]
fn t47_an_evidence_project() {
    let known = [("TENANT_TOKEN", RV6)];
    let user = seen_in(&[RV6]);
    let want = ["user/nodes/vvvvvvv2 secret project #0 TENANT_TOKEN"];
    assert_eq!(with(&user, &known), want);
    assert_eq!(with(&user, &[("GITHUB_TOKEN", RV1)]), NONE);
    let project = a2(|node| node.evidence = vec![evidence("PA", "a"), evidence(RV6, "b")]);
    let want = [
        "PA/nodes/aaaaaaa2 foreignEvidence #1",
        "PA/nodes/aaaaaaa2 secret project #1 TENANT_TOKEN",
    ];
    assert_eq!(with(&project, &known), want);
}

#[test]
fn t47_a_project_folders_id() {
    // The problem's own path holds PA's id here, so `check`'s leak assertion can't run.
    let raw = |t: &Files, name: &str, id: &str| {
        briefs(&MemoryChecker::new().check(&t.view(), None, &values(&[(name, id)]), None, None))
    };
    let seen = |at: &str| base().with(|t| t.edit(at, |n| n.evidence = vec![evidence("PA", "a")]));
    for at in [
        "PA/nodes/aaaaaaa2",
        "PA/bench/hhhhhhh1",
        "user/nodes/vvvvvvv2",
    ] {
        assert_eq!(raw(&seen(at), "TOKEN", PA), NONE, "{at}");
    }
    assert_eq!(raw(&seen_in(&["PC"]), "TOKEN", PC), NONE);

    let titled = seen("user/nodes/vvvvvvv2").with(|t| {
        t.edit("user/nodes/vvvvvvv2", |node| {
            node.title = format!("in {PA}");
        });
    });
    let want = ["user/nodes/vvvvvvv2 secret title TOKEN"];
    assert_eq!(raw(&titled, "TOKEN", PA), want);
    let beside = seen_in(&["PA", RV6]);
    let known = values(&[("TOKEN", PA), ("TENANT_TOKEN", RV6)]);
    let got = MemoryChecker::new().check(&beside.view(), None, &known, None, None);
    let want = ["user/nodes/vvvvvvv2 secret project #1 TENANT_TOKEN"];
    assert_eq!(briefs(&got), want);
}

#[test]
fn t48_what_matches() {
    let title = |text: &str| a2(|node| node.title = text.to_owned());
    let body = |text: &str| a2(|node| node.body = format!("{text}\n"));
    let lf = RV3.replace("\r\n", "\n");
    let rows = [
        (
            "quotes and a backslash in a title",
            title(&format!("x {RV2}")),
            RV2,
            "title",
        ),
        ("the same in a body", body(RV2), RV2, "body"),
        (
            "CRLF as LF in a body",
            body(&format!("a\n{lf}\nb")),
            RV3,
            "body",
        ),
        (
            "not ASCII",
            a2(|node| node.summary = format!("\u{3042}{RV4}")),
            RV4,
            "summary",
        ),
        ("inside a word", body(&format!("pre{RV1}post")), RV1, "body"),
        ("a common word", title("is protected"), "protected", "title"),
        ("two characters", title("a zq b"), "zq", "title"),
    ];
    for (what, t, value, field) in rows {
        let want = [format!("{A2_AT} secret {field} NAME")];
        assert_eq!(with(&t, &[("NAME", value)]), want, "{what}");
    }
    let quoted = title(RV2);
    let bytes = String::from_utf8_lossy(&quoted.0[&full(A2_AT)]).into_owned();
    assert!(
        !bytes.contains(RV2) && bytes.contains("ab\\\"cd\\\\ef"),
        "{bytes}"
    );
}

#[test]
fn t48_what_does_not_match() {
    let body = |text: &str| a2(|node| node.body = format!("{text}\n"));
    let first = RV3.split("\r\n").next().expect("a line");
    // RV1 in base64.
    let encoded = "c3ludGhWYWx1ZTAxMjM0NTY3ODlhYkNE";
    let quoted = a2(|node| node.title = "ab\"cd".to_owned());
    for (what, t, value) in [
        ("one of two lines", body(first), RV3),
        ("upper case", body(&RV1.to_uppercase()), RV1),
        (
            "split by a space",
            body(&format!("{} {}", &RV1[..12], &RV1[12..])),
            RV1,
        ),
        ("base64", body(encoded), RV1),
        ("an empty value", body("anything"), ""),
        ("over a closing quote", quoted.clone(), "cd\"\nkind"),
        ("the escaped form", quoted, "ab\\\"cd"),
    ] {
        assert_eq!(with(&t, &[("NAME", value)]), NONE, "{what}");
    }
}

#[test]
fn t48_what_is_not_searched() {
    let t = a2(|node| {
        node.evidence = vec![evidence("PA", "seen")];
        node.code_refs = vec![code_ref("src/a.ts")];
        node.links = conflicts([A1]);
        node.created = svapna_memory::Timestamp::parse("2026-12-11T09:08:07Z").expect("a time");
    });
    let bytes = String::from_utf8_lossy(&t.0[&full(A2_AT)]).into_owned();
    for value in [
        "protected",
        "evidence",
        "openWhen",
        "codeRefs",
        "projectConvention",
        "conflicts",
        "userTyped",
        "2026-12-11T09:08:07Z",
        A2,
        A1,
    ] {
        assert!(bytes.contains(value), "the file holds {value}");
        let got =
            MemoryChecker::new().check(&t.view(), None, &values(&[("NAME", value)]), None, None);
        assert_eq!(briefs(&got), NONE, "{value}");
    }
}

/// Every string SE3 lists for a node of a tree with only PA's folder, by its field and index.
fn searched(node: &NodeFile) -> Vec<(String, String)> {
    let mut all = vec![
        ("title".to_owned(), node.title.clone()),
        ("summary".to_owned(), node.summary.clone()),
        ("openWhen".to_owned(), node.open_when.clone()),
    ];
    for (n, code_ref) in node.code_refs.iter().enumerate() {
        all.push((format!("path #{n}"), code_ref.path.clone()));
        let optional = [("symbol", &code_ref.symbol), ("branch", &code_ref.branch)];
        for (field, text) in optional {
            all.extend(
                text.iter()
                    .map(|text| (format!("{field} #{n}"), text.clone())),
            );
        }
        all.push((format!("commit #{n}"), code_ref.commit.clone()));
    }
    if let svapna_memory::Author::Dream { model, dream_logic } = &node.author {
        all.push(("model".to_owned(), model.clone().expect("a model")));
        all.push(("dreamLogic".to_owned(), dream_logic.clone()));
    }
    for (n, item) in node.evidence.iter().enumerate() {
        all.push((format!("hash #{n}"), item.hash.to_string()));
        if item.project.as_str() != PA {
            all.push((format!("project #{n}"), item.project.as_str().to_owned()));
        }
        all.push((format!("snippet #{n}"), item.snippet.clone()));
    }
    all.push(("body".to_owned(), node.body.clone()));
    all
}

#[test]
fn t48_found_exactly_when_a_searched_string_holds_it() {
    let from = ["a", "b", "\"", "\\", "\u{E9}", "\n", "-", "1", "0f", "e"];
    let mut rng = Rng::new(0x4801);
    let mut hits = 0;
    for case in 0..1_000 {
        let text = |rng: &mut Rng| rng.list(12, |rng| *rng.pick(&from)).concat();
        let node = NodeFile {
            summary: text(&mut rng),
            open_when: text(&mut rng),
            code_refs: vec![named_ref(&text(&mut rng), &text(&mut rng), &text(&mut rng))],
            author: svapna_memory::Author::Dream {
                model: Some(text(&mut rng)),
                dream_logic: text(&mut rng),
            },
            evidence: vec![
                evidence("PA", &text(&mut rng)),
                evidence(RV6, &text(&mut rng)),
            ],
            body: format!("a{}b\n", text(&mut rng)),
            ..n(&text(&mut rng))
        };
        let t = s_min().with(|t| t.add("PA/nodes/k3m9q2xa", node));
        let value = |rng: &mut Rng| {
            let mut parts = rng.list(3, |rng| *rng.pick(&from));
            if rng.below(4) == 0 {
                parts.push("\r\n");
                parts.push(*rng.pick(&from));
            }
            parts.concat()
        };
        let known = [value(&mut rng), value(&mut rng)];
        let holds = |text: &str, value: &str| {
            let lf = value.replace("\r\n", "\n");
            !value.is_empty() && (text.contains(value) || text.contains(&lf))
        };
        let mut want = Vec::new();
        for (place, text) in searched(&t.node("PA/nodes/k3m9q2xa")) {
            for (name, value) in ["ONE", "TWO"].iter().zip(&known) {
                if holds(&text, value) {
                    want.push(format!("PA/nodes/k3m9q2xa secret {place} {name}"));
                }
            }
        }
        let known = values(&[("ONE", &known[0]), ("TWO", &known[1])]);
        let got = MemoryChecker::new().check(&t.view(), None, &known, None, None);
        let mut got = briefs(&got);
        got.retain(|line| line.starts_with("PA/nodes/k3m9q2xa secret "));
        assert_eq!(got, want, "case {case}");
        hits += usize::from(!want.is_empty());
    }
    assert!((200..950).contains(&hits), "{hits}");
}

#[test]
fn t49_which_files_are_scanned() {
    let known = [("GITHUB_TOKEN", RV1)];
    let first = "PA/nodes/aaaaaaa1";
    let base = base().with(|t| {
        t.edit(A2_AT, |node| node.body = format!("holds {RV1}\n"));
    });
    let titled = base.with(|t| t.edit(A2_AT, |node| node.title = format!("T {RV1}")));
    let delete = |t: &mut Files| {
        t.bury(A2_AT);
        t.unlink(A2);
    };
    let to_bench = |t: &mut Files| {
        let node = t.node(A2_AT);
        t.gone(A2_AT);
        t.unlink(A2);
        t.add("PA/bench/aaaaaaa2", node);
    };
    let on = |at: &str, field: &str| vec![format!("{at} secret {field} GITHUB_TOKEN")];
    let against = |base: &Files, next: &Files| briefs(&check(next, Some(base), &known));

    let other = base.with(|t| t.edit(first, |node| node.title.push('x')));
    assert_eq!(against(&base, &other), NONE);
    let kept = base.with(|t| t.edit(A2_AT, |node| node.title.push('x')));
    assert_eq!(against(&base, &kept), on(A2_AT, "body"));
    let removed = base.with(|t| t.edit(A2_AT, |node| node.body.clear()));
    assert_eq!(against(&base, &removed), NONE);
    assert_eq!(against(&base, &base.with(delete)), NONE);
    let want = on("PA/tombstones/aaaaaaa2", "title");
    assert_eq!(against(&titled, &titled.with(delete)), want);
    let moved = base.with(to_bench);
    assert_eq!(moved.0[&full("PA/bench/aaaaaaa2")], base.0[&full(A2_AT)]);
    assert_eq!(against(&base, &moved), on("PA/bench/aaaaaaa2", "body"));
    assert_eq!(with(&other, &known), on(A2_AT, "body"));
    assert_eq!(found(&other), NONE);
}

/// T-433-03: a file of which only the links or its time are new takes up no text, so it isn't searched; any other change to it is, and so is a file that moved.
#[test]
fn t433_03_only_the_links_are_new() {
    let known = [("GITHUB_TOKEN", RV1)];
    let bench = "PA/bench/hhhhhhh1";
    let first = base().with(|t| {
        for at in [A2_AT, bench] {
            t.edit(at, |node| {
                node.body = format!("holds {RV1}\n");
                node.links = conflicts([A1]);
            });
        }
    });
    let later = svapna_memory::Timestamp::parse("2027-01-01T09:08:07Z").expect("a time");
    let against = |next: &Files| briefs(&check(next, Some(&first), &known));
    for at in [A2_AT, bench] {
        let want = [format!("{at} secret body GITHUB_TOKEN")];
        let relinked = first.with(|t| {
            t.edit(at, |node| {
                node.links.clear();
                node.updated = later.clone();
            });
        });
        assert_eq!(against(&relinked), NONE, "{at}");
        let pinned = relinked.with(|t| t.edit(at, |node| node.pinned = !node.pinned));
        assert_eq!(against(&pinned), want, "{at}");
        let titled = relinked.with(|t| t.edit(at, |node| node.title.push('x')));
        assert_eq!(against(&titled), want, "{at}");
    }
    assert_eq!(
        with(&first, &known).len(),
        2,
        "with no base both are searched"
    );
}

/// T-433-01, 06: a tombstone may withhold its title and its summary, and nothing else, and it is still its memory's own.
#[test]
fn t433_01_what_a_tombstone_withholds() {
    use svapna_memory::{DeleteReason, WITHHELD};

    let known = [("GITHUB_TOKEN", RV1)];
    let text = format!("with {RV1}");
    let next = |base: &Files, change: &dyn Fn(Tombstone) -> Tombstone, why: DeleteReason| {
        let node = base.node(A2_AT);
        base.with(|t| {
            t.gone(A2_AT);
            t.unlink(A2);
            let gone = Tombstone::because(&node, deleted(), vec![why]);
            t.tomb("PA/tombstones/aaaaaaa2", change(gone));
        })
    };
    let secrets = values(&known);
    for (in_title, in_summary) in [(true, false), (false, true), (true, true), (false, false)] {
        let base = a2(|node| {
            if in_title {
                node.title.clone_from(&text);
            }
            if in_summary {
                node.summary.clone_from(&text);
            }
            node.body = format!("{text}\n");
        });
        for why in [
            DeleteReason::UserDeleted,
            DeleteReason::Dropped,
            DeleteReason::UserRejected,
            DeleteReason::Undone,
        ] {
            let what = format!("{in_title} {in_summary} {why:?}");
            let after = next(&base, &|gone| gone.withheld(&secrets), why);
            assert_eq!(briefs(&check(&after, Some(&base), &known)), NONE, "{what}");
            let own = Tombstone::because(&base.node(A2_AT), deleted(), vec![why]);
            let is = own.clone().withheld(&secrets);
            assert_eq!(is.title == WITHHELD, in_title, "{what}");
            assert_eq!(is.title == own.title, !in_title, "{what}");
            let summary = is.told.as_ref().map(|told| told.0.as_str());
            let is_told = matches!(why, DeleteReason::UserRejected | DeleteReason::Undone);
            assert_eq!(summary.is_some(), is_told, "{what}");
            assert_eq!(summary == Some(WITHHELD), is_told && in_summary, "{what}");
            let want = Tombstone {
                title: is.title.clone(),
                told: is.told.clone(),
                ..own.clone()
            };
            assert_eq!(is, want, "{what}: nothing else");
            assert_eq!(is.clone().withheld(&secrets), is, "{what}: twice");
            assert!(is.is_of(&base.node(A2_AT)), "{what}");

            let forged = next(
                &base,
                &|gone| Tombstone {
                    digest: hash_of(&"d".repeat(64)),
                    ..gone.withheld(&secrets)
                },
                why,
            );
            assert!(
                !against(&base, &forged).is_empty(),
                "{what}: another memory's digest"
            );
        }
    }
    let held = a2(|node| node.title.clone_from(&text));
    let as_it_is = next(&held, &|gone| gone, DeleteReason::UserDeleted);
    let want = ["PA/tombstones/aaaaaaa2 secret title GITHUB_TOKEN"];
    assert_eq!(briefs(&check(&as_it_is, Some(&held), &known)), want);
}

#[test]
fn t51_private_keys() {
    let word = "PRIVATE KEY";
    let body = |text: &str| a2(|node| node.body = format!("{text}\n"));
    let on = |rest: &str| vec![format!("{A2_AT} secret {rest} private key")];
    for kind in ["", "RSA ", "EC ", "DSA ", "OPENSSH ", "ENCRYPTED "] {
        let line = key_line(&format!("{kind}{word}"));
        assert_eq!(found(&body(&line)), on("body"), "{kind}");
    }
    let plain = key_line(word);
    let block = key_line(&format!("PGP {word} BLOCK"));
    assert_eq!(found(&body(&block)), on("body"));
    let middle = format!("first\nsee {plain} here\nlast");
    assert_eq!(found(&body(&middle)), on("body"));
    let six = format!("-{plain}-");
    assert_eq!(found(&body(&six)), on("body"));
    let cut = format!("{}{plain}", "s".repeat(300 - plain.len()));
    let cut = a2(|node| node.evidence = vec![evidence("PA", &cut)]);
    assert_eq!(found(&cut), on("snippet #0"));
    assert_eq!(
        found(&a2(|node| node.title.clone_from(&plain))),
        on("title")
    );
    assert_eq!(found(&holding("symbol", plain.clone())), on("symbol #0"));
    let want = ["PA/tombstones/ggggggg1 secret title private key"];
    assert_eq!(found(&holding("gone", plain.clone())), want);

    let four = plain.replace("-----", "----");
    for (what, text) in [
        ("a public key", key_line("PUBLIC KEY")),
        ("an RSA public key", key_line("RSA PUBLIC KEY")),
        ("a certificate", key_line("CERTIFICATE")),
        ("a PGP public key", key_line("PGP PUBLIC KEY BLOCK")),
        ("only the end", plain.replace("BEGIN", "END")),
        ("two lines", plain.replace("PRIVATE ", "PRIVATE\n")),
        ("a wide space", plain.replace("PRIVATE ", "PRIVATE\u{A0}")),
        ("keys", key_line("PRIVATE KEYS")),
        ("lower case", plain.to_lowercase()),
        ("four hyphens", four),
        ("prose", "my private key is safe".to_owned()),
    ] {
        assert_eq!(found(&body(&text)), NONE, "{what}");
    }
}

#[test]
fn t52_a_secret_never_rides_in_another_problem() {
    let known = [("GITHUB_TOKEN", RV1)];
    let marker = key_line("PRIVATE KEY");
    let lone = |title: &str| {
        let title = title.to_owned();
        base().with(|t| t.add("PA/nodes/k3m9q2xa", n(&title)))
    };
    let holder = base().with(|t| {
        t.edit("PA/nodes/aaaaaaa1", |node| node.title = format!("T {RV1}"));
        pad(t, Some("PA"), "PA/nodes/aaaaaaa1", 6_000);
    });
    let own = holder.with(|t| {
        t.edit("PA/nodes/aaaaaaa1", |node| node.summary.push('x'));
    });
    let child = holder.with(|t| t.edit(A2_AT, |node| node.title.push('x')));
    let pair = base().with(|t| {
        for at in ["PA/nodes/aaaaaaa1", A2_AT] {
            t.edit(at, |node| node.title = format!("T {RV1}"));
        }
    });
    let too_large = "PA/nodes/aaaaaaa1 openOutputTooLarge in PA 6001>6000";
    let in_title = "PA/nodes/aaaaaaa1 secret title GITHUB_TOKEN";
    let orphan = "PA/nodes/k3m9q2xa orphan";
    let rows: [(&Files, &Files, Vec<&str>); 5] = [
        (&base(), &own, vec![too_large, in_title]),
        (&holder, &child, vec![too_large]),
        (
            &base(),
            &lone(&marker),
            vec![orphan, "PA/nodes/k3m9q2xa secret title private key"],
        ),
        (
            &base(),
            &lone("a\u{202E}b"),
            vec![orphan, "PA/nodes/k3m9q2xa badCharacter title U+202E@1"],
        ),
        (
            &base(),
            &pair,
            vec![
                "PA/nodes/aaaaaaa1 duplicateTitle aaaaaaa1 aaaaaaa2",
                in_title,
                "PA/nodes/aaaaaaa2 secret title GITHUB_TOKEN",
            ],
        ),
    ];
    for (base, next, want) in rows {
        let got = check(next, Some(base), &known);
        assert_eq!(briefs(&got), want);
        assert!(
            got.iter().all(|problem| problem.title.is_none()),
            "{want:?}"
        );
    }

    let clean = lone("A clean title");
    let got = check(&clean, Some(&base()), &known);
    assert_eq!(briefs(&got), [orphan]);
    assert_eq!(got[0].title.as_deref(), Some("A clean title"));
    let twins = base().with(|t| t.edit(A2_AT, |node| node.title = "PA one".to_owned()));
    for (t, id) in [(clean, N1), (twins, A1)] {
        let got = check(&t, None, &[]);
        assert_eq!((got.len(), &got[0].title), (1, &None));
        assert_eq!(
            got[0].id.as_ref().map(svapna_memory::NodeId::as_str),
            Some(id)
        );
    }
}

#[test]
fn t53_the_list_shows_names_only() {
    let inputs = WriteInputs {
        values: values(&all_values()),
        refs: None,
    };
    for said in [
        format!("{:?} {:#?}", inputs.values, inputs.values),
        format!("{inputs:?} {inputs:#?}"),
    ] {
        for (name, value) in all_values() {
            assert!(said.contains(name), "{said}");
            let escaped = format!("{value:?}");
            assert!(!said.contains(value) && !said.contains(&escaped), "{name}");
        }
    }
    let t = a2(|node| node.body = format!("{RV1}\n"));
    let known = values(&[("GITHUB_TOKEN", RV1)]);
    let (_, lines) = log_lines(|| MemoryChecker::new().check(&t.view(), None, &known, None, None));
    let [line] = &lines[..] else {
        panic!("one line: {lines:?}");
    };
    assert!(
        line.contains("\"secret\": 1") && line.contains(A2),
        "{line}"
    );
    assert!(
        !line.contains(RV1) && !line.contains("GITHUB_TOKEN"),
        "{line}"
    );
}

#[test]
fn t54_no_shapes_and_nothing_redacted() {
    let filler = "EXAMPLE0".repeat(5);
    let shapes = [
        ["AK", "IA", &filler[..16]].concat(),
        ["gh", "p_", &filler[..36]].concat(),
        ["ey", "J0.", "ey", "J1.", &filler[..20]].concat(),
    ];
    for shape in shapes {
        let t = a2(|node| node.body = format!("uses {shape}\n"));
        assert_eq!(with(&t, &[("GITHUB_TOKEN", RV1)]), NONE);
    }
    let t = a2(|node| node.evidence = vec![evidence("PA", &format!("saw {RV1}"))]);
    let (tree, known) = (t.view(), values(&[("GITHUB_TOKEN", RV1)]));
    let checker = MemoryChecker::new();
    let got = checker.check(&tree, None, &known, None, None);
    assert_eq!(
        briefs(&got),
        ["PA/nodes/aaaaaaa2 secret snippet #0 GITHUB_TOKEN"]
    );
    let header = checker.header(tree.blob(A2_AT)).expect("a header");
    assert_eq!(
        header.node,
        NodeFile {
            body: String::new(),
            ..t.node(A2_AT)
        }
    );
}
