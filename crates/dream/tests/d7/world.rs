//! What happened, by the minute: tasks, the user's acts and words, and what looks at code would say. A home's nights read it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use svapna_dream::reading::Cause;
use svapna_dream::{Label, Origin};
use svapna_memory::{CommitId, Date, Kind, NodeId, Scope};
use svapna_store::{ChatId, ProjectId, parse_rfc3339, rfc3339_utc_seconds};

/// The tests' names, by the ids that a node may have.
pub const IDX: &str = "dxn00001";
pub const CONV: &str = "cnv00001";
pub const PREF: &str = "prf00001";
pub const RCONV: &str = "rcn00001";
pub const RPREF: &str = "rpf00001";
pub const UPREF: &str = "vpf00001";
pub const PTR: &str = "ptr00001";
pub const PTR2: &str = "ptr00002";
pub const PIN: &str = "pnn00001";
pub const OWN: &str = "wnn00001";
pub const EDIT: &str = "edt00001";
pub const PLACED: &str = "pcd00001";
pub const BCONV: &str = "bcn00001";

pub const PA: &str = "3f2a9c4e-1b7d-4e8a-9c0f-5d6e7f8a9b0c";
pub const PB: &str = "a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d";
pub const CH1: &str = "0b7e1c52-4a3d-4f0e-9b61-7c2d8e9f0a11";

pub const DAY: i64 = 24 * 60;
/// When a night runs, after the user's words of 10:00 and their commits of 12:00.
pub const NIGHT: i64 = 22 * 60 + 40;
pub const WORDS: i64 = 10 * 60;
pub const COMMIT: i64 = 12 * 60;
pub const LATE: i64 = 23 * 60;

/// The minute of a day's time.
pub fn on(day: i64, time: i64) -> i64 {
    day * DAY + time
}

pub fn id(text: &str) -> NodeId {
    NodeId::parse(text).unwrap_or_else(|| panic!("not an id: {text}"))
}

pub fn project(text: &str) -> ProjectId {
    ProjectId::parse(text).expect("a project id")
}

pub fn pa() -> Scope {
    Scope::Project(project(PA))
}

pub fn pb() -> Scope {
    Scope::Project(project(PB))
}

pub fn scope_text(scope: &Scope) -> String {
    match scope {
        Scope::User => "user".to_owned(),
        Scope::Project(id) => id.to_string(),
    }
}

fn unsigned(n: i64) -> u64 {
    u64::try_from(n).expect("not before its start")
}

/// The time of a minute, in `Asia/Kolkata`.
pub fn time(minute: i64) -> SystemTime {
    // The first midnight there is 18:30 of the day before in UTC.
    let midnight = parse_rfc3339("2026-12-21T18:30:00Z").expect("a time");
    let start = midnight.duration_since(UNIX_EPOCH).expect("after 1970");
    let start = i64::try_from(start.as_secs()).expect("small");
    UNIX_EPOCH + Duration::from_secs(unsigned(start + minute * 60))
}

pub fn utc(minute: i64) -> String {
    rfc3339_utc_seconds(time(minute))
}

/// `DAY(n)`, 22 Dec 2026 and `n` days.
pub fn day(n: i64) -> Date {
    let text = utc(on(n, 12 * 60));
    Date::parse(&text[..10]).expect("a date")
}

pub fn day_text(n: i64) -> String {
    day(n).as_str().to_owned()
}

pub fn commit(n: u32) -> CommitId {
    CommitId::parse(&format!("{n:064x}")).expect("a commit id")
}

pub fn chat() -> ChatId {
    ChatId::parse(CH1).expect("a chat id")
}

/// The id of the `n`th task.
pub fn tk(n: usize) -> String {
    format!("3ea14f85-7d60-4c31-ae94-{n:012x}")
}

/// One task. It starts at 09:00 and ends at 11:00 unless a case says otherwise.
#[derive(Debug, Clone)]
pub struct Task {
    pub id: String,
    pub project: ProjectId,
    pub from: i64,
    /// Its end; none while it is open.
    pub to: Option<i64>,
    pub label: Label,
    pub weakened: bool,
    pub unread: bool,
    /// The first night in which its label can be final; none for the night after its window.
    pub final_in: Option<i64>,
    pub shown: BTreeSet<NodeId>,
    pub opened: BTreeSet<NodeId>,
    pub declared: BTreeSet<NodeId>,
    pub has_records: bool,
    /// The night in which its cause is read, and the cause.
    pub cause: Option<(i64, Cause, Option<NodeId>)>,
}

