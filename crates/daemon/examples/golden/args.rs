//! What the runner is asked to do (V2.5 D11 RU2, RU5).

/// How it is called.
pub const USAGE: &str = "golden, or golden -- --live --max-tokens <n> or --max-dollars <n>, --judge --max-dollars <n>, --proof --max-dollars <n>; --model <name> for another dream model";

/// Takes `--model <name>` out of the arguments.
/// # Errors
/// It is there without a name, or twice.
pub fn model(mut args: Vec<String>) -> Result<(Option<String>, Vec<String>), String> {
    let Some(at) = args.iter().position(|arg| arg == "--model") else {
        return Ok((None, args));
    };
    let mut own = args.drain(at..args.len().min(at + 2)).skip(1);
    let name = own.next();
    drop(own);
    match name {
        Some(name) if !name.starts_with("--") && !args.iter().any(|arg| arg == "--model") => {
            Ok((Some(name), args))
        }
        _ => Err(format!("--model needs one name; {USAGE}")),
    }
}

/// The most a live run may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Most {
    /// This many tokens of all calls together.
    Tokens(u64),
    /// This many cents, by what each model costs.
    Cents(u64),
}

/// What it is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// Replays the recording.
    Replay,
    /// Asks the models, and spends at most this much.
    Live {
        /// Its limit.
        most: Most,
    },
    /// Has the recorded run judged again, and spends at most this many cents.
    Judge {
        /// The most cents of all calls together.
        most: u64,
    },
    /// Plays the proof set, and spends at most this many cents.
    Proof {
        /// The most cents of all calls together.
        most: u64,
    },
}

/// What of it costs money.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Paid {
    Live,
    Judge,
    Proof,
}

/// Reads the arguments.
/// # Errors
/// What is wrong with them.
pub fn read(args: &[String]) -> Result<Wish, String> {
    let (mut paid, mut most, mut cents) = (None, None, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--live" if paid.is_none() => paid = Some(Paid::Live),
            "--judge" if paid.is_none() => paid = Some(Paid::Judge),
            "--proof" if paid.is_none() => paid = Some(Paid::Proof),
            "--max-dollars" if cents.is_none() => {
                let given = args.next().map_or("", String::as_str);
                cents = Some(cents_of(given).ok_or_else(|| {
                    format!("--max-dollars needs an amount like 1.50, not \"{given}\"; {USAGE}")
                })?);
            }
            "--max-tokens" if most.is_none() => {
                let given = args.next().map_or("", String::as_str);
                let is_number = !given.is_empty() && given.bytes().all(|b| b.is_ascii_digit());
                let number = given.parse().ok().filter(|n| is_number && *n > 0);
                most = Some(number.ok_or_else(|| {
                    format!("--max-tokens needs a whole number above 0, not \"{given}\"; {USAGE}")
                })?);
            }
            other => return Err(format!("unknown argument {other}; {USAGE}")),
        }
    }
    match (paid, most, cents) {
        (None, None, None) => Ok(Wish::Replay),
        (Some(Paid::Live), Some(most), None) => Ok(Wish::Live {
            most: Most::Tokens(most),
        }),
        (Some(Paid::Live), None, Some(most)) => Ok(Wish::Live {
            most: Most::Cents(most),
        }),
        (Some(Paid::Judge), None, Some(most)) => Ok(Wish::Judge { most }),
        (Some(Paid::Proof), None, Some(most)) => Ok(Wish::Proof { most }),
        (Some(Paid::Live), None, None) => Err(format!(
            "--live needs --max-tokens or --max-dollars; {USAGE}"
        )),
        (Some(Paid::Live), Some(_), Some(_)) => {
            Err(format!("--live takes one limit, not two; {USAGE}"))
        }
        (Some(Paid::Judge), _, None) => Err(format!("--judge needs --max-dollars; {USAGE}")),
        (Some(Paid::Proof), _, None) => Err(format!("--proof needs --max-dollars; {USAGE}")),
        (Some(Paid::Judge | Paid::Proof) | None, Some(_), _) => {
            Err(format!("--max-tokens needs --live; {USAGE}"))
        }
        (None, None, Some(_)) => Err(format!(
            "--max-dollars needs --live, --judge or --proof; {USAGE}"
        )),
    }
}

/// An amount above 0 with at most two decimals, in cents.
fn cents_of(given: &str) -> Option<u64> {
    let (whole, part) = given.split_once('.').unwrap_or((given, "0"));
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if !is_number(whole) || !is_number(part) || part.len() > 2 {
        return None;
    }
    let part: u64 = format!("{part:0<2}").parse().ok()?;
    let cents = whole
        .parse::<u64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(part)?;
    (cents > 0).then_some(cents)
}
