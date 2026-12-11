//! User identity and access lists (P1.1 H2, S2, C0, K17).

use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{
    GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    GetNamedSecurityInfoW, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, ACL_SIZE_INFORMATION, AclSizeInformation,
    CheckTokenMembership, CreateWellKnownSid, DACL_SECURITY_INFORMATION, GetAce, GetAclInformation,
    GetSecurityDescriptorControl, GetTokenInformation, INHERITED_ACE, PSECURITY_DESCRIPTOR, PSID,
    SE_DACL_PROTECTED, SECURITY_ATTRIBUTES, SECURITY_MAX_SID_SIZE, TOKEN_ELEVATION, TOKEN_QUERY,
    TOKEN_USER, TokenElevation, TokenUser, WinBuiltinAdministratorsSid,
};
use windows_sys::Win32::Storage::FileSystem::{CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::{from_wide_ptr, wide};

/// ACE type of an access-allowed entry.
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
/// ACE type of an access-denied entry.
const ACCESS_DENIED_ACE_TYPE: u8 = 1;

/// Frees a `LocalAlloc` allocation made by the API on drop.
struct LocalBox(*mut c_void);

impl Drop for LocalBox {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the pointer came from a LocalAlloc-ing API that hands ownership to the caller; freed once.
            unsafe { LocalFree(self.0) };
        }
    }
}

/// The current user's SID in string form.
/// # Errors
/// Fails if the process token cannot be read.
pub fn current_user_sid() -> io::Result<String> {
    // SAFETY: GetCurrentProcess returns a pseudo-handle that needs no closing.
    let process = unsafe { GetCurrentProcess() };
    token_user_sid_of_process(process)
}

/// The user SID of the process with the given id (C0).
/// # Errors
/// Fails if the process or its token cannot be opened, e.g. another user's; callers treat that as a mismatch.
pub fn process_user_sid(pid: u32) -> io::Result<String> {
    // SAFETY: plain call; a null return is checked below.
    let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `raw` is a valid process handle we own; OwnedHandle closes it.
    let process = unsafe { OwnedHandle::from_raw_handle(raw) };
    token_user_sid_of_process(process.as_raw_handle())
}

fn token_user_sid_of_process(process: HANDLE) -> io::Result<String> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: `process` is valid for the call and `token` is a valid out pointer.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: OpenProcessToken succeeded, so `token` is a handle we own.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };

    let mut needed = 0u32;
    // SAFETY: a size query with a null buffer; it fails with ERROR_INSUFFICIENT_BUFFER and writes `needed`.
    unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            ptr::null_mut(),
            0,
            &raw mut needed,
        )
    };
    if needed == 0 {
        return Err(io::Error::last_os_error());
    }
    // u64 elements keep the buffer aligned for TOKEN_USER.
    let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
    // SAFETY: `buf` holds at least `needed` bytes and is suitably aligned.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buf.as_mut_ptr().cast(),
            needed,
            &raw mut needed,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: on success the buffer starts with a TOKEN_USER whose SID points into the same, still-live buffer.
    let sid = unsafe { (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    sid_to_string(sid)
}

/// Whether this process runs elevated: its token says so, or the Administrators group is enabled in it (A3 D2).
/// # Errors
/// Fails if the token can't be read.
pub fn process_elevated() -> io::Result<bool> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: GetCurrentProcess returns a pseudo-handle; `token` is a valid out pointer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: OpenProcessToken succeeded, so `token` is a handle we own.
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut needed = 0u32;
    let size = u32::try_from(std::mem::size_of::<TOKEN_ELEVATION>()).unwrap_or(u32::MAX);
    // SAFETY: `elevation` is a writable TOKEN_ELEVATION of exactly the size passed.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            (&raw mut elevation).cast(),
            size,
            &raw mut needed,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if elevation.TokenIsElevated != 0 {
        return Ok(true);
    }
    let mut sid = [0u8; SECURITY_MAX_SID_SIZE as usize];
    let mut sid_size = SECURITY_MAX_SID_SIZE;
    // SAFETY: `sid` is a writable buffer of `sid_size` bytes; no domain SID is needed for a builtin group.
    let made = unsafe {
        CreateWellKnownSid(
            WinBuiltinAdministratorsSid,
            ptr::null_mut(),
            sid.as_mut_ptr().cast(),
            &raw mut sid_size,
        )
    };
    if made == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut member = 0;
    // SAFETY: a null token checks the calling thread's effective token; `sid` holds a valid SID.
    let ok =
        unsafe { CheckTokenMembership(ptr::null_mut(), sid.as_mut_ptr().cast(), &raw mut member) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(member != 0)
}

/// Converts a binary SID to its string form.
fn sid_to_string(sid: PSID) -> io::Result<String> {
    let mut out: *mut u16 = ptr::null_mut();
    // SAFETY: `sid` is a valid SID owned by the caller; `out` is a valid out pointer.
    if unsafe { ConvertSidToStringSidW(sid, &raw mut out) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let guard = LocalBox(out.cast());
    // SAFETY: on success `out` is a NUL-terminated string, freed by `guard` after this read.
    let s = unsafe { from_wide_ptr(out) };
    drop(guard);
    s.into_string()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "SID string is not UTF-16"))
}

