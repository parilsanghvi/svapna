//! Prints what the ledger of a svapna home says about whether dreaming helps (V2.5 D8 SH1); it writes nothing.

use std::io::{self, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use svapna_dream::helping::Records;
use svapna_store::SystemClock;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let (Some(home), None) = (args.next(), args.next()) else {
        let _ = writeln!(io::stderr(), "usage: report <svapna home>");
        return ExitCode::FAILURE;
    };
    let printed = match Records::read(PathBuf::from(home), &SystemClock) {
        Ok(records) => io::stdout().write_all(records.report().as_bytes()),
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error}");
            return ExitCode::FAILURE;
        }
    };
    match printed {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
