//! The golden files of format 2, and the values they hold.

use svapna_memory::{
    Author, CodeRef, Date, DeleteReason, Evidence, Format, Kind, MemoryPath, NodeFile, Rel,
    ScopeKind, Source, Tombstone,
};

use crate::build::{full, link, project_id};
use crate::nodes::{id, n_min, sha256, stamp};

pub const G1: &str = include_str!("gold/g1.txt");
pub const G2: &str = include_str!("gold/g2.txt");
pub const G3: &str = include_str!("gold/g3.txt");
pub const G4: &str = include_str!("gold/g4.txt");
pub const G5: &str = include_str!("gold/g5.txt");
pub const T1: &str = include_str!("gold/t1.txt");
pub const T2: &str = include_str!("gold/t2.txt");
pub const T3: &str = include_str!("gold/t3.txt");
pub const T4: &str = include_str!("gold/t4.txt");
pub const T5: &str = include_str!("gold/t5.txt");

pub const CH1: &str = "0193f2a0-0000-7000-8000-0000000000c1";
pub const CH2: &str = "0193f2a0-0000-7000-8000-0000000000c2";
pub const TK1: &str = "0193f2a0-0000-7000-8000-0000000000e1";

/// Each golden file with its name and path.
pub fn all() -> [(&'static str, MemoryPath, &'static str); 10] {
    [
        ("G1", "user/nodes/vb000001", G1),
        ("G2", "PA/nodes/pf000001", G2),
        ("G3", "PA/nodes/pp000001", G3),
        ("G4", "PA/nodes/ph000001", G4),
        ("G5", "PA/nodes/pxc00001", G5),
        ("T1", "PA/tombstones/pg000001", T1),
        ("T2", "user/tombstones/vg000001", T2),
        ("T3", "PA/tombstones/pc000003", T3),
        ("T4", "PA/tombstones/ph000009", T4),
        ("T5", "PA/tombstones/pc000004", T5),
    ]
    .map(|(name, at, text)| (name, full(at), text))
}

fn item(date: &str, of: &str, source: Source, project: &str, snippet: &str) -> Evidence {
    Evidence {
        date: Date::parse(date).expect("a date"),
        hash: sha256(of.as_bytes()),
        source,
        project: project_id(project),
        snippet: snippet.to_owned(),
        question: None,
    }
}

fn dreamt(at: &str, kind: Kind, text: [&str; 3]) -> NodeFile {
    let [title, summary, open_when] = text.map(str::to_owned);
    NodeFile {
        format: Format::Two,
        id: id(at),
        kind,
        scope: ScopeKind::Project,
        title,
        summary,
        open_when,
        author: Author::Dream {
            model: Some("gemini-decision-2".to_owned()),
            dream_logic: "1".to_owned(),
        },
        created: stamp("2026-12-15T22:00:00Z"),
        updated: stamp("2026-12-18T22:00:00Z"),
        ..n_min()
    }
}

pub fn nodes() -> [NodeFile; 5] {
    let typed = Source::UserTyped;
    let first = |seq: u32| format!("{CH1}:{seq}:0");
    let text = [
        "Tests before a commit",
        "Runs the whole test suite before a commit, also for small changes.",
        "about to commit",
    ];
    let words = "run the tests before you commit";
    let g1 = NodeFile {
        scope: ScopeKind::User,
        evidence: vec![
            item("2026-12-10", &first(12), typed, "PA", words),
            item(
                "2026-12-14",
                &format!("{CH2}:3:1"),
                typed,
                "PB",
                "tests first, then commit",
            ),
        ],
        body: "When a change is ready to commit, consider running the tests first.\n".to_owned(),
        ..dreamt("vb000001", Kind::Behavior, text)
    };
    let text = [
        "Snapshot run failed without the flag",
        "The snapshot suite fails when UPDATE isn't set.",
        "running the snapshot suite",
    ];
    let fact = format!("{CH1}:{TK1}:fact");
    let words = "pnpm snap ended with exit code 1";
    let g2 = NodeFile {
        evidence: vec![item("2026-12-12", &fact, Source::HarnessFact, "PA", words)],
        body: "What went wrong: the snapshot suite was run without UPDATE=0.\n".to_owned(),
        ..dreamt("pf000001", Kind::AiFailure, text)
    };
    let text = [
        "Squash before merging",
        "Always squash a branch before it is merged.",
        "merging a branch",
    ];
    let words = "always squash before merging in this project";
    let question = "Should I squash \"fixup\" commits before every merge?";
    let g3 = NodeFile {
        stated: true,
        evidence: vec![
            item("2026-12-11", &first(20), typed, "PA", words),
            Evidence {
                question: Some(question.to_owned()),
                ..item(
                    "2026-12-13",
                    &first(24),
                    Source::UserReply,
                    "PA",
                    "yes, always",
                )
            },
        ],
        ..dreamt("pp000001", Kind::UserPreference, text)
    };
    let text = [
        "Where settings are loaded",
        "The settings file is read in one place.",
        "changing a setting",
    ];
    let words = "pub fn load_config(path: &Path) -> Config";
    let g4 = NodeFile {
        code_refs: vec![CodeRef {
            path: "src/config/load.rs".to_owned(),
            symbol: Some("load_config".to_owned()),
            branch: Some("main".to_owned()),
            commit: "3f9a1c0b77de4a5b6c7d8e9f0a1b2c3d4e5f6071".to_owned(),
        }],
        evidence: vec![item("2026-12-12", &first(31), Source::Repo, "PA", words)],
        ..dreamt("ph000001", Kind::ProjectPointer, text)
    };
    let text = [
        "Project conventions",
        "Rules and habits of this project.",
        "adding or changing code here",
    ];
    let g5 = NodeFile {
        links: vec![link("pc000002", Rel::Open), link("pe000001", Rel::Open)],
        holds: Some(Kind::ProjectConvention),
        author: Author::Dream {
            model: None,
            dream_logic: "1".to_owned(),
        },
        ..dreamt("pxc00001", Kind::Index, text)
    };
    [g1, g2, g3, g4, g5]
}

