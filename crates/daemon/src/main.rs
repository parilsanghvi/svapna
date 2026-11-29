//! The svapna daemon (P1.1). It runs in the background with no console or
//! window (L4, K23), serves clients on its named pipe (S1 to S4), and runs
//! until `daemon.shutdown` (L2, L3).
//!
//! Start-up order: resolve svapna home and create its folders (K15), open the
//! diagnostics log (L5), create the pipe as first instance (S3), and only
//! then write a fresh token (H2). A daemon that fails S3 logs the reason and
//! exits non-zero without touching the token file. Then the store is
//! opened (P1.2): stale temp files and expired task records of deleted
//! chats are cleaned up (S21, S38, S41), `config.toml` is read (C1), and git
//! is located for project identity (S27).
//!
//! `SVAPNA_HOME` must be an absolute path; otherwise the daemon logs the
//! refusal in the default home's diagnostics log and exits non-zero (P1.2
//! S42). The resolved home is logged at every start.
#![windows_subsystem = "windows"]

mod conn;
mod log;
mod token;

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use svapna_ipc::home::{
    current_home, daemon_dir, default_home, log_path, logs_dir, pipe_name_for_home,
};
use svapna_ipc::server::PipeListener;
use svapna_protocol::{BuildVersion, ConfigWarningParams};
use svapna_store::{ConfigWarning, GitLocatorInputs, ProjectResolver, Store, locate_git};
use svapna_winsys::pipe::is_name_in_use;
use tokio::sync::watch;
use tokio::task::JoinSet;

/// Exit code for a failed start-up before the pipe exists.
const EXIT_STARTUP_FAILED: u8 = 1;

/// Exit code when another process already holds the pipe name (S3, L1).
const EXIT_PIPE_IN_USE: u8 = 2;

/// How long shutdown waits for connections to close (L3: exit within 5 s).
const CLOSE_WAIT: Duration = Duration::from_secs(3);

fn main() -> ExitCode {
    let home = match current_home() {
        Ok(home) => home,
        Err(e) => {
            if e.kind() == std::io::ErrorKind::InvalidInput {
                log_invalid_home();
            }
            return ExitCode::from(EXIT_STARTUP_FAILED);
        }
    };
    for dir in [home.clone(), daemon_dir(&home), logs_dir(&home)] {
        if std::fs::create_dir_all(&dir).is_err() {
            return ExitCode::from(EXIT_STARTUP_FAILED);
        }
    }
    if log::init(&log_path(&home)).is_err() {
        return ExitCode::from(EXIT_STARTUP_FAILED);
    }
    std::panic::set_hook(Box::new(|info| {
        // The location only: a panic payload could hold anything (N2).
        let location = info.location().map(ToString::to_string);
        tracing::error!(location, "daemon panicked");
    }));
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            tracing::error!(error = %e, "the async runtime could not start");
            return ExitCode::from(EXIT_STARTUP_FAILED);
        }
    };
    runtime.block_on(run(&home))
}

/// S42: a relative `SVAPNA_HOME` is refused, with a line in the default
/// home's diagnostics log.
fn log_invalid_home() {
    let Ok(default) = default_home() else {
        return;
    };
    if std::fs::create_dir_all(logs_dir(&default)).is_ok() && log::init(&log_path(&default)).is_ok()
    {
        let value =
            std::env::var_os(svapna_ipc::home::HOME_ENV).map(|v| v.to_string_lossy().into_owned());
        tracing::error!(
            reason = "SVAPNA_HOME is not an absolute path",
            svapna_home = value,
            "daemon not started"
        );
    }
}

/// The config warnings as sent to clients after the handshake (C3, S14).
fn config_warning_params(warnings: &[ConfigWarning]) -> Option<ConfigWarningParams> {
    if warnings.is_empty() {
        return None;
    }
    Some(ConfigWarningParams {
        keys: warnings
            .iter()
            .filter_map(ConfigWarning::key)
            .map(str::to_owned)
            .collect(),
        unreadable: warnings.contains(&ConfigWarning::Unreadable),
    })
}

async fn run(home: &Path) -> ExitCode {
    let version = BuildVersion {
        semver: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: env!("SVAPNA_BUILD_ID").to_owned(),
    };
    let pipe = match pipe_name_for_home(home) {
        Ok(pipe) => pipe,
        Err(e) => {
            tracing::error!(reason = "the pipe name could not be computed", error = %e, "daemon not started");
            return ExitCode::from(EXIT_STARTUP_FAILED);
        }
    };

    // S3: first instance, or exit without touching the token file.
    let mut listener = match PipeListener::bind_first(&pipe) {
        Ok(listener) => listener,
        Err(e) if is_name_in_use(&e) => {
            tracing::error!(
                reason = "another process already holds the pipe name",
                pipe = pipe.as_str(),
                "daemon not started"
            );
            return ExitCode::from(EXIT_PIPE_IN_USE);
        }
        Err(e) => {
            tracing::error!(reason = "the pipe could not be created", pipe = pipe.as_str(), error = %e, "daemon not started");
            return ExitCode::from(EXIT_STARTUP_FAILED);
        }
    };

    // H2: only after the pipe exists.
    let token = match token::generate() {
        Ok(token) => token,
        Err(e) => {
            tracing::error!(error = %e, "the token could not be generated");
            return ExitCode::from(EXIT_STARTUP_FAILED);
        }
    };
    if let Err(e) = token::write(home, &token) {
        tracing::error!(error = %e, "the token file could not be written");
        return ExitCode::from(EXIT_STARTUP_FAILED);
    }

    // P1.2: the store, its start-up cleanup, config and git.
    let store = Arc::new(Store::open(home));
    let stale = store.clean_stale_temp_files();
    let expired = store.purge_expired_deleted_chats();
    let config = store.load_config();
    let git = locate_git(&GitLocatorInputs::from_system());

    tracing::info!(
        pid = std::process::id(),
        semver = version.semver.as_str(),
        build_id = version.build_id.as_str(),
        pipe = pipe.as_str(),
        home = %home.display(),
        git = git.as_ref().map(|g| g.display().to_string()),
        stale_temp_files = stale,
        expired_deleted_chats = expired,
        "daemon started"
    );

    let (shutdown, mut stopping) = watch::channel(false);
    let shared = Arc::new(conn::Shared {
        token,
        version,
        shutdown,
        home: home.to_path_buf(),
        config_warning: config_warning_params(&config.warnings),
        resolver: Arc::new(ProjectResolver::new(Arc::clone(&store), git)),
    });
    let mut connections = JoinSet::new();
    let mut next_conn: u64 = 1;
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok(accepted) => {
                    let conn = next_conn;
                    next_conn += 1;
                    tracing::info!(conn, pid = accepted.client_pid, "connection accepted");
                    connections.spawn(conn::serve(Arc::clone(&shared), accepted.pipe, conn, accepted.client_pid));
                }
                Err(e) => {
                    tracing::warn!(error = %e, "a connection could not be accepted");
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            },
            _ = stopping.changed() => break,
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }

    // L3: stop accepting, close every connection, delete the token, exit 0.
    drop(listener);
    let _ = tokio::time::timeout(CLOSE_WAIT, async {
        while connections.join_next().await.is_some() {}
    })
    .await;
    connections.abort_all();
    token::remove(home);
    tracing::info!("daemon stopped");
    ExitCode::SUCCESS
}
