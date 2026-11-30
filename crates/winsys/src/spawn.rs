//! The one place svapna starts processes, under the lock a shell's inheritable handles are made under, so no other child inherits them (P2.3 X10).

use std::io;
use std::process::{Child, Command};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Held for every process start and while a shell's two handles are inheritable.
static INHERIT_LOCK: Mutex<()> = Mutex::new(());

/// Takes the process-start lock until the guard drops.
pub(crate) fn hold() -> MutexGuard<'static, ()> {
    INHERIT_LOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts `command` under the process-start lock, held for the spawn call only.
/// # Errors
/// Fails as `Command::spawn` does.
#[expect(
    clippy::disallowed_methods,
    reason = "the one permitted spawn, under the lock"
)]
pub fn spawn(command: &mut Command) -> io::Result<Child> {
    let _guard = hold();
    command.spawn()
}
