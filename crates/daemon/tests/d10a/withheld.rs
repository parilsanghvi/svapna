//! What goes although its text holds a secret: T-433-01 to 09 of i426-repairs-tests.md.

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::Change;
use svapna_memory::{DeleteReason, NodeFile, Timestamp, Tombstone, WITHHELD};

use crate::build::{conflicts, full, opens};
use crate::cast::*;
use crate::chat::{cleaned, delete, deleted, keep_benched, keep_live};
use crate::home::{CH1, CH2};
use crate::n::*;
use crate::nodes::PA;
use crate::w::Dd;
use crate::x::*;

/// What becomes a secret only after memory holds it.
pub const VAL: &str = "TESTONLY-key-WsLpQnAzXkEdCjRfViTgBhYuNmOxJw";
const TICKED: &str = "mraa0001";

/// A secret whatever keys svapna has, put together here so that no source file holds one.
fn private_key() -> String {
    format!("-----BEGIN {} KEY-----", "PRIVATE")
}

fn convention_with(title: &str, body: &str, said: &[Said]) -> NodeFile {
    NodeFile {
        body: format!("{body}\n"),
        ..convention(title, said)
    }
}

/// What a tombstone withholds of its memory's texts.
#[derive(Clone, Copy)]
enum Without {
    Nothing,
    Title,
    Summary,
}

/// VAL is the key of a tool server from now on; the server's id.
pub async fn learns(dd: &mut Dd) -> String {
    let setup = json!({
        "kind": "service", "address": "https://localhost:1/mcp", "addressSecret": false,
        "header": "Authorization", "key": { "value": VAL },
    });
    let server = json!({ "name": "Tickets", "allProjects": false, "setup": setup });
    let params = json!({ "projectId": PA, "server": server });
    let added = ok(&mut dd.a, "toolServers.add", params).await;
    added["serverId"].as_str().expect("an id").to_owned()
}

impl Story {
    /// VAL is the key of a tool server from now on; the server's id.
    async fn learns(&mut self) -> String {
        learns(&mut self.dd).await
    }

    #[track_caller]
    fn tombstone(&self, node: &str) -> Tombstone {
        let text = self.text(&stone(node));
        let text = text.unwrap_or_else(|| panic!("no tombstone of {node}"));
        Tombstone::parse(&full(&stone(node)), text.as_bytes()).expect("a tombstone")
    }

    /// Fails unless the tombstone is the memory's own but for what it withholds.
    #[track_caller]
    fn is_buried(&self, node: &str, was: &NodeFile, why: DeleteReason, without: Without) {
        let is = self.tombstone(node);
        let deleted: Timestamp = is.deleted.clone();
        let mut want = Tombstone::because(was, deleted, vec![why]);
        match without {
            Without::Nothing => {}
            Without::Title => WITHHELD.clone_into(&mut want.title),
            Without::Summary => {
                let told = want.told.as_mut().expect("a summary");
                WITHHELD.clone_into(&mut told.0);
            }
        }
        assert_eq!(is, want, "{node}");
        assert!(self.text(&live(node)).is_none(), "{node}");
        assert!(self.text(&bench(node)).is_none(), "{node}");
    }

    /// The commits that say they clean up after this chat.
    fn cleanings(&self, chat: &str) -> usize {
        let args = ["log", "--format=%B", "refs/heads/live"];
        let all = self.dd.lab().hg(&args);
        all.matches(&format!("Svapna-Chat-Deleted: {chat}")).count()
    }

    async fn rejects(&mut self, node: &str, orphans: Option<Value>) {
        let mut params = json!({ "id": node, "base": self.live() });
        if let Some(orphans) = orphans {
            params["orphans"] = orphans;
        }
        ok(&mut self.dd.a, "dream.reject", params).await;
    }
}

