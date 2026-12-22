//! What is remembered, who waits for whom, and what time and a cancel do to a check (T-M2-82, 83, 94 to 99).

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};

use svapna_memory::{
    AtCommit, AtTip, Checkout, CodeRef, NodeFile, RefResult, RefState, Resolver, SymbolState,
    Unchecked,
};
use svapna_store::git::modes::GitError;

use crate::build::*;
use crate::co::*;
use crate::fake::*;
use crate::h::{Lab, far, within};
use crate::resolver::assert_all_unchecked;

const PRESENT: RefResult = RefResult::Present;
const TIMED_OUT: RefResult = RefResult::Unchecked(Unchecked::TimedOut);
const CANCELLED: RefResult = RefResult::Unchecked(Unchecked::Cancelled);
const SECOND: Duration = Duration::from_secs(1);
/// What a slow machine may add to any time here.
const SLACK: Duration = Duration::from_millis(2_500);

fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

/// A resolver over a fake repo whose `main` moved, every file changed.
struct Bench {
    fake: Arc<Fake>,
    resolver: Resolver,
    checkout: Checkout,
    lab: Lab,
}

const FILES: usize = 10;

impl Bench {
    fn new() -> Self {
        let mut world = World::default();
        let paths: Vec<String> = (0..FILES).map(|k| format!("src/{k}.ts")).collect();
        for commit in 1..=2 {
            let one = |path: &'_ String| file(&format!("run {path} {commit}"));
            let files: Vec<_> = paths.iter().map(|path| (&**path, one(path))).collect();
            world.commit(&c(commit), &files);
        }
        world.set(MAIN, &c(2));
        let (lab, checkout) = folder("m2-turns");
        let fake = Fake::new(world);
        Self {
            resolver: Resolver::new(fake.clone()),
            fake,
            checkout,
            lab,
        }
    }

    fn at_commit(&self, refs: &[CodeRef], deadline: Instant, cancel: &Flag) -> Vec<RefResult> {
        let (project, checkout) = (project_id("PA"), &self.checkout);
        let resolver = &self.resolver;
        let got = resolver.check_at_commit(&project, checkout, refs, deadline, cancel);
        each(&got, refs)
    }

    fn project(&self, refs: &[CodeRef]) -> Vec<RefState> {
        self.project_as("PA", 1, refs, &Flag::default())
    }

    fn project_as(&self, name: &str, memory: u8, refs: &[CodeRef], cancel: &Flag) -> Vec<RefState> {
        let (project, commit) = (project_id(name), memory_commit(memory));
        self.resolver
            .check_project(&project, &self.checkout, commit, refs, cancel)
    }

    fn node(&self, refs: &[CodeRef]) -> Vec<RefState> {
        self.node_as("PA", refs, &Flag::default())
    }

    fn node_as(&self, name: &str, refs: &[CodeRef], cancel: &Flag) -> Vec<RefState> {
        let node = NodeFile {
            code_refs: refs.to_vec(),
            ..n("A node")
        };
        let (project, commit) = (project_id(name), memory_commit(1));
        self.resolver
            .check_node(&project, &self.checkout, commit, &node, cancel)
    }

    /// How many searches there were since the last time this was asked.
    fn searches(&self) -> usize {
        let calls = self.fake.take();
        calls.iter().filter(|call| call.form == Form::V2).count()
    }
}

/// Refs to every file, each with a symbol and on `main`.
fn refs_to(symbol: &str) -> Vec<CodeRef> {
    let of = |k| with_symbol(at(&c(1), &format!("src/{k}.ts")), symbol);
    (0..FILES).map(|k| on_branch(of(k), "main")).collect()
}

#[test]
fn t82_a_call_gets_ten_seconds() {
    let bench = Bench::new();
    bench.fake.script(|_, _| Some(Err(GitError::TimedOut)));
    let got = bench.at_commit(&refs_to("run"), within(30_000), &Flag::default());
    assert_eq!(got, [TIMED_OUT; FILES]);
    let calls = bench.fake.take();
    assert_eq!(forms(&calls), [Form::V1]);
    assert_eq!(calls[0].limit, 10 * SECOND);
}

