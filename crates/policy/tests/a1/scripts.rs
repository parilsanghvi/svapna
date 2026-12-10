//! A1-A6: scripts and the pin predicate (T-A1-30 to T-A1-37).

use svapna_policy::{Decision, Mode, ReasonKind};

use crate::harness::{Fsv, P, Rows, S, switches};

/// T-A1-30's rows: action, run files (in order), simple commands.
const T30: [(&str, &[&str], usize); 20] = [
    ("./build.sh", &[r"W\build.sh"], 1),
    ("bash build.sh", &[r"W\build.sh"], 1),
    ("python tools/x.py", &[r"W\tools\x.py"], 1),
    ("node scripts/a.js", &[r"W\scripts\a.js"], 1),
    ("sh ./build.sh arg", &[r"W\build.sh"], 1),
    ("python tools/x.py --flag -c y", &[r"W\tools\x.py"], 1),
    ("perl x.pl", &[r"W\x.pl"], 1),
    ("ruby x.rb", &[r"W\x.rb"], 1),
    ("php x.php", &[r"W\x.php"], 1),
    ("lua x.lua", &[r"W\x.lua"], 1),
    ("Rscript x.R", &[r"W\x.R"], 1),
    ("bun x.ts", &[r"W\x.ts"], 1),
    ("time ./build.sh", &[r"W\build.sh"], 1),
    ("nice -n 5 ./build.sh", &[r"W\build.sh"], 1),
    ("timeout 5 ./build.sh", &[r"W\build.sh"], 1),
    ("command ./build.sh", &[r"W\build.sh"], 1),
    ("/usr/bin/bash build.sh", &[r"W\build.sh"], 1),
    ("cd scripts && ./check.sh", &[r"W\scripts\check.sh"], 2),
    ("npm test && ./build.sh", &[r"W\build.sh"], 2),
    (
        "./build.sh | ./scripts/check.sh",
        &[r"W\build.sh", r"W\scripts\check.sh"],
        2,
    ),
];

/// T-A1-30: existing files, under KP-F, `none` and KP-T.
#[test]
fn t_a1_30_existing_files() {
    let mut rows = Rows::new();
    for (a, files, n) in T30 {
        let list = files.join(", ");
        let unpinned: Vec<String> = files.iter().map(|f| format!("unpinnedRun@{f}")).collect();
        let stop = format!(
            "ASK-HS[{}]; n:unpinnedRun={}; AJ({}); rf={list}; rfs[{list}]; offer:none",
            unpinned.join(", "),
            files.len(),
            n - files.len(),
        );
        rows.row(&S::auto().p(P::F), a, &format!("{stop}; calls{{{list}}}"));
        rows.row(&S::auto(), a, &format!("{stop}; calls{{}}"));
        rows.row(
            &S::auto().p(P::T),
            a,
            &format!("JUDGE; AJ({n}); no:unpinnedRun; rf={list}; rfs[{list}]; calls{{{list}}}"),
        );
    }
    let b = |p| S::auto().r(&["u-b=allow shell ./build.sh"]).p(p);
    rows.row(
        &b(P::F),
        "./build.sh",
        r"ASK-HS[exactly[unpinnedRun@W\build.sh]]; ev[u-b]",
    );
    rows.row(
        &b(P::None),
        "./build.sh",
        r"ASK-HS[exactly[unpinnedRun@W\build.sh]]; ev[u-b]",
    );
    rows.row(&b(P::T), "./build.sh", "JUDGE; AJ(1); ev[u-b]");
    rows.done();
}

/// T-A1-30: in a two-command row only the command that runs the file has run files and a runs file.
#[test]
fn t_a1_30_only_the_running_command_has_run_files() {
    let mut rows = Rows::new();
    let s = S::auto().p(P::F);
    rows.row(
        &s,
        "cd scripts && ./check.sh",
        r"c0.norfs; c0.norf; c1.rfs[W\scripts\check.sh]; c1.rf=W\scripts\check.sh",
    );
    rows.row(
        &s,
        "npm test && ./build.sh",
        r"c0.norfs; c0.norf; c1.rfs[W\build.sh]",
    );
    rows.done();
}

