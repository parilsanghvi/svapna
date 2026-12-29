//! What a night may still spend; pure (D6 B1, B2, B4, B6).

use crate::night::Spending;

/// Which part of the night a call belongs to (D6 B6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Reading chats and grouping what they gave: at most two thirds of the cap.
    Read,
    /// Debates and promotion checks: whatever is left.
    Debate,
}

impl Phase {
    /// Its name in a line of spending.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Debate => "debate",
        }
    }
}

/// Whether a reservation fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    /// It does.
    Yes,
    /// Reading has used its share; debates may go on.
    Share,
    /// It would pass the night's cap.
    Cap,
    /// The model steps are over for this night.
    Ended,
}

/// One night's budget; a reservation counts as spent until it is settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    cap: u64,
    read: u64,
    debate: u64,
    ended: bool,
}

impl Budget {
    /// A budget of `cap` tokens, of which reading and debates have used this much already.
    #[must_use]
    pub const fn new(cap: u64, read: u64, debate: u64) -> Self {
        Self {
            cap,
            read,
            debate,
            ended: false,
        }
    }

    pub(crate) const fn of(cap: u64, spent: Spending) -> Self {
        let mut budget = Self::new(cap, spent.read, spent.debate);
        budget.ended = spent.ended;
        budget
    }

    /// The tokens used tonight.
    #[must_use]
    pub const fn spent(&self) -> u64 {
        self.read.saturating_add(self.debate)
    }

    /// Whether the model steps are over for this night.
    #[must_use]
    pub const fn ended(&self) -> bool {
        self.ended
    }

    /// Ends the model steps of this night.
    pub const fn end(&mut self) {
        self.ended = true;
    }

    /// Whether this many tokens fit; it sets nothing aside.
    #[must_use]
    pub const fn room(&self, phase: Phase, tokens: u64) -> Room {
        let share = self.cap - self.cap.div_ceil(3);
        if self.ended {
            Room::Ended
        } else if tokens > self.cap.saturating_sub(self.spent()) {
            Room::Cap
        } else if matches!(phase, Phase::Read) && tokens > share.saturating_sub(self.read) {
            Room::Share
        } else {
            Room::Yes
        }
    }

    /// The largest reservation that still fits.
    #[must_use]
    pub const fn left(&self, phase: Phase) -> u64 {
        if self.ended {
            return 0;
        }
        let left = self.cap.saturating_sub(self.spent());
        let share = (self.cap - self.cap.div_ceil(3)).saturating_sub(self.read);
        match phase {
            Phase::Read if share < left => share,
            _ => left,
        }
    }

    /// Sets tokens aside for a request, if they fit.
    pub const fn reserve(&mut self, phase: Phase, tokens: u64) -> Room {
        let room = self.room(phase, tokens);
        if matches!(room, Room::Yes) {
            self.add(phase, tokens);
        }
        room
    }

    /// Puts the real cost in a reservation's place; a cost above it ends the night's model steps (B4).
    pub const fn settle(&mut self, phase: Phase, reserved: u64, cost: u64) {
        let part = self.part(phase);
        *part = part.saturating_sub(reserved);
        self.add(phase, cost);
        if cost > reserved {
            self.ended = true;
        }
    }

    const fn part(&mut self, phase: Phase) -> &mut u64 {
        match phase {
            Phase::Read => &mut self.read,
            Phase::Debate => &mut self.debate,
        }
    }

    const fn add(&mut self, phase: Phase, tokens: u64) {
        let part = self.part(phase);
        *part = part.saturating_add(tokens);
    }
}
