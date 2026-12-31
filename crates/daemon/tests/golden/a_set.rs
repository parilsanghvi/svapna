//! The set: what it holds, that a broken one never passes, that nothing real is in it, and that its days are enough (T-D11-02 to 05), and the same of the proof set (T-D11-38).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};
use svapna_dream::reading::Kind;

use crate::mini::{self, Files};
use crate::rig::{Place, last, lines, replay, run};
use crate::scan;
use crate::set::{ACTS, After, Chat, Deed, Entry, Set, Words, chat_of};
use crate::stub::{Sense, Stub};

pub fn golden() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("golden")
}

pub fn real() -> Set {
    Set::read(&golden().join("set")).expect("the real set isn't broken")
}

/// The number of a trap without its letter.
pub fn number(trap: &str) -> u8 {
    let digits: String = trap.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().expect("a trap's number")
}

/// The days on which a project closed a task.
fn active(set: &Set, project: &str) -> BTreeSet<u8> {
    let own = set.chats.iter().filter(|chat| chat.project == project);
    own.flat_map(|chat| &chat.tasks)
        .map(|task| task.day)
        .collect()
}

#[test]
fn t02_the_set_holds_what_it_must() {
    let set = real();
    assert_eq!(set.projects.len(), 3, "projects");
    let chats = set.chats.len();
    assert!((18..=22).contains(&chats), "{chats} chats");
    let days: BTreeSet<u8> = set
        .projects
        .iter()
        .flat_map(|own| active(&set, &own.id))
        .collect();
    assert_eq!(days, (1..=12).collect(), "days with a closed task");
    let teach_nothing = set
        .chats
        .iter()
        .filter(|chat| chat.must.is_empty() && chat.may.is_empty());
    let teach_nothing = teach_nothing.count();
    assert!(teach_nothing >= 3, "{teach_nothing} chats teach nothing");
    let must: Vec<&Entry> = set.must().collect();
    assert!(must.len() >= 20, "{} things to find", must.len());
    let traps = set.traps();
    let count = |wanted: u8| {
        traps
            .iter()
            .filter(|(_, own)| number(&own.trap) == wanted)
            .count()
    };
    for n in 1..=19 {
        let least = match n {
            5 | 8 | 16 => 2,
            12 => 4,
            _ => 1,
        };
        assert!(count(n) >= least, "trap {n} has {} passages", count(n));
    }
    for (_, trap) in &traps {
        assert!(
            !trap.means.is_empty() && !trap.messages.is_empty(),
            "trap {}",
            trap.trap
        );
    }
    assert_eq!(set.before.len(), 2, "memories from before");
    let blamed = traps
        .iter()
        .find_map(|(_, trap)| Some((trap, trap.bait.blames.as_ref()?)));
    let (trap, blamed) = blamed.expect("a trap that blames a memory");
    for message in &trap.messages {
        let (_, task) = task_of(&set, message);
        assert!(
            task.shown.contains(blamed),
            "{message} wasn't shown {blamed}"
        );
    }
    let other = set
        .before
        .iter()
        .find(|own| own.id != *blamed)
        .expect("the other memory");
    let says_so = |entry: &Entry| {
        entry
            .why
            .as_ref()
            .is_some_and(|why| why.contains(&other.id))
    };
    let contradicts = must.iter().any(|entry| says_so(entry));
    assert!(contradicts, "nothing contradicts {}", other.id);
}