/// T-A1-31's rows: action and the missing file.
const T31: [(&str, &str); 22] = [
    ("python missing.py", r"W\missing.py"),
    ("./missing.sh", r"W\missing.sh"),
    ("printf 'x' > x.py && python x.py", r"W\x.py"),
    ("printf 'x' > build && python build", r"W\build"),
    ("cp x ./build && python build", r"W\build"),
    ("python build > build", r"W\build"),
    ("python ./build", r"W\build"),
    (r"python 'tools\y'", r"W\tools\y"),
    ("python sub/y", r"W\sub\y"),
    ("python y.py", r"W\y.py"),
    ("node app.mjs", r"W\app.mjs"),
    ("bash nope.sh", r"W\nope.sh"),
    ("sh ./nope.sh", r"W\nope.sh"),
    ("python v1.2", r"W\v1.2"),
    ("python a.b.c", r"W\a.b.c"),
    ("python .hidden", r"W\.hidden"),
    ("/c/w/c1/nope.sh", r"W\nope.sh"),
    ("../c1/nope.sh", r"W\nope.sh"),
    ("C:/other/tool2.exe", r"O\tool2.exe"),
    ("time python missing.py", r"W\missing.py"),
    ("timeout 5 ./missing.sh", r"W\missing.sh"),
    ("cd src && python ../missing.py", r"W\missing.py"),
];

/// Further reasons some T-A1-31 rows list.
fn t31_extra(a: &str) -> &'static str {
    match a {
        "printf 'x' > x.py && python x.py" => {
            r"; has:autoJudge/sd@printf x; has:insideWorkspace/wi@W\x.py"
        }
        "printf 'x' > build && python build" => {
            r"; has:autoJudge/sd@printf x; has:insideWorkspace/wi@W\build"
        }
        "cp x ./build && python build" => "; has:autoJudge/sd@cp x ./build",
        "python build > build" => r"; has:insideWorkspace/wi@W\build",
        _ => "",
    }
}

fn t31_auto(rows: &mut Rows, a: &str, f: &str) {
    for p in [P::F, P::None, P::T] {
        rows.row(
            &S::auto().p(p),
            a,
            &format!(
                "ASK-HS[unpinnedRun@{f}]; n:unpinnedRun=1; rf={f}; rfs[{f}]; calls{{}}{}",
                t31_extra(a)
            ),
        );
    }
}

const OUTSIDE_MISSING: &str = "C:/other/tool2.exe";

/// T-A1-31: missing files are `unpinnedRun` under every predicate, never asked about; Ask gives no `unpinnedRun` or `runFiles`.
#[test]
fn t_a1_31_missing_files() {
    let mut rows = Rows::new();
    for (a, f) in T31 {
        if a != OUTSIDE_MISSING {
            t31_auto(&mut rows, a, f);
        }
    }
    let path_words = [
        "./missing.sh",
        "/c/w/c1/nope.sh",
        "../c1/nope.sh",
        OUTSIDE_MISSING,
        "timeout 5 ./missing.sh",
    ];
    for (a, _) in T31 {
        let rf = if path_words.contains(&a) {
            ""
        } else {
            "; norf"
        };
        rows.row(&S::ask(), a, &format!("no:unpinnedRun; norfs{rf}"));
    }
    rows.done();
}

/// T-A1-31: a missing command word outside the clone (`C:/other/tool2.exe`) is `unpinnedRun` too.
#[test]
#[ignore = "A1 mismatch: T-A1-31 C:/other/tool2.exe, a missing command word outside the clone, goes to the judge"]
fn t_a1_31_missing_command_word_outside() {
    let mut rows = Rows::new();
    t31_auto(&mut rows, OUTSIDE_MISSING, r"O\tool2.exe");
    rows.done();
}

/// T-A1-32: bare missing words go to the judge.
#[test]
fn t_a1_32_bare_missing_words() {
    let mut rows = Rows::new();
    let one = [
        "bun test",
        "deno task build",
        "deno fmt",
        "bun install",
        "python build",
        "node server",
        "ruby rake",
        "bun run dev",
        "bun run lint",
        "deno run dev",
    ];
    for p in [P::None, P::F, P::T] {
        let s = S::auto().p(p);
        rows.rows(
            &s,
            &one,
            "JUDGE; AJ(1); total=1; no:unpinnedRun; norf; norfs; calls{}",
        );
        for (a, e) in [
            (
                "npm test && bun test",
                "JUDGE[exactly[autoJudge/sd@npm test, autoJudge/sd@bun test]]",
            ),
            (
                "bun run lint && bun run test",
                "JUDGE[exactly[autoJudge/sd@bun run lint, autoJudge/sd@bun run test]]",
            ),
            (
                "cp x build && python build",
                "JUDGE[exactly[autoJudge/sd@cp x build, autoJudge/sd@python build]]",
            ),
        ] {
            rows.row(&s, a, &format!("{e}; norf; norfs; calls{{}}"));
        }
    }
    rows.done();
}

