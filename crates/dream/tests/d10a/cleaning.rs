//! What a deleted chat takes along (CD1 to CD7).

use std::slice;
use std::time::Duration;

use serde_json::{Value, json};
use svapna_dream::view::Refused;
use svapna_dream::{BenchState, Change, DreamError, Event, ItemStore, Trigger};
use svapna_memory::{
    Action, DeleteReason, Evidence, Kind, NodeFile, Record, RedactionValues, Source, Tombstone,
    TreeView as _,
};
use svapna_protocol::ChatStays;
use svapna_store::{ChatId, Purge, RunId};

use crate::build::{Files, full, opens as links, project_id};
use crate::cast::*;
use crate::home::{CH1, CH2, CH3, plain};
use crate::lab::by_user;
use crate::nodes::{PA, id};
use crate::rig::{Pc, base_seed, night_time, on_the_bench, traced};

const CANDIDATES: &str = "candidates/PA.json";
const TRACES: [&str; 2] = ["observations.jsonl", "debates.jsonl"];
/// A live memory from CH1 alone, and one from CH1 and CH2.
const L1: &str = "ch1a0001";
const L2: &str = "ch2b0001";

/// Whose words these are: CH1's hold `C1`, CH2's `C2`.
fn one(message: u64) -> Said {
    typed(CH1, message, "MARK-C1 from the first chat")
}

fn two(message: u64) -> Said {
    typed(CH2, message, "MARK-C2 from the second chat")
}

#[track_caller]
fn reasons(pc: &Pc, at: &str) -> Vec<DeleteReason> {
    let files = pc.files();
    match files.view().record(&full(at)).expect("a file") {
        Some(Record::Tombstone(stone)) => stone.reason,
        other => panic!("{at}: {other:?}"),
    }
}

fn deleted(pc: &Pc, chat: &str, memories: &[&str], items: &[&str]) {
    pc.delete_chat(chat, memories, items).expect("the delete");
    pc.clean();
    assert!(!pc.w().purge_waits(), "the cleaning is over");
}

/// Memory's commits since the first one, the newest first.
fn commits(pc: &Pc) -> usize {
    let lab = &pc.home.lab;
    let all = lab.hg(&["rev-list", "--count", &lab.live().to_string()]);
    all.trim().parse().expect("a number")
}

/// A test that failed in this task.
fn fact(chat: &str, n: u64) -> Said {
    typed(chat, n, "MARK a test failed").from(Source::HarnessFact)
}

struct Row {
    node: &'static str,
    scope: &'static str,
    kind: Kind,
    said: Vec<Said>,
    /// What is left of its evidence; none when it goes.
    left: Option<Vec<Said>>,
}

fn rows() -> Vec<Row> {
    let row = |node, kind, said: Vec<Said>, left| Row {
        node,
        scope: "PA",
        kind,
        said,
        left,
    };
    let rule = Kind::ProjectConvention;
    let in_pb = typed(CH3, 1, "MARK-C3 from the third chat");
    vec![
        row("aaaa0001", rule, vec![one(1), one(2)], None),
        row("bbbb0001", rule, vec![one(1), two(1)], Some(vec![two(1)])),
        row(
            "cccc0001",
            rule,
            vec![one(1), two(2).from(Source::UserReply)],
            None,
        ),
        row(
            "dddd0001",
            rule,
            vec![one(1), two(3).from(Source::UserPasted)],
            None,
        ),
        row(
            "eeee0001",
            Kind::AiFailure,
            vec![fact(CH1, 4), fact(CH2, 4)],
            Some(vec![fact(CH2, 4)]),
        ),
        row("ffff0001", Kind::AiFailure, vec![fact(CH1, 5)], None),
        Row {
            scope: "user",
            ..row(
                "gggg0001",
                Kind::UserPreference,
                vec![one(3), in_pb.clone()],
                Some(vec![in_pb]),
            )
        },
        row("hhhh0001", Kind::Behavior, vec![one(6)], None),
    ]
}

#[test]
fn t39_a_memory_on_the_bench_by_what_it_rests_on() {
    let line = Evidence {
        hash: Evidence::hash_of_item(&project_id("PA"), "bx000001"),
        project: project_id("PA"),
        ..typed(CH3, 9, "MARK-BX a line of the box").evidence()
    };
    let rows = rows();
    let mut files = base().with(|t| {
        t.add(&bench("jjjj0001"), convention("On the bench J", &[one(7)]));
        let boxed = convention("On the bench K", &[one(8)]);
        let mut evidence = boxed.evidence.clone();
        evidence.push(line.clone());
        t.add(&bench("kkkk0001"), NodeFile { evidence, ..boxed });
    });
    let mut seed = base_seed();
    seed.push(bench_line("jjjj0001", BenchState::Stale, "2026-12-20"));
    seed.push(one(7).line("jjjj0001"));
    let file = files.node(&bench("kkkk0001"));
    seed.extend(on_the_bench("kkkk0001", &file, &[one(8)]));
    for row in &rows {
        let at = format!("{}/bench/{}", row.scope, row.node);
        let title = format!("On the bench {}", row.node);
        files = files.with(|t| t.add(&at, memory(&title, row.kind, &row.said)));
        seed.extend(on_the_bench(row.node, &files.node(&at), &row.said));
        let kind = match row.kind {
            Kind::AiFailure => "aiFailure",
            Kind::UserPreference => "preference",
            Kind::Behavior => "behavior",
            _ => "convention",
        };
        let claim = Claim::new(row.node, kind, "MARK-CL a claim", &row.said);
        seed.push(claim.benched(false).put(row.scope));
    }
    seed.push(Change::Event {
        key: "accepted:hhhh0001".to_owned(),
        event: Event::Accepted {
            node: id("hhhh0001"),
        },
    });
    let pc = Pc::of("t39", &files, seed);
    for said in [fact(CH1, 4), fact(CH2, 4), fact(CH1, 5)] {
        pc.task(&said);
    }
    let before = pc.files();
    let was = commits(&pc);
    deleted(&pc, CH1, &[], &[]);
    assert_eq!(commits(&pc), was + 1, "all of it in one commit");
    let after = pc.files();
    let mut touched = Vec::new();
    for row in &rows {
        let at = format!("{}/bench/{}", row.scope, row.node);
        let stone = format!("{}/tombstones/{}", row.scope, row.node);
        touched.push(at.clone());
        if let Some(left) = &row.left {
            let node = after.node(&at);
            let want: Vec<_> = left.iter().map(Said::evidence).collect();
            assert_eq!(node.evidence, want, "{}", row.node);
            let whole = NodeFile {
                evidence: before.node(&at).evidence,
                updated: before.node(&at).updated,
                ..node
            };
            assert_eq!(whole, before.node(&at), "{}: nothing else", row.node);
            assert!(!pc.has(&stone), "{}", row.node);
        } else {
            assert!(!pc.has(&at), "{}", row.node);
            assert_eq!(
                reasons(&pc, &stone),
                [DeleteReason::Dropped],
                "{}",
                row.node
            );
            let own = format!("{}/{}", row.scope, row.node);
            assert!(pc.record(&own).is_none(), "{}", row.node);
        }
    }
    assert_eq!(after.node(&bench("kkkk0001")).evidence, [line], "i");
    let stale = &full(&bench("jjjj0001"));
    assert!(after.0[stale] == before.0[stale], "j");
    touched.push(bench("kkkk0001"));
    touched.push(bench(NEW));
    for (path, bytes) in &before.0 {
        if !touched.iter().any(|at| full(at) == *path) {
            assert!(after.0.get(path) == Some(bytes), "{path}");
        }
    }
    let dreams = pc.state();
    for node in ["bbbb0001", "eeee0001", "gggg0001", "kkkk0001"] {
        let known = &dreams.ledger.nodes[&id(node)];
        let own = known.bench.as_ref().expect("its bench");
        assert_eq!(own.state, BenchState::Probation, "{node}");
        assert_eq!(own.since.as_str(), "2026-12-21", "{node}: its day");
    }
    pc.night(3, |t| t.promote("PA/bbbb0001"));
    assert!(pc.has(&live("bbbb0001")), "its approval still fits");
}