impl Task {
    pub fn new(n: usize, ended: i64, label: Label) -> Self {
        Self {
            id: tk(n),
            project: project(PA),
            from: on(ended, 9 * 60),
            to: Some(on(ended, 11 * 60)),
            label,
            weakened: false,
            unread: false,
            final_in: None,
            shown: BTreeSet::new(),
            opened: BTreeSet::new(),
            declared: BTreeSet::new(),
            has_records: true,
            cause: None,
        }
    }

    pub fn declares(mut self, ids: &[&str]) -> Self {
        self.declared.extend(ids.iter().map(|one| id(one)));
        self
    }

    pub fn opens(mut self, ids: &[&str]) -> Self {
        self.opened.extend(ids.iter().map(|one| id(one)));
        self
    }

    pub fn shows(mut self, ids: &[&str]) -> Self {
        self.shown.extend(ids.iter().map(|one| id(one)));
        self
    }

    /// Its cause is this memory, which it had opened, read in the night of its last day.
    pub fn blames(self, node: &str) -> Self {
        let night = self.ended();
        let cause = (night, Cause::Memory, Some(id(node)));
        let task = self.opens(&[node]);
        Self {
            cause: Some(cause),
            ..task
        }
    }

    pub fn because(mut self, night: i64, cause: Cause, node: Option<&str>) -> Self {
        self.cause = Some((night, cause, node.map(id)));
        self
    }

    pub fn weakened(mut self) -> Self {
        self.weakened = true;
        self
    }

    pub fn unread(mut self) -> Self {
        self.unread = true;
        self
    }

    pub fn final_in(mut self, night: i64) -> Self {
        self.final_in = Some(night);
        self
    }

    pub fn between(mut self, from: i64, to: i64) -> Self {
        self.from = from;
        self.to = Some(to);
        self
    }

    pub fn open(mut self) -> Self {
        self.to = None;
        self
    }

    pub fn of(mut self, of: &str) -> Self {
        self.project = project(of);
        self
    }

    pub fn without_records(mut self) -> Self {
        self.has_records = false;
        self
    }

    /// The day it ended.
    pub fn ended(&self) -> i64 {
        self.to.expect("an ended task").div_euclid(DAY)
    }

    /// The night from which its label is final.
    pub fn night(&self) -> i64 {
        let earliest = self.ended() + 4;
        self.final_in.map_or(earliest, |late| late.max(earliest))
    }
}

/// What the user does to a memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Makes a convention, in the root or not.
    Make(bool),
    /// Takes an older version, or brings it back from the bench or its tombstone.
    Restore,
    Reword,
    Recode,
    /// Moves it into the root, or out of it.
    Place(bool),
    Pin,
    Unpin,
    Delete,
}

#[derive(Debug, Clone)]
pub struct UserAct {
    pub at: i64,
    pub node: NodeId,
    pub what: What,
    pub commit: u32,
}

/// The user's typed words against a memory, as a validator confirmed them in the night `found`.
#[derive(Debug, Clone)]
pub struct Against {
    pub node: NodeId,
    pub by: String,
    pub at: i64,
    pub found: i64,
}

/// Something the user said that a memory rests on.
#[derive(Debug, Clone)]
pub struct Again {
    pub node: NodeId,
    pub message: u64,
    pub at: i64,
    pub found: i64,
    pub origin: Origin,
    /// The night in which its evidence can be written.
    pub written: i64,
}

/// A mark of a task: `notWorking`, or `missed`.
#[derive(Debug, Clone)]
pub struct Mark {
    pub night: i64,
    pub node: NodeId,
    pub task: String,
    pub is_missed: bool,
}

/// One file of the first tree.
#[derive(Debug, Clone)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fact of its own")]
pub struct Start {
    pub scope: Scope,
    pub kind: Kind,
    pub in_root: bool,
    pub live: bool,
    pub pinned: bool,
    pub by_user: bool,
}

