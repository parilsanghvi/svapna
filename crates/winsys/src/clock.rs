//! The PC's own time zone.

use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// 1 January 1970 as a `FILETIME`: 100-nanosecond steps since 1601.
const EPOCH: u64 = 116_444_736_000_000_000;

/// A moment in the PC's time zone, to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    /// The year.
    pub year: u16,
    /// The month, from 1.
    pub month: u16,
    /// The day of the month, from 1.
    pub day: u16,
    /// The hour, 0 to 23.
    pub hour: u16,
    /// The minute.
    pub minute: u16,
}

/// `at` in the PC's time zone, with the daylight saving rule of that moment.
/// # Errors
/// Fails for a time before 1970 or one Windows can't convert.
pub fn local_time(at: SystemTime) -> io::Result<LocalTime> {
    let since = at.duration_since(UNIX_EPOCH).map_err(io::Error::other)?;
    let ticks = u64::try_from(since.as_nanos() / 100)
        .ok()
        .and_then(|t| t.checked_add(EPOCH))
        .ok_or_else(|| io::Error::other("the time is too far ahead"))?;
    let low = u32::try_from(ticks & u64::from(u32::MAX)).map_err(io::Error::other)?;
    let high = u32::try_from(ticks >> 32).map_err(io::Error::other)?;
    let file = FILETIME {
        dwLowDateTime: low,
        dwHighDateTime: high,
    };
    let empty = SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    let mut utc = empty;
    // SAFETY: both pointers are to live values of the right types.
    if unsafe { FileTimeToSystemTime(&raw const file, &raw mut utc) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut local = empty;
    // SAFETY: a null zone means the PC's own; both other pointers are to live values.
    let done = unsafe {
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &raw const utc, &raw mut local)
    };
    if done == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(LocalTime {
        year: local.wYear,
        month: local.wMonth,
        day: local.wDay,
        hour: local.wHour,
        minute: local.wMinute,
    })
}
