//! The only code here that touches the disk: folders held while a call uses them, no link followed, every read and write bounded, every write whole (D1 F2, F4, F5).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;
use serde_json::{Map, Value};
use svapna_memory::NodeId;
use svapna_store::layout::{
    dream_candidates_dir, dream_pending_dir, dream_run_dir, dream_runs_dir, dreams_dir,
    projects_dir,
};
use svapna_store::{
    JsonlLine, Op, RunId, StoreError, Streamed, Tail, append_lines, is_temp_name, read_lines,
    remove_entry, remove_whole_file, retry, temp_path, torn_path,
};
use svapna_winsys::fsinfo::{EntryInfo, entry_info};
use svapna_winsys::fswrite::{self, HeldFolder};

use crate::change::ItemStore;
use crate::error::{DreamError, Reason};

/// The most a JSONL line may hold without its line end (F4).
pub(crate) const LINE_CAP: usize = 256 * 1024;

/// What is about to be done to a path (test-only).
#[cfg(feature = "test-support")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileOp {
    /// A folder is made.
    MakeFolder,
    /// A folder is listed.
    List,
    /// A file is read from this byte on.
    Read {
        /// The first byte.
        from: u64,
    },
    /// A whole new file is written and flushed under a temporary name.
    Write {
        /// Its size.
        len: usize,
    },
    /// Lines are added in one write and one flush.
    Append {
        /// How many.
        lines: usize,
    },
    /// The entry gets this name.
    Rename {
        /// The new name.
        to: PathBuf,
    },
    /// The entry is deleted.
    Delete,
}

/// What a test makes of a file operation.
#[cfg(feature = "test-support")]
#[derive(Debug)]
pub enum Fault {
    /// It fails and does nothing.
    Refuse(io::Error),
    /// A write or an append stores this many bytes and fails.
    Keep(usize),
    /// It is done, and then reported as failed.
    Report(io::Error),
}

/// What has just happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// This folder was made.
    FolderMade(PathBuf),
    /// The temporary file for this name is written and flushed.
    TempWritten(PathBuf),
    /// This file is in place, whole.
    Placed(PathBuf),
    /// Lines were added to this file and flushed.
    Appended(PathBuf),
    /// Only a part of a write to this file was stored (test-only).
    #[cfg(feature = "test-support")]
    PartKept(PathBuf),
    /// This file is gone.
    Deleted(PathBuf),
    /// `dreams\` was renamed to this folder (SF2).
    SetAside(PathBuf),
    /// `build` has answered (C4 step 2).
    Built,
    /// The changes are checked, and the commit point comes next (C4 step 5).
    Checked,
    /// A run in doubt happened, and is about to be applied (X3).
    Decided(RunId),
    /// The new state can be read (C5).
    Published,
}

/// What a test may change about dream state (test-only).
#[cfg(feature = "test-support")]
#[derive(Clone, Default)]
pub struct Seams {
    /// Called before each file operation, once for each try.
    pub before_file: Option<BeforeFile>,
    /// Called after each step, on the thread that did it.
    pub after_step: Option<AfterStep>,
    /// In place of drawing a run id.
    pub run_id: Option<DrawRunId>,
    /// In place of drawing a waiting item's id.
    pub item_id: Option<DrawItemId>,
    /// Told what code turns away of an answer (V2.5 D11).
    pub told: Option<crate::told::Listener>,
}

/// Called before each file operation, once for each try (test-only).
#[cfg(feature = "test-support")]
pub type BeforeFile = std::sync::Arc<dyn Fn(&Path, &FileOp) -> Option<Fault> + Send + Sync>;

/// Called after each step (test-only).
#[cfg(feature = "test-support")]
pub type AfterStep = std::sync::Arc<dyn Fn(&Step) + Send + Sync>;

/// Gives a run its id (test-only).
#[cfg(feature = "test-support")]
pub type DrawRunId = std::sync::Arc<dyn Fn(SystemTime) -> io::Result<RunId> + Send + Sync>;

/// Gives a waiting item its id (test-only).
#[cfg(feature = "test-support")]
pub type DrawItemId = std::sync::Arc<dyn Fn() -> NodeId + Send + Sync>;

