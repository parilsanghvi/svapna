//! Pictures in chats on the wire (b8 PC); no event or list carries a picture's bytes (WA2).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The most pictures in one message (b8 IN2).
pub const MAX_MESSAGE_PICTURES: usize = 5;

/// The kind of a stored picture (b8 ST1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum PictureType {
    /// A PNG.
    #[serde(rename = "image/png")]
    Png,
    /// A JPEG.
    #[serde(rename = "image/jpeg")]
    Jpeg,
}

impl PictureType {
    /// The type's name, as providers want it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

/// One picture of a chat, as its message's record names it (b8 ST2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatPicture {
    /// svapna's random id for it.
    pub id: String,
    /// Its number in the chat (IN8).
    pub number: u32,
    /// PNG or JPEG.
    #[serde(rename = "type")]
    pub kind: PictureType,
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// The stored file's length.
    #[ts(type = "number")]
    pub bytes: u64,
    /// The stored file's SHA-256, in hex.
    pub sha256: String,
}

/// Params of `chat.addPicture` (b8 WA1).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatAddPictureParams {
    /// The chat whose message box holds it.
    pub chat_id: String,
    /// The file's bytes, in base64.
    pub data: String,
    /// True when the window adds a draft's picture again after a new connection.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub again: bool,
}

impl std::fmt::Debug for ChatAddPictureParams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatAddPictureParams")
            .field("chat_id", &self.chat_id)
            .field("data", &self.data.len())
            .field("again", &self.again)
            .finish()
    }
}

/// Result of `chat.addPicture` (b8 WA1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatAddPictureResult {
    /// The cleaned picture, as it is stored.
    pub picture: ChatPicture,
}

/// Params of `chat.dropPicture` and `chat.deletePicture` (b8 WA1, ST8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatPictureParams {
    /// The chat.
    pub chat_id: String,
    /// The picture.
    pub picture_id: String,
}

/// Result of `chat.dropPicture` and `chat.deletePicture`: the empty object `{}` (b8 WA1, ST8).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatPictureDone {}

/// Result of `chat.picture` (b8 WA2).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatPictureResult {
    /// PNG or JPEG.
    #[serde(rename = "type")]
    pub kind: PictureType,
    /// The stored file's bytes, in base64.
    pub data: String,
}

impl std::fmt::Debug for ChatPictureResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatPictureResult")
            .field("kind", &self.kind)
            .field("data", &self.data.len())
            .finish()
    }
}
