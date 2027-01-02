//! The files a message can name with @ (b2 AT2, AT4 to AT6): listed once for a chat, judged by the permission engine at each question.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use svapna_agent::tools::walk::{EntryKind, walk};
use svapna_agent::tools::{Sandbox, WalkSettings};
use svapna_agent::{RulesView, permit};
use svapna_policy::{Action, Context, Decision, Engine, Mode, ReasonKind};
use svapna_protocol::{ChatFilesResult, InvalidParamsReason, RulesState};
use svapna_store::{ChatId, ProjectId};
use tokio::sync::OnceCell;

use super::FindingStep;
use super::text::{folded, is_escaped};
use crate::chats::{ChatError, blocking};
use crate::conn::Shared;
use crate::workspaces;

/// The most files one listing reads (AT5).
const MOST_FILES: usize = 50_000;
/// How long a listing stays after its last use (AT5).
const KEPT_FOR: Duration = Duration::from_secs(10);
/// The most files one answer has (AT2).
const MOST_SHOWN: usize = 8;

/// Where a chat's files are: its private copy, or the user's folder until that is there (AT6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub project: ProjectId,
    /// The folder the user picked.
    pub folder: PathBuf,
    pub root: PathBuf,
    pub start: String,
}

#[derive(Debug)]
struct File {
    path: String,
    folded: String,
    /// Where the name starts in `folded`.
    name_at: usize,
}

#[derive(Debug)]
struct Listing {
    base: PathBuf,
    files: Vec<File>,
    cut: bool,
}

#[derive(Debug)]
struct Kept {
    place: Place,
    listing: OnceCell<Arc<Listing>>,
    /// Its last answer; none while the first one is awaited.
    used: Mutex<Option<Instant>>,
}

impl Kept {
    fn used(&self) -> MutexGuard<'_, Option<Instant>> {
        self.used.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_old(&self) -> bool {
        self.used().is_some_and(|at| at.elapsed() >= KEPT_FOR)
    }
}

/// Every chat's kept listing.
#[derive(Debug)]
pub struct Listings {
    kept: Mutex<HashMap<ChatId, Arc<Kept>>>,
    most: AtomicUsize,
}

impl Default for Listings {
    fn default() -> Self {
        Self {
            kept: Mutex::default(),
            most: AtomicUsize::new(MOST_FILES),
        }
    }
}

impl Listings {
    fn lock(&self) -> MutexGuard<'_, HashMap<ChatId, Arc<Kept>>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lists at most `most` files from now on (test-only).
    #[cfg(feature = "test-support")]
    pub fn set_most(&self, most: usize) {
        self.most.store(most, Ordering::SeqCst);
    }

    fn of(&self, chat: &ChatId, place: Place) -> Arc<Kept> {
        let mut all = self.lock();
        if let Some(kept) = all.get(chat).filter(|k| k.place == place && !k.is_old()) {
            return Arc::clone(kept);
        }
        let kept = Arc::new(Kept {
            place,
            listing: OnceCell::new(),
            used: Mutex::default(),
        });
        all.insert(chat.clone(), Arc::clone(&kept));
        kept
    }

    fn drop_if(&self, chat: &ChatId, kept: &Arc<Kept>, is_due: impl Fn(&Kept) -> bool) {
        let mut all = self.lock();
        if all
            .get(chat)
            .is_some_and(|now| Arc::ptr_eq(now, kept) && is_due(now))
        {
            all.remove(chat);
        }
    }
}

pub fn place_of(shared: &Shared, chat: &ChatId) -> Result<Place, ChatError> {
    let meta = shared.store.chat_meta(chat)?;
    let folder = PathBuf::from(&meta.folder);
    let ws = workspaces::run_workspace(&shared.store, chat, &meta.project_id, &folder);
    Ok(Place {
        project: meta.project_id,
        folder,
        root: ws.root,
        start: ws.start,
    })
}

fn sandbox_of(shared: &Shared, place: &Place) -> Sandbox {
    let start = permit::start_folder(&place.root, &place.start);
    Sandbox::with_base(&place.root, &start, &shared.home)
}

