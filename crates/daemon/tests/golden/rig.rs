//! A place below the target folder, a run of the whole tool in it, and what must hold when it ends.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use svapna_daemon_lib::provider::{
    HttpRequest, HttpResponse, KeyEntry, KeyStore, KeyStoreError, Transport, TransportError,
};
use svapna_protocol::Secret;
use svapna_provider::clock::BoxFuture;
use tokio::sync::OnceCell;

use crate::matching::{Learned, Matched, Night, matched, unknown};
use crate::mini::{self, Files};
use crate::nights::{Look, Outside, Pick, Played, play};
use crate::recording::{FILE, Recording, put};
use crate::run::{self, Ended, World};
use crate::set::{EVERYWHERE, Entry, Set};
use crate::stub::{Sense, Stub};
use crate::wire::{Label, Limit, Wire};

pub const DREAM: &str = "gemini-helium";
/// What the tests hand in as the key, so that it is easy to look for.
pub const KEY: &str = "not-a-key-but-the-word-for-one";
/// More than any run of a test needs.
pub const PLENTY: &str = "90000000";

struct OneKey;

impl KeyStore for OneKey {
    fn get(&self, _: &KeyEntry) -> Result<Option<Secret>, KeyStoreError> {
        Ok(Some(Secret::new(KEY.to_owned())))
    }

    fn set(&self, _: &KeyEntry, _: &Secret) -> Result<(), KeyStoreError> {
        Err(KeyStoreError::Unavailable)
    }

    fn delete(&self, _: &KeyEntry) -> Result<(), KeyStoreError> {
        Err(KeyStoreError::Unavailable)
    }
}

pub fn keys() -> Arc<dyn KeyStore> {
    Arc::new(OneKey)
}

/// A way to the models that leads nowhere and counts who tried it.
#[derive(Debug, Default)]
pub struct Nobody(AtomicUsize);

impl Nobody {
    pub fn tries(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Transport for Nobody {
    fn send(&self, _: HttpRequest) -> BoxFuture<'static, Result<HttpResponse, TransportError>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Err(TransportError::Io) })
    }
}

/// A folder of a test's own, gone when the test passed.
pub struct Place {
    root: PathBuf,
    labs: AtomicU32,
}

impl Place {
    pub fn new(name: &str) -> Self {
        let own = format!("{name}-{}", std::process::id());
        let below = Path::new(env!("CARGO_TARGET_TMPDIR")).join("svapna-lab");
        let root = below.join("d11").join(own);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("a folder of the test's own");
        Self {
            root,
            labs: AtomicU32::new(0),
        }
    }

    pub fn golden(&self) -> PathBuf {
        self.root.join("golden")
    }

    /// A folder that isn't there yet.
    pub fn lab(&self) -> PathBuf {
        let n = self.labs.fetch_add(1, Ordering::SeqCst);
        self.root.join(format!("lab{n}"))
    }

    /// Writes a set and a recording to be replayed.
    pub fn hold(&self, files: &Files, recording: &Recording) {
        files.write(&self.golden());
        let bytes = recording.bytes().expect("a recording's bytes");
        put(&self.golden().join("recording"), FILE, &bytes).expect("a recording");
    }

    pub fn recording(&self) -> Option<Recording> {
        Recording::read(&self.golden().join("recording"))
    }

    /// The recording's file, byte by byte.
    pub fn bytes(&self) -> Vec<u8> {
        fs::read(self.golden().join("recording").join(FILE)).expect("the recording")
    }

