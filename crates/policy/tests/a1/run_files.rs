//! Run files: S2b to S2f and V2 (T-A1-69 to T-A1-72, T-A1-74, T-A1-75, T-A1-77 to T-A1-79).

use svapna_policy::{Mode, ParseCause};

use crate::harness::{Fsv, P, Rows, S, has_cause};

const PREDICATES: [P; 3] = [P::None, P::F, P::T];

/// A not-fully-parsed Auto row: no runFiles, each runsFile equal to Ask's, the interpreter cause.
fn nfp_parity(rows: &mut Rows, s: &S, a: &str, cause: bool) {
    let auto = s.raw(a);
    let ask = s.clone().mode(Mode::Ask).raw(a);
    let Some(x) = &auto.v.shell else {
        rows.fail(format!("{a}: no shell report"));
        return;
    };
    if x.commands.iter().any(|c| !c.run_files.is_empty()) {
        rows.fail(format!("{a}: runFiles in a not-fully-parsed action"));
    }
    let rf = |v: &svapna_policy::Verdict| -> Vec<Option<String>> {
        v.shell
            .iter()
            .flat_map(|s| &s.commands)
            .map(|c| c.runs_file.clone())
            .collect()
    };
    if rf(&auto.v) != rf(&ask.v) {
        rows.fail(format!(
            "{a}: runsFile {:?} in Auto, {:?} in Ask",
            rf(&auto.v),
            rf(&ask.v)
        ));
    }
    if cause && !has_cause(&auto.v, ParseCause::Interpreter) {
        rows.fail(format!("{a}: no interpreter ParseCause"));
    }
}

/// T-A1-69: `run` subcommands of `bun` and `deno`, file runs.
#[test]
fn t_a1_69_run_subcommands_file_runs() {
    let mut rows = Rows::new();
    let one = [
        "bun run x.ts",
        "deno run x.ts",
        "bun run x.ts --port 3000",
        "deno run x.ts -A",
        "time bun run x.ts",
        "bun run ./x.ts",
        "bun run /c/w/c1/x.ts",
        "BUN run x.ts",
        "bun.exe run x.ts",
        "BUN.exe run x.ts",
        "deno.cmd run x.ts",
    ];
    let f = r"W\x.ts";
    for a in one {
        let report = format!("rfs[{f}]; rf={f}");
        rows.row(
            &S::auto().p(P::F),
            a,
            &format!("ASK-HS[exactly[unpinnedRun@{f}]]; {report}; calls{{{f}}}"),
        );
        rows.row(
            &S::auto(),
            a,
            &format!("ASK-HS[exactly[unpinnedRun@{f}]]; {report}; calls{{}}"),
        );
        rows.row(
            &S::auto().p(P::T),
            a,
            &format!("JUDGE; AJ(1); {report}; calls{{{f}}}"),
        );
    }
    let b = "./bun run x.ts";
    let report = r"rfs[W\bun, W\x.ts]; rf=W\x.ts";
    let both = r"ASK-HS[exactly[unpinnedRun@W\bun, unpinnedRun@W\x.ts]]; order[unpinnedRun@W\bun, unpinnedRun@W\x.ts]";
    rows.row(
        &S::auto().p(P::F),
        b,
        &format!(r"{both}; {report}; calls{{W\bun, W\x.ts}}"),
    );
    rows.row(&S::auto(), b, &format!("{both}; {report}; calls{{}}"));
    rows.row(
        &S::auto().p(P::T),
        b,
        &format!(r"JUDGE; AJ(1); {report}; calls{{W\bun, W\x.ts}}"),
    );
    rows.row(
        &S::auto().p(P::only(&[r"W\x.ts"])),
        b,
        r"ASK-HS[exactly[unpinnedRun@W\bun]]",
    );
    rows.row(
        &S::auto().p(P::only(&[r"W\bun"])),
        b,
        r"ASK-HS[exactly[unpinnedRun@W\x.ts]]",
    );
    for p in PREDICATES {
        let s = S::auto().p(p);
        for (a, m) in [
            ("bun run missing.ts", r"W\missing.ts"),
            ("bun run ./dev", r"W\dev"),
            ("printf x > build && bun run build", r"W\build"),
        ] {
            rows.row(
                &s,
                a,
                &format!("ASK-HS[unpinnedRun@{m}]; calls{{}}; rfs[{m}]"),
            );
        }
        rows.rows(
            &s,
            &[
                "bun run dev",
                "bun run lint && bun run test",
                "bun test run x.ts",
                "node run x.ts",
                "npm run build",
            ],
            "JUDGE; no:unpinnedRun; norfs; calls{}",
        );
        rows.row(
            &s,
            "bun run",
            "JUDGE[exactly[autoJudge/sd@bun run]]; fp; norfs; calls{}",
        );
        rows.row(
            &s,
            "deno run",
            "JUDGE[exactly[autoJudge/sd@deno run]]; fp; norfs; calls{}",
        );
    }
    rows.done();
}

