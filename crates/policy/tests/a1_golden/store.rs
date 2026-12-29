//! The golden files' formats: inputs, tables, manifest and verdict lines, run-length packing of long strings, SHA-256, and the fail-closed comparison (T-A1-03, T-A1-04).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use svapna_policy::{Action, Context, EngineOptions, Rule};

use crate::support::{Fs, fnv, fs0};

/// The folder of the A1 golden files.
pub fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/a1")
}

/// The two modes every row is recorded in.
pub const MODES: [&str; 2] = ["ask", "acceptEdits"];

/// The corpus parts of T-A1-03, in order.
pub const PARTS: [&str; 5] = ["a", "b", "c", "d", "e"];

/// Reads a golden file; a missing one is an error and is never created here (T-A1-04).
pub fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|e| format!("golden file {} can't be read: {e}", path.display()))
}

/// One evaluation input of the corpus.
#[derive(Clone)]
pub struct Input {
    pub key: String,
    pub action: Action,
    pub rules: Vec<Rule>,
    pub ctx: Context,
    pub fs: String,
    pub options: EngineOptions,
    pub changed: Option<Vec<String>>,
}

/// The contexts and resolver tables the inputs name by id.
#[derive(Default)]
pub struct Tables {
    pub ctx: BTreeMap<String, Context>,
    pub rules: BTreeMap<String, Vec<Rule>>,
    pub fs: BTreeMap<String, Value>,
}

impl Tables {
    /// The id of this resolver table, kept for writing.
    pub fn fs_id(&mut self, fs: &Fs) -> String {
        self.fs_value_id(fs.dump())
    }

    pub fn fs_value_id(&mut self, dump: Value) -> String {
        let id = fnv(&dump.to_string());
        self.fs.entry(id.clone()).or_insert(dump);
        id
    }

    pub fn ctx_id(&mut self, ctx: &Context) -> String {
        let id = fnv(&serde_json::to_string(ctx).expect("context json"));
        self.ctx.entry(id.clone()).or_insert_with(|| ctx.clone());
        id
    }

    pub fn rules_id(&mut self, rules: &[Rule]) -> String {
        let id = fnv(&serde_json::to_string(rules).expect("rules json"));
        self.rules
            .entry(id.clone())
            .or_insert_with(|| rules.to_vec());
        id
    }

    /// The tables file: one line per context, rule set and resolver table, the last as a change from FS0.
    pub fn encode(&self) -> String {
        let base = fs0().dump();
        let mut out = String::new();
        for (id, c) in &self.ctx {
            let _ = writeln!(out, "{}", json!({ "ctx": id, "value": c }));
        }
        for (id, r) in &self.rules {
            let _ = writeln!(out, "{}", pack(json!({ "rules": id, "value": r })));
        }
        for (id, d) in &self.fs {
            let _ = writeln!(
                out,
                "{}",
                pack(json!({ "fs": id, "delta": delta(&base, d) }))
            );
        }
        out
    }

    pub fn decode(text: &str) -> Result<Self, String> {
        let base = fs0().dump();
        let mut t = Self::default();
        for line in text.split('\n').filter(|l| !l.is_empty()) {
            let v = unpack(serde_json::from_str(line).map_err(|e| format!("tables: {e}"))?);
            if let Some(id) = v.get("ctx").and_then(Value::as_str) {
                let c = serde_json::from_value(v["value"].clone())
                    .map_err(|e| format!("tables ctx {id}: {e}"))?;
                t.ctx.insert(id.to_owned(), c);
            } else if let Some(id) = v.get("rules").and_then(Value::as_str) {
                let r = serde_json::from_value(v["value"].clone())
                    .map_err(|e| format!("tables rules {id}: {e}"))?;
                t.rules.insert(id.to_owned(), r);
            } else if let Some(id) = v.get("fs").and_then(Value::as_str) {
                t.fs.insert(id.to_owned(), apply(&base, &v["delta"]));
            } else {
                return Err(format!("tables: unknown line {line}"));
            }
        }
        Ok(t)
    }

    /// The resolver for a table id.
    pub fn resolver(&self, id: &str) -> Result<Fs, String> {
        let dump = self
            .fs
            .get(id)
            .ok_or_else(|| format!("no resolver table {id}"))?;
        if fnv(&dump.to_string()) != id {
            return Err(format!("resolver table {id} does not match its id"));
        }
        Fs::from_dump(dump).ok_or_else(|| format!("resolver table {id} is malformed"))
    }
}

