//! The five corpus parts of T-A1-03 and their evaluation on today's engine.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde_json::Value;
use svapna_policy::{
    Action, ChangedByAgent, Engine, EngineOptions, Mode, Rule, RuleSet, ShellKind,
};

use crate::fixtures;
use crate::fuzz_gen::{
    Rng, gen_bytes_command, gen_command, gen_path_case, gen_structured, reachable_rules,
};
use crate::rows_e;
use crate::store::{Input, MODES, Tables, nx};
use crate::support::{Changed, Fs, allow_sh, capture_dir, ctx0, deny_read, fs0, w};

/// The fixed seed of the P2.1 fuzz targets.
const SEED: u64 = 0x5eed_2026_1130;
/// Inputs per fuzz target in corpus (d).
pub const FUZZ_INPUTS: usize = 2_000;

fn shipped() -> EngineOptions {
    Engine::new().options()
}

fn input(key: String, action: Action, rules: Vec<Rule>, fs: &Fs, tables: &mut Tables) -> Input {
    Input {
        key,
        action,
        rules,
        ctx: ctx0(),
        fs: tables.fs_id(fs),
        options: shipped(),
        changed: None,
    }
}

fn bash(command: &str) -> Action {
    Action::Shell {
        command: command.to_owned(),
        shell_kind: ShellKind::Bash,
    }
}

fn ps(command: &str) -> Action {
    Action::Shell {
        command: command.to_owned(),
        shell_kind: ShellKind::Powershell,
    }
}

/// (a): every distinct evaluation input of the P2.1 tests, as a recording P2.1 run captured them, per test in first-seen order.
pub fn part_a(tables: &mut Tables) -> Result<Vec<Input>, String> {
    let dir = capture_dir();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("no P2.1 capture in {} ({e}): run the p2_1 target with SVAPNA_A1_GOLDEN_RECORD=1 first", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("the P2.1 capture in {} is empty", dir.display()));
    }
    let mut out = Vec::new();
    for f in files {
        let group = f
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("capture file name")?
            .replace("__", "::");
        let text = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
        let mut ids = HashMap::new();
        let mut n = 0;
        for line in text.split('\n').filter(|l| !l.is_empty()) {
            let v: Value = serde_json::from_str(line).map_err(|e| format!("{group}: {e}"))?;
            if let Some(id) = v.get("fsId").and_then(Value::as_str) {
                let dump: Value = serde_json::from_str(v["fs"].as_str().ok_or("capture fs")?)
                    .map_err(|e| e.to_string())?;
                ids.insert(id.to_owned(), tables.fs_value_id(dump));
                continue;
            }
            n += 1;
            let bad = |what: &str| format!("{group} row {n}: bad {what}");
            let options = v["options"].as_array().ok_or_else(|| bad("options"))?;
            out.push(Input {
                key: format!("a/{group}#{n}"),
                action: serde_json::from_value(v["action"].clone()).map_err(|_| bad("action"))?,
                rules: serde_json::from_value(v["rules"].clone()).map_err(|_| bad("rules"))?,
                ctx: serde_json::from_value(v["ctx"].clone()).map_err(|_| bad("ctx"))?,
                fs: ids
                    .get(v["fs"].as_str().ok_or_else(|| bad("fs"))?)
                    .cloned()
                    .ok_or_else(|| bad("fs id"))?,
                options: EngineOptions {
                    scripts_rule_in_ask: options
                        .first()
                        .and_then(Value::as_bool)
                        .ok_or_else(|| bad("options"))?,
                    scripts_rule_in_accept_edits: options
                        .get(1)
                        .and_then(Value::as_bool)
                        .ok_or_else(|| bad("options"))?,
                },
                changed: serde_json::from_value(v["changed"].clone())
                    .map_err(|_| bad("changed"))?,
            });
        }
    }
    Ok(out)
}

/// (b): the six inputs of T-P2.1-057's golden verdicts.
pub fn part_b(tables: &mut Tables) -> Vec<Input> {
    let npm = Rule {
        id: "0190a000-0000-7000-8000-000000000001".into(),
        ..allow_sh("npm test")
    };
    let rows = [
        (Action::Read { path: w(".env") }, vec![]),
        (bash("npm test"), vec![npm]),
        (bash("bash -c ls"), vec![]),
        (bash("npm test"), vec![]),
        (
            Action::Write {
                path: w(r"src\a.rs"),
            },
            vec![],
        ),
        (ps("ls"), vec![]),
    ];
    let fs = fs0();
    rows.into_iter()
        .enumerate()
        .map(|(i, (a, r))| input(format!("b/t057#{}", i + 1), a, r, &fs, tables))
        .collect()
}

/// T-P2.1-050's fixed rule set, with fixed ids.
fn seed_rules() -> Vec<Rule> {
    reachable_rules()
        .into_iter()
        .enumerate()
        .map(|(i, r)| Rule {
            id: format!("0190a000-0000-7000-8000-c000000000{:02x}", i + 1),
            ..r
        })
        .collect()
}

/// (c): every distinct shell string of corpus (a), the seed corpus, under CTX0 and FS0 with T-P2.1-050's rules, as bash and as PowerShell.
pub fn part_c(a: &[Input], tables: &mut Tables) -> Vec<Input> {
    let mut seen = HashSet::new();
    let strings: Vec<&str> = a
        .iter()
        .filter_map(|i| match &i.action {
            Action::Shell { command, .. } => Some(command.as_str()),
            _ => None,
        })
        .filter(|c| seen.insert(*c))
        .collect();
    let fs = fs0();
    let mut out = Vec::new();
    for (kind, make) in [("bash", bash as fn(&str) -> Action), ("powershell", ps)] {
        for (i, s) in strings.iter().enumerate() {
            out.push(input(
                format!("c/{kind}#{}", i + 1),
                make(s),
                seed_rules(),
                &fs,
                tables,
            ));
        }
    }
    out
}

