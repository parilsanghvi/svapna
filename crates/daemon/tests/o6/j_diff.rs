//! `review.diff` (K4, P4): T-O6-53 to 56, with Fable's items 36 to 38 and 47.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;
use svapna_store::ChatId;

use crate::l::*;

const HOOK: &str = ".husky/pre-commit";
const LOGIN: &str = "src/auth/login.rs";
const APP: &str = "src/app.rs";
const UTIL: &str = "src/util.rs";
const LIMIT: usize = 262_144;

impl L {
    fn diff_params(&self, card: &str, path: &str) -> Value {
        json!({ "chatId": self.id(), "cardId": card, "path": path })
    }

    async fn ask_diff(&self, card: &str, path: &str) -> Value {
        let mut c = self.g.d.client().await;
        c.call("review.diff", self.diff_params(card, path)).await
    }

    async fn diff(&self, path: &str) -> Value {
        let r = self.ask_diff(&id(&self.card()), path).await;
        assert!(r.get("result").is_some(), "{path}: {r}");
        r["result"].clone()
    }

    /// The same with `reveal: true`.
    async fn reveal(&self, path: &str) -> Value {
        let mut params = self.diff_params(&id(&self.card()), path);
        params["reveal"] = json!(true);
        let mut c = self.g.d.client().await;
        c.call("review.diff", params).await
    }

    fn set_state(&self, state: WorkspaceState) {
        let store = self.g.d.daemon.store();
        let id = ChatId::parse(self.id()).expect("id");
        let mut r = store.read_workspace(&id).expect("read").expect("record");
        r.state = state;
        store.write_workspace(&id, &r).expect("write");
    }
}

#[track_caller]
fn refused(r: &Value, why: &str) {
    assert_eq!((code(r), reason(r)), (Some(-32602), Some(why)), "{r}");
}

fn text_of(diff: &Value) -> String {
    diff["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text: {diff}"))
        .to_owned()
}

/// A folder or file moved aside, and back when dropped.
struct Aside(PathBuf, PathBuf);

impl Aside {
    fn new(path: PathBuf) -> Self {
        let to = path.with_extension("aside");
        std::fs::rename(&path, &to).expect("aside");
        Self(path, to)
    }

    fn blob(clone: &Path, commit: &str, path: &str) -> Self {
        let blob = gout(clone, &["rev-parse", &format!("{commit}:{path}")]);
        Self::new(clone.join(".git/objects").join(&blob[..2]).join(&blob[2..]))
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        let _ = std::fs::rename(&self.1, &self.0);
    }
}

/// T-O6-53 a, b, c, g (K4, item 38): git's whole patch between the card's commits, whatever the work tree and the index hold, during the next task too, and nothing is written.
#[tokio::test]
async fn t53_the_cards_commits() {
    let l = L::new("53").await;
    l.done(&[m(LOGIN), m(APP)]).await;
    let card = l.card();
    let clone = l.chat().clone.clone();
    let first = l.diff(APP).await;
    let text = text_of(&first);
    assert_eq!(
        first,
        json!({
            "path": APP, "status": "modified", "text": text,
            "binary": false, "secret": false, "cut": false,
        })
    );
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "diff --git a/src/app.rs b/src/app.rs");
    assert!(lines[1].starts_with("index "), "{text}");
    assert_eq!(
        lines[2..],
        [
            "--- a/src/app.rs",
            "+++ b/src/app.rs",
            "@@ -1 +1 @@",
            "-v1",
            "+v2"
        ]
    );
    let (base, head) = (word(&card["baseCommit"]), word(&card["headCommit"]));
    let args = [
        "diff-tree",
        "-r",
        "-p",
        "--text",
        "--no-renames",
        "--no-ext-diff",
        "--no-textconv",
        &base,
        &head,
        "--",
        APP,
    ];
    assert_eq!(text.trim(), gout(&clone, &args));

    std::fs::write(clone.join(APP), "v3\n").expect("write");
    gout(&clone, &["add", APP]);
    let all = |l: &L| {
        let git = all_files(&clone.join(".git"));
        (l.snap(), git, l.messages(), l.tasks())
    };
    let before = all(&l);
    for _ in 0..3 {
        assert_eq!(l.diff(APP).await, first);
        l.diff(LOGIN).await;
    }
    assert!(all(&l) == before, "nothing written");

    let hold = gate();
    let mut run = l.listen().await;
    let sent = l.g.d.tt.model_requests().len();
    let reply = say("held").with_step(0, Step::Gate(hold.clone()));
    l.g.d.tt.push(reply);
    l.g.d.send(&mut run, l.id(), "go").await;
    eventually("the held call", || l.g.d.tt.model_requests().len() > sent).await;
    assert_eq!(l.diff(APP).await, first, "no chatBusy");
    hold.add_permits(1);
    l.g.d.collect(&mut run, l.id()).await;
}

