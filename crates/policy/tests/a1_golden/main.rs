//! A1-A1 golden verdicts (T-A1-02 to T-A1-04): Ask and Accept edits verdicts recorded from main's unchanged engine and compared byte for byte. Record by hand with `SVAPNA_A1_GOLDEN_RECORD=1`, first on the `p2_1` target (it captures corpus (a)), then on this one; `ci.ps1` and the hooks never set it.
#![expect(
    clippy::disallowed_methods,
    reason = "the static checks read git history"
)]
#![expect(
    clippy::format_collect,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "golden text is built with plain formatting, the corpus parts keep the test document's letters (a) to (e), and fixtures are long tables"
)]

#[expect(
    dead_code,
    unused_imports,
    reason = "the P2.1 harness serves its own target; this one uses part of it"
)]
#[path = "../p2_1/support.rs"]
mod support;

#[expect(dead_code, reason = "the P2.1 generators serve its fuzz cases too")]
#[path = "../p2_1/fuzz_gen.rs"]
mod fuzz_gen;

mod corpus;
mod fixtures;
mod rows_e;
mod store;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use store::{
    Input, Manifest, PARTS, Tables, compare, golden_dir, golden_text, golden_value, groups,
    manifest_text, parse_manifest, read,
};

/// Builds every part from the P2.1 capture and today's fixtures, evaluates it and writes the golden files.
fn record() -> Result<(), String> {
    let mut tables = Tables::default();
    let a = corpus::part_a(&mut tables)?;
    let b = corpus::part_b(&mut tables);
    let c = corpus::part_c(&a, &mut tables);
    let d = corpus::part_d(&mut tables);
    let e = corpus::part_e(&mut tables)?;
    let dir = golden_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut manifest: Manifest = Vec::new();
    for (part, inputs) in [("a", &a), ("b", &b), ("c", &c), ("d", &d), ("e", &e)] {
        let mut lines = String::new();
        for i in inputs {
            lines.push_str(&i.encode(&mut tables));
            lines.push('\n');
        }
        write(&dir.join(format!("inputs-{part}.jsonl")), &lines)?;
        let mut fails = Vec::new();
        let golden = golden_text(&corpus::evaluate(inputs, &tables, &mut fails), part == "d");
        if !fails.is_empty() {
            return Err(fails.join("\n"));
        }
        write(&dir.join(format!("golden-{part}.txt")), &golden)?;
        let keys: Vec<String> = inputs.iter().map(|i| i.key.clone()).collect();
        manifest.extend(groups(part, &keys));
    }
    write(&dir.join("tables.jsonl"), &tables.encode())?;
    write(&dir.join("manifest.txt"), &manifest_text(&manifest))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads the stored inputs of one part, as lines and as inputs.
fn stored(part: &str, tables: &Tables) -> Result<(Vec<String>, Vec<Input>), String> {
    let text = read(&golden_dir().join(format!("inputs-{part}.jsonl")))?;
    let lines: Vec<String> = text
        .split('\n')
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect();
    let inputs = lines
        .iter()
        .map(|l| Input::decode(l, tables))
        .collect::<Result<_, _>>()?;
    Ok((lines, inputs))
}

/// The whole check of T-A1-03: every failure, each naming its row.
fn check() -> Vec<String> {
    let dir = golden_dir();
    let loaded = read(&dir.join("manifest.txt"))
        .and_then(|m| parse_manifest(&m))
        .and_then(|m| Ok((m, Tables::decode(&read(&dir.join("tables.jsonl"))?)?)));
    let (manifest, tables) = match loaded {
        Ok(x) => x,
        Err(e) => return vec![e],
    };
    let mut fails = Vec::new();
    let mut lines = BTreeMap::new();
    let mut a_inputs = Vec::new();
    for part in PARTS {
        let (l, inputs) = match stored(part, &tables) {
            Ok(x) => x,
            Err(e) => {
                fails.push(e);
                continue;
            }
        };
        let golden = match read(&dir.join(format!("golden-{part}.txt"))) {
            Ok(g) => g,
            Err(e) => {
                fails.push(e);
                continue;
            }
        };
        let computed = corpus::evaluate(&inputs, &tables, &mut fails);
        fails.extend(compare(part, &manifest, &computed, &golden));
        if part == "a" {
            a_inputs = inputs;
        }
        lines.insert(part, l);
    }
    if !manifest.iter().all(|(p, _, _)| PARTS.contains(&p.as_str())) {
        fails.push("manifest names an unknown part".to_owned());
    }
    fails.extend(fixture_drift(&a_inputs, &lines, &tables));
    fails
}

/// The inputs of (b), (c) and (e) rebuilt from today's fixture code equal the stored ones, so a fixture can't drift from its goldens.
fn fixture_drift(
    a: &[Input],
    lines: &BTreeMap<&str, Vec<String>>,
    stored_tables: &Tables,
) -> Vec<String> {
    let mut fails = Vec::new();
    let mut scratch = Tables::default();
    let e = match corpus::part_e(&mut scratch) {
        Ok(e) => e,
        Err(err) => return vec![err],
    };
    let rebuilt = [
        ("b", corpus::part_b(&mut scratch)),
        ("c", corpus::part_c(a, &mut scratch)),
        ("e", e),
    ];
    for (part, inputs) in rebuilt {
        let now: Vec<String> = inputs.iter().map(|i| i.encode(&mut scratch)).collect();
        let Some(was) = lines.get(part) else {
            continue;
        };
        if now.len() != was.len() {
            fails.push(format!(
                "part {part}: today's fixtures give {} inputs, the stored inputs {}",
                now.len(),
                was.len()
            ));
        }
        if let Some((n, _)) = now.iter().zip(was).enumerate().find(|(_, (x, y))| x != y) {
            fails.push(format!(
                "part {part}: today's fixtures differ from the stored inputs at {}",
                inputs[n].key
            ));
        }
    }
    for (id, dump) in &scratch.fs {
        if stored_tables.fs.get(id) != Some(dump) {
            fails.push(format!(
                "resolver table {id} of today's fixtures is not stored"
            ));
        }
    }
    for (id, r) in &scratch.rules {
        if stored_tables.rules.get(id) != Some(r) {
            fails.push(format!("rule set {id} of today's fixtures is not stored"));
        }
    }
    for (id, c) in &scratch.ctx {
        if stored_tables.ctx.get(id) != Some(c) {
            fails.push(format!("context {id} of today's fixtures is not stored"));
        }
    }
    fails
}

fn report(fails: &[String]) -> String {
    let shown: Vec<&str> = fails.iter().take(40).map(String::as_str).collect();
    format!("{} failure(s):\n{}", fails.len(), shown.join("\n"))
}

/// T-A1-03: Ask and Accept edits verdicts are byte-identical to the goldens over corpus (a) to (e), NX holds on every row, and the row count equals the manifest's.
#[test]
fn t_a1_03_golden_verdicts() {
    if support::recording() {
        record().expect("recording the A1 goldens");
    }
    let fails = check();
    assert!(fails.is_empty(), "{}", report(&fails));
}

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn git(args: &[&str]) -> (bool, String) {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("git runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

const GOLDEN_REL: &str = "crates/policy/tests/fixtures/a1";

/// T-A1-02 [S]: the recorder's switch is set by nothing that runs on its own, and the first commit of the goldens is a test-only commit whose golden files are unchanged since.
#[test]
fn t_a1_02_static_checks() {
    assert_eq!(support::RECORD_VAR, "SVAPNA_A1_GOLDEN_RECORD");
    let root = repo_root();
    let mut scanned = 0;
    for dir in ["scripts", ".githooks", ".github/workflows"] {
        for entry in std::fs::read_dir(root.join(dir))
            .expect("folder")
            .filter_map(Result::ok)
        {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let text = String::from_utf8_lossy(&std::fs::read(&p).expect("read")).into_owned();
            scanned += 1;
            assert!(
                !text.contains(support::RECORD_VAR),
                "{} sets or names the recorder switch",
                p.display()
            );
        }
    }
    assert!(scanned > 3, "the CI scripts and hooks were not found");
    let manifest = format!("{GOLDEN_REL}/manifest.txt");
    let (ok, added) = git(&["log", "--diff-filter=A", "--format=%H", "--", &manifest]);
    assert!(ok, "git log failed");
    let Some(first) = added.lines().last().map(str::to_owned) else {
        eprintln!(
            "T-A1-02: the goldens are not committed yet; the history checks run once they are"
        );
        return;
    };
    let (ok, files) = git(&["diff-tree", "--no-commit-id", "--name-only", "-r", &first]);
    assert!(ok, "git diff-tree failed");
    for f in files.lines() {
        assert!(
            !f.starts_with("crates/policy/src/")
                && !["Cargo.toml", "Cargo.lock", "crates/policy/Cargo.toml"].contains(&f),
            "the goldens' first commit {first} changes {f}"
        );
    }
    let (ok, changed) = git(&["diff", "--name-only", &first, "--", GOLDEN_REL]);
    assert!(ok, "git diff failed");
    assert!(
        changed.trim().is_empty(),
        "golden files changed after their first commit {first}:\n{changed}"
    );
    if git(&["rev-parse", "--verify", "--quiet", "origin/main"]).0 {
        let parent = format!("{first}^");
        assert!(
            git(&["merge-base", "--is-ancestor", &parent, "origin/main"]).0,
            "the goldens' first commit {first} does not start from main"
        );
    }
}

/// The (b) rows evaluated now, for the T-A1-04 fixtures.
fn b_rows() -> (Manifest, Vec<(String, String, String)>) {
    let mut tables = Tables::default();
    let inputs = corpus::part_b(&mut tables);
    let mut fails = Vec::new();
    let computed = corpus::evaluate(&inputs, &tables, &mut fails);
    assert!(fails.is_empty(), "{fails:?}");
    let keys: Vec<String> = inputs.iter().map(|i| i.key.clone()).collect();
    (groups("b", &keys), computed)
}

fn golden_of(rows: &[(String, String, String)]) -> String {
    rows.iter()
        .map(|(k, m, j)| format!("{k}\t{m}\t{}\n", golden_value(j, false)))
        .collect()
}

/// T-A1-04: a missing golden file fails and is never created.
#[test]
fn t_a1_04_missing_golden_file_fails() {
    let dir = std::env::temp_dir().join(format!("svapna-a1-golden-missing-{}", std::process::id()));
    let path = dir.join("golden-x.txt");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(read(&path).is_err());
    assert!(
        !path.exists() && !dir.exists(),
        "reading created the golden file"
    );
    let (manifest, computed) = b_rows();
    let fails = compare("b", &manifest, &computed, "");
    assert_eq!(
        fails
            .iter()
            .filter(|f| f.contains("no golden verdict"))
            .count(),
        computed.len(),
        "{fails:?}"
    );
}

/// T-A1-04: a manifest key with no verdict, and a verdict with no manifest key, fail and name the key.
#[test]
fn t_a1_04_keys_must_match_the_manifest() {
    let (manifest, computed) = b_rows();
    let golden = golden_of(&computed);
    assert_eq!(
        compare("b", &manifest, &computed, &golden),
        Vec::<String>::new()
    );
    let without: String = golden
        .lines()
        .filter(|l| !l.starts_with("b/t057#6\t"))
        .map(|l| format!("{l}\n"))
        .collect();
    let fails = compare("b", &manifest, &computed, &without);
    assert!(
        fails
            .iter()
            .any(|f| f.contains("b/t057#6") && f.contains("no golden verdict")),
        "{fails:?}"
    );
    let extra = format!("{golden}b/t057#7\task\t{{}}\n");
    let fails = compare("b", &manifest, &computed, &extra);
    assert!(
        fails
            .iter()
            .any(|f| f.contains("b/t057#7") && f.contains("no manifest key")),
        "{fails:?}"
    );
    let mut more = computed.clone();
    more.push(("b/t057#7".into(), "ask".into(), "{}".into()));
    let fails = compare("b", &manifest, &more, &golden);
    assert!(
        fails
            .iter()
            .any(|f| f.contains("b/t057#7") && f.contains("no manifest key")),
        "{fails:?}"
    );
}

/// T-A1-04: a golden copy with one field changed fails and names the row.
#[test]
fn t_a1_04_changed_field_names_the_row() {
    let (manifest, computed) = b_rows();
    let golden = golden_of(&computed);
    let first = golden.lines().next().expect("a golden line");
    assert!(
        first.starts_with("b/t057#1\task\t") && first.contains(r#""decision":"deny""#),
        "{first}"
    );
    let changed = golden.replacen(r#""decision":"deny""#, r#""decision":"ask""#, 1);
    let fails = compare("b", &manifest, &computed, &changed);
    assert_eq!(fails, ["b/t057#1 ask: verdict differs from the golden"]);
    let mut hashed = computed.clone();
    hashed[0].2 = hashed[0].2.replacen("deny", "ask", 1);
    let fails = compare("b", &manifest, &hashed, &golden);
    assert!(
        fails.iter().any(|f| f.starts_with("b/t057#1 ask")),
        "{fails:?}"
    );
}

/// T-A1-04: a corpus below the manifest count fails.
#[test]
fn t_a1_04_corpus_below_the_manifest_fails() {
    let (manifest, computed) = b_rows();
    let golden = golden_of(&computed);
    let fewer = &computed[..computed.len() - 2];
    let fails = compare("b", &manifest, fewer, &golden);
    assert!(
        fails.iter().any(|f| f.contains("below the manifest")),
        "{fails:?}"
    );
    assert!(
        fails
            .iter()
            .any(|f| f.contains("b/t057#6") && f.contains("no corpus row")),
        "{fails:?}"
    );
    let mut bigger = manifest.clone();
    bigger[0].2 += 1;
    let fails = compare("b", &bigger, &computed, &golden);
    assert!(fails.iter().any(|f| f.contains("b/t057#7")), "{fails:?}");
}

/// The harness's own pieces: SHA-256 against FIPS 180-4's examples, packing round trips, and a hashed golden fails on a change.
#[test]
fn t_a1_04_harness_pieces() {
    assert_eq!(
        store::sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        store::sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        store::sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    for s in [
        "a".repeat(10_000),
        format!("x{}y", "ab".repeat(5_000)),
        format!("{{{}}}", r#"{"words":["a"]},"#.repeat(3_000)),
        "\u{e9}".repeat(5_000),
    ] {
        let packed = store::pack_text(&s);
        assert!(packed.len() < s.len() / 2, "not packed");
        assert_eq!(store::unpack_text(&packed).as_deref(), Some(s.as_str()));
        let v = store::pack(serde_json::Value::String(s.clone()));
        assert_eq!(store::unpack(v), serde_json::Value::String(s));
    }
    let (manifest, computed) = b_rows();
    let hashed: String = computed
        .iter()
        .map(|(k, m, j)| format!("{k}\t{m}\t{}\n", golden_value(j, true)))
        .collect();
    assert_eq!(
        compare("b", &manifest, &computed, &hashed),
        Vec::<String>::new()
    );
    let mut changed = computed.clone();
    changed[3].2.push(' ');
    let fails = compare("b", &manifest, &changed, &hashed);
    assert_eq!(
        fails,
        ["b/t057#2 acceptEdits: verdict differs from the golden"]
    );
    for hashed in [false, true] {
        let same = golden_text(&computed, hashed);
        assert!(same.contains("b/t057#2\tacceptEdits\t=\n"), "{same}");
        assert_eq!(
            compare("b", &manifest, &computed, &same),
            Vec::<String>::new()
        );
        let fails = compare("b", &manifest, &changed, &same);
        assert_eq!(
            fails,
            ["b/t057#2 acceptEdits: verdict differs from the golden"]
        );
    }
}