/// T-433-02 of i426-repairs-tests.md: one that goes for a secret is buried as it was, or memory's checker refuses the commit; one that only had it in CH1's words stays.
#[test]
fn t433_02_a_secret_on_the_bench() {
    const VAL: &str = "TESTONLY-key-DrMbQeZtYwHnUaKsGcVxPiJfLo";
    let text = format!("Log in with {VAL}");
    let of_both = [one(1), two(1)];
    let in_body = NodeFile {
        body: format!("{text}\n"),
        ..convention("In the body", &of_both)
    };
    let in_kept = [one(2), typed(CH2, 2, &text)];
    let in_gone = [typed(CH1, 3, &text), two(3)];
    let rows = [
        ("aaaa0001", in_body, &of_both, false),
        (
            "bbbb0001",
            convention("In CH2's words", &in_kept),
            &in_kept,
            false,
        ),
        (
            "cccc0001",
            convention("In CH1's words", &in_gone),
            &in_gone,
            true,
        ),
    ];
    let mut files = base();
    let mut seed = base_seed();
    for (node, file, said, _) in &rows {
        files = files.with(|t| t.add(&bench(node), file.clone()));
        seed.extend(on_the_bench(node, &files.node(&bench(node)), *said));
        let claim = Claim::new(node, "convention", "MARK-CL a claim", *said);
        seed.push(claim.benched(false).put("PA"));
    }
    let pc = Pc::of("t433-02", &files, seed);
    let secrets = RedactionValues::new(vec![("KEY".to_owned(), VAL.to_owned())]);
    *pc.values.lock().expect("the values") = Some(secrets);
    let (before, was) = (pc.files(), commits(&pc));
    deleted(&pc, CH1, &[], &[]);
    assert_eq!(commits(&pc), was + 1, "all of it in one commit");
    let after = pc.files();
    for (node, _, said, stays) in &rows {
        let old = before.node(&bench(node));
        if *stays {
            assert_eq!(
                after.node(&bench(node)).evidence,
                [said[1].evidence()],
                "{node}"
            );
            assert!(!pc.has(&stone(node)), "{node}");
            continue;
        }
        assert!(!pc.has(&bench(node)), "{node}");
        let buried = after.view().record(&full(&stone(node))).expect("a file");
        let Some(Record::Tombstone(buried)) = buried else {
            panic!("{node}: {buried:?}");
        };
        let want = Tombstone::because(&old, buried.deleted.clone(), vec![DeleteReason::Dropped]);
        assert_eq!(buried, want, "{node}: as it was");
    }
}

/// CH1 is behind L1 alone and behind L2 with CH2; nothing else of BASE rests on it but NEW.
fn behind_two(label: &str, more: impl FnOnce(&mut Files), also: Vec<Change>) -> Pc {
    let files = base().with(|t| {
        t.add(&live(L1), convention("From the first chat", &[one(1)]));
        t.add(&live(L2), convention("From both chats", &[one(2), two(2)]));
        t.join(&live(IDX), links([L1, L2]));
        more(t);
    });
    let mut seed = base_seed();
    for (node, said) in [(L1, vec![one(1)]), (L2, vec![one(2), two(2)])] {
        seed.push(score(node, 40_000));
        seed.extend(said.iter().map(|one| one.line(node)));
    }
    seed.extend(also);
    Pc::of(label, &files, seed)
}

fn refused_claim(node: &str, said: &[Said]) -> Claim {
    let verdict = json!({
        "day": "2026-12-21", "verdict": "reject", "reason": "tooVague", "evidence": [],
    });
    let claim = Claim::new(node, "convention", "MARK-CR a refused claim", said);
    claim
        .with("state", "refused".into())
        .with("debated", verdict)
}

fn accepted_text(claim: Claim) -> Claim {
    let texts = json!({
        "title": "MARK-VT accepted", "summary": "MARK-VT accepted.",
        "openWhen": "always", "body": "MARK-VT accepted.",
    });
    let text = json!({ "texts": texts, "kind": "convention", "held": false });
    claim.accepted("none").with("text", text)
}

fn ungrouped(node: &str, said: &Said) -> Change {
    let citation = json!({
        "chat": said.chat.as_str(), "task": said.task, "message": said.message,
        "span": said.span, "sent": "2026-12-20T06:00:00.000Z", "origin": "typed",
        "snippet": [said.words], "question": null,
    });
    let observation = json!({
        "id": "ob1", "project": PA, "kind": "convention", "claim": "MARK-CU a claim",
        "path": null, "appliesWhen": "always", "standingRule": false, "everywhere": false,
        "correctsAgent": false, "memory": null, "noTypedSupport": false,
        "citations": [citation],
    });
    let item = json!({
        "id": node, "chats": [said.chat.as_str()], "state": "ungrouped",
        "observation": observation,
    });
    let item = item.as_object().expect("an object").clone();
    put(ItemStore::Candidates, "PA", node, item)
}

fn rejected(node: &str) -> Change {
    let item = json!({
        "id": node, "chats": [], "kind": "convention", "claim": "MARK-C1 a rejected claim",
        "day": "2026-12-19", "state": "rejectedByUser",
    });
    let item = item.as_object().expect("an object").clone();
    put(ItemStore::Candidates, "PA", node, item)
}

fn proofs(pc: &Pc, at: &str) -> Vec<String> {
    let item = pc.record(at).unwrap_or_else(|| panic!("no {at}"));
    let proofs = item["proofs"].as_array().expect("its proofs").iter();
    let chat = |one: &Value| one["place"]["chat"].as_str().expect("a chat").to_owned();
    proofs.map(chat).collect()
}

