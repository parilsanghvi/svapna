//! Pictures in chats (b8 PC): taking one in, the ones a window holds before it sends them, the limit of a task, and deleting.

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value};
use svapna_agent::pictures::PictureBook;
use svapna_agent::records;
use svapna_pictures::{Clean, Format, Refusal};
use svapna_protocol::{
    ChatAddPictureParams, ChatAddPictureResult, ChatEvent, ChatPicture, ChatPictureDone,
    ChatPictureParams, ChatPictureResult, InvalidParamsReason, MAX_MESSAGE_PICTURES, PictureType,
    method,
};
use svapna_provider::Provider as _;
use svapna_store::{ChatId, ChatQueue, Store, StoreError, new_picture_id, picture_hash};
use tokio::sync::oneshot;

use crate::chats::{ChatError, blocking, ensure_queue, known_plain, params_as};
use crate::conn::Shared;
use crate::finding::{Running, answered};

/// The most pictures in one task (MG6).
const MAX_TASK_PICTURES: usize = 20;
/// The most bytes of them together (MG6).
const MAX_TASK_BYTES: u64 = 11 * 1024 * 1024;
/// The longest one picture is worked on (IN7).
const LIMIT: Duration = Duration::from_secs(10);
/// The most cleaned pictures whose hash is remembered (WA1).
const MAX_KNOWN: usize = 1_000;
/// The waits before a held file is tried again, the last one over and over (ST8).
const RETRIES: [Duration; 4] = [
    Duration::from_secs(1),
    Duration::from_secs(5),
    Duration::from_secs(30),
    Duration::from_mins(5),
];

/// What cleans a picture.
pub type Cleaner = Arc<dyn Fn(&[u8]) -> Result<Clean, Refusal> + Send + Sync>;

/// Test-only stand-ins; empty in the product.
#[derive(Clone, Default)]
pub struct PictureSeams {
    /// Cleans in place of the picture library.
    pub clean: Option<Cleaner>,
    /// The longest one picture is worked on.
    pub limit: Option<Duration>,
    /// Models taken to read pictures before the table says so (MG10).
    pub models: &'static [&'static str],
}

impl std::fmt::Debug for PictureSeams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PictureSeams").finish_non_exhaustive()
    }
}

type Cleaned = std::thread::Result<Result<Clean, Refusal>>;

/// A picture that is added and not sent yet.
#[derive(Debug)]
struct Draft {
    picture: ChatPicture,
    /// The connection of the window that holds it.
    window: u64,
    /// A message with it is being stored.
    is_claimed: bool,
}

/// One chat's pictures.
#[derive(Debug, Default)]
struct ChatPictures {
    book: PictureBook,
    drafts: HashMap<String, Draft>,
    last_number: u32,
    /// Deleted ones whose file is still there (ST8).
    held: Vec<ChatPicture>,
}

/// Every chat's pictures; a chat that never had one may be missing.
#[derive(Default)]
pub struct Pictures {
    chats: Mutex<HashMap<ChatId, ChatPictures>>,
    /// Type and size of this daemon's own cleaned pictures, by hash.
    known: Mutex<HashMap<String, (PictureType, u32, u32)>>,
    /// The turn to clean, with the answer of a picture that ran over its time.
    turn: tokio::sync::Mutex<Option<oneshot::Receiver<Cleaned>>>,
    seams: OnceLock<PictureSeams>,
}

const fn refused(reason: InvalidParamsReason) -> ChatError {
    ChatError::Reason(reason)
}

const fn reason_of(refusal: Refusal) -> InvalidParamsReason {
    match refusal {
        Refusal::NotAPicture => InvalidParamsReason::NotAPicture,
        Refusal::TooManyBytes => InvalidParamsReason::PictureTooManyBytes,
        Refusal::TooManyPixels => InvalidParamsReason::PictureTooManyPixels,
        Refusal::Unreadable => InvalidParamsReason::PictureUnreadable,
        Refusal::StaysTooLarge => InvalidParamsReason::PictureStaysTooLarge,
    }
}

const fn type_of(format: Format) -> PictureType {
    match format {
        Format::Png => PictureType::Png,
        Format::Jpeg => PictureType::Jpeg,
    }
}

