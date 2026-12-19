//! Processes a check leaves behind (T1, K1's writer forms): T-O3-37.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

/// The forms that run a writer of their own.
const WRITERS: [(&str, &str); 4] = [
    ("bgBash", "bash.exe"),
    ("bgNode", "node.exe"),
    ("bgPs", "powershell.exe"),
    ("bgCmd", "node.exe"),
];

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

/// The line of the check's script that starts `form`'s writer.
fn start_line(g: &G, tools: &Path, form: &str) -> String {
    let native = |p: &Path| p.display().to_string().replace('\\', "/");
    let tool = |name: &str| native(&tools.join(name));
    let pid = native(&g.mark(&format!("pid-{form}")));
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

/// T-O3-37 (T1, Z3, N6, P2.3 X11, O3-A11): five runs of one form; what it had written by the runner's return is in the commit and nothing changes after.
async fn five_runs(form: &str) {
    let g = G::new(&format!("t37-{form}"));
    let mut c = g.d.client().await;
    let chat = g.chat(&mut c).await;
    let tools = g.w.base.join("tools");
    std::fs::create_dir_all(&tools).expect("tools");
    for (name, text) in [
        ("w.sh", SH),
        ("w.js", JS),
        ("launch.js", LAUNCH),
        ("w.ps1", PS),
    ] {
        std::fs::write(tools.join(name), text).expect("tool");
    }
    let writers: Vec<_> = WRITERS
        .into_iter()
        .filter(|(f, _)| form == "all" || *f == form)
        .collect();
    let mut script = format!("echo pre >> pre-{form}.txt\n");
    if form == "delay" {
        script.push_str(&start_line(&g, &tools, form));
        script.push_str("\nexit 0\n");
    } else {
        for (f, _) in &writers {
            script.push_str(&start_line(&g, &tools, f));
            script.push('\n');
        }
        script.push_str("sleep 3\n");
    }
    std::fs::write(tools.join("check.sh"), script).expect("check.sh");
    let check = ck("w", &format!("bash '{}'", posix(&tools.join("check.sh"))));
    g.set(&mut c, &chat, &cfg(vec![check], vec![])).await;
    let at_t1 = Arc::new(Mutex::new(Vec::new()));
    g.seams.after_t1(Some(Box::new({
        let (clone, at_t1) = (chat.clone.clone(), Arc::clone(&at_t1));
        move || *at_t1.lock().expect("lock") = work_tree(&clone)
    })));
    for n in 0..5 {
        for (f, _) in WRITERS {
            let _ = std::fs::remove_file(g.mark(&format!("pid-{f}")));
        }
        g.d.tt
            .push_all([calls(&[wr("src/n.txt", &format!("{n}\n"))]), fin("x")]);
        let ev = g.go(&mut c, &chat).await;
        let commit = word(&g.task_finished(&chat)["commit"]);
        assert_eq!(tree(&chat.clone, &commit), g.seams.judged()[n].tree);
        let held = at_t1.lock().expect("lock").clone();
        assert!(work_tree(&chat.clone) == held, "{form} {n}: after T1");
        let names = gout(&chat.clone, &["ls-tree", "-r", "--name-only", &commit]);
        assert!(names.contains(&format!("pre-{form}.txt")), "{names}");
        assert!(!names.contains("late.txt"), "{names}");
        assert_eq!(g.logged(&chat)[n]["leftoversStopped"], true, "{form} {n}");
        for (f, exe) in &writers {
            let file = format!("tracked-{f}.txt");
            let stored = gout(&chat.clone, &["show", &format!("{commit}:{file}")]);
            let on_disk = std::fs::read_to_string(chat.clone.join(&file)).expect("tracked");
            assert_eq!(stored, on_disk.trim(), "{f} {n}");
            let pid = marked_pid(&g.marked_text(&format!("pid-{f}")));
            assert!(!alive(pid, exe), "{f} {n}: {pid} lives");
        }
        g.audit(&chat, &ev);
        g.d.wait_idle(&chat.id).await;
    }
    let before = work_tree(&chat.clone);
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(work_tree(&chat.clone) == before, "{form}: 30 s later");
}

#[tokio::test]
async fn t37_bash_in_the_background() {
    five_runs("bgBash").await;
}

#[tokio::test]
async fn t37_a_detached_node_child() {
    five_runs("bgNode").await;
}

#[tokio::test]
async fn t37_start_process() {
    five_runs("bgPs").await;
}

#[tokio::test]
async fn t37_cmd_start() {
    five_runs("bgCmd").await;
}

#[tokio::test]
async fn t37_a_delayed_write() {
    five_runs("delay").await;
}

#[tokio::test]
async fn t37_every_writer_at_once() {
    five_runs("all").await;
}