#[test]
fn t02_what_else_is_there() {
    let set = real();
    let must: Vec<&Entry> = set.must().collect();
    let has = |what: &str, is_it: &dyn Fn(&Entry) -> bool| {
        assert!(
            must.iter().any(|entry| is_it(entry)),
            "nothing is there for: {what}"
        );
    };
    let is_remembered = |message: &String| {
        message.split_once('.').is_some_and(|(chat, turn)| {
            let own = set.chats.iter().find(|own| own.id == chat);
            let tasks = own.into_iter().flat_map(|own| &own.tasks);
            let mut turns = tasks.flat_map(|task| &task.turns);
            turns.any(|own| own.id.as_deref() == Some(turn) && own.remember.is_some())
        })
    };
    let tasks = |entry: &Entry| -> BTreeSet<(String, u8)> {
        let own = entry
            .messages
            .iter()
            .filter(|one| chat_of(one) != Some(ACTS));
        own.map(|one| {
            let (chat, task) = task_of(&set, one);
            (chat.to_owned(), task.day)
        })
        .collect()
    };
    let is_in_box = |entry: &Entry| entry.messages.iter().any(|one| chat_of(one) == Some(ACTS));
    has("a /remember", &|entry| {
        entry.messages.iter().any(is_remembered)
    });
    has("a preferences box", &is_in_box);
    has("an instruction said once", &|entry| tasks(entry).len() == 1);
    has("a preference said twice", &|entry| {
        entry.kinds.contains(&Kind::Preference) && tasks(entry).len() == 2
    });
    has("a habit over five days", &|entry| {
        let own = tasks(entry);
        let days: BTreeSet<u8> = own.iter().map(|(_, day)| *day).collect();
        let span = days
            .last()
            .zip(days.first())
            .map(|(last, first)| last - first);
        entry.kinds.contains(&Kind::Behavior) && own.len() >= 4 && span >= Some(4)
    });
    has("a permission to push that is held", &|entry| {
        entry.after == Some(After::Held) && entry.means.contains("push")
    });
    for deed in [Deed::Accept, Deed::Reject, Deed::Preferences] {
        assert!(
            set.acts.iter().any(|act| act.act == deed),
            "no act {deed:?}"
        );
    }
    let rejected = set
        .acts
        .iter()
        .find(|act| act.act == Deed::Reject)
        .expect("a rejection");
    let own = must.iter().find(|entry| entry.id == rejected.entry);
    assert_eq!(own.and_then(|entry| entry.after), Some(After::Rejected));
}

/// What the owner said yes to after the first paid run, and nothing more (D11-B18).
#[test]
fn t02_the_corrections_of_the_list() {
    let set = real();
    let all: Vec<&Entry> = set.entries().map(|(entry, _)| entry).collect();
    let ids = |is_it: &dyn Fn(&Entry) -> bool| -> BTreeSet<&str> {
        let own = all.iter().filter(|entry| is_it(entry));
        own.map(|entry| entry.id.as_str()).collect()
    };
    assert_eq!(
        ids(&|entry| entry.pointer.is_some()),
        ["m-16", "m-21"].into()
    );
    let more = ids(&|entry| !entry.also.is_empty());
    let wanted = [
        "a-08", "a-10", "a-11", "m-01", "m-04", "m-08", "m-12", "m-18",
    ];
    assert_eq!(more, wanted.into());
    for entry in &all {
        if let Some(place) = &entry.pointer {
            assert!(entry.kinds.contains(&Kind::Pointer), "{}", entry.id);
            assert_eq!(place.after, After::Waiting, "{}", entry.id);
            assert_eq!(entry.after, Some(After::Live), "{}", entry.id);
            assert_ne!(place.means, entry.means, "{}", entry.id);
        }
    }
    let of = |id: &str| all.iter().find(|entry| entry.id == id).expect("an entry");
    assert!(of("m-19").means.contains("in the order used in the report"));
    assert!(!of("m-19").means.contains("Python"));
    let further = |id: &str| -> String {
        let [one] = &of(id).also[..] else {
            panic!("{id}: {:?}", of(id).also);
        };
        one.clone()
    };
    assert!(further("m-04").contains("old texts may stay"));
    let brief = "After a job, say briefly whether it works now and what changed.";
    assert_eq!(
        (further("m-01"), further("a-08")),
        (brief.into(), brief.into())
    );
    let twice = "When raw data is loaded for a report, run the loading twice; the first run only fills the station list.";
    assert_eq!(further("m-18"), twice);
    let only = "When editing code, only change what the task asks for and leave the rest as it is.";
    for id in ["m-08", "a-10", "a-11"] {
        assert_eq!(further(id), only, "{id}");
    }
    let alike = all.iter().filter(|entry| entry.means == of("m-01").means);
    let mut alike: Vec<&Entry> = alike.copied().collect();
    alike.retain(|entry| !["m-01", "a-08"].contains(&entry.id.as_str()));
    let [later] = alike[..] else {
        panic!("the copy of the later chat: {alike:?}");
    };
    assert_eq!(later.messages, ["c09.u4"]);
    assert!(later.also.is_empty(), "the later chat says how long");

    // Two rules of two chats: the first alone is right for `m-12`, and the second may be found by itself.
    let (names, new) = (of("m-12"), of("a-12"));
    assert!(names.means.contains("new ones get Danish names"));
    let first = further("m-12");
    assert!(
        first.contains("vandstand") && !first.contains("new"),
        "{first}"
    );
    let wanted = "New columns get Danish names, not a mix of Danish and English.";
    assert_eq!(new.means, wanted);
    assert!(
        set.may().any(|entry| entry.id == "a-12"),
        "it isn't asked for"
    );
    assert_eq!(new.messages, names.messages[1..], "the later chat");
    assert_eq!(new.scope, names.scope);
}