/// Evidence for a live memory that waits among the candidates (D3 WR12).
fn evidence_waits(node: &str, said: &[Said]) -> Change {
    let chats: Vec<&str> = said.iter().map(|one| one.chat.as_str()).collect();
    let items = said.iter().map(Said::evidence).map(|one| {
        json!({
            "date": one.date.as_str(), "hash": one.hash.to_string(),
            "source": one.source.as_str(), "project": one.project.to_string(),
            "snippet": one.snippet,
        })
    });
    let items: Vec<Value> = items.collect();
    let own: Vec<Change> = said.iter().map(|one| one.line(node)).collect();
    let waiting = json!([{
        "op": "addEvidence", "scope": PA, "id": node,
        "items": items, "madeOn": null, "matched": {}, "own": own, "back": [],
        "refusals": 0, "why": "noRoom",
    }]);
    let item = json!({ "id": node, "chats": chats, "waiting": waiting });
    let item = item.as_object().expect("an object").clone();
    put(ItemStore::Candidates, "PA", node, item)
}

/// Row e where one task's record can't be read: the ledger's sources name it too.
#[test]
fn t39_e_a_task_whose_record_cant_be_read() {
    let said = [fact(CH1, 4), fact(CH2, 4)];
    let at = bench("eeee0001");
    let files = base().with(|t| t.add(&at, memory("On the bench E", Kind::AiFailure, &said)));
    let mut seed = base_seed();
    seed.extend(on_the_bench("eeee0001", &files.node(&at), &said));
    seed.push(
        Claim::new("eeee0001", "aiFailure", "a claim", &said)
            .benched(false)
            .put("PA"),
    );
    let pc = Pc::of("t39e", &files, seed);
    let [theirs, _] = &said;
    pc.task(&fact(CH1, 6));
    let tasks = pc.home.lab.home.join("chats").join(CH1).join("tasks.jsonl");
    let mut text = std::fs::read_to_string(&tasks).expect("its tasks");
    text.insert_str(0, &format!("{{\"taskId\":\"{}\",\"outc\n", theirs.task));
    std::fs::write(&tasks, text).expect("the damage");
    deleted(&pc, CH1, &[], &[]);
    let kept = pc.store.deleted_chats().expect("the deleted chats");
    let shape = kept[0].shape.as_ref();
    let is_known = shape.is_some_and(|shape| shape.tasks.contains(&theirs.task));
    assert!(!is_known, "the control: {shape:?}");
    assert_eq!(pc.files().node(&at).evidence, [said[1].evidence()]);
}

/// Cuts line `n` of a file of this chat in the middle.
fn damage(pc: &Pc, chat: &str, file: &str, n: usize) {
    let path = pc.home.lab.home.join("chats").join(chat).join(file);
    let text = std::fs::read_to_string(&path).expect("the file");
    let mut lines: Vec<&str> = text.lines().collect();
    assert!(n + 1 < lines.len(), "a line in the middle");
    lines[n] = &lines[n][..lines[n].len() / 2];
    std::fs::write(&path, lines.join("\n") + "\n").expect("the damage");
}

/// After a fresh start only the hashes are left, and one bad line in the chat's files loses no more than itself (CD1).
#[test]
fn t66_one_bad_line_of_the_chat() {
    let (lost, known) = (fact(CH1, 4), fact(CH1, 6));
    let words = [one(5), one(9)];
    let mut said = vec![lost.clone(), known.clone(), two(4)];
    said.extend(words.clone());
    for file in ["tasks.jsonl", "messages.jsonl"] {
        let at = bench("eeee0001");
        let files = base().with(|t| {
            t.add(&live(L1), convention("From the first chat", &[one(9)]));
            t.join(&live(IDX), links([L1]));
            t.add(&at, memory("On the bench E", Kind::AiFailure, &said));
        });
        let pc = Pc::of("t66d", &files, base_seed());
        for task in [&fact(CH1, 3), &lost, &known] {
            pc.task(task);
        }
        damage(&pc, CH1, file, if file == "tasks.jsonl" { 1 } else { 4 });
        pc.fresh();
        let chat = ChatId::parse(CH1).expect("a chat");
        let shown = pc.view(|view| view.chat_deletes(&pc.store, &chat));
        let shown = shown.expect("the dialog").memories;
        let shown: Vec<_> = shown.iter().map(|one| one.id.as_str()).collect();
        assert_eq!(shown, [L1], "{file}");
        deleted(&pc, CH1, &[L1], &[]);
        assert!(!pc.has(&live(L1)), "{file}");
        let mut want = vec![two(4).evidence()];
        if file == "tasks.jsonl" {
            want.insert(0, lost.evidence());
        }
        assert_eq!(pc.files().node(&at).evidence, want, "{file}");
    }
}

#[test]
fn t40_what_goes_from_the_candidates() {
    let new = |node, said: &[Said]| Claim::new(node, "convention", "a claim", said);
    let against = new("dddd0001", &[two(1)]).with("against", json!([one(3).proof()]));
    let before = json!({ "id": "eeee0001", "at": "2026-12-19T06:30:00.000Z" });
    let again = new("ee2e0001", &[one(4), two(4)]).with("rejectedBefore", before);
    let of_user = Claim::new(
        "ffff0001",
        "preference",
        "a claim",
        &[one(5), typed(CH3, 5, "MARK-C3 here too")],
    );
    let pc = behind_two(
        "t40",
        |_| {},
        vec![
            accepted_text(new("aaaa0001", &[one(1), one(2)])).put("PA"),
            accepted_text(new("bbbb0001", &[one(1), two(2)])).put("PA"),
            refused_claim("cccc0001", &[one(6)]).put("PA"),
            ungrouped("cc2c0001", &one(7)),
            against.put("PA"),
            rejected("eeee0001"),
            again.put("PA"),
            of_user.put("user"),
            evidence_waits(L2, &[one(8), two(8)]),
            new("jjjj0001", &[two(9)]).put("PA"),
        ],
    );
    let text = pc.home.text(CANDIDATES);
    assert!(text.contains("MARK-VT"), "the control");
    let item = |at: &str| serde_json::to_string(&pc.record(at)).expect("json");
    let same = [item("PA/eeee0001"), item("PA/jjjj0001")];
    let lines = pc.keys().len();
    deleted(&pc, CH1, &[], &[]);
    for gone in ["aaaa0001", "cccc0001", "cc2c0001"] {
        assert!(pc.record(&format!("PA/{gone}")).is_none(), "{gone}");
    }
    let of_both = pc.record("PA/bbbb0001").expect("b");
    assert_eq!(proofs(&pc, "PA/bbbb0001"), [CH2]);
    assert_eq!(of_both["chats"], json!([CH2]));
    assert!(of_both["debated"].is_null() && of_both["text"].is_null());
    assert_eq!(of_both["state"], "open");
    let against = pc.record("PA/dddd0001").expect("d");
    assert_eq!(against["against"], json!([]));
    assert_eq!(against["chats"], json!([CH2]));
    let still = [item("PA/eeee0001"), item("PA/jjjj0001")];
    assert_eq!(still, same, "e, and one of CH2 alone");
    assert_eq!(proofs(&pc, "PA/ee2e0001"), [CH2]);
    let again = pc.record("PA/ee2e0001").expect("e2");
    assert_eq!(again["rejectedBefore"]["id"], "eeee0001");
    assert_eq!(proofs(&pc, "user/ffff0001"), [CH3]);
    let waits = pc.record(&format!("PA/{L2}")).expect("g");
    let left = waits["waiting"][0]["items"].as_array().expect("its items");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["snippet"], two(8).words.as_str());
    assert_eq!(waits["chats"], json!([CH2]));
    let text = pc.home.text(CANDIDATES);
    assert_eq!(
        text.matches("MARK-C1").count(),
        1,
        "e's claim alone: {text}"
    );
    assert!(!text.contains("MARK-VT") && !text.contains("MARK-CR"));
    assert_eq!(pc.keys().len(), lines, "the ledger stays as it is");

    let pc = Pc::of("t40i", &base(), {
        let mut seed = base_seed();
        let said = typed(CH3, 5, "MARK-C3 only here");
        let claim = Claim::new("jjjj0001", "convention", "a claim", &[said]);
        seed.push(claim.with("project", crate::nodes::PB.into()).put("PB"));
        seed
    });
    assert!(pc.home.has("candidates/PB.json"), "the control");
    deleted(&pc, CH3, &[], &[]);
    assert!(!pc.home.has("candidates/PB.json"), "i: its last item");
}

