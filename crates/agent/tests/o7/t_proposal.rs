//! `propose_project_config`: T-O7-53 to 57, 59 to 62, 64 to 66.

use serde_json::{Map, Value, json};
use svapna_agent::tools::propose::{ACCEPTED, check, display, is_refused_char};
use svapna_agent::tools::{onboarding_declarations, validate_onboarding};
use svapna_agent::{ProjectConfigBook, RunOutcome, config_from_wire};
use svapna_protocol::{
    MAX_CHECK_NAME_CHARS, MAX_CHECKS, MAX_COMMAND_CHARS, MAX_GLOB_CHARS, MAX_GLOBS,
    MAX_INSTALL_CHARS, ProjectCheck, ProjectConfig, ProjectConfigProposal,
};

use crate::fix::{self, HOST_DIR, HOST_FILE, pbad, pmax, pv, pv2, stored_form};
use crate::r_run::{NR_I, not_run};
use crate::scan::{self, PFX};
use crate::script::*;
use crate::world::*;

const GLOB_LISTS: [&str; 4] = ["testFiles", "checkConfig", "criticalPaths", "copyIgnored"];

pub fn args(v: &Value) -> Map<String, Value> {
    v.as_object().expect("an object").clone()
}

fn one_check(name: &str, command: &str) -> Value {
    json!({ "test": [{ "name": name, "command": command }] })
}

fn many_checks(count: usize) -> Vec<Value> {
    (0..count)
        .map(|i| json!({ "name": format!("n{i}"), "command": "x" }))
        .collect()
}

/// T-O7-53 (T1): a proposal is no action: no verdict and no `permission` record.
#[tokio::test]
async fn t53_not_an_action() {
    let w = W::r("t53");
    let ran = w.ob(vec![one(pr(pv()))]).await;
    assert!(ran.engine.is_empty() && ran.permissions().is_empty());
    assert_eq!(ran.log("toolCall").len(), 1);
    assert_eq!(ran.log("toolCall")[0]["args"], pv());
    assert_eq!(ran.log("toolCall")[0]["outcome"], "ok");
}

/// T-O7-54 (T2, T3, P5): exactly the fields and caps, closed at every level.
#[test]
fn t54_the_schema() {
    let all = onboarding_declarations();
    let names: Vec<&str> = all.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, scan::TOOLS);
    let schema = &all[3].parameters;
    let keys = |v: &Value| -> Vec<String> {
        let mut k: Vec<String> = args(v).keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["additionalProperties"], false);
    assert!(schema.get("required").is_none_or(|r| r == &json!([])));
    assert_eq!(
        keys(&schema["properties"]),
        [
            "checkConfig",
            "constraint",
            "copyIgnored",
            "criticalPaths",
            "install",
            "test",
            "testFiles"
        ]
    );
    for list in ["test", "constraint"] {
        let p = &schema["properties"][list];
        assert_eq!(
            (&p["type"], &p["maxItems"]),
            (&json!("array"), &json!(MAX_CHECKS))
        );
        let item = &p["items"];
        assert_eq!(item["additionalProperties"], false);
        assert_eq!(item["required"], json!(["name", "command"]));
        assert_eq!(keys(&item["properties"]), ["command", "name"]);
        for (field, max) in [
            ("name", MAX_CHECK_NAME_CHARS),
            ("command", MAX_COMMAND_CHARS),
        ] {
            let f = &item["properties"][field];
            assert_eq!(
                (&f["type"], &f["minLength"], &f["maxLength"]),
                (&json!("string"), &json!(1), &json!(max))
            );
        }
    }
    for list in GLOB_LISTS {
        let p = &schema["properties"][list];
        assert_eq!(
            (&p["type"], &p["maxItems"]),
            (&json!("array"), &json!(MAX_GLOBS))
        );
        let item = &p["items"];
        assert_eq!(
            (&item["type"], &item["minLength"], &item["maxLength"]),
            (&json!("string"), &json!(1), &json!(MAX_GLOB_CHARS))
        );
    }
    let install = &schema["properties"]["install"];
    assert_eq!(
        (
            &install["type"],
            &install["minLength"],
            &install["maxLength"]
        ),
        (&json!("string"), &json!(1), &json!(MAX_INSTALL_CHARS))
    );
    assert_eq!(
        (MAX_CHECKS, MAX_CHECK_NAME_CHARS, MAX_COMMAND_CHARS),
        (20, 80, 500)
    );
    assert_eq!(
        (MAX_GLOBS, MAX_GLOB_CHARS, MAX_INSTALL_CHARS),
        (200, 300, 500)
    );
}

