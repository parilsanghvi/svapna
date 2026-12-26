//! `dream.report`: whether dreams help, as numbers (V2.5 D8 SH3).

use std::path::PathBuf;

use svapna_protocol::{
    DreamCompared, DreamDrops, DreamNoRate, DreamPart, DreamReportResult, DreamShare, DreamWindow,
};
use svapna_store::Clock;

use super::number;
use crate::DreamError;
use crate::helping::{Compared, Records, Share, Table};

/// Works it out from the ledger on disk, so that it waits for no dream.
/// # Errors
/// `Unavailable` or `Io`.
pub fn report(home: PathBuf, clock: &dyn Clock) -> Result<DreamReportResult, DreamError> {
    let Table {
        windows,
        compared,
        cut,
        filling,
        drops,
    } = Records::read(home, clock)?.table();
    let windows = windows.into_iter().map(|window| DreamWindow {
        run: window.run,
        at: window.at,
        project_id: window.project.to_string(),
        passed_first: compared_out(window.passed_first),
        not_corrected: compared_out(window.not_corrected),
    });
    Ok(DreamReportResult {
        windows: windows.collect(),
        compared: number(compared),
        cut: number(cut),
        filling: number(filling),
        drops: drops.map(|(after_dream, quiet_days)| DreamDrops {
            after_dream: part(after_dream),
            quiet_days: part(quiet_days),
        }),
    })
}

fn compared_out(compared: Compared) -> DreamCompared {
    match compared {
        Compared::Rates { before, after } => DreamCompared::Rates {
            before: share(before),
            after: share(after),
        },
        Compared::TooFew => DreamCompared::Nothing {
            none: DreamNoRate::TooFew,
        },
        Compared::NoTests => DreamCompared::Nothing {
            none: DreamNoRate::NoTests,
        },
    }
}

fn share(share: Share) -> DreamShare {
    DreamShare {
        n: number(share.n),
        of: number(share.of),
        percent: number(share.percent()),
    }
}

fn part(share: Share) -> DreamPart {
    DreamPart {
        n: number(share.n),
        of: number(share.of),
    }
}
