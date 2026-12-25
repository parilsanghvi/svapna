//! What a dream asks Windows: input, power, and the entry that starts svapna at login (V2.5 D6 PV3, L).

use std::env;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use svapna_ipc::home::HOME_ENV;
use svapna_winsys::input::since_last_input;
use svapna_winsys::power::{AwakeRequest, PowerNotice, PowerNotices, on_mains, time_asleep};
use svapna_winsys::registry::{RegistryHive, delete_user_value, read_string, write_user_string};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "svapna";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\svapna";

/// The reason Windows shows for keeping the PC awake.
const REASON: &str = "svapna is dreaming";

/// Something that ends when it is dropped.
pub type Held = Box<dyn Send>;

/// The PC a dream works on; a test gives its own.
pub trait Pc: Send + Sync {
    /// How long ago the last keyboard or mouse input was; none when Windows doesn't say.
    fn since_input(&self) -> Option<Duration>;
    /// Whether the PC is on mains power; no when Windows doesn't say.
    fn on_mains(&self) -> bool;
    /// How long it has been asleep in all.
    fn time_asleep(&self) -> Duration;
    /// Asks that it doesn't fall asleep by itself, until dropped.
    fn stay_awake(&self) -> Option<Held>;
    /// Calls `notify` when it falls asleep, wakes, or changes its power source, until dropped.
    fn listen(&self, notify: Box<dyn Fn(PowerNotice) + Send + Sync>) -> Option<Held>;
    /// The program an installed svapna starts at login; none for a build that isn't installed (L3).
    fn installed(&self) -> Option<PathBuf>;
    /// svapna's entry among the programs started at login.
    /// # Errors
    /// Fails if it can't be read.
    fn at_login(&self) -> io::Result<Option<OsString>>;
    /// Writes that entry, or removes it.
    /// # Errors
    /// Fails if Windows refuses.
    fn set_at_login(&self, command: Option<&OsStr>) -> io::Result<()>;
}

/// The PC itself.
pub struct ThisPc;

impl Pc for ThisPc {
    fn since_input(&self) -> Option<Duration> {
        since_last_input().ok()
    }

    fn on_mains(&self) -> bool {
        on_mains().unwrap_or(false)
    }

    fn time_asleep(&self) -> Duration {
        time_asleep()
    }

    fn stay_awake(&self) -> Option<Held> {
        AwakeRequest::new(REASON)
            .inspect_err(|error| tracing::warn!(%error, "Windows can't be asked to stay awake"))
            .ok()
            .map(|request| Box::new(request) as Held)
    }

    fn listen(&self, notify: Box<dyn Fn(PowerNotice) + Send + Sync>) -> Option<Held> {
        PowerNotices::listen(notify)
            .inspect_err(|error| tracing::warn!(%error, "Windows doesn't tell of sleep and power"))
            .ok()
            .map(|notices| Box::new(notices) as Held)
    }

    fn installed(&self) -> Option<PathBuf> {
        let program = env::current_exe().ok()?;
        let location = read_string(RegistryHive::CurrentUser, UNINSTALL_KEY, "InstallLocation");
        let own_home = env::var_os(HOME_ENV).is_some_and(|home| !home.is_empty());
        let location = location.ok().flatten()?;
        (!own_home && is_installed(&program, &location)).then_some(program)
    }

    fn at_login(&self) -> io::Result<Option<OsString>> {
        read_string(RegistryHive::CurrentUser, RUN_KEY, RUN_VALUE)
    }

    fn set_at_login(&self, command: Option<&OsStr>) -> io::Result<()> {
        match command {
            Some(command) => write_user_string(RUN_KEY, RUN_VALUE, command),
            None => delete_user_value(RUN_KEY, RUN_VALUE),
        }
    }
}

/// Whether `program` lies in the folder that the installer noted, which it writes in quotes (L3).
#[must_use]
pub fn is_installed(program: &Path, location: &OsStr) -> bool {
    let plain = |path: &OsStr| {
        let path = path.to_string_lossy();
        let path = path.trim().trim_matches('"').trim_end_matches('\\');
        path.to_lowercase()
    };
    let folder = plain(location);
    let own = program.parent().map(|own| plain(own.as_os_str()));
    !folder.is_empty() && own == Some(folder)
}

/// What to do with the entry that starts svapna at login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtLogin {
    /// Leave it.
    Keep,
    /// Write this command.
    Write(OsString),
    /// Remove it.
    Remove,
}

/// The entry for the user's answer `on`, when it holds `current` now (L2, L3).
#[must_use]
pub fn at_login(installed: Option<&Path>, on: Option<bool>, current: Option<&OsStr>) -> AtLogin {
    let (Some(program), Some(on)) = (installed, on) else {
        return AtLogin::Keep;
    };
    if !on {
        return current.map_or(AtLogin::Keep, |_| AtLogin::Remove);
    }
    let mut command = OsString::from("\"");
    command.push(program);
    command.push("\"");
    if current == Some(command.as_os_str()) {
        AtLogin::Keep
    } else {
        AtLogin::Write(command)
    }
}

/// Brings the entry in line with the user's answer; a refusal of Windows only leaves a line in the log.
pub(super) fn set_at_login(pc: &dyn Pc, on: Option<bool>) {
    let installed = pc.installed();
    let done = pc.at_login().and_then(|current| {
        match at_login(installed.as_deref(), on, current.as_deref()) {
            AtLogin::Keep => Ok(()),
            AtLogin::Write(command) => pc.set_at_login(Some(&command)),
            AtLogin::Remove => pc.set_at_login(None),
        }
    });
    if let Err(error) = done {
        tracing::warn!(%error, "the entry that starts svapna at login can't be changed");
    }
}
