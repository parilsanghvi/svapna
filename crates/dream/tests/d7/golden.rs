//! The night in which every line of D7 is written, by hand (T-D7-54), how big a ledger gets (T-D7-57), and where the numbers stand (T-D7-01).

use std::path::{Path, PathBuf};

use serde_json::json;
use svapna_dream::{BenchState, Label, Origin, Status};

use crate::home::Home as Folder;
use crate::house::Home;
use crate::world::*;

const DAY10: &str = "2027-01-01";
const DAY11: &str = "2027-01-02";
const LATE_AT: &str = "2027-01-01T17:30:00Z";

fn conv(n: u32) -> String {
    format!("cnv0000{n}")
}

/// NIGHT(11), whose last ended day is DAY(10), after a night that saw nothing of it.
fn full_night() -> Home {
    let convs: Vec<String> = (2..=6).map(conv).collect();
    let mut ids = vec![IDX, CONV, RCONV, PREF, UPREF, PTR, PTR2, "ptr00003"];
    ids.extend(convs.iter().map(String::as_str));
    let mut world = World::new(&ids)
        .task(Task::new(1, 7, Label::PassedFirst).declares(&[CONV]))
        .task(Task::new(2, 7, Label::Failed).blames(&convs[0]))
        .task(
            Task::new(3, 7, Label::PassedFirst)
                .declares(&[&convs[1]])
                .because(7, svapna_dream::reading::Cause::Model, None),
        )
        .act(on(10, LATE), &convs[3], What::Restore)
        .act(on(10, LATE + 1), CONV, What::Place(true))
        .act(on(10, LATE + 2), "ptr00003", What::Recode)
        .against(on(10, LATE + 3), RCONV, 5)
        .against_found(on(10, LATE + 4), PREF, "l:w0000009", 11)
        .act(on(11, WORDS), "mde00001", What::Make(false))
        .act(on(11, COMMIT), &convs[4], What::Place(true))
        .mark(11, &convs[0], 2, false)
        .mark(11, &convs[0], 2, true)
        .code(PTR, &[(9, Some(true))])
        .code(PTR2, &[(5, Some(true)), (11, Some(false))])
        .code("ptr00003", &[(1, Some(false))]);
    world.start.get_mut(&id("ptr00003")).expect("it").kind = svapna_memory::Kind::ProjectPointer;
    world.again.push(Again {
        node: id(&convs[2]),
        message: 7,
        at: on(10, LATE + 5),
        found: 11,
        origin: Origin::Typed,
        written: 11,
    });
    let scores = [
        (CONV, 50_000),
        (&convs[0], 60_000),
        (&convs[1], 12_000),
        (&convs[2], 12_000),
        (&convs[3], 12_000),
        (&convs[4], 20_000),
        (RCONV, 60_000),
        (PREF, 60_000),
        (UPREF, 60_000),
        (PTR, 60_000),
        (PTR2, 60_000),
        ("ptr00003", 60_000),
    ];
    let mut home = Home::after(world, 9, &scores);
    for node in &convs[1..4] {
        home = home.known_bench(node, BenchState::Deletion, 5);
    }
    let home = home.known_bench(PTR2, BenchState::Stale, 5);
    home.known_strike(&convs[0], 90, 5).sleep([10, 11])
}