const fn format_of(kind: PictureType) -> Format {
    match kind {
        PictureType::Png => Format::Png,
        PictureType::Jpeg => Format::Jpeg,
    }
}

/// Whether these pictures, each counted once, fit into one task (MG6).
fn fits<'a>(pictures: impl IntoIterator<Item = &'a ChatPicture>) -> bool {
    let sizes: HashMap<&str, u64> = pictures
        .into_iter()
        .map(|picture| (picture.id.as_str(), picture.bytes))
        .collect();
    sizes.len() <= MAX_TASK_PICTURES && sizes.values().sum::<u64>() <= MAX_TASK_BYTES
}

impl ChatPictures {
    fn new(book: PictureBook, queued: &[ChatPicture]) -> Self {
        let sent = book.sent().map(|(picture, _)| picture.number);
        let queued = queued.iter().map(|picture| picture.number);
        let last_number = sent.chain(queued).max().unwrap_or(0);
        Self {
            book,
            last_number,
            ..Self::default()
        }
    }

    fn sent(&self, id: &str) -> Option<&ChatPicture> {
        let mut sent = self.book.sent();
        let found = sent.find(|(picture, is_deleted)| picture.id == id && !is_deleted);
        found.map(|(picture, _)| picture)
    }

    /// The pictures that count beside new ones (MG6).
    fn counted<'a>(
        &'a self,
        queued: &'a [ChatPicture],
        has_open_task: bool,
    ) -> impl Iterator<Item = &'a ChatPicture> {
        let held = self.book.held().filter(move |_| has_open_task);
        held.chain(queued)
    }
}

