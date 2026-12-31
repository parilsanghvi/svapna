//! The svapna daemon binary (P1.1): windowless (L4, K23); a relative `SVAPNA_HOME` is refused (P1.2 S42).
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use svapna_daemon_lib::{DreamSeams, EXIT_STARTUP_FAILED, Services, log, prepare_home, run};
use svapna_ipc::home::{current_home, default_home, log_path, logs_dir};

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
    if prepare_home(&home).is_err() {
        return ExitCode::from(EXIT_STARTUP_FAILED);
    }
    if log::init(&log_path(&home)).is_err() {
        return ExitCode::from(EXIT_STARTUP_FAILED);
    }
    std::panic::set_hook(Box::new(|info| {
        // The location only: a panic payload could hold anything (N2).
        let location = info.location().map(ToString::to_string);
        tracing::error!(location, "daemon panicked");
    }));
    let services = match Services::production(&home) {
        Ok(services) => Services {
            dreams: DreamSeams::from_environment(|name| std::env::var_os(name)),
            ..services
        },
        Err(e) => {
            tracing::error!(error = %e, "the provider services could not start");
            return ExitCode::from(EXIT_STARTUP_FAILED);
        }
    };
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
    runtime.block_on(run(&home, services))
}

/// S42: a relative `SVAPNA_HOME` is refused, with a line in the default home's diagnostics log.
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
