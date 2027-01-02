//! A chat's pictures, `chats/<id>/pictures/`: each a file of its own that never changes (b8 ST1, ST3, ST9).

use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read as _};
use std::path::Path;
use std::sync::PoisonError;

use sha2::{Digest, Sha256};
use svapna_protocol::{ChatPicture, PictureType};
use svapna_winsys::fswrite::{self, HeldFolder};

use crate::error::StoreError;
use crate::fsx::{self, Op, is_temp_name, retry};
use crate::ids::ChatId;
use crate::layout::{DELETED_FILE, MESSAGES_FILE, META_FILE, PICTURES_DIR, chat_dir, pictures_dir};
use crate::store::Store;

/// The characters of a picture's id.
const ID_CHARS: usize = 32;

fn is_picture_id(id: &str) -> bool {
    let is_hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    id.len() == ID_CHARS && id.bytes().all(is_hex)
}

const fn ending(kind: PictureType) -> &'static str {
    match kind {
        PictureType::Png => "png",
        PictureType::Jpeg => "jpg",
    }
}

fn file_name(id: &str, kind: PictureType) -> Option<String> {
    is_picture_id(id).then(|| format!("{id}.{}", ending(kind)))
}

/// The id in a picture file's name.
fn id_of(name: &str) -> Option<&str> {
    let (id, ending) = name.split_once('.')?;
    (matches!(ending, "png" | "jpg") && is_picture_id(id)).then_some(id)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The lowercase hex SHA-256 of a picture's bytes.
#[must_use]
pub fn picture_hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// A new random picture id.
/// # Errors
/// Fails when the system's random source does.
pub fn new_picture_id() -> io::Result<String> {
    let mut random = [0_u8; ID_CHARS / 2];
    getrandom::fill(&mut random)
        .map_err(|_| io::Error::other("the system random source failed"))?;
    Ok(hex(&random))
}

/// Holds the folder as it is, never what a link in its place names.
fn hold(dir: &Path) -> io::Result<HeldFolder> {
    let folder = fswrite::hold_folder_here(dir)?;
    if folder.info.is_reparse_point() || !folder.info.is_directory() {
        return Err(io::Error::other("the pictures folder is not a real folder"));
    }
    Ok(folder)
}

/// Deletes a picture's file, or the link that stands in its place.
fn remove_one(path: &Path) -> io::Result<()> {
    fs::remove_file(path).or_else(|error| match error.kind() {
        io::ErrorKind::NotFound => Err(error),
        _ => fs::remove_dir(path).map_err(|_| error),
    })
}

impl Store {
    /// Puts a picture's file on the disk (ST3).
    /// # Errors
    /// [`StoreError::ChatNotFound`] for a chat that is gone or going, or the file can't be written.
    pub fn write_picture(
        &self,
        chat: &ChatId,
        picture: &ChatPicture,
        bytes: &[u8],
    ) -> Result<(), StoreError> {
        let dir = pictures_dir(self.root(), chat);
        let name = file_name(&picture.id, picture.kind)
            .ok_or_else(|| StoreError::io(&dir, io::Error::other("not a picture id")))?;
        let slot = self.chat_slot(chat);
        let _slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if !chat_dir(self.root(), chat).is_dir() || self.is_being_deleted(chat) {
            return Err(StoreError::ChatNotFound(chat.clone()));
        }
        match fs::create_dir(&dir) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                return Err(StoreError::io(&dir, error));
            }
            _ => {}
        }
        let _folder = hold(&dir).map_err(|error| StoreError::io(&dir, error))?;
        fsx::write_whole_file(&dir.join(name), bytes)
    }

    /// A picture's bytes as they were stored; `None` when the file is gone, a link, or not the same any more (ST9).
    #[must_use]
    pub fn read_picture(&self, chat: &ChatId, picture: &ChatPicture) -> Option<Vec<u8>> {
        let dir = pictures_dir(self.root(), chat);
        let path = dir.join(file_name(&picture.id, picture.kind)?);
        let read = retry(Op::Open, || {
            let _folder = hold(&dir)?;
            let opened = fswrite::open_to_read_here(&path)?;
            if opened.info.is_reparse_point() || opened.info.is_directory() {
                return Err(io::Error::other("not a real file"));
            }
            let mut bytes = Vec::new();
            let most = picture.bytes.saturating_add(1);
            opened.file.take(most).read_to_end(&mut bytes)?;
            Ok(bytes)
        });
        let bytes = match read {
            Ok(bytes) => bytes,
            Err(error) => {
                let error = error.into_store(&path);
                tracing::warn!(%chat, %error, "a picture can't be read");
                return None;
            }
        };
        if picture_hash(&bytes) != picture.sha256 {
            tracing::warn!(%chat, file = %path.display(), "a picture isn't what was stored");
            return None;
        }
        Some(bytes)
    }

    /// Deletes a picture's file, asking once; one that is gone is fine (ST8).
    /// # Errors
    /// Another program holds the file, or its folder is not a real one.
    pub fn remove_picture(&self, chat: &ChatId, picture: &ChatPicture) -> Result<(), StoreError> {
        let dir = pictures_dir(self.root(), chat);
        let Some(name) = file_name(&picture.id, picture.kind) else {
            return Ok(());
        };
        let path = dir.join(name);
        match hold(&dir).and_then(|_folder| remove_one(&path)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(StoreError::io(&path, error))
            }
            _ => Ok(()),
        }
    }

    /// Deletes every picture of the chat that isn't in `named`, and what a cut write left; gives the ids of those that are still there (ST6, ST8).
    #[must_use]
    pub fn sweep_pictures(&self, chat: &ChatId, named: &HashSet<String>) -> Vec<String> {
        let dir = pictures_dir(self.root(), chat);
        let mut left = Vec::new();
        let Ok(_folder) = hold(&dir) else {
            return left;
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            return left;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let is_left_over = match id_of(name) {
                Some(id) => !named.contains(id),
                None => is_temp_name(name),
            };
            if is_left_over && let Err(error) = remove_one(&entry.path()) {
                tracing::warn!(%chat, file = name, %error, "a picture that no message names couldn't be deleted");
                left.extend(id_of(name).map(str::to_owned));
            }
        }
        left
    }

    /// The chats that have a pictures folder, without those of deleted chats, whose folder goes here (ST7).
    /// # Errors
    /// The chats' folder can't be read.
    pub fn chats_with_pictures(&self) -> Result<Vec<ChatId>, StoreError> {
        let has = |dir: &Path| fs::symlink_metadata(dir.join(PICTURES_DIR)).is_ok();
        let mut chats = self.chat_folders(has)?;
        chats.retain(|chat| {
            let dir = chat_dir(self.root(), chat);
            let is_there = |name: &str| dir.join(name).try_exists().unwrap_or(true);
            if !is_there(DELETED_FILE) || is_there(META_FILE) || is_there(MESSAGES_FILE) {
                return true;
            }
            if let Err(error) = fsx::remove_entry(&pictures_dir(self.root(), chat)) {
                tracing::warn!(%chat, %error, "a deleted chat's pictures couldn't be deleted");
            }
            false
        });
        Ok(chats)
    }
}