impl Pictures {
    /// Sets the test-only stand-ins; only the first call counts.
    pub fn set_seams(&self, seams: PictureSeams) {
        let _ = self.seams.set(seams);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<ChatId, ChatPictures>> {
        self.chats.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self) -> MutexGuard<'_, HashMap<String, (PictureType, u32, u32)>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Follows a stored event; the caller holds the chat's write lock.
    pub fn follow(&self, chat: &ChatId, event: &ChatEvent) {
        if !matches!(
            event,
            ChatEvent::UserMessage { .. }
                | ChatEvent::TaskState { .. }
                | ChatEvent::PictureDeleted { .. }
        ) {
            return;
        }
        let mut chats = self.lock();
        let Some(of_chat) = chats.get_mut(chat) else {
            return;
        };
        if let ChatEvent::UserMessage { pictures, .. } = event {
            for picture in pictures {
                of_chat.drafts.remove(&picture.id);
            }
        }
        of_chat
            .book
            .apply(&records::record_body(event, Map::new()), 0);
    }

    /// Takes in a chat's pictures as its start-up repair found them, and deletes what nothing names (ST6, ST8). Blocking.
    pub fn install(
        &self,
        store: &Store,
        chat: &ChatId,
        book: PictureBook,
        queue: Option<&ChatQueue>,
    ) {
        let queued = queue.map_or_else(Vec::new, pictures_of);
        let of_chat = ChatPictures::new(book, &queued);
        let sent = of_chat.book.sent();
        let mut named: HashSet<String> = sent
            .filter(|(_, is_deleted)| !is_deleted)
            .map(|(picture, _)| picture.id.clone())
            .collect();
        named.extend(queued.into_iter().map(|picture| picture.id));
        // An unreadable queue may name any picture.
        let left = queue.map(|_| store.sweep_pictures(chat, &named));
        let held = of_chat.book.sent().filter(|(picture, is_deleted)| {
            let is_left = |left: &Vec<String>| left.contains(&picture.id);
            *is_deleted && left.as_ref().is_none_or(is_left)
        });
        let held = held.map(|(picture, _)| picture.clone()).collect();
        let of_chat = ChatPictures { held, ..of_chat };
        self.lock().insert(chat.clone(), of_chat);
    }

    /// Reads the chat's pictures if they aren't here yet; the caller holds the chat's write lock. Blocking.
    fn load(&self, store: &Store, chat: &ChatId, queued: &[ChatPicture]) -> Result<(), StoreError> {
        if self.lock().contains_key(chat) {
            return Ok(());
        }
        let mut book = PictureBook::default();
        store.scan_messages(chat, |record| {
            book.apply(&record, 0);
            std::ops::ControlFlow::Continue(())
        })?;
        let of_chat = ChatPictures::new(book, queued);
        self.lock().insert(chat.clone(), of_chat);
        Ok(())
    }

    /// The chat is gone.
    pub fn forget(&self, chat: &ChatId) {
        self.lock().remove(chat);
    }

    /// The ids of the chat's deleted pictures (ST8).
    pub fn deleted(&self, chat: &ChatId) -> Vec<String> {
        let chats = self.lock();
        let sent = chats
            .get(chat)
            .into_iter()
            .flat_map(|chat| chat.book.sent());
        sent.filter(|(_, is_deleted)| *is_deleted)
            .map(|(picture, _)| picture.id.clone())
            .collect()
    }

    /// The ids of deleted pictures whose file is still there (ST8).
    pub fn held(&self, chat: &ChatId) -> Vec<String> {
        let chats = self.lock();
        let held = chats.get(chat).into_iter().flat_map(|chat| &chat.held);
        held.map(|picture| picture.id.clone()).collect()
    }

    /// A queued message names these now, so no window holds them.
    fn queued(&self, chat: &ChatId, pictures: &[ChatPicture]) {
        if let Some(of_chat) = self.lock().get_mut(chat) {
            for picture in pictures {
                of_chat.drafts.remove(&picture.id);
            }
        }
    }

    /// Takes a picture out of this window's hands.
    fn drop_draft(&self, conn: u64, chat: &ChatId, id: &str) -> Option<ChatPicture> {
        let mut chats = self.lock();
        let drafts = &mut chats.get_mut(chat)?.drafts;
        drafts
            .get(id)
            .filter(|draft| draft.window == conn && !draft.is_claimed)?;
        drafts.remove(id).map(|draft| draft.picture)
    }

    /// Cleans one picture, one at a time and on a thread of its own (IN7).
    async fn clean(&self, data: String, is_again: bool) -> Result<(Clean, String), ChatError> {
        let seams = self.seams.get();
        let limit = seams.and_then(|seams| seams.limit).unwrap_or(LIMIT);
        let mut turn = self.turn.lock().await;
        if let Some(late) = turn.as_mut()
            && tokio::time::timeout(limit, late).await.is_err()
        {
            return Err(refused(InvalidParamsReason::PicturesOff));
        }
        *turn = None;
        let bytes = blocking(move || STANDARD.decode(data)).await?;
        let bytes = bytes.map_err(|_| ChatError::InvalidParams)?;
        if is_again {
            let sha256 = picture_hash(&bytes);
            let known = self.known().get(&sha256).copied();
            if let Some((kind, width, height)) = known {
                let clean = Clean {
                    format: format_of(kind),
                    width,
                    height,
                    bytes,
                };
                return Ok((clean, sha256));
            }
        }
        let (done, answer) = oneshot::channel();
        let clean = seams.and_then(|seams| seams.clean.clone());
        let work = move || {
            let clean = AssertUnwindSafe(|| {
                clean.map_or_else(|| svapna_pictures::clean(&bytes), |clean| clean(&bytes))
            });
            let _ = done.send(catch_unwind(clean));
        };
        let thread = std::thread::Builder::new().name("picture".to_owned());
        thread.spawn(work).map_err(|_| ChatError::Internal)?;
        // Kept in the turn, so a call that is dropped here still holds back the next one.
        let answer = turn.insert(answer);
        let Ok(answer) = tokio::time::timeout(limit, answer).await else {
            tracing::warn!("a picture took too long to read");
            return Err(refused(InvalidParamsReason::PictureTooSlow));
        };
        *turn = None;
        drop(turn);
        let Ok(Ok(cleaned)) = answer else {
            tracing::warn!("the picture library failed on a picture");
            return Err(refused(InvalidParamsReason::PictureUnreadable));
        };
        let clean = cleaned.map_err(|refusal| refused(reason_of(refusal)))?;
        let sha256 = picture_hash(&clean.bytes);
        let mut known = self.known();
        if known.len() >= MAX_KNOWN {
            known.clear();
        }
        let about = (type_of(clean.format), clean.width, clean.height);
        known.insert(sha256.clone(), about);
        drop(known);
        Ok((clean, sha256))
    }
}

/// Every picture of the queue's entries.
fn pictures_of(queue: &ChatQueue) -> Vec<ChatPicture> {
    let entries = queue.pending.iter().chain(&queue.returned);
    entries.flat_map(|entry| entry.pictures.clone()).collect()
}

/// Starts one of the methods here; `None` for any other.
pub fn start(
    shared: &Arc<Shared>,
    conn: u64,
    name: &str,
    params: Option<&Value>,
) -> Option<(&'static str, Running)> {
    let shared = Arc::clone(shared);
    let (name, running) = match name {
        method::CHAT_ADD_PICTURE => (
            method::CHAT_ADD_PICTURE,
            params_as(params).map(|p| answered(add(shared, conn, p))),
        ),
        method::CHAT_DROP_PICTURE => (
            method::CHAT_DROP_PICTURE,
            params_as(params).map(|p| answered(drop_one(shared, conn, p))),
        ),
        method::CHAT_DELETE_PICTURE => (
            method::CHAT_DELETE_PICTURE,
            params_as(params).map(|p| answered(delete(shared, p))),
        ),
        method::CHAT_PICTURE => (
            method::CHAT_PICTURE,
            params_as(params).map(|p| answered(read(shared, conn, p))),
        ),
        _ => return None,
    };
    let running = running.unwrap_or_else(|e| Box::pin(async { Err(e) }));
    Some((name, running))
}

async fn chat_of(shared: &Shared, chat: &str) -> Result<ChatId, ChatError> {
    let chat = ChatId::parse(chat).map_err(|_| ChatError::InvalidParams)?;
    shared.chats.check_created(&chat)?;
    known_plain(shared, &chat).await?;
    ensure_queue(shared, &chat).await?;
    Ok(chat)
}

/// `chat.addPicture` (WA1): cleaned, on the disk, then numbered and held for the window.
async fn add(
    shared: Arc<Shared>,
    conn: u64,
    params: ChatAddPictureParams,
) -> Result<ChatAddPictureResult, ChatError> {
    let chat = chat_of(&shared, &params.chat_id).await?;
    let pictures = &shared.chats.pictures;
    let (clean, sha256) = pictures.clean(params.data, params.again).await?;
    let picture = ChatPicture {
        id: new_picture_id().map_err(|_| ChatError::Internal)?,
        number: 0,
        kind: type_of(clean.format),
        width: clean.width,
        height: clean.height,
        bytes: clean.bytes.len() as u64,
        sha256,
    };
    let own = Arc::clone(&shared);
    let kept = blocking(move || {
        own.store.write_picture(&chat, &picture, &clean.bytes)?;
        let kept = keep(&own, conn, &chat, picture.clone(), params.again);
        if kept.is_err() {
            remove_unsent(&own.store, &chat, &picture);
        }
        kept
    });
    let picture = kept.await??;
    Ok(ChatAddPictureResult { picture })
}

/// Numbers a picture whose file is there and gives it to the window, if there is room (IN8, MG6). Blocking.
fn keep(
    shared: &Shared,
    conn: u64,
    chat: &ChatId,
    mut picture: ChatPicture,
    is_again: bool,
) -> Result<ChatPicture, ChatError> {
    let (store, hub) = (&shared.store, &shared.chats);
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let (pending, returned) = hub.queued_pictures(chat);
    let all: Vec<ChatPicture> = pending.iter().chain(&returned).cloned().collect();
    hub.pictures.load(store, chat, &all)?;
    let has_open_task = hub.has_open_task(store, chat);
    let mut chats = hub.pictures.lock();
    let of_chat = chats.entry(chat.clone()).or_default();
    if !is_again {
        let counted = of_chat.counted(&pending, has_open_task);
        let drafts = of_chat.drafts.values().map(|draft| &draft.picture);
        if !fits(counted.chain(drafts).chain([&picture])) {
            return Err(refused(InvalidParamsReason::PicturesFull));
        }
    }
    if !hub.is_open(conn) {
        return Err(ChatError::Internal);
    }
    of_chat.last_number += 1;
    picture.number = of_chat.last_number;
    let draft = Draft {
        picture: picture.clone(),
        window: conn,
        is_claimed: false,
    };
    of_chat.drafts.insert(picture.id.clone(), draft);
    drop(chats);
    Ok(picture)
}

/// Deletes the file of a picture that nothing names; the next start takes what stays. Blocking.
fn remove_unsent(store: &Store, chat: &ChatId, picture: &ChatPicture) {
    if let Err(error) = store.remove_picture(chat, picture) {
        tracing::warn!(%chat, %error, "a picture that wasn't sent couldn't be deleted");
    }
}

/// `chat.dropPicture` (WA1): only one that this window holds.
async fn drop_one(
    shared: Arc<Shared>,
    conn: u64,
    params: ChatPictureParams,
) -> Result<ChatPictureDone, ChatError> {
    let chat = chat_of(&shared, &params.chat_id).await?;
    let dropped = shared
        .chats
        .pictures
        .drop_draft(conn, &chat, &params.picture_id);
    let picture = dropped.ok_or(refused(InvalidParamsReason::UnknownPicture))?;
    let store = Arc::clone(&shared.store);
    blocking(move || remove_unsent(&store, &chat, &picture)).await?;
    Ok(ChatPictureDone {})
}

/// Deletes what a window held and never sent (ST6).
pub fn window_closed(shared: &Shared, conn: u64) {
    let mut gone = Vec::new();
    for (chat, of_chat) in shared.chats.pictures.lock().iter_mut() {
        let drafts = of_chat
            .drafts
            .extract_if(|_, draft| draft.window == conn && !draft.is_claimed);
        gone.extend(drafts.map(|(_, draft)| (chat.clone(), draft.picture)));
    }
    remove_soon(shared, gone);
}

fn remove_soon(shared: &Shared, gone: Vec<(ChatId, ChatPicture)>) {
    if gone.is_empty() {
        return;
    }
    let store = Arc::clone(&shared.store);
    tokio::task::spawn_blocking(move || {
        for (chat, picture) in gone {
            remove_unsent(&store, &chat, &picture);
        }
    });
}

/// The pictures of a message that is being stored; those no record or queue entry names by its end go back to the window (WI7).
pub struct Claimed {
    shared: Arc<Shared>,
    chat: ChatId,
    pictures: Vec<ChatPicture>,
}

impl Claimed {
    /// In the message's order.
    pub fn pictures(&self) -> &[ChatPicture] {
        &self.pictures
    }

