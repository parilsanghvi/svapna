//! EL-T36: what a saved answer holds, what it never holds, and that it plays back whole in another run's folders (EL13).

use serde_json::{Value, json};

use crate::h::*;
use crate::live::{leak, replayed};

const PROJECT: &str = r"C:\Users\Someone\AppData\Local\Temp\qwert\hello-app";
const BASE: &str = r"C:\Users\Someone\AppData\Local\Temp\qwert";
const NEW_PROJECT: &str = r"D:\other\zxcvb\hello-app";
const NEW_BASE: &str = r"D:\other\zxcvb";

fn old() -> Vec<(&'static str, String)> {
    vec![
        ("{BASE}", BASE.to_owned()),
        ("{PROJECT}", PROJECT.to_owned()),
    ]
}

fn new() -> Vec<(&'static str, String)> {
    vec![
        ("{BASE}", NEW_BASE.to_owned()),
        ("{PROJECT}", NEW_PROJECT.to_owned()),
    ]
}

/// The three ways a folder is written.
fn forms(folder: &str) -> [String; 3] {
    [
        folder.to_owned(),
        folder.replace('\\', "/"),
        folder.replace('\\', "\\\\"),
    ]
}

fn secrets() -> Vec<(&'static str, String)> {
    vec![
        ("the key", CANARY.to_owned()),
        ("the user's name", "Someone".to_owned()),
        ("the computer's name", "DESKTOP-9QX".to_owned()),
    ]
}

/// Sends one chat call answered with these events; the rig, with what it saved.
async fn saved(events: &[Value]) -> Rig {
    let setup = Setup {
        marks: old(),
        secrets: secrets(),
        ..Setup::default()
    };
    let rig = Rig::with("t36", setup);
    let mut events = events.to_vec();
    events.push(last(&usage(1_000, 0, 100, 0)));
    let mut reply = Reply::sse(&events);
    reply
        .headers
        .push(("x-request-id".to_owned(), "HEADER-VALUE".to_owned()));
    rig.fake.tt.push(reply);
    let _ = rig.chat().await.expect("sent");
    rig
}

/// The parts of every event of a played-back answer.
fn parts(script: &[Value]) -> Vec<Value> {
    let steps = script
        .iter()
        .flat_map(|r| r["steps"].as_array().expect("steps"));
    steps
        .flat_map(|s| {
            let chunk = s["chunk"].as_str().expect("chunk");
            let event = chunk.strip_prefix("data: ").expect("an event");
            let event: Value = serde_json::from_str(event).expect("one event a step");
            let parts = event["candidates"][0]["content"]["parts"].clone();
            parts.as_array().cloned().unwrap_or_default()
        })
        .collect()
}

fn joined(parts: &[Value], thought: bool) -> String {
    let mine = parts.iter().filter(|p| (p["thought"] == true) == thought);
    mine.filter_map(|p| p["text"].as_str()).collect()
}

fn play(rig: &Rig) -> Vec<Value> {
    let file = rig
        .saved_text()
        .unwrap_or_else(|| panic!("nothing saved: {}", rig.stop()));
    let file: Value = serde_json::from_str(&file).expect("json");
    let script = file["replies"].as_array().expect("replies").clone();
    parts(&replayed(script, &marks(&new())))
}

