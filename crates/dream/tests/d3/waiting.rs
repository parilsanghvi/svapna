//! Nothing paid for is lost: what waits, how it is kept, and that it is applied later (T-D3-46, 74, 80, 81, 87).

use serde_json::{Value, json};
use svapna_dream::{Change, Decision, Item, ItemStore, Keep, Op, kept};
use svapna_memory::{Kind, NodeFile, RefResult, Source};

use crate::build::*;
use crate::gold::CH2;
use crate::lab::*;
use crate::mem::NONE;

/// What the user does to a file.
type Edit = fn(&mut NodeFile);

const FOUR: &str = "PA/pc000004";
const BENCH: &str = "PA/bench/pc000004";

/// The stored decisions run on the next night, with memory as it would have been without the cause.
#[track_caller]
fn applied_later(row: &str, first: &Out, change: impl Fn(&mut Mem), direct: &Night) {
    let mut mem = first.mem.restart();
    change(&mut mem);
    let list = mem.kept();
    assert!(!list.is_empty(), "{row}: kept");
    let later = mem.night_of(list).run();
    let same = direct.run();
    assert_eq!(later.applied(), same.applied(), "{row}");
    assert!(later.mem.files == same.mem.files, "{row}: the same bytes");
    assert_eq!(later.mem.kept(), [], "{row}: its item is empty");
}

fn stored<'a>(mem: &'a Mem, at: &str) -> &'a Value {
    &mem.item(at).expect("an item")["waiting"]
}

#[test]
fn t46_a_reference_or_a_refusal() {
    let mem = Mem::d();
    let direct = mem.night([promote_against(FOUR, &["pc000001"])]);

    let mut night = direct.clone();
    let code = mem.files.node(BENCH).code_refs.remove(0);
    let refs = night.refs.as_mut().expect("results");
    refs.insert(project_id("PA"), code, RefResult::PathMissing);
    let out = night.run();
    assert_eq!(stored(&out.mem, FOUR)[0]["why"], "codeRefNotFound", "WR3");
    applied_later("WR3", &out, |_| {}, &direct);

    let mut night = direct.clone();
    let key = night.list[0].op.key();
    night.refused.insert(key, "secret".to_owned());
    let out = night.run();
    assert_eq!(out.waits(), ["Promote pc000004 secret"], "WR7");
    assert_eq!(stored(&out.mem, FOUR)[0]["why"], "secret", "WR7");
    applied_later("WR7", &out, |_| {}, &direct);

    let mut night = direct.clone();
    night.without_memory = true;
    let out = night.run();
    assert_eq!(out.waits(), ["Promote pc000004 noMemory"]);
    assert_eq!(out.told(), ["withoutMemory"]);
    applied_later("no memory", &out, |_| {}, &direct);
}

#[test]
fn t46_no_room() {
    let direct = with_new(conventions(19, Some(19))).night([promote(NEW)]);
    let crowded = direct.mem.with(|mem| {
        mem.live("PA/m0000019", convention("in the way"), 90_000);
        mem.files.join(&inside(MORE, "nodes"), opens(["m0000019"]));
    });
    let out = crowded.night([promote(NEW)]).run();
    assert_eq!(out.waits(), ["Promote zz000001 indexFull"], "PL8");
    let again = |mem: &mut Mem| {
        for at in ["PA/nodes/m0000019", "PA/nodes/xx000002"] {
            mem.files.0.remove(&full(at));
        }
        let at = inside(MORE, "nodes");
        let was = direct.mem.files.0[&full(&at)].clone();
        mem.files.0.insert(full(&at), was);
    };
    applied_later("PL8", &out, again, &direct);
}

#[test]
fn t46_too_many() {
    let mut mem = Mem::d();
    let ids: Vec<String> = (0..50).map(|k| nth('q', k)).collect();
    for id in &ids {
        mem.benched(&format!("PA/{id}"), convention(id));
    }
    let drop_all = |mem: &Mem| -> Vec<Op> {
        let reason = svapna_memory::DeleteReason::Dropped;
        let all = ids
            .iter()
            .filter(|id| mem.has(&format!("PA/{id}"), "bench"));
        all.map(|id| delete(&format!("PA/{id}"), reason)).collect()
    };
    let ops = [drop_all(&mem), vec![promote(FOUR), demote("PA/pp000001")]].concat();
    let out = mem.night(ops).run();
    assert_eq!(out.applied().len(), 50, "WR5");
    let waits = ["Demote pp000001 tooMany", "Promote pc000004 tooMany"];
    assert_eq!(
        (out.waits(), out.told()),
        (waits.map(str::to_owned).to_vec(), vec![])
    );
    let kept = out.mem.kept();
    assert!(kept.iter().all(|d| !matches!(d.op, Op::Demote { .. })));
    let next = out.mem.restart().night_of(kept).run();
    assert_eq!(next.applied(), ["Promote pc000004"]);
}

