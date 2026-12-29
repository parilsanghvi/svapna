//! What the resolver makes of each answer git can give, over the fake runner (T-M2-70, 72, 75, 76, 78 to 80, 84).

use std::sync::{Arc, Mutex};

use svapna_memory::{
    AtCommit, AtTip, Checkout, CodeRef, Head, NoHead, RefResult, RefState, Resolver, SymbolState,
    Unchecked,
};
use svapna_store::git::modes::GitError;

use crate::build::*;
use crate::co::{at, on_branch, with_symbol};
use crate::fake::*;
use crate::h::{Lab, log_lines};
use crate::nodes::Rng;
use crate::resolver::assert_all_unchecked;

const PRESENT: RefResult = RefResult::Present;
const FAILED: RefResult = RefResult::Unchecked(Unchecked::GitFailed);

/// A resolver over a fake with one file at two commits, `main` at the second.
struct Bench {
    fake: Arc<Fake>,
    resolver: Resolver,
    checkout: Checkout,
    _lab: Lab,
}

impl Bench {
    fn new() -> Self {
        let mut world = World::default();
        let files = [
            ("src/a.ts", file("run other")),
            ("src/b.ts", file("run")),
            ("src", Thing::Folder),
        ];
        world.commit(&c(1), &files);
        world.commit(&c(2), &files);
        world.set(MAIN, &c(2));
        world.head = Some(MAIN.to_owned());
        let fake = Fake::new(world);
        let (lab, checkout) = folder("m2-answers");
        Self {
            resolver: Resolver::new(fake.clone()),
            fake,
            checkout,
            _lab: lab,
        }
    }

    fn at_commit(&self, refs: &[CodeRef]) -> Vec<RefResult> {
        at_commit(&self.resolver, &self.checkout, refs)
    }

    fn project(&self, refs: &[CodeRef]) -> Vec<RefState> {
        let (project, cancel) = (project_id("PA"), Flag::default());
        let commit = memory_commit(1);
        self.resolver
            .check_project(&project, &self.checkout, commit, refs, &cancel)
    }

    fn node(&self, refs: &[CodeRef]) -> Vec<RefState> {
        let node = svapna_memory::NodeFile {
            code_refs: refs.to_vec(),
            ..n("A node")
        };
        let (project, cancel) = (project_id("PA"), Flag::default());
        let commit = memory_commit(1);
        self.resolver
            .check_node(&project, &self.checkout, commit, &node, &cancel)
    }

    fn head(&self) -> Result<Head, NoHead> {
        self.resolver.head(&self.checkout)
    }
}

/// Refs with one thing wrong each.
fn bad_refs() -> Vec<CodeRef> {
    let good = on_branch(with_symbol(at(&c(1), "src/a.ts"), "run"), "main");
    let mut all = Vec::new();
    let long = "p".repeat(301);
    for path in [
        "../x",
        "/x",
        ".git/config",
        "a\\b",
        "",
        &long,
        "a\nb",
        "a\0b",
        "a\u{202E}b",
    ] {
        let path = path.to_owned();
        all.push(CodeRef {
            path,
            ..good.clone()
        });
    }
    let upper = c(1).to_uppercase();
    for commit in [&c(1)[..39], &upper, "--all", "HEAD"] {
        all.push(at(commit, "src/a.ts"));
    }
    let long = "b".repeat(251);
    for branch in ["-x", "a..b", "a*", &long, "a\nb"] {
        all.push(on_branch(good.clone(), branch));
    }
    let long = "y".repeat(101);
    for symbol in ["", " ", &long, "a\0b", "a\nb"] {
        all.push(with_symbol(good.clone(), symbol));
    }
    all
}

#[test]
fn t70_a_bad_ref_starts_nothing() {
    let bench = Bench::new();
    let invalid = Unchecked::Invalid;
    for bad in bad_refs() {
        let refs = [bad.clone()];
        let got = bench.at_commit(&refs);
        assert_eq!(got, [RefResult::Unchecked(invalid)], "{bad:?}");
        for states in [bench.project(&refs), bench.node(&refs)] {
            assert_eq!(states.len(), 1);
            assert_all_unchecked(&states, invalid);
        }
        let asked = forms(&bench.fake.take());
        assert_eq!(asked, [], "{bad:?}");
    }
}

