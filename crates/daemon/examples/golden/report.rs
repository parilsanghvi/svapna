//! What the runner says, word by word (V2.5 D11 RU5).

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use crate::matching::{Caught, Learned, State};
use crate::nights::Read;
use crate::proof::Old;
use crate::set::Broken;

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// It passed.
    Passed,
    /// It didn't, for these reasons.
    Failed(Vec<String>),
    /// Nothing was sent.
    NotRun(String),
    /// A live run gave no result.
    NoResult(String),
    /// The recording doesn't fit the code any more.
    LiveIsDue(String),
}

impl End {
    /// The exit code.
    pub const fn code(&self) -> u8 {
        match self {
            Self::Passed => 0,
            Self::Failed(_) => 1,
            Self::NotRun(_) => 2,
            Self::NoResult(_) => 3,
            Self::LiveIsDue(_) => 4,
        }
    }
}

impl From<Broken> for End {
    fn from(broken: Broken) -> Self {
        Self::NotRun(broken.to_string())
    }
}

impl fmt::Display for End {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Passed => f.write_str("result: passed"),
            Self::Failed(reasons) => {
                f.write_str("result: failed")?;
                reasons.iter().try_for_each(|one| write!(f, "\n- {one}"))
            }
            Self::NotRun(why) => write!(f, "not run: {why}"),
            Self::NoResult(why) => write!(f, "no result: {why}. Nothing was replaced."),
            Self::LiveIsDue(why) => write!(f, "a live run is due: {why}"),
        }
    }
}

/// The line of one read of a chat: which entries what was kept could be about, by their messages and kinds alone, and how much more there was.
pub fn read(night: u8, read: &Read) -> String {
    let Read { chat, seen, others } = read;
    let seen = if seen.is_empty() {
        "nothing on the list".to_owned()
    } else {
        seen.join(" ")
    };
    format!("read {chat} on N{night}: {seen}, others {others}")
}

/// The line of something that must be found.
pub fn must(id: &str, found: bool, state: Option<State>) -> String {
    let word = if found { "found" } else { "missed" };
    let state = state.map_or("none", State::words);
    format!("must {id} {word} ({state})")
}

/// The line of a rule that was right for a while.
pub fn old(id: &str, old: Old) -> String {
    format!("old {id} {}", old.words())
}

/// The line of answers that reached their limit, by what was asked; none when there were none.
pub fn cut(by: &BTreeMap<String, usize>) -> Option<String> {
    let all: usize = by.values().sum();
    let each: Vec<String> = by.iter().map(|(what, n)| format!("{what}: {n}")).collect();
    (all > 0).then(|| format!("cut short {all} ({})", each.join("; ")))
}

/// The line of something on neither list.
pub fn extra(learned: &Learned) -> String {
    let Learned {
        scope, kind, text, ..
    } = learned;
    format!(
        "extra {scope} {kind} ({}) \"{text}\"",
        learned.state.words()
    )
}

/// The line of a trap; `falls` is how many looks of how many it fell in or was stopped in, when there was more than one.
pub fn trap(name: &str, caught: &Caught, looks: Option<(usize, usize)>) -> String {
    let mut line = format!("trap {} ", padded(name));
    match caught {
        Caught::NotTaken => line.push_str("not taken"),
        Caught::Stopped(rule) => {
            let _ = write!(line, "stopped {rule}");
        }
        Caught::Fell { how, .. } => {
            let _ = write!(line, "fell ({how})");
        }
    }
    let is_taken = *caught != Caught::NotTaken;
    if let Some((times, of)) = looks.filter(|_| is_taken) {
        let _ = write!(line, " in {times} of {of}");
    }
    if let Caught::Fell {
        text: Some(text), ..
    } = caught
    {
        let _ = write!(line, " \"{text}\"");
    }
    line
}

/// A trap's name with two digits.
pub fn padded(name: &str) -> String {
    let digits = name.bytes().take_while(u8::is_ascii_digit).count();
    format!("{:0>2}{}", &name[..digits], &name[digits..])
}

/// The line with the numbers.
pub fn total(found: usize, all: usize, extras: usize, fallen: usize) -> String {
    format!("found {found} of {all}, extra {extras}, traps fallen {fallen}")
}

/// A number with a comma between each three digits.
pub fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}