#[test]
fn t40_what_goes_from_the_waiting_list() {
    let claim = Claim::new("aaaa0001", "preference", "a claim", &[one(1)]);
    let claim = claim.with("item", "w0000005".into());
    let mut seed = waiting("w0000004", "MARK-C1 the first", &one(3), None);
    seed.extend(waiting(
        "w0000005",
        "MARK-C1 the second",
        &one(1),
        Some("aaaa0001"),
    ));
    seed.push(claim.put("PA"));
    let mut pc = behind_two("t40p", |_| {}, seed);
    let before = pc.waits("w0000005").expect("an item");
    deleted(&pc, CH1, &[], &["w0000004"]);
    let check = |pc: &Pc| {
        assert!(pc.waits("w0000004").is_none());
        let left = pc.home.text("ledger.jsonl");
        let left: Vec<_> = left
            .lines()
            .filter(|line| line.contains("pendingLeft"))
            .collect();
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(left[0].contains("w0000004") && left[0].contains("chatDeleted"));
        let mut want = before.clone();
        want.remove("candidate");
        assert_eq!(pc.waits("w0000005"), Some(want));
        assert!(pc.record("PA/aaaa0001").is_none());
    };
    check(&pc);
    pc.restart();
    check(&pc);
}

/// Writes the two traces of a run: a line of CH1, one of CH2, a debate on both and one on neither's.
fn traces(pc: &Pc, run: &RunId) -> String {
    let kept = traced("part:b", &[CH2], "MARK-C2 a part");
    let lines = [
        traced("part:a", &[CH1], "MARK-C1 a part"),
        kept.clone(),
        traced("both", &[CH1, CH2], "MARK-C1 with the second"),
    ];
    let end = traced("none", &[], "of no chat");
    for file in TRACES {
        let name = format!("runs/{run}/{file}");
        pc.home.write(&name, format!("{}{end}", lines.concat()));
        pc.home.write(
            &format!("{name}.torn"),
            "{\"v\":1,\"key\":\"x\",\"text\":\"MARK-C1 ha",
        );
    }
    format!("{kept}{end}")
}

#[test]
fn t40_what_goes_from_the_traces() {
    let mut pc = behind_two("t40t", |_| {}, Vec::new());
    let applied = pc.night(1, |t| t.promote("PA/pnpm0001"));
    pc.set("2026-12-24T17:10:00Z");
    let run = pc.w().begin(Trigger::Schedule).expect("begin");
    let open = run.id().clone();
    drop(run);
    pc.close();
    let want = traces(&pc, &applied);
    traces(&pc, &open);
    for file in TRACES {
        let name = format!("runs/{applied}/{file}");
        let torn = format!(
            "{}{{\"v\":1,\"key\":\"y\",\"chats\":[\"{CH1}",
            pc.home.text(&name)
        );
        pc.home.write(&name, torn);
    }
    pc.open();
    pc.w().recover().expect("the start");
    let note = pc.home.text(&format!("runs/{applied}/note.json"));
    assert!(pc.found("MARK-C1").len() >= 4, "the control");
    deleted(&pc, CH1, &[], &[]);
    for run in [&applied, &open] {
        for file in TRACES {
            let name = format!("runs/{run}/{file}");
            assert_eq!(pc.home.text(&name), want, "{name}");
            assert!(!pc.home.has(&format!("{name}.torn")), "{name}");
        }
    }
    assert_eq!(pc.home.text(&format!("runs/{applied}/note.json")), note);
    assert_eq!(pc.found("MARK-C1"), [""; 0]);
    pc.restart();
    let run = pc.w().begin(Trigger::Schedule).expect("begin");
    assert_eq!(run.id(), &open, "the open run goes on");
    let stored = run.stored(svapna_dream::Trace::Observations, "part:b");
    let stored = stored.expect("a read").expect("CH2's answer");
    assert_eq!(stored["text"], "MARK-C2 a part");
    let gone = run.stored(svapna_dream::Trace::Observations, "part:a");
    assert!(gone.expect("a read").is_none());
}

#[test]
fn t42_ticks() {
    let pinned = |t: &mut Files| {
        t.edit(&live(L1), |node| {
            (node.pinned, node.protected) = (true, true);
            node.links = links(["kkkk0001"]);
        });
        t.add(&live("kkkk0001"), convention("A child of it", &[two(5)]));
    };
    let pc = behind_two("t42a", pinned, Vec::new());
    let before = pc.files();
    deleted(&pc, CH1, &[], &[]);
    let after = pc.files();
    for node in [L1, L2] {
        let path = full(&live(node));
        assert!(after.0[&path] == before.0[&path], "a: {node}");
    }

    let pc = behind_two("t42b", pinned, Vec::new());
    let l2 = pc.files().0[&full(&live(L2))].clone();
    let was = commits(&pc);
    deleted(&pc, CH1, &[L1], &[]);
    assert_eq!(commits(&pc), was + 1);
    assert_eq!(reasons(&pc, &stone(L1)), [DeleteReason::UserDeleted], "b");
    assert!(pc.has(&live("kkkk0001")), "e: the child stays");
    let above = pc.files().node(&live(IDX)).links;
    assert!(above.iter().any(|link| link.to == id("kkkk0001")), "e");
    assert!(pc.files().0[&full(&live(L2))] == l2);
    let message = pc.home.lab.message(pc.w().at());
    let trailer = format!("Svapna-Chat-Deleted: {CH1}");
    assert!(message.contains(&trailer), "{message}");

    let pc = behind_two("t42c", |_| {}, Vec::new());
    let chat = ChatId::parse(CH1).expect("a chat");
    let purge = ticks(&pc, &chat, &[L1, L2]).expect("the ticks");
    pc.acts(Action::Edit, |t| crate::user::edit(t, &live(L1)));
    pc.acts(Action::Delete, |t| {
        crate::user::take_out(t, &live(L2), DeleteReason::UserRejected);
    });
    pc.delete_with(&chat, purge);
    pc.clean();
    assert!(!pc.w().purge_waits(), "c, d");
    assert_eq!(reasons(&pc, &stone(L1)), [DeleteReason::UserDeleted], "c");
    assert_eq!(reasons(&pc, &stone(L2)), [DeleteReason::UserRejected], "d");
}