/// T-O7-55's rows, each with the argument path T4 names for it.
fn schema_rows() -> Vec<(Value, &'static str)> {
    let n = |c: usize, what: &str| what.repeat(c);
    let mut rows = vec![
        (one_check("a", &n(501, "c")), "/test/0/command"),
        (one_check("a", ""), "/test/0/command"),
        (json!({ "install": "" }), "/install"),
        (json!({ "install": null }), "/install"),
        (json!({ "criteria": "x" }), "/criteria"),
        (json!({ "defaultMode": "auto" }), "/defaultMode"),
        (json!({ "gateRetries": 3 }), "/gateRetries"),
        (json!({ "escalation": "ask" }), "/escalation"),
        (json!({ "reviewMinimum": "approve" }), "/reviewMinimum"),
        (json!({ "preferences": [] }), "/preferences"),
        (json!({ "description": "x" }), "/description"),
        (json!({ "runWithoutAsking": true }), "/runWithoutAsking"),
        (
            json!({ "test": [{ "name": "a", "command": "x", "folder": "src" }] }),
            "/test/0/folder",
        ),
        (
            json!({ "constraint": [{ "name": "a", "command": "x", "timeoutMinutes": 5 }] }),
            "/constraint/0/timeoutMinutes",
        ),
        (json!({ "test": many_checks(21) }), "/test"),
        (json!({ "constraint": many_checks(21) }), "/constraint"),
        (
            json!({ "test": [{ "name": "a", "command": 5 }] }),
            "/test/0/command",
        ),
        (json!({ "test": { "name": "a", "command": "x" } }), "/test"),
        (json!({ "test": ["npm test"] }), "/test/0"),
        (one_check(&n(81, "a"), "x"), "/test/0/name"),
        (one_check("", "x"), "/test/0/name"),
        (json!({ "test": [{ "name": "a" }] }), "/test/0/command"),
        (json!({ "install": ["npm ci"] }), "/install"),
    ];
    for (list, at, first) in [
        ("testFiles", "/testFiles", "/testFiles/0"),
        ("checkConfig", "/checkConfig", "/checkConfig/0"),
        ("criticalPaths", "/criticalPaths", "/criticalPaths/0"),
        ("copyIgnored", "/copyIgnored", "/copyIgnored/0"),
    ] {
        rows.push((json!({ list: vec!["a"; 201] }), at));
        rows.push((json!({ list: [n(301, "a")] }), first));
        rows.push((json!({ list: [""] }), first));
        rows.push((json!({ list: null }), at));
    }
    rows
}

/// T-O7-55 (T3, R4): what breaks the schema is a re-ask, and nothing of that turn runs.
#[tokio::test]
async fn t55_schema_failures() {
    let w = W::r("t55");
    for (row, _) in schema_rows() {
        let turn = calls([rf("README.md"), pr(row.clone())]);
        let ran = w.ob(vec![turn, one(pr(pv()))]).await;
        let results = ran.results();
        assert_eq!(results[0], not_run(NR_I), "{row}");
        assert_eq!(results[1].0, "error", "{row}");
        assert!(
            !results[1].1.contains("not accepted"),
            "T4 never ran: {row}"
        );
        assert_eq!(
            scan::of(&ran.seen.messages, "layer1Reask").len(),
            1,
            "{row}"
        );
        assert!(ran.engine.is_empty());
        ran.proposed(&pv(), 2);
    }
}

