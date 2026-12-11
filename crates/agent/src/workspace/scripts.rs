//! Harness git for Auto's script checks: the filtered and raw blob ids of held bytes, and the baseline's blob at a path (A3 S3, S4, S6).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use svapna_store::{ChatId, Store};

use super::fsops::TempFile;
use super::git::{At, Call, Git, READ_TIMEOUT};
use super::guard::{check_git_dir, restore_owned};
use super::{WorkspaceEnv, clone_root};
use crate::auto::IoCounts;
use crate::auto::scripts::Hasher;

/// Harness git in one chat's clone, for the script checks (A3 S3).
pub struct ScriptGit {
    git: Git,
    root: PathBuf,
    tmp: PathBuf,
    baseline: Option<String>,
    config: Option<svapna_store::CloneConfig>,
    exclude: String,
    io: Option<Arc<IoCounts>>,
}

impl std::fmt::Debug for ScriptGit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScriptGit")
            .field("root", &self.root)
            .field("baseline", &self.baseline)
            .finish_non_exhaustive()
    }
}

impl ScriptGit {
    /// The chat's clone, when it has one that is ready; `None` otherwise.
    #[must_use]
    pub fn open(
        env: &WorkspaceEnv,
        store: &Store,
        chat: &ChatId,
        io: Option<Arc<IoCounts>>,
    ) -> Option<Self> {
        let record = store.read_workspace(chat).ok()??;
        let root = clone_root(&record)?.to_path_buf();
        Some(Self {
            git: env.runner()?,
            root,
            tmp: env.tmp(),
            baseline: record.baseline_commit.clone(),
            config: record.clone_config.clone(),
            exclude: record.exclude.clone().unwrap_or_default(),
            io,
        })
    }

    /// G4 and G5 before each call, so `.git/info/attributes` can't outrank `--attr-source` (A3 S3, K1).
    fn guarded(&self) -> bool {
        if check_git_dir(&self.root).is_err() {
            return false;
        }
        match &self.config {
            Some(config) => restore_owned(&self.root, config, &self.exclude).is_ok(),
            None => false,
        }
    }

    fn run(&self, call: Call<'_>) -> Option<Vec<u8>> {
        if !self.guarded() {
            return None;
        }
        if let Some(io) = &self.io {
            io.git.fetch_add(1, Ordering::Relaxed);
        }
        let at = At::Clone {
            root: &self.root,
            index: None,
        };
        let out = self.git.run(at, call.timeout(READ_TIMEOUT)).ok()?;
        out.ok.then_some(out.stdout)
    }

    fn line(bytes: &[u8]) -> Option<String> {
        let text = String::from_utf8_lossy(bytes).trim().to_owned();
        (!text.is_empty() && text.bytes().all(|b| b.is_ascii_hexdigit())).then_some(text)
    }

    fn hash(&self, args: &[String], bytes: &[u8]) -> Option<String> {
        let input = TempFile::new(&self.tmp, bytes).ok()?;
        Self::line(&self.run(Call::new(args).stdin(input.path()))?)
    }
}

impl Hasher for ScriptGit {
    fn filtered(&self, rel: &str, bytes: &[u8]) -> Option<String> {
        let mut args = Vec::new();
        if let Some(base) = &self.baseline {
            args.push(format!("--attr-source={base}"));
        }
        args.extend([
            "hash-object".to_owned(),
            format!("--path={rel}"),
            "--stdin".to_owned(),
        ]);
        self.hash(&args, bytes)
    }

    fn raw(&self, bytes: &[u8]) -> Option<String> {
        self.hash(
            &[
                "hash-object".to_owned(),
                "--no-filters".to_owned(),
                "--stdin".to_owned(),
            ],
            bytes,
        )
    }

    fn baseline(&self, rel: &str) -> Option<String> {
        let base = self.baseline.as_deref()?;
        let spec = format!("{base}:{rel}");
        Self::line(&self.run(Call::new([
            "rev-parse",
            "--verify",
            "--quiet",
            spec.as_str(),
        ]))?)
    }

    fn blob_text(&self, blob: &str) -> Option<Vec<u8>> {
        self.run(Call::new(["cat-file", "blob", blob]))
    }
}
