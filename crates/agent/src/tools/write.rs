//! `write_file { path, content }` (P2.4 T3): creates a file or replaces one whole, exactly as given.

use serde::Deserialize;

use super::ToolRun;
use super::edit::line_count;
use super::files::{self, FileRun, MAX_FILE_BYTES, Target, WriteError};
use super::text::{plural, thousands};

/// The arguments of `write_file`.
#[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(
    description = "Creates a file, or replaces one whole, with exactly the content given (UTF-8, at most 10 MiB). Missing parent folders are created. To change part of an existing file, use edit_file instead."
)]
pub struct WriteFileArgs {
    /// The file's path, relative to the chat's folder.
    pub path: String,
    /// The whole new content of the file.
    pub content: String,
    /// A short note of what the call does, at most 200 characters; the user sees it on a permission prompt.
    #[schemars(length(max = 200))]
    pub description: Option<String>,
}

/// The arguments' own check, before any verdict (T3).
/// # Errors
/// The text the model gets when the content is over 10 MiB.
pub fn check_args(args: &WriteFileArgs) -> Result<(), String> {
    let len = args.content.len() as u64;
    if len > MAX_FILE_BYTES {
        return Err(format!(
            "the content is {} bytes, over write_file's limit of 10 MiB",
            thousands(len)
        ));
    }
    Ok(())
}

/// Runs `write_file` on the judged final path (T3, T6, T7). Blocking.
#[must_use]
pub fn run(target: &Target<'_>, args: &WriteFileArgs) -> FileRun {
    let shown = target.display.clone();
    if let Err(e) = check_args(args) {
        return FileRun::error(e, format!("write {shown}: failed"));
    }
    let bytes = args.content.as_bytes();
    let wrote = match files::write_whole(target, bytes) {
        Ok(w) => w,
        Err(WriteError::Message(m)) => {
            return FileRun::error(m, format!("write {shown}: failed"));
        }
    };
    let lines = plural(
        super::text::to_u64(line_count(&args.content)),
        "line",
        "lines",
    );
    let verb = if wrote.replaced { "replaced" } else { "wrote" };
    let model = format!(
        "{} {shown}: {lines}, {} bytes.\n",
        if wrote.replaced { "Replaced" } else { "Wrote" },
        thousands(bytes.len() as u64)
    );
    FileRun {
        run: ToolRun::ok(model.clone(), model, format!("{verb} {shown} ({lines})")),
        log: files::log_fields(target, bytes.len(), wrote.before.as_ref(), bytes),
    }
}
