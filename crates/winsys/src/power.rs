//! Mains or battery, sleep, and asking Windows to stay awake (V2.5 D6 PV3).

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr;
use std::time::Duration;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, GetSystemPowerStatus, HPOWERNOTIFY, PowerClearRequest,
    PowerCreateRequest, PowerRegisterSuspendResumeNotification, PowerRequestSystemRequired,
    PowerSetRequest, PowerSettingRegisterNotification, PowerSettingUnregisterNotification,
    PowerUnregisterSuspendResumeNotification, SYSTEM_POWER_STATUS,
};
use windows_sys::Win32::System::SystemServices::{
    GUID_ACDC_POWER_SOURCE, POWER_REQUEST_CONTEXT_VERSION,
};
use windows_sys::Win32::System::Threading::{
    POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
};
use windows_sys::Win32::System::WindowsProgramming::{
    QueryInterruptTime, QueryUnbiasedInterruptTime,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND,
    PBT_POWERSETTINGCHANGE,
};

use crate::wide;

/// `ACLineStatus`: on mains.
const ONLINE: u8 = 1;

/// `BatteryFlag`: the PC has no battery.
const NO_BATTERY: u8 = 128;

/// `BatteryFlag`: Windows can't tell.
const UNKNOWN: u8 = 255;

/// Whether the PC is on mains power; a PC without a battery always is, and one Windows can't tell about isn't.
/// # Errors
/// Fails if Windows doesn't say.
pub fn on_mains() -> io::Result<bool> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a valid out pointer.
    if unsafe { GetSystemPowerStatus(&raw mut status) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(is_mains(status.ACLineStatus, status.BatteryFlag))
}

fn is_mains(line: u8, battery: u8) -> bool {
    line == ONLINE || (battery != UNKNOWN && battery & NO_BATTERY != 0)
}

/// How long the PC has been asleep in all since it started; it grows by each sleep.
#[must_use]
pub fn time_asleep() -> Duration {
    let (mut awake, mut all) = (0, 0);
    // SAFETY: both are valid out pointers; neither call fails with one.
    unsafe {
        QueryUnbiasedInterruptTime(&raw mut awake);
        QueryInterruptTime(&raw mut all);
    }
    // In units of 100 nanoseconds.
    Duration::from_micros(all.saturating_sub(awake) / 10)
}

/// A request that the PC doesn't fall asleep by itself; dropping it ends it. It never keeps the screen on.
#[derive(Debug)]
pub struct AwakeRequest(OwnedHandle);

impl AwakeRequest {
    /// Asks, with the `reason` that Windows shows to the user.
    /// # Errors
    /// Fails if Windows refuses.
    pub fn new(reason: &str) -> io::Result<Self> {
        let mut reason = wide(reason.as_ref());
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: reason.as_mut_ptr(),
            },
        };
        // SAFETY: `context` and the NUL-terminated string in it live for the call, which copies them.
        let handle = unsafe { PowerCreateRequest(&raw const context) };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `handle` is a valid handle this function owns from here on.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        // SAFETY: `handle` is a power request.
        if unsafe { PowerSetRequest(handle.as_raw_handle(), PowerRequestSystemRequired) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(handle))
    }
}

impl Drop for AwakeRequest {
    fn drop(&mut self) {
        // SAFETY: the handle is still open; closing it after this ends the request in any case.
        unsafe { PowerClearRequest(self.0.as_raw_handle(), PowerRequestSystemRequired) };
    }
}

/// What Windows says about power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PowerNotice {
    /// The PC is about to sleep.
    Sleeps,
    /// It woke up.
    Woke,
    /// It went to mains or to battery; also sent once at the start.
    Source,
}

/// Called on a thread of Windows' own; it must return at once.
type Notify = Box<dyn Fn(PowerNotice) + Send + Sync>;

/// Listens for power notices until it is dropped.
#[derive(Debug)]
pub struct PowerNotices {
    sleep: HPOWERNOTIFY,
    source: Option<HPOWERNOTIFY>,
}