/// T-O6-53 d, e (K4, P4): the checks in order; only the pending card of the chat, and only a path exactly as its change lists it.
#[tokio::test]
async fn t53_what_is_refused() {
    let l = L::new("53d").await.and_chat().await;
    l.done(&[a(HOOK), m(APP)]).await;
    let other = id(&l.card());
    l.at(1);
    l.done(&[m(LOGIN), m(APP)]).await;
    let card = id(&l.card());
    let before = (l.snap(), l.messages(), l.tasks());
    let nobody = "0193a1b2-c3d4-7e5f-8a9b-0123456789ff";
    let mut c = l.g.d.client().await;
    let params = json!({ "chatId": nobody, "cardId": "x", "path": "x" });
    refused(&c.call("review.diff", params).await, "unknownChat");
    for bad in [nobody, "", "x", &other] {
        for path in [APP, "nope"] {
            refused(&l.ask_diff(bad, path).await, "unknownCard");
        }
    }
    for path in [
        "src/README.md",
        "README.md",
        "SRC/app.rs",
        "src\\app.rs",
        "./src/app.rs",
        "src/app.rs ",
        ".",
        ":(glob)*",
        ":/",
        "*",
        "-p",
        "--output=x",
        "src/auth",
        "",
    ] {
        refused(&l.ask_diff(&card, path).await, "unknownPath");
    }
    assert_eq!((l.snap(), l.messages(), l.tasks()), before);
    l.done(&[m(UTIL)]).await;
    refused(&l.ask_diff(&card, APP).await, "unknownCard");
    let next = id(&l.card());
    l.keep().await;
    refused(&l.ask_diff(&next, APP).await, "unknownCard");
    l.audit().await;
}

/// T-O6-53 h (K4, Q7): a chat with no trusted clone is `readOnly` before the card is looked at, and its clone is not read.
#[tokio::test]
async fn t53_read_only() {
    let l = L::new("53h").await;
    let mut c = l.g.d.client().await;
    let (ro, _) = new_chat(&mut c, &l.g.w.plain).await;
    assert!(clone_of(&l.g.d, &ro).await.is_none());
    let params = json!({ "chatId": ro, "cardId": "x", "path": "a.txt" });
    refused(&c.call("review.diff", params).await, "readOnly");

    l.done(&[m(LOGIN), m(APP)]).await;
    let card = id(&l.card());
    let shown = l.diff(APP).await;
    let dot_git = l.chat().clone.join(".git");
    for state in [WorkspaceState::Failed, WorkspaceState::Damaged] {
        l.set_state(state);
        let aside = Aside::new(dot_git.clone());
        for (card, path) in [(card.as_str(), APP), ("x", "x")] {
            refused(&l.ask_diff(card, path).await, "readOnly");
        }
        drop(aside);
    }
    l.set_state(WorkspaceState::Ready);
    assert_eq!(l.diff(APP).await, shown);
}