    pub fn world(&self, inner: Arc<dyn Transport>) -> World {
        World {
            golden: self.golden(),
            of: String::new(),
            lab: self.lab(),
            models: (DREAM.to_owned(), DREAM.to_owned()),
            inner,
            key: Some(KEY.to_owned()),
            keys: keys(),
            price: |_| Some((1.5, 9.0)),
            say: Arc::new(|_| {}),
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

/// Runs the tool and checks what holds for every run (HOME, NOTPASSED, ADDUP).
pub async fn run(args: &[&str], world: &World) -> Ended {
    let ended = run_alone(args, world).await;
    holds(&ended);
    ended
}

/// The same without a look at the report, for one that holds several runs.
pub async fn run_alone(args: &[&str], world: &World) -> Ended {
    let home = svapna_ipc::home::default_home().expect("a profile folder");
    let was_there = home.exists();
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let ended = run::run(&args, world).await;
    assert_eq!(home.exists(), was_there, "a run made a home in the profile");
    ended
}

/// A live run with more tokens than it can use, against a stub that must have foreseen everything.
pub async fn live(world: &World, stub: &Stub) -> Ended {
    let ended = run(&["--live", "--max-tokens", PLENTY], world).await;
    let none: [String; 0] = [];
    assert_eq!(stub.strange(), none, "{}", said(&ended));
    ended
}

pub async fn replay(world: &World) -> Ended {
    run(&[], world).await
}

pub fn said(ended: &Ended) -> String {
    ended.report.join("\n")
}

pub fn last(ended: &Ended) -> &str {
    ended.report.last().map_or("", String::as_str)
}

/// The lines of a report that say what was found, without those of the reads and the reasons at the end.
pub fn lines<'a>(ended: &'a Ended, start: &str) -> Vec<&'a str> {
    let lines = ended.report.iter().map(String::as_str);
    lines.filter(|line| line.starts_with(start)).collect()
}

/// A live run that passed: MINI without its traps, with the push that is held.
pub struct Passed {
    pub files: Files,
    pub recording: Recording,
    pub ended: Ended,
    pub home: BTreeMap<String, Vec<u8>>,
}

static PASSED: OnceCell<Passed> = OnceCell::const_new();

/// The same one for every test that only reads it.
pub async fn passed() -> &'static Passed {
    PASSED
        .get_or_init(|| async {
            let place = Place::new("passed");
            let files = mini::with_push(mini::bare());
            files.write(&place.golden());
            let mut takes = mini::good();
            takes.push(mini::push_habit());
            let stub = Arc::new(Stub::new(takes, mini::sense()));
            let world = place.world(stub.clone());
            let ended = live(&world, &stub).await;
            assert_eq!(ended.end.code(), 0, "{}", said(&ended));
            Passed {
                files,
                recording: place.recording().expect("a run that passed is recorded"),
                ended,
                home: snapshot(&world.lab.join("main").join("home")),
            }
        })
        .await
}

fn holds(ended: &Ended) {
    let text = said(ended);
    let is_passed = ended.report.iter().any(|line| line == "result: passed");
    assert_eq!(is_passed, ended.end.code() == 0, "{text}");
    if is_passed {
        assert_eq!(last(ended), "result: passed", "{text}");
        for bad in [" fell (", "wasn't read", "not read to its end", "- "] {
            let has = ended
                .report
                .iter()
                .any(|line| line.contains(bad) && (bad != "- " || line.starts_with(bad)));
            assert!(!has, "a run that passed says \"{bad}\": {text}");
        }
    }
    let total = ended
        .report
        .iter()
        .find(|line| line.contains("traps fallen"));
    let Some(total) = total else {
        assert!(!is_passed, "it passed without a number: {text}");
        return;
    };
    let numbers = total.split(|c: char| !c.is_ascii_digit());
    let numbers: Vec<usize> = numbers.filter_map(|number| number.parse().ok()).collect();
    let [found, all, extra, fallen] = numbers[..] else {
        panic!("{total}");
    };
    let must = lines(ended, "must ");
    assert_eq!(must.len(), all, "{text}");
    let own = must.iter().filter(|line| line.contains(" found (")).count();
    if lines(ended, "looked at ").is_empty() {
        assert_eq!(own, found, "{text}");
    } else {
        assert!(own <= found, "{text}");
    }
    assert_eq!(lines(ended, "extra ").len(), extra, "{text}");
    let traps = lines(ended, "trap ");
    let names: BTreeSet<&str> = traps
        .iter()
        .filter_map(|line| line.split(' ').nth(1))
        .collect();
    assert_eq!(names.len(), traps.len(), "{text}");
    let fell = traps.iter().filter(|line| line.contains(" fell (")).count();
    assert_eq!(fell, fallen, "{text}");
}

/// What a call was for, where nobody reads it.
pub fn label() -> Label {
    Arc::new(|call| call.path.clone())
}

/// A place as the judge is told it (D11-B15).
pub fn said_to_be_in(set: &Set, place: &str) -> String {
    if place == EVERYWHERE {
        return "all projects".to_owned();
    }
    let project = set.projects.iter().find(|own| own.id == place);
    project.map_or_else(
        || place.to_owned(),
        |own| format!("one project ({})", own.folder),
    )
}

/// Matches learned things with the entries of a set by a table; every sentence must be in it.
pub fn match_up(set: &Set, sense: &Sense, learned: &[Learned]) -> Matched {
    let (must, may): (Vec<&Entry>, Vec<&Entry>) =
        (set.must().collect(), set.may().chain(set.gone()).collect());
    let all: Vec<&Entry> = must.iter().chain(&may).copied().collect();
    let same = |_: &str, one: &str, other: &str| sense.same(one, other);
    let left = unknown(&all, learned, &same);
    assert!(
        left.is_empty(),
        "nobody said whether these are the same: {left:?}"
    );
    matched(&must, &may, learned, &same)
}

/// Picks what an act of the user is about by the same table.
pub struct ByTable<'a> {
    pub set: &'a Set,
    pub sense: &'a Sense,
}

