//! Size and hostile input (O4-A16): T-O4-51 and T-O4-52, best of three runs under a generous bound.

use std::time::{Duration, Instant};

use svapna_policy::{Change, validate_repo_glob};

use crate::fuzz_gen::Rng;
use crate::generate::{fill, status};
use crate::harness::{R0, S, changes, show};
use crate::reference::model;

const CHANGES: usize = 50_000;

/// 200 distinct entries in five shapes, none of which matches a path made of `q` names.
fn list(tag: char) -> Vec<String> {
    (0..40)
        .flat_map(|i| {
            [
                format!("**/{tag}name{i}*/**"),
                format!("*.{tag}ext{i}"),
                format!("{tag}top{i}/b/**"),
                format!("[ab]x{tag}{i}.*"),
                format!("{tag}dir{i}/"),
            ]
        })
        .collect()
}

fn quiet_path(rng: &mut Rng) -> String {
    let comps: Vec<String> = (0..2 + rng.below(7))
        .map(|_| format!("q{}.rs", rng.below(5_000)))
        .collect();
    comps.join("/")
}

/// Runs the guard three times and returns the fastest, printing all three.
fn best_of_three(label: &str, s: &S, input: &[Change]) -> Duration {
    let lists = s.lists();
    let times: Vec<Duration> = (0..3)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(s.raw(&lists, input));
            start.elapsed()
        })
        .collect();
    println!("{label}: {times:?}");
    times.into_iter().min().expect("three runs")
}

/// T-O4-51 (O4-A16, N1): 50,000 changes against 200 entries per list, with no match at all and with a usual mix.
#[test]
fn t51_fifty_thousand_changes() {
    let mut rng = Rng::new(0x51);
    let (tf, cc) = (list('t'), list('c'));
    let mut runs: Vec<String> = (0..100).map(|i| format!("{R0}/run/s{i}.sh")).collect();
    runs.extend((0..100).map(|i| format!("C:/other/run/s{i}.sh")));
    let s = S {
        tf,
        cc,
        runs,
        ..S::empty()
    };
    let mut set = |tests: usize, config: usize, scripts: usize| -> Vec<Change> {
        (0..CHANGES)
            .map(|_| {
                let at = rng.below(1_000);
                let path = if at < tests {
                    let entry = rng.pick(&s.tf).clone();
                    format!("{}/q", fill(&mut rng, &entry).join("/"))
                } else if at < tests + config {
                    let entry = rng.pick(&s.cc).clone();
                    format!("{}/q", fill(&mut rng, &entry).join("/"))
                } else if at < tests + config + scripts {
                    format!("run/s{}.sh", rng.below(100))
                } else {
                    quiet_path(&mut rng)
                };
                Change {
                    path,
                    status: status(&mut rng),
                }
            })
            .collect()
    };
    let (worst, mixed) = (set(0, 0, 0), set(50, 10, 2));
    let _quiet = crate::support::timing_guard();
    let r = s.run(&worst);
    assert_eq!((r.tests_and_check_config.len(), r.rest.len()), (0, CHANGES));
    let r = s.run(&mixed);
    let hits = r.tests_and_check_config.len();
    assert_eq!(hits + r.rest.len(), CHANGES);
    assert!((1_000..6_000).contains(&hits), "{hits} on the surface");
    for input in [&worst, &mixed] {
        let sample = &input[..1_000];
        assert_eq!(show(&s.run(sample)), show(&model(&s, sample)));
    }
    for (label, input) in [("worst", &worst), ("mixed", &mixed)] {
        let best = best_of_three(label, &s, input);
        assert!(best < Duration::from_secs(30), "{label} took {best:?}");
    }
}

/// T-O4-52 (O4-A16, N1, I2): hostile patterns against hostile paths finish.
#[test]
fn t52_hostile_patterns() {
    let deep = format!("{}zz", "**/".repeat(99));
    let stars = format!("{}*b", "*a".repeat(149));
    assert_eq!((deep.len(), stars.len()), (299, 300));
    let rows = [
        (deep, format!("M:{}y", "a/".repeat(1_999))),
        (stars, format!("M:{}", "a".repeat(4_096))),
    ];
    let _quiet = crate::support::timing_guard();
    for (entry, text) in rows {
        assert!(validate_repo_glob(&entry));
        let s = S::empty().tf(&[&entry]);
        s.one(&text, "ot");
        let best = best_of_three(&entry[..6], &s, &changes(&[&text]));
        assert!(best < Duration::from_secs(10), "{entry} took {best:?}");
    }
}