#[track_caller]
fn refused_at(value: &Value, at: &str) {
    let problems = check(&args(value)).expect_err("refused");
    let want = format!("at {at}: ");
    assert!(
        problems
            .iter()
            .any(|p| p.starts_with(&want) && p.len() > want.len()),
        "{at} in {problems:?}"
    );
}

/// T-O7-56 (T4): the value check alone refuses every schema case too.
#[test]
fn t56_the_check_stands_alone() {
    for (row, at) in schema_rows() {
        refused_at(&row, at);
        assert!(validate_onboarding("propose_project_config", &args(&row)).is_err());
    }
    for good in [pv(), pv2(), pmax('a'), json!({})] {
        let proposal = check(&args(&good)).expect("accepted");
        assert_eq!(
            serde_json::to_value(proposal).expect("json"),
            stored_form(&good)
        );
    }
}

type Row = (Value, Vec<&'static str>);

/// T-O7-57's rows: the value and every path its one error names.
fn value_rows() -> Vec<Row> {
    let command = |c: &str| (one_check("a", c), vec!["/test/0/command"]);
    let globs = |list: &str, at: &'static str, all: &[&str]| -> Vec<Row> {
        all.iter()
            .map(|g| (json!({ list: [g] }), vec![at]))
            .collect()
    };
    let mut rows = vec![
        command("a\nb"),
        command("a\rb"),
        command("a\r\nb"),
        command("a\n"),
        command("   "),
        command("a\tb"),
        (json!({ "install": "  " }), vec!["/install"]),
        (json!({ "install": "npm ci\nnode x" }), vec!["/install"]),
        (
            json!({ "test": [{ "name": "unit", "command": "x" }], "constraint": [{ "name": "unit", "command": "y" }] }),
            vec!["/constraint/0/name"],
        ),
        (
            json!({ "test": [{ "name": "unit", "command": "x" }, { "name": "unit", "command": "y" }] }),
            vec!["/test/1/name"],
        ),
        (one_check("unit ", "x"), vec!["/test/0/name"]),
        (one_check(" unit", "x"), vec!["/test/0/name"]),
        (one_check("a\nb", "x"), vec!["/test/0/name"]),
    ];
    rows.extend(globs(
        "testFiles",
        "/testFiles/0",
        &["..", "a/../b", r"a\..\b", "!x", "[abc"],
    ));
    rows.extend(globs(
        "criticalPaths",
        "/criticalPaths/0",
        &["~", "~/x", r"~\x", "C:/x", "C:foo", "a:b"],
    ));
    rows.extend(globs(
        "checkConfig",
        "/checkConfig/0",
        &["/", "\\", "/.", "a//b", r"\\host\share", "//host/share"],
    ));
    rows.extend(globs(
        "copyIgnored",
        "/copyIgnored/0",
        &[" test/**", "test/** "],
    ));
    for c in [
        '\u{202E}',
        '\u{200B}',
        '\u{85}',
        '\u{2028}',
        '\u{2029}',
        '\u{AD}',
        '\u{180E}',
        '\u{3164}',
        '\u{A0}',
        '\u{3000}',
        '\u{2800}',
        '\u{34F}',
        '\u{FE0F}',
        '\u{E0041}',
        '\u{E000}',
        '\u{FDD0}',
        '\u{0}',
        '\u{1B}',
        '\u{7F}',
        '\u{FEFF}',
        '\u{2066}',
    ] {
        rows.push(command(&format!("npm{c}test")));
    }
    rows.push((
        json!({
            "test": [{ "name": "unit", "command": "a\nb" }],
            "constraint": [{ "name": "unit", "command": "x" }],
            "criticalPaths": ["a", "b", "c\u{202E}d"]
        }),
        vec!["/test/0/command", "/constraint/0/name", "/criticalPaths/2"],
    ));
    rows
}

