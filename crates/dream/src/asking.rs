//! A question that gets one more try after a bad answer, also over a restart (V2.5 D5 ANS, DB7).

use serde_json::{Map, Value};

use crate::DreamError;
use crate::caller::{Ask, Asked, Caller, Reply, Stop};
use crate::numbers::BYTES_A_TOKEN;

/// What came of a question.
#[derive(Debug)]
pub(crate) enum Got {
    /// What was kept of a good answer.
    Good(Map<String, Value>),
    /// No answer tonight that can be used.
    Failed,
    /// The budget has no room for it, so it wasn't asked.
    NoRoom,
    /// The night ends here.
    Stop(Stop),
}

/// Asks, and once more after a bad answer; `bytes` is the size of all that is sent, and `keep` says what is stored of a whole answer.
pub(crate) async fn ask(
    caller: &mut Caller<'_>,
    ask: &Ask<'_>,
    bytes: usize,
    keep: &(dyn Fn(&str) -> Option<Map<String, Value>> + Send + Sync),
) -> Result<Got, DreamError> {
    // Two bad answers before a restart count as they would without it.
    let bad = format!("b:{}", ask.key);
    if caller.run().stored(ask.trace, &bad)?.is_some() {
        return Ok(Got::Failed);
    }
    if caller.over().is_none() && caller.run().stored(ask.trace, ask.key)?.is_none() {
        let input = u64::try_from(bytes / BYTES_A_TOKEN).unwrap_or(u64::MAX);
        let most = input.saturating_add(ask.output_limit.into());
        if !caller.fits(ask.phase, &[most])? {
            return Ok(caller.held().map_or(Got::NoRoom, Got::Stop));
        }
    }
    let whole = |reply: &Reply| reply.is_whole().then(|| keep(&reply.text))?;
    let mut is_second = false;
    loop {
        match caller.ask(ask, &whole).await? {
            Asked::Good(kept) => return Ok(Got::Good(kept)),
            Asked::Stop(stop) => return Ok(Got::Stop(stop)),
            Asked::Bad if !is_second => is_second = true,
            Asked::Bad | Asked::Declined | Asked::Failed => {
                let run = caller.run();
                run.append(ask.trace, &bad, ask.chats, Map::new())?;
                return Ok(Got::Failed);
            }
        }
    }
}