/// T-A1-69: folder script words, options, remote scripts and rules.
#[test]
fn t_a1_69_folders_options_rules() {
    let mut rows = Rows::new();
    for p in PREDICATES {
        let fold = S::auto().fs(Fsv::Fold).p(p.clone());
        rows.rows(
            &fold,
            &[
                "bun run build",
                "deno run build",
                "BUN.exe run build",
                "bun run src",
                "bun test",
                "deno task build",
            ],
            "JUDGE; AJ(1); no:unpinnedRun; norfs; norf; calls{}",
        );
        for (a, d) in [
            ("bun run ./src", r"W\src"),
            ("bun run ./build", r"W\build"),
            ("bun run build/", r"W\build"),
            ("deno run ./src", r"W\src"),
            ("bun run .", "W"),
        ] {
            rows.row(
                &fold,
                a,
                &format!("ASK-HS[exactly[unpinnedRun@{d}]]; rfs[{d}]; rf={d}; calls{{}}"),
            );
        }
        let s = S::auto().p(p.clone());
        let opts = [
            "bun run --watch x.ts",
            "bun run --hot x.ts",
            "deno run -A main.ts",
            "deno run --allow-net main.ts",
            "./bun run --watch x.ts",
        ];
        for a in opts {
            rows.row(&s, a, "ASK-HS[notFullyParsed]; nfp; no:autoJudge; no:unpinnedRun; calls{}; offer:none; cause:interpreter");
            nfp_parity(&mut rows, &s, a, true);
        }
        rows.rows(
            &s,
            &[
                "bun --silent run x.ts",
                "deno -q run x.ts",
                "deno run https://example.com/x.ts",
                "bun run https://example.com/x.ts",
            ],
            "ASK-HS[notFullyParsed]",
        );
    }
    let fold = S::auto().fs(Fsv::Fold);
    rows.row(
        &fold.clone().p(P::only(&[r"W\bun"])),
        "./bun run build",
        r"JUDGE; rfs[W\bun]; calls{W\bun}",
    );
    rows.row(
        &fold.p(P::F),
        "./bun run build",
        r"ASK-HS[exactly[unpinnedRun@W\bun]]",
    );
    let br = S::auto().r(&["u-br=allow shell bun run"]);
    rows.row(
        &br.clone().p(P::F),
        "bun run x.ts",
        r"ASK-HS[unpinnedRun@W\x.ts]; ev[u-br]",
    );
    rows.row(&br, "bun run --watch x.ts", "ASK-HS[notFullyParsed]; ev[]");
    rows.row(
        &br.clone().mode(Mode::Ask),
        "bun run --watch x.ts",
        "allow[userAllow:u-br]",
    );
    let deny = S::auto().r(&["u-d=deny shell bun run"]);
    rows.row(&deny, "bun run --watch x.ts", "DENY[userDeny]");
    rows.row(
        &deny.mode(Mode::Ask),
        "bun run --watch x.ts",
        "deny[userDeny]",
    );
    for m in [Mode::Ask, Mode::AcceptEdits] {
        rows.row(&S::auto().mode(m), "bun run x.ts", "norf; no:unpinnedRun");
        rows.rows(
            &S::auto().mode(m),
            &["bun run --watch x.ts", "deno run -A main.ts"],
            "no:notFullyParsed",
        );
        rows.rows(
            &S::auto().fs(Fsv::Fold).mode(m),
            &["bun run build", "bun test", "bun run ./src"],
            "no:unpinnedRun",
        );
    }
    rows.done();
}