/// Runs one file operation, unless a test stands in its way.
macro_rules! act {
    ($self:expr, $path:expr, $op:expr, $run:expr) => {{
        #[cfg(feature = "test-support")]
        let done = $self.staged($path, &$op, $run);
        #[cfg(not(feature = "test-support"))]
        let done = $run();
        done
    }};
}

/// svapna home, and what a test changes.
pub(crate) struct Disk {
    pub(crate) home: PathBuf,
    #[cfg(feature = "test-support")]
    pub(crate) seams: Seams,
}

impl Disk {
    #[cfg_attr(
        not(feature = "test-support"),
        expect(clippy::unused_self, reason = "only a test build listens")
    )]
    pub(crate) fn step(&self, step: &Step) {
        #[cfg(feature = "test-support")]
        if let Some(after) = &self.seams.after_step {
            after(step);
        }
        #[cfg(not(feature = "test-support"))]
        let _ = step;
    }

    #[cfg(feature = "test-support")]
    fn fault(&self, path: &Path, op: &FileOp) -> Option<Fault> {
        self.seams.before_file.as_ref().and_then(|f| f(path, op))
    }

    #[cfg(feature = "test-support")]
    fn staged<T>(
        &self,
        path: &Path,
        op: &FileOp,
        run: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<T> {
        match self.fault(path, op) {
            None => run(),
            Some(Fault::Refuse(error)) => Err(error),
            Some(Fault::Keep(_)) => Err(io::Error::other("nothing of this can be kept")),
            Some(Fault::Report(error)) => run().and(Err(error)),
        }
    }

    #[cfg_attr(
        not(feature = "test-support"),
        expect(clippy::unused_self, reason = "only a test build draws its own")
    )]
    pub(crate) fn new_run_id(&self, now: SystemTime) -> io::Result<RunId> {
        #[cfg(feature = "test-support")]
        if let Some(draw) = &self.seams.run_id {
            return draw(now);
        }
        RunId::generate(now)
    }

    #[cfg_attr(
        not(feature = "test-support"),
        expect(clippy::unused_self, reason = "only a test build draws its own")
    )]
    pub(crate) fn new_item_id(&self, in_use: impl Fn(&NodeId) -> bool) -> io::Result<NodeId> {
        #[cfg(feature = "test-support")]
        if let Some(draw) = &self.seams.item_id {
            return Ok(draw());
        }
        NodeId::random(in_use)
    }
}

/// One of F1's folders, or the one with the projects' preferences boxes (D9 M2).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Dir {
    Projects,
    Dreams,
    Runs,
    Run(RunId),
    Items(ItemStore),
}

impl Dir {
    pub(crate) fn path(&self, home: &Path) -> PathBuf {
        match self {
            Self::Projects => projects_dir(home),
            Self::Dreams => dreams_dir(home),
            Self::Runs => dream_runs_dir(home),
            Self::Run(run) => dream_run_dir(home, run),
            Self::Items(ItemStore::Candidates) => dream_candidates_dir(home),
            Self::Items(ItemStore::Pending) => dream_pending_dir(home),
        }
    }

    fn parent(&self) -> Option<Self> {
        match self {
            Self::Projects | Self::Dreams => None,
            Self::Runs | Self::Items(_) => Some(Self::Dreams),
            Self::Run(_) => Some(Self::Runs),
        }
    }
}

/// A file as a read or write left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub(crate) len: u64,
    written: SystemTime,
}

impl Stamp {
    fn of(file: &File) -> io::Result<Self> {
        let data = file.metadata()?;
        Ok(Self {
            len: data.len(),
            written: data.modified()?,
        })
    }
}

/// The folders one call uses, each checked once and held, so none can be renamed or swapped for a link meanwhile (F5).
pub(crate) struct Folders<'a> {
    pub(crate) disk: &'a Disk,
    held: RefCell<BTreeMap<Dir, HeldFolder>>,
}

impl<'a> Folders<'a> {
    pub(crate) fn new(disk: &'a Disk) -> Self {
        Self {
            disk,
            held: RefCell::default(),
        }
    }

