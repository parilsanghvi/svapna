//! The folder a look works in: a svapna home of its own, the projects, the clock and the PC (V2.5 D11 CH2, RU2).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde_json::json;
use svapna_daemon_lib::{Held, Pc};
use svapna_store::{ProjectId, parse_rfc3339, rfc3339_utc};
use svapna_winsys::power::PowerNotice;

use crate::build::id_of;
use crate::set::{Project, Set};

/// Midnight of the first day in the set's zone, a Monday.
const FIRST_DAY: &str = "2026-05-31T18:30:00.000Z";
/// The set's zone.
const OFFSET: i32 = 19_800;
const DAY: Duration = Duration::from_hours(24);
/// The set's last day.
pub const DAYS: u8 = 12;

/// What the user has answered about dreams, and the models under test.
fn config(dream: &str, skeptic: &str) -> String {
    format!(
        "[models]\ndream = \"{dream}\"\ndreamSkeptic = \"{skeptic}\"\n\n[dreams]\nenabled = true\nagreed = [\"gemini\"]\nagreed_at = \"2026-05-30T09:00:00Z\"\nnightly_tokens = 5000000\n"
    )
}

/// The set's clock, which stands still unless the runner moves it.
pub struct Wall(Mutex<SystemTime>);

impl Wall {
    /// The clock at the start of the set's first day.
    pub fn new() -> Arc<Self> {
        Arc::new(Self(Mutex::new(moment(1, Duration::ZERO))))
    }

    /// Moves it; it never goes back.
    pub fn set(&self, to: SystemTime) {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *now = to.max(*now);
    }

    /// Lets this much time go by.
    pub fn forward(&self, by: Duration) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) += by;
    }

    /// The time in RFC 3339.
    pub fn text(&self) -> String {
        rfc3339_utc(svapna_store::Clock::now(self))
    }
}

impl svapna_store::Clock for Wall {
    fn now(&self) -> SystemTime {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn local_offset_seconds(&self, _: SystemTime) -> i32 {
        OFFSET
    }
}

/// A time of one of the set's days, by the time since its midnight.
pub fn moment(day: u8, since: Duration) -> SystemTime {
    let first = parse_rfc3339(FIRST_DAY).unwrap_or(SystemTime::UNIX_EPOCH);
    first + DAY * u32::from(day.saturating_sub(1)) + since
}

/// The time since midnight in `HH:MM`.
/// # Errors
/// It isn't one.
pub fn since_midnight(at: &str) -> Result<Duration, String> {
    let parts = at.split_once(':');
    let numbers = parts.and_then(|(h, m)| Some((h.parse::<u64>().ok()?, m.parse::<u64>().ok()?)));
    let fits = numbers.filter(|(h, m)| *h < 24 && *m < 60);
    let (hours, minutes) = fits.ok_or_else(|| format!("{at} is no time of the day"))?;
    Ok(Duration::from_secs(hours * 3600 + minutes * 60))
}

/// Milliseconds since 1970.
pub fn millis(at: SystemTime) -> u64 {
    let since = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// A PC on mains power whose user is always there, so that no dream starts by itself.
pub struct AtHome;

impl Pc for AtHome {
    fn since_input(&self) -> Option<Duration> {
        Some(Duration::ZERO)
    }

    fn on_mains(&self) -> bool {
        true
    }

    fn time_asleep(&self) -> Duration {
        Duration::ZERO
    }

    fn stay_awake(&self) -> Option<Held> {
        None
    }

    fn listen(&self, _: Box<dyn Fn(PowerNotice) + Send + Sync>) -> Option<Held> {
        None
    }

    fn installed(&self) -> Option<PathBuf> {
        None
    }

    fn at_login(&self) -> std::io::Result<Option<std::ffi::OsString>> {
        Ok(None)
    }

    fn set_at_login(&self, _: Option<&std::ffi::OsStr>) -> std::io::Result<()> {
        Ok(())
    }
}

/// The folders of one look.
pub struct Lab {
    /// The svapna home.
    pub home: PathBuf,
    /// Where the projects are.
    work: PathBuf,
    /// Git, as found on this PC.
    pub git: PathBuf,
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

impl Lab {
    /// A new and empty one below `root`, with the set's projects in it.
    /// # Errors
    /// It is there already, or can't be made.
    pub fn new(
        root: &Path,
        name: &str,
        set: &Set,
        (dream, skeptic): (&str, &str),
    ) -> Result<Self, String> {
        let own = root.join(name);
        if own.exists() {
            return Err(format!("{} is there already", own.display()));
        }
        let lab = Self {
            home: own.join("home"),
            work: own.join("work"),
            git: svapna_store::git::locate_git(&svapna_store::git::GitLocatorInputs::from_system())
                .ok_or("there is no git on this PC")?,
        };
        fs::create_dir_all(lab.home.join("projects")).map_err(text)?;
        fs::write(lab.home.join("config.toml"), config(dream, skeptic)).map_err(text)?;
        for project in &set.projects {
            lab.project(project)?;
        }
        Ok(lab)
    }

    /// Where a project's folder is.
    pub fn folder(&self, project: &Project) -> PathBuf {
        self.work.join(&project.folder)
    }

    fn project(&self, project: &Project) -> Result<(), String> {
        let folder = self.folder(project);
        for (name, content) in &project.files {
            let file = folder.join(name);
            let above = file.parent().ok_or("a file without a folder")?;
            fs::create_dir_all(above).map_err(text)?;
            fs::write(&file, content).map_err(text)?;
        }
        self.git(&folder, &["init", "-q", "-b", "main"])?;
        self.git(&folder, &["add", "-A"])?;
        self.git(&folder, &["commit", "-q", "-m", "Start"])?;
        let root = self.git(&folder, &["rev-parse", "HEAD"])?;
        let id = project_id(&project.id)?;
        let file = json!({
            "v": 1, "projectId": id.as_str(), "rootCommits": [root.trim()],
            "lastKnownPath": folder, "createdAt": rfc3339_utc(moment(1, Duration::ZERO)),
        });
        let name = format!("{}.json", id.as_str());
        fs::write(self.home.join("projects").join(name), file.to_string()).map_err(text)
    }

    /// Git with nothing of this PC's own settings, and always the same names and dates.
    #[expect(
        clippy::disallowed_methods,
        reason = "the runner ships with nothing and makes its projects with git"
    )]
    fn git(&self, folder: &Path, args: &[&str]) -> Result<String, String> {
        let above = folder.parent().unwrap_or(folder);
        let mut git = Command::new(&self.git);
        git.current_dir(folder)
            .args(["-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
            .args(args)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "NUL")
            .env("GIT_CEILING_DIRECTORIES", above);
        for who in ["AUTHOR", "COMMITTER"] {
            git.env(format!("GIT_{who}_NAME"), "Someone")
                .env(format!("GIT_{who}_EMAIL"), "someone@example.com")
                .env(format!("GIT_{who}_DATE"), "2026-05-30T09:00:00+0000");
        }
        let done = git.output().map_err(text)?;
        if !done.status.success() {
            let why = String::from_utf8_lossy(&done.stderr).into_owned();
            return Err(format!("git {}: {}", args.join(" "), why.trim()));
        }
        String::from_utf8(done.stdout).map_err(text)
    }
}

/// A project's id, the same in every run.
/// # Errors
/// Never, for a name of the set.
pub fn project_id(name: &str) -> Result<ProjectId, String> {
    let at = millis(moment(1, Duration::ZERO));
    ProjectId::parse(&id_of(at, &format!("project {name}"))).map_err(|e| format!("{e:?}"))
}
