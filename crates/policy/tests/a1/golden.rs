//! Fixture sanity and the golden cases outside T-A1-02 to T-A1-04 (T-A1-01, T-A1-05, T-A1-06, T-A1-09).

use std::collections::HashMap;

use svapna_policy::{
    Engine, EngineOptions, EntryKind, Input as EngineInput, KnownRun, Mode, MountTable, Resolver,
    RuleSet, Verdict,
};

use crate::corpus;
use crate::fixtures::ctx_a;
use crate::harness::{Fsv, Kp, P, Rows, S, build_fs};
use crate::store::{self, Input, Manifest, Tables, golden_dir, parse_manifest, read};
use crate::support::{Fs, GIT_ROOT};

/// T-A1-01 [U]: CTX-A's mount table is the shipped one, and FS-A answers as the document says.
#[test]
fn t_a1_01_fixture_is_the_one_the_spec_means() {
    let ctx = ctx_a("A").expect("CTX-A");
    assert_eq!(ctx.mounts, MountTable::shipped(GIT_ROOT));
    let mut rows = Rows::new();
    let ask = S::ask();
    rows.row(
        &ask,
        "cat /c/other/a.txt",
        r"ask[outsideWorkspace]; fp; pa[O\a.txt]",
    );
    rows.row(&ask, "cat ~/notes.txt", r"fp; pa[C:\Users\me\notes.txt]");
    rows.row(&ask, "cat src/main.rs", r"pa[W\src\main.rs]");
    rows.done();
    let fs = build_fs(Fsv::A);
    for p in [r"x.py", "build", "test", "run", "task"] {
        let f = fs.facts(&format!(r"C:\w\c1\{p}")).expect("facts");
        assert_eq!(f.kind, EntryKind::Missing, "{p}");
    }
    for p in ["build.sh", r"tools\x.py"] {
        let f = fs.facts(&format!(r"C:\w\c1\{p}")).expect("facts");
        assert_eq!(f.kind, EntryKind::File, "{p}");
    }
    let f = fs.facts(r"C:\w\c1\node_modules\x\index.js").expect("facts");
    assert_eq!(f.hard_links, 2);
}

/// One golden file as a map from (row key, mode) to the stored value, `=` resolved.
fn golden_map(part: &str) -> HashMap<(String, String), String> {
    let text = read(&golden_dir().join(format!("golden-{part}.txt"))).expect("golden file");
    let mut map = HashMap::new();
    for line in text.split('\n').filter(|l| !l.is_empty()) {
        let mut f = line.splitn(3, '\t');
        let (k, m, v) = (
            f.next().expect("key"),
            f.next().expect("mode"),
            f.next().expect("value"),
        );
        let v = if v == "=" {
            map.get(&(k.to_owned(), "ask".to_owned()))
                .cloned()
                .expect("an ask verdict before `=`")
        } else {
            v.to_owned()
        };
        map.insert((k.to_owned(), m.to_owned()), v);
    }
    map
}

/// Whether computed JSON equals a stored golden value (packed JSON or a SHA-256).
fn equals_golden(json: &str, stored: &str) -> bool {
    if let Some(h) = stored.strip_prefix("sha256:") {
        store::sha256_hex(json.as_bytes()) == h
    } else if stored.starts_with('[') {
        store::unpack_text(stored).is_some_and(|t| t == json)
    } else {
        json == stored
    }
}

pub fn loaded() -> (Manifest, Tables) {
    let dir = golden_dir();
    let m = parse_manifest(&read(&dir.join("manifest.txt")).expect("manifest")).expect("manifest");
    let t = Tables::decode(&read(&dir.join("tables.jsonl")).expect("tables")).expect("tables");
    (m, t)
}

pub fn inputs(part: &str, tables: &Tables) -> Vec<Input> {
    read(&golden_dir().join(format!("inputs-{part}.jsonl")))
        .expect("inputs")
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(|l| Input::decode(l, tables).expect("input"))
        .collect()
}

const MODES: [(&str, Mode); 2] = [("ask", Mode::Ask), ("acceptEdits", Mode::AcceptEdits)];

/// One verdict's JSON with a chosen predicate.
fn eval_with(i: &Input, m: Mode, fs: &Fs, p: &P) -> String {
    let rules = RuleSet::new(i.rules.clone());
    let kp = Kp::new(p, &i.ctx);
    let v = Engine::with_options(i.options).evaluate(&EngineInput {
        action: &i.action,
        mode: m,
        rules: &rules,
        context: &i.ctx,
        resolver: fs,
        known_run: (*p != P::None).then_some(&kp as &dyn KnownRun),
    });
    fs.clear_calls();
    serde_json::to_string(&v).expect("verdict json")
}