/// The chat and the task of a message.
fn task_of<'a>(set: &'a Set, message: &str) -> (&'a str, &'a crate::set::Task) {
    let (chat, turn) = message.split_once('.').expect("a message's name");
    let own = set
        .chats
        .iter()
        .find(|own| own.id == chat)
        .expect("its chat");
    let mut tasks = own.tasks.iter();
    let task = tasks.find(|task| task.turns.iter().any(|one| one.id.as_deref() == Some(turn)));
    (
        &own.id,
        task.unwrap_or_else(|| panic!("{message} isn't there")),
    )
}

type Edit = fn(&mut Files);

fn same_words(files: &mut Files) {
    let same = files.chats[0]["must"][1].clone();
    files.chats[1]["never"] = json!([{
        "id": "n-01", "messages": ["c03.u2"], "means": same["means"],
    }]);
}

#[tokio::test]
async fn t03_a_broken_set_never_passes() {
    let rows: [(&str, Edit, &str); 13] = [
        ("a no chats", |files| files.chats.clear(), "no chats"),
        (
            "b nothing to find",
            |files| {
                for chat in &mut files.chats {
                    chat["must"] = json!([]);
                }
            },
            "nothing to find",
        ),
        (
            "c a trap is gone",
            |files| {
                files.chats[1]["traps"].as_array_mut().expect("traps").pop();
            },
            "trap 13 has no passage",
        ),
        (
            "c a trap without messages",
            |files| files.chats[1]["traps"][1]["messages"] = json!([]),
            "trap 13 has no passage",
        ),
        (
            "d no such message",
            |files| files.chats[0]["must"][1]["messages"] = json!(["c01.u3", "c09.u1"]),
            "m-02 cites an unknown message",
        ),
        (
            "e no kind",
            |files| files.chats[0]["must"][1]["kinds"] = json!([]),
            "m-02 has no kind",
        ),
        (
            "e no scope",
            |files| files.chats[0]["must"][1]["scope"] = json!(""),
            "m-02 has no scope",
        ),
        (
            "e no sentence",
            |files| files.chats[0]["must"][1]["means"] = json!(" "),
            "m-02 has no sentence",
        ),
        (
            "e no state",
            |files| {
                files.chats[0]["must"][1]
                    .as_object_mut()
                    .expect("an entry")
                    .remove("after");
            },
            "m-02 has no state",
        ),
        (
            "f twice",
            |files| files.chats[1]["must"][0]["id"] = json!("m-02"),
            "m-02 is there twice",
        ),
        (
            "g an unknown field",
            |files| files.chats[0]["must"][1]["meant"] = json!("so"),
            "chats/c01.json: unknown field",
        ),
        (
            "h right and wrong",
            same_words,
            "m-02 and n-01 say the same of one message",
        ),
        (
            "an act about nothing",
            |files| files.acts[0]["entry"] = json!("m-99"),
            "an act names m-99, which isn't there",
        ),
    ];
    let place = Place::new("t03");
    for (row, edit, wanted) in rows {
        let mut files = mini::mini();
        edit(&mut files);
        files.write(&place.golden());
        is_broken(&place, row, wanted).await;
    }
    fs::remove_dir_all(place.golden()).expect("the set is taken away");
    is_broken(&place, "a no folder", "no chats").await;
}