#[test]
fn t70_good_refs_beside_bad_ones() {
    let bench = Bench::new();
    let good = [
        on_branch(with_symbol(at(&c(1), "src/a.ts"), "run"), "main"),
        at(&c(1), "src/b.ts"),
    ];
    let mut refs = vec![good[0].clone()];
    refs.extend(bad_refs());
    refs.push(good[1].clone());
    let last = refs.len() - 1;
    let got = bench.at_commit(&refs);
    assert_eq!((got[0], got[last]), (PRESENT, PRESENT));
    let bad = &got[1..last];
    let invalid = RefResult::Unchecked(Unchecked::Invalid);
    assert!(bad.iter().all(|got| *got == invalid), "{bad:?}");
    for states in [bench.project(&refs), bench.node(&refs)] {
        assert_eq!(states.len(), refs.len());
        assert_all_unchecked(&states[1..last], Unchecked::Invalid);
        for state in [&states[0], &states[last]] {
            assert_eq!(state.at_commit, AtCommit::Present);
        }
    }
    let known = [
        format!("{}^{{commit}}", c(1)),
        format!("{}^{{commit}}", c(2)),
        format!("{}:src/a.ts", c(1)),
        format!("{}:src/a.ts", c(2)),
        format!("{}:src/b.ts", c(1)),
        "refs/heads/main^{commit}".to_owned(),
        "refs/heads/master^{commit}".to_owned(),
    ];
    for call in bench.fake.take() {
        match call.form {
            Form::V1 => {
                let odd: Vec<_> = call.names();
                assert!(odd.iter().all(|name| known.contains(name)), "{odd:?}");
            }
            Form::V2 => assert_eq!((call.searched().0, call.searched().2), ("run", "src/a.ts")),
            Form::V4 => assert_eq!(call.names(), [MAIN]),
            _ => {}
        }
    }
}

#[test]
fn t70_refs_at_every_limit_go_through() {
    let bench = Bench::new();
    let four = |count: usize| "\u{1F600}".repeat(count);
    let whole = on_branch(with_symbol(at(&c(1), &four(300)), &four(100)), &four(250));
    let (path, symbol, branch) = (four(300), four(100), four(250));
    bench.fake.change(|world| {
        world.put(&c(1), &path, file(&symbol));
        world.put(&c(1), ".env", file("run"));
        world.set(&branch_name(&branch), &c(1));
    });
    let refs = [whole, at(&c(1), ".env"), at(&c(1), "deploy/id_rsa.bak")];
    let got = bench.at_commit(&refs);
    assert_eq!(got, [PRESENT, PRESENT, RefResult::PathMissing]);
    let states = bench.project(&refs);
    let tip = states[0].tip.as_ref().expect("a tip");
    assert_eq!(tip.name, branch_name(&branch));
    assert_eq!(states[1].at_commit, AtCommit::Present);
    assert_eq!(states[2].at_commit, AtCommit::PathMissing);
}

