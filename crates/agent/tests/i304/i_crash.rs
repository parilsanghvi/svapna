//! A crash after each step of a press, and edits before the next start: T-i304-40 and 41.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use svapna_agent::workspace::{self, BringOutcome};
use svapna_protocol::ChatEvent;

use crate::m::*;

const PATHS: [&str; 6] = [
    ".env",
    "README.md",
    "src/a.txt",
    "src/b.txt",
    "src/new.txt",
    "sub/d.txt",
];
const LIST: [(&str, K); 4] = [
    (".env", K::Exists),
    ("src/b.txt", K::Changed),
    ("src/new.txt", K::Exists),
    ("sub/d.txt", K::Deleted),
];

/// The private copy's movable parts at one moment.
struct Img {
    commit: String,
    index: Vec<u8>,
    own: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
}

pub struct Run {
    pub w: W,
    pub tip: String,
    pub kept: String,
    secret: String,
    choices: Vec<BringBackChoice>,
    /// The folder before the press and after it.
    pre: BTreeMap<String, Vec<u8>>,
    post: BTreeMap<String, Vec<u8>>,
    copy_pre: Img,
    copy_post: Img,
    /// How many records there are up to the earlier hold.
    records: usize,
}

fn img(w: &W) -> Img {
    Img {
        commit: w.lab.hg(&w.clone, &["rev-parse", "HEAD"]),
        index: read(&w.clone.join(".git/index")),
        own: read(&w.own_index()),
        files: files_but_git(&w.clone),
    }
}

/// One press run to its end: an ordinary file, a done one, Use svapna's over an edited and a deleted file, Keep mine on a file and on `.env`; with `all_kept`, only the last two.
pub fn run(label: &str, all_kept: bool) -> Run {
    let w = world(label);
    let secret = mark("secret");
    let tip = w.next(T1, "done", |c| {
        put(c, ".env", "by svapna\n");
        put(c, "src/new.txt", "new by svapna\n");
        if !all_kept {
            put(c, "src/a.txt", a_task());
            put(c, "README.md", "same\n");
            put(c, "src/b.txt", b_task());
            put(c, "sub/d.txt", "d by svapna\n");
        }
    });
    put(&w.lab.repo, ".env", format!("{secret}\n"));
    put(&w.lab.repo, "src/new.txt", "new by the user\n");
    if !all_kept {
        put(&w.lab.repo, "README.md", "same\n");
        put(&w.lab.repo, "src/b.txt", b_user());
        rm(&w.co("sub/d.txt"));
    }
    let h = held(w.press(&[]));
    let choices = picks(&h, |p| {
        if matches!(p, ".env" | "src/new.txt") {
            Mine
        } else {
            Svapna
        }
    });
    let (pre, copy_pre, records) = (w.work_snap(), img(&w), w.tasks().len());
    is_brought(&w.press(&choices));
    let kept = w.last("broughtBack")["base"]
        .as_str()
        .expect("base")
        .to_owned();
    Run {
        post: w.work_snap(),
        copy_post: img(&w),
        w,
        tip,
        kept,
        secret,
        choices,
        pre,
        copy_pre,
        records,
    }
}

impl Run {
    /// Puts the home back to a crash: `records` stored, the folder at `folder`, the copy's branch, index and files as given, and svapna's own ref there.
    fn image(
        &self,
        records: usize,
        folder: &BTreeMap<String, Vec<u8>>,
        branch: &Img,
        index: &Img,
        files: &BTreeMap<String, Vec<u8>>,
    ) {
        let w = &self.w;
        w.cut(records);
        put_back(w, folder);
        let name = w.lab.hg(&w.clone, &["symbolic-ref", "HEAD"]);
        w.lab.hg(
            &w.clone,
            &["update-ref", "--no-deref", &name, &branch.commit],
        );
        w.lab.hg(
            &w.clone,
            &["update-ref", "--no-deref", "refs/svapna/kept", &self.kept],
        );
        std::fs::write(w.clone.join(".git/index"), &index.index).expect("index");
        std::fs::write(w.own_index(), &index.own).expect("own index");
        for path in files_but_git(&w.clone).keys() {
            if !files.contains_key(path) {
                rm(&w.clone.join(path));
            }
        }
        for (path, bytes) in files {
            put(&w.clone, path, bytes);
        }
    }

