//! The rules book (R1 to R7, AU1, AU3, Q20 to Q31): T-P2.4-57 to 69 at the library level, a fresh book standing in for a daemon restart; delivery to connections is in the daemon tests.

use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use svapna_agent::rules::{RulesBook, RulesError, sha256_hex};
use svapna_policy::{Decision, RuleDraft, RulePattern, ToolClass};
use svapna_protocol::{RuleChangeKind, RulesState, RulesStatusParams};
use svapna_store::{ProjectId, layout};

use crate::h::{Lab, names};

const PROJECT: &str = "0193a1b2-c3d4-7e5f-8a9b-0123456789ab";

fn id(n: u32) -> String {
    format!("0193a1b2-c3d4-7e5f-8a9b-{n:012x}")
}

fn shell(n: u32, verdict: &str, words: &[&str], exact: bool) -> String {
    let words: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
    format!(
        "[[rule]]\nid = \"{}\"\nclass = \"shell\"\nverdict = \"{verdict}\"\nwords = [{}]\nexact = {exact}\ncreatedAt = \"2026-11-30T09:12:00Z\"\n\n",
        id(n),
        words.join(", ")
    )
}

fn path_rule(n: u32, class: &str, verdict: &str, glob: &str) -> String {
    format!(
        "[[rule]]\nid = \"{}\"\nclass = \"{class}\"\nverdict = \"{verdict}\"\nglob = \"{glob}\"\ncreatedAt = \"2026-11-30T09:12:00Z\"\n\n",
        id(n)
    )
}

fn draft(words: &[&str], exact: bool) -> RuleDraft {
    RuleDraft {
        class: ToolClass::Shell,
        pattern: RulePattern::Shell {
            command: words[0].to_owned(),
            args: words[1..].iter().map(|w| (*w).to_owned()).collect(),
            exact,
        },
    }
}

/// A home with an empty `rules` folder, the project and a book with a status recorder.
struct R {
    _lab: Lab,
    home: PathBuf,
    p: ProjectId,
    book: RulesBook,
    told: Arc<Mutex<Vec<RulesStatusParams>>>,
}

impl R {
    fn new(label: &str) -> Self {
        let lab = Lab::new(label);
        let home = lab.at("home");
        std::fs::create_dir_all(home.join("rules")).expect("rules");
        let p = ProjectId::parse(PROJECT).expect("project");
        let (book, told) = book(&home);
        Self {
            _lab: lab,
            home,
            p,
            book,
            told,
        }
    }

    fn file(&self) -> PathBuf {
        layout::rules_path(&self.home, &self.p)
    }

    fn side(&self) -> PathBuf {
        layout::rules_state_path(&self.home, &self.p)
    }

    fn put(&self, text: &str) {
        std::fs::write(self.file(), text).expect("rules file");
    }

    fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.file()).unwrap_or_default()
    }

    fn hash(&self) -> Option<String> {
        std::fs::read(self.file()).ok().map(|b| sha256_hex(&b))
    }

    fn state(&self) -> RulesState {
        self.book.current(&self.p).state
    }

    /// The verdicts of the rules that apply now, by id.
    fn applying(&self) -> Vec<(String, Decision)> {
        self.book
            .current(&self.p)
            .rules
            .rules()
            .iter()
            .map(|r| (r.id.clone(), r.verdict))
            .collect()
    }

    fn told(&self) -> Vec<RulesStatusParams> {
        self.told.lock().expect("told").clone()
    }

    /// A new book on the same home, as after a daemon restart.
    fn restart(&mut self) {
        let (book, told) = book(&self.home);
        self.book = book;
        self.told = told;
    }
}

fn book(home: &Path) -> (RulesBook, Arc<Mutex<Vec<RulesStatusParams>>>) {
    let book = RulesBook::new(home.to_path_buf());
    let told = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&told);
    book.set_listener(Arc::new(move |s: &RulesStatusParams| {
        sink.lock().expect("sink").push(s.clone());
    }));
    (book, told)
}

