//! Hidden files and the review card: D-HIDE of the test cases (T-B4-23 to 29, 35).

use serde_json::{Value, json};

use crate::l::*;
use crate::x::*;

const LOGIN: &str = "src/auth/login.rs";
const SECRET: &str = "secretName";
const DENIED: &str = "denyRule";
const BESIDE: &str = "besideHidden";
const ENV: &str = ".env";
const PRIVATE: &str = "private/b.txt";

/// What each chat's card and tasks show, the commits made by hand.
struct Made {
    /// A chat whose change removes no hidden file.
    kept: String,
    /// One that removes two, `.env` by a rename with one line changed.
    renamed: String,
    /// One with two tasks under one card: the first removes `.env`, the second adds a file.
    two: [String; 2],
    /// One that removes only a denied file, and one whose removed `.env` file is the 270th.
    later: [String; 2],
}

/// The checkout's files that the cases need beside O6's.
fn lay(repo: &std::path::Path) {
    for path in [
        ENV,
        "asked/e.txt",
        "g.txt",
        "locked/f.txt",
        PRIVATE,
        "private/gone/d.txt",
        "whole/w.txt",
    ] {
        let file = repo.join(path);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("mkdir");
        std::fs::write(file, format!("{MARK} old\nkept\n")).expect("write");
    }
}

async fn chats(l: L) -> (L, Made) {
    let mut ids = Vec::new();
    let mut commits = Vec::new();
    let mut clones = Vec::new();
    for (chat, tasks) in [1, 1, 2, 2].into_iter().enumerate() {
        l.at(chat);
        for n in 0..tasks {
            l.done(&[if n == 0 { m(LOGIN) } else { a("docs/n.md") }])
                .await;
        }
        let (task, commit): (Vec<String>, Vec<String>) = closed_tasks(&l).into_iter().unzip();
        assert_eq!(task.len(), tasks);
        ids.push(task);
        commits.push(commit);
        clones.push(l.chat().clone.clone());
    }
    l.at(0);
    let l = l
        .cut(|home, _| {
            let base = |chat: usize| {
                gout(
                    &clones[chat],
                    &["rev-parse", &format!("{}^", commits[chat][0])],
                )
            };
            let put =
                |chat: usize, task: usize, parent: &str, set: &[Entry], gone: &[&str]| -> String {
                    let own = &commits[chat][task];
                    let id = made(&clones[chat], own, Some(parent), set, gone);
                    instead(home, &clones[chat], own, &id);
                    id
                };
            let added = [
                ".npmrc",
                ".ssh/config",
                "PRIVATE/up.txt",
                "key.pem",
                "private/.env",
                "sub/.ENV.local",
            ];
            let plain = ["environment.md", "keys.ts"].map(|path| f(path, "plain\n"));
            let changed = [
                ENV,
                ".env.example",
                "asked/e.txt",
                "g.txt",
                "locked/f.txt",
                PRIVATE,
                "whole/w.txt",
            ];
            let all: Vec<Entry> = added
                .iter()
                .chain(&changed)
                .map(|path| hid(path))
                .chain(plain)
                .chain([f(LOGIN, "v2\n")])
                .collect();
            put(0, 0, &base(0), &all, &[]);

            let moved = f("settings.txt", &format!("{MARK} new\nkept\n"));
            put(
                1,
                0,
                &base(1),
                &[
                    moved.clone(),
                    f("unlike.txt", "x\n"),
                    f("docs/x.md", "v2\n"),
                    f(LOGIN, "v2\n"),
                ],
                &[ENV, "private/gone/d.txt"],
            );

            let first = put(2, 0, &base(2), &[f(LOGIN, "v2\n")], &[ENV]);
            put(2, 1, &first, &[moved], &[]);

            let same = f("open.txt", &format!("{MARK} old\nkept\n"));
            put(3, 0, &base(3), &[same], &["private/gone/d.txt"]);
            let many: Vec<String> = (0..268).map(|i| format!("m/{i:03}.txt")).collect();
            let before: Vec<Entry> = many
                .iter()
                .map(|path| f(path, "old\n"))
                .chain([hid("z/.env")])
                .collect();
            let before = made(&clones[3], &commits[3][1], Some(&base(3)), &before, &[]);
            let now: Vec<Entry> = many
                .iter()
                .map(|path| f(path, "new\n"))
                .chain([f("a-first.txt", "x\n")])
                .collect();
            put(3, 1, &before, &now, &["z/.env"]);
        })
        .await;
    let made = Made {
        kept: ids[0][0].clone(),
        renamed: ids[1][0].clone(),
        two: [ids[2][0].clone(), ids[2][1].clone()],
        later: [ids[3][0].clone(), ids[3][1].clone()],
    };
    (l, made)
}