/// A self-relative security descriptor built from SDDL, freed on drop.
pub(crate) struct SecurityDescriptor(LocalBox);

impl SecurityDescriptor {
    /// Current user as owner and sole entry of a protected access list (S2, K17); `rights` is the SDDL rights string.
    pub(crate) fn owner_only(rights: &str) -> io::Result<Self> {
        let sid = current_user_sid()?;
        let sddl = format!("O:{sid}D:P(A;;{rights};;;{sid})");
        let text = wide(sddl.as_ref());
        let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
        // SAFETY: `text` is NUL-terminated; `sd` is a valid out pointer and the size pointer may be null.
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION_1,
                &raw mut sd,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(LocalBox(sd)))
    }

    /// Must not outlive `self`.
    pub(crate) fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(u32::MAX),
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: 0,
        }
    }
}

/// Creates a new file whose access list, set before any byte is written, grants the current user only (H2, K17).
/// # Errors
/// Fails if the file exists or cannot be created.
pub fn create_owner_only_file(path: &Path) -> io::Result<File> {
    let sd = SecurityDescriptor::owner_only("FA")?;
    let attrs = sd.attributes();
    let name = wide(path.as_os_str());
    // SAFETY: `name` is NUL-terminated and `attrs` points at a descriptor that outlives the call.
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            &raw const attrs,
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: CreateFileW succeeded, so `handle` is a file handle we own.
    Ok(unsafe { File::from_raw_handle(handle) })
}

/// The kind of one access-list entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AceKind {
    /// An access-allowed entry.
    Allowed,
    /// An access-denied entry.
    Denied,
    /// Any other entry type, with its raw ACE type.
    Other(u8),
}

/// One entry of an access list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessEntry {
    /// Allowed, denied or other.
    pub kind: AceKind,
    /// Empty for an entry type whose SID this reader does not decode.
    pub sid: String,
    /// The access mask.
    pub mask: u32,
    /// Whether the entry was inherited from a parent.
    pub inherited: bool,
}

/// An object's access list (DACL) (K17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessList {
    /// The object has a null DACL, which grants everyone full access.
    pub null_dacl: bool,
    /// The list is protected: it inherits no entries from a parent.
    pub protected: bool,
    /// The entries in order.
    pub entries: Vec<AccessEntry>,
}

impl AccessList {
    /// "Current user only" per K17: not null, protected, exactly one non-inherited allow entry, for `sid`.
    #[must_use]
    pub fn is_owner_only(&self, sid: &str) -> bool {
        !self.null_dacl
            && self.protected
            && self.entries.len() == 1
            && self.entries.iter().all(|e| {
                e.kind == AceKind::Allowed && !e.inherited && e.sid.eq_ignore_ascii_case(sid)
            })
    }
}