#[test]
fn t46_the_user_changed_the_file() {
    let rows: [(&str, Edit); 2] = [
        ("a pin", |node| node.pinned = true),
        ("an edit", |node| {
            "The user's own".clone_into(&mut node.summary);
            node.protected = true;
        }),
    ];
    for (row, change) in rows {
        let mut night = Mem::d().night([promote_against(FOUR, &["pc000001"])]);
        night.mem.files.edit(BENCH, change);
        let direct = night.mem.night([promote_against(FOUR, &["pc000001"])]);
        let out = night.run();
        assert_eq!(out.waits(), ["Promote pc000004 changed"], "{row}");
        assert_eq!(out.told(), NONE, "{row}");
        applied_later(row, &out, |_| {}, &direct);
    }
}

#[test]
fn t46_evidence_and_what_is_found_again() {
    let mem = Mem::d();
    let mut night = mem.night([
        learn("PA/pc000002", [typed(1)]),
        demote("PA/pp000001"),
        hide("PA/ph000001"),
        fade("PA/pc000003"),
    ]);
    night.without_memory = true;
    let out = night.run();
    assert_eq!(out.waits().len(), 4);
    let kept = out.mem.kept();
    assert_eq!(kept.len(), 1, "D7 finds its own again");
    assert!(
        out.mem.item("PA/pc000002").is_some(),
        "under the memory's id"
    );
    let direct = mem.night([learn("PA/pc000002", [typed(1)])]);
    applied_later("evidence", &out, |_| {}, &direct);
    let next = out.mem.night_of(kept).run();
    assert_eq!(next.mem.item("PA/pc000002"), None, "its item goes");
}

#[test]
fn t46_a_target_that_left() {
    let mem = Mem::d().with(|mem| {
        mem.files.edit("PA/root", |root| {
            root.links.retain(|link| link.to.as_str() != "pc000001");
        });
        crate::mem::move_file(&mut mem.files, "PA/nodes/pc000001", "PA/bench/pc000001");
    });
    let targets = ["pc000001", "pg000001", "pc000007"];
    let out = mem.night([promote_against(FOUR, &targets)]).run();
    let node = out.mem.files.node("PA/nodes/pc000004");
    assert_eq!(node.links, conflicts(["pc000007"]));
}

fn chats(mem: &Mem, at: &str) -> Vec<String> {
    let chats = mem.item(at).expect("an item")["chats"].as_array();
    let chats = chats.expect("a list").iter();
    chats
        .map(|c| c.as_str().expect("an id").to_owned())
        .collect()
}

fn from_chat(mut decision: Decision, chat: &str) -> Decision {
    let keep = decision.keep.as_mut().expect("a place");
    keep.item.insert("chats".to_owned(), json!([chat]));
    decision
}

#[test]
fn t74_two_operations_in_one_item() {
    let mem = Mem::d();
    let mut first = mem.decide(promote(FOUR));
    first.refusals = 1;
    let second = from_chat(mem.decide(learn(FOUR, [typed(1)])), CH2);
    let key = first.op.key();
    let mut night = mem.night_of(vec![first, second]);
    night.refused.insert(key.clone(), "secret".to_owned());
    night.without_memory = true;
    let out = night.run();
    let kept = out.mem.restart().kept();
    let got: Vec<_> = kept
        .iter()
        .map(|d| (said_of(&d.op.key()), d.refusals))
        .collect();
    let count = |what: &str| {
        got.iter()
            .find(|(key, _)| key.starts_with(what))
            .map(|x| x.1)
    };
    assert_eq!(got.len(), 2);
    assert_eq!((count("Promote"), count("AddEvidence")), (Some(2), Some(0)));
    assert_eq!(chats(&out.mem, FOUR), [CH1, CH2], "every chat it rests on");
    let item = out.mem.item(FOUR).expect("an item");
    assert_eq!(item["state"], "benched", "with its candidate");

    let next = out.mem.night_of(kept).run();
    let both = ["AddEvidence pc000004", "Promote pc000004"];
    assert_eq!(next.applied(), both);
    assert_eq!(next.mem.kept(), []);
}