/// T-P2.4-57 (R1, R6): no file and no sidecar is `ok` with no rules and nothing told; the first Always allow makes the file (`v = 1`) and its sidecar; a hand-made first file counts as changed outside until acknowledged; a deleted file too, with hash null (Q22).
#[test]
fn t57_location_and_missing_file() {
    let r = R::new("t57");
    assert_eq!(r.state(), RulesState::Ok);
    assert!(r.applying().is_empty());
    assert!(r.told().is_empty(), "a first ok is not told");
    let new = r
        .book
        .add_allow(&r.p, &draft(&["npm", "test"], false))
        .expect("add");
    assert_eq!(r.book.file(&r.p), r.file());
    let text = String::from_utf8(r.bytes()).expect("utf8");
    let doc: toml_edit::DocumentMut = text.parse().expect("toml");
    assert_eq!(doc["v"].as_integer(), Some(1));
    assert!(r.side().exists(), "the sidecar");
    let side: Value = serde_json::from_slice(&std::fs::read(r.side()).expect("side")).expect("j");
    assert_eq!(side["hash"].as_str(), r.hash().as_deref());
    assert_eq!(r.state(), RulesState::Ok);
    assert_eq!(r.applying(), [(new, Decision::Allow)]);
    assert!(r.told().is_empty(), "AU1: svapna's own write stays ok");
    std::fs::remove_file(r.file()).expect("rm");
    let s = r.book.status_now(&r.p);
    assert_eq!(
        s.state,
        RulesState::ChangedOutside,
        "R1: a missing file that had a hash"
    );
    assert_eq!(s.hash, None, "Q22");
    assert!(r.applying().is_empty());
    r.book.acknowledge(&r.p, None).expect("ack null");
    assert_eq!(r.state(), RulesState::Ok);

    let h = R::new("t57b");
    h.put(&format!(
        "v = 1\n\n{}{}",
        shell(1, "allow", &["rm"], false),
        shell(2, "deny", &["cat"], false)
    ));
    let s = h.book.status_now(&h.p);
    assert_eq!(
        s.state,
        RulesState::ChangedOutside,
        "a first file with no hash"
    );
    assert_eq!(
        h.applying(),
        [(id(2), Decision::Deny)],
        "only its deny applies"
    );
    let added: Vec<_> = s
        .changes
        .as_ref()
        .expect("changes")
        .iter()
        .map(|c| (c.change, c.rule_id.clone()))
        .collect();
    assert_eq!(
        added,
        [
            (RuleChangeKind::Added, id(1)),
            (RuleChangeKind::Added, id(2))
        ]
    );
    h.book
        .acknowledge(&h.p, s.hash.as_deref())
        .expect("acknowledge");
    assert_eq!(h.state(), RulesState::Ok);
    assert_eq!(h.applying().len(), 2);
}

/// T-P2.4-58 (R2): the spec's example parses, `exact` defaults to false, a missing `createdAt` is fine, unknown keys, comments, CRLF and a BOM are accepted.
#[test]
fn t58_format() {
    let r = R::new("t58");
    let text = format!(
        "\u{FEFF}# my rules\r\nv = 1\r\nnote = \"mine\"\r\n\r\n[meta]\r\nowner = \"p\"\r\n\r\n{}{}[[rule]]\r\nid = \"{}\"\r\nclass = \"shell\"\r\nverdict = \"allow\"\r\nwords = [\"cargo\", \"build\"]\r\n",
        shell(1, "allow", &["npm", "test"], false).replace('\n', "\r\n"),
        path_rule(2, "read", "deny", "secrets/**").replace('\n', "\r\n"),
        id(3)
    );
    r.book.acknowledge(&r.p, None).expect("start ok");
    r.put(&text);
    let s = r.book.status_now(&r.p);
    r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
    assert_eq!(r.state(), RulesState::Ok);
    let view = r.book.current(&r.p);
    let rules = view.rules.rules();
    assert_eq!(rules.len(), 3, "{rules:?}");
    assert!(
        view.rules.invalid().is_empty(),
        "{:?}",
        view.rules.invalid()
    );
    assert_eq!(rules[0].to_string(), "allow shell npm test");
    assert_eq!(rules[1].to_string(), "deny read secrets/**");
    assert_eq!(
        rules[2].to_string(),
        "allow shell cargo build",
        "no exact: false; no createdAt: fine"
    );
    assert!(
        rules
            .iter()
            .all(|x| x.source == svapna_policy::RuleSource::User)
    );
}