/// The rules of the cases; the one with the whole path names the user's own folder, not the copy.
fn rules(l: &L) -> String {
    let whole = format!("{}/whole/w.txt", l.g.w.repo.display()).replace('\\', "/");
    [
        path_rule(1, "read", "deny", "/private/**"),
        path_rule(2, "read", "deny", &whole),
        path_rule(3, "read", "ask", "/asked/**"),
        path_rule(4, "write", "deny", "/locked/**"),
        path_rule(5, "read", "allow", "/.env.example"),
        shell_rule(6, "deny", &["cat", "g.txt"]),
    ]
    .concat()
}

/// Puts these rules in place as if the user had accepted them.
async fn set_rules(l: &L, rules: &str) {
    let project = &l.chat().project;
    write_rules(l.g.d.home(), project, &format!("v = 1\n\n{rules}"));
    let mut c = l.g.d.client().await;
    acknowledge(&l.g.d, &mut c, project).await;
}

/// Each file with why it is hidden, and that it has counts only when it isn't.
fn whys(answer: &Value) -> Vec<(String, String)> {
    let files = answer["files"].as_array().expect("files");
    files
        .iter()
        .map(|file| {
            let why = word(&file["hidden"]);
            assert_eq!(why.is_empty(), file["added"].is_u64(), "{file}");
            (word(&file["path"]), why)
        })
        .collect()
}

fn want(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(path, why)| ((*path).to_owned(), (*why).to_owned()))
        .collect()
}

const KEPT: [(&str, &str); 16] = [
    (ENV, SECRET),
    (".env.example", SECRET),
    (".npmrc", SECRET),
    (".ssh/config", SECRET),
    ("PRIVATE/up.txt", DENIED),
    ("asked/e.txt", ""),
    ("environment.md", ""),
    ("g.txt", ""),
    ("key.pem", SECRET),
    ("keys.ts", ""),
    ("locked/f.txt", ""),
    ("private/.env", SECRET),
    (PRIVATE, DENIED),
    (LOGIN, ""),
    ("sub/.ENV.local", SECRET),
    ("whole/w.txt", DENIED),
];

/// T-B4-23 (CV9, CV8, DM1): which files are hidden, before any rule and with the rules.
async fn t23_which(l: &L, t: &Made) {
    l.at(0);
    let mut w = Ask::new(l).await;
    let before = whys(&w.files(&t.kept).await);
    let only_names = KEPT.map(|(path, why)| (path, if why == DENIED { "" } else { why }));
    assert_eq!(before, want(&only_names), "no rules file, no deny rule");
    set_rules(l, &rules(l)).await;
    let answer = w.files(&t.kept).await;
    assert_eq!(whys(&answer), want(&KEPT));
    assert_eq!(answer["total"], 16);
    assert!(!answer.to_string().contains(MARK), "{answer}");
}

/// T-B4-24 (CV9): a renamed hidden file is hidden under its new name too.
async fn t24_renamed(l: &L, t: &Made) {
    l.at(1);
    let mut w = Ask::new(l).await;
    let answer = w.files(&t.renamed).await;
    let all = [
        (ENV, SECRET),
        ("docs/x.md", ""),
        ("private/gone/d.txt", DENIED),
        ("settings.txt", BESIDE),
        (LOGIN, ""),
        ("unlike.txt", BESIDE),
    ];
    assert_eq!(whys(&answer), want(&all));
    assert_eq!(rows(&answer)[0], "deleted .env secretName");
    assert_eq!(rows(&answer)[3], "added settings.txt besideHidden");
    let card = id(&l.card());
    for (path, why) in all {
        for diff in [
            w.diff(&t.renamed, path).await,
            w.review(&card, path, None).await["result"].clone(),
        ] {
            assert_eq!(word(&diff["hidden"]), why, "{diff}");
            assert_eq!(diff["text"].is_string(), why.is_empty(), "{diff}");
            assert!(!diff.to_string().contains(MARK), "{diff}");
        }
    }

    l.at(2);
    let mut w = Ask::new(l).await;
    assert_eq!(
        whys(&w.files(&t.two[0]).await),
        want(&[(ENV, SECRET), (LOGIN, "")])
    );
    assert_eq!(
        w.rows(&t.two[1]).await,
        ["added settings.txt +2 -0"],
        "its own change removes nothing"
    );
    let card = id(&l.card());
    let diff = w.review(&card, "settings.txt", None).await["result"].clone();
    assert_eq!(
        word(&diff["hidden"]),
        BESIDE,
        "the card's whole change does"
    );
    assert_eq!(diff.get("text"), None);

    l.at(3);
    let mut w = Ask::new(l).await;
    assert_eq!(
        w.rows(&t.later[0]).await,
        [
            "added open.txt besideHidden",
            "deleted private/gone/d.txt denyRule"
        ],
        "not a letter changed, and removed by a rule's name only"
    );
    let first = w.files(&t.later[1]).await;
    assert_eq!(first["total"], 270);
    assert_eq!(rows(&first)[0], "added a-first.txt besideHidden");
    assert_eq!(rows(&first)[1], "modified m/000.txt +1 -1");
    let last = w.list(&t.later[1], json!(269)).await["result"].clone();
    assert_eq!(rows(&last), ["deleted z/.env secretName"]);
}

