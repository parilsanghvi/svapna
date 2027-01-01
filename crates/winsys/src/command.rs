//! A program to run inside a kill-on-close job, and the running child (P1.2 S33; issue 280).

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitStatus};

use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, INFINITE, TerminateProcess, WaitForSingleObject,
};

use crate::create::{
    ChildHandles, NewProcess, create, env_key, environment_block, open_null, pipe,
};
use crate::folders::system_windows_dir;
use crate::job::KillOnCloseJob;
use crate::{fsinfo, wide};

/// The pipe size `std` gives a child, so a chatty one blocks no sooner.
const PIPE_BUFFER: u32 = 64 * 1024;

/// Where one of a child's standard handles leads.
#[derive(Debug, Default)]
pub enum Stdio {
    /// The null device.
    #[default]
    Null,
    /// A new pipe, whose other end is on the [`JobChild`].
    Piped,
    /// An open file.
    File(File),
}

/// A program, started by [`crate::job::spawn_in_job`]; each standard handle is the null device unless set.
#[derive(Debug)]
pub struct JobCommand {
    inner: Command,
    exact_env: Option<Vec<(OsString, OsString)>>,
    batch: bool,
    stdin: Stdio,
    stdout: Stdio,
    stderr: Stdio,
}

impl JobCommand {
    /// `program` is an absolute path to an executable; it is never searched for.
    pub fn new(program: impl AsRef<OsStr>) -> Self {
        Self {
            inner: Command::new(program),
            exact_env: None,
            batch: false,
            stdin: Stdio::Null,
            stdout: Stdio::Null,
            stderr: Stdio::Null,
        }
    }

    /// Gives the program exactly these variables, instead of this process's own with changes.
    pub fn exact_env(&mut self, vars: Vec<(OsString, OsString)>) -> &mut Self {
        self.exact_env = Some(vars);
        self
    }

    /// Lets a batch file start, through the system's `cmd.exe` with every argument quoted for it (V2.6 MCP2 P2).
    pub fn allow_batch(&mut self) -> &mut Self {
        self.batch = true;
        self
    }

    /// Starts it windowless inside `jobs`, outermost first, from the moment it exists.
    /// # Errors
    /// Fails if the process can't be created; [`io::ErrorKind::InvalidInput`] when the program, an argument or a variable can't be passed on as it is.
    pub fn start_in(&self, jobs: &[&KillOnCloseJob]) -> io::Result<JobChild> {
        self.start(jobs)
    }

