//! Shared limits and helpers for tool results (P1.4 R1, H32).
//!
//! A tool builds its result once, unit by unit (a line, an entry, a match),
//! up to [`FULL_RESULT_BYTES`] for the log's `fullResult` (H32). The copy
//! given to the model is the same text cut at the last whole unit under
//! [`BODY_BYTES`], so it stays within 20,000 estimated tokens (R1).

/// Every result given to the model is capped at this many estimated tokens
/// (R1, C4).
pub const MAX_RESULT_TOKENS: usize = 20_000;

/// The same cap in UTF-8 bytes, by C4's estimate (bytes ÷ 3, rounded up).
pub const MAX_RESULT_BYTES: usize = MAX_RESULT_TOKENS * 3;

/// Room kept free under the cap for a result's closing notes.
pub const FOOTER_RESERVE: usize = 1_000;

/// The cap for the model copy's body, before its notes.
pub const BODY_BYTES: usize = MAX_RESULT_BYTES - FOOTER_RESERVE;

/// The bound on the log's full result (H32): 1 MB.
pub const FULL_RESULT_BYTES: usize = 1024 * 1024;

/// The note a full result carries when it hit [`FULL_RESULT_BYTES`].
pub const FULL_CAPPED_NOTE: &str = "(full result bounded to 1 MB; the rest is not logged)\n";

/// A result body built unit by unit.
#[derive(Debug, Default)]
pub struct Body {
    text: String,
    /// The end byte of the last unit that fits the model copy, and its key.
    model_end: Option<(usize, u64)>,
    /// Whether a unit did not fit the model copy.
    model_capped: bool,
    /// The key of the last unit kept in the full result.
    last_key: Option<u64>,
    /// Whether a unit did not fit the full result.
    full_capped: bool,
}

/// One cut of a body: its text, the key of its last unit, and whether units
/// were left out.
#[derive(Debug, Clone, Copy)]
pub struct Cut<'a> {
    /// The text.
    pub text: &'a str,
    /// The key of the last unit included.
    pub last_key: Option<u64>,
    /// Whether units were left out by the cap.
    pub capped: bool,
}

impl Body {
    /// An empty body.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one unit with a key (a line number, an entry count). Returns
    /// false once the full result is at its bound: the caller stops
    /// producing units.
    pub fn push(&mut self, unit: &str, key: u64) -> bool {
        if self.full_capped {
            return false;
        }
        if self.text.len() + unit.len() > FULL_RESULT_BYTES {
            self.full_capped = true;
            self.model_capped = true;
            return false;
        }
        self.text.push_str(unit);
        self.last_key = Some(key);
        if !self.model_capped {
            if self.text.len() <= BODY_BYTES {
                self.model_end = Some((self.text.len(), key));
            } else {
                self.model_capped = true;
            }
        }
        true
    }

    /// Whether the model copy is full, so more units only reach the log.
    #[must_use]
    pub fn model_full(&self) -> bool {
        self.model_capped
    }

    /// Whether no unit was added.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The model copy's body.
    #[must_use]
    pub fn model(&self) -> Cut<'_> {
        let (end, key) = self.model_end.map_or((0, None), |(e, k)| (e, Some(k)));
        Cut {
            text: &self.text[..end],
            last_key: key,
            capped: self.model_capped,
        }
    }

    /// The full result's body.
    #[must_use]
    pub fn full(&self) -> Cut<'_> {
        Cut {
            text: &self.text,
            last_key: self.last_key,
            capped: self.full_capped,
        }
    }
}

/// The first `max` characters of `s`, and whether anything was cut.
#[must_use]
pub fn cut_chars(s: &str, max: usize) -> (&str, bool) {
    match s.char_indices().nth(max) {
        Some((i, _)) => (&s[..i], true),
        None => (s, false),
    }
}

/// A one-line form of `s` for a `display` summary: control characters as
/// spaces, at most `max` characters.
#[must_use]
pub fn one_line(s: &str, max: usize) -> String {
    let flat: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let (head, cut) = cut_chars(&flat, max);
    if cut {
        format!("{head}…")
    } else {
        head.to_owned()
    }
}

/// `n` with thousands separators, for notes.
#[must_use]
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "1 file" or "3 files".
#[must_use]
pub fn plural(n: u64, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{} {many}", thousands(n))
    }
}

/// `usize` to `u64`, saturating (Windows targets are 64-bit).
#[must_use]
pub fn to_u64(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}