/// T-B4-25 (DM2, CV9): no text without `reveal: true`, in both methods.
async fn t25_reveal(l: &L, t: &Made) {
    l.at(1);
    let mut w = Ask::new(l).await;
    let card = id(&l.card());
    for (path, why) in [
        (ENV, SECRET),
        ("private/gone/d.txt", DENIED),
        ("settings.txt", BESIDE),
    ] {
        for by_task in [true, false] {
            for reveal in [
                None,
                Some(json!(false)),
                Some(Value::Null),
                Some(json!("true")),
                Some(json!(1)),
                Some(json!(true)),
                None,
            ] {
                let asked = reveal.clone();
                let r = if by_task {
                    w.diff_as(&t.renamed, path, reveal).await
                } else {
                    w.review(&card, path, reveal).await
                };
                let at = format!("{path}, by task {by_task}, {asked:?}: {r}");
                if asked == Some(json!(true)) {
                    let text = word(&r["result"]["text"]);
                    assert!(text.contains(MARK), "{at}");
                    assert_eq!(word(&r["result"]["hidden"]), why, "{at}");
                    continue;
                }
                assert!(!r.to_string().contains(MARK), "{at}");
                if r.get("error").is_some() {
                    assert_eq!(code(&r), Some(-32602), "{at}");
                    assert!(asked.is_some_and(|v| !v.is_boolean()), "{at}");
                    continue;
                }
                let diff = &r["result"];
                assert_eq!(diff.get("text"), None, "{at}");
                assert_eq!(word(&diff["hidden"]), why, "{at}");
                assert_eq!(diff["secret"], why == SECRET, "{at}");
                assert_eq!(
                    (&diff["binary"], &diff["cut"]),
                    (&json!(false), &json!(false))
                );
            }
        }
    }
}

/// T-B4-26 (DM1, DM2): a hidden file's contents are not even there to read.
async fn t26_not_read(l: &L, t: &Made) {
    l.at(0);
    let mut w = Ask::new(l).await;
    let card = id(&l.card());
    let clone = l.chat().clone.clone();
    let commit = closed_tasks(l)[0].1.clone();
    let hidden: Vec<&str> = KEPT
        .iter()
        .filter(|(_, why)| !why.is_empty())
        .map(|(path, _)| *path)
        .collect();
    let aside: Vec<Aside> = hidden
        .iter()
        .map(|path| Aside::blob(&clone, &commit, path))
        .collect();
    assert_eq!(whys(&w.files(&t.kept).await), want(&KEPT));
    for path in &hidden {
        let diff = w.diff(&t.kept, path).await;
        assert_eq!(diff.get("text"), None, "{diff}");
        let same = w.review(&card, path, None).await;
        assert_eq!(same["result"], diff, "{same}");
        unread(&w.diff_as(&t.kept, path, Some(json!(true))).await);
        unread(&w.review(&card, path, Some(json!(true))).await);
    }
    assert_eq!(
        hunks(&w.diff(&t.kept, LOGIN).await),
        "@@ -1 +1 @@\n-v1\n+v2\n"
    );
    drop(aside);

    l.at(3);
    let mut w = Ask::new(l).await;
    let commit = closed_tasks(l)[1].1.clone();
    let old = Aside::blob(&l.chat().clone, &format!("{commit}^"), "z/.env");
    assert_eq!(w.files(&t.later[1]).await["total"], 270);
    assert_eq!(w.diff(&t.later[1], "z/.env").await.get("text"), None);
    drop(old);
}

