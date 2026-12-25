//! The files a catch-up read, on their way into the private copy's objects as one stream: a file for each would be scanned by Windows one by one (catch-up T2, T3).

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use super::catch_look::{End, Put, go_on};
use super::commit::{InClone, io_error};
use super::fsops::{TempFile, first_link, remove_entry, retry, under};
use super::git::Call;
use super::keep::{self, Source};

/// One file's marks in the stream.
#[derive(Debug, Clone, Copy)]
struct Marks {
    as_read: usize,
    /// With each CRLF as LF.
    lf: Option<usize>,
}

/// The bytes read, one entry for each file in order; the stream is removed when dropped.
#[derive(Debug)]
pub(super) struct Taken {
    out: BufWriter<File>,
    stream: TempFile,
    /// The folder's rules may store a file with other line endings.
    cleans: bool,
    marks: Vec<Marks>,
    blobs: usize,
}

impl Taken {
    pub(super) fn new(dir: &Path, cleans: bool) -> io::Result<Self> {
        let stream = TempFile::new(dir, b"")?;
        Ok(Self {
            out: BufWriter::new(File::create(stream.path())?),
            stream,
            cleans,
            marks: Vec::new(),
            blobs: 0,
        })
    }

    pub(super) fn add(&mut self, bytes: &[u8]) -> io::Result<()> {
        let as_read = self.blob(bytes)?;
        let lf = match without_cr(bytes).filter(|_| self.cleans) {
            Some(lf) => Some(self.blob(&lf)?),
            None => None,
        };
        self.marks.push(Marks { as_read, lf });
        Ok(())
    }

    fn blob(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.blobs += 1;
        write!(
            self.out,
            "blob\nmark :{}\ndata {}\n",
            self.blobs,
            bytes.len()
        )?;
        self.out.write_all(bytes)?;
        self.out.write_all(b"\n")?;
        Ok(self.blobs)
    }

    /// Puts them into the copy's objects; `Moved` when one isn't the blob the look found (T3).
    pub(super) fn store(
        &mut self,
        op: &InClone<'_>,
        put: &[Put],
        from: &Source<'_>,
    ) -> Result<(), End> {
        if put.is_empty() {
            return Ok(());
        }
        let ids = self.import(op)?;
        for (p, marks) in put.iter().zip(&self.marks) {
            let id = |mark: usize| ids.get(mark - 1).map(String::as_str);
            let as_read = id(marks.as_read);
            if as_read == Some(p.id.as_str()) || marks.lf.and_then(id) == Some(p.id.as_str()) {
                continue;
            }
            go_on(op)?;
            let copy = TempFile::new(&op.env.tmp(), b"").map_err(|e| failed(&e))?;
            op.must(
                op.at(),
                Call::new(["cat-file", "blob", as_read.unwrap_or_default()]).stdout(copy.path()),
                "a file of the folder could not be read back",
            )?;
            match keep::store_cleaned(op, from, &p.path, copy.path(), &p.id) {
                Ok(true) => {}
                Err(keep::Stop::Failed(e)) => return Err(e.into()),
                Ok(false) | Err(_) => return Err(End::Moved),
            }
        }
        Ok(())
    }

    /// The blobs' ids, in the stream's order.
    fn import(&mut self, op: &InClone<'_>) -> Result<Vec<String>, End> {
        self.out
            .write_all(b"done\n")
            .and_then(|()| self.out.flush())
            .map_err(|e| failed(&e))?;
        let list = TempFile::new(&op.env.tmp(), b"").map_err(|e| failed(&e))?;
        let mut marks = std::ffi::OsString::from("--export-marks=");
        marks.push(list.path());
        clear_leftovers(&op.root);
        let stored = op.must(
            op.at(),
            Call::new([
                "fast-import".into(),
                "--quiet".into(),
                "--done".into(),
                marks,
            ])
            .stdin(self.stream.path()),
            "the folder's files could not be stored in the copy",
        );
        if stored.is_err() {
            clear_leftovers(&op.root);
        }
        stored?;
        let text = fs::read_to_string(list.path()).map_err(|e| failed(&e))?;
        let mut ids = vec![String::new(); self.blobs];
        for line in text.lines() {
            let Some((mark, id)) = line.strip_prefix(':').and_then(|l| l.split_once(' ')) else {
                continue;
            };
            let at = mark.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
            if let Some(slot) = at.and_then(|n| ids.get_mut(n)) {
                id.clone_into(slot);
            }
        }
        Ok(ids)
    }
}

/// Removes what a cut-off or failed import leaves in the copy: half a pack, or git's own crash report (R2).
fn clear_leftovers(root: &Path) {
    for (dir, starts) in [
        (".git/objects/pack", &["tmp_pack_", "tmp_idx_"][..]),
        (".git", &["fast_import_crash_"][..]),
    ] {
        if !matches!(first_link(root, dir), Ok(None)) {
            continue;
        }
        let folder = under(root, dir);
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !starts.iter().any(|s| name.starts_with(s)) {
                continue;
            }
            if let Err(e) = retry(true, || remove_entry(&entry.path())) {
                tracing::warn!(error = %e, %name, "a leftover of a cut-off import stays in the copy");
            }
        }
    }
}

fn failed(e: &io::Error) -> End {
    End::Failed(io_error(e))
}

/// `bytes` with each CRLF as LF, when it has one.
fn without_cr(bytes: &[u8]) -> Option<Vec<u8>> {
    if !bytes.windows(2).any(|pair| pair == b"\r\n") {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    for (i, byte) in bytes.iter().enumerate() {
        if *byte != b'\r' || bytes.get(i + 1) != Some(&b'\n') {
            out.push(*byte);
        }
    }
    Some(out)
}