    /// The message with them waits in the queue now.
    pub fn queued(&self) {
        let pictures = &self.shared.chats.pictures;
        pictures.queued(&self.chat, &self.pictures);
    }
}

impl Drop for Claimed {
    fn drop(&mut self) {
        let mut gone = Vec::new();
        let mut chats = self.shared.chats.pictures.lock();
        if let Some(of_chat) = chats.get_mut(&self.chat) {
            for picture in &self.pictures {
                let Some(draft) = of_chat.drafts.get_mut(&picture.id) else {
                    continue;
                };
                draft.is_claimed = false;
                if !self.shared.chats.is_open(draft.window) {
                    of_chat.drafts.remove(&picture.id);
                    gone.push((self.chat.clone(), picture.clone()));
                }
            }
        }
        drop(chats);
        remove_soon(&self.shared, gone);
    }
}

/// The ids a send-like request names (WA1).
pub fn ids_of(params: Option<&Value>) -> Result<Vec<String>, ChatError> {
    let ids = params.and_then(|params| params.get("pictures"));
    let ids = ids.map(|ids| serde_json::from_value(ids.clone()));
    ids.transpose()
        .map(Option::unwrap_or_default)
        .map_err(|_| ChatError::InvalidParams)
}

/// Takes the pictures a message names, each held by this window and all of them fitting (WA1, MG6, MG8).
pub async fn claim(
    shared: &Arc<Shared>,
    conn: u64,
    chat: &ChatId,
    ids: Vec<String>,
) -> Result<Option<Claimed>, ChatError> {
    if ids.is_empty() {
        return Ok(None);
    }
    let (own, chat) = (Arc::clone(shared), chat.clone());
    let claimed = blocking(move || {
        let pictures = claim_now(&own, conn, &chat, &ids)?;
        Ok::<_, ChatError>(Claimed {
            shared: own,
            chat,
            pictures,
        })
    });
    claimed.await?.map(Some)
}

/// Blocking.
fn claim_now(
    shared: &Shared,
    conn: u64,
    chat: &ChatId,
    ids: &[String],
) -> Result<Vec<ChatPicture>, ChatError> {
    let (store, hub) = (&shared.store, &shared.chats);
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let (pending, _) = hub.queued_pictures(chat);
    let has_open_task = hub.has_open_task(store, chat);
    let can_read = can_read_pictures(shared, chat)?;
    let mut chats = hub.pictures.lock();
    let unknown = || refused(InvalidParamsReason::UnknownPicture);
    let of_chat = chats.get_mut(chat).ok_or_else(unknown)?;
    let mut own = Vec::with_capacity(ids.len());
    let mut seen = HashSet::new();
    for id in ids {
        let draft = of_chat.drafts.get(id);
        let draft = draft.filter(|draft| draft.window == conn && !draft.is_claimed);
        let draft = draft.filter(|_| seen.insert(id)).ok_or_else(unknown)?;
        own.push(draft.picture.clone());
    }
    if own.len() > MAX_MESSAGE_PICTURES {
        return Err(refused(InvalidParamsReason::TooManyPictures));
    }
    if !can_read {
        return Err(refused(InvalidParamsReason::PicturesUnsupported));
    }
    let is_room = {
        let drafts = of_chat.drafts.values();
        let claimed = drafts.filter_map(|draft| draft.is_claimed.then_some(&draft.picture));
        let counted = of_chat.counted(&pending, has_open_task);
        fits(counted.chain(claimed).chain(&own))
    };
    if !is_room {
        return Err(refused(InvalidParamsReason::PicturesFull));
    }
    for id in ids {
        if let Some(draft) = of_chat.drafts.get_mut(id) {
            draft.is_claimed = true;
        }
    }
    drop(chats);
    Ok(own)
}

/// Whether the chat's model reads pictures, by the one it would get when it has none (MG8); without any key nothing says no. Blocking.
pub fn can_read_pictures(shared: &Shared, chat: &ChatId) -> Result<bool, StoreError> {
    let (store, hub, models) = (&shared.store, &shared.chats, &shared.models);
    let model = models.of_chat(&store.chat_meta(chat)?, hub);
    let model = model.or_else(|| models.for_new_chat(store, hub));
    Ok(model.is_none_or(|model| shared.services.provider.capabilities(&model).images))
}

/// Gives the pictures of a message that left the queue to the window that took it (ST5); the caller holds the chat's write lock. Blocking.
pub fn taken_back(shared: &Shared, conn: u64, chat: &ChatId, pictures: &[ChatPicture]) {
    let hub = &shared.chats;
    if pictures.is_empty() {
        return;
    }
    if let Err(error) = hub.pictures.load(&shared.store, chat, pictures) {
        tracing::warn!(%chat, %error, "the pictures of a message that was taken back can't be sent again");
        return;
    }
    let mut chats = hub.pictures.lock();
    let is_open = hub.is_open(conn);
    if is_open {
        let of_chat = chats.entry(chat.clone()).or_default();
        for picture in pictures {
            let draft = Draft {
                picture: picture.clone(),
                window: conn,
                is_claimed: false,
            };
            of_chat.drafts.insert(picture.id.clone(), draft);
        }
    }
    drop(chats);
    if !is_open {
        for picture in pictures {
            remove_unsent(&shared.store, chat, picture);
        }
    }
}

/// `chat.deletePicture` (ST8): the event, then the file.
async fn delete(
    shared: Arc<Shared>,
    params: ChatPictureParams,
) -> Result<ChatPictureDone, ChatError> {
    let chat = chat_of(&shared, &params.chat_id).await?;
    let (own, target) = (Arc::clone(&shared), chat.clone());
    let picture = blocking(move || store_delete(&own, &target, &params.picture_id)).await??;
    if !remove_file(&shared, &chat, &picture).await {
        tokio::spawn(keep_removing(shared, chat, picture));
    }
    Ok(ChatPictureDone {})
}

/// Blocking.
fn store_delete(shared: &Shared, chat: &ChatId, id: &str) -> Result<ChatPicture, ChatError> {
    let (store, hub) = (&shared.store, &shared.chats);
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut queued, returned) = hub.queued_pictures(chat);
    queued.extend(returned);
    hub.pictures.load(store, chat, &queued)?;
    let chats = hub.pictures.lock();
    let sent = chats.get(chat).and_then(|of_chat| of_chat.sent(id));
    let picture = sent.cloned();
    drop(chats);
    let picture = picture.ok_or(refused(InvalidParamsReason::UnknownPicture))?;
    let event = ChatEvent::PictureDeleted {
        id: picture.id.clone(),
        number: picture.number,
    };
    let stored = store.append_message_quiet(chat, &records::record_body(&event, Map::new()))?;
    hub.publish_event(chat, &stored, &event);
    if let Some(of_chat) = hub.pictures.lock().get_mut(chat) {
        of_chat.held.push(picture.clone());
    }
    Ok(picture)
}