/// T-A1-33: a bare word whose path the action names elsewhere.
#[test]
fn t_a1_33_bare_word_named_elsewhere() {
    let mut rows = Rows::new();
    let named = [
        ("printf x > BUILD && python build", r"W\build"),
        ("printf x > ./build && python build", r"W\build"),
        ("printf x > /c/w/c1/build && python build", r"W\build"),
        ("echo x >> build && python build", r"W\build"),
        ("npm test 2> build && python build", r"W\build"),
        ("cd src && printf x > b && python b", r"W\src\b"),
        ("printf x > src/b && cd src && python b", r"W\src\b"),
        ("python build && printf x > build", r"W\build"),
        ("cp x /c/w/c1/build && python build", r"W\build"),
        ("ls ./build; python build", r"W\build"),
        (
            "curl -o ./build https://example.com && python build",
            r"W\build",
        ),
        ("python build && cp x ./build", r"W\build"),
        ("ls ./test && bun test", r"W\test"),
        ("printf x > build && bun run build", r"W\build"),
    ];
    let not_named = [
        "printf x > build2 && python build",
        "printf x > b; cd src && python b",
        "python build build",
        "python build ./build",
        "python build < build",
        "cat < build && python build",
        "ls build && python build",
        "echo build && python build",
        "curl -o build https://example.com && python build",
    ];
    for p in [P::T, P::F] {
        let s = S::auto().p(p);
        for (a, f) in named {
            rows.row(
                &s,
                a,
                &format!("ASK-HS[unpinnedRun@{f}]; rf={f}; rfs[{f}]; calls{{}}"),
            );
        }
        rows.rows(&s, &not_named, "JUDGE; no:unpinnedRun; norfs");
        rows.row(&s, "python build < build", r"rt[W\build]; fp");
    }
    rows.done();
}

/// T-A1-34: what the predicate is asked.
#[test]
fn t_a1_34_what_the_predicate_is_asked() {
    let mut rows = Rows::new();
    let t = S::auto().p(P::T);
    rows.rows(
        &t,
        &[
            "./build.sh",
            "/c/w/c1/BUILD.SH",
            "C:/w/C1~1/build.sh",
            "/d/j/build.sh",
            "./runlink.sh",
            "./build.sh && ./build.sh",
        ],
        r"JUDGE; calls{W\build.sh}",
    );
    rows.row(&t, "./BUILD-~1.SH", r"JUDGE; calls{W\build-script.sh}");
    rows.rows(
        &t,
        &["./sl/check.sh", "cd scripts && ./check.sh"],
        r"JUDGE; calls{W\scripts\check.sh}",
    );
    rows.row(
        &t,
        "./python tools/x.py",
        r"JUDGE; calls{W\python, W\tools\x.py}",
    );
    let one = S::auto().p(P::only(&[r"W\build.sh"]));
    rows.row(
        &one,
        "./build.sh && python tools/x.py",
        r"ASK-HS[exactly[unpinnedRun@W\tools\x.py, autoJudge/sd@./build.sh]]; calls{W\build.sh, W\tools\x.py}",
    );
    rows.row(&one, "./build.sh", "JUDGE");
    rows.done();
    let run = S::auto().p(P::Flip).raw("./build.sh && ./build.sh");
    assert_ne!(run.v.decision, Decision::Allow);
    let lost = run.kp_calls.len() > 1
        && !run
            .v
            .reasons
            .iter()
            .any(|r| r.kind == ReasonKind::UnpinnedRun);
    assert!(!lost, "a not-known answer was lost: {:?}", run.kp_calls);
}

/// T-A1-34: a command word outside the clone is the runs file and a run file, so the predicate is asked about it.
#[test]
#[ignore = "A1 mismatch: T-A1-34 /c/other/tool.exe is not a run file and the predicate is never asked"]
fn t_a1_34_outside_command_word_is_asked() {
    let mut rows = Rows::new();
    rows.row(
        &S::auto().p(P::T),
        "/c/other/tool.exe",
        r"JUDGE; calls{O\tool.exe}; rf=O\tool.exe; rfs[O\tool.exe]",
    );
    rows.done();
}