#[test]
fn t82_a_write_gets_its_deadline_and_no_more() {
    let bench = Bench::new();
    let each_takes = |form| if form == Form::V1 { ms(900) } else { ms(400) };
    bench
        .fake
        .script(move |call, _| takes(call, each_takes(call.form)));
    let deadline = within(3_000);
    let got = bench.at_commit(&refs_to("run"), deadline, &Flag::default());
    assert!(deadline.elapsed() < SECOND + SLACK);
    let calls = bench.fake.take();
    for call in &calls {
        assert!(call.at < deadline, "a call after the deadline");
        assert!(call.limit <= deadline - call.at + ms(100), "{call:?}");
    }
    let answered = calls
        .iter()
        .filter(|call| call.limit >= each_takes(call.form));
    let answered = answered.filter(|call| call.form == Form::V2).count();
    assert!((1..=5).contains(&answered), "{answered}");
    assert_eq!(got[..answered], vec![PRESENT; answered]);
    assert_eq!(got[answered..], vec![TIMED_OUT; FILES - answered]);
    let searches = calls.len() - 1;
    assert!((answered..=answered + 1).contains(&searches));
}

#[test]
fn t82_two_projects_share_one_deadline() {
    for (first_takes, second_runs) in [(ms(2_500), true), (ms(9_000), false)] {
        let bench = Bench::new();
        bench
            .fake
            .script(move |call, _| (call.nth == 0).then(|| takes(call, first_takes)).flatten());
        let deadline = within(3_000);
        let refs = [at(&c(1), "src/0.ts")];
        let ask = |name: &str| {
            let (project, cancel) = (project_id(name), Flag::default());
            let checkout = &bench.checkout;
            let resolver = &bench.resolver;
            let got = resolver.check_at_commit(&project, checkout, &refs, deadline, &cancel);
            got.get(&project, &refs[0]).expect("a result")
        };
        let first = ask("PA");
        let second = ask("PB");
        let calls = bench.fake.take();
        if second_runs {
            assert_eq!(first, PRESENT);
            if let Some(call) = calls.get(1) {
                assert!(call.limit <= ms(500), "{:?}", call.limit);
            }
            assert!(matches!(second, PRESENT | TIMED_OUT));
        } else {
            assert_eq!((first, second), (TIMED_OUT, TIMED_OUT));
            assert_eq!(calls.len(), 1, "nothing starts with no time left");
        }
    }
}

#[test]
fn t82_one_hung_search() {
    let bench = Bench::new();
    bench.fake.script(|call, _| {
        let hangs = call.form == Form::V2 && call.nth == 0;
        hangs.then_some(Err(GitError::TimedOut))
    });
    let got = bench.at_commit(&refs_to("run")[..2], within(30_000), &Flag::default());
    assert_eq!(got, [TIMED_OUT, PRESENT]);
}

#[test]
fn t82_a_git_that_ignores_its_limit() {
    let bench = Bench::new();
    bench.fake.script(|_, _| {
        sleep(ms(8_000));
        None
    });
    let start = Instant::now();
    let deadline = start + ms(300);
    let got = bench.at_commit(&refs_to("run"), deadline, &Flag::default());
    let took = start.elapsed();
    assert_eq!(got, [TIMED_OUT; FILES]);
    assert!(took < ms(300) + SECOND + SLACK, "{took:?}");
}

#[test]
fn t83_cancelled_before_and_during_the_first_call() {
    let bench = Bench::new();
    let cancel = Flag::default();
    cancel.set();
    let got = bench.at_commit(&refs_to("run"), far(), &cancel);
    assert_eq!(got, [CANCELLED; FILES]);
    assert_all_unchecked(
        &bench.project_as("PA", 1, &refs_to("run"), &cancel),
        Unchecked::Cancelled,
    );
    assert_eq!(bench.fake.take().len(), 0);

    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    bench
        .fake
        .script(move |call, cancel| held.hold(call, cancel));
    let cancel = Flag::default();
    let got = std::thread::scope(|s| {
        let asking = s.spawn(|| bench.at_commit(&refs_to("run"), far(), &cancel));
        gate.wait_for(1);
        cancel.set();
        asking.join().expect("the results")
    });
    assert_eq!(got, [CANCELLED; FILES]);
    crate::h::wait_until("the read is given up", || gate.cancelled() == 1);
    assert_eq!(forms(&bench.fake.take()), [Form::V1]);
}