#[test]
fn t74_evidence_is_joined() {
    for at in ["PA/pc000002", FOUR] {
        let mem = Mem::d();
        let mut night = mem.night([learn(at, [typed(1), typed(2)])]);
        night.without_memory = true;
        night.list[0].refusals = 1;
        let first = night.run();
        let mut list = first.mem.kept();
        list.push(from_chat(mem.decide(learn(at, [typed(2), typed(3)])), CH2));
        let mut second = first.mem.night_of(list);
        second.without_memory = true;
        let second = second.run();
        let kept = second.mem.restart().kept();
        assert_eq!(kept.len(), 1, "{at}: one entry");
        let items = [typed(1), typed(2), typed(3)];
        assert_eq!(kept[0].op, learn(at, items.clone()), "{at}");
        assert_eq!(kept[0].refusals, 1, "{at}");
        assert_eq!(chats(&second.mem, at), [CH1, CH2], "{at}");

        let out = second.mem.night_of(kept).run();
        let folder = if at == FOUR { "bench" } else { "nodes" };
        let evidence = out.mem.files.node(&inside(at, folder)).evidence;
        assert_eq!(evidence[evidence.len() - 3..], items, "{at}");
        for item in items {
            let id = at.split_once('/').expect("an id").1;
            let key = format!("source:{id}:{}", item.hash);
            let count = out.keys().iter().filter(|k| **k == key).count();
            assert_eq!(count, 1, "{at}: one line for each item");
        }
    }
}

#[test]
fn t80_what_is_stored_comes_back_whole() {
    let mem = Mem::d();
    let ops = [
        fade("PA/pc000003"),
        hide("PA/ph000001"),
        demote("PA/pp000001"),
        learn(
            "PA/pc000002",
            [typed(1), said(2, "2026-12-19", Source::UserReply)],
        ),
        unbench("PA/ph000003"),
        promote_against(FOUR, &["pc000001", "vp000001"]),
        bench(
            "PA/pc000005",
            NodeFile {
                body: "A \"body\" with \\ and \u{8A9E}.\n".to_owned(),
                links: conflicts(["pc000001"]),
                ..of_kind("new", Kind::ProjectPointer)
            },
        ),
    ];
    let mut night = mem.night(ops);
    night.without_memory = true;
    for (n, decision) in night.list.iter_mut().enumerate() {
        mem.matched(decision, &["pc000007", "vp000001", "zz000009"]);
        assert_eq!(decision.matched.len(), 3);
        decision.refusals = u8::from(n % 2 == 0);
        let (scope, id) = decision.op.subject();
        let (scope, id) = (scope.clone(), id.clone());
        let item = item(id.as_str(), "stored");
        let store = ItemStore::Candidates;
        decision.keep = Some(Keep {
            store,
            scope,
            id,
            item,
        });
    }
    let out = night.just_build();
    let mut want = night.list.clone();
    let mut got = out.mem.restart().kept();
    want.sort_by_key(|d| d.op.key());
    got.sort_by_key(|d| d.op.key());
    assert_eq!(got.len(), 7);
    for (got, want) in got.iter().zip(&want) {
        assert_eq!(got, want, "{}", said_of(&want.op.key()));
    }
}

/// How many decisions can be read, and how many can't, when the item holds this.
fn read(waiting: Value) -> (usize, usize) {
    let mut mem = Mem::d();
    let items = mem
        .state
        .candidates
        .get_mut(&scope_of("PA"))
        .expect("items");
    let id = crate::nodes::id("pc000004");
    let item: &mut Item = items.get_mut(&id).expect("an item");
    item.insert("waiting".to_owned(), waiting);
    let (list, bad) = kept(&mem.state);
    (list.len(), bad)
}

fn a_good_one() -> Value {
    let mut night = Mem::d().night([promote(FOUR)]);
    night.without_memory = true;
    stored(&night.run().mem, FOUR)[0].clone()
}

#[test]
fn t81_what_cannot_be_read_is_counted() {
    let good = a_good_one();
    assert_eq!(read(json!([good])), (1, 0));
    assert_eq!(read(json!([])), (0, 0));
    assert_eq!(read(json!([5, good, "x", {}, null])), (1, 4));
    for (key, value) in [
        ("op", json!("erase")),
        ("id", json!("not an id!")),
        ("scope", json!("nowhere")),
        ("madeOn", json!({ "file": "xyz", "text": "xyz" })),
        ("matched", json!({ "pc000001": "xyz" })),
        ("conflicts", json!(["not an id!"])),
        ("refusals", json!(-1)),
        ("unknown", json!(1)),
    ] {
        let mut bad = good.clone();
        assert!(bad.as_object().expect("an object").len() > 5);
        bad[key] = value;
        assert_eq!(read(json!([bad, good])), (1, 1), "{key}");
    }
}

#[test]
fn t81_a_value_that_is_no_list() {
    for value in [json!(5), json!("x"), json!({}), a_good_one()] {
        assert_eq!(read(value.clone()), (0, 1), "{value}");
    }
}

// T-D3-87: what another svapna stored stays as it is

/// A decision with a name, fields and a number that this svapna doesn't know.
fn of_a_later_one() -> Value {
    json!({
        "op": "split", "id": "pc000004", "into": ["a1", "b2"], "share": 0.25,
        "words": "\u{8A9E} \"quoted\" \\ and\nmore", "deep": { "z": 1, "a": [null, true] },
    })
}

