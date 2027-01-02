//! Dropped and picked picture files: their paths stay on this side, the window gets a token (b8 IN3).

use std::collections::VecDeque;
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use svapna_protocol::InvalidParamsReason;

/// How long one picture's file has to be read.
pub const READ_LIMIT: Duration = Duration::from_secs(10);
/// The most a picture's file may hold (b8 IN2).
const MAX_BYTES: u64 = 10 * 1024 * 1024;
const SETS_KEPT: usize = 4;

/// The files of the last drops and dialogs, each path given out once.
#[derive(Default)]
pub struct PictureSets {
    last: u64,
    sets: VecDeque<(u64, Vec<Option<PathBuf>>)>,
}

impl PictureSets {
    /// Keeps the paths; what the window is told of them.
    pub fn keep(&mut self, paths: Vec<PathBuf>) -> Value {
        self.last += 1;
        if self.sets.len() == SETS_KEPT {
            self.sets.pop_front();
        }
        let count = paths.len();
        let paths = paths.into_iter().map(Some).collect();
        self.sets.push_back((self.last, paths));
        json!({ "token": self.last, "count": count })
    }

    /// The path, which is then given out no more.
    pub fn take(&mut self, token: u64, index: usize) -> Option<PathBuf> {
        let (_, paths) = self.sets.iter_mut().find(|(known, _)| *known == token)?;
        paths.get_mut(index)?.take()
    }
}

/// The file's bytes in Base64; only a real file of an allowed size is read.
/// # Errors
/// Why the picture is refused.
pub fn read(path: &Path) -> Result<String, InvalidParamsReason> {
    let unreadable = |_| InvalidParamsReason::PictureUnreadable;
    let file = File::open(path).map_err(unreadable)?;
    let found = file.metadata().map_err(unreadable)?;
    if !found.is_file() {
        return Err(InvalidParamsReason::NotAPicture);
    }
    if found.len() > MAX_BYTES {
        return Err(InvalidParamsReason::PictureTooManyBytes);
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if u64::try_from(bytes.len()).is_ok_and(|length| length > MAX_BYTES) {
        return Err(InvalidParamsReason::PictureTooManyBytes);
    }
    Ok(STANDARD.encode(bytes))
}
