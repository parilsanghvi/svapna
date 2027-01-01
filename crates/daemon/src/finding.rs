//! `chat.find`, `chat.search`, `chat.stopSearch` and `chat.files` (b2 FC7, SE, AT): they only read, off the main threads, and nothing of a question or its answer is logged.

mod files;
mod text;

pub use files::place_of;

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use svapna_agent::tools::outside_line::{Facts, line_of, result_of};
use svapna_agent::tools::outside_tools::{CALL_TOOL, FIND_TOOL};
use svapna_protocol::{
    ChatFilesParams, ChatFindParams, ChatFindResult, ChatKind, ChatSearchParams, ChatSearchResult,
    ChatStopSearchResult, FoundChat, FoundLine, FoundResult, InvalidParamsReason, OutsideHow,
    method,
};
use svapna_store::{ChatId, StoreError, USER_MESSAGE_TYPE};

use crate::chats::{ChatError, blocking, known, params_as};
use crate::conn::Shared;
use crate::outbox::Outbox;

const MOST_QUERY: usize = 200;
const MOST_WORDS: usize = 10;
/// The most tool results `chat.find` answers with (FC7).
const MOST_RESULTS: usize = 1_000;
const MOST_CHATS: usize = 50;
const MOST_LINES: usize = 3;

/// What a reading just did or is about to do (test-only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindingStep<'a> {
    /// `chat.find` is about to read this record of the chat.
    Record(&'a ChatId, u64),
    /// `chat.search` has read the chat.
    Searched(&'a ChatId),
    /// The chat's files are about to be listed.
    Listing(&'a ChatId),
}

/// Called at each step, on the thread that reads.
pub type FindingHook = Arc<dyn Fn(&FindingStep<'_>) + Send + Sync>;

/// What every connection's questions share.
#[derive(Default)]
pub struct FindingHub {
    hook: OnceLock<FindingHook>,
    pub listings: files::Listings,
}

impl fmt::Debug for FindingHub {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FindingHub").finish_non_exhaustive()
    }
}

impl FindingHub {
    /// Only the first hook set counts.
    #[cfg(feature = "test-support")]
    pub fn set_hook(&self, hook: FindingHook) {
        let _ = self.hook.set(hook);
    }

    fn step(&self, step: &FindingStep<'_>) {
        if let Some(hook) = self.hook.get() {
            hook(step);
        }
    }
}

/// How a reading ended before its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    Superseded,
    Stopped,
    Gone,
}

/// One reading, which the window that asked can end.
struct Reading {
    ended: AtomicU8,
    outbox: Arc<Outbox>,
}

impl Reading {
    const GOING: u8 = 0;
    const SUPERSEDED: u8 = 1;
    const STOPPED: u8 = 2;

    /// Ends it; the first end counts.
    fn end(&self, how: u8) {
        let _ = self
            .ended
            .compare_exchange(Self::GOING, how, Ordering::SeqCst, Ordering::SeqCst);
    }

    fn ended(&self) -> Option<Ended> {
        match self.ended.load(Ordering::SeqCst) {
            Self::SUPERSEDED => Some(Ended::Superseded),
            Self::STOPPED => Some(Ended::Stopped),
            _ if self.outbox.is_closed() => Some(Ended::Gone),
            _ => None,
        }
    }
}

/// The readings of one connection: at most one of each kind goes on.
#[derive(Default)]
pub struct Readings {
    find: Option<Arc<Reading>>,
    search: Option<Arc<Reading>>,
}

fn begin(slot: &mut Option<Arc<Reading>>, outbox: &Arc<Outbox>) -> Arc<Reading> {
    let reading = Arc::new(Reading {
        ended: AtomicU8::new(Reading::GOING),
        outbox: Arc::clone(outbox),
    });
    if let Some(before) = slot.replace(Arc::clone(&reading)) {
        before.end(Reading::SUPERSEDED);
    }
    reading
}

/// An answer being worked out beside the connection's loop.
pub type Running = Pin<Box<dyn Future<Output = Result<Value, ChatError>> + Send>>;

/// Starts one of the methods here; `None` for any other.
pub fn start(
    shared: &Arc<Shared>,
    readings: &mut Readings,
    outbox: &Arc<Outbox>,
    name: &str,
    params: Option<&Value>,
) -> Option<(&'static str, Running)> {
    let shared = Arc::clone(shared);
    let (name, running) = match name {
        method::CHAT_FIND => (
            method::CHAT_FIND,
            find_params(params).map(|(chat, query)| {
                let reading = begin(&mut readings.find, outbox);
                answered(find(shared, reading, chat, query))
            }),
        ),
        method::CHAT_SEARCH => (
            method::CHAT_SEARCH,
            search_params(params).map(|words| {
                let reading = begin(&mut readings.search, outbox);
                answered(search(shared, reading, words))
            }),
        ),
        method::CHAT_STOP_SEARCH => {
            if let Some(reading) = readings.search.take() {
                reading.end(Reading::STOPPED);
            }
            let done = answered(async { Ok(ChatStopSearchResult {}) });
            (method::CHAT_STOP_SEARCH, Ok(done))
        }
        method::CHAT_FILES => (
            method::CHAT_FILES,
            files_params(params).map(|(chat, query)| answered(list_files(shared, chat, query))),
        ),
        _ => return None,
    };
    let running = running.unwrap_or_else(|e| Box::pin(async { Err(e) }));
    Some((name, running))
}

pub fn answered<T: Serialize>(
    run: impl Future<Output = Result<T, ChatError>> + Send + 'static,
) -> Running {
    Box::pin(async {
        let result = run.await?;
        serde_json::to_value(result).map_err(|_| ChatError::Internal)
    })
}

fn invalid_query() -> ChatError {
    ChatError::Reason(InvalidParamsReason::InvalidQuery)
}

fn chat_of(id: &str) -> Result<ChatId, ChatError> {
    ChatId::parse(id).map_err(|_| ChatError::InvalidParams)
}

fn find_params(params: Option<&Value>) -> Result<(ChatId, String), ChatError> {
    let p: ChatFindParams = params_as(params)?;
    let chat = chat_of(&p.chat_id)?;
    if p.query.is_empty() || p.query.chars().count() > MOST_QUERY {
        return Err(invalid_query());
    }
    Ok((chat, text::folded(&p.query)))
}

fn search_params(params: Option<&Value>) -> Result<Vec<String>, ChatError> {
    let p: ChatSearchParams = params_as(params)?;
    if p.query.chars().count() > MOST_QUERY {
        return Err(invalid_query());
    }
    text::words(&p.query, MOST_WORDS).ok_or_else(invalid_query)
}

fn files_params(params: Option<&Value>) -> Result<(ChatId, String), ChatError> {
    let p: ChatFilesParams = params_as(params)?;
    let chat = chat_of(&p.chat_id)?;
    if p.query.chars().count() > MOST_QUERY {
        return Err(invalid_query());
    }
    Ok((chat, p.query))
}

/// Refuses a chat that isn't there or is being deleted.
async fn check_chat(shared: &Arc<Shared>, chat: &ChatId) -> Result<(), ChatError> {
    known(shared, chat).await?;
    let (store, id) = (Arc::clone(&shared.store), chat.clone());
    if blocking(move || store.is_being_deleted(&id)).await? {
        return Err(ChatError::Reason(InvalidParamsReason::UnknownChat));
    }
    Ok(())
}

async fn list_files(
    shared: Arc<Shared>,
    chat: ChatId,
    query: String,
) -> Result<svapna_protocol::ChatFilesResult, ChatError> {
    check_chat(&shared, &chat).await?;
    files::run(shared, chat, query).await
}

async fn find(
    shared: Arc<Shared>,
    reading: Arc<Reading>,
    chat: ChatId,
    query: String,
) -> Result<ChatFindResult, ChatError> {
    check_chat(&shared, &chat).await?;
    blocking(move || find_in(&shared, &reading, &chat, &query)).await?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToolResultRecord {
    #[serde(default)]
    call_id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    model_copy: Value,
    #[serde(default)]
    outside: Option<Facts>,
}

/// The uses of outside tools met in the chat, by call id: the result's place, and whether its line says the answer was empty.
type Uses = HashMap<String, (u64, bool)>;

/// Whether an outside tool was used, not only looked up or read on, which shows what the agent got.
const fn is_use(how: OutsideHow) -> bool {
    !matches!(
        how,
        OutsideHow::Lookup | OutsideHow::Search | OutsideHow::Read
    )
}

/// The texts of a use that its opened line shows, the same ones as the window's `resultTexts`.
fn use_texts(record: Facts, call: &str, is_empty: bool) -> Vec<String> {
    let result = result_of(&[record], call, true);
    let texts = [
        result.fault,
        result.server_text,
        result
            .input
            .and_then(|input| serde_json::to_string_pretty(&plain_numbers(input)).ok()),
        result.kept.filter(|_| !is_empty),
    ];
    texts.into_iter().flatten().collect()
}

/// The window writes 5.0 as 5.
fn plain_numbers(value: Value) -> Value {
    match value {
        Value::Number(ref number) => match number.to_string().strip_suffix(".0") {
            Some(whole) => whole.parse::<i64>().map_or(value, Value::from),
            None => value,
        },
        Value::Array(list) => list.into_iter().map(plain_numbers).collect(),
        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, value)| (name, plain_numbers(value)))
            .collect(),
        other => other,
    }
}

