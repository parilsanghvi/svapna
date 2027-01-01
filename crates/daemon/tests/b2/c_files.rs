//! `chat.files`: D-FILES of the test cases, the order of the files, and how long a listing is kept.

use std::path::Path;

use serde_json::{Value, json};
use svapna_protocol::WorkspaceState;
use svapna_store::ChatId;

use crate::h24::{
    Opts, World, acknowledge, clone_chat, clone_of, git, new_chat, path_rule, start, write_rules,
};
use crate::support::{Client, D, Root, code, reason};
use crate::x::*;

const SECRETS: [&str; 9] = [
    ".env",
    ".env.example",
    "sub/.ENV.local",
    "key.pem",
    "id_rsa.pub",
    "credentials-old.json",
    ".npmrc",
    ".ssh/config",
    ".aws/x",
];
const PLAIN: [&str; 3] = [".github/ci.yml", "environment.md", "keys.ts"];
const RULED: [&str; 5] = [
    "private/a.txt",
    "db/dump.sql",
    "plan/one-plan.txt",
    "writeonly/w.txt",
    "askfirst/q.txt",
];
const HIDDEN: [&str; 6] = [
    "bidi\u{202E}one.txt",
    "bidi\u{200B}two.txt",
    "bidi\u{200D}three.txt",
    "bidi\u{FEFF}four.txt",
    "bidi\u{A0}five.txt",
    "bidi\u{200B}dir/plainname.txt",
];
const SHOWN: [&str; 3] = [
    "\u{E9}-name.txt",
    "\u{65E5}\u{672C}.txt",
    "\u{1F600}face.txt",
];

fn put(dir: &Path, name: &str, text: &str) {
    let file = dir.join(name);
    std::fs::create_dir_all(file.parent().expect("a folder")).expect("mkdir");
    std::fs::write(&file, text).unwrap_or_else(|e| panic!("{name}: {e}"));
}

async fn ask(w: &mut Win, chat: &str, query: &str) -> (Vec<String>, bool) {
    let found = w
        .good("chat.files", json!({ "chatId": chat, "query": query }))
        .await;
    let files: Vec<String> = serde_json::from_value(found["files"].clone()).expect("files");
    assert!(files.len() <= 8, "{query}: {files:?}");
    (files, found["cut"].as_bool().expect("cut"))
}

/// Whether the list has the file when it is asked for by its name.
async fn has(w: &mut Win, chat: &str, file: &str) -> bool {
    let name = file.rsplit('/').next().expect("a name");
    ask(w, chat, name).await.0.iter().any(|f| f == file)
}

/// D-FILES: a chat with its copy, and one whose copy isn't there yet, on the same folder.
struct Files {
    seam: Seam,
    c: Client,
    d: D,
    project: String,
    copied: String,
    copy: std::path::PathBuf,
    own: String,
    w: World,
}