/// Reads the folder as the agent's `list` does, without links, svapna's own home and names with characters that don't show.
fn list(shared: &Shared, chat: &ChatId, place: &Place) -> Result<Listing, ChatError> {
    shared.finding.step(&FindingStep::Listing(chat));
    let sandbox = sandbox_of(shared, place);
    let Some(base) = sandbox.base().map(PathBuf::from) else {
        return Err(ChatError::Reason(InvalidParamsReason::FolderNotFound));
    };
    let settings = WalkSettings {
        include_ignored: false,
        global_excludes: shared.services.global_excludes.clone(),
    };
    let most = shared.finding.listings.most.load(Ordering::SeqCst);
    let mut files = Vec::new();
    let mut read = 0;
    let mut cut = false;
    let stop = || shared.chats.is_shutting_down();
    walk(&sandbox, &base, &settings, &stop, |entry| {
        if entry.kind != EntryKind::File {
            return ControlFlow::Continue(());
        }
        if read == most {
            cut = true;
            return ControlFlow::Break(());
        }
        read += 1;
        if !sandbox.in_home(&entry.path) && !entry.rel.chars().any(is_escaped) {
            let folded = folded(&entry.rel);
            files.push(File {
                name_at: folded.rfind('/').map_or(0, |at| at + 1),
                path: entry.rel,
                folded,
            });
        }
        ControlFlow::Continue(())
    });
    Ok(Listing { base, files, cut })
}

/// AT2: names that begin with `query`, then names that hold it, then paths that hold it; `None` for no match.
fn rank(file: &File, query: &str) -> Option<u8> {
    let name = &file.folded[file.name_at..];
    if name.starts_with(query) {
        Some(0)
    } else if name.contains(query) {
        Some(1)
    } else {
        file.folded.contains(query).then_some(2)
    }
}

/// The matching files, best first: shorter paths first within a rank, then by name.
fn matching<'a>(files: &'a [File], query: &str) -> Vec<&'a File> {
    let query = folded(&query.replace('\\', "/"));
    let mut found: Vec<_> = files
        .iter()
        .filter_map(|file| {
            let rank = rank(file, &query)?;
            Some((rank, file.path.chars().count(), file))
        })
        .collect();
    found.sort_unstable_by(|(a_rank, a_len, a), (b_rank, b_len, b)| {
        (a_rank, a_len, &a.folded, &a.path).cmp(&(b_rank, b_len, &b.folded, &b.path))
    });
    found.into_iter().map(|(_, _, file)| file).collect()
}

/// Q12: whether the agent may read the file, at once or after the user's own ask rule.
fn may_read(engine: &Engine, rules: &RulesView, context: &Context, path: &Path) -> bool {
    let action = Action::Read {
        path: path.to_string_lossy().into_owned(),
    };
    let verdict = permit::judge(engine, &action, Mode::Ask, rules, context);
    match verdict.decision {
        Decision::Allow => true,
        Decision::Deny => false,
        Decision::Ask | Decision::Judge => {
            !verdict.reasons.is_empty()
                && verdict.reasons.iter().all(|reason| {
                    matches!(
                        reason.kind,
                        ReasonKind::UserAsk | ReasonKind::HardLink | ReasonKind::InsideWorkspace
                    )
                })
        }
    }
}

fn choose(shared: &Shared, place: &Place, listing: &Listing, query: &str) -> ChatFilesResult {
    let rules = shared.rules.current(&place.project);
    let mut files = Vec::new();
    if rules.state != RulesState::Unreadable {
        let engine = Engine::new();
        let profile = svapna_winsys::folders::profile_dir().unwrap_or_default();
        let shell = crate::conn::shell_of(shared);
        let context = permit::context(&place.root, &place.start, &shared.home, &profile, &shell);
        files = matching(&listing.files, query)
            .into_iter()
            .filter(|file| may_read(&engine, &rules, &context, &listing.base.join(&file.path)))
            .take(MOST_SHOWN)
            .map(|file| file.path.clone())
            .collect();
    }
    ChatFilesResult {
        files,
        cut: listing.cut,
    }
}

pub(super) async fn run(
    shared: Arc<Shared>,
    chat: ChatId,
    query: String,
) -> Result<ChatFilesResult, ChatError> {
    let place = {
        let (shared, chat) = (Arc::clone(&shared), chat.clone());
        blocking(move || place_of(&shared, &chat)).await??
    };
    let kept = shared.finding.listings.of(&chat, place.clone());
    let listed = kept
        .listing
        .get_or_try_init(|| {
            let (shared, chat, place) = (Arc::clone(&shared), chat.clone(), place.clone());
            async move {
                blocking(move || list(&shared, &chat, &place))
                    .await?
                    .map(Arc::new)
            }
        })
        .await;
    let listing = match listed {
        Ok(listing) => Arc::clone(listing),
        Err(e) => {
            shared.finding.listings.drop_if(&chat, &kept, |_| true);
            return Err(e);
        }
    };
    *kept.used() = Some(Instant::now());
    tokio::spawn({
        let shared = Arc::clone(&shared);
        async move {
            tokio::time::sleep(KEPT_FOR).await;
            shared.finding.listings.drop_if(&chat, &kept, Kept::is_old);
        }
    });
    blocking(move || choose(&shared, &place, &listing, &query)).await
}
