//! Keeps the window open once while its page has notes that weren't sent (b4 NT4).

use std::sync::{Mutex, PoisonError};

use serde::Deserialize;

/// What the page asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HoldClose {
    /// The next close asks first.
    Hold,
    /// Nothing would be lost by closing.
    Free,
    /// The user said to close.
    Close,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum State {
    #[default]
    Free,
    Held,
    /// The page was told to ask; another close goes through, so a page that hangs can't keep the window.
    Asked,
}

/// Whether the window's next close is held.
#[derive(Debug, Default)]
pub struct CloseHold(Mutex<State>);

impl CloseHold {
    /// What the page said; true when the window is to close now.
    pub fn set(&self, hold: HoldClose) -> bool {
        let state = match hold {
            HoldClose::Hold => State::Held,
            HoldClose::Free | HoldClose::Close => State::Free,
        };
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = state;
        hold == HoldClose::Close
    }

    /// The window is asked to close; true when it stays and the page asks.
    pub fn holds(&self) -> bool {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let is_held = *state == State::Held;
        if is_held {
            *state = State::Asked;
        }
        is_held
    }
}
