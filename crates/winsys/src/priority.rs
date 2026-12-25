//! Making room for the user's own programs (V2.5 D6 P6).

use std::io;

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL,
};

/// Puts the calling thread below normal priority, or back to normal.
/// # Errors
/// Fails if Windows refuses.
pub fn work_behind(behind: bool) -> io::Result<()> {
    let priority = if behind {
        THREAD_PRIORITY_BELOW_NORMAL
    } else {
        THREAD_PRIORITY_NORMAL
    };
    // SAFETY: the pseudo handle of the calling thread is always valid.
    if unsafe { SetThreadPriority(GetCurrentThread(), priority) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