/// Items 37 and 47 (K4, P2.2 G4, G5): a failed check is made again under the chat's claim, which alone may put svapna's files back or mark the copy damaged.
#[tokio::test]
async fn t53_a_failed_check() {
    let l = L::new("53g").await;
    l.done(&[m(LOGIN), m(APP)]).await;
    let dot_git = l.chat().clone.join(".git");
    let shown = l.diff(APP).await;

    let config = dot_git.join("config");
    let ours = std::fs::read_to_string(&config).expect("config");
    let theirs = format!("{ours}[diff \"hide\"]\n\ttextconv = cat /dev/null\n");
    std::fs::write(&config, &theirs).expect("write");
    assert_eq!(l.diff(APP).await, shown);
    assert_eq!(std::fs::read_to_string(&config).expect("config"), ours);
    assert_eq!(ws_state(&l.g.d, l.id()), "ready");

    let hold = gate();
    let mut run = l.listen().await;
    let sent = l.g.d.tt.model_requests().len();
    let reply = say("held").with_step(0, Step::Gate(hold.clone()));
    l.g.d.tt.push(reply);
    l.g.d.send(&mut run, l.id(), "go").await;
    eventually("the held call", || l.g.d.tt.model_requests().len() > sent).await;
    let card = id(&l.card());
    let shallow = dot_git.join("shallow");
    for file in [&config, &shallow] {
        std::fs::write(file, &theirs).expect("write");
        let r = l.ask_diff(&card, APP).await;
        assert_eq!((code(&r), reason(&r)), (Some(-32603), None), "{r}");
        assert_eq!(std::fs::read_to_string(file).expect("file"), theirs);
        assert_eq!(ws_state(&l.g.d, l.id()), "ready");
    }
    std::fs::remove_file(&shallow).expect("remove");
    hold.add_permits(1);
    l.g.d.collect(&mut run, l.id()).await;
    l.g.settled(l.chat()).await;
    assert_eq!(l.diff(APP).await, shown, "the same call once it stopped");

    let gone = Aside::blob(&l.chat().clone, &word(&l.card()["headCommit"]), APP);
    let r = l.ask_diff(&card, APP).await;
    assert_eq!((code(&r), reason(&r)), (Some(-32603), None), "{r}");
    assert_eq!(ws_state(&l.g.d, l.id()), "ready", "a git error, no damage");
    drop(gone);
    assert_eq!(l.diff(APP).await, shown);

    let mut other = l.g.d.client().await;
    std::fs::write(&shallow, "").expect("write");
    refused(&l.ask_diff(&card, APP).await, "readOnly");
    assert_eq!(ws_state(&l.g.d, l.id()), "damaged");
    let mut told = false;
    while let Some(n) = other.next_note(Duration::from_secs(5)).await {
        if n["method"] == "chat.workspace" && n["params"]["chatId"] == l.id() {
            assert_eq!(n["params"]["state"], "damaged");
            told = true;
            break;
        }
    }
    assert!(told, "the damage reaches every connection");
    std::fs::remove_file(&shallow).expect("remove");
    let _aside = Aside::new(dot_git);
    refused(&l.ask_diff(&card, APP).await, "readOnly");
}

/// Item 38 (K4): `text` is the whole patch, so a mode-only change is its header and a deleted file says so; made with harness git, since a clone's work tree has no modes here.
#[tokio::test]
async fn t53_header_lines() {
    let l = L::new("53m").await;
    l.done(&[a(HOOK), sh("rm README.md")]).await;
    let head = word(&l.card()["headCommit"]);
    let clone = l.chat().clone.clone();
    let l = l
        .cut(|home, chat| {
            gout(&clone, &["read-tree", &head]);
            gout(&clone, &["update-index", "--chmod=+x", UTIL]);
            let tree = gout(&clone, &["write-tree"]);
            let commit = gout(&clone, &["commit-tree", &tree, "-p", &head, "-m", "x"]);
            let path = home.join("chats").join(chat).join("messages.jsonl");
            let mut out = String::new();
            for mut r in jsonl(&path) {
                if r["type"] == "reviewCard" {
                    r["headCommit"] = json!(commit);
                }
                out.push_str(&format!("{r}\n"));
            }
            std::fs::write(&path, out).expect("write");
        })
        .await;
    let mode = l.diff(UTIL).await;
    assert_eq!(mode["status"], "modified");
    assert_eq!(
        text_of(&mode),
        "diff --git a/src/util.rs b/src/util.rs\nold mode 100644\nnew mode 100755\n"
    );
    let gone = l.diff("README.md").await;
    assert_eq!(gone["status"], "deleted");
    let text = text_of(&gone);
    assert!(text.contains("\ndeleted file mode 100644\n"), "{text}");
    assert!(text.ends_with("\n@@ -1 +0,0 @@\n-v1\n"), "{text}");
    let new = l.diff(HOOK).await;
    assert_eq!(new["status"], "added");
    let text = text_of(&new);
    assert!(text.contains("\nnew file mode 100644\n"), "{text}");
}

