//! Tool result limits (P1.4 R1, H32): one full result for the log, cut at a whole unit for the model.

/// Every result given to the model is capped at this many estimated tokens (R1, C4), for a model with a small history at fewer.
pub const MAX_RESULT_TOKENS: usize = 20_000;
/// The least any model gets of a result (b5 BM4).
const MIN_RESULT_TOKENS: usize = 1_000;

/// The same cap in UTF-8 bytes, by C4's estimate (bytes ÷ 3, rounded up).
pub const MAX_RESULT_BYTES: usize = MAX_RESULT_TOKENS * 3;

/// The cap of one result for a model whose history may take this many tokens: a tenth of them (b5 BM4).
#[must_use]
pub fn result_tokens(history: u64) -> usize {
    let tenth = usize::try_from(history / 10).unwrap_or(usize::MAX);
    tenth.clamp(MIN_RESULT_TOKENS, MAX_RESULT_TOKENS)
}

/// The text, or its two ends with a mark between them, each at most half of `most` bytes.
#[must_use]
pub fn both_ends(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let half = most / 2;
    let head = text.floor_char_boundary(half);
    let tail = text.ceil_char_boundary(text.len() - half);
    format!(
        "{}\n[... {} characters left out ...]\n{}",
        &text[..head],
        text[head..tail].chars().count(),
        &text[tail..]
    )
}

/// Room kept free under the cap for a result's closing notes.
pub const FOOTER_RESERVE: usize = 1_000;

/// The cap for the model copy's body, before its notes.
pub const BODY_BYTES: usize = MAX_RESULT_BYTES - FOOTER_RESERVE;

/// The bound on the log's full result (H32): 1 MB.
pub const FULL_RESULT_BYTES: usize = 1024 * 1024;

/// The note a full result carries when it hit [`FULL_RESULT_BYTES`].
pub const FULL_CAPPED_NOTE: &str = "(full result bounded to 1 MB; the rest is not logged)\n";

/// A result body built unit by unit.
#[derive(Debug)]
pub struct Body {
    text: String,
    /// The most bytes of the model copy.
    most: usize,
    /// The end byte of the last unit that fits the model copy, and its key.
    model_end: Option<(usize, u64)>,
    /// Whether a unit did not fit the model copy.
    model_capped: bool,
    /// The key of the last unit kept in the full result.
    last_key: Option<u64>,
    /// Whether a unit did not fit the full result.
    full_capped: bool,
}

/// One cut of a body: its text, the key of its last unit, and whether units were left out.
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
    /// An empty body, whose model copy takes at most this many tokens with its notes.
    #[must_use]
    pub fn new(tokens: usize) -> Self {
        Self {
            text: String::new(),
            most: (tokens * 3).saturating_sub(FOOTER_RESERVE),
            model_end: None,
            model_capped: false,
            last_key: None,
            full_capped: false,
        }
    }

    /// Adds one unit with a key; false once the full result is at its bound.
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
            if self.text.len() <= self.most {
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

/// A one-line form of `s` for a `display` summary: control characters as spaces, at most `max` chars.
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