/// Reads the access list of an open pipe (either end) or file (K17).
/// # Errors
/// Fails if the handle lacks read-control access or the security information cannot be read.
pub fn read_access_list(handle: BorrowedHandle<'_>) -> io::Result<AccessList> {
    let mut dacl: *mut ACL = ptr::null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: `handle` is valid for the call; the out pointers are valid.
    let err = unsafe {
        GetSecurityInfo(
            handle.as_raw_handle(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            &raw mut dacl,
            ptr::null_mut(),
            &raw mut sd,
        )
    };
    decode_access_list(err, dacl, sd)
}

/// Reads a file or folder's access list by path (K17); never a pipe name, since opening one connects to it.
/// # Errors
/// Fails if the path does not exist or its security cannot be read.
pub fn read_access_list_of_path(path: &Path) -> io::Result<AccessList> {
    let name = wide(path.as_os_str());
    let mut dacl: *mut ACL = ptr::null_mut();
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: `name` is NUL-terminated; the out pointers are valid.
    let err = unsafe {
        GetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            &raw mut dacl,
            ptr::null_mut(),
            &raw mut sd,
        )
    };
    decode_access_list(err, dacl, sd)
}

fn decode_access_list(
    err: u32,
    dacl: *mut ACL,
    sd: PSECURITY_DESCRIPTOR,
) -> io::Result<AccessList> {
    if err != 0 {
        return Err(io::Error::from_raw_os_error(
            i32::try_from(err).unwrap_or(i32::MAX),
        ));
    }
    let guard = LocalBox(sd);

    let mut control = 0u16;
    let mut revision = 0u32;
    // SAFETY: `sd` is the valid descriptor kept alive by `guard`; the out pointers are valid.
    if unsafe { GetSecurityDescriptorControl(sd, &raw mut control, &raw mut revision) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let protected = control & SE_DACL_PROTECTED != 0;

    if dacl.is_null() {
        return Ok(AccessList {
            null_dacl: true,
            protected,
            entries: Vec::new(),
        });
    }

    let mut info = ACL_SIZE_INFORMATION {
        AceCount: 0,
        AclBytesInUse: 0,
        AclBytesFree: 0,
    };
    // SAFETY: `dacl` points into the descriptor kept alive by `guard`; the buffer is an ACL_SIZE_INFORMATION of the size passed.
    let ok = unsafe {
        GetAclInformation(
            dacl,
            (&raw mut info).cast(),
            u32::try_from(size_of::<ACL_SIZE_INFORMATION>()).unwrap_or(u32::MAX),
            AclSizeInformation,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }

    let mut entries = Vec::with_capacity(info.AceCount as usize);
    for index in 0..info.AceCount {
        let mut ace: *mut c_void = ptr::null_mut();
        // SAFETY: `index` is below the ACE count of a valid ACL.
        if unsafe { GetAce(dacl, index, &raw mut ace) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: every ACE starts with an ACE_HEADER.
        let header = unsafe { ace.cast::<ACE_HEADER>().read_unaligned() };
        let inherited = u32::from(header.AceFlags) & INHERITED_ACE != 0;
        let (kind, sid, mask) = match header.AceType {
            ACCESS_ALLOWED_ACE_TYPE | ACCESS_DENIED_ACE_TYPE => {
                // ACCESS_ALLOWED_ACE and ACCESS_DENIED_ACE share a layout.
                let typed = ace.cast::<ACCESS_ALLOWED_ACE>();
                // SAFETY: the ACE type says this is an allowed/denied ACE.
                let mask = unsafe { (&raw const (*typed).Mask).read_unaligned() };
                // SAFETY: the SID starts at SidStart inside the same ACE.
                let sid_ptr: PSID = unsafe { (&raw mut (*typed).SidStart).cast() };
                let kind = if header.AceType == ACCESS_ALLOWED_ACE_TYPE {
                    AceKind::Allowed
                } else {
                    AceKind::Denied
                };
                (kind, sid_to_string(sid_ptr)?, mask)
            }
            other => (AceKind::Other(other), String::new(), 0),
        };
        entries.push(AccessEntry {
            kind,
            sid,
            mask,
            inherited,
        });
    }
    drop(guard);
    Ok(AccessList {
        null_dacl: false,
        protected,
        entries,
    })
}
