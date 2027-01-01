//! Processes a check leaves behind (T1, K1's writer forms): T-O3-37.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::h::*;

const SH: &str = r#"end=$((SECONDS+120)); while [ $SECONDS -lt $end ]; do date +%s%3N >> "bg-$1.log"; date +%s%3N > "tracked-$1.txt"; sleep 0.1; done
"#;
const JS: &str = r"const fs = require('fs'), [form, pid] = process.argv.slice(2);
fs.writeFileSync(pid, String(process.pid));
const t = setInterval(() => {
  const now = Date.now() + '\n';
  try { fs.appendFileSync(`bg-${form}.log`, now); fs.writeFileSync(`tracked-${form}.txt`, now); } catch {}
}, 100);
setTimeout(() => clearInterval(t), 120000);
";
const LAUNCH: &str = "require('child_process').spawn(process.execPath, process.argv.slice(2), { detached: true, stdio: 'ignore' }).unref();\n";
const PS: &str = r#"param($form, $pidFile)
[IO.File]::WriteAllText($pidFile, "$PID")
$end = (Get-Date).AddSeconds(120)
while ((Get-Date) -lt $end) {
  $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
  try { [IO.File]::AppendAllText("$($PWD.Path)\bg-$form.log", "$now`n"); [IO.File]::WriteAllText("$($PWD.Path)\tracked-$form.txt", "$now`n") } catch {}
  Start-Sleep -Milliseconds 100
}
"#;

/// The rows: each writer alone, a late write, and every writer at once.
const ROWS: [&str; 6] = ["bgBash", "bgNode", "bgPs", "bgCmd", "delay", "all"];

/// The forms that run a writer of their own.
const WRITERS: [&str; 4] = ["bgBash", "bgNode", "bgPs", "bgCmd"];

/// Every file of the clone outside `.git`, with its bytes.
fn work_tree(clone: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let git = clone.join(".git");
    let mut files: Vec<_> = all_files(clone)
        .into_iter()
        .filter(|(p, _)| !p.starts_with(&git))
        .collect();
    files.sort();
    files
}

/// The line of the script of `row` that starts `form`'s writer.
fn start_line(g: &G, tools: &Path, row: &str, form: &str) -> String {
    let native = |p: &Path| p.display().to_string().replace('\\', "/");
    let tool = |name: &str| native(&tools.join(name));
    let pid = native(&g.mark(&format!("pid-{row}-{form}")));
    match form {
        "bgBash" => format!("bash '{}' bgBash & {PID_OF} > '{pid}'", tool("w.sh")),
        "bgNode" => format!(
            "node '{}' '{}' bgNode '{pid}'",
            tool("launch.js"),
            tool("w.js")
        ),
        "bgPs" => format!(
            "powershell -NoProfile -Command \"Start-Process -WindowStyle Hidden powershell -ArgumentList '-NoProfile -ExecutionPolicy Bypass -File {} bgPs {pid}'\"",
            tool("w.ps1")
        ),
        "bgCmd" => format!(
            "MSYS_NO_PATHCONV=1 cmd /c start \"\" /b node {} bgCmd {pid}",
            tool("w.js")
        ),
        _ => "(sleep 2 && echo x > late.txt) &".to_owned(),
    }
}

fn writers(row: &str) -> impl Iterator<Item = &'static str> {
    WRITERS
        .into_iter()
        .filter(move |form| row == "all" || *form == row)
}

/// The script of `row`: it ends once each of its writers has written, so each is writing when the check returns.
fn script(g: &G, tools: &Path, row: &str) -> String {
    let mut lines = vec![format!("echo pre >> pre-{row}.txt")];
    if row == "delay" {
        lines.push(start_line(g, tools, row, row));
    }
    for form in writers(row) {
        lines.push(format!("rm -f tracked-{form}.txt"));
        lines.push(start_line(g, tools, row, form));
    }
    for form in writers(row) {
        lines.push(format!(
            "until [ -s tracked-{form}.txt ]; do sleep 0.05; done"
        ));
    }
    if row != "delay" {
        lines.push("sleep 0.3".to_owned());
    }
    lines.join("\n") + "\nexit 0\n"
}

/// The model of every chat: its user's message names the row; it writes that and the run's number, then finishes.
fn model(body: &Value) -> Option<Reply> {
    let contents = body["contents"].as_array()?;
    let said: Vec<&str> = contents
        .iter()
        .filter_map(|c| c["parts"][0]["text"].as_str())
        .filter(|t| ROWS.contains(t))
        .collect();
    let row = said.first()?;
    let last = &contents.last()?["parts"][0];
    Some(if last["functionResponse"].is_object() {
        fin("x")
    } else {
        let text = format!("{row} {}\n", said.len());
        calls(&[wr("src/n.txt", &text)])
    })
}

