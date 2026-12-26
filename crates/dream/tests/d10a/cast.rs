//! The memories, chats and items of the fixtures BASE and FULLNIGHT.

use serde_json::{Value, json};
use svapna_dream::grouping::Candidate;
use svapna_dream::{BenchState, Change, Event, Item, ItemStore, Origin};
use svapna_memory::{Date, Evidence, Kind, NodeFile, Scope, Source};
use svapna_store::ChatId;

use crate::build::{Files, code_ref, opens, project_id, scope_of};
use crate::home::{CH1, CH2, CH3};
use crate::lab::{by_user, day, name};
use crate::mem::{dreamt, heading};
use crate::nodes::{id, stamp};

pub const IDX: &str = "cnvx0001";
pub const PIDX: &str = "prfx0001";
pub const FADE: &str = "fade0001";
pub const KID: &str = "kdgt0001";
pub const TESTS: &str = "tests001";
pub const PTR: &str = "ptrz0001";
pub const ROOTP: &str = "rtpf0001";
pub const OWN: &str = "wnqs0001";
pub const NEW: &str = "pnpm0001";
pub const WAIT: &str = "cmmt0001";
pub const HOLD: &str = "psh00001";
/// The waiting item WAIT comes from.
pub const ITEM: &str = "w0000002";

/// The file whose code PTR points at.
pub const SEEDS: &str = "src/seeds.rs";

/// Something said in a chat.
#[derive(Clone, Debug)]
pub struct Said {
    pub chat: ChatId,
    pub message: u64,
    pub span: usize,
    pub source: Source,
    pub words: String,
    pub day: Date,
    pub task: String,
}

/// The id of the task a message of a chat belongs to.
pub fn task_of(chat: &str, message: u64) -> String {
    format!("{}-0000-4000-8000-{message:012}", &chat[..8])
}

/// Words the user typed.
pub fn typed(chat: &str, message: u64, words: &str) -> Said {
    Said {
        chat: ChatId::parse(chat).expect("a chat"),
        message,
        span: 0,
        source: Source::UserTyped,
        words: words.to_owned(),
        day: day("2026-12-20"),
        task: task_of(chat, message),
    }
}

impl Said {
    pub fn from(self, source: Source) -> Self {
        Self { source, ..self }
    }

    pub fn span(self, span: usize) -> Self {
        Self { span, ..self }
    }

    pub fn on(self, on: &str) -> Self {
        let day = day(on);
        Self { day, ..self }
    }

    fn project(&self) -> &'static str {
        if self.chat.as_str() == CH3 {
            "PB"
        } else {
            "PA"
        }
    }

    pub fn evidence(&self) -> Evidence {
        let hash = match self.source {
            Source::HarnessFact => Evidence::hash_of_fact(&self.chat, &self.task),
            _ => Evidence::hash_of_words(&self.chat, self.message, self.span),
        };
        Evidence {
            date: self.day.clone(),
            hash,
            source: self.source,
            project: project_id(self.project()),
            snippet: self.words.clone(),
            question: (self.source == Source::UserReply).then(|| "Shall I?".to_owned()),
        }
    }

    const fn origin(&self) -> Origin {
        match self.source {
            Source::UserReply => Origin::Reply,
            Source::HarnessFact => Origin::Fact,
            Source::UserPasted => Origin::Pasted,
            Source::UserTyped => Origin::Typed,
            Source::Repo | Source::ToolOutput => Origin::Agent,
        }
    }

    /// The ledger's line about it.
    pub fn line(&self, node: &str) -> Change {
        Change::Event {
            key: format!("source:{node}:t:{}", self.task),
            event: Event::Source {
                node: id(node),
                chat: self.chat.clone(),
                task: Some(self.task.clone()),
                message: self.message,
                day: self.day.clone(),
                origin: self.origin(),
            },
        }
    }

    /// The same as a candidate keeps it.
    pub fn proof(&self) -> Value {
        let sent = format!("{}T06:00:00.000Z", self.day.as_str());
        let place = json!({
            "chat": self.chat.as_str(), "task": self.task,
            "message": self.message, "span": self.span,
        });
        json!({
            "place": place, "sent": sent, "first": sent, "day": self.day.as_str(),
            "origin": self.origin(),
            "words": { "snippet": [self.words], "question": null },
            "rule": false, "everywhere": false, "corrects": false, "remembered": false,
        })
    }
}