    pub(crate) fn path(&self, dir: &Dir, name: &str) -> PathBuf {
        dir.path(&self.disk.home).join(name)
    }

    /// Lets every folder go, so that `dreams\` can be renamed (SF2).
    pub(crate) fn release(&self) {
        self.held.borrow_mut().clear();
    }

    /// Lets one folder go that this call is done with.
    pub(crate) fn let_go(&self, dir: &Dir) {
        self.held.borrow_mut().remove(dir);
    }

    /// Whether the folder is there, held from now on.
    pub(crate) fn hold(&self, dir: &Dir) -> Result<bool, DreamError> {
        if self.held.borrow().contains_key(dir) {
            return Ok(true);
        }
        if let Some(parent) = dir.parent()
            && !self.hold(&parent)?
        {
            return Ok(false);
        }
        let path = dir.path(&self.disk.home);
        let folder = match retry(Op::Open, || fswrite::hold_folder_here(&path)) {
            Ok(folder) => folder,
            Err(e) if e.is_not_found() => return Ok(false),
            Err(e) => return Err(e.into_store(&path).into()),
        };
        if folder.info.is_reparse_point() {
            return Err(DreamError::guard(&path));
        }
        if !folder.info.is_directory() {
            return Err(DreamError::damaged(&path));
        }
        self.held.borrow_mut().insert(dir.clone(), folder);
        Ok(true)
    }