/// A resolver table as its change from a base table.
fn delta(base: &Value, full: &Value) -> Value {
    let empty = serde_json::Map::new();
    let b = base["entries"].as_object().unwrap_or(&empty);
    let f = full["entries"].as_object().unwrap_or(&empty);
    let set: serde_json::Map<String, Value> = f
        .iter()
        .filter(|(k, e)| b.get(*k) != Some(*e))
        .map(|(k, e)| (k.clone(), e.clone()))
        .collect();
    let del: Vec<&String> = b.keys().filter(|k| !f.contains_key(*k)).collect();
    json!({ "set": set, "del": del, "fixed": full["fixed"] })
}

fn apply(base: &Value, delta: &Value) -> Value {
    let mut entries = base["entries"].as_object().cloned().unwrap_or_default();
    for k in delta["del"].as_array().into_iter().flatten() {
        if let Some(k) = k.as_str() {
            entries.remove(k);
        }
    }
    for (k, e) in delta["set"].as_object().into_iter().flatten() {
        entries.insert(k.clone(), e.clone());
    }
    let sorted: BTreeMap<String, Value> = entries.into_iter().collect();
    let entries: serde_json::Map<String, Value> = sorted.into_iter().collect();
    json!({ "entries": entries, "fixed": delta["fixed"] })
}

impl Input {
    /// One line of an inputs file.
    pub fn encode(&self, tables: &mut Tables) -> String {
        let mut v = json!({
            "key": self.key,
            "action": self.action,
            "rules": tables.rules_id(&self.rules),
            "ctx": tables.ctx_id(&self.ctx),
            "fs": self.fs,
        });
        if self.options != EngineOptions::default() {
            v["options"] = json!([
                self.options.scripts_rule_in_ask,
                self.options.scripts_rule_in_accept_edits
            ]);
        }
        if let Some(c) = &self.changed {
            v["changed"] = json!(c);
        }
        pack(v).to_string()
    }

    pub fn decode(line: &str, tables: &Tables) -> Result<Self, String> {
        let v = unpack(serde_json::from_str(line).map_err(|e| format!("input line: {e}"))?);
        let key = v["key"].as_str().ok_or("input without key")?.to_owned();
        let bad = |what: &str| format!("{key}: bad {what}");
        let ctx_id = v["ctx"].as_str().ok_or_else(|| bad("ctx"))?;
        let rules_id = v["rules"].as_str().ok_or_else(|| bad("rules"))?;
        let options = match v.get("options") {
            None => Vec::new(),
            Some(o) => o.as_array().cloned().ok_or_else(|| bad("options"))?,
        };
        let flag = |i: usize| -> Result<bool, String> {
            if options.is_empty() {
                Ok(false)
            } else {
                options
                    .get(i)
                    .and_then(Value::as_bool)
                    .ok_or_else(|| bad("options"))
            }
        };
        Ok(Self {
            action: serde_json::from_value(v["action"].clone()).map_err(|_| bad("action"))?,
            rules: tables
                .rules
                .get(rules_id)
                .cloned()
                .ok_or_else(|| bad("rules id"))?,
            ctx: tables
                .ctx
                .get(ctx_id)
                .cloned()
                .ok_or_else(|| bad("ctx id"))?,
            fs: v["fs"].as_str().ok_or_else(|| bad("fs"))?.to_owned(),
            options: EngineOptions {
                scripts_rule_in_ask: flag(0)?,
                scripts_rule_in_accept_edits: flag(1)?,
            },
            changed: match v.get("changed") {
                None => None,
                Some(c) => Some(serde_json::from_value(c.clone()).map_err(|_| bad("changed"))?),
            },
            key,
        })
    }
}

/// The manifest: per part and group, the row count; row keys are `<part>/<group>#1` to `#count`.
pub type Manifest = Vec<(String, String, usize)>;

pub fn manifest_text(m: &Manifest) -> String {
    let mut out = String::from(
        "# A1 golden corpus (T-A1-03): part, group, rows; every row has an ask and an acceptEdits verdict\n",
    );
    for (part, group, n) in m {
        let _ = writeln!(out, "{part}\t{group}\t{n}");
    }
    out
}

pub fn parse_manifest(text: &str) -> Result<Manifest, String> {
    let mut m = Vec::new();
    for line in text
        .split('\n')
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [part, group, n] = f[..] else {
            return Err(format!("manifest line {line:?}"));
        };
        let n = n.parse().map_err(|_| format!("manifest count {line:?}"))?;
        m.push((part.to_owned(), group.to_owned(), n));
    }
    Ok(m)
}