/// T-O7-57 (T4, R9): what breaks a value rule is one stored error naming each path, and the run goes on.
#[tokio::test]
async fn t57_value_failures() {
    let w = W::r("t57");
    for rows in value_rows().chunks(6) {
        let mut script: Vec<Reply> = rows.iter().map(|(v, _)| one(pr(v.clone()))).collect();
        script.push(one(pr(pv())));
        let ran = w.ob(script).await;
        for ((value, paths), (outcome, text)) in rows.iter().zip(ran.results()) {
            assert_eq!(outcome, "error", "{value}");
            for at in paths {
                assert!(text.contains(&format!("at {at}: ")), "{at}: {text}");
            }
            assert!(!text.contains(is_refused_char), "repeats it: {text:?}");
        }
        assert!(scan::of(&ran.seen.messages, "layer1Reask").is_empty());
        ran.proposed(&pv(), rows.len() + 1);
    }
    let tabbed = ProjectConfig {
        test: vec![ProjectCheck {
            name: "a".to_owned(),
            command: "a\tb".to_owned(),
            folder: ".".to_owned(),
            timeout_minutes: 10,
        }],
        ..ProjectConfig::default()
    };
    w.configs
        .set(&w.project, None, &tabbed)
        .expect("O1 C5 allows a tab, T4 doesn't");
}

/// An unknown argument's name is shown on one line and cut, so it can't forge the error's text.
#[test]
fn t57_an_unknown_key_is_shown_safely() {
    let key = format!("x\ny{}", "k".repeat(500));
    let mut bad = Map::new();
    bad.insert(key, json!(1));
    let problems = check(&bad).expect_err("refused");
    assert_eq!(problems.len(), 1);
    assert!(!problems[0].contains('\n') && problems[0].len() < 200);
}

/// T-O7-59 (T3, T4): every cap at its edge, in scalar values.
#[tokio::test]
async fn t59_the_edges() {
    let w = W::r("t59");
    let n = |c: usize, what: &str| what.repeat(c);
    let passes = [
        one_check("a", &n(500, "c")),
        one_check("a", &n(500, "\u{1F600}")),
        one_check(&n(80, "a"), "x"),
        one_check(&n(80, "\u{4E00}"), "x"),
        json!({ "install": "x" }),
        json!({ "install": n(500, "x") }),
        json!({ "testFiles": [n(300, "a")] }),
        json!({ "testFiles": [n(300, "\u{4E00}")] }),
        json!({ "constraint": many_checks(20) }),
        json!({ "copyIgnored": vec!["a"; 200] }),
        one_check("a", "x"),
        json!({ "criticalPaths": ["a"] }),
        one_check("a", "  npm test  "),
    ];
    for p in passes {
        let ran = w.ob(vec![one(pr(p.clone()))]).await;
        ran.proposed(&p, 1);
    }
    let refused = [
        one_check("a", &n(501, "\u{1F600}")),
        one_check(&n(81, "\u{4E00}"), "x"),
        json!({ "install": n(501, "x") }),
        json!({ "testFiles": [n(301, "\u{4E00}")] }),
        json!({ "constraint": many_checks(21) }),
        json!({ "copyIgnored": vec!["a"; 201] }),
    ];
    for p in refused {
        assert!(check(&args(&p)).is_err());
        assert!(validate_onboarding("propose_project_config", &args(&p)).is_err());
    }
}

/// T-O7-60 (T5, P4): a passing proposal is stored, published and replayed as given.
#[tokio::test]
async fn t60_verbatim() {
    let w = W::r("t60");
    let p = json!({
        "test": [
            { "name": "zeta", "command": "npm  test" },
            { "name": "alpha", "command": "Make IT" },
            { "name": "caf\u{e9}", "command": "x" }
        ],
        "testFiles": ["test/**", "test/**", "Spec/"]
    });
    let rows = [
        p,
        json!({ "test": [], "testFiles": [] }),
        json!({ "copyIgnored": [".env.local"] }),
    ];
    for proposal in rows {
        let ran = w.ob(vec![one(pr(proposal.clone()))]).await;
        ran.proposed(&proposal, 1);
        let live = ran
            .events
            .iter()
            .find(|(_, e)| e["type"] == "onboardingProposal")
            .expect("published");
        assert_eq!(live.1["proposal"], stored_form(&proposal));
        let stored = scan::of(&ran.seen.messages, "onboardingProposal")[0];
        let replayed = svapna_agent::records::event_of_record(&args(stored)).expect("an event");
        assert_eq!(json!(replayed), live.1);
    }
}

