//! End-look tests of the saved answers (EL-T37's last row, EL-T38, and what a saved answer may hold, EL13), written by the test agent. Every check is a function over a folder, run on temp folders and then on the real one.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use regex::Regex;
use serde_json::{Value, json};

use crate::fingerprint::todays;

const STANDS_IN: &str = "stands-in.json";
const DUE: &str = "EL12's paid run is due: scripts/tests/end-look.ps1 -Live. If the change can't change what the model does, or this month's $2 are used up, a line in stands-in.json with today's fingerprint, a reason and who accepted it stands in for the run (EL15)";

fn real() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/tests/end-look/recorded")
}

fn read(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("can't be read: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("isn't JSON: {e}"))
}

fn answers(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), p))
        .filter(|(name, _)| name != STANDS_IN)
        .collect();
    found.sort();
    found
}

fn stands_in(dir: &Path, today: &str) -> Result<String, String> {
    let path = dir.join(STANDS_IN);
    if !path.exists() {
        return Err("there is no stands-in.json".to_owned());
    }
    let line = read(&path).map_err(|e| format!("stands-in.json {e}"))?;
    let field = |name: &str| line[name].as_str().map_or("", str::trim).to_owned();
    if field("fingerprint") != today {
        return Err("stands-in.json is for another fingerprint, not today's".to_owned());
    }
    for name in ["reason", "acceptedBy"] {
        if field(name).is_empty() {
            return Err(format!("stands-in.json has no {name}"));
        }
    }
    Ok(format!(
        "{}, accepted by {}",
        field("reason"),
        field("acceptedBy")
    ))
}

/// What to print when the saved answers count, or why they don't.
fn check(dir: &Path, today: &str) -> Result<String, String> {
    let found = answers(dir);
    let mut broken: Vec<String> = (1..=5)
        .map(|n| format!("explain-{n}.json"))
        .filter(|name| !found.iter().any(|(have, _)| have == name))
        .map(|name| format!("{name} is missing"))
        .collect();
    let mut stale = Vec::new();
    for (name, path) in &found {
        match read(path) {
            Err(e) => broken.push(format!("{name} {e}")),
            Ok(v) => match v["fingerprint"].as_str() {
                None => broken.push(format!("{name} has no fingerprint")),
                Some(f) if f != today => stale.push(name.as_str()),
                Some(_) => {}
            },
        }
    }
    if !broken.is_empty() {
        return Err(format!(
            "The saved answers can't be used: {}. {DUE}. A line can't replace a missing or broken answer.",
            broken.join("; ")
        ));
    }
    if stale.is_empty() {
        return Ok("The saved answers are of today's model, prompt and tools.".to_owned());
    }
    match stands_in(dir, today) {
        Ok(why) => Ok(format!(
            "The saved answers are older than today's model, prompt or tools; a line stands in for the run: {why}."
        )),
        Err(e) => Err(format!(
            "The model, the system prompt or the tools changed since {} (today's fingerprint is {today}). {DUE}. Now {e}.",
            stale.join(", ")
        )),
    }
}

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("svapna-recorded-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).expect("a temp folder");
        Self(dir)
    }

    fn with(names: &[&str], fingerprint: &str) -> Self {
        let t = Self::new();
        for name in names {
            t.put(name, &json!({ "fingerprint": fingerprint }).to_string());
        }
        t
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).expect("a file");
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const FIVE: [&str; 5] = [
    "explain-1.json",
    "explain-2.json",
    "explain-3.json",
    "explain-4.json",
    "explain-5.json",
];

fn refused(dir: &Path, today: &str, says: &str) {
    let e = check(dir, today).expect_err(says);
    assert!(e.contains(says), "it doesn't say '{says}': {e}");
    assert!(e.contains("EL12's paid run is due"), "{e}");
    assert!(e.contains("a line in stands-in.json"), "{e}");
}