impl Files {
    async fn new() -> Self {
        let mut w = World::new("b2-files");
        let repo = w.repo.clone();
        let all = [&SECRETS[..], &PLAIN, &RULED, &HIDDEN, &SHOWN].concat();
        for name in all {
            put(&repo, name, "x\n");
        }
        put(&repo, ".gitignore", "ignored.txt\n");
        put(&repo, "sub/.gitignore", "nested.txt\n");
        put(&repo, ".git/info/exclude", "excluded.txt\n");
        git(&repo, &["add", "-A", "-f"]);
        git(&repo, &["commit", "-q", "-m", "c2"]);
        for name in ["ignored.txt", "sub/nested.txt", "excluded.txt"] {
            put(&repo, name, "x\n");
        }
        put(&repo, "README.md", "changed\n");
        put(&repo, "fresh.txt", "new\n");
        put(&w.victim, "outside.txt", "x\n");
        let d = start(&w, "b2-files", &Opts::default());
        let seam = Seam::new(&d);
        let mut c = d.client().await;
        let (copied, project, copy) = clone_chat(&d, &mut c, &w).await;
        let (own, _, _) = clone_chat(&d, &mut c, &w).await;
        be(&d, &own, WorkspaceState::Preparing);
        put(&copy, "ignored.txt", "x\n");
        put(&copy, "sub/nested.txt", "x\n");
        let (repo_text, victim) = (repo.display().to_string(), w.victim.display().to_string());
        for place in [&repo, &copy] {
            let inside = place.strip_prefix(&w.base).expect("in the world");
            let inside = inside.to_string_lossy().into_owned();
            w.root.junction(&format!("{inside}/linked"), &victim);
            w.root.junction(&format!("{inside}/loop"), &repo_text);
            let target = w.victim.join("outside.txt").display().to_string();
            w.root
                .symlink_file(&format!("{inside}/linkedfile.txt"), &target);
            put(place, "hard-one.txt", "x\n");
            std::fs::hard_link(place.join("hard-one.txt"), place.join("hard-two.txt"))
                .expect("a hard link");
        }
        Self {
            seam,
            c,
            d,
            project,
            copied,
            copy,
            own,
            w,
        }
    }

    /// Puts these rules in place as if the user had accepted them.
    async fn rules(&mut self, rules: &str) {
        write_rules(self.d.home(), &self.project, &format!("v = 1\n\n{rules}"));
        acknowledge(&self.d, &mut self.c, &self.project).await;
    }
}

/// Sets the state of a chat's copy in its record.
fn be(d: &D, chat: &str, state: WorkspaceState) {
    let (store, id) = (d.daemon.store(), ChatId::parse(chat).expect("the id"));
    let record = store.read_workspace(&id).expect("the record");
    let mut record = record.expect("a record");
    record.state = state;
    store.write_workspace(&id, &record).expect("the record");
}

/// T-B2-69 (AT4): secret files, by the permission engine's own list.
async fn t69_secrets(f: &mut Files, w: &mut Win) {
    for chat in [f.copied.clone(), f.own.clone()] {
        for name in PLAIN {
            assert!(has(w, &chat, name).await, "{name}");
        }
        for name in SECRETS {
            assert!(!has(w, &chat, name).await, "{name}");
        }
        for part in [
            "", ".env", "env", "key", "id_", "cred", "npm", "ssh", "aws", "config",
        ] {
            let (files, is_cut) = ask(w, &chat, part).await;
            let shown = files.iter().find(|file| SECRETS.contains(&file.as_str()));
            assert_eq!(shown, None, "{part}");
            assert!(!is_cut, "{part}");
        }
    }
    f.rules(&path_rule(1, "read", "allow", "/.env.example"))
        .await;
    for chat in [f.copied.clone(), f.own.clone()] {
        assert!(has(w, &chat, ".env.example").await, "allowed by the user");
        assert!(!has(w, &chat, ".env").await);
    }
    f.rules("").await;
}