/// EL-T36: every form of the run's folders becomes a mark in texts, thoughts and arguments; the file has the model, the date, the cost and the fingerprint, no header, signature or id; played back it is whole, in the new run's folders.
#[tokio::test]
async fn t36_a_marks_and_back() {
    let line = |project: &str, base: &str| {
        let mut all: Vec<String> = forms(project).into_iter().chain(forms(base)).collect();
        all.push(format!("{project}\\src\\print.js and {base}\\svwt\\x."));
        all.push(format!("{}/src/print.js", project.replace('\\', "/")));
        all.join(" | ") + " | https://example.com/a: b {PROJECTS} é"
    };
    let (was, will) = (line(PROJECT, BASE), line(NEW_PROJECT, NEW_BASE));
    let args = |t: &str| json!({ "path": t, "edits": [{ "old": t, "n": 3 }] });
    let events = [
        json!({ "responseId": "RESPONSE-ID", "modelVersion": "gemini-helium", "candidates": [{ "content": {
            "parts": [{ "text": was, "thought": true, "thoughtSignature": "SIGNATURE" }], "role": "model" }, "index": 0 }] }),
        chunk(&[text(&was)], None),
        chunk(
            &[
                json!({ "functionCall": { "name": "edit_file", "args": args(&was) }, "thoughtSignature": "SIGNATURE" }),
            ],
            None,
        ),
    ];
    let rig = saved(&events).await;
    let file = rig
        .saved_text()
        .unwrap_or_else(|| panic!("nothing saved: {}", rig.stop()));
    let low = file.to_ascii_lowercase();
    for gone in [
        "qwert",
        "someone",
        "hello-app",
        "signature",
        "response-id",
        "header-value",
        "x-goog",
        CANARY,
    ] {
        assert!(
            !low.contains(&gone.to_ascii_lowercase()),
            "{gone} is in {file}"
        );
    }
    let v: Value = serde_json::from_str(&file).expect("json");
    let got = [
        &v["model"],
        &v["date"],
        &v["costNanoUsd"],
        &v["fingerprint"],
        &v["cutByLimit"],
    ];
    let cost = json!(1_000 * IN + 100 * OUT);
    assert_eq!(
        got,
        [
            &json!(CHAT),
            &json!("2026-12-25"),
            &cost,
            &json!("f1"),
            &json!(false)
        ]
    );
    let back = play(&rig);
    assert_eq!(joined(&back, true), will);
    assert_eq!(joined(&back, false), will);
    let call = back
        .iter()
        .find(|p| p["functionCall"].is_object())
        .expect("the call");
    assert_eq!(
        call["functionCall"],
        json!({ "name": "edit_file", "args": args(&will) })
    );
}

/// EL-T36: a folder in another letter case becomes a mark too, and comes back as the new run's folder.
#[tokio::test]
async fn t36_b_any_letter_case() {
    let mut bad = Vec::new();
    for (form, want) in forms(PROJECT).iter().zip(forms(NEW_PROJECT)) {
        for said in [
            form.to_lowercase(),
            form.to_uppercase(),
            form.replace("Users", "uSERS"),
        ] {
            let rig = saved(&[chunk(&[text(&format!("In {said}\\src."))], None)]).await;
            if rig.saved_text().is_none() {
                bad.push(format!("{said}: {}", rig.stop()));
                continue;
            }
            let back = joined(&play(&rig), false);
            if back != format!("In {want}\\src.") {
                bad.push(format!("{said}: {back}"));
            }
        }
    }
    none(&bad);
}

/// EL-T36: a folder the stream cut in two, three or single letters still becomes its mark, in the text and in the thoughts, and the answer comes back whole.
#[tokio::test]
async fn t36_c_a_folder_cut_by_the_stream() {
    let mut bad = Vec::new();
    for (form, want) in forms(PROJECT).iter().zip(forms(NEW_PROJECT)) {
        let said = format!("Look in {form} now.");
        for size in [1, 7, 12, 30] {
            for thought in [true, false] {
                let letters: Vec<char> = said.chars().collect();
                let events: Vec<Value> = letters
                    .chunks(size)
                    .map(|c| {
                        let t: String = c.iter().collect();
                        chunk(
                            &[if thought {
                                json!({ "text": t, "thought": true })
                            } else {
                                text(&t)
                            }],
                            None,
                        )
                    })
                    .collect();
                let rig = saved(&events).await;
                let what = format!("{form} in pieces of {size}, thought {thought}");
                let Some(file) = rig.saved_text() else {
                    bad.push(format!("{what}: {}", rig.stop()));
                    continue;
                };
                if file.to_ascii_lowercase().contains("hello-app") {
                    bad.push(format!("{what}: the folder's name is in the file"));
                }
                let back = joined(&play(&rig), thought);
                if back != format!("Look in {want} now.") {
                    bad.push(format!("{what}: {back}"));
                }
            }
        }
    }
    none(&bad);
}