fn branch_name(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

#[test]
fn t72_a_git_that_cannot_be_used() {
    for (error, cause) in [
        (0, Unchecked::GitMissing),
        (1, Unchecked::GitTooOld),
        (2, Unchecked::NotLocal),
    ] {
        let bench = Bench::new();
        bench.fake.script(move |_, _| {
            let local = svapna_store::git::GuardCheck::Local;
            Some(Err(match error {
                0 => GitError::NotFound,
                1 => GitError::TooOld,
                _ => GitError::Guard {
                    check: local,
                    found: None,
                    is_unread: false,
                },
            }))
        });
        let refs = [
            on_branch(with_symbol(at(&c(1), "src/a.ts"), "run"), "main"),
            at(&c(1), "src/a.ts"),
            at(&c(1), "src/none.ts"),
        ];
        assert_eq!(bench.at_commit(&refs), [RefResult::Unchecked(cause); 3]);
        assert_eq!(bench.head(), Err(NoHead::Unchecked(cause)));
        let (states, lines) = log_lines(|| bench.project(&refs));
        assert_all_unchecked(&states, cause);
        assert!(lines.concat().contains("processes=0 "), "{lines:?}");
        assert_all_unchecked(&bench.node(&refs), cause);
    }
}

type Spoil = fn(&mut Vec<String>);

/// Two refs at one commit and one at another.
fn asked_twice() -> [CodeRef; 3] {
    [
        at(&c(1), "src/a.ts"),
        at(&c(1), "src/b.ts"),
        at(&c(2), "src/a.ts"),
    ]
}

#[test]
fn t75_the_wrong_number_of_answers() {
    let spoilt: [(&str, Spoil); 3] = [
        ("one fewer", |lines| {
            lines.pop();
        }),
        ("one more", |lines| lines.push(format!("{} blob", c(9)))),
        ("none", Vec::clear),
    ];
    for (what, spoil) in spoilt {
        let bench = Bench::new();
        let fake = bench.fake.clone();
        bench.fake.script(move |call, _| {
            let mut lines = Vec::new();
            fake.change(|world| lines = world.answers(call));
            spoil(&mut lines);
            Some(ended(&lines))
        });
        assert_eq!(bench.at_commit(&asked_twice()), [FAILED; 3], "{what}");
    }
    let bench = Bench::new();
    let fake = bench.fake.clone();
    bench.fake.script(move |call, _| {
        let mut lines = Vec::new();
        fake.change(|world| lines = world.answers(call));
        Some(said(lines.join("\n") + "\n"))
    });
    assert_eq!(bench.at_commit(&asked_twice()), [FAILED; 3], "ended by LF");
    let bench = Bench::new();
    bench.fake.script(|_, _| Some(exit(128, "fatal: no")));
    assert_eq!(bench.at_commit(&asked_twice()), [FAILED; 3], "exit 128");
}

/// Results when V1 answers one name with this line instead.
fn with_answer(name: &str, line: &str, refs: &[CodeRef]) -> (Vec<RefResult>, Vec<Call>) {
    let bench = Bench::new();
    let (fake, name) = (bench.fake.clone(), name.to_owned());
    let line = line.to_owned();
    bench.fake.script(move |call, _| {
        if call.form != Form::V1 {
            return None;
        }
        let mut lines = Vec::new();
        fake.change(|world| lines = world.answers(call));
        let at = call.names().iter().position(|asked| *asked == name);
        lines[at.expect("the name was asked")].clone_from(&line);
        Some(ended(&lines))
    });
    (bench.at_commit(refs), bench.fake.take())
}

#[test]
fn t75_one_odd_answer() {
    let refs = asked_twice();
    let commit = format!("{}^{{commit}}", c(1));
    let path = format!("{}:src/a.ts", c(1));
    let missing = RefResult::CommitMissing;
    for id in [c(3), "a".repeat(64)] {
        let (got, _) = with_answer(&commit, &format!("{id} commit"), &refs);
        assert_eq!(got, [missing, missing, PRESENT], "{id}");
    }
    let short = c(1)[..39].to_owned();
    let long = c(1) + "0";
    let upper = c(1).to_uppercase();
    let with_g = c(1)[..39].to_owned() + "g";
    for id in [&short, &long, &upper, &with_g] {
        let (got, _) = with_answer(&commit, &format!("{id} commit"), &refs);
        assert_eq!(got, [FAILED, FAILED, PRESENT], "{id}");
        let mut searched = refs.clone();
        searched[0].symbol = Some("run".to_owned());
        let (got, calls) = with_answer(&path, &format!("{id} blob"), &searched);
        assert_eq!(got, [FAILED, PRESENT, PRESENT], "{id}");
        assert_eq!(forms(&calls), [Form::V1], "{id}");
    }
    for kind in ["commit", "tag", "submodule"] {
        let (got, _) = with_answer(&path, &format!("{} {kind}", c(7)), &refs);
        assert_eq!(got, [RefResult::PathMissing, PRESENT, PRESENT], "{kind}");
    }
    for name in [&commit, &path] {
        let (got, _) = with_answer(name, &format!("{name} ambiguous"), &refs);
        assert_ne!(got[0], PRESENT);
        assert_eq!(got[2], PRESENT);
    }
}

#[test]
fn t75_missing_files_named_like_an_answer() {
    let bench = Bench::new();
    let hex = "ab".repeat(20);
    let refs = [
        at(&c(1), "a blob"),
        at(&c(1), &format!("{hex} commit")),
        at(&c(1), &format!("x {hex} blob")),
        at(&c(1), "a missing"),
        at(&c(1), "src/a.ts"),
    ];
    let mut want = [RefResult::PathMissing; 5];
    want[4] = PRESENT;
    assert_eq!(bench.at_commit(&refs), want);
}

#[test]
fn t75_random_answers() {
    let bench = Bench::new();
    let answer = Arc::new(Mutex::new(Vec::new()));
    let given = answer.clone();
    bench.fake.script(move |call, _| {
        (call.form == Form::V1).then(|| said(given.lock().expect("answer").clone()))
    });
    let mut rng = Rng::new(0x7575);
    let refs = [at(&c(1), "src/a.ts")];
    let names = [format!("{}:src/a.ts", c(1)), format!("{}^{{commit}}", c(1))];
    let mut present = 0;
    for case in 0..1_000 {
        let line = |rng: &mut Rng, name: &str| -> Vec<u8> {
            let good = if name.contains(':') {
                format!("{} blob", c(8))
            } else {
                format!("{} commit", c(1))
            };
            let mut line = good.into_bytes();
            match rng.below(5) {
                0 => {
                    let count = rng.below(60);
                    line = rng.bytes(count);
                }
                1 => {
                    let at = rng.below(line.len());
                    line[at] = rng.bytes(1)[0];
                }
                2 => line.truncate(rng.below(line.len())),
                _ => {}
            }
            line
        };
        let lines = names.each_ref().map(|name| line(&mut rng, name));
        let mut bytes = lines.join(&0);
        if rng.below(10) > 0 {
            bytes.push(0);
        }
        answer.lock().expect("answer").clone_from(&bytes);
        let got = bench.at_commit(&refs)[0];
        if got == PRESENT {
            present += 1;
            let text = String::from_utf8(bytes).expect("a well-formed answer");
            let lines: Vec<_> = text
                .strip_suffix('\0')
                .expect("an end")
                .split('\0')
                .collect();
            assert_eq!(lines.len(), 2, "case {case}: {text:?}");
            assert_eq!(lines[1], format!("{} commit", c(1)), "case {case}");
            let (id, kind) = lines[0].split_once(' ').expect("two words");
            assert!(is_id(id) && matches!(kind, "blob" | "tree"), "{case}");
        }
    }
    assert!((100..900).contains(&present), "{present} were well formed");
}

#[test]
fn t76_no_match_and_could_not_read() {
    let rows: [(fn() -> Answer, RefResult); 6] = [
        (|| said(""), PRESENT),
        (|| exit(1, ""), RefResult::SymbolMissing),
        (|| exit(1, "x"), FAILED),
        (|| exit(2, ""), FAILED),
        (|| exit(128, "fatal"), FAILED),
        (|| Err(GitError::OutputTooLarge), FAILED),
    ];
    for (n, (answer, want)) in rows.into_iter().enumerate() {
        let bench = Bench::new();
        bench
            .fake
            .script(move |call, _| (call.form == Form::V2).then(answer));
        let refs = [with_symbol(at(&c(1), "src/a.ts"), "run")];
        assert_eq!(bench.at_commit(&refs), [want], "row {n}");
    }
}

#[test]
fn t78_a_head_git_cannot_give() {
    let failed = Err(NoHead::Unchecked(Unchecked::GitFailed));
    let short = &c(1)[..39];
    let two = format!("{}\n{}\n", c(1), c(2));
    let rows = [
        (Form::V5, 1, "warning".to_owned()),
        (Form::V5, 128, "fatal: no such ref".to_owned()),
        (Form::V6, 1, "warning".to_owned()),
        (Form::V6, 128, "fatal".to_owned()),
        (Form::V6, 0, format!("{short}\n")),
        (Form::V6, 0, format!("{}\n", c(1).to_uppercase())),
        (Form::V6, 0, two),
        (Form::V6, 0, String::new()),
    ];
    for (form, code, text) in rows {
        let bench = Bench::new();
        let what = format!("{form:?} {code} {text:?}");
        bench.fake.script(move |call, _| {
            let answer = || {
                if code == 0 {
                    said(&*text)
                } else {
                    exit(code, &text)
                }
            };
            (call.form == form).then(answer)
        });
        assert_eq!(bench.head(), failed, "{what}");
    }
    for id in [c(5), "5".repeat(64)] {
        let bench = Bench::new();
        let line = format!("{id}\n");
        bench
            .fake
            .script(move |call, _| (call.form == Form::V6).then(|| said(&*line)));
        let head = bench.head().expect("a head");
        assert_eq!((head.branch.as_deref(), head.commit), (Some("main"), id));
    }
    let bench = Bench::new();
    bench.fake.change(|world| world.refs.clear());
    assert_eq!(bench.head(), Err(NoHead::NoCommits));
    bench.fake.change(|world| world.head = None);
    bench
        .fake
        .script(|call, _| (call.form == Form::V6).then(|| said(c(1) + "\n")));
    let head = bench.head().expect("a detached head");
    assert_eq!((head.branch, head.commit), (None, c(1)));
}

#[test]
fn t79_names_under_origin_head() {
    let rows = [
        "refs/heads/-x\n",
        "refs/remotes/origin/-y\n",
        "refs/remotes/origin/x@{u}\n",
        "refs/remotes/origin/a b\n",
        "refs/remotes/upstream/main\n",
        "refs/remotes/origin/\n",
        "refs/remotes/origin/a\nrefs/heads/b\n",
        "refs/remotes/origin/a\0refs/heads/b\n",
        "refs/remotes/origin/x\u{202E}y\n",
        "refs/remotes/origin/x\u{AD}y\n",
        "",
    ];
    let refs = [on_branch(at(&c(1), "src/a.ts"), "gone")];
    let main_tip = |states: &[RefState]| {
        let tip = states[0].tip.as_ref().expect("a tip");
        assert_eq!((&*tip.name, &tip.commit), (MAIN, &c(2)));
        assert_eq!(states[0].at_tip, AtTip::Present);
    };
    for printed in rows {
        let bench = Bench::new();
        bench
            .fake
            .script(move |call, _| (call.form == Form::V3).then(|| said(printed)));
        main_tip(&bench.project(&refs));
        for call in bench.fake.take() {
            if call.form == Form::V1 && call.nth == 0 {
                let extra = call
                    .names()
                    .into_iter()
                    .filter(|name| name.starts_with("refs/") && !name.starts_with("refs/heads/ma"));
                let extra: Vec<_> = extra.collect();
                assert_eq!(extra, ["refs/heads/gone^{commit}"], "{printed:?}");
            }
        }
    }
    let bench = Bench::new();
    bench
        .fake
        .script(|call, _| (call.form == Form::V3).then(|| exit(128, "fatal: a name")));
    main_tip(&bench.project(&refs));
}

#[test]
fn t79_names_head_is_on() {
    let name = |count: usize| "b".repeat(count);
    let rows = [
        ("refs/heads/-x\n".to_owned(), None),
        ("refs/heads/x@{u}\n".to_owned(), None),
        ("refs/heads/a\nb\n".to_owned(), None),
        ("refs/tags/v1\n".to_owned(), None),
        ("refs/heads/x\u{202E}y\n".to_owned(), None),
        ("refs/heads/a\u{3000}b\n".to_owned(), None),
        ("refs/heads/\n".to_owned(), None),
        (format!("refs/heads/{}\n", name(250)), Some(name(250))),
        (format!("refs/heads/{}\n", name(251)), None),
    ];
    for (printed, branch) in rows {
        let bench = Bench::new();
        let line = printed.clone();
        bench
            .fake
            .script(move |call, _| (call.form == Form::V5).then(|| said(&*line)));
        let want = Head {
            branch,
            commit: c(2),
        };
        assert_eq!(bench.head(), Ok(want), "{printed:?}");
        assert_eq!(forms(&bench.fake.take()), [Form::V5, Form::V6]);
    }
}

#[test]
fn t80_only_names_that_were_asked_count() {
    let rows = [
        ("refs/heads/a/b\nrefs/heads/main\n", &["main"][..]),
        ("refs/heads/A\n", &[]),
        ("refs/remotes/origin/a\n", &[]),
        ("refs/heads/a \n", &[]),
        ("refs/heads/open\nrefs/heads/open\n", &["open"]),
        ("", &[]),
    ];
    for (printed, merged) in rows {
        let bench = Bench::new();
        bench.fake.change(|world| {
            world.commit(&c(3), &[("src/a.ts", file("run"))]);
            for name in ["refs/heads/a", "refs/heads/open", MAIN] {
                world.set(name, &c(1));
            }
            world.set("refs/remotes/origin/main", &c(3));
            world.origin_head = Some("refs/remotes/origin/main".to_owned());
        });
        bench
            .fake
            .script(move |call, _| (call.form == Form::V4).then(|| said(printed)));
        let refs = ["a", "main", "open"].map(|b| on_branch(at(&c(1), "src/a.ts"), b));
        let states = bench.project(&refs);
        for (branch, state) in ["a", "main", "open"].iter().zip(states) {
            let tip = state.tip.expect("a tip");
            let want = if merged.contains(branch) {
                "refs/remotes/origin/main".to_owned()
            } else {
                branch_name(branch)
            };
            assert_eq!(tip.name, want, "{branch} after {printed:?}");
        }
    }
}

#[test]
fn t84_a_failure_touches_only_its_own_refs() {
    let told = "fatal: src/REF-TEXT-1.ts REF-TEXT-2";
    for kind in 0..3 {
        for spoilt in [Form::V1, Form::V2] {
            let bench = Bench::new();
            let seen = "src/REF-TEXT-1.ts";
            let words = "REF-TEXT-2 REF-TEXT-3 REF-TEXT-4";
            bench
                .fake
                .change(|world| world.put(&c(2), seen, file(words)));
            bench.fake.script(move |call, _| {
                let at = usize::from(spoilt != Form::V1);
                (call.form == spoilt && call.nth == at).then(|| match kind {
                    0 => Err(GitError::OutputTooLarge),
                    1 => exit(128, told),
                    _ => Err(GitError::Io(std::io::Error::other(told))),
                })
            });
            let symbols = ["REF-TEXT-2", "REF-TEXT-3", "REF-TEXT-4"];
            let refs = symbols.map(|symbol| with_symbol(at(&c(2), seen), symbol));
            let (got, lines) = log_lines(|| bench.at_commit(&refs));
            let want = if spoilt == Form::V1 {
                [FAILED; 3]
            } else {
                [PRESENT, FAILED, PRESENT]
            };
            assert_eq!(got, want);
            assert!(!lines.concat().contains("REF-TEXT"), "{lines:?}");
        }
    }
}

#[test]
fn t84_a_project_check_never_fails_as_a_whole() {
    let told = "fatal: src/REF-TEXT-1.ts";
    let bench = Bench::new();
    bench
        .fake
        .script(move |call, _| (call.form == Form::V1).then(|| exit(128, told)));
    let refs = [
        on_branch(with_symbol(at(&c(1), "src/a.ts"), "run"), "main"),
        at(&c(1), "src/b.ts"),
    ];
    let (states, lines) = log_lines(|| bench.project(&refs));
    assert_all_unchecked(&states, Unchecked::GitFailed);
    assert_eq!(
        states[0].symbol,
        SymbolState::Unchecked(Unchecked::GitFailed)
    );
    let line = lines.concat();
    assert!(line.contains("\"gitFailed\": 2"), "{line}");
    assert!(
        !line.contains("REF-TEXT") && !line.contains("fatal"),
        "{line}"
    );
}