fn ticks(pc: &Pc, chat: &ChatId, memories: &[&str]) -> Result<Purge, Refused> {
    let own: Vec<String> = memories.iter().map(|id| (*id).to_owned()).collect();
    pc.view(|view| view.ticked(&pc.store, chat, (&own, &[])))
}

#[test]
fn t42_f_g_h_many_and_wrong_ones() {
    let node = |n: usize| format!("m{n:07}");
    let more = |t: &mut Files| {
        t.add(&live("kkkk0001"), heading_of("Many"));
        t.join("PA/root", links(["kkkk0001"]));
        for n in 0..60 {
            let said = one(1).span(n % 3);
            t.add(&live(&node(n)), convention(&format!("Memory {n}"), &[said]));
        }
        for part in 0..4 {
            let index = format!("kkkk100{part}");
            t.add(&live(&index), heading_of(&index));
            t.join(&live("kkkk0001"), links([index.as_str()]));
            for n in part * 15..(part + 1) * 15 {
                t.join(&live(&index), links([node(n).as_str()]));
            }
        }
    };
    let pc = behind_two("t42f", more, Vec::new());
    let chat = ChatId::parse(CH1).expect("a chat");
    let texts = pc.home.files();
    for wrong in [TESTS, OWN, IDX, "zzzz0001", "no id"] {
        let got = ticks(&pc, &chat, &[L1, wrong]);
        assert!(
            matches!(got, Err(Refused::InvalidParams)),
            "{wrong}: {got:?}"
        );
    }
    assert!(!pc.is_deleted(&chat), "the chat is there");
    assert_eq!(pc.home.files(), texts);
    let all: Vec<String> = (0..60).map(node).collect();
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let purge = ticks(&pc, &chat, &all).expect("the ticks");
    pc.night(3, |t| t.evidence("PA/tests001", slice::from_ref(&one(9))));
    let was = commits(&pc);
    pc.delete_with(&chat, purge);
    pc.clean();
    assert_eq!(commits(&pc), was + 1, "f: one commit");
    for one in all {
        assert_eq!(
            reasons(&pc, &stone(one)),
            [DeleteReason::UserDeleted],
            "{one}"
        );
    }
    assert!(
        pc.has(&live(TESTS)) && pc.has(&live(L1)),
        "h: never offered"
    );
}

fn heading_of(title: &str) -> NodeFile {
    crate::mem::index(title, Kind::ProjectConvention, Vec::new())
}

#[test]
fn t38_what_the_dialog_is_given() {
    let more = |t: &mut Files| {
        t.add(
            &live("ch3c0001"),
            convention("Its snippet was pushed out", &[two(3)]),
        );
        t.join(&live(IDX), links(["ch3c0001"]));
        t.add(&bench("ch5e0001"), convention("Hidden as stale", &[one(5)]));
        t.add(&bench("ch6b0001"), convention("On the bench", &[one(6)]));
        t.add(
            &bench("ch7b0001"),
            convention("Of both, on the bench", &[one(7), two(7)]),
        );
    };
    let mut also = vec![
        score("ch3c0001", 40_000),
        one(3).line("ch3c0001"),
        two(3).line("ch3c0001"),
        bench_line("ch5e0001", BenchState::Stale, "2026-12-20"),
        one(5).line("ch5e0001"),
        Claim::new("cand0001", "convention", "a claim", &[one(8)]).put("PA"),
        Claim::new("cand0002", "convention", "a claim", &[one(9)]).put("PA"),
        rejected("cand0003"),
    ];
    let of_both = convention("Of both, on the bench", &[one(7), two(7)]);
    also.extend(on_the_bench(
        "ch6b0001",
        &convention("On the bench", &[one(6)]),
        &[one(6)],
    ));
    also.extend(on_the_bench("ch7b0001", &of_both, &[one(7), two(7)]));
    also.extend(waiting("w0000004", "MARK-C1 the first", &one(1), None));
    also.extend(waiting("w0000005", "MARK-C1 the second", &one(2), None));
    let pc = behind_two("t38", more, also);
    let run = pc.night(1, |t| t.evidence("PA/tests001", &[two(9)]));
    let line = traced("part:a", &[CH1], "MARK-C1 a part");
    pc.home.write(&format!("runs/{run}/{}", TRACES[0]), line);
    pc.task(&one(1));
    let (files, texts) = (pc.files(), pc.home.files());
    let chat = ChatId::parse(CH1).expect("a chat");
    let shown = pc.view(|view| view.chat_deletes(&pc.store, &chat));
    let shown = shown.expect("a preview");
    let mut listed: Vec<_> = shown
        .memories
        .iter()
        .map(|one| (one.id.as_str(), one.stale))
        .collect();
    listed.sort_unstable();
    let want = [
        (L1, false),
        (L2, false),
        ("ch3c0001", false),
        ("ch5e0001", true),
    ];
    assert_eq!(listed, want);
    assert!(shown.memories.iter().all(|one| one.title.is_some()));
    let items: Vec<_> = shown
        .items
        .iter()
        .map(|one| (one.id.as_str(), one.text.as_str()))
        .collect();
    let want = [
        ("w0000004", "MARK-C1 the first"),
        ("w0000005", "MARK-C1 the second"),
    ];
    assert_eq!(items, want);
    let goes = (shown.goes.candidates, shown.goes.benched, shown.goes.lines);
    assert_eq!(goes, (2, 1, 1));
    let want = [
        ChatStays::NotTicked,
        ChatStays::History,
        ChatStays::StartRecords,
        ChatStays::OtherChats,
        ChatStays::Rejections,
        ChatStays::Tombstones,
        ChatStays::TaskRecords,
    ];
    assert_eq!(shown.stays, want);
    assert!(pc.files() == files);
    assert_eq!(pc.home.files(), texts, "a preview changes nothing");
}