    /// Adds one argument.
    pub fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.inner.arg(arg);
        self
    }

    /// Adds arguments.
    pub fn args(&mut self, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> &mut Self {
        self.inner.args(args);
        self
    }

    /// Sets a variable on top of this process's own environment.
    pub fn env(&mut self, name: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> &mut Self {
        self.inner.env(name, value);
        self
    }

    /// Sets variables, as [`JobCommand::env`] does.
    pub fn envs(
        &mut self,
        vars: impl IntoIterator<Item = (impl AsRef<OsStr>, impl AsRef<OsStr>)>,
    ) -> &mut Self {
        self.inner.envs(vars);
        self
    }

    /// Leaves out a variable of this process's own environment.
    pub fn env_remove(&mut self, name: impl AsRef<OsStr>) -> &mut Self {
        self.inner.env_remove(name);
        self
    }

    /// Sets the working folder.
    pub fn current_dir(&mut self, dir: impl AsRef<Path>) -> &mut Self {
        self.inner.current_dir(dir);
        self
    }

    /// Sets standard input.
    pub fn stdin(&mut self, stdin: Stdio) -> &mut Self {
        self.stdin = stdin;
        self
    }

    /// Sets standard output.
    pub fn stdout(&mut self, stdout: Stdio) -> &mut Self {
        self.stdout = stdout;
        self
    }

    /// Sets standard error.
    pub fn stderr(&mut self, stderr: Stdio) -> &mut Self {
        self.stderr = stderr;
        self
    }

    pub(crate) fn start(&self, jobs: &[&KillOnCloseJob]) -> io::Result<JobChild> {
        let program = Path::new(self.inner.get_program());
        if !program.is_absolute() {
            return Err(refused("the program is not an absolute path"));
        }
        let name = no_nul(program.as_os_str())?;
        let args = self.inner.get_args();
        let (application, mut command_line) = if is_batch_file(program) {
            if !self.batch {
                return Err(refused("batch files are not started"));
            }
            let cmd = system_windows_dir()?.join("System32").join("cmd.exe");
            (wide(cmd.as_os_str()), batch_line(name, args)?)
        } else {
            (wide(name), command_line(name, args)?)
        };
        let current_dir = self.inner.get_current_dir().map(folder).transpose()?;
        let environment = environment_block(&self.environment()?);
        let (child_in, stdin) = input(&self.stdin)?;
        let (child_out, stdout) = output(&self.stdout)?;
        let (child_err, stderr) = output(&self.stderr)?;
        let created = create(
            NewProcess {
                application: &application,
                command_line: &mut command_line,
                current_dir: current_dir.as_deref(),
                environment: &environment,
                jobs,
            },
            ChildHandles {
                stdin: child_in,
                stdout: child_out,
                stderr: Some(child_err),
            },
        )?;
        Ok(JobChild {
            process: created.process,
            pid: created.pid,
            stdin,
            stdout,
            stderr,
        })
    }

    /// The exact variables, or this process's environment with the command's changes.
    fn environment(&self) -> io::Result<Vec<(OsString, OsString)>> {
        if let Some(vars) = &self.exact_env {
            for (name, value) in vars {
                no_nul(name)?;
                no_nul(value)?;
            }
            return Ok(vars.clone());
        }
        let mut vars: Vec<(OsString, OsString)> = std::env::vars_os().collect();
        for (name, value) in self.inner.get_envs() {
            let key = env_key(no_nul(name)?);
            vars.retain(|(k, _)| env_key(k) != key);
            if let Some(value) = value {
                vars.push((name.to_owned(), no_nul(value)?.to_owned()));
            }
        }
        Ok(vars)
    }
}

/// A process started in a job; dropping it neither ends nor waits for the process, which dropping its job does.
#[derive(Debug)]
pub struct JobChild {
    process: OwnedHandle,
    pid: u32,
    /// The write end of a piped standard input.
    pub stdin: Option<File>,
    /// The read end of a piped standard output.
    pub stdout: Option<File>,
    /// The read end of a piped standard error.
    pub stderr: Option<File>,
}

impl JobChild {
    /// The process id.
    #[must_use]
    pub fn id(&self) -> u32 {
        self.pid
    }

    /// Closes standard input and waits for the process to exit.
    /// # Errors
    /// Fails if the wait or the exit code query fails.
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        drop(self.stdin.take());
        self.exit_within(INFINITE)?
            .ok_or_else(|| io::Error::other("the wait ended early"))
    }

    /// The exit status, once the process has exited.
    /// # Errors
    /// Fails if the wait or the exit code query fails.
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.exit_within(0)
    }

    /// Ends the process; one that has exited already is no error.
    /// # Errors
    /// Fails if the process can't be ended.
    pub fn kill(&mut self) -> io::Result<()> {
        // SAFETY: the handle is a valid process handle with full access.
        if unsafe { TerminateProcess(self.process.as_raw_handle(), 1) } == 0 {
            let error = io::Error::last_os_error();
            if self.try_wait()?.is_none() {
                return Err(error);
            }
        }
        Ok(())
    }

    /// The exit status if the process exits within `ms` milliseconds.
    pub(crate) fn exit_within(&self, ms: u32) -> io::Result<Option<ExitStatus>> {
        // SAFETY: the handle is a valid process handle for the call.
        match unsafe { WaitForSingleObject(self.process.as_raw_handle(), ms) } {
            WAIT_OBJECT_0 => {}
            WAIT_TIMEOUT => return Ok(None),
            _ => return Err(io::Error::last_os_error()),
        }
        let mut code = 0u32;
        // SAFETY: valid handle and out pointer.
        if unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &raw mut code) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Some(ExitStatus::from_raw(code)))
    }
}

/// The child's end of its standard input, and ours.
fn input(stdio: &Stdio) -> io::Result<(OwnedHandle, Option<File>)> {
    Ok(match stdio {
        Stdio::Null => (open_null()?, None),
        Stdio::File(file) => (file.try_clone()?.into(), None),
        Stdio::Piped => {
            let (read, write) = pipe(PIPE_BUFFER)?;
            (read, Some(write.into()))
        }
    })
}

/// The child's end of its standard output or error, and ours.
fn output(stdio: &Stdio) -> io::Result<(OwnedHandle, Option<File>)> {
    Ok(match stdio {
        Stdio::Null => (open_null()?, None),
        Stdio::File(file) => (file.try_clone()?.into(), None),
        Stdio::Piped => {
            let (read, write) = pipe(PIPE_BUFFER)?;
            (write, Some(read.into()))
        }
    })
}