/// The manifest groups of a list of keys `<part>/<group>#<n>`, in first-seen order.
pub fn groups(part: &str, keys: &[String]) -> Manifest {
    let mut m: Manifest = Vec::new();
    for k in keys {
        let group = k
            .strip_prefix(&format!("{part}/"))
            .and_then(|r| r.rsplit_once('#'))
            .map_or(k.as_str(), |(g, _)| g);
        match m.last_mut() {
            Some((_, g, n)) if g == group => *n += 1,
            _ => m.push((part.to_owned(), group.to_owned(), 1)),
        }
    }
    m
}

/// What a golden line stores for a verdict: the JSON, the JSON run-length packed, or (corpus (d)) its SHA-256.
pub fn golden_value(json: &str, hashed: bool) -> String {
    if hashed {
        format!("sha256:{}", sha256_hex(json.as_bytes()))
    } else {
        pack_text(json)
    }
}

/// A golden file's text: one line per verdict; an acceptEdits verdict equal to the same row's ask verdict is stored as `=`.
pub fn golden_text(computed: &[(String, String, String)], hashed: bool) -> String {
    let mut out = String::new();
    let mut ask: Option<(&str, &str)> = None;
    for (k, m, j) in computed {
        let value = if m == "acceptEdits" && ask == Some((k.as_str(), j.as_str())) {
            "=".to_owned()
        } else {
            golden_value(j, hashed)
        };
        ask = (m == "ask").then_some((k.as_str(), j.as_str()));
        let _ = writeln!(out, "{k}\t{m}\t{value}");
    }
    out
}

/// Whether a computed verdict JSON matches a stored golden value.
fn matches(json: &str, stored: &str) -> bool {
    if let Some(h) = stored.strip_prefix("sha256:") {
        sha256_hex(json.as_bytes()) == h
    } else if stored.starts_with('[') {
        unpack_text(stored).is_some_and(|t| t == json)
    } else {
        json == stored
    }
}

/// Compares computed verdicts with a golden file under the manifest; every failure names its row key (T-A1-04).
pub fn compare(
    part: &str,
    manifest: &Manifest,
    computed: &[(String, String, String)],
    golden: &str,
) -> Vec<String> {
    let mut fails = Vec::new();
    let mut expected = BTreeSet::new();
    for (p, group, n) in manifest.iter().filter(|(p, _, _)| p == part) {
        for i in 1..=*n {
            for mode in MODES {
                expected.insert((format!("{p}/{group}#{i}"), mode.to_owned()));
            }
        }
    }
    let mut stored = BTreeMap::new();
    for line in golden.split('\n').filter(|l| !l.is_empty()) {
        let mut f = line.splitn(3, '\t');
        let (Some(k), Some(m), Some(v)) = (f.next(), f.next(), f.next()) else {
            fails.push(format!("{part}: malformed golden line {line:.80}"));
            continue;
        };
        if stored.insert((k.to_owned(), m.to_owned()), v).is_some() {
            fails.push(format!("{k} {m}: two golden verdicts"));
        }
    }
    let same: Vec<(String, String)> = stored
        .iter()
        .filter(|(_, v)| **v == "=")
        .map(|(k, _)| k.clone())
        .collect();
    for (k, m) in same {
        match stored.get(&(k.clone(), "ask".to_owned())) {
            Some(v) if m != "ask" && *v != "=" => {
                let v = *v;
                stored.insert((k, m), v);
            }
            _ => fails.push(format!("{k} {m}: `=` with no ask verdict to repeat")),
        }
    }
    let mut got = BTreeMap::new();
    for (k, m, j) in computed {
        if got.insert((k.clone(), m.clone()), j).is_some() {
            fails.push(format!("{k} {m}: two corpus rows"));
        }
    }
    for e in &expected {
        match (stored.get(e), got.get(e)) {
            (None, _) => fails.push(format!(
                "{} {}: manifest key with no golden verdict",
                e.0, e.1
            )),
            (_, None) => fails.push(format!(
                "{} {}: manifest key with no corpus row (corpus below the manifest count)",
                e.0, e.1
            )),
            (Some(s), Some(j)) if !matches(j, s) => {
                fails.push(format!("{} {}: verdict differs from the golden", e.0, e.1));
            }
            _ => {}
        }
    }
    for k in stored.keys().filter(|k| !expected.contains(*k)) {
        fails.push(format!(
            "{} {}: golden verdict with no manifest key",
            k.0, k.1
        ));
    }
    for k in got.keys().filter(|k| !expected.contains(*k)) {
        fails.push(format!("{} {}: corpus row with no manifest key", k.0, k.1));
    }
    if got.len() < expected.len() {
        fails.push(format!(
            "{part}: {} corpus verdicts, below the manifest's {}",
            got.len(),
            expected.len()
        ));
    }
    fails
}