/// T-P2.4-59 (R2, R5, Q24, Q25): a malformed allow rule is ignored and listed; any other malformed rule, a bad verdict, a duplicate id, a bad `v`, a syntax error or an empty file makes the file unreadable.
#[test]
fn t59_invalid_rules() {
    let good = format!(
        "{}{}",
        shell(10, "allow", &["npm", "test"], false),
        shell(11, "deny", &["git", "push"], false)
    );
    let bad_allow: [(&str, String); 6] = [
        (
            "1 id",
            shell(1, "allow", &["x"], false).replace(&id(1), "abc"),
        ),
        ("2 empty glob", path_rule(1, "read", "allow", "")),
        ("3 glob", path_rule(1, "read", "allow", "[")),
        ("4 class", path_rule(1, "network", "allow", "a")),
        ("5 no words", shell(1, "allow", &[], false)),
        ("6 glob on shell", path_rule(1, "shell", "allow", "a")),
    ];
    for (row, extra) in bad_allow {
        let r = R::new("t59a");
        r.put(&format!("v = 1\n\n{good}{extra}"));
        let s = r.book.status_now(&r.p);
        assert_ne!(s.state, RulesState::Unreadable, "{row}");
        assert_eq!(s.ignored_rule_ids.len(), 1, "{row}: {s:?}");
        r.book.acknowledge(&r.p, s.hash.as_deref()).expect(row);
        let applying = r.applying();
        assert!(applying.contains(&(id(10), Decision::Allow)), "{row}");
        assert!(applying.contains(&(id(11), Decision::Deny)), "{row}");
        assert_eq!(applying.len(), 2, "{row}: {applying:?}");
        let s = r.book.status_now(&r.p);
        assert_eq!(s.state, RulesState::Ok, "{row}");
        assert_eq!(s.ignored_rule_ids.len(), 1, "Q24: {row}");
    }
    let dup = format!(
        "{}{}",
        shell(1, "allow", &["a"], false),
        shell(1, "allow", &["b"], false)
    );
    let unreadable: [(&str, String); 12] = [
        (
            "7 deny id",
            format!(
                "v = 1\n\n{good}{}",
                shell(1, "deny", &["x"], false).replace(&id(1), "abc")
            ),
        ),
        (
            "8 ask glob",
            format!("v = 1\n\n{good}{}", path_rule(1, "read", "ask", "[")),
        ),
        (
            "9 deny glob on shell",
            format!("v = 1\n\n{good}{}", path_rule(1, "shell", "deny", "a")),
        ),
        (
            "10 verdict",
            format!("v = 1\n\n{good}{}", shell(1, "maybe", &["x"], false)),
        ),
        (
            "11 no verdict",
            format!(
                "v = 1\n\n{good}[[rule]]\nid = \"{}\"\nclass = \"shell\"\nwords = [\"x\"]\n",
                id(1)
            ),
        ),
        ("12 duplicate id", format!("v = 1\n\n{good}{dup}")),
        ("13 v 2", format!("v = 2\n\n{good}")),
        ("13 no v", good.clone()),
        ("13 v string", format!("v = \"1\"\n\n{good}")),
        ("14 syntax", format!("v = 1\n\n{good}[[rule]\n")),
        ("14 duplicate key", "v = 1\nv = 1\n".to_owned()),
        ("14 empty", String::new()),
    ];
    for (row, text) in unreadable {
        let r = R::new("t59u");
        r.put(&text);
        assert_eq!(r.state(), RulesState::Unreadable, "{row}");
        assert!(r.applying().is_empty(), "{row}");
        assert!(!r.book.current(&r.p).offers_always_allow(), "Q20: {row}");
    }
}