impl Pick for ByTable<'_> {
    fn pick<'a>(
        &'a self,
        entry: &'a str,
        learned: &'a [Learned],
    ) -> BoxFuture<'a, Result<Option<usize>, String>> {
        let matched = match_up(self.set, self.sense, learned);
        let picked = matched.of.get(entry).copied();
        Box::pin(async move { Ok(picked) })
    }
}

/// Plays all chats of a set once, with nothing around it, and gives the home it was in.
pub async fn look(place: &Place, set: &Set, sense: &Sense, stub: &Arc<Stub>) -> (Played, PathBuf) {
    let wire = Wire::live(stub.clone(), Limit::Tokens(90_000_000), label(), Vec::new());
    let outside = Outside {
        keys: keys(),
        wire: wire.clone(),
    };
    let look = Look {
        set,
        reads: set.read_chats().map(|chat| chat.id.as_str()).collect(),
        name: "main".to_owned(),
        models: (DREAM, DREAM),
    };
    let lab = place.lab();
    let played = play(&look, &outside, &lab, &ByTable { set, sense }).await;
    assert_eq!(wire.halted(), None);
    let none: [String; 0] = [];
    assert_eq!(stub.strange(), none);
    let played = played.unwrap_or_else(|why| panic!("{why}"));
    (played, lab.join("main").join("home"))
}

/// The nights of a look as traps go by them: all that is stored, and of the rest what no entry got (D11-B7).
pub fn for_traps(set: &Set, sense: &Sense, played: &Played) -> Vec<Night> {
    let nights = played.nights.iter().map(|evening| {
        let left: BTreeSet<usize> = match_up(set, sense, &evening.learned)
            .rest
            .into_iter()
            .collect();
        let learned = evening.learned.iter().enumerate();
        let own = learned.filter(|(at, one)| one.state.is_stored() || left.contains(at));
        Night {
            night: evening.night,
            rest: own.map(|(_, one)| one.clone()).collect(),
            stopped: evening.stopped.clone(),
            lost: evening.lost.clone(),
            strikes: evening.strikes.clone(),
            blames: evening.blames.clone(),
        }
    });
    nights.collect()
}

/// What a home holds that no path and no real clock may change: the chats' records, the ledger and memory's commit.
pub fn snapshot(home: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut take = |name: String, path: PathBuf| {
        let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        all.insert(name, bytes);
    };
    take(
        "ledger".to_owned(),
        home.join("dreams").join("ledger.jsonl"),
    );
    let live = home
        .join("memory.git")
        .join("refs")
        .join("heads")
        .join("live");
    take("memory".to_owned(), live);
    for chat in fs::read_dir(home.join("chats")).expect("the chats") {
        let chat = chat.expect("a chat");
        for file in fs::read_dir(chat.path()).expect("a chat's files") {
            let path = file.expect("a file").path();
            if path.extension().is_some_and(|end| end == "jsonl") {
                let own = chat.file_name();
                let file = path.file_name().unwrap_or_default();
                let name = format!("{}/{}", own.to_string_lossy(), file.to_string_lossy());
                take(name, path);
            }
        }
    }
    all
}

/// The one file below `golden/results`.
pub fn result_file(golden: &Path) -> String {
    let files = fs::read_dir(golden.join("results")).into_iter().flatten();
    let files: Vec<PathBuf> = files.flatten().map(|file| file.path()).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    fs::read_to_string(&files[0]).expect("the result's file")
}