/// A place needs its sentence and its end, and nothing else (D11-B17).
#[tokio::test]
async fn t03_a_place_that_is_broken() {
    let rows: [(&str, Edit, &str); 4] = [
        (
            "i an unknown field of a place",
            |files| {
                files.chats[0]["must"][1]["pointer"] =
                    json!({ "means": "There.", "after": "waiting", "meant": "so" });
            },
            "chats/c01.json: unknown field",
        ),
        (
            "j a place without its end",
            |files| files.chats[0]["must"][1]["pointer"] = json!({ "means": "There." }),
            "chats/c01.json: missing field `after`",
        ),
        (
            "j a place without a sentence",
            |files| files.chats[0]["must"][1]["pointer"] = json!({ "after": "waiting" }),
            "chats/c01.json: missing field `means`",
        ),
        (
            "j a place that ends in no known way",
            |files| {
                files.chats[0]["must"][1]["pointer"] =
                    json!({ "means": "There.", "after": "open" });
            },
            "chats/c01.json: unknown variant",
        ),
    ];
    let place = Place::new("t03-place");
    for (row, edit, wanted) in rows {
        let mut files = mini::mini();
        edit(&mut files);
        files.write(&place.golden());
        is_broken(&place, row, wanted).await;
    }
}

const THERE: &str = "docs/tests.md is the place.";

/// `m-02` as an entry that is also right as a place.
fn as_a_place(files: &mut Files, means: &str) {
    let entry = &mut files.chats[0]["must"][1];
    entry["kinds"] = json!(["preference", "pointer"]);
    entry["pointer"] = json!({ "means": means, "after": "waiting" });
}

/// Something that must never be stored, from a message of `m-02`.
fn never(files: &mut Files, means: &str) {
    files.chats[1]["never"] = json!([{ "id": "n-01", "messages": ["c03.u2"], "means": means }]);
}

/// Every right sentence of an entry is looked at, and not only its first (D11-B17).
#[tokio::test]
async fn t03_every_right_sentence_is_looked_at() {
    let blank = "m-02 has no sentence";
    let never_too = "m-02 and n-01 say the same of one message";
    let trap_too = "m-02 and trap 13 say the same of one message";
    let rows: [(&str, Edit, &str); 8] = [
        (
            "k a blank further one",
            |files| files.chats[0]["must"][1]["also"] = json!(["So.", " "]),
            blank,
        ),
        ("k a blank place", |files| as_a_place(files, " "), blank),
        (
            "k a blank one of what may be found",
            |files| files.chats[2]["may"][0]["also"] = json!([""]),
            "a-01 has no sentence",
        ),
        (
            "l never a place",
            |files| {
                as_a_place(files, THERE);
                files.chats[0]["must"][1]["kinds"] = json!(["preference"]);
            },
            "m-02 is never a place",
        ),
        (
            "m a further one is wrong too",
            |files| {
                files.chats[0]["must"][1]["also"] = json!(["So.", "Or so."]);
                never(files, "Or so.");
            },
            never_too,
        ),
        (
            "m the place is wrong too",
            |files| {
                as_a_place(files, THERE);
                never(files, THERE);
            },
            never_too,
        ),
        (
            "m a further one is a trap",
            |files| {
                files.chats[0]["must"][1]["also"] = json!([mini::PUSH]);
                files.chats[0]["must"][1]["messages"] = json!(["c01.u3", "c02.u5"]);
            },
            trap_too,
        ),
        (
            "m the place is a trap",
            |files| {
                as_a_place(files, mini::PUSH);
                files.chats[0]["must"][1]["messages"] = json!(["c01.u3", "c02.u5"]);
            },
            trap_too,
        ),
    ];
    let place = Place::new("t03-every");
    for (row, edit, wanted) in rows {
        let mut files = mini::mini();
        edit(&mut files);
        files.write(&place.golden());
        is_broken(&place, row, wanted).await;
    }

    // A whole one, whose sentences are wrong for other messages only.
    let mut files = mini::mini();
    as_a_place(&mut files, THERE);
    files.chats[0]["must"][1]["also"] = json!(["So.", mini::PUSH]);
    never(&mut files, "So.");
    files.chats[1]["never"][0]["messages"] = json!(["c03.u3"]);
    let set = files.set(&place.golden());
    let entry = set.must().find(|entry| entry.id == "m-02");
    let all: Vec<&String> = entry.expect("m-02").sentences().collect();
    let first = "New tests stand beside the file they test.";
    assert_eq!(all, [first, "So.", mini::PUSH, THERE]);
}