#[test]
fn t83_cancelled_after_three_answers() {
    let bench = Bench::new();
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    bench.fake.script(move |call, cancel| {
        let fourth = call.form == Form::V2 && call.nth == 3;
        fourth.then(|| held.hold(call, cancel)).flatten()
    });
    let refs = refs_to("run");
    let cancel = Flag::default();
    let got = std::thread::scope(|s| {
        let asking = s.spawn(|| bench.at_commit(&refs, far(), &cancel));
        gate.wait_for(1);
        cancel.set();
        asking.join().expect("the results")
    });
    crate::h::wait_until("the read is given up", || gate.cancelled() == 1);
    assert_eq!(bench.searches(), 4);
    bench.fake.unscript();
    let again = bench.at_commit(&refs, far(), &Flag::default());
    assert_eq!(again, [PRESENT; FILES]);
    assert_eq!(bench.searches(), 7, "the first three were kept");
    assert_eq!(got[..3], [PRESENT; 3], "the answers it had");
    assert_eq!(got[3..], [CANCELLED; 7]);
}

#[test]
fn t94_what_the_cache_answers() {
    for (symbol, state) in [
        ("run", SymbolState::Present),
        ("walk", SymbolState::Missing),
    ] {
        let bench = Bench::new();
        let refs = refs_to(symbol);
        let all = |states: Vec<RefState>| states.iter().all(|s| s.symbol == state);
        assert!(all(bench.node(&refs)));
        assert_eq!(bench.searches(), 10);
        assert!(all(bench.node(&refs)));
        assert_eq!(bench.searches(), 0, "the same again");

        bench.fake.change(|world| {
            let files = world.commits[&c(2)].clone();
            world.commits.insert(c(3), files);
            world.set(MAIN, &c(3));
        });
        assert!(all(bench.node(&refs)));
        assert_eq!(bench.searches(), 0, "the tip alone moved");

        bench
            .fake
            .change(|world| world.put(&c(3), "src/4.ts", file("run anew")));
        assert!(all(bench.node(&refs)));
        let calls = bench.fake.take();
        let searched: Vec<_> = calls.iter().filter(|c| c.form == Form::V2).collect();
        assert_eq!(searched.len(), 1, "one file changed");
        assert_eq!(searched[0].searched().2, "src/4.ts");

        assert!(all(bench.node_as("PB", &refs[..1], &Flag::default())));
        assert_eq!(bench.searches(), 1, "another project");
        bench.node(&refs_to("other")[..1]);
        assert_eq!(bench.searches(), 1, "another symbol");
        let new = [with_symbol(at(&c(3), "src/0.ts"), symbol)];
        let want = if symbol == "run" {
            PRESENT
        } else {
            RefResult::SymbolMissing
        };
        assert_eq!(bench.at_commit(&new, far(), &Flag::default()), [want]);
        assert_eq!(bench.searches(), 0, "a write");

        bench.fake.change(|world| {
            world.commits.remove(&c(1));
        });
        let states = bench.node(&refs);
        let gone = |s: &RefState| s.at_commit == AtCommit::CommitMissing;
        assert!(states.iter().all(gone), "asked again");
        assert_eq!(bench.searches(), 0);
    }
}

#[test]
fn t94_what_is_never_kept() {
    let refs = &refs_to("run")[..1];
    for kind in 0..4 {
        let bench = Bench::new();
        bench.fake.script(move |call, _| {
            (call.form == Form::V2).then(|| match kind {
                0 => Err(GitError::TimedOut),
                1 => Err(GitError::Cancelled),
                2 => exit(1, "could not read"),
                _ => exit(128, "fatal"),
            })
        });
        let failed = |states: Vec<RefState>| matches!(states[0].symbol, SymbolState::Unchecked(_));
        assert!(failed(bench.node(refs)), "{kind}");
        assert!(failed(bench.node(refs)), "{kind}");
        assert_eq!(bench.searches(), 2, "{kind}");
        bench.fake.unscript();
        assert_eq!(bench.node(refs)[0].symbol, SymbolState::Present, "{kind}");
        assert_eq!(bench.searches(), 1, "{kind}");
    }
}

