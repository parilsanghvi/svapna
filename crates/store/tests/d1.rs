//! D1 PR1 tests (T-D1-66), written by the test agent from d1-dream-state-tests.md: the append of several lines, the capped read, the local day and the run id, as another crate uses them.
#![expect(clippy::disallowed_methods, reason = "tests start their own processes")]

use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

use serde_json::{Value, json};
use svapna_store::{
    Clock, JsonlLine, RunId, StoreError, Streamed, SystemClock, Tail, append_lines, read_lines,
    torn_path,
};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const CAP: usize = 256;
const NOW: &str = "2026-12-24T10:00:00Z";
const CHILD: &str = "SVAPNA_D1_WRITES";

fn at(text: &str) -> SystemTime {
    OffsetDateTime::parse(text, &Rfc3339)
        .expect("a time")
        .into()
}

/// A folder gone at the end.
struct Dir(PathBuf);

impl Dir {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let id = std::process::id();
        let dir = std::env::temp_dir().join(format!("svapna-d1-{label}-{id}-{nanos}-{next}"));
        std::fs::create_dir_all(&dir).expect("a folder");
        Self(dir)
    }

    fn file(&self, bytes: impl AsRef<[u8]>) -> Lines {
        let path = self.0.join("ledger.jsonl");
        std::fs::write(&path, bytes).expect("write");
        Lines { path, cap: CAP }
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug)]
enum Failed {
    Store(StoreError),
    Caller,
}

impl From<StoreError> for Failed {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// A file the caller opens itself.
struct Lines {
    path: PathBuf,
    cap: usize,
}

impl Lines {
    fn open(&self) -> File {
        let mut options = OpenOptions::new();
        let file = options.read(true).write(true).open(&self.path);
        file.expect("open")
    }

    /// Appends, and says whether the `.torn` file was asked for.
    fn append(&self, records: &[Value]) -> (Result<u64, Failed>, bool) {
        let asked = Cell::new(false);
        let open_torn = || {
            asked.set(true);
            let mut options = OpenOptions::new();
            let torn = options.append(true).create(true);
            Ok(torn.open(torn_path(&self.path)).expect("the torn file"))
        };
        let (mut file, now) = (self.open(), at(NOW));
        let got = append_lines(&mut file, &self.path, open_torn, records, self.cap, now);
        (got, asked.get())
    }

    fn text(&self) -> String {
        std::fs::read_to_string(&self.path).expect("read")
    }

    fn torn(&self) -> Option<String> {
        std::fs::read_to_string(torn_path(&self.path)).ok()
    }

    /// Fails unless the append works, cuts exactly `cut`, and leaves `kept` and then the records.
    fn assert_appends(&self, what: &str, records: &[Value], kept: &str, cut: Option<&str>) {
        let (got, asked) = self.append(records);
        let want = kept.to_owned() + &written(records);
        let len = got.unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!(self.text(), want, "{what}");
        assert_eq!(len, want.len() as u64, "{what}");
        assert_eq!(asked, cut.is_some(), "{what}: the torn file");
        let end = |cut: &str| if cut.ends_with('\n') { "" } else { "\n" };
        let torn = cut.map(|cut| format!("torn at 2026-12-24T10:00:00.000Z\n{cut}{}", end(cut)));
        assert_eq!(self.torn(), torn, "{what}");
    }