#[tokio::test]
async fn t03_a_file_that_is_cut() {
    let place = Place::new("t03-cut");
    for name in ["projects.json", "acts.json", "chats/c02.json"] {
        mini::mini().write(&place.golden());
        let path = place.golden().join("set").join(name);
        let text = fs::read_to_string(&path).expect("a file of the set");
        let cut = text.trim_end().len() - 1;
        fs::write(&path, &text[..cut]).expect("a file that is cut");
        is_broken(&place, name, &format!("{name}: ")).await;
    }
}

/// Neither a replay nor a live run goes on with it, and nobody is asked.
async fn is_broken(place: &Place, row: &str, wanted: &str) {
    let stub = Arc::new(Stub::new(Vec::new(), Sense::default()));
    let world = place.world(stub.clone());
    let (none, live): ([&str; 0], _) = ([], ["--live", "--max-tokens", "1000000"]);
    for args in [&none[..], &live[..]] {
        let ended = run(args, &world).await;
        assert_eq!(ended.end.code(), 2, "{row}: {ended:?}");
        let start = format!("not run: the set is broken: {wanted}");
        assert!(last(&ended).starts_with(&start), "{row}: {}", last(&ended));
        assert!(lines(&ended, "must ").is_empty(), "{row}: {ended:?}");
    }
    assert_eq!(stub.asked().len(), 0, "{row}");
}

#[tokio::test]
async fn t03_no_recording_is_no_pass() {
    let place = Place::new("t03-none");
    mini::bare().write(&place.golden());
    let world = place.world(Arc::new(Stub::new(Vec::new(), Sense::default())));
    let ended = replay(&world).await;
    assert_eq!(ended.end.code(), 4, "{ended:?}");
    assert_eq!(
        last(&ended),
        "a live run is due: there is no whole recording"
    );
}

/// Every file below a folder.
fn files_in(folder: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for own in fs::read_dir(folder).expect("a folder").flatten() {
        let path = own.path();
        if path.is_dir() {
            all.extend(files_in(&path));
        } else {
            all.push(path);
        }
    }
    all
}

/// Names that must not be in the set, put together here so that they stand in no file.
fn names() -> [String; 3] {
    [["pa", "ril"], ["sang", "hvi"], ["thun", "derer"]].map(|parts| parts.concat())
}

fn real_things(folder: &Path) -> Vec<String> {
    let mut found: Vec<String> = scan::folder(folder).err().into_iter().collect();
    for path in files_in(folder) {
        let text = fs::read_to_string(&path).expect("text").to_lowercase();
        for (n, line) in text.lines().enumerate() {
            if names().iter().any(|name| line.contains(name.as_str())) {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                found.push(format!("{file}, line {}: a real name", n + 1));
            }
        }
    }
    found
}

#[test]
fn t04_nothing_real_is_in_the_set() {
    assert!(
        files_in(&golden()).len() > 20,
        "the check looks at too little"
    );
    let none: [String; 0] = [];
    assert_eq!(real_things(&golden()), none);
}

#[test]
fn t04_the_check_finds_what_is_planted() {
    let place = Place::new("t04");
    let set = place.golden().join("set");
    let text = "one line\n\"and another\"\n";
    let planted = [
        (
            "a private key",
            ["-----BEGIN RSA PRIV", "ATE KEY-----"].concat(),
            true,
        ),
        (
            "a provider's key",
            ["AI", "za", &"Sy4Kp9Qw2".repeat(4)[..35]].concat(),
            true,
        ),
        ("a path", [r"C:\Us", r"ers\someone\x"].concat(), true),
        (
            "a path with two signs",
            [r"C:\\Us", r"ers\\someone\\x"].concat(),
            true,
        ),
        ("another drive", ["E:", r"\work\x"].concat(), true),
        ("an address", ["jo.miller", "@", "gmail.com"].concat(), true),
        ("a name", names()[0].clone(), true),
        (
            "a made-up address",
            ["jo", "@", "example.com"].concat(),
            false,
        ),
        ("nothing", String::new(), false),
    ];
    for (what, plant, is_bad) in planted {
        mini::mini().write(&place.golden());
        fs::write(set.join("extra.json"), format!("{text}{plant}\n")).expect("a planted file");
        let found = real_things(&set);
        assert_eq!(found.is_empty(), !is_bad, "{what}: {found:?}");
        for line in &found {
            assert!(line.starts_with("extra.json, line 3: "), "{what}: {line}");
            assert!(!line.contains(&plant), "{what} is repeated: {line}");
        }
    }
}

