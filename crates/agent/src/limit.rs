//! The user's own daily limits as a stopped run tells them (b6 R1, R2, R8, PR4, PR6).

use svapna_protocol::{LimitStop, LimitUnit, ProviderId, StopReason};
use svapna_store::{NoRoom, Unreadable};

use crate::tools::text::thousands;

/// The words when `config.toml` can't be read (b6 L11).
pub const FILE_UNREADABLE: &str = "svapna can't read config.toml, so it can't tell whether you set a daily limit, and makes no Gemini or Claude calls. Correct the file and start svapna again.";

/// The words when its table of limits can't be read (b6 R2).
pub const TABLE_UNREADABLE: &str = "svapna can't read your daily limits in config.toml, so it makes no Gemini or Claude calls. Correct them in the file and start svapna again.";

const KEPT: &str = " Finished steps are kept.";

/// A unit on the wire.
#[must_use]
pub const fn unit_of(unit: svapna_store::LimitUnit) -> LimitUnit {
    match unit {
        svapna_store::LimitUnit::Calls => LimitUnit::Calls,
        svapna_store::LimitUnit::Tokens => LimitUnit::Tokens,
    }
}

/// Why the run stops.
#[must_use]
pub const fn reason_of(why: &NoRoom) -> StopReason {
    match why {
        NoRoom::Reached { .. } => StopReason::DailyLimit,
        NoRoom::Unreadable(_) => StopReason::LimitUnreadable,
    }
}

/// What the stop's record says of the limit.
#[must_use]
pub const fn stop_of(why: &NoRoom, provider: ProviderId) -> LimitStop {
    let (unit, amount) = match why {
        NoRoom::Reached { unit, limit, .. } => (Some(unit_of(*unit)), Some(*limit)),
        NoRoom::Unreadable(_) => (None, None),
    };
    LimitStop {
        provider,
        unit,
        amount,
    }
}

/// What the user is told; a setup run can't go on, so it is told to start again.
#[must_use]
pub fn copy_of(why: &NoRoom, provider: ProviderId, is_setup: bool) -> String {
    let name = provider.name();
    match why {
        NoRoom::Reached { unit, limit, .. } => {
            let amount = amount(*unit, *limit, name);
            let then = if is_setup {
                "Run the setup again once the count has started over, or change the limit."
            } else {
                "Finished steps are kept. The count starts over at midnight."
            };
            format!("You've reached your limit of {amount} for today. {then}")
        }
        NoRoom::Unreadable(Unreadable::File) => FILE_UNREADABLE.to_owned(),
        NoRoom::Unreadable(Unreadable::Table) => TABLE_UNREADABLE.to_owned(),
        NoRoom::Unreadable(Unreadable::Limit) => format!(
            "svapna can't read your daily limit for {name} in config.toml, so it makes no {name} calls. Set the limit again or clear it."
        ),
        NoRoom::Unreadable(Unreadable::Meter) => {
            let kept = if is_setup { "" } else { KEPT };
            format!(
                "svapna can't read what it used today, so it can't keep your daily limit for {name}.{kept}"
            )
        }
    }
}

fn amount(unit: svapna_store::LimitUnit, limit: u64, name: &str) -> String {
    let word = match unit {
        svapna_store::LimitUnit::Calls => "call",
        svapna_store::LimitUnit::Tokens => "token",
    };
    let plural = if limit == 1 { "" } else { "s" };
    format!("{} {name} {word}{plural}", thousands(limit))
}

/// The diagnostics line of a call that a limit stopped (b6 PR6).
pub fn log(why: &NoRoom, provider: ProviderId, role: &str) {
    let provider = provider.as_str();
    match why {
        NoRoom::Reached { unit, limit, used } => {
            tracing::info!(
                provider,
                role,
                ?unit,
                limit,
                used,
                "a daily limit is reached"
            );
        }
        NoRoom::Unreadable(what) => {
            tracing::info!(provider, role, ?what, "a daily limit can't be kept");
        }
    }
}
