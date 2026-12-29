//! File-system facts for the read tools, answered from one handle so a swap between check and read cannot escape (P1.4 R3, R4, G6 to G8, H14, H35).

use std::fs::File;
use std::io;
use std::mem::{size_of, zeroed};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr;

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_READ,
    FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FileAttributeTagInfo, GetDriveTypeW, GetFileInformationByHandle,
    GetFileInformationByHandleEx, GetFinalPathNameByHandleW, OPEN_EXISTING, QueryDosDeviceW,
    VOLUME_NAME_DOS,
};

use crate::wide;

/// The reparse tag's name-surrogate bit (`IsReparseTagNameSurrogate`).
const NAME_SURROGATE_BIT: u32 = 0x2000_0000;

/// An entry's attributes, reparse tag, hard-link count and size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryInfo {
    /// The Windows file attributes.
    pub attributes: u32,
    /// The reparse tag, when the entry is a reparse point.
    pub reparse_tag: Option<u32>,
    /// The number of hard links to the file (1 for an ordinary file).
    pub links: u32,
    /// The size in bytes as the handle reports it; meaningful for a regular file only.
    pub size: u64,
}

impl EntryInfo {
    /// Builds the facts from raw attributes, a reparse tag, a link count and a size.
    #[must_use]
    pub fn from_raw(attributes: u32, reparse_tag: u32, links: u32, size: u64) -> Self {
        Self {
            attributes,
            reparse_tag: (attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0).then_some(reparse_tag),
            links,
            size,
        }
    }

    /// Whether the entry is a folder.
    #[must_use]
    pub fn is_directory(self) -> bool {
        self.attributes & FILE_ATTRIBUTE_DIRECTORY != 0
    }

    /// Whether the entry is a reparse point of any kind.
    #[must_use]
    pub fn is_reparse_point(self) -> bool {
        self.reparse_tag.is_some()
    }

    /// A junction, symbolic link or other name-surrogate reparse point (G6, G7).
    #[must_use]
    pub fn is_name_surrogate(self) -> bool {
        self.reparse_tag
            .is_some_and(|tag| tag & NAME_SURROGATE_BIT != 0)
    }

    /// Whether reading the data would download it first: a cloud placeholder or offline file (R1, G8); never a folder.
    #[must_use]
    pub fn is_online_only(self) -> bool {
        !self.is_directory()
            && self.attributes & (FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_OFFLINE)
                != 0
    }

    /// More than one hard link (H14); never true for a folder.
    #[must_use]
    pub fn is_hard_linked(self) -> bool {
        !self.is_directory() && self.links > 1
    }
}

/// `GetDriveTypeW`'s value for a network drive (`DRIVE_REMOTE`).
const DRIVE_REMOTE: u32 = 4;

/// The absolute, normalised verbatim (`\\?\`) form of a path, so paths over 260 characters open (P1.4 list t100).
/// # Errors
/// Fails if the path cannot be made absolute.
pub fn verbatim(path: &Path) -> io::Result<PathBuf> {
    let raw = path.as_os_str().to_string_lossy();
    if raw.starts_with(r"\\?\") || raw.starts_with(r"\\.\") || raw.starts_with(r"\??\") {
        return Ok(path.to_path_buf());
    }
    let full = std::path::absolute(path)?;
    let full_raw = full.as_os_str().to_string_lossy().into_owned();
    if let Some(rest) = full_raw.strip_prefix(r"\\") {
        if rest.starts_with(r"?\") || rest.starts_with(r".\") {
            return Ok(full);
        }
        return Ok(PathBuf::from(format!(r"\\?\UNC\{rest}")));
    }
    Ok(PathBuf::from(format!(r"\\?\{full_raw}")))
}