/// T-P2.4-60 (R5, Q20, Q23): an unreadable file applies no rule and offers no Always allow; restored to the recorded bytes it is `ok`, fixed otherwise `changedOutside`; a file held locked past the retries is unreadable until released.
#[test]
fn t60_unreadable() {
    let r = R::new("t60");
    let original = format!(
        "v = 1\n\n{}{}",
        shell(1, "allow", &["npm", "test"], false),
        shell(2, "deny", &["git", "push"], false)
    );
    r.put(&original);
    let s = r.book.status_now(&r.p);
    r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
    r.put(&format!("{original}[[rule\n"));
    let s = r.book.status_now(&r.p);
    assert_eq!(s.state, RulesState::Unreadable);
    assert!(r.applying().is_empty());
    assert!(matches!(
        r.book.add_allow(&r.p, &draft(&["make"], true)),
        Err(RulesError::Unreadable)
    ));
    assert!(
        r.told().iter().any(|t| t.state == RulesState::Unreadable),
        "told"
    );
    r.put(&original);
    assert_eq!(r.state(), RulesState::Ok, "restored to the recorded bytes");
    assert_eq!(r.applying().len(), 2);
    r.put(&format!("{original}{}", shell(3, "allow", &["make"], true)));
    r.book.status_now(&r.p);
    r.put("v = 1\n[[rule\n");
    assert_eq!(r.state(), RulesState::Unreadable);
    r.put(&format!("{original}{}", shell(3, "allow", &["make"], true)));
    assert_eq!(
        r.state(),
        RulesState::ChangedOutside,
        "Q23: fixed to other content"
    );

    let l = R::new("t60l");
    l.put(&original);
    let s = l.book.status_now(&l.p);
    l.book.acknowledge(&l.p, s.hash.as_deref()).expect("ack");
    std::fs::write(l.file(), format!("{original}# touched\n")).expect("touch");
    std::fs::write(l.file(), &original).expect("same bytes, new time");
    let locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(l.file())
        .expect("lock");
    let start = Instant::now();
    assert_eq!(l.state(), RulesState::Unreadable, "locked past the retries");
    assert!(
        start.elapsed() >= Duration::from_millis(1500),
        "P1.2 R6 retries"
    );
    drop(locked);
    assert_eq!(
        l.state(),
        RulesState::Ok,
        "released: the recorded hash again"
    );
}

/// T-P2.4-61 (R3): a change is read at the next use; a touch keeps `ok`; a same-size edit with the time put back is not seen until a restart, and loosens nothing meanwhile.
#[test]
fn t61_reread_on_change() {
    let mut r = R::new("t61");
    let base = format!("v = 1\n\n{}", shell(1, "allow", &["npm", "test"], false));
    r.put(&base);
    let s = r.book.status_now(&r.p);
    r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
    let told = r.told().len();
    let modified = std::fs::metadata(r.file())
        .expect("m")
        .modified()
        .expect("t");
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(r.file())
        .expect("open");
    f.set_modified(modified + Duration::from_secs(5))
        .expect("touch");
    drop(f);
    assert_eq!(r.state(), RulesState::Ok, "b: same bytes");
    assert_eq!(r.told().len(), told, "b: nothing told");
    let swapped = base.replace("\"npm\", \"test\"", "\"rm\", \"-rfxy\"");
    assert_eq!(swapped.len(), base.len(), "same size");
    let modified = std::fs::metadata(r.file())
        .expect("m")
        .modified()
        .expect("t");
    std::fs::write(r.file(), &swapped).expect("edit");
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(r.file())
        .expect("open");
    f.set_modified(modified).expect("put back");
    drop(f);
    assert_eq!(r.state(), RulesState::Ok, "c: not seen yet");
    let words: Vec<String> = r
        .book
        .current(&r.p)
        .rules
        .rules()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        words,
        ["allow shell npm test"],
        "c: the old rules still apply"
    );
    r.restart();
    assert_eq!(r.state(), RulesState::ChangedOutside, "c: after a restart");
    std::fs::write(
        r.file(),
        format!("{base}{}", shell(2, "allow", &["rm"], false)),
    )
    .expect("a");
    assert_eq!(r.state(), RulesState::ChangedOutside);
}

/// T-P2.4-62, 54 (R4, AU3, Q26): an added rule is one appended table; removing it gives back the exact bytes, comments, unknown keys and BOM included; no temporary file is left.
#[test]
fn t62_write_keeps_the_file() {
    write_keeps("t62", "\n");
}

/// T-P2.4-62 (R4 through P1.2 S13, Q26): the same with CRLF line endings, which P1.2 S13's writer keeps.
#[test]
#[ignore = "P2.4 code bug (R4, P1.2 S13): an Always allow or Undo rewrites a CRLF rules file with LF line endings"]
fn t62_crlf_kept() {
    write_keeps("t62c", "\r\n");
}