/// Tries once to delete a deleted picture's file, and tells the windows when it is gone.
async fn remove_file(shared: &Arc<Shared>, chat: &ChatId, picture: &ChatPicture) -> bool {
    let (own, target, doomed) = (Arc::clone(shared), chat.clone(), picture.clone());
    let removed = blocking(move || own.store.remove_picture(&target, &doomed)).await;
    if let Ok(Err(error)) = &removed {
        tracing::info!(%chat, %error, "a deleted picture's file is still held");
    }
    let is_gone = matches!(removed, Ok(Ok(())));
    if is_gone {
        if let Some(of_chat) = shared.chats.pictures.lock().get_mut(chat) {
            of_chat.held.retain(|held| held.id != picture.id);
        }
        let id = picture.id.clone();
        let event = ChatEvent::PictureFileGone { id };
        shared.chats.publish_unstored(chat, &event);
    }
    is_gone
}

/// Tries a held file again until it is gone, or its chat is (ST8).
async fn keep_removing(shared: Arc<Shared>, chat: ChatId, picture: ChatPicture) {
    let mut stopping = shared.shutdown.subscribe();
    for tried in 0_usize.. {
        tokio::select! {
            () = tokio::time::sleep(RETRIES[tried.min(RETRIES.len() - 1)]) => {}
            _ = stopping.wait_for(|stop| *stop) => return,
        }
        if !shared.chats.pictures.held(&chat).contains(&picture.id)
            || remove_file(&shared, &chat, &picture).await
        {
            return;
        }
    }
}