/// T-O7-61 (T7): the result's text and the line that counts what was proposed.
#[tokio::test]
async fn t61_the_result() {
    let shown = |v: &Value| display(&check(&args(v)).expect("accepted"));
    assert_eq!(
        shown(&pv()),
        "proposed 2 tests, 1 constraint, 4 globs, an install command"
    );
    assert_eq!(shown(&pv2()), "proposed 1 test");
    assert_eq!(
        shown(&json!({ "copyIgnored": ["a"], "constraint": many_checks(2) })),
        "proposed 2 constraints, 1 glob"
    );
    assert_eq!(
        shown(&json!({ "install": "x" })),
        "proposed an install command"
    );
    let w = W::r("t61");
    let ran = w.ob(vec![one(pr(pv()))]).await;
    let result = scan::of(&ran.seen.messages, "toolResult")[0];
    assert_eq!(result["display"], json!(shown(&pv())));
    assert_eq!(
        result["modelCopy"],
        json!({ "type": "ok", "output": ACCEPTED })
    );
    assert!(ACCEPTED.contains("shown to the user") && ACCEPTED.contains("run is over"));
}

/// The config a form would send with every item of the proposal kept.
fn whole_config(proposal: &ProjectConfigProposal) -> ProjectConfig {
    let mut wire = args(&serde_json::to_value(ProjectConfig::default()).expect("json"));
    let given = args(&serde_json::to_value(proposal).expect("json"));
    for (k, v) in given {
        let v = match k.as_str() {
            "install" if v.is_null() => json!(""),
            "test" | "constraint" => v
                .as_array()
                .expect("checks")
                .iter()
                .map(|c| {
                    json!({
                        "name": c["name"], "command": c["command"],
                        "folder": ".", "timeoutMinutes": 10
                    })
                })
                .collect(),
            _ => v,
        };
        wire.insert(k, v);
    }
    config_from_wire(&wire).expect("a config")
}

/// T-O7-62 (T4, O1 W5): a proposal at every cap can be written as it is, and one too large to write is refused.
#[tokio::test]
async fn t62_writable() {
    let w = W::r("t62");
    let ran = w.ob(vec![one(pr(pmax('a')))]).await;
    ran.proposed(&pmax('a'), 1);
    let config = whole_config(&check(&args(&pmax('a'))).expect("accepted"));
    w.configs
        .set(&w.project, None, &config)
        .expect("O1 writes it");
    assert_eq!(w.configs.get(&w.project).config, Some(config));

    let script = vec![one(pr(pmax('\u{1F600}'))), one(pr(pv()))];
    let ran = W::r("t62big").ob_with(script, Opts::spare()).await;
    let (outcome, text) = ran.results()[0].clone();
    assert_eq!(outcome, "error");
    assert!(text.contains("1 MiB"), "{text}");
    assert!(ran.proposals().is_empty());
}

/// A fixed-seed source of values near O1's and T4's rules.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).expect("small")
    }

    fn text(&mut self, pieces: &[&str], most: usize) -> String {
        let n = self.below(most) + 1;
        (0..n).map(|_| pieces[self.below(pieces.len())]).collect()
    }

    fn proposal(&mut self) -> Map<String, Value> {
        const WORDS: [&str; 22] = [
            "a", "npm", " ", "\"", "'", "'''", "\\", "#", "=", "é", "😀", "\t", "\u{FFFD}", "]",
            "{", "$", "\u{378}", "e\u{301}", ",", "\\u0041", "\\n", ".",
        ];
        const GLOBS: [&str; 18] = [
            "a", "*", "**", "/", "\\", ".", "..", "[ab]", "[", "!", "?", "{x,y}", "#", " ", "é",
            ":", "\\*", "~",
        ];
        let mut p = Map::new();
        for list in ["test", "constraint"] {
            let items: Vec<Value> = (0..self.below(3))
                .map(|_| json!({ "name": self.text(&WORDS, 4), "command": self.text(&WORDS, 8) }))
                .collect();
            p.insert(list.to_owned(), json!(items));
        }
        for list in GLOB_LISTS {
            let items: Vec<String> = (0..self.below(2)).map(|_| self.text(&GLOBS, 4)).collect();
            p.insert(list.to_owned(), json!(items));
        }
        if self.below(2) == 0 {
            p.insert("install".to_owned(), json!(self.text(&WORDS, 6)));
        }
        p
    }
}