fn write_keeps(label: &str, eol: &str) {
    let r = R::new(label);
    let original = format!(
        "\u{FEFF}# top comment\nv = 1\n\n{}# between\n{}\n[meta]\nx = 1\n# trailing\n",
        shell(1, "allow", &["cargo", "build"], false)
            .replace("createdAt", "note = \"mine\"\ncreatedAt"),
        shell(2, "deny", &["git", "push"], false),
    )
    .replace('\n', eol);
    r.put(&original);
    let s = r.book.status_now(&r.p);
    r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
    let new = r
        .book
        .add_allow(&r.p, &draft(&["npm", "test"], false))
        .expect("add");
    let after = String::from_utf8(r.bytes()).expect("utf8");
    assert!(after.starts_with('\u{FEFF}'), "BOM kept");
    assert!(
        after.contains("# top comment")
            && after.contains("# between")
            && after.contains("note = \"mine\"")
    );
    assert!(after.contains(&new));
    let doc: toml_edit::DocumentMut = after.trim_start_matches('\u{FEFF}').parse().expect("toml");
    assert_eq!(doc["meta"]["x"].as_integer(), Some(1), "unknown table kept");
    assert_eq!(r.state(), RulesState::Ok);
    r.book.remove_allow(&r.p, &new).expect("undo");
    assert_eq!(
        String::from_utf8(r.bytes()).expect("utf8"),
        original,
        "Q26: Undo gives back the bytes"
    );
    let side: Value = serde_json::from_slice(&std::fs::read(r.side()).expect("side")).expect("j");
    assert_eq!(side["hash"].as_str(), r.hash().as_deref());
    assert_eq!(
        names(&r.home.join("rules")),
        [format!("{PROJECT}.state.json"), format!("{PROJECT}.toml")],
        "no temporary file left"
    );
}

/// T-P2.4-63 (R4): concurrent Always allows and an Undo on one project are serialised; nothing is lost.
#[test]
fn t63_changes_serialised() {
    let r = Arc::new(R::new("t63"));
    let undo = r
        .book
        .add_allow(&r.p, &draft(&["make"], true))
        .expect("seed");
    for round in 0..10 {
        let mut handles = Vec::new();
        for n in 0..4 {
            let r = Arc::clone(&r);
            handles.push(std::thread::spawn(move || {
                let word = format!("cmd{round}x{n}");
                r.book
                    .add_allow(&r.p, &draft(&[word.as_str()], true))
                    .expect("add")
            }));
        }
        let ids: Vec<String> = handles
            .into_iter()
            .map(|h| h.join().expect("join"))
            .collect();
        let text = String::from_utf8(r.bytes()).expect("utf8");
        for i in &ids {
            assert!(text.contains(i.as_str()), "round {round}: {i} lost");
        }
    }
    let r2 = Arc::clone(&r);
    let remover = std::thread::spawn(move || r2.book.remove_allow(&r2.p, &undo));
    let added = r
        .book
        .add_allow(&r.p, &draft(&["last"], true))
        .expect("add");
    remover.join().expect("join").expect("undo");
    let text = String::from_utf8(r.bytes()).expect("utf8");
    assert!(text.contains(&added) && !text.contains("\"make\""));
    assert_eq!(text.matches("[[rule]]").count(), 41);
    assert_eq!(r.state(), RulesState::Ok);
}

/// T-P2.4-64 (R4, R6, R7, Q21): an outside change found when svapna writes is told first; after the write the state stays and the status lists both changes against the acknowledged file; acknowledging covers both.
#[test]
fn t64_outside_change_at_write() {
    let r = R::new("t64");
    r.put(&format!(
        "v = 1\n\n{}",
        shell(1, "allow", &["cargo", "build"], false)
    ));
    let s = r.book.status_now(&r.p);
    r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
    let before_told = r.told().len();
    std::fs::write(
        r.file(),
        format!(
            "v = 1\n\n{}{}",
            shell(1, "allow", &["cargo", "build"], false),
            shell(2, "allow", &["rm"], false)
        ),
    )
    .expect("outside");
    let new = r
        .book
        .add_allow(&r.p, &draft(&["npm", "test"], false))
        .expect("add");
    let told = r.told();
    let since: Vec<&RulesStatusParams> = told[before_told..].iter().collect();
    assert!(since.len() >= 2, "{since:?}");
    assert_eq!(
        since[0].state,
        RulesState::ChangedOutside,
        "told before the write"
    );
    let last = since.last().expect("last");
    assert_eq!(last.state, RulesState::ChangedOutside, "the state stays");
    assert_eq!(last.hash, r.hash(), "the new hash");
    let mut added: Vec<String> = last
        .changes
        .as_ref()
        .expect("changes")
        .iter()
        .filter(|c| c.change == RuleChangeKind::Added)
        .map(|c| c.rule_id.clone())
        .collect();
    added.sort();
    let mut want = vec![id(2), new.clone()];
    want.sort();
    assert_eq!(added, want, "Q21");
    assert!(r.applying().is_empty(), "no allow rule applies");
    r.book
        .acknowledge(&r.p, last.hash.as_deref())
        .expect("ack both");
    assert_eq!(r.state(), RulesState::Ok);
    assert_eq!(r.applying().len(), 3);
}