/// How often the words of an outside tool hold `query`, drawn as others' words are.
fn count_theirs(theirs: &str, query: &str) -> u64 {
    text::count(&text::shown(&svapna_mcp::with_codes(theirs)), query)
}

/// The finds in the uses of outside tools, from the log: how a call ended, or else the note that it began.
fn find_in_uses(
    shared: &Shared,
    reading: &Reading,
    chat: &ChatId,
    query: &str,
    uses: &Uses,
) -> Result<Vec<FoundResult>, StoreError> {
    let mut counts: HashMap<u64, (bool, u64)> = HashMap::new();
    if !uses.is_empty() {
        shared.store.scan_log(chat, |record| {
            if reading.ended().is_some() {
                return ControlFlow::Break(());
            }
            std::thread::yield_now();
            let text = |key: &str| record.get(key).and_then(Value::as_str);
            let has_ended = match text("type") {
                Some("toolCall") => true,
                Some("started") => false,
                _ => return ControlFlow::Continue(()),
            };
            let Some((call, &(seq, is_empty))) =
                text("callId").and_then(|call| uses.get_key_value(call))
            else {
                return ControlFlow::Continue(());
            };
            if has_ended || !counts.get(&seq).is_some_and(|(ended, _)| *ended) {
                let texts = use_texts(record, call, is_empty);
                let count = texts.iter().map(|one| count_theirs(one, query)).sum();
                counts.insert(seq, (has_ended, count));
            }
            ControlFlow::Continue(())
        })?;
    }
    let found = counts.into_iter().filter(|(_, (_, count))| *count > 0);
    Ok(found
        .map(|(seq, (_, count))| FoundResult { seq, count })
        .collect())
}