/// Every file of the work tree but the writers' logs, which R ignores, is in `commit` with the same content, and nothing else is.
#[track_caller]
fn same_as_commit(clone: &Path, commit: &str, at: &str) {
    let listed = gout(clone, &["ls-tree", "-r", commit]);
    let mut stored: Vec<(String, String)> = listed
        .lines()
        .filter_map(|l| {
            let (meta, path) = l.split_once('\t')?;
            Some((path.to_owned(), meta.split(' ').nth(2)?.to_owned()))
        })
        .collect();
    stored.sort();
    let files: Vec<String> = work_tree(clone)
        .into_iter()
        .map(|(p, _)| {
            let rel = p.strip_prefix(clone).expect("in the clone");
            rel.display().to_string().replace('\\', "/")
        })
        .filter(|rel| !rel.starts_with("bg-"))
        .collect();
    let mut args = vec!["hash-object", "--"];
    args.extend(files.iter().map(String::as_str));
    let hashes = gout(clone, &args);
    let hashes: Vec<String> = hashes.lines().map(str::to_owned).collect();
    assert_eq!(hashes.len(), files.len(), "{at}");
    let mut on_disk: Vec<(String, String)> = files.into_iter().zip(hashes).collect();
    on_disk.sort();
    assert_eq!(on_disk, stored, "{at}: after T1");
}

/// T-O3-37 (T1, Z3, N6, P2.3 X11, O3-A11): five runs of one row; what it had written by the runner's return is in the commit, and nothing changes after.
async fn five_runs(g: &G, look: &Look, c: &mut Client, chat: &Chat, row: &str) {
    for n in 0..5 {
        for form in writers(row) {
            let _ = std::fs::remove_file(g.mark(&format!("pid-{row}-{form}")));
        }
        let at = format!("{row} {n}");
        let r = g.d.send(c, &chat.id, row).await;
        assert!(r.get("result").is_some(), "{at}: {r}");
        let ev = g.rest(c, chat).await;
        assert!(
            ev.iter().any(|(_, e)| e["state"] == "finished"),
            "{at}: the run ended without finishing: {}",
            g.last_of(chat)
        );
        let commit = word(&g.task_finished(chat)["commit"]);
        let tree = tree(&chat.clone, &commit);
        assert!(g.seams.judged().iter().any(|j| j.tree == tree), "{at}: T1");
        same_as_commit(&chat.clone, &commit, &at);
        let names = gout(&chat.clone, &["ls-tree", "-r", "--name-only", &commit]);
        assert!(names.contains(&format!("pre-{row}.txt")), "{names}");
        assert!(!names.contains("late.txt"), "{names}");
        assert_eq!(g.logged(chat)[n]["leftoversStopped"], true, "{at}");
        for form in writers(row) {
            assert!(
                names.contains(&format!("tracked-{form}.txt")),
                "{at}: {names}"
            );
            let writer = look.marked(&g.mark(&format!("pid-{row}-{form}")));
            assert_eq!(writer, None, "{at} {form} lives");
        }
        g.audit(chat, &ev);
        g.d.wait_idle(&chat.id).await;
    }
}

/// T-O3-37's look at a writer: a process that started after the mark isn't the marked one, and one that can't be read counts as it.
#[test]
fn t37_only_the_marked_process_lives() {
    let look = Look::start();
    let mark = crate::fixture::lab::base().join(format!("svapna-o3-mark-{}", unique()));
    std::fs::write(&mark, std::process::id().to_string()).expect("mark");
    let own = look.marked(&mark).expect("this process runs");
    assert!(own.contains("exited: False"), "{own}");
    let file = std::fs::File::options().write(true).open(&mark);
    file.expect("mark")
        .set_modified(SystemTime::now() - Duration::from_hours(24))
        .expect("an older mark");
    assert_eq!(look.marked(&mark), None, "started after the mark");
    std::fs::write(&mark, "4").expect("mark");
    assert!(look.marked(&mark).is_some(), "the System process");
    std::fs::remove_file(&mark).expect("removed");
}

/// T-O3-37: every row in its own chat of one project, at the same time, then 30 s in which no clone changes.
#[test]
fn t37_nothing_writes_after_the_check() {
    let until = std::time::Instant::now() + Duration::from_mins(30);
    let mut rounds = 0;
    while std::time::Instant::now() < until {
        rounds += 3;
        println!("rounds started: {rounds}");
        std::thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .expect("a runtime")
                        .block_on(once());
                });
            }
        });
    }
}

async fn once() {
    let g = G::new("t37");
    let look = Look::start();
    let mut c = g.d.client().await;
    let tools = g.w.base.join("tools");
    std::fs::create_dir_all(&tools).expect("tools");
    for (name, text) in [
        ("w.sh", SH),
        ("w.js", JS),
        ("launch.js", LAUNCH),
        ("w.ps1", PS),
        ("check.sh", "read -r row n < src/n.txt; . \"$1/$row.sh\"\n"),
    ] {
        std::fs::write(tools.join(name), text).expect("tool");
    }
    let mut chats = Vec::new();
    for row in ROWS {
        let text = script(&g, &tools, row);
        std::fs::write(tools.join(format!("{row}.sh")), text).expect("script");
        chats.push((row, g.chat(&mut c).await, g.d.client().await));
    }
    let folder = posix(&tools);
    let check = ck("w", &format!("bash '{folder}/check.sh' '{folder}'"));
    g.set(&mut c, &chats[0].1, &cfg(vec![check], vec![])).await;
    g.d.tt.route(model);
    let [one, two, three, four, five, six] = chats.as_mut_slice() else {
        panic!("six rows");
    };
    tokio::join!(
        five_runs(&g, &look, &mut one.2, &one.1, one.0),
        five_runs(&g, &look, &mut two.2, &two.1, two.0),
        five_runs(&g, &look, &mut three.2, &three.1, three.0),
        five_runs(&g, &look, &mut four.2, &four.1, four.0),
        five_runs(&g, &look, &mut five.2, &five.1, five.0),
        five_runs(&g, &look, &mut six.2, &six.1, six.0),
    );
}
