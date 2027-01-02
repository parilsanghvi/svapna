//! Which pictures a chat's request holds, from the records alone, and what stands for the others (b8 MG1, MG4, ST8, ST9).

use std::collections::HashMap;

use serde_json::{Map, Value};
use svapna_protocol::ChatPicture;
use svapna_provider::types::PictureData;
use svapna_provider::{Message, Part};

/// A sent picture and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sent {
    picture: ChatPicture,
    /// Its message's place in the history.
    at: usize,
    /// Its task, counted through the chat; `None` until the run its message starts has begun.
    task: Option<u32>,
    is_deleted: bool,
}

/// A chat's sent pictures, each with its task.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PictureBook {
    sent: Vec<Sent>,
    task_id: Option<String>,
    is_running: bool,
    /// The chat's last task.
    task: u32,
    /// Whether the message that opened it has pictures of its own.
    opened_with_pictures: bool,
}

/// What a request can show of its pictures.
#[derive(Debug, Clone, Default)]
pub struct PicturesRead {
    /// Whether the model reads pictures (MG8).
    pub is_model_able: bool,
    /// The stored bytes by picture id; one that isn't here can't be read (ST9).
    pub data: HashMap<String, PictureData>,
}

impl PictureBook {
    /// Takes in one record; `at` is the place a user message gets in the history.
    pub fn apply(&mut self, record: &Map<String, Value>, at: usize) {
        let text = |key: &str| record.get(key).and_then(Value::as_str);
        match text("type") {
            Some("userMessage") => {
                let pictures = record.get("pictures").cloned();
                let pictures: Option<Vec<ChatPicture>> =
                    pictures.and_then(|pictures| serde_json::from_value(pictures).ok());
                let task = self.is_running.then_some(self.task);
                let pictures = pictures.into_iter().flatten();
                self.sent.extend(pictures.map(|picture| Sent {
                    picture,
                    at,
                    task,
                    is_deleted: false,
                }));
            }
            Some("taskState") => {
                let is_new = self.task_id.as_deref() != text("taskId");
                if is_new {
                    self.task_id = text("taskId").map(str::to_owned);
                    self.task += 1;
                    self.opened_with_pictures = false;
                }
                for sent in self.sent.iter_mut().rev() {
                    if sent.task.is_some() {
                        break;
                    }
                    sent.task = Some(self.task);
                    self.opened_with_pictures |= is_new;
                }
                self.is_running = text("state") == Some("running");
            }
            Some("pictureDeleted") => {
                if let Some(id) = text("id") {
                    self.deleted(id);
                }
            }
            _ => {}
        }
    }

    /// The user deleted this picture (ST8).
    pub fn deleted(&mut self, id: &str) {
        for sent in self.sent.iter_mut().filter(|sent| sent.picture.id == id) {
            sent.is_deleted = true;
        }
    }

    fn stays(&self, sent: &Sent) -> bool {
        let Some(task) = sent.task else {
            return true;
        };
        task == self.task || (task + 1 == self.task && !self.opened_with_pictures)
    }

    /// The pictures the chat's last task holds (MG4).
    pub fn held(&self) -> impl Iterator<Item = &ChatPicture> {
        let held = self.sent.iter().filter(|sent| !sent.is_deleted);
        held.filter(|sent| self.stays(sent))
            .map(|sent| &sent.picture)
    }

    /// Every picture sent in the chat, and whether the user deleted it.
    pub fn sent(&self) -> impl Iterator<Item = (&ChatPicture, bool)> {
        self.sent
            .iter()
            .map(|sent| (&sent.picture, sent.is_deleted))
    }

    /// Whether the chat never had a picture.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.sent.is_empty()
    }

    /// Puts the pictures, and the lines for them, before the text of the message at `at` (MG1).
    pub(crate) fn add_to(&self, message: &mut Message, at: usize, read: &PicturesRead) {
        let first = self.sent.partition_point(|sent| sent.at < at);
        let of_message = || self.sent[first..].iter().take_while(|sent| sent.at == at);
        let mut lines = Vec::new();
        let mut shown = Vec::new();
        let mut parts = Vec::new();
        for sent in of_message() {
            let picture = &sent.picture;
            let number = picture.number;
            let data = read.data.get(&picture.id);
            let left_out = |why: &str| format!("[picture {number}, left out: {why}]");
            match data {
                _ if sent.is_deleted => lines.push(left_out("deleted by the user")),
                _ if !self.stays(sent) => lines.push(format!(
                    "[picture {number}, {}x{}, left out: from an earlier message]",
                    picture.width, picture.height
                )),
                None => lines.push(left_out("it can't be read")),
                _ if !read.is_model_able => lines.push(left_out("this model can't read pictures")),
                Some(data) => {
                    shown.push(number.to_string());
                    parts.push(Part::Picture {
                        id: picture.id.clone(),
                        media_type: picture.kind,
                        width: picture.width,
                        height: picture.height,
                        data: data.clone(),
                    });
                }
            }
        }
        lines.extend(added_line(&shown));
        if lines.is_empty() {
            return;
        }
        let line = Part::Text {
            text: lines.join("\n"),
            provider: None,
        };
        parts.insert(0, line);
        message.parts.splice(0..0, parts);
    }
}

fn added_line(numbers: &[String]) -> Option<String> {
    let (last, rest) = numbers.split_last()?;
    Some(if rest.is_empty() {
        format!("[picture {last}, added by the user]")
    } else {
        format!(
            "[pictures {} and {last}, added by the user]",
            rest.join(", ")
        )
    })
}

/// What the check at a task's end is told of a message's pictures (OR2).
#[must_use]
pub fn left_out_note(count: usize) -> String {
    let what = if count == 1 { "picture" } else { "pictures" };
    format!("[the user added {count} {what}, left out here]")
}

/// How many pictures a user message's record names.
#[must_use]
pub fn count_of(record: &Map<String, Value>) -> usize {
    let pictures = record.get("pictures").and_then(Value::as_array);
    pictures.map_or(0, Vec::len)
}