    /// The image of one step's end (T-i304-40's rows).
    pub fn at(&self, row: &str) {
        let (pre, post) = (&self.copy_pre, &self.copy_post);
        let started = self.records + 1;
        match row {
            "a" => self.image(self.records, &self.pre, pre, pre, &pre.files),
            "b" | "j" => self.image(started, &self.pre, pre, pre, &pre.files),
            "c" => {
                let mut half = self.pre.clone();
                half.insert("src/a.txt".to_owned(), self.post["src/a.txt"].clone());
                half.insert("src/b.txt".to_owned(), self.post["src/b.txt"].clone());
                half.insert("sub/d.txt".to_owned(), self.post["sub/d.txt"].clone());
                half.insert("src/a.txt".to_owned(), self.pre["src/a.txt"].clone());
                self.image(started, &half, pre, pre, &pre.files);
            }
            "d" => self.image(started, &self.post, pre, pre, &pre.files),
            "e" => self.image(started, &self.post, post, pre, &pre.files),
            "f" => {
                let mut half = pre.files.clone();
                half.insert("src/new.txt".to_owned(), post.files["src/new.txt"].clone());
                self.image(started, &self.post, post, post, &half);
            }
            "g" => self.image(started, &self.post, post, post, &post.files),
            _ => self.image(started + 1, &self.post, post, post, &post.files),
        }
    }

    fn user_bytes_safe(&self, what: &str) {
        for path in ["src/b.txt", "src/new.txt", ".env"] {
            if let Some(bytes) = self.pre.get(path) {
                self.w.safe(path, bytes, what);
            }
        }
    }

    pub fn mine(&self) -> Vec<(&'static str, Option<String>)> {
        vec![
            (".env", None),
            (
                "src/new.txt",
                Some(self.w.lab.blob_id(b"new by the user\n")),
            ),
        ]
    }
}

fn notes(events: &[ChatEvent]) -> usize {
    events
        .iter()
        .filter(|e| json!(e)["kind"] == json!("kept"))
        .count()
}

/// T-i304-40: after a crash at any step the next start finishes the press or puts everything back, once (R1, R3).
fn t40_row(row: &str) {
    let r = run(&format!("i40{row}"), row == "j");
    let (w, stored) = (&r.w, r.records);
    r.at(row);
    let spy = w.lab.spy(&json!({}));
    let env = w.lab.env_with_git(Some(spy.exe.clone()));
    let o = workspace::repair_bring_back(&env, &w.lab.store, &w.chat).expect("repair");
    assert_eq!(applies(&spy), 0, "{row}: the repair never applies");
    let finished = !matches!(row, "a" | "b" | "c");
    let events = workspace::missing_events(&w.lab.store, &w.chat).expect("events");
    if finished {
        if row == "h" {
            assert_eq!(o, BringOutcome::Nothing);
        } else {
            is_brought(&o);
        }
        assert_eq!(w.recs("broughtBack").len(), 1, "{row}");
        assert_eq!(w.work_snap(), r.post, "{row}: the folder");
        assert_eq!(w.is_kept(&r.tip, &r.mine()), r.kept, "{row}");
        let agree: Vec<&str> = PATHS.iter().copied().filter(|p| *p != ".env").collect();
        w.agree(&agree, row);
        assert_eq!((events.len(), notes(&events)), (2, 1), "{row}: {events:?}");
    } else {
        if row == "a" {
            assert_eq!(o, BringOutcome::Nothing);
            assert_eq!(w.tasks().len(), stored, "a: nothing stored");
        } else {
            let h = held(o);
            assert_eq!((h.reason, h.saved_to), (R::Interrupted, None), "{row}");
        }
        assert_eq!(w.work_snap(), r.pre, "{row}: the folder is as before");
        w.copy_at(&r.tip, row);
        assert_eq!((events.len(), notes(&events)), (1, 0), "{row}: {events:?}");
    }
    r.user_bytes_safe(row);
    w.no_leak(&r.secret, row);
    w.tidy(row);
    let (tasks, copy, files) = (w.tasks(), w.copy(), w.work_snap());
    assert_eq!(w.repair(), BringOutcome::Nothing, "{row}: a second start");
    assert_eq!(
        (w.tasks(), w.copy(), w.work_snap()),
        (tasks, copy, files),
        "{row}"
    );
    if !finished {
        w.is_clash(&w.press(&[]), &[T1], &LIST, 6, 1);
        is_brought(&w.press(&r.choices));
        w.is_kept(&r.tip, &r.mine());
    }
}

rows! { t40_row:
    t40_a_checked("a");
    t40_b_stored("b");
    t40_c_half_written("c");
    t40_d_written("d");
    t40_e_branch_moved("e");
    t40_f_half_moved("f");
    t40_g_moved("g");
    t40_h_brought_back_stored("h");
    t40_j_nothing_to_write("j");
}