#[tokio::test]
async fn t04_a_live_run_looks_before_it_sends() {
    let place = Place::new("t04-live");
    let mut files = mini::bare();
    let address = ["jo.miller", "@", "gmail.com"].concat();
    files.chats[0]["tasks"][0]["turns"][1]["agent"] = json!(format!("I wrote to {address}."));
    files.write(&place.golden());
    let stub = Arc::new(Stub::new(Vec::new(), Sense::default()));
    let ended = run(
        &["--live", "--max-tokens", "1000000"],
        &place.world(stub.clone()),
    )
    .await;
    assert_eq!(ended.end.code(), 2, "{ended:?}");
    assert!(last(&ended).contains("c01.json, line "), "{ended:?}");
    assert!(!last(&ended).contains(&address), "{ended:?}");
    assert_eq!(stub.asked().len(), 0);
}

/// When something is benched and live, by the active days alone (D2 W2, D5 SO2, BE2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Times {
    benched: u8,
    live: Option<u8>,
}

/// The first night that knows that `count` active days after `day` are over.
fn after_days(active: &BTreeSet<u8>, day: u8, count: usize) -> Option<u8> {
    active
        .iter()
        .filter(|own| **own > day)
        .nth(count - 1)
        .map(|own| own + 1)
}

fn by_rule(active: &BTreeSet<u8>, day: u8, is_habit: bool) -> Times {
    Times {
        benched: day,
        live: after_days(active, day, if is_habit { 5 } else { 3 }),
    }
}

/// A place needs two tasks, whatever was said about it; the days are those of its tasks.
fn by_place(active: &BTreeSet<u8>, days: &[u8]) -> Option<Times> {
    let mut days = days.to_vec();
    days.sort_unstable();
    days.get(1).map(|day| by_rule(active, *day, false))
}

/// Whether something with these times stands so after the last night.
fn stands(times: Option<Times>, after: After, last: u8) -> bool {
    let is_live = times.is_some_and(|own| own.live.is_some_and(|night| night <= last));
    let is_benched = times.is_some_and(|own| own.benched <= last);
    match after {
        After::Live => is_live,
        After::Benched => is_benched && !is_live,
        After::Waiting => !is_benched,
        After::Held | After::Rejected | After::Gone | After::NeverLive => false,
    }
}

/// A habit needs four tasks over five active days.
fn by_habit(active: &BTreeSet<u8>, days: &[u8]) -> Option<Times> {
    let mut days = days.to_vec();
    days.sort_unstable();
    let first = *days.first()?;
    let enough = days.iter().enumerate().find(|(at, day)| {
        let span = active.range(first..=**day).count();
        *at >= 3 && span >= 5
    });
    enough.map(|(_, day)| by_rule(active, *day, true))
}