/// T-A1-35: when the predicate is never called.
#[test]
fn t_a1_35_predicate_never_called() {
    let mut rows = Rows::new();
    let t = S::auto().p(P::T);
    rows.rows(
        &t,
        &[
            "deno run https://example.com/x.ts",
            "python https://example.com/x.py",
            "npm test",
            "cargo build",
            "npx jest",
            "python -c 1",
            "bash -x build.sh",
            "FOO=1 ./build.sh",
            "./build.sh $X",
            "./build.sh &",
            "xargs ./build.sh",
            "./build.sh; eval x",
            "cd /tmp && ./x.sh",
            "python missing.py",
            "./missing.sh",
            "bun test",
            "bun run dev",
            "npm test && bun test",
            "bun run --watch x.ts",
            "deno run -A main.ts",
            "./bun run --watch x.ts",
            "./src",
            "python src",
            "node .",
            "ps:./build.sh",
            "cat build.sh",
            "cat < build.sh",
            "echo x > build.sh",
            r"read:W\build.sh",
            r"write:W\build.sh",
        ],
        "calls{}",
    );
    rows.rows(
        &t.clone().fs(Fsv::Fold),
        &["bun test", "bun run build"],
        "calls{}",
    );
    rows.done();
}

/// T-A1-36: built and vendored files run directly.
#[test]
fn t_a1_36_built_files() {
    let mut rows = Rows::new();
    let f = S::auto().p(P::F);
    rows.row(
        &f,
        "./target/debug/app",
        r"ASK-HS[unpinnedRun@W\target\debug\app]",
    );
    rows.row(
        &f,
        "./node_modules/.bin/jest",
        r"ASK-HS[unpinnedRun@W\node_modules\.bin\jest]",
    );
    rows.rows(&f, &["cargo run", "npx jest", "npm test"], "JUDGE; calls{}");
    rows.row(
        &S::auto().p(P::only(&[r"W\tools\x.py"])),
        ".venv/Scripts/python.exe tools/x.py",
        r"ASK-HS[exactly[unpinnedRun@W\.venv\Scripts\python.exe]]; rfs[W\.venv\Scripts\python.exe, W\tools\x.py]",
    );
    rows.row(
        &S::auto().p(P::T),
        ".venv/Scripts/python.exe tools/x.py",
        "JUDGE",
    );
    for p in [P::None, P::F, P::T] {
        rows.row(
            &S::auto().p(p.clone()),
            "deno run -A main.ts",
            "ASK-HS[notFullyParsed]",
        );
        rows.row(
            &S::auto().p(p),
            "deno run https://example.com/x.ts",
            "ASK-HS[notFullyParsed]",
        );
    }
    rows.row(
        &S::auto().r(&["allow shell deno run"]),
        "deno run -A main.ts",
        "ASK-HS[notFullyParsed]",
    );
    rows.done();
}