/// T-433-01: every memory the chat takes along goes in one commit, and no tombstone holds the secret.
#[tokio::test(flavor = "multi_thread")]
async fn t433_01_what_is_buried() {
    assert_eq!(WITHHELD, "Text not kept: it held a secret");
    let mut setup = Setup::base();
    let said = |n: u64| vec![typed(CH1, n, "go on")];
    let text = format!("Log in with {VAL}");
    let marked = format!("Starts with {}", private_key());
    let benched = [
        ("mrbb0001", convention(&text, &said(3)), Without::Title),
        (
            "mrcc0001",
            convention("A clean one", &said(4)),
            Without::Nothing,
        ),
        ("mrdd0001", convention(&marked, &said(5)), Without::Title),
        (
            "mree0001",
            convention_with("Only in the body", &text, &said(6)),
            Without::Nothing,
        ),
    ];
    for ((node, file, _), n) in benched.iter().zip(3..) {
        keep_benched(&mut setup, node, file.clone(), &said(n));
    }
    keep_live(&mut setup, TICKED, &format!("Live: {VAL}"), &said(2));
    let mut s = setup.on("t433-01", "26 08:00").await;
    s.learns().await;
    let was: Vec<NodeFile> = benched.iter().map(|one| s.node(one.0)).collect();
    let (ticked, commits) = (s.node(TICKED), s.commits());
    delete(&mut s.dd, CH1, &[TICKED], &[]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.commits(), commits + 1, "one commit for all of it");
    assert_eq!(s.cleanings(CH1), 1);
    for ((node, _, without), was) in benched.iter().zip(&was) {
        s.is_buried(node, was, DeleteReason::Dropped, *without);
    }
    s.is_buried(TICKED, &ticked, DeleteReason::UserDeleted, Without::Title);
    for gone in [VAL, &private_key()] {
        assert_eq!(s.found(gone), [""; 0]);
    }
    let sent = format!("{:?}", s.dd.a.got());
    assert!(!sent.contains(VAL), "in an answer or an event");
    assert_eq!(s.dd.now().await, "started", "nothing waits");
    s.dd.settle().await;
    s.dd.stop().await;
}