/// A tool result's text as the window shows it.
fn result_text(copy: &Value) -> String {
    let field = |name| copy.get(name).and_then(Value::as_str);
    field("output").or_else(|| field("message")).map_or_else(
        || serde_json::to_string_pretty(copy).unwrap_or_default(),
        str::to_owned,
    )
}

fn find_in(
    shared: &Shared,
    reading: &Reading,
    chat: &ChatId,
    query: &str,
) -> Result<ChatFindResult, ChatError> {
    let mut hits = VecDeque::new();
    let mut uses = Uses::new();
    let mut cut = false;
    shared.store.scan_message_lines(chat, |head, line| {
        shared.finding.step(&FindingStep::Record(chat, head.seq));
        if reading.ended().is_some() {
            return ControlFlow::Break(());
        }
        if head.kind == "toolResult"
            && let Ok(record) = serde_json::from_slice::<ToolResultRecord>(line)
        {
            match record.outside.as_ref().map(line_of) {
                Some(line) if is_use(line.how) => {
                    uses.insert(record.call_id, (head.seq, line.is_empty));
                }
                _ => {
                    let result = result_text(&record.model_copy);
                    let count = if matches!(record.name.as_str(), FIND_TOOL | CALL_TOOL) {
                        count_theirs(&result, query)
                    } else {
                        text::count(&text::shown(&result), query)
                    };
                    if count > 0 {
                        hits.push_back(FoundResult {
                            seq: head.seq,
                            count,
                        });
                    }
                }
            }
            if hits.len() > MOST_RESULTS {
                hits.pop_front();
                cut = true;
            }
        }
        std::thread::yield_now();
        ControlFlow::Continue(())
    })?;
    let mut hits = Vec::from(hits);
    hits.extend(find_in_uses(shared, reading, chat, query, &uses)?);
    hits.sort_unstable_by_key(|hit| hit.seq);
    if hits.len() > MOST_RESULTS {
        hits.drain(..hits.len() - MOST_RESULTS);
        cut = true;
    }
    match reading.ended() {
        Some(Ended::Superseded) => Err(ChatError::Reason(InvalidParamsReason::Superseded)),
        Some(_) => Err(ChatError::Internal),
        None => Ok(ChatFindResult { hits, cut }),
    }
}

async fn search(
    shared: Arc<Shared>,
    reading: Arc<Reading>,
    words: Vec<String>,
) -> Result<ChatSearchResult, ChatError> {
    blocking(move || search_in(&shared, &reading, &words)).await?
}

#[derive(Deserialize)]
struct Span {
    text: String,
}

#[derive(Deserialize)]
struct UserRecord {
    spans: Vec<Span>,
}

#[derive(Deserialize)]
struct PartRecord {
    #[serde(default)]
    text: Option<String>,
}