/// One tombstone's parts: the memory's id, kind, title, summary and body, what its evidence was, and why and when it went.
struct Gone {
    at: &'static str,
    kind: Kind,
    texts: [&'static str; 3],
    seen: String,
    reason: DeleteReason,
    deleted: &'static str,
}

impl Gone {
    /// The memory, and the tombstone as the test works it out.
    fn pair(self) -> (NodeFile, Tombstone) {
        let [title, summary, body] = self.texts;
        let seen = item(
            "2026-12-12",
            &self.seen,
            Source::UserTyped,
            "PA",
            "NODE-TEXT",
        );
        let node = NodeFile {
            body: body.to_owned(),
            evidence: vec![seen],
            ..dreamt(self.at, self.kind, [title, summary, "NODE-TEXT"])
        };
        let is_told = matches!(
            self.reason,
            DeleteReason::UserRejected | DeleteReason::Undone
        );
        let tombstone = Tombstone {
            id: id(self.at),
            title: title.to_owned(),
            told: is_told.then(|| (summary.to_owned(), self.kind)),
            digest: sha256(format!("{summary}\n{body}").as_bytes()),
            evidence: vec![sha256(self.seen.as_bytes())],
            deleted: stamp(self.deleted),
            reason: vec![self.reason],
        };
        (node, tombstone)
    }
}

/// Each tombstone beside the memory it stands for.
pub fn tombstones() -> [(NodeFile, Tombstone); 5] {
    const USER: &str = "2026-12-20T09:00:00Z";
    const NIGHT: &str = "2026-12-22T22:00:00Z";
    let t1 = Gone {
        at: "pg000001",
        kind: Kind::ProjectConvention,
        texts: [
            "No tabs",
            "Indent with spaces in every file.",
            "Use spaces, never tabs.\n",
        ],
        seen: format!("{CH1}:40:0"),
        reason: DeleteReason::UserRejected,
        deleted: USER,
    };
    let t2 = Gone {
        at: "vg000001",
        kind: Kind::Behavior,
        texts: [
            "Reads the plan twice",
            "Reads the plan again before starting.",
            "Consider showing the plan first.\n",
        ],
        seen: format!("{CH2}:9:0"),
        reason: DeleteReason::Undone,
        deleted: USER,
    };
    let t3 = Gone {
        at: "pc000003",
        kind: Kind::ProjectConvention,
        texts: [
            "Commit message prefix",
            "Commit messages start with the package name.",
            "Example: `memory: fix the link walk`.\n",
        ],
        seen: format!("{CH1}:40:0"),
        reason: DeleteReason::Faded,
        deleted: NIGHT,
    };
    let t4 = Gone {
        at: "ph000009",
        kind: Kind::ProjectPointer,
        texts: ["Old settings loader", "The old settings loader.", ""],
        seen: format!("{CH1}:31:0"),
        reason: DeleteReason::Stale,
        deleted: NIGHT,
    };
    let t5 = Gone {
        at: "pc000004",
        kind: Kind::ProjectConvention,
        texts: [
            "Lint before a push",
            "Run the linter by hand before a push.",
            "Run `pnpm lint` first.\n",
        ],
        seen: format!("{CH1}:31:0"),
        reason: DeleteReason::Dropped,
        deleted: NIGHT,
    };
    [t1, t2, t3, t4, t5].map(Gone::pair)
}