/// A memory on the bench, what it rests on, and whether it stays without CH1.
type OnTrial = (&'static str, NodeFile, [Said; 2], bool);

/// Memories on the bench that both chats support, VAL in some of them.
fn on_trial() -> (Setup, [OnTrial; 6]) {
    let text = format!("Log in with {VAL}");
    let (one, two) = (typed(CH1, 2, "go on"), typed(CH2, 5, "go on"));
    let both = [one.clone(), two.clone()];
    let in_summary = NodeFile {
        summary: text.clone(),
        ..convention("In the summary", &both)
    };
    let kept_words = [one, typed(CH2, 6, &text)];
    let gone_words = [typed(CH1, 3, &text), two];
    let in_body = convention_with("In the body", &text, &both);
    let in_kept = convention("In the other chat's words", &kept_words);
    let in_gone = convention("In this chat's words", &gone_words);
    let clean = convention("Clean", &both);
    let accepted = convention_with("Accepted", &text, &both);
    let rows = [
        ("mrbb0001", in_body, both.clone(), false),
        ("mrcc0001", in_summary, both.clone(), false),
        ("mrdd0001", in_kept, kept_words, false),
        ("mree0001", in_gone, gone_words, true),
        ("mrff0001", clean, both.clone(), true),
        ("mrgg0001", accepted, both, false),
    ];
    let mut setup = Setup::base();
    for (node, file, said, _) in &rows {
        keep_benched(&mut setup, node, file.clone(), said);
    }
    setup.changes.push(Change::Event {
        key: "accepted:mrgg0001".to_owned(),
        event: svapna_dream::Event::Accepted {
            node: crate::nodes::id("mrgg0001"),
        },
    });
    (setup, rows)
}

/// T-433-09: the question before the delete counts those that go because of what they hold, and as many go.
#[tokio::test(flavor = "multi_thread")]
async fn t433_09_the_question_counts_them() {
    let (setup, rows) = on_trial();
    let mut s = setup.on("t433-09", "26 08:00").await;
    let params = json!({ "chatId": CH1 });
    let before = ok(&mut s.dd.a, "chat.deletePreview", params.clone()).await;
    assert_eq!(before["goes"]["benched"], 0, "no secret yet: {before}");
    s.learns().await;
    s.how.locked.store(true, Ordering::SeqCst);
    let shown = ok(&mut s.dd.a, "chat.deletePreview", params.clone()).await;
    assert_eq!(shown["goes"], before["goes"], "no list: {shown}");
    s.how.locked.store(false, Ordering::SeqCst);
    let shown = ok(&mut s.dd.a, "chat.deletePreview", params).await;
    let mut goes = before["goes"].clone();
    goes["benched"] = json!(4);
    assert_eq!(shown["goes"], goes, "{shown}");
    let stays = shown["stays"].as_array().expect("stays");
    assert!(stays.contains(&json!("tombstones")), "{shown}");
    assert!(!shown.to_string().contains(VAL), "{shown}");
    delete(&mut s.dd, CH1, &[], &[]).await;
    cleaned(&s.dd, CH1).await;
    let gone = rows.iter().filter(|row| s.text(&bench(row.0)).is_none());
    assert_eq!(gone.count(), 4, "as many as it said");
    s.dd.stop().await;
}

/// T-433-02: one on the bench that would stay goes too when the rest of it holds a secret, and its claim stands on its own again; one that only had it in the deleted chat's words stays.
#[tokio::test(flavor = "multi_thread")]
async fn t433_02_on_trial() {
    let (setup, rows) = on_trial();
    let mut s = setup.on("t433-02", "26 08:00").await;
    s.learns().await;
    let was: Vec<NodeFile> = rows.iter().map(|row| s.node(row.0)).collect();
    let commits = s.commits();
    delete(&mut s.dd, CH1, &[], &[]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.commits(), commits + 1);
    let claims = s.items("candidates");
    for ((node, _, said, stays), was) in rows.iter().zip(was) {
        if *stays {
            let file = s.files().node(&bench(node));
            assert_eq!(file.evidence, [said[1].evidence()], "{node}");
            let (updated, evidence) = (file.updated.clone(), file.evidence.clone());
            let want = NodeFile {
                updated,
                evidence,
                ..was
            };
            assert_eq!(file, want, "{node}: nothing else changes");
            assert!(claims.contains_key(*node), "{node}");
        } else {
            s.is_buried(node, &was, DeleteReason::Dropped, Without::Nothing);
            assert!(!claims.contains_key(*node), "{node}: its record");
        }
    }
    let again = claims
        .values()
        .filter(|claim| claim["claim"] == "What is benched." && claim["state"] == "open");
    let again: Vec<&Value> = again.collect();
    assert_eq!(again.len(), 4, "each claim is one again: {claims:?}");
    for claim in again {
        let text = claim.to_string();
        assert!(text.contains(CH2) && !text.contains(CH1), "{text}");
    }
    assert_eq!(s.dd.now().await, "started");
    s.dd.settle().await;
    s.dd.stop().await;
}

/// T-433-03: a memory that holds the secret and only loses or gets a link stays, with every other byte as it was.
#[tokio::test(flavor = "multi_thread")]
async fn t433_03_only_a_link_goes() {
    let child = "mrnn0001";
    let mut setup = Setup::base();
    let words = [typed(CH1, 2, "go on")];
    keep_live(&mut setup, TICKED, "Ticked", &words);
    let own = typed(CH2, 5, "MARK-K1 prefix the branch");
    let under = convention("Its child", std::slice::from_ref(&own));
    setup.files.add(&live(child), under);
    setup.changes.push(own.line(child));
    setup.files.join(&live(TICKED), opens([child]));
    setup.files.edit(&live(IDX), |node| {
        node.summary = format!("Log in with {VAL}");
    });
    setup.files.edit(&live(OWN), |node| {
        node.body = format!("Log in with {VAL}\n");
        node.links.extend(conflicts([TICKED]));
    });
    let mut s = setup.on("t433-03", "26 08:00").await;
    s.learns().await;
    let was = [IDX, OWN].map(|node| s.node(node));
    delete(&mut s.dd, CH1, &[TICKED], &[]).await;
    cleaned(&s.dd, CH1).await;
    assert_eq!(s.reason(TICKED), "reason = [\"userDeleted\"]");
    for was in was {
        let now = s.node(was.id.as_str());
        let leads = |node: &NodeFile, to: &str| node.links.iter().any(|one| one.to.as_str() == to);
        assert!(leads(&was, TICKED) && !leads(&now, TICKED), "{}", was.id);
        let (links, updated) = (now.links.clone(), now.updated.clone());
        let want = NodeFile {
            links,
            updated,
            ..was
        };
        assert_eq!(now, want, "only the links");
    }
    assert!(s.text(&live(child)).is_some(), "the child has a place");
    assert_eq!(s.dd.now().await, "started");
    s.dd.settle().await;
    s.dd.stop().await;
}

/// A memory on the bench and a ticked one, both of CH1 and with a private key in the title.
fn stuck() -> Setup {
    let mut setup = Setup::base();
    let key = private_key();
    let on_trial = [typed(CH1, 3, "go on")];
    let file = convention(&format!("On trial {key}"), &on_trial);
    keep_benched(&mut setup, "mrbb0001", file, &on_trial);
    let title = format!("Ticked {key}");
    keep_live(&mut setup, TICKED, &title, &[typed(CH1, 2, "go on")]);
    setup
}

#[track_caller]
fn is_unstuck(s: &Story, row: &str) {
    for (node, why) in [("mrbb0001", "dropped"), (TICKED, "userDeleted")] {
        assert_eq!(s.tombstone(node).title, WITHHELD, "{row}: {node}");
        assert_eq!(s.reason(node), format!("reason = [\"{why}\"]"), "{row}");
    }
    assert_eq!(s.cleanings(CH1), 1, "{row}: one commit");
}

/// T-433-04, and 05 b: a cleaning that waited since before the start goes through, and so does the one behind it.
#[tokio::test(flavor = "multi_thread")]
async fn t433_04_stuck_since_before_the_start() {
    let mut s = stuck().on("t433-04", "26 08:00").await;
    let held = s.held().await;
    delete(&mut s.dd, CH1, &[TICKED], &[]).await;
    delete(&mut s.dd, CH2, &[], &[]).await;
    s.dd.settle().await;
    let mut s = s.restart().await;
    for chat in [CH1, CH2] {
        assert!(!deleted(s.dd.home(), chat)["purge"].is_null(), "{chat}");
    }
    assert_eq!(s.dd.now().await, "purgeWaiting");
    assert!(s.text(&live(TICKED)).is_some());
    s.dd.accept(held).await;
    cleaned(&s.dd, CH1).await;
    cleaned(&s.dd, CH2).await;
    is_unstuck(&s, "after the start");
    assert_eq!(s.cleanings(CH2), 1);
    assert_eq!(s.dd.now().await, "started");
    s.dd.settle().await;
    s.dd.stop().await;
}

/// T-433-04: a cut at each step of memory's write ends the same, with one commit.
#[tokio::test(flavor = "multi_thread")]
async fn t433_04_cut_anywhere() {
    let ready = stuck().on("t433-04c", "26 08:00").await;
    for point in [
        "memory CommitBuilt",
        "memory PendingRecorded",
        "memory RefMoved",
        "memory LastRecorded",
    ] {
        let mut s = ready.twin().await;
        let gate = s.dd.seam.gate(point);
        delete(&mut s.dd, CH1, &[TICKED], &[]).await;
        gate.wait();
        let image = s.dd.image();
        gate.open();
        cleaned(&s.dd, CH1).await;
        let s = s.starts_on(image).await;
        cleaned(&s.dd, CH1).await;
        is_unstuck(&s, point);
        s.dd.stop().await;
    }
    ready.dd.stop().await;
}

/// T-433-05 a: while the secrets can't be listed nothing is written, and it goes through afterwards.
#[tokio::test(flavor = "multi_thread")]
async fn t433_05_no_list() {
    let mut s = stuck().on("t433-05", "26 08:00").await;
    let commits = s.commits();
    s.how.locked.store(true, Ordering::SeqCst);
    delete(&mut s.dd, CH1, &[TICKED], &[]).await;
    s.dd.settle().await;
    s.dd.fc.advance(Duration::from_mins(11));
    s.dd.settle().await;
    assert!(!deleted(s.dd.home(), CH1)["purge"].is_null(), "it waits");
    assert_eq!(s.commits(), commits);
    assert!(s.text(&live(TICKED)).is_some() && s.text(&bench("mrbb0001")).is_some());
    s.how.locked.store(false, Ordering::SeqCst);
    s.dd.fc.advance(Duration::from_mins(31));
    cleaned(&s.dd, CH1).await;
    is_unstuck(&s, "once it can be read");
    s.dd.stop().await;
}

/// T-433-06 and 08 c: "This is wrong" takes a memory away whatever its text holds; its tombstone isn't brought back while the text is a secret.
#[tokio::test(flavor = "multi_thread")]
async fn t433_06_rejected() {
    let text = format!("Log in with {VAL}");
    let mut setup = Setup::base();
    let files = &mut setup.files;
    files.edit(&live(TESTS), |node| node.title = format!("Title {VAL}"));
    files.edit(&live(ROOTP), |node| node.summary.clone_from(&text));
    files.edit(&live(PTR), |node| node.body = format!("{text}\n"));
    files.edit(&live(KID), |node| node.title = format!("Child {VAL}"));
    let said = [typed(CH2, 9, "go on")];
    let file = convention(&format!("On trial {VAL}"), &said);
    keep_benched(&mut setup, "mrbb0001", file, &said);
    let mut s = setup.on("t433-06", "26 08:00").await;
    let server = s.learns().await;
    let all = [TESTS, ROOTP, PTR, KID, FADE, "mrbb0001"];
    let [tests, rootp, ptr, kid, fade, on_trial] = all.map(|node| s.node(node));
    let commits = s.commits();
    for node in [TESTS, ROOTP, PTR, "mrbb0001"] {
        s.rejects(node, None).await;
    }
    let both = json!({ "kind": "delete", "count": 1 });
    s.rejects(FADE, Some(both)).await;
    assert_eq!(s.commits(), commits + 5, "one commit each");
    let why = DeleteReason::UserRejected;
    s.is_buried(TESTS, &tests, why, Without::Title);
    s.is_buried(ROOTP, &rootp, why, Without::Summary);
    s.is_buried(PTR, &ptr, why, Without::Nothing);
    s.is_buried("mrbb0001", &on_trial, why, Without::Title);
    s.is_buried(FADE, &fade, why, Without::Nothing);
    s.is_buried(KID, &kid, DeleteReason::UserDeleted, Without::Title);
    assert_eq!(s.found(VAL), [""; 0]);

    let shown = result(s.memory("restorePreview", TESTS, json!({})).await);
    let more = json!({ "from": shown["from"], "draft": shown["draft"], "parent": "root" });
    let r = s.memory("restore", TESTS, more).await;
    let data = &r["error"]["data"];
    assert_eq!(data["reason"], "checkFailed", "{r}");
    assert_eq!(data["problems"][0]["code"], "secret", "{r}");
    let gone = json!({ "serverId": server });
    ok(&mut s.dd.a, "toolServers.remove", gone).await;
    let mut s = s.restart().await;
    s.restore(TESTS, "root").await;
    assert_eq!(s.node(TESTS).title, tests.title, "with its old text");
    s.dd.stop().await;
}

/// T-433-07: the undo takes away what the night made although it holds a secret, and brings nothing back that does.
#[tokio::test(flavor = "multi_thread")]
async fn t433_07_undo() {
    let text = format!("Log in with {VAL}");
    let mut setup = Setup::base();
    let file = NodeFile {
        title: format!("Title {VAL}"),
        ..setup.files.node(&bench(NEW))
    };
    setup.files.add(&bench(NEW), file);
    let hash = approved(NEW, &setup.files.node(&bench(NEW)));
    let is_old = |change: &Change| matches!(change, Change::Event { key, .. } if *key == format!("approved:{NEW}"));
    setup.changes.retain(|change| !is_old(change));
    setup.changes.push(hash);
    setup
        .files
        .edit(&live(FADE), |node| node.body = format!("{text}\n"));
    let mut s = setup.on("t433-07", "25 21:45").await;
    s.plan(25, |deal| {
        deal.promote("PA/pnpm0001", &new_record());
        let file = NodeFile {
            summary: text.clone(),
            ..wait_file()
        };
        deal.bench("PA/cmmt0001", file, &wait_record(), &[wait_said()], 3);
        deal.delete("PA/fade0001", DeleteReason::Faded);
    });
    s.night(25).await;
    s.dd.to("26 08:00").await;
    let (new, wait) = (s.node(NEW), s.node(WAIT));
    let faded = s.text(&stone(FADE));
    s.learns().await;
    let shown = s.preview().await;
    let mut goes = ids(&shown["goes"]);
    goes.sort_unstable();
    assert_eq!(goes, [WAIT, NEW], "{shown}");
    assert_eq!(shown["back"], json!([]), "{shown}");
    let stays = shown["stays"].as_array().expect("stays");
    let stays = stays.iter().find(|one| one["id"] == FADE).expect("FADE");
    assert_eq!(stays["why"], "secret", "{shown}");
    assert!(!shown.to_string().contains(VAL), "the preview");

    let params = json!({ "run": shown["run"], "base": shown["base"] });
    let before = s.snap();
    s.how.locked.store(true, Ordering::SeqCst);
    let r = s.dd.a.call("dream.undo", params).await;
    assert_eq!(r["error"]["data"]["reason"], "secretsUnavailable", "{r}");
    assert_eq!(s.snap(), before, "nothing written");
    s.how.locked.store(false, Ordering::SeqCst);

    s.undo().await;
    s.is_buried(NEW, &new, DeleteReason::Undone, Without::Title);
    s.is_buried(WAIT, &wait, DeleteReason::Undone, Without::Summary);
    assert_eq!(s.text(&stone(FADE)), faded, "it stays deleted");
    let mut left = s.found(VAL);
    left.retain(|place| place.starts_with("live "));
    assert_eq!(left, [""; 0]);
    s.dd.stop().await;
}