    /// Makes the folder, and those above it, unless it is there (F6).
    pub(crate) fn make(&self, dir: &Dir) -> Result<(), DreamError> {
        if self.hold(dir)? {
            return Ok(());
        }
        if let Some(parent) = dir.parent() {
            self.make(&parent)?;
        }
        let path = dir.path(&self.disk.home);
        match act!(self.disk, &path, FileOp::MakeFolder, || fs::create_dir(
            &path
        )) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(failed(&path, &e)),
            _ => {}
        }
        self.disk.step(&Step::FolderMade(path.clone()));
        if self.hold(dir)? {
            Ok(())
        } else {
            Err(DreamError::io(&path))
        }
    }

    /// The names in a folder; one that isn't there has none.
    pub(crate) fn list(&self, dir: &Dir) -> Result<Vec<String>, DreamError> {
        if !self.hold(dir)? {
            return Ok(Vec::new());
        }
        let path = dir.path(&self.disk.home);
        let names = act!(self.disk, &path, FileOp::List, || {
            fs::read_dir(&path)?
                .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
                .collect::<io::Result<Vec<_>>>()
        });
        names.map_err(|e| failed(&path, &e))
    }

    /// What stands under a name, once it is known to be a file with one name.
    fn look(&self, dir: &Dir, path: &Path) -> Result<bool, DreamError> {
        if !self.hold(dir)? {
            return Ok(false);
        }
        match retry(Op::Open, || entry_info(path)) {
            Ok(info) => is_plain(path, info).map(|()| true),
            Err(e) if e.is_not_found() => Ok(false),
            Err(e) => Err(e.into_store(path).into()),
        }
    }

    /// The file open for reading from `from` on, with its stamp; `None` when it isn't there.
    pub(crate) fn open(
        &self,
        dir: &Dir,
        name: &str,
        from: u64,
    ) -> Result<Option<(File, Stamp)>, DreamError> {
        if !self.hold(dir)? {
            return Ok(None);
        }
        let path = self.path(dir, name);
        let opened = retry(Op::Open, || {
            act!(self.disk, &path, FileOp::Read { from }, || {
                fswrite::open_to_read_here(&path)
            })
        });
        let mut opened = match opened {
            Ok(opened) => opened,
            Err(e) if e.is_not_found() => return Ok(None),
            Err(e) => return Err(e.into_store(&path).into()),
        };
        is_plain(&path, opened.info)?;
        let stamp = Stamp::of(&opened.file)
            .and_then(|stamp| {
                opened.file.seek(SeekFrom::Start(from))?;
                Ok(stamp)
            })
            .map_err(|e| failed(&path, &e))?;
        Ok(Some((opened.file, stamp)))
    }

    /// The stamp of the file under a name, without reading it.
    pub(crate) fn stamp(&self, dir: &Dir, name: &str) -> Result<Option<Stamp>, DreamError> {
        let path = self.path(dir, name);
        if !self.look(dir, &path)? {
            return Ok(None);
        }
        let data = fs::symlink_metadata(&path).map_err(|e| failed(&path, &e))?;
        Ok(Some(Stamp {
            len: data.len(),
            written: data.modified().map_err(|e| failed(&path, &e))?,
        }))
    }

    /// The whole file, at most `cap` bytes, with its stamp (F4).
    pub(crate) fn read(
        &self,
        dir: &Dir,
        name: &str,
        cap: u64,
    ) -> Result<Option<(Vec<u8>, Stamp)>, DreamError> {
        let Some((file, stamp)) = self.open(dir, name, 0)? else {
            return Ok(None);
        };
        let path = self.path(dir, name);
        if stamp.len > cap {
            return Err(DreamError::damaged(&path));
        }
        let mut bytes = Vec::with_capacity(usize::try_from(stamp.len).unwrap_or_default());
        file.take(cap + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| failed(&path, &e))?;
        if bytes.len() as u64 > cap {
            return Err(DreamError::damaged(&path));
        }
        Ok(Some((bytes, stamp)))
    }

    /// The whole file as a JSON object of this version, without its `v`.
    pub(crate) fn read_object(
        &self,
        dir: &Dir,
        name: &str,
        cap: u64,
    ) -> Result<Option<Map<String, Value>>, DreamError> {
        self.read(dir, name, cap)?
            .map(|(bytes, _)| object(&self.path(dir, name), &bytes))
            .transpose()
    }

    /// Writes the file whole: a flushed temporary file renamed over it (F2).
    pub(crate) fn write(&self, dir: &Dir, name: &str, bytes: &[u8]) -> Result<(), DreamError> {
        self.make(dir)?;
        let path = self.path(dir, name);
        self.look(dir, &path)?;
        let temp = temp_path(&path).map_err(|e| failed(&path, &e))?;
        let written = self
            .fill(&path, &temp, bytes)
            .and_then(|()| self.rename(&temp, &path, fswrite::rename_replace));
        if written.is_err() {
            let _ = fs::remove_file(&temp);
        }
        written?;
        self.disk.step(&Step::Placed(path));
        Ok(())
    }

    fn fill(&self, path: &Path, temp: &Path, bytes: &[u8]) -> Result<(), DreamError> {
        let store = |bytes: &[u8]| {
            let mut file = fswrite::create_new_here(temp)?.file;
            file.write_all(bytes)?;
            file.sync_all()
        };
        #[cfg(feature = "test-support")]
        let done = match self.disk.fault(path, &FileOp::Write { len: bytes.len() }) {
            None => store(bytes),
            Some(Fault::Refuse(error)) => Err(error),
            Some(Fault::Keep(kept)) => store(&bytes[..kept.min(bytes.len())]).and_then(|()| {
                self.disk.step(&Step::PartKept(path.to_path_buf()));
                Err(io::Error::other("only a part was stored"))
            }),
            Some(Fault::Report(error)) => store(bytes).and(Err(error)),
        };
        #[cfg(not(feature = "test-support"))]
        let done = store(bytes);
        done.map_err(|e| failed(path, &e))?;
        self.disk.step(&Step::TempWritten(path.to_path_buf()));
        Ok(())
    }

    /// Renames within svapna home, retrying while something holds either name.
    #[cfg_attr(
        not(feature = "test-support"),
        expect(clippy::unused_self, reason = "only a test build stands in its way")
    )]
    pub(crate) fn rename(
        &self,
        from: &Path,
        to: &Path,
        rename: fn(&Path, &Path) -> io::Result<()>,
    ) -> Result<(), DreamError> {
        retry(Op::RenameOrDelete, || {
            act!(
                self.disk,
                from,
                FileOp::Rename {
                    to: to.to_path_buf()
                },
                || rename(from, to)
            )
        })
        .map_err(|e| {
            let error = e.into_store(to);
            tracing::warn!(%error, "a dream file can't be renamed");
            DreamError::io(to)
        })
    }

    /// Deletes a file of svapna's; one that isn't there is fine.
    pub(crate) fn delete(&self, dir: &Dir, name: &str) -> Result<(), DreamError> {
        let path = self.path(dir, name);
        if self.look(dir, &path)? {
            self.unlink(&path)?;
        }
        Ok(())
    }

    /// Deletes a name, whatever it is a name of (F2).
    fn unlink(&self, path: &Path) -> Result<(), DreamError> {
        act!(self.disk, path, FileOp::Delete, || Ok(()))
            .map_err(|e| failed(path, &e))
            .and_then(|()| remove_whole_file(path).map_err(DreamError::from))?;
        self.disk.step(&Step::Deleted(path.to_path_buf()));
        Ok(())
    }

    /// Deletes the temporary files a cut left for the names `ours` knows; one that can't be deleted stays for the next time (F2).
    pub(crate) fn sweep(&self, dir: &Dir, ours: impl Fn(&str) -> bool) -> Result<(), DreamError> {
        for name in self.list(dir)? {
            if temp_of(&name).is_some_and(&ours) {
                let _ = self.unlink(&self.path(dir, &name));
            }
        }
        Ok(())
    }

    /// Deletes every temporary file in a folder, or fails (D10a CD3).
    pub(crate) fn drop_temps(&self, dir: &Dir) -> Result<(), DreamError> {
        for name in self.list(dir)? {
            if temp_of(&name).is_some() {
                self.unlink(&self.path(dir, &name))?;
            }
        }
        Ok(())
    }

    /// Deletes a run's folder, which must be empty by now (R3).
    pub(crate) fn remove_empty(&self, run: &RunId) -> Result<(), DreamError> {
        let dir = Dir::Run(run.clone());
        self.let_go(&dir);
        let path = dir.path(&self.disk.home);
        act!(self.disk, &path, FileOp::Delete, || fs::remove_dir(&path))
            .map_err(|e| failed(&path, &e))
    }

    /// Deletes a folder that was set aside, with everything in it (SF6).
    pub(crate) fn remove_set_aside(&self, path: &Path) -> Result<(), DreamError> {
        act!(self.disk, path, FileOp::Delete, || Ok(())).map_err(|e| failed(path, &e))?;
        remove_entry(path)?;
        self.disk.step(&Step::Deleted(path.to_path_buf()));
        Ok(())
    }

    /// Gives `visit` each line from byte `from` on, where `before` lines end; blank lines aren't svapna's (F4, L7).
    pub(crate) fn lines(
        &self,
        dir: &Dir,
        name: &str,
        (from, before): (u64, usize),
        mut visit: impl FnMut(JsonlLine) -> Result<(), DreamError>,
    ) -> Result<Option<Streamed>, DreamError> {
        let Some((file, _)) = self.open(dir, name, from)? else {
            return Ok(None);
        };
        let path = self.path(dir, name);
        let mut wrong = None;
        let (mut last, mut end) = (0, 0);
        let read = read_lines(file, &path, LINE_CAP, |mut line| {
            if wrong.is_some() {
                return;
            }
            if line.number != last + 1 {
                wrong = Some(DreamError::damaged_at(&path, Some(before + last + 1)));
                return;
            }
            (last, end) = (line.number, line.end);
            line.number += before;
            line.end += from;
            wrong = visit(line).err();
        });
        if let Some(error) = wrong {
            return Err(error);
        }
        let mut read = read.map_err(|error| match DreamError::from(error) {
            DreamError::Unavailable {
                reason:
                    Reason::Damaged {
                        path,
                        line: Some(line),
                    },
            } => DreamError::damaged_at(&path, Some(before + line)),
            error => error,
        })?;
        let whole = match read.tail {
            Tail::Torn { good_len } => good_len as u64,
            Tail::Clean | Tail::MissingNewline => read.len,
        };
        if whole != end {
            return Err(DreamError::damaged_at(&path, Some(before + last + 1)));
        }
        read.len += from;
        Ok(Some(read))
    }

    /// Adds `records` in one write and one flush, and says how long the file is now (L7, R4).
    pub(crate) fn append(
        &self,
        dir: &Dir,
        name: &str,
        records: &[impl Serialize],
        now: SystemTime,
    ) -> Result<u64, DreamError> {
        let path = self.path(dir, name);
        let mut added = 0;
        for record in records {
            let line = serde_json::to_vec(record).map_err(|_| DreamError::io(&path))?;
            if line.len() > LINE_CAP {
                return Err(DreamError::TooLarge { path });
            }
            added += line.len() as u64 + 1;
        }
        self.make(dir)?;
        let mut file = Self::open_to_append(&path)?;
        let mut add = || {
            let torn = || Self::open_to_append(&torn_path(&path));
            append_lines(&mut file, &path, torn, records, LINE_CAP, now)
        };
        #[cfg(feature = "test-support")]
        let done = {
            let lines = records.len();
            match self.disk.fault(&path, &FileOp::Append { lines }) {
                None => add(),
                Some(Fault::Refuse(error)) => Err(failed(&path, &error)),
                Some(Fault::Keep(kept)) => add().and_then(|len| {
                    let kept = len - added + (kept as u64).min(added);
                    file.set_len(kept).map_err(|e| failed(&path, &e))?;
                    self.disk.step(&Step::PartKept(path.clone()));
                    Err(DreamError::io(&path))
                }),
                Some(Fault::Report(error)) => add().and(Err(failed(&path, &error))),
            }
        };
        #[cfg(not(feature = "test-support"))]
        let done = {
            let _ = added;
            add()
        };
        let len = done?;
        self.disk.step(&Step::Appended(path));
        Ok(len)
    }

    fn open_to_append(path: &Path) -> Result<File, DreamError> {
        let opened = retry(Op::Open, || fswrite::open_to_append_here(path))
            .map_err(|e| DreamError::from(e.into_store(path)))?;
        is_plain(path, opened.info)?;
        let mut file = opened.file;
        file.seek(SeekFrom::End(0)).map_err(|e| failed(path, &e))?;
        Ok(file)
    }
}