/// T-P2.4-65 (R6, R7, N4, Q22, Q49): outside changes hold every allow rule back while deny and ask rules apply; the status lists what changed; a stale acknowledge is refused; a restart keeps the acknowledged state.
#[test]
fn t65_held_until_acknowledged() {
    let base = format!(
        "v = 1\n\n{}{}",
        shell(1, "allow", &["npm", "test"], false),
        shell(2, "deny", &["git", "push"], false)
    );
    let rows: Vec<(
        &str,
        Option<String>,
        Vec<(String, Decision)>,
        Vec<(RuleChangeKind, String)>,
    )> = vec![
        (
            "a add allow",
            Some(format!("{base}{}", shell(3, "allow", &["rm"], false))),
            vec![(id(2), Decision::Deny)],
            vec![(RuleChangeKind::Added, id(3))],
        ),
        (
            "b add deny",
            Some(format!("{base}{}", shell(3, "deny", &["cat"], false))),
            vec![(id(2), Decision::Deny), (id(3), Decision::Deny)],
            vec![(RuleChangeKind::Added, id(3))],
        ),
        (
            "c add ask",
            Some(format!("{base}{}", path_rule(3, "read", "ask", "src/**"))),
            vec![(id(2), Decision::Deny), (id(3), Decision::Ask)],
            vec![(RuleChangeKind::Added, id(3))],
        ),
        (
            "d deny to allow",
            Some(base.replace("verdict = \"deny\"", "verdict = \"allow\"")),
            vec![],
            vec![(RuleChangeKind::Changed, id(2))],
        ),
        (
            "e remove deny",
            Some(format!(
                "v = 1\n\n{}",
                shell(1, "allow", &["npm", "test"], false)
            )),
            vec![],
            vec![(RuleChangeKind::Removed, id(2))],
        ),
        (
            "f delete",
            None,
            vec![],
            vec![
                (RuleChangeKind::Removed, id(1)),
                (RuleChangeKind::Removed, id(2)),
            ],
        ),
        (
            "h comment only",
            Some(format!("# hi\n{base}")),
            vec![(id(2), Decision::Deny)],
            vec![],
        ),
    ];
    for (row, outside, applying, changes) in rows {
        let mut r = R::new("t65");
        r.put(&base);
        let s = r.book.status_now(&r.p);
        r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
        match &outside {
            Some(text) => r.put(text),
            None => std::fs::remove_file(r.file()).expect("rm"),
        }
        let s = r.book.status_now(&r.p);
        assert_eq!(s.state, RulesState::ChangedOutside, "{row}");
        assert_eq!(r.applying(), applying, "{row}");
        let got: Vec<(RuleChangeKind, String)> = s
            .changes
            .as_ref()
            .expect("changes")
            .iter()
            .map(|c| (c.change, c.rule_id.clone()))
            .collect();
        assert_eq!(got, changes, "{row}");
        if row.starts_with('d') {
            let c = &s.changes.as_ref().expect("c")[0];
            assert_eq!(c.rule, "allow shell git push");
            assert_eq!(c.previous.as_deref(), Some("deny shell git push"));
        }
        if outside.is_none() {
            assert_eq!(s.hash, None, "Q22");
        }
        if outside.is_some() {
            r.put(&format!(
                "{}# again\n",
                outside.as_deref().unwrap_or_default()
            ));
            assert!(
                matches!(
                    r.book.acknowledge(&r.p, s.hash.as_deref()),
                    Err(RulesError::HashMismatch)
                ),
                "{row}: stale"
            );
            assert_eq!(r.state(), RulesState::ChangedOutside, "{row}");
        }
        let now = r.book.status_now(&r.p);
        r.book
            .acknowledge(&r.p, now.hash.as_deref())
            .expect("ack now");
        assert_eq!(r.state(), RulesState::Ok, "{row}");
        r.restart();
        assert_eq!(r.state(), RulesState::Ok, "{row}: after a restart");
    }
    let g = R::new("t65g");
    g.put(&base);
    let s = g.book.status_now(&g.p);
    g.book.acknowledge(&g.p, s.hash.as_deref()).expect("ack");
    g.put(&base);
    assert_eq!(g.state(), RulesState::Ok, "g: a byte-identical rewrite");
}