/// T-A1-70: folders are always `unpinnedRun`.
#[test]
fn t_a1_70_folders_always_stop() {
    let mut rows = Rows::new();
    let stops: [(&str, &str); 13] = [
        ("./src", r"W\src"),
        ("/c/w/c1/src", r"W\src"),
        ("./src/", r"W\src"),
        ("python src/", r"W\src"),
        ("python ./src", r"W\src"),
        ("python src", r"W\src"),
        ("node .", "W"),
        ("bash scripts", r"W\scripts"),
        ("node tools", r"W\tools"),
        ("cd src && python gen", r"W\src\gen"),
        ("./inlink", r"W\src"),
        ("ruby tools", r"W\tools"),
        ("python src", r"W\src"),
    ];
    for p in PREDICATES {
        let s = S::auto().p(p.clone());
        for (a, d) in stops {
            rows.row(
                &s,
                a,
                &format!("ASK-HS[unpinnedRun@{d}]; n:unpinnedRun=1; calls{{}}; rf={d}; rfs[{d}]"),
            );
        }
        let fold = S::auto().fs(Fsv::Fold).p(p.clone());
        for (a, d) in [
            ("python test", r"W\test"),
            ("node build", r"W\build"),
            ("python build", r"W\build"),
        ] {
            rows.row(
                &fold,
                a,
                &format!("ASK-HS[exactly[unpinnedRun@{d}]]; calls{{}}; rfs[{d}]"),
            );
        }
        let judged = [
            "bun test",
            "bun run build",
            "deno run build",
            "BUN.exe test",
            "bun.exe test",
            "BUN test",
            "deno.cmd run build",
            "Deno.EXE run build",
            "bun src",
            "bun scripts",
            "bun run src",
            "time bun test",
            "timeout 5 bun run build",
            "deno task build",
        ];
        rows.rows(
            &fold,
            &judged,
            "JUDGE; AJ(1); total=1; no:unpinnedRun; norf; norfs; fp; calls{}",
        );
        rows.row(
            &fold,
            "cp x ./test && bun test",
            "JUDGE; no:unpinnedRun; norfs; calls{}",
        );
        rows.row(
            &fold,
            "bun test && bun run build",
            "JUDGE[exactly[autoJudge/sd@bun test, autoJudge/sd@bun run build]]; norfs",
        );
        for fsv in [Fsv::A, Fsv::Fold] {
            let s = S::auto().fs(fsv).p(p.clone());
            for (a, d) in [
                ("bun run ./src", r"W\src"),
                ("bun run src/", r"W\src"),
                ("bun run ./src/", r"W\src"),
                ("deno run ./src", r"W\src"),
                ("bun ./src", r"W\src"),
                ("bun src/", r"W\src"),
                ("bun /c/w/c1/src", r"W\src"),
                ("bun ./tools", r"W\tools"),
                ("bun .", "W"),
                ("bun run .", "W"),
                ("deno run .", "W"),
                ("bun run src/gen", r"W\src\gen"),
                ("deno run ./src/gen", r"W\src\gen"),
                ("time bun run ./src", r"W\src"),
            ] {
                rows.row(
                    &s,
                    a,
                    &format!("ASK-HS[exactly[unpinnedRun@{d}]]; rfs[{d}]; rf={d}; calls{{}}"),
                );
            }
            rows.row(
                &s,
                "bun test && python src",
                r"ASK-HS[exactly[unpinnedRun@W\src, autoJudge/sd@bun test]]; calls{}",
            );
        }
        for (a, d) in [
            ("bun ./test", r"W\test"),
            ("bun run ./build", r"W\build"),
            ("bun run build/", r"W\build"),
            ("deno run ./build", r"W\build"),
        ] {
            rows.row(
                &fold,
                a,
                &format!("ASK-HS[exactly[unpinnedRun@{d}]]; rfs[{d}]; rf={d}; calls{{}}"),
            );
        }
        rows.row(&S::auto().p(p), "bun test", "JUDGE; AJ(1)");
    }
    let fold = S::auto().fs(Fsv::Fold);
    rows.row(
        &fold.clone().p(P::T),
        "./bun run build",
        r"JUDGE; rfs[W\bun]; calls{W\bun}",
    );
    rows.row(
        &fold.clone().p(P::F),
        "./bun run build",
        r"ASK-HS[exactly[unpinnedRun@W\bun]]",
    );
    rows.row(
        &fold,
        "./bun run build",
        r"ASK-HS[exactly[unpinnedRun@W\bun]]",
    );
    rows.row(
        &fold.clone().p(P::F),
        "./bun run ./src",
        r"ASK-HS[exactly[unpinnedRun@W\bun, unpinnedRun@W\src]]; order[unpinnedRun@W\bun, unpinnedRun@W\src]; rfs[W\bun, W\src]",
    );
    rows.row(
        &fold.clone().p(P::only(&[r"W\bun"])),
        "./bun run ./src",
        r"ASK-HS[exactly[unpinnedRun@W\src]]",
    );
    rows.row(
        &fold.clone().p(P::T),
        "./bun run ./src",
        r"ASK-HS[exactly[unpinnedRun@W\src]]",
    );
    rows.row(
        &fold.clone().r(&["u-bt=allow shell bun test"]),
        "bun test",
        "JUDGE; ev[u-bt]; offer:none",
    );
    rows.row(
        &fold.clone().r(&["u-d=deny shell bun test"]),
        "bun test",
        "DENY[userDeny]",
    );
    rows.row(
        &fold.clone().r(&["u-a=ask shell bun test"]),
        "bun test",
        "ASK[userAsk]",
    );
    let br = S::auto().fs(Fsv::Fold).r(&["u-br=allow shell bun run"]);
    rows.row(&br, "bun run ./src", r"ASK-HS[unpinnedRun@W\src]; ev[u-br]");
    rows.row(&br, "bun run build", "JUDGE; ev[u-br]");
    for m in [Mode::Ask, Mode::AcceptEdits] {
        for fsv in [Fsv::A, Fsv::Fold] {
            rows.rows(
                &S::auto().fs(fsv).mode(m),
                &[
                    "./src",
                    "python src",
                    "node .",
                    "bun run ./src",
                    "bun test",
                    "bun run build",
                    "python test",
                ],
                "no:unpinnedRun",
            );
            rows.rows(
                &S::auto().fs(fsv).mode(m),
                &["python src", "node .", "bash scripts"],
                "norf",
            );
        }
    }
    rows.done();
}

