//! The svapna daemon binary (P1.1). It runs in the background with no
//! console or window (L4, K23), serves clients on its named pipe (S1 to S4),
//! and runs until `daemon.shutdown` (L2, L3). The daemon itself lives in the
//! library (`svapna_daemon_lib`); this file prepares svapna home, opens the
//! diagnostics log and starts it with the production services.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use svapna_daemon_lib::{EXIT_STARTUP_FAILED, Services, log, prepare_home, run};
use svapna_ipc::home::{current_home, log_path};

fn main() -> ExitCode {
    let Ok(home) = current_home() else {
        return ExitCode::from(EXIT_STARTUP_FAILED);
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
        Ok(services) => services,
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