/// A UNC path or a remote drive letter (P1.4 H39); only the drive root is asked, and a relative path is not remote.
#[must_use]
pub fn is_on_remote_drive(path: &Path) -> bool {
    let raw = path.as_os_str().to_string_lossy();
    let raw = raw
        .strip_prefix(r"\\?\")
        .or_else(|| raw.strip_prefix(r"\??\"))
        .unwrap_or(&raw);
    if raw
        .get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case(r"UNC\"))
    {
        return true;
    }
    let mut chars = raw.chars();
    let (Some(letter), Some(':')) = (chars.next(), chars.next()) else {
        return raw.starts_with(r"\\") || raw.starts_with("//");
    };
    if !letter.is_ascii_alphabetic() {
        return false;
    }
    let root = wide(std::ffi::OsStr::new(&format!(r"{letter}:\")));
    // SAFETY: `root` is a NUL-terminated drive root that outlives the call.
    let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
    kind == DRIVE_REMOTE
}

/// `GetDriveTypeW`'s values for a disk: removable, fixed and RAM.
const DISK_TYPES: [u32; 3] = [2, 3, 6];
/// Room for what a drive letter stands for; a longer answer counts as [`Drive::Other`].
const DRIVE_NAME_UNITS: u32 = 4096;

/// What a drive letter stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drive {
    /// A fixed, removable or RAM disk.
    Disk,
    /// A folder on another drive letter (`subst`).
    Folder(PathBuf),
    /// Anything else, or nothing.
    Other,
}

/// What a drive letter stands for, from its definition; its type is asked only when that names a device.
#[must_use]
pub fn drive(letter: char) -> Drive {
    if !letter.is_ascii_alphabetic() {
        return Drive::Other;
    }
    let name = wide(std::ffi::OsStr::new(&format!("{letter}:")));
    let mut buf = vec![0; DRIVE_NAME_UNITS as usize];
    // SAFETY: `name` is NUL-terminated and outlives the call; `buf` is writable for the length passed.
    let len = unsafe { QueryDosDeviceW(name.as_ptr(), buf.as_mut_ptr(), DRIVE_NAME_UNITS) };
    if len == 0 {
        return Drive::Other;
    }
    let first = buf.split(|unit| *unit == 0).next().unwrap_or_default();
    let Ok(target) = String::from_utf16(first) else {
        return Drive::Other;
    };
    if let Some(folder) = target.strip_prefix(r"\??\") {
        return match folder.as_bytes() {
            [on, b':'] if on.is_ascii_alphabetic() => {
                Drive::Folder(PathBuf::from(format!(r"{folder}\")))
            }
            [on, b':', b'\\', ..] if on.is_ascii_alphabetic() => {
                Drive::Folder(PathBuf::from(folder))
            }
            _ => Drive::Other,
        };
    }
    let is_device = target
        .strip_prefix(r"\Device\")
        .is_some_and(|device| !device.contains('\\'));
    if !is_device {
        return Drive::Other;
    }
    let root = wide(std::ffi::OsStr::new(&format!(r"{letter}:\")));
    // SAFETY: `root` is a NUL-terminated drive root that outlives the call.
    let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
    if DISK_TYPES.contains(&kind) {
        Drive::Disk
    } else {
        Drive::Other
    }
}

/// `follow: false` opens a reparse point itself rather than its target.
fn open_handle(path: &Path, read: bool, follow: bool) -> io::Result<OwnedHandle> {
    let name = wide(verbatim(path)?.as_os_str());
    let mut flags = FILE_FLAG_BACKUP_SEMANTICS;
    if !follow {
        flags |= FILE_FLAG_OPEN_REPARSE_POINT;
    }
    let access = if read {
        FILE_GENERIC_READ
    } else {
        FILE_READ_ATTRIBUTES
    };
    // SAFETY: `name` is NUL-terminated and outlives the call; null security attributes and template are allowed.
    let handle: HANDLE = unsafe {
        CreateFileW(
            name.as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            flags,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` was just opened and is owned by nobody else; `OwnedHandle` closes it once.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.cast()) })
}

/// The facts of an open handle: one basic query, and the tag query only for a reparse point, whose attributes it then gives as before (perf Z6.1).
pub(crate) fn handle_info(handle: &OwnedHandle) -> io::Result<EntryInfo> {
    // SAFETY: an all-zero BY_HANDLE_FILE_INFORMATION is a valid plain-data value.
    let mut by_handle: BY_HANDLE_FILE_INFORMATION = unsafe { zeroed() };
    #[cfg(feature = "test-support")]
    count_query(false);
    // SAFETY: the handle is valid; `by_handle` is a writable struct of the type the call fills.
    let ok =
        unsafe { GetFileInformationByHandle(handle.as_raw_handle().cast(), &raw mut by_handle) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let size = (u64::from(by_handle.nFileSizeHigh) << 32) | u64::from(by_handle.nFileSizeLow);
    let mut attributes = by_handle.dwFileAttributes;
    let mut reparse_tag = 0;
    if attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        let mut tag = FILE_ATTRIBUTE_TAG_INFO {
            FileAttributes: 0,
            ReparseTag: 0,
        };
        let tag_size = u32::try_from(size_of::<FILE_ATTRIBUTE_TAG_INFO>()).unwrap_or(u32::MAX);
        #[cfg(feature = "test-support")]
        count_query(true);
        // SAFETY: the handle is valid; `tag` is writable and exactly the size passed for this information class.
        let ok = unsafe {
            GetFileInformationByHandleEx(
                handle.as_raw_handle().cast(),
                FileAttributeTagInfo,
                (&raw mut tag).cast(),
                tag_size,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        attributes = tag.FileAttributes;
        reparse_tag = tag.ReparseTag;
    }
    Ok(EntryInfo::from_raw(
        attributes,
        reparse_tag,
        by_handle.nNumberOfLinks,
        size,
    ))
}

/// How many handle-info queries ran on this thread (test-only; perf Z6.1).
#[cfg(feature = "test-support")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QueryCounts {
    /// `GetFileInformationByHandle` calls.
    pub by_handle: u64,
    /// `GetFileInformationByHandleEx(FileAttributeTagInfo)` calls.
    pub attribute_tag: u64,
}

#[cfg(feature = "test-support")]
thread_local! {
    static QUERIES: std::cell::Cell<QueryCounts> = const {
        std::cell::Cell::new(QueryCounts {
            by_handle: 0,
            attribute_tag: 0,
        })
    };
}

#[cfg(feature = "test-support")]
fn count_query(tag: bool) {
    QUERIES.with(|q| {
        let mut counts = q.get();
        if tag {
            counts.attribute_tag += 1;
        } else {
            counts.by_handle += 1;
        }
        q.set(counts);
    });
}

/// The handle-info queries this thread ran since the last call, the count then reset (test-only).
#[cfg(feature = "test-support")]
#[must_use]
pub fn take_query_counts() -> QueryCounts {
    QUERIES.with(|q| q.replace(QueryCounts::default()))
}

/// The final path of an open handle, in drive-letter form.
pub(crate) fn handle_final_path(handle: &OwnedHandle) -> io::Result<PathBuf> {
    let mut buf: Vec<u16> = vec![0; 512];
    loop {
        let cap = u32::try_from(buf.len()).unwrap_or(u32::MAX);
        // SAFETY: the handle is valid; `buf` is writable for `cap` UTF-16 units.
        let len = unsafe {
            GetFinalPathNameByHandleW(
                handle.as_raw_handle().cast(),
                buf.as_mut_ptr(),
                cap,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        };
        let len = usize::try_from(len).unwrap_or(usize::MAX);
        if len == 0 {
            return Err(io::Error::last_os_error());
        }
        if len < buf.len() {
            buf.truncate(len);
            break;
        }
        // Too small: `len` is the size needed, including the terminator.
        buf.resize(len + 1, 0);
    }
    Ok(PathBuf::from(strip_verbatim(&String::from_utf16_lossy(
        &buf,
    ))))
}

/// `\\?\C:\x` to `C:\x` and `\\?\UNC\server\share` to `\\server\share`; anything else unchanged.
pub(crate) fn strip_verbatim(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.to_owned()
    }
}

/// The attributes, reparse tag and link count of `path` itself, links not followed (G6, G7, H14, H17).
/// # Errors
/// Fails if the entry does not exist or cannot be opened for attributes.
pub fn entry_info(path: &Path) -> io::Result<EntryInfo> {
    handle_info(&open_handle(path, false, false)?)
}

/// The final path, links followed, with long names in drive-letter or `\\server\share` form; nothing is read.
/// # Errors
/// Fails if the path does not exist or cannot be opened for attributes.
pub fn final_path(path: &Path) -> io::Result<PathBuf> {
    handle_final_path(&open_handle(path, false, true)?)
}

/// A path opened once, links followed, with every checked fact taken from the same handle (H35).
#[derive(Debug)]
pub struct Opened {
    /// The handle, as a `File` (reading a folder's handle fails).
    pub file: File,
    /// The final long path of the handle.
    pub final_path: PathBuf,
    /// The opened entry's facts.
    pub info: EntryInfo,
}

/// Opens `path`, links followed, for reading data when `read`, otherwise for attributes only; nothing is read.
/// # Errors
/// Fails if the path does not exist or cannot be opened.
pub fn open(path: &Path, read: bool) -> io::Result<Opened> {
    let handle = open_handle(path, read, true)?;
    let final_path = handle_final_path(&handle)?;
    let info = handle_info(&handle)?;
    Ok(Opened {
        file: File::from(handle),
        final_path,
        info,
    })
}

/// Opens `path` itself, a reparse point not followed, for reading with read sharing only, so no one can write, rename or delete it while the handle lives (A3 S2).
/// # Errors
/// Fails if it doesn't exist or can't be opened that way, as when another process has it open for writing.
pub fn hold(path: &Path) -> io::Result<Opened> {
    let name = wide(verbatim(path)?.as_os_str());
    // SAFETY: `name` is NUL-terminated and outlives the call; null security attributes and template are allowed.
    let handle: HANDLE = unsafe {
        CreateFileW(
            name.as_ptr(),
            FILE_GENERIC_READ,
            FILE_SHARE_READ,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `handle` was just opened and is owned by nobody else; `OwnedHandle` closes it once.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle.cast()) };
    let final_path = handle_final_path(&handle)?;
    let info = handle_info(&handle)?;
    Ok(Opened {
        file: File::from(handle),
        final_path,
        info,
    })
}

/// The target a link names, read without opening it (G6); a relative symbolic link comes back relative.
/// # Errors
/// Fails if `path` is not a link or cannot be read.
pub fn link_target(path: &Path) -> io::Result<PathBuf> {
    // std reads the reparse data from the link itself and never opens the target.
    std::fs::read_link(path)
}