/// T-A1-71: `runFiles` by mode.
#[test]
fn t_a1_71_run_files_by_mode() {
    let mut rows = Rows::new();
    let auto: [(&str, &str); 11] = [
        ("npm test", "norfs; norf"),
        ("python build", "norfs; norf"),
        ("bun test", "norfs; norf"),
        ("cargo run", "norfs; norf"),
        ("./build.sh", r"rfs[W\build.sh]; rf=W\build.sh"),
        ("python tools/x.py", r"rfs[W\tools\x.py]; rf=W\tools\x.py"),
        (
            "./python tools/x.py",
            r"rfs[W\python, W\tools\x.py]; rf=W\tools\x.py",
        ),
        ("./bun run x.ts", r"rfs[W\bun, W\x.ts]; rf=W\x.ts"),
        ("bun run x.ts", r"rfs[W\x.ts]; rf=W\x.ts"),
        ("python missing.py", r"rfs[W\missing.py]; rf=W\missing.py"),
        (
            "./build.sh && ./python tools/x.py && npm test",
            r"c0.rfs[W\build.sh]; c1.rfs[W\python, W\tools\x.py]; c2.norfs",
        ),
    ];
    let ask: [(&str, &str); 7] = [
        ("npm test", "norf"),
        ("./build.sh", r"rf=W\build.sh"),
        ("python tools/x.py", r"rf=W\tools\x.py"),
        ("./python tools/x.py", r"rf=W\tools\x.py"),
        ("bun run x.ts", "norf"),
        ("python missing.py", "norf"),
        ("cargo run", "norf"),
    ];
    for p in PREDICATES {
        for (a, e) in auto {
            rows.row(&S::auto().p(p.clone()), a, e);
        }
        let fold = S::auto().fs(Fsv::Fold).p(p.clone());
        rows.rows(&fold, &["bun test", "bun run build"], "norfs; norf");
        for (a, d) in [
            ("bun run ./src", r"W\src"),
            ("bun ./src", r"W\src"),
            ("python src", r"W\src"),
            ("node .", "W"),
        ] {
            rows.row(&S::auto().p(p.clone()), a, &format!("rfs[{d}]; rf={d}"));
        }
        for a in [
            "./build.sh && python -c 1",
            "./python tools/x.py; eval x",
            "./bun run --watch x.ts",
            "deno run https://example.com/x.ts",
        ] {
            rows.row(&S::auto().p(p.clone()), a, "norfs; nfp");
            nfp_parity(&mut rows, &S::auto().p(p.clone()), a, false);
        }
    }
    for m in [Mode::Ask, Mode::AcceptEdits] {
        for (a, e) in ask {
            rows.row(&S::auto().mode(m), a, &format!("{e}; norfs"));
        }
        rows.row(
            &S::auto()
                .mode(m)
                .opts(crate::harness::switches(true, true))
                .p(P::F),
            "./python tools/x.py",
            "norfs",
        );
        rows.row(&S::auto().mode(m), "ps:./build.sh", "norfs");
    }
    rows.done();
}