#[derive(Deserialize)]
struct FinishRecord {
    name: String,
    #[serde(default)]
    args: FinishArgs,
}

#[derive(Default, Deserialize)]
struct FinishArgs {
    #[serde(default)]
    summary: Value,
}

/// The searched text of a record: a user's message, an answer, a plan or a finish summary (SE2).
fn message_text(kind: &str, line: &[u8]) -> Option<String> {
    match kind {
        USER_MESSAGE_TYPE => {
            let record: UserRecord = serde_json::from_slice(line).ok()?;
            Some(record.spans.into_iter().map(|span| span.text).collect())
        }
        "partEnd" | "planProposed" => serde_json::from_slice::<PartRecord>(line).ok()?.text,
        "toolCall" => {
            let record: FinishRecord = serde_json::from_slice(line).ok()?;
            let summary = record.args.summary.as_str().map(str::to_owned);
            summary.filter(|_| record.name == svapna_agent::tools::FINISH_TASK)
        }
        _ => None,
    }
}

/// A chat with its title.
type Titled = (ChatId, Option<String>);

/// The chats to search, the newest activity first; and how many can't be read.
fn chats_to_search(shared: &Shared) -> Result<(Vec<Titled>, u32), StoreError> {
    let mut chats = Vec::new();
    let mut unread = 0;
    for id in shared.store.list_chats()? {
        if shared.chats.is_creating(&id) || shared.store.is_being_deleted(&id) {
            continue;
        }
        match shared.store.chat_meta(&id) {
            Ok(meta) if meta.kind == ChatKind::Onboarding => {}
            Ok(meta) => {
                let title = meta.shown_title().map(str::to_owned);
                let active = meta.last_activity_at.unwrap_or(meta.created_at);
                chats.push((active, id, title));
            }
            Err(StoreError::ChatNotFound(_)) => {}
            Err(_) => unread += 1,
        }
    }
    chats.sort_unstable_by(|(a, a_id, _), (b, b_id, _)| (b, b_id).cmp(&(a, a_id)));
    let chats = chats
        .into_iter()
        .map(|(_, id, title)| (id, title))
        .collect();
    Ok((chats, unread))
}

/// The chat's messages with the words; `None` when neither they nor the title have them.
fn search_chat(
    shared: &Shared,
    reading: &Reading,
    chat: &ChatId,
    title: Option<&str>,
    words: &[String],
) -> Result<Option<FoundChat>, StoreError> {
    let mut hits = Vec::new();
    let mut more = false;
    shared.store.scan_message_lines(chat, |head, line| {
        if reading.ended().is_some() {
            return ControlFlow::Break(());
        }
        std::thread::yield_now();
        let Some(message) = message_text(&head.kind, line).filter(|m| text::holds_all(m, words))
        else {
            return ControlFlow::Continue(());
        };
        if hits.len() == MOST_LINES {
            more = true;
            return ControlFlow::Break(());
        }
        let (line, ranges) = text::line(&message, words);
        hits.push(FoundLine {
            seq: head.seq,
            by_user: head.kind == USER_MESSAGE_TYPE,
            line,
            ranges,
        });
        ControlFlow::Continue(())
    })?;
    let in_title = title.is_some_and(|title| text::holds_all(title, words));
    Ok((in_title || !hits.is_empty()).then(|| FoundChat {
        chat_id: chat.to_string(),
        hits,
        more,
    }))
}

fn search_in(
    shared: &Shared,
    reading: &Reading,
    words: &[String],
) -> Result<ChatSearchResult, ChatError> {
    let (todo, unread) = chats_to_search(shared)?;
    let mut result = ChatSearchResult {
        chats: Vec::new(),
        cut: false,
        unread,
        stopped: false,
    };
    for (chat, title) in todo {
        if reading.ended().is_some() {
            break;
        }
        match search_chat(shared, reading, &chat, title.as_deref(), words) {
            Ok(Some(_)) if result.chats.len() == MOST_CHATS => {
                result.cut = true;
                break;
            }
            Ok(Some(found)) => result.chats.push(found),
            Ok(None) | Err(StoreError::ChatNotFound(_)) => {}
            Err(_) if shared.store.is_being_deleted(&chat) => {}
            Err(_) => result.unread += 1,
        }
        shared.finding.step(&FindingStep::Searched(&chat));
    }
    match reading.ended() {
        Some(Ended::Superseded) => Err(ChatError::Reason(InvalidParamsReason::Superseded)),
        Some(Ended::Gone) => Err(ChatError::Internal),
        Some(Ended::Stopped) => {
            result.stopped = true;
            Ok(result)
        }
        None => Ok(result),
    }
}