    /// Fails unless the append is refused and nothing changed.
    fn assert_refuses(&self, what: &str, records: &[Value]) -> StoreError {
        let before = self.text();
        let (got, asked) = self.append(records);
        assert!(!asked, "{what}: the torn file");
        assert_eq!((self.text(), self.torn()), (before, None), "{what}");
        match got {
            Err(Failed::Store(error)) => error,
            other => panic!("{what}: {other:?}"),
        }
    }
}

fn written(records: &[Value]) -> String {
    let line = |record: &Value| [record.to_string(), "\n".to_owned()];
    records.iter().flat_map(line).collect()
}

fn records(count: usize) -> Vec<Value> {
    (1..=count).map(|n| json!({ "v": 1, "n": n })).collect()
}

/// A record whose line is this long without its line end.
fn long(len: usize) -> Value {
    let empty = json!({ "v": 1, "x": "" }).to_string().len();
    json!({ "v": 1, "x": "x".repeat(len - empty) })
}

const ONE: &str = "{\"v\":1,\"a\":1}\n";
const TORN: &str = "{\"v\":1,\"a\":";

#[test]
fn t66_a_batch_after_a_whole_end() {
    let dir = Dir::new("whole");
    let crlf = "{\"v\":1}\r\n";
    let rows = [
        ("an empty file", String::new()),
        ("one line", ONE.to_owned()),
        ("a CRLF line", crlf.to_owned()),
        ("a last line at the cap", written(&[long(CAP)])),
        ("many lines", ONE.repeat(500)),
        ("a bad line further up", format!("{ONE}not json\n{ONE}")),
        ("a newer line further up", format!("{{\"v\":2}}\n{ONE}")),
    ];
    for (what, before) in rows {
        let file = dir.file(&before);
        file.assert_appends(what, &records(3), &before, None);
        let after = file.text();
        file.assert_appends(what, &records(1), &after, None);
        let (got, asked) = file.append(&[]);
        assert_eq!(
            (got.expect("nothing"), asked),
            (file.text().len() as u64, false)
        );
    }
    let file = dir.file(ONE.trim_end());
    file.assert_appends("no line end", &records(3), ONE, None);
}

#[test]
fn t66_a_torn_tail_is_cut() {
    let rows = [
        ("half a record", TORN.to_owned()),
        ("half a record with a line end", format!("{TORN}\n")),
        ("half a record, then blank lines", format!("{TORN}\n \n\n")),
        ("not an object", "7\n".to_owned()),
        ("zeros", "\0".repeat(40)),
    ];
    for (what, tail) in &rows {
        for kept in ["", ONE, &ONE.repeat(300)] {
            let dir = Dir::new("torn");
            let file = dir.file(format!("{kept}{tail}"));
            file.assert_appends(what, &records(3), kept, Some(tail));
        }
    }
    let dir = Dir::new("torn-twice");
    let file = dir.file(format!("{ONE}{TORN}"));
    std::fs::write(torn_path(&file.path), "kept\n").expect("an older cut");
    file.append(&records(1)).0.expect("the append");
    let torn = file.torn().expect("the torn file");
    assert_eq!(
        torn,
        format!("kept\ntorn at 2026-12-24T10:00:00.000Z\n{TORN}\n")
    );
}

#[test]
fn t66_only_the_end_is_checked_when_a_tail_is_cut() {
    for bad in ["not json\n", "{\"v\":2}\n", "{\"a\":1}\n"] {
        let dir = Dir::new("bad-middle");
        let kept = format!("{ONE}{bad}{ONE}");
        let file = dir.file(format!("{kept}{TORN}"));
        file.assert_appends(bad, &records(3), &kept, Some(TORN));
    }
}

#[test]
fn t66_an_end_that_is_no_torn_record() {
    let dir = Dir::new("bad-end");
    let file = dir.file(format!("{ONE}{{\"v\":2}}\n"));
    let error = file.assert_refuses("a newer last line", &records(1));
    assert!(matches!(error, StoreError::NewerFormat { version: 2, .. }));
    let file = dir.file(format!("{ONE}{{\"a\":1}}\n"));
    let error = file.assert_refuses("a last line with no version", &records(1));
    assert!(
        matches!(error, StoreError::CorruptLine { line: 2, .. }),
        "{error:?}"
    );
    let file = dir.file(format!("{ONE}{}", "x".repeat(CAP + 1)));
    let error = file.assert_refuses("an end over the cap", &records(1));
    assert!(matches!(error, StoreError::LineTooLong { .. }), "{error:?}");
}

#[test]
fn t66_nothing_is_written_when_one_record_is_too_long() {
    let dir = Dir::new("long");
    dir.file(ONE)
        .assert_appends("at the cap", &[long(CAP)], ONE, None);
    for before in [ONE.to_owned(), format!("{ONE}{TORN}")] {
        let file = dir.file(&before);
        let batch = [long(30), long(CAP), long(CAP + 1), long(30)];
        match file.assert_refuses("over the cap", &batch) {
            StoreError::LineTooLong { file: at, line } => {
                assert_eq!((at, line), (file.path.clone(), 3));
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn t66_the_callers_torn_file_fails() {
    let dir = Dir::new("no-torn");
    let before = format!("{ONE}{TORN}");
    let file = dir.file(&before);
    let (mut open, now) = (file.open(), at(NOW));
    let refuse = || Err(Failed::Caller);
    let got = append_lines(&mut open, &file.path, refuse, &records(1), CAP, now);
    assert!(matches!(got, Err(Failed::Caller)), "{got:?}");
    assert_eq!(file.text(), before);
    let read_only = || Ok::<_, Failed>(File::open(&file.path).expect("open"));
    let got = append_lines(&mut open, &file.path, read_only, &records(1), CAP, now);
    match got {
        Err(Failed::Store(StoreError::Io { file: at, .. })) => {
            assert_eq!(at, torn_path(&file.path));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(file.text(), before, "nothing is cut before it is kept");
}

/// How many write calls this process has made.
fn writes() -> u64 {
    let id = std::process::id();
    let ask =
        format!("(Get-CimInstance Win32_Process -Filter 'ProcessId={id}').WriteOperationCount");
    let mut shell = Command::new("powershell");
    let out = shell
        .args(["-NoProfile", "-NonInteractive", "-Command", &ask])
        .output();
    let out = String::from_utf8(out.expect("powershell").stdout).expect("text");
    out.trim()
        .parse()
        .unwrap_or_else(|_| panic!("a count, not {out:?}"))
}

#[test]
fn t66_one_write_a_batch() {
    if std::env::var_os(CHILD).is_none() {
        let mut child = Command::new(std::env::current_exe().expect("this program"));
        child.args(["--exact", "t66_one_write_a_batch", "--nocapture"]);
        let out = child.env(CHILD, "1").output().expect("the child");
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
        return;
    }
    let dir = Dir::new("writes");
    let file = dir.file(ONE);
    let mut open = file.open();
    let no_torn = || -> Result<File, StoreError> { panic!("nothing is torn") };
    let first = writes();
    let second = writes();
    append_lines(&mut open, &file.path, no_torn, &records(3), CAP, at(NOW)).expect("append");
    let third = writes();
    assert_eq!(third - second, second - first + 1);
}

/// [S]: no seam shows a flush.
#[test]
fn t66_one_flush_after_the_write() {
    let source = include_str!("../src/jsonl.rs");
    let start = source.find("pub fn append_lines").expect("the append");
    let body = &source[start..];
    let body = &body[..body.find("\n}").expect("its end")];
    let calls = |call: &str| body.matches(call).count();
    assert_eq!((calls("file.write_all("), calls("file.sync_all(")), (1, 1));
    assert!(body.find("file.write_all(") < body.find("file.sync_all("));
}

fn read(bytes: &[u8]) -> (Result<Streamed, StoreError>, Vec<JsonlLine>) {
    let mut lines = Vec::new();
    let got = read_lines(bytes, Path::new("ledger.jsonl"), CAP, |line| {
        lines.push(line);
    });
    (got, lines)
}

#[test]
fn t66_reading_at_and_over_the_cap() {
    let (at_cap, over) = (long(CAP).to_string(), long(CAP + 1).to_string());
    for end in ["\n", "\r\n", ""] {
        let text = format!("{ONE}\n{at_cap}{end}");
        let (got, lines) = read(text.as_bytes());
        let tail = if end.is_empty() {
            Tail::MissingNewline
        } else {
            Tail::Clean
        };
        let len = text.len() as u64;
        assert_eq!(got.expect("at the cap"), Streamed { tail, len });
        let ends: Vec<_> = lines.iter().map(|line| (line.number, line.end)).collect();
        assert_eq!(ends, [(1, ONE.len() as u64), (3, len)]);
        assert_eq!(Value::from(lines[1].record.clone()), long(CAP));

        for after in ["", ONE] {
            let (got, lines) = read(format!("{ONE}{over}{end}{after}").as_bytes());
            assert!(
                matches!(got, Err(StoreError::LineTooLong { line: 2, .. })),
                "{end:?}: {got:?}"
            );
            assert_eq!(lines.len(), 1, "the line before it was given");
        }
    }
}

#[test]
fn t66_reading_what_is_damaged() {
    let (got, lines) = read(format!("{ONE}{TORN}").as_bytes());
    let good_len = ONE.len();
    assert_eq!(got.expect("a torn tail").tail, Tail::Torn { good_len });
    assert_eq!(lines.len(), 1);
    let (got, _) = read(format!("{ONE}{TORN}\n{ONE}").as_bytes());
    assert!(matches!(got, Err(StoreError::CorruptLine { line: 2, .. })));
    let (got, _) = read(format!("{ONE}{{\"v\":2}}\n").as_bytes());
    assert!(matches!(
        got,
        Err(StoreError::NewerFormat { version: 2, .. })
    ));
    let (got, lines) = read(b"");
    assert_eq!((got.expect("empty").len, lines.len()), (0, 0));
}

#[test]
fn t66_reading_from_where_the_file_stands() {
    let dir = Dir::new("middle");
    let file = dir.file(written(&records(4)));
    let (got, lines) = read(file.text().as_bytes());
    got.expect("the whole file");
    let mut open = file.open();
    open.seek(SeekFrom::Start(lines[1].end)).expect("seek");
    let mut rest = Vec::new();
    let got = read_lines(&open, &file.path, CAP, |line| rest.push(line)).expect("the rest");
    assert_eq!(got.len, file.text().len() as u64 - lines[1].end);
    let rest: Vec<_> = rest.iter().map(|l| (l.number, &l.record["n"])).collect();
    assert_eq!(rest, [(1, &json!(3)), (2, &json!(4))]);
}

/// Never ends its first line, and counts what is taken.
struct Endless(Rc<Cell<usize>>);

impl Read for Endless {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        let taken = self.0.get() + to.len();
        assert!(taken < 64 * 1024 * 1024, "the read has no end");
        self.0.set(taken);
        to.fill(b'x');
        Ok(to.len())
    }
}

#[test]
fn t66_a_line_without_an_end_is_not_held() {
    for cap in [CAP, 256 * 1024] {
        let taken = Rc::new(Cell::new(0));
        let endless = Endless(Rc::clone(&taken));
        let got = read_lines(endless, Path::new("x"), cap, |line| panic!("{line:?}"));
        assert!(matches!(got, Err(StoreError::LineTooLong { line: 1, .. })));
        let most = cap + 128 * 1024;
        assert!(
            taken.get() <= most,
            "{} bytes for a cap of {cap}",
            taken.get()
        );
    }
}

/// A clock in a place, by its offset at each time.
struct Place(fn(SystemTime) -> i32);

impl Clock for Place {
    fn now(&self) -> SystemTime {
        at(NOW)
    }

    fn local_offset_seconds(&self, at: SystemTime) -> i32 {
        (self.0)(at)
    }
}

/// A place, and the local day of some times there.
type DayRow = (&'static str, Place, &'static [(&'static str, &'static str)]);

fn berlin(time: SystemTime) -> i32 {
    let summer = at("2026-03-29T01:00:00Z")..at("2026-10-25T01:00:00Z");
    if summer.contains(&time) { 7200 } else { 3600 }
}

#[test]
fn t66_the_local_day() {
    let rows: [DayRow; 4] = [
        (
            "+05:30",
            Place(|_| 19_800),
            &[
                ("2026-12-23T18:29:59.999Z", "2026-12-23"),
                ("2026-12-23T18:30:00Z", "2026-12-24"),
            ],
        ),
        (
            "-08:00",
            Place(|_| -28_800),
            &[
                ("2027-01-01T07:59:59.999Z", "2026-12-31"),
                ("2027-01-01T08:00:00Z", "2027-01-01"),
            ],
        ),
        (
            "Europe/Berlin",
            Place(berlin),
            &[
                ("2026-03-28T22:59:59Z", "2026-03-28"),
                ("2026-03-28T23:00:00Z", "2026-03-29"),
                ("2026-03-29T21:59:59Z", "2026-03-29"),
                ("2026-03-29T22:00:00Z", "2026-03-30"),
                ("2026-10-24T21:59:59Z", "2026-10-24"),
                ("2026-10-24T22:00:00Z", "2026-10-25"),
                ("2026-10-25T22:00:00Z", "2026-10-25"),
                ("2026-10-25T22:59:59Z", "2026-10-25"),
                ("2026-10-25T23:00:00Z", "2026-10-26"),
            ],
        ),
        (
            "an offset out of range counts as UTC",
            Place(|_| i32::MAX),
            &[
                ("2026-12-23T23:59:59Z", "2026-12-23"),
                ("2026-12-24T00:00:00Z", "2026-12-24"),
            ],
        ),
    ];
    for (what, place, days) in rows {
        for (time, day) in days {
            assert_eq!(place.local_day(at(time)), *day, "{what}: {time}");
        }
    }
    let now = SystemClock.now();
    let offset = i64::from(SystemClock.local_offset_seconds(now));
    let here = OffsetDateTime::from(now) + time::Duration::seconds(offset);
    assert_eq!(SystemClock.local_day(now), here.date().to_string());
}

#[test]
fn t66_run_ids() {
    let now = at(NOW);
    let mut made: Vec<String> = Vec::new();
    for n in 0..50 {
        let id = RunId::generate(now + Duration::from_millis(n)).expect("random bytes");
        assert_eq!(RunId::parse(id.as_str()).expect("its own id"), id);
        made.push(id.as_str().to_owned());
    }
    assert!(made.is_sorted(), "a later id sorts later");
    let good = "019b4a5c-7e00-7a31-8f0e-2d4c6b8a9e01";
    assert_eq!(RunId::parse(good).expect("a run id").as_str(), good);
    for variant in ["9", "a", "b"] {
        RunId::parse(&good.replace("-8f0e", &format!("-{variant}f0e"))).expect("a run id");
    }
    let bad = [
        String::new(),
        good.to_uppercase(),
        good.replace("-7a31", "-4a31"),
        good.replace("-8f0e", "-cf0e"),
        good.replace('-', ""),
        format!("{{{good}}}"),
        format!("{good}\n"),
        good.replace("019b", "../b"),
    ];
    for text in &bad {
        assert!(RunId::parse(text).is_err(), "{text:?}");
    }
    let error = RunId::parse("x").expect_err("no id");
    assert!(error.to_string().contains("run id"), "{error}");
}
