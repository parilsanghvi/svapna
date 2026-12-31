//! What the runner is asked to do (V2.5 D11 RU2, RU5).

/// How it is called.
pub const USAGE: &str =
    "golden, or golden -- --live --max-tokens <n>; --model <name> for another dream model";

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

/// What it is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// Replays the recording.
    Replay,
    /// Asks the models, and spends at most this many tokens.
    Live {
        /// The most tokens of all calls together.
        most: u64,
    },
}

/// Reads the arguments.
/// # Errors
/// What is wrong with them.
pub fn read(args: &[String]) -> Result<Wish, String> {
    let (mut live, mut most) = (false, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--live" if !live => live = true,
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
    match (live, most) {
        (false, None) => Ok(Wish::Replay),
        (true, Some(most)) => Ok(Wish::Live { most }),
        (true, None) => Err(format!("--live needs --max-tokens; {USAGE}")),
        (false, Some(_)) => Err(format!("--max-tokens needs --live; {USAGE}")),
    }
}
