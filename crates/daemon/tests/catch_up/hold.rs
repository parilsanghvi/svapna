//! Holds a catch-up at one of its steps, so a test's next call finds it there however fast or slow the PC is.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use svapna_agent::seams::{CatchUpStep, set_catch_up_hook};

const TICK: Duration = Duration::from_millis(5);

/// While it lives, the catch-up stays at its step; a test that fails lets go of it too.
pub struct Hold(Arc<AtomicBool>);

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// The look is about to read one of the files of `many`.
pub fn reading(step: &CatchUpStep) -> bool {
    matches!(step, CatchUpStep::Reading(path) if path.starts_with("many/"))
}

/// The take is stored as started, and the copy's files are about to move.
pub fn moving(step: &CatchUpStep) -> bool {
    *step == CatchUpStep::Started
}

/// Runs `test` on a runtime whose catch-ups stay at the step `at` until the hold is dropped, and take a tick at each such step after that.
pub fn held(at: fn(&CatchUpStep) -> bool, test: impl AsyncFnOnce(Hold)) {
    let free = Arc::new(AtomicBool::new(false));
    let hold = Hold(Arc::clone(&free));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .on_thread_start(move || {
            let free = Arc::clone(&free);
            set_catch_up_hook(Some(Box::new(move |step| {
                while at(step) {
                    std::thread::sleep(TICK);
                    if free.load(Ordering::SeqCst) {
                        return;
                    }
                }
            })));
        })
        .build()
        .expect("a runtime");
    runtime.block_on(test(hold));
}
