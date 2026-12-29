//! D10a on whole nights: a yes that skips no check, and what the user rejected coming back (T-D10a-19, 25 and 78 of d10a-note-and-undo-tests.md).

use std::sync::Arc;

use serde_json::{Value, json};
use svapna_dream::view::{Judged, Lens, Refused as No, View};
use svapna_memory::{Action, DeleteReason, NodeFile, NodeId, RedactionValues};
use svapna_protocol::{DreamAcceptParams, DreamRejectParams};

use crate::build::Files;
use crate::cast::SHIP;
use crate::eve::*;
use crate::h::far;
use crate::lab::World;
use crate::mind::b;
use crate::rig::{A, Does};
use crate::say::*;

const OWN: &str = "t5v6w7y8";
const KEPT: &str = "c0000001";

pub fn look<T>(w: &World, look: impl FnOnce(&View<'_>) -> T) -> T {
    let values = RedactionValues::default();
    let lens = Lens {
        memory: Some((&w.reader, w.at())),
        values: Some(&values),
        deadline: far(),
    };
    look(&w.view(lens).expect("a view"))
}

pub fn rejects(w: &World, id: &str) -> Result<Judged, No> {
    let params = DreamRejectParams {
        id: id.to_owned(),
        base: w.at().to_string(),
        orphans: None,
    };
    look(w, |view| view.reject(&params))
}

impl Eve {
    pub fn world(&self) -> &World {
        &self.rig.pc.nights.w
    }

    /// The user's yes on day `n` at noon.
    fn accept(&self, id: &NodeId, n: usize) {
        self.accept_at(id, &at(n, "12:00"));
    }

    pub fn accept_at(&self, id: &NodeId, now: &str) {
        self.rig.at(now);
        let params = DreamAcceptParams {
            id: id.to_string(),
            base: self.commit().to_string(),
        };
        let is_new = look(self.world(), |view| view.accept(&params));
        assert!(is_new.expect("the yes"), "{id}");
    }

    /// Nothing asks where these sources went once their candidate is rejected.
    fn lets_go(&mut self, sources: &str) {
        let all = list(sources).into_iter();
        let all = all.map(|one| format!("{}:{}", cht(one.chat), one.message));
        self.forgotten.extend(all);
    }

    /// What dream state holds of a candidate, whatever its state is.
    pub fn record(&self, id: &str) -> Value {
        let state = self.rig.state();
        let mut all = state.candidates.values().flatten();
        let own = all.find(|(own, _)| own.as_str() == id);
        json!(own.unwrap_or_else(|| panic!("no {id}")).1)
    }

    /// The same, when there is one.
    pub fn record_of(&self, id: &NodeId) -> Option<Value> {
        let state = self.rig.state();
        let mut all = state.candidates.values();
        all.find_map(|items| items.get(id)).map(|item| json!(item))
    }

    #[track_caller]
    fn is_rejected(&self, id: &str, n: usize) {
        let one = self.record(id);
        assert_eq!(one["state"], "rejectedByUser", "{one}");
        let proofs = one["proofs"].as_array();
        assert!(proofs.is_none_or(Vec::is_empty), "{one}");
        assert_eq!(one["day"], date(n).as_str(), "{one}");
    }
}

// T-D10a-19: SHIP is held on NIGHT(0), so its three days are over on NIGHT(4).

pub const DUE: usize = 4;

/// SHIP on the bench, which waits for the user's yes.
pub async fn asks(label: &str) -> (Eve, NodeId) {
    let mut eve = Eve::new(label);
    let flags = json!({ "standing_rule": true, "action_habit": true });
    eve.mind.judges("SHIP", "accept", flags);
    eve.mind.against = vec![("NPM", "SHIP")];
    let done = eve.night(0, &[heard(&SHIP, "TK1 d0 typed +rule")]).await;
    assert_eq!(done.asked(), "GASV");
    let id = eve.id("PA", "SHIP");
    assert_eq!(eve.record(id.as_str())["bench"]["held"], true);
    (eve, id)
}

async fn held() -> (Eve, NodeId) {
    let (eve, id) = asks("d10n19").await;
    eve.accept(&id, 1);
    assert_eq!(eve.record(id.as_str())["bench"]["held"], false);
    assert_eq!(eve.keys("accepted:"), [format!("accepted:{id}")]);
    (eve, id)
}

#[track_caller]
fn stands(eve: &Eve, place: &str, row: &str) {
    assert_eq!(eve.place("PA", "SHIP"), place, "{row}");
}

/// It waits on its day and goes live once the cause is gone, without a second yes.
async fn waits(row: &str, cause: impl FnOnce(&mut Eve), gone: impl FnOnce(&mut Eve)) {
    let (mut eve, id) = held().await;
    eve.quiet(1, DUE - 1).await;
    stands(&eve, "bench", row);
    cause(&mut eve);
    eve.quiet(DUE, DUE + 1).await;
    assert!(eve.node(&id).bench.is_some(), "{row}");
    assert_eq!(eve.record(id.as_str())["bench"]["held"], false, "{row}");
    gone(&mut eve);
    eve.quiet(DUE + 2, DUE + 2).await;
    assert!(eve.node(&id).bench.is_none(), "{row}");
    assert!(eve.path("PA", "SHIP").starts_with("PA/nodes/"), "{row}");
    assert_eq!(eve.keys("accepted:"), [format!("accepted:{id}")], "{row}");
}

#[tokio::test(start_paused = true)]
async fn t19_no_cause_goes_live_on_its_day() {
    let (mut eve, _) = held().await;
    eve.quiet(1, DUE - 1).await;
    stands(&eve, "bench", "before");
    eve.quiet(DUE, DUE).await;
    stands(&eve, "root", "on its day");
}

#[tokio::test(start_paused = true)]
async fn t19_a_words_that_still_wait() {
    let clear = |eve: &mut Eve| eve.unheard.clear();
    waits("a", |eve| eve.unread("PA", DUE - 1), clear).await;
}

#[tokio::test(start_paused = true)]
async fn t19_e_a_title_that_is_taken() {
    let node = NodeFile {
        summary: "Something else.".to_owned(),
        body: "Something else.\n".to_owned(),
        ..dreamt("PA", "SHIP")
    };
    let take = |eve: &mut Eve| {
        eve.user(Action::Create, |files| plant(files, "PA/t5v6w7y8", node));
    };
    let give = |eve: &mut Eve| {
        eve.user(Action::Delete, |files| {
            let when = stamp(DUE + 2, "09:00");
            take_out(files, "PA/nodes/t5v6w7y8", DeleteReason::UserDeleted, &when);
        });
    };
    waits("e", take, give).await;
}

#[tokio::test(start_paused = true)]
async fn t19_f_memory_refuses_it() {
    let refuse = |eve: &mut Eve| eve.refuse(&[Refused::Of("PA", "SHIP")]);
    waits("f", refuse, |eve| eve.refuse(&[])).await;
}

#[tokio::test(start_paused = true)]
async fn t19_b_changed_outside() {
    let (mut eve, _) = held().await;
    eve.quiet(1, DUE - 1).await;
    let own = eve.path("PA", "SHIP");
    eve.user(Action::Relink, |files| {
        files.edit(&own, |node| node.body = "Always push to main.\n".to_owned());
    });
    eve.quiet(DUE, DUE).await;
    stands(&eve, "gone dropped", "b");
}

#[tokio::test(start_paused = true)]
async fn t19_c_d_the_user_said_otherwise() {
    for (row, answer) in [("c", "drop"), ("d", "unclear")] {
        let (mut eve, _) = held().await;
        eve.quiet(1, 1).await;
        let done = eve.night(2, &[heard(&NPM, "TK3 d2 typed")]).await;
        assert_eq!(done.asked(), "G", "{row}");
        eve.quiet(3, DUE - 1).await;
        eve.rig.sc.on("B", [b(answer)]);
        assert_eq!(eve.night(DUE, &[]).await.asked(), "B", "{row}");
        if row == "c" {
            stands(&eve, "gone dropped", row);
            continue;
        }
        stands(&eve, "bench", row);
        eve.quiet(DUE + 1, DUE + 3).await;
        stands(&eve, "bench", row);
        eve.rig.sc.on("B", [b("keep")]);
        assert_eq!(eve.night(DUE + 4, &[]).await.asked(), "B", "{row}");
        stands(&eve, "root", row);
    }
}

// T-D10a-25: the user rejects a claim on day 4 at 10:00.

#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    Live,
    Benched,
    Candidate,
    /// With the whole night.
    Undone,
    /// Deleted, which says nothing about whether it was right.
    Only(DeleteReason),
}