fn refused(why: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, why)
}

/// Whether Windows would run `program` through `cmd.exe`, which reads the arguments by other rules; trailing dots and spaces don't change that.
fn is_batch_file(program: &Path) -> bool {
    let text = program.as_os_str().to_string_lossy();
    Path::new(text.trim_end_matches(['.', ' ']))
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"))
}

fn no_nul(text: &OsStr) -> io::Result<&OsStr> {
    if text.encode_wide().any(|unit| unit == 0) {
        return Err(refused(
            "a NUL in the program, its arguments or environment",
        ));
    }
    Ok(text)
}

/// The working folder without `\\?\`, which Windows doesn't take there, unless dropping it would name another folder.
fn folder(dir: &Path) -> io::Result<Vec<u16>> {
    no_nul(dir.as_os_str())?;
    if let Some(text) = dir.to_str().filter(|t| t.starts_with(r"\\?\")) {
        let plain = fsinfo::strip_verbatim(text);
        if fsinfo::verbatim(Path::new(&plain)).is_ok_and(|p| p == dir) {
            return Ok(wide(OsStr::new(&plain)));
        }
    }
    Ok(wide(dir.as_os_str()))
}

/// The command line a program built with Microsoft's C runtime splits back into `args`.
fn command_line<'a>(
    program: &OsStr,
    args: impl Iterator<Item = &'a OsStr>,
) -> io::Result<Vec<u16>> {
    const QUOTE: u16 = b'"' as u16;
    const BACKSLASH: u16 = b'\\' as u16;
    let mut line = vec![QUOTE];
    line.extend(program.encode_wide());
    line.push(QUOTE);
    for arg in args {
        line.push(u16::from(b' '));
        let units: Vec<u16> = no_nul(arg)?.encode_wide().collect();
        let quoted = units.is_empty() || units.iter().any(|u| [0x20, 0x09].contains(u));
        if quoted {
            line.push(QUOTE);
        }
        let mut backslashes = 0;
        for unit in units {
            if unit == BACKSLASH {
                backslashes += 1;
            } else {
                if unit == QUOTE {
                    line.extend(std::iter::repeat_n(BACKSLASH, backslashes + 1));
                }
                backslashes = 0;
            }
            line.push(unit);
        }
        if quoted {
            line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
            line.push(QUOTE);
        }
    }
    line.push(0);
    Ok(line)
}

/// The `cmd.exe` line for a batch file, quoted by the rules of Rust's own library; what those can't quote is refused.
fn batch_line<'a>(script: &OsStr, args: impl Iterator<Item = &'a OsStr>) -> io::Result<Vec<u16>> {
    const QUOTE: u16 = b'"' as u16;
    const BACKSLASH: u16 = b'\\' as u16;
    const PERCENT: u16 = b'%' as u16;
    let script: Vec<u16> = script.encode_wide().collect();
    if script.contains(&QUOTE) || script.contains(&PERCENT) || script.last() == Some(&BACKSLASH) {
        return Err(refused("this path can't be given to cmd.exe as it is"));
    }
    let mut line: Vec<u16> = "cmd.exe /e:ON /v:OFF /d /c \"\"".encode_utf16().collect();
    line.extend(script);
    line.push(QUOTE);
    for arg in args {
        line.push(u16::from(b' '));
        let units: Vec<u16> = no_nul(arg)?.encode_wide().collect();
        if units.iter().any(|unit| [0x0A, 0x0D].contains(unit)) {
            return Err(refused("a line break can't be given to a batch file"));
        }
        let plain = |unit: &u16| {
            u8::try_from(*unit)
                .is_ok_and(|b| b.is_ascii_alphanumeric() || br"#$*+-./:?@\_".contains(&b))
        };
        let quoted =
            units.is_empty() || units.last() == Some(&BACKSLASH) || !units.iter().all(plain);
        if quoted {
            line.push(QUOTE);
        }
        let mut backslashes = 0;
        for unit in units {
            if unit == BACKSLASH {
                backslashes += 1;
            } else {
                if unit == QUOTE {
                    line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
                    line.push(QUOTE);
                } else if unit == PERCENT {
                    line.extend("%%cd:~,".encode_utf16());
                }
                backslashes = 0;
            }
            line.push(unit);
        }
        if quoted {
            line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
            line.push(QUOTE);
        }
    }
    line.extend([QUOTE, 0]);
    Ok(line)
}