#[derive(Debug, Clone, Default)]
pub struct World {
    pub start: BTreeMap<NodeId, Start>,
    /// The days on which each project was worked on.
    pub days: BTreeMap<ProjectId, BTreeSet<i64>>,
    pub tasks: Vec<Task>,
    pub acts: Vec<UserAct>,
    pub against: Vec<Against>,
    pub again: Vec<Again>,
    pub marks: Vec<Mark>,
    /// What a look says of a memory's code from a night on; none for no answer.
    pub code: BTreeMap<NodeId, Vec<(i64, Option<bool>)>>,
}

/// How far a history goes unless a case says otherwise.
const FAR: i64 = 420;

impl World {
    /// These memories, and work in PA on every day.
    pub fn new(ids: &[&str]) -> Self {
        let mut world = Self::default();
        world.days.insert(project(PA), (-10..FAR).collect());
        for one in ids {
            let (scope, kind) = match *one {
                IDX => (pa(), Kind::Index),
                PREF | RPREF => (pa(), Kind::UserPreference),
                UPREF => (Scope::User, Kind::UserPreference),
                PTR | PTR2 => (pa(), Kind::ProjectPointer),
                BCONV => (pb(), Kind::ProjectConvention),
                _ => (pa(), Kind::ProjectConvention),
            };
            let start = Start {
                scope,
                kind,
                in_root: matches!(*one, IDX | RCONV | RPREF | PIN | OWN | EDIT | PLACED),
                live: true,
                pinned: *one == PIN,
                by_user: matches!(*one, OWN | EDIT),
            };
            world.start.insert(id(one), start);
        }
        world
    }

    pub fn task(mut self, task: Task) -> Self {
        self.tasks.push(task);
        self
    }

    pub fn quiet(mut self, days: impl IntoIterator<Item = i64>) -> Self {
        let own = self.days.entry(project(PA)).or_default();
        for day in days {
            own.remove(&day);
        }
        self
    }

    /// The days on which a project was worked on, and no others.
    pub fn worked(mut self, of: &str, days: &[i64]) -> Self {
        let days = days.iter().copied().collect();
        self.days.insert(project(of), days);
        self
    }

    /// The user's next commit.
    pub fn act(mut self, at: i64, node: &str, what: What) -> Self {
        let commit = u32::try_from(self.acts.len()).expect("few") + 1;
        self.acts.push(UserAct {
            at,
            node: id(node),
            what,
            commit,
        });
        self
    }

    /// Words of a task against a memory, found in the night of their day, or in the next one after the run.
    pub fn against(self, at: i64, node: &str, task: usize) -> Self {
        let found = first_night(at);
        self.against_found(at, node, &format!("t:{}", tk(task)), found)
    }

    pub fn against_found(mut self, at: i64, node: &str, by: &str, found: i64) -> Self {
        self.against.push(Against {
            node: id(node),
            by: by.to_owned(),
            at,
            found,
        });
        self
    }

    /// The user types it again.
    pub fn again(self, at: i64, node: &str, message: u64) -> Self {
        let found = first_night(at);
        self.source(at, node, message, found, Origin::Typed)
    }

    pub fn source(mut self, at: i64, node: &str, message: u64, found: i64, origin: Origin) -> Self {
        self.again.push(Again {
            node: id(node),
            message,
            at,
            found,
            origin,
            written: found,
        });
        self
    }

    pub fn mark(mut self, night: i64, node: &str, task: usize, is_missed: bool) -> Self {
        self.marks.push(Mark {
            night,
            node: id(node),
            task: tk(task),
            is_missed,
        });
        self
    }

    /// What looks say of a memory's code: gone, there, or no answer, each from a night on.
    pub fn code(mut self, node: &str, answers: &[(i64, Option<bool>)]) -> Self {
        self.code.insert(id(node), answers.to_vec());
        self
    }

    pub fn answer(&self, node: &NodeId, night: i64) -> Option<bool> {
        let all = self.code.get(node)?;
        all.iter().rev().find(|(from, _)| *from <= night)?.1
    }

    /// The days on which work was done in a scope.
    pub fn active(&self, scope: &Scope) -> BTreeSet<i64> {
        match scope {
            Scope::User => self.days.values().flatten().copied().collect(),
            Scope::Project(id) => self.days.get(id).cloned().unwrap_or_default(),
        }
    }
}

/// The first night after a minute.
pub fn first_night(at: i64) -> i64 {
    at.div_euclid(DAY) + i64::from(at.rem_euclid(DAY) > NIGHT)
}