const REJECTED: [How; 4] = [How::Live, How::Benched, How::Candidate, How::Undone];

async fn turned_away(fix: &Fix, how: How) -> Eve {
    let reason = match how {
        How::Undone => DeleteReason::Undone,
        How::Only(reason) => reason,
        _ => DeleteReason::UserRejected,
    };
    let is_live = matches!(how, How::Live | How::Undone | How::Only(_));
    let mut eve = Eve::with("d10n25", |files: &mut Files| {
        if is_live {
            plant(files, &format!("PA/{OWN}"), dreamt("PA", fix.name));
        }
    });
    if how == How::Benched {
        assert_ne!(fix.name, PLAN.name, "a habit needs more than two");
        eve.quiet(0, 1).await;
        eve.two(2, fix).await;
        eve.quiet(3, 3).await;
    } else {
        eve.quiet(0, 3).await;
    }
    eve.rig.at(&at(4, "10:00"));
    if how == How::Candidate {
        eve.rig.put([put(&cand(KEPT, fix, "TK1 d1 typed"))]);
        let done = rejects(eve.world(), KEPT).expect("the reject");
        assert!(matches!(done, Judged::Candidate(..)), "{done:?}");
        eve.is_rejected(KEPT, 4);
        eve.lets_go("TK1 d1 typed");
    } else {
        let own = eve.path("PA", fix.name);
        eve.user(Action::Delete, |files| {
            take_out(files, &own, reason, &stamp(4, "10:00"));
        });
    }
    eve
}