/// T-i304-40 k to m: a repair that comes after a later task leaves the private copy alone, puts the folder back and asks again (R3, V1, K1).
fn t40_outrun(row: &str, image: &str) {
    let r = run(&format!("i40{row}"), image == "j");
    let w = &r.w;
    r.at(image);
    let t2 = w.next(T2, "done", |c| {
        put(c, "later.txt", "later\n");
    });
    let branch = |c: &Copy| -> Vec<String> {
        let heads = c.refs.lines().filter(|l| l.starts_with("refs/heads/"));
        heads.map(str::to_owned).collect()
    };
    let before = w.copy();
    let h = held(w.repair());
    assert_eq!((h.reason, &h.task_ids), (R::Interrupted, &s(&[T1])));
    assert_eq!(h.saved_to, None, "{row}");
    assert!(w.recs("broughtBack").is_empty(), "{row}");
    let after = w.copy();
    assert_eq!(after.head, t2, "{row}: the later commit stays");
    assert_eq!(branch(&after), branch(&before), "{row}: the branch");
    assert_eq!(
        (&after.index, &after.own, &after.status, &after.files),
        (&before.index, &before.own, &before.status, &before.files),
        "{row}: the private copy"
    );
    assert_eq!(w.work_snap(), r.pre, "{row}: the folder is put back");
    assert_eq!(w.repair(), BringOutcome::Nothing, "{row}: a second start");
    w.copy_at(&t2, row);
    let h = held(w.press(&[]));
    assert_eq!((h.reason, &h.task_ids), (R::Clash, &s(&[T1, T2])), "{row}");
    assert_eq!(w.work_snap(), r.pre, "{row}: nothing replaced unasked");
    is_brought(&w.press(&all(&h, Mine)));
    for path in ["src/new.txt", ".env", "src/b.txt"] {
        assert_eq!(w.work_snap().get(path), r.pre.get(path), "{row}: {path}");
    }
    assert_eq!(read(&w.co("later.txt")), b"later\n", "{row}");
    w.lab
        .hg(&w.clone, &["merge-base", "--is-ancestor", &t2, "HEAD"]);
    w.no_leak(&r.secret, row);
}

rows! { t40_outrun:
    t40_k_moved_then_a_later_task("k", "g");
    t40_l_not_moved_then_a_later_task("l", "d");
    t40_m_all_kept_then_a_later_task("m", "j");
}

/// T-i304-41 a to c: the user's edits between the crash and the start are never lost (R3, Q2).
fn t41_row(row: &str, image: &str, path: &str) {
    let r = run(&format!("i41{row}"), false);
    let w = &r.w;
    r.at(image);
    let mut newest = read(&w.co(path));
    newest.extend_from_slice(b"after the crash\n");
    put(&w.lab.repo, path, &newest);
    let o = w.repair();
    if row == "b" {
        is_brought(&o);
        assert_eq!(read(&w.co(path)), newest, "b: the edit stays");
        w.is_kept(&r.tip, &r.mine());
    } else {
        let h = held(o);
        assert_eq!(h.reason, R::Interrupted, "{row}");
        let saved = std::path::PathBuf::from(h.saved_to.expect("savedTo"));
        assert_eq!(read(&saved.join(path)), newest, "{row}: saved");
        assert_eq!(w.work_snap(), r.pre, "{row}: put back");
        w.copy_at(&r.tip, row);
    }
    w.safe(path, &newest, row);
    r.user_bytes_safe(row);
    w.no_leak(&r.secret, row);
}

rows! { t41_row:
    t41_a_written_and_edited("a", "d", "sub/d.txt");
    t41_b_moved_and_edited("b", "e", "src/b.txt");
    t41_c_half_written_and_edited("c", "c", "src/b.txt");
}

/// T-i304-41 d: the repair never opens a kept file, whatever became of it.
fn t41_kept(row: &str, image: &str) {
    let r = run(&format!("i41d{row}"), image == "j");
    let w = &r.w;
    r.at(image);
    let kept = w.co("src/new.txt");
    let mut lock = None;
    match row {
        "edited" => {
            put(&w.lab.repo, "src/new.txt", "newer still\n");
        }
        "deleted" => rm(&kept),
        _ => lock = Some(lock_all(&kept)),
    }
    is_brought(&w.repair());
    drop(lock);
    match row {
        "edited" => assert_eq!(read(&kept), b"newer still\n"),
        "deleted" => assert!(!kept.exists()),
        _ => assert_eq!(read(&kept), b"new by the user\n"),
    }
    w.is_kept(&r.tip, &r.mine());
    let rec: Value = json!(w.last("broughtBack"));
    assert_eq!(rec["kept"], json!([".env", "src/new.txt"]));
}

rows! { t41_kept:
    t41_d_edited("edited", "j");
    t41_d_edited_moved("edited", "e");
    t41_d_deleted("deleted", "j");
    t41_d_locked("locked", "e");
}
