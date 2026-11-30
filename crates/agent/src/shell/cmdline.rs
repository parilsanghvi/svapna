//! The shell's command line (X2 to X4): a fresh shell, the command passed as one double-quoted argument, and the length check P2.4 runs before asking.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::Path;

use svapna_policy::ShellKind;

use super::find::Shell;

/// The longest command line Windows accepts, in UTF-16 units, its terminating NUL included (X4).
pub const MAX_COMMAND_LINE: usize = 32_767;

/// Why a command can never run (X4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandRefusal {
    /// The command is empty.
    Empty,
    /// The command holds a NUL character.
    Nul,
    /// The command line would be `length` UTF-16 units, its NUL included, over [`MAX_COMMAND_LINE`].
    TooLong {
        /// The command line's length, its NUL included.
        length: usize,
    },
}

impl fmt::Display for CommandRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const HINT: &str =
            "Use a smaller command, or write a script file in the workspace and run that.";
        match self {
            Self::Empty => write!(f, "the command is empty, so nothing was run. {HINT}"),
            Self::Nul => write!(
                f,
                "the command holds a NUL character, which Windows can't pass to a program, so nothing was run. {HINT}"
            ),
            Self::TooLong { length } => write!(
                f,
                "the command is too long to run: its Windows command line would be {} characters, over the limit of {}. {HINT}",
                crate::tools::text::thousands(crate::tools::text::to_u64(*length)),
                crate::tools::text::thousands(crate::tools::text::to_u64(MAX_COMMAND_LINE)),
            ),
        }
    }
}

/// Whether `command` could ever run in `shell`: not empty, no NUL, and a command line within Windows' limit (X4).
/// # Errors
/// The reason it can't.
pub fn check_command(shell: &Shell, command: &str) -> Result<(), CommandRefusal> {
    let user_msys = std::env::var_os("MSYS");
    command_line(shell.kind, &shell.path, command, user_msys.as_deref()).map(|_| ())
}

/// The whole command line for `command` (X2, X3), checked as X4 says; `user_msys` is the user's own `MSYS`, handed to bash in place of svapna's.
pub(crate) fn command_line(
    kind: ShellKind,
    exe: &Path,
    command: &str,
    user_msys: Option<&OsStr>,
) -> Result<OsString, CommandRefusal> {
    if command.is_empty() {
        return Err(CommandRefusal::Empty);
    }
    if command.contains('\0') {
        return Err(CommandRefusal::Nul);
    }
    let mut line = String::new();
    line.push('"');
    line.push_str(&exe.to_string_lossy());
    line.push('"');
    match kind {
        ShellKind::Bash => {
            match user_msys {
                Some(value) => {
                    line.push(' ');
                    line.push_str(&noglob_quote(&format!("MSYS={}", value.to_string_lossy())));
                }
                None => line.push_str(" -u MSYS"),
            }
            line.push_str(" /usr/bin/bash --noprofile --norc -c -- ");
            line.push_str(&noglob_quote(command));
        }
        ShellKind::Powershell => {
            line.push_str(" -NoLogo -NoProfile -NonInteractive -Command ");
            line.push_str(&crt_quote(&powershell_stub(command)));
        }
    }
    let length = line.encode_utf16().count() + 1;
    if length > MAX_COMMAND_LINE {
        return Err(CommandRefusal::TooLong { length });
    }
    Ok(OsString::from(line))
}

/// One argument as the MSYS2 runtime reads it under `MSYS=noglob`: in double quotes, backslashes literal, each `"` written as `"'"'"`.
fn noglob_quote(arg: &str) -> String {
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    for c in arg.chars() {
        if c == '"' {
            out.push_str(r#""'"'""#);
        } else {
            out.push(c);
        }
    }
    out.push('"');
    out
}

/// One double-quoted argument as the Microsoft C runtime parses it.
fn crt_quote(arg: &str) -> String {
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                backslashes = 0;
                out.push(c);
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

/// svapna's fixed PowerShell text: UTF-8 output, the command decoded from base64 UTF-8 and run in a child scope, so nothing it does to its own scope (strict mode, variables, functions) reaches this text, then the exit code of X8.
fn powershell_stub(command: &str) -> String {
    let encoded = base64(command.as_bytes());
    format!(
        "[Console]::OutputEncoding=New-Object Text.UTF8Encoding $false;\
         $OutputEncoding=[Console]::OutputEncoding;\
         $Error.Clear();\
         $svapnaFailed=$false;\
         try{{& ([ScriptBlock]::Create([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{encoded}'))))|Microsoft.PowerShell.Core\\Out-Default}}\
         catch{{$svapnaFailed=$true;$Host.UI.WriteErrorLine(($_|Microsoft.PowerShell.Utility\\Out-String).TrimEnd())}};\
         Microsoft.PowerShell.Core\\Set-StrictMode -Off;\
         if($null -ne $global:LASTEXITCODE){{exit $global:LASTEXITCODE}};\
         if($svapnaFailed -or $global:Error.Count -gt 0){{exit 1}};\
         exit 0"
    )
}

/// Standard base64 with padding.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}