/// The lines of D7 in NIGHT(11), one after another.
fn golden() -> Vec<(String, String)> {
    let bench = |node: &str, state: &str| {
        (
            format!("bench:{node}:{state}:{DAY10}"),
            format!(
                r#"{{"kind":"bench","node":"{node}","state":"{state}","since":"{DAY10}","from":"{DAY10}","until":null}}"#
            ),
        )
    };
    let set = |node: &str, how: &str, value: u32, day: &str| {
        (
            format!("scoreSet:{node}:{how}"),
            format!(r#"{{"kind":"scoreSet","node":"{node}","value":{value},"day":"{day}"}}"#),
        )
    };
    let score = |node: &str, how: &str, delta: i64| {
        (
            format!("score:{node}:{how}"),
            format!(r#"{{"kind":"score","node":"{node}","delta":{delta},"day":"{DAY10}"}}"#),
        )
    };
    let on_day = |kind: &str, node: &str, act: u32, day: &str| {
        (
            format!("{kind}:{node}:{}", commit(act)),
            format!(r#"{{"kind":"{kind}","node":"{node}","day":"{day}"}}"#),
        )
    };
    let of_task = |kind: &str| {
        (
            format!("{kind}:cnv00002:{}", tk(2)),
            format!(
                r#"{{"kind":"{kind}","node":"cnv00002","task":"{}"}}"#,
                tk(2)
            ),
        )
    };
    let decay = |scope: &str, amounts: &str| {
        (
            format!("decay:{scope}:{DAY10}"),
            format!(r#"{{"kind":"decay","scope":"{scope}","day":"{DAY10}","amounts":{amounts}}}"#),
        )
    };
    // No task ended on DAY(10), so tonight's root decides, with CONV and cnv00006 in it (DY3).
    let in_pa = r#"{"250":["cnv00001","cnv00006","prf00001","rcn00001"],"500":["cnv00002","cnv00003","cnv00004","ptr00001","ptr00003"]}"#;
    vec![
        set("mde00001", "first", 50_000, DAY11),
        (
            format!("cleared:cnv00005:{}", commit(1)),
            format!(r#"{{"kind":"cleared","node":"cnv00005","day":"{DAY10}","at":"{LATE_AT}"}}"#),
        ),
        set("cnv00005", &format!("restore:{}", commit(1)), 50_000, DAY10),
        bench("cnv00005", "none"),
        on_day("placedByUser", CONV, 2, DAY10),
        on_day("codeChanged", "ptr00003", 3, DAY10),
        score(RCONV, &format!("contradicted:{}", tk(5)), -25_000),
        score(PREF, "contradicted:w0000009", -25_000),
        score(CONV, &format!("reward:{}", tk(1)), 5_000),
        (
            format!("strike:cnv00002:{}", tk(2)),
            format!(
                r#"{{"kind":"strike","node":"cnv00002","task":"{}","day":"{DAY10}"}}"#,
                tk(2)
            ),
        ),
        score("cnv00002", &format!("blame:{}", tk(90)), -10_000),
        score("cnv00002", &format!("blame:{}", tk(2)), -10_000),
        score("cnv00003", &format!("reward:{}", tk(3)), 5_000),
        decay(PA, in_pa),
        decay("user", r#"{"250":["vpf00001"]}"#),
        bench("cnv00006", "deletion"),
        set("cnv00003", &format!("rescue:{}", tk(3)), 35_000, DAY10),
        bench("cnv00003", "none"),
        set("cnv00004", &format!("rescue:{CH1}:7"), 35_000, DAY10),
        bench("cnv00004", "none"),
        on_day("placedByUser", "cnv00006", 5, DAY11),
        of_task("notWorking"),
        of_task("missed"),
        (
            format!("look:{PA}:{DAY10}"),
            format!(
                r#"{{"kind":"look","project":"{PA}","day":"{DAY10}","stale":["ptr00001"],"found":["ptr00002","ptr00003"]}}"#
            ),
        ),
        bench(PTR2, "none"),
        bench(PTR, "stale"),
    ]
}

#[test]
fn t54_the_golden_night() {
    let home = full_night();
    let of_others = [
        "day:",
        "seen:",
        "label:",
        "cause:",
        "contradicted:",
        "source:",
    ];
    let own = home.lines.iter().filter(|line| {
        line.night == 11 && !of_others.iter().any(|kind| line.key.starts_with(kind))
    });
    let own = own.map(|line| {
        let text = serde_json::to_string(&line.event).expect("json");
        (line.key.clone(), text)
    });
    let (got, want) = (own.collect::<Vec<_>>(), golden());
    for (got, want) in got.iter().zip(&want) {
        assert_eq!(got, want);
    }
    assert_eq!(got.len(), want.len());
    for (task, cause, node) in [(2, "memory", json!("cnv00002")), (3, "model", json!(null))] {
        let key = format!("cause:{}", tk(task));
        let line = home
            .lines
            .iter()
            .find(|line| line.key == key)
            .expect("a cause");
        let want = json!({"kind": "cause", "task": tk(task), "cause": cause, "node": node});
        assert_eq!(json!(line.event), want);
    }
}

#[test]
fn t54_the_form_of_a_key() {
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || "-_.:".contains(c);
    for (key, event) in golden() {
        assert!(key.len() <= 200 && key.chars().all(is_allowed), "{key}");
        let kind = key.split(':').next().expect("a kind");
        assert!(event.starts_with(&format!(r#"{{"kind":"{kind}""#)), "{key}");
    }
}

/// A whole ledger with this one line.
fn status_of(key: &str, event: &str) -> Status {
    let folder = Folder::bare("one-line");
    let line = format!(
        r#"{{"v":1,"key":"{key}","at":"2027-01-02T17:10:00.000Z","by":"user","event":{event}}}"#
    );
    folder.write("ledger.jsonl", format!("{line}\n"));
    let svapna = folder.open_no_git();
    svapna.status()
}

#[test]
fn t54_lines_that_no_ledger_may_hold() {
    for (key, event) in golden() {
        let needs_a_score = ["score:", "strike:", "decay:"]
            .iter()
            .any(|kind| key.starts_with(kind));
        if !needs_a_score {
            let status = status_of(&key, &event);
            assert!(
                !matches!(status, Status::Unavailable { .. }),
                "{key}: {status:?}"
            );
        }
    }
    let bench = |more: &str| {
        format!(r#"{{"kind":"bench","node":"cnv00001","state":"deletion",{more}"until":null}}"#)
    };
    let bench_key = format!("bench:cnv00001:deletion:{DAY10}");
    let source_key = format!("source:cnv00001:{CH1}:7");
    let source = |more: &str| {
        format!(
            r#"{{"kind":"source","node":"cnv00001","chat":"{CH1}","task":null,"message":7{more}}}"#
        )
    };
    let cause = format!(
        r#"{{"kind":"cause","task":"{}","cause":"luck","node":null}}"#,
        tk(1)
    );
    let rows = [
        (
            "no `since`",
            bench_key.clone(),
            bench(r#""from":"2027-01-01","#),
        ),
        (
            "no `from`",
            bench_key.clone(),
            bench(r#""since":"2027-01-01","#),
        ),
        (
            "no day",
            bench_key,
            bench(r#""since":"2027-01-32","from":"2027-01-01","#),
        ),
        (
            "no `day`",
            source_key.clone(),
            source(r#","origin":"typed""#),
        ),
        ("no `origin`", source_key, source(r#","day":"2027-01-01""#)),
        ("a sixth cause", format!("cause:{}", tk(1)), cause),
    ];
    for (what, key, event) in rows {
        let status = status_of(&key, &event);
        assert!(
            matches!(status, Status::Unavailable { .. }),
            "{what}: {status:?}"
        );
    }
}

#[test]
fn t57_how_big_the_ledger_gets() {
    let name = |letter: char, n: usize| format!("{letter}{n:07}");
    let convs: Vec<String> = (0..180).map(|n| name('c', n)).collect();
    let with_code: Vec<String> = (0..20).map(|n| name('p', n)).collect();
    let prefs: Vec<String> = (0..50).map(|n| name('v', n)).collect();
    let all = convs.iter().chain(&with_code).chain(&prefs);
    let ids: Vec<&str> = all.map(String::as_str).collect();
    let mut world = World::new(&ids);
    for node in &prefs {
        let start = world.start.get_mut(&id(node)).expect("it");
        start.scope = svapna_memory::Scope::User;
        start.kind = svapna_memory::Kind::UserPreference;
    }
    for node in &with_code {
        world = world.code(node, &[(0, Some(false))]);
    }
    for n in 0..250 {
        let task = usize::try_from(n).expect("small");
        world = world.task(Task::new(task, n, Label::NoSignal));
    }
    let home = Home::new(world).sleep(0..=250);
    let of = |kind: &str| {
        let own = home.lines.iter().filter(|line| line.key.starts_with(kind));
        own.map(|line| line.night).collect::<Vec<_>>()
    };
    assert_eq!(of("scoreSet:"), vec![0; 250]);
    let falls = of("bench:");
    assert_eq!(falls.len(), 250);
    assert_eq!(
        falls.iter().filter(|night| **night == 62).count(),
        200,
        "on DAY(61)"
    );
    let decays = of("decay:").len();
    let looks = of("look:").len();
    assert!(decays <= 2 * 251 && looks <= 251, "{decays} and {looks}");
    for n in 1..=250 {
        let night = home.nights[&n].keys.iter();
        let own = night.filter(|key| {
            ["decay:", "look:", "bench:"]
                .iter()
                .any(|kind| key.starts_with(kind))
        });
        let most = if falls.contains(&n) { 203 } else { 3 };
        assert!(own.count() <= most, "NIGHT({n})");
    }
    let gone = |night| home.gone.values().filter(|(n, _)| *n == night).count();
    assert_eq!([91, 92, 93, 94, 95, 96].map(gone), [0, 50, 50, 50, 50, 0]);
    let sizes = home.lines.iter().map(|line| {
        let whole =
            json!({"v": 1, "key": line.key, "at": line.at, "by": tk(1), "event": line.event});
        whole.to_string().len() + 1
    });
    let sizes: Vec<usize> = sizes.collect();
    assert!(sizes.iter().sum::<usize>() < 2 * 1024 * 1024);
    assert!(sizes.iter().all(|size| *size < 256 * 1024));
}

fn sources(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).expect("a folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            all.extend(sources(&path));
        } else if path.extension().is_some_and(|end| end == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source file");
            all.push((path, text));
        }
    }
    all
}

#[test]
fn t01_the_numbers_stand_in_one_place() {
    let scores = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("scores");
    let all = sources(&scores);
    let (numbers, rest): (Vec<_>, Vec<_>) = all
        .iter()
        .partition(|(path, _)| path.ends_with("numbers.rs"));
    let numbers = numbers[0].1.replace('_', "");
    for value in [
        "50000", "5000", "2000", "1000", "250", "500", "-10000", "-25000", "20000", "35000", "30",
    ] {
        let set = format!(" = {value};");
        assert_eq!(numbers.matches(&set).count(), 1, "{value}");
    }
    let big = [
        "50_000", "5_000", "2_000", "1_000", "10_000", "25_000", "20_000", "35_000",
    ];
    for (path, text) in rest {
        for value in big {
            assert!(!text.contains(value), "{value} in {}", path.display());
        }
    }
    // These two ask the chats and memory, and hand the rest what they found.
    let asks = |path: &Path| path.ends_with("night.rs") || path.ends_with("read.rs");
    for (path, text) in all.iter().filter(|(path, _)| !asks(path)) {
        for word in [
            "f32",
            "f64",
            "::now(",
            "dyn Clock",
            "std::fs",
            "std::process",
            "svapna_provider",
        ] {
            assert!(!text.contains(word), "{word} in {}", path.display());
        }
    }
}
