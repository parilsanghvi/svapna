//! The runner's long-lived form: one `git cat-file` process that answers object ids until it is closed or fails (M1 G7).

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufRead, Read, Write as _};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Instant;

use svapna_winsys::command::{JobChild, JobCommand, Stdio};
use svapna_winsys::job::KillOnCloseJob;

use super::memory_guard::HeldConfig;
use super::modes::{GitError, STDERR_CAP};
use super::run::{READ_TIMEOUT, Stopped, start};

/// How much of an answer is read at once, and how many such pieces wait unread.
const PIECE: usize = 64 * 1024;
const PIECES: usize = 4;
/// A SHA-256 object id's length in hex.
const ID_LEN: usize = 64;

/// What a session answers for each id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    /// Type, size and content (`cat-file --batch`).
    Contents,
    /// Type and size only (`cat-file --batch-check`).
    Sizes,
}

impl SessionKind {
    pub(super) fn argument(self) -> &'static str {
        match self {
            Self::Contents => "--batch",
            Self::Sizes => "--batch-check",
        }
    }
}

/// A session's stdout, read up to the current request's deadline.
#[derive(Debug)]
struct Answers {
    pieces: Receiver<Vec<u8>>,
    piece: Vec<u8>,
    at: usize,
    deadline: Instant,
}

impl Answers {
    /// Whether bytes no request asked for are waiting.
    fn has_unread(&mut self) -> bool {
        if self.at < self.piece.len() {
            return true;
        }
        match self.pieces.try_recv() {
            Ok(_) => true,
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => false,
        }
    }
}

impl Read for Answers {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut piece = self.fill_buf()?;
        let n = piece.read(buf)?;
        self.consume(n);
        Ok(n)
    }
}

impl BufRead for Answers {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        if self.at == self.piece.len() {
            let left = self.deadline.saturating_duration_since(Instant::now());
            match self.pieces.recv_timeout(left) {
                Ok(piece) => {
                    self.piece = piece;
                    self.at = 0;
                }
                Err(RecvTimeoutError::Timeout) => return Err(io::ErrorKind::TimedOut.into()),
                Err(RecvTimeoutError::Disconnected) => return Ok(&[]),
            }
        }
        Ok(&self.piece[self.at..])
    }

    fn consume(&mut self, n: usize) {
        self.at = (self.at + n).min(self.piece.len());
    }
}

struct Process {
    child: JobChild,
    stdin: File,
    job: KillOnCloseJob,
}

/// A running reader of `memory.git`'s objects; dropping it kills the process.
pub struct Session {
    process: Option<Process>,
    answers: Answers,
    stderr: Arc<Mutex<VecDeque<u8>>>,
    config: Option<HeldConfig>,
}

impl Session {
    pub(super) fn start(cmd: &mut JobCommand, config: HeldConfig) -> Result<Self, GitError> {
        cmd.stdin(Stdio::Piped)
            .stdout(Stdio::Piped)
            .stderr(Stdio::Piped);
        let (mut child, job) = start(cmd).map_err(Stopped::NotStarted)?;
        let (Some(stdin), Some(mut stdout), Some(mut errors)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(GitError::Io(io::Error::other("git has no pipes")));
        };
        let (send, pieces) = sync_channel(PIECES);
        thread::spawn(move || {
            let mut buf = vec![0; PIECE];
            while let Ok(n @ 1..) = stdout.read(&mut buf) {
                if send.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let stderr = Arc::new(Mutex::new(VecDeque::new()));
        let tail = Arc::clone(&stderr);
        thread::spawn(move || {
            let mut buf = vec![0; 4096];
            while let Ok(n @ 1..) = errors.read(&mut buf) {
                let mut tail = tail.lock().unwrap_or_else(PoisonError::into_inner);
                tail.extend(&buf[..n]);
                let over = tail.len().saturating_sub(STDERR_CAP);
                tail.drain(..over);
            }
        });
        Ok(Self {
            process: Some(Process { child, stdin, job }),
            answers: Answers {
                pieces,
                piece: Vec::new(),
                at: 0,
                deadline: Instant::now(),
            },
            stderr,
            config: Some(config),
        })
    }

    /// Asks for one object by its full id; `read` takes exactly the answer. Any failure but [`GitError::NotAllowed`] ends the session.
    /// # Errors
    /// [`GitError::NotAllowed`] for anything but an id, [`GitError::TimedOut`] after 10 seconds, or the failure to read.
    pub fn request<T>(
        &mut self,
        id: &str,
        read: impl FnOnce(&mut dyn BufRead) -> io::Result<T>,
    ) -> Result<T, GitError> {
        let is_id =
            id.len() == ID_LEN && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if !is_id {
            return Err(GitError::NotAllowed);
        }
        let answer = self.ask(id, read);
        if answer.is_err() {
            self.end();
        }
        self.release_config()?;
        answer.map_err(|e| {
            if e.kind() == io::ErrorKind::TimedOut {
                GitError::TimedOut
            } else {
                GitError::Io(e)
            }
        })
    }

    fn ask<T>(
        &mut self,
        id: &str,
        read: impl FnOnce(&mut dyn BufRead) -> io::Result<T>,
    ) -> io::Result<T> {
        let Some(process) = &mut self.process else {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "the git session has ended",
            ));
        };
        if self.answers.has_unread() {
            return Err(io::Error::other("the last answer was not read to its end"));
        }
        process.stdin.write_all(format!("{id}\n").as_bytes())?;
        self.answers.deadline = Instant::now() + READ_TIMEOUT;
        read(&mut self.answers)
    }

    /// Whether the session can still be asked; one that ended is replaced with [`super::modes::GuardedGit::session`].
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.process.is_some()
    }

    /// Whether its process is gone though nothing ended the session; the next request then fails.
    #[must_use]
    pub fn has_exited(&mut self) -> bool {
        self.process
            .as_mut()
            .is_some_and(|process| matches!(process.child.try_wait(), Ok(Some(_))))
    }

    /// Its process id, while it is open.
    #[must_use]
    pub fn process_id(&self) -> Option<u32> {
        self.process.as_ref().map(|process| process.child.id())
    }

    /// The last 64 KiB git wrote to stderr (Z9).
    #[must_use]
    pub fn stderr_tail(&self) -> Vec<u8> {
        let tail = self.stderr.lock().unwrap_or_else(PoisonError::into_inner);
        tail.iter().copied().collect()
    }

    /// Ends the session.
    /// # Errors
    /// [`GitError::Guard`] when `config` changed before the first answer (G6).
    pub fn close(mut self) -> Result<(), GitError> {
        self.end();
        self.release_config()
    }

    /// Kills the process and waits for it.
    fn end(&mut self) {
        if let Some(Process {
            mut child,
            stdin,
            job,
        }) = self.process.take()
        {
            drop(stdin);
            let _ = job.terminate();
            drop(job);
            let _ = child.wait();
        }
    }

    /// Lets go of `config` at the first answer, or once the process is gone; a change ends the session (G6).
    fn release_config(&mut self) -> Result<(), GitError> {
        let released = self.config.take().map_or(Ok(()), HeldConfig::release);
        if released.is_err() {
            self.end();
        }
        released
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.end();
        let _ = self.release_config();
    }
}