/// EL-T36: bytes cut anywhere by the network, inside a letter too, save the same file as whole events; with LF line ends, and without the last blank line.
#[tokio::test]
async fn t36_d_bytes_cut_by_the_network() {
    let events = [
        chunk(&[text("Grüße → 日本")], None),
        last(&usage(1_000, 0, 100, 0)),
    ];
    let body: String = events
        .iter()
        .map(|e| format!("data: {e}\r\n\r\n"))
        .collect();
    let whole = saved(&events[..1]).await.saved_text().expect("saved");
    for (what, body) in [
        ("CRLF", body.clone()),
        ("LF", body.replace("\r\n", "\n")),
        ("no last blank line", body.trim_end().to_owned()),
    ] {
        let rig = Rig::with(
            "t36d",
            Setup {
                marks: old(),
                secrets: secrets(),
                ..Setup::default()
            },
        );
        let mut reply = Reply::sse(&[]);
        reply.steps = body.bytes().map(|b| Step::Chunk(vec![b])).collect();
        rig.fake.tt.push(reply);
        let (_, passed) = rig.chat().await.expect("sent");
        assert_eq!(passed, body, "{what}: the answer changed on its way");
        assert_eq!(rig.saved_text().as_ref(), Some(&whole), "{what}");
    }
}

/// A text that must not be saved: the file isn't there, and the reason names what it is but not the value.
async fn refuses(events: &[Value], what: &str, value: &str) -> Result<(), String> {
    let rig = saved(events).await;
    if let Some(file) = rig.saved_text() {
        return Err(format!(
            "saved: {}",
            file.lines().find(|l| l.contains("parts")).unwrap_or("")
        ));
    }
    let why = rig.stop();
    if !why.contains(what) || why.contains(value) {
        return Err(format!("it said '{why}', expected '{what}'"));
    }
    Ok(())
}

/// EL-T36: the key, a name or a path outside the run's folders refuses the file, in any letter case, in a text, a thought or an argument.
#[tokio::test]
async fn t36_e_what_refuses_the_file() {
    let mut bad = Vec::new();
    for (value, what) in [
        (CANARY, "the key"),
        ("SOMEONE", "the user's name"),
        ("desktop-9qx", "the computer's name"),
        (r"C:\Windows\System32", "a path with a drive"),
        (r"d:\work", "a path with a drive"),
        ("E:/work/x", "a path with a drive"),
        (r"C:\\Windows\\System32", "a path with a drive"),
        ("file:///C:/work", "a path with a drive"),
        (r"\\?\C:\work", "a path with a drive"),
        (r"C:\Users\SOMEON~1\x", "a path with a drive"),
    ] {
        let said = format!("It is in {value}, I think.");
        let call = json!({ "functionCall": { "name": "list", "args": { "path": value } } });
        for (place, part) in [
            ("a text", text(&said)),
            ("a thought", json!({ "text": said, "thought": true })),
            ("an argument", call),
        ] {
            if let Err(e) = refuses(&[chunk(&[part], None)], what, value).await {
                bad.push(format!("{value} in {place}: {e}"));
            }
        }
    }
    none(&bad);
}

/// EL-T36: a path at the start of a line, or after a tab, refuses the file as one after a space does.
#[tokio::test]
async fn t36_f_a_path_at_the_start_of_a_line() {
    let mut bad = Vec::new();
    for before in ["", "\n", "\r\n", "\t", "`", "\"", "=", "("] {
        for path in [r"C:\work\secret.txt", "C:/work/secret.txt"] {
            let said = format!("The file is{before}{path}");
            let said = if before.is_empty() {
                path.to_owned()
            } else {
                said
            };
            let events = [chunk(&[text(&said)], None)];
            if let Err(e) = refuses(&events, "a path with a drive", path).await {
                bad.push(format!("{said:?}: {e}"));
            }
        }
    }
    none(&bad);
}

/// EL-T36: a key, a name or a path that the stream cut in two is still in the file for anyone who reads the answer, so it refuses the file too.
#[tokio::test]
async fn t36_g_a_secret_cut_by_the_stream() {
    let mut bad = Vec::new();
    for (value, at, what) in [
        (CANARY, 9, "the key"),
        ("Someone", 4, "the user's name"),
        ("DESKTOP-9QX", 8, "the computer's name"),
        (r"C:\work", 1, "a path with a drive"),
        (r"C:\work", 2, "a path with a drive"),
    ] {
        let (a, b) = value.split_at(at);
        let events = [
            chunk(&[text(&format!("It is {a}"))], None),
            chunk(&[text(&format!("{b}, I think."))], None),
        ];
        if let Err(e) = refuses(&events, what, value).await {
            bad.push(format!("{a} + {b}: {e}"));
        }
    }
    none(&bad);
}