/// T-B2-70 (AT4, Q12): the user's deny rules, at the next question.
async fn t70_denied(f: &mut Files, w: &mut Win) {
    let chats = [f.copied.clone(), f.own.clone()];
    for chat in &chats {
        for name in RULED {
            assert!(has(w, chat, name).await, "{name} before the rules");
        }
    }
    let listed = f.seam.count("listing ");
    let whole = format!("{}/plan/one-plan.txt", f.w.repo.display()).replace('\\', "/");
    let rules = [
        path_rule(1, "read", "deny", "/private/**"),
        path_rule(2, "read", "deny", "*.sql"),
        path_rule(3, "read", "deny", &whole),
        path_rule(4, "write", "deny", "/writeonly/**"),
        path_rule(5, "read", "ask", "/askfirst/**"),
    ];
    f.rules(&rules.concat()).await;
    for chat in &chats {
        assert!(!has(w, chat, "private/a.txt").await);
        assert!(!has(w, chat, "db/dump.sql").await);
        assert!(has(w, chat, "writeonly/w.txt").await, "a deny on writing");
        assert!(has(w, chat, "askfirst/q.txt").await, "an ask rule");
    }
    assert!(
        !has(w, &f.own, "plan/one-plan.txt").await,
        "by its whole path"
    );
    assert_eq!(f.seam.count("listing "), listed, "the kept list was enough");

    let (_, other) = new_chat(&mut f.c, &f.w.plain).await;
    assert_ne!(other, f.project);
    f.rules("").await;
    let all = format!("v = 1\n\n{}", path_rule(1, "read", "deny", "**"));
    write_rules(f.d.home(), &other, &all);
    acknowledge(&f.d, &mut f.c, &other).await;
    for chat in &chats {
        assert!(
            has(w, chat, "private/a.txt").await,
            "another project's rule"
        );
    }

    write_rules(f.d.home(), &other, "v = 1\n");
    acknowledge(&f.d, &mut f.c, &other).await;
    write_rules(f.d.home(), &f.project, "v = 1\n[[rule\n");
    for chat in &chats {
        assert_eq!(ask(w, chat, "").await.0, Vec::<String>::new());
    }
    f.rules("").await;
}

/// T-B2-71 (AT4, Q12): ignored files, `.git` and links; the user's changed and new files are there.
async fn t71_left_out(f: &Files, w: &mut Win) {
    for chat in [&f.copied, &f.own] {
        for name in ["README.md", "fresh.txt", "src/main.rs", ".gitignore"] {
            assert!(has(w, chat, name).await, "{name}");
        }
        for name in [
            "ignored.txt",
            "sub/nested.txt",
            "excluded.txt",
            ".git/config",
            "linkedfile.txt",
            "linked/outside.txt",
            "linked/v.txt",
        ] {
            assert!(!has(w, chat, name).await, "{name}");
        }
        for part in ["linked", "loop", "outside", ".git/", "HEAD"] {
            assert_eq!(ask(w, chat, part).await.0, Vec::<String>::new(), "{part}");
        }
    }
}

/// T-B2-71, Q12: the engine refuses a file with a second hard link, so neither is offered.
async fn t71_hard_links(f: &Files, w: &mut Win) {
    for chat in [&f.copied, &f.own] {
        let (files, _) = ask(w, chat, "hard-").await;
        assert_eq!(files, Vec::<String>::new());
    }
}

/// T-B2-72 (AT4, CB6): names with characters that don't show.
async fn t72_hidden(f: &Files, w: &mut Win) {
    for chat in [&f.copied, &f.own] {
        for part in ["bidi", "plainname"] {
            assert_eq!(ask(w, chat, part).await.0, Vec::<String>::new(), "{part}");
        }
        for name in SHOWN {
            assert!(has(w, chat, name).await, "{name}");
        }
    }
}

