//! Readings of one service's list that overlap: T-MCP2-57 to 59.

use std::future::poll_fn;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use svapna_mcp::Fault;
use svapna_protocol::ToolServerFaultKind as Kind;
use tokio::task::JoinHandle;

use crate::fs::{Flag, Fs, Step, answer, error, tool_list};
use crate::h::*;
use crate::h1::{pa, service};

/// A refresh in a task of its own.
struct Asker {
    steps: Arc<AtomicUsize>,
    task: JoinHandle<Result<(), Fault>>,
}

impl Asker {
    fn of(w: &World, id: &str) -> Self {
        let (con, id) = (Arc::clone(&w.con), id.to_owned());
        let steps = Arc::new(AtomicUsize::new(0));
        let own = Arc::clone(&steps);
        let task = tokio::spawn(async move {
            let project = pa();
            let mut asking = pin!(con.refresh(&project, &id));
            poll_fn(|cx| {
                own.fetch_add(1, Ordering::SeqCst);
                asking.as_mut().poll(cx)
            })
            .await
        });
        Self { steps, task }
    }

    /// Its first step asks for the entry; after the second it waits for a reading. On a busy PC one step may do both, and then no more comes.
    async fn waits(&self) {
        let (mut last, mut since) = (0, Instant::now());
        until("the asker waits for a reading", LONG, || {
            let steps = self.steps.load(Ordering::SeqCst);
            if steps != last {
                (last, since) = (steps, Instant::now());
            }
            steps >= 2 || (steps == 1 && since.elapsed() > Duration::from_millis(500))
        })
        .await;
    }

    async fn outcome(self) -> Result<(), Fault> {
        self.task.await.expect("the asker's task")
    }
}

/// Holds the list back until `release`, and then gives one tool or an error.
fn held(fs: &Fs, release: &Flag, fails: bool) {
    let release = release.clone();
    fs.on("tools/list", move |seen| {
        let rest = if fails {
            error(seen, 200, -32000, "no list today", &Value::Null)
        } else {
            answer(seen, tool_list(&json!([tool("held")])))
        };
        [vec![Step::Until(release.clone())], rest].concat()
    });
}

async fn asked(fs: &Fs) {
    until("the list was asked for", LONG, || {
        fs.count("tools/list") >= 1
    })
    .await;
}

/// How often FS was connected to, and how often its list was read.
fn readings(fs: &Fs) -> (usize, usize) {
    (fs.count("server/discover"), fs.count("tools/list"))
}

/// T-MCP2-57: svapna's own reading after an add and the refreshes that come meanwhile are one, with one outcome.
#[tokio::test]
async fn t57_readings_that_overlap_are_one() {
    for fails in [false, true] {
        let w = World::new("t57");
        let (fs, release) = (Fs::new(), Flag::default());
        held(&fs, &release, fails);
        let id = w.add(&service("GitHub", &fs.url(), None));
        let con = Arc::clone(&w.con);
        let own = tokio::spawn(async move { con.list_changed().await });
        asked(&fs).await;
        let (one, two) = (Asker::of(&w, &id), Asker::of(&w, &id));
        one.waits().await;
        two.waits().await;
        release.set();
        let (one, two) = (one.outcome().await, two.outcome().await);
        own.await.expect("svapna's own reading");
        assert_eq!(readings(&fs), (1, 1), "fails: {fails}");
        assert_eq!(one, two);
        let kind = one.err().map(|fault| fault.kind());
        assert_eq!(kind, fails.then_some(Kind::ServerSaid));
        assert_eq!(w.failure(&id), kind);
        assert_eq!(w.told(), std::slice::from_ref(&id), "told once");

        fs.as_usual();
        assert_eq!(w.con.refresh(&pa(), &id).await, Ok(()));
        assert_eq!(readings(&fs), (2, 2), "a later one reads again");
        let state = w.state(&id).expect("a state");
        assert_eq!((state.tools, state.failure.is_none()), (3, true));
    }
}

/// T-MCP2-58: a refresh of a changed entry doesn't wait for the reading of the old one.
#[tokio::test]
async fn t58_a_changed_entry_is_read_by_itself() {
    let w = World::new("t58");
    let (old, new, release) = (Fs::new(), Fs::new(), Flag::default());
    held(&old, &release, false);
    let id = w.add(&service("GitHub", &old.url(), None));
    let late = Asker::of(&w, &id);
    asked(&old).await;
    w.edit(&id, &service("GitHub", &new.url(), None));
    assert_eq!(w.con.refresh(&pa(), &id).await, Ok(()));
    assert_eq!(readings(&new), (1, 1));
    assert!(!late.task.is_finished(), "the old one is still held back");
    assert_eq!(w.state(&id).expect("a state").tools, 3);
    release.set();
    let _ = late.outcome().await;
    assert_eq!(w.state(&id).expect("a state").tools, 3, "still the new one");
}

/// T-MCP2-59: when the one who began the reading gives up, the others still get a list, and by one reading.
#[tokio::test]
async fn t59_an_asker_that_gives_up() {
    let w = World::new("t59");
    let (fs, release) = (Fs::new(), Flag::default());
    held(&fs, &release, false);
    let id = w.add(&service("GitHub", &fs.url(), None));
    let first = Asker::of(&w, &id);
    asked(&fs).await;
    let (one, two) = (Asker::of(&w, &id), Asker::of(&w, &id));
    one.waits().await;
    two.waits().await;
    first.task.abort();
    let given_up = first.task.await.expect_err("it gave up");
    assert!(given_up.is_cancelled());
    release.set();
    assert_eq!(one.outcome().await, Ok(()));
    assert_eq!(two.outcome().await, Ok(()));
    assert_eq!(readings(&fs), (1, 1), "the one that was begun goes on");
    assert_eq!(w.con.refresh(&pa(), &id).await, Ok(()));
    assert_eq!(readings(&fs), (2, 2), "a later one reads again");
}
