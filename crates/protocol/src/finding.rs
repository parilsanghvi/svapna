//! Finding text in chats and files in a chat's folder (b2 FC7, SE4, AT5); all of it only reads.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Params of `chat.find`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatFindParams {
    /// The chat.
    pub chat_id: String,
    /// The words to find, 1 to 200 characters.
    pub query: String,
}

/// How often one tool result holds the words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FoundResult {
    /// The seq of the `toolResult` event.
    #[ts(type = "number")]
    pub seq: u64,
    /// How often its text, as the window shows it, holds them.
    #[ts(type = "number")]
    pub count: u64,
}

/// Result of `chat.find`: tool results only, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatFindResult {
    /// The results that hold the words, at most the 1,000 newest.
    pub hits: Vec<FoundResult>,
    /// Whether older ones were left out.
    pub cut: bool,
}

/// Params of `chat.search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSearchParams {
    /// The words, all of which one message must hold: 1 to 200 characters, at most 10 words.
    pub query: String,
}

/// A place in a line, in UTF-16 units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TextRange {
    /// Where it starts.
    pub start: u32,
    /// Where it ends, not included.
    pub end: u32,
}

/// One message that holds the words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FoundLine {
    /// The seq of the message's record.
    #[ts(type = "number")]
    pub seq: u64,
    /// Whether the user wrote it; else svapna did.
    pub by_user: bool,
    /// At most 200 characters round the first find.
    pub line: String,
    /// Where the words are in `line`.
    pub ranges: Vec<TextRange>,
}

/// A chat with the words in its title or a message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FoundChat {
    /// The chat.
    pub chat_id: String,
    /// Its first 3 messages with the words; empty when only the title has them.
    pub hits: Vec<FoundLine>,
    /// Whether more of its messages have them.
    pub more: bool,
}

/// Result of `chat.search`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatSearchResult {
    /// At most 50 chats, the newest activity first.
    pub chats: Vec<FoundChat>,
    /// Whether there are more than 50.
    pub cut: bool,
    /// How many chats couldn't be read.
    pub unread: u32,
    /// Whether `chat.stopSearch` ended it early.
    pub stopped: bool,
}

/// Result of `chat.stopSearch`, also when no search was running.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatStopSearchResult {}

/// Params of `chat.files`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatFilesParams {
    /// The chat.
    pub chat_id: String,
    /// What the file's name or path holds, at most 200 characters; empty for the shortest paths.
    pub query: String,
}

/// Result of `chat.files`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChatFilesResult {
    /// At most 8 paths, relative to the chat's folder, with forward slashes.
    pub files: Vec<String>,
    /// Whether the folder has more files than svapna lists.
    pub cut: bool,
}