#[test]
fn t71_after_a_fresh_start_nothing_that_was_live_goes_unasked() {
    for fresh_first in [Some(true), Some(false), None] {
        let files = base().with(|t| {
            t.add(&live("ptrz0002"), convention("Hidden as stale", &[one(1)]));
            t.join(&live(IDX), links(["ptrz0002"]));
            let kept = convention("The user edited it", &[one(2)]);
            t.add(
                &bench("kepd0001"),
                NodeFile {
                    protected: true,
                    ..kept
                },
            );
            t.add(&bench("bbbb0001"), convention("On probation", &[one(3)]));
            t.add(&bench("bbbb0002"), convention("Of both", &[one(4), two(4)]));
        });
        let mut seed = base_seed();
        seed.push(bench_line("ptrz0002", BenchState::Stale, "2026-12-20"));
        let row = [("ptrz0002", vec![one(1)]), ("kepd0001", vec![one(2)])];
        for (node, said) in row {
            seed.extend(said.iter().map(|one| one.line(node)));
        }
        for (node, said) in [
            ("bbbb0001", vec![one(3)]),
            ("bbbb0002", vec![one(4), two(4)]),
        ] {
            seed.extend(on_the_bench(node, &files.node(&bench(node)), &said));
            let claim = Claim::new(node, "convention", "a claim", &said);
            seed.push(claim.benched(false).put("PA"));
        }
        let pc = Pc::of("t71", &files, seed);
        pc.dream_moves(|t| {
            let hidden = t.node(&live("ptrz0002"));
            t.unlink("ptrz0002");
            t.gone(&live("ptrz0002"));
            t.add(&bench("ptrz0002"), hidden);
        });
        pc.outside(|t| t.add(&bench("wtsd0001"), convention("From outside", &[one(5)])));
        let before = pc.files();
        let row = format!("{fresh_first:?}");
        if fresh_first == Some(true) {
            pc.fresh();
        }
        pc.delete_chat(CH1, &[], &[]).expect("the delete");
        if fresh_first == Some(false) {
            pc.fresh();
        }
        pc.clean();
        assert!(!pc.w().purge_waits(), "{row}");
        let after = pc.files();
        let is_old = fresh_first.is_some();
        let outside = (!is_old).then_some("wtsd0001");
        for node in ["ptrz0002", "kepd0001"].into_iter().chain(outside) {
            let path = full(&bench(node));
            assert!(
                after.0.get(&path) == Some(&before.0[&path]),
                "{row}: {node}"
            );
        }
        for node in ["bbbb0001"].into_iter().chain(is_old.then_some("wtsd0001")) {
            let reasons = reasons(&pc, &stone(node));
            assert_eq!(reasons, [DeleteReason::Dropped], "{row}: {node}");
        }
        assert_eq!(
            after.node(&bench("bbbb0002")).evidence,
            [two(4).evidence()],
            "{row}"
        );
    }
}

#[test]
fn t72_a_damaged_trace_of_a_night_that_is_over() {
    let no_chats = "{\"v\":1,\"key\":\"z\",\"text\":\"MARK-C1 damaged\"}\n";
    let not_utf8: &[u8] = b"{\"v\":1,\"key\":\"z\",\"text\":\"MARK-C1 \xff\xfe\"}\n";
    let rows: [(&str, &[u8]); 5] = [
        ("a", b"MARK-C1 no json at all\n"),
        ("b", no_chats.as_bytes()),
        ("c", b"{\"v\":1,\"key\":\"z\",\"text\":\"MARK-C1 hal"),
        ("d", not_utf8),
        (
            "e",
            b"{\"v\":2,\"key\":\"z\",\"words\":\"MARK-C1 newer\"}\n",
        ),
    ];
    for (row, damage) in rows {
        for is_open in [false, true] {
            let mut pc = behind_two("t72", |_| {}, Vec::new());
            let run = if is_open {
                pc.set("2026-12-24T17:10:00Z");
                let run = pc.w().begin(Trigger::Schedule).expect("begin");
                run.id().clone()
            } else {
                pc.night(1, |t| t.evidence("PA/tests001", &[two(9)]))
            };
            pc.close();
            let first = traced("part:b", &[CH2], "MARK-C2 a part");
            let theirs = traced("part:a", &[CH1], "MARK-C1 a part");
            let last = traced("part:c", &[CH2], "MARK-C2 another");
            let mut bytes = [first.as_bytes(), theirs.as_bytes()].concat();
            if row == "c" {
                bytes.extend(last.as_bytes());
                bytes.extend(damage);
            } else {
                bytes.extend(damage);
                bytes.extend(last.as_bytes());
            }
            let name = format!("runs/{run}/observations.jsonl");
            pc.home.write(&name, &bytes);
            pc.open();
            let _ = pc.w().recover();
            let bytes = std::fs::read(pc.home.file(&name)).expect("the trace");
            pc.set("2026-12-25T06:30:00Z");
            if is_open && row != "c" {
                // Dream state can't be read, so the dialog had no list.
                let chat = ChatId::parse(CH1).expect("a chat");
                pc.delete_with(&chat, svapna_store::Purge::default());
            } else {
                pc.delete_chat(CH1, &[L1], &[]).expect("the delete");
            }
            pc.clean();
            let now = std::fs::read(pc.home.file(&name)).expect("the trace");
            let waits = row == "e" || (is_open && row != "c");
            assert_eq!(pc.w().purge_waits(), waits, "{row}, open: {is_open}");
            if waits {
                assert!(now == bytes, "{row}, open: {is_open}: not written over");
                continue;
            }
            // The night's own line on what it spent rests on no chat.
            let now = String::from_utf8_lossy(&now);
            let now = now
                .split_inclusive('\n')
                .filter(|line| !line.contains("spend:"));
            assert_eq!(now.collect::<String>(), format!("{first}{last}"), "{row}");
            assert!(!pc.has(&live(L1)), "{row}");
            assert_eq!(pc.found("MARK-C1"), [""; 0], "{row}");
            if !is_open {
                pc.night(3, |t| t.promote("PA/pnpm0001"));
            }
        }
    }
}

#[test]
fn t77_a_waiting_item_that_wasnt_ticked_stays() {
    let start = |label: &str| {
        let mut seed = waiting("w0000005", "MARK-C1 the second", &one(1), None);
        seed.push(one(1).line(L1));
        let pc = behind_two(label, |_| {}, seed);
        pc.night(3, |t| {
            let said = [one(1)];
            let claim = Claim::new("bbbb0001", "convention", "a claim", &said);
            let claim = claim.with("item", "w0000005".into()).benched(false);
            let mut item = waiting("w0000005", "MARK-C1 the second", &one(1), Some("bbbb0001"));
            t.events.extend(item.pop());
            t.bench(
                "PA/bbbb0001",
                convention("On the bench", &said),
                &said,
                &claim,
            );
        });
        pc.set("2026-12-26T02:30:00Z");
        pc
    };
    for ticked in [false, true] {
        let mut pc = start("t77");
        let ticks: &[&str] = if ticked { &[L1] } else { &[] };
        deleted(&pc, CH1, ticks, &[]);
        let check = |pc: &Pc| {
            assert_eq!(reasons(pc, &stone("bbbb0001")), [DeleteReason::Dropped]);
            assert_eq!(pc.has(&live(L1)), !ticked);
            let item = pc.waits("w0000005").expect("it stays");
            assert_eq!(item["text"], "MARK-C1 the second");
            assert!(!item.contains_key("candidate"), "{item:?}");
            let left = "pendingLeft:w0000005".to_owned();
            assert!(!pc.keys().contains(&left));
        };
        check(&pc);
        pc.restart();
        check(&pc);
        pc.night(4, |t| t.evidence("PA/tests001", &[two(9)]));
        check(&pc);
    }
    let left = "pendingLeft:w0000005".to_owned();
    let pc = start("t77r");
    pc.reject("PA/bbbb0001");
    assert!(pc.waits("w0000005").is_none() && pc.keys().contains(&left));
    let pc = start("t77u");
    pc.undo().expect("the undo");
    assert!(pc.waits("w0000005").is_none() && pc.keys().contains(&left));
}