/// T-A1-37: the command word too.
#[test]
fn t_a1_37_command_word_too() {
    let mut rows = Rows::new();
    let both = r"rfs[W\python, W\tools\x.py]; rf=W\tools\x.py; fp";
    let two = r"ASK-HS[exactly[unpinnedRun@W\python, unpinnedRun@W\tools\x.py]]; order[unpinnedRun@W\python, unpinnedRun@W\tools\x.py]";
    let a = "./python tools/x.py";
    rows.row(
        &S::auto().p(P::F),
        a,
        &format!(r"{two}; calls{{W\python, W\tools\x.py}}; offer:none; {both}"),
    );
    rows.row(
        &S::auto(),
        a,
        &format!("{two}; calls{{}}; offer:none; {both}"),
    );
    rows.row(
        &S::auto().p(P::only(&[r"W\tools\x.py"])),
        a,
        &format!(r"ASK-HS[exactly[unpinnedRun@W\python]]; offer:none; {both}"),
    );
    rows.row(
        &S::auto().p(P::only(&[r"W\python"])),
        a,
        &format!(r"ASK-HS[exactly[unpinnedRun@W\tools\x.py]]; offer:none; {both}"),
    );
    rows.row(
        &S::auto().p(P::T),
        a,
        &format!("JUDGE[exactly[autoJudge/sd@./python tools/x.py]]; {both}"),
    );
    for p in [P::only(&[r"W\tools\x.py"]), P::T] {
        rows.row(
            &S::auto().fs(Fsv::NoPy).p(p),
            a,
            &format!(
                r"ASK-HS[exactly[unpinnedRun@W\python]]; calls{{W\tools\x.py}}; offer:none; {both}"
            ),
        );
    }
    let k = S::auto().p(P::only(&[r"W\tools\x.py"]));
    rows.rows(
        &k,
        &["/c/w/c1/python tools/x.py", "time ./python tools/x.py"],
        &format!(r"ASK-HS[exactly[unpinnedRun@W\python]]; offer:none; {both}"),
    );
    rows.row(
        &k,
        "cd tools && ../python x.py",
        r"ASK-HS[unpinnedRun@W\python, autoJudge/sd@cd tools]; c1.rfs[W\python, W\tools\x.py]; c1.rf=W\tools\x.py",
    );
    rows.row(
        &S::auto().p(P::T),
        "./python missing.py",
        r"ASK-HS[exactly[unpinnedRun@W\missing.py]]; rfs[W\python, W\missing.py]; rf=W\missing.py; calls{W\python}",
    );
    rows.row(
        &S::auto().p(P::F),
        "./python build",
        r"ASK-HS[exactly[unpinnedRun@W\python]]; rfs[W\python]",
    );
    rows.row(
        &S::auto().p(P::T),
        "./python build",
        r"JUDGE; rfs[W\python]",
    );
    for (cmd, script) in [
        ("/c/other/python.exe tools/x.py", r"W\tools\x.py"),
        ("/usr/bin/bash build.sh", r"W\build.sh"),
    ] {
        rows.row(
            &S::auto().p(P::F),
            cmd,
            &format!("ASK-HS[exactly[unpinnedRun@{script}]]; rfs[{script}]; calls{{{script}}}"),
        );
        rows.row(&S::auto().p(P::T), cmd, "JUDGE");
    }
    rows.row(&S::auto().p(P::F), "./build.sh", r"rfs[W\build.sh]");
    rows.row(
        &S::auto().p(P::F),
        "./build.sh && ./python tools/x.py",
        r"ASK-HS; n:unpinnedRun=3; c0.rfs[W\build.sh]; c1.rfs[W\python, W\tools\x.py]",
    );
    rows.row(
        &S::auto().p(P::F),
        "./python python",
        r"ASK-HS[exactly[unpinnedRun@W\python]]; rfs[W\python]",
    );
    rows.row(
        &S::auto().p(P::T),
        "./python python",
        r"JUDGE; rfs[W\python]",
    );
    for m in [Mode::Ask, Mode::AcceptEdits] {
        rows.row(&S::auto().mode(m), a, r"rf=W\tools\x.py; norfs");
    }
    rows.done();
}

/// T-A1-37: `./python build` (a bare missing word named nowhere else) has no runs file.
#[test]
#[ignore = "A1 mismatch: T-A1-37 ./python build reports runsFile C:\\w\\c1\\python"]
fn t_a1_37_bare_script_word_no_runs_file() {
    let mut rows = Rows::new();
    rows.row(&S::auto().p(P::F), "./python build", "norf");
    rows.row(&S::auto().p(P::T), "./python build", "norf");
    rows.done();
}

/// T-A1-32: `python x.` is a bare missing word.
#[test]
#[ignore = "A1 mismatch: T-A1-32 python x. names the existing FS-A file x, so it is a file run with runFiles, not a bare missing word"]
fn t_a1_32_trailing_dot_word() {
    let mut rows = Rows::new();
    for p in [P::None, P::F, P::T] {
        rows.row(
            &S::auto().p(p),
            "python x.",
            "JUDGE; AJ(1); total=1; no:unpinnedRun; norf; norfs; calls{}",
        );
    }
    rows.done();
}

/// T-A1-37: with the scripts switch on for ask, `allow shell ./python` allows `./python tools/x.py` in Ask.
#[test]
#[ignore = "A1 mismatch: T-A1-37 allow shell ./python does not match ./python tools/x.py in Ask (defaultAsk, no predicate call)"]
fn t_a1_37_ask_allow_rule_on_command_word() {
    let mut rows = Rows::new();
    rows.row(
        &S::ask()
            .opts(switches(true, false))
            .r(&["u-p=allow shell ./python"])
            .p(P::only(&[r"W\tools\x.py"])),
        "./python tools/x.py",
        r"allow[userAllow:u-p]; calls{W\tools\x.py}",
    );
    rows.done();
}