/// T-A1-72: URL script words.
#[test]
fn t_a1_72_url_script_words() {
    let mut rows = Rows::new();
    let urls = [
        "deno run https://example.com/x.ts",
        "python https://example.com/x.py",
        "node https://example.com/a.js",
        "bash https://example.com/i.sh",
        "bun run https://example.com/x.ts",
        "BUN.exe run https://example.com/x.ts",
        "deno run -A https://example.com/x.ts",
        "python file:///c/w/c1/tools/x.py",
        "npm test && python https://example.com/x.py",
    ];
    for p in PREDICATES {
        let s = S::auto().p(p.clone());
        for a in urls {
            rows.row(&s, a, "ASK-HS[notFullyParsed]; nfp; no:autoJudge; no:unpinnedRun; calls{}; offer:none; cause:interpreter; norfs");
            nfp_parity(&mut rows, &s, a, true);
        }
    }
    for m in [Mode::Ask, Mode::AcceptEdits] {
        rows.rows(&S::auto().mode(m), &urls[..8], "no:notFullyParsed; norfs");
    }
    let t = S::auto().p(P::T);
    rows.row(
        &t,
        "python tools/x.py https://example.com",
        r"JUDGE; rfs[W\tools\x.py]",
    );
    rows.row(
        &t,
        "deno run x.ts https://example.com",
        r"JUDGE; rfs[W\x.ts]",
    );
    rows.rows(
        &t,
        &[
            "curl https://example.com",
            "npm install https://example.com/x.tgz",
        ],
        "JUDGE; AJ(1)",
    );
    let dr = S::auto().r(&["u-dr=allow shell deno run"]);
    rows.row(
        &dr,
        "deno run https://example.com/x.ts",
        "ASK-HS[notFullyParsed]; ev[]",
    );
    rows.done();
}

/// T-A1-74: script words P2.1 A1 doesn't treat as paths (S2f, A1-A17), on FS-A-RUN.
#[test]
fn t_a1_74_script_words_not_paths() {
    let mut rows = Rows::new();
    for (a, f) in [
        ("node @scope/x.js", r"W\@scope\x.js"),
        ("python name@1.py", r"W\name@1.py"),
    ] {
        rows.row(
            &S::auto().fs(Fsv::Run).p(P::F),
            a,
            &format!("ASK-HS[exactly[unpinnedRun@{f}]]; fp; offer:none; calls{{{f}}}; rfs[{f}]"),
        );
        rows.row(
            &S::auto().fs(Fsv::Run),
            a,
            &format!("ASK-HS[exactly[unpinnedRun@{f}]]; calls{{}}; rfs[{f}]"),
        );
        rows.row(
            &S::auto().fs(Fsv::Run).p(P::T),
            a,
            &format!("JUDGE; AJ(1); total=1; calls{{{f}}}; rfs[{f}]"),
        );
    }
    for a in ["node @scope/x.js", "python name@1.py"] {
        let s = S::auto().fs(Fsv::Run).p(P::T);
        let auto = s.raw(a);
        let ask = s.clone().mode(Mode::Ask).raw(a);
        let rf = |v: &svapna_policy::Verdict| {
            v.shell
                .iter()
                .flat_map(|x| &x.commands)
                .map(|c| c.runs_file.clone())
                .collect::<Vec<_>>()
        };
        if rf(&auto.v) != rf(&ask.v) {
            rows.fail(format!(
                "{a}: runsFile {:?} in Auto, {:?} in Ask (S2f: the word is in runFiles only)",
                rf(&auto.v),
                rf(&ask.v)
            ));
        }
    }
    for p in PREDICATES {
        let s = S::auto().fs(Fsv::Run).p(p);
        rows.rows(
            &s,
            &["python /dev/stdin", "node /dev/stdin"],
            "ASK-HS[notFullyParsed]; nfp; cause:interpreter; no:autoJudge; no:unpinnedRun; norfs; calls{}; offer:none",
        );
        rows.rows(
            &s,
            &["deno run npm:chalk@5.3.0", "bun run test:unit"],
            "JUDGE; AJ(1); total=1; no:unpinnedRun; norfs; calls{}",
        );
    }
    rows.done();
}