/// Refuses a link and a file with a second name (F5).
fn is_plain(path: &Path, info: EntryInfo) -> Result<(), DreamError> {
    if info.is_reparse_point() || info.is_hard_linked() {
        return Err(DreamError::guard(path));
    }
    if info.is_directory() {
        return Err(DreamError::damaged(path));
    }
    Ok(())
}

fn failed(path: &Path, error: &io::Error) -> DreamError {
    tracing::warn!(%error, file = %path.display(), "a dream file can't be read or written");
    DreamError::io(path)
}

/// The name a temporary file was to get, when `name` has the form of one.
pub(crate) fn temp_of(name: &str) -> Option<&str> {
    if !is_temp_name(name) {
        return None;
    }
    name.rsplitn(4, '.').nth(3)
}

/// A JSON object whose `v` is this version's, without it (F2, F3).
pub(crate) fn object(path: &Path, bytes: &[u8]) -> Result<Map<String, Value>, DreamError> {
    let Ok(Value::Object(mut object)) = serde_json::from_slice(bytes) else {
        return Err(DreamError::damaged(path));
    };
    match object.remove("v").and_then(|v| v.as_u64()) {
        Some(1) => Ok(object),
        Some(v) if v > 1 => Err(DreamError::Unavailable {
            reason: Reason::NewerFormat {
                path: path.to_path_buf(),
            },
        }),
        _ => Err(DreamError::damaged(path)),
    }
}

/// `body` with this version's `v` in front (F2).
pub(crate) fn versioned(path: &Path, body: &impl Serialize) -> Result<Vec<u8>, DreamError> {
    #[derive(Serialize)]
    struct Versioned<'a, T> {
        v: u64,
        #[serde(flatten)]
        body: &'a T,
    }
    serde_json::to_vec(&Versioned { v: 1, body }).map_err(|e| {
        let error = StoreError::Io {
            file: path.to_path_buf(),
            source: e.into(),
        };
        DreamError::from(error)
    })
}