fn put_waiting(mem: &mut Mem, at: &str, waiting: Vec<Value>) {
    let (scope, id) = name(at);
    let items = mem.state.candidates.entry(scope).or_default();
    let item = items.entry(id.clone()).or_insert_with(|| {
        let item = json!({ "id": id.as_str(), "chats": [CH1] });
        item.as_object().expect("an object").clone()
    });
    item.insert("waiting".to_owned(), waiting.into());
}

/// The entries of the item that can't be read, as they are stored.
fn odd_ones(mem: &Mem, at: &str) -> Vec<String> {
    let known = mem.item(at).and_then(|item| item.get("waiting"));
    let all = known.and_then(Value::as_array).cloned().unwrap_or_default();
    let odd = all.into_iter().filter(|one| one.get("share").is_some());
    odd.map(|one| one.to_string()).collect()
}

/// The decision that a night without memory stores.
fn stored_for(mem: &Mem, op: Op) -> Value {
    let at = format!("PA/{}", op.key().1);
    let mut night = mem.night([op]);
    night.without_memory = true;
    stored(&night.just_build().mem, &at)[0].clone()
}

#[test]
fn t87_a_b_e_beside_a_good_one() {
    let odd = of_a_later_one();
    let rows = [
        ("a", FOUR, promote(FOUR)),
        ("a, evidence", FOUR, learn(FOUR, [typed(1)])),
        ("e", "PA/pc000002", learn("PA/pc000002", [typed(1)])),
    ];
    for (row, at, op) in rows {
        let good = stored_for(&Mem::d(), op.clone());
        for order in [vec![good.clone(), odd.clone()], vec![odd.clone(), good]] {
            let mut mem = Mem::d();
            put_waiting(&mut mem, at, order);
            let (mut list, bad) = kept(&mem.state);
            assert_eq!((list.len(), bad), (1, 1), "{row}");
            if row == "e" {
                // A real night doesn't take the item away itself, as `decide` has it.
                let own = &mut list[0].own;
                own.retain(|change| !matches!(change, Change::Remove { .. }));
            }

            let mut night = mem.night_of(list.clone());
            night.without_memory = true;
            let out = night.just_build();
            assert_eq!(kept(&out.mem.restart().state).0.len(), 1, "{row}: it waits");
            assert_eq!(odd_ones(&out.mem, at), [odd.to_string()], "{row}: b");

            let out = mem.night_of(list).just_build();
            assert_eq!(out.applied(), [said_of(&op.key())], "{row}");
            // A promoted memory has no record any more.
            if matches!(op, Op::Promote { .. }) {
                continue;
            }
            let after = out.mem.restart();
            assert_eq!(kept(&after.state).0, [], "{row}: the good one is done");
            assert_eq!(odd_ones(&after, at), [odd.to_string()], "{row}");
        }
    }
}

#[test]
fn t87_c_d_g_other_changes_of_the_record() {
    let odd = of_a_later_one();
    let mut mem = Mem::d();
    put_waiting(&mut mem, FOUR, vec![odd.clone(), json!(5)]);
    for n in 1..4 {
        let mut night = mem.night([learn(FOUR, [typed(n)])]);
        let mut now = item("pc000004", "benched");
        now.insert("round".to_owned(), n.into());
        night.events = vec![put(&scope_of("PA"), "pc000004", now)];
        let out = night.just_build();
        assert_eq!(out.applied(), ["AddEvidence pc000004"], "{n}");
        mem = out.mem.restart();
        assert_eq!(mem.item(FOUR).expect("the record")["round"], json!(n));
        assert_eq!(*stored(&mem, FOUR), json!([odd, 5]), "{n}");
        assert_eq!(kept(&mem.state).1, 2, "{n}: both are counted");
    }
    let drop_it = delete(FOUR, svapna_memory::DeleteReason::Dropped);
    let out = mem.night([drop_it]).just_build();
    assert_eq!(out.mem.item(FOUR), None, "g: it goes with the memory");
}

/// A `waiting` that is no list stays too, as an entry of one.
#[test]
fn t87_a_value_that_is_no_list() {
    let mut mem = Mem::d();
    let (scope, id) = name(FOUR);
    let items = mem.state.candidates.get_mut(&scope).expect("items");
    let record = items.get_mut(&id).expect("the record");
    record.insert("waiting".to_owned(), json!({ "later": 1 }));
    let mut night = mem.night([learn(FOUR, [typed(1)])]);
    night.events = vec![put(&scope, "pc000004", item("pc000004", "benched"))];
    let out = night.just_build();
    let text = stored(&out.mem, FOUR).to_string();
    assert!(text.contains("{\"later\":1}"), "{text}");
}