/// T-O6-53 f (K4): a listed path that reads as a pattern, an option or a folder gives its own diff alone.
#[tokio::test]
async fn t53_only_that_path() {
    let l = L::new("53f").await;
    l.done(&[
        a(HOOK),
        wr("src/[ab].rs", "odd\n"),
        wr("src/a.rs", "plain\n"),
        wr("-p", "dash\n"),
        sh("rm docs/x.md; mkdir docs/x.md; echo under > docs/x.md/y"),
    ])
    .await;
    for (path, status, end) in [
        ("src/[ab].rs", "added", "@@ -0,0 +1 @@\n+odd\n"),
        ("src/a.rs", "added", "@@ -0,0 +1 @@\n+plain\n"),
        ("-p", "added", "@@ -0,0 +1 @@\n+dash\n"),
        ("docs/x.md", "deleted", "@@ -1 +0,0 @@\n-v1\n"),
        ("docs/x.md/y", "added", "@@ -0,0 +1 @@\n+under\n"),
    ] {
        let diff = l.diff(path).await;
        assert_eq!(diff["status"], status, "{path}");
        let text = text_of(&diff);
        assert_eq!(text.matches("diff --git ").count(), 1, "{path}: {text}");
        assert!(text.ends_with(end), "{path}: {text}");
    }
}

/// T-O6-54 (K4): no attribute blanks a diff, committed or not; a file is binary by a NUL in the first 8,000 bytes of either side.
#[tokio::test]
async fn t54_attributes_and_binary() {
    let far = format!("{}\0\n", "a".repeat(8_000));
    let l = L::world(
        "54",
        |repo| {
            std::fs::create_dir_all(repo.join("img")).expect("mkdir");
            std::fs::write(repo.join("img/logo.png"), b"\x89PNG\0x").expect("logo");
            std::fs::write(repo.join("far.txt"), &far).expect("far");
            std::fs::write(repo.join("turns.txt"), "text\n").expect("turns");
        },
        |_| {},
    )
    .await;
    l.done(&[
        a(HOOK),
        wr(
            ".gitattributes",
            "src/app.rs diff=hide\nsrc/util.rs -diff\nREADME.md binary\n",
        ),
        m(APP),
        m(UTIL),
        m("README.md"),
        m("docs/x.md"),
        sh("printf x >> img/logo.png; printf 'b\\n' >> far.txt"),
        sh("printf 'aaaaaaaaaa\\000b' > turns.txt; printf '\\000new' > new.bin"),
    ])
    .await;
    let clone = l.chat().clone.clone();
    let config = clone.join(".git/config");
    let ours = std::fs::read_to_string(&config).expect("config");
    let hide = format!("{ours}[diff \"hide\"]\n\ttextconv = cat /dev/null\n");
    std::fs::write(&config, hide).expect("write");
    std::fs::write(clone.join(".gitattributes"), "* -diff\n").expect("write");
    for path in [APP, UTIL, "README.md", "docs/x.md"] {
        let diff = l.diff(path).await;
        assert_eq!(diff["binary"], false, "{path}");
        let text = text_of(&diff);
        assert!(
            text.ends_with("\n@@ -1 +1 @@\n-v1\n+v2\n"),
            "{path}: {text}"
        );
    }
    let text = text_of(&l.diff("far.txt").await);
    assert!(text.ends_with(&format!(" {far}+b\n")), "from byte 8,001");
    for (path, status) in [
        ("img/logo.png", "modified"),
        ("turns.txt", "modified"),
        ("new.bin", "added"),
    ] {
        let want = json!({
            "path": path, "status": status, "binary": true, "secret": false, "cut": false,
        });
        assert_eq!(l.diff(path).await, want);
        assert_eq!(l.reveal(path).await["result"], want);
    }
}

/// `docs/<name>` of `n` letters and then `tail`, a printf format.
fn letters(name: &str, n: usize, tail: &str) -> String {
    format!("head -c {n} /dev/zero | tr '\\0' a > docs/{name}; printf '{tail}' >> docs/{name}; ")
}