/// T-A1-75: a wrapper word given as a path inside the clone is a run file (S2c, A1-A18).
#[test]
fn t_a1_75_wrapper_words() {
    let mut rows = Rows::new();
    let run = |p: P| S::auto().fs(Fsv::Run).p(p);
    rows.row(
        &run(P::F),
        "./time ls",
        r"ASK-HS[exactly[unpinnedRun@W\time]]; fp; offer:none; calls{W\time}; rfs[W\time]",
    );
    rows.row(
        &run(P::T),
        "./time ls",
        r"JUDGE; AJ(1); total=1; calls{W\time}; rfs[W\time]",
    );
    rows.row(
        &S::auto().p(P::T),
        "./time ls",
        r"ASK-HS[exactly[unpinnedRun@W\time]]; calls{}; rfs[W\time]",
    );
    for p in PREDICATES {
        rows.row(
            &run(p),
            "time ls",
            "JUDGE; AJ(1); total=1; no:unpinnedRun; norfs; calls{}",
        );
    }
    rows.row(
        &run(P::F),
        "./nice ./build.sh",
        r"ASK-HS[exactly[unpinnedRun@W\nice, unpinnedRun@W\build.sh]]; order[unpinnedRun@W\nice, unpinnedRun@W\build.sh]; calls{W\nice, W\build.sh}; rfs[W\nice, W\build.sh]",
    );
    rows.row(
        &run(P::only(&[r"W\build.sh"])),
        "./nice ./build.sh",
        r"ASK-HS[exactly[unpinnedRun@W\nice]]; rfs[W\nice, W\build.sh]",
    );
    rows.row(
        &run(P::T),
        "./nice ./build.sh",
        r"JUDGE; AJ(1); total=1; calls{W\nice, W\build.sh}; rfs[W\nice, W\build.sh]",
    );
    for m in [Mode::Ask, Mode::AcceptEdits] {
        rows.row(&run(P::F).mode(m), "./time ls", "norfs; calls{}");
    }
    rows.done();
}

/// T-A1-77: wrapper and command words outside the clone, and words the resolver refuses (S2c's last sentences, A1-A18, Z6).
#[test]
fn t_a1_77_outside_and_unresolvable_words() {
    let mut rows = Rows::new();
    let run = |p: P| S::auto().fs(Fsv::Run).p(p);
    rows.row(
        &run(P::F),
        "/c/other/time ls",
        r"ASK-HS[exactly[unpinnedRun@O\time]]; fp; offer:none; calls{O\time}; rfs[O\time]",
    );
    rows.row(
        &run(P::None),
        "/c/other/time ls",
        r"ASK-HS[exactly[unpinnedRun@O\time]]; calls{}; rfs[O\time]",
    );
    rows.row(
        &run(P::T),
        "/c/other/time ls",
        r"JUDGE; AJ(1); total=1; calls{O\time}; rfs[O\time]",
    );
    rows.row(
        &S::auto().p(P::T),
        "/c/other/time ls",
        r"ASK-HS[exactly[unpinnedRun@O\time]]; calls{}; rfs[O\time]",
    );
    rows.row(
        &S::auto().p(P::T),
        "/usr/bin/time -v make",
        "ASK-HS; calls{}",
    );
    let refused = [
        "//server/share/time ls",
        "//server/share/tool.exe",
        r"'\server\share\tool.exe' x",
        "npm test && //server/share/tool.exe",
    ];
    let denied = [
        "//server/share/time cat .env",
        "//server/share/tool.exe; cat .env",
    ];
    for p in PREDICATES {
        rows.rows(
            &S::auto().p(p.clone()),
            &refused,
            "ASK-HS[notFullyParsed]; nfp; cause:interpreter; no:autoJudge; no:unpinnedRun; norfs; calls{}; offer:none",
        );
        rows.rows(&S::auto().p(p), &denied, "DENY[secretFile]; calls{}");
    }
    for m in [Mode::Ask, Mode::AcceptEdits, Mode::Auto] {
        for a in refused.iter().chain(&denied) {
            let v = S::auto().mode(m).raw(a).v;
            let want = m == Mode::Auto && !denied.contains(a);
            if has_cause(&v, ParseCause::Interpreter) != want {
                rows.fail(format!(
                    "{m:?} {a}: interpreter issue present is not {want}"
                ));
            }
        }
    }
    rows.done();
}