/// T-B2-73 (AT5, AT6): bad questions, the user's own folder, and the copy once it is ready.
async fn t73_places(f: &mut Files, w: &mut Win) {
    let index = |f: &Files| [&f.w.repo, &f.copy].map(|p| std::fs::read(p.join(".git/index")).ok());
    let before = index(f);
    let chat = f.own.clone();
    let _ = ask(w, &chat, &"x".repeat(200)).await;
    let long = "ZqMark".repeat(34);
    let r = w
        .call("chat.files", json!({ "chatId": chat, "query": long }))
        .await;
    assert_eq!(reason(&r), Some("invalidQuery"), "{r}");
    assert!(!r.to_string().contains("ZqMark"), "{r}");
    for params in [
        json!({ "chatId": chat }),
        json!({ "chatId": chat, "query": 5 }),
    ] {
        let r = w.call("chat.files", params).await;
        assert_eq!((code(&r), reason(&r)), (Some(-32602), None), "{r}");
    }
    let (gone, _) = new_chat(&mut f.c, &f.w.plain).await;
    let mark = json!({ "v": 1, "deletedAt": "2026-12-30T10:00:00.000Z" });
    let mark_file = f.d.chat_dir(&gone).join("deleted.json");
    std::fs::write(&mark_file, mark.to_string()).expect("the mark");
    for chat in [NO_CHAT, &gone] {
        let r = w
            .call("chat.files", json!({ "chatId": chat, "query": "" }))
            .await;
        assert_eq!(reason(&r), Some("unknownChat"), "{r}");
    }
    std::fs::remove_file(&mark_file).expect("take the mark away");
    for query in ["../", "..\\", "C:/", "victim"] {
        assert_eq!(
            ask(w, &chat, query).await.0,
            Vec::<String>::new(),
            "{query}"
        );
    }
    let (files, _) = ask(w, &gone, "").await;
    assert_eq!(files, ["a.txt", "sub/b.txt"], "a folder without git");

    let id = ChatId::parse(&chat).expect("the id");
    let record = f.d.daemon.store().read_workspace(&id).expect("the record");
    let copy = record.expect("a record").path.expect("its copy");
    put(Path::new(&copy), "byagent.txt", "x\n");
    assert!(
        !has(w, &chat, "byagent.txt").await,
        "the folder's own files"
    );
    be(&f.d, &chat, WorkspaceState::Ready);
    assert!(
        has(w, &chat, "byagent.txt").await,
        "the copy's files at once"
    );
    be(&f.d, &chat, WorkspaceState::Preparing);
    assert_eq!(index(f), before, "a git index was written");

    let moved = Root::new("b2-files-moved");
    let folder = moved.dir("here");
    put(&folder, "one.txt", "x\n");
    let (lost, _) = new_chat(&mut f.c, &folder).await;
    let _ = clone_of(&f.d, &lost).await;
    std::fs::rename(&folder, moved.path.join("there")).expect("move the folder");
    let r = w
        .call("chat.files", json!({ "chatId": lost, "query": "" }))
        .await;
    assert_eq!(reason(&r), Some("folderNotFound"), "{r}");
    assert!(f.d.daemon.is_running());
}

/// T-B2-74 (AT5): one listing for all who ask meanwhile, and its limit.
async fn t74_one_listing(f: &mut Files, w: &mut Win) {
    let mut other = Win::new(&f.d).await;
    let folders = Root::new("b2-files-limit");
    for (name, most) in [("forty", 40), ("more", 41)] {
        for n in 0..most {
            put(&folders.path, &format!("{name}/f{n:02}.txt"), "x");
        }
    }
    f.d.daemon.set_most_files(40);
    let mut chats = Vec::new();
    for name in ["forty", "more", "more"] {
        let (chat, _) = new_chat(&mut f.c, &folders.path.join(name)).await;
        let _ = clone_of(&f.d, &chat).await;
        chats.push(chat);
    }
    let listing = |chat: &str| format!("listing {chat}");
    f.seam.hold(&listing(&chats[0]));
    let query = |n: usize| json!({ "chatId": chats[0], "query": format!("f0{n}") });
    let mut asked = Vec::new();
    for n in 0..3 {
        asked.push(w.ask("chat.files", query(n)).await);
    }
    let theirs = [
        other.ask("chat.files", query(3)).await,
        other.ask("chat.files", query(4)).await,
    ];
    f.seam.held().await;
    let _ = w.good("chat.list", json!({})).await;
    f.seam.go();
    let files = |r: &Value| r["result"]["files"].clone();
    for (n, id) in asked.into_iter().enumerate() {
        assert_eq!(files(&w.answer(id).await), json!([format!("f0{n}.txt")]));
    }
    for (n, id) in (3..).zip(theirs) {
        assert_eq!(
            files(&other.answer(id).await),
            json!([format!("f0{n}.txt")])
        );
    }
    assert_eq!(f.seam.count(&listing(&chats[0])), 1);
    assert!(!ask(w, &chats[0], "").await.1, "40 files");
    let (files, is_cut) = ask(w, &chats[1], "").await;
    assert_eq!((files.len(), is_cut), (8, true), "41 files");
    assert_eq!(f.seam.count(&listing(&chats[1])), 1);

    f.seam.hold(&listing(&chats[2]));
    let params = json!({ "chatId": chats[2], "query": "" });
    let last = w.ask("chat.files", params).await;
    f.seam.held().await;
    let _ = w.good("chat.delete", json!({ "chatId": chats[2] })).await;
    assert!(!w.has(last), "the delete waited for the listing");
    f.seam.go();
    let _ = w.answer(last).await;
    assert_eq!(
        f.seam.count(&listing(&chats[2])),
        1,
        "each chat has its own"
    );
}