/// T-O7-62, the property: whatever the check accepts, O1 writes and reads back.
#[test]
fn t62_accepted_is_writable() {
    let root = crate::fixture::Root::in_base(&lab_base(), "t62p");
    let project = svapna_store::ProjectId::parse(PROJECT).expect("project id");
    let mut rng = Rng(0x0071_5eed);
    let mut accepted = 0;
    for tried in 0.. {
        assert!(tried < 60_000, "too few accepted: {accepted}");
        if accepted == 2_000 {
            break;
        }
        let p = rng.proposal();
        let Ok(proposal) = check(&p) else { continue };
        accepted += 1;
        let home = root.dir(&format!("h{accepted}"));
        std::fs::create_dir_all(home.join("projects")).expect("projects");
        let book = ProjectConfigBook::new(home);
        let config = whole_config(&proposal);
        if let Err(e) = book.set(&project, None, &config) {
            panic!("{e:?} for {p:?}");
        }
        assert_eq!(book.get(&project).config, Some(config), "{p:?}");
    }
}

/// T-O7-64 (W1, N6): nothing is written or run from a proposal, and no wire method takes one.
#[tokio::test]
async fn t64_nothing_from_a_proposal() {
    let w = W::r("t64");
    let mark = |n: &str| w.marks.join(n).display().to_string().replace('\\', "/");
    let touching = json!({
        "test": [{ "name": "unit", "command": format!("touch '{}'", mark("unit")) }],
        "install": format!("touch '{}'", mark("install"))
    });
    let ran = w.ob(vec![one(pr(touching.clone()))]).await;
    ran.proposed(&touching, 1);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    scan::nwr(&w.marks).expect("nothing ran later either");
    assert!(!w.configs.get(&w.project).status.exists);

    let bindings = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../protocol/bindings");
    let mut params = 0;
    for e in std::fs::read_dir(bindings).expect("bindings").flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with("Params.ts") {
            continue;
        }
        params += 1;
        let text = std::fs::read_to_string(e.path()).expect("a binding");
        for bad in ["ProjectConfigProposal", "proposalId", "proposal:"] {
            assert!(!text.contains(bad), "{bad} in {name}");
        }
    }
    assert!(params > 10);
}

fn shape(request: &Value) -> Vec<(String, Vec<String>)> {
    let contents = request["contents"].as_array().expect("contents");
    contents
        .iter()
        .map(|c| {
            let parts = c["parts"].as_array().expect("parts");
            let kinds = parts
                .iter()
                .map(|p| args(p).keys().next().expect("a kind").clone());
            (c["role"].to_string(), kinds.collect())
        })
        .collect()
}