/// T-P2.4-67 (R7, Q31): acknowledging with a stale hash is refused and changes nothing; acknowledging an `ok` file with its own hash changes nothing; on an unreadable file the coder's reading records the hash and the state stays unreadable (Q31's default was `hashMismatch`).
#[test]
fn t67_acknowledge_refusals() {
    let r = R::new("t67");
    r.put(&format!(
        "v = 1\n\n{}",
        shell(1, "allow", &["npm", "test"], false)
    ));
    let s = r.book.status_now(&r.p);
    assert!(matches!(
        r.book.acknowledge(&r.p, Some(&"0".repeat(64))),
        Err(RulesError::HashMismatch)
    ));
    assert!(!r.side().exists(), "a refusal writes no sidecar");
    r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
    let side = std::fs::read(r.side()).expect("side");
    r.book
        .acknowledge(&r.p, s.hash.as_deref())
        .expect("ack again");
    assert_eq!(r.state(), RulesState::Ok);
    assert_eq!(
        std::fs::read(r.side()).expect("side"),
        side,
        "nothing changes"
    );
    r.put("v = 1\n[[rule\n");
    let u = r.book.status_now(&r.p);
    assert_eq!(u.state, RulesState::Unreadable);
    let acked = r.book.acknowledge(&r.p, r.hash().as_deref());
    assert!(acked.is_ok(), "coder's reading: {acked:?}");
    assert_eq!(r.state(), RulesState::Unreadable, "it stays unreadable");
}

/// T-P2.4-68 (R6, Q29): the sidecar is a whole file read only at start; a running book ignores edits to it; a restart sees a changed file, a deleted or damaged sidecar as no recorded hash, and accepts a file and sidecar changed together (the accepted same-user risk).
#[test]
fn t68_sidecar() {
    let mut r = R::new("t68");
    let base = format!("v = 1\n\n{}", shell(1, "allow", &["npm", "test"], false));
    r.put(&base);
    let s = r.book.status_now(&r.p);
    r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
    let tampered = format!("{base}{}", shell(2, "allow", &["rm"], false));
    r.put(&tampered);
    let forged =
        serde_json::json!({ "v": 1, "hash": sha256_hex(tampered.as_bytes()), "rules": [] });
    std::fs::write(r.side(), forged.to_string()).expect("forge");
    assert_eq!(
        r.state(),
        RulesState::ChangedOutside,
        "b: read only at start"
    );
    r.restart();
    assert_eq!(
        r.state(),
        RulesState::Ok,
        "f: file and sidecar changed together while stopped"
    );

    let rows: [(&str, Option<&str>); 3] = [
        ("c file changed", None),
        ("d sidecar deleted", Some("delete")),
        ("e sidecar damaged", Some("{ not json")),
    ];
    for (row, side) in rows {
        let mut r = R::new("t68r");
        r.put(&base);
        let s = r.book.status_now(&r.p);
        r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
        match side {
            None => r.put(&format!("{base}# x\n")),
            Some("delete") => std::fs::remove_file(r.side()).expect("rm"),
            Some(text) => std::fs::write(r.side(), text).expect("damage"),
        }
        r.restart();
        assert_eq!(r.state(), RulesState::ChangedOutside, "{row}");
    }
}

/// T-P2.4-69 (R5, Q23): an outside change that is also unreadable is unreadable; fixed to new valid content it is changed outside.
#[test]
fn t69_unreadable_wins() {
    let r = R::new("t69");
    let base = format!("v = 1\n\n{}", shell(1, "allow", &["npm", "test"], false));
    r.put(&base);
    let s = r.book.status_now(&r.p);
    r.book.acknowledge(&r.p, s.hash.as_deref()).expect("ack");
    r.put("v = 1\n[[rule]\n");
    assert_eq!(r.book.status_now(&r.p).state, RulesState::Unreadable);
    r.put(&format!("{base}{}", shell(2, "deny", &["cat"], false)));
    assert_eq!(r.state(), RulesState::ChangedOutside);
}