/// T-O6-55 (K4, item 38): the text, header included, is whole at 262,144 bytes and past that ends on the last whole character.
#[tokio::test]
async fn t55_the_cut() {
    let l = L::new("55").await;
    l.done(&[a(HOOK), wr("docs/b0.txt", "x\n")]).await;
    let head = text_of(&l.diff("docs/b0.txt").await).len() - 2;
    let rows = [
        ("b1.txt", LIMIT - head - 1, "\\n", LIMIT, false),
        ("b2.txt", LIMIT - head, "\\n", LIMIT, true),
        (
            "b3.txt",
            LIMIT - 2 - head,
            "\\344\\270\\255\\n",
            LIMIT - 2,
            true,
        ),
        (
            "b4.txt",
            LIMIT - 3 - head,
            "\\360\\237\\230\\200\\n",
            LIMIT - 3,
            true,
        ),
        (
            "b5.txt",
            LIMIT - 4 - head,
            "\\360\\237\\230\\200\\n",
            LIMIT,
            true,
        ),
        ("b6.txt", 5 * 1024 * 1024, "\\n", LIMIT, true),
    ];
    let make: String = rows.iter().map(|(f, n, t, ..)| letters(f, *n, t)).collect();
    l.done(&[sh(&make)]).await;
    for (name, _, _, len, cut) in rows {
        let diff = l.diff(&format!("docs/{name}")).await;
        let text = text_of(&diff);
        assert_eq!((text.len(), &diff["cut"]), (len, &json!(cut)), "{name}");
        assert!(text.starts_with("diff --git "), "{name}");
        assert!(!text.contains('\u{FFFD}'), "{name}: no broken character");
        assert_eq!(text.ends_with('\u{1F600}'), name == "b5.txt", "{name}");
    }
}

/// T-O6-56, item 36 (K4, O6-P1): a file with a secret's name shows its name and status alone, its bytes unread, until `reveal`; then it is as any other file and still `secret`.
#[tokio::test]
async fn t56_secret_names() {
    const ADDED: [&str; 8] = [
        ".env.local",
        ".env.example",
        "config/x.pem",
        "id_rsa_backup",
        ".npmrc",
        ".ssh/config",
        "credentials-prod.json",
        ".envrc",
    ];
    let mut make = "#!/bin/sh\nmkdir -p config .ssh\necho v2 > .env\n".to_owned();
    for path in ADDED {
        make.push_str(&format!("echo s > {path}\n"));
    }
    make.push_str("echo s > env.txt\nprintf 'k\\000k' > cert.p12\n");
    let l = L::world(
        "56",
        |repo| {
            std::fs::write(repo.join(".env"), "v1\n").expect("env");
            std::fs::write(repo.join("scripts/mk.sh"), &make).expect("script");
        },
        |_| {},
    )
    .await;
    l.done(&[sh("sh scripts/mk.sh")]).await;
    let hidden = |path: &str, status: &str| json!({ "path": path, "status": status, "binary": false, "secret": true, "cut": false });
    let rows = ADDED.iter().map(|p| (*p, "added", "+s\n"));
    for (path, status, end) in rows.chain([(".env", "modified", "-v1\n+v2\n")]) {
        assert_eq!(l.diff(path).await, hidden(path, status));
        let r = l.reveal(path).await["result"].clone();
        let text = text_of(&r);
        assert!(
            text.starts_with("diff --git ") && text.ends_with(end),
            "{text}"
        );
        let mut want = hidden(path, status);
        want["text"] = json!(text);
        assert_eq!(r, want);
    }
    let plain = l.diff("env.txt").await;
    assert_eq!(plain["secret"], false);
    assert!(text_of(&plain).ends_with("+s\n"));
    let risky = sections(&l.card());
    assert!(
        risky.contains(&"riskyPaths[.envrc]".to_owned()),
        "{risky:?}"
    );

    assert_eq!(l.diff("cert.p12").await, hidden("cert.p12", "added"));
    let mut binary = hidden("cert.p12", "added");
    binary["binary"] = json!(true);
    assert_eq!(l.reveal("cert.p12").await["result"], binary);
    let head = word(&l.card()["headCommit"]);
    let gone = Aside::blob(&l.chat().clone, &head, "cert.p12");
    assert_eq!(l.diff("cert.p12").await, hidden("cert.p12", "added"));
    assert_eq!(code(&l.reveal("cert.p12").await), Some(-32603), "it reads");
    drop(gone);
}

/// T-O6-57 (K5): the answer's path and text are the file's own characters, whatever they are.
#[tokio::test]
async fn t57_raw_text() {
    const NAME: &str = "src/auth/\u{202E}gnp.rs";
    const LINE: &str = "a\u{1b}[31m \u{200B}<script>&amp; \u{202E}x\r\u{2028}y";
    let l = L::new("57d").await;
    l.done(&[wr(NAME, &format!("{LINE}\n"))]).await;
    let diff = l.diff(NAME).await;
    assert_eq!(diff["path"], NAME);
    let text = text_of(&diff);
    assert!(text.ends_with(&format!("+{LINE}\n")), "{text:?}");
}