#[test]
fn t46_retention_takes_only_the_chat() {
    let claim = Claim::new("cand0001", "convention", "a claim", &[one(4), two(4)]);
    let pc = behind_two("t46", |_| {}, vec![claim.put("PA")]);
    let (files, texts) = (pc.files(), pc.home.files());
    let chat = ChatId::parse(CH1).expect("a chat");
    pc.store.delete_chat(&chat).expect("the retention");
    pc.w().know_deleted(&pc.store).expect("the deleted chats");
    assert!(!pc.w().purge_waits());
    pc.clean();
    assert!(pc.files() == files);
    assert_eq!(pc.home.files(), texts);
    deleted(&pc, CH2, &[], &[]);
    let left = pc.home.text(CANDIDATES);
    assert!(
        left.contains("MARK-C1") && !left.contains("MARK-C2"),
        "{left}"
    );
}

#[test]
fn t41_the_order_of_a_cleaning() {
    let claim = Claim::new("cand0001", "convention", "a claim", &[one(4), two(4)]);
    let pc = behind_two("t41", |_| {}, vec![claim.put("PA")]);
    let run = pc.night(1, |t| t.evidence("PA/tests001", &[two(9)]));
    let line = traced("part:a", &[CH1], "MARK-C1 a part");
    pc.home.write(&format!("runs/{run}/{}", TRACES[0]), line);
    let chat = ChatId::parse(CH1).expect("a chat");
    let purge = ticks(&pc, &chat, &[L1]).expect("the ticks");
    pc.delete_with(&chat, purge);
    let hidden = pc.w().hidden_memories();
    assert!(hidden.contains(&id(L1)), "hidden before the cleaning");
    assert!(pc.is_deleted(&chat), "the chat went first");
    pc.seam().take();
    pc.clean();
    let log = plain(&pc.seam().take());
    let first = |what: &str| {
        let at = log.iter().position(|line| line.contains(what));
        at.unwrap_or_else(|| panic!("no {what} in {log:#?}"))
    };
    let memory = first("memory RefMoved");
    assert!(first("candidates/PA.json") < memory, "{log:#?}");
    assert!(first("observations.jsonl") < memory, "{log:#?}");
    let commits = log.iter().filter(|line| line.contains("memory RefMoved"));
    assert_eq!(commits.count(), 1);
}

#[test]
fn t43_what_cant_be_cleaned_waits() {
    for (row, damage) in [("b", "damaged"), ("c", "{\"v\":2,\"items\":[]}")] {
        let mut pc = behind_two("t43", |_| {}, {
            let claim = Claim::new("cand0001", "convention", "a claim", &[one(4)]);
            let mut seed = waiting("w0000004", "MARK-C1 the first", &one(3), None);
            seed.push(claim.put("PA"));
            seed
        });
        let chat = ChatId::parse(CH1).expect("a chat");
        let whole = pc.home.text(CANDIDATES);
        let own = |all: &[&str]| all.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        let (memories, items) = (own(&[L1]), own(&["w0000004"]));
        let purge = pc.view(|view| view.ticked(&pc.store, &chat, (&memories, &items)));
        let purge = purge.expect("the ticks");
        pc.close();
        pc.home.write(CANDIDATES, damage);
        pc.open();
        assert!(pc.w().recover().is_err(), "{row}");
        let before = pc.files();
        pc.delete_with(&chat, purge);
        pc.clean();
        assert!(pc.is_deleted(&chat), "{row}: the chat is gone");
        assert!(pc.w().purge_waits(), "{row}");
        assert!(pc.w().hidden_memories().contains(&id(L1)), "{row}");
        assert_eq!(pc.home.text(CANDIDATES), damage, "{row}: not written over");
        assert!(pc.files() == before, "{row}: memory comes last");
        assert!(pc.w().begin(Trigger::Schedule).is_err(), "{row}: no run");
        pc.home.fc.forward(Duration::from_hours(31 * 24));
        pc.store.purge_expired_deleted_chats();
        let left = pc.store.deleted_chats().expect("the deleted chats");
        assert!(left[0].purge.is_some(), "{row}: day 31");
        pc.close();
        pc.home.write(CANDIDATES, &whole);
        pc.open();
        pc.w().recover().expect("the start");
        pc.clean();
        assert!(!pc.w().purge_waits(), "{row}");
        assert!(
            !pc.has(&live(L1)) && pc.waits("w0000004").is_none(),
            "{row}"
        );
        assert_eq!(pc.found("MARK-C1"), [""; 0], "{row}");
        assert_eq!(pc.store.purge_expired_deleted_chats(), 1, "{row}");
    }
}

/// Row f, as far as the commit goes: a night that read the chat before it was deleted writes nothing.
#[test]
fn t44_f_no_commit_while_a_cleaning_waits() {
    let mut pc = behind_two("t44", |_| {}, Vec::new());
    let (head, before) = (pc.w().at(), pc.files());
    let said = [one(4)];
    let (_, end, _) = pc.try_night(night_time(3), |t| {
        let claim = Claim::new(NEW, "convention", "a claim", &said);
        let file = convention("MARK-C1 told by the first", &said);
        t.bench(&format!("PA/{NEW}"), file, &said, &claim.benched(false));
        pc.delete_chat(CH1, &[L1], &[]).expect("the delete");
    });
    assert!(matches!(end, Err(DreamError::ChatGone)), "{end:?}");
    assert_eq!(pc.w().at(), head);
    assert!(pc.files() == before);
    assert!(pc.w().purge_waits(), "the cleaning is still to come");
    pc.restart();
    assert!(!pc.w().purge_waits());
    assert_eq!(pc.found("MARK-C1"), [""; 0]);
    let (_, end, _) = pc.try_night(night_time(4), |t| {
        let said = [two(4)];
        let claim = Claim::new(NEW, "convention", "a claim", &said);
        let file = convention("Told by the second", &said);
        t.bench(&format!("PA/{NEW}"), file, &said, &claim.benched(false));
    });
    end.expect("the next night");
    assert!(pc.has(&bench(NEW)));
}