/// NX: none of A1's new keys or words in an Ask or Accept edits verdict.
pub fn nx(json: &str) -> Result<(), String> {
    fn walk(v: &Value) -> Result<(), String> {
        match v {
            Value::Object(o) => {
                for (k, x) in o {
                    if ["hardStop", "evidence", "readTargets", "runFiles"].contains(&k.as_str()) {
                        return Err(format!("key {k}"));
                    }
                    if (k == "decision" && x == "judge")
                        || (k == "kind" && (x == "autoJudge" || x == "unpinnedRun"))
                    {
                        return Err(format!("{k} {x}"));
                    }
                    walk(x)?;
                }
                Ok(())
            }
            Value::Array(a) => a.iter().try_for_each(walk),
            _ => Ok(()),
        }
    }
    walk(&serde_json::from_str(json).map_err(|e| e.to_string())?)
}

/// The shortest strings worth packing, and the shortest verdict texts.
const PACK_STRING: usize = 256;
const PACK_TEXT: usize = 4096;
/// The longest repeated unit looked for.
const UNIT: usize = 128;

/// A text as literal pieces and `[unit, count]` repeats.
fn segments(s: &str) -> Vec<Value> {
    let c: Vec<char> = s.chars().collect();
    let n = c.len();
    let mut out = Vec::new();
    let (mut i, mut lit) = (0, 0);
    while i < n {
        let mut best = (0, 0);
        for l in 1..=UNIT {
            if i + 2 * l > n {
                break;
            }
            if c[i..i + l] != c[i + l..i + 2 * l] {
                continue;
            }
            let mut reps = 2;
            while i + (reps + 1) * l <= n && c[i..i + l] == c[i + reps * l..i + (reps + 1) * l] {
                reps += 1;
            }
            if reps * l >= 64 && reps * l > best.0 * best.1 {
                best = (l, reps);
                if reps * l == n - i {
                    break;
                }
            }
        }
        if best.1 == 0 {
            i += 1;
            continue;
        }
        if lit < i {
            out.push(Value::String(c[lit..i].iter().collect()));
        }
        out.push(json!([c[i..i + best.0].iter().collect::<String>(), best.1]));
        i += best.0 * best.1;
        lit = i;
    }
    if lit < n {
        out.push(Value::String(c[lit..].iter().collect()));
    }
    out
}

fn unsegment(segs: &[Value]) -> Option<String> {
    let mut s = String::new();
    for seg in segs {
        match seg {
            Value::String(t) => s.push_str(t),
            Value::Array(a) => {
                let [Value::String(unit), count] = &a[..] else {
                    return None;
                };
                s.push_str(&unit.repeat(usize::try_from(count.as_u64()?).ok()?));
            }
            _ => return None,
        }
    }
    Some(s)
}

/// Packs every long, repetitive string of a value as `{"rle": segments}`.
pub fn pack(v: Value) -> Value {
    match v {
        Value::String(s) if s.chars().count() >= PACK_STRING => {
            let segs = segments(&s);
            if Value::Array(segs.clone()).to_string().len() * 2 < s.len() {
                json!({ "rle": segs })
            } else {
                Value::String(s)
            }
        }
        Value::Array(a) => Value::Array(a.into_iter().map(pack).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, x)| (k, pack(x))).collect()),
        other => other,
    }
}

pub fn unpack(v: Value) -> Value {
    match v {
        Value::Object(o) if o.len() == 1 && o.get("rle").is_some_and(Value::is_array) => {
            let segs = o["rle"].as_array().cloned().unwrap_or_default();
            unsegment(&segs).map_or(Value::Null, Value::String)
        }
        Value::Array(a) => Value::Array(a.into_iter().map(unpack).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, x)| (k, unpack(x))).collect()),
        other => other,
    }
}

/// A verdict text as stored: itself, or its packed segments when that is under half its size.
pub fn pack_text(s: &str) -> String {
    if s.len() >= PACK_TEXT {
        let packed = Value::Array(segments(s)).to_string();
        if packed.len() * 2 < s.len() {
            return packed;
        }
    }
    s.to_owned()
}

pub fn unpack_text(s: &str) -> Option<String> {
    let v: Value = serde_json::from_str(s).ok()?;
    unsegment(v.as_array()?)
}

/// SHA-256 (FIPS 180-4) as lower-case hex.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}