/// A candidate's record, which a test may change before it is stored.
#[derive(Clone)]
pub struct Claim(pub Value);

impl Claim {
    pub fn new(node: &str, kind: &str, claim: &str, said: &[Said]) -> Self {
        let mut chats: Vec<&str> = said.iter().map(|one| one.chat.as_str()).collect();
        chats.sort_unstable();
        chats.dedup();
        let proofs: Vec<Value> = said.iter().map(Said::proof).collect();
        Self(json!({
            "id": node, "chats": chats, "state": "open", "project": crate::nodes::PA,
            "kind": kind, "claim": claim, "path": null, "appliesWhen": "always",
            "made": "2026-12-20T17:10:00.000Z", "fresh": "2026-12-20", "unseen": false,
            "failed": null, "compared": "2026-12-20T17:10:00.000Z", "proofs": proofs,
            "contradicts": [], "against": [], "debated": null, "text": null,
            "rejectedBefore": null, "rejected": null, "item": null,
        }))
    }

    pub fn with(mut self, key: &str, value: Value) -> Self {
        self.0[key] = value;
        self
    }

    /// The record of its memory on the bench.
    pub fn benched(self, held: bool) -> Self {
        let bench = json!({
            "reach": "project", "held": held, "waits": null, "against": [], "seen": [],
            "unclear": null, "conflicts": [], "sides": [],
        });
        let texts = json!({
            "title": "Accepted", "summary": "Accepted.", "openWhen": "always", "body": "Accepted.",
        });
        let text = json!({ "texts": texts, "kind": self.0["kind"], "held": held });
        let state = json!("benched");
        self.with("state", state)
            .with("bench", bench)
            .with("text", text)
    }

    /// The verdict it was accepted with.
    pub fn accepted(self, reason: &str) -> Self {
        let evidence: [&str; 0] = [];
        let verdict = json!({
            "day": "2026-12-21", "verdict": "accept", "reason": reason, "evidence": evidence,
        });
        self.with("debated", verdict)
    }

    #[track_caller]
    pub fn item(&self) -> Item {
        let known: Candidate = serde_json::from_value(self.0.clone()).expect("a candidate");
        assert_eq!(serde_json::to_value(known).expect("json"), self.0);
        self.0.as_object().expect("an object").clone()
    }

    pub fn put(&self, scope: &str) -> Change {
        let node = self.0["id"].as_str().expect("an id");
        put(ItemStore::Candidates, scope, node, self.item())
    }
}

pub fn put(store: ItemStore, scope: &str, node: &str, item: Item) -> Change {
    let scope = scope_of(scope);
    let id = id(node);
    Change::Put {
        store,
        scope,
        id,
        item,
    }
}

/// An item of the waiting list, said with `/remember`.
pub fn waiting(item: &str, text: &str, said: &Said, candidate: Option<&str>) -> Vec<Change> {
    let mut fields = json!({
        "id": item, "chats": [said.chat.as_str()], "text": text,
        "source": [{ "chat": said.chat.as_str(), "seq": said.message, "span": said.span }],
        "project": crate::nodes::PA, "at": "2026-12-20T06:00:00.000Z",
    });
    if let Some(candidate) = candidate {
        fields["candidate"] = json!(candidate);
    }
    let fields = fields.as_object().expect("an object").clone();
    let added = Change::Event {
        key: format!("pendingAdded:{item}"),
        event: Event::PendingAdded {
            item: id(item),
            project: project_id("PA"),
        },
    };
    vec![added, put(ItemStore::Pending, "PA", item, fields)]
}

/// A dream's memory that rests on these words.
pub fn memory(title: &str, kind: Kind, said: &[Said]) -> NodeFile {
    let first = said.first().map_or(Source::UserTyped, |said| said.source);
    NodeFile {
        evidence: said.iter().map(Said::evidence).collect(),
        created: stamp("2026-12-10T10:00:00Z"),
        updated: stamp("2026-12-10T10:00:00Z"),
        stated: false,
        ..dreamt(title, kind, first)
    }
}