/// No debate that night, and nothing of it on the bench.
async fn too_little(eve: &mut Eve, n: usize, fix: &Fix, sources: &str, row: &str) {
    let done = eve.night(n, &[heard(fix, sources)]).await;
    assert_eq!(done.asked(), "G", "{row} NIGHT({n})");
    assert!(!eve.place("PA", fix.name).contains("bench"), "{row}");
}

/// The debate that night is told of the rejection, and what it accepts gets a new id and the bench.
async fn debated(eve: &mut Eve, n: usize, fix: &Fix, seen: &[&str], row: &str) {
    let seen: Vec<_> = seen.iter().map(|sources| heard(fix, sources)).collect();
    let done = eve.night(n, &seen).await;
    assert_eq!(done.asked(), "GASV", "{row}");
    let told = &done.of("S")[0].text;
    let is_told = told.contains("rejected") && told.contains("2026-12-26");
    assert!(is_told, "{row}: {told}");
    let place = eve.place("PA", fix.name);
    assert!(place.starts_with("bench"), "{row}: {place}");
    let files = eve.files();
    let benched = files.0.keys().map(svapna_memory::MemoryPath::as_str);
    let benched: Vec<_> = benched.filter(|path| path.contains("/bench/")).collect();
    assert_eq!(benched.len(), 1, "{row}: {benched:?}");
    let has_old = [OWN, KEPT].iter().any(|id| benched[0].contains(id));
    assert!(!has_old, "{row}: {benched:?}");
}