/// D-FILES: T-B2-69 to 74, but for the ten seconds and the hard links.
#[tokio::test(flavor = "multi_thread")]
async fn t69_to_t74_files() {
    let mut f = Files::new().await;
    let mut w = Win::new(&f.d).await;
    t69_secrets(&mut f, &mut w).await;
    t70_denied(&mut f, &mut w).await;
    t71_left_out(&f, &mut w).await;
    t72_hidden(&f, &mut w).await;
    t73_places(&mut f, &mut w).await;
    t74_one_listing(&mut f, &mut w).await;
    t71_hard_links(&f, &mut w).await;
}

/// T-B2-68 (AT2, AT5, R10): the order.
#[tokio::test(flavor = "multi_thread")]
async fn t68_order() {
    let world = World::new("b2-order");
    let folder = world.root.dir("order");
    for name in [
        "mod.rs",
        "src/model.rs",
        "a/b/Model.ts",
        "x/remodel.ts",
        "src/very/long/model.rs",
        "\u{C9}.md",
        "model/readme.md",
    ] {
        put(&folder, name, "x");
    }
    for n in 0..10 {
        put(&folder, &format!("model/f{n}.md"), "x");
    }
    let d = start(&world, "b2-order", &Opts::default());
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &folder).await;
    let _ = clone_of(&d, &chat).await;
    let mut w = Win::new(&d).await;
    let model = [
        "a/b/Model.ts",
        "src/model.rs",
        "src/very/long/model.rs",
        "x/remodel.ts",
        "model/f0.md",
        "model/f1.md",
        "model/f2.md",
        "model/f3.md",
    ];
    let shortest = [
        "\u{C9}.md",
        "mod.rs",
        "model/f0.md",
        "model/f1.md",
        "model/f2.md",
        "model/f3.md",
        "model/f4.md",
        "model/f5.md",
    ];
    let rows: [(&str, &[&str]); 10] = [
        ("model", &model),
        ("MODEL", &model),
        ("src/mod", &["src/model.rs"]),
        (r"src\mod", &["src/model.rs"]),
        ("rs", &["mod.rs", "src/model.rs", "src/very/long/model.rs"]),
        ("\u{E9}", &["\u{C9}.md"]),
        ("", &shortest),
        ("zzz", &[]),
        ("*.rs", &[]),
        ("model", &model),
    ];
    for (query, wanted) in rows {
        assert_eq!(
            ask(&mut w, &chat, query).await,
            (own(wanted), false),
            "{query}"
        );
    }
}

fn own(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// T-B2-74 (AT5): a listing stays for ten seconds after its last use, in real time.
#[tokio::test(flavor = "multi_thread")]
async fn t74_ten_seconds() {
    let world = World::new("b2-kept");
    let d = start(&world, "b2-kept", &Opts::default());
    let seam = Seam::new(&d);
    let mut c = d.client().await;
    let (chat, _) = new_chat(&mut c, &world.plain).await;
    let _ = clone_of(&d, &chat).await;
    let mut w = Win::new(&d).await;
    for (wait, listings) in [(0, 1), (6_000, 1), (6_000, 1), (10_500, 2)] {
        pause(wait).await;
        let _ = ask(&mut w, &chat, "").await;
        assert_eq!(seam.count("listing "), listings, "after {wait} ms");
    }
}