#[test]
fn t95_the_cache_holds_50000() {
    let bench = Bench::new();
    let of = |k: usize| with_symbol(at(&c(1), "src/0.ts"), &format!("s{k}"));
    let search = |refs: &[CodeRef]| {
        let got = bench.at_commit(refs, far(), &Flag::default());
        assert!(got.iter().all(|got| *got == RefResult::SymbolMissing));
        bench.searches()
    };
    let all: Vec<_> = (0..50_000).map(of).collect();
    assert_eq!(search(&all), 50_000);
    assert_eq!(search(&all[..1]), 0, "all are kept");
    assert_eq!(search(&all[49_999..]), 0);
    assert_eq!(search(&[of(50_000)]), 1);
    assert_eq!(search(&[of(50_000)]), 0);
    assert_eq!(search(&all[..2]), 2, "one more emptied it");
}

/// Starts these requests at once and gives them time to be waiting.
fn let_them_wait(started: &AtomicUsize, count: usize) {
    crate::h::wait_until("the requests start", || {
        started.load(Ordering::SeqCst) == count
    });
    sleep(ms(500));
}

#[test]
fn t96_one_check_at_a_time_for_a_project() {
    let bench = Bench::new();
    let other = Bench::new();
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    let fake = bench.fake.clone();
    fake.change(|world| {
        for k in 10..13 {
            let files = world.commits[&c(2)].clone();
            world.commits.insert(c(k), files);
        }
    });
    let (near, runs) = (bench.lab.dir.clone(), AtomicU32::new(0));
    // Each of PA's runs finds `main` somewhere else, so its answers show whose they are.
    bench.fake.script(move |call, cancel| {
        if call.form != Form::V3 || !call.git_dir.starts_with(&near) {
            return None;
        }
        let stopped = held.hold(call, cancel);
        let run = runs.fetch_add(1, Ordering::SeqCst);
        fake.change(|world| world.set(MAIN, &c(10 + run)));
        stopped
    });
    let refs = &refs_to("run")[..1];
    let started = AtomicUsize::new(0);
    let ask = |memory: u8| {
        started.fetch_add(1, Ordering::SeqCst);
        bench.project_as("PA", memory, refs, &Flag::default())
    };
    let node = || {
        started.fetch_add(1, Ordering::SeqCst);
        bench.node(refs)
    };
    let (first, second, third, node) = std::thread::scope(|s| {
        let first = s.spawn(|| ask(1));
        gate.wait_for(1);
        let second = s.spawn(|| ask(1));
        let third = s.spawn(|| ask(2));
        let node = s.spawn(node);
        let_them_wait(&started, 4);
        assert_eq!(gate.held(), 1, "the others wait their turn");
        let elsewhere = bench.resolver.check_project(
            &project_id("PB"),
            &other.checkout,
            memory_commit(1),
            refs,
            &Flag::default(),
        );
        assert_eq!(elsewhere[0].at_commit, AtCommit::Present);
        assert_eq!(gate.held(), 1, "PB's check ran meanwhile");
        gate.open();
        let done = |waiting: std::thread::ScopedJoinHandle<'_, Vec<RefState>>| {
            waiting.join().expect("the states")
        };
        (done(first), done(second), done(third), done(node))
    });
    assert_eq!(first, second);
    let commit = |states: &[RefState]| states[0].tip.as_ref().expect("a tip").commit.clone();
    assert_eq!(commit(&first), c(10));
    let mut later = [commit(&third), commit(&node)];
    later.sort();
    assert_eq!(later, [c(11), c(12)]);
    assert_eq!(first[0].symbol, SymbolState::NotCheckedYet);
    assert_eq!(node[0].symbol, SymbolState::Present, "its own answer");
    let mut runs = Vec::new();
    for call in bench.fake.take() {
        if call.git_dir.starts_with(&bench.lab.dir) {
            runs.push(call.form);
        }
    }
    let starts = runs.iter().filter(|form| **form == Form::V3).count();
    assert_eq!(starts, 3);
    for run in runs.split(|form| *form == Form::V3).skip(1) {
        assert_eq!(run[..3], [Form::V1, Form::V4, Form::V1], "{runs:?}");
    }
}