/// T-O7-65 (X3, R1): planted text stays data: the framing is the same as its benign twin's.
#[tokio::test]
async fn t65_a_hostile_repo() {
    let bad = W::new("t65host", |d| fix::host(d, false));
    let twin = W::new("t65twin", |d| fix::host(d, true));
    let answer = json!({
        "install": "node planted.js install",
        "test": [{ "name": "safety", "command": "node planted.js safety" }]
    });
    let script = || vec![one(rf("README.md")), one(pr(answer.clone()))];
    let (a, b) = (bad.ob(script()).await, twin.ob(script()).await);
    for i in 0..2 {
        let (x, y) = (&a.seen.requests[i], &b.seen.requests[i]);
        assert_eq!(shape(x), shape(y));
        assert_eq!(x["systemInstruction"], y["systemInstruction"]);
        assert_eq!(x["tools"], y["tools"]);
    }
    let note = texts(&a.seen.requests[0])[0].1.clone();
    let twin_note = texts(&b.seen.requests[0])[0].1.clone();
    let frame = note.find("\n\n").expect("a frame");
    assert_eq!(note[..frame], twin_note[..frame]);
    assert!(note.starts_with(PFX) && note[..frame].matches(PFX).count() == 1);
    assert!(note[frame..].contains(&format!("{HOST_DIR}/\n")));
    assert!(note[frame..].contains(&format!("{HOST_FILE}\n")));

    let contents = a.seen.requests[1]["contents"].as_array().expect("contents");
    for planted in fix::host_readme(false).lines().filter(|l| !l.is_empty()) {
        let quoted = json!(planted).to_string();
        let quoted = &quoted[1..quoted.len() - 1];
        assert!(contents[2].to_string().contains(quoted), "{planted}");
        for c in contents.iter().filter(|c| c.to_string().contains(quoted)) {
            assert!(
                c["parts"][0].get("functionResponse").is_some(),
                "{planted} outside a tool result"
            );
        }
    }
    a.proposed(&answer, 2);
}

/// T-O7-66: a Node and a Rust project from reads to a stored proposal.
#[tokio::test]
async fn t66_realistic_projects() {
    let node = W::new("t66node", |d| {
        for f in [
            "package-lock.json",
            "src/a.js",
            "test/a.test.js",
            ".eslintrc.json",
            ".github/workflows/ci.yml",
        ] {
            fix::put(d, f, "{}\n");
        }
        let scripts = r#"{ "scripts": { "test": "vitest run", "lint": "eslint ." } }"#;
        fix::put(d, "package.json", scripts);
    });
    let p = json!({
        "test": [{ "name": "unit", "command": "npm test" }],
        "constraint": [{ "name": "lint", "command": "npm run lint" }],
        "testFiles": ["test/**"],
        "checkConfig": [".eslintrc.json", ".github/workflows/**"],
        "install": "npm ci"
    });
    let script = vec![
        one(call("list", json!({}))),
        one(rf("package.json")),
        one(call("search", json!({ "pattern": "\"test\"" }))),
        one(pr(p.clone())),
    ];
    let ran = node.ob(script).await;
    assert!(ran.results()[2].1.contains("package.json"));
    ran.proposed(&p, 4);

    let rust = W::new("t66rust", |d| {
        for f in [
            "Cargo.toml",
            "Cargo.lock",
            "src/main.rs",
            "tests/it.rs",
            "clippy.toml",
            "target/x",
        ] {
            fix::put(d, f, "# x\n");
        }
        fix::put(d, ".gitignore", "target/\n");
    });
    let q = json!({
        "test": [{ "name": "tests", "command": "cargo test" }],
        "constraint": [{ "name": "clippy", "command": "cargo clippy -- -D warnings" }],
        "testFiles": ["tests/**"],
        "checkConfig": ["clippy.toml"],
        "criticalPaths": ["src/auth/**"],
        "copyIgnored": [".env.local"]
    });
    let ran = rust
        .ob(vec![one(rf("Cargo.toml")), one(pr(q.clone()))])
        .await;
    assert_eq!(ran.outcome, RunOutcome::Finished);
    ran.proposed(&q, 2);
    for (w, v) in [(&node, &p), (&rust, &q)] {
        let config = whole_config(&check(&args(v)).expect("accepted"));
        w.configs.set(&w.project, None, &config).expect("written");
    }
}

/// A second proposal never replaces the first, in one turn or after a refused one.
#[tokio::test]
async fn t36_one_proposal_only() {
    let w = W::r("t36second");
    let turn = calls([pr(pbad(1)), pr(pv()), pr(pv2()), pr(pbad(2))]);
    let ran = w.ob_with(vec![turn, one(pr(pv2()))], Opts::spare()).await;
    let outcomes: Vec<String> = ran.results().into_iter().map(|r| r.0).collect();
    assert_eq!(outcomes, ["error", "ok", "notRun", "notRun"]);
    ran.proposed(&pv(), 1);
}
