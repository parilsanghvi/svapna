//! A starter killed at random moments leaves none of its children behind (PS-T1 to PS-T4).

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::h::{self, CHILD, LONG, Lab, MODE, OUT};

const KILLS: usize = 150;
const AT_ONCE: usize = 4;

struct Killed {
    rounds: usize,
    starts: u64,
}

/// A small generator, so the moments differ between runs and a printed seed repeats them.
struct Random(AtomicU64);

impl Random {
    fn new(label: &str) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_secs() ^ (u64::from(d.subsec_nanos()) << 20));
        println!("{label}: seed {now}");
        Self(AtomicU64::new(now))
    }

    fn below(&self, limit: u64) -> u64 {
        const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut z = self.0.fetch_add(STEP, Ordering::Relaxed).wrapping_add(STEP);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % limit
    }
}

/// Runs the `how` starter `kills` times, four at once, ending each at a random moment; stops early once `enough` says so.
fn kill_starters(
    children: &Lab,
    how: &str,
    kills: usize,
    enough: impl Fn(usize) -> bool + Sync,
) -> Killed {
    let starters = Lab::new("starter");
    let random = Random::new(how);
    let next = AtomicUsize::new(0);
    let starts = AtomicU64::new(0);
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE {
            s.spawn(|| {
                while !stop.load(Ordering::SeqCst) && next.fetch_add(1, Ordering::SeqCst) < kills {
                    starts.fetch_add(
                        kill_one(children, &starters, how, &random),
                        Ordering::SeqCst,
                    );
                    if enough(next.load(Ordering::SeqCst)) {
                        stop.store(true, Ordering::SeqCst);
                    }
                }
            });
        }
    });
    let killed = Killed {
        rounds: next.load(Ordering::SeqCst).min(kills),
        starts: starts.load(Ordering::SeqCst),
    };
    println!(
        "{how}: {} kills, {} starts begun",
        killed.rounds, killed.starts
    );
    killed
}

/// Kills one starter up to 15 ms into its first to fourth start; how many starts it had begun.
fn kill_one(children: &Lab, starters: &Lab, how: &str, random: &Random) -> u64 {
    let log = starters.fresh("starts");
    let mut starter = Command::new(&starters.exe)
        .env(MODE, how)
        .env(OUT, &log)
        .env(CHILD, &children.exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("starter");
    let nth = 1 + random.below(4);
    let begun = h::wait_for_fast(LONG, || size(&log) >= nth);
    let until = Instant::now() + Duration::from_micros(random.below(15_000));
    while Instant::now() < until {
        std::hint::spin_loop();
    }
    let ended = starter.try_wait().expect("starter status");
    // Read before the kill: while Windows ends a process, its next start can still be refused with access denied.
    let written = std::fs::read(&log).unwrap_or_default();
    starter.kill().expect("kill");
    starter.wait().expect("wait");
    let written = String::from_utf8_lossy(&written);
    assert!(begun, "a starter didn't begin start {nth}: {written}");
    assert!(ended.is_none(), "a starter ended by itself: {ended:?}");
    assert!(!written.contains('!'), "a start failed: {written}");
    written.len() as u64
}

fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map_or(0, |m| m.len())
}

fn nothing_left(how: &str, kills: usize) {
    let children = Lab::new("child");
    let killed = kill_starters(&children, how, kills, |_| false);
    assert_eq!(killed.rounds, kills);
    assert!(
        killed.starts > kills as u64,
        "the kills didn't land in a working loop"
    );
    h::wait_for(Duration::from_secs(15), || children.running() == 0);
    let left = children.running();
    assert_eq!(left, 0, "{left} processes left behind by {kills} kills");
}

/// PS-T1: a starter killed inside `spawn_in_job` leaves nothing (PS1, PS3, PS5).
#[test]
fn ps_t1_killed_in_spawn_in_job() {
    nothing_left("loop-job", KILLS);
}

/// PS-T2: a starter killed inside `launch` with two jobs leaves nothing (PS1 to PS3, PS5, J3).
#[test]
fn ps_t2_killed_in_launch() {
    nothing_left("loop-launch", KILLS);
}

/// PS-T3: the same kills do leave processes behind when a child is created suspended and then put in its job, as before issue 280.
#[test]
fn ps_t3_the_old_start_leaves_processes() {
    let children = Lab::new("old");
    let killed = kill_starters(&children, "loop-old", KILLS, |done| {
        done % 20 == 0 && children.running() > AT_ONCE
    });
    std::thread::sleep(Duration::from_secs(3));
    let left = children.running();
    println!("loop-old: {left} left behind by {} kills", killed.rounds);
    assert!(left > 0, "the kill test can't see the old fault");
    h::end_named(&children.name);
    assert!(
        h::wait_for(Duration::from_secs(15), || children.running() == 0),
        "the leftovers can't be ended"
    );
}

/// PS-T4: a thousand kills of each starter.
#[test]
#[ignore = "two thousand kills: run on demand with --ignored --nocapture"]
fn ps_t4_many_kills() {
    nothing_left("loop-job", 1000);
    nothing_left("loop-launch", 1000);
}