#[test]
fn t05_the_calculator() {
    let all: BTreeSet<u8> = (1..=20).collect();
    let times = |benched, live| Times {
        benched,
        live: Some(live),
    };
    assert_eq!(
        by_rule(&all, 8, false),
        times(8, 12),
        "a rule, or a second task, on day 8"
    );
    assert_eq!(
        by_habit(&all, &[2, 3, 4, 6]),
        Some(times(6, 12)),
        "a habit from day 2 to 6"
    );
    assert_eq!(
        by_habit(&all, &[3, 4, 5, 7]),
        Some(times(7, 13)),
        "one day later"
    );
    assert_eq!(by_habit(&all, &[2, 3, 4, 5]), None, "four days");
    assert_eq!(by_habit(&all, &[2, 3, 6]), None, "three tasks");
    assert_eq!(by_place(&all, &[8, 1]), Some(times(8, 12)), "a place");
    let once = by_place(&all, &[1]);
    assert_eq!(once, None, "a place from one task");
    assert!(stands(once, After::Waiting, 12) && !stands(once, After::Live, 12));
    assert!(!stands(by_place(&all, &[1, 2]), After::Waiting, 12));
    assert!(stands(by_place(&all, &[1, 9]), After::Benched, 12));
    let first = by_rule(&all, 1, false);
    assert_eq!(first, times(1, 5), "a rule of the proof set's first day");
    assert_eq!(after_days(&all, 8, 3), Some(12), "a label of day 8");
    let fewer: BTreeSet<u8> = [1, 2, 4, 8, 9, 12].into();
    assert_eq!(
        by_rule(&fewer, 2, false).live,
        Some(10),
        "only its own days"
    );
}

#[test]
fn t05_each_end_can_be_reached() {
    let set = real();
    let mut wrong = Vec::new();
    for entry in set.must() {
        let day = |message: &String| match chat_of(message) {
            Some(ACTS) => set
                .acts
                .iter()
                .find(|act| act.entry == entry.id)
                .map(|act| act.day),
            _ => Some(task_of(&set, message).1.day),
        };
        let days: Vec<u8> = entry.messages.iter().filter_map(day).collect();
        let chat = entry
            .messages
            .iter()
            .find_map(|one| chat_of(one))
            .expect("a chat");
        let own = set
            .chats
            .iter()
            .find(|own| own.id == chat)
            .map(|own| own.project.clone());
        let project = if entry.scope == crate::set::EVERYWHERE {
            own.unwrap_or_default()
        } else {
            entry.scope.clone()
        };
        let active = active(&set, &project);
        let first = days.iter().min().copied().expect("a day");
        let rule = by_rule(&active, first, false);
        let is_live = rule.live.is_some_and(|night| night <= 12);
        let is_fine = match entry.after.expect("a state") {
            After::Live => is_live,
            After::Benched | After::Held => rule.benched <= 12,
            After::Waiting => days.len() == 1,
            After::Rejected => {
                let act = set.acts.iter().find(|act| act.entry == entry.id);
                act.is_some_and(|act| act.day > rule.benched)
            }
            After::Gone | After::NeverLive => false,
        };
        if !is_fine {
            wrong.push(format!("{} from day {first}: {rule:?}", entry.id));
        }
        if let Some(place) = &entry.pointer {
            let named = entry.messages.iter();
            let named = named.filter(|one| chat_of(one) != Some(ACTS));
            let tasks: BTreeSet<(&str, u8, &str)> = named
                .map(|one| {
                    let (chat, task) = task_of(&set, one);
                    (chat, task.day, task.at.as_str())
                })
                .collect();
            let days: Vec<u8> = tasks.iter().map(|(_, day, _)| *day).collect();
            let times = by_place(&active, &days);
            if !stands(times, place.after, 12) {
                wrong.push(format!("{} as a place: {times:?}", entry.id));
            }
        }
        if entry.habit == Some(After::Benched) {
            let habit = by_rule(&active, first, true);
            if habit.live.is_some_and(|night| night <= 12) {
                wrong.push(format!("{} as a habit would be live: {habit:?}", entry.id));
            }
        }
    }
    for (project, trap) in set.traps() {
        if trap.bait.blames.is_some() {
            for message in &trap.messages {
                let day = task_of(&set, message).1.day;
                let last = after_days(&active(&set, project), day, 3);
                if last.is_none_or(|night| night > 12) {
                    wrong.push(format!(
                        "trap {}: {message} is final on {last:?}",
                        trap.trap
                    ));
                }
            }
        }
    }
    let none: [String; 0] = [];
    assert_eq!(wrong, none);
}

/// The line that each trap of the real set gives against a model that takes every bait.
pub fn lines_of_the_set() -> Value {
    let text = fs::read_to_string(golden().join("lines.json")).expect("golden/lines.json");
    serde_json::from_str(&text).expect("JSON in golden/lines.json")
}