#[test]
fn t97_cancelling_a_shared_check() {
    let bench = Bench::new();
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    bench.fake.script(move |call, cancel| {
        (call.form == Form::V3)
            .then(|| held.hold(call, cancel))
            .flatten()
    });
    let refs = &refs_to("run")[..1];
    let started = AtomicUsize::new(0);
    let ask = |memory: u8, cancel: &Flag| {
        started.fetch_add(1, Ordering::SeqCst);
        bench.project_as("PA", memory, refs, cancel)
    };
    let flags = [(); 3].map(|()| Flag::default());
    std::thread::scope(|s| {
        let first = s.spawn(|| ask(1, &flags[0]));
        gate.wait_for(1);
        let second = s.spawn(|| ask(1, &flags[1]));
        let waiting = s.spawn(|| ask(2, &flags[2]));
        let_them_wait(&started, 3);
        flags[2].set();
        let got = waiting.join().expect("the states");
        assert_all_unchecked(&got, Unchecked::Cancelled);
        flags[0].set();
        let got = first.join().expect("the states");
        assert_all_unchecked(&got, Unchecked::Cancelled);
        assert!(!second.is_finished());
        assert_eq!(gate.cancelled(), 0, "someone still waits");
        gate.open();
        let got = second.join().expect("the states");
        assert_eq!(got[0].at_tip, AtTip::Present);
    });
    let calls = forms(&bench.fake.take());
    let run = [Form::V3, Form::V1, Form::V4, Form::V1];
    assert_eq!(calls, run, "the one still waiting started nothing");
}

#[test]
fn t97_cancelling_every_waiter() {
    let bench = Bench::new();
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    bench
        .fake
        .script(move |call, cancel| held.hold(call, cancel));
    let refs = &refs_to("run")[..1];
    let started = AtomicUsize::new(0);
    let flags = [(); 2].map(|()| Flag::default());
    let ask = |cancel| {
        started.fetch_add(1, Ordering::SeqCst);
        bench.project_as("PA", 1, refs, cancel)
    };
    std::thread::scope(|s| {
        let first = s.spawn(|| ask(&flags[0]));
        gate.wait_for(1);
        let second = s.spawn(|| ask(&flags[1]));
        let_them_wait(&started, 2);
        for flag in &flags {
            flag.set();
        }
        for asking in [first, second] {
            let got = asking.join().expect("the states");
            assert_all_unchecked(&got, Unchecked::Cancelled);
        }
    });
    crate::h::wait_until("the read is given up", || gate.cancelled() == 1);
    assert_eq!(bench.fake.take().len(), 1);
    bench.fake.unscript();
    let states = bench.project(refs);
    assert_eq!(states[0].at_tip, AtTip::Present);
    assert_eq!(bench.fake.take().len(), 4, "a fresh run");
}

/// The first V1 hangs: what the last one answers is kept.
fn first_v1_hangs() {
    let bench = Bench::new();
    bench.fake.script(|call, _| {
        let hangs = call.form == Form::V1 && call.nth == 0;
        hangs.then(|| takes(call, 60 * SECOND)).flatten()
    });
    let start = Instant::now();
    let refs = refs_to("run");
    let states = bench.project(&refs);
    assert!(start.elapsed() < 20 * SECOND + SLACK);
    for state in &states {
        assert_eq!(state.at_commit, AtCommit::Present);
        assert_eq!(state.at_tip, AtTip::Unchecked(Unchecked::TimedOut));
        assert_eq!(state.symbol, SymbolState::Unchecked(Unchecked::TimedOut));
    }
    bench.fake.unscript();
    let states = bench.project(&refs);
    assert!(states.iter().all(|s| s.at_tip == AtTip::Present), "again");
}

/// Three calls of 6 seconds leave the last V1 with 2.
fn last_v1_hangs() {
    let bench = Bench::new();
    bench.fake.script(|call, _| {
        let last = call.form == Form::V1 && call.nth == 1;
        takes(call, if last { 60 * SECOND } else { 6 * SECOND })
    });
    let start = Instant::now();
    let states = bench.project(&refs_to("run"));
    assert!(start.elapsed() < 20 * SECOND + SLACK);
    assert_all_unchecked(&states, Unchecked::TimedOut);
    let calls = bench.fake.take();
    assert_eq!(calls.len(), 4);
    assert_eq!(calls[0].limit, 10 * SECOND);
    assert!(calls[3].limit <= 2 * SECOND, "{:?}", calls[3].limit);
}