pub fn convention(title: &str, said: &[Said]) -> NodeFile {
    memory(title, Kind::ProjectConvention, said)
}

pub fn preference(title: &str, said: &[Said]) -> NodeFile {
    memory(title, Kind::UserPreference, said)
}

pub fn new_said() -> Vec<Said> {
    vec![
        typed(CH1, 1, "MARK-N1 use pnpm here"),
        typed(CH2, 1, "MARK-N2 pnpm please"),
    ]
}

pub fn wait_said() -> Said {
    typed(CH2, 2, "MARK-W1 short commit messages")
}

pub fn hold_said() -> Said {
    typed(CH2, 3, "MARK-H1 push once the tests pass")
}

pub fn fade_said() -> Said {
    typed(CH2, 4, "MARK-F1 short branch names")
}

/// NEW's file as the debate wrote it.
pub fn new_file() -> NodeFile {
    convention("Use pnpm", &new_said())
}

/// The fixture BASE, with NEW on the bench since NIGHT(-1).
pub fn base() -> Files {
    let mut t = Files::default();
    t.root("user", []);
    t.root("PB", []);
    t.root("PA", [IDX, PIDX, ROOTP, OWN]);
    let more = heading(Kind::ProjectConvention, false, opens([FADE, TESTS, PTR]));
    t.add(&live(IDX), more);
    let links = Vec::new();
    t.add(&live(PIDX), heading(Kind::UserPreference, false, links));
    let fade = convention("Short branch names", &[fade_said()]);
    t.add(&live(FADE), linked(fade, KID));
    let kid = typed(CH2, 5, "MARK-K1 prefix the branch");
    t.add(&live(KID), convention("Branch prefixes", &[kid]));
    let tests = typed(CH2, 6, "MARK-T1 use snapshot tests");
    t.add(&live(TESTS), convention("Snapshot tests", &[tests]));
    t.add(&live(PTR), pointer("Where the seeds are", SEEDS));
    let plain = typed(CH2, 7, "MARK-P1 plain words");
    t.add(&live(ROOTP), preference("Plain words", &[plain]));
    t.add(&live(OWN), by_user("Release steps"));
    t.add(&bench(NEW), new_file());
    t
}

pub fn pointer(title: &str, path: &str) -> NodeFile {
    let seen = typed(CH2, 8, "MARK-S1 seeds").from(Source::Repo);
    NodeFile {
        code_refs: vec![code_ref(path)],
        ..memory(title, Kind::ProjectPointer, &[seen])
    }
}

pub fn linked(node: NodeFile, to: &str) -> NodeFile {
    let links = opens([to]);
    NodeFile { links, ..node }
}

pub fn live(node: &str) -> String {
    format!("PA/nodes/{node}")
}

pub fn bench(node: &str) -> String {
    format!("PA/bench/{node}")
}

pub fn stone(node: &str) -> String {
    format!("PA/tombstones/{node}")
}

/// The scores and the state on the bench of BASE.
pub const SCORES: [(&str, u32); 5] = [
    (FADE, 12_000),
    (KID, 40_000),
    (TESTS, 40_000),
    (PTR, 40_000),
    (ROOTP, 21_000),
];

pub fn score(node: &str, value: u32) -> Change {
    let day = day("2026-12-10");
    let node_id = id(node);
    Change::Event {
        key: format!("scoreSet:{node}:first"),
        event: Event::ScoreSet {
            node: node_id,
            value,
            day,
        },
    }
}

pub fn bench_line(node: &str, state: BenchState, since: &str) -> Change {
    let from = day(since);
    let node_id = id(node);
    Change::Event {
        key: format!("bench:{node}:{state:?}:{since}"),
        event: Event::Bench {
            node: node_id,
            state,
            since: from.clone(),
            from,
            until: None,
        },
    }
}

pub fn scope(at: &str) -> (Scope, svapna_memory::NodeId) {
    name(at)
}