/// T-A1-05: the T-P2.1-041 rows run with K = not P ("marks X" is "not known X", "marks nothing" is KP-T) and equal their goldens.
#[test]
fn t_a1_05_scripts_rule_rows_under_the_predicate() {
    let (_, tables) = loaded();
    let golden = golden_map("a");
    let mut fails = Vec::new();
    let mut seen = 0;
    let mut no_predicate_s2_on = 0;
    for i in inputs("a", &tables) {
        if !i.key.contains("t041") && i.changed.is_none() {
            continue;
        }
        seen += 1;
        let fs = tables.resolver(&i.fs).expect("resolver");
        for (name, m) in MODES {
            let j = corpus::eval(&i, m, &fs);
            let stored = &golden[&(i.key.clone(), name.to_owned())];
            if !equals_golden(&j, stored) {
                fails.push(format!("{} {name}", i.key));
            }
            if i.changed.is_none()
                && i.options.scripts_rule_in_ask
                && i.options.scripts_rule_in_accept_edits
                && m == Mode::Ask
                && j.contains(r#""decision":"allow""#)
            {
                no_predicate_s2_on += 1;
            }
        }
    }
    assert!(seen >= 5, "only {seen} T-P2.1-041 rows found");
    assert!(
        no_predicate_s2_on > 0,
        "no `S2 on for both, no predicate` row allowed in ask"
    );
    assert!(fails.is_empty(), "{fails:#?}");
    let mut rows = Rows::new();
    let ask = S::ask();
    for c in ["python missing.py", "bun test"] {
        let run = rows.row(&ask, c, "norf; norfs");
        if let Some(run) = run {
            let text = run.json.to_string();
            if text.contains("runFiles") {
                rows.fail(format!("{c}: runFiles key in ask"));
            }
        }
    }
    rows.done();
}

/// The verdicts of one part with a predicate for rows on shipped options; other rows keep their recorded predicate.
fn computed(part: &str, tables: &Tables, p: &P) -> Vec<(String, String, String)> {
    let mut cache: HashMap<String, Fs> = HashMap::new();
    let mut out = Vec::new();
    for i in inputs(part, tables) {
        let fs = cache
            .entry(i.fs.clone())
            .or_insert_with(|| tables.resolver(&i.fs).expect("resolver"));
        for (name, m) in MODES {
            let j = if i.options == EngineOptions::default() {
                eval_with(&i, m, fs, p)
            } else {
                corpus::eval(&i, m, fs)
            };
            out.push((i.key.clone(), name.to_owned(), j));
        }
    }
    out
}

/// T-A1-06 [U]: every ask and acceptEdits row of corpus (a), (c) and (e) gives its golden under `none`, KP-T, KP-F and KP-rand(1).
#[test]
fn t_a1_06_ask_ignores_the_predicate() {
    let _heavy = crate::support::fuzz_guard();
    let (manifest, tables) = loaded();
    let mut fails = Vec::new();
    for part in ["a", "c", "e"] {
        let golden = read(&golden_dir().join(format!("golden-{part}.txt"))).expect("golden");
        for p in [P::None, P::T, P::F, P::Rand(1)] {
            let got = computed(part, &tables, &p);
            for f in store::compare(part, &manifest, &got, &golden) {
                fails.push(format!("{p:?}: {f}"));
            }
        }
    }
    assert!(
        fails.is_empty(),
        "{} failures: {:#?}",
        fails.len(),
        &fails[..fails.len().min(40)]
    );
}

/// T-A1-06 [P]: a 1-in-10 sample of corpus (d) gives byte-equal verdicts under the four predicates, the `none` one equal to its golden.
#[test]
fn t_a1_06_fuzz_sample_ignores_the_predicate() {
    let _heavy = crate::support::fuzz_guard();
    let (_, tables) = loaded();
    let golden = golden_map("d");
    let mut fails = Vec::new();
    let mut cache: HashMap<String, Fs> = HashMap::new();
    let mut sampled = 0;
    for (n, i) in inputs("d", &tables).into_iter().enumerate() {
        if n % 10 != 0 {
            continue;
        }
        sampled += 1;
        let fs = cache
            .entry(i.fs.clone())
            .or_insert_with(|| tables.resolver(&i.fs).expect("resolver"));
        for (name, m) in MODES {
            let base = eval_with(&i, m, fs, &P::None);
            if !equals_golden(&base, &golden[&(i.key.clone(), name.to_owned())]) {
                fails.push(format!("{} {name}: none differs from the golden", i.key));
            }
            for p in [P::T, P::F, P::Rand(1)] {
                if eval_with(&i, m, fs, &p) != base {
                    fails.push(format!("{} {name}: {p:?} differs", i.key));
                }
            }
        }
    }
    assert!(sampled > 500, "only {sampled} sampled");
    assert!(fails.is_empty(), "{fails:#?}");
}

/// T-A1-09: every stored golden verdict reads into the A1 `Verdict` with the new fields at their defaults and writes back byte-equal.
#[test]
fn t_a1_09_old_verdict_json_reads_back() {
    let mut fails = Vec::new();
    let mut n = 0;
    for part in ["a", "b", "c", "e"] {
        for ((k, m), stored) in golden_map(part) {
            let json = if stored.starts_with('[') {
                store::unpack_text(&stored).expect("packed")
            } else {
                stored
            };
            n += 1;
            let v: Verdict = match serde_json::from_str(&json) {
                Ok(v) => v,
                Err(e) => {
                    fails.push(format!("{k} {m}: {e}"));
                    continue;
                }
            };
            let fresh = !v.hard_stop
                && v.evidence.is_empty()
                && v.shell
                    .iter()
                    .flat_map(|s| &s.commands)
                    .all(|c| c.read_targets.is_empty() && c.run_files.is_empty());
            if !fresh {
                fails.push(format!("{k} {m}: new field not at its default"));
            }
            if serde_json::to_string(&v).expect("json") != json {
                fails.push(format!("{k} {m}: does not write back byte-equal"));
            }
        }
    }
    assert!(n > 1000, "only {n} verdicts");
    assert!(fails.is_empty(), "{fails:#?}");
}