impl PowerNotices {
    /// Calls `notify` for each notice; it stays in memory for good, since Windows may still be calling it when this is dropped.
    /// # Errors
    /// Fails if Windows refuses.
    pub fn listen(notify: impl Fn(PowerNotice) + Send + Sync + 'static) -> io::Result<Self> {
        let notify: Notify = Box::new(notify);
        let notify: &'static Notify = Box::leak(Box::new(notify));
        let parameters = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(on_notice),
            Context: ptr::from_ref(notify).cast_mut().cast(),
        }));
        let recipient: HANDLE = ptr::from_mut(parameters).cast();
        let mut handle: *mut c_void = ptr::null_mut();
        // SAFETY: the parameters and their context are never freed; `handle` is a valid out pointer.
        let status = unsafe {
            PowerRegisterSuspendResumeNotification(
                DEVICE_NOTIFY_CALLBACK,
                recipient,
                &raw mut handle,
            )
        };
        let mut notices = Self {
            sleep: registered(status, handle)?,
            source: None,
        };
        let source = GUID_ACDC_POWER_SOURCE;
        let mut handle: *mut c_void = ptr::null_mut();
        // SAFETY: as above; `source` lives for the call.
        let status = unsafe {
            PowerSettingRegisterNotification(
                &raw const source,
                DEVICE_NOTIFY_CALLBACK,
                recipient,
                &raw mut handle,
            )
        };
        notices.source = Some(registered(status, handle)?);
        Ok(notices)
    }
}

impl Drop for PowerNotices {
    fn drop(&mut self) {
        // SAFETY: both handles came from the matching registration and are used no more.
        unsafe {
            PowerUnregisterSuspendResumeNotification(self.sleep);
            if let Some(source) = self.source {
                PowerSettingUnregisterNotification(source);
            }
        }
    }
}

fn registered(status: u32, handle: *mut c_void) -> io::Result<HPOWERNOTIFY> {
    if status == ERROR_SUCCESS {
        Ok(handle as HPOWERNOTIFY)
    } else {
        Err(io::Error::from_raw_os_error(
            i32::try_from(status).unwrap_or(i32::MAX),
        ))
    }
}

unsafe extern "system" fn on_notice(
    context: *const c_void,
    kind: u32,
    _setting: *const c_void,
) -> u32 {
    let notice = match kind {
        PBT_APMSUSPEND => PowerNotice::Sleeps,
        PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => PowerNotice::Woke,
        PBT_POWERSETTINGCHANGE => PowerNotice::Source,
        _ => return ERROR_SUCCESS,
    };
    // SAFETY: the context is the leaked `Notify` of `listen`, which is never freed.
    let notify = unsafe { &*context.cast::<Notify>() };
    notify(notice);
    ERROR_SUCCESS
}

#[cfg(test)]
mod tests {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::mpsc::channel;

    use super::{Notify, PowerNotice, is_mains, on_notice};

    #[test]
    fn t52_a_pc_with_no_battery_is_on_mains() {
        for line in [0, 1, 255] {
            assert!(is_mains(line, 128), "no battery, line {line}");
        }
    }

    #[test]
    fn t52_with_a_battery_only_the_plug_counts() {
        for battery in [0, 1, 2, 4, 8, 9, 255] {
            assert!(is_mains(1, battery), "plugged in, battery {battery}");
            assert!(!is_mains(0, battery), "on battery, battery {battery}");
            assert!(!is_mains(255, battery), "unknown, battery {battery}");
        }
    }

    #[test]
    fn t52_what_windows_says_becomes_a_notice() {
        let (send, heard) = channel();
        let notify: Notify = Box::new(move |notice| send.send(notice).expect("a listener"));
        let context = ptr::from_ref(&notify).cast::<c_void>();
        for (kind, want) in [
            (0x0004, Some(PowerNotice::Sleeps)),
            (0x0012, Some(PowerNotice::Woke)),
            (0x0007, Some(PowerNotice::Woke)),
            (0x8013, Some(PowerNotice::Source)),
            (0x000A, None),
            (0, None),
        ] {
            // SAFETY: `context` points to `notify`, which outlives the call.
            let answer = unsafe { on_notice(context, kind, ptr::null()) };
            assert_eq!((answer, heard.try_recv().ok()), (0, want), "{kind:#x}");
        }
    }
}