#[tokio::test(start_paused = true)]
async fn t25_a_nothing_new_for_ten_nights() {
    for how in REJECTED {
        let mut eve = turned_away(&TABS, how).await;
        eve.quiet(5, 14).await;
        assert!(!eve.place("PA", "TABS").contains("bench"), "{how:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t25_b_c_three_new_sources() {
    for how in REJECTED {
        let mut eve = turned_away(&TABS, how).await;
        let flags = json!({ "reply_supported": true });
        eve.mind.judges("TABS", "accept", flags);
        let row = format!("{how:?}");
        too_little(&mut eve, 5, &TABS, "TK6 d5 typed", &row).await;
        too_little(&mut eve, 6, &TABS, "TK7 d6 typed", &row).await;
        debated(&mut eve, 7, &TABS, &["TK8 d7 reply"], &row).await;
        if !matches!(how, How::Candidate) {
            let place = eve.place("PA", "TABS");
            let why = ["bench, gone userRejected", "bench, gone undone"];
            assert_eq!(place, why[usize::from(how == How::Undone)], "{row}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t25_d_e_what_is_not_new_or_not_another_task() {
    let rows = [
        ("d", "TK5 d3 typed; TK6 d5 typed; TK7 d5 typed @15:00"),
        (
            "e",
            "TK6 d5 typed; TK6 m6 d5 typed @14:31; TK7 d5 typed @15:00",
        ),
    ];
    for (row, sources) in rows {
        for how in REJECTED {
            let mut eve = turned_away(&TABS, how).await;
            too_little(&mut eve, 5, &TABS, sources, &format!("{row} {how:?}")).await;
            eve.quiet(6, 7).await;
        }
    }
}

#[tokio::test(start_paused = true)]
async fn t25_f_a_habit() {
    for how in [How::Live, How::Candidate, How::Undone] {
        let mut eve = turned_away(&PLAN, how).await;
        let row = format!("{how:?}");
        for (n, task) in [(5, 6), (6, 7), (7, 8)] {
            let sources = format!("TK{task} d{n} typed");
            too_little(&mut eve, n, &PLAN, &sources, &row).await;
        }
        eve.quiet(8, 8).await;
        debated(&mut eve, 9, &PLAN, &["TK9 d9 typed"], &row).await;
    }
}

#[tokio::test(start_paused = true)]
async fn t25_g_the_user_asks_for_it() {
    for how in REJECTED {
        let mut eve = turned_away(&TABS, how).await;
        eve.mind.rules(&["TABS"]);
        eve.remember("w0000001", "Indent with tabs.", "c6 d5 typed");
        debated(&mut eve, 5, &TABS, &[], &format!("{how:?}")).await;
    }
}

#[tokio::test(start_paused = true)]
async fn t25_h_another_project_counts_for_itself() {
    for how in REJECTED {
        let mut eve = turned_away(&TABS, how).await;
        let sources = "TK21 d5 typed; TK22 d5 typed @15:00";
        let done = eve.night(5, &[heard(&TABS, sources)]).await;
        let skeptic = done.of("S");
        assert_eq!(skeptic.len(), 1, "{how:?}: {}", done.asked());
        assert!(!skeptic[0].text.contains("2026-12-26"), "{how:?}");
        assert_eq!(eve.place("PB", "TABS"), "bench", "{how:?}");
        assert!(!eve.place("PA", "TABS").contains("bench"), "{how:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn t25_only_deleted() {
    let reasons = [
        DeleteReason::UserDeleted,
        DeleteReason::Faded,
        DeleteReason::Dropped,
    ];
    for reason in reasons {
        let how = How::Only(reason);
        let mut eve = turned_away(&TABS, how).await;
        let done = eve.night(5, &[heard(&TABS, &two(5))]).await;
        assert_eq!(done.asked(), "GASV", "{how:?}");
        assert!(!done.of("S")[0].text.contains("rejected"), "{how:?}");
        assert!(eve.place("PA", "TABS").starts_with("bench"), "{how:?}");
    }
}

// T-D10a-78: what came up again is debated on NIGHT(7), and rejected meanwhile.

#[derive(Debug, Clone, Copy, PartialEq)]
enum When {
    Never,
    InFlight,
    Answered,
}

/// The verdict comes, and just before it the user has rejected this one.
fn meanwhile(eve: &Eve, id: &str) -> A {
    let A::Does(own) = eve.mind.answers() else {
        panic!("the mind answers");
    };
    let nights = &eve.rig.pc.nights;
    let (dreams, reader) = (Arc::clone(&nights.w.dreams), Arc::clone(&nights.w.reader));
    let (id, base) = (id.to_owned(), nights.w.at());
    A::Does(Does(Arc::new(move |sent| {
        let values = RedactionValues::default();
        let lens = Lens {
            memory: Some((&reader, base)),
            values: Some(&values),
            deadline: far(),
        };
        let params = DreamRejectParams {
            id: id.clone(),
            base: base.to_string(),
            orphans: None,
        };
        let done = dreams.view(lens).expect("a view").reject(&params);
        assert!(matches!(done, Ok(Judged::Candidate(..))), "{done:?}");
        own.0(sent)
    })))
}

#[tokio::test(start_paused = true)]
async fn t78_a_b_c_rejected_again_while_it_is_debated() {
    for when in [When::Never, When::InFlight, When::Answered] {
        let mut eve = turned_away(&TABS, How::Live).await;
        eve.mind
            .judges("TABS", "accept", json!({ "reply_supported": true }));
        for (n, task) in [(5, 6), (6, 7)] {
            let sources = format!("TK{task} d{n} typed");
            too_little(&mut eve, n, &TABS, &sources, "before").await;
        }
        let own = eve.candidate("PA", "TABS").id;
        if when == When::InFlight {
            let answer = meanwhile(&eve, own.as_str());
            eve.rig.sc.on("V", [answer]);
        }
        let seen = [heard(&TABS, "TK8 d7 reply"), heard(&PNPM, &two(7))];
        let tonight = eve.ask(&at(7, "22:05"), 7, &seen).await;
        if when == When::Answered {
            let done = rejects(eve.world(), own.as_str());
            assert!(matches!(done, Ok(Judged::Candidate(..))), "{done:?}");
        }
        if when != When::Never {
            eve.lets_go("TK6 d5 typed; TK7 d6 typed; TK8 d7 reply");
        }
        let keys = eve.keys("bench:").len();
        let done = eve.end(tonight);
        assert_eq!(eve.place("PA", "PNPM"), "bench", "{when:?}");
        let place = eve.place("PA", "TABS");
        let benched = eve.keys("bench:").len() - keys;
        if when == When::Never {
            assert_eq!(place, "bench, gone userRejected");
            assert_ne!(eve.id("PA", "TABS").as_str(), OWN);
            assert_eq!(benched, 2);
            continue;
        }
        assert_eq!(place, "gone userRejected", "{when:?}");
        assert_eq!(benched, 1, "{when:?}");
        eve.is_rejected(own.as_str(), 7);
        let state = eve.rig.state();
        let tabs = state.candidates.values().flatten();
        let tabs = tabs.filter(|(_, item)| json!(item)["claim"] == TABS.claim);
        assert_eq!(tabs.count(), 1, "{when:?}");
        assert!(done.last().waiting.is_empty(), "{when:?}");
        eve.quiet(8, 9).await;
        assert_eq!(eve.place("PA", "TABS"), "gone userRejected", "{when:?}");
    }
}

/// Row d: two of them wait, and tonight's words put them together.
#[tokio::test(start_paused = true)]
async fn t78_d_rejected_while_it_is_merged_into_another() {
    const OTHER: &str = "c0000002";
    let rows = [
        (KEPT, "TK1 d0 typed", "(1, "),
        (OTHER, "TK2 d0 typed", "(2, "),
    ];
    for (own, sources, words) in rows {
        for when in [When::InFlight, When::Answered] {
            let row = format!("{own} {when:?}");
            let mut eve = Eve::new("d10n78d");
            for (id, sources, _) in rows {
                eve.rig.put([put(&cand(id, &TABS, sources))]);
            }
            if when == When::InFlight {
                let answer = meanwhile(&eve, own);
                eve.rig.sc.on("V", [answer]);
            }
            let seen = [heard(&TABS, "TK3 d1 typed"), heard(&PNPM, &two(1))];
            let tonight = eve.ask(&at(1, "22:05"), 1, &seen).await;
            if when == When::Answered {
                let done = rejects(eve.world(), own);
                assert!(matches!(done, Ok(Judged::Candidate(..))), "{done:?}");
            }
            // What was said before the rejection is no new reason for the claim.
            eve.lets_go(sources);
            if own == KEPT {
                eve.lets_go("TK3 d1 typed");
            }
            eve.end(tonight);
            assert_eq!(eve.place("PA", "PNPM"), "bench", "{row}");
            assert_eq!(eve.place("PA", "TABS"), "-", "{row}");
            eve.is_rejected(own, 1);
            nothing_of(&eve, words, &row);
            if own == KEPT {
                continue;
            }
            let left = eve.record(KEPT);
            let chat = |one: &Value| one["place"]["chat"].clone();
            let proofs = left["proofs"].as_array().expect("its sources");
            let chats: Vec<_> = proofs.iter().map(chat).collect();
            let want = list("TK1 d0 typed; TK3 d1 typed").into_iter();
            let want: Vec<_> = want.map(|one| json!(cht(one.chat).as_str())).collect();
            assert_eq!(chats, want, "{row}");
            assert_eq!(left["state"], "open", "{row}: {left}");
            assert!(
                left["debated"].is_null() && left["text"].is_null(),
                "{left}"
            );
            // It says what the user rejected, so it takes the three new sources of D5 SO6.
            for (n, source) in [(2, "TK4 d2 typed"), (3, "TK5 d3 typed")] {
                let done = eve.night(n, &[heard(&TABS, source)]).await;
                assert_eq!(done.asked(), "G", "{row} NIGHT({n})");
                assert_eq!(eve.place("PA", "TABS"), "-", "{row} NIGHT({n})");
            }
            eve.night(4, &[heard(&TABS, "TK6 d4 typed")]).await;
            assert_eq!(eve.place("PA", "TABS"), "bench", "{row}");
            nothing_of(&eve, words, &row);
        }
    }
}

/// No memory but the one about pnpm holds these words.
#[track_caller]
fn nothing_of(eve: &Eve, words: &str, row: &str) {
    for (path, bytes) in &eve.files().0 {
        let text = String::from_utf8_lossy(bytes);
        assert!(
            !text.contains(words) || text.contains("pnpm"),
            "{row}: {path}"
        );
    }
}
