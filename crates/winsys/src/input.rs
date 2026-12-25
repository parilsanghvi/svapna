//! How long the user has been away from this session's keyboard and mouse (V2.5 D6 PV3).

use std::io;
use std::time::Duration;

use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

/// An input can carry a tick a moment ahead of the count read after it.
const AHEAD: u32 = 60_000;

/// How long ago the last keyboard or mouse input was; time asleep counts.
/// # Errors
/// Fails if Windows doesn't say.
pub fn since_last_input() -> io::Result<Duration> {
    let mut last = LASTINPUTINFO {
        cbSize: u32::try_from(size_of::<LASTINPUTINFO>()).unwrap_or_default(),
        dwTime: 0,
    };
    // SAFETY: `last` is a valid structure that names its own size.
    if unsafe { GetLastInputInfo(&raw mut last) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call takes nothing and can't fail.
    let now = unsafe { GetTickCount() };
    Ok(Duration::from_millis(between(last.dwTime, now).into()))
}

/// The milliseconds from one tick to the other; the count starts again at 0 every 49.7 days.
fn between(last: u32, now: u32) -> u32 {
    let passed = now.wrapping_sub(last);
    if passed > u32::MAX - AHEAD { 0 } else { passed }
}

#[cfg(test)]
mod tests {
    use super::between;

    const DAY: u32 = 24 * 3_600_000;

    #[test]
    fn t52_the_count_starts_again_after_49_days() {
        for (last, now, ms) in [
            (0xFFFF_FF00, 0x0000_0100, 512),
            (0xFFFF_FFFF, 0, 1),
            (0, 0xFFFF_FFFF - 60_000, 0xFFFF_FFFF - 60_000),
            (1_000, 61_000, 60_000),
            (7, 7, 0),
            (0, 49 * DAY, 49 * DAY),
            (0xFFFF_FF00, 30 * DAY, 30 * DAY + 256),
        ] {
            assert_eq!(between(last, now), ms, "{last:#x} to {now:#x}");
        }
    }

    #[test]
    fn t52_an_input_a_moment_ahead_is_no_time_ago() {
        for (last, now) in [(1_001, 1_000), (1_016, 1_000), (0x10, 0xFFFF_FFF0)] {
            assert_eq!(between(last, now), 0, "{last:#x} to {now:#x}");
        }
    }
}