#[test]
fn t37_f_saved_answers_that_count() {
    let t = Temp::with(&FIVE, "now");
    check(&t.0, "now").expect("five fresh answers, no change and no question");
    t.put("question.json", r#"{"fingerprint":"now"}"#);
    check(&t.0, "now").expect("a sixth");
}

#[test]
fn t37_g_saved_answers_that_do_not_count() {
    let t = Temp::new();
    refused(&t.0, "now", "explain-1.json is missing");
    refused(&t.0.join("none"), "now", "explain-1.json is missing");
    for name in FIVE {
        let t = Temp::with(&FIVE, "now");
        fs::remove_file(t.0.join(name)).unwrap();
        refused(&t.0, "now", &format!("{name} is missing"));
        for torn in ["{}", r#"{"fingerprint":null}"#, r#"{"fingerprint":7}"#] {
            t.put(name, torn);
            refused(&t.0, "now", &format!("{name} has no fingerprint"));
        }
        t.put(name, r#"{"fingerprint":"no"#);
        refused(&t.0, "now", &format!("{name} isn't JSON"));
        t.put(name, r#"{"fingerprint":"then"}"#);
        refused(&t.0, "now", &format!("changed since {name}"));
    }
    let t = Temp::with(&FIVE, "now");
    t.put("change.json", r#"{"fingerprint":"then"}"#);
    refused(&t.0, "now", "changed since change.json");
}

#[test]
fn t38_a_line_that_stands_in() {
    let t = Temp::with(&FIVE, "then");
    let line = json!({ "fingerprint": "now", "reason": "a spelling fix", "acceptedBy": "Fable" });
    t.put(STANDS_IN, &line.to_string());
    let said = check(&t.0, "now").expect("a line for today");
    assert!(said.contains("a spelling fix, accepted by Fable"), "{said}");
    for name in FIVE {
        let text = fs::read_to_string(t.0.join(name)).unwrap();
        assert_eq!(text, r#"{"fingerprint":"then"}"#, "{name} was touched");
    }
    refused(&t.0, "one more change", "for another fingerprint");
}

#[test]
fn t38_b_lines_that_do_not() {
    let t = Temp::with(&FIVE, "then");
    refused(&t.0, "now", "there is no stands-in.json");
    let good = json!({ "fingerprint": "now", "reason": "a spelling fix", "acceptedBy": "Fable" });
    for (field, says) in [
        ("reason", "has no reason"),
        ("acceptedBy", "has no acceptedBy"),
        ("fingerprint", "for another fingerprint"),
    ] {
        for bad in [Value::Null, json!(""), json!(" \t\n"), json!(7)] {
            let mut line = good.clone();
            line[field] = bad;
            t.put(STANDS_IN, &line.to_string());
            refused(&t.0, "now", says);
        }
        let mut line = good.clone();
        line.as_object_mut().unwrap().remove(field);
        t.put(STANDS_IN, &line.to_string());
        refused(&t.0, "now", says);
    }
    let mut older = good.clone();
    older["fingerprint"] = json!("then");
    t.put(STANDS_IN, &older.to_string());
    refused(&t.0, "now", "for another fingerprint");
    t.put(STANDS_IN, "{");
    refused(&t.0, "now", "stands-in.json isn't JSON");
    t.put(STANDS_IN, &good.to_string());
    fs::remove_file(t.0.join(FIVE[2])).unwrap();
    refused(&t.0, "now", "explain-3.json is missing");
}

#[test]
fn t37_h_the_real_saved_answers_are_todays() {
    match check(&real(), &todays()) {
        Ok(said) => writeln!(io::stderr(), "{said}").expect("standard error"),
        Err(why) => panic!("{why}"),
    }
}

fn strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|v| strings(v, out)),
        Value::Object(o) => {
            for (k, v) in o {
                out.push(k.clone());
                strings(v, out);
            }
        }
        _ => {}
    }
}

fn texts(v: &Value, out: &mut String) {
    match v {
        Value::Array(a) => a.iter().for_each(|v| texts(v, out)),
        Value::Object(o) => {
            for (k, v) in o {
                match v {
                    Value::String(s) if k == "text" => out.push_str(s),
                    v => texts(v, out),
                }
            }
        }
        _ => {}
    }
}

fn wrong(raw: &str) -> Vec<String> {
    let Ok(mut v) = serde_json::from_str::<Value>(raw) else {
        return vec!["isn't JSON".to_owned()];
    };
    let mut bad = Vec::new();
    if v["cutByLimit"] != json!(false) {
        bad.push(format!("cutByLimit is {}", v["cutByLimit"]));
    }
    if v["maxOutputTokens"] != json!(8192) {
        bad.push(format!("maxOutputTokens is {}", v["maxOutputTokens"]));
    }
    let mut all = vec![];
    let replies = v["replies"].as_array_mut().map(std::mem::take);
    if replies.as_ref().is_none_or(Vec::is_empty) {
        bad.push("no replies".to_owned());
    }
    for mut reply in replies.unwrap_or_default() {
        let mut whole = String::new();
        for step in reply["steps"].as_array_mut().into_iter().flatten() {
            let Some(Value::String(chunk)) = step.get_mut("chunk").map(Value::take) else {
                continue;
            };
            for line in chunk.lines().filter(|l| !l.trim().is_empty()) {
                let event = line
                    .strip_prefix("data:")
                    .map(serde_json::from_str::<Value>);
                if let Some(Ok(event)) = event {
                    strings(&event, &mut all);
                    texts(&event, &mut whole);
                } else {
                    bad.push("a chunk isn't one whole event".to_owned());
                }
            }
        }
        all.push(whole);
        strings(&reply, &mut all);
    }
    strings(&v, &mut all);
    let drive = Regex::new(r"(?i)(^|[^a-z0-9])[a-z]:[\\/]").unwrap();
    let bash = Regex::new(r"(?i)(^|[^a-z0-9._/~}-])(/mnt|/cygdrive)?/[a-z]/[^\s/]").unwrap();
    for (what, found) in [
        ("a drive path", all.iter().any(|s| drive.is_match(s))),
        ("a Git Bash path", all.iter().any(|s| bash.is_match(s))),
        (
            "a key",
            raw.contains("AIza") || all.iter().any(|s| s.contains("AIza")),
        ),
        (
            "thoughtSignature",
            all.iter().any(|s| s.contains("thoughtSignature")),
        ),
        ("responseId", all.iter().any(|s| s.contains("responseId"))),
    ] {
        if found {
            bad.push(format!("it holds {what}"));
        }
    }
    bad
}

fn saved(parts: &[Value]) -> Value {
    let steps: Vec<_> = parts
        .iter()
        .map(|p| {
            let event = json!({ "candidates": [{ "content": { "parts": [p] } }] });
            json!({ "chunk": format!("data: {event}\r\n\r\n") })
        })
        .collect();
    json!({ "cutByLimit": false, "maxOutputTokens": 8192, "replies": [{ "status": 200, "steps": steps }] })
}

#[test]
fn t36_a_what_a_saved_answer_may_not_hold() {
    let key = format!("{}{}", "AI", "zaSyCANARY");
    for (says, parts) in [
        ("a drive path", vec![json!({ "text": r"in C:\work\x" })]),
        ("a drive path", vec![json!({ "text": "first\nd:/work" })]),
        (
            "a drive path",
            vec![json!({ "text": "in C" }), json!({ "text": r":\work" })],
        ),
        (
            "a drive path",
            vec![json!({ "functionCall": { "args": { "path": r"\\?\E:\x" } } })],
        ),
        ("a Git Bash path", vec![json!({ "text": "cd /c/work" })]),
        ("a Git Bash path", vec![json!({ "text": "ls '/mnt/e/x'" })]),
        (
            "a Git Bash path",
            vec![json!({ "text": "cd /c" }), json!({ "text": "/work" })],
        ),
        ("a key", vec![json!({ "text": key })]),
        (
            "a key",
            vec![json!({ "text": &key[..2] }), json!({ "text": &key[2..] })],
        ),
        (
            "thoughtSignature",
            vec![json!({ "text": "", "thoughtSignature": "x" })],
        ),
        ("responseId", vec![json!({ "responseId": "x" })]),
    ] {
        let got = wrong(&saved(&parts).to_string());
        assert_eq!(got, [format!("it holds {says}")], "{parts:?}");
    }
    let mut outside = saved(&[json!({ "text": "ok" })]);
    outside["model"] = json!(r"C:\x");
    assert_eq!(wrong(&outside.to_string()), ["it holds a drive path"]);
}

#[test]
fn t36_b_what_a_saved_answer_must_say() {
    let plain = "Option A:\nsee https://a.b/c/d, src/a/b.js, {PROJECT:slashes}/a/b, {HOME}\\x and `node:fs`";
    let good = saved(&[json!({ "text": plain })]);
    assert_eq!(wrong(&good.to_string()), [""; 0]);
    for (field, value, says) in [
        ("cutByLimit", json!(true), "cutByLimit is true"),
        ("cutByLimit", Value::Null, "cutByLimit is null"),
        ("maxOutputTokens", json!(65536), "maxOutputTokens is 65536"),
        ("maxOutputTokens", Value::Null, "maxOutputTokens is null"),
        ("replies", json!([]), "no replies"),
        (
            "replies",
            json!([{ "steps": [{ "chunk": "data: {" }] }]),
            "a chunk isn't one whole event",
        ),
    ] {
        let mut bad = good.clone();
        bad[field] = value;
        assert_eq!(wrong(&bad.to_string()), [says]);
    }
}

#[test]
fn t36_c_the_real_saved_answers() {
    let found = answers(&real());
    assert!(found.len() >= 5, "only {} saved answers", found.len());
    for (name, path) in found {
        let raw = fs::read_to_string(&path).expect("a saved answer");
        assert_eq!(wrong(&raw), [""; 0], "{name}");
    }
}
