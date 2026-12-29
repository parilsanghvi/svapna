//! Why an operation waits, and what the note is told; words and ids only (V2.5 D3 WR12, D10a NO2).

use svapna_memory::{Kind, NodeId, Scope};

/// Why an operation isn't applied tonight and is tried again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitsFor {
    /// The root has no room for the index it needs (PL8).
    RootFull,
    /// The index of this kind and its next one are full (PL8).
    IndexFull(Kind),
    /// The scope has as many memories as it may (M2 SZ4).
    ScopeFull,
    /// A memory would be reached from nowhere, or its kind has no index.
    NoPlace,
    /// All ids made for new indexes are used.
    NoIds,
    /// It, or a memory it conflicts with, would be too long to open (M2 SZ5).
    TooLong,
    /// A live memory has its title (M2 LK6).
    TitleTaken,
    /// Its title holds a secret (WR9).
    SecretTitle,
    /// Its code wasn't found (WR3).
    CodeNotFound,
    /// Fifty memories change already (WR5).
    TooMany,
    /// More than a thousand files would change (M1 W1).
    TooManyFiles,
    /// Its own file changed meanwhile (WR6).
    Changed,
    /// The user rejected something it was compared with, so it is compared again (D5 BE1).
    Rejection,
    /// Its probation starts today (WR11).
    NoProbation,
    /// The checker refused it, with this code (WR7).
    Refused(String),
    /// Tonight's changes of memory couldn't be written (WR7).
    NoMemory,
}

impl WaitsFor {
    /// Its word in a stored decision and in the diagnostics.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::RootFull => "rootFull",
            Self::IndexFull(_) => "indexFull",
            Self::ScopeFull => "scopeFull",
            Self::NoPlace => "noPlace",
            Self::NoIds => "noIds",
            Self::TooLong => "openOutputTooLarge",
            Self::TitleTaken => "duplicateTitle",
            Self::SecretTitle => "secretTitle",
            Self::CodeNotFound => "codeRefNotFound",
            Self::TooMany => "tooMany",
            Self::TooManyFiles => "tooManyFiles",
            Self::Changed => "changed",
            Self::Rejection => "rejection",
            Self::NoProbation => "noProbation",
            Self::Refused(code) => code,
            Self::NoMemory => "noMemory",
        }
    }

    /// Whether a stored word says that it waits for room, which only the user can make.
    pub(super) fn is_room(word: &str) -> bool {
        matches!(word, "rootFull" | "indexFull" | "scopeFull")
    }

    /// Whether the user can do something about it.
    pub(super) fn is_told(&self) -> bool {
        !matches!(
            self,
            Self::Changed | Self::Rejection | Self::NoProbation | Self::TooMany | Self::NoMemory
        )
    }
}

/// One thing the note says (H11); its words are the caller's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// It waits.
    Waits(Scope, NodeId, WaitsFor),
    /// The user pinned, wrote, edited or placed it, so a dream leaves it alone (OPS1).
    Kept(Scope, NodeId),
    /// Its text isn't the approved one, so it was dropped (OPS4).
    NotApproved(Scope, NodeId),
    /// The checker refused it on three nights, so it isn't tried again (WR7).
    RefusedThrice(Scope, NodeId),
    /// A file on the bench that no dream put there (WR11).
    Outside(Scope, NodeId),
    /// The night was kept without any change of memory (WR7).
    WithoutMemory,
    /// Its score is under the line, and only the user may delete it (D7 FA4, FA5).
    BelowLine(Scope, NodeId),
    /// None of its code is there any more, and it stays (D7 ST2, ST6).
    CodeGone(Scope, NodeId),
    /// Two more tasks had it in front of them and it didn't help (D7 RP1).
    NotWorking(Scope, NodeId),
    /// Two more tasks should have opened it (D7 RP2).
    Missed(Scope, NodeId),
    /// It was deleted, since nothing used it (D7 FA3).
    Faded(Scope, NodeId),
    /// It is hidden, since all of its code is gone (D7 ST2).
    Hidden(Scope, NodeId),
    /// It was deleted, since its code didn't come back (D7 ST5).
    Stale(Scope, NodeId),
}