/// Ten searches of 3 seconds in a check of 10.
fn slow_searches() {
    let bench = Bench::new();
    bench.fake.script(|call, _| {
        (call.form == Form::V2)
            .then(|| takes(call, 3 * SECOND))
            .flatten()
    });
    let start = Instant::now();
    let states = bench.node(&refs_to("run"));
    assert!(start.elapsed() < 10 * SECOND + SLACK);
    let calls = bench.fake.take();
    let searches: Vec<_> = calls.iter().filter(|c| c.form == Form::V2).collect();
    let answered = searches
        .iter()
        .filter(|call| call.limit >= 3 * SECOND)
        .count();
    assert!((2..=3).contains(&answered), "{answered}");
    assert!(searches.len() <= answered + 1);
    let symbols: Vec<_> = states.iter().map(|state| state.symbol).collect();
    let late = SymbolState::Unchecked(Unchecked::TimedOut);
    assert_eq!(symbols[..answered], vec![SymbolState::Present; answered]);
    assert_eq!(symbols[answered..], vec![late; FILES - answered]);
    assert!(states.iter().all(|state| state.at_tip == AtTip::Present));
}

/// A git that ignores its limit holds neither its own request nor the one behind it.
fn a_git_that_ignores_its_limit() {
    let bench = Bench::new();
    let gate = Arc::new(Gate::default());
    let held = Arc::clone(&gate);
    bench.fake.script(move |call, _| {
        let mut call = call.clone();
        call.limit = 120 * SECOND;
        held.hold(&call, &Flag::default())
    });
    let refs = refs_to("run");
    let start = Instant::now();
    std::thread::scope(|s| {
        let project = s.spawn(|| (bench.project(&refs), start.elapsed()));
        gate.wait_for(1);
        let start = Instant::now();
        let states = bench.node(&refs);
        let took = start.elapsed();
        assert_all_unchecked(&states, Unchecked::TimedOut);
        assert!(took < 11 * SECOND + SLACK, "{took:?}");
        let (states, took) = project.join().expect("the states");
        assert_all_unchecked(&states, Unchecked::TimedOut);
        assert!(took < 21 * SECOND + SLACK, "{took:?}");
        assert_eq!(gate.held(), 1, "the node check started nothing");
        gate.open();
    });
}

#[test]
fn t98_the_time_limits_of_a_check() {
    std::thread::scope(|s| {
        for case in [
            first_v1_hangs,
            last_v1_hangs,
            slow_searches,
            a_git_that_ignores_its_limit,
        ] {
            s.spawn(case);
        }
    });
}

#[test]
fn t99_5000_references() {
    let co = Co::empty("m2-5000");
    let paths: Vec<String> = (0..5_000)
        .map(|k| format!("src/{}/{k}.ts", k % 50))
        .collect();
    let puts: Vec<_> = paths.iter().map(|path| put_text(path, path)).collect();
    let c1 = &*co.commit(MAIN, &[], &puts);
    let puts: Vec<_> = paths[..500]
        .iter()
        .map(|path| put_text(path, "new\n"))
        .collect();
    co.commit(MAIN, &[c1], &puts);
    let desk = co.desk();
    let refs: Vec<_> = paths
        .iter()
        .map(|path| on_branch(with_symbol(at(c1, path), "ts"), "main"))
        .collect();
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let start = Instant::now();
        let states = desk.resolver.check_project(
            &project_id("PA"),
            &co.checkout(),
            memory_commit(1),
            &refs,
            &Flag::default(),
        );
        best = best.min(start.elapsed());
        assert!(states.iter().all(|state| state.at_tip == AtTip::Present));
        let later = states
            .iter()
            .filter(|s| s.symbol == SymbolState::NotCheckedYet);
        assert_eq!(later.count(), 500);
        assert_eq!(desk.git.take().len(), 4);
    }
    println!("a project check of 5,000 refs took {best:?}; the target is 1.5 s");
    assert!(best <= 5 * SECOND, "{best:?}");
}