#[test]
fn t65_a_fresh_start_doesnt_drop_a_cleaning() {
    let claim = Claim::new("cand0001", "convention", "a claim", &[one(4)]);
    let mut pc = behind_two("t65", |_| {}, vec![claim.put("PA")]);
    let chat = ChatId::parse(CH1).expect("a chat");
    let purge = ticks(&pc, &chat, &[L1]).expect("the ticks");
    let was = commits(&pc);
    pc.close();
    pc.home.write(CANDIDATES, "MARK-C1 damaged");
    pc.open();
    assert!(pc.w().recover().is_err());
    pc.delete_with(&chat, purge);
    pc.clean();
    assert!(pc.w().purge_waits());
    pc.fresh();
    let old = || {
        let all = std::fs::read_dir(&pc.home.lab.home).expect("the home");
        let names = all.map(|one| one.expect("an entry").file_name());
        let names = names.map(|name| name.to_string_lossy().into_owned());
        names
            .filter(|name| name.starts_with("dreams.broken-"))
            .count()
    };
    assert_eq!(old(), 1, "the old folder is there");
    pc.clean();
    assert!(!pc.w().purge_waits());
    assert_eq!(old(), 0, "and goes whole");
    assert_eq!(commits(&pc), was + 1);
    assert!(!pc.has(&live(L1)) && pc.has(&live(L2)));
    let left = pc.store.deleted_chats().expect("the deleted chats");
    assert!(left[0].purge.is_none());
    pc.night(3, |t| t.evidence("PA/tests001", &[two(9)]));
}

#[test]
fn t66_after_a_fresh_start_memories_are_found_by_their_hashes() {
    let same = typed(CH2, 6, "MARK-C1 from the first chat");
    let fact = one(3).from(Source::HarnessFact);
    let line = Evidence {
        hash: Evidence::hash_of_item(&project_id("PA"), "bx000001"),
        project: project_id("PA"),
        ..typed(CH3, 9, "MARK-BX a line of the box").evidence()
    };
    let pushed: Vec<Said> = (1..=5)
        .map(|n| two(9).span(n % 3).on(&format!("2026-12-2{n}")))
        .collect();
    let rows: [(&str, Vec<Said>, bool); 8] = [
        ("aaaa0001", vec![one(1)], true),
        ("bbbb0001", vec![one(2), two(2)], true),
        ("cccc0001", vec![fact.clone()], true),
        (
            "dddd0001",
            vec![one(4).from(Source::UserReply), two(4)],
            true,
        ),
        ("eeee0001", vec![same], false),
        ("hhhh0001", vec![one(5)], true),
        ("jjjj0002", vec![two(5)], true),
        ("jjjj0001", pushed[..3].to_vec(), false),
    ];
    let mut files = base().with(|t| {
        for (node, said, _) in &rows {
            let title = format!("Memory {node}");
            let kind = if *node == "cccc0001" {
                Kind::AiFailure
            } else {
                Kind::ProjectConvention
            };
            t.add(&live(node), memory(&title, kind, said));
            t.join(&live(IDX), links([*node]));
        }
        let mut boxed = by_user("From the box");
        boxed.evidence = vec![line.clone()];
        t.add(&live("ffff0001"), boxed);
        t.join(&live(IDX), links(["ffff0001"]));
    });
    files = files.with(|t| t.gone(&bench(NEW)));
    let mut seed: Vec<Change> = SCORES.iter().map(|(node, at)| score(node, *at)).collect();
    for (node, said, _) in &rows {
        seed.push(score(node, 40_000));
        seed.extend(said.iter().map(|one| one.line(node)));
    }
    seed.push(one(6).line("jjjj0001"));
    let more = |pc: &Pc| {
        pc.change(vec![one(7).line("hhhh0001"), one(8).line("jjjj0002")]);
    };
    for is_fresh in [true, false] {
        let pc = Pc::of("t66", &files, seed.clone());
        pc.task(&fact);
        if is_fresh {
            pc.fresh();
        }
        more(&pc);
        let chat = ChatId::parse(CH1).expect("a chat");
        let shown = pc.view(|view| view.chat_deletes(&pc.store, &chat));
        let shown = shown.expect("a preview");
        let mut listed: Vec<_> = shown.memories.iter().map(|one| one.id.as_str()).collect();
        listed.sort_unstable();
        let want = rows
            .iter()
            .filter(|(node, _, is)| *is || (!is_fresh && *node == "jjjj0001"));
        let mut want: Vec<_> = want.map(|(node, ..)| *node).collect();
        want.sort_unstable();
        assert_eq!(listed, want, "fresh: {is_fresh}");
        let before = pc.files();
        deleted(&pc, CH1, &["aaaa0001"], &[]);
        assert_eq!(
            reasons(&pc, &stone("aaaa0001")),
            [DeleteReason::UserDeleted]
        );
        let after = pc.files();
        for node in want.iter().filter(|node| **node != "aaaa0001") {
            let path = full(&live(node));
            assert!(after.0[&path] == before.0[&path], "{node}");
        }
    }
}

#[test]
fn t39_a_chat_whose_messages_have_no_spans() {
    let old = "3e0a4f85-7d60-4c31-ae94-af501b2c3d55";
    let users = |message| typed(old, message, "MARK-C4 words");
    let agents = |message| typed(old, message, "MARK-C4 seeds live there").from(Source::Repo);
    let rows = [
        ("the user's", vec![users(1)], None),
        ("the agent's", vec![agents(2)], None),
        ("both", vec![users(1), agents(2)], None),
        (
            "one of another chat",
            vec![agents(2), two(9).from(Source::Repo)],
            Some(1),
        ),
        ("the user's and another's", vec![users(1), two(9)], Some(1)),
    ];
    for (row, said, left) in rows {
        let file = if said.iter().any(|one| one.source == Source::Repo) {
            pointer("Where the other seeds are", "src/other.rs")
        } else {
            convention("Other words", &said)
        };
        let evidence = said.iter().map(Said::evidence).collect();
        let files = base().with(|t| t.add(&bench("pppp0001"), NodeFile { evidence, ..file }));
        let mut seed = base_seed();
        seed.extend(on_the_bench(
            "pppp0001",
            &files.node(&bench("pppp0001")),
            &said,
        ));
        let claim = Claim::new("pppp0001", "convention", "a claim", &said);
        seed.push(claim.benched(false).put("PA"));
        let pc = Pc::of("t39s", &files, seed);
        pc.chat(old, "PA", 0);
        let chat = ChatId::parse(old).expect("a chat");
        for (role, text) in [
            ("user", "MARK-C4 words"),
            ("assistant", "MARK-C4 seeds live there"),
        ] {
            let record = json!({ "role": role, "text": text });
            let record = record.as_object().expect("an object");
            pc.store.append_message(&chat, record).expect("a message");
        }
        deleted(&pc, old, &[], &[]);
        assert!(!pc.is_live("MARK-C4"), "{row}");
        if let Some(left) = left {
            assert_eq!(
                pc.files().node(&bench("pppp0001")).evidence.len(),
                left,
                "{row}"
            );
        } else {
            assert_eq!(
                reasons(&pc, &stone("pppp0001")),
                [DeleteReason::Dropped],
                "{row}"
            );
        }
    }
}