/// Goes on deleting the files an earlier daemon couldn't (ST8).
pub fn finish_deletes(shared: &Arc<Shared>) {
    let chats = shared.chats.pictures.lock();
    for (chat, of_chat) in chats.iter() {
        for picture in &of_chat.held {
            tokio::spawn(keep_removing(
                Arc::clone(shared),
                chat.clone(),
                picture.clone(),
            ));
        }
    }
}

/// `chat.picture` (WA2): one that was sent or waits in the queue, or this window's own.
async fn read(
    shared: Arc<Shared>,
    conn: u64,
    params: ChatPictureParams,
) -> Result<ChatPictureResult, ChatError> {
    let chat = chat_of(&shared, &params.chat_id).await?;
    let found = blocking(move || {
        let picture = find(&shared, conn, &chat, &params.picture_id)?;
        let bytes = shared.store.read_picture(&chat, &picture);
        let bytes = bytes.ok_or(refused(InvalidParamsReason::PictureUnreadable))?;
        Ok(ChatPictureResult {
            kind: picture.kind,
            data: STANDARD.encode(bytes),
        })
    });
    found.await?
}

/// Blocking.
fn find(shared: &Shared, conn: u64, chat: &ChatId, id: &str) -> Result<ChatPicture, ChatError> {
    let hub = &shared.chats;
    let lock = hub.write_lock(chat);
    let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut queued, returned) = hub.queued_pictures(chat);
    queued.extend(returned);
    hub.pictures.load(&shared.store, chat, &queued)?;
    let chats = hub.pictures.lock();
    let of_chat = chats.get(chat);
    let draft = of_chat.and_then(|of_chat| of_chat.drafts.get(id));
    let draft = draft.filter(|draft| draft.window == conn);
    let found = of_chat
        .and_then(|of_chat| of_chat.sent(id))
        .or_else(|| queued.iter().find(|picture| picture.id == id))
        .or_else(|| draft.map(|draft| &draft.picture))
        .cloned();
    drop(chats);
    found.ok_or(refused(InvalidParamsReason::UnknownPicture))
}