/// (d): 2,000 inputs per fuzz target T-P2.1-050 to 053 from the fixed seed (052 gives three per input, 053 adds its pathological glob), generated on a fresh thread so rule ids start where a test's do.
pub fn part_d(tables: &mut Tables) -> Vec<Input> {
    std::thread::scope(|s| s.spawn(|| fuzz_inputs(tables)).join()).expect("corpus (d) generation")
}

fn fuzz_inputs(tables: &mut Tables) -> Vec<Input> {
    let mut out = Vec::new();
    let base = fs0();
    let rules = reachable_rules();
    let mut rng = Rng::new(SEED);
    for i in 1..=FUZZ_INPUTS {
        let cmd = gen_bytes_command(&mut rng);
        out.push(input(
            format!("d/t050#{i}"),
            bash(&cmd),
            rules.clone(),
            &base,
            tables,
        ));
    }
    let rules = reachable_rules();
    let mut rng = Rng::new(SEED ^ 0x51);
    for i in 1..=FUZZ_INPUTS {
        let cmd = gen_command(&mut rng, 12);
        out.push(input(
            format!("d/t051#{i}"),
            ps(&cmd),
            rules.clone(),
            &base,
            tables,
        ));
    }
    let mut rng = Rng::new(SEED ^ 0x52);
    for i in 0..FUZZ_INPUTS {
        let g = gen_structured(&mut rng);
        let actions = [
            bash(&g.command),
            Action::Read {
                path: g.path.clone(),
            },
            Action::Write { path: g.path },
        ];
        for (j, a) in actions.into_iter().enumerate() {
            out.push(input(
                format!("d/t052#{}", 3 * i + j + 1),
                a,
                g.rules.clone(),
                &g.fs,
                tables,
            ));
        }
    }
    let mut rng = Rng::new(SEED ^ 0x53);
    for i in 1..=FUZZ_INPUTS {
        let (path, glob) = gen_path_case(&mut rng);
        out.push(input(
            format!("d/t053#{i}"),
            Action::Read { path },
            vec![deny_read(glob)],
            &base,
            tables,
        ));
    }
    let glob = format!("/{}b", "*a".repeat(1000));
    out.push(input(
        format!("d/t053#{}", FUZZ_INPUTS + 1),
        Action::Read {
            path: w(&"a".repeat(30_000)),
        },
        vec![deny_read(&glob)],
        &base,
        tables,
    ));
    out
}

/// (e): every ask and acceptEdits row of the A1 test document, grouped by case in document order, repeats within a case dropped.
pub fn part_e(tables: &mut Tables) -> Result<Vec<Input>, String> {
    let rows = rows_e::rows();
    let mut cases: Vec<&str> = Vec::new();
    for r in &rows {
        if !cases.contains(&r.case) {
            cases.push(r.case);
        }
    }
    let mut out = Vec::new();
    for case in cases {
        let mut seen = HashSet::new();
        let mut n = 0;
        for r in rows.iter().filter(|r| r.case == case) {
            if !seen.insert((r.ctx, r.rules.clone(), r.action.clone())) {
                continue;
            }
            let b = fixtures::build(r)?;
            n += 1;
            out.push(Input {
                key: format!("e/{}#{n}", b.case),
                action: b.action,
                rules: b.rules,
                fs: tables.fs_id(&b.fs),
                ctx: b.ctx,
                options: shipped(),
                changed: None,
            });
        }
    }
    Ok(out)
}

fn mode(name: &str) -> Mode {
    if name == "ask" {
        Mode::Ask
    } else {
        Mode::AcceptEdits
    }
}

/// One verdict's JSON on today's engine.
pub fn eval(i: &Input, m: Mode, fs: &Fs) -> String {
    let rules = RuleSet::new(i.rules.clone());
    let changed = i.changed.as_ref().map(|marked| Changed {
        marked: marked.clone(),
        asked: RefCell::new(Vec::new()),
    });
    let v = Engine::with_options(i.options).evaluate(&svapna_policy::Input {
        action: &i.action,
        mode: m,
        rules: &rules,
        context: &i.ctx,
        resolver: fs,
        changed_by_agent: changed.as_ref().map(|c| c as &dyn ChangedByAgent),
    });
    fs.clear_calls();
    serde_json::to_string(&v).expect("verdict json")
}

/// Every input in both modes as (key, mode, verdict JSON); NX failures go to `fails`.
pub fn evaluate(
    inputs: &[Input],
    tables: &Tables,
    fails: &mut Vec<String>,
) -> Vec<(String, String, String)> {
    let mut cache: HashMap<String, Fs> = HashMap::new();
    let mut out = Vec::with_capacity(inputs.len() * 2);
    for i in inputs {
        if !cache.contains_key(&i.fs) {
            match tables.resolver(&i.fs) {
                Ok(fs) => {
                    cache.insert(i.fs.clone(), fs);
                }
                Err(e) => {
                    fails.push(format!("{}: {e}", i.key));
                    continue;
                }
            }
        }
        let fs = &cache[&i.fs];
        for m in MODES {
            let j = eval(i, mode(m), fs);
            if let Err(e) = nx(&j) {
                fails.push(format!("{} {m}: NX broken: {e}", i.key));
            }
            out.push((i.key.clone(), m.to_owned(), j));
        }
    }
    out
}