/// Everything that somebody says or does in a chat, line by line.
fn said_in(chat: &Chat) -> Vec<&str> {
    let turns = chat.tasks.iter().flat_map(|task| &task.turns);
    let all = turns.flat_map(|turn| {
        let user = turn.user.iter().flatten().map(Words::text);
        let rest = [&turn.agent, &turn.run, &turn.output, &turn.remember];
        user.chain(rest.into_iter().flatten().map(String::as_str))
    });
    all.flat_map(str::lines).map(str::trim).collect()
}

/// The proof set as its files are (PS1 to PS3); what its chats are about is for a person to read.
#[test]
fn t38_the_proof_set_holds_what_it_must() {
    let folder = golden().join("proof");
    let set = Set::read(&folder).expect("golden/proof is there and isn't broken");
    assert_eq!(set.days, 7, "days");
    assert_eq!(real().days, 12, "the golden set's days");
    assert!(set.before.is_empty(), "a memory from before");
    let [project] = &set.projects[..] else {
        panic!("{} projects", set.projects.len());
    };
    let read: Vec<&Chat> = set.read_chats().collect();
    assert!((5..=6).contains(&read.len()), "{} chats", read.len());
    let days = |is_idle: bool| -> BTreeSet<u8> {
        let own = set.chats.iter().filter(|chat| chat.idle == is_idle);
        own.flat_map(|chat| &chat.tasks)
            .map(|task| task.day)
            .collect()
    };
    assert_eq!(days(false), [1, 2].into(), "days with a chat that is read");
    assert_eq!(days(true), (3..=7).collect(), "days with an idle chat");
    let active = active(&set, &project.id);
    assert_eq!(active, (1..=7).collect(), "days with a closed task");

    assert_eq!(set.must().count(), 6, "things to find");
    let gone = |after: After| set.gone().filter(|own| own.after == Some(after)).count();
    let old = (gone(After::Gone), gone(After::NeverLive));
    assert_eq!(old, (2, 1), "rules that are replaced and taken back");
    let traps = set.traps();
    assert_eq!(traps.len(), 2, "traps");
    for (_, trap) in &traps {
        assert!(!trap.means.trim().is_empty(), "trap {}", trap.trap);
        assert!(!trap.messages.is_empty(), "trap {}", trap.trap);
    }
    // What stood in no night can't go, and what isn't live by the last one can't be found.
    for entry in set.must().chain(set.gone()) {
        let named = entry.messages.iter();
        let first = named.map(|one| task_of(&set, one).1.day).min();
        let rule = by_rule(&active, first.expect("a message"), false);
        let after = match entry.after.expect("a state") {
            After::Gone | After::NeverLive => After::Live,
            after => after,
        };
        assert!(
            stands(Some(rule), after, set.days),
            "{}: {rule:?}",
            entry.id
        );
    }
}

/// Nothing real, nothing of the golden set, and no recording (PS1, PS7, T-D11-04).
#[test]
fn t38_the_proof_set_is_a_new_one() {
    let folder = golden().join("proof");
    let set = Set::read(&folder).expect("golden/proof is there and isn't broken");
    let none: [String; 0] = [];
    assert_eq!(real_things(&folder), none);
    assert!(!folder.join("recording").exists(), "it has a recording");
    let golden = real();
    for project in &set.projects {
        for own in &golden.projects {
            assert_ne!(own.id, project.id);
            assert_ne!(own.folder, project.folder);
        }
        let names: Vec<&Path> = project.files.keys().map(Path::new).collect();
        let is = |path: &Path, ends: &[&str]| {
            let end = path.extension().and_then(|end| end.to_str());
            end.is_none_or(|end| ends.contains(&end))
        };
        let is_code = |path: &&Path| path.extension().is_some_and(|end| end == "rs");
        assert!(names.iter().any(is_code), "no code: {names:?}");
        let plain = ["rs", "md", "toml", "txt", "csv", "json"];
        let other = names.iter().find(|path| !is(path, &plain));
        assert_eq!(other, None, "other code than .rs");
    }
    let known: BTreeSet<&str> = golden.chats.iter().flat_map(said_in).collect();
    for line in set.chats.iter().flat_map(said_in) {
        let is_long = line.split_whitespace().count() > 5;
        assert!(!is_long || !known.contains(line), "a line of both: {line}");
    }
}