/// T-A1-78: A1-A19's acceptance list for folders (S2b) on FS-A-FOLD; T-A1-70 holds the full table.
#[test]
fn t_a1_78_folders_acceptance() {
    let mut rows = Rows::new();
    for p in PREDICATES {
        let s = S::auto().fs(Fsv::Fold).p(p);
        for (a, f) in [
            ("python src", r"W\src"),
            ("node .", "W"),
            ("./src", r"W\src"),
        ] {
            rows.row(
                &s,
                a,
                &format!("ASK-HS[exactly[unpinnedRun@{f}]]; calls{{}}; rfs[{f}]"),
            );
        }
        rows.rows(
            &s,
            &["bun test", "bun run build"],
            "JUDGE; AJ(1); total=1; no:unpinnedRun; norfs; calls{}",
        );
        rows.row(&s, "bun run ./src", r"ASK-HS[unpinnedRun@W\src]; calls{}");
    }
    rows.done();
}

/// T-A1-77: with an O1 deny, Auto keeps the parse report Ask gives for a refused command or wrapper word (V2: only S2c's own issue is dropped).
#[test]
fn t_a1_77_deny_keeps_parse_report() {
    let mut rows = Rows::new();
    for a in [
        "//server/share/tool.exe; cat .env",
        "//server/share/time cat .env",
    ] {
        let auto = S::auto().raw(a).v;
        let ask = S::ask().raw(a).v;
        let parse = |v: &svapna_policy::Verdict| {
            v.shell.as_ref().map(|x| (x.fully_parsed, x.issues.clone()))
        };
        if parse(&auto) != parse(&ask) {
            rows.fail(format!(
                "{a}: Auto {:?}, Ask {:?}",
                parse(&auto),
                parse(&ask)
            ));
        }
    }
    rows.done();
}

/// T-A1-79: a script word that fails to resolve is refused or not fully parsed, except a stream-shaped word after bare `bun` or `deno` (S2f, Paril, 11 Dec), on FS-A-RUN.
#[test]
fn t_a1_79_script_words_that_fail_to_resolve() {
    let mut rows = Rows::new();
    let nfp = "ASK-HS[notFullyParsed]; nfp; cause:interpreter; no:autoJudge; no:unpinnedRun; norfs; calls{}; offer:none";
    let refused = [
        "python foo.py:evil",
        "node a.js:ads",
        "node @e/x.js",
        "./bun run test:unit",
    ];
    for p in PREDICATES {
        let s = S::auto().fs(Fsv::Run).p(p);
        rows.rows(&s, &refused, nfp);
        rows.row(
            &s,
            "node @r/x.js",
            "DENY[refusedPath]; no:autoJudge; norfs; calls{}",
        );
        rows.rows(
            &s,
            &["deno run npm:chalk@5.3.0", "bun run test:unit"],
            "JUDGE; AJ(1); total=1; no:unpinnedRun; norfs; calls{}",
        );
    }
    for m in [Mode::Ask, Mode::AcceptEdits] {
        for a in refused.iter().chain(&["node @r/x.js"]) {
            let v = S::auto().fs(Fsv::Run).mode(m).raw(a).v;
            if has_cause(&v, ParseCause::Interpreter)
                || v.reasons
                    .iter()
                    .any(|r| r.kind == svapna_policy::ReasonKind::RefusedPath)
            {
                rows.fail(format!("{m:?} {a}: S2f's refusal outside Auto"));
            }
        }
    }
    rows.done();
}