/// T-B4-27 (CV8): the card and the view hide the same files and show the same texts.
async fn t27_the_same(l: &L, t: &Made) {
    for (chat, task) in [(0, &t.kept), (1, &t.renamed)] {
        l.at(chat);
        let mut w = Ask::new(l).await;
        let card = id(&l.card());
        let list = w.files(task).await;
        for file in list["files"].as_array().expect("files") {
            let path = word(&file["path"]);
            for reveal in [None, Some(json!(true))] {
                let by_task = w.diff_as(task, &path, reveal.clone()).await;
                let by_card = w.review(&card, &path, reveal).await;
                assert_eq!(by_task["result"], by_card["result"], "{path}");
                assert_eq!(by_task["result"]["hidden"], file["hidden"], "{path}");
                assert_eq!(by_task["result"]["status"], file["status"], "{path}");
            }
        }
    }
}

/// T-B4-28, 29 (CV9): the rules as they are at each question, changed outside the app and unreadable too.
async fn t28_t29_rules(l: &L, t: &Made) {
    l.at(0);
    let mut w = Ask::new(l).await;
    let card = id(&l.card());
    let project = l.chat().project.clone();
    let denies = |path: &str| path_rule(9, "read", "deny", path);
    for (step, rule, is_hidden) in [
        ("with a rule", denies("/src/**"), true),
        ("without it", String::new(), false),
    ] {
        set_rules(l, &rule).await;
        for diff in [
            w.diff(&t.kept, LOGIN).await,
            w.review(&card, LOGIN, None).await["result"].clone(),
        ] {
            assert_eq!(diff["text"].is_string(), !is_hidden, "{step}: {diff}");
            assert_eq!(word(&diff["hidden"]) == DENIED, is_hidden, "{step}: {diff}");
        }
    }

    let text = format!("v = 1\n\n{}", denies("/src/**"));
    write_rules(l.g.d.home(), &project, &text);
    let diff = w.diff(&t.kept, LOGIN).await;
    assert_eq!(word(&diff["hidden"]), DENIED, "changed outside: {diff}");

    write_rules(l.g.d.home(), &project, "v = 1\n[[rule\n");
    let all = whys(&w.files(&t.kept).await);
    assert_eq!(all.len(), 16);
    for (path, why) in all {
        let secret = KEPT.contains(&(path.as_str(), SECRET));
        let now = if secret { SECRET } else { "rulesUnreadable" };
        assert_eq!(why, now, "{path}");
        for diff in [
            w.diff(&t.kept, &path).await,
            w.review(&card, &path, None).await["result"].clone(),
        ] {
            assert_eq!(word(&diff["hidden"]), now, "{diff}");
            assert_eq!(diff.get("text"), None, "{diff}");
        }
    }
    let shown = w.diff_as(&t.kept, LOGIN, Some(json!(true))).await;
    assert_eq!(hunks(&shown["result"]), "@@ -1 +1 @@\n-v1\n+v2\n");
    set_rules(l, &rules(l)).await;
}

/// T-B4-35 (CV8, O6 A2): having asked for every diff opens no section.
async fn t35_the_answer(l: &L, t: &Made) {
    l.at(0);
    let mut w = Ask::new(l).await;
    let card = id(&l.card());
    for (path, _) in KEPT {
        let shown = w.review(&card, path, Some(json!(true))).await;
        assert!(shown["result"]["text"].is_string(), "{path}: {shown}");
        w.diff_as(&t.kept, path, Some(json!(true))).await;
    }
    let before = (l.snap(), l.messages(), l.tasks());
    for opened in [None, Some(&[][..]), Some(&[LOGIN, "diff"][..])] {
        let r = l.answer(&card, "bringBack", opened).await;
        refused(&r, "sectionsNotOpened");
    }
    assert!(
        (l.snap(), l.messages(), l.tasks()) == before,
        "nothing came back"
    );
}

/// D-HIDE: one daemon, its rows one after another.
#[tokio::test]
async fn t23_to_t35_hidden() {
    let l = L::world("b4b", lay, |_| {}).await;
    let l = l.and_chat().await.and_chat().await.and_chat().await;
    let (l, t) = chats(l).await;
    t23_which(&l, &t).await;
    t24_renamed(&l, &t).await;
    t25_reveal(&l, &t).await;
    t26_not_read(&l, &t).await;
    t27_the_same(&l, &t).await;
    t28_t29_rules(&l, &t).await;
    t35_the_answer(&l, &t).await;
    no_mark_logged();
}