/// EL-T36: the model's shell is Git Bash, where `C:\work` is `/c/work`: the run's folders in that form become marks or refuse the file, and any other such path refuses it.
#[test]
fn t36_h_git_bash_paths() {
    let posix =
        |p: &str| format!("/{}", p.replace(':', "").replace('\\', "/")).replacen("/C/", "/c/", 1);
    let mut bad = Vec::new();
    for path in [
        posix(BASE),
        "/c/work/secret.txt".to_owned(),
        "/d/work".to_owned(),
    ] {
        let text = marks(&old()).put(&format!("pwd says {path}"));
        if text.contains(&path) && leak(&text, &[]).is_none() {
            bad.push(path);
        }
    }
    none(&bad);
}

/// EL-T36: an answer without a name, a key or a path is kept: a paid answer isn't lost to an ordinary line of text.
#[tokio::test]
async fn t36_i_ordinary_text_is_kept() {
    let mut bad = Vec::new();
    for said in [
        "Two ways:\n\nOption A:\n- Hi there!\n\nOption B:\n- Welcome!",
        "Pick one, a:\tshort, b:\tlong",
        "Read https://nodejs.org/api/fs.html and http://localhost:8080/x",
        "```js\nconst fs = require('node:fs');\n```\nLine 1: loads `fs`.\nLine 2:\n  prints.",
        "1:/2",
        "Here are two ways. Option A:",
    ] {
        let rig = saved(&[chunk(&[text(said)], None)]).await;
        if rig.saved_text().is_none() {
            bad.push(format!("{said:?}: {}", rig.stop()));
        } else if joined(&play(&rig), false) != said {
            bad.push(format!(
                "{said:?} came back as {:?}",
                joined(&play(&rig), false)
            ));
        }
    }
    none(&bad);
}

/// EL-T36: an empty name is no name, and a name that is an ordinary word refuses the file by the letter of the rule.
#[test]
fn t36_j_names() {
    let file = "{\"text\":\"The user runs the app.\"}";
    assert_eq!(
        leak(
            file,
            &[("the user's name", ""), ("the computer's name", "")]
        ),
        None
    );
    for name in ["user", "USER", "app"] {
        assert_eq!(
            leak(file, &[("the user's name", name)]).as_deref(),
            Some("the user's name")
        );
    }
    assert_eq!(leak(file, &[("the user's name", "someone")]), None);
}

/// EL-T36: every answer of a task is kept in order; an answer cut by the token limit is marked, and a failed or broken one isn't saved.
#[tokio::test]
async fn t36_k_answers_in_order() {
    let rig = Rig::new("t36k");
    let u = usage(10, 0, 1, 0);
    rig.fake.tt.push_all([
        Reply::error(503, &json!({ "error": { "code": 503 } })),
        answer("one", &u),
        Reply::sse(&[chunk(&[text("broken")], None)]).with_step(1, Step::Fail),
        answer("two", &u),
    ]);
    for _ in 0..4 {
        let _ = rig.chat().await;
    }
    let read = |rig: &Rig| -> Value {
        serde_json::from_str(&rig.saved_text().expect("saved")).expect("json")
    };
    let file = read(&rig);
    let all = parts(file["replies"].as_array().expect("replies"));
    assert_eq!(joined(&all, false), "onetwo");
    assert_eq!(file["cutByLimit"], false);
    assert_eq!(file["costNanoUsd"], json!(2 * (10 * IN + OUT) + MOST));
    let mut cut = last(&u);
    cut["candidates"][0]["finishReason"] = json!("MAX_TOKENS");
    rig.fake.tt.push(Reply::sse(&[cut]));
    let _ = rig.chat().await;
    assert_eq!(read(&rig)["cutByLimit"], true);
}
